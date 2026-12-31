//! OPUS-MT Marian encoder/decoder inference. All text stays on-device.
use crate::{
    lang::Language,
    settings::{ModelManager, TranslationSettings},
    translation::TranslationBackend,
};
use anyhow::{anyhow, bail, Result};
use ort::{session::Session, value::Tensor};
use parking_lot::Mutex;
use serde::Deserialize;
use std::{path::PathBuf, sync::Arc, time::Instant};
use tokenizers::Tokenizer;

#[derive(Deserialize)]
struct MarianConfig {
    decoder_start_token_id: i64,
    eos_token_id: i64,
    pad_token_id: i64,
    max_position_embeddings: usize,
    model_type: String,
}

struct Model {
    languages: (Language, Language),
    encoder: Session,
    decoder: Session,
    tokenizer: Tokenizer,
    config: MarianConfig,
}

pub struct OpusOnnxBackend {
    model_manager: Arc<ModelManager>,
    settings: TranslationSettings,
    // At most one pair loaded: switching languages does not accumulate GB of session state.
    model: Mutex<Option<Model>>,
}

impl OpusOnnxBackend {
    pub fn new(model_manager: Arc<ModelManager>, settings: TranslationSettings) -> Self {
        Self {
            model_manager,
            settings,
            model: Mutex::new(None),
        }
    }

    fn load(&self, pair: (Language, Language), path: PathBuf) -> Result<Model> {
        if let Some(spec) = crate::translation::model_catalog::model_spec(pair.0, pair.1) {
            crate::translation::model_catalog::verify_model_files(spec, &path)?;
        }
        let config: MarianConfig =
            serde_json::from_slice(&std::fs::read(path.join("config.json"))?)?;
        if config.model_type != "marian" {
            bail!("Modelo no compatible: se requiere MarianMT");
        }
        let tokenizer = load_tokenizer(&path.join("tokenizer.json"))?;
        let encoder = crate::onnx_runtime::builder(self.settings.num_threads)?
            .commit_from_file(path.join("encoder_model_quantized.onnx"))
            .map_err(|e| anyhow!("Encoder OPUS-MT: {e}"))?;
        let decoder = crate::onnx_runtime::builder(self.settings.num_threads)?
            .commit_from_file(path.join("decoder_model_quantized.onnx"))
            .map_err(|e| anyhow!("Decoder OPUS-MT: {e}"))?;
        Ok(Model {
            languages: pair,
            encoder,
            decoder,
            tokenizer,
            config,
        })
    }

    fn direct(&self, text: &str, from: Language, to: Language) -> Result<String> {
        let path = self.model_manager.opus_pair_path(from, to).ok_or_else(|| {
            anyhow!("Modelo local {} → {} no instalado. Instálalo desde Herramientas → Modelos offline.", from.name(), to.name())
        })?;
        let mut active = self.model.lock();
        if active.as_ref().map(|m| m.languages) != Some((from, to)) {
            // Free the old pair before creating sessions for the next pair.
            active.take();
            *active = Some(self.load((from, to), path)?);
        }
        let model = active.as_mut().unwrap();
        let config = &model.config;
        let prefixed;
        let input = match crate::translation::model_catalog::target_prefix(from, to) {
            Some(prefix) => {
                prefixed = format!("{prefix} {text}");
                prefixed.as_str()
            }
            None => text,
        };
        let encoding = model
            .tokenizer
            .encode(input, true)
            .map_err(|e| anyhow!("Error tokenizando: {e}"))?;
        let ids = encoding
            .get_ids()
            .iter()
            .map(|&id| id as i64)
            .collect::<Vec<_>>();
        let limit = self
            .settings
            .max_length
            .min(config.max_position_embeddings)
            .clamp(2, 512);
        if ids.is_empty() || ids.len() > limit {
            bail!("Texto demasiado largo para este modelo (máximo {limit} tokens). Divide el texto e inténtalo de nuevo.");
        }
        let n = ids.len();
        let mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&x| x as i64)
            .collect();
        let ids_tensor = Tensor::from_array(([1usize, n], ids)).map_err(|e| anyhow!("{e}"))?;
        let mask_tensor =
            Tensor::from_array(([1usize, n], mask.clone())).map_err(|e| anyhow!("{e}"))?;
        let output = model
            .encoder
            .run(ort::inputs![
                "input_ids" => ids_tensor, "attention_mask" => mask_tensor
            ])
            .map_err(|e| anyhow!("Encoder: {e}"))?;
        let hidden = output
            .get("last_hidden_state")
            .ok_or_else(|| anyhow!("Modelo encoder incompatible: falta last_hidden_state"))?;
        let (shape, hidden_values) = hidden
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{e}"))?;
        if shape.len() != 3 || shape[0] != 1 || shape[1] != n as i64 || shape[2] <= 0 {
            bail!("Salida inesperada del encoder: {shape:?}");
        }
        let hidden_shape = [1usize, n, shape[2] as usize];
        let hidden_values = hidden_values.to_vec();
        drop(output);

