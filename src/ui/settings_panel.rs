//! Panel de configuración

use crate::app::AppState;
use crate::lang::Language;
use crate::settings::{AppSettings, OcrEngineType, Theme};
use crate::translation::TranslationEngine;
use egui::Ui;

pub struct SettingsPanel {
    temp_settings: AppSettings,
    was_open: bool,
}

impl SettingsPanel {
    pub fn new() -> Self {
        Self {
            temp_settings: AppSettings::default(),
            was_open: false,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState, open: &mut bool) {
        if !*open {
            return;
        }

        if !self.was_open {
            self.temp_settings = state.settings.read().clone();
        }
        let mut is_open = *open;
        let mut close_requested = false;
        egui::Window::new("⚙️ Configuración")
            .open(&mut is_open)
            .resizable(true)
            .default_width(500.0)
            .show(ui.ctx(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Traducción
                    ui.heading("🌐 Traducción");
                    ui.separator();

                    ui.label("Motor:");
                    egui::ComboBox::from_id_salt("translation_engine")
                        .selected_text(self.temp_settings.translation.engine.name())
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.temp_settings.translation.engine,
                                TranslationEngine::Auto,
                                "Automático",
                            );
                            #[cfg(feature = "argos-translate")]
                            ui.selectable_value(
                                &mut self.temp_settings.translation.engine,
                                TranslationEngine::ArgosTranslate,
                                "Argos Translate",
                            );
                            #[cfg(feature = "opus-onnx")]
                            ui.selectable_value(
                                &mut self.temp_settings.translation.engine,
                                TranslationEngine::OpusOnnx,
                                "OPUS-MT (ONNX)",
                            );
                        });

                    ui.add_space(8.0);
                    ui.label("Idioma fuente:");
                    egui::ComboBox::from_id_salt("settings_source")
                        .selected_text(format!(
                            "{} {}",
                            self.temp_settings.translation.source_lang.flag(),
                            self.temp_settings.translation.source_lang.name()
                        ))
                        .show_ui(ui, |ui| {
                            for lang in Language::common() {
                                ui.selectable_value(
                                    &mut self.temp_settings.translation.source_lang,
                                    lang,
                                    format!("{} {}", lang.flag(), lang.name()),
                                );
                            }
                        });

                    ui.label("Idioma destino:");
                    egui::ComboBox::from_id_salt("settings_target")
                        .selected_text(format!(
                            "{} {}",
                            self.temp_settings.translation.target_lang.flag(),
                            self.temp_settings.translation.target_lang.name()
                        ))
                        .show_ui(ui, |ui| {
                            for lang in Language::common() {
                                if lang == Language::Auto {
                                    continue;
                                }
                                ui.selectable_value(
                                    &mut self.temp_settings.translation.target_lang,
                                    lang,
                                    format!("{} {}", lang.flag(), lang.name()),
                                );
                            }
                        });

                    ui.checkbox(
                        &mut self.temp_settings.translation.auto_detect,
                        "Auto-detectar idioma",
                    );
                    ui.checkbox(
                        &mut self.temp_settings.translation.cache_enabled,
                        "Cache de traducciones",
                    );

                    ui.separator();

                    // OCR
                    ui.heading("🔍 OCR");
                    ui.separator();

                    ui.label("Motor:");
                    egui::ComboBox::from_id_salt("ocr_engine")
                        .selected_text(match self.temp_settings.ocr.engine {
                            OcrEngineType::SherpaOnnx => "PP-OCRv4 (ONNX Runtime)",
                            OcrEngineType::Tesseract => "Tesseract",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.temp_settings.ocr.engine,
                                OcrEngineType::SherpaOnnx,
                                "PP-OCRv4 (ONNX Runtime)",
                            );
                            ui.selectable_value(
                                &mut self.temp_settings.ocr.engine,
                                OcrEngineType::Tesseract,
                                "Tesseract",
                            );
                        });

                    ui.add(
                        egui::Slider::new(
                            &mut self.temp_settings.ocr.detection_threshold,
                            0.0..=1.0,
                        )
                        .text("Umbral detección"),
                    );
                    ui.add(
                        egui::Slider::new(
                            &mut self.temp_settings.ocr.recognition_threshold,
                            0.0..=1.0,
                        )
                        .text("Umbral reconocimiento"),
                    );
                    ui.label("Motor CPU local (compatible con todos los instaladores)");
                    self.temp_settings.ocr.use_gpu = false;

                    ui.separator();

                    // Interfaz
                    ui.heading("🎨 Interfaz");
                    ui.separator();

                    ui.label("Tema:");
                    egui::ComboBox::from_id_salt("appearance_theme")
                        .selected_text(match self.temp_settings.ui.theme {
                            Theme::Light => "☀️ Claro",
                            Theme::Dark => "🌙 Oscuro",
                            Theme::System => "💻 Sistema",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut self.temp_settings.ui.theme,
                                Theme::Light,
                                "Claro",
                            );
                            ui.selectable_value(
                                &mut self.temp_settings.ui.theme,
                                Theme::Dark,
                                "Oscuro",
                            );
                            ui.selectable_value(
                                &mut self.temp_settings.ui.theme,
                                Theme::System,
                                "Sistema",
                            );
                        });

                    ui.add(
                        egui::Slider::new(&mut self.temp_settings.ui.font_size, 10.0..=24.0)
                            .text("Tamaño fuente"),
                    );
                    ui.checkbox(&mut self.temp_settings.ui.show_toolbar, "Mostrar toolbar");
                    ui.checkbox(
                        &mut self.temp_settings.ui.show_statusbar,
                        "Mostrar statusbar",
                    );
                    ui.checkbox(&mut self.temp_settings.ui.animations, "Animaciones");

                    ui.separator();

                    // Botones
                    ui.horizontal(|ui| {
                        if ui.button("💾 Guardar").clicked() {
                            *state.settings.write() = self.temp_settings.clone();
                            state
                                .translator
                                .update_settings(self.temp_settings.translation.clone());
                            {
                                let mut ui = state.ui_state.write();
                                ui.settings_changed = true;
                                ui.engines_changed = true;
                            }
                            close_requested = true;
                        }
                        if ui.button("❌ Cancelar").clicked() {
                            close_requested = true;
                        }
                        if ui.button("🔄 Restablecer").clicked() {
                            self.temp_settings = AppSettings::default();
                        }
                    });
                });
            });
        *open = is_open && !close_requested;
        self.was_open = *open;
    }
}

impl Default for SettingsPanel {
    fn default() -> Self {
        Self::new()
    }
}
