//! Convert one or more raster images (PNG, JPEG, WebP, GIF, BMP, TIFF) into a clean,
//! Poppler-friendly multi-page PDF so the full optical scanning, 2-up spread splitting,
//! VLM transcription, HITL review, and EPUB 3.3 verification pipeline works seamlessly.

use std::cmp::Ordering;
use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{
    ColorType, DynamicImage, GrayAlphaImage, GrayImage, ImageBuffer, ImageDecoder, ImageReader,
    Limits, Luma, LumaA, Rgb, RgbImage, Rgba, RgbaImage,
};
use lopdf::{Document, Object, Stream, dictionary};
use tiff::decoder::{
    Decoder as TiffDecoder, DecodingResult as TiffDecodingResult, Limits as TiffLimits,
};
use tiff::tags::Tag as TiffTag;
use unspine_core::AppError;

const MAX_DECODE_DIM: u32 = 16_384;
const MAX_DECODE_PIXELS: u64 = 36_000_000;
const MAX_DECODE_ALLOC_BYTES: u64 = 256 * 1024 * 1024;
const DEFAULT_MAX_PACKED_PDF_BYTES: usize = 128 * 1024 * 1024;
const MAX_EMBED_LONG_EDGE_PX: u32 = 3_000;
const EMBED_JPEG_QUALITY: u8 = 93;
const TARGET_EMBED_DPI: f32 = 150.0;
const MIN_PAGE_LONG_EDGE_PT: f32 = 420.0;

/// Supported raster image extensions (lowercase, without leading dot).
pub const SUPPORTED_IMAGE_EXTENSIONS: &[&str] =
    &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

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
    if bytes.len() >= 4 && (bytes.starts_with(b"II\x2a\x00") || bytes.starts_with(b"MM\x00\x2a")) {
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
                match a_trim
                    .len()
                    .cmp(&b_trim.len())
                    .then_with(|| a_trim.cmp(b_trim))
                {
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
    let first_nonzero = digits
        .iter()
        .position(|&b| b != b'0')
        .unwrap_or(digits.len());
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

fn is_tiff_magic(bytes: &[u8]) -> bool {
    bytes.len() >= 4 && (bytes.starts_with(b"II\x2a\x00") || bytes.starts_with(b"MM\x00\x2a"))
}

fn validate_decode_dimensions(
    name: &str,
    raw_w: u32,
    raw_h: u32,
    raw_decode_bytes: u64,
) -> Result<(), AppError> {
    if raw_w == 0 || raw_h == 0 {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' has zero dimensions ({raw_w}x{raw_h})"
        )));
    }
    if raw_w > MAX_DECODE_DIM || raw_h > MAX_DECODE_DIM {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' ({raw_w}x{raw_h}) exceeds maximum dimension ({MAX_DECODE_DIM}px)"
        )));
    }
    let pixels = (raw_w as u64).saturating_mul(raw_h as u64);
    if pixels > MAX_DECODE_PIXELS {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' ({raw_w}x{raw_h}) exceeds the {} megapixel safety limit",
            MAX_DECODE_PIXELS / 1_000_000
        )));
    }
    let rgba_est_bytes = pixels.saturating_mul(4);
    if raw_decode_bytes > MAX_DECODE_ALLOC_BYTES || rgba_est_bytes > MAX_DECODE_ALLOC_BYTES {
        return Err(AppError::InvalidPdf(format!(
            "image '{name}' ({raw_w}x{raw_h}) exceeds the {} MiB decoded memory safety limit",
            MAX_DECODE_ALLOC_BYTES / (1024 * 1024)
        )));
    }
    Ok(())
}

fn prepare_dynamic_image(
    name: &str,
    mut img: DynamicImage,
    orientation: image::metadata::Orientation,
) -> Result<(Vec<u8>, u32, u32), AppError> {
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
        .map_err(|e| {
            AppError::InvalidPdf(format!("failed to encode '{name}' for PDF packing: {e}"))
        })?;

    Ok((jpeg_buf, w, h))
}

