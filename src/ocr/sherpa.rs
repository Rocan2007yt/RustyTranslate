//! Real PP-OCRv4 detection and recognition using the checked-in trained ONNX models.
//! The historical module/feature name is retained for existing builds.
use crate::ocr::{OcrConfig, OcrEngine, OcrResult, TextBox};
use anyhow::{anyhow, bail, Result};
use image::{
    imageops::{crop_imm, resize, FilterType},
    RgbaImage,
};
use ort::{session::Session, value::Tensor};
use parking_lot::Mutex;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    time::Instant,
};

const DET: &[u8] = include_bytes!("../../custom_models/ocr/ppocr_v4_det.onnx");
const REC: &[u8] = include_bytes!("../../custom_models/ocr/ppocr_v4_rec.onnx");
#[cfg(latin_ocr_embedded)]
const LATIN_REC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/latin_rec.onnx"));
#[cfg(not(latin_ocr_embedded))]
const LATIN_REC: &[u8] = &[];
const LATIN_KEYS: &str = include_str!("../../custom_models/ocr/ppocr_v5_latin_keys.txt");
const KEYS: &str = include_str!("../../custom_models/ocr/ppocr_keys_v1.txt");
const FILES: [&str; 3] = [
    "ppocr_v4_det.onnx",
    "ppocr_v4_rec.onnx",
    "ppocr_keys_v1.txt",
];

struct Models {
    detector: Session,
    recognizer: Session,
    keys: Vec<String>,
    bgr: bool,
}

pub struct SherpaOcr {
    config: OcrConfig,
    models_dir: PathBuf,
    models: Mutex<Option<Models>>,
}

impl SherpaOcr {
    pub fn new(models_dir: PathBuf, config: OcrConfig) -> Self {
        Self {
            config,
            models_dir,
            models: Mutex::new(None),
        }
    }

    fn load(&self) -> Result<Models> {
        let paths = FILES.map(|name| self.models_dir.join(name));
        let custom = paths.iter().any(|path| path.exists());
        if custom && !paths.iter().all(|path| path.is_file()) {
            bail!(
                "Modelos OCR personalizados incompletos; se necesitan los tres archivos en {}",
                self.models_dir.display()
            );
        }
        let mut builder = crate::onnx_runtime::builder(self.config.num_threads)?;
        let detector = if custom {
            builder.commit_from_file(&paths[0])
        } else {
            builder.commit_from_memory(DET)
        }
        .map_err(|e| anyhow!("Modelo OCR de detección: {e}"))?;
        let use_latin = !custom && self.config.language.as_deref() != Some("zh");
        if use_latin && LATIN_REC.is_empty() {
            bail!("El reconocedor latino no está incluido en esta compilación. Ejecuta scripts/fetch_latin_ocr.py antes de compilar o selecciona el modelo chino en configuración.");
        }
        let mut builder = crate::onnx_runtime::builder(self.config.num_threads)?;
        let recognizer = if custom {
            builder.commit_from_file(&paths[1])
        } else if use_latin {
            builder.commit_from_memory(LATIN_REC)
        } else {
            builder.commit_from_memory(REC)
        }
        .map_err(|e| anyhow!("Modelo OCR de reconocimiento: {e}"))?;
        let key_text = if custom {
            std::fs::read_to_string(&paths[2])?
        } else if use_latin {
            LATIN_KEYS.to_owned()
        } else {
            KEYS.to_owned()
        };
        let mut keys = vec![String::new()]; // CTC blank index 0
        keys.extend(key_text.lines().map(str::to_owned));
        keys.push(" ".into());
        if keys.len() < 3 {
            bail!("Diccionario de reconocimiento OCR no válido");
        }
        Ok(Models {
            detector,
            recognizer,
            keys,
            bgr: use_latin,
        })
    }

