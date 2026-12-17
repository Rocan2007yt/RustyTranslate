//! Preprocesamiento de imágenes para OCR

use image::{GrayImage, ImageBuffer, Rgba};
use imageproc::filter::gaussian_blur_f32;
use tracing::debug;

/// Opciones de preprocesamiento
#[derive(Debug, Clone, Copy)]
pub struct PreprocessOptions {
    pub max_dimension: u32,
    pub enhance_contrast: bool,
    pub denoise: bool,
    pub binarize: bool,
    pub deskew: bool,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self {
            max_dimension: 3200,
            enhance_contrast: true,
            denoise: true,
            binarize: false, // PP-OCRv4 funciona mejor con escala de grises
            deskew: false,
        }
    }
}

/// Preprocesar imagen para OCR óptimo
pub fn preprocess_for_ocr(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    options: PreprocessOptions,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let mut img = img.clone();
    let (width, height) = img.dimensions();

    // 1. Redimensionar si es muy grande
    if width > options.max_dimension || height > options.max_dimension {
        let scale = (options.max_dimension as f32 / width.max(height) as f32).min(1.0);
        let new_width = (width as f32 * scale) as u32;
        let new_height = (height as f32 * scale) as u32;
        debug!(
            "Redimensionando: {}x{} -> {}x{}",
            width, height, new_width, new_height
        );
        img = image::imageops::resize(
            &img,
            new_width,
            new_height,
            image::imageops::FilterType::Lanczos3,
        );
    }

    // 2. Reducción de ruido (gaussian blur ligero)
    if options.denoise {
        img = gaussian_blur_f32(&img, 0.5);
    }

    // 3. Mejora de contraste
    if options.enhance_contrast {
        img = enhance_contrast(&img);
    }

    // 4. Corrección de inclinación (deskew)
    if options.deskew {
        if let Some(angle) = detect_skew_angle(&img) {
            if angle.abs() > 0.5 {
                debug!("Corrigiendo inclinación: {:.2}°", angle);
                img = rotate_image(&img, -angle);
            }
        }
    }

    // 5. Binarización (opcional)
    if options.binarize {
        img = binarize_adaptive(&img);
    }

    img
}

/// Mejorar contraste usando CLAHE simplificado
fn enhance_contrast(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    // Convertir a LAB para modificar solo luminancia
    let mut lab = ImageBuffer::new(img.width(), img.height());

    for (x, y, pixel) in img.enumerate_pixels() {
        let (l, a, b) = rgb_to_lab(pixel[0], pixel[1], pixel[2]);

        // Ecualización simple de luminancia
        let l_enhanced = ((l as f32 / 255.0).powf(0.8) * 255.0) as u8;

        let (r, g, b) = lab_to_rgb(l_enhanced, a, b);
        lab.put_pixel(x, y, Rgba([r, g, b, pixel[3]]));
    }

    lab
}

/// Binarización adaptativa simple (threshold global)
fn binarize_adaptive(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let gray = to_grayscale(img);
    let threshold = 128u8;

    ImageBuffer::from_fn(gray.width(), gray.height(), |x, y| {
        let v = if gray.get_pixel(x, y)[0] > threshold {
            255u8
        } else {
            0u8
        };
        Rgba([v, v, v, 255])
    })
}

/// Convertir a escala de grises
fn to_grayscale(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> GrayImage {
    GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        // Luminosidad ponderada
        let gray = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
        image::Luma([gray])
    })
}

