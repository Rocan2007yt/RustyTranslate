//! Panel principal de traducción de texto

use crate::app::{AppState, SourceType, TranslationRecord};
use crate::lang::Language;
use egui::{RichText, Ui};

pub struct TranslatorPanel {
    source_text: String,
    translated_text: String,
}

impl TranslatorPanel {
    pub fn new() -> Self {
        Self {
            source_text: String::new(),
            translated_text: String::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        let mut ui_state = state.ui_state.write();

        ui.heading("📝 Traductor de Texto");
        ui.separator();

        // Selector de idiomas
        let settings = state.settings.read();
        let mut source_lang = settings.translation.source_lang;
        let mut target_lang = settings.translation.target_lang;
        drop(settings);

        ui.horizontal(|ui| {
            ui.label("De:");
            egui::ComboBox::from_id_salt("source_lang")
                .selected_text(format!("{} {}", source_lang.flag(), source_lang.name()))
                .show_ui(ui, |ui| {
                    for lang in Language::common() {
                        ui.selectable_value(
                            &mut source_lang,
                            lang,
                            format!("{} {}", lang.flag(), lang.name()),
                        );
                    }
                });

            if ui.button("⇄").clicked() {
                std::mem::swap(&mut source_lang, &mut target_lang);
            }

            ui.label("A:");
            egui::ComboBox::from_id_salt("target_lang")
                .selected_text(format!("{} {}", target_lang.flag(), target_lang.name()))
                .show_ui(ui, |ui| {
                    for lang in Language::common() {
                        ui.selectable_value(
                            &mut target_lang,
                            lang,
                            format!("{} {}", lang.flag(), lang.name()),
                        );
                    }
                });
        });

        // Actualizar settings si cambiaron
        let mut settings = state.settings.write();
        if source_lang != settings.translation.source_lang
            || target_lang != settings.translation.target_lang
        {
            settings.translation.source_lang = source_lang;
            settings.translation.target_lang = target_lang;
            settings.save().ok();
            ui_state.needs_repaint = true;
        }
        drop(settings);

        ui.separator();

        // Áreas de texto
        ui.columns(2, |cols| {
            // Texto original
            cols[0].vertical(|ui| {
                ui.label(
                    RichText::new(format!("{} Texto original", source_lang.flag()))
                        .size(14.0)
                        .strong(),
                );
                ui.add_space(4.0);

                let response = egui::TextEdit::multiline(&mut self.source_text)
                    .hint_text("Escribe o pega texto aquí...")
                    .desired_rows(10)
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::proportional(15.0))
                    .frame(true)
                    .show(ui);

                if response.response.changed() && !self.source_text.trim().is_empty() {
                    self.trigger_translation(state, &self.source_text, source_lang, target_lang);
                }

                ui.horizontal(|ui| {
                    if ui.button("📋 Pegar").clicked() {
                        #[cfg(not(target_os = "android"))]
                        if let Ok(mut clipboard) = arboard::Clipboard::new() {
                            if let Ok(text) = clipboard.get_text() {
                                self.source_text = text;
                                self.trigger_translation(
                                    state,
                                    &self.source_text,
                                    source_lang,
                                    target_lang,
                                );
                            }
                        }
                    }
                    if ui.button("🗑️ Limpiar").clicked() {
                        self.source_text.clear();
                        self.translated_text.clear();
                    }
                });
            });

            // Traducción
            cols[1].vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} Traducción", target_lang.flag()))
                            .size(14.0)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("📋").on_hover_text("Copiar traducción").clicked() {
                            self.copy_translation(&self.translated_text, state);
                        }
                    });
                });
                ui.add_space(4.0);

                egui::TextEdit::multiline(&mut self.translated_text)
                    .hint_text("La traducción aparecerá aquí...")
                    .desired_rows(10)
                    .desired_width(f32::INFINITY)
                    .font(egui::FontId::proportional(15.0))
                    .frame(true)
                    .interactive(false)
                    .show(ui);

                ui.horizontal(|ui| {
                    if ui.button("📋 Copiar").clicked() {
                        self.copy_translation(&self.translated_text, state);
                    }
                    if ui.button("💾 Guardar en historial").clicked() {
                        self.save_to_history(
                            state,
                            &self.source_text,
                            &self.translated_text,
                            source_lang,
                            target_lang,
                            SourceType::Text,
                        );
                    }
                });
            });
        });
    }

    fn trigger_translation(&self, state: &AppState, text: &str, from: Language, to: Language) {
        let translator = state.translator.clone();
        let history = state.history.clone();
        let ui_state = state.ui_state.clone();
        let lang_detector = state.lang_detector.clone();

        let from_lang = if from == Language::Auto {
            lang_detector.detect(text).unwrap_or(Language::English)
        } else {
            from
        };

        let text_owned = text.to_string();

        std::thread::spawn(move || {
            let start = std::time::Instant::now();
            if let Ok(translated) = translator.translate(&text_owned, from_lang, to) {
                let duration = start.elapsed().as_millis() as u64;
                let record = TranslationRecord {
                    id: uuid::Uuid::new_v4(),
                    timestamp: chrono::Local::now(),
                    source_lang: from_lang,
                    target_lang: to,
                    source_text: text_owned.clone(),
                    translated_text: translated.clone(),
                    source_type: SourceType::Text,
                    duration_ms: duration,
                };
                history.write().insert(0, record);
                ui_state.write().last_translation = Some((text_owned, translated));
                ui_state.write().needs_repaint = true;
            }
        });
    }

    fn copy_translation(&self, text: &str, _state: &AppState) {
        if text.is_empty() {
            return;
        }
        #[cfg(not(target_os = "android"))]
        if let Ok(mut clipboard) = arboard::Clipboard::new() {
            clipboard.set_text(text.to_string()).ok();
        }
        #[cfg(target_os = "android")]
        let _ = _state;
    }

    fn save_to_history(
        &self,
        state: &AppState,
        source: &str,
        translated: &str,
        from: Language,
        to: Language,
        source_type: SourceType,
    ) {
        let record = TranslationRecord {
            id: uuid::Uuid::new_v4(),
            timestamp: chrono::Local::now(),
            source_lang: from,
            target_lang: to,
            source_text: source.to_string(),
            translated_text: translated.to_string(),
            source_type,
            duration_ms: 0,
        };
        state.history.write().insert(0, record);
    }
}

impl Default for TranslatorPanel {
    fn default() -> Self {
        Self::new()
    }
}
