//! Optional explicit desktop Tesseract engine. No shell invocation or cloud request.
use crate::ocr::{OcrConfig, OcrEngine, OcrResult, TextBox};
use anyhow::{anyhow, bail, Result};
use image::RgbaImage;
use std::{
    io::{Cursor, Write},
    process::{Command, Stdio},
    time::Instant,
};

pub struct TesseractOcr {
    config: OcrConfig,
}
impl TesseractOcr {
    pub fn new(config: OcrConfig) -> Self {
        Self { config }
    }
}
impl OcrEngine for TesseractOcr {
    fn name(&self) -> &'static str {
        "Tesseract (local)"
    }
    fn is_ready(&self) -> bool {
        which::which("tesseract").is_ok()
    }
    fn recognize(&self, image: &RgbaImage) -> Result<OcrResult> {
        let start = Instant::now();
        if image.width() == 0 || image.height() == 0 {
            bail!("La imagen está vacía");
        }
        let executable=which::which("tesseract").map_err(|_|anyhow!("Tesseract no está instalado. Instálalo desde su distribución oficial o selecciona PP-OCRv4/5."))?;
        let limit = self.config.max_image_dimension.clamp(32, 3200);
        let prepared = if image.width().max(image.height()) > limit {
            image::DynamicImage::ImageRgba8(image.clone())
                .thumbnail(limit, limit)
                .to_rgba8()
        } else {
            image.clone()
        };
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(prepared.clone())
            .write_to(&mut png, image::ImageFormat::Png)?;
        let language = match self.config.language.as_deref() {
            Some("zh") => "chi_sim",
            _ => "spa+eng",
        };
        let mut cmd = Command::new(executable);
        cmd.args(["stdin", "stdout", "-l", language, "tsv"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn()?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| anyhow!("No se pudo abrir la entrada de Tesseract"))?;
        if let Err(e) = stdin.write_all(png.get_ref()) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.into());
        }
        drop(stdin);
        let output = child.wait_with_output()?;
        if !output.status.success() {
            bail!(
                "Tesseract no pudo reconocer la imagen: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let sx = image.width() as f32 / prepared.width() as f32;
        let sy = image.height() as f32 / prepared.height() as f32;
        let mut boxes = Vec::new();
        let mut previous = (0, 0, 0);
        let mut text = String::new();
        for row in String::from_utf8_lossy(&output.stdout).lines().skip(1) {
            let cols = row.splitn(12, '\t').collect::<Vec<_>>();
            if cols.len() != 12 || cols[0] != "5" || cols[11].trim().is_empty() {
                continue;
            }
            let confidence = cols[10].parse::<f32>().unwrap_or(-1.0) / 100.0;
            if confidence < self.config.recognition_threshold {
                continue;
            }
            let key = (
                cols[2].parse::<i32>().unwrap_or(0),
                cols[3].parse::<i32>().unwrap_or(0),
                cols[4].parse::<i32>().unwrap_or(0),
            );
            if !text.is_empty() {
                text.push(if previous == key { ' ' } else { '\n' });
            }
            text.push_str(cols[11]);
            previous = key;
            let number = |i: usize, scale: f32| {
                (cols[i].parse::<f32>().unwrap_or(0.0) * scale).round() as i32
            };
            boxes.push(TextBox {
                text: cols[11].into(),
                confidence,
                x: number(6, sx),
                y: number(7, sy),
                width: number(8, sx),
                height: number(9, sy),
                angle: 0.0,
            });
        }
        let confidence = if boxes.is_empty() {
            0.0
        } else {
            boxes.iter().map(|b| b.confidence).sum::<f32>() / boxes.len() as f32
        };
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
                    bail!("Región OCR fuera de los límites");
                }
                let region =
                    image::imageops::crop_imm(image, x as u32, y as u32, w as u32, h as u32)
                        .to_image();
                let mut result = self.recognize(&region)?;
                for b in &mut result.boxes {
                    b.x += x;
                    b.y += y;
                }
                Ok(result)
            })
            .collect()
    }
    fn shutdown(&self) {}
}