/// Detectar ángulo de inclinación usando proyección horizontal
fn detect_skew_angle(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> Option<f32> {
    let gray = to_grayscale(img);
    let (width, height) = gray.dimensions();

    // Proyección horizontal
    let mut projections = vec![0u32; height as usize];
    for y in 0..height {
        let mut sum = 0u32;
        for x in 0..width {
            sum += gray.get_pixel(x, y)[0] as u32;
        }
        projections[y as usize] = sum;
    }

    // Buscar picos en la proyección (líneas de texto)
    // Simplificado: usar transformada de Hough o análisis de Fourier en implementación real
    None
}

/// Rotar imagen
fn rotate_image(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    angle_degrees: f32,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let angle_rad = angle_degrees.to_radians();
    let (width, height) = img.dimensions();

    // Calcular nuevas dimensiones
    let cos_a = angle_rad.cos().abs();
    let sin_a = angle_rad.sin().abs();
    let new_width = (width as f32 * cos_a + height as f32 * sin_a).ceil() as u32;
    let new_height = (width as f32 * sin_a + height as f32 * cos_a).ceil() as u32;

    let mut rotated = ImageBuffer::new(new_width, new_height);
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let ncx = new_width as f32 / 2.0;
    let ncy = new_height as f32 / 2.0;

    for y in 0..new_height {
        for x in 0..new_width {
            // Transformación inversa
            let dx = x as f32 - ncx;
            let dy = y as f32 - ncy;
            let src_x = dx * angle_rad.cos() - dy * angle_rad.sin() + cx;
            let src_y = dx * angle_rad.sin() + dy * angle_rad.cos() + cy;

            if src_x >= 0.0
                && src_x < width as f32 - 1.0
                && src_y >= 0.0
                && src_y < height as f32 - 1.0
            {
                // Interpolación bilineal
                let x0 = src_x.floor() as u32;
                let y0 = src_y.floor() as u32;
                let x1 = (x0 + 1).min(width - 1);
                let y1 = (y0 + 1).min(height - 1);

                let fx = src_x - x0 as f32;
                let fy = src_y - y0 as f32;

                let p00 = img.get_pixel(x0, y0);
                let p10 = img.get_pixel(x1, y0);
                let p01 = img.get_pixel(x0, y1);
                let p11 = img.get_pixel(x1, y1);

                let mut result = [0u8; 4];
                for c in 0..4 {
                    let v00 = p00[c] as f32;
                    let v10 = p10[c] as f32;
                    let v01 = p01[c] as f32;
                    let v11 = p11[c] as f32;

                    let v0 = v00 * (1.0 - fx) + v10 * fx;
                    let v1 = v01 * (1.0 - fx) + v11 * fx;
                    result[c] = (v0 * (1.0 - fy) + v1 * fy) as u8;
                }
                rotated.put_pixel(x, y, Rgba(result));
            }
        }
    }

    rotated
}

/// RGB a LAB (simplificado)
fn rgb_to_lab(r: u8, g: u8, b: u8) -> (u8, i8, i8) {
    // Conversión simplificada sRGB -> LAB
    let r = r as f32 / 255.0;
    let g = g as f32 / 255.0;
    let b = b as f32 / 255.0;

    // sRGB a XYZ
    let x = r * 0.4124 + g * 0.3576 + b * 0.1805;
    let y = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let z = r * 0.0193 + g * 0.1192 + b * 0.9505;

    // XYZ a LAB (D65)
    let fx = lab_f(x / 0.95047);
    let fy = lab_f(y / 1.0);
    let fz = lab_f(z / 1.08883);

    let l = (116.0 * fy - 16.0).clamp(0.0, 100.0);
    let a = 500.0 * (fx - fy);
    let b = 200.0 * (fy - fz);

    (l as u8, a as i8, b as i8)
}

fn lab_f(t: f32) -> f32 {
    if t > 0.008856 {
        t.cbrt()
    } else {
        7.787 * t + 16.0 / 116.0
    }
}

/// LAB a RGB
fn lab_to_rgb(l: u8, a: i8, b: i8) -> (u8, u8, u8) {
    let l = l as f32;
    let a = a as f32;
    let b = b as f32;

    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;

    let x = lab_f_inv(fx) * 0.95047;
    let y = lab_f_inv(fy) * 1.0;
    let z = lab_f_inv(fz) * 1.08883;

    // XYZ a sRGB
    let r = x * 3.2406 + y * -1.5372 + z * -0.4986;
    let g = x * -0.9689 + y * 1.8758 + z * 0.0415;
    let b = x * 0.0557 + y * -0.2040 + z * 1.0570;

    let clamp = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    (clamp(r), clamp(g), clamp(b))
}

fn lab_f_inv(t: f32) -> f32 {
    if t > 0.206893 {
        t * t * t
    } else {
        (t - 16.0 / 116.0) / 7.787
    }
}

/// Recortar imagen a región de interés (bounding box de texto)
pub fn crop_to_text_region(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    padding: u32,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let gray = to_grayscale(img);
    let (width, height) = gray.dimensions();

    // Encontrar bounding box de píxeles no blancos
    let mut min_x = width;
    let mut max_x = 0;
    let mut min_y = height;
    let mut max_y = 0;

    for y in 0..height {
        for x in 0..width {
            if gray.get_pixel(x, y)[0] < 250 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }

    if min_x >= max_x || min_y >= max_y {
        return img.clone();
    }

    // Aplicar padding
    min_x = min_x.saturating_sub(padding);
    min_y = min_y.saturating_sub(padding);
    max_x = (max_x + padding).min(width - 1);
    max_y = (max_y + padding).min(height - 1);

    let crop_width = max_x - min_x + 1;
    let crop_height = max_y - min_y + 1;

    image::imageops::crop_imm(img, min_x, min_y, crop_width, crop_height).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn test_preprocess_noop() {
        let img = ImageBuffer::from_fn(100, 100, |_, _| Rgba([128, 128, 128, 255]));
        let opts = PreprocessOptions {
            max_dimension: 3200,
            enhance_contrast: false,
            denoise: false,
            binarize: false,
            deskew: false,
        };
        let result = preprocess_for_ocr(&img, opts);
        assert_eq!(result.dimensions(), (100, 100));
    }

    #[test]
    fn test_preprocess_resize() {
        let img = ImageBuffer::from_fn(4000, 3000, |_, _| Rgba([128, 128, 128, 255]));
        let opts = PreprocessOptions::default();
        let result = preprocess_for_ocr(&img, opts);
        assert!(result.width() <= 3200);
        assert!(result.height() <= 3200);
    }

    #[test]
    fn test_enhance_contrast() {
        let img = ImageBuffer::from_fn(100, 100, |_, _| Rgba([100, 100, 100, 255]));
        let opts = PreprocessOptions {
            enhance_contrast: true,
            ..Default::default()
        };
        let result = preprocess_for_ocr(&img, opts);
        let pixel = result.get_pixel(50, 50);
        // Contraste debería aumentar valores medios
        assert!(pixel[0] >= 100);
    }

    #[test]
    fn test_crop_to_text_region() {
        // Imagen con texto en el centro
        let mut img = ImageBuffer::from_fn(200, 200, |_, _| Rgba([255, 255, 255, 255]));
        // Dibujar rectángulo negro (simular texto)
        for y in 80..120 {
            for x in 60..140 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }

        let cropped = crop_to_text_region(&img, 10);
        assert!(cropped.width() < 200);
        assert!(cropped.height() < 200);
        assert!(cropped.width() > 60); // 80px texto + 20 padding
    }
}