fn tiff_result_to_dynamic_image(
    name: &str,
    w: u32,
    h: u32,
    ct: tiff::ColorType,
    res: TiffDecodingResult,
) -> Result<DynamicImage, AppError> {
    let px = (w as usize).saturating_mul(h as usize);
    match (ct, res) {
        (tiff::ColorType::Gray(1), TiffDecodingResult::U8(buf)) => {
            let row_bytes = (w as usize).div_ceil(8);
            let mut out = vec![0u8; px];
            for y in 0..h as usize {
                let row_start = y * row_bytes;
                for x in 0..w as usize {
                    let byte = buf.get(row_start + (x / 8)).copied().unwrap_or(0);
                    let bit = (byte >> (7 - (x % 8))) & 1;
                    out[y * (w as usize) + x] = if bit != 0 { 255 } else { 0 };
                }
            }
            GrayImage::from_raw(w, h, out)
                .map(DynamicImage::ImageLuma8)
                .ok_or_else(|| {
                    AppError::InvalidPdf(format!("invalid 1-bit TIFF buffer in '{name}'"))
                })
        }
        (tiff::ColorType::Gray(8), TiffDecodingResult::U8(buf)) => GrayImage::from_raw(w, h, buf)
            .map(DynamicImage::ImageLuma8)
            .ok_or_else(|| AppError::InvalidPdf(format!("invalid Gray8 TIFF buffer in '{name}'"))),
        (tiff::ColorType::Gray(16), TiffDecodingResult::U16(buf)) => ImageBuffer::<
            Luma<u16>,
            Vec<u16>,
        >::from_raw(w, h, buf)
        .map(DynamicImage::ImageLuma16)
        .ok_or_else(|| AppError::InvalidPdf(format!("invalid Gray16 TIFF buffer in '{name}'"))),
        (tiff::ColorType::GrayA(8), TiffDecodingResult::U8(buf)) => {
            GrayAlphaImage::from_raw(w, h, buf)
                .map(DynamicImage::ImageLumaA8)
                .ok_or_else(|| {
                    AppError::InvalidPdf(format!("invalid GrayA8 TIFF buffer in '{name}'"))
                })
        }
        (tiff::ColorType::GrayA(16), TiffDecodingResult::U16(buf)) => ImageBuffer::<
            LumaA<u16>,
            Vec<u16>,
        >::from_raw(w, h, buf)
        .map(DynamicImage::ImageLumaA16)
        .ok_or_else(|| AppError::InvalidPdf(format!("invalid GrayA16 TIFF buffer in '{name}'"))),
        (tiff::ColorType::RGB(8), TiffDecodingResult::U8(buf)) => RgbImage::from_raw(w, h, buf)
            .map(DynamicImage::ImageRgb8)
            .ok_or_else(|| AppError::InvalidPdf(format!("invalid RGB8 TIFF buffer in '{name}'"))),
        (tiff::ColorType::RGB(16), TiffDecodingResult::U16(buf)) => {
            ImageBuffer::<Rgb<u16>, Vec<u16>>::from_raw(w, h, buf)
                .map(DynamicImage::ImageRgb16)
                .ok_or_else(|| {
                    AppError::InvalidPdf(format!("invalid RGB16 TIFF buffer in '{name}'"))
                })
        }
        (tiff::ColorType::RGBA(8), TiffDecodingResult::U8(buf)) => RgbaImage::from_raw(w, h, buf)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| AppError::InvalidPdf(format!("invalid RGBA8 TIFF buffer in '{name}'"))),
        (tiff::ColorType::RGBA(16), TiffDecodingResult::U16(buf)) => ImageBuffer::<
            Rgba<u16>,
            Vec<u16>,
        >::from_raw(w, h, buf)
        .map(DynamicImage::ImageRgba16)
        .ok_or_else(|| AppError::InvalidPdf(format!("invalid RGBA16 TIFF buffer in '{name}'"))),
        (tiff::ColorType::CMYK(8), TiffDecodingResult::U8(buf)) => {
            if buf.len() < px.saturating_mul(4) {
                return Err(AppError::InvalidPdf(format!(
                    "truncated CMYK8 TIFF buffer in '{name}'"
                )));
            }
            let mut rgb = Vec::with_capacity(px.saturating_mul(3));
            for cmyk in buf.as_chunks::<4>().0.iter().take(px) {
                let c = cmyk[0] as u16;
                let m = cmyk[1] as u16;
                let y = cmyk[2] as u16;
                let k = 255u16 - cmyk[3] as u16;
                rgb.push((((255 - c) * k + 127) / 255) as u8);
                rgb.push((((255 - m) * k + 127) / 255) as u8);
                rgb.push((((255 - y) * k + 127) / 255) as u8);
            }
            RgbImage::from_raw(w, h, rgb)
                .map(DynamicImage::ImageRgb8)
                .ok_or_else(|| {
                    AppError::InvalidPdf(format!("invalid CMYK8 TIFF buffer in '{name}'"))
                })
        }
        (tiff::ColorType::CMYK(16), TiffDecodingResult::U16(buf)) => {
            if buf.len() < px.saturating_mul(4) {
                return Err(AppError::InvalidPdf(format!(
                    "truncated CMYK16 TIFF buffer in '{name}'"
                )));
            }
            let mut rgb = Vec::with_capacity(px.saturating_mul(3));
            for cmyk in buf.as_chunks::<4>().0.iter().take(px) {
                let c = cmyk[0] >> 8;
                let m = cmyk[1] >> 8;
                let y = cmyk[2] >> 8;
                let k = 255u16 - (cmyk[3] >> 8);
                rgb.push((((255 - c) * k + 127) / 255) as u8);
                rgb.push((((255 - m) * k + 127) / 255) as u8);
                rgb.push((((255 - y) * k + 127) / 255) as u8);
            }
            RgbImage::from_raw(w, h, rgb)
                .map(DynamicImage::ImageRgb8)
                .ok_or_else(|| {
                    AppError::InvalidPdf(format!("invalid CMYK16 TIFF buffer in '{name}'"))
                })
        }
        (other_ct, _) => Err(AppError::InvalidPdf(format!(
            "unsupported multi-page TIFF color format {other_ct:?} in '{name}'"
        ))),
    }
}

