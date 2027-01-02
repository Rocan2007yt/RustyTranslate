use crate::{
    app::AppState,
    lang::Language,
    translation::model_catalog::{catalog, install, ModelSpec},
};
use egui::Ui;
use std::sync::mpsc::{self, Receiver, TryRecvError};

enum Update {
    Progress(f32),
    Finished(Result<(), String>),
}
#[derive(Default)]
pub struct ModelsPanel {
    active: Option<(String, Receiver<Update>)>,
    progress: f32,
    result: Option<String>,
    result_is_error: bool,
    result_pair: Option<String>,
    desktop_filter: String,
    selected: usize,
    installed: bool,
    #[cfg(test)]
    test_sender: Option<mpsc::Sender<Update>>,
}
impl ModelsPanel {
    pub fn poll(&mut self) {
        if let Some((pair, rx)) = &self.active {
            loop {
                match rx.try_recv() {
                    Ok(Update::Progress(value)) => self.progress = value,
                    Ok(Update::Finished(result)) => {
                        self.result_pair = Some(pair.clone());
                        self.result_is_error = result.is_err();
                        self.result = Some(match result {
                            Ok(()) => {
                                self.installed = true;
                                "Modelo instalado. Ya puedes traducir sin internet.".into()
                            }
                            Err(e) => format!("No se pudo instalar: {e}"),
                        });
                        self.active = None;
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        self.result_pair = Some(pair.clone());
                        self.result_is_error = true;
                        self.result = Some("La instalación se interrumpió.".into());
                        self.active = None;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
        }
    }
    pub fn take_installed(&mut self) -> bool {
        std::mem::take(&mut self.installed)
    }

    pub fn select_for_current(&mut self, state: &AppState) {
        let settings = state.settings.read();
        let from = if settings.translation.source_lang == Language::Auto {
            Language::Spanish
        } else {
            settings.translation.source_lang
        };
        let pair = format!(
            "{}-{}",
            from.code(),
            settings.translation.target_lang.code()
        );
        self.selected = catalog()
            .iter()
            .position(|m| m.pair == pair)
            .or_else(|| catalog().iter().position(|m| m.pair == "es-en"))
            .unwrap_or(0);
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) {
        use super::{desktop::Palette, mobile};
        self.poll();
        let palette = Palette::new(ui.visuals().dark_mode);
        let specs = catalog();
        let installed_pairs = state.model_manager.opus_pairs();
        let installed_count = specs
            .iter()
            .filter(|spec| {
                installed_pairs
                    .iter()
                    .any(|(from, to)| spec.pair == format!("{}-{}", from.code(), to.code()))
            })
            .count();
        mobile::fixed(ui, 56.0, |ui| {
            ui.label(
                egui::RichText::new("Modelos offline")
                    .size(18.0)
                    .strong()
                    .color(palette.text),
            );
            ui.label(
                egui::RichText::new(format!("{} de {} instalados", installed_count, specs.len()))
                    .size(12.0)
                    .color(palette.muted),
            );
        });
        mobile::list(ui, "mobile_models_content", |ui| {
            if let Some((pair, _)) = &self.active {
                ui.label(format!("Descargando {pair}…"));
                ui.add(
                    egui::ProgressBar::new(self.progress.clamp(0.0, 1.0))
                        .fill(palette.accent)
                        .show_percentage(),
                );
            }
            if let Some(result) = &self.result {
                let color = if self.result_is_error {
                    ui.visuals().error_fg_color
                } else {
                    palette.text
                };
                ui.label(egui::RichText::new(result).color(color));
            }
            if self.active.is_some() || self.result.is_some() {
                ui.separator();
            }
            ui.label(mobile::title("Catálogo de idiomas"));
            ui.label(
                egui::RichText::new("Descarga el modelo una vez. Después traduce sin internet.")
                    .size(12.0)
                    .color(palette.muted),
            );
            if specs.is_empty() {
                ui.label("No hay modelos disponibles");
                return;
            }
            self.selected = self.selected.min(specs.len() - 1);
            egui::ComboBox::from_id_salt("mobile_model_pair")
                .width((ui.available_width() - 12.0).max(100.0))
                .selected_text(model_title(&specs[self.selected]))
                .show_ui(ui, |ui| {
                    for (idx, spec) in specs.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, idx, model_title(spec));
                    }
                });
            let spec = &specs[self.selected];
            let (a, b) = spec.pair.split_once('-').unwrap_or(("", ""));
            let installed = state
                .model_manager
                .opus_pair_path(Language::from_code(a), Language::from_code(b))
                .is_some();
            ui.label(format!(
                "{:.0} MB · Verificación SHA-256",
                spec.size() as f64 / 1e6
            ));
            if installed {
                ui.colored_label(palette.accent, "Instalado · Listo para traducir");
            } else if ui
                .add_enabled(
                    self.active.is_none(),
                    mobile::primary("Descargar modelo", &palette)
                        .min_size(egui::vec2(ui.available_width(), 40.0)),
                )
                .clicked()
            {
                self.start(ui.ctx(), state, spec.clone());
            }
            ui.separator();
            ui.small("Si no existe un modelo directo, instala los dos pares vía inglés.");
        });
    }

    pub(crate) fn show_desktop(
        &mut self,
        ui: &mut Ui,
        state: &AppState,
        palette: &super::desktop::Palette,
    ) {
        let specs = catalog();
        let available = specs
            .iter()
            .filter(|spec| model_is_installed(state, spec))
            .count();
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new(format!("{available} de {} instalados", specs.len())).strong().size(18.0));
            ui.label(egui::RichText::new("Descarga una vez los idiomas que necesitas. La traducción y el OCR se ejecutan localmente; tu texto nunca se envía al proveedor.").size(14.0).color(palette.muted));
            ui.separator();
            ui.label("Directorio de modelos");
            ui.add(egui::Label::new(egui::RichText::new(state.model_manager.translation_models_dir().display().to_string()).size(12.0).color(palette.muted)).wrap().selectable(true));
            if let Some((pair, _)) = &self.active {
                ui.add_space(8.0);
                ui.horizontal(|ui| { ui.spinner(); ui.label(format!("Descargando {pair}…")); });
                ui.add(egui::ProgressBar::new(self.progress.clamp(0.0,1.0)).fill(palette.accent).show_percentage());
            }
            if let Some(result) = &self.result {
                ui.add_space(8.0);
                let color = if self.result_is_error { ui.visuals().error_fg_color } else { palette.text };
                ui.label(egui::RichText::new(result).color(color));
            }
        });
        ui.add_space(8.0);
        palette.card().show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(egui::RichText::new("Catálogo de idiomas").strong().size(18.0));
            ui.label(egui::RichText::new("Cada modelo incluye verificación SHA-256. Si no existe un modelo directo, instala los dos pares vía inglés.").size(13.0).color(palette.muted));
            ui.add(egui::TextEdit::singleline(&mut self.desktop_filter).hint_text("Buscar idioma o código…").desired_width(f32::INFINITY));
            let query = self.desktop_filter.trim().to_lowercase();
            // The recommendation is drawn first, but every existing catalog entry stays available.
            let mut rows: Vec<_> = specs.iter().enumerate().filter(|(_,spec)| {
                let title = model_title(spec);
                query.is_empty() || title.to_lowercase().contains(&query) || spec.pair.contains(&query)
            }).collect();
            rows.sort_by_key(|(idx,_)| *idx != self.selected);
            ui.label(egui::RichText::new(format!("{} modelos encontrados", rows.len())).size(12.0).color(palette.muted));
            if rows.is_empty() {
                ui.label("No se encontraron modelos con esa búsqueda.");
            }
            for (idx, spec) in rows {
                let ready = model_is_installed(state, spec);
                let active = self.active.as_ref().is_some_and(|(pair,_)| pair == &spec.pair);
                egui::Frame::none().fill(palette.inset)
                    .stroke(egui::Stroke::new(1.0_f32, if idx == self.selected { palette.accent } else { palette.border }))
                    .rounding(8.0).inner_margin(egui::Margin::same(8.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.vertical(|ui| {
                                ui.label(egui::RichText::new(model_title(spec)).size(16.0).strong());
                                let hint = format!("{:.0} MB · {}{}",spec.size() as f64 / 1e6, spec.pair, if idx == self.selected {" · Recomendado"} else {""});
                                ui.label(egui::RichText::new(hint).size(12.0).color(palette.muted));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ready {
                                    ui.label(egui::RichText::new("Instalado").strong().color(palette.text));
                                } else if active {
                                    ui.add(egui::ProgressBar::new(self.progress.clamp(0.0,1.0)).desired_width(112.0).fill(palette.accent).show_percentage());
                                } else if ui.add_enabled(self.active.is_none(), egui::Button::new("Descargar").rounding(8.0).min_size(egui::vec2(104.0,32.0))).clicked() {
                                    self.start(ui.ctx(),state,spec.clone());
                                }
                            });
                        });
                        if self.result_is_error && self.result_pair.as_deref() == Some(spec.pair.as_str()) {
                            if let Some(result) = &self.result {
                                ui.colored_label(ui.visuals().error_fg_color, result);
                            }
                        }
                    });
            }
        });
    }

    #[cfg(test)]
    pub(crate) fn set_test_desktop_status(&mut self, progress: Option<f32>, error: Option<String>) {
        self.result = error;
        self.result_pair = self.result.as_ref().map(|_| "es-en".into());
        self.result_is_error = self.result.is_some();
        self.active = None;
        self.test_sender = None;
        if let Some(progress) = progress {
            let (tx, rx) = mpsc::channel();
            self.active = Some(("es-en".into(), rx));
            self.test_sender = Some(tx);
            self.progress = progress;
        }
    }

    fn start(&mut self, ctx: &egui::Context, state: &AppState, spec: ModelSpec) {
        let (tx, rx) = mpsc::channel();
        let root = state.model_manager.translation_models_dir().to_owned();
        let ctx = ctx.clone();
        let pair = spec.pair.clone();
        self.active = Some((pair, rx));
        self.progress = 0.0;
        self.result = None;
        self.result_pair = None;
        self.result_is_error = false;
        std::thread::spawn(move || {
            let result = install(&root, &spec, |value| {
                let _ = tx.send(Update::Progress(value));
                ctx.request_repaint();
            });
            let _ = tx.send(Update::Finished(result.map_err(|e| e.to_string())));
            ctx.request_repaint();
        });
    }
}

fn model_title(spec: &ModelSpec) -> String {
    let (a, b) = spec.pair.split_once('-').unwrap_or(("", ""));
    format!(
        "{} a {}",
        super::desktop::language_label(Language::from_code(a)),
        super::desktop::language_label(Language::from_code(b))
    )
}

fn model_is_installed(state: &AppState, spec: &ModelSpec) -> bool {
    let Some((a, b)) = spec.pair.split_once('-') else {
        return false;
    };
    state
        .model_manager
        .opus_pair_path(Language::from_code(a), Language::from_code(b))
        .is_some()
}
