//! Módulo de idiomas y detección

use lingua::{Language as LinguaLanguage, LanguageDetectorBuilder};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Idiomas soportados con códigos ISO 639-1
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Auto,
    Spanish,
    English,
    French,
    German,
    Italian,
    Portuguese,
    Chinese,
    Japanese,
    Korean,
    Russian,
    Arabic,
    Dutch,
    Polish,
    Turkish,
    Greek,
    Hebrew,
    Swedish,
    Danish,
    NorwegianBokmal,
    Finnish,
    Czech,
    Hungarian,
    Romanian,
    Ukrainian,
    Hindi,
    Thai,
    Vietnamese,
    Indonesian,
    Malay,
    Other,
}

impl Language {
    pub fn code(&self) -> &'static str {
        match self {
            Language::Auto => "auto",
            Language::Spanish => "es",
            Language::English => "en",
            Language::French => "fr",
            Language::German => "de",
            Language::Italian => "it",
            Language::Portuguese => "pt",
            Language::Chinese => "zh",
            Language::Japanese => "ja",
            Language::Korean => "ko",
            Language::Russian => "ru",
            Language::Arabic => "ar",
            Language::Dutch => "nl",
            Language::Polish => "pl",
            Language::Turkish => "tr",
            Language::Greek => "el",
            Language::Hebrew => "he",
            Language::Swedish => "sv",
            Language::Danish => "da",
            Language::NorwegianBokmal => "no",
            Language::Finnish => "fi",
            Language::Czech => "cs",
            Language::Hungarian => "hu",
            Language::Romanian => "ro",
            Language::Ukrainian => "uk",
            Language::Hindi => "hi",
            Language::Thai => "th",
            Language::Vietnamese => "vi",
            Language::Indonesian => "id",
            Language::Malay => "ms",
            Language::Other => "xx",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Language::Auto => "Auto-detectar",
            Language::Spanish => "Español",
            Language::English => "English",
            Language::French => "Français",
            Language::German => "Deutsch",
            Language::Italian => "Italiano",
            Language::Portuguese => "Português",
            Language::Chinese => "中文",
            Language::Japanese => "日本語",
            Language::Korean => "한국어",
            Language::Russian => "Русский",
            Language::Arabic => "العربية",
            Language::Dutch => "Nederlands",
            Language::Polish => "Polski",
            Language::Turkish => "Türkçe",
            Language::Greek => "Ελληνικά",
            Language::Hebrew => "עברית",
            Language::Swedish => "Svenska",
            Language::Danish => "Dansk",
            Language::NorwegianBokmal => "Norsk",
            Language::Finnish => "Suomi",
            Language::Czech => "Čeština",
            Language::Hungarian => "Magyar",
            Language::Romanian => "Română",
            Language::Ukrainian => "Українська",
            Language::Hindi => "हिन्दी",
            Language::Thai => "ไทย",
            Language::Vietnamese => "Tiếng Việt",
            Language::Indonesian => "Bahasa Indonesia",
            Language::Malay => "Bahasa Melayu",
            Language::Other => "Otro",
        }
    }

    pub fn flag(&self) -> &'static str {
        match self {
            Language::Auto => "🌐",
            Language::Spanish => "🇪🇸",
            Language::English => "🇺🇸",
            Language::French => "🇫🇷",
            Language::German => "🇩🇪",
            Language::Italian => "🇮🇹",
            Language::Portuguese => "🇵🇹",
            Language::Chinese => "🇨🇳",
            Language::Japanese => "🇯🇵",
            Language::Korean => "🇰🇷",
            Language::Russian => "🇷🇺",
            Language::Arabic => "🇸🇦",
            Language::Dutch => "🇳🇱",
            Language::Polish => "🇵🇱",
            Language::Turkish => "🇹🇷",
            Language::Greek => "🇬🇷",
            Language::Hebrew => "🇮🇱",
            Language::Swedish => "🇸🇪",
            Language::Danish => "🇩🇰",
            Language::NorwegianBokmal => "🇳🇴",
            Language::Finnish => "🇫🇮",
            Language::Czech => "🇨🇿",
            Language::Hungarian => "🇭🇺",
            Language::Romanian => "🇷🇴",
            Language::Ukrainian => "🇺🇦",
            Language::Hindi => "🇮🇳",
            Language::Thai => "🇹🇭",
            Language::Vietnamese => "🇻🇳",
            Language::Indonesian => "🇮🇩",
            Language::Malay => "🇲🇾",
            Language::Other => "🏳️",
        }
    }

    pub fn common() -> Vec<Language> {
        vec![
            Language::Auto,
            Language::Spanish,
            Language::English,
            Language::French,
            Language::German,
            Language::Italian,
            Language::Portuguese,
            Language::Chinese,
            Language::Japanese,
            Language::Korean,
            Language::Russian,
            Language::Arabic,
            Language::Dutch,
            Language::Polish,
            Language::Turkish,
        ]
    }

    pub fn to_lingua(&self) -> Option<LinguaLanguage> {
        Some(match self {
            Language::Spanish => LinguaLanguage::Spanish,
            Language::English => LinguaLanguage::English,
            Language::French => LinguaLanguage::French,
            Language::German => LinguaLanguage::German,
            Language::Italian => LinguaLanguage::Italian,
            Language::Portuguese => LinguaLanguage::Portuguese,
            Language::Chinese => LinguaLanguage::Chinese,
            Language::Japanese => LinguaLanguage::Japanese,
            Language::Korean => LinguaLanguage::Korean,
            Language::Russian => LinguaLanguage::Russian,
            Language::Arabic => LinguaLanguage::Arabic,
            Language::Dutch => LinguaLanguage::Dutch,
            Language::Polish => LinguaLanguage::Polish,
            Language::Turkish => LinguaLanguage::Turkish,
            Language::Greek => LinguaLanguage::Greek,
            Language::Hebrew => LinguaLanguage::Hebrew,
            Language::Swedish => LinguaLanguage::Swedish,
            Language::Danish => LinguaLanguage::Danish,
            Language::NorwegianBokmal => LinguaLanguage::Bokmal,
            Language::Finnish => LinguaLanguage::Finnish,
            Language::Czech => LinguaLanguage::Czech,
            Language::Hungarian => LinguaLanguage::Hungarian,
            Language::Romanian => LinguaLanguage::Romanian,
            Language::Ukrainian => LinguaLanguage::Ukrainian,
            Language::Hindi => LinguaLanguage::Hindi,
            Language::Thai => LinguaLanguage::Thai,
            Language::Vietnamese => LinguaLanguage::Vietnamese,
            Language::Indonesian => LinguaLanguage::Indonesian,
            Language::Malay => LinguaLanguage::Malay,
            _ => return None,
        })
    }

    pub fn from_code(code: &str) -> Self {
        match code.to_lowercase().as_str() {
            "auto" => Language::Auto,
            "es" => Language::Spanish,
            "en" => Language::English,
            "fr" => Language::French,
            "de" => Language::German,
            "it" => Language::Italian,
            "pt" => Language::Portuguese,
            "zh" => Language::Chinese,
            "ja" => Language::Japanese,
            "ko" => Language::Korean,
            "ru" => Language::Russian,
            "ar" => Language::Arabic,
            "nl" => Language::Dutch,
            "pl" => Language::Polish,
            "tr" => Language::Turkish,
            "el" => Language::Greek,
            "he" => Language::Hebrew,
            "sv" => Language::Swedish,
            "da" => Language::Danish,
            "no" => Language::NorwegianBokmal,
            "fi" => Language::Finnish,
            "cs" => Language::Czech,
            "hu" => Language::Hungarian,
            "ro" => Language::Romanian,
            "uk" => Language::Ukrainian,
            "hi" => Language::Hindi,
            "th" => Language::Thai,
            "vi" => Language::Vietnamese,
            "id" => Language::Indonesian,
            "ms" => Language::Malay,
            _ => Language::Other,
        }
    }
}

