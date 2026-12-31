//! Módulo de traducción offline

#[cfg(feature = "argos-translate")]
pub mod argos;
pub mod cache;
pub mod engine;
pub mod model_catalog;
#[cfg(feature = "opus-onnx")]
pub mod opus_onnx;

use std::sync::Arc;

use anyhow::Result;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::lang::Language;
use crate::settings::{ModelManager, TranslationSettings};

/// Motor de traducción a utilizar
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TranslationEngine {
    #[cfg(feature = "argos-translate")]
    ArgosTranslate,
    #[cfg(feature = "opus-onnx")]
    OpusOnnx,
    #[serde(other)]
    Auto,
}

impl TranslationEngine {
    pub fn name(&self) -> &'static str {
        match self {
            #[cfg(feature = "argos-translate")]
            TranslationEngine::ArgosTranslate => "Argos Translate",
            #[cfg(feature = "opus-onnx")]
            TranslationEngine::OpusOnnx => "OPUS-MT (ONNX)",
            TranslationEngine::Auto => "Automático",
        }
    }
}

/// Trait para motores de traducción (síncrono para dyn compatibility)
pub trait TranslationBackend: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_ready(&self) -> bool;
    fn supported_pairs(&self) -> Vec<(Language, Language)>;
    fn translate(&self, text: &str, from: Language, to: Language) -> Result<String>;
    fn shutdown(&self);
}

/// Backend mock para cuando no hay features de traducción habilitadas
#[cfg(not(any(feature = "argos-translate", feature = "opus-onnx")))]
mod mock_backend {
    use super::*;
    use crate::lang::Language;

    pub struct MockBackend;

    impl TranslationBackend for MockBackend {
        fn name(&self) -> &'static str {
            "Mock (sin features de traducción)"
        }

        fn is_ready(&self) -> bool {
            false
        }

        fn supported_pairs(&self) -> Vec<(Language, Language)> {
            vec![]
        }

        fn translate(&self, _text: &str, _from: Language, _to: Language) -> Result<String> {
            Err(anyhow::anyhow!("No hay backend de traducción disponible. Habilita features 'argos-translate' u 'opus-onnx'"))
        }

        fn shutdown(&self) {}
    }
}

/// Traductor principal: no engine lock is held during inference.
pub struct Translator {
    primary: RwLock<Arc<dyn TranslationBackend>>,
    cache: Arc<TranslationCache>,
    settings: RwLock<TranslationSettings>,
    model_manager: Arc<ModelManager>,
    generation: std::sync::atomic::AtomicU64,
}

impl Translator {
    pub fn new(
        settings: TranslationSettings,
        model_manager: Arc<ModelManager>,
        cache: Arc<TranslationCache>,
    ) -> Self {
        let primary = Self::create_backend(settings.engine, model_manager.clone(), &settings);
        info!("Traductor inicializado: {}", primary.name());
        Self {
            primary: RwLock::new(primary),
            cache,
            settings: RwLock::new(settings),
            model_manager,
            generation: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn create_backend(
        engine: TranslationEngine,
        manager: Arc<ModelManager>,
        settings: &TranslationSettings,
    ) -> Arc<dyn TranslationBackend> {
        match engine {
            #[cfg(feature = "argos-translate")]
            TranslationEngine::ArgosTranslate => {
                Arc::new(argos::ArgosBackend::new(manager, settings.clone()))
            }
            #[cfg(feature = "opus-onnx")]
            TranslationEngine::OpusOnnx => {
                Arc::new(opus_onnx::OpusOnnxBackend::new(manager, settings.clone()))
            }
            TranslationEngine::Auto => {
                // In the distributed app, the native backend is available on desktop and Android.
                #[cfg(feature = "opus-onnx")]
                return Arc::new(opus_onnx::OpusOnnxBackend::new(manager, settings.clone()));
                #[cfg(all(not(feature = "opus-onnx"), feature = "argos-translate"))]
                return Arc::new(argos::ArgosBackend::new(manager, settings.clone()));
                #[cfg(all(not(feature = "opus-onnx"), not(feature = "argos-translate")))]
                return Arc::new(mock_backend::MockBackend);
            }
        }
    }

    pub fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        if text.trim().is_empty() {
            return Ok(String::new());
        }
        if to == Language::Auto {
            return Err(anyhow::anyhow!("Selecciona un idioma de destino."));
        }
        let from = if from == Language::Auto {
            crate::lang::LanguageDetector::new()
                .detect(text)
                .ok_or_else(|| anyhow::anyhow!("No se pudo detectar el idioma de origen"))?
        } else {
            from
        };
        if from == to {
            return Ok(text.to_owned());
        }
        let generation = self.generation.load(std::sync::atomic::Ordering::Acquire);
        let cache_enabled = self.settings.read().cache_enabled;
        let key = format!("{generation}:{}:{}:{}", from.code(), to.code(), text);
        if cache_enabled {
            if let Some(value) = self.cache.get(&key) {
                return Ok(value);
            }
        }
        let backend = self.primary.read().clone();
        let translated = backend.translate(text, from, to)?;
        if cache_enabled && self.generation.load(std::sync::atomic::Ordering::Acquire) == generation
        {
            self.cache.insert(key, translated.clone());
        }
        Ok(translated)
    }

    pub fn translate_batch(
        &self,
        texts: &[&str],
        from: Language,
        to: Language,
    ) -> Vec<Result<String>> {
        texts.iter().map(|t| self.translate(t, from, to)).collect()
    }
    pub fn update_settings(&self, settings: TranslationSettings) {
        let backend = Self::create_backend(settings.engine, self.model_manager.clone(), &settings);
        *self.primary.write() = backend;
        *self.settings.write() = settings;
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
        self.cache.clear();
    }
    pub fn supported_pairs(&self) -> Vec<(Language, Language)> {
        self.primary.read().supported_pairs()
    }
    pub fn is_ready(&self) -> bool {
        self.primary.read().is_ready()
    }
    pub fn shutdown(&self) {
        // Active requests keep a cloned Arc; dropping the app need not wait for inference.
    }
}

pub use cache::TranslationCache;
