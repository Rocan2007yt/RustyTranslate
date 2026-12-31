//! Panel de traducción: un único trabajo activo con debounce y resultados vigentes.
use crate::app::{AppState, SourceType, TranslationRecord};
use crate::lang::Language;
use egui::{RichText, Ui};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Request {
    text: String,
    from: Language,
    to: Language,
    kind: SourceType,
}

#[derive(Default)]
pub struct TranslatorPanel {
    source_text: String,
    translated_text: String,
    error: Option<String>,
    source_type: Option<SourceType>,
    pending: Option<(Request, Instant)>,
    last_requested: Option<Request>,
    active: Option<(Request, Receiver<Result<TranslationRecord, String>>)>,
}

impl TranslatorPanel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_text(&mut self, text: String, kind: SourceType) {
        self.source_text = text;
        self.source_type = Some(kind);
        self.pending = None;
        self.last_requested = None;
        self.translated_text.clear();
        self.error = None;
    }

    pub fn retry(&mut self) {
        self.last_requested = None;
    }

    pub fn clear(&mut self) {
        self.set_text(String::new(), SourceType::Text);
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        ui.heading("📝 Traductor de Texto");
        ui.separator();
        let (mut source_lang, mut target_lang) = {
            let settings = state.settings.read();
            (
                settings.translation.source_lang,
                settings.translation.target_lang,
            )
        };

        ui.horizontal_wrapped(|ui| {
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
            if ui
                .add_enabled(source_lang != Language::Auto, egui::Button::new("⇄"))
                .clicked()
            {
                std::mem::swap(&mut source_lang, &mut target_lang);
            }
            ui.label("A:");
            egui::ComboBox::from_id_salt("target_lang")
                .selected_text(format!("{} {}", target_lang.flag(), target_lang.name()))
                .show_ui(ui, |ui| {
                    for lang in Language::common()
                        .into_iter()
                        .filter(|l| *l != Language::Auto)
                    {
                        ui.selectable_value(
                            &mut target_lang,
                            lang,
                            format!("{} {}", lang.flag(), lang.name()),
                        );
                    }
                });
        });
        state.set_languages(source_lang, target_lang);
        ui.separator();

        // On a narrow display, stack the editors rather than squeezing them.
        if ui.available_width() < 500.0 {
            self.source_editor(ui, source_lang);
            self.update_job(ui.ctx(), state, source_lang, target_lang);
            self.output_editor(ui, target_lang);
        } else {
            ui.columns(2, |cols| {
                self.source_editor(&mut cols[0], source_lang);
                self.update_job(cols[0].ctx(), state, source_lang, target_lang);
                self.output_editor(&mut cols[1], target_lang);
            });
        }
        if self.active.is_some() || self.pending.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Traduciendo...");
            });
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            if ui.button("Reintentar").clicked() {
                self.last_requested = None;
                ui.ctx().request_repaint();
            }
        }
        // Result already saved to history when accepted, not per keystroke.
        if !self.translated_text.is_empty() {
            ui.small("Traducción guardada en el historial");
        }
    }

    fn source_editor(&mut self, ui: &mut Ui, language: Language) {
        ui.label(
            RichText::new(format!("{} Texto original", language.flag()))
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
        if response.response.changed() {
            self.source_type = Some(SourceType::Text);
        }
        ui.horizontal_wrapped(|ui| {
            #[cfg(target_os = "android")]
            if ui.button("📋 Pegar").clicked() {
                if let Err(e) = crate::android_bridge::read_clipboard(ui.ctx()) {
                    self.error = Some(e.to_string());
                }
            }
            #[cfg(not(target_os = "android"))]
            if ui.button("📋 Pegar").clicked() {
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
                    Ok(text) => self.set_text(text, SourceType::Clipboard),
                    Err(e) => self.error = Some(format!("No se pudo leer el portapapeles: {e}")),
                }
            }
            if ui.button("🗑️ Limpiar").clicked() {
                self.clear();
            }
        });
    }

    fn output_editor(&mut self, ui: &mut Ui, language: Language) {
        ui.label(
            RichText::new(format!("{} Traducción", language.flag()))
                .size(14.0)
                .strong(),
        );
        ui.add_space(4.0);
        egui::TextEdit::multiline(&mut self.translated_text)
            .hint_text("La traducción aparecerá aquí...")
            .desired_rows(10)
            .desired_width(f32::INFINITY)
            .font(egui::FontId::proportional(15.0))
            .interactive(false)
            .show(ui);
        if ui
            .add_enabled(
                !self.translated_text.is_empty(),
                egui::Button::new("📋 Copiar"),
            )
            .clicked()
        {
            #[cfg(target_os = "android")]
            if let Err(e) =
                crate::android_bridge::copy_clipboard(ui.ctx(), self.translated_text.clone())
            {
                self.error = Some(e.to_string());
            }
            #[cfg(not(target_os = "android"))]
            ui.ctx().copy_text(self.translated_text.clone());
        }
    }

    fn update_job(&mut self, ctx: &egui::Context, state: &AppState, from: Language, to: Language) {
        let request = Request {
            text: self.source_text.clone(),
            from,
            to,
            kind: self.source_type.unwrap_or(SourceType::Text),
        };
        if self.last_requested.as_ref() != Some(&request) {
            self.last_requested = Some(request.clone());
            self.translated_text.clear();
            self.error = None;
            self.pending = (!request.text.trim().is_empty())
                .then(|| (request.clone(), Instant::now() + Duration::from_millis(350)));
        }

        // Do not block the render thread or queue unbounded work.
        let received = self
            .active
            .as_ref()
            .and_then(|(old, rx)| match rx.try_recv() {
                Ok(result) => Some((old.clone(), result)),
                Err(TryRecvError::Disconnected) => {
                    Some((old.clone(), Err("El motor de traducción se detuvo".into())))
                }
                Err(TryRecvError::Empty) => None,
            });
        if let Some((old, result)) = received {
            self.active = None;
            // A later edit invalidates the response, even if it returns before the next request.
            if old == request && self.pending.is_none() {
                match result {
                    Ok(record) => {
                        self.translated_text = record.translated_text.clone();
                        state.record_translation(record);
                    }
                    Err(error) => self.error = Some(error),
                }
            }
        }
        if let Some((_, deadline)) = &self.pending {
            ctx.request_repaint_after(deadline.saturating_duration_since(Instant::now()));
        }
        if self.active.is_none()
            && self
                .pending
                .as_ref()
                .is_some_and(|(_, when)| *when <= Instant::now())
        {
            let (request, _) = self.pending.take().unwrap();
            let work = request.clone();
            let translator = state.translator.clone();
            let detector = state.lang_detector.clone();
            let ctx = ctx.clone();
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let started = Instant::now();
                let result = (|| {
                    let source_lang = if work.from == Language::Auto {
                        detector
                            .detect(&work.text)
                            .ok_or("No se pudo detectar el idioma; selecciónalo manualmente.")?
                    } else {
                        work.from
                    };
                    let translated = translator
                        .translate(&work.text, source_lang, work.to)
                        .map_err(|e| e.to_string())?;
                    Ok(TranslationRecord {
                        id: uuid::Uuid::new_v4(),
                        timestamp: chrono::Local::now(),
                        source_lang,
                        target_lang: work.to,
                        source_text: work.text,
                        translated_text: translated,
                        source_type: work.kind,
                        duration_ms: started.elapsed().as_millis() as u64,
                    })
                })();
                let _ = tx.send(result);
                ctx.request_repaint();
            });
            self.active = Some((request, rx));
        }
    }
}