impl fmt::Display for Language {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.flag(), self.name())
    }
}

impl FromStr for Language {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(Language::from_code(s))
    }
}

/// Detector de idioma usando lingua-rs
pub struct LanguageDetector {
    detector: lingua::LanguageDetector,
}

impl LanguageDetector {
    pub fn new() -> Self {
        let detector = LanguageDetectorBuilder::from_languages(&[
            LinguaLanguage::Spanish,
            LinguaLanguage::English,
            LinguaLanguage::French,
            LinguaLanguage::German,
            LinguaLanguage::Italian,
            LinguaLanguage::Portuguese,
            LinguaLanguage::Chinese,
            LinguaLanguage::Japanese,
            LinguaLanguage::Korean,
            LinguaLanguage::Russian,
            LinguaLanguage::Arabic,
            LinguaLanguage::Dutch,
            LinguaLanguage::Polish,
            LinguaLanguage::Turkish,
            LinguaLanguage::Greek,
            LinguaLanguage::Hebrew,
            LinguaLanguage::Swedish,
            LinguaLanguage::Danish,
            LinguaLanguage::Bokmal,
            LinguaLanguage::Finnish,
            LinguaLanguage::Czech,
            LinguaLanguage::Hungarian,
            LinguaLanguage::Romanian,
            LinguaLanguage::Ukrainian,
            LinguaLanguage::Hindi,
            LinguaLanguage::Thai,
            LinguaLanguage::Vietnamese,
            LinguaLanguage::Indonesian,
            LinguaLanguage::Malay,
        ])
        .build();

        Self { detector }
    }

