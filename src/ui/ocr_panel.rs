//! Panel OCR: carga, vista previa reutilizada y un único trabajo activo.
use crate::app::{AppState, SourceType, TranslationRecord};
use crate::lang::Language;
use crate::ocr::OcrResult;
use egui::{RichText, Ui, Vec2};
use image::RgbaImage;
use std::sync::{
    mpsc::{self, Receiver, TryRecvError},
    Arc,
};
use std::time::Instant;

struct Recognition {
    ocr: OcrResult,
    translation: Option<Result<TranslationRecord, String>>,
}

enum JobEvent {
    Recognized(OcrResult),
    Finished(Result<TranslationRecord, String>),
    Failed(String),
}

#[derive(Default)]
pub struct OcrPanel {
    image: Option<Arc<RgbaImage>>,
    texture: Option<egui::TextureHandle>,
    result: Option<Recognition>,
    error: Option<String>,
    generation: u64,
    active: Option<(u64, Receiver<JobEvent>)>,
    #[cfg(test)]
    process_rect: Option<egui::Rect>,
    #[cfg(test)]
    results_rect: Option<egui::Rect>,
}

impl OcrPanel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_image(&mut self, image: RgbaImage) {
        self.clear();
        if image.width() != 0 && image.height() != 0 {
            self.image = Some(Arc::new(image));
        } else {
            self.error = Some("La imagen está vacía".into());
        }
    }

    pub fn report_image_error(&mut self, message: String) {
        self.clear();
        self.error = Some(message);
    }

    fn clear(&mut self) {
        self.image = None;
        self.texture = None;
        self.result = None;
        self.error = None;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        ui.separator();
        let ocr_ready = state.ocr_engine.is_ready();
        ui.label(if ocr_ready {
            "Listo"
        } else {
            "OCR no disponible: comprueba el motor y los modelos."
        });
        ui.separator();

        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 160.0), egui::Sense::click());
        let painter = ui.painter();
        let bg_color = if response.hovered() {
            ui.style().visuals.widgets.hovered.bg_fill
        } else {
            ui.style().visuals.extreme_bg_color
        };
        painter.rect_filled(rect, 8.0, bg_color);
        painter.rect_stroke(
            rect,
            8.0,
            ui.style().visuals.widgets.noninteractive.bg_stroke,
        );
        let hint = if cfg!(target_os = "android") {
            "Pulsa para seleccionar una imagen"
        } else {
            "Arrastra una imagen aquí\no pulsa para seleccionar"
        };
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            hint,
            egui::FontId::proportional(14.0),
            ui.style().visuals.text_color(),
        );

        #[cfg(target_os = "android")]
        if response.clicked() {
            if let Err(e) = crate::android_bridge::pick_image(ui.ctx()) {
                self.error = Some(e.to_string());
            }
        }

        #[cfg(not(target_os = "android"))]
        {
            if response.clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(
                        "Imágenes",
                        &["png", "jpg", "jpeg", "bmp", "tiff", "webp", "gif"],
                    )
                    .pick_file()
                {
                    match crate::utils::image::load_image(path) {
                        Ok(img) => self.load_image(img),
                        Err(e) => self.error = Some(format!("No se pudo abrir la imagen: {e}")),
                    }
                }
            }
            if let Some(file) = ui.ctx().input(|i| i.raw.dropped_files.first().cloned()) {
                let image = match (file.path, file.bytes) {
                    (Some(path), _) => crate::utils::image::load_image(path),
                    (_, Some(bytes)) => crate::utils::image::load_image_bytes(&bytes),
                    _ => return,
                };
                match image {
                    Ok(img) => self.load_image(img),
                    Err(e) => self.error = Some(format!("No se pudo abrir la imagen: {e}")),
                }
            }
            if ui.button("Pegar imagen").clicked() {
                match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_image()) {
                    Ok(data) => {
                        if let Some(img) = RgbaImage::from_raw(
                            data.width as u32,
                            data.height as u32,
                            data.bytes.into_owned(),
                        ) {
                            self.load_image(img);
                        }
                    }
                    Err(e) => {
                        self.error =
                            Some(format!("No se pudo leer la imagen del portapapeles: {e}"))
                    }
                }
            }
        }

        self.poll_result(state);

        if let Some(img) = &self.image {
            ui.separator();
            ui.label("Imagen cargada:");
            if self.texture.is_none() {
                // Limit the preview texture; OCR still receives the original image.
                let preview = thumbnail(img, 1600);
                self.texture = Some(ui.ctx().load_texture(
                    "ocr_preview",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [preview.width() as usize, preview.height() as usize],
                        preview.as_raw(),
                    ),
                    egui::TextureOptions::LINEAR,
                ));
            }
            if let Some(texture) = &self.texture {
                let max_width = ui.available_width().min(600.0);
                let aspect = img.height() as f32 / img.width() as f32;
                let width = max_width.min(400.0 / aspect);
                ui.image((texture.id(), Vec2::new(width, width * aspect)));
            }
            ui.small(format!("{}x{} px", img.width(), img.height()));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        self.active.is_none(),
                        egui::Button::new(RichText::new("Procesar OCR").size(16.0)),
                    )
                    .clicked()
                {
                    self.start_job(ui.ctx(), state);
                }
                if ui.button("Limpiar").clicked() {
                    self.clear();
                }
            });
        }
        if self.active.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Procesando imagen...");
            });
        }
        if let Some(e) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if let Some(result) = &self.result {
            ui.separator();
            ui.heading("Resultado OCR");
            ui.label(&result.ocr.text);
            if ui.button("Copiar texto OCR").clicked() {
                copy_text(ui.ctx(), result.ocr.text.clone());
            }
            match &result.translation {
                Some(Ok(record)) => {
                    ui.heading("Traducción");
                    ui.label(&record.translated_text);
                    if ui.button("Copiar traducción").clicked() {
                        copy_text(ui.ctx(), record.translated_text.clone());
                    }
                }
                Some(Err(e)) => {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("OCR terminado; traducción no disponible: {e}"),
                    );
                }
                None => {
                    ui.label("Traduciendo texto reconocido…");
                }
            }
        }
    }

    pub(crate) fn poll_result(&mut self, state: &AppState) {
        // Publish OCR immediately. Translation is separate and must never
        // hide detected text, even when the offline model is slow or absent.
        loop {
            let Some((generation, rx)) = &self.active else {
                break;
            };
            let generation = *generation;
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    JobEvent::Failed("El motor OCR se detuvo".into())
                }
            };
            let terminal = !matches!(&event, JobEvent::Recognized(_));
            if generation == self.generation {
                match event {
                    JobEvent::Recognized(ocr) => {
                        self.result = Some(Recognition {
                            ocr,
                            translation: None,
                        })
                    }
                    JobEvent::Finished(translation) => {
                        if let Ok(record) = &translation {
                            state.record_translation(record.clone());
                            state.ui_state.write().history_changed = true;
                        }
                        if let Some(result) = &mut self.result {
                            result.translation = Some(translation);
                        }
                    }
                    JobEvent::Failed(error) => self.error = Some(error),
                }
            }
            if terminal {
                self.active = None;
                break;
            }
        }
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) {
        use super::{desktop::Palette, mobile};
        self.poll_result(state);
        let palette = Palette::new(ui.visuals().dark_mode);
        let short = ui.available_height() < 320.0;
        mobile::fixed(ui, if short { 80.0 } else { 96.0 }, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                ui.label(mobile::title("OCR de imagen"));
                let status = if self.active.is_some() {
                    ui.spinner();
                    if self.result.is_some() {
                        "Traduciendo…"
                    } else {
                        "Reconociendo…"
                    }
                } else if self.error.is_some() {
                    "Error"
                } else if self.result.is_some() {
                    "Texto reconocido"
                } else if self.image.is_some() {
                    "Imagen lista"
                } else {
                    "Sin imagen"
                };
                let color = if self.error.is_some() {
                    ui.visuals().error_fg_color
                } else {
                    palette.muted
                };
                ui.label(RichText::new(status).size(12.0).color(color));
            });
            ui.horizontal(|ui| {
                if ui.add(mobile::action("Elegir imagen")).clicked() {
                    #[cfg(target_os = "android")]
                    if let Err(e) = crate::android_bridge::pick_image(ui.ctx()) {
                        self.report_image_error(e.to_string());
                    }
                    #[cfg(not(target_os = "android"))]
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter(
                            "Imágenes",
                            &["png", "jpg", "jpeg", "bmp", "tiff", "webp", "gif"],
                        )
                        .pick_file()
                    {
                        match crate::utils::image::load_image(path) {
                            Ok(img) => self.load_image(img),
                            Err(e) => self.report_image_error(e.to_string()),
                        }
                    }
                }
                let process = ui.add_enabled(
                    self.image.is_some() && self.active.is_none(),
                    mobile::primary("Procesar", &palette),
                );
                #[cfg(test)]
                {
                    self.process_rect = Some(process.rect);
                }
                if process.clicked() {
                    self.start_job(ui.ctx(), state);
                }
                if ui
                    .add_enabled(self.image.is_some(), mobile::action("Limpiar"))
                    .clicked()
                {
                    self.clear();
                }
            });
        });
        if self.active.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        // Reserve the entire image without cropping; bounded height leaves the
        // text results visible on short portrait screens and in landscape.
        if let Some(img) = &self.image {
            let height =
                (ui.available_height() * if short { 0.24 } else { 0.30 }).clamp(0.0, 128.0);
            if height >= 40.0 {
                if self.texture.is_none() {
                    let preview = thumbnail(img, 800);
                    self.texture = Some(ui.ctx().load_texture(
                        "ocr-mobile-preview",
                        egui::ColorImage::from_rgba_unmultiplied(
                            [preview.width() as usize, preview.height() as usize],
                            preview.as_raw(),
                        ),
                        egui::TextureOptions::LINEAR,
                    ));
                }
                if let Some(texture) = &self.texture {
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), height),
                        egui::Sense::hover(),
                    );
                    mobile::paint_card(ui, rect, &palette, false);
                    let inner = rect.shrink(8.0);
                    let scale = (inner.width() / img.width() as f32)
                        .min(inner.height() / img.height() as f32);
                    let size = Vec2::new(img.width() as f32, img.height() as f32) * scale;
                    ui.painter().image(
                        texture.id(),
                        egui::Rect::from_center_size(inner.center(), size),
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                }
            }
        }
        let height = ui.available_height().max(0.0);
        mobile::fixed(ui, height, |ui| {
            if let Some(result) = &self.result {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.horizontal(|ui| {
                    if ui.add(mobile::action("Copiar OCR")).clicked() {
                        copy_text(ui.ctx(), result.ocr.text.clone());
                    }
                    if let Some(Ok(record)) = &result.translation {
                        if ui.add(mobile::action("Copiar traducción")).clicked() {
                            copy_text(ui.ctx(), record.translated_text.clone());
                        }
                    }
                });
            }
            let results = egui::ScrollArea::vertical()
                .id_salt("mobile-ocr-results")
                .min_scrolled_height(0.0)
                .max_height(ui.available_height().max(0.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if let Some(result) = &self.result {
                        ui.label(mobile::title("Texto reconocido"));
                        ui.add(egui::Label::new(&result.ocr.text).wrap());
                        match &result.translation {
                            Some(Ok(record)) => {
                                ui.separator();
                                ui.label(mobile::title("Traducción"));
                                ui.add(egui::Label::new(&record.translated_text).wrap());
                            }
                            Some(Err(error)) => {
                                ui.small(format!("OCR completado. Sin traducción: {error}"));
                            }
                            None => {
                                ui.small("Traduciendo texto reconocido…");
                            }
                        }
                    } else if self.active.is_some() {
                        ui.label("El texto aparecerá aquí al terminar el reconocimiento.");
                    } else if self.error.is_none() {
                        ui.label(
                            RichText::new("El texto reconocido aparecerá aquí.")
                                .color(palette.muted),
                        );
                    }
                    if let Some(error) = &self.error {
                        ui.colored_label(ui.visuals().error_fg_color, error);
                    }
                });
            #[cfg(test)]
            {
                self.results_rect = Some(results.inner_rect);
            }
            #[cfg(not(test))]
            let _ = results;
        });
    }

    #[cfg(test)]
    pub(crate) fn test_process_rect(&self) -> egui::Rect {
        self.process_rect.unwrap()
    }
    #[cfg(test)]
    pub(crate) fn test_results_rect(&self) -> egui::Rect {
        self.results_rect.unwrap()
    }
    #[cfg(test)]
    pub(crate) fn test_result(&self) -> Option<&str> {
        self.result.as_ref().map(|r| r.ocr.text.as_str())
    }
    #[cfg(test)]
    pub(crate) fn test_error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    #[cfg(test)]
    pub(crate) fn test_active(&self) -> bool {
        self.active.is_some()
    }

    fn start_job(&mut self, ctx: &egui::Context, state: &AppState) {
        let Some(img) = self.image.clone() else {
            return;
        };
        let ocr_engine = state.ocr_engine.clone();
        let translator = state.translator.clone();
        let detector = state.lang_detector.clone();
        let settings = state.settings.read().translation.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.active = Some((self.generation, rx));
        self.error = None;
        self.result = None;
        std::thread::spawn(move || {
            let start = Instant::now();
            let ocr = match ocr_engine.recognize(&img) {
                Ok(ocr) if !ocr.text.trim().is_empty() => ocr,
                Ok(_) => {
                    let _ = tx.send(JobEvent::Failed("No se detectó texto en la imagen".into()));
                    ctx.request_repaint();
                    return;
                }
                Err(error) => {
                    let _ = tx.send(JobEvent::Failed(error.to_string()));
                    ctx.request_repaint();
                    return;
                }
            };
            drop(img);
            if tx.send(JobEvent::Recognized(ocr.clone())).is_err() {
                return;
            }
            ctx.request_repaint();
            let translation = (|| {
                let source_lang = if settings.source_lang == Language::Auto {
                    detector
                        .detect(&ocr.text)
                        .ok_or("Selecciona el idioma de origen.")?
                } else {
                    settings.source_lang
                };
                let target_lang = settings.target_lang;
                let translated = translator
                    .translate(&ocr.text, source_lang, target_lang)
                    .map_err(|e| e.to_string())?;
                Ok(TranslationRecord {
                    id: uuid::Uuid::new_v4(),
                    timestamp: chrono::Local::now(),
                    source_lang,
                    target_lang,
                    source_text: ocr.text,
                    translated_text: translated,
                    source_type: SourceType::Image,
                    duration_ms: start.elapsed().as_millis() as u64,
                })
            })();
            let _ = tx.send(JobEvent::Finished(translation));
            ctx.request_repaint();
        });
    }
}

// Do not clone the full user image for a small preview or worker. The
// immutable Arc permits one shared decoded buffer and bounded preview allocation.
fn thumbnail(img: &RgbaImage, limit: u32) -> RgbaImage {
    let ratio = (limit as f32 / img.width().max(img.height()) as f32).min(1.0);
    image::imageops::thumbnail(
        img,
        (img.width() as f32 * ratio).round().max(1.0) as u32,
        (img.height() as f32 * ratio).round().max(1.0) as u32,
    )
}

fn copy_text(ctx: &egui::Context, text: String) {
    #[cfg(target_os = "android")]
    let _ = crate::android_bridge::copy_clipboard(ctx, text);
    #[cfg(not(target_os = "android"))]
    ctx.copy_text(text);
}
