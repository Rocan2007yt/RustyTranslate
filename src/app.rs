//! Estado principal de la aplicación y loop de eventos

use std::sync::Arc;
use std::time::Instant;

use egui::Context;
use parking_lot::{Mutex, RwLock};
use tracing::info;

use crate::generated::model_paths;
use crate::lang::{Language, LanguageDetector};
use crate::ocr::{OcrEngine, OcrFactory};
use crate::settings::{AppSettings, ModelManager};
use crate::translation::{TranslationCache, Translator};
use crate::ui::components::Toasts;
use crate::ui::{
    history_panel::HistoryPanel, ocr_panel::OcrPanel, settings_panel::SettingsPanel,
    translator_panel::TranslatorPanel, UiState,
};

/// Estado global compartido entre paneles
pub struct AppState {
    pub settings: Arc<RwLock<AppSettings>>,
    pub translator: Arc<Translator>,
    pub ocr_engine: Arc<dyn OcrEngine>,
    pub lang_detector: Arc<LanguageDetector>,
    pub translation_cache: Arc<TranslationCache>,
    pub model_manager: Arc<ModelManager>,
    pub ui_state: Arc<RwLock<UiState>>,
    pub toasts: Arc<Mutex<Toasts>>,
    pub history: Arc<RwLock<Vec<TranslationRecord>>>,
}

/// Registro de traducción para historial
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TranslationRecord {
    pub id: uuid::Uuid,
    pub timestamp: chrono::DateTime<chrono::Local>,
    pub source_lang: Language,
    pub target_lang: Language,
    pub source_text: String,
    pub translated_text: String,
    pub source_type: SourceType,
    pub duration_ms: u64,
}

/// Tipo de fuente del texto
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SourceType {
    Text,
    Image,
    Clipboard,
    Camera,
}

/// Aplicación principal
pub struct TraductorApp {
    state: AppState,
    last_frame_time: Instant,
    translator_panel: TranslatorPanel,
    ocr_panel: OcrPanel,
    settings_panel: SettingsPanel,
    history_panel: HistoryPanel,
}

impl TraductorApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let settings = AppSettings::load().unwrap_or_default();
        let settings = Arc::new(RwLock::new(settings));

        let lang_detector = Arc::new(LanguageDetector::new());
        let translation_cache = TranslationCache::new(1000);
        let model_manager = Arc::new(ModelManager::new(
            model_paths::TRANSLATION_MODELS_DIR.into(),
            model_paths::OCR_MODELS_DIR.into(),
        ));

        let translator = Arc::new(Translator::new(
            settings.read().translation.clone(),
            model_manager.clone(),
            translation_cache.clone(),
        ));

        let ocr_engine: Arc<dyn OcrEngine> = OcrFactory::create(settings.read().ocr.clone());

        let history = Arc::new(RwLock::new(Self::load_history()));

        let ui_state = Arc::new(RwLock::new(UiState::default()));
        let toasts = Arc::new(Mutex::new(
            crate::ui::components::Toasts::new()
                .with_anchor(crate::ui::components::Anchor::BottomRight)
                .with_margin(egui::Vec2::new(16.0, 16.0)),
        ));

        let state = AppState {
            settings,
            translator,
            ocr_engine,
            lang_detector,
            translation_cache,
            model_manager,
            ui_state,
            toasts,
            history,
        };

        let translator_panel = TranslatorPanel::new();
        let ocr_panel = OcrPanel::new();
        let settings_panel = SettingsPanel::new();
        let history_panel = HistoryPanel::new();

        info!("Aplicación inicializada correctamente");

        Self {
            state,
            last_frame_time: Instant::now(),
            translator_panel,
            ocr_panel,
            settings_panel,
            history_panel,
        }
    }

    fn history_path() -> std::path::PathBuf {
        AppSettings::data_dir()
            .unwrap_or_else(|_| std::path::PathBuf::from("RustyTranslate"))
            .join("history.msgpack")
    }

    fn load_history() -> Vec<TranslationRecord> {
        let history_path = Self::history_path();

        // Migración: historial de la época "TraductorRust" (data_local_dir)
        if !history_path.exists() {
            let legacy_path = dirs::data_local_dir()
                .unwrap_or_else(|| std::path::PathBuf::from("."))
                .join("TraductorRust")
                .join("history.msgpack");
            if legacy_path.exists() {
                if let Some(parent) = history_path.parent() {
                    std::fs::create_dir_all(parent).ok();
                }
                std::fs::copy(&legacy_path, &history_path).ok();
                info!("Historial migrado desde TraductorRust");
            }
        }

        if history_path.exists() {
            if let Ok(data) = std::fs::read(&history_path) {
                if let Ok(records) = rmp_serde::from_slice::<Vec<TranslationRecord>>(&data) {
                    info!("Historial cargado: {} registros", records.len());
                    return records;
                }
            }
        }
        Vec::new()
    }

    fn save_history(&self) {
        let history_path = Self::history_path();

        if let Some(parent) = history_path.parent() {
            std::fs::create_dir_all(parent).ok();
        }

        let records = self.state.history.read().clone();
        if let Ok(data) = rmp_serde::to_vec(&records) {
            std::fs::write(&history_path, data).ok();
        }
    }

    pub fn add_to_history(&self, record: TranslationRecord) {
        let mut history = self.state.history.write();
        history.insert(0, record);
        if history.len() > 1000 {
            history.truncate(1000);
        }
    }

    fn toast_success(&self, msg: &str) {
        self.state.toasts.lock().success(msg);
    }

    fn toast_error(&self, msg: &str) {
        self.state.toasts.lock().error(msg);
    }

    fn _toast_warning(&self, msg: &str) {
        self.state.toasts.lock().warning(msg);
    }

    fn toast_info(&self, msg: &str) {
        self.state.toasts.lock().info(msg);
    }
}

