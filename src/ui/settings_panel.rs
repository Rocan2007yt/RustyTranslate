//! Panel de configuración

use crate::app::AppState;
use crate::lang::Language;
use crate::settings::{AppSettings, OcrEngineType, Theme};
use crate::translation::TranslationEngine;
use egui::Ui;

pub struct SettingsPanel {
    temp_settings: AppSettings,
    was_open: bool,
    mobile_page: usize,
}

impl SettingsPanel {
    pub fn new() -> Self {
        Self {
            temp_settings: AppSettings::default(),
            was_open: false,
            mobile_page: 0,
        }
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) -> bool {
        ui.heading("Ajustes");
        ui.horizontal(|ui| {
            for (idx, label) in ["Interfaz", "OCR", "Traductor"].into_iter().enumerate() {
                if ui
                    .selectable_label(self.mobile_page == idx, label)
                    .clicked()
                {
                    self.mobile_page = idx;
                }
            }
        });
        ui.separator();
        let mut settings = state.settings.read().clone();
        let mut changed = false;
        let mut engines = false;
        let mut open_models = false;
        match self.mobile_page {
            0 => {
                ui.label("Tema");
                egui::ComboBox::from_id_salt("mobile_theme")
                    .selected_text(match settings.ui.theme {
                        Theme::Light => "Claro",
                        Theme::Dark => "Oscuro",
                        Theme::System => "Sistema",
                    })
                    .show_ui(ui, |ui| {
                        for (theme, label) in [
                            (Theme::Light, "Claro"),
                            (Theme::Dark, "Oscuro"),
                            (Theme::System, "Sistema"),
                        ] {
                            changed |= ui
                                .selectable_value(&mut settings.ui.theme, theme, label)
                                .changed();
                        }
                    });
                changed |= ui
                    .add(egui::Slider::new(&mut settings.ui.font_size, 10.0..=16.0).text("Fuente"))
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.ui.animations, "Animaciones")
                    .changed();
            }
            1 => {
                ui.label("Reconocimiento OCR");
                egui::ComboBox::from_id_salt("mobile_ocr_script")
                    .selected_text(if settings.ocr.language.as_deref() == Some("zh") {
                        "Chino"
                    } else {
                        "Latino / español"
                    })
                    .show_ui(ui, |ui| {
                        engines |= ui
                            .selectable_value(&mut settings.ocr.language, None, "Latino / español")
                            .changed();
                        engines |= ui
                            .selectable_value(
                                &mut settings.ocr.language,
                                Some("zh".into()),
                                "Chino",
                            )
                            .changed();
                    });
                engines |= ui
                    .add(
                        egui::Slider::new(&mut settings.ocr.detection_threshold, 0.0..=1.0)
                            .text("Detección"),
                    )
                    .changed();
                engines |= ui
                    .add(
                        egui::Slider::new(&mut settings.ocr.recognition_threshold, 0.0..=1.0)
                            .text("Confianza"),
                    )
                    .changed();
                ui.small("Procesamiento local");
            }
            _ => {
                engines |= ui
                    .checkbox(&mut settings.translation.cache_enabled, "Caché local")
                    .changed();
                changed |= ui
                    .checkbox(&mut settings.translation.auto_detect, "Detectar idioma")
                    .changed();
                if changed {
                    if settings.translation.auto_detect {
                        settings.translation.source_lang = Language::Auto;
                    } else if settings.translation.source_lang == Language::Auto {
                        settings.translation.source_lang = Language::Spanish;
                    }
                }
                if ui.button("Gestionar modelos offline").clicked() {
                    open_models = true;
                }
                ui.small(
                    "Los modelos se descargan una vez. Tus textos se traducen en el dispositivo.",
                );
            }
        }
        if changed || engines {
            *state.settings.write() = settings.clone();
            if engines {
                state.translator.update_settings(settings.translation);
            }
            let mut u = state.ui_state.write();
            u.settings_changed = true;
            u.engines_changed = engines;
        }
        open_models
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
                            #[cfg(not(target_os="android"))]
                            ui.selectable_value(
                                &mut self.temp_settings.ocr.engine,
                                OcrEngineType::Tesseract,
                                "Tesseract (instalación externa)",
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
                    egui::ComboBox::from_id_salt("ocr_script")
                        .selected_text(if self.temp_settings.ocr.language.as_deref()==Some("zh") {"Chino (PP-OCRv4)"} else {"Latino (PP-OCRv5)"})
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.temp_settings.ocr.language,None,"Latino (incluye español)");
                            ui.selectable_value(&mut self.temp_settings.ocr.language,Some("zh".into()),"Chino (PP-OCRv4)");
                        });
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

                    #[cfg(feature="global-hotkeys")]
                    {
                        ui.heading("Atajos globales");
                        ui.checkbox(&mut self.temp_settings.hotkeys.enabled,"Activar cuando el sistema lo permita");
                        for(label,shortcut)in[
                            ("Traducir portapapeles",&mut self.temp_settings.hotkeys.translate_clipboard),
                            ("OCR del portapapeles",&mut self.temp_settings.hotkeys.ocr_clipboard),
                            ("Ayuda de captura",&mut self.temp_settings.hotkeys.capture_screen),
                            ("Mostrar ventana",&mut self.temp_settings.hotkeys.toggle_window),
                            ("Intercambiar idiomas",&mut self.temp_settings.hotkeys.swap_languages),
                        ]{ui.horizontal(|ui|{ui.label(label);ui.text_edit_singleline(shortcut);});}
                        ui.small("Los atajos globales dependen del sistema operativo y pueden no estar disponibles en Wayland.");
                    }

                    // Botones
                    ui.horizontal(|ui| {
                        if ui.button("💾 Guardar").clicked() {
                            if !self.temp_settings.translation.auto_detect && self.temp_settings.translation.source_lang==Language::Auto{
                                self.temp_settings.translation.source_lang=Language::Spanish;
                            }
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
