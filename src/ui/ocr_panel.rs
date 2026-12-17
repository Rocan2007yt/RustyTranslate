//! Panel de OCR (imagen a texto)

use crate::app::{AppState, SourceType, TranslationRecord};
use crate::lang::Language;
use egui::{RichText, Ui, Vec2};
use image::{ImageBuffer, Rgba};
use uuid;

pub struct OcrPanel {
    dropped_image: Option<ImageBuffer<Rgba<u8>, Vec<u8>>>,
    processing: bool,
}

impl OcrPanel {
    pub fn new() -> Self {
        Self {
            dropped_image: None,
            processing: false,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, state: &AppState) {
        let ui_state = state.ui_state.write();

        ui.heading("📷 OCR - Imagen a Texto");
        ui.separator();

        // Estado OCR
        let ocr_ready = state.ocr_engine.is_ready();
        let status_text = if ocr_ready {
            "✅ Listo"
        } else {
            "⏳ Cargando..."
        };
        ui.label(status_text);
        ui.separator();

        // Área de drop
        let (rect, response) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 200.0), egui::Sense::drag());

        let painter = ui.painter();
        let is_hovered = response.hovered();
        let bg_color = if is_hovered {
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

        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "📁 Arrastra una imagen aquí\n{o} Haz clic para seleccionar\n📋 O pega desde portapapeles (Ctrl+V)",
            egui::FontId::proportional(16.0),
            ui.style().visuals.text_color(),
        );

        // Manejar click
        #[cfg(not(target_os = "android"))]
        if response.clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(
                    "Imágenes",
                    &["png", "jpg", "jpeg", "bmp", "tiff", "webp", "gif"],
                )
                .pick_file()
            {
                if let Ok(img) = image::open(&path) {
                    self.dropped_image = Some(img.to_rgba8());
                    self.processing = true;
                }
            }
        }

        // Manejar pegado
        #[cfg(not(target_os = "android"))]
        ui.ctx().input(|i| {
            if i.modifiers.ctrl && i.key_pressed(egui::Key::V) {
                if let Ok(mut clipboard) = arboard::Clipboard::new() {
                    if let Ok(img_data) = clipboard.get_image() {
                        let img = ImageBuffer::from_raw(
                            img_data.width as u32,
                            img_data.height as u32,
                            img_data.bytes.into_owned(),
                        );
                        if let Some(img) = img {
                            self.dropped_image = Some(img);
                            self.processing = true;
                        }
                    }
                }
            }
        });

        // Mostrar imagen cargada
        if let Some(ref img) = self.dropped_image {
            ui.separator();
            ui.label("📷 Imagen cargada:");

            let texture = ui.ctx().load_texture(
                "ocr_preview",
                egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );

            let max_width = ui.available_width().min(600.0);
            let aspect = img.height() as f32 / img.width() as f32;
            ui.image((texture.id(), Vec2::new(max_width, max_width * aspect)));

            ui.small(format!("{}x{} px", img.width(), img.height()));

            ui.horizontal(|ui| {
                let btn = ui.add_enabled(
                    state.ocr_engine.is_ready() && !self.processing,
                    egui::Button::new(RichText::new("🔍 Procesar OCR").size(16.0))
                        .min_size([150.0, 40.0].into()),
                );

                if btn.clicked() {
                    if let Some(img) = self.dropped_image.clone() {
                        self.processing = true;

                        // Procesar OCR en hilo separado
                        let ocr_engine = state.ocr_engine.clone();
                        let translator = state.translator.clone();
                        let lang_detector = state.lang_detector.clone();
                        let history = state.history.clone();
                        let ui_state = state.ui_state.clone();
                        let settings = state.settings.read().clone();

                        std::thread::spawn(move || {
                            let start = std::time::Instant::now();
                            if let Ok(result) = ocr_engine.recognize(&img) {
                                if !result.text.trim().is_empty() {
                                    ui_state.write().ocr_result = Some(result.text.clone());

                                    let source_lang =
                                        if settings.translation.source_lang == Language::Auto {
                                            lang_detector
                                                .detect(&result.text)
                                                .unwrap_or(Language::English)
                                        } else {
                                            settings.translation.source_lang
                                        };
                                    let target_lang = settings.translation.target_lang;

                                    if let Ok(translated) =
                                        translator.translate(&result.text, source_lang, target_lang)
                                    {
                                        let record = TranslationRecord {
                                            id: uuid::Uuid::new_v4(),
                                            timestamp: chrono::Local::now(),
                                            source_lang,
                                            target_lang,
                                            source_text: result.text.clone(),
                                            translated_text: translated.clone(),
                                            source_type: SourceType::Image,
                                            duration_ms: start.elapsed().as_millis() as u64,
                                        };
                                        history.write().insert(0, record);
                                        ui_state.write().last_ocr_result = Some((
                                            result.text,
                                            translated,
                                            source_lang,
                                            target_lang,
                                        ));
                                        ui_state.write().needs_repaint = true;
                                    }
                                }
                            }
                            ui_state.write().needs_repaint = true;
                        });
                    }
                }

                if ui.button("🗑️ Limpiar").clicked() {
                    self.dropped_image = None;
                    self.processing = false;
                }
            });
        }

        if self.processing {
            ui.separator();
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Procesando imagen...");
            });
        }

        // Resultado OCR
        if let Some(ref result) = ui_state.ocr_result {
            ui.separator();
            ui.heading("📄 Resultado OCR");
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    egui::TextEdit::multiline(&mut result.clone())
                        .desired_rows(6)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::monospace(13.0))
                        .frame(true)
                        .show(ui);
                });

            ui.horizontal(|ui| {
                if ui.button("📋 Copiar").clicked() {
                    #[cfg(not(target_os = "android"))]
                    if let Ok(mut clipboard) = arboard::Clipboard::new() {
                        clipboard.set_text(result.clone()).ok();
                    }
                }
            });
        }
    }
}

impl Default for OcrPanel {
    fn default() -> Self {
        Self::new()
    }
}