impl eframe::App for TraductorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let _dt = self.last_frame_time.elapsed().as_secs_f32();
        self.last_frame_time = Instant::now();

        self.state.toasts.lock().show(ctx);

        // Menú superior
        egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("📁 Archivo", |ui| {
                    if ui.button("📄 Nuevo").clicked() {
                        self.state.ui_state.write().clear_current_translation();
                        ui.close_menu();
                    }
                    if ui.button("📂 Abrir imagen...").clicked() {
                        self.state.ui_state.write().request_image_open = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("❌ Salir").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                ui.menu_button("✏️ Editar", |ui| {
                    if ui.button("🔄 Intercambiar idiomas").clicked() {
                        self.swap_languages();
                        ui.close_menu();
                    }
                });

                ui.menu_button("🔧 Herramientas", |ui| {
                    if ui.button("⚙️ Configuración...").clicked() {
                        self.state.ui_state.write().show_settings = true;
                        ui.close_menu();
                    }
                });

                ui.menu_button("❓ Ayuda", |ui| {
                    if ui.button("ℹ️ Acerca de").clicked() {
                        self.state.ui_state.write().show_about = true;
                        ui.close_menu();
                    }
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let model_manager = self.state.model_manager.clone();
                    let trans_ready = model_manager.is_translation_ready();
                    let ocr_ready = model_manager.is_ocr_ready();
                    let (color, text) = if trans_ready && ocr_ready {
                        (egui::Color32::GREEN, "✅ Modelos listos")
                    } else if trans_ready || ocr_ready {
                        (egui::Color32::YELLOW, "⚠️ Modelos parciales")
                    } else {
                        (egui::Color32::RED, "❌ Modelos faltantes")
                    };
                    ui.colored_label(color, text);
                });
            });
        });

        // Panel lateral
        egui::SidePanel::left("side_panel")
            .min_width(200.0)
            .max_width(280.0)
            .show(ctx, |ui| {
                let mut ui_state = self.state.ui_state.write();

                ui.heading("🌐 RustyTranslate");
                ui.separator();

                // Panel buttons - use indices to avoid borrow checker issues
                let panels = [
                    ("📝", "Traductor", 0),
                    ("📷", "OCR / Imagen", 1),
                    ("📜", "Historial", 2),
                ];

                let show_vals = [
                    ui_state.show_translator,
                    ui_state.show_ocr,
                    ui_state.show_history,
                ];

                for (icon, label, idx) in panels {
                    let mut visible = show_vals[idx];
                    let btn = egui::Button::new(
                        egui::RichText::new(format!("{}  {}", icon, label)).size(16.0),
                    )
                    .fill(if visible {
                        ui.style().visuals.selection.bg_fill
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .frame(true)
                    .min_size([180.0, 40.0].into());
                    if ui.add(btn).clicked() {
                        visible = !visible;
                        match idx {
                            0 => ui_state.show_translator = visible,
                            1 => ui_state.show_ocr = visible,
                            2 => ui_state.show_history = visible,
                            _ => {}
                        }
                    }
                }

                ui.separator();

                let settings = self.state.settings.read();
                ui.label("Idiomas:");
                ui.horizontal(|ui| {
                    self.language_combo(
                        ui,
                        "De:",
                        &mut settings.translation.source_lang.clone(),
                        true,
                    );
                    ui.add(egui::Label::new("→").selectable(false));
                    self.language_combo(
                        ui,
                        "A:",
                        &mut settings.translation.target_lang.clone(),
                        false,
                    );
                });

                ui.separator();

                ui.label("Acciones rápidas:");
                if ui.button("🔄 Intercambiar").clicked() {
                    self.swap_languages();
                }
                if ui.button("📋 Traducir portapapeles").clicked() {
                    self.translate_clipboard();
                }
                if ui.button("📷 Capturar pantalla").clicked() {
                    self.capture_screen();
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                    ui.separator();
                    ui.small(format!("v{}", env!("CARGO_PKG_VERSION")));
                    ui.hyperlink_to("GitHub", "https://github.com/Rocan2007yt/RustyTranslate");
                });
            });

        // Panel central
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut ui_state = self.state.ui_state.write();

            egui::TopBottomPanel::top("main_tabs").show_inside(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let tabs = [("📝 Traductor", 0), ("📷 OCR", 1), ("📜 Historial", 2)];
                    let show_vals = [
                        ui_state.show_translator,
                        ui_state.show_ocr,
                        ui_state.show_history,
                    ];
                    for (label, idx) in tabs {
                        let mut active = show_vals[idx];
                        let response = ui.selectable_label(active, label);
                        if response.clicked() {
                            active = !active;
                            match idx {
                                0 => ui_state.show_translator = active,
                                1 => ui_state.show_ocr = active,
                                2 => ui_state.show_history = active,
                                _ => {}
                            }
                        }
                    }
                });
            });

            if ui_state.show_translator {
                self.translator_panel.show(ui, &self.state);
            }

            if ui_state.show_ocr {
                self.ocr_panel.show(ui, &self.state);
            }

            if ui_state.show_history {
                self.history_panel.show(ui, &self.state);
            }

            if ui_state.show_settings {
                self.settings_panel
                    .show(ui, &self.state, &mut ui_state.show_settings);
            }

            if ui_state.show_about {
                self.show_about_dialog(ui, &mut ui_state.show_about);
            }

            if ui_state.request_image_open {
                self.handle_image_open_dialog(ui);
                ui_state.request_image_open = false;
            }
        });

        // Guardar configuración si cambió
        if self.state.ui_state.read().settings_changed {
            self.state.settings.write().save().ok();
            self.state.ui_state.write().settings_changed = false;
        }

        if self.state.ui_state.read().needs_repaint {
            ctx.request_repaint();
            self.state.ui_state.write().needs_repaint = false;
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        info!("Cerrando aplicación...");
        self.save_history();
        self.state.settings.write().save().ok();
        self.state.translator.shutdown();
        info!("Aplicación cerrada correctamente");
    }

    fn auto_save_interval(&self) -> std::time::Duration {
        std::time::Duration::from_secs(30)
    }
}

