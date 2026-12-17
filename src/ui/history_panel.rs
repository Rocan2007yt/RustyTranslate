//! Panel de historial de traducciones

use crate::app::AppState;
use egui::{RichText, Ui};
use egui_extras::{Column, TableBuilder};

pub struct HistoryPanel {
    filter_text: String,
}

impl HistoryPanel {
    pub fn new() -> Self {
        Self {
            filter_text: String::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        ui.heading("📜 Historial de Traducciones");
        ui.separator();

        // Filtro
        ui.horizontal(|ui| {
            ui.label("🔍 Buscar:");
            ui.text_edit_singleline(&mut self.filter_text);
        });
        ui.separator();

        // Toolbar
        ui.horizontal(|ui| {
            let history = state.history.read();
            ui.label(format!("📊 {} traducciones", history.len()));
            if ui.button("🗑️ Limpiar").clicked() {
                state.history.write().clear();
            }
        });
        ui.separator();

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

        if records.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Historial vacío")
                        .size(16.0)
                        .color(ui.style().visuals.weak_text_color()),
                );
            });
            return;
        }

        egui::ScrollArea::vertical().show(ui, |ui| {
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
                                let display = if record.source_text.len() > 80 {
                                    format!("{}...", &record.source_text[..80])
                                } else {
                                    record.source_text.clone()
                                };
                                ui.small(display);
                            });
                        });
                    }
                });
        });
    }
}

impl Default for HistoryPanel {
    fn default() -> Self {
        Self::new()
    }
}
