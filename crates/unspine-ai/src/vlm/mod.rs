//! OpenAI-schema Vision LLM client, Set-of-Mark overlays, typed `PageTranscriptionV1` schema,
//! and 4-rung recovery state machine.

pub mod client;
pub mod recovery;
pub mod schema;
pub mod som;

pub use client::{
    OpenAiVlmClient, VlmPageOutcome, VlmPageRequest, VlmProvider, detect_repetition_loop,
    parse_chat_completion_response,
};
pub use recovery::{
    RecoveryContext, RecoveryInput, RecoveryOutput, RecoveryRung, classify_error_message,
    classify_recovery_error, transcribe_with_recovery,
};
pub use schema::{
    PageTranscriptionV1, VlmAnchorDiscrepancy, VlmBlock, VlmDroppedElement, VlmInline,
    VlmInlinePayload, VlmListItem, VlmRubySeg, VlmSlotAccounting, VlmTableCell, VlmTableRow,
    lower_to_page_draft, lower_to_page_draft_with_origin, lower_to_page_draft_with_origin_and_dir,
    parse_transcription_json, reconcile_special_cjk_from_anchor, stitch_tile_transcriptions,
    system_prompt_v1,
};
pub use som::{
    DEFAULT_VLM_MAX_LONG_EDGE, MAX_VLM_JPEG_BYTES, draw_som_overlay, encode_clean_page_jpeg,
    is_som_slot, project_regions_to_tile, requires_slot_accounting, split_page_tiles,
};

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use image::{DynamicImage, Rgb, RgbImage};
    use unspine_core::{
        AnchorTrust, AppError, BboxPrecision, Block, BoxSource, ColumnLayout, DegradedReason,
        Inline, LangTag, NormBox, PagePlan, PageRoute, PageSignals, PageTextHealth, PageTransform,
        RegionBox, RegionKind, SeamHint, SlotDisposition, VisionConfig, WritingDirection,
    };

    use super::*;
    use crate::replay::{ReplayVlmProvider, ReplayVlmStep};

    fn white_page(w: u32, h: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, Rgb([255, 255, 255])))
    }

    fn make_region(id: &str, kind: RegionKind, bbox: [f32; 4]) -> RegionBox {
        RegionBox {
            id: id.into(),
            kind,
            raw_bbox: None,
            snapped_bbox: NormBox::from(bbox),
            caption_bbox: None,
            precision: BboxPrecision::Exact,
            reading_order: 0,
            confidence: 0.92,
            source: BoxSource::LiquidBox,
            anomalies: Vec::new(),
        }
    }

    fn make_plan(
        page_num: u32,
        trust: AnchorTrust,
        cols: ColumnLayout,
        regions: Vec<RegionBox>,
    ) -> PagePlan {
        PagePlan {
            page_num,
            route: if trust == AnchorTrust::None {
                PageRoute::VlmImageOnly
            } else {
                PageRoute::VlmAnchored
            },
            anchor_trust: trust,
            writing_direction: WritingDirection::LtrHorizontal,
            column_layout: cols,
            is_chapter_break: false,
            chapter_title_hint: None,
            printed_folio: Some(page_num.to_string()),
            has_figures: regions.iter().any(|r| r.kind == RegionKind::Figure),
            has_tables: regions.iter().any(|r| r.kind == RegionKind::Table),
            has_math: regions.iter().any(|r| r.kind == RegionKind::Formula),
            has_footnotes: false,
            needs_human_review: false,
            review_reason: None,
            confidence: 0.9,
            regions,
            seam_hint: SeamHint::default(),
        }
    }

    fn make_signals(page_num: u32, text: &str) -> PageSignals {
        PageSignals {
            page_num,
            transform: PageTransform {
                page_index: page_num,
                source_pdf_page: page_num,
                spread_half: None,
                width_pt: 595.0,
                height_pt: 842.0,
                rotation_deg: 0,
                deskew_deg: 0.0,
            },
            spans: Vec::new(),
            sanitized_text: text.into(),
            text_health: PageTextHealth::default(),
            images: Vec::new(),
            vectors: Vec::new(),
            image_coverage_pct: 0.0,
            detected_lang: LangTag::Ko,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    #[test]
    fn som_overlay_draws_without_mutating_source_and_caps_size() {
        let orig = white_page(1800, 2400);
        let orig_px_before = orig.to_rgb8().get_pixel(180, 240).0;
        let slots = vec![
            make_region("fig_1", RegionKind::Figure, [0.10, 0.45, 0.10, 0.90]),
            make_region("tbl_1", RegionKind::Table, [0.55, 0.80, 0.10, 0.90]),
            make_region("tiny_eq", RegionKind::Formula, [0.005, 0.02, 0.10, 0.30]),
        ];

        let jpeg = draw_som_overlay(&orig, &slots).expect("som overlay encode");
        assert!(jpeg.len() <= MAX_VLM_JPEG_BYTES);
        // Original HD source must stay pure white.
        assert_eq!(orig.to_rgb8().get_pixel(180, 240).0, orig_px_before);

        let decoded = image::load_from_memory(&jpeg)
            .expect("decode jpeg")
            .to_rgb8();
        assert!(decoded.width().max(decoded.height()) <= DEFAULT_VLM_MAX_LONG_EDGE);
        // Fig border near top-left (10%, 10%) must be tinted blue-ish, not pure white.
        let (fx, fy, _, _) = slots[0]
            .snapped_bbox
            .to_pixel_rect(decoded.width(), decoded.height());
        let fig_px = decoded.get_pixel(fx, fy);
        assert!(
            fig_px[2] > fig_px[0] + 60,
            "expected cyan/blue box pixel, got {fig_px:?}"
        );

        // Table border near (10%, 55%) must be tinted amber/orange, not pure white.
        let (tx, ty, _, _) = slots[1]
            .snapped_bbox
            .to_pixel_rect(decoded.width(), decoded.height());
        let tbl_px = decoded.get_pixel(tx, ty);
        assert!(
            tbl_px[0] > tbl_px[2] + 60,
            "expected amber box pixel, got {tbl_px:?}"
        );
    }

    #[test]
    fn split_page_tiles_use_55pct_overlap() {
        let img = white_page(1000, 2000);
        let (top, bot) = split_page_tiles(&img, false);
        assert_eq!(top.height(), 1100);
        assert_eq!(bot.height(), 1100);
        let (left, right) = split_page_tiles(&img, true);
        assert_eq!(left.width(), 550);
        assert_eq!(right.width(), 550);
    }

    #[test]
    fn parse_and_lower_cjk_ruby_latex_and_slots() {
        let raw = r#"Here is the JSON:
```json
{
  "schema_version": "1.0",
  "blocks": [
    {"type": "heading", "level": 2, "content": ["제1장 ", {"b": "하이브리드"}]},
    {"type": "paragraph", "content": [
      "예시 ",
      {"ruby": [{"base": "漢", "rt": "かん"}, {"base": "字", "rt": "じ"}]},
      " ",
      {"tcy": "24"},
      " ",
      {"em_dot": "핵심"},
      {"ref": "fn_1", "label": "1)"},
      " inline {{FIGURE:fig_3}} ok."
    ]},
    {"type": "equation", "slot": "eq_1", "label": "(1)", "latex": "\frac{\alpha}{\beta} + \theta"},
    {"type": "figure", "slot": "fig_1", "alt": "Arch chart", "caption": ["그림 1"], "status": "keep"},
    {"type": "table", "slot": "tbl_1", "caption": ["표 1"], "headers": [{"cells": [{"content": ["A"]}]}], "rows": [{"cells": [{"content": ["1"]}]}]},
    {"type": "footnote", "id": "fn_1", "label": "1)", "content": ["각주 내용."]},
  ],
  "slot_accounting": [
    {"slot": "fig_2", "action": "discarded", "reason": "decorative_rule"}
  ],
  "dropped_elements": [{"kind": "page_number", "text_preview": "12", "reason": "folio"}],
  "continues_prev_page": false,
  "continues_next_page": true,
  "is_chapter_break": true,
  "printed_folio": "12"
}
```"#;

        let tx = parse_transcription_json(raw)
            .expect("should repair latex backslashes & trailing comma");
        assert!(tx.continues_next_page);
        assert!(tx.is_chapter_break);

        let expected = vec![
            make_region("fig_1", RegionKind::Figure, [0.1, 0.3, 0.1, 0.9]),
            make_region("fig_2", RegionKind::Figure, [0.32, 0.35, 0.1, 0.9]),
            make_region("fig_3", RegionKind::Figure, [0.4, 0.45, 0.1, 0.2]),
            make_region("tbl_1", RegionKind::Table, [0.5, 0.7, 0.1, 0.9]),
            make_region("eq_1", RegionKind::Formula, [0.75, 0.85, 0.2, 0.8]),
        ];
        let mut assets = HashMap::new();
        assets.insert("fig_1".into(), "asset-fig-1".into());
        assets.insert("fig_3".into(), "asset-fig-3".into());
        assets.insert("tbl_1".into(), "asset-tbl-1".into());
        assets.insert("eq_1".into(), "asset-eq-1".into());

        let draft = lower_to_page_draft(
            tx,
            12,
            PageRoute::VlmAnchored,
            AnchorTrust::High,
            &expected,
            &assets,
        )
        .expect("lowering should succeed");
        assert_eq!(draft.blocks.len(), 6);
        assert_eq!(draft.slot_accounting.len(), 5);
        // Zero surviving {{FIGURE:...}} tokens anywhere!
        for blk in &draft.blocks {
            assert!(!blk.plain_text().contains("{{FIGURE:"));
        }
        // Check LaTeX command survived intact.
        match &draft.blocks[2] {
            Block::Equation {
                latex,
                fallback_asset_id,
                ..
            } => {
                assert!(latex.contains("\\frac"), "latex={latex}");
                assert!(latex.contains("\\theta"), "latex={latex}");
                assert_eq!(fallback_asset_id.as_deref(), Some("asset-eq-1"));
            }
            other => panic!("expected Equation, got {other:?}"),
        }
        // Check Ruby, Tcy, EmDot, NoteRef, InlineFigure lowered accurately.
        match &draft.blocks[1] {
            Block::Paragraph { content, .. } => {
                assert!(
                    content
                        .iter()
                        .any(|i| matches!(i, Inline::Ruby { segments, .. } if segments.len() == 2))
                );
                assert!(
                    content
                        .iter()
                        .any(|i| matches!(i, Inline::Tcy { text } if text == "24"))
                );
                assert!(
                    content
                        .iter()
                        .any(|i| matches!(i, Inline::EmDot { text } if text == "핵심"))
                );
                assert!(content.iter().any(
                    |i| matches!(i, Inline::NoteRef { note_id, .. } if note_id == "p0012_fn_1")
                ));
                assert!(content.iter().any(|i| matches!(i, Inline::InlineFigure { asset_id, .. } if asset_id == "asset-fig-3")));
            }
            other => panic!("expected Paragraph, got {other:?}"),
        }
        // Check discarded slot accounted cleanly.
        assert!(draft.slot_accounting.iter().any(
            |s| s.slot_id == "fig_2" && matches!(s.disposition, SlotDisposition::Discarded(_))
        ));
    }

    #[test]
    fn lower_rejects_missing_expected_slot() {
        let tx = parse_transcription_json(r#"{"blocks":[{"type":"paragraph","content":["hi"]}]}"#)
            .expect("parse");
        let expected = vec![make_region(
            "fig_9",
            RegionKind::Figure,
            [0.1, 0.4, 0.1, 0.9],
        )];
        let err = lower_to_page_draft(
            tx,
            1,
            PageRoute::VlmImageOnly,
            AnchorTrust::None,
            &expected,
            &HashMap::new(),
        )
        .expect_err("must fail on missing fig_9");
        assert!(matches!(err, AppError::SlotViolation { missing, .. } if missing == vec!["fig_9"]));
    }

    #[test]
    fn untrusted_200_and_repetition_loop_guards() {
        let cfg = VisionConfig::default();
        let len_body = r#"{
            "model":"muse-ember-1.1",
            "choices":[{"finish_reason":"length","message":{"content":""}}],
            "usage":{"prompt_tokens":1000,"completion_tokens":4096,"completion_tokens_details":{"reasoning_tokens":4096}}
        }"#;
        let err = parse_chat_completion_response(
            len_body,
            &cfg,
            "vlm_primary",
            Some("low".into()),
            Vec::new(),
        )
        .expect_err("length finish_reason must fail");
        assert!(matches!(
            err,
            AppError::TokenBudgetExhausted {
                reasoning_tokens: Some(4096),
                completion_tokens: 4096,
                billed_cost: Some(_),
            }
        ));
        let billed = err.billed_cost().expect("length failure must carry billed cost");
        assert_eq!(billed.input_tokens, 1000);
        assert_eq!(billed.output_tokens, 4096);
        assert!(billed.estimated_usd > 0.0);

        // Repetition loop HTTP 200 must also carry billed cost!
        let rep_content = "이것은 무한 반복되는 문장입니다. ".repeat(5);
        let rep_body = serde_json::json!({
            "model": "muse-ember-1.1",
            "choices": [{"finish_reason": "stop", "message": {"content": rep_content}}],
            "usage": {"prompt_tokens": 2000, "completion_tokens": 500}
        })
        .to_string();
        let rep_err = parse_chat_completion_response(&rep_body, &cfg, "vlm_primary", None, vec![])
            .expect_err("repetition loop must fail");
        assert!(matches!(
            rep_err,
            AppError::VlmInvalidOutput { ref kind, billed_cost: Some(_), .. } if kind == "repetition_loop"
        ));
        assert_eq!(rep_err.billed_cost().unwrap().input_tokens, 2000);
        assert!(rep_err.billed_cost().unwrap().estimated_usd > 0.0);

        // Invalid JSON HTTP 200 must also carry billed cost!
        let bad_json_body = r#"{
            "model":"muse-ember-1.1",
            "choices":[{"finish_reason":"stop","message":{"content":"not valid json at all {{{"}}],
            "usage":{"prompt_tokens":1500,"completion_tokens":200}
        }"#;
        let json_err =
            parse_chat_completion_response(bad_json_body, &cfg, "vlm_primary", None, vec![])
                .expect_err("invalid json must fail");
        assert!(matches!(
            json_err,
            AppError::VlmInvalidOutput { ref kind, billed_cost: Some(_), .. } if kind == "invalid_json"
        ));
        assert_eq!(json_err.billed_cost().unwrap().output_tokens, 200);
        assert!(json_err.billed_cost().unwrap().estimated_usd > 0.0);

        let loop_text = "이것은 무한 반복되는 문장입니다. ".repeat(5);
        assert!(detect_repetition_loop(&loop_text));
        let loop_exact_24 = "Repeated looping phrase! ".repeat(3);
        assert!(detect_repetition_loop(&loop_exact_24));
        assert!(!detect_repetition_loop(
            "일반적인 한국어 문단입니다. 서로 다른 문장으로 구성됩니다."
        ));
        // Repeated JSON schema keys across distinct paragraphs must NOT false-positive.
        let json_many_paras = r#"{"blocks":[{"type":"paragraph","content":["첫째 문단입니다."]},{"type":"paragraph","content":["둘째 문단입니다."]},{"type":"paragraph","content":["셋째 문단입니다."]},{"type":"paragraph","content":["넷째 문단입니다."]}]}"#;
        assert!(!detect_repetition_loop(json_many_paras));

        let ok_body = r#"{
            "model":"muse-ember-1.1",
            "choices":[{"finish_reason":"stop","message":{"content":"{\"blocks\":[{\"type\":\"paragraph\",\"content\":[\"정상\"]}]}"}}],
            "usage":{"prompt_tokens":1200,"completion_tokens":300,"prompt_tokens_details":{"cached_tokens":900},"completion_tokens_details":{"reasoning_tokens":80}}
        }"#;
        let ok = parse_chat_completion_response(
            ok_body,
            &cfg,
            "vlm_primary",
            Some("low".into()),
            Vec::new(),
        )
        .expect("valid stop response");
        assert_eq!(ok.cost.cached_tokens, 900);
        assert_eq!(ok.cost.reasoning_tokens, 80);
        assert_eq!(ok.transcription.blocks.len(), 1);
    }

    #[tokio::test]
    async fn recovery_rung1_bumps_tokens_and_flips_anchor() {
        let primary_cfg = VisionConfig {
            max_tokens: 4096,
            max_tokens_ceiling: 16384,
            reasoning_effort: Some("medium".into()),
            ..Default::default()
        };
        let ok_json = r#"{"blocks":[{"type":"paragraph","content":["복구 성공"]}]}"#;
        let provider = ReplayVlmProvider::new("m").with_sequence(
            2,
            vec![
                ReplayVlmStep::TokenBudgetExhausted {
                    reasoning_tokens: Some(4096),
                    completion_tokens: 4096,
                    input_tokens: 1000,
                    estimated_usd: 0.0026,
                },
                ReplayVlmStep::Ok {
                    raw_content: ok_json.into(),
                    finish_reason: "stop".into(),
                    input_tokens: 1000,
                    output_tokens: 300,
                    reasoning_tokens: 90,
                    cached_tokens: 500,
                },
            ],
        );

        let img = white_page(800, 1200);
        let plan = make_plan(2, AnchorTrust::Partial, ColumnLayout::Single, Vec::new());
        let signals = make_signals(2, "anchor text");
        let assets = HashMap::new();
        let out = transcribe_with_recovery(
            RecoveryContext {
                primary: &provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 2,
                page_img: &img,
                plan: &plan,
                signals: &signals,
                asset_map: &assets,
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: None,
            },
        )
        .await
        .expect("rung 1 should recover");

        assert_eq!(out.rung_used, RecoveryRung::Rung1BudgetOrFlip);
        let reqs = provider.recorded_requests();
        assert_eq!(reqs.len(), 2);
        assert!(reqs[0].anchor_text.is_some());
        assert!(
            reqs[1].anchor_text.is_none(),
            "Rung 1 must flip to image-only"
        );
        assert_eq!(reqs[1].max_tokens, 14_336);
        assert_eq!(reqs[1].reasoning_effort.as_deref(), Some("low"));
        assert!(reqs[0].max_tokens >= 6144);
    }

    #[tokio::test]
    async fn recovery_rung2_splits_and_dedups_overlap() {
        let primary_cfg = VisionConfig::default();
        let tile_top = r#"{"blocks":[
            {"type":"paragraph","content":["첫 번째 문단입니다."]},
            {"type":"paragraph","content":["겹치는 경계 문단입니다. 아주 긴 문장."]}
        ]}"#;
        let tile_bot = r#"{"blocks":[
            {"type":"paragraph","content":["겹치는 경계 문단입니다. 아주 긴 문장."]},
            {"type":"paragraph","content":["마지막 문단입니다."]}
        ]}"#;
        let provider = ReplayVlmProvider::new("m")
            .with_sequence(
                5,
                vec![
                    ReplayVlmStep::TokenBudgetExhausted {
                        reasoning_tokens: Some(6144),
                        completion_tokens: 6144,
                        input_tokens: 0,
                        estimated_usd: 0.0,
                    },
                    ReplayVlmStep::TokenBudgetExhausted {
                        reasoning_tokens: Some(12288),
                        completion_tokens: 12288,
                        input_tokens: 0,
                        estimated_usd: 0.0,
                    },
                ],
            )
            .with_tile(5, "top_55pct", tile_top)
            .with_tile(5, "bottom_55pct", tile_bot);

        let img = white_page(800, 1200);
        let plan = make_plan(5, AnchorTrust::None, ColumnLayout::Single, Vec::new());
        let signals = make_signals(5, "");
        let assets = HashMap::new();
        let out = transcribe_with_recovery(
            RecoveryContext {
                primary: &provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 5,
                page_img: &img,
                plan: &plan,
                signals: &signals,
                asset_map: &assets,
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: None,
            },
        )
        .await
        .expect("rung 2 split & stitch should recover");

        assert_eq!(out.rung_used, RecoveryRung::Rung2SplitStitch);
        assert_eq!(
            out.draft.blocks.len(),
            3,
            "overlap paragraph must be deduped"
        );
    }

    #[tokio::test]
    async fn recovery_rung3_native_and_rung4_raster_fallback() {
        let primary_cfg = VisionConfig::default();
        let fail_provider = ReplayVlmProvider::new("m");
        let img = white_page(800, 1200);
        let assets = HashMap::new();

        // High anchor_trust -> Rung 3 Native Fallback
        let plan_hi = make_plan(7, AnchorTrust::High, ColumnLayout::Single, Vec::new());
        let sig_hi = make_signals(7, "깨끗한 원문 텍스트\n\n두 번째 문단");
        let out_nat = transcribe_with_recovery(
            RecoveryContext {
                primary: &fail_provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 7,
                page_img: &img,
                plan: &plan_hi,
                signals: &sig_hi,
                asset_map: &assets,
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: None,
            },
        )
        .await
        .expect("native fallback");
        assert_eq!(out_nat.rung_used, RecoveryRung::Rung3NativeFallback);
        assert_eq!(
            out_nat.draft.degraded,
            Some(DegradedReason::VlmLengthExhausted)
        );
        assert_eq!(out_nat.draft.blocks.len(), 2);

        // No anchor_trust -> Rung 4 Lossless Raster Fallback
        let plan_none = make_plan(
            8,
            AnchorTrust::None,
            ColumnLayout::Single,
            vec![make_region(
                "fig_1",
                RegionKind::Figure,
                [0.1, 0.5, 0.1, 0.9],
            )],
        );
        let sig_none = make_signals(8, "");
        let out_ras = transcribe_with_recovery(
            RecoveryContext {
                primary: &fail_provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 8,
                page_img: &img,
                plan: &plan_none,
                signals: &sig_none,
                asset_map: &assets,
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: Some("asset-full-p8".into()),
            },
        )
        .await
        .expect("raster fallback");
        assert_eq!(out_ras.rung_used, RecoveryRung::Rung4RasterFallback);
        assert_eq!(out_ras.draft.degraded, Some(DegradedReason::RasterFallback));
        assert!(
            matches!(&out_ras.draft.blocks[0], Block::Figure { asset_id, .. } if asset_id == "asset-full-p8")
        );
        assert!(
            out_ras
                .draft
                .slot_accounting
                .iter()
                .any(|s| s.slot_id == "fig_1")
        );
    }

    #[tokio::test]
    async fn recovery_fails_fast_on_401_auth_error() {
        let primary_cfg = VisionConfig::default();
        let provider = ReplayVlmProvider::new("m").with_sequence(
            1,
            vec![ReplayVlmStep::NonRetryable {
                status: 401,
                message: "invalid api key".into(),
            }],
        );
        let img = white_page(800, 1200);
        let plan = make_plan(1, AnchorTrust::None, ColumnLayout::Single, Vec::new());
        let signals = make_signals(1, "");
        let err = transcribe_with_recovery(
            RecoveryContext {
                primary: &provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 1,
                page_img: &img,
                plan: &plan,
                signals: &signals,
                asset_map: &HashMap::new(),
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: None,
            },
        )
        .await
        .err()
        .expect("401 must propagate immediately");
        assert!(matches!(err, AppError::NonRetryable { status: 401, .. }));
    }

    #[test]
    fn lower_preserves_plan_vertical_rl_and_prompt_avoids_1_paren_bias() {
        let prompt = system_prompt_v1();
        assert!(
            !prompt.contains(r#""label":"1)""#),
            "system prompt must not bias footnote labels toward 1)"
        );

        let raw = r#"{"blocks":[{"type":"paragraph","content":["縦書き本文"]}]}"#;
        let tx = parse_transcription_json(raw).expect("parse");
        let draft = lower_to_page_draft_with_origin_and_dir(
            tx,
            1,
            PageRoute::VlmImageOnly,
            AnchorTrust::None,
            unspine_core::OriginTier::VlmPrimary,
            WritingDirection::VerticalRl,
            &[],
            &HashMap::new(),
        )
        .expect("lower");
        assert_eq!(draft.writing_direction, WritingDirection::VerticalRl);
    }

    #[tokio::test]
    async fn recovery_short_circuits_timeout_and_503_without_amplification() {
        for err_step in [
            ReplayVlmStep::Transient {
                message: "VLM HTTP request failed: operation timed out".into(),
            },
            ReplayVlmStep::Transient {
                message: "HTTP 503: upstream unavailable".into(),
            },
        ] {
            let primary_cfg = VisionConfig::default();
            let provider = ReplayVlmProvider::new("m").with_sequence(1, vec![err_step]);
            let img = white_page(800, 1200);
            let plan = make_plan(1, AnchorTrust::None, ColumnLayout::Single, Vec::new());
            let signals = make_signals(1, "");
            let out = transcribe_with_recovery(
                RecoveryContext {
                    primary: &provider,
                    supervisor: None,
                    primary_cfg: &primary_cfg,
                    supervisor_cfg: None,
                    max_cost_usd: 5.0,
                    spent_usd: 0.0,
                },
                RecoveryInput {
                    page_num: 1,
                    page_img: &img,
                    plan: &plan,
                    signals: &signals,
                    asset_map: &HashMap::new(),
                    prev_tail: None,
                    open_thead_hint: None,
                    full_page_raster_asset_id: None,
                },
            )
            .await
            .expect("must fall back cleanly");
            assert_eq!(out.rung_used, RecoveryRung::Rung4RasterFallback);
            assert_eq!(
                provider.recorded_requests().len(),
                1,
                "must not retry Rung 1/2 tiles after timeout or 503"
            );
        }
    }

    #[test]
    fn reconcile_special_cjk_restores_ivs_and_jis_compat_only_in_context() {
        let anchor = "葛\u{E0101}飾区の鶴見\u{FA2D}町を歩く";
        let raw = r#"{"blocks":[{"type":"paragraph","content":["葛飾区の鶴見鶴町を歩く。葛の葉と鶴の声。"]}]}"#;
        let tx = parse_transcription_json(raw).expect("parse");
        let mut draft = lower_to_page_draft_with_origin_and_dir(
            tx,
            1,
            PageRoute::VlmAnchored,
            AnchorTrust::High,
            unspine_core::OriginTier::VlmPrimary,
            WritingDirection::LtrHorizontal,
            &[],
            &HashMap::new(),
        )
        .expect("lower");

        reconcile_special_cjk_from_anchor(&mut draft, anchor);
        let text = draft.blocks[0].plain_text();
        assert!(text.contains("葛\u{E0101}飾区"), "got {text}");
        assert!(text.contains("鶴見\u{FA2D}町"), "got {text}");
        // Unrelated occurrences must remain untouched.
        assert!(text.contains("葛の葉"), "got {text}");
        assert!(text.contains("鶴の声"), "got {text}");
        // Leading 鶴 in 鶴見 must not be converted to 鶴.
        assert!(text.contains("の鶴見"), "got {text}");
    }

    #[tokio::test]
    async fn recovery_sanitizes_raw_upstream_url_errors_to_static_reason_codes() {
        let primary_cfg = VisionConfig::default();
        let raw_secret_err =
            "VLM HTTP request failed: https://internal.example.invalid/v1 timeout";
        let provider = ReplayVlmProvider::new("m").with_sequence(
            1,
            vec![ReplayVlmStep::Transient {
                message: raw_secret_err.into(),
            }],
        );
        let img = white_page(800, 1200);
        let plan = make_plan(1, AnchorTrust::None, ColumnLayout::Single, Vec::new());
        let signals = make_signals(1, "");
        let out = transcribe_with_recovery(
            RecoveryContext {
                primary: &provider,
                supervisor: None,
                primary_cfg: &primary_cfg,
                supervisor_cfg: None,
                max_cost_usd: 5.0,
                spent_usd: 0.0,
            },
            RecoveryInput {
                page_num: 1,
                page_img: &img,
                plan: &plan,
                signals: &signals,
                asset_map: &HashMap::new(),
                prev_tail: None,
                open_thead_hint: None,
                full_page_raster_asset_id: None,
            },
        )
        .await
        .expect("must fall back cleanly");

        let reason = out.repair_reason_code();
        assert_eq!(reason, "upstream_timeout");
        assert!(!reason.contains("http"));
        assert!(!reason.contains("internal.example.invalid"));
        for attempt in &out.attempts {
            assert!(
                !attempt.contains("http") && !attempt.contains("internal.example.invalid"),
                "attempts must not leak URLs: {attempt}"
            );
        }
    }
}
