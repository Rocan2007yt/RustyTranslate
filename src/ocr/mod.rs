//! Módulo OCR con sherpa-onnx PP-OCRv4

pub mod preprocess;
#[cfg(feature = "sherpa-ocr")]
pub mod sherpa;
#[cfg(not(target_os = "android"))]
pub mod tesseract;

use std::sync::Arc;

use anyhow::Result;
use image::RgbaImage;
use serde::{Deserialize, Serialize};

use crate::settings::OcrSettings;

/// Resultado de OCR
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrResult {
    pub text: String,
    pub confidence: f32,
    pub boxes: Vec<TextBox>,
    pub processing_time_ms: u64,
}

/// Caja de texto detectada
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextBox {
    pub text: String,
    pub confidence: f32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub angle: f32,
}

/// Trait para motores OCR
pub trait OcrEngine: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_ready(&self) -> bool;
    fn recognize(&self, image: &RgbaImage) -> Result<OcrResult>;
    fn recognize_with_regions(
        &self,
        image: &RgbaImage,
        regions: &[(i32, i32, i32, i32)],
    ) -> Result<Vec<OcrResult>>;
    fn shutdown(&self);
}

/// Configuración OCR
#[derive(Debug, Clone)]
pub struct OcrConfig {
    pub detection_threshold: f32,
    pub recognition_threshold: f32,
    pub max_image_dimension: u32,
    pub use_gpu: bool,
    pub num_threads: usize,
    pub language: Option<String>,
}

impl From<OcrSettings> for OcrConfig {
    fn from(settings: OcrSettings) -> Self {
        Self {
            detection_threshold: settings.detection_threshold,
            recognition_threshold: settings.recognition_threshold,
            max_image_dimension: settings.max_image_dimension,
            use_gpu: settings.use_gpu,
            num_threads: settings.num_threads,
            language: settings.language,
        }
    }
}

/// Explicit unavailable engine; never fabricates recognition output.
struct UnavailableOcr(&'static str);
impl OcrEngine for UnavailableOcr {
    fn name(&self) -> &'static str {
        self.0
    }
    fn is_ready(&self) -> bool {
        false
    }
    fn recognize(&self, _image: &RgbaImage) -> Result<OcrResult> {
        Err(anyhow::anyhow!("{}", self.0))
    }
    fn recognize_with_regions(
        &self,
        _image: &RgbaImage,
        _regions: &[(i32, i32, i32, i32)],
    ) -> Result<Vec<OcrResult>> {
        Err(anyhow::anyhow!("{}", self.0))
    }
    fn shutdown(&self) {}
}

/// Factory para crear motores OCR
pub struct OcrFactory;

impl OcrFactory {
    pub fn create(settings: OcrSettings) -> Arc<dyn OcrEngine> {
        match settings.engine {
            #[cfg(feature = "sherpa-ocr")]
            crate::settings::OcrEngineType::SherpaOnnx => Arc::new(sherpa::SherpaOcr::new(
                crate::settings::AppSettings::models_dir().join("ocr"),
                settings.into(),
            )),
            #[cfg(not(feature = "sherpa-ocr"))]
            crate::settings::OcrEngineType::SherpaOnnx => Arc::new(UnavailableOcr(
                "ONNX OCR no está incluido en esta compilación",
            )),
            crate::settings::OcrEngineType::Tesseract => {
                #[cfg(not(target_os = "android"))]
                return Arc::new(tesseract::TesseractOcr::new(settings.into()));
                #[cfg(target_os = "android")]
                return Arc::new(UnavailableOcr(
                    "Tesseract no está incluido en Android; selecciona PP-OCRv4/5",
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn test_preprocess_resize() {
        let img = ImageBuffer::from_fn(4000, 3000, |_, _| Rgba([128, 128, 128, 255]));
        let opts = preprocess::PreprocessOptions::default();
        let result = preprocess::preprocess_for_ocr(&img, opts);
        assert!(result.width() <= 3200);
        assert!(result.height() <= 3200);
    }
}
