//! Deterministic multilingual PDF-to-EPUB evaluation & benchmark suite.

pub mod adapter;
pub mod book;
pub mod metrics;
pub mod report;
pub mod teds;

pub use adapter::{
    EvalBlock, EvalBlockKind, EvalDoc, EvalFigure, EvalTable, FootnoteEdge, GroundTruthDoc,
    GtAssertion, GtBlock, GtFigure, GtFootnote, GtTable, NoiseItem, RubyPair, load_ground_truth,
    parse_epub_to_eval_doc, parse_markdown_str_to_eval_doc, parse_markdown_to_eval_doc,
};
pub use book::{
    BookRunLedger, BookScore, BookTruthDoc, CrossPageSeam, ReferenceTextPage,
    generate_book_markdown_report, load_book_truth, score_book_epub,
};
pub use metrics::{
    BinaryAssertions, DocScore, bootstrap_ci_95, canonicalize_cjk_text, compute_cer_and_nes,
    compute_crit_tok_f1, grapheme_levenshtein, kendall_tau_norm, lcs_similarity, score_document,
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
                model_id: Some("d1.3-ultra".into()),
                provider: Some("liquid".into()),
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
                    cer: 0.03,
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
                    cer: 0.21,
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
}