    pub fn detect(&self, text: &str) -> Option<Language> {
        if text.trim().len() < 3 {
            return None;
        }

        self.detector
            .detect_language_of(text)
            .and_then(Self::lingua_to_language)
    }

    pub fn detect_with_confidence(&self, text: &str) -> Option<(Language, f64)> {
        if text.trim().len() < 3 {
            return None;
        }

        let mut best: Option<(Language, f64)> = None;
        for (lingua_lang, conf) in self.detector.compute_language_confidence_values(text) {
            if let Some(lang) = Self::lingua_to_language(lingua_lang) {
                if best.is_none() || conf > best.unwrap().1 {
                    best = Some((lang, conf));
                }
            }
        }
        best
    }

    fn lingua_to_language(lingua_lang: LinguaLanguage) -> Option<Language> {
        Some(match lingua_lang {
            LinguaLanguage::Spanish => Language::Spanish,
            LinguaLanguage::English => Language::English,
            LinguaLanguage::French => Language::French,
            LinguaLanguage::German => Language::German,
            LinguaLanguage::Italian => Language::Italian,
            LinguaLanguage::Portuguese => Language::Portuguese,
            LinguaLanguage::Chinese => Language::Chinese,
            LinguaLanguage::Japanese => Language::Japanese,
            LinguaLanguage::Korean => Language::Korean,
            LinguaLanguage::Russian => Language::Russian,
            LinguaLanguage::Arabic => Language::Arabic,
            LinguaLanguage::Dutch => Language::Dutch,
            LinguaLanguage::Polish => Language::Polish,
            LinguaLanguage::Turkish => Language::Turkish,
            LinguaLanguage::Greek => Language::Greek,
            LinguaLanguage::Hebrew => Language::Hebrew,
            LinguaLanguage::Swedish => Language::Swedish,
            LinguaLanguage::Danish => Language::Danish,
            LinguaLanguage::Bokmal => Language::NorwegianBokmal,
            LinguaLanguage::Finnish => Language::Finnish,
            LinguaLanguage::Czech => Language::Czech,
            LinguaLanguage::Hungarian => Language::Hungarian,
            LinguaLanguage::Romanian => Language::Romanian,
            LinguaLanguage::Ukrainian => Language::Ukrainian,
            LinguaLanguage::Hindi => Language::Hindi,
            LinguaLanguage::Thai => Language::Thai,
            LinguaLanguage::Vietnamese => Language::Vietnamese,
            LinguaLanguage::Indonesian => Language::Indonesian,
            LinguaLanguage::Malay => Language::Malay,
            _ => return None,
        })
    }
}

impl Default for LanguageDetector {
    fn default() -> Self {
        Self::new()
    }
}
