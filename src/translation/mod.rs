//! Módulo de traducción offline

#[cfg(feature = "argos-translate")]
pub mod argos;
pub mod cache;
pub mod engine;
#[cfg(feature = "opus-onnx")]
pub mod opus_onnx;

use std::sync::Arc;

use anyhow::Result;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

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

/// Traductor principal que gestiona backends y cache
pub struct Translator {
    primary: Box<dyn TranslationBackend>,
    fallback: Option<Box<dyn TranslationBackend>>,
    cache: Arc<TranslationCache>,
    settings: RwLock<TranslationSettings>,
    _model_manager: Arc<ModelManager>,
}

impl Translator {
    pub fn new(
        settings: TranslationSettings,
        model_manager: Arc<ModelManager>,
        cache: Arc<TranslationCache>,
    ) -> Self {
        let primary = Self::create_backend(settings.engine, model_manager.clone(), &settings);
        let fallback: Option<Box<dyn TranslationBackend>> = None; // No fallback for now to avoid complexity

        info!(
            "Traductor inicializado: primary={}, fallback={}",
            primary.name(),
            fallback.as_ref().map(|f| f.name()).unwrap_or("none")
        );

        Self {
            primary,
            fallback,
            cache,
            settings: RwLock::new(settings),
            _model_manager: model_manager,
        }
    }

    fn create_backend(
        engine: TranslationEngine,
        model_manager: Arc<ModelManager>,
        settings: &TranslationSettings,
    ) -> Box<dyn TranslationBackend> {
        match engine {
            #[cfg(feature = "argos-translate")]
            TranslationEngine::ArgosTranslate => Box::new(argos::ArgosBackend::new(
                model_manager.clone(),
                settings.clone(),
            )),
            #[cfg(feature = "opus-onnx")]
            TranslationEngine::OpusOnnx => Box::new(opus_onnx::OpusOnnxBackend::new(
                model_manager.clone(),
                settings.clone(),
            )),
            TranslationEngine::Auto => {
                // Priority: argos-translate (if models ready) -> opus-onnx -> mock
                // Use a single expression that covers all feature combinations
                #[cfg(feature = "argos-translate")]
                if model_manager.is_translation_ready() {
                    Box::new(argos::ArgosBackend::new(
                        model_manager.clone(),
                        settings.clone(),
                    ))
                } else {
                    #[cfg(feature = "opus-onnx")]
                    {
                        Box::new(opus_onnx::OpusOnnxBackend::new(
                            model_manager.clone(),
                            settings.clone(),
                        ))
                    }
                    #[cfg(all(not(feature = "opus-onnx"), feature = "argos-translate"))]
                    {
                        Box::new(argos::ArgosBackend::new(
                            model_manager.clone(),
                            settings.clone(),
                        ))
                    }
                    #[cfg(all(not(feature = "argos-translate"), not(feature = "opus-onnx")))]
                    {
                        Box::new(mock_backend::MockBackend)
                    }
                }
            }
        }
    }

    pub fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        if text.trim().is_empty() {
            return Ok(String::new());
        }

        let settings = self.settings.read();
        let cache_key = format!("{}:{}:{}", from.code(), to.code(), text);

        if settings.cache_enabled {
            if let Some(cached) = self.cache.get(&cache_key) {
                debug!("Cache hit para: {} -> {}", from.code(), to.code());
                return Ok(cached);
            }
        }

        drop(settings);

        let result = self.primary.translate(text, from, to);

        match result {
            Ok(translated) => {
                if self.settings.read().cache_enabled {
                    self.cache.insert(cache_key, translated.clone());
                }
                Ok(translated)
            }
            Err(e) => {
                warn!("Error en backend principal {}: {}", self.primary.name(), e);

                if let Some(fallback) = &self.fallback {
                    info!("Intentando fallback: {}", fallback.name());
                    let result = fallback.translate(text, from, to);

                    match result {
                        Ok(translated) => {
                            if self.settings.read().cache_enabled {
                                self.cache.insert(cache_key, translated.clone());
                            }
                            Ok(translated)
                        }
                        Err(e2) => Err(anyhow::anyhow!(
                            "Ambos backends fallaron: primary={}, fallback={}",
                            e,
                            e2
                        )),
                    }
                } else {
                    Err(e)
                }
            }
        }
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
        *self.settings.write() = settings;
    }

    pub fn supported_pairs(&self) -> Vec<(Language, Language)> {
        let mut pairs = self.primary.supported_pairs();
        if let Some(fallback) = &self.fallback {
            for pair in fallback.supported_pairs() {
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
        pairs
    }

    pub fn is_ready(&self) -> bool {
        self.primary.is_ready()
            || self
                .fallback
                .as_ref()
                .map(|f| f.is_ready())
                .unwrap_or(false)
    }

    pub fn shutdown(&self) {
        self.primary.shutdown();
        if let Some(fallback) = &self.fallback {
            fallback.shutdown();
        }
    }
}

pub use cache::TranslationCache;