    fn recognize_image(&self, image: &RgbaImage, models: &mut Models) -> Result<Vec<TextBox>> {
        if image.width() == 0 || image.height() == 0 {
            bail!("La imagen está vacía");
        }
        let max_side = self.config.max_image_dimension.clamp(32, 3200);
        let scale = (max_side as f32 / image.width().max(image.height()) as f32).min(1.0);
        let w = ((image.width() as f32 * scale / 32.0).round() as u32 * 32).max(32);
        let h = ((image.height() as f32 * scale / 32.0).round() as u32 * 32).max(32);
        let scaled = resize(image, w, h, FilterType::Triangle);
        let det_input = normalized(&scaled, true, false);
        let tensor = Tensor::from_array(([1usize, 3, h as usize, w as usize], det_input))
            .map_err(|e| anyhow!("{e}"))?;
        let outputs = models
            .detector
            .run(ort::inputs![tensor])
            .map_err(|e| anyhow!("Detección OCR: {e}"))?;
        let (shape, probabilities) = outputs[0]
            .try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{e}"))?;
        if shape.len() != 4 || shape[0] != 1 || shape[1] != 1 || shape[2] <= 0 || shape[3] <= 0 {
            bail!("Salida inesperada del detector OCR: {shape:?}");
        }
        let dw = shape[3] as usize;
        let dh = shape[2] as usize;
        if dw.checked_mul(dh) != Some(probabilities.len()) || probabilities.len() > 3200 * 3200 {
            bail!("Dimensiones del detector OCR no válidas");
        }
        let mut regions = boxes(
            probabilities,
            dw,
            dh,
            self.config.detection_threshold.clamp(0.0, 1.0),
        );
        drop(outputs);
        // Reading order for horizontal lines: y-band then left-to-right.
        regions.sort_by_key(|r| (r.1 / 12, r.0));
        let mut results = Vec::new();
        for (x, y, width, height) in regions {
            let padx = (height as f32 * 0.5).round() as usize;
            let pady = height;
            let x0 = (x.saturating_sub(padx) * image.width() as usize / dw) as u32;
            let y0 = (y.saturating_sub(pady) * image.height() as usize / dh) as u32;
            let x1 = ((x + width + padx).min(dw) * image.width() as usize / dw) as u32;
            let y1 = ((y + height + pady).min(dh) * image.height() as usize / dh) as u32;
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let region = crop_imm(image, x0, y0, x1 - x0, y1 - y0).to_image();
            let rw = ((48.0 * region.width() as f32 / region.height() as f32).ceil() as u32)
                .clamp(16, 2048);
            let scaled = resize(&region, rw, 48, FilterType::Triangle);
            let tensor = Tensor::from_array((
                [1usize, 3, 48, rw as usize],
                normalized(&scaled, false, models.bgr),
            ))
            .map_err(|e| anyhow!("{e}"))?;
            let outputs = models
                .recognizer
                .run(ort::inputs![tensor])
                .map_err(|e| anyhow!("Reconocimiento OCR: {e}"))?;
            let (shape, probabilities) = outputs[0]
                .try_extract_tensor::<f32>()
                .map_err(|e| anyhow!("{e}"))?;
            if shape.len() != 3
                || shape[0] != 1
                || shape[2] as usize != models.keys.len()
                || probabilities.len() % models.keys.len() != 0
            {
                bail!("Salida de reconocimiento OCR incompatible con el diccionario: {shape:?}");
            }
            let (text, confidence) = decode_ctc(probabilities, &models.keys);
            if !text.trim().is_empty() && confidence >= self.config.recognition_threshold {
                results.push(TextBox {
                    text,
                    confidence,
                    x: x0 as i32,
                    y: y0 as i32,
                    width: (x1 - x0) as i32,
                    height: (y1 - y0) as i32,
                    angle: 0.0,
                });
            }
        }
        Ok(results)
    }
}

fn normalized(image: &RgbaImage, detector: bool, bgr: bool) -> Vec<f32> {
    let n = image.width() as usize * image.height() as usize;
    let mut chw = vec![0.0; 3 * n];
    for (i, p) in image.pixels().enumerate() {
        for c in 0..3 {
            // Composite transparent images onto white before inference.
            let a = p[3] as f32 / 255.0;
            let v = p[if bgr { 2 - c } else { c }] as f32 / 255.0 * a + (1.0 - a);
            chw[c * n + i] = if detector {
                (v - [0.485, 0.456, 0.406][c]) / [0.229, 0.224, 0.225][c]
            } else {
                v * 2.0 - 1.0
            };
        }
    }
    chw
}

/// Connected components of the DB detector's foreground mask.
fn boxes(prob: &[f32], w: usize, h: usize, threshold: f32) -> Vec<(usize, usize, usize, usize)> {
    let mut visited = vec![false; prob.len()];
    let mut regions = Vec::new();
    for start in 0..prob.len() {
        if visited[start] || !prob[start].is_finite() || prob[start] <= threshold {
            continue;
        }
        visited[start] = true;
        let mut q = VecDeque::from([start]);
        let (mut x0, mut x1, mut y0, mut y1) = (start % w, start % w, start / w, start / w);
        while let Some(i) = q.pop_front() {
            let (x, y) = (i % w, i / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = ny * w + nx;
                    if !visited[j] && prob[j].is_finite() && prob[j] > threshold {
                        visited[j] = true;
                        q.push_back(j);
                    }
                }
            }
        }
        if x1 - x0 + 1 >= 4 && y1 - y0 + 1 >= 4 {
            regions.push((x0, y0, x1 - x0 + 1, y1 - y0 + 1));
        }
        if regions.len() >= 1024 {
            break;
        }
    }
    regions
}

fn decode_ctc(probabilities: &[f32], keys: &[String]) -> (String, f32) {
    let mut text = String::new();
    let mut last = usize::MAX;
    let (mut count, mut total) = (0usize, 0.0f32);
    for step in probabilities.chunks_exact(keys.len()) {
        let Some((id, &score)) = step
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_finite())
            .max_by(|a, b| a.1.total_cmp(b.1))
        else {
            continue;
        };
        if id != 0 && id != last {
            text.push_str(&keys[id]);
            total += score;
            count += 1;
        }
        last = id;
    }
    (text, if count > 0 { total / count as f32 } else { 0.0 })
}

