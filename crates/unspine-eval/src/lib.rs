//! Deterministic multilingual PDF-to-EPUB evaluation & benchmark suite.

pub mod adapter;
pub mod book;
pub mod metrics;
pub mod report;
pub mod teds;

pub use adapter::{
    EvalBlock, EvalBlockKind, EvalDoc, EvalFigure, EvalTable, FootnoteEdge, GroundTruthDoc,
    GtAssertion, GtBlock, GtFigure, GtFootnote, GtTable, NoiseItem, RubyPair, TocEntry,
    load_ground_truth, parse_epub_to_eval_doc, parse_markdown_str_to_eval_doc,
    parse_markdown_to_eval_doc,
};
pub use book::{
    BookRunLedger, BookScore, BookTruthDoc, CrossPageSeam, ReferenceTextPage,
    generate_book_markdown_report, load_book_truth, score_book_epub,
};
pub use metrics::{
    BinaryAssertions, CerStats, DocScore, RULER_SPEC_CANONICAL, RULER_VERSION, bootstrap_ci_95,
    canonicalize_cjk_text, compute_cer_and_nes, compute_cer_stats, compute_crit_tok_f1,
    fold_kangxi_radicals_eval, fold_match_punctuation, grapheme_levenshtein, kendall_tau_norm,
    lcs_similarity, ruler_sha256, score_document,
};
pub use report::{
    PairwiseComparison, RunLedger, compare_paired_tools, generate_markdown_report,
    generate_pareto_svg, verify_frozen_manifest, verify_frozen_sha256,
};
pub use teds::{cell_matrix_f1, teds_score, teds_struct_score};

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::path::Path;

    use sha2::{Digest, Sha256};
    use unspine_core::LangTag;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    use super::*;

    #[test]
    fn canonicalize_cjk_preserves_korean_spaces_and_collapses_ja_zh_spaces() {
        // Decomposed Hangul NFD -> NFC, preserving word spacing.
        let nfd_ko = "\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}   테스트\u{00A0}문장";
        assert_eq!(
            canonicalize_cjk_text(nfd_ko, LangTag::Ko),
            "한글 테스트 문장"
        );

        // Japanese/Chinese collapse wrap spaces between CJK chars & punctuation.
        assert_eq!(
            canonicalize_cjk_text("東京 都 で 開催 。", LangTag::Ja),
            "東京都で開催。"
        );
        assert_eq!(
            canonicalize_cjk_text("今日 天气 很好 ， 适合 阅读 。", LangTag::ZhHans),
            "今日天气很好，适合阅读。"
        );

        // IVS immediately following Han must survive (no blind stripping).
        let ivs = "葛\u{E0101}飾区";
        assert_eq!(canonicalize_cjk_text(ivs, LangTag::Ja), ivs);

        // No blind NFKC: superscript squared must remain `²`.
        assert_eq!(canonicalize_cjk_text("x² + y²", LangTag::En), "x² + y²");
    }

    #[test]
    fn cer_nes_and_crit_tok_catch_numeric_flips_and_loops() {
        let (cer, nes) = compute_cer_and_nes("Hello world", "Hello world");
        assert_eq!(cer, 0.0);
        assert_eq!(nes, 1.0);

        // Repetition loop surfaces uncapped CER > 1.0 and drops symmetric NES.
        let (loop_cer, loop_nes) = compute_cer_and_nes("abc", "abcabcabcabc");
        assert!(loop_cer > 2.5);
        assert!(loop_nes < 0.30);

        let f1_ok = compute_crit_tok_f1(
            &["12.5%".into(), "2026-11-01".into()],
            "성장률 12.5% 기준일 2026-11-01",
            "성장률 12.5% 기준일 2026-11-01",
            LangTag::Ko,
        );
        let f1_flip = compute_crit_tok_f1(
            &["12.5%".into(), "2026-11-01".into()],
            "성장률 12.5% 기준일 2026-11-01",
            "성장률 125% 기준일 2026-11-01",
            LangTag::Ko,
        );
        assert!((f1_ok - 1.0).abs() < 1e-9);
        assert!(f1_flip < 0.55);
    }

    #[test]
    fn teds_and_cell_matrix_handle_spans_and_cjk() {
        let gt = "<table><thead><tr><th colspan=\"2\">매출 요약</th></tr></thead>\
                  <tbody><tr><td>1분기</td><td>1,200</td></tr>\
                  <tr><td>2분기</td><td>1,450</td></tr></tbody></table>";
        let same_no_thead = "<table><tr><td colspan=\"2\">매출 요약</td></tr>\
                             <tr><td>1분기</td><td>1,200</td></tr>\
                             <tr><td>2분기</td><td>1,450</td></tr></table>";
        let wrong_val = "<table><tr><td colspan=\"2\">매출 요약</td></tr>\
                         <tr><td>1분기</td><td>1,999</td></tr>\
                         <tr><td>2분기</td><td>1,450</td></tr></table>";
        let missing_span = "<table><tr><td>매출 요약</td></tr>\
                            <tr><td>1분기</td><td>1,200</td></tr>\
                            <tr><td>2분기</td><td>1,450</td></tr></table>";

        assert!((teds_score(gt, same_no_thead, LangTag::Ko) - 1.0).abs() < 1e-9);
        assert!((cell_matrix_f1(gt, same_no_thead, LangTag::Ko) - 1.0).abs() < 1e-9);
        assert!(teds_score(gt, wrong_val, LangTag::Ko) > 0.85);
        assert!(teds_score(gt, wrong_val, LangTag::Ko) < 1.0);
        assert!(teds_struct_score(gt, wrong_val, LangTag::Ko) == 1.0);
        assert!(teds_struct_score(gt, missing_span, LangTag::Ko) < 1.0);
    }

    #[test]
    fn kendall_tau_and_lcs_measure_reading_order() {
        assert!((kendall_tau_norm(&[0, 1, 2, 3]) - 1.0).abs() < 1e-9);
        assert!((kendall_tau_norm(&[3, 2, 1, 0]) - 0.0).abs() < 1e-9);
        assert!((kendall_tau_norm(&[0, 2, 1, 3]) - (5.0 / 6.0)).abs() < 1e-9);
        assert!((lcs_similarity(&[0, 1, 2, 3], &[0, 2, 1, 3]) - 0.75).abs() < 1e-9);
    }

    #[test]
    fn markdown_adapter_and_scoring_work_end_to_end() {
        let md = "# 1. 서론\n\n이것은 한글 테스트 문장입니다. 94.2% 달성.\n\n| 항목 | 값 |\n|---|---|\n| 속도 | 12ms |\n\n![그림 1. 결과](fig1.png)\n";
        let pred = parse_markdown_str_to_eval_doc(md, None, "ko_sample", LangTag::Ko);
        assert_eq!(pred.blocks.len(), 2);
        assert_eq!(pred.tables.len(), 1);
        assert_eq!(pred.figures.len(), 1);

        let gt = GroundTruthDoc {
            doc_id: "ko_sample".into(),
            lang: LangTag::Ko,
            split: "dev".into(),
            pages: 1,
            has_tables: true,
            has_figures: true,
            noise_items: vec![NoiseItem {
                kind: "header".into(),
                text: Some("2026 기술 보고서".into()),
                regex: None,
                count: 1,
            }],
            blocks: vec![
                GtBlock {
                    id: "b1".into(),
                    kind: EvalBlockKind::Heading,
                    level: Some(1),
                    text: "1. 서론".into(),
                    caption: None,
                    page: Some(1),
                    col: Some(0),
                },
                GtBlock {
                    id: "b2".into(),
                    kind: EvalBlockKind::Paragraph,
                    level: None,
                    text: "이것은 한글 테스트 문장입니다. 94.2% 달성.".into(),
                    caption: None,
                    page: Some(1),
                    col: Some(0),
                },
            ],
            reading_order: vec!["b1".into(), "b2".into()],
            critical_tokens: vec!["94.2%".into()],
            tables: vec![GtTable {
                id: "t1".into(),
                html: "<table><thead><tr><th>항목</th><th>값</th></tr></thead><tbody><tr><td>속도</td><td>12ms</td></tr></tbody></table>".into(),
                cross_page: false,
            }],
            figures: vec![GtFigure {
                id: "f1".into(),
                source_kind: "raster".into(),
                caption: Some("그림 1. 결과".into()),
                anchor_block: Some("b2".into()),
                ref_png: None,
            }],
            footnotes: Vec::new(),
            ruby_pairs: Vec::new(),
            assertions: Vec::new(),
        };

        let sc = score_document(&gt, &pred, 0.0);
        assert!(
            sc.core_score_90 > 85.0,
            "expected high core score, got {}",
            sc.core_score_90
        );
        assert_eq!(sc.m6_epub_valid, 0.0);
        assert!(sc.binary_assertions.all_pass());
    }

    #[test]
    fn epub_adapter_detects_nfd_kangxi_and_footnotes() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("unspine_eval_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let epub_path = dir.join("sample.epub");
        {
            let file = std::fs::File::create(&epub_path)?;
            let mut zip = ZipWriter::new(file);
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            let deflated =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

            zip.start_file("mimetype", stored)?;
            zip.write_all(b"application/epub+zip")?;

            zip.start_file("META-INF/container.xml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )?;

            zip.start_file("OEBPS/content.opf", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><package version="3.0" xmlns="http://www.idpf.org/2007/opf" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:1</dc:identifier><dc:title>Test</dc:title><dc:language>ja</dc:language></metadata><manifest><item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#,
            )?;

            zip.start_file("OEBPS/ch1.xhtml", deflated)?;
            // Contains NFD Hangul jamo, Kangxi radical U+2F00, ruby, and a valid footnote pair.
            let xhtml = concat!(
                r#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body>"#,
                "<h1>Title</h1>",
                "<p>\u{1112}\u{1161}\u{11AB} \u{2F00} <ruby>東京<rp>(</rp><rt>とうきょう</rt><rp>)</rp></ruby>",
                r##"<a id="fnref1" href="#fn1" epub:type="noteref">1</a></p>"##,
                r#"<aside id="fn1" epub:type="footnote"><p>Note body</p></aside>"#,
                "</body></html>",
            );
            zip.write_all(xhtml.as_bytes())?;
            zip.finish()?;
        }

        let doc = parse_epub_to_eval_doc(&epub_path, "test_epub", LangTag::Ja)?;
        let _ = std::fs::remove_dir_all(&dir);
        assert!(doc.raw_nfd_jamo_count > 0);
        assert!(doc.raw_kangxi_count > 0);
        assert_eq!(doc.ruby_pairs.len(), 1);
        assert_eq!(doc.ruby_pairs[0].base, "東京");
        assert_eq!(doc.ruby_pairs[0].rt, "とうきょう");
        assert_eq!(doc.footnotes.len(), 1);
        assert!(doc.footnotes[0].resolved);
        Ok(())
    }

    #[test]
    fn bootstrap_ci_and_frozen_verify_and_reports() -> Result<(), Box<dyn std::error::Error>> {
        let a = [82.0, 84.0, 86.0, 85.0, 88.0];
        let b = [70.0, 72.0, 75.0, 71.0, 74.0];
        let (mean, lo, hi) = bootstrap_ci_95(&a, &b, 2000, 42);
        assert!(mean > 10.0 && lo > 8.0 && hi < 15.0);

        // Frozen SHA-256 verifier accepts matching lockfile and rejects tamper/unhashed files.
        let dir = std::env::temp_dir().join(format!("unspine_frozen_test_{}", std::process::id()));
        let test_sub = dir.join("test");
        std::fs::create_dir_all(&test_sub)?;
        let fpath = test_sub.join("doc.pdf");
        std::fs::write(&fpath, b"fake-pdf-bytes")?;
        let hash = hex::encode(Sha256::digest(b"fake-pdf-bytes"));
        std::fs::write(dir.join("FROZEN.sha256"), format!("{hash}  test/doc.pdf\n"))?;
        assert!(verify_frozen_sha256(&dir).is_ok());
        std::fs::write(test_sub.join("extra.pdf"), b"untracked")?;
        assert!(verify_frozen_sha256(Path::new(&dir)).is_err());
        let _ = std::fs::remove_dir_all(&dir);

        // Report + SVG smoke test
        let ledgers = vec![
            RunLedger {
                tool: "unspine".into(),
                tool_version: "0.1.0".into(),
                model_id: Some("muse-ember-1.1".into()),
                provider: Some("openai_compat".into()),
                split: "dev".into(),
                doc_id: "d1".into(),
                cold_ms: 900,
                warm_ms: 420,
                api_usd: 0.012,
                tokens: 5200,
                exit_code: 0,
                score: Some(DocScore {
                    doc_id: "d1".into(),
                    lang: LangTag::Ko,
                    m1_text: 0.96,
                    cer: Some(0.03),
                    gt_chars: 100,
                    edit_dist: 3,
                    empty_gt_hallucination_chars: 0,
                    crit_tok_f1: 0.98,
                    m2_reading_order: 0.95,
                    m3_structure: 0.92,
                    m4_tables: 0.90,
                    m5_figures: 0.88,
                    m6_epub_valid: 1.0,
                    core_score_90: 83.6,
                    composite_100: 93.6,
                    binary_assertions: BinaryAssertions {
                        zero_nfd_jamo: true,
                        zero_pua_fffd: true,
                        zero_kangxi: true,
                        noteref_bijection: true,
                        zero_dot_leaders: true,
                        zero_raw_figure_placeholders: true,
                    },
                    ruler_version: RULER_VERSION.to_string(),
                    ruler_sha256: ruler_sha256(),
                    notes: vec![],
                }),
            },
            RunLedger {
                tool: "baseline".into(),
                tool_version: "2.0".into(),
                model_id: None,
                provider: Some("local".into()),
                split: "dev".into(),
                doc_id: "d1".into(),
                cold_ms: 200,
                warm_ms: 150,
                api_usd: 0.0,
                tokens: 0,
                exit_code: 0,
                score: Some(DocScore {
                    doc_id: "d1".into(),
                    lang: LangTag::Ko,
                    m1_text: 0.78,
                    cer: Some(0.21),
                    gt_chars: 100,
                    edit_dist: 21,
                    empty_gt_hallucination_chars: 0,
                    crit_tok_f1: 0.75,
                    m2_reading_order: 0.65,
                    m3_structure: 0.60,
                    m4_tables: 0.50,
                    m5_figures: 0.40,
                    m6_epub_valid: 0.0,
                    core_score_90: 56.14,
                    composite_100: 56.14,
                    binary_assertions: BinaryAssertions {
                        zero_nfd_jamo: true,
                        zero_pua_fffd: true,
                        zero_kangxi: true,
                        noteref_bijection: true,
                        zero_dot_leaders: false,
                        zero_raw_figure_placeholders: true,
                    },
                    ruler_version: RULER_VERSION.to_string(),
                    ruler_sha256: ruler_sha256(),
                    notes: vec![],
                }),
            },
        ];
        let md = generate_markdown_report(&ledgers);
        assert!(md.contains("End-to-End PDF → EPUB3"));
        assert!(md.contains("Core Extraction Comparison"));
        assert!(md.contains("zero_dot_leaders"));
        let svg = generate_pareto_svg(&ledgers);
        assert!(svg.starts_with("<svg ") && svg.contains("polyline") && svg.contains("</svg>"));
        Ok(())
    }

    #[test]
    fn core_corpus_ground_truth_files_deserialize_cleanly() -> Result<(), Box<dyn std::error::Error>>
    {
        let corpus_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/v1");
        if !corpus_root.is_dir() {
            return Ok(());
        }
        let expected = [
            ("dev", "ko_novel_essay"),
            ("dev", "ko_tech_2col"),
            ("dev", "en_arxiv_2col"),
            ("dev", "en_tech_manual"),
            ("dev", "ja_ruby_article"),
            ("dev", "zh_hans_finance"),
            ("test", "ko_headers_footnotes_test"),
            ("test", "en_magazine_mixed_test"),
            ("test", "ja_tategaki_novel_test"),
            ("test", "zh_hant_book_test"),
            ("test", "en_scanned_multi_col_test"),
        ];
        for (split, doc_id) in expected {
            let gt_path = corpus_root
                .join(split)
                .join(format!("{doc_id}.ground_truth.json"));
            let gt = load_ground_truth(&gt_path)?;
            assert_eq!(gt.doc_id, doc_id);
            assert_eq!(gt.split, split);
            assert!(
                corpus_root
                    .join(split)
                    .join(format!("{doc_id}.pdf"))
                    .is_file()
            );
        }
        Ok(())
    }

    #[test]
    fn epub_adapter_scopes_toc_strictly_to_toc_nav() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("unspine_eval_nav_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let epub_path = dir.join("nav_scope.epub");
        {
            let file = std::fs::File::create(&epub_path)?;
            let mut zip = ZipWriter::new(file);
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            let deflated =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zip.start_file("mimetype", stored)?;
            zip.write_all(b"application/epub+zip")?;
            zip.start_file("META-INF/container.xml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )?;
            zip.start_file("OEBPS/content.opf", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><package version="3.0" xmlns="http://www.idpf.org/opf" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:nav</dc:identifier><dc:title>Nav</dc:title><dc:language>en</dc:language></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#,
            )?;
            zip.start_file("OEBPS/nav.xhtml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="ch1.xhtml">Chapter 1</a></li><li><a href="ch1.xhtml#s2">Chapter 2</a></li></ol></nav><nav epub:type="page-list"><ol><li><a href="ch1.xhtml#p1">1</a></li><li><a href="ch1.xhtml#p2">2</a></li></ol></nav><nav epub:type="landmarks"><ol><li><a href="ch1.xhtml">Start</a></li></ol></nav></body></html>"#,
            )?;
            zip.start_file("OEBPS/ch1.xhtml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Chapter 1</h1><p>Body.</p></body></html>"#,
            )?;
            zip.finish()?;
        }
        let doc = parse_epub_to_eval_doc(&epub_path, "nav_scope", LangTag::En)?;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(doc.toc_entries, vec!["Chapter 1", "Chapter 2"]);
        assert_eq!(
            doc.toc_hierarchy,
            vec![
                TocEntry {
                    level: 1,
                    title: "Chapter 1".into(),
                },
                TocEntry {
                    level: 1,
                    title: "Chapter 2".into(),
                },
            ]
        );
        Ok(())
    }

    #[test]
    fn crit_tok_preserves_negative_signs_and_noteref_bijection_is_non_vacuous() {
        let f1_ok = compute_crit_tok_f1(
            &[],
            "delta -0.05% loss -1,234 range 10-20",
            "delta −0.05% loss -1,234 range 10-20",
            LangTag::En,
        );
        let f1_flip = compute_crit_tok_f1(
            &[],
            "delta -0.05% loss -1,234 range 10-20",
            "delta 0.05% loss 1,234 range 10-20",
            LangTag::En,
        );
        assert!((f1_ok - 1.0).abs() < 1e-9, "f1_ok={f1_ok}");
        assert!(f1_flip < 0.6, "sign flip should drop f1, got {f1_flip}");

        let gt = GroundTruthDoc {
            doc_id: "fn_req".into(),
            lang: LangTag::En,
            split: "dev".into(),
            pages: 1,
            has_tables: true,
            has_figures: false,
            noise_items: Vec::new(),
            blocks: vec![GtBlock {
                id: "b1".into(),
                kind: EvalBlockKind::Paragraph,
                level: None,
                text: "Summary sentence.".into(),
                caption: None,
                page: Some(1),
                col: Some(0),
            }],
            reading_order: vec!["b1".into()],
            critical_tokens: Vec::new(),
            tables: vec![GtTable {
                id: "t1".into(),
                html: "<table><tr><td>Change</td><td>-42%</td></tr></table>".into(),
                cross_page: false,
            }],
            figures: Vec::new(),
            footnotes: vec![GtFootnote {
                id: "fn1".into(),
                text: "Required note".into(),
            }],
            ruby_pairs: Vec::new(),
            assertions: Vec::new(),
        };
        let pred_missing_fn = EvalDoc {
            doc_id: "fn_req".into(),
            lang: LangTag::En,
            source_format: "epub".into(),
            blocks: vec![EvalBlock {
                id: "b1".into(),
                kind: EvalBlockKind::Paragraph,
                level: None,
                text: "Summary sentence.".into(),
                page: Some(1),
                col: Some(0),
                raw_has_nfd: false,
                raw_has_kangxi: false,
                raw_has_pua: false,
            }],
            tables: vec![EvalTable {
                id: "t1".into(),
                html: "<table><tr><td>Change</td><td>42%</td></tr></table>".into(),
                from_markdown: false,
                cross_page: false,
            }],
            figures: Vec::new(),
            footnotes: Vec::new(),
            ruby_pairs: Vec::new(),
            pagebreaks: Vec::new(),
            raw_nfd_jamo_count: 0,
            raw_pua_count: 0,
            raw_fffd_count: 0,
            raw_kangxi_count: 0,
            raw_dot_leader_hits: 0,
            raw_figure_placeholder_hits: 0,
            toc_entries: Vec::new(),
            toc_hierarchy: Vec::new(),
        };
        let sc = score_document(&gt, &pred_missing_fn, 1.0);
        assert!(
            !sc.binary_assertions.noteref_bijection,
            "empty pred.footnotes must FAIL when gt.footnotes is non-empty"
        );
        assert!(
            sc.crit_tok_f1 < 0.5,
            "table sign flip -42% -> 42% must penalize crit_tok_f1, got {}",
            sc.crit_tok_f1
        );
    }

    #[test]
    fn book_report_labels_unspine_underscore_native_and_skips_empty_truth() {
        let md = generate_book_markdown_report(&[BookRunLedger {
            tool: "unspine_live".into(),
            tool_version: "0.1.0".into(),
            model_id: Some("m".into()),
            provider: Some("p".into()),
            book_id: "b1".into(),
            pages: 10,
            total_ms: 1000,
            api_usd: 0.01,
            native_fast_pages: Some(5),
            tokens: 1000,
            exit_code: 0,
            score: Some(book::BookScore {
                book_id: "b1".into(),
                lang: LangTag::En,
                pages: 10,
                toc_chapter_f1: Some(0.9),
                toc_h1_f1: Some(0.9),
                toc_full_f1: None,
                cross_page_stitch_rate: Some(1.0),
                neg_non_stitch_acc: None,
                stitch_score: Some(1.0),
                hf_leak_rate: Some(0.0),
                hf_leak_hits: 0,
                footnote_bijection_rate: 0.75,
                figure_preservation_rate: 1.0,
                caption_or_alt_rate: 1.0,
                actual_figures: 1,
                actual_tables: 0,
                table_preservation_rate: 1.0,
                sampled_text_nes: Some(0.95),
                epubcheck_passed: true,
                epubcheck_status: unspine_core::EpubCheckStatus::Passed,
                tier_a_valid: true,
                book_composite_100: 92.0,
                ruler_version: RULER_VERSION.to_string(),
                ruler_sha256: ruler_sha256(),
                notes: Vec::new(),
            }),
        }]);
        assert!(
            md.contains("| unspine_live [`m`] | `Native EPUB3` |"),
            "{md}"
        );
        assert!(!md.contains("(+pandoc wrap)"), "{md}");
        assert!(md.contains("| NES | FN% |"), "{md}");
        assert!(md.contains("| 0.950 | 75.0% |"), "{md}");
    }

    #[test]
    fn epub_adapter_excludes_table_wrap_from_figures() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("unspine_eval_tblwrap_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let epub_path = dir.join("tblwrap.epub");
        {
            let file = std::fs::File::create(&epub_path)?;
            let mut zip = ZipWriter::new(file);
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            let deflated =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zip.start_file("mimetype", stored)?;
            zip.write_all(b"application/epub+zip")?;
            zip.start_file("META-INF/container.xml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )?;
            zip.start_file("OEBPS/content.opf", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><package version="3.0" xmlns="http://www.idpf.org/opf" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:tw</dc:identifier><dc:title>TW</dc:title><dc:language>en</dc:language></metadata><manifest><item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#,
            )?;
            zip.start_file("OEBPS/ch1.xhtml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><body><figure class="table-wrap"><img src="t.png" alt="table"/><figcaption>Table 1</figcaption><table><tr><td>A</td><td>1</td></tr></table></figure><figure class="figure"><img src="f.png" alt="chart"/><figcaption>Fig 1</figcaption></figure></body></html>"#,
            )?;
            zip.finish()?;
        }
        let doc = parse_epub_to_eval_doc(&epub_path, "tblwrap", LangTag::En)?;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(doc.tables.len(), 1);
        assert_eq!(doc.figures.len(), 1);
        assert_eq!(doc.figures[0].src, "OEBPS/f.png");
        Ok(())
    }

    #[test]
    fn kangxi_folded_in_eval_canonicalization_but_strict_on_raw_output() {
        // Raw Kangxi radicals U+2F00..=U+2FD5 + U+2E9F + U+2EF3 fold cleanly in eval text comparison.
        let dirty_gt = "\u{2F00}\u{2F08}\u{2F24}\u{2FAE}\u{2F8F}\u{2F64}\u{2F3E}\u{2E9F}\u{2EF3}";
        let clean_pred = "一人大非行用\u{6236}母龟";
        assert_eq!(canonicalize_cjk_text(dirty_gt, LangTag::ZhHans), clean_pred);
        let stats = compute_cer_stats(
            &canonicalize_cjk_text(dirty_gt, LangTag::ZhHans),
            &canonicalize_cjk_text(clean_pred, LangTag::ZhHans),
        );
        assert_eq!(stats.cer, Some(0.0));
        assert_eq!(stats.nes_sym, 1.0);

        // Meanwhile raw output assertion `zero_kangxi` remains strictly false when output has Kangxi.
        let gt = GroundTruthDoc {
            doc_id: "kx_strict".into(),
            lang: LangTag::ZhHans,
            split: "dev".into(),
            pages: 1,
            has_tables: false,
            has_figures: false,
            noise_items: Vec::new(),
            blocks: vec![GtBlock {
                id: "b1".into(),
                kind: EvalBlockKind::Paragraph,
                level: None,
                text: clean_pred.into(),
                caption: None,
                page: Some(1),
                col: Some(0),
            }],
            reading_order: vec!["b1".into()],
            critical_tokens: Vec::new(),
            tables: Vec::new(),
            figures: Vec::new(),
            footnotes: Vec::new(),
            ruby_pairs: Vec::new(),
            assertions: Vec::new(),
        };
        let pred_with_kangxi = EvalDoc {
            doc_id: "kx_strict".into(),
            lang: LangTag::ZhHans,
            source_format: "epub".into(),
            blocks: vec![EvalBlock {
                id: "b1".into(),
                kind: EvalBlockKind::Paragraph,
                level: None,
                text: dirty_gt.into(),
                page: Some(1),
                col: Some(0),
                raw_has_nfd: false,
                raw_has_kangxi: true,
                raw_has_pua: false,
            }],
            tables: Vec::new(),
            figures: Vec::new(),
            footnotes: Vec::new(),
            ruby_pairs: Vec::new(),
            pagebreaks: Vec::new(),
            raw_nfd_jamo_count: 0,
            raw_pua_count: 0,
            raw_fffd_count: 0,
            raw_kangxi_count: 7,
            raw_dot_leader_hits: 0,
            raw_figure_placeholder_hits: 0,
            toc_entries: Vec::new(),
            toc_hierarchy: Vec::new(),
        };
        let sc = score_document(&gt, &pred_with_kangxi, 1.0);
        assert!(
            !sc.binary_assertions.zero_kangxi,
            "raw zero_kangxi must stay strict"
        );
        assert_eq!(
            sc.cer,
            Some(0.0),
            "eval canonicalization folds Kangxi for text CER"
        );
        assert_eq!(sc.ruler_version, RULER_VERSION);
        assert_eq!(sc.ruler_sha256, ruler_sha256());
    }

    #[test]
    fn empty_gt_excluded_from_cer_macro_median_and_micro_and_reported_separately() {
        let mk_doc =
            |id: &str, cer: Option<f64>, gt_c: usize, dist: usize, hall: usize| RunLedger {
                tool: "t".into(),
                tool_version: "1".into(),
                model_id: None,
                provider: Some("local".into()),
                split: "dev".into(),
                doc_id: id.into(),
                cold_ms: 100,
                warm_ms: 100,
                api_usd: 0.0,
                tokens: 0,
                exit_code: 0,
                score: Some(DocScore {
                    doc_id: id.into(),
                    lang: LangTag::En,
                    m1_text: if gt_c == 0 { 0.0 } else { 0.9 },
                    cer,
                    gt_chars: gt_c,
                    edit_dist: dist,
                    empty_gt_hallucination_chars: hall,
                    crit_tok_f1: 1.0,
                    m2_reading_order: 1.0,
                    m3_structure: 1.0,
                    m4_tables: 1.0,
                    m5_figures: 1.0,
                    m6_epub_valid: 1.0,
                    core_score_90: 80.0,
                    composite_100: 90.0,
                    binary_assertions: BinaryAssertions {
                        zero_nfd_jamo: true,
                        zero_pua_fffd: true,
                        zero_kangxi: true,
                        noteref_bijection: true,
                        zero_dot_leaders: true,
                        zero_raw_figure_placeholders: true,
                    },
                    ruler_version: RULER_VERSION.to_string(),
                    ruler_sha256: ruler_sha256(),
                    notes: Vec::new(),
                }),
            };
        // 3 empty-GT hallucinating docs (3870 + 1804 + 136 = 5810 chars) + 2 normal docs.
        let ledgers = vec![
            mk_doc("empty1", None, 0, 3870, 3870),
            mk_doc("empty2", None, 0, 1804, 1804),
            mk_doc("empty3", None, 0, 136, 136),
            mk_doc("ok1", Some(0.02), 100, 2, 0),
            mk_doc("ok2", Some(0.04), 300, 12, 0),
        ];
        // Direct compute_cer_stats guard check:
        let empty_stats = compute_cer_stats("", "hello");
        assert_eq!(empty_stats.cer, None);
        assert_eq!(empty_stats.gt_chars, 0);
        assert_eq!(empty_stats.empty_gt_hallucination_chars, 5);
        assert_eq!(empty_stats.nes_sym, 0.0);

        let md = generate_markdown_report(&ledgers);
        assert!(md.contains(RULER_VERSION), "{md}");
        assert!(md.contains(&ruler_sha256()), "{md}");
        // macro=0.030, median=0.030, micro=14/400=0.035, empty_gt=5810 (3d)
        assert!(md.contains("| 0.030 | 0.030 | 0.035 | 5810 (3d) |"), "{md}");
    }

    #[test]
    fn ruler_sha256_matches_actual_scoring_source_files_on_disk() {
        let src_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut hasher = Sha256::new();
        for name in ["book.rs", "metrics.rs", "adapter.rs"] {
            let bytes = std::fs::read(src_dir.join(name)).expect("read scoring source file");
            hasher.update(name.as_bytes());
            hasher.update([0u8]);
            hasher.update((bytes.len() as u64).to_be_bytes());
            hasher.update(&bytes);
            hasher.update([0u8]);
        }
        assert_eq!(ruler_sha256(), hex::encode(hasher.finalize()));
        assert_eq!(RULER_VERSION, "eval-ruler-v2.1");
    }

    #[test]
    fn epub_adapter_extracts_nested_ol_toc_levels() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("unspine_eval_nav_lvl_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let epub_path = dir.join("nested_nav.epub");
        {
            let file = std::fs::File::create(&epub_path)?;
            let mut zip = ZipWriter::new(file);
            let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
            let deflated =
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zip.start_file("mimetype", stored)?;
            zip.write_all(b"application/epub+zip")?;
            zip.start_file("META-INF/container.xml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles></container>"#,
            )?;
            zip.start_file("OEBPS/content.opf", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0"?><package version="3.0" xmlns="http://www.idpf.org/opf" unique-identifier="id"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">urn:uuid:navlvl</dc:identifier><dc:title>NavLvl</dc:title><dc:language>ko</dc:language></metadata><manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/><item id="c1" href="ch1.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/></spine></package>"#,
            )?;
            zip.start_file("OEBPS/nav.xhtml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol><li><a href="ch1.xhtml">Ch 1</a><ol><li><a href="ch1.xhtml#s1">1.1 Sub</a><ol><li><a href="ch1.xhtml#s11">1.1.1 Deep</a></li></ol></li></ol></li><li><a href="ch1.xhtml#c2">Ch 2</a></li></ol></nav></body></html>"#,
            )?;
            zip.start_file("OEBPS/ch1.xhtml", deflated)?;
            zip.write_all(
                br#"<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Ch 1</h1><p>Body.</p></body></html>"#,
            )?;
            zip.finish()?;
        }
        let doc = parse_epub_to_eval_doc(&epub_path, "nav_lvl", LangTag::Ko)?;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            doc.toc_hierarchy,
            vec![
                TocEntry {
                    level: 1,
                    title: "Ch 1".into()
                },
                TocEntry {
                    level: 2,
                    title: "1.1 Sub".into()
                },
                TocEntry {
                    level: 3,
                    title: "1.1.1 Deep".into()
                },
                TocEntry {
                    level: 1,
                    title: "Ch 2".into()
                },
            ]
        );
        Ok(())
    }
}
