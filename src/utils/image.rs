//! Utilidades de imagen

use image::{DynamicImage, GrayImage, ImageBuffer, ImageDecoder, ImageReader, Rgb, Rgba};
use std::io::{BufRead, Seek};
use std::path::Path;

fn decode_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits
}

fn decode_error(error: image::ImageError) -> anyhow::Error {
    match error {
        image::ImageError::Unsupported(_) => anyhow::anyhow!("Formato de imagen no compatible. Usa PNG, JPEG, BMP, TIFF, WebP o GIF. Si es HEIC/HEIF o AVIF, expórtala como JPEG o PNG."),
        image::ImageError::Limits(_) => anyhow::anyhow!("La imagen supera el límite de tamaño (8192 píxeles por lado o 128 MiB decodificados). Reduce las dimensiones y vuelve a intentarlo."),
        other => anyhow::Error::new(other),
    }
}

fn decode_oriented<R: BufRead + Seek>(
    mut reader: ImageReader<R>,
) -> anyhow::Result<image::RgbaImage> {
    reader.limits(decode_limits());
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    // ImageReader::decode reserves the native output before setting decoder
    // limits. Preserve that protection and also bound the final RGBA buffer.
    let mut limits = decode_limits();
    limits
        .check_dimensions(width, height)
        .map_err(decode_error)?;
    let rgba_bytes = u64::from(width) * u64::from(height) * 4;
    limits
        .reserve(decoder.total_bytes().max(rgba_bytes))
        .map_err(decode_error)?;
    decoder.set_limits(limits).map_err(decode_error)?;
    // Malformed optional metadata should not prevent decoding valid pixels.
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

/// Load user-selected images with bounded decoder allocations and EXIF orientation.
pub fn load_image<P: AsRef<Path>>(path: P) -> anyhow::Result<image::RgbaImage> {
    decode_oriented(ImageReader::open(path)?.with_guessed_format()?)
}
pub fn load_image_bytes(bytes: &[u8]) -> anyhow::Result<image::RgbaImage> {
    decode_oriented(ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?)
}

/// Guardar imagen a archivo
pub fn save_image<P: AsRef<Path>>(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    path: P,
) -> anyhow::Result<()> {
    img.save(path)?;
    Ok(())
}

/// Convertir a escala de grises
pub fn to_grayscale(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> GrayImage {
    GrayImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        let gray = (0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32) as u8;
        image::Luma([gray])
    })
}

/// Convertir a RGB
pub fn to_rgb(img: &ImageBuffer<Rgba<u8>, Vec<u8>>) -> ImageBuffer<Rgb<u8>, Vec<u8>> {
    ImageBuffer::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        Rgb([p[0], p[1], p[2]])
    })
}

/// Redimensionar manteniendo aspect ratio
pub fn resize_fit(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    max_width: u32,
    max_height: u32,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    let (width, height) = img.dimensions();
    let scale = (max_width as f32 / width as f32)
        .min(max_height as f32 / height as f32)
        .min(1.0);

    let new_width = (width as f32 * scale) as u32;
    let new_height = (height as f32 * scale) as u32;

    image::imageops::resize(
        img,
        new_width,
        new_height,
        image::imageops::FilterType::Lanczos3,
    )
}

/// Recortar imagen
pub fn crop(
    img: &ImageBuffer<Rgba<u8>, Vec<u8>>,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> ImageBuffer<Rgba<u8>, Vec<u8>> {
    image::imageops::crop_imm(img, x, y, width, height).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_camera_and_screenshot_formats_decode_by_content() {
        let source =
            DynamicImage::ImageRgb8(image::RgbImage::from_pixel(32, 24, Rgb([120, 80, 40])));
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Bmp,
            image::ImageFormat::Tiff,
            image::ImageFormat::WebP,
            image::ImageFormat::Gif,
        ] {
            let mut cursor = std::io::Cursor::new(Vec::new());
            source.write_to(&mut cursor, format).unwrap();
            assert_eq!(
                load_image_bytes(cursor.get_ref()).unwrap().dimensions(),
                (32, 24),
                "{format:?}"
            );
        }
        // Android stores the selected content under a private .input path.
        let path =
            std::env::temp_dir().join(format!("rustytranslate-{}.input", uuid::Uuid::new_v4()));
        let bytes = include_bytes!("../../tests/fixtures/ocr-exif-rotate.jpg");
        std::fs::write(&path, bytes).unwrap();
        let decoded = load_image(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            decoded.unwrap().dimensions(),
            load_image_bytes(bytes).unwrap().dimensions()
        );
    }

    #[test]
    fn jpeg_orientation_and_unsupported_formats_are_explicit() {
        let rotated = include_bytes!("../../tests/fixtures/ocr-exif-rotate.jpg");
        let raw = image::load_from_memory(rotated).unwrap();
        let fixed = load_image_bytes(rotated).unwrap();
        assert_eq!(fixed.dimensions(), (raw.height(), raw.width()));
        assert_eq!(fixed, raw.rotate90().into_rgba8());
        let expected = "Formato de imagen no compatible";
        let avif = include_bytes!("../../tests/fixtures/ocr-unsupported.avif");
        let heic_header = b"\0\0\0\x18ftypheic\0\0\0\0mif1heic";
        for bytes in [&avif[..], &heic_header[..]] {
            let error = load_image_bytes(bytes).unwrap_err().to_string();
            assert!(
                error.contains(expected) && error.contains("HEIC/HEIF") && error.contains("JPEG"),
                "{error}"
            );
        }
    }
}
