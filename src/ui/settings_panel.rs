//! Panel de configuración

use crate::app::AppState;
use crate::lang::Language;
use crate::settings::{AppSettings, OcrEngineType, Theme};
use crate::translation::TranslationEngine;
use egui::Ui;

pub struct SettingsPanel {
    temp_settings: AppSettings,
    was_open: bool,
    desktop_baseline: Option<serde_json::Value>,
    mobile_page: usize,
    desktop_page: usize,
    desktop_notice: Option<&'static str>,
}

impl SettingsPanel {
    pub fn new() -> Self {
        Self {
            temp_settings: AppSettings::default(),
            was_open: false,
            desktop_baseline: None,
            mobile_page: 0,
            desktop_page: 0,
            desktop_notice: None,
        }
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) -> bool {
        use super::{desktop::Palette, mobile};
        let palette = Palette::new(ui.visuals().dark_mode);
        mobile::fixed(ui, 80.0, |ui| {
            ui.label(
                egui::RichText::new("Ajustes")
                    .size(18.0)
                    .strong()
                    .color(palette.text),
            );
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                for (idx, label) in ["Interfaz", "OCR", "Traductor"].into_iter().enumerate() {
                    if ui
                        .add(mobile::action(label).selected(self.mobile_page == idx))
                        .clicked()
                    {
                        self.mobile_page = idx;
                    }
                }
            });
        });
        let mut settings = state.settings.read().clone();
        let mut changed = false;
        let mut engines = false;
        let mut open_models = false;
        mobile::list(ui, "mobile_settings_content", |ui| match self.mobile_page {
            0 => {
                ui.label(mobile::title("Apariencia"));
                ui.label(
                    egui::RichText::new("Tema y preferencias")
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.separator();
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
                ui.label(mobile::title("Reconocimiento OCR"));
                ui.label(
                    egui::RichText::new("Motor local y umbrales")
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.separator();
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
                ui.label(mobile::title("Traducción offline"));
                ui.label(
                    egui::RichText::new("Modelos y detección de idioma")
                        .size(12.0)
                        .color(palette.muted),
                );
                ui.separator();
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
                if ui
                    .add(mobile::primary("Gestionar modelos offline", &palette))
                    .clicked()
                {
                    open_models = true;
                }
                ui.small(
                    "Los modelos se descargan una vez. Tus textos se traducen en el dispositivo.",
                );
            }
        });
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

    /// Desktop preferences are an integrated page; edits remain a local draft
    /// until Save. Cancel and navigation away from the page discard the draft.
    pub(crate) fn show_desktop(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        palette: &super::desktop::Palette,
    ) {
        if !self.was_open {
            self.temp_settings = state.settings.read().clone();
            self.desktop_baseline = serde_json::to_value(&self.temp_settings).ok();
            self.was_open = true;
        }
        let sections = [
            (0, "Interfaz"),
            (1, "Traducción"),
            (2, "OCR"),
            #[cfg(feature = "global-hotkeys")]
            (3, "Atajos"),
        ];
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                for (idx, label) in sections {
                    if ui
                        .add(
                            egui::Button::new(label)
                                .rounding(8.0)
                                .selected(self.desktop_page == idx),
                        )
                        .clicked()
                    {
                        self.desktop_page = idx;
                    }
                }
            });
        });
        ui.add_space(8.0);
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let (title, subtitle) = match self.desktop_page {
                1 => ("Traducción", "Motor local, idiomas iniciales y caché."),
                2 => ("Reconocimiento OCR", "Motor de reconocimiento y umbrales de confianza."),
                #[cfg(feature = "global-hotkeys")]
                3 => ("Atajos globales", "Personaliza los accesos rápidos de tu sistema."),
                _ => ("Apariencia", "Personaliza el aspecto y los controles de RustyTranslate."),
            };
            ui.label(egui::RichText::new(title).size(18.0).strong());
            ui.label(egui::RichText::new(subtitle).size(13.0).color(palette.muted));
            ui.separator();
            match self.desktop_page {
                1 => {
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
                        .selected_text(super::desktop::language_label(self.temp_settings.translation.source_lang))
                        .show_ui(ui, |ui| {
                            for lang in Language::common() {
                                ui.selectable_value(
                                    &mut self.temp_settings.translation.source_lang,
                                    lang,
                                    super::desktop::language_label(lang),
                                );
                            }
                        });

                    ui.label("Idioma destino:");
                    egui::ComboBox::from_id_salt("settings_target")
                        .selected_text(super::desktop::language_label(self.temp_settings.translation.target_lang))
                        .show_ui(ui, |ui| {
                            for lang in Language::common() {
                                if lang == Language::Auto {
                                    continue;
                                }
                                ui.selectable_value(
                                    &mut self.temp_settings.translation.target_lang,
                                    lang,
                                    super::desktop::language_label(lang),
                                );
                            }
                        });

                    ui.checkbox(
                        &mut self.temp_settings.translation.auto_detect,
                        "Auto-detectar idioma",
                    );
                    ui.checkbox(
                        &mut self.temp_settings.translation.cache_enabled,
                        "Caché de traducciones",
                    );


                }
                2 => {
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


                }
                #[cfg(feature = "global-hotkeys")]
                3 => {
                        ui.checkbox(&mut self.temp_settings.hotkeys.enabled,"Activar cuando el sistema lo permita");
                        for(label,shortcut)in[
                            ("Traducir portapapeles",&mut self.temp_settings.hotkeys.translate_clipboard),
                            ("OCR del portapapeles",&mut self.temp_settings.hotkeys.ocr_clipboard),
                            ("Ayuda de captura",&mut self.temp_settings.hotkeys.capture_screen),
                            ("Mostrar ventana",&mut self.temp_settings.hotkeys.toggle_window),
                            ("Intercambiar idiomas",&mut self.temp_settings.hotkeys.swap_languages),
                        ]{ui.horizontal_wrapped(|ui|{ui.label(label);ui.text_edit_singleline(shortcut);});}
                        ui.small("Los atajos globales dependen del sistema operativo y pueden no estar disponibles en Wayland.");

                }
                _ => {
                    ui.label("Tema:");
                    egui::ComboBox::from_id_salt("appearance_theme")
                        .selected_text(match self.temp_settings.ui.theme {
                            Theme::Light => "Claro",
                            Theme::Dark => "Oscuro",
                            Theme::System => "Sistema",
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
                    ui.checkbox(&mut self.temp_settings.ui.show_toolbar, "Mostrar barra lateral");
                    ui.checkbox(
                        &mut self.temp_settings.ui.show_statusbar,
                        "Mostrar barra de estado",
                    );
                    ui.checkbox(&mut self.temp_settings.ui.animations, "Animaciones");


                }
            }
        });
        ui.add_space(8.0);
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(
                egui::RichText::new(
                    "Los cambios se aplican al guardar. Si sales de Ajustes, se descartan.",
                )
                .size(13.0)
                .color(palette.muted),
            );
            ui.horizontal_wrapped(|ui| {
                let primary = egui::Button::new(
                    egui::RichText::new("Guardar cambios")
                        .strong()
                        .color(egui::Color32::from_rgb(23, 15, 8)),
                )
                .fill(egui::Color32::from_rgb(255, 143, 59))
                .rounding(8.0)
                .min_size(egui::vec2(144.0, 40.0));
                if ui.add(primary).clicked() {
                    self.save_desktop(state);
                }
                if ui.button("Cancelar").clicked() {
                    self.was_open = false;
                    self.desktop_baseline = None;
                    self.desktop_notice = Some("Cambios descartados.");
                }
                if ui
                    .button("Restablecer")
                    .on_hover_text(
                        "Restaura valores por defecto en el borrador; guarda para aplicar.",
                    )
                    .clicked()
                {
                    self.temp_settings = AppSettings::default();
                    self.desktop_notice =
                        Some("Valores por defecto preparados. Guarda para aplicar.");
                }
            });
            if let Some(notice) = self.desktop_notice {
                ui.label(egui::RichText::new(notice).size(13.0).color(palette.accent));
            }
        });
    }

    fn save_desktop(&mut self, state: &AppState) {
        if !self.temp_settings.translation.auto_detect
            && self.temp_settings.translation.source_lang == Language::Auto
        {
            self.temp_settings.translation.source_lang = Language::Spanish;
        }
        *state.settings.write() = self.temp_settings.clone();
        state
            .translator
            .update_settings(self.temp_settings.translation.clone());
        let mut ui = state.ui_state.write();
        ui.settings_changed = true;
        ui.engines_changed = true;
        self.was_open = false;
        self.desktop_baseline = None;
        self.desktop_notice = Some("Cambios guardados.");
    }

    pub(crate) fn leave_desktop(&mut self) -> bool {
        if !self.was_open {
            return false;
        }
        let dirty = self.desktop_baseline.as_ref().is_some_and(|baseline| {
            serde_json::to_value(&self.temp_settings).ok().as_ref() != Some(baseline)
        });
        self.was_open = false;
        self.desktop_baseline = None;
        self.desktop_notice = None;
        dirty
    }

    #[cfg(test)]
    pub(crate) fn set_test_mobile_page(&mut self, page: usize) {
        self.mobile_page = page.min(2);
    }

    #[cfg(test)]
    pub(crate) fn set_test_desktop_page(&mut self, page: usize) {
        self.desktop_page = page;
    }
}

impl Default for SettingsPanel {
    fn default() -> Self {
        Self::new()
    }
}
