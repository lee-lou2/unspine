//! Convert one or more raster images (PNG, JPEG, WebP, GIF, BMP, TIFF) into a clean,
//! Poppler-friendly multi-page PDF so the full optical scanning, 2-up spread splitting,
//! VLM transcription, HITL review, and EPUB 3.3 verification pipeline works seamlessly.

use std::cmp::Ordering;
use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, ImageDecoder, ImageReader, Limits, Rgb, RgbImage};
use lopdf::{Document, Object, Stream, dictionary};
use unspine_core::AppError;

const MAX_DECODE_DIM: u32 = 16_384;
const MAX_DECODE_PIXELS: u64 = 64_000_000;
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;
const MAX_EMBED_LONG_EDGE_PX: u32 = 3_000;
const EMBED_JPEG_QUALITY: u8 = 93;
const TARGET_EMBED_DPI: f32 = 150.0;
const MIN_PAGE_LONG_EDGE_PT: f32 = 420.0;

/// Supported raster image extensions (lowercase, without leading dot).
pub const SUPPORTED_IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff",
];

/// Fast magic-byte check for PNG, JPEG, WebP, GIF, BMP, and TIFF images.
pub fn is_supported_image_magic(bytes: &[u8]) -> bool {
    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if bytes.len() >= 8 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return true;
    }
    // JPEG: FF D8 FF
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return true;
    }
    // WebP: RIFF....WEBP
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return true;
    }
    // GIF: GIF87a / GIF89a
    if bytes.len() >= 6 && (bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")) {
        return true;
    }
    // BMP: BM (at least 14-byte header)
    if bytes.len() >= 14 && bytes.starts_with(b"BM") {
        return true;
    }
    // TIFF: II*\0 (little-endian) or MM\0* (big-endian)
    if bytes.len() >= 4
        && (bytes.starts_with(b"II\x2a\x00") || bytes.starts_with(b"MM\x00\x2a"))
    {
        return true;
    }
    false
}

/// Returns true when the path has a supported image file extension.
pub fn is_supported_image_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_IMAGE_EXTENSIONS.contains(&lower.as_str())
        })
        .unwrap_or(false)
}

/// Natural filename ordering so `page_2.png` sorts before `page_10.png`.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.as_bytes().iter().peekable();
    let mut bi = b.as_bytes().iter().peekable();

    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return a.cmp(b),
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&&ac), Some(&&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut a_digits = Vec::new();
                while let Some(&&c) = ai.peek() {
                    if c.is_ascii_digit() {
                        a_digits.push(c);
                        ai.next();
                    } else {
                        break;
                    }
                }
                let mut b_digits = Vec::new();
                while let Some(&&c) = bi.peek() {
                    if c.is_ascii_digit() {
                        b_digits.push(c);
                        bi.next();
                    } else {
                        break;
                    }
                }
                let a_trim = trim_leading_zeros(&a_digits);
                let b_trim = trim_leading_zeros(&b_digits);
                match a_trim.len().cmp(&b_trim.len()).then_with(|| a_trim.cmp(b_trim)) {
                    Ordering::Equal => match a_digits.len().cmp(&b_digits.len()) {
                        Ordering::Equal => continue,
                        other => return other,
                    },
                    other => return other,
                }
            }
            (Some(&&ac), Some(&&bc)) => {
                ai.next();
                bi.next();
                match ac.to_ascii_lowercase().cmp(&bc.to_ascii_lowercase()) {
                    Ordering::Equal => continue,
                    other => return other,
                }
            }
        }
    }
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let first_nonzero = digits.iter().position(|&b| b != b'0').unwrap_or(digits.len());
    &digits[first_nonzero..]
}

/// Flatten an image onto a pure white background if it has an alpha channel so transparent
/// diagrams/screenshots never turn into black squares when encoded as RGB JPEG.
fn flatten_to_rgb8(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let [r, g, b, a] = px.0;
        if a == 255 {
            out.put_pixel(x, y, Rgb([r, g, b]));
        } else if a == 0 {
            out.put_pixel(x, y, Rgb([255, 255, 255]));
        } else {
            let alpha = a as u16;
            let inv = 255u16 - alpha;
            let nr = ((r as u16 * alpha + 255 * inv + 127) / 255) as u8;
            let ng = ((g as u16 * alpha + 255 * inv + 127) / 255) as u8;
            let nb = ((b as u16 * alpha + 255 * inv + 127) / 255) as u8;
            out.put_pixel(x, y, Rgb([nr, ng, nb]));
        }
    }
    out
}