        // A Marian model requires autoregressive decoding with the initial pad token.
        // Greedy generation is deterministic and bounded; no input/output is uploaded.
        let mut generated = vec![config.decoder_start_token_id];
        let started = Instant::now();
        for _ in 0..limit - 1 {
            if started.elapsed() > self.settings.timeout {
                bail!("Tiempo de traducción agotado");
            }
            let decoder_input = Tensor::from_array(([1usize, generated.len()], generated.clone()))
                .map_err(|e| anyhow!("{e}"))?;
            let encoder_hidden = Tensor::from_array((hidden_shape, hidden_values.clone()))
                .map_err(|e| anyhow!("{e}"))?;
            let encoder_mask =
                Tensor::from_array(([1usize, n], mask.clone())).map_err(|e| anyhow!("{e}"))?;
            let outputs = model
                .decoder
                .run(ort::inputs![
                    "input_ids" => decoder_input,
                    "encoder_hidden_states" => encoder_hidden,
                    "encoder_attention_mask" => encoder_mask,
                ])
                .map_err(|e| anyhow!("Decoder: {e}"))?;
            let logits = outputs
                .get("logits")
                .ok_or_else(|| anyhow!("Modelo decoder incompatible: falta logits"))?;
            let (shape, values) = logits
                .try_extract_tensor::<f32>()
                .map_err(|e| anyhow!("{e}"))?;
            if shape.len() != 3
                || shape[0] != 1
                || shape[1] != generated.len() as i64
                || shape[2] <= 0
            {
                bail!("Salida inesperada del decoder: {shape:?}");
            }
            let vocab = shape[2] as usize;
            if values.len() < vocab {
                bail!("Logits incompletos");
            }
            let row = &values[values.len() - vocab..];
            let next = row
                .iter()
                .enumerate()
                .filter(|(i, x)| (*i as i64) != config.pad_token_id && x.is_finite())
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i as i64)
                .ok_or_else(|| anyhow!("El decoder devolvió puntuaciones inválidas"))?;
            if next == config.eos_token_id {
                let output_ids = generated[1..].iter().map(|&x| x as u32).collect::<Vec<_>>();
                let translated = model
                    .tokenizer
                    .decode(&output_ids, true)
                    .map_err(|e| anyhow!("Error decodificando: {e}"))?;
                if translated.trim().is_empty() {
                    bail!("El modelo no devolvió una traducción válida");
                }
                return Ok(translated);
            }
            generated.push(next);
        }
        bail!("El modelo alcanzó el límite de generación sin finalizar; divide el texto.");
    }
}

/// Convert the pinned Xenova tokenizer's legacy Transformers.js schema to
/// tokenizers-rs 0.20. The legacy null Precompiled map is not valid Rust JSON;
/// use Unicode NFKC normalization and preserve the original vocabulary IDs.
fn load_tokenizer(path: &std::path::Path) -> Result<Tokenizer> {
    let mut json: serde_json::Value = serde_json::from_slice(&std::fs::read(path)?)?;
    if json["normalizer"]["type"] == "Precompiled"
        && json["normalizer"]["precompiled_charsmap"].is_null()
    {
        json["normalizer"] = serde_json::json!({"type":"NFKC"});
    }
    fn metaspace(value: &mut serde_json::Value) {
        if let Some(obj) = value.as_object_mut() {
            if obj.get("type").and_then(|v| v.as_str()) == Some("Metaspace") {
                if let Some(old) = obj.remove("add_prefix_space") {
                    obj.insert(
                        "prepend_scheme".into(),
                        serde_json::json!(if old.as_bool().unwrap_or(true) {
                            "always"
                        } else {
                            "never"
                        }),
                    );
                    obj.insert("split".into(), serde_json::json!(true));
                }
            }
            for item in obj.values_mut() {
                metaspace(item);
            }
        } else if let Some(array) = value.as_array_mut() {
            for item in array {
                metaspace(item);
            }
        }
    }
    metaspace(&mut json);
    // Find the actual <unk> token ID (not the incorrect legacy hardcoded 2).
    if let Some(vocab) = json["model"]["vocab"].as_array() {
        if let Some(id) = vocab.iter().position(|v| v[0] == "<unk>") {
            json["model"]["unk_id"] = serde_json::json!(id);
        }
    }
    Tokenizer::from_bytes(serde_json::to_vec(&json)?)
        .map_err(|e| anyhow!("Tokenizer OPUS-MT inválido: {e}"))
}

