//! Configuración persistente de la aplicación

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use directories::ProjectDirs;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::lang::Language;
use crate::translation::TranslationEngine;

/// Configuración principal de la aplicación
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub translation: TranslationSettings,
    pub ocr: OcrSettings,
    pub ui: UiSettings,
    pub hotkeys: HotkeySettings,
    pub advanced: AdvancedSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            translation: TranslationSettings::default(),
            ocr: OcrSettings::default(),
            ui: UiSettings::default(),
            hotkeys: HotkeySettings::default(),
            advanced: AdvancedSettings::default(),
        }
    }
}

impl AppSettings {
    pub fn load() -> Result<Self> {
        let config_dir = Self::config_dir()?;
        let config_path = config_dir.join("settings.json");

        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let settings: AppSettings = serde_json::from_str(&content)?;
            info!("Configuración cargada desde {}", config_path.display());
            Ok(settings)
        } else {
            info!("No se encontró configuración, usando valores por defecto");
            Ok(Self::default())
        }
    }

    pub fn save(&self) -> Result<()> {
        let config_dir = Self::config_dir()?;
        std::fs::create_dir_all(&config_dir)?;
        let config_path = config_dir.join("settings.json");

        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&config_path, content)?;
        debug!("Configuración guardada en {}", config_path.display());
        Ok(())
    }

    fn project_dirs() -> Result<ProjectDirs> {
        ProjectDirs::from("com", "rustytranslate", "RustyTranslate")
            .ok_or_else(|| anyhow::anyhow!("No se pudieron determinar los directorios del proyecto"))
    }

    fn legacy_project_dirs() -> Option<ProjectDirs> {
        // Nombre anterior a RustyTranslate: se migra en el primer arranque
        ProjectDirs::from("com", "traductor-rust", "TraductorRust")
    }

    /// Copia recursivamente los ficheros que falten en `dst` desde `src`
    /// (migración TraductorRust -> RustyTranslate, idempotente).
    fn migrate_legacy_dir(dst: &std::path::Path, src: &std::path::Path) {
        if !src.is_dir() {
            return;
        }
        if std::fs::create_dir_all(dst).is_err() {
            return;
        }
        if let Ok(entries) = std::fs::read_dir(src) {
            for entry in entries.flatten() {
                let from = entry.path();
                let to = dst.join(entry.file_name());
                if from.is_dir() {
                    Self::migrate_legacy_dir(&to, &from);
                } else if !to.exists() {
                    std::fs::copy(&from, &to).ok();
                }
            }
        }
    }

    fn config_dir() -> Result<PathBuf> {
        let proj_dirs = Self::project_dirs()?;
        let new_dir = proj_dirs.config_dir().to_path_buf();
        if let Some(legacy) = Self::legacy_project_dirs() {
            Self::migrate_legacy_dir(&new_dir, legacy.config_dir());
        }
        Ok(new_dir)
    }

    pub fn data_dir() -> Result<PathBuf> {
        let proj_dirs = Self::project_dirs()?;
        let new_dir = proj_dirs.data_dir().to_path_buf();
        if let Some(legacy) = Self::legacy_project_dirs() {
            Self::migrate_legacy_dir(&new_dir, legacy.data_dir());
        }
        Ok(new_dir)
    }

    pub fn cache_dir() -> Result<PathBuf> {
        let proj_dirs = Self::project_dirs()?;
        let new_dir = proj_dirs.cache_dir().to_path_buf();
        if let Some(legacy) = Self::legacy_project_dirs() {
            Self::migrate_legacy_dir(&new_dir, legacy.cache_dir());
        }
        Ok(new_dir)
    }
}

/// Configuración de traducción
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationSettings {
    pub source_lang: Language,
    pub target_lang: Language,
    pub engine: TranslationEngine,
    pub auto_detect: bool,
    pub cache_enabled: bool,
    pub cache_max_entries: usize,
    #[serde(with = "duration_serde")]
    pub timeout: std::time::Duration,
    pub beam_size: usize,
    pub max_length: usize,
    pub num_threads: usize,
}

impl Default for TranslationSettings {
    fn default() -> Self {
        Self {
            source_lang: Language::Auto,
            target_lang: Language::English,
            engine: TranslationEngine::Auto,
            auto_detect: true,
            cache_enabled: true,
            cache_max_entries: 1000,
            timeout: std::time::Duration::from_secs(30),
            beam_size: 5,
            max_length: 512,
            num_threads: 4,
        }
    }
}

/// Configuración OCR
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrSettings {
    pub engine: OcrEngineType,
    pub detection_threshold: f32,
    pub recognition_threshold: f32,
    pub max_image_dimension: u32,
    pub use_gpu: bool,
    pub num_threads: usize,
    pub language: Option<String>,
}

impl Default for OcrSettings {
    fn default() -> Self {
        Self {
            engine: OcrEngineType::SherpaOnnx,
            detection_threshold: 0.3,
            recognition_threshold: 0.7,
            max_image_dimension: 3200,
            use_gpu: true,
            num_threads: 4,
            language: None,
        }
    }
}

/// Tipo de motor OCR
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OcrEngineType {
    SherpaOnnx,
    Tesseract,
}

/// Configuración de UI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSettings {
    pub theme: Theme,
    pub language: String,
    pub font_size: f32,
    pub show_toolbar: bool,
    pub show_statusbar: bool,
    pub animations: bool,
    pub compact_mode: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            language: "es".to_string(),
            font_size: 14.0,
            show_toolbar: true,
            show_statusbar: true,
            animations: true,
            compact_mode: false,
        }
    }
}

