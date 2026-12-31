//! Panel OCR: carga, vista previa reutilizada y un único trabajo activo.
use crate::app::{AppState, SourceType, TranslationRecord};
use crate::lang::Language;
use crate::ocr::OcrResult;
use egui::{RichText, Ui, Vec2};
use image::RgbaImage;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Instant;

struct Recognition {
    ocr: OcrResult,
    translation: Result<TranslationRecord, String>,
}

#[derive(Default)]
pub struct OcrPanel {
    image: Option<RgbaImage>,
    texture: Option<egui::TextureHandle>,
    result: Option<Recognition>,
    error: Option<String>,
    generation: u64,
    active: Option<(u64, Receiver<Result<Recognition, String>>)>,
}

impl OcrPanel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_image(&mut self, image: RgbaImage) {
        self.clear();
        if image.width() != 0 && image.height() != 0 {
            self.image = Some(image);
        } else {
            self.error = Some("La imagen está vacía".into());
        }
    }

    fn clear(&mut self) {
        self.image = None;
        self.texture = None;
        self.result = None;
        self.error = None;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        ui.heading("📷 OCR - Imagen a Texto");
        ui.separator();
        let ocr_ready = state.ocr_engine.is_ready();
        ui.label(if ocr_ready {
            "✅ Listo"
        } else {
            "⚠️ OCR no disponible: comprueba el motor y los modelos."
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
            "📁 Pulsa para seleccionar una imagen"
        } else {
            "📁 Arrastra una imagen aquí\no pulsa para seleccionar"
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
            if ui.button("📋 Pegar imagen").clicked() {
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
            ui.label("📷 Imagen cargada:");
            if self.texture.is_none() {
                // Limit the preview texture; OCR still receives the original image.
                let preview = image::DynamicImage::ImageRgba8(img.clone())
                    .thumbnail(1600, 1600)
                    .to_rgba8();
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
                        egui::Button::new(RichText::new("🔍 Procesar OCR").size(16.0)),
                    )
                    .clicked()
                {
                    self.start_job(ui.ctx(), state);
                }
                if ui.button("🗑️ Limpiar").clicked() {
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
            ui.heading("📄 Resultado OCR");
            ui.label(&result.ocr.text);
            if ui.button("📋 Copiar texto OCR").clicked() {
                copy_text(ui.ctx(), result.ocr.text.clone());
            }
            match &result.translation {
                Ok(record) => {
                    ui.heading("🌐 Traducción");
                    ui.label(&record.translated_text);
                    if ui.button("📋 Copiar traducción").clicked() {
                        copy_text(ui.ctx(), record.translated_text.clone());
                    }
                }
                Err(e) => {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        format!("OCR terminado; traducción no disponible: {e}"),
                    );
                }
            }
        }
    }

    fn poll_result(&mut self, state: &AppState) {
        // Separate success/error handling resets the active job in both cases.
        let received = self
            .active
            .as_ref()
            .and_then(|(generation, rx)| match rx.try_recv() {
                Ok(result) => Some((*generation, result)),
                Err(TryRecvError::Disconnected) => {
                    Some((*generation, Err("El motor OCR se detuvo".into())))
                }
                Err(TryRecvError::Empty) => None,
            });
        if let Some((generation, result)) = received {
            self.active = None;
            if generation == self.generation {
                match result {
                    Ok(recognition) => {
                        if let Ok(record) = &recognition.translation {
                            state.record_translation(record.clone());
                        }
                        self.result = Some(recognition);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
    }

    pub fn show_mobile(&mut self, ui: &mut Ui, state: &AppState) {
        self.poll_result(state);
        ui.heading("OCR de imagen");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Elegir imagen").clicked() {
                #[cfg(target_os = "android")]
                if let Err(e) = crate::android_bridge::pick_image(ui.ctx()) {
                    self.error = Some(e.to_string());
                }
                #[cfg(not(target_os = "android"))]
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Imágenes", &["png", "jpg", "jpeg", "bmp", "webp"])
                    .pick_file()
                {
                    match crate::utils::image::load_image(path) {
                        Ok(img) => self.load_image(img),
                        Err(e) => self.error = Some(e.to_string()),
                    }
                }
            }
            if ui
                .add_enabled(
                    self.image.is_some() && self.active.is_none(),
                    egui::Button::new("Procesar"),
                )
                .clicked()
            {
                self.start_job(ui.ctx(), state);
            }
            if ui
                .add_enabled(self.image.is_some(), egui::Button::new("Limpiar"))
                .clicked()
            {
                self.clear();
            }
        });
        if self.active.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Reconociendo…");
            });
        } else if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, "No se pudo procesar")
                .on_hover_text(error);
        } else if !state.ocr_engine.is_ready() {
            ui.colored_label(ui.visuals().warn_fg_color, "Motor OCR no disponible");
        } else if self.result.is_none() {
            ui.small("Selecciona una imagen y pulsa Procesar");
        }
        let available = ui.available_height();
        let image_height = if self.result.is_some() {
            (available * 0.32).clamp(35.0, 170.0)
        } else {
            (available - 20.0).clamp(35.0, 300.0)
        };
        if let Some(img) = &self.image {
            if self.texture.is_none() {
                let preview = image::DynamicImage::ImageRgba8(img.clone())
                    .thumbnail(1000, 1000)
                    .to_rgba8();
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
                let aspect = img.width() as f32 / img.height().max(1) as f32;
                let width = ui.available_width().min(image_height * aspect);
                ui.horizontal_centered(|ui| {
                    ui.image((texture.id(), egui::vec2(width, width / aspect.max(0.001))));
                });
            }
        }
        if let Some(result) = &self.result {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copiar OCR").clicked() {
                    copy_text(ui.ctx(), result.ocr.text.clone());
                }
                if let Ok(record) = &result.translation {
                    if ui.button("Copiar traducción").clicked() {
                        copy_text(ui.ctx(), record.translated_text.clone());
                    }
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("mobile-ocr-results")
                .max_height(ui.available_height().max(20.0))
                .show(ui, |ui| {
                    ui.strong("Texto reconocido");
                    ui.label(&result.ocr.text);
                    if let Ok(record) = &result.translation {
                        ui.separator();
                        ui.strong("Traducción");
                        ui.label(&record.translated_text);
                    } else if let Err(error) = &result.translation {
                        ui.small(format!("Sin traducción: {error}"));
                    }
                });
        }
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
            let result = ocr_engine
                .recognize(&img)
                .map_err(|e| e.to_string())
                .and_then(|ocr| {
                    if ocr.text.trim().is_empty() {
                        return Err("No se detectó texto en la imagen".into());
                    }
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
                            source_text: ocr.text.clone(),
                            translated_text: translated,
                            source_type: SourceType::Image,
                            duration_ms: start.elapsed().as_millis() as u64,
                        })
                    })();
                    Ok(Recognition { ocr, translation })
                });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
}

fn copy_text(ctx: &egui::Context, text: String) {
    #[cfg(target_os = "android")]
    let _ = crate::android_bridge::copy_clipboard(ctx, text);
    #[cfg(not(target_os = "android"))]
    ctx.copy_text(text);
}
