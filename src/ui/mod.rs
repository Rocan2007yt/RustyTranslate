//! Módulos de interfaz de usuario

pub mod components;
pub(crate) mod desktop;
pub mod history_panel;
pub(crate) mod mobile;
pub mod mobile_input;
pub mod models_panel;
pub mod ocr_panel;
pub mod settings_panel;
pub mod translator_panel;

use crate::lang::Language;

/// Estado de UI compartido
#[derive(Clone)]
pub struct UiState {
    // Paneles visibles
    pub show_translator: bool,
    pub show_ocr: bool,
    pub show_history: bool,
    pub show_settings: bool,
    pub show_about: bool,

    // Toolbar y statusbar
    pub show_toolbar: bool,
    pub show_statusbar: bool,

    // Estado de traducción actual
    pub source_text: String,
    pub translated_text: String,
    pub source_lang: Language,
    pub target_lang: Language,
    pub auto_detect: bool,

    // Estado OCR
    pub ocr_image: Option<egui::TextureHandle>,
    pub ocr_result: Option<String>,
    pub last_ocr_result: Option<(String, String, Language, Language)>,

    // Historial
    pub history_filter: String,
    pub selected_history_index: Option<usize>,

    // Configuración
    pub settings_changed: bool,
    pub engines_changed: bool,
    pub history_changed: bool,
    pub needs_repaint: bool,

    // Diálogos
    pub request_image_open: bool,

    // Última traducción (para copiar)
    pub last_translation: Option<(String, String)>,

    // Tema
    pub theme: crate::settings::Theme,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            show_translator: true,
            show_ocr: true,
            show_history: true,
            show_settings: false,
            show_about: false,
            show_toolbar: true,
            show_statusbar: true,
            source_text: String::new(),
            translated_text: String::new(),
            source_lang: Language::Auto,
            target_lang: Language::English,
            auto_detect: true,
            ocr_image: None,
            ocr_result: None,
            last_ocr_result: None,
            history_filter: String::new(),
            selected_history_index: None,
            settings_changed: false,
            engines_changed: false,
            history_changed: false,
            needs_repaint: false,
            request_image_open: false,
            last_translation: None,
            theme: crate::settings::Theme::System,
        }
    }
}

impl UiState {
    pub fn clear_current_translation(&mut self) {
        self.source_text.clear();
        self.translated_text.clear();
        self.last_translation = None;
    }
}