impl TranslationBackend for OpusOnnxBackend {
    fn name(&self) -> &'static str {
        "OPUS-MT (ONNX)"
    }
    fn is_ready(&self) -> bool {
        !self.supported_pairs().is_empty() && crate::onnx_runtime::environment().is_ok()
    }
    fn supported_pairs(&self) -> Vec<(Language, Language)> {
        let direct = self.model_manager.opus_pairs();
        let mut supported = direct.clone();
        for &(from, mid) in &direct {
            if mid != Language::English {
                continue;
            }
            for &(middle, to) in &direct {
                if middle == mid && from != to && !supported.contains(&(from, to)) {
                    supported.push((from, to));
                }
            }
        }
        supported
    }
    fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        if from == to {
            return Ok(text.to_owned());
        }
        if self.model_manager.opus_pair_path(from, to).is_some() {
            return self.direct(text, from, to);
        }
        if from != Language::English
            && to != Language::English
            && self
                .model_manager
                .opus_pair_path(from, Language::English)
                .is_some()
            && self
                .model_manager
                .opus_pair_path(Language::English, to)
                .is_some()
        {
            let pivot = self.direct(text, from, Language::English)?;
            return self.direct(&pivot, Language::English, to);
        }
        bail!("No hay modelo local de {} → {}. Instala el par directo (si existe) o ambos modelos vía inglés desde Herramientas → Modelos offline.",from.name(),to.name())
    }
    fn shutdown(&self) {
        self.model.lock().take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_model_reports_error() {
        let manager = Arc::new(ModelManager::new(
            "nonexistent-translation-models".into(),
            "nonexistent-ocr-models".into(),
        ));
        let backend = OpusOnnxBackend::new(manager, TranslationSettings::default());
        let err = backend
            .translate("Hola mundo", Language::Spanish, Language::English)
            .unwrap_err();
        assert!(err.to_string().contains("No hay modelo local"));
    }

    #[test]
    fn real_translation_two_distinct_inputs() {
        let root = std::env::var_os("RUSTYTRANSLATE_TEST_TRANSLATION_MODELS")
            .expect("Set RUSTYTRANSLATE_TEST_TRANSLATION_MODELS to pinned model fixtures");
        let manager = Arc::new(ModelManager::new(
            root.into(),
            "nonexistent-ocr-models".into(),
        ));
        let mut settings = TranslationSettings::default();
        settings.timeout = std::time::Duration::from_secs(90);
        let backend = OpusOnnxBackend::new(manager, settings);
        let hello = backend
            .translate("Hola mundo.", Language::Spanish, Language::English)
            .unwrap();
        let thanks = backend
            .translate("Muchas gracias.", Language::Spanish, Language::English)
            .unwrap();
        assert!(
            hello.to_lowercase().contains("hello") && hello.to_lowercase().contains("world"),
            "{hello}"
        );
        assert!(thanks.to_lowercase().contains("thank"), "{thanks}");
        assert_ne!(hello, thanks);
    }
    #[test]
    fn real_translation_reverse_direction_preserves_accents() {
        let root = std::env::var_os("RUSTYTRANSLATE_TEST_TRANSLATION_MODELS")
            .expect("Set test model directory");
        let manager = Arc::new(ModelManager::new(
            root.into(),
            "nonexistent-ocr-models".into(),
        ));
        let mut settings = TranslationSettings::default();
        settings.timeout = std::time::Duration::from_secs(90);
        let backend = OpusOnnxBackend::new(manager, settings);
        let result = backend
            .translate(
                "The penguin sings a song.",
                Language::English,
                Language::Spanish,
            )
            .unwrap();
        assert!(
            result.to_lowercase().contains("pingüino") && result.to_lowercase().contains("canción"),
            "{result}"
        );
    }
}
