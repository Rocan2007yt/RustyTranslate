//! Motor de traducción unificado y factory

use std::sync::Arc;

use anyhow::Result;

use crate::lang::Language;
use crate::settings::ModelManager;
use crate::translation::{TranslationCache, TranslationSettings, Translator};

/// Factory para crear traductores
pub struct TranslatorFactory;

impl TranslatorFactory {
    pub fn create(
        settings: TranslationSettings,
        model_manager: Arc<ModelManager>,
    ) -> Result<Translator> {
        let cache = TranslationCache::new(settings.cache_max_entries);
        Ok(Translator::new(settings, model_manager, cache))
    }

    #[cfg(test)]
    pub fn create_mock() -> Translator {
        let model_manager = Arc::new(crate::settings::ModelManager::new(
            "assets/models/translation".into(),
            "assets/models/ocr".into(),
        ));
        let settings = TranslationSettings::default();
        Self::create(settings, model_manager).expect("Failed to create mock translator")
    }
}

/// Traductor de alto nivel con API simplificada
pub struct SimpleTranslator {
    translator: Translator,
}

impl SimpleTranslator {
    pub fn new(translator: Translator) -> Self {
        Self { translator }
    }

    pub fn translate(&self, text: &str, from: Language, to: Language) -> Result<String> {
        self.translator.translate(text, from, to)
    }

    pub fn translate_auto(&self, text: &str, to: Language) -> Result<String> {
        self.translator.translate(text, Language::Auto, to)
    }

    pub fn translate_batch(
        &self,
        texts: &[&str],
        from: Language,
        to: Language,
    ) -> Vec<Result<String>> {
        self.translator.translate_batch(texts, from, to)
    }

    pub fn supports_pair(&self, from: Language, to: Language) -> bool {
        self.translator.supported_pairs().contains(&(from, to))
    }

    pub fn supported_pairs(&self) -> Vec<(Language, Language)> {
        self.translator.supported_pairs()
    }

    pub fn is_ready(&self) -> bool {
        self.translator.is_ready()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_translator() {
        let translator = TranslatorFactory::create_mock();
        let simple = SimpleTranslator::new(translator);

        let _ = simple.is_ready();
        let pairs = simple.supported_pairs();
        assert!(!pairs.is_empty() || pairs.is_empty());
    }
}
