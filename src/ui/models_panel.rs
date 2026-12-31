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
    open: bool,
    active: Option<(String, Receiver<Update>)>,
    progress: f32,
    result: Option<String>,
    selected: usize,
    installed: bool,
}
impl ModelsPanel {
    pub fn open(&mut self) {
        self.open = true;
    }
    pub fn poll(&mut self) {
        if let Some((_, rx)) = &self.active {
            loop {
                match rx.try_recv() {
                    Ok(Update::Progress(value)) => self.progress = value,
                    Ok(Update::Finished(result)) => {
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
        self.poll();
        ui.heading("Modelos offline");
        ui.label("Descarga el idioma una vez. Después, traduce sin internet.");
        ui.add_space(6.0);
        let specs = catalog();
        if specs.is_empty() {
            ui.label("No hay modelos disponibles");
            return;
        }
        self.selected = self.selected.min(specs.len() - 1);
        let title = |spec: &ModelSpec| {
            let (a, b) = spec.pair.split_once('-').unwrap_or(("", ""));
            format!(
                "{} → {}",
                Language::from_code(a).name(),
                Language::from_code(b).name()
            )
        };
        egui::ComboBox::from_id_salt("mobile_model_pair")
            .width((ui.available_width() - 12.0).max(100.0))
            .selected_text(title(&specs[self.selected]))
            .show_ui(ui, |ui| {
                for (idx, spec) in specs.iter().enumerate() {
                    ui.selectable_value(&mut self.selected, idx, title(spec));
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
            ui.colored_label(
                egui::Color32::LIGHT_GREEN,
                "Instalado · Listo para traducir",
            );
        } else if ui
            .add_enabled(
                self.active.is_none(),
                egui::Button::new("Descargar modelo")
                    .min_size(egui::vec2(ui.available_width(), 40.0)),
            )
            .clicked()
        {
            self.start(ui.ctx(), state, spec.clone());
        }
        if let Some((pair, _)) = &self.active {
            ui.label(format!("Descargando {pair}…"));
            ui.add(egui::ProgressBar::new(self.progress).show_percentage());
        }
        if let Some(result) = &self.result {
            ui.label(result);
        }
        ui.separator();
        ui.small("Si no existe un modelo directo, instala los dos pares vía inglés.");
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        self.poll();
        if !self.open {
            return;
        }
        let mut open = self.open;
        egui::Window::new("Modelos offline").open(&mut open).default_width(430.0).show(ui.ctx(),|ui|{
            ui.label("Descarga una vez los modelos que necesites. La traducción y el OCR se ejecutan localmente; el texto nunca se envía al proveedor.");
            ui.small(format!("Directorio: {}",state.model_manager.translation_models_dir().display()));
            if let Some((pair,_))=&self.active{
                ui.label(format!("Descargando {pair}..."));
                ui.add(egui::ProgressBar::new(self.progress).show_percentage());
            }
            if let Some(result)=&self.result{ui.label(result);}
            egui::ScrollArea::vertical().max_height(380.0).show(ui,|ui|{
                for spec in catalog(){
                    let Some((from,to))=spec.pair.split_once('-') else {continue;};
                    let (from,to)=(Language::from_code(from),Language::from_code(to));
                    let installed=state.model_manager.opus_pair_path(from,to).is_some();
                    ui.horizontal_wrapped(|ui|{
                        ui.label(format!("{} → {} ({:.0} MB)",from.name(),to.name(),spec.size() as f64/1e6));
                        if installed{ui.label("✅ Instalado");}
                        else if ui.add_enabled(self.active.is_none(),egui::Button::new("Descargar")).clicked(){
                            self.start(ui.ctx(),state,spec.clone());
                        }
                    });
                }
            });
            ui.separator();
            ui.small("Cuando no existe un modelo directo, la app puede usar dos modelos vía inglés. No todos los idiomas disponen de un modelo verificado en ambas direcciones.");
        });
        self.open = open;
    }
    fn start(&mut self, ctx: &egui::Context, state: &AppState, spec: ModelSpec) {
        let (tx, rx) = mpsc::channel();
        let root = state.model_manager.translation_models_dir().to_owned();
        let ctx = ctx.clone();
        let pair = spec.pair.clone();
        self.active = Some((pair, rx));
        self.progress = 0.0;
        self.result = None;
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