fn decode_and_prepare_page(name: &str, bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), AppError> {
    if !is_supported_image_magic(bytes) {
        return Err(AppError::InvalidPdf(format!(
            "'{name}' is not a supported image format (PNG, JPEG, WebP, GIF, BMP, TIFF)"
        )));
    }

    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DECODE_DIM);
    limits.max_image_height = Some(MAX_DECODE_DIM);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| AppError::InvalidPdf(format!("failed to detect image format for '{name}': {e}")))?;
    reader.limits(limits);

    let mut decoder = reader
        .into_decoder()
        .map_err(|e| AppError::InvalidPdf(format!("failed to decode image '{name}': {e}")))?;

    let (raw_w, raw_h) = decoder.dimensions();
    if raw_w == 0 || raw_h == 0 {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' has zero dimensions ({raw_w}x{raw_h})"
        )));
    }
    if (raw_w as u64).saturating_mul(raw_h as u64) > MAX_DECODE_PIXELS {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' ({raw_w}x{raw_h}) exceeds the {} megapixel safety limit",
            MAX_DECODE_PIXELS / 1_000_000
        )));
    }

    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|e| AppError::InvalidPdf(format!("failed to decode pixels of '{name}': {e}")))?;
    img.apply_orientation(orientation);

    let long_edge = img.width().max(img.height());
    if long_edge > MAX_EMBED_LONG_EDGE_PX {
        let scale = MAX_EMBED_LONG_EDGE_PX as f32 / long_edge as f32;
        let nw = ((img.width() as f32 * scale).round() as u32).max(1);
        let nh = ((img.height() as f32 * scale).round() as u32).max(1);
        img = img.resize_exact(nw, nh, FilterType::Triangle);
    }

    let rgb = flatten_to_rgb8(img);
    let (w, h) = rgb.dimensions();

    let mut jpeg_buf = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_buf, EMBED_JPEG_QUALITY);
    encoder
        .encode(rgb.as_raw(), w, h, ColorType::Rgb8.into())
        .map_err(|e| AppError::InvalidPdf(format!("failed to encode '{name}' for PDF packing: {e}")))?;

    Ok((jpeg_buf, w, h))
}

