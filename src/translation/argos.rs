//! Backend de traducción usando argos-translate (Python)

use std::sync::Arc;

use anyhow::{anyhow, Context, Result};
use pyo3::prelude::*;
use tracing::info;

use crate::lang::Language;
use crate::settings::ModelManager;
use crate::translation::TranslationSettings;

/// Backend argos-translate
pub struct ArgosBackend {
    model_manager: Arc<ModelManager>,
    _settings: RwLock<TranslationSettings>,
    python_initialized: RwLock<bool>,
    translator_cache: RwLock<Option<PyObject>>,
    current_pair: RwLock<Option<(Language, Language)>>,
}

impl ArgosBackend {
    pub fn new(model_manager: Arc<ModelManager>, settings: TranslationSettings) -> Self {
        Self {
            model_manager,
            _settings: RwLock::new(settings),
            python_initialized: RwLock::new(false),
            translator_cache: RwLock::new(None),
            current_pair: RwLock::new(None),
        }
    }

    fn ensure_python_initialized(&self) -> Result<()> {
        let mut initialized = self.python_initialized.write();
        if *initialized {
            return Ok(());
        }

        Python::with_gil(|py| {
            py.import("argostranslate.translate")?;
            py.import("argostranslate.package")?;
            *initialized = true;
            info!("Python argos-translate inicializado");
            Ok(())
        })
    }

    fn get_translator(&self, py: Python, from: Language, to: Language) -> Result<PyObject> {
        let _cache_key = format!("{}:{}", from.code(), to.code());

        {
            let cache = self.translator_cache.read();
            if let Some(ref cached) = *cache {
                let current = self.current_pair.read();
                if current.as_ref() == Some(&(from, to)) {
                    return Ok(cached.clone_ref(py));
                }
            }
        }

        let model_path = self
            .model_manager
            .get_translation_model_path(from.code(), to.code())
            .ok_or_else(|| anyhow!("Modelo no encontrado para {} -> {}", from.code(), to.code()))?;

        let model_path_str = model_path.to_string_lossy().to_string();

        let package = py.import("argostranslate.package")?;
        let install_from_path = package.getattr("install_from_path")?;
        install_from_path.call1((model_path_str,))?;

        let translate = py.import("argostranslate.translate")?;
        let get_translator = translate.getattr("get_translation_from_codes")?;
        let translator = get_translator.call1((from.code(), to.code()))?;

        let translator: PyObject = translator.unbind();
        *self.translator_cache.write() = Some(translator.clone_ref(py));
        *self.current_pair.write() = Some((from, to));

        Ok(translator)
    }
}

use parking_lot::RwLock;

impl crate::translation::TranslationBackend for ArgosBackend {
    fn name(&self) -> &'static str {
        "Argos Translate"
    }

    fn is_ready(&self) -> bool {
        self.model_manager.is_translation_ready()
    }

    fn supported_pairs(&self) -> Vec<(Language, Language)> {
        self.model_manager
            .translation_models()
            .iter()
            .map(|m| {
                (
                    Language::from_code(&m.from_lang),
                    Language::from_code(&m.to_lang),
                )
            })
            .collect()
    }

    fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        if text.trim().is_empty() {
            return Ok(String::new());
        }

        let from_lang = if from == Language::Auto {
            Language::English
        } else {
            from
        };

        Python::with_gil(|py| -> Result<String> {
            self.ensure_python_initialized()?;

            let translator = self.get_translator(py, from_lang, to)?;

            let translate_method = translator.getattr(py, "translate")?;
            let translated: String = translate_method.call1(py, (text,))?.extract(py)?;

            Ok(translated)
        })
    }

    fn shutdown(&self) {
        Python::with_gil(|py| {
            *self.translator_cache.write() = None;
            *self.current_pair.write() = None;
            let gc = py.import("gc").ok();
            if let Some(gc) = gc {
                gc.call_method0("collect").ok();
            }
        });
        info!("Argos backend apagado");
    }
}

/// Backend alternativo usando argos-translate CLI
pub struct ArgosCliBackend {
    model_manager: Arc<ModelManager>,
}

impl ArgosCliBackend {
    pub fn new(model_manager: Arc<ModelManager>) -> Self {
        Self { model_manager }
    }
}

impl crate::translation::TranslationBackend for ArgosCliBackend {
    fn name(&self) -> &'static str {
        "Argos Translate (CLI)"
    }

    fn is_ready(&self) -> bool {
        self.model_manager.is_translation_ready() && which::which("argos-translate").is_ok()
    }

    fn supported_pairs(&self) -> Vec<(Language, Language)> {
        self.model_manager
            .translation_models()
            .iter()
            .map(|m| {
                (
                    Language::from_code(&m.from_lang),
                    Language::from_code(&m.to_lang),
                )
            })
            .collect()
    }

    fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        use std::process::Command;

        let output = Command::new("argos-translate")
            .arg("--from")
            .arg(from.code())
            .arg("--to")
            .arg(to.code())
            .arg(text)
            .output()
            .context("Error ejecutando argos-translate CLI")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(anyhow!("argos-translate falló: {}", stderr));
        }

        let translated = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(translated)
    }

    fn shutdown(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ModelManager;
    use crate::translation::TranslationBackend;

    #[test]
    fn test_argos_backend_creation() {
        let model_manager = Arc::new(ModelManager::new(
            "assets/models/translation".into(),
            "assets/models/ocr".into(),
        ));
        let settings = TranslationSettings::default();
        let backend = ArgosBackend::new(model_manager, settings);
        assert_eq!(backend.name(), "Argos Translate");
    }
}