fn check_packed_size_budget(
    name: &str,
    cumulative_bytes: usize,
    max_output_bytes: usize,
) -> Result<(), AppError> {
    if cumulative_bytes > max_output_bytes {
        let limit_mb = (max_output_bytes as f64 / (1024.0 * 1024.0)).max(0.1);
        return Err(AppError::InvalidPdf(format!(
            "packed PDF for '{name}' exceeds the {limit_mb:.0} MB size safety limit"
        )));
    }
    Ok(())
}

fn decode_tiff_pages(
    name: &str,
    bytes: &[u8],
    existing_pages: usize,
    max_pages: u32,
    cumulative_bytes: &mut usize,
    max_output_bytes: usize,
) -> Result<Vec<(Vec<u8>, u32, u32)>, AppError> {
    let mut tiff_limits = TiffLimits::default();
    tiff_limits.decoding_buffer_size = MAX_DECODE_ALLOC_BYTES as usize;
    tiff_limits.intermediate_buffer_size = MAX_DECODE_ALLOC_BYTES as usize;
    tiff_limits.ifd_value_size = 8 * 1024 * 1024;

    let mut decoder = TiffDecoder::new(Cursor::new(bytes))
        .map_err(|e| AppError::InvalidPdf(format!("failed to decode TIFF '{name}': {e}")))?
        .with_limits(tiff_limits);

    // Single-frame TIFFs can reuse `image`'s full decoder (handles planar/palette/all bit depths).
    if !decoder.more_images() {
        if max_pages > 0 && existing_pages.saturating_add(1) > max_pages as usize {
            return Err(AppError::InvalidPdf(format!(
                "'{name}' exceeds the {max_pages} page limit"
            )));
        }
        let page = decode_and_prepare_single_page(name, bytes)?;
        *cumulative_bytes = cumulative_bytes.saturating_add(page.0.len());
        check_packed_size_budget(name, *cumulative_bytes, max_output_bytes)?;
        return Ok(vec![page]);
    }

    let mut pages = Vec::new();
    let mut frame_idx = 0usize;
    loop {
        frame_idx += 1;
        if max_pages > 0 && existing_pages.saturating_add(frame_idx) > max_pages as usize {
            return Err(AppError::InvalidPdf(format!(
                "multi-page TIFF '{name}' exceeds the {max_pages} page limit"
            )));
        }
        let (raw_w, raw_h) = decoder.dimensions().map_err(|e| {
            AppError::InvalidPdf(format!(
                "failed to read dimensions of TIFF '{name}' page {frame_idx}: {e}"
            ))
        })?;
        let ct = decoder.colortype().map_err(|e| {
            AppError::InvalidPdf(format!(
                "failed to read color type of TIFF '{name}' page {frame_idx}: {e}"
            ))
        })?;
        let bpp: u64 = match ct {
            tiff::ColorType::Gray(1) | tiff::ColorType::Gray(8) => 1,
            tiff::ColorType::Gray(16) | tiff::ColorType::GrayA(8) => 2,
            tiff::ColorType::RGB(8) => 3,
            tiff::ColorType::RGBA(8) | tiff::ColorType::CMYK(8) | tiff::ColorType::GrayA(16) => 4,
            tiff::ColorType::RGB(16) => 6,
            tiff::ColorType::RGBA(16) | tiff::ColorType::CMYK(16) => 8,
            _ => 4,
        };
        let est_bytes = (raw_w as u64)
            .saturating_mul(raw_h as u64)
            .saturating_mul(bpp);
        let frame_label = format!("{name}#page{frame_idx}");
        validate_decode_dimensions(&frame_label, raw_w, raw_h, est_bytes)?;

        let orientation = decoder
            .find_tag_unsigned::<u16>(TiffTag::Orientation)
            .ok()
            .flatten()
            .and_then(|v| u8::try_from(v).ok())
            .and_then(image::metadata::Orientation::from_exif)
            .unwrap_or(image::metadata::Orientation::NoTransforms);

        let decoded = decoder.read_image().map_err(|e| {
            AppError::InvalidPdf(format!(
                "failed to decode pixels of TIFF '{name}' page {frame_idx}: {e}"
            ))
        })?;
        let img = tiff_result_to_dynamic_image(&frame_label, raw_w, raw_h, ct, decoded)?;
        let prepared = prepare_dynamic_image(&frame_label, img, orientation)?;
        *cumulative_bytes = cumulative_bytes.saturating_add(prepared.0.len());
        check_packed_size_budget(name, *cumulative_bytes, max_output_bytes)?;
        pages.push(prepared);

        if !decoder.more_images() {
            break;
        }
        decoder.next_image().map_err(|e| {
            AppError::InvalidPdf(format!(
                "failed to advance to next page in TIFF '{name}' after page {frame_idx}: {e}"
            ))
        })?;
    }
    Ok(pages)
}

