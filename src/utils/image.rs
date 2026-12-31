//! Utilidades de imagen

use image::{GrayImage, ImageBuffer, Rgb, Rgba};
use std::path::Path;

fn decode_limits() -> image::Limits {
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    limits
}

/// Load user-selected image with bounded decoder allocations.
pub fn load_image<P: AsRef<Path>>(path: P) -> anyhow::Result<image::RgbaImage> {
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    reader.limits(decode_limits());
    Ok(reader.decode()?.to_rgba8())
}
pub fn load_image_bytes(bytes: &[u8]) -> anyhow::Result<image::RgbaImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    reader.limits(decode_limits());
    Ok(reader.decode()?.to_rgba8())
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
