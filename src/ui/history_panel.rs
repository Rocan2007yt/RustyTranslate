//! Panel de historial de traducciones

use crate::app::AppState;
use egui::{RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub struct HistoryPanel {
    filter_text: String,
    selected: Option<uuid::Uuid>,
    clear_confirmation: bool,
    status: Option<String>,
}

impl HistoryPanel {
    pub fn new() -> Self {
        Self {
            filter_text: String::new(),
            selected: None,
            clear_confirmation: false,
            status: None,
        }
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) {
        use super::{desktop::Palette, mobile};
        let palette = Palette::new(ui.visuals().dark_mode);
        let short = ui.available_height() < 300.0;
        mobile::fixed(
            ui,
            if cfg!(target_os = "android") || short {
                96.0
            } else {
                136.0
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Historial")
                            .size(18.0)
                            .strong()
                            .color(palette.text),
                    );
                    ui.label(
                        RichText::new(format!("{} registros", state.history.read().len()))
                            .size(12.0)
                            .color(palette.muted),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.add(mobile::action("Limpiar")).clicked() {
                        self.clear_confirmation = true;
                    }
                    if self.selected.is_some() && ui.add(mobile::action("Volver")).clicked() {
                        self.selected = None;
                    }
                    #[cfg(target_os = "android")]
                    if ui.add(mobile::primary("Buscar", &palette)).clicked() {
                        if let Err(e) = crate::android_bridge::edit_history_filter(
                            ui.ctx(),
                            self.filter_text.clone(),
                        ) {
                            self.status = Some(e.to_string());
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    if short {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.filter_text)
                                .hint_text("Buscar…")
                                .desired_width(ui.available_width().max(48.0)),
                        );
                    }
                });
                #[cfg(not(target_os = "android"))]
                if !short {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.filter_text)
                            .hint_text("Buscar…")
                            .desired_width(f32::INFINITY),
                    );
                }
            },
        );
        mobile::list(ui, "mobile_history_records", |ui| {
            if !self.filter_text.is_empty() && ui.add(mobile::action("Quitar filtro")).clicked() {
                self.filter_text.clear();
            }
            if self.clear_confirmation {
                ui.label("¿Eliminar el historial?");
                ui.horizontal(|ui| {
                    if ui.add(mobile::primary("Confirmar", &palette)).clicked() {
                        state.history.write().clear();
                        state.ui_state.write().history_changed = true;
                        self.selected = None;
                        self.clear_confirmation = false;
                    }
                    if ui.add(mobile::action("Cancelar")).clicked() {
                        self.clear_confirmation = false;
                    }
                });
                ui.separator();
            }
            if let Some(status) = &self.status {
                ui.small(status);
            }
            let filter = self.filter_text.to_lowercase();
            let records: Vec<_> = state
                .history
                .read()
                .iter()
                .filter(|r| {
                    r.source_text.to_lowercase().contains(&filter)
                        || r.translated_text.to_lowercase().contains(&filter)
                })
                .cloned()
                .collect();
            if let Some(record) = records.iter().find(|r| Some(r.id) == self.selected) {
                if ui.add(mobile::action("Copiar traducción")).clicked() {
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::copy_clipboard(
                        ui.ctx(),
                        record.translated_text.clone(),
                    ) {
                        self.status = Some(e.to_string());
                    }
                    #[cfg(not(target_os = "android"))]
                    ui.ctx().copy_text(record.translated_text.clone());
                }
                ui.label(mobile::title("Original"));
                ui.add(egui::Label::new(&record.source_text).wrap());
                ui.separator();
                ui.label(mobile::title("Traducción"));
                ui.add(egui::Label::new(&record.translated_text).wrap());
            } else {
                self.selected = None;
                for record in &records {
                    let text = format!(
                        "{} a {} · {}",
                        record.source_lang.code(),
                        record.target_lang.code(),
                        preview(&record.source_text)
                    );
                    let button = egui::Button::new(text)
                        .wrap()
                        .min_size(egui::vec2(ui.available_width(), 40.0))
                        .rounding(8.0);
                    if ui.add(button).clicked() {
                        self.selected = Some(record.id);
                    }
                }
                if records.is_empty() {
                    ui.label(RichText::new("No hay traducciones guardadas.").color(palette.muted));
                }
            }
        });
    }

    pub fn set_mobile_filter(&mut self, filter: String) {
        self.filter_text = filter;
        self.selected = None;
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        ui.separator();

        // Filtro
        ui.horizontal(|ui| {
            ui.label("Buscar:");
            ui.text_edit_singleline(&mut self.filter_text);
        });
        ui.separator();

        // Toolbar
        ui.horizontal_wrapped(|ui| {
            let count = state.history.read().len();
            ui.label(format!("{} traducciones", count));
            if ui.button("Limpiar").clicked() {
                self.clear_confirmation = true;
            }
            #[cfg(not(target_os = "android"))]
            if ui.button("Exportar JSON").clicked() {
                self.status = Some(export_history(state, false));
            }
            #[cfg(not(target_os = "android"))]
            if ui.button("Exportar CSV").clicked() {
                self.status = Some(export_history(state, true));
            }
        });
        ui.separator();

        if self.clear_confirmation {
            ui.horizontal_wrapped(|ui| {
                ui.label("¿Eliminar todo el historial local?");
                if ui.button("Confirmar").clicked() {
                    state.history.write().clear();
                    state.ui_state.write().history_changed = true;
                    self.selected = None;
                    self.clear_confirmation = false;
                }
                if ui.button("Cancelar").clicked() {
                    self.clear_confirmation = false;
                }
            });
        }
        if let Some(status) = &self.status {
            ui.small(status);
        }

        // Tabla
        let history = state.history.read();
        let records: Vec<_> = history
            .iter()
            .filter(|r| {
                r.source_text
                    .to_lowercase()
                    .contains(&self.filter_text.to_lowercase())
                    || r.translated_text
                        .to_lowercase()
                        .contains(&self.filter_text.to_lowercase())
            })
            .cloned()
            .collect();
        drop(history);

        if records.is_empty() {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("Historial vacío")
                        .size(16.0)
                        .color(ui.style().visuals.weak_text_color()),
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .max_height(240.0)
            .show(ui, |ui| {
                TableBuilder::new(ui)
                    .striped(true)
                    .column(Column::auto().at_least(40.0))
                    .column(Column::auto().at_least(80.0))
                    .column(Column::auto().at_least(100.0))
                    .column(Column::remainder().at_least(200.0))
                    .header(24.0, |mut header| {
                        header.col(|ui| {
                            ui.strong("#");
                        });
                        header.col(|ui| {
                            ui.strong("Hora");
                        });
                        header.col(|ui| {
                            ui.strong("Idiomas");
                        });
                        header.col(|ui| {
                            ui.strong("Texto");
                        });
                    })
                    .body(|mut body| {
                        for (idx, record) in records.iter().enumerate() {
                            body.row(28.0, |mut row| {
                                row.col(|ui| {
                                    ui.small(idx.to_string());
                                });
                                row.col(|ui| {
                                    ui.small(record.timestamp.format("%H:%M:%S").to_string());
                                });
                                row.col(|ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(record.source_lang.flag());
                                        ui.label("→");
                                        ui.label(record.target_lang.flag());
                                    });
                                });
                                row.col(|ui| {
                                    let display = preview(&record.source_text);
                                    if ui
                                        .selectable_label(self.selected == Some(record.id), display)
                                        .clicked()
                                    {
                                        self.selected = Some(record.id);
                                    }
                                });
                            });
                        }
                    });
            });
        if let Some(record) = records.iter().find(|r| Some(r.id) == self.selected) {
            ui.separator();
            ui.label("Original:");
            ui.label(&record.source_text);
            ui.label("Traducción:");
            ui.label(&record.translated_text);
            if ui.button("Copiar traducción").clicked() {
                #[cfg(target_os = "android")]
                if let Err(e) =
                    crate::android_bridge::copy_clipboard(ui.ctx(), record.translated_text.clone())
                {
                    self.status = Some(e.to_string());
                }
                #[cfg(not(target_os = "android"))]
                ui.ctx().copy_text(record.translated_text.clone());
            }
        }
    }
}