fn decode_and_prepare_single_page(
    name: &str,
    bytes: &[u8],
) -> Result<(Vec<u8>, u32, u32), AppError> {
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
        .map_err(|e| {
            AppError::InvalidPdf(format!("failed to detect image format for '{name}': {e}"))
        })?;
    reader.limits(limits);

    let mut decoder = reader
        .into_decoder()
        .map_err(|e| AppError::InvalidPdf(format!("failed to decode image '{name}': {e}")))?;

    let (raw_w, raw_h) = decoder.dimensions();
    let raw_decode_bytes = decoder.total_bytes();
    validate_decode_dimensions(name, raw_w, raw_h, raw_decode_bytes)?;

    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let img = DynamicImage::from_decoder(decoder)
        .map_err(|e| AppError::InvalidPdf(format!("failed to decode pixels of '{name}': {e}")))?;
    prepare_dynamic_image(name, img, orientation)
}

/// Pack one or more raster images into a valid multi-page PDF document.
///
/// Each image (and every frame of a multi-page TIFF) becomes a PDF page preserving
/// exact aspect ratio, EXIF orientation, and alpha-over-white compositing.
pub fn pack_images_to_pdf(images: &[(String, Vec<u8>)]) -> Result<Vec<u8>, AppError> {
    pack_images_to_pdf_with_limits(images, 0, DEFAULT_MAX_PACKED_PDF_BYTES)
}

