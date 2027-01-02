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
    show_mobile_error: bool,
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

    pub(crate) fn poll_desktop(&mut self, ctx: &egui::Context, state: &AppState) {
        let (source, target) = {
            let settings = state.settings.read();
            (
                settings.translation.source_lang,
                settings.translation.target_lang,
            )
        };
        self.update_job(ctx, state, source, target);
    }

    pub(crate) fn show_desktop(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        palette: &super::desktop::Palette,
        available_height: f32,
    ) {
        let (mut source_lang, mut target_lang) = {
            let settings = state.settings.read();
            (
                settings.translation.source_lang,
                settings.translation.target_lang,
            )
        };
        let wide = ui.available_width() >= 560.0;
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let width = ((ui.available_width() - 160.0) / 2.0).clamp(112.0, 420.0);
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("source_lang")
                    .width(width)
                    .selected_text(format!(
                        "De · {} {}",
                        source_lang.flag(),
                        source_lang.name()
                    ))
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
                    .add_enabled(
                        source_lang != Language::Auto,
                        egui::Button::new("Cambiar").min_size(egui::vec2(96.0, 32.0)),
                    )
                    .on_hover_text("Intercambiar idiomas")
                    .clicked()
                {
                    std::mem::swap(&mut source_lang, &mut target_lang);
                }
                egui::ComboBox::from_id_salt("target_lang")
                    .width(width)
                    .selected_text(format!("A · {} {}", target_lang.flag(), target_lang.name()))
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
        });
        state.set_languages(source_lang, target_lang);
        ui.add_space(8.0);
        let height = if wide {
            (available_height - 400.0).clamp(128.0, 480.0)
        } else {
            160.0
        };
        if wide {
            ui.columns(2, |cols| {
                self.desktop_source(&mut cols[0], source_lang, palette, height);
                self.update_job(cols[0].ctx(), state, source_lang, target_lang);
                self.desktop_output(&mut cols[1], target_lang, palette, height);
            });
        } else {
            self.desktop_source(ui, source_lang, palette, height);
            self.update_job(ui.ctx(), state, source_lang, target_lang);
            self.desktop_output(ui, target_lang, palette, height);
        }
        let busy = self.active.is_some();
        let pending = self.pending.is_some();
        ui.add_space(16.0);
        ui.vertical_centered(|ui| {
            let button = egui::Button::new(
                RichText::new("Traducir")
                    .strong()
                    .size(16.0)
                    .color(egui::Color32::from_rgb(23, 15, 8)),
            )
            .fill(egui::Color32::from_rgb(255, 143, 59))
            .rounding(8.0);
            if ui
                .add_enabled(
                    !busy
                        && !self.source_text.trim().is_empty()
                        && (pending || self.translated_text.is_empty()),
                    button.min_size(egui::vec2(208.0, 48.0)),
                )
                .clicked()
            {
                if self.error.is_some() {
                    self.retry();
                }
                self.update_job(ui.ctx(), state, source_lang, target_lang);
                if let Some((_, deadline)) = self.pending.as_mut() {
                    *deadline = Instant::now();
                }
                self.update_job(ui.ctx(), state, source_lang, target_lang);
            }
            if self.active.is_some() || self.pending.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Traduciendo...");
                });
            } else if !self.translated_text.is_empty() {
                ui.label(
                    RichText::new("Traducción guardada en el historial")
                        .size(12.0)
                        .color(palette.muted),
                );
            } else {
                ui.label(
                    RichText::new("Traducción automática al escribir")
                        .size(12.0)
                        .color(palette.muted),
                );
            }
        });
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            if ui.button("Reintentar").clicked() {
                self.retry();
                ui.ctx().request_repaint();
            }
        }
    }

    fn desktop_source(
        &mut self,
        ui: &mut Ui,
        lang: Language,
        palette: &super::desktop::Palette,
        height: f32,
    ) {
        palette.card().show(ui, |ui| {
            ui.label(
                RichText::new(format!("{}  Texto original", lang.flag()))
                    .size(16.0)
                    .strong(),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("desktop_source_scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if ui
                        .add_sized(
                            [ui.available_width(), height],
                            egui::TextEdit::multiline(&mut self.source_text)
                                .hint_text("Escribe o pega texto aquí…")
                                .desired_width(f32::INFINITY)
                                .font(egui::TextStyle::Body),
                        )
                        .changed()
                    {
                        self.source_type = Some(SourceType::Text);
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Pegar").clicked() {
                    #[cfg(not(target_os = "android"))]
                    match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
                        Ok(text) => self.set_text(text, SourceType::Clipboard),
                        Err(e) => {
                            self.error = Some(format!("No se pudo leer el portapapeles: {e}"))
                        }
                    }
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::read_clipboard(ui.ctx()) {
                        self.error = Some(e.to_string());
                    }
                }
                if ui.button("Limpiar").clicked() {
                    self.clear();
                }
            });
        });
    }

    fn desktop_output(
        &mut self,
        ui: &mut Ui,
        lang: Language,
        palette: &super::desktop::Palette,
        height: f32,
    ) {
        palette.card().show(ui, |ui| {
            ui.label(
                RichText::new(format!("{}  Traducción", lang.flag()))
                    .size(16.0)
                    .strong(),
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("desktop_output_scroll")
                .max_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add_sized(
                        [ui.available_width(), height],
                        egui::TextEdit::multiline(&mut self.translated_text)
                            .hint_text("La traducción aparecerá aquí…")
                            .desired_width(f32::INFINITY)
                            .font(egui::TextStyle::Body)
                            .interactive(false),
                    );
                });
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !self.translated_text.is_empty(),
                        egui::Button::new("Copiar"),
                    )
                    .clicked()
                {
                    #[cfg(not(target_os = "android"))]
                    ui.ctx().copy_text(self.translated_text.clone());
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::copy_clipboard(
                        ui.ctx(),
                        self.translated_text.clone(),
                    ) {
                        self.error = Some(e.to_string());
                    }
                }
            });
        });
    }

    #[cfg(test)]
    pub(crate) fn mobile_error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn source_text(&self) -> &str {
        &self.source_text
    }

    /// Compact translation screen: fixed controls, two bounded cards, and only
    /// the text inside each card can scroll. No outer viewport scroll.
    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) -> bool {
        let (mut from, mut to) = {
            let settings = state.settings.read();
            (
                settings.translation.source_lang,
                settings.translation.target_lang,
            )
        };
        use super::{
            desktop::{language_label, Palette},
            mobile,
        };
        let palette = Palette::new(ui.visuals().dark_mode);
        let mut open_models = false;
        let width = ui.available_width();
        let short = ui.available_height() < 400.0;
        let landscape = width >= 530.0 && short;
        // The language strip is a single glass layer, reserving exact space.
        mobile::fixed(ui, 48.0, |ui| {
            ui.horizontal(|ui| {
                let button_width = ((ui.available_width() - 56.0) / 2.0).max(64.0);
                egui::ComboBox::from_id_salt("mobile_from")
                    .width(button_width)
                    .selected_text(language_label(from))
                    .show_ui(ui, |ui| {
                        for lang in Language::common() {
                            ui.selectable_value(&mut from, lang, language_label(lang));
                        }
                    });
                let swap = ui
                    .add_enabled(
                        from != Language::Auto,
                        mobile::action("<>").min_size(egui::vec2(32.0, 32.0)),
                    )
                    .on_disabled_hover_text("Intercambiar idiomas (elige un idioma de origen)")
                    .on_hover_text("Intercambiar idiomas");
                swap.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        from != Language::Auto,
                        "Intercambiar idiomas",
                    )
                });
                if swap.clicked() {
                    std::mem::swap(&mut from, &mut to);
                }
                egui::ComboBox::from_id_salt("mobile_to")
                    .width(button_width)
                    .selected_text(language_label(to))
                    .show_ui(ui, |ui| {
                        for lang in Language::common()
                            .into_iter()
                            .filter(|l| *l != Language::Auto)
                        {
                            ui.selectable_value(&mut to, lang, language_label(lang));
                        }
                    });
            });
        });
        state.set_languages(from, to);
        self.update_job(ui.ctx(), state, from, to);
        let supported = state.translator.supported_pairs();
        let ready = from == to
            || supported
                .iter()
                .any(|&(a, b)| b == to && (from == Language::Auto || a == from));
        // Reserve a status/action row; translation, model prompt and error can
        // never compete with the two text viewports or the sticky navigation.
        let status_height = 48.0;
        let gap = ui.spacing().item_spacing.y;
        let remainder = (ui.available_height() - status_height - gap).max(0.0);
        if landscape {
            ui.columns(2, |cols| {
                self.mobile_source(&mut cols[0], remainder);
                self.mobile_output(&mut cols[1], remainder);
            });
        } else {
            let height = ((remainder - gap) / 2.0).max(0.0);
            self.mobile_source(ui, height);
            self.mobile_output(ui, height);
        }
        // Poll text changed via the native Android EditText bridge or the
        // narrow-desktop text editor; automatic translation remains unchanged.
        self.update_job(ui.ctx(), state, from, to);
        mobile::fixed(
            ui,
            status_height.min(ui.available_height().max(0.0)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.horizontal(|ui| {
                    if self.pending.is_some() || self.active.is_some() {
                        ui.spinner();
                        ui.label(
                            egui::RichText::new("Traduciendo…")
                                .size(12.0)
                                .color(palette.muted),
                        );
                    } else if let Some(error) = self.error.clone() {
                        let missing = error.to_lowercase().contains("modelo");
                        ui.label(
                            egui::RichText::new(if missing {
                                "Instala el modelo"
                            } else {
                                "No se pudo traducir"
                            })
                            .size(12.0)
                            .color(ui.visuals().error_fg_color),
                        )
                        .on_hover_text(&error);
                        if ui
                            .add(mobile::primary(
                                if missing { "Modelos" } else { "Reintentar" },
                                &palette,
                            ))
                            .clicked()
                        {
                            if missing {
                                open_models = true;
                            } else {
                                self.retry();
                                ui.ctx().request_repaint();
                            }
                        }
                        if !missing && ui.add(mobile::action("Detalles")).clicked() {
                            self.show_mobile_error = true;
                        }
                    } else if !ready {
                        ui.label(
                            egui::RichText::new("Falta modelo offline")
                                .size(12.0)
                                .color(ui.visuals().warn_fg_color),
                        );
                        if ui.add(mobile::primary("Modelos", &palette)).clicked() {
                            open_models = true;
                        }
                    } else {
                        let text = if !self.translated_text.is_empty() {
                            "Traducción lista"
                        } else if self.source_text.is_empty() {
                            "Escribe o pega texto"
                        } else {
                            "Pulsa Escribir para editar"
                        };
                        ui.label(egui::RichText::new(text).size(12.0).color(palette.muted));
                    }
                });
            },
        );
        if self.show_mobile_error {
            let mut open = self.show_mobile_error;
            egui::Window::new("Error al traducir")
                .open(&mut open)
                .default_width((ui.ctx().screen_rect().width() - 24.0).max(180.0))
                .max_width((ui.ctx().screen_rect().width() - 24.0).max(180.0))
                .max_height((ui.ctx().screen_rect().height() - 48.0).max(100.0))
                .show(ui.ctx(), |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(self.error.as_deref().unwrap_or("Sin error"));
                    });
                });
            self.show_mobile_error = open;
        }
        open_models
    }

    fn mobile_source(&mut self, ui: &mut Ui, height: f32) {
        use super::{desktop::Palette, mobile};
        let palette = Palette::new(ui.visuals().dark_mode);
        mobile::fixed(ui, height, |ui| {
            #[cfg(target_os = "android")]
            let mut edit_requested = false;
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.label(mobile::title("Original"));
                #[cfg(target_os = "android")]
                if ui.add(mobile::primary("Escribir", &palette)).clicked() {
                    edit_requested = true;
                }
                #[cfg(not(target_os = "android"))]
                if ui.add(mobile::primary("Escribir", &palette)).clicked() {
                    ui.memory_mut(|m| m.request_focus(egui::Id::new("mobile-source")));
                }
                if ui.add(mobile::action("Pegar")).clicked() {
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::read_clipboard(ui.ctx()) {
                        self.error = Some(e.to_string());
                    }
                    #[cfg(not(target_os = "android"))]
                    match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
                        Ok(text) => self.set_text(text, SourceType::Clipboard),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
                if ui.add(mobile::action("Limpiar")).clicked() {
                    self.clear();
                }
            });
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), ui.available_height().max(0.0)),
                egui::Sense::click(),
            );
            mobile::paint_card(ui, rect, &palette, true);
            let inner = rect.shrink2(egui::vec2(
                4.0_f32.min(rect.width() * 0.5),
                4.0_f32.min(rect.height() * 0.5),
            ));
            #[allow(deprecated)]
            let mut child = ui.child_ui(inner, egui::Layout::top_down(egui::Align::Min), None);
            child.set_clip_rect(inner.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("mobile-source-scroll")
                .max_height(inner.height())
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    #[cfg(target_os = "android")]
                    {
                        let display = if self.source_text.is_empty() {
                            "Pulsa aquí para escribir o pegar texto"
                        } else {
                            self.source_text.as_str()
                        };
                        let label = egui::Label::new(display).wrap().sense(egui::Sense::click());
                        if ui.add(label).clicked() {
                            edit_requested = true;
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let changed = ui
                            .add(
                                egui::TextEdit::multiline(&mut self.source_text)
                                    .id(egui::Id::new("mobile-source"))
                                    .hint_text("Escribe aquí…")
                                    .desired_rows(1)
                                    .desired_width(f32::INFINITY)
                                    .frame(false),
                            )
                            .changed();
                        if changed {
                            self.source_type = Some(SourceType::Text);
                        }
                    }
                });
            #[cfg(target_os = "android")]
            if (edit_requested || response.clicked()) && !crate::android_bridge::editor_active() {
                if let Err(e) = crate::android_bridge::edit_text(ui.ctx(), self.source_text.clone())
                {
                    self.error = Some(e.to_string());
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = response;
        });
    }

    fn mobile_output(&mut self, ui: &mut Ui, height: f32) {
        use super::{desktop::Palette, mobile};
        let palette = Palette::new(ui.visuals().dark_mode);
        mobile::fixed(ui, height, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.label(mobile::title("Traducción"));
                if ui
                    .add_enabled(!self.translated_text.is_empty(), mobile::action("Copiar"))
                    .clicked()
                {
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::copy_clipboard(
                        ui.ctx(),
                        self.translated_text.clone(),
                    ) {
                        self.error = Some(e.to_string());
                    }
                    #[cfg(not(target_os = "android"))]
                    ui.ctx().copy_text(self.translated_text.clone());
                }
            });
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), ui.available_height().max(0.0)),
                egui::Sense::hover(),
            );
            mobile::paint_card(ui, rect, &palette, true);
            let inner = rect.shrink2(egui::vec2(
                4.0_f32.min(rect.width() * 0.5),
                4.0_f32.min(rect.height() * 0.5),
            ));
            #[allow(deprecated)]
            let mut child = ui.child_ui(inner, egui::Layout::top_down(egui::Align::Min), None);
            child.set_clip_rect(inner.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("mobile-output-scroll")
                .max_height(inner.height())
                .auto_shrink([false, false])
                .show(&mut child, |ui| {
                    if self.translated_text.is_empty() {
                        ui.weak("La traducción aparecerá aquí");
                    } else {
                        ui.add(egui::Label::new(&self.translated_text).wrap());
                    }
                });
        });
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