impl Default for HistoryPanel {
    fn default() -> Self {
        Self::new()
    }
}

fn preview(text: &str) -> String {
    let mut chars = text.chars();
    let mut preview: String = chars.by_ref().take(80).collect();
    if chars.next().is_some() {
        preview.push_str("...");
    }
    preview
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_preserves_utf8_boundaries() {
        let text = format!("{}é🌍", "a".repeat(79));
        assert_eq!(preview(&text), format!("{}é...", "a".repeat(79)));
    }
}

#[cfg(not(target_os = "android"))]
fn export_history(state: &AppState, csv_format: bool) -> String {
    let extension = if csv_format { "csv" } else { "json" };
    let Some(path) = rfd::FileDialog::new()
        .set_file_name(format!("rustytranslate-history.{extension}"))
        .add_filter(extension, &[extension])
        .save_file()
    else {
        return "Exportación cancelada".into();
    };
    let records = state.history.read().clone();
    let result = (|| -> anyhow::Result<()> {
        let data = if csv_format {
            let mut writer = csv::Writer::from_writer(Vec::new());
            writer.write_record(["fecha", "origen", "destino", "texto", "traduccion"])?;
            for record in &records {
                // Force potential spreadsheet formula cells to be plain text.
                fn safe(text: &str) -> String {
                    if text.starts_with(['=', '+', '-', '@', char::from(9), char::from(13)]) {
                        format!("'{text}")
                    } else {
                        text.to_owned()
                    }
                }
                writer.serialize((
                    record.timestamp.to_rfc3339(),
                    record.source_lang.code(),
                    record.target_lang.code(),
                    safe(&record.source_text),
                    safe(&record.translated_text),
                ))?;
            }
            writer.into_inner().map_err(|e| anyhow::anyhow!("{e}"))?
        } else {
            serde_json::to_vec_pretty(&records)?
        };
        crate::utils::atomic_write(&path, &data)?;
        Ok(())
    })();
    match result {
        Ok(()) => format!("Historial exportado a {}", path.display()),
        Err(e) => format!("No se pudo exportar: {e}"),
    }
}