/// Pack one or more raster images (including multi-page TIFF frames) into a PDF while
/// enforcing an optional total page cap (`max_pages == 0` disables the page cap).
pub fn pack_images_to_pdf_with_max_pages(
    images: &[(String, Vec<u8>)],
    max_pages: u32,
) -> Result<Vec<u8>, AppError> {
    pack_images_to_pdf_with_limits(images, max_pages, DEFAULT_MAX_PACKED_PDF_BYTES)
}

/// Pack one or more raster images (including multi-page TIFF frames) into a PDF while
/// enforcing both a total page cap and a cumulative encoded output size budget so a small
/// multi-page TIFF cannot amplify into a multi-hundred-megabyte in-memory PDF.
pub fn pack_images_to_pdf_with_limits(
    images: &[(String, Vec<u8>)],
    max_pages: u32,
    max_output_bytes: usize,
) -> Result<Vec<u8>, AppError> {
    if images.is_empty() {
        return Err(AppError::InvalidPdf("no images provided".into()));
    }
    let effective_max_bytes = if max_output_bytes == 0 {
        DEFAULT_MAX_PACKED_PDF_BYTES
    } else {
        max_output_bytes
    };

    let mut doc = Document::with_version("1.4");
    let pages_id = doc.new_object_id();
    let mut page_ids: Vec<Object> = Vec::with_capacity(images.len());
    let mut cumulative_bytes: usize = 0;

    for (name, raw_bytes) in images {
        if !is_supported_image_magic(raw_bytes) {
            return Err(AppError::InvalidPdf(format!(
                "'{name}' is not a supported image format (PNG, JPEG, WebP, GIF, BMP, TIFF)"
            )));
        }
        let decoded_pages = if is_tiff_magic(raw_bytes) {
            decode_tiff_pages(
                name,
                raw_bytes,
                page_ids.len(),
                max_pages,
                &mut cumulative_bytes,
                effective_max_bytes,
            )?
        } else {
            if max_pages > 0 && page_ids.len().saturating_add(1) > max_pages as usize {
                return Err(AppError::InvalidPdf(format!(
                    "uploaded images exceed the {max_pages} page limit"
                )));
            }
            let page = decode_and_prepare_single_page(name, raw_bytes)?;
            cumulative_bytes = cumulative_bytes.saturating_add(page.0.len());
            check_packed_size_budget(name, cumulative_bytes, effective_max_bytes)?;
            vec![page]
        };

        for (jpeg_bytes, w, h) in decoded_pages {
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
        assert_eq!(
            names,
            vec!["page_1.png", "page_2.png", "page_02.png", "page_10.png"]
        );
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
        let img2 =
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(800, 600, Rgba([30, 80, 160, 128])));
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

    #[test]
    fn multipage_tiff_decodes_all_pages_and_enforces_max_pages_cap() {
        use tiff::encoder::TiffEncoder;
        use tiff::encoder::colortype::RGB8;

        let mut tiff_buf = Cursor::new(Vec::new());
        {
            let mut enc = TiffEncoder::new(&mut tiff_buf).expect("tiff encoder");
            // Page 1: portrait 120x180
            let p1 = vec![240u8; 120 * 180 * 3];
            enc.write_image::<RGB8>(120, 180, &p1).expect("page 1");
            // Page 2: landscape 200x100
            let p2 = vec![200u8; 200 * 100 * 3];
            enc.write_image::<RGB8>(200, 100, &p2).expect("page 2");
            // Page 3: portrait 140x210
            let p3 = vec![160u8; 140 * 210 * 3];
            enc.write_image::<RGB8>(140, 210, &p3).expect("page 3");
        }
        let tiff_bytes = tiff_buf.into_inner();
        assert!(is_supported_image_magic(&tiff_bytes));

        // 1. All 3 frames are decoded without silent page loss.
        let pdf_bytes = pack_images_to_pdf_with_max_pages(
            &[("scan_bundle.tif".into(), tiff_bytes.clone())],
            10,
        )
        .expect("pack 3-page tiff");
        let tmp = NamedTempFile::new().expect("tempfile");
        std::fs::write(tmp.path(), &pdf_bytes).expect("write pdf");
        let (meta, pages) = inspect_pdf(tmp.path()).expect("inspect tiff pdf");
        assert_eq!(meta.page_count, 3, "all 3 TIFF pages must be preserved");
        assert_eq!(pages.len(), 3);
        assert!(pages[0].transform.height_pt > pages[0].transform.width_pt);
        assert!(pages[1].transform.width_pt > pages[1].transform.height_pt);
        assert!(pages[2].transform.height_pt > pages[2].transform.width_pt);

        // 2. Enforces max_pages cap cleanly when multi-page TIFF exceeds limit.
        let err = pack_images_to_pdf_with_max_pages(&[("scan_bundle.tif".into(), tiff_bytes)], 2)
            .expect_err("3-page tiff must be rejected when max_pages=2");
        assert!(matches!(err, AppError::InvalidPdf(_)));
        assert!(err.to_string().contains("exceeds the 2 page limit"));
    }

    fn make_exif_oriented_jpeg(orientation: u8) -> Vec<u8> {
        // Landscape 120x80 image with 4 distinct solid quadrants:
        // TL=red, TR=green, BL=blue, BR=yellow
        let mut rgb = RgbImage::new(120, 80);
        for y in 0..80u32 {
            for x in 0..120u32 {
                let px = match (x < 60, y < 40) {
                    (true, true) => Rgb([255, 0, 0]),
                    (false, true) => Rgb([0, 255, 0]),
                    (true, false) => Rgb([0, 0, 255]),
                    (false, false) => Rgb([255, 255, 0]),
                };
                rgb.put_pixel(x, y, px);
            }
        }
        let raw_jpeg = encode_image(&DynamicImage::ImageRgb8(rgb), ImageFormat::Jpeg);
        assert_eq!(&raw_jpeg[..2], &[0xFF, 0xD8]);

        // Minimal valid APP1 Exif segment (little-endian TIFF header + IFD0 Orientation tag 0x0112).
        let app1_payload: Vec<u8> = vec![
            b'E',
            b'x',
            b'i',
            b'f',
            0x00,
            0x00, // Exif identifier
            b'I',
            b'I',
            0x2A,
            0x00, // Little-endian TIFF magic
            0x08,
            0x00,
            0x00,
            0x00, // Offset to IFD0
            0x01,
            0x00, // 1 IFD entry
            0x12,
            0x01, // Tag: Orientation (0x0112)
            0x03,
            0x00, // Type: SHORT
            0x01,
            0x00,
            0x00,
            0x00, // Count: 1
            orientation,
            0x00,
            0x00,
            0x00, // Value
            0x00,
            0x00,
            0x00,
            0x00, // Next IFD offset: 0
        ];
        let seg_len = (app1_payload.len() + 2) as u16;
        let mut out = Vec::with_capacity(raw_jpeg.len() + app1_payload.len() + 4);
        out.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xE1]);
        out.extend_from_slice(&seg_len.to_be_bytes());
        out.extend_from_slice(&app1_payload);
        out.extend_from_slice(&raw_jpeg[2..]);
        out
    }

    fn extract_single_page_jpeg(pdf_bytes: &[u8]) -> RgbImage {
        let doc = Document::load_mem(pdf_bytes).expect("load packed pdf");
        let stream = doc
            .objects
            .values()
            .find_map(|obj| match obj {
                Object::Stream(s)
                    if s.dict.get(b"Subtype").ok().and_then(|v| v.as_name().ok())
                        == Some(b"Image") =>
                {
                    Some(s)
                }
                _ => None,
            })
            .expect("image XObject present");
        image::load_from_memory(&stream.content)
            .expect("decode embedded JPEG")
            .to_rgb8()
    }

    fn assert_rgb_close(actual: Rgb<u8>, expected: [u8; 3], label: &str) {
        let diff = |a: u8, b: u8| a.abs_diff(b);
        assert!(
            diff(actual.0[0], expected[0]) <= 25
                && diff(actual.0[1], expected[1]) <= 25
                && diff(actual.0[2], expected[2]) <= 25,
            "{label}: expected ~{expected:?}, got {:?}",
            actual.0
        );
    }

    #[test]
    fn exif_rotated_jpegs_rotate_dimensions_and_pixels_upright() {
        // Orientation 3 (180°): stays landscape 120x80; TL becomes yellow (old BR).
        let pdf3 = pack_images_to_pdf(&[("o3.jpg".into(), make_exif_oriented_jpeg(3))])
            .expect("pack exif 3");
        let tmp3 = NamedTempFile::new().expect("tmp3");
        std::fs::write(tmp3.path(), &pdf3).expect("write3");
        let (_, p3) = inspect_pdf(tmp3.path()).expect("inspect3");
        assert!(p3[0].transform.width_pt > p3[0].transform.height_pt);
        let img3 = extract_single_page_jpeg(&pdf3);
        assert_eq!(img3.dimensions(), (120, 80));
        assert_rgb_close(*img3.get_pixel(10, 10), [255, 255, 0], "o3 TL");
        assert_rgb_close(*img3.get_pixel(110, 70), [255, 0, 0], "o3 BR");

        // Orientation 6 (90° CW): becomes portrait 80x120; TL=blue, TR=red, BL=yellow, BR=green.
        let pdf6 = pack_images_to_pdf(&[("o6.jpg".into(), make_exif_oriented_jpeg(6))])
            .expect("pack exif 6");
        let tmp6 = NamedTempFile::new().expect("tmp6");
        std::fs::write(tmp6.path(), &pdf6).expect("write6");
        let (_, p6) = inspect_pdf(tmp6.path()).expect("inspect6");
        assert!(p6[0].transform.height_pt > p6[0].transform.width_pt);
        let img6 = extract_single_page_jpeg(&pdf6);
        assert_eq!(img6.dimensions(), (80, 120));
        assert_rgb_close(*img6.get_pixel(10, 10), [0, 0, 255], "o6 TL");
        assert_rgb_close(*img6.get_pixel(70, 10), [255, 0, 0], "o6 TR");
        assert_rgb_close(*img6.get_pixel(10, 110), [255, 255, 0], "o6 BL");
        assert_rgb_close(*img6.get_pixel(70, 110), [0, 255, 0], "o6 BR");

        // Orientation 8 (270° CW / 90° CCW): becomes portrait 80x120; TL=green, TR=yellow, BL=red, BR=blue.
        let pdf8 = pack_images_to_pdf(&[("o8.jpg".into(), make_exif_oriented_jpeg(8))])
            .expect("pack exif 8");
        let tmp8 = NamedTempFile::new().expect("tmp8");
        std::fs::write(tmp8.path(), &pdf8).expect("write8");
        let (_, p8) = inspect_pdf(tmp8.path()).expect("inspect8");
        assert!(p8[0].transform.height_pt > p8[0].transform.width_pt);
        let img8 = extract_single_page_jpeg(&pdf8);
        assert_eq!(img8.dimensions(), (80, 120));
        assert_rgb_close(*img8.get_pixel(10, 10), [0, 255, 0], "o8 TL");
        assert_rgb_close(*img8.get_pixel(70, 10), [255, 255, 0], "o8 TR");
        assert_rgb_close(*img8.get_pixel(10, 110), [255, 0, 0], "o8 BL");
        assert_rgb_close(*img8.get_pixel(70, 110), [0, 0, 255], "o8 BR");
    }

    #[test]
    fn natural_cmp_and_corrupt_image_hardening() {
        let mut names = vec![
            "ch10_p1.png",
            "ch2_p10.png",
            "Ch2_p2.png",
            "페이지_10.png",
            "페이지_2.png",
        ];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(
            names,
            vec![
                "Ch2_p2.png",
                "ch2_p10.png",
                "ch10_p1.png",
                "페이지_2.png",
                "페이지_10.png"
            ]
        );
        // Truncated JPEG header and empty bytes must fail cleanly without panicking.
        assert!(matches!(
            pack_images_to_pdf(&[("empty.jpg".into(), Vec::new())]),
            Err(AppError::InvalidPdf(_))
        ));
        assert!(matches!(
            pack_images_to_pdf(&[("trunc.jpg".into(), vec![0xFF, 0xD8, 0xFF])]),
            Err(AppError::InvalidPdf(_))
        ));
        assert!(matches!(
            pack_images_to_pdf(&[]),
            Err(AppError::InvalidPdf(_))
        ));
    }

    #[test]
    fn decode_pixel_cap_allows_600dpi_a4_and_rejects_over_36mp() {
        // 600 DPI A4 (4960x7016 = 34.8 MP) and exact 36 MP (6000x6000) fit within limit.
        assert!(
            validate_decode_dimensions("a4_600dpi.png", 4_960, 7_016, 4_960 * 7_016 * 4).is_ok()
        );
        assert!(
            validate_decode_dimensions("exact_36mp.png", 6_000, 6_000, 6_000 * 6_000 * 4).is_ok()
        );

        // Over 36 MP (e.g. 6001x6000 or 8000x8000 RGBA bomb) is rejected before pixel decode.
        let err_edge = validate_decode_dimensions("over_36mp.png", 6_001, 6_000, 6_001 * 6_000 * 4)
            .expect_err("6001x6000 must exceed 36 MP cap");
        assert!(
            err_edge.to_string().contains("36 megapixel"),
            "unexpected error: {err_edge}"
        );
        let err_64mp = validate_decode_dimensions("bomb_64mp.png", 8_000, 8_000, 8_000 * 8_000 * 4)
            .expect_err("8000x8000 must exceed 36 MP cap");
        assert!(
            err_64mp.to_string().contains("36 megapixel"),
            "unexpected error: {err_64mp}"
        );
    }

    #[test]
    fn pack_images_with_limits_rejects_multipage_tiff_amplification_early() {
        // Build a small 10-page synthetic TIFF (compresses tiny in TIFF, expands per JPEG page).
        let mut tiff_buf = Vec::new();
        {
            let mut enc = tiff::encoder::TiffEncoder::new(Cursor::new(&mut tiff_buf)).unwrap();
            let pixels: Vec<u8> = (0..(256 * 256 * 3))
                .map(|i| ((i * 37 + (i >> 3) * 17) & 0xFF) as u8)
                .collect();
            for _ in 0..10 {
                enc.write_image::<tiff::encoder::colortype::RGB8>(256, 256, &pixels)
                    .unwrap();
            }
        }
        // Tight cumulative output budget (100 KiB) must abort mid-TIFF instead of packing all pages.
        let err =
            pack_images_to_pdf_with_limits(&[("amp.tif".into(), tiff_buf.clone())], 60, 100 * 1024)
                .expect_err(
                    "amplified multi-page TIFF must abort when cumulative output budget exceeded",
                );
        assert!(
            err.to_string().contains("size safety limit"),
            "unexpected error: {err}"
        );

        // With generous budget, the exact same multi-page TIFF packs cleanly.
        let ok =
            pack_images_to_pdf_with_limits(&[("amp.tif".into(), tiff_buf)], 60, 10 * 1024 * 1024)
                .expect("multi-page TIFF within budget must succeed");
        assert!(ok.starts_with(b"%PDF-"));
    }
}
