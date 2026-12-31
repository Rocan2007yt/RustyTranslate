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
}
impl ModelsPanel {
    pub fn open(&mut self) {
        self.open = true;
    }
    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        if let Some((_, rx)) = &self.active {
            loop {
                match rx.try_recv() {
                    Ok(Update::Progress(value)) => self.progress = value,
                    Ok(Update::Finished(result)) => {
                        self.result = Some(match result {
                            Ok(()) => "Modelo instalado. Ya puedes traducir sin internet.".into(),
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