impl OcrEngine for SherpaOcr {
    fn name(&self) -> &'static str {
        "PP-OCRv4 (ONNX Runtime)"
    }
    fn is_ready(&self) -> bool {
        // Runtime errors are surfaced by recognize(), not hidden in the UI.
        let paths = FILES.map(|name| self.models_dir.join(name));
        let custom = paths.iter().any(|path| path.exists());
        (if custom {
            paths.iter().all(|path| path.is_file())
        } else {
            self.config.language.as_deref() == Some("zh") || !LATIN_REC.is_empty()
        }) && crate::onnx_runtime::environment().is_ok()
    }
    fn recognize(&self, image: &RgbaImage) -> Result<OcrResult> {
        let start = Instant::now();
        let mut models = self.models.lock();
        if models.is_none() {
            *models = Some(self.load()?);
        }
        let boxes = self.recognize_image(image, models.as_mut().unwrap())?;
        let confidence = if boxes.is_empty() {
            0.0
        } else {
            boxes.iter().map(|b| b.confidence).sum::<f32>() / boxes.len() as f32
        };
        let text = boxes
            .iter()
            .map(|b| b.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(OcrResult {
            text,
            confidence,
            boxes,
            processing_time_ms: start.elapsed().as_millis() as u64,
        })
    }
    fn recognize_with_regions(
        &self,
        image: &RgbaImage,
        regions: &[(i32, i32, i32, i32)],
    ) -> Result<Vec<OcrResult>> {
        regions
            .iter()
            .map(|&(x, y, w, h)| {
                if x < 0
                    || y < 0
                    || w <= 0
                    || h <= 0
                    || (x as u32).saturating_add(w as u32) > image.width()
                    || (y as u32).saturating_add(h as u32) > image.height()
                {
                    bail!("Región OCR fuera de los límites de la imagen");
                }
                let region = crop_imm(image, x as u32, y as u32, w as u32, h as u32).to_image();
                let mut result = self.recognize(&region)?;
                for b in &mut result.boxes {
                    b.x += x;
                    b.y += y;
                }
                Ok(result)
            })
            .collect()
    }
    fn shutdown(&self) {
        self.models.lock().take();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ctc_collapses_repeats_and_blank() {
        let keys = vec!["".into(), "A".into(), "B".into()];
        let prob = [
            0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0,
        ];
        assert_eq!(decode_ctc(&prob, &keys), ("AAB".into(), 1.0));
    }
    #[test]
    fn real_ocr_distinct_images() {
        let mut config = crate::settings::OcrSettings::default();
        if LATIN_REC.is_empty() {
            config.language = Some("zh".into());
        }
        let ocr = SherpaOcr::new(Path::new("nonexistent-ocr-models").into(), config.into());
        let img_a = image::load_from_memory(include_bytes!("../../tests/fixtures/ocr-rocan.png"))
            .unwrap()
            .to_rgba8();
        let img_b = image::load_from_memory(include_bytes!("../../tests/fixtures/ocr-hola.png"))
            .unwrap()
            .to_rgba8();
        let a = ocr.recognize(&img_a).unwrap();
        let b = ocr.recognize(&img_b).unwrap();
        assert_eq!(a.text, "ROCAN 4827");
        assert_eq!(b.text, "Hola mundo 9135");
        assert!(a.confidence > 0.7 && b.confidence > 0.7);
    }
    #[cfg(latin_ocr_embedded)]
    #[test]
    fn spanish_ocr_exact_diacritics() {
        let ocr = SherpaOcr::new(
            Path::new("nonexistent-ocr-models").into(),
            crate::settings::OcrSettings::default().into(),
        );
        let image = image::load_from_memory(include_bytes!("../../tests/fixtures/ocr-spanish.png"))
            .unwrap()
            .to_rgba8();
        let result = ocr.recognize(&image).unwrap();
        assert_eq!(result.text, "Pingüino, año y canción 4827");
        assert!(result.confidence > 0.7);
    }
    #[cfg(latin_ocr_embedded)]
    #[test]
    fn camera_exif_rotation_recognizes_upright_text() {
        let image = crate::utils::image::load_image_bytes(include_bytes!(
            "../../tests/fixtures/ocr-exif-rotate.jpg"
        ))
        .unwrap();
        let ocr = SherpaOcr::new(
            Path::new("nonexistent-ocr-models").into(),
            crate::settings::OcrSettings::default().into(),
        );
        assert_eq!(ocr.recognize(&image).unwrap().text, "ROCAN 4827");
    }
    #[test]
    fn release_ci_includes_latin_model() {
        if std::env::var_os("CI").is_some() {
            assert!(
                !LATIN_REC.is_empty(),
                "Installer validation must embed the pinned Latin OCR model"
            );
        }
    }
}
