//! Multi-tier verification engine (Tier 0 deterministic, Tier 1 Decisions, Tier 2 repair/HITL, Tier 3 book audit, E4 digital fusion).

pub mod book_audit;
pub mod fusion;
pub mod hitl;
pub mod tier0;
pub mod tier1;

pub use book_audit::run_tier3_book_audit;
pub use fusion::{
    DiffOp, FusionBlockEdit, FusionMode, PageFusionOutcome, TextLayerTrustGate,
    evaluate_text_layer_trust, fuse_vlm_draft_with_digital_spans, myers_diff,
};
pub use hitl::{
    apply_automated_patch, apply_review_action_to_draft, build_review_items,
    build_review_items_for_spread, ensure_not_human_locked, validate_resolution,
};
pub use tier0::{
    collect_all_draft_text, compute_proxy_score, detect_mid_word_splice_warning, draft_plain_text,
    extract_critical_tokens, find_dangling_placeholders, has_composable_nfd, run_tier0_checks,
};
pub use tier1::{
    CropHaloJudgment, Tier1Judge, Tier1Judgment, is_tier1_routing_only_check, run_tier1_verify,
};

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use unspine_core::{
        AnchorTrust, AppError, AssetEntry, BboxPrecision, Block, BookIr, BookMetadata, Chapter,
        DarkModeHint, DegradedPage, DegradedReason, DroppedElement, EpubCheckStatus,
        FigurePlacement, HitlMode, Inline, LangTag, NormBox, NoteKind, OriginTier, PageDraft,
        PageRoute, PageSignals, PageTextHealth, PageTransform, PageVerifyState, PageVerifySummary,
        RegionBox, RegionKind, ReviewAction, ReviewActionKind, ReviewSeverity, SlotDisposition,
        SlotLedgerEntry, TierCostBreakdown, WritingDirection,
    };

    fn base_signals(text: &str, lang: LangTag) -> PageSignals {
        PageSignals {
            page_num: 1,
            transform: PageTransform {
                page_index: 0,
                source_pdf_page: 1,
                spread_half: None,
                width_pt: 595.0,
                height_pt: 842.0,
                rotation_deg: 0,
                deskew_deg: 0.0,
            },
            spans: vec![],
            sanitized_text: text.to_string(),
            text_health: PageTextHealth {
                char_count: text.chars().count(),
                ..Default::default()
            },
            images: vec![],
            vectors: vec![],
            image_coverage_pct: 0.0,
            detected_lang: lang,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    fn base_draft(text: &str) -> PageDraft {
        PageDraft {
            page_num: 1,
            revision: 1,
            route: PageRoute::VlmAnchored,
            anchor_trust: AnchorTrust::High,
            verify_state: PageVerifyState::Provisional,
            human_locked: false,
            writing_direction: WritingDirection::LtrHorizontal,
            printed_folio: Some("1".into()),
            is_chapter_break: false,
            continues_prev_page: false,
            continues_next_page: false,
            blocks: vec![Block::Paragraph {
                id: "p1_b1".into(),
                content: vec![Inline::Text {
                    text: text.to_string(),
                }],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            }],
            slot_accounting: vec![],
            dropped_elements: vec![],
            anchor_discrepancies: vec![],
            uncertainty_flags: vec![],
            degraded: None,
        }
    }

    fn fig_region(id: &str) -> RegionBox {
        RegionBox {
            id: id.into(),
            kind: RegionKind::Figure,
            raw_bbox: None,
            snapped_bbox: NormBox {
                top: 0.2,
                bottom: 0.5,
                left: 0.1,
                right: 0.9,
            },
            caption_bbox: None,
            precision: BboxPrecision::Snapped,
            reading_order: 1,
            confidence: 0.9,
            source: unspine_core::BoxSource::LiquidBox,
            anomalies: vec![],
        }
    }

    fn find_check<'a>(
        checks: &'a [unspine_core::VerifyCheck],
        name: &str,
    ) -> &'a unspine_core::VerifyCheck {
        checks
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("missing check {name}"))
    }

    #[test]
    fn tier0_catches_silent_digit_mutation() {
        let signals = base_signals("2026년 성장률은 12.5%이며 매출은 1,240원이다.", LangTag::Ko);
        let draft = base_draft("2026년 성장률은 125%이며 매출은 1240원이다.");
        let checks = run_tier0_checks(&draft, &signals, &[]);
        let crit = find_check(&checks, "crit_tok_f1");
        assert!(!crit.passed, "12.5% -> 125% must fail crit_tok_f1");
        assert!(crit.detail.contains("12.5%"));
        assert!(crit.detail.contains("125%"));

        // Exact normalized match passes (1,240 == 1240).
        let clean = base_draft("2026년 성장률은 12.5%이며 매출은 1240원이다.");
        let clean_checks = run_tier0_checks(&clean, &signals, &[]);
        assert!(find_check(&clean_checks, "crit_tok_f1").passed);

        // AnchorTrust::None honestly skips parity check.
        let mut scan_draft = base_draft("2026년 성장률은 125%이다.");
        scan_draft.anchor_trust = AnchorTrust::None;
        let scan_checks = run_tier0_checks(&scan_draft, &signals, &[]);
        let skip = find_check(&scan_checks, "crit_tok_f1");
        assert!(skip.passed && skip.score.is_none());
    }

    #[test]
    fn tier0_nfc_mojibake_preserves_old_hangul_and_ivs() {
        // Composable NFD Hangul must fail.
        let nfd = "\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}";
        let signals = base_signals("한글", LangTag::Ko);
        let checks_nfd = run_tier0_checks(&base_draft(nfd), &signals, &[]);
        assert!(!find_check(&checks_nfd, "unicode_nfc_and_mojibake").passed);

        // U+FFFD, Kangxi radical, and PUA must fail.
        for bad in ["깨진\u{FFFD}글자", "⼀", "bad\u{E001}pua"] {
            let checks = run_tier0_checks(&base_draft(bad), &signals, &[]);
            assert!(
                !find_check(&checks, "unicode_nfc_and_mojibake").passed,
                "expected failure for {bad:?}"
            );
        }

        // Valid Old Hangul (non-composable modern NFC) and IVS (U+E0100) must pass.
        let old_and_ivs = "나랏\u{1113}\u{119E} 葛\u{E0100} 정상 텍스트";
        let checks_ok = run_tier0_checks(&base_draft(old_and_ivs), &signals, &[]);
        let enc = find_check(&checks_ok, "unicode_nfc_and_mojibake");
        assert!(enc.passed, "unexpected failure: {}", enc.detail);
        assert!(enc.detail.contains("old_hangul_preserved=2"));
        assert!(enc.detail.contains("ivs_preserved=1"));
    }

    #[test]
    fn tier0_catches_tc_sc_drift() {
        let signals = base_signals("這是一個關於國家經濟發展的學術問題", LangTag::ZhHant);
        let drifted = base_draft("这是一个關於國家經濟發展的學術問題");
        let checks = run_tier0_checks(&drifted, &signals, &[]);
        assert!(!find_check(&checks, "tc_sc_drift").passed);

        let clean = base_draft("這是一個關於國家經濟發展的學術問題");
        let checks_ok = run_tier0_checks(&clean, &signals, &[]);
        assert!(find_check(&checks_ok, "tc_sc_drift").passed);
    }

    #[test]
    fn tier0_catches_dangling_placeholder_missing_slot_and_unverified_drop() {
        let signals = base_signals("본문 설명입니다.", LangTag::Ko);
        let mut draft = base_draft("그림 참조 {{FIGURE:fig_1}} 본문 설명입니다.");
        draft.dropped_elements.push(DroppedElement {
            kind: "body_note".into(),
            text_preview: "실수로 삭제된 본문".into(),
            reason: "looks noisy".into(),
            bbox: None,
        });
        let expected = vec![fig_region("fig_1")];
        let checks = run_tier0_checks(&draft, &signals, &expected);
        let slot = find_check(&checks, "slot_accounting_bijection");
        assert!(!slot.passed);
        assert!(slot.detail.contains("missing_slots"));
        assert!(slot.detail.contains("{{FIGURE:fig_1}}"));
        assert!(slot.detail.contains("unverified_dropped_elements"));

        // Hard invariant failure caps proxy score <= 75.
        assert!(compute_proxy_score(&checks) <= 75.0);
    }

    #[test]
    fn tier0_verifies_header_footer_and_page_number_drops_without_bbox() {
        use unspine_core::{RawTextSpan, SpanTrust};

        let mut signals = base_signals(
            "2026 기술 보고서\n핵심 성과 지표는 94.2%이다.\nPage 1 / 2",
            LangTag::Ko,
        );
        signals.spans = vec![
            RawTextSpan {
                text: "2026 기술 보고서".into(),
                bbox: NormBox {
                    top: 0.03,
                    bottom: 0.07,
                    left: 0.1,
                    right: 0.6,
                },
                font_name: "NotoSans".into(),
                size_pt: 8.5,
                weight_est: 400,
                is_italic: false,
                is_mono: false,
                angle_deg: 0.0,
                tr_mode: 0,
                fill_alpha: 1.0,
                is_occluded: false,
                trust: SpanTrust::Clean,
            },
            RawTextSpan {
                text: "핵심 성과 지표는 94.2%이다.".into(),
                bbox: NormBox {
                    top: 0.40,
                    bottom: 0.45,
                    left: 0.1,
                    right: 0.8,
                },
                font_name: "NotoSans".into(),
                size_pt: 11.0,
                weight_est: 400,
                is_italic: false,
                is_mono: false,
                angle_deg: 0.0,
                tr_mode: 0,
                fill_alpha: 1.0,
                is_occluded: false,
                trust: SpanTrust::Clean,
            },
            RawTextSpan {
                text: "1 / 2".into(),
                bbox: NormBox {
                    top: 0.92,
                    bottom: 0.96,
                    left: 0.45,
                    right: 0.55,
                },
                font_name: "NotoSans".into(),
                size_pt: 8.5,
                weight_est: 400,
                is_italic: false,
                is_mono: false,
                angle_deg: 0.0,
                tr_mode: 0,
                fill_alpha: 1.0,
                is_occluded: false,
                trust: SpanTrust::Clean,
            },
        ];

        let mut draft = base_draft("핵심 성과 지표는 94.2%이다.");
        draft.dropped_elements = vec![
            DroppedElement {
                kind: "running_header".into(),
                text_preview: "2026 기술 보고서".into(),
                reason: "repeating header".into(),
                bbox: None,
            },
            DroppedElement {
                kind: "page_number".into(),
                text_preview: "Page 1 / 2".into(),
                reason: "folio".into(),
                bbox: None,
            },
        ];
        let checks = run_tier0_checks(&draft, &signals, &[]);
        assert!(
            find_check(&checks, "slot_accounting_bijection").passed,
            "header/footer/page_number without bbox matching edges/pattern should verify: {:?}",
            find_check(&checks, "slot_accounting_bijection")
        );
        assert!(
            find_check(&checks, "crit_tok_f1").passed,
            "dropped header year and page numbers must be subtracted from native tokens: {:?}",
            find_check(&checks, "crit_tok_f1")
        );

        // Spoofed body paragraph labeled running_header (not in top/bottom 12% and not a page number) MUST fail.
        let mut spoofed = base_draft("다른 내용");
        spoofed.dropped_elements = vec![DroppedElement {
            kind: "running_header".into(),
            text_preview: "핵심 성과 지표는 94.2%이다.".into(),
            reason: "header".into(),
            bbox: None,
        }];
        let spoof_checks = run_tier0_checks(&spoofed, &signals, &[]);
        assert!(!find_check(&spoof_checks, "slot_accounting_bijection").passed);
        assert!(!find_check(&spoof_checks, "crit_tok_f1").passed);

        // Titled page folio footer ("수필 선집 · 1 / 2") matching bottom band must verify,
        // while financial multi-number rows ("₩12,000 / ₩24,000") must stay rejected.
        let mut folio_signals = signals.clone();
        folio_signals.sanitized_text = "핵심 성과 지표는 94.2%이다.\n수필 선집 · 1 / 2".into();
        folio_signals.spans[2].text = "수필 선집 · 1 / 2".into();
        let mut titled = base_draft("핵심 성과 지표는 94.2%이다.");
        titled.dropped_elements = vec![DroppedElement {
            kind: "running_footer".into(),
            text_preview: "수필 선집 · 1 / 2".into(),
            reason: "repeating footer".into(),
            bbox: None,
        }];
        let titled_checks = run_tier0_checks(&titled, &folio_signals, &[]);
        assert!(find_check(&titled_checks, "slot_accounting_bijection").passed);
        assert!(find_check(&titled_checks, "crit_tok_f1").passed);

        let mut fin = base_draft("핵심 성과 지표는 94.2%이다.");
        fin.dropped_elements = vec![DroppedElement {
            kind: "running_footer".into(),
            text_preview: "합계 ₩100 / ₩200".into(),
            reason: "bad".into(),
            bbox: Some(NormBox {
                top: 0.92,
                bottom: 0.96,
                left: 0.1,
                right: 0.9,
            }),
        }];
        let fin_checks = run_tier0_checks(&fin, &folio_signals, &[]);
        assert!(!find_check(&fin_checks, "slot_accounting_bijection").passed);
    }

    #[test]
    fn tier0_footnote_bijection_and_non_empty() {
        let signals = base_signals("Sentence with note.", LangTag::En);
        let mut draft = base_draft("");
        draft.blocks = vec![Block::Paragraph {
            id: "p1".into(),
            content: vec![
                Inline::Text {
                    text: "Sentence with note.".into(),
                },
                Inline::NoteRef {
                    note_id: "fn_1".into(),
                    label: "1".into(),
                    target_href: None,
                },
            ],
            source_page: 1,
            origin: OriginTier::NativeFast,
            human_locked: false,
        }];
        let checks = run_tier0_checks(&draft, &signals, &[]);
        assert!(!find_check(&checks, "footnote_bijection").passed);

        // Adding matching FootnoteDef passes.
        draft.blocks.push(Block::FootnoteDef {
            id: "fn_blk".into(),
            note_id: "fn_1".into(),
            label: "1".into(),
            note_kind: NoteKind::Footnote,
            content: vec![Inline::Text {
                text: "Footnote detail.".into(),
            }],
            source_page: 1,
        });
        assert!(
            find_check(
                &run_tier0_checks(&draft, &signals, &[]),
                "footnote_bijection"
            )
            .passed
        );

        // Empty non-blank page fails without RasterFallback, passes with RasterFallback.
        let mut empty = base_draft("");
        empty.blocks.clear();
        let empty_checks = run_tier0_checks(&empty, &signals, &[]);
        assert!(!find_check(&empty_checks, "non_empty_content").passed);
        assert!(compute_proxy_score(&empty_checks) <= 20.0);

        empty.degraded = Some(DegradedReason::RasterFallback);
        assert!(
            find_check(
                &run_tier0_checks(&empty, &signals, &[]),
                "non_empty_content"
            )
            .passed
        );
    }

    struct MockJudge {
        page: Tier1Judgment,
        crop: CropHaloJudgment,
    }

    #[async_trait]
    impl Tier1Judge for MockJudge {
        async fn judge_page(
            &self,
            _page_img_jpeg: &[u8],
            _summary_json: serde_json::Value,
        ) -> Result<Tier1Judgment, AppError> {
            Ok(self.page.clone())
        }

        async fn judge_crop_halo(
            &self,
            _halo_png: &[u8],
            _slot_id: &str,
        ) -> Result<CropHaloJudgment, AppError> {
            Ok(self.crop.clone())
        }
    }

    fn block_on<F: std::future::Future>(fut: F) -> F::Output {
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let mut fut = std::pin::pin!(fut);
        loop {
            match fut.as_mut().poll(&mut cx) {
                std::task::Poll::Ready(out) => return out,
                std::task::Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    #[test]
    fn tier1_mock_judge_and_crop_halo() {
        let judge = MockJudge {
            page: Tier1Judgment {
                transcription_complete: 0.96,
                reading_order_correct: 0.91,
                header_footer_leaked: 0.05,
                any_unboxed_visual: 0.65, // fails inverted correlation check!
                overall_fidelity: 3.1,    // fails >= 3.2 threshold
                needs_human_review: 0.20,
                review_reason: Some("figure_crop_ambiguous".into()),
            },
            crop: CropHaloJudgment {
                crop_clips_content: 0.72, // fails <= 0.25
                crop_is_decorative: 0.10, // passes <= 0.70
                crop_includes_body_or_caption: 0.40,
            },
        };
        let draft = base_draft("Clean prose.");
        let signals = base_signals("Clean prose.", LangTag::En);
        let halos = vec![("fig_1".to_string(), vec![1u8, 2, 3])];
        let checks = block_on(run_tier1_verify(
            &judge, &draft, &signals, &[0u8; 4], &halos,
        ))
        .expect("mock judge should succeed");

        assert!(find_check(&checks, "transcription_complete").passed);
        assert!(find_check(&checks, "reading_order_correct").passed);
        assert!(find_check(&checks, "header_footer_leaked").passed);
        assert!(!find_check(&checks, "any_unboxed_visual").passed);
        assert!(!find_check(&checks, "overall_fidelity").passed);
        assert!(!find_check(&checks, "crop_clips_content:fig_1").passed);
        assert!(find_check(&checks, "crop_is_decorative:fig_1").passed);
        assert!(!find_check(&checks, "crop_includes_body_or_caption:fig_1").passed);
    }

    #[test]
    fn hitl_critical_blocks_auto_approve_and_enforces_cas_and_human_lock() {
        let signals = base_signals("Rate is 12.5%", LangTag::En);
        let draft_bad = base_draft("Rate is 125% {{FIGURE:fig_1}}");
        let expected = vec![fig_region("fig_1")];
        let checks = run_tier0_checks(&draft_bad, &signals, &expected);
        let items = build_review_items("job_1", &draft_bad, &checks, &expected, HitlMode::Auto);

        assert!(
            !items.is_empty(),
            "Critical items must survive HitlMode::Auto"
        );
        assert_eq!(items[0].severity, ReviewSeverity::Critical);
        assert!(
            !items[0]
                .allowed_actions
                .contains(&ReviewActionKind::AutoApproveRest)
        );

        let err = validate_resolution(
            &items[0],
            &ReviewAction::AutoApproveRest {
                auto_rule_key: items[0].auto_rule_key.clone(),
                min_fidelity_floor: None,
            },
            draft_bad.revision,
        );
        assert!(matches!(
            err,
            Err(AppError::CriticalCannotAutoApprove { .. })
        ));

        // Stale revision CAS guard.
        let stale = validate_resolution(&items[0], &ReviewAction::Approve, draft_bad.revision + 1);
        assert!(matches!(stale, Err(AppError::StaleRevision { .. })));

        // EditText locks draft, sets HumanEdited origin, and bumps revision.
        let mut draft = base_draft("Draft typo");
        let item = &items[0];
        apply_review_action_to_draft(
            &mut draft,
            item,
            &ReviewAction::EditText {
                content: "Human fixed text".into(),
                re_verify_tier0: true,
            },
        )
        .expect("human edit should apply");
        assert!(draft.human_locked);
        assert_eq!(draft.revision, 2);
        assert_eq!(draft.verify_state, PageVerifyState::Reviewed);
        match &draft.blocks[0] {
            Block::Paragraph {
                origin,
                human_locked,
                ..
            } => {
                assert_eq!(*origin, OriginTier::HumanEdited);
                assert!(*human_locked);
            }
            other => panic!("expected paragraph, got {other:?}"),
        }

        // Automated pass CANNOT overwrite human-locked page.
        let auto_err = apply_automated_patch(&mut draft, 2, "p1_b1", "Bot overwrite".into());
        assert!(matches!(auto_err, Err(AppError::HumanLocked { .. })));
    }

    #[test]
    fn hitl_skip_keep_mark_chapter_and_crop_override() {
        let mut draft = base_draft("Body text");
        let region = fig_region("fig_1");
        draft.slot_accounting.push(SlotLedgerEntry {
            slot_id: "fig_1".into(),
            region_id: "fig_1".into(),
            disposition: SlotDisposition::Placed,
            verified_by: "tier0_native".into(),
        });
        let check = unspine_core::VerifyCheck {
            name: "crop_clips_content:fig_1".into(),
            tier: 1,
            passed: false,
            score: Some(0.4),
            threshold: Some(0.75),
            detail: "slot=fig_1".into(),
        };
        let items = build_review_items(
            "job_2",
            &draft,
            &[check],
            &[region],
            HitlMode::AskOnUncertain,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].region_id.as_deref(), Some("fig_1"));
        assert!(items[0].bbox.is_some());

        // CropOverride
        let new_box = NormBox {
            top: 0.15,
            bottom: 0.55,
            left: 0.08,
            right: 0.92,
        };
        apply_review_action_to_draft(
            &mut draft,
            &items[0],
            &ReviewAction::CropOverride {
                bbox: new_box,
                pad_px: Some(8),
            },
        )
        .expect("crop override succeeds");
        assert_eq!(draft.revision, 2);

        // MarkChapterStart
        let mut item2 = items[0].clone();
        item2.expected_revision = draft.revision;
        apply_review_action_to_draft(
            &mut draft,
            &item2,
            &ReviewAction::MarkChapterStart {
                title: "Chapter 1".into(),
                level: 1,
            },
        )
        .expect("mark chapter start succeeds");
        assert!(draft.is_chapter_break);
        assert!(matches!(draft.blocks[0], Block::Heading { level: 1, .. }));

        // KeepAsImage
        let mut item3 = items[0].clone();
        item3.expected_revision = draft.revision;
        apply_review_action_to_draft(
            &mut draft,
            &item3,
            &ReviewAction::KeepAsImage {
                bbox: Some(new_box),
                caption_text: Some("Fig. 1".into()),
                alt_text: Some("Chart".into()),
            },
        )
        .expect("keep as image succeeds");
        assert!(
            draft
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Figure { slot_id, .. } if slot_id == "fig_1"))
        );

        // SkipRegion
        let mut item4 = items[0].clone();
        item4.expected_revision = draft.revision;
        apply_review_action_to_draft(
            &mut draft,
            &item4,
            &ReviewAction::SkipRegion {
                reason: "decorative".into(),
            },
        )
        .expect("skip region succeeds");
        assert!(
            !draft
                .blocks
                .iter()
                .any(|b| matches!(b, Block::Figure { slot_id, .. } if slot_id == "fig_1"))
        );
        assert!(draft.slot_accounting.iter().any(|s| {
            s.slot_id == "fig_1"
                && matches!(&s.disposition, SlotDisposition::Discarded(r) if r == "decorative")
                && s.verified_by == "user_hitl"
        }));

        // Warn item allows AutoApproveRest on unlocked draft, blocks when human_locked.
        let mut unlocked_draft = base_draft("Unreviewed text");
        let warn_check = unspine_core::VerifyCheck {
            name: "crop_clips_content:fig_1".into(),
            tier: 1,
            passed: false,
            score: Some(0.55),
            threshold: Some(0.75),
            detail: "slot=fig_1".into(),
        };
        let warn_items = build_review_items(
            "job_2",
            &unlocked_draft,
            &[warn_check],
            &[fig_region("fig_1")],
            HitlMode::AskOnUncertain,
        );
        let auto_action = ReviewAction::AutoApproveRest {
            auto_rule_key: warn_items[0].auto_rule_key.clone(),
            min_fidelity_floor: Some(0.50),
        };
        apply_review_action_to_draft(&mut unlocked_draft, &warn_items[0], &auto_action)
            .expect("non-critical AutoApproveRest succeeds on unlocked draft");
        assert_eq!(unlocked_draft.verify_state, PageVerifyState::Reviewed);
        assert!(!unlocked_draft.human_locked);

        // Once human_locked, AutoApproveRest is rejected with HumanLocked.
        let mut locked_item = warn_items[0].clone();
        locked_item.expected_revision = draft.revision;
        let locked_err = apply_review_action_to_draft(&mut draft, &locked_item, &auto_action);
        assert!(matches!(locked_err, Err(AppError::HumanLocked { .. })));
    }

    #[test]
    fn tier3_book_audit_catches_orphans_dangling_notes_and_reports_proxy_caveats() {
        let ir = BookIr {
            schema_version: 1,
            metadata: BookMetadata {
                identifier: "urn:uuid:test".into(),
                title: "Test Book".into(),
                subtitle: None,
                authors: vec!["Author".into()],
                language: LangTag::Ko,
                writing_direction: WritingDirection::LtrHorizontal,
                cover_asset_id: None,
                source_filename: "test.pdf".into(),
                source_pages: 2,
                modified_utc: "2026-12-19T00:00:00Z".into(),
            },
            chapters: vec![Chapter {
                id: "ch1".into(),
                title: "Chapter 1".into(),
                language: Some("ko".into()),
                writing_direction: None,
                start_page: 1,
                end_page: 2,
                blocks: vec![
                    Block::Heading {
                        id: "h1".into(),
                        level: 1,
                        content: vec![Inline::Text {
                            text: "Intro".into(),
                        }],
                        source_page: 1,
                        origin: OriginTier::NativeFast,
                    },
                    Block::Heading {
                        id: "h3".into(),
                        level: 3, // skipped H2!
                        content: vec![Inline::Text {
                            text: "Jump".into(),
                        }],
                        source_page: 1,
                        origin: OriginTier::NativeFast,
                    },
                    Block::Paragraph {
                        id: "p1".into(),
                        content: vec![
                            Inline::Text {
                                text: "Dangling {{FIGURE:missing_1}}".into(),
                            },
                            Inline::NoteRef {
                                note_id: "fn_missing".into(),
                                label: "1".into(),
                                target_href: None,
                            },
                        ],
                        source_page: 2,
                        origin: OriginTier::VlmPrimary,
                        human_locked: false,
                    },
                    Block::Figure {
                        id: "f1".into(),
                        slot_id: "fig_1".into(),
                        asset_id: "used_img".into(),
                        alt: "Used".into(),
                        caption: None,
                        placement: FigurePlacement::Block,
                        original_bbox: None,
                        source_page: 2,
                    },
                ],
                footnotes: vec![],
                is_titlepage: false,
            }],
            assets: vec![
                AssetEntry {
                    id: "used_img".into(),
                    filename: "used.png".into(),
                    media_type: "image/png".into(),
                    width_px: 400,
                    height_px: 300,
                    sha256: "aaa".into(),
                    dark_mode_hint: DarkModeHint::NaturalPhoto,
                    source_page: 2,
                    original_bbox: None,
                    storage_path: "assets/used.png".into(),
                },
                AssetEntry {
                    id: "orphan_img".into(),
                    filename: "orphan.png".into(),
                    media_type: "image/png".into(),
                    width_px: 100,
                    height_px: 100,
                    sha256: "bbb".into(),
                    dark_mode_hint: DarkModeHint::NaturalPhoto,
                    source_page: 2,
                    original_bbox: None,
                    storage_path: "assets/orphan.png".into(),
                },
            ],
        };

        let summaries = vec![PageVerifySummary {
            page_num: 1,
            revision: 1,
            state: PageVerifyState::Verified,
            human_locked: false,
            proxy_score: 95.0,
            char_check_basis: "scan_unverified".into(),
            attempts: 1,
            checks: vec![],
            aged_scan_low_contrast: false,
            tc_sc_mixed_warning: false,
            repetition_loop_fallback: false,
            low_text_coverage: false,
            mid_word_splice_warning: false,
        }];
        let report = run_tier3_book_audit(
            "job_audit",
            &ir,
            &summaries,
            vec![DegradedPage {
                page_num: 2,
                reason: DegradedReason::RasterFallback,
                detail: "test".into(),
            }],
            true,
            EpubCheckStatus::SkippedNotInstalled,
            TierCostBreakdown {
                planning_usd: 0.001,
                transcription_usd: 0.02,
                verification_usd: 0.005,
                escalation_usd: 0.0,
                total_usd: 0.0,
            },
        );

        assert!(report.is_proxy_score);
        assert!(!report.slot_ledger_ok);
        assert_eq!(report.orphan_placeholders, 1);
        assert_eq!(report.orphan_assets, 1);
        assert_eq!(report.ground_truth_basis, "scan_unverified");
        assert!(report.structure_proxy_score <= 60.0);
        assert!((report.cost_by_tier_usd.total_usd - 0.026).abs() < 1e-9);
        assert!(
            report
                .caveats
                .iter()
                .any(|c| c.contains("EPUBCheck skipped"))
        );
        assert!(report.caveats.iter().any(|c| c.contains("H1 -> H3")));
        assert!(report.caveats.iter().any(|c| c.contains("fn_missing")));
        assert!(
            report
                .caveats
                .iter()
                .any(|c| c.contains("not ground-truth"))
        );
    }

    #[test]
    fn tier0_refuses_to_launder_currency_or_multi_numeric_drops() {
        let signals = base_signals("합계 금액 ₩12,500 수량 300 450", LangTag::Ko);
        let mut draft = base_draft("본문 요약만 남음");
        draft.dropped_elements = vec![
            DroppedElement {
                kind: "footer".into(),
                text_preview: "₩12,500".into(),
                reason: "misclassified footer".into(),
                bbox: Some(NormBox::from([0.90, 0.96, 0.10, 0.90])),
            },
            DroppedElement {
                kind: "footer".into(),
                text_preview: "300 450".into(),
                reason: "misclassified numeric row".into(),
                bbox: Some(NormBox::from([0.90, 0.96, 0.10, 0.90])),
            },
        ];

        let checks = run_tier0_checks(&draft, &signals, &[]);
        let crit = checks
            .iter()
            .find(|c| c.name == "crit_tok_f1")
            .expect("crit_tok_f1");
        let slot = checks
            .iter()
            .find(|c| c.name == "slot_accounting_bijection")
            .expect("slot_accounting_bijection");
        assert!(
            !crit.passed,
            "currency and multi-numeric drops must not be subtracted"
        );
        assert!(
            !slot.passed,
            "unverified financial drops must fail slot_accounting_bijection"
        );
    }

    #[test]
    fn tier0_skip_blank_passes_non_empty_content() {
        let mut signals = base_signals("", LangTag::En);
        signals.is_blank = false; // e.g., noisy scanned blank sheet
        let mut draft = base_draft("");
        draft.route = PageRoute::SkipBlank;
        draft.anchor_trust = AnchorTrust::None;
        draft.blocks.clear();

        let checks = run_tier0_checks(&draft, &signals, &[]);
        let non_empty = checks
            .iter()
            .find(|c| c.name == "non_empty_content")
            .expect("non_empty_content");
        assert!(non_empty.passed, "SkipBlank must pass non_empty_content");
        assert_eq!(non_empty.score, Some(1.0));
    }

    #[test]
    fn tier0_flags_duplicate_symbolic_footnote_labels_with_orphan_def() {
        let signals = base_signals("alpha beta", LangTag::En);
        let mut draft = base_draft("");
        draft.anchor_trust = AnchorTrust::None;
        draft.blocks = vec![
            Block::Paragraph {
                id: "p1".into(),
                content: vec![
                    Inline::Text {
                        text: "alpha".into(),
                    },
                    Inline::NoteRef {
                        note_id: "fn_1".into(),
                        label: "*".into(),
                        target_href: None,
                    },
                    Inline::Text {
                        text: " beta".into(),
                    },
                    Inline::NoteRef {
                        note_id: "fn_1".into(),
                        label: "†".into(),
                        target_href: None,
                    },
                ],
                source_page: 1,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            },
            Block::FootnoteDef {
                id: "d1".into(),
                note_id: "fn_1".into(),
                label: "*".into(),
                note_kind: NoteKind::Footnote,
                content: vec![Inline::Text {
                    text: "first note".into(),
                }],
                source_page: 1,
            },
            Block::FootnoteDef {
                id: "d2".into(),
                note_id: "fn_2".into(),
                label: "†".into(),
                note_kind: NoteKind::Footnote,
                content: vec![Inline::Text {
                    text: "second note".into(),
                }],
                source_page: 1,
            },
        ];

        let checks = run_tier0_checks(&draft, &signals, &[]);
        let fn_chk = checks
            .iter()
            .find(|c| c.name == "footnote_bijection")
            .expect("footnote_bijection");
        assert!(!fn_chk.passed);
        assert!(fn_chk.detail.contains("duplicate_ref_labels"));
        assert!(fn_chk.detail.contains("orphan_defs"));
    }

    #[test]
    fn book_audit_flags_unused_html_table_fallback_asset_as_orphan() {
        let mk_asset = |id: &str| AssetEntry {
            id: id.into(),
            filename: format!("{id}.png"),
            media_type: "image/png".into(),
            width_px: 400,
            height_px: 200,
            sha256: "deadbeef".into(),
            dark_mode_hint: DarkModeHint::NaturalPhoto,
            source_page: 1,
            original_bbox: None,
            storage_path: format!("images/{id}.png"),
        };

        let make_ir = |render_mode: unspine_core::TableRenderMode| BookIr {
            schema_version: 1,
            metadata: BookMetadata {
                identifier: "urn:uuid:tbl".into(),
                title: "Tbl".into(),
                subtitle: None,
                authors: vec![],
                language: LangTag::En,
                writing_direction: WritingDirection::LtrHorizontal,
                cover_asset_id: None,
                source_filename: "t.pdf".into(),
                source_pages: 1,
                modified_utc: "2026-12-19T00:00:00Z".into(),
            },
            chapters: vec![Chapter {
                id: "ch1".into(),
                title: "Ch1".into(),
                language: Some("en".into()),
                writing_direction: None,
                start_page: 1,
                end_page: 1,
                blocks: vec![Block::Table {
                    id: "t1".into(),
                    caption: None,
                    headers: vec![],
                    rows: vec![],
                    render_mode,
                    fallback_asset_id: Some("a_tbl_1".into()),
                    source_page: 1,
                }],
                footnotes: vec![],
                is_titlepage: false,
            }],
            assets: vec![mk_asset("a_tbl_1")],
        };

        let rep_html = run_tier3_book_audit(
            "j1",
            &make_ir(unspine_core::TableRenderMode::NativeHtml),
            &[],
            vec![],
            true,
            EpubCheckStatus::Passed,
            TierCostBreakdown::default(),
        );
        assert_eq!(rep_html.orphan_assets, 1);

        let rep_fallback = run_tier3_book_audit(
            "j2",
            &make_ir(unspine_core::TableRenderMode::ImageWithAccessibleFallback),
            &[],
            vec![],
            true,
            EpubCheckStatus::Passed,
            TierCostBreakdown::default(),
        );
        assert_eq!(rep_fallback.orphan_assets, 0);
    }

    #[test]
    fn tier0_degraded_raster_fallback_caps_proxy_score_at_50() {
        let signals = base_signals("Some digital text", LangTag::En);
        let mut draft = base_draft("");
        draft.route = PageRoute::FixedLayoutRaster;
        draft.anchor_trust = AnchorTrust::None;
        draft.verify_state = PageVerifyState::FallbackRaster;
        draft.degraded = Some(DegradedReason::RasterFallback);
        draft.blocks = vec![Block::Figure {
            id: "f1".into(),
            slot_id: "raster_p0001".into(),
            asset_id: "raster_p0001".into(),
            alt: "Page 1".into(),
            caption: None,
            placement: unspine_core::FigurePlacement::FullWidth,
            original_bbox: None,
            source_page: 1,
        }];
        draft.slot_accounting = vec![SlotLedgerEntry {
            slot_id: "raster_p0001".into(),
            region_id: "raster_p0001".into(),
            disposition: SlotDisposition::RasterFallback,
            verified_by: "recovery_rung4".into(),
        }];

        let checks = run_tier0_checks(&draft, &signals, &[]);
        assert!(find_check(&checks, "non_empty_content").passed);
        assert!(
            compute_proxy_score(&checks) <= 50.0,
            "degraded FixedLayoutRaster must cap proxy_score <= 50.0"
        );
    }

    #[test]
    fn tier0_tolerates_non_financial_hf_drop_on_rotated_or_empty_spans() {
        let mut signals = base_signals("Running Title", LangTag::En);
        signals.spans.clear();
        let mut draft = base_draft("Body text");
        draft.anchor_trust = AnchorTrust::None;
        draft.dropped_elements.push(DroppedElement {
            kind: "running_header".into(),
            text_preview: "Chapter 2 Overview".into(),
            reason: "header".into(),
            bbox: None,
        });
        draft.dropped_elements.push(DroppedElement {
            kind: "watermark".into(),
            text_preview: "CONFIDENTIAL".into(),
            reason: "stamp".into(),
            bbox: None,
        });
        let checks = run_tier0_checks(&draft, &signals, &[]);
        assert!(
            find_check(&checks, "slot_accounting_bijection").passed,
            "non-financial H/F/watermark drops on empty-span page should not fail slot accounting: {:?}",
            find_check(&checks, "slot_accounting_bijection")
        );
    }

    #[test]
    fn tier0_exempts_bibliographic_journal_hf_on_scans_while_catching_contact_and_financial_drops()
    {
        use unspine_core::ReviewKind;

        let mut scan_signals = base_signals("", LangTag::Ko);
        scan_signals.spans.clear();

        // 1. Legitimate bibliographic journal running headers/footers on scanned pages
        //    MUST pass `slot_accounting_bijection` and emit 0 HITL reviews.
        let mut biblio_draft = base_draft("본문 문단입니다.");
        biblio_draft.anchor_trust = AnchorTrust::None;
        biblio_draft.dropped_elements = vec![
            DroppedElement {
                kind: "running_footer".into(),
                text_preview: "www.phwr.org Vol 18, No 38, 2025".into(),
                reason: "running footer".into(),
                bbox: None,
            },
            DroppedElement {
                kind: "running_header".into(),
                text_preview:
                    "리뷰와 전망 eISSN 2586-0868 https://doi.org/10.56786/PHWR.2025.18.38".into(),
                reason: "running header".into(),
                bbox: None,
            },
            DroppedElement {
                kind: "running_header".into(),
                text_preview: "Journal of Public Health ISSN 1234-5678".into(),
                reason: "running header".into(),
                bbox: None,
            },
            DroppedElement {
                kind: "running_header".into(),
                text_preview: "주간 건강과 질병 제19권 제45호 (2026)".into(),
                reason: "running header".into(),
                bbox: None,
            },
            DroppedElement {
                kind: "running_header".into(),
                text_preview: "2024–2025 Annual Report".into(),
                reason: "year header".into(),
                bbox: None,
            },
        ];
        let biblio_checks = run_tier0_checks(&biblio_draft, &scan_signals, &[]);
        assert!(
            find_check(&biblio_checks, "slot_accounting_bijection").passed,
            "bibliographic journal H/F must not fail slot_accounting_bijection: {:?}",
            find_check(&biblio_checks, "slot_accounting_bijection")
        );
        let biblio_reviews = build_review_items(
            "job_scan",
            &biblio_draft,
            &biblio_checks,
            &[],
            HitlMode::AskOnUncertain,
        );
        assert!(
            biblio_reviews.is_empty(),
            "bibliographic journal H/F must emit 0 HITL reviews, got: {biblio_reviews:?}"
        );

        // 2. Dropping `*Corresponding author` / `Tel:` / `E-mail:` MUST still fail Tier 0
        //    and trigger a Critical review with EditText (NOT "Figure/table slot invariant failed" / CropOverride).
        for contact_preview in [
            "*Corresponding author: 오홍상, Tel: +82-2-870-3240, E-mail: elvis5@snu.ac.kr",
            "*Corresponding author: 홍길동, E-mail: hong@snu.ac.kr",
        ] {
            let mut contact_draft = base_draft("본문 문단입니다.");
            contact_draft.anchor_trust = AnchorTrust::None;
            contact_draft.dropped_elements = vec![DroppedElement {
                kind: "running_footer".into(),
                text_preview: contact_preview.into(),
                reason: "footer".into(),
                bbox: None,
            }];
            let checks = run_tier0_checks(&contact_draft, &scan_signals, &[]);
            let slot_chk = find_check(&checks, "slot_accounting_bijection");
            assert!(
                !slot_chk.passed,
                "contact footer drop must fail slot_accounting_bijection: {contact_preview}"
            );
            let reviews = build_review_items(
                "job_scan",
                &contact_draft,
                &checks,
                &[],
                HitlMode::AskOnUncertain,
            );
            assert_eq!(reviews.len(), 1);
            let rev = &reviews[0];
            assert_eq!(rev.severity, ReviewSeverity::Critical);
            assert_eq!(rev.kind, ReviewKind::Tier0Mismatch);
            assert_eq!(rev.recommended_action, ReviewActionKind::EditText);
            assert!(
                !rev.allowed_actions
                    .contains(&ReviewActionKind::CropOverride),
                "dropped H/F review must not offer CropOverride: {:?}",
                rev.allowed_actions
            );
            assert!(
                !rev.reason_short
                    .contains("Figure/table slot invariant failed"),
                "dropped H/F review must not be mislabeled as figure/table slot violation: {}",
                rev.reason_short
            );
            assert!(
                rev.reason_short
                    .contains("Dropped header/footer may contain substantive text"),
                "unexpected reason_short: {}",
                rev.reason_short
            );
        }

        // 3. Financial / currency / non-bibliographic multi-numeric rows MUST still fail on scans.
        for fin_preview in [
            "매출액 ₩1,234,000 전년비 +12%",
            "www.company.com Revenue $500 $600",
            "Total 300 450",
        ] {
            let mut fin_draft = base_draft("본문 문단입니다.");
            fin_draft.anchor_trust = AnchorTrust::None;
            fin_draft.dropped_elements = vec![DroppedElement {
                kind: "running_footer".into(),
                text_preview: fin_preview.into(),
                reason: "footer".into(),
                bbox: None,
            }];
            let checks = run_tier0_checks(&fin_draft, &scan_signals, &[]);
            assert!(
                !find_check(&checks, "slot_accounting_bijection").passed,
                "financial/multi-numeric drop must stay blocked: {fin_preview}"
            );
        }

        // 4. Genuine missing figure slot STILL uses Figure/table slot wording and CropOverride.
        let mut missing_fig_draft = base_draft("본문 문단입니다.");
        missing_fig_draft.anchor_trust = AnchorTrust::None;
        let expected = vec![fig_region("p0001_fig_01")];
        let fig_checks = run_tier0_checks(&missing_fig_draft, &scan_signals, &expected);
        let fig_reviews = build_review_items(
            "job_scan",
            &missing_fig_draft,
            &fig_checks,
            &expected,
            HitlMode::AskOnUncertain,
        );
        assert_eq!(fig_reviews.len(), 1);
        assert_eq!(
            fig_reviews[0].recommended_action,
            ReviewActionKind::CropOverride
        );
        assert!(
            fig_reviews[0]
                .reason_short
                .contains("Figure/table slot invariant failed")
        );
    }

    #[test]
    fn tier1_consolidates_to_single_highest_severity_card_without_low_conf_cjk_mislabel() {
        use unspine_core::ReviewKind;

        let judge_multi_fail = MockJudge {
            page: Tier1Judgment {
                transcription_complete: 0.359, // Critical (< 0.50)
                reading_order_correct: 0.463,  // Warn (< 0.85)
                header_footer_leaked: 0.05,    // pass
                any_unboxed_visual: 0.05,      // pass
                overall_fidelity: 2.66,        // routing-only fail (< 3.2)
                needs_human_review: 0.512,     // routing-only fail (> 0.45)
                review_reason: Some("reading_order_ambiguous".into()),
            },
            crop: CropHaloJudgment {
                crop_clips_content: 0.05,
                crop_is_decorative: 0.05,
                crop_includes_body_or_caption: 0.05,
            },
        };
        let mut draft = base_draft("정확한 본문입니다.");
        draft.anchor_trust = AnchorTrust::None;
        let mut signals = base_signals("", LangTag::Ko);
        signals.spans.clear();

        let t1_checks = block_on(run_tier1_verify(
            &judge_multi_fail,
            &draft,
            &signals,
            &[0u8; 4],
            &[],
        ))
        .expect("tier1 verify");

        // All 4 failing Tier-1 checks MUST consolidate into exactly 1 highest-severity card.
        let reviews =
            build_review_items("job_t1", &draft, &t1_checks, &[], HitlMode::AskOnUncertain);
        assert_eq!(
            reviews.len(),
            1,
            "Tier-1 failures on one page must consolidate to <= 1 card, got: {reviews:?}"
        );
        let card = &reviews[0];
        assert_eq!(card.severity, ReviewSeverity::Critical);
        assert_ne!(card.kind, ReviewKind::LowConfCjk);
        assert_eq!(card.auto_rule_key, "tier1:incomplete_transcription");
        assert!(
            card.reason_short.contains("reading_order_correct=0.46"),
            "consolidated card should cite secondary failing sub-score: {}",
            card.reason_short
        );
        assert_eq!(
            card.tier_evidence.len(),
            4,
            "consolidated card should retain all failing Tier-1 checks as evidence"
        );

        // When ONLY routing-only checks (`overall_fidelity` + `needs_human_review`) fail,
        // emit 0 standalone cards in AskOnUncertain/Auto, and <= 1 non-LowConfCjk advisory in AlwaysReviewComplex.
        let judge_routing_only = MockJudge {
            page: Tier1Judgment {
                transcription_complete: 0.92,
                reading_order_correct: 0.90,
                header_footer_leaked: 0.05,
                any_unboxed_visual: 0.05,
                overall_fidelity: 3.04,    // fails >= 3.2
                needs_human_review: 0.512, // fails <= 0.45
                review_reason: None,
            },
            crop: CropHaloJudgment {
                crop_clips_content: 0.05,
                crop_is_decorative: 0.05,
                crop_includes_body_or_caption: 0.05,
            },
        };
        let routing_checks = block_on(run_tier1_verify(
            &judge_routing_only,
            &draft,
            &signals,
            &[0u8; 4],
            &[],
        ))
        .expect("tier1 routing-only verify");
        assert!(!find_check(&routing_checks, "overall_fidelity").passed);
        assert!(!find_check(&routing_checks, "needs_human_review").passed);

        assert!(
            build_review_items(
                "job_t1",
                &draft,
                &routing_checks,
                &[],
                HitlMode::AskOnUncertain
            )
            .is_empty(),
            "overall_fidelity + needs_human_review alone must not emit standalone cards in AskOnUncertain"
        );
        assert!(
            build_review_items("job_t1", &draft, &routing_checks, &[], HitlMode::Auto).is_empty(),
            "overall_fidelity + needs_human_review alone must not emit standalone cards in Auto"
        );
        let complex_reviews = build_review_items(
            "job_t1",
            &draft,
            &routing_checks,
            &[],
            HitlMode::AlwaysReviewComplex,
        );
        assert_eq!(complex_reviews.len(), 1);
        assert_eq!(complex_reviews[0].severity, ReviewSeverity::Info);
        assert_ne!(
            complex_reviews[0].kind,
            ReviewKind::LowConfCjk,
            "overall_fidelity must never be mislabeled ReviewKind::LowConfCjk"
        );
    }

    #[test]
    fn callout_title_flows_into_draft_plain_text_and_tier1_excerpt() {
        use std::sync::{Arc, Mutex};
        use unspine_core::CalloutKind;

        struct CapturingJudge {
            captured_excerpt: Arc<Mutex<String>>,
        }

        #[async_trait]
        impl Tier1Judge for CapturingJudge {
            async fn judge_page(
                &self,
                _page_img_jpeg: &[u8],
                summary_json: serde_json::Value,
            ) -> Result<Tier1Judgment, AppError> {
                let excerpt = summary_json["text_excerpt"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                *self.captured_excerpt.lock().unwrap() = excerpt;
                Ok(Tier1Judgment {
                    transcription_complete: 0.98,
                    reading_order_correct: 0.98,
                    header_footer_leaked: 0.01,
                    any_unboxed_visual: 0.01,
                    overall_fidelity: 3.9,
                    needs_human_review: 0.02,
                    review_reason: None,
                })
            }

            async fn judge_crop_halo(
                &self,
                _halo_png: &[u8],
                _slot_id: &str,
            ) -> Result<CropHaloJudgment, AppError> {
                Ok(CropHaloJudgment {
                    crop_clips_content: 0.0,
                    crop_is_decorative: 0.0,
                    crop_includes_body_or_caption: 0.0,
                })
            }
        }

        let mut draft = base_draft("");
        draft.blocks = vec![Block::Callout {
            id: "p2_callout".into(),
            callout_kind: CalloutKind::Note,
            title: Some("핵심요약".into()),
            blocks: vec![Block::Paragraph {
                id: "p2_b1".into(),
                content: vec![Inline::Text {
                    text: "① 해외 유입 감염병 대응 전략".into(),
                }],
                source_page: 2,
                origin: OriginTier::VlmPrimary,
                human_locked: false,
            }],
            source_page: 2,
        }];
        assert!(draft_plain_text(&draft).contains("핵심요약"));

        let captured = Arc::new(Mutex::new(String::new()));
        let judge = CapturingJudge {
            captured_excerpt: Arc::clone(&captured),
        };
        let signals = base_signals("핵심요약 ① 해외 유입 감염병 대응 전략", LangTag::Ko);
        let _ = block_on(run_tier1_verify(&judge, &draft, &signals, &[0u8; 4], &[]))
            .expect("capturing judge");
        let excerpt = captured.lock().unwrap().clone();
        assert!(
            excerpt.contains("핵심요약"),
            "Tier-1 text_excerpt must contain Callout.title: {excerpt}"
        );
        assert!(excerpt.contains("① 해외 유입 감염병 대응 전략"));
    }

    #[test]
    fn hitl_two_up_spread_halves_generate_distinct_review_ids_without_btreemap_collision() {
        use std::collections::BTreeMap;
        use unspine_core::{SpreadHalf, VerifyCheck};

        let left_draft = base_draft("Left half text");
        let right_draft = base_draft("Right half text");
        assert_eq!(left_draft.page_num, 1);
        assert_eq!(right_draft.page_num, 1);

        let failed_checks = vec![VerifyCheck {
            name: "transcription_complete".into(),
            tier: 1,
            passed: false,
            score: Some(0.35),
            threshold: Some(0.80),
            detail: "incomplete scan".into(),
        }];

        let left_reviews = build_review_items_for_spread(
            "job_spread",
            &left_draft,
            &failed_checks,
            &[],
            HitlMode::AskOnUncertain,
            Some(SpreadHalf::Left),
        );
        let right_reviews = build_review_items_for_spread(
            "job_spread",
            &right_draft,
            &failed_checks,
            &[],
            HitlMode::AskOnUncertain,
            Some(SpreadHalf::Right),
        );

        assert_eq!(left_reviews.len(), 1);
        assert_eq!(right_reviews.len(), 1);
        assert!(
            left_reviews[0].review_id.contains("_L_"),
            "{:?}",
            left_reviews[0].review_id
        );
        assert!(
            right_reviews[0].review_id.contains("_R_"),
            "{:?}",
            right_reviews[0].review_id
        );
        assert_ne!(left_reviews[0].review_id, right_reviews[0].review_id);

        let mut map = BTreeMap::new();
        for item in left_reviews.into_iter().chain(right_reviews) {
            map.insert(item.review_id.clone(), item);
        }
        assert_eq!(
            map.len(),
            2,
            "both left and right spread half review items must coexist in BTreeMap without overwrite"
        );
    }
}
