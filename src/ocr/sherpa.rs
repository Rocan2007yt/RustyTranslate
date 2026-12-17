//! Backend OCR usando sherpa-onnx PP-OCRv4

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{anyhow, Result};
use image::{ImageBuffer, Rgba};
use tracing::{error, info, warn};

use crate::ocr::{OcrConfig, OcrEngine, OcrResult, TextBox};

/// Motor OCR sherpa-onnx (mock por ahora)
pub struct SherpaOcr {
    config: OcrConfig,
    models_dir: PathBuf,
    ready: bool,
}

impl SherpaOcr {
    pub fn new(models_dir: PathBuf, config: OcrConfig) -> Self {
        let ocr = Self {
            config,
            models_dir,
            ready: false,
        };

        std::thread::spawn({
            let models_dir = ocr.models_dir.clone();
            let config = ocr.config.clone();
            move || {
                if let Err(e) = Self::initialize_static(&models_dir, &config) {
                    error!("Error inicializando sherpa-onnx OCR: {}", e);
                }
            }
        });

        ocr
    }

    fn initialize_static(models_dir: &Path, _config: &OcrConfig) -> Result<()> {
        let det_path = models_dir.join("ppocr_v4_det.onnx");
        let rec_path = models_dir.join("ppocr_v4_rec.onnx");
        let keys_path = models_dir.join("ppocr_keys_v1.txt");

        if !det_path.exists() {
            return Err(anyhow!(
                "Modelo de detección no encontrado: {}",
                det_path.display()
            ));
        }
        if !rec_path.exists() {
            return Err(anyhow!(
                "Modelo de reconocimiento no encontrado: {}",
                rec_path.display()
            ));
        }
        if !keys_path.exists() {
            return Err(anyhow!(
                "Archivo de claves no encontrado: {}",
                keys_path.display()
            ));
        }

        info!(
            "Modelos OCR encontrados: det={}, rec={}, keys={}",
            det_path.display(),
            rec_path.display(),
            keys_path.display()
        );
        info!("sherpa-onnx OCR modelos verificados (implementación real pendiente)");
        Ok(())
    }

    fn _ensure_initialized(&mut self) -> Result<()> {
        if self.ready {
            return Ok(());
        }

        Self::initialize_static(&self.models_dir, &self.config)?;
        self.ready = true;
        Ok(())
    }
}

impl OcrEngine for SherpaOcr {
    fn name(&self) -> &'static str {
        "sherpa-onnx PP-OCRv4"
    }

    fn is_ready(&self) -> bool {
        self.ready
    }

    fn recognize(&self, _image: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> Result<OcrResult> {
        let start = Instant::now();

        warn!("OCR real no implementado aún - usando mock");

        let processing_time = start.elapsed().as_millis() as u64;

        Ok(OcrResult {
            text: "Texto detectado (mock)".to_string(),
            confidence: 0.95,
            boxes: vec![TextBox {
                text: "Texto detectado (mock)".to_string(),
                confidence: 0.95,
                x: 10,
                y: 10,
                width: 200,
                height: 30,
                angle: 0.0,
            }],
            processing_time_ms: processing_time,
        })
    }

    fn recognize_with_regions(
        &self,
        image: &ImageBuffer<Rgba<u8>, Vec<u8>>,
        regions: &[(i32, i32, i32, i32)],
    ) -> Result<Vec<OcrResult>> {
        let mut results = Vec::new();

        for (x, y, w, h) in regions {
            let region =
                image::imageops::crop_imm(image, *x as u32, *y as u32, *w as u32, *h as u32);
            let region_img = region.to_image();

            match self.recognize(&region_img) {
                Ok(result) => results.push(result),
                Err(e) => {
                    warn!("Error OCR en región ({},{},{},{}): {}", x, y, w, h, e);
                    results.push(OcrResult {
                        text: String::new(),
                        confidence: 0.0,
                        boxes: vec![],
                        processing_time_ms: 0,
                    });
                }
            }
        }

        Ok(results)
    }

    fn shutdown(&self) {
        info!("SherpaOcr apagado");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_sherpa_creation() {
        let ocr = SherpaOcr::new(
            PathBuf::from("assets/models/ocr"),
            crate::settings::OcrSettings::default().into(),
        );
        assert_eq!(ocr.name(), "sherpa-onnx PP-OCRv4");
    }
}