/// Tema de la aplicación
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Configuración de atajos globales
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeySettings {
    pub translate_clipboard: String,
    pub ocr_clipboard: String,
    pub capture_screen: String,
    pub toggle_window: String,
    pub swap_languages: String,
    pub enabled: bool,
}

impl Default for HotkeySettings {
    fn default() -> Self {
        Self {
            translate_clipboard: "Ctrl+Shift+T".to_string(),
            ocr_clipboard: "Ctrl+Shift+O".to_string(),
            capture_screen: "Ctrl+Shift+S".to_string(),
            toggle_window: "Ctrl+Shift+W".to_string(),
            swap_languages: "Ctrl+Shift+L".to_string(),
            enabled: true,
        }
    }
}

/// Configuración avanzada
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedSettings {
    pub check_updates: bool,
    pub telemetry: bool,
    pub log_level: String,
    pub max_history_entries: usize,
    #[serde(with = "duration_serde")]
    pub auto_save_interval: std::time::Duration,
    pub model_auto_update: bool,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            check_updates: true,
            telemetry: false,
            log_level: "info".to_string(),
            max_history_entries: 1000,
            auto_save_interval: std::time::Duration::from_secs(30),
            model_auto_update: false,
        }
    }
}

mod duration_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::Duration;

    pub fn serialize<S>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        duration.as_secs().serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Duration, D::Error>
    where
        D: Deserializer<'de>,
    {
        let secs = u64::deserialize(deserializer)?;
        Ok(Duration::from_secs(secs))
    }
}

/// Gestor de modelos
pub struct ModelManager {
    translation_models_dir: PathBuf,
    ocr_models_dir: PathBuf,
    available_translation_models: Vec<TranslationModel>,
    available_ocr_models: Vec<OcrModel>,
    status: Arc<parking_lot::RwLock<ModelStatus>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationModel {
    pub from_lang: String,
    pub to_lang: String,
    pub filename: String,
    pub size_bytes: u64,
    pub version: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrModel {
    pub name: String,
    pub filename: String,
    pub size_bytes: u64,
    pub version: String,
    pub installed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ModelStatus {
    pub translation_ready: bool,
    pub ocr_ready: bool,
    pub downloading: bool,
    pub download_progress: f32,
    pub error: Option<String>,
}

impl ModelManager {
    pub fn new(translation_models_dir: PathBuf, ocr_models_dir: PathBuf) -> Self {
        let mut manager = Self {
            translation_models_dir,
            ocr_models_dir,
            available_translation_models: Vec::new(),
            available_ocr_models: Vec::new(),
            status: Arc::new(parking_lot::RwLock::new(ModelStatus::default())),
        };
        manager.scan_models();
        manager
    }

    fn scan_models(&mut self) {
        if let Ok(entries) = std::fs::read_dir(&self.translation_models_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".argosmodel") {
                        if let Some(model) = self.parse_argos_filename(name) {
                            self.available_translation_models.push(model);
                        }
                    }
                }
            }
        }

        if let Ok(entries) = std::fs::read_dir(&self.ocr_models_dir) {
            for entry in entries.flatten() {
                if let Some(name) = entry.file_name().to_str() {
                    if name.ends_with(".onnx") || name.ends_with(".txt") {
                        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                        self.available_ocr_models.push(OcrModel {
                            name: name.to_string(),
                            filename: name.to_string(),
                            size_bytes: size,
                            version: "1.0".to_string(),
                            installed: true,
                        });
                    }
                }
            }
        }

        self.update_status();
    }

    fn parse_argos_filename(&self, filename: &str) -> Option<TranslationModel> {
        let name = filename.strip_suffix(".argosmodel")?;
        let parts: Vec<&str> = name.split('-').collect();
        if parts.len() != 2 { return None; }
        let lang_pair = parts[1];
        let langs: Vec<&str> = lang_pair.split('_').collect();
        if langs.len() != 2 { return None; }

        let size = std::fs::metadata(self.translation_models_dir.join(filename))
            .map(|m| m.len()).unwrap_or(0);

        Some(TranslationModel {
            from_lang: langs[0].to_string(),
            to_lang: langs[1].to_string(),
            filename: filename.to_string(),
            size_bytes: size,
            version: "1.1".to_string(),
            installed: true,
        })
    }

    fn update_status(&self) {
        let mut status = self.status.write();
        status.translation_ready = !self.available_translation_models.is_empty();
        status.ocr_ready = self.available_ocr_models.iter().any(|m| m.filename.contains("det"))
            && self.available_ocr_models.iter().any(|m| m.filename.contains("rec"))
            && self.available_ocr_models.iter().any(|m| m.filename.contains("keys"));
    }

    pub fn is_translation_ready(&self) -> bool {
        self.status.read().translation_ready
    }

    pub fn is_ocr_ready(&self) -> bool {
        self.status.read().ocr_ready
    }

    pub fn status(&self) -> ModelStatus {
        self.status.read().clone()
    }

    pub fn translation_models(&self) -> &[TranslationModel] {
        &self.available_translation_models
    }

    pub fn ocr_models(&self) -> &[OcrModel] {
        &self.available_ocr_models
    }

    pub fn get_translation_model_path(&self, from: &str, to: &str) -> Option<PathBuf> {
        let filename = format!("translate-{}_{}-1_1.argosmodel", from, to);
        let path = self.translation_models_dir.join(&filename);
        if path.exists() { Some(path) } else { None }
    }

    pub fn find_model_path(&self, filename: &str) -> Option<PathBuf> {
        let path = self.translation_models_dir.join(filename);
        if path.exists() { Some(path) } else { None }
    }

    pub fn get_ocr_model_path(&self, name: &str) -> Option<PathBuf> {
        let path = self.ocr_models_dir.join(name);
        if path.exists() { Some(path) } else { None }
    }
}