impl TraductorApp {
    fn language_combo(&self, ui: &mut egui::Ui, label: &str, lang: &mut Language, is_source: bool) {
        ui.label(label);
        egui::ComboBox::from_id_salt(format!(
            "lang_combo_{}",
            if is_source { "src" } else { "tgt" }
        ))
        .selected_text(format!("{} {}", lang.flag(), lang.name()))
        .show_ui(ui, |ui| {
            for lang_option in Language::common() {
                ui.selectable_value(
                    lang,
                    lang_option,
                    format!("{} {}", lang_option.flag(), lang_option.name()),
                );
            }
        });
    }

    fn swap_languages(&self) {
        let mut settings = self.state.settings.write();
        let source = settings.translation.source_lang;
        let target = settings.translation.target_lang;
        settings.translation.source_lang = target;
        settings.translation.target_lang = source;
        settings.save().ok();
        self.state.ui_state.write().needs_repaint = true;
        self.toast_success("Idiomas intercambiados");
    }

    #[cfg(target_os = "android")]
    fn translate_clipboard(&self) {
        self.toast_info("El portapapeles no está disponible en Android en esta versión");
    }

    #[cfg(not(target_os = "android"))]
    fn translate_clipboard(&self) {
        let mut clipboard = match arboard::Clipboard::new() {
            Ok(c) => c,
            Err(e) => {
                self.toast_error(&format!("Error accediendo al portapapeles: {}", e));
                return;
            }
        };

        if let Ok(text) = clipboard.get_text() {
            if !text.trim().is_empty() {
                let settings = self.state.settings.read();
                let source_lang = settings.translation.source_lang;
                let target_lang = settings.translation.target_lang;
                drop(settings);

                let source_lang = if source_lang == Language::Auto {
                    self.state
                        .lang_detector
                        .detect(&text)
                        .unwrap_or(Language::English)
                } else {
                    source_lang
                };

                let translator = self.state.translator.clone();
                let history = self.state.history.clone();
                let ui_state = self.state.ui_state.clone();

                std::thread::spawn(move || {
                    let start = Instant::now();
                    if let Ok(translated) = translator.translate(&text, source_lang, target_lang) {
                        let duration = start.elapsed().as_millis() as u64;
                        let record = TranslationRecord {
                            id: uuid::Uuid::new_v4(),
                            timestamp: chrono::Local::now(),
                            source_lang,
                            target_lang,
                            source_text: text.clone(),
                            translated_text: translated.clone(),
                            source_type: SourceType::Clipboard,
                            duration_ms: duration,
                        };
                        history.write().insert(0, record);
                        ui_state.write().last_translation = Some((text, translated));
                        ui_state.write().needs_repaint = true;
                    }
                });
            }
        }
    }

