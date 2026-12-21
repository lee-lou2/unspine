//! Pure-Rust EPUB 3.3 packager, single-renderer XHTML/CSS parity, and 7-layer built-in validator.

pub mod css;
pub mod pack;
pub mod render;
pub mod validate;

pub use css::{build_css_bundle, render_style_overrides};
pub use pack::{PackOptions, pack_epub_bytes};
pub use render::{
    RenderTarget, escape_xml_attr, escape_xml_text, normalize_text_for_epub,
    render_blocks_fragment, render_chapter_xhtml, sanitize_id,
};
pub use validate::{
    IssueSeverity, ValidationIssue, ValidationReport, run_epubcheck_cli, validate_epub_bytes,
};

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbImage};
    use std::collections::HashMap;
    use std::io::Cursor;
    use unspine_core::{
        AssetEntry, Block, BookIr, BookMetadata, CalloutKind, Chapter, DarkModeHint,
        FigurePlacement, Inline, LangTag, NoteKind, OriginTier, ReaderProfile, RubySegment,
        TableCell, TableRenderMode, TableRow, WritingDirection,
    };

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_pixel(w, h, image::Rgb([40, 90, 160]));
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    fn make_webp(w: u32, h: u32) -> Vec<u8> {
        let img = RgbImage::from_pixel(w, h, image::Rgb([180, 120, 60]));
        let mut buf = Cursor::new(Vec::new());
        img.write_to(&mut buf, ImageFormat::WebP).unwrap();
        buf.into_inner()
    }

    fn make_asset(
        id: &str,
        filename: &str,
        media_type: &str,
        w: u32,
        h: u32,
        hint: DarkModeHint,
    ) -> AssetEntry {
        AssetEntry {
            id: id.into(),
            filename: filename.into(),
            media_type: media_type.into(),
            width_px: w,
            height_px: h,
            sha256: "0".repeat(64),
            dark_mode_hint: hint,
            source_page: 1,
            original_bbox: None,
            storage_path: String::new(),
        }
    }

    fn rich_book_ir(lang: LangTag, dir: WritingDirection, cover_id: Option<&str>) -> BookIr {
        BookIr {
            schema_version: 1,
            metadata: BookMetadata {
                identifier: "urn:uuid:12345678-1234-1234-1234-1234567890ab".into(),
                title: "다국어 테스트 도서 & Guide".into(),
                subtitle: Some("EPUB 3.3 Edition".into()),
                authors: vec!["홍길동".into()],
                language: lang,
                writing_direction: dir,
                cover_asset_id: cover_id.map(str::to_string),
                source_filename: "sample.pdf".into(),
                source_pages: 3,
                modified_utc: "2026-12-19T09:00:00Z".into(),
            },
            chapters: vec![
                Chapter {
                    id: "ch-1".into(),
                    title: "제1장 시작".into(),
                    language: None,
                    writing_direction: None,
                    start_page: 1,
                    end_page: 2,
                    blocks: vec![
                        Block::Heading {
                            id: "h1".into(),
                            level: 1,
                            content: vec![Inline::Text {
                                text: "제1장 시작".into(),
                            }],
                            source_page: 1,
                            origin: OriginTier::NativeFast,
                        },
                        Block::Paragraph {
                            id: "p1".into(),
                            content: vec![
                                Inline::Text {
                                    text: "한국어 어절 단위 줄바꿈 테스트 ".into(),
                                },
                                Inline::Strong {
                                    children: vec![Inline::Text {
                                        text: "핵심".into(),
                                    }],
                                },
                                Inline::NoteRef {
                                    note_id: "fn1".into(),
                                    label: "1".into(),
                                    target_href: None,
                                },
                                Inline::PageBreak {
                                    id: "pb-1".into(),
                                    original_page: 2,
                                    label: "p. 2".into(),
                                },
                                Inline::Text {
                                    text: " 그리고 다음 쪽으로 이어지는 문장입니다.".into(),
                                },
                            ],
                            source_page: 1,
                            origin: OriginTier::NativeFast,
                            human_locked: false,
                        },
                        Block::Figure {
                            id: "fig1".into(),
                            slot_id: "fig_1".into(),
                            asset_id: "a-fig".into(),
                            alt: "아키텍처 도식".into(),
                            caption: Some(vec![Inline::Text {
                                text: "그림 1. 처리 흐름".into(),
                            }]),
                            placement: FigurePlacement::Block,
                            original_bbox: None,
                            source_page: 1,
                        },
                        Block::Table {
                            id: "tbl1".into(),
                            caption: Some(vec![Inline::Text {
                                text: "표 1. 비교".into(),
                            }]),
                            headers: vec![TableRow {
                                cells: vec![
                                    TableCell {
                                        content: vec![Inline::Text {
                                            text: "항목".into(),
                                        }],
                                        colspan: 1,
                                        rowspan: 1,
                                        is_header: true,
                                    },
                                    TableCell {
                                        content: vec![Inline::Text { text: "값".into() }],
                                        colspan: 1,
                                        rowspan: 1,
                                        is_header: true,
                                    },
                                ],
                            }],
                            rows: vec![TableRow {
                                cells: vec![
                                    TableCell {
                                        content: vec![Inline::Text {
                                            text: "정확도".into(),
                                        }],
                                        colspan: 1,
                                        rowspan: 1,
                                        is_header: false,
                                    },
                                    TableCell {
                                        content: vec![Inline::Text {
                                            text: "99.1%".into(),
                                        }],
                                        colspan: 1,
                                        rowspan: 1,
                                        is_header: false,
                                    },
                                ],
                            }],
                            render_mode: TableRenderMode::NativeHtml,
                            fallback_asset_id: None,
                            original_bbox: None,
                            source_page: 2,
                        },
                        Block::Callout {
                            id: "cal1".into(),
                            callout_kind: CalloutKind::Tip,
                            title: Some("참고".into()),
                            blocks: vec![Block::Paragraph {
                                id: "p-cal".into(),
                                content: vec![Inline::Text {
                                    text: "팁 본문".into(),
                                }],
                                source_page: 2,
                                origin: OriginTier::NativeFast,
                                human_locked: false,
                            }],
                            source_page: 2,
                        },
                        Block::CodeBlock {
                            id: "code1".into(),
                            language: Some("rust".into()),
                            code: "fn main() {\n    println!(\"a < b && c > d\");\n}".into(),
                            source_page: 2,
                        },
                    ],
                    footnotes: vec![Block::FootnoteDef {
                        id: "fd-1".into(),
                        note_id: "fn1".into(),
                        label: "1".into(),
                        note_kind: NoteKind::Footnote,
                        content: vec![Inline::Text {
                            text: "각주 내용입니다.".into(),
                        }],
                        source_page: 1,
                    }],
                    is_titlepage: false,
                },
                Chapter {
                    id: "ch-2".into(),
                    title: "第二章 縦書き".into(),
                    language: Some("ja".into()),
                    writing_direction: Some(WritingDirection::VerticalRl),
                    start_page: 3,
                    end_page: 3,
                    blocks: vec![
                        Block::Heading {
                            id: "h2".into(),
                            level: 1,
                            content: vec![Inline::Text {
                                text: "第二章".into(),
                            }],
                            source_page: 3,
                            origin: OriginTier::VlmPrimary,
                        },
                        Block::Paragraph {
                            id: "p2".into(),
                            content: vec![
                                Inline::Ruby {
                                    segments: vec![
                                        RubySegment {
                                            base: "漢".into(),
                                            rt: "かん".into(),
                                        },
                                        RubySegment {
                                            base: "字".into(),
                                            rt: "じ".into(),
                                        },
                                    ],
                                    emit_rp: true,
                                },
                                Inline::Text { text: "の".into() },
                                Inline::Tcy { text: "24".into() },
                                Inline::EmDot {
                                    text: "重要".into(),
                                },
                                Inline::Text {
                                    text: "、葛\u{E0101}、".into(),
                                },
                                Inline::Bidi {
                                    rtl: true,
                                    children: vec![Inline::Text {
                                        text: "سلام".into()
                                    }],
                                },
                            ],
                            source_page: 3,
                            origin: OriginTier::VlmPrimary,
                            human_locked: false,
                        },
                    ],
                    footnotes: vec![],
                    is_titlepage: false,
                },
            ],
            assets: vec![
                make_asset(
                    "a-cover",
                    "cover.png",
                    "image/png",
                    60,
                    90,
                    DarkModeHint::NaturalPhoto,
                ),
                make_asset(
                    "a-fig",
                    "fig1.png",
                    "image/png",
                    80,
                    50,
                    DarkModeHint::AddLightPlate,
                ),
            ],
            style_overrides: None,
        }
    }

    #[test]
    fn roundtrip_ko_ja_vertical_ruby_footnotes_tables_figures_valid() {
        let ir = rich_book_ir(
            LangTag::Ko,
            WritingDirection::LtrHorizontal,
            Some("a-cover"),
        );
        let mut assets = HashMap::new();
        assets.insert("a-cover".to_string(), make_png(60, 90));
        assets.insert("a-fig".to_string(), make_png(80, 50));

        let opts = PackOptions {
            profile: ReaderProfile::Universal,
            emit_page_list: true,
            emit_ncx: true,
            reproducible: true,
        };
        let epub = pack_epub_bytes(&ir, &assets, &opts).expect("pack succeeds");
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(
            report.valid,
            "expected valid EPUB, got issues: {:#?}",
            report.issues
        );
        assert_eq!(report.chapter_count, 2);
        assert_eq!(report.asset_count, 2);

        // Reproducible build emits identical bytes.
        let epub2 = pack_epub_bytes(&ir, &assets, &opts).expect("second pack succeeds");
        assert_eq!(
            epub, epub2,
            "reproducible EPUB bytes must match identically"
        );
    }

    #[test]
    fn zh_and_en_and_kindle_profile_transcodes_webp_to_png() {
        let mut ir = rich_book_ir(LangTag::ZhHant, WritingDirection::LtrHorizontal, None);
        ir.assets = vec![make_asset(
            "a-fig",
            "fig1.webp",
            "image/webp",
            64,
            48,
            DarkModeHint::NaturalPhoto,
        )];
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_webp(64, 48));

        let epub = pack_epub_bytes(
            &ir,
            &assets,
            &PackOptions {
                profile: ReaderProfile::KindleFriendly,
                ..Default::default()
            },
        )
        .expect("pack transcodes webp");
        let report = validate_epub_bytes(&epub, ReaderProfile::KindleFriendly);
        assert!(report.valid, "issues: {:#?}", report.issues);
    }

    #[test]
    fn ja_global_vertical_rl_sets_rtl_spine_and_passes_validator() {
        let ir = rich_book_ir(LangTag::Ja, WritingDirection::VerticalRl, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(80, 50));

        let epub = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();
        let report = validate_epub_bytes(&epub, ReaderProfile::StrictEpub3);
        assert!(report.valid, "issues: {:#?}", report.issues);

        let mut archive = zip::ZipArchive::new(Cursor::new(&epub)).unwrap();
        let mut opf = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("OEBPS/content.opf").unwrap(), &mut opf)
            .unwrap();
        assert!(opf.contains("page-progression-direction=\"rtl\""));
        assert!(opf.contains("primary-writing-mode"));
    }

    #[test]
    fn single_renderer_preview_vs_epub_hooks() {
        let ir = rich_book_ir(LangTag::Ko, WritingDirection::LtrHorizontal, None);
        let preview = render_chapter_xhtml(
            &ir,
            &ir.chapters[0],
            RenderTarget::Preview,
            ReaderProfile::Universal,
            "/api/jobs/j1/assets",
        );
        let epub_html = render_chapter_xhtml(
            &ir,
            &ir.chapters[0],
            RenderTarget::Epub,
            ReaderProfile::Universal,
            "../images",
        );
        assert!(preview.contains("data-page=\"1\""));
        assert!(preview.contains("data-block-id=\"p1\""));
        assert!(!epub_html.contains("data-page="));
        assert!(!epub_html.contains("data-block-id="));
        assert!(epub_html.contains("role=\"doc-pagebreak\" aria-label=\"2\""));
        assert!(epub_html.contains("role=\"doc-noteref\""));
        assert!(epub_html.contains("role=\"doc-footnote\""));
        assert!(!epub_html.contains("role=\"doc-endnote\""));
        assert!(epub_html.contains("a &lt; b &amp;&amp; c &gt; d"));

        let frag = render_blocks_fragment(
            &ir.chapters[1].blocks,
            &ir,
            RenderTarget::Preview,
            ReaderProfile::Universal,
            "/api/assets",
        );
        assert!(frag.contains("<ruby><rb>漢</rb><rp>(</rp><rt>かん</rt><rp>)</rp>"));
        assert!(frag.contains("<span class=\"tcy\">24</span>"));
        assert!(frag.contains("<span class=\"em-dot\">重要</span>"));
        assert!(frag.contains("<bdi dir=\"rtl\">سلام</bdi>"));
        // IVS sequence preserved after 葛!
        assert!(frag.contains("葛\u{E0101}"));
    }

    #[test]
    fn validator_catches_corrupted_mimetype_extra_field() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let mut epub = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        // Corrupt local file header extra_field_len at bytes 28..30.
        epub[28] = 4;
        epub[29] = 0;
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(!report.valid);
        assert!(report.issues.iter().any(|i| i.code == "OCF-004"));
    }

    #[test]
    fn validator_catches_broken_link_and_dangling_figure_placeholder() {
        let mut ir = rich_book_ir(LangTag::Ko, WritingDirection::LtrHorizontal, None);
        ir.chapters[0].blocks.push(Block::Paragraph {
            id: "p-bad".into(),
            content: vec![
                Inline::Text {
                    text: "Oops {{FIGURE:fig_99}} and ".into(),
                },
                Inline::Link {
                    text: "broken".into(),
                    href: "missing.xhtml#nope".into(),
                },
            ],
            source_page: 2,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        });
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));

        let epub = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(!report.valid);
        assert!(report.issues.iter().any(|i| i.code == "LINK-002"));
        assert!(
            report
                .issues
                .iter()
                .any(|i| i.code == "CJK-004" && i.message.contains("{{FIGURE:"))
        );
    }

    fn rewrite_zip_entry(
        epub: &[u8],
        target: &str,
        replace_fn: impl Fn(String) -> String,
    ) -> Vec<u8> {
        let mut src = zip::ZipArchive::new(Cursor::new(epub)).unwrap();
        let mut buf = Cursor::new(Vec::new());
        {
            let mut dst = zip::ZipWriter::new(&mut buf);
            for i in 0..src.len() {
                let mut f = src.by_index(i).unwrap();
                let name = f.name().unwrap().into_owned();
                let mut data = Vec::new();
                std::io::Read::read_to_end(&mut f, &mut data).unwrap();
                if name == target {
                    let s = String::from_utf8(data).unwrap();
                    data = replace_fn(s).into_bytes();
                }
                let opts = zip::write::SimpleFileOptions::default().compression_method(
                    if name == "mimetype" {
                        zip::CompressionMethod::Stored
                    } else {
                        zip::CompressionMethod::Deflated
                    },
                );
                dst.start_file(&name, opts).unwrap();
                std::io::Write::write_all(&mut dst, &data).unwrap();
            }
            dst.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn validator_catches_nfd_hangul_and_kangxi_in_raw_epub() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let clean = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        let bad_cjk = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace(
                "</body>",
                "<p>\u{1112}\u{1161}\u{11AB} \u{2F00} \u{FFFD}</p></body>",
            )
        });
        let report = validate_epub_bytes(&bad_cjk, ReaderProfile::Universal);
        assert!(!report.valid);
        assert!(report.issues.iter().any(|i| i.code == "CJK-001"));
        assert!(report.issues.iter().any(|i| i.code == "CJK-003"));

        let bad_entity = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace("</body>", "<p>hello&nbsp;world</p></body>")
        });
        let report2 = validate_epub_bytes(&bad_entity, ReaderProfile::Universal);
        assert!(!report2.valid);
        assert!(report2.issues.iter().any(|i| i.code == "XML-003"));
    }

    #[test]
    fn validator_catches_theme_violation_nested_aside_and_kindle_menclose() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let clean = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        let bad_css = rewrite_zip_entry(&clean, "OEBPS/styles/unspine.css", |s| {
            format!("{s}\nbody {{ background-color: #ffffff; color: #000000; }}\n")
        });
        let r_css = validate_epub_bytes(&bad_css, ReaderProfile::Universal);
        assert!(!r_css.valid);
        assert!(r_css.issues.iter().any(|i| i.code == "THEME-001"));

        let bad_aside = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace(
                "</body>",
                "<p>bad<aside epub:type=\"footnote\">x</aside></p></body>",
            )
        });
        let r_aside = validate_epub_bytes(&bad_aside, ReaderProfile::Universal);
        assert!(!r_aside.valid);
        assert!(r_aside.issues.iter().any(|i| i.code == "LINK-005"));

        let bad_math = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace(
                "</body>",
                "<math xmlns=\"http://www.w3.org/1998/Math/MathML\"><menclose notation=\"box\"><mi>x</mi></menclose></math></body>",
            )
        });
        let r_math = validate_epub_bytes(&bad_math, ReaderProfile::KindleFriendly);
        assert!(!r_math.valid);
        assert!(r_math.issues.iter().any(|i| i.code == "KINDLE-001"));
    }

    #[test]
    fn validator_catches_broken_ncx_uid_and_webp_manifest() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let clean = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        let bad_ncx = rewrite_zip_entry(&clean, "OEBPS/toc.ncx", |s| {
            s.replace("12345678-1234-1234-1234-1234567890ab", "wrong-uid")
        });
        let r_ncx = validate_epub_bytes(&bad_ncx, ReaderProfile::Universal);
        assert!(!r_ncx.valid);
        assert!(r_ncx.issues.iter().any(|i| i.code == "NAV-006"));
    }

    #[test]
    fn validator_catches_empty_and_whitespace_titles() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let clean = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        let empty_ch_title = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace("<title>제1장 시작</title>", "<title>   </title>")
        });
        let r_ch = validate_epub_bytes(&empty_ch_title, ReaderProfile::Universal);
        assert!(!r_ch.valid);
        assert!(
            r_ch.issues
                .iter()
                .any(|i| i.code == "RSC-005" && i.location == "OEBPS/text/ch-001.xhtml"),
            "expected RSC-005 on ch-001.xhtml, got: {:#?}",
            r_ch.issues
        );

        let empty_nav_title = rewrite_zip_entry(&clean, "OEBPS/nav.xhtml", |s| {
            s.replace("<title>Table of Contents</title>", "<title></title>")
                .replace("<title>목차</title>", "<title></title>")
                .replace(
                    "<title>다국어 테스트 도서 &amp; Guide</title>",
                    "<title></title>",
                )
        });
        let r_nav = validate_epub_bytes(&empty_nav_title, ReaderProfile::Universal);
        assert!(!r_nav.valid);
        assert!(
            r_nav
                .issues
                .iter()
                .any(|i| i.code == "RSC-005" && i.location == "OEBPS/nav.xhtml"),
            "expected RSC-005 on nav.xhtml, got: {:#?}",
            r_nav.issues
        );

        let empty_opf_title = rewrite_zip_entry(&clean, "OEBPS/content.opf", |s| {
            s.replace(
                "<dc:title id=\"title-main\">다국어 테스트 도서 &amp; Guide</dc:title>",
                "<dc:title id=\"title-main\">  </dc:title>",
            )
            .replace(
                "<dc:title id=\"title-sub\">EPUB 3.3 Edition</dc:title>",
                "<dc:title id=\"title-sub\"></dc:title>",
            )
        });
        let r_opf = validate_epub_bytes(&empty_opf_title, ReaderProfile::Universal);
        assert!(!r_opf.valid);
        assert!(
            r_opf
                .issues
                .iter()
                .any(|i| i.code == "OPF-003" && i.location == "OEBPS/content.opf"),
            "expected OPF-003 on content.opf, got: {:#?}",
            r_opf.issues
        );

        let dup_empty_opf_title = rewrite_zip_entry(&clean, "OEBPS/content.opf", |s| {
            s.replace(
                "<dc:title id=\"title-sub\">EPUB 3.3 Edition</dc:title>",
                "<dc:title id=\"title-sub\">\t </dc:title>",
            )
        });
        let r_dup = validate_epub_bytes(&dup_empty_opf_title, ReaderProfile::Universal);
        assert!(!r_dup.valid);
        assert!(
            r_dup
                .issues
                .iter()
                .any(|i| i.code == "OPF-003" && i.message.contains("empty")),
            "expected OPF-003 for duplicate empty dc:title, got: {:#?}",
            r_dup.issues
        );
    }

    #[test]
    fn validator_catches_webp_manifest_under_universal() {
        // Inject raw WebP asset under StrictEpub3 (allowed), then validate under Universal (forbidden).
        let mut ir_w = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        ir_w.assets = vec![make_asset(
            "a-fig",
            "fig1.webp",
            "image/webp",
            32,
            32,
            DarkModeHint::NaturalPhoto,
        )];
        let mut w_assets = HashMap::new();
        w_assets.insert("a-fig".to_string(), make_webp(32, 32));
        let epub_webp = pack_epub_bytes(
            &ir_w,
            &w_assets,
            &PackOptions {
                profile: ReaderProfile::StrictEpub3,
                ..Default::default()
            },
        )
        .unwrap();
        let r_webp_strict = validate_epub_bytes(&epub_webp, ReaderProfile::StrictEpub3);
        assert!(r_webp_strict.valid, "issues: {:#?}", r_webp_strict.issues);
        let r_webp_univ = validate_epub_bytes(&epub_webp, ReaderProfile::Universal);
        assert!(!r_webp_univ.valid);
        assert!(r_webp_univ.issues.iter().any(|i| i.code == "MEDIA-004"));
    }

    fn read_zip_entry_str(epub: &[u8], name: &str) -> String {
        use std::io::Read;
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(epub)).unwrap();
        let mut f = archive.by_name(name).unwrap();
        let mut s = String::new();
        f.read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn normalizer_fixes_nfd_hangul_while_preserving_ivs() {
        let raw = "\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF} 葛\u{E0101}\u{0007}";
        let out = normalize_text_for_epub(raw);
        assert_eq!(out, "한글 葛\u{E0101}");
    }

    #[test]
    fn normalizer_preserves_jis_compat_old_hangul_and_vs() {
        // JIS-protected compatibility ideographs MUST survive untouched (never folded by NFC).
        let raw = "\u{FA2D}\u{FA20}\u{FA0E}\u{FA6B}\u{FA6D} \u{1112}\u{1161}\u{11F0} \u{110B}\u{119E}\u{11AB} \u{FA20}\u{FE00} 葛\u{E0101} \u{1112}\u{1161}\u{11AB}";
        let out = normalize_text_for_epub(raw);
        assert_eq!(
            out,
            "\u{FA2D}\u{FA20}\u{FA0E}\u{FA6B}\u{FA6D} \u{1112}\u{1161}\u{11F0} \u{110B}\u{119E}\u{11AB} \u{FA20}\u{FE00} 葛\u{E0101} 한"
        );

        let mut ir = rich_book_ir(LangTag::Ja, WritingDirection::LtrHorizontal, None);
        ir.chapters[0].blocks = vec![Block::Paragraph {
            id: "p-jis".into(),
            content: vec![Inline::Text {
                text: "鶴:\u{FA2D} 蘒:\u{FA20}".into(),
            }],
            source_page: 1,
            origin: OriginTier::VlmPrimary,
            human_locked: false,
        }];
        let xhtml = render_chapter_xhtml(
            &ir,
            &ir.chapters[0],
            RenderTarget::Epub,
            ReaderProfile::Universal,
            "../images",
        );
        assert!(xhtml.contains('\u{FA2D}'), "U+FA2D was corrupted: {xhtml}");
        assert!(xhtml.contains('\u{FA20}'), "U+FA20 was corrupted: {xhtml}");
    }

    #[test]
    fn cross_chapter_endnote_dangling_ref_xss_and_sup_dedup() {
        let mut ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        ir.assets.clear();
        ir.chapters = vec![
            Chapter {
                id: "ch-001".into(),
                title: "Main".into(),
                language: Some("en".into()),
                writing_direction: Some(WritingDirection::LtrHorizontal),
                start_page: 1,
                end_page: 1,
                blocks: vec![
                    Block::Heading {
                        id: "h1".into(),
                        level: 1,
                        content: vec![Inline::Text {
                            text: "Main Chapter".into(),
                        }],
                        source_page: 1,
                        origin: OriginTier::VlmPrimary,
                    },
                    Block::Paragraph {
                        id: "p1".into(),
                        content: vec![
                            Inline::Text {
                                text: "Claim".into(),
                            },
                            // Duplicate adjacent <sup>1</sup> before NoteRef "1)" must deduplicate.
                            Inline::Sup {
                                children: vec![Inline::Text { text: "1".into() }],
                            },
                            Inline::NoteRef {
                                note_id: "p0001_fn_1".into(),
                                label: "1)".into(),
                                target_href: None,
                            },
                            Inline::Text {
                                text: " Missing".into(),
                            },
                            Inline::NoteRef {
                                note_id: "p0001_fn_missing".into(),
                                label: "2".into(),
                                target_href: None,
                            },
                            Inline::Text {
                                text: " Bad".into(),
                            },
                            Inline::NoteRef {
                                note_id: "p0001_fn_xss".into(),
                                label: "3".into(),
                                target_href: Some("javascript:alert(1)".into()),
                            },
                        ],
                        source_page: 1,
                        origin: OriginTier::VlmPrimary,
                        human_locked: false,
                    },
                ],
                footnotes: Vec::new(),
                is_titlepage: false,
            },
            Chapter {
                id: "ch-002".into(),
                title: "Endnotes".into(),
                language: Some("en".into()),
                writing_direction: Some(WritingDirection::LtrHorizontal),
                start_page: 2,
                end_page: 2,
                blocks: vec![Block::Heading {
                    id: "h2".into(),
                    level: 1,
                    content: vec![Inline::Text {
                        text: "Endnotes".into(),
                    }],
                    source_page: 2,
                    origin: OriginTier::VlmPrimary,
                }],
                footnotes: vec![Block::FootnoteDef {
                    id: "fd-1".into(),
                    note_id: "p0001_fn_1".into(),
                    label: "1)".into(),
                    note_kind: NoteKind::Endnote,
                    content: vec![Inline::Text {
                        text: "Cross-chapter endnote body.".into(),
                    }],
                    source_page: 2,
                }],
                is_titlepage: false,
            },
        ];

        let epub = pack_epub_bytes(
            &ir,
            &HashMap::new(),
            &PackOptions {
                profile: ReaderProfile::Universal,
                emit_page_list: true,
                emit_ncx: true,
                reproducible: true,
            },
        )
        .unwrap();

        let ch1 = read_zip_entry_str(&epub, "OEBPS/text/ch-001.xhtml");
        let ch2 = read_zip_entry_str(&epub, "OEBPS/text/ch-002.xhtml");
        assert!(
            ch1.contains("href=\"ch-002.xhtml#fn-p0001_fn_1\""),
            "ch1 missing cross-chapter href:\n{ch1}"
        );
        assert!(
            !ch1.contains("<sup>1</sup><a"),
            "duplicate <sup>1</sup> was not deduplicated:\n{ch1}"
        );
        assert!(
            ch1.contains("<sup class=\"noteref-unresolved\">2</sup>"),
            "dangling NoteRef was not downgraded:\n{ch1}"
        );
        assert!(
            !ch1.contains("javascript:")
                && ch1.contains("<sup class=\"noteref-unresolved\">3</sup>"),
            "unsafe NoteRef href was not blocked:\n{ch1}"
        );
        assert!(
            ch2.contains("href=\"ch-001.xhtml#ref-fn-p0001_fn_1\""),
            "ch2 missing cross-chapter backlink:\n{ch2}"
        );

        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "validator issues: {:#?}", report.issues);

        let tmp =
            std::env::temp_dir().join(format!("unspine-cross-fn-{}.epub", std::process::id()));
        std::fs::write(&tmp, &epub).unwrap();
        let status = run_epubcheck_cli(&tmp);
        let _ = std::fs::remove_file(&tmp);
        assert!(
            matches!(
                status,
                unspine_core::EpubCheckStatus::Passed
                    | unspine_core::EpubCheckStatus::SkippedNotInstalled
            ),
            "epubcheck failed on cross-chapter endnote: {status:?}"
        );
    }

    #[test]
    fn strip_page_prefix_removes_prefixes_and_total_suffix() {
        assert_eq!(render::strip_page_prefix("3 / 3", 3), "3");
        assert_eq!(render::strip_page_prefix("page 3 / 12", 3), "3");
        assert_eq!(render::strip_page_prefix("p. 2/5", 2), "2");
        assert_eq!(render::strip_page_prefix("page iv", 4), "iv");
        assert_eq!(render::strip_page_prefix("12", 12), "12");
    }

    #[test]
    fn equation_label_renders_and_passes_epubcheck() {
        let mut ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-eq".to_string(), make_png(60, 24));
        ir.assets = vec![make_asset(
            "a-eq",
            "eq1.png",
            "image/png",
            60,
            24,
            DarkModeHint::LineArtInvert,
        )];
        ir.chapters[0].blocks = vec![
            Block::Heading {
                id: "h1".into(),
                level: 1,
                content: vec![Inline::Text {
                    text: "Equations".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Equation {
                id: "eq-1".into(),
                latex: r"\frac{1}{N}\sum_{i=1}^{N} x_i".into(),
                label: Some("(1)".into()),
                fallback_asset_id: None,
                original_bbox: None,
                source_page: 1,
            },
            Block::Equation {
                id: "eq-2".into(),
                latex: r"E = mc^2".into(),
                label: Some("(2)".into()),
                fallback_asset_id: Some("a-eq".into()),
                original_bbox: None,
                source_page: 1,
            },
        ];

        let epub = pack_epub_bytes(
            &ir,
            &assets,
            &PackOptions {
                profile: ReaderProfile::Universal,
                emit_page_list: true,
                emit_ncx: true,
                reproducible: true,
            },
        )
        .unwrap();
        let ch1 = read_zip_entry_str(&epub, "OEBPS/text/ch-001.xhtml");
        let css = read_zip_entry_str(&epub, "OEBPS/styles/unspine.css");
        assert!(
            ch1.contains("<span class=\"eq-label\">(1)</span>"),
            "fallback eq missing label:\n{ch1}"
        );
        assert!(
            ch1.contains("<span class=\"eq-label\">(2)</span>"),
            "image eq missing label:\n{ch1}"
        );
        assert!(css.contains(".eq-label"), "CSS missing .eq-label rule");

        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "validator issues: {:#?}", report.issues);

        let tmp =
            std::env::temp_dir().join(format!("unspine-eq-label-{}.epub", std::process::id()));
        std::fs::write(&tmp, &epub).unwrap();
        let status = run_epubcheck_cli(&tmp);
        let _ = std::fs::remove_file(&tmp);
        assert!(
            matches!(
                status,
                unspine_core::EpubCheckStatus::Passed
                    | unspine_core::EpubCheckStatus::SkippedNotInstalled
            ),
            "epubcheck failed on equation label EPUB: {status:?}"
        );
    }

    #[test]
    fn arabic_language_emits_rtl_without_vertical_rl() {
        let mut ir = rich_book_ir(LangTag::Ar, WritingDirection::LtrHorizontal, None);
        ir.assets.clear();
        ir.chapters[0].language = None;
        ir.chapters[0].writing_direction = None;
        ir.chapters[0].blocks = vec![Block::Heading {
            id: "h1".into(),
            level: 1,
            content: vec![Inline::Text {
                text: "الفصل الأول".into(),
            }],
            source_page: 1,
            origin: OriginTier::VlmPrimary,
        }];
        let epub = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let opf = read_zip_entry_str(&epub, "OEBPS/content.opf");
        let ch1 = read_zip_entry_str(&epub, "OEBPS/text/ch-001.xhtml");
        assert!(
            opf.contains("page-progression-direction=\"rtl\""),
            "OPF missing rtl ppd:\n{opf}"
        );
        assert!(
            !opf.contains("vertical-rl"),
            "Arabic OPF must not emit vertical-rl:\n{opf}"
        );
        assert!(
            ch1.contains("dir=\"rtl\""),
            "Arabic chapter missing dir=rtl:\n{ch1}"
        );
        assert!(
            !ch1.contains("vertical-rl"),
            "Arabic chapter must not emit vertical-rl:\n{ch1}"
        );
    }

    #[test]
    fn toc_deduplicates_and_filters_junk_subheadings() {
        let mut ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        ir.assets.clear();
        let long_title = "A".repeat(125);
        ir.chapters[0].title = "Introduction".into();
        ir.chapters[0].blocks = vec![
            Block::Heading {
                id: "h1".into(),
                level: 1,
                content: vec![Inline::Text {
                    text: "Introduction".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-a".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "Related Work".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-b".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "2 Related Work".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-c".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "機器人上街之後".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-d".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "機器人上街之後".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-num".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "2026".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-sent".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "This is a complete sentence.".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-pipe".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "Metric | Value".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-short".into(),
                level: 2,
                content: vec![Inline::Text { text: "ID".into() }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-long".into(),
                level: 2,
                content: vec![Inline::Text { text: long_title }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
            Block::Heading {
                id: "h2-ok".into(),
                level: 2,
                content: vec![Inline::Text {
                    text: "2.1 배경 및 연구 목적".into(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
            },
        ];
        let epub = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let nav = read_zip_entry_str(&epub, "OEBPS/nav.xhtml");
        assert_eq!(nav.matches("Related Work").count(), 1, "nav:\n{nav}");
        assert_eq!(nav.matches("機器人上街之後").count(), 1, "nav:\n{nav}");
        assert!(nav.contains("2.1 배경 및 연구 목적"), "nav:\n{nav}");
        for junk in [
            ">2026<",
            "This is a complete sentence.",
            "Metric | Value",
            ">ID<",
            "AAAAAAAAAAAA",
        ] {
            assert!(!nav.contains(junk), "junk `{junk}` leaked into nav:\n{nav}");
        }
    }

    #[test]
    fn nav_emits_3_level_nested_ol_and_preserves_short_cjk_korean_section_headings() {
        let mut ir = rich_book_ir(LangTag::Ko, WritingDirection::LtrHorizontal, None);
        ir.assets.clear();
        ir.chapters = vec![Chapter {
            id: "ch-001".into(),
            title: "1. 연구 개요".into(),
            language: Some("ko".into()),
            writing_direction: Some(WritingDirection::LtrHorizontal),
            start_page: 1,
            end_page: 2,
            blocks: vec![
                Block::Heading {
                    id: "h1".into(),
                    level: 1,
                    content: vec![Inline::Text {
                        text: "1. 연구 개요".into(),
                    }],
                    source_page: 1,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h2-abs".into(),
                    level: 2,
                    content: vec![Inline::Text {
                        text: "초 록".into(),
                    }],
                    source_page: 1,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h2-intro".into(),
                    level: 2,
                    content: vec![Inline::Text {
                        text: "서 론".into(),
                    }],
                    source_page: 1,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h2-zh".into(),
                    level: 2,
                    content: vec![Inline::Text {
                        text: "引言".into(),
                    }],
                    source_page: 1,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h3-sub1".into(),
                    level: 3,
                    content: vec![Inline::Text {
                        text: "가. 민·관공동위원회 개요".into(),
                    }],
                    source_page: 1,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h3-sub2".into(),
                    level: 3,
                    content: vec![Inline::Text {
                        text: "나. 추진 경과".into(),
                    }],
                    source_page: 2,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h3-label".into(),
                    level: 3,
                    content: vec![Inline::Text {
                        text: "Note:".into(),
                    }],
                    source_page: 2,
                    origin: OriginTier::VlmPrimary,
                },
                Block::Heading {
                    id: "h2-end".into(),
                    level: 2,
                    content: vec![Inline::Text {
                        text: "결 론".into(),
                    }],
                    source_page: 2,
                    origin: OriginTier::VlmPrimary,
                },
            ],
            footnotes: Vec::new(),
            is_titlepage: false,
        }];

        let epub = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "Tier-A errors: {:?}", report.issues);

        let nav = read_zip_entry_str(&epub, "OEBPS/nav.xhtml");
        assert!(
            nav.contains(">초 록<"),
            "2-char spaced KO heading dropped:\n{nav}"
        );
        assert!(
            nav.contains(">서 론<"),
            "2-char spaced KO heading dropped:\n{nav}"
        );
        assert!(nav.contains(">引言<"), "2-char CJK heading dropped:\n{nav}");
        assert!(
            nav.contains(">결 론<"),
            "2-char spaced KO heading dropped:\n{nav}"
        );
        assert!(!nav.contains(">Note:<"), "colon H3 run-in leaked:\n{nav}");

        // Verify true 3-level nested <ol>: H1 -> ol -> H2 (引言) -> ol -> H3 (가./나.).
        let doc = roxmltree::Document::parse_with_options(
            &nav,
            roxmltree::ParsingOptions {
                allow_dtd: true,
                ..Default::default()
            },
        )
        .expect("parse nav.xhtml");
        let toc_nav = doc
            .descendants()
            .find(|n| n.has_tag_name("nav") && n.attribute("id") == Some("toc"))
            .expect("toc nav");
        let top_ol = toc_nav
            .children()
            .find(|n| n.has_tag_name("ol"))
            .expect("top ol");
        let ch_li = top_ol
            .children()
            .find(|n| n.has_tag_name("li"))
            .expect("chapter li");
        let l2_ol = ch_li
            .children()
            .find(|n| n.has_tag_name("ol"))
            .expect("L2 ol");
        let zh_li = l2_ol
            .children()
            .filter(|n| n.has_tag_name("li"))
            .find(|li| li.descendants().any(|d| d.text() == Some("引言")))
            .expect("引言 L2 li");
        let l3_ol = zh_li
            .children()
            .find(|n| n.has_tag_name("ol"))
            .expect("L3 nested ol under L2");
        let l3_titles: Vec<&str> = l3_ol
            .children()
            .filter(|n| n.has_tag_name("li"))
            .filter_map(|li| li.descendants().find(|d| d.has_tag_name("a"))?.text())
            .collect();
        assert_eq!(l3_titles, vec!["가. 민·관공동위원회 개요", "나. 추진 경과"]);
    }

    #[test]
    fn titlepage_landmark_separates_frontmatter_from_toc_valid_epub3() {
        let mut ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        ir.assets.clear();
        ir.chapters = vec![
            Chapter {
                id: "ch-001".into(),
                title: "My Book Title".into(),
                language: Some("en".into()),
                writing_direction: Some(WritingDirection::LtrHorizontal),
                start_page: 1,
                end_page: 1,
                blocks: vec![
                    Block::Heading {
                        id: "h-tp".into(),
                        level: 1,
                        content: vec![Inline::Text {
                            text: "My Book Title".into(),
                        }],
                        source_page: 1,
                        origin: OriginTier::VlmPrimary,
                    },
                    Block::Paragraph {
                        id: "p-author".into(),
                        content: vec![Inline::Text {
                            text: "By Jane Doe".into(),
                        }],
                        source_page: 1,
                        origin: OriginTier::VlmPrimary,
                        human_locked: false,
                    },
                ],
                footnotes: Vec::new(),
                is_titlepage: true,
            },
            Chapter {
                id: "ch-002".into(),
                title: "Chapter 1: Dawn".into(),
                language: Some("en".into()),
                writing_direction: Some(WritingDirection::LtrHorizontal),
                start_page: 2,
                end_page: 2,
                blocks: vec![
                    Block::Heading {
                        id: "h-c1".into(),
                        level: 1,
                        content: vec![Inline::Text {
                            text: "Chapter 1: Dawn".into(),
                        }],
                        source_page: 2,
                        origin: OriginTier::VlmPrimary,
                    },
                    Block::Paragraph {
                        id: "p-c1".into(),
                        content: vec![Inline::Text {
                            text: "Body text begins here.".into(),
                        }],
                        source_page: 2,
                        origin: OriginTier::VlmPrimary,
                        human_locked: false,
                    },
                ],
                footnotes: Vec::new(),
                is_titlepage: false,
            },
        ];

        // 1. With is_titlepage = true: ch-001 stays in spine & landmarks (epub:type="titlepage"), omitted from toc.
        let epub_tp = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let report_tp = validate_epub_bytes(&epub_tp, ReaderProfile::Universal);
        assert!(report_tp.valid, "Tier-A errors: {:?}", report_tp.issues);
        let nav_tp = read_zip_entry_str(&epub_tp, "OEBPS/nav.xhtml");
        let ch1_tp = read_zip_entry_str(&epub_tp, "OEBPS/text/ch-001.xhtml");
        assert!(ch1_tp.contains("epub:type=\"frontmatter titlepage\""));
        let toc_start = nav_tp.find("<nav id=\"toc\"").unwrap();
        let toc_end = nav_tp[toc_start..].find("</nav>").unwrap() + toc_start;
        let toc_sec = &nav_tp[toc_start..toc_end];
        assert!(
            !toc_sec.contains("My Book Title"),
            "titlepage must be omitted from toc:\n{toc_sec}"
        );
        assert!(
            toc_sec.contains("Chapter 1: Dawn"),
            "body chapter must be in toc:\n{toc_sec}"
        );
        let lm_start = nav_tp.find("epub:type=\"landmarks\"").unwrap();
        let lm_end = nav_tp[lm_start..].find("</nav>").unwrap() + lm_start;
        let lm_sec = &nav_tp[lm_start..lm_end];
        assert!(
            lm_sec.contains("epub:type=\"titlepage\" href=\"text/ch-001.xhtml\""),
            "landmarks:\n{lm_sec}"
        );
        assert!(
            lm_sec.contains("epub:type=\"bodymatter\" href=\"text/ch-002.xhtml\""),
            "landmarks:\n{lm_sec}"
        );

        // 2. With is_titlepage = false: ch-001 remains in toc identically to baseline.
        ir.chapters[0].is_titlepage = false;
        let epub_off = pack_epub_bytes(&ir, &HashMap::new(), &PackOptions::default()).unwrap();
        let nav_off = read_zip_entry_str(&epub_off, "OEBPS/nav.xhtml");
        let toc_start2 = nav_off.find("<nav id=\"toc\"").unwrap();
        let toc_end2 = nav_off[toc_start2..].find("</nav>").unwrap() + toc_start2;
        assert!(nav_off[toc_start2..toc_end2].contains("My Book Title"));
    }

    #[test]
    fn epubcheck_cli_validates_rich_multilingual_epub_when_installed() {
        let ir = rich_book_ir(
            LangTag::Ko,
            WritingDirection::LtrHorizontal,
            Some("a-cover"),
        );
        let mut assets = HashMap::new();
        assets.insert("a-cover".to_string(), make_png(60, 90));
        assets.insert("a-fig".to_string(), make_png(80, 50));
        let epub = pack_epub_bytes(
            &ir,
            &assets,
            &PackOptions {
                profile: ReaderProfile::Universal,
                emit_page_list: true,
                emit_ncx: true,
                reproducible: true,
            },
        )
        .unwrap();

        let tmp =
            std::env::temp_dir().join(format!("unspine-epubcheck-{}.epub", std::process::id()));
        std::fs::write(&tmp, &epub).unwrap();
        let status = run_epubcheck_cli(&tmp);
        if !matches!(status, unspine_core::EpubCheckStatus::Passed)
            && let Ok(out) = std::process::Command::new("java")
                .args([
                    "-jar",
                    "../../bench/.tools/epubcheck/epubcheck.jar",
                    "--json",
                    "-",
                ])
                .arg(&tmp)
                .output()
            && let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
        {
            eprintln!(
                "EPUBCHECK MESSAGES:\n{}",
                serde_json::to_string_pretty(&v["messages"]).unwrap_or_default()
            );
        }
        let _ = std::fs::remove_file(&tmp);
        assert!(
            matches!(
                status,
                unspine_core::EpubCheckStatus::Passed
                    | unspine_core::EpubCheckStatus::SkippedNotInstalled
            ),
            "epubcheck failed: {status:?}"
        );
    }

    #[test]
    fn style_overrides_are_embedded_in_epub_stylesheet() {
        let mut ir = rich_book_ir(LangTag::Ko, WritingDirection::LtrHorizontal, None);
        ir.assets = vec![make_asset(
            "a-fig",
            "fig1.png",
            "image/png",
            40,
            40,
            DarkModeHint::NaturalPhoto,
        )];
        ir.style_overrides = Some(unspine_core::StyleOverrides {
            font_size_em: Some(1.15),
            line_height: Some(1.9),
            margin_h_pct: Some(7.0),
            text_align: Some(unspine_core::StyleTextAlign::Start),
            paragraph_spacing_em: Some(0.95),
            heading_scale: Some(1.1),
            table_compact: Some(true),
        });
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));

        let epub = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();
        let css = read_zip_entry_str(&epub, "OEBPS/styles/unspine.css");
        assert!(css.contains("font-size: 1.15em;"));
        assert!(css.contains("line-height: 1.90;"));
        assert!(css.contains("margin-left: 7.00%;"));
        let report = validate_epub_bytes(&epub, ReaderProfile::Universal);
        assert!(report.valid, "issues: {:#?}", report.issues);
    }

    #[test]
    fn validator_catches_xss_script_event_handler_dangerous_uri_and_unsafe_css() {
        let ir = rich_book_ir(LangTag::En, WritingDirection::LtrHorizontal, None);
        let mut assets = HashMap::new();
        assets.insert("a-fig".to_string(), make_png(40, 40));
        let clean = pack_epub_bytes(&ir, &assets, &PackOptions::default()).unwrap();

        let bad_script = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace("</body>", "<script>alert(1)</script></body>")
        });
        let r_script = validate_epub_bytes(&bad_script, ReaderProfile::Universal);
        assert!(!r_script.valid);
        assert!(r_script.issues.iter().any(|i| i.code == "SEC-XSS-001"));

        let bad_event = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace("</body>", "<p onclick=\"alert(1)\">x</p></body>")
        });
        let r_event = validate_epub_bytes(&bad_event, ReaderProfile::Universal);
        assert!(!r_event.valid);
        assert!(r_event.issues.iter().any(|i| i.code == "SEC-XSS-002"));

        let bad_uri = rewrite_zip_entry(&clean, "OEBPS/text/ch-001.xhtml", |s| {
            s.replace(
                "</body>",
                "<p><a href=\"vbscript:msgbox(1)\">x</a><a href=\"data:text/html,&lt;b&gt;x\">y</a><a href=\"java&#x09;script:alert(1)\">z</a></p></body>",
            )
        });
        let r_uri = validate_epub_bytes(&bad_uri, ReaderProfile::Universal);
        assert!(!r_uri.valid);
        assert!(r_uri.issues.iter().any(|i| i.code == "SEC-XSS-003"));

        let bad_css = rewrite_zip_entry(&clean, "OEBPS/styles/unspine.css", |s| {
            format!(
                "{s}\n@import url(https://evil.example/x.css);\n.x {{ width: expression(alert(1)); background-image: url(data:text/html,hi); content: \"javascript:alert(1)\"; }}\n"
            )
        });
        let r_css = validate_epub_bytes(&bad_css, ReaderProfile::Universal);
        assert!(!r_css.valid);
        for code in ["SEC-CSS-001", "SEC-CSS-002", "SEC-CSS-003", "SEC-CSS-004"] {
            assert!(
                r_css.issues.iter().any(|i| i.code == code),
                "expected {code} in {:?}",
                r_css.issues
            );
        }
    }
}