/// Pack one or more raster images into a valid multi-page PDF document.
///
/// Each image becomes one PDF page preserving exact aspect ratio, EXIF orientation,
/// and alpha-over-white compositing.
pub fn pack_images_to_pdf(images: &[(String, Vec<u8>)]) -> Result<Vec<u8>, AppError> {
    if images.is_empty() {
        return Err(AppError::InvalidPdf("no images provided".into()));
    }

    let mut doc = Document::with_version("1.4");
    let pages_id = doc.new_object_id();
    let mut page_ids: Vec<Object> = Vec::with_capacity(images.len());

    for (name, raw_bytes) in images {
        let (jpeg_bytes, w, h) = decode_and_prepare_page(name, raw_bytes)?;

        // Map pixels to PDF points at 150 DPI equivalent; gently upscale tiny screenshots
        // so Poppler renders them at a crisp readable resolution.
        let mut w_pt = (w as f32) * 72.0 / TARGET_EMBED_DPI;
        let mut h_pt = (h as f32) * 72.0 / TARGET_EMBED_DPI;
        let long_pt = w_pt.max(h_pt);
        if long_pt < MIN_PAGE_LONG_EDGE_PT && long_pt > 0.0 {
            let factor = MIN_PAGE_LONG_EDGE_PT / long_pt;
            w_pt *= factor;
            h_pt *= factor;
        }

        let img_stream = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => w as i64,
                "Height" => h as i64,
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8i64,
                "Filter" => "DCTDecode",
            },
            jpeg_bytes,
        );
        let img_id = doc.add_object(img_stream);

        let content_ops = format!("q\n{w_pt:.2} 0 0 {h_pt:.2} 0 0 cm\n/Im0 Do\nQ\n");
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_ops.into_bytes()));

        let resources = dictionary! {
            "XObject" => dictionary! {
                "Im0" => img_id,
            },
        };

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.0.into(), 0.0.into(), w_pt.into(), h_pt.into()],
            "Resources" => resources,
            "Contents" => content_id,
        });
        page_ids.push(page_id.into());
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Count" => page_ids.len() as i64,
            "Kids" => page_ids,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let info_id = doc.add_object(dictionary! {
        "Producer" => Object::string_literal("unspine"),
    });
    doc.trailer.set("Info", info_id);

    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|e| AppError::InvalidPdf(format!("failed to serialize image PDF: {e}")))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect::inspect_pdf;
    use image::{ImageFormat, Rgba, RgbaImage};
    use tempfile::NamedTempFile;

    fn encode_image(img: &DynamicImage, fmt: ImageFormat) -> Vec<u8> {
        let mut cur = Cursor::new(Vec::new());
        img.write_to(&mut cur, fmt).expect("encode test image");
        cur.into_inner()
    }

    #[test]
    fn natural_cmp_orders_numeric_pages_naturally() {
        let mut names = vec!["page_10.png", "page_2.png", "page_1.png", "page_02.png"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["page_1.png", "page_2.png", "page_02.png", "page_10.png"]);
    }

    #[test]
    fn transparent_png_flattens_onto_white_not_black() {
        let mut rgba = RgbaImage::from_pixel(40, 40, Rgba([0, 0, 0, 0]));
        for y in 15..25 {
            for x in 15..25 {
                rgba.put_pixel(x, y, Rgba([20, 20, 20, 255]));
            }
        }
        let flattened = flatten_to_rgb8(DynamicImage::ImageRgba8(rgba));
        assert_eq!(*flattened.get_pixel(0, 0), Rgb([255, 255, 255]));
        assert_eq!(*flattened.get_pixel(20, 20), Rgb([20, 20, 20]));
    }

    #[test]
    fn pack_multi_format_images_roundtrips_through_inspect_pdf() {
        let img1 = DynamicImage::ImageRgb8(RgbImage::from_pixel(600, 800, Rgb([245, 244, 240])));
        let img2 = DynamicImage::ImageRgba8(RgbaImage::from_pixel(800, 600, Rgba([30, 80, 160, 128])));
        let img3 = DynamicImage::ImageRgb8(RgbImage::from_pixel(500, 700, Rgb([250, 250, 250])));

        let png = encode_image(&img1, ImageFormat::Png);
        let webp = encode_image(&img2, ImageFormat::WebP);
        let jpg = encode_image(&img3, ImageFormat::Jpeg);

        assert!(is_supported_image_magic(&png));
        assert!(is_supported_image_magic(&webp));
        assert!(is_supported_image_magic(&jpg));
        assert!(!is_supported_image_magic(b"%PDF-1.7\n"));
        assert!(!is_supported_image_magic(b"<html>hello</html>"));

        let pdf_bytes = pack_images_to_pdf(&[
            ("p1.png".into(), png),
            ("p2.webp".into(), webp),
            ("p3.jpg".into(), jpg),
        ])
        .expect("pack_images_to_pdf");
        assert!(pdf_bytes.starts_with(b"%PDF-"));

        let tmp = NamedTempFile::new().expect("tempfile");
        std::fs::write(tmp.path(), &pdf_bytes).expect("write pdf");
        let (meta, pages) = inspect_pdf(tmp.path()).expect("inspect packed pdf");
        assert_eq!(meta.page_count, 3);
        assert_eq!(pages.len(), 3);
        for p in &pages {
            assert_eq!(p.text_health.char_count, 0);
            assert_eq!(p.images.len(), 1);
        }
        // Page 1 portrait, Page 2 landscape
        assert!(pages[0].transform.height_pt > pages[0].transform.width_pt);
        assert!(pages[1].transform.width_pt > pages[1].transform.height_pt);
    }

    #[test]
    fn rejects_invalid_image_bytes() {
        let err = pack_images_to_pdf(&[("evil.png".into(), b"NOT_AN_IMAGE".to_vec())])
            .expect_err("should reject");
        assert!(matches!(err, AppError::InvalidPdf(_)));
    }
}