    fn capture_screen(&self) {
        self.toast_info("Captura de pantalla: usar Win+Shift+S (Windows) o Cmd+Shift+4 (Mac)");
    }

    #[cfg(target_os = "android")]
    fn handle_image_open_dialog(&self, _ui: &mut egui::Ui) {
        self.toast_info("Abrir imágenes no está disponible en Android en esta versión");
    }

    #[cfg(not(target_os = "android"))]
    fn handle_image_open_dialog(&self, _ui: &mut egui::Ui) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter(
                "Imágenes",
                &["png", "jpg", "jpeg", "bmp", "tiff", "webp", "gif"],
            )
            .pick_file()
        {
            if let Ok(img) = image::open(&path) {
                let rgba = img.to_rgba8();
                self.process_ocr_image(rgba);
            }
        }
    }

    fn process_ocr_image(&self, img: image::RgbaImage) {
        let ocr_engine = self.state.ocr_engine.clone();
        let translator = self.state.translator.clone();
        let lang_detector = self.state.lang_detector.clone();
        let history = self.state.history.clone();
        let ui_state = self.state.ui_state.clone();
        let settings = self.state.settings.read().clone();

        std::thread::spawn(move || {
            let start = Instant::now();
            if let Ok(result) = ocr_engine.recognize(&img) {
                if !result.text.trim().is_empty() {
                    ui_state.write().ocr_result = Some(result.text.clone());

                    let source_lang = if settings.translation.source_lang == Language::Auto {
                        lang_detector
                            .detect(&result.text)
                            .unwrap_or(Language::English)
                    } else {
                        settings.translation.source_lang
                    };
                    let target_lang = settings.translation.target_lang;

                    if let Ok(translated) =
                        translator.translate(&result.text, source_lang, target_lang)
                    {
                        let record = TranslationRecord {
                            id: uuid::Uuid::new_v4(),
                            timestamp: chrono::Local::now(),
                            source_lang,
                            target_lang,
                            source_text: result.text.clone(),
                            translated_text: translated.clone(),
                            source_type: SourceType::Image,
                            duration_ms: start.elapsed().as_millis() as u64,
                        };
                        history.write().insert(0, record);
                        ui_state.write().last_ocr_result =
                            Some((result.text, translated, source_lang, target_lang));
                        ui_state.write().needs_repaint = true;
                    }
                }
            }
        });
    }

    fn show_about_dialog(&self, ui: &mut egui::Ui, open: &mut bool) {
        egui::Window::new("ℹ️ Acerca de RustyTranslate")
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ui.ctx(), |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.heading("🌐 RustyTranslate");
                    ui.label(format!("Versión {}", env!("CARGO_PKG_VERSION")));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(8.0);
                    ui.label("Traductor nativo offline con OCR integrado");
                    ui.label("Construido con ❤️ en Rust");
                    ui.add_space(8.0);
                    ui.label("Tecnologías:");
                    ui.label("• egui - GUI inmediata nativa");
                    ui.label("• sherpa-onnx - OCR PP-OCRv4");
                    ui.label("• argos-translate - Traducción offline");
                    ui.label("• lingua-rs - Detección de idioma");
                    ui.add_space(16.0);
                    if ui.button("Cerrar").clicked() {
                        *open = false;
                    }
                });
            });
    }
}
