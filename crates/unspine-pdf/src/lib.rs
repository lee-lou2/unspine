//! PDF inspection, rendering, native signal extraction, 2-up spread detection, and smart cropping.

pub mod crop;
pub mod inspect;
pub mod render;

pub use crop::{CroppedResult, crop_region, render_halo_crop};
pub use inspect::{
    BboxLayoutPage, BboxWord, SpreadSplit, dedup_faux_bold, detect_two_up_spread, inspect_pdf,
    parse_bbox_layout_xml,
};
pub use render::{
    DEFAULT_MAX_API_IMAGE_BYTES, PdfRenderer, PopplerRenderer, PopplerStatus, RenderPurpose,
    check_poppler_available, encode_jpeg_under_limit, encode_png, quantize_dimensions,
};

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, Rgb, RgbImage};
    use unspine_core::{
        CropAnomaly, DarkModeHint, NormBox, PhotoCodec, RawTextSpan, RegionKind, SpanTrust,
    };

    #[test]
    fn test_poppler_status_probe() {
        let st = check_poppler_available();
        if st.available {
            assert!(st.pdftoppm_path.is_some());
            assert!(
                st.pdftoppm_version
                    .as_deref()
                    .is_some_and(|v| v.contains("version"))
            );
        } else {
            assert!(st.pdftoppm_version.is_none());
        }
    }

    #[test]
    fn test_quantize_dimensions_align_32_and_clamp() {
        let (w, h) = quantize_dimensions(595.0, 842.0, 150.0, 1024, 1440, true);
        assert_eq!(w % 32, 0);
        assert_eq!(h % 32, 0);
        assert!(h <= 1440);
        assert!(w >= 32 && h >= 32);

        // Pocket A6 page must still be upscaled to min_long_px.
        let (aw, ah) = quantize_dimensions(298.0, 420.0, 120.0, 1024, 1440, true);
        assert_eq!(aw % 32, 0);
        assert_eq!(ah % 32, 0);
        assert!(ah >= 992);
    }

    #[test]
    fn test_encode_jpeg_under_limit_caps_noisy_image() {
        let mut img = RgbImage::new(900, 900);
        let mut seed = 0x1234_5678u32;
        for px in img.pixels_mut() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = (seed >> 16) as u8;
            let g = (seed >> 8) as u8;
            let b = seed as u8;
            *px = Rgb([r, g, b]);
        }
        let bytes = encode_jpeg_under_limit(&DynamicImage::ImageRgb8(img), 45_000).expect("jpeg");
        assert!(!bytes.is_empty());
        assert!(bytes.len() <= 45_000);
        assert_eq!(&bytes[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn test_parse_bbox_layout_xml_decodes_entities_and_cjk() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml">
<body>
<page width="600.0" height="800.0">
  <block xMin="60" yMin="80" xMax="540" yMax="120">
    <line xMin="60" yMin="80" xMax="540" yMax="100">
      <word xMin="60" yMin="80" xMax="120" yMax="100">A&amp;B</word>
      <word xMin="135" yMin="80" xMax="210" yMax="100">한글&#x0021;</word>
      <word xMin="220" yMin="80" xMax="260" yMax="100">&lt;tag&gt;</word>
    </line>
  </block>
</page>
</body>
</html>"#;
        let pages = parse_bbox_layout_xml(xml).expect("parse xml");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].words.len(), 3);
        assert_eq!(pages[0].words[0].text, "A&B");
        assert_eq!(pages[0].words[1].text, "한글!");
        assert_eq!(pages[0].words[2].text, "<tag>");
        let b0 = pages[0].words[0].bbox;
        assert!((b0.left - 0.1).abs() < 1e-4);
        assert!((b0.right - 0.2).abs() < 1e-4);
        assert!((b0.top - 0.1).abs() < 1e-4);
        assert!((b0.bottom - 0.125).abs() < 1e-4);
    }

    #[test]
    fn test_dedup_faux_bold_collapses_micro_shift() {
        let mk = |left: f32, top: f32| RawTextSpan {
            text: "제목".into(),
            bbox: NormBox::try_new(top, top + 0.03, left, left + 0.08).expect("box"),
            font_name: "NotoSansKR".into(),
            size_pt: 14.0,
            weight_est: 400,
            is_italic: false,
            is_mono: false,
            angle_deg: 0.0,
            tr_mode: 0,
            fill_alpha: 1.0,
            is_occluded: false,
            trust: SpanTrust::Clean,
        };
        let out = dedup_faux_bold(vec![mk(0.100, 0.100), mk(0.101, 0.1005)]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].weight_est, 700);
    }

    #[test]
    fn test_norm_box_to_pixel_rect_and_iou() {
        let a = NormBox::try_new(0.1, 0.5, 0.2, 0.6).expect("a");
        let b = NormBox::try_new(0.1, 0.5, 0.2, 0.6).expect("b");
        assert!((a.iou(&b) - 1.0).abs() < 1e-5);
        assert_eq!(a.to_pixel_rect(1000, 500), (200, 50, 400, 200));
        assert!(NormBox::try_new(0.5, 0.5, 0.1, 0.2).is_err());
        assert!(NormBox::try_new(f32::NAN, 0.5, 0.1, 0.2).is_err());
    }

    #[test]
    fn test_detect_two_up_spread_positive_and_negative() {
        // Positive: landscape spread with dark text blocks on left and right, clear gutter.
        let mut spread = RgbImage::from_pixel(600, 400, Rgb([250, 248, 242]));
        for y in 40..360 {
            if (y / 12) % 2 == 0 {
                for x in 40..240 {
                    spread.put_pixel(x, y, Rgb([30, 30, 30]));
                }
                for x in 360..560 {
                    spread.put_pixel(x, y, Rgb([30, 30, 30]));
                }
            }
        }
        let hit = detect_two_up_spread(&DynamicImage::ImageRgb8(spread)).expect("spread");
        assert!((0.43..=0.57).contains(&hit.split_x_norm));
        assert!(hit.gutter_ink_ratio < 0.01);

        // Negative: portrait page should never split.
        let portrait = RgbImage::from_pixel(400, 600, Rgb([255, 255, 255]));
        assert!(detect_two_up_spread(&DynamicImage::ImageRgb8(portrait)).is_none());

        // Negative: wide spanning chart across center gutter should not split.
        let mut wide = RgbImage::from_pixel(600, 400, Rgb([255, 255, 255]));
        for y in 80..320 {
            for x in 60..540 {
                wide.put_pixel(x, y, Rgb([40, 40, 40]));
            }
        }
        assert!(detect_two_up_spread(&DynamicImage::ImageRgb8(wide)).is_none());
    }

    #[test]
    fn test_crop_region_expands_clipped_ink_and_respects_hard_wall() {
        // 400x400 white canvas. Chart covers [100..260, 100..240]; caption wall sits at y=[268..295].
        let mut img = RgbImage::from_pixel(400, 400, Rgb([255, 255, 255]));
        for y in 100..240 {
            for x in 100..260 {
                if !(104..256).contains(&x) || !(104..236).contains(&y) || (x + y) % 19 == 0 {
                    img.put_pixel(x, y, Rgb([20, 20, 20]));
                }
            }
        }
        // Caption text bar below the chart.
        for y in 268..292 {
            for x in 90..290 {
                img.put_pixel(x, y, Rgb([10, 10, 10]));
            }
        }

        // Deliberately tight seed clipping left/right/bottom chart edges.
        let seed = NormBox::try_new(110.0 / 400.0, 225.0 / 400.0, 115.0 / 400.0, 245.0 / 400.0)
            .expect("seed");
        let caption_wall =
            NormBox::try_new(268.0 / 400.0, 295.0 / 400.0, 85.0 / 400.0, 300.0 / 400.0)
                .expect("wall");

        let res = crop_region(
            &DynamicImage::ImageRgb8(img),
            seed,
            &[caption_wall],
            RegionKind::Chart,
            PhotoCodec::Jpeg,
        )
        .expect("crop");

        assert_eq!(res.media_type, "image/png");
        assert_eq!(res.dark_mode_hint, DarkModeHint::LineArtInvert);
        assert!(res.snapped_bbox.left <= 101.0 / 400.0);
        assert!(res.snapped_bbox.right >= 259.0 / 400.0);
        assert!(res.snapped_bbox.top <= 101.0 / 400.0);
        assert!(res.snapped_bbox.bottom >= 239.0 / 400.0);
        // Must NEVER bleed into caption wall (y >= 268).
        assert!(res.snapped_bbox.bottom <= 265.0 / 400.0);
        assert_eq!(res.sha256_hex.len(), 64);
    }

    #[test]
    fn test_crop_region_detects_blank_risk() {
        let white = RgbImage::from_pixel(300, 300, Rgb([255, 255, 255]));
        let seed = NormBox::try_new(0.2, 0.5, 0.2, 0.5).expect("seed");
        let res = crop_region(
            &DynamicImage::ImageRgb8(white),
            seed,
            &[],
            RegionKind::Figure,
            PhotoCodec::Jpeg,
        )
        .expect("crop");
        assert!(res.anomalies.contains(&CropAnomaly::BlankRisk));
    }

    #[test]
    fn test_render_halo_crop_dims_outside_and_draws_border() {
        let img = RgbImage::from_pixel(200, 200, Rgb([240, 240, 240]));
        let bbox = NormBox::try_new(0.25, 0.75, 0.25, 0.75).expect("bbox");
        let png = render_halo_crop(&DynamicImage::ImageRgb8(img), bbox, 20).expect("halo");
        let decoded = image::load_from_memory(&png).expect("decode").to_rgb8();
        assert_eq!(decoded.dimensions(), (140, 140));
        // Outer halo corner should be substantially dimmed compared to 240.
        assert!(decoded.get_pixel(2, 2)[0] < 120);
        // Border pixel at (20, 20) should be high-contrast coral [255, 77, 45].
        assert_eq!(decoded.get_pixel(20, 20).0, [255, 77, 45]);
        // Interior center pixel should stay untouched [240, 240, 240].
        assert_eq!(decoded.get_pixel(70, 70).0, [240, 240, 240]);
    }

    #[test]
    fn test_inspect_pdf_roundtrip_with_real_lopdf_doc() {
        use lopdf::content::{Content, Operation};
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 14.into()]),
                Operation::new("Td", vec![72.into(), 720.into()]),
                Operation::new("Tj", vec![Object::string_literal("Hello Unspine PDF")]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id =
            doc.add_object(Stream::new(dictionary! {}, content.encode().expect("enc")));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "Lang" => Object::string_literal("en-US"),
        });
        let info_id = doc.add_object(dictionary! {
            "Title" => Object::string_literal("Unspine Smoke Test"),
            "Author" => Object::string_literal("Test Suite"),
        });
        doc.trailer.set("Root", catalog_id);
        doc.trailer.set("Info", info_id);
        doc.compress();

        let tmp = tempfile::NamedTempFile::new().expect("tmp");
        doc.save(tmp.path()).expect("save pdf");

        let (meta, pages) = inspect_pdf(tmp.path()).expect("inspect_pdf");
        assert_eq!(meta.page_count, 1);
        assert_eq!(meta.title.as_deref(), Some("Unspine Smoke Test"));
        assert_eq!(meta.language.as_deref(), Some("en-US"));
        assert_eq!(pages.len(), 1);
        assert!((pages[0].transform.width_pt - 612.0).abs() < 1.0);
        if check_poppler_available().pdftotext_available {
            assert!(pages[0].sanitized_text.contains("Hello"));
            assert!(pages[0].sanitized_text.contains("Unspine"));
        }
        if check_poppler_available().available {
            let renderer = PopplerRenderer::new();
            let img = renderer
                .render_page_image(tmp.path(), 1, RenderPurpose::Planning)
                .expect("render");
            assert_eq!(img.width() % 32, 0);
            assert_eq!(img.height() % 32, 0);
            let reg = renderer
                .render_region_image(
                    tmp.path(),
                    1,
                    NormBox::try_new(0.05, 0.25, 0.05, 0.6).expect("reg"),
                    150.0,
                )
                .expect("region");
            assert!(reg.width() > 50 && reg.height() > 50);
        }
    }

    #[test]
    fn test_crop_region_photo_codec_jpeg_and_webp() {
        let mut photo = RgbImage::new(240, 200);
        let mut seed = 0xCAFE_BABEu32;
        for (x, y, px) in photo.enumerate_pixels_mut() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let r = ((x + (seed >> 24)) % 256) as u8;
            let g = ((y + (seed >> 16)) % 256) as u8;
            let b = ((x + y + (seed >> 8)) % 256) as u8;
            *px = Rgb([r, g, b]);
        }
        let dyn_img = DynamicImage::ImageRgb8(photo);
        let seed_box = NormBox::try_new(0.1, 0.9, 0.1, 0.9).expect("seed");

        let jpg = crop_region(
            &dyn_img,
            seed_box,
            &[],
            RegionKind::Figure,
            PhotoCodec::Jpeg,
        )
        .expect("jpg crop");
        assert_eq!(jpg.media_type, "image/jpeg");
        assert_eq!(jpg.extension, "jpg");
        assert_eq!(jpg.dark_mode_hint, DarkModeHint::NaturalPhoto);

        let webp = crop_region(
            &dyn_img,
            seed_box,
            &[],
            RegionKind::Figure,
            PhotoCodec::Webp,
        )
        .expect("webp crop");
        assert_eq!(webp.media_type, "image/webp");
        assert_eq!(webp.extension, "webp");
    }

    #[test]
    fn test_inspect_pdf_detects_tr3_invisible_ocr_and_rotate90_cropbox() {
        use lopdf::content::{Content, Operation};
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tr", vec![3.into()]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![50.into(), 500.into()]),
                Operation::new("Tj", vec![Object::string_literal("Hidden OCR text")]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_id =
            doc.add_object(Stream::new(dictionary! {}, content.encode().expect("enc")));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
            "CropBox" => vec![20.into(), 40.into(), 580.into(), 760.into()],
            "Rotate" => 90,
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let tmp = tempfile::NamedTempFile::new().expect("tmp");
        doc.save(tmp.path()).expect("save");

        let (_meta, pages) = inspect_pdf(tmp.path()).expect("inspect");
        assert_eq!(pages[0].transform.rotation_deg, 90);
        // Rotated CropBox: unrotated 560x720 -> upright 720x560 landscape.
        assert!((pages[0].transform.width_pt - 720.0).abs() < 2.0);
        assert!((pages[0].transform.height_pt - 560.0).abs() < 2.0);
        assert!(pages[0].text_health.tr3_invisible_ratio > 0.9);
        if check_poppler_available().pdftotext_available {
            assert_eq!(
                pages[0].text_health.verdict,
                Some(unspine_core::CmapVerdict::InvisibleOcr)
            );
            assert!(pages[0].sanitized_text.trim().is_empty());
            // Verify pdftotext CropBox + Rotate 90 projection matches upright 720x560 CropBox:
            // unrotated (50, 500) -> pdftotext (~500, ~50) -> crop norm left ~0.639, top ~0.054.
            assert!(!pages[0].spans.is_empty());
            let b0 = pages[0].spans[0].bbox;
            assert!(
                (b0.left - 460.0 / 720.0).abs() < 0.03,
                "unexpected left={}",
                b0.left
            );
            assert!(
                (b0.top - 30.0 / 560.0).abs() < 0.03,
                "unexpected top={}",
                b0.top
            );
        }
    }
}
