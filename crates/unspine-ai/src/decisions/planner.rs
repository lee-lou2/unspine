//! Decisions-first page planning, 12-clause fail-closed `NativeFastPath` gate,
//! canonical slot-ID region building, and cross-page seam probing.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use unspine_core::cjk::{LineBoundary, StitchScore, score_cross_page};
use unspine_core::{
    AnchorTrust, AppError, BboxPrecision, BoxSource, CmapVerdict, ColumnLayout, CostEntry,
    CropAnomaly, PagePlan, PageRoute, PageSignals, Preset, RegionBox, RegionKind, SeamHint,
    SpanTrust, WritingDirection,
};

use super::{
    Answer, DecisionImage, DecisionRequest, DecisionsProvider, ProviderCapabilities, Question,
    RawDetectedBox, reading_order_indices, truncate_utf8_chars, truncate_utf8_tail_chars,
};

const MAX_FIGURE_BOXES: u8 = 8;
const MAX_TABLE_BOXES: u8 = 6;
const MAX_HEADER_FOOTER_BOXES: u8 = 4;
const MIN_BOX_SIDE: f32 = 0.015;
const MIN_HEADER_FOOTER_FOUND: f32 = 0.72;
const MIN_CONTENT_BOX_FOUND: f32 = 0.55;

#[derive(Debug, Default)]
pub struct PagePlanner;

impl PagePlanner {
    pub fn new() -> Self {
        Self
    }

    /// Plan a single PDF page with one batched Decisions call (when applicable).
    pub async fn plan_page(
        &self,
        provider: &dyn DecisionsProvider,
        signals: &PageSignals,
        page_img_bytes: &[u8],
        preset: Preset,
        prev_tail: Option<&str>,
    ) -> Result<(PagePlan, CostEntry), AppError> {
        // Zero-cost fast skip when telemetry confirms an empty page and no image bytes were supplied.
        if signals.is_blank
            && signals.text_health.char_count == 0
            && signals.images.is_empty()
            && page_img_bytes.is_empty()
        {
            let plan = PagePlan {
                page_num: signals.page_num,
                route: PageRoute::SkipBlank,
                anchor_trust: AnchorTrust::None,
                writing_direction: signals.writing_direction,
                column_layout: ColumnLayout::Single,
                is_chapter_break: false,
                chapter_title_hint: None,
                printed_folio: None,
                has_figures: false,
                has_tables: false,
                has_math: false,
                has_footnotes: false,
                needs_human_review: false,
                review_reason: None,
                confidence: 1.0,
                regions: Vec::new(),
                seam_hint: SeamHint::default(),
            };
            return Ok((plan, CostEntry::default()));
        }

        let caps = provider.capabilities();
        let state = build_page_state(signals, prev_tail);
        let questions = build_page_questions(caps);
        let images = if caps.multi_image || provider.id() != "heuristic" {
            if !page_img_bytes.is_empty() && provider.id() != "heuristic" {
                vec![DecisionImage::from_bytes(page_img_bytes.to_vec())]
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        // Never send `Boxes` questions without exactly 1 image.
        let questions = if images.len() == 1 || !caps.boxes {
            questions
        } else {
            questions
                .into_iter()
                .filter(|(_, q)| !matches!(q, Question::Boxes { .. }))
                .collect()
        };

        let req = DecisionRequest::new(Some(state), images, questions).with_stage("plan_page");
        let resp = provider.decide(req).await?;

        let plan = synthesize_plan(signals, &resp.answers, caps, preset);
        Ok((plan, resp.cost))
    }

    /// Resolve cross-page paragraph continuation using `score_cross_page` first and querying
    /// Decisions only inside `StitchScore::Uncertain` gray zones.
    pub async fn probe_cross_page_seam(
        &self,
        provider: &dyn DecisionsProvider,
        prev_tail: &LineBoundary,
        next_head: &LineBoundary,
    ) -> Result<SeamHint, AppError> {
        let (hint, _) = self
            .probe_cross_page_seam_with_cost(provider, prev_tail, next_head)
            .await?;
        Ok(hint)
    }

    pub async fn probe_cross_page_seam_with_cost(
        &self,
        provider: &dyn DecisionsProvider,
        prev_tail: &LineBoundary,
        next_head: &LineBoundary,
    ) -> Result<(SeamHint, CostEntry), AppError> {
        match score_cross_page(prev_tail, next_head) {
            StitchScore::Join => {
                let hyphen_join = prev_tail.text.trim_end().ends_with(['-', '\u{00AD}']);
                let join_insert_space =
                    !hyphen_join && should_default_insert_space(&prev_tail.text, &next_head.text);
                return Ok((
                    SeamHint {
                        continues_prev: true,
                        hyphen_join,
                        join_insert_space,
                        split_table: false,
                        footnote_continues: false,
                    },
                    CostEntry::default(),
                ));
            }
            StitchScore::Split => return Ok((SeamHint::default(), CostEntry::default())),
            StitchScore::Uncertain(_) => {}
        }

        let state = json!({
            "prev_tail": truncate_utf8_tail_chars(&prev_tail.text, 350),
            "next_head": truncate_utf8_chars(&next_head.text, 350),
            "prev_fill_ratio": prev_tail.fill_ratio,
            "next_has_indent": next_head.has_indent,
        });
        let questions = BTreeMap::from([
            (
                "continues_prev".into(),
                Question::Noul {
                    instructions: "Does next_head continue the unfinished paragraph from prev_tail?"
                        .into(),
                },
            ),
            (
                "hyphen_join".into(),
                Question::Noul {
                    instructions: "Does prev_tail end with a soft word-break hyphen joining into next_head?"
                        .into(),
                },
            ),
            (
                "join_insert_space".into(),
                Question::Noul {
                    instructions: "If joining prev_tail and next_head, should a single ASCII space be inserted between them? (False for Japanese/Chinese and mid-word joins.)"
                        .into(),
                },
            ),
            (
                "split_table".into(),
                Question::Noul {
                    instructions: "Do prev_tail and next_head appear to be parts of the same table split across pages?"
                        .into(),
                },
            ),
            (
                "footnote_continues".into(),
                Question::Noul {
                    instructions: "Does next_head continue a footnote started at the bottom of the previous page?"
                        .into(),
                },
            ),
        ]);

        let req = DecisionRequest::new(Some(state), vec![], questions).with_stage("seam_probe");
        let resp = provider.decide(req).await?;
        let hint = SeamHint {
            continues_prev: noul_prob(&resp.answers, "continues_prev").unwrap_or(0.0) >= 0.55,
            hyphen_join: noul_prob(&resp.answers, "hyphen_join").unwrap_or(0.0) >= 0.55,
            join_insert_space: noul_prob(&resp.answers, "join_insert_space").unwrap_or(0.0) >= 0.55,
            split_table: noul_prob(&resp.answers, "split_table").unwrap_or(0.0) >= 0.55,
            footnote_continues: noul_prob(&resp.answers, "footnote_continues").unwrap_or(0.0)
                >= 0.55,
        };
        Ok((hint, resp.cost))
    }
}

fn build_page_state(signals: &PageSignals, prev_tail: Option<&str>) -> Value {
    let h = &signals.text_health;
    let verdict_str = match h.verdict {
        Some(CmapVerdict::Clean) => "clean",
        Some(CmapVerdict::RecoverableNfd) => "recoverable_nfd",
        Some(CmapVerdict::PartialTaint) => "partial_taint",
        Some(CmapVerdict::BrokenCMap) => "broken_cmap",
        Some(CmapVerdict::InvisibleOcr) => "invisible_ocr",
        None => "unknown",
    };
    let hide_text_excerpt = matches!(
        h.verdict,
        Some(CmapVerdict::BrokenCMap | CmapVerdict::InvisibleOcr)
    );
    let table_vector_count = signals
        .vectors
        .iter()
        .filter(|v| v.looks_like_table_grid)
        .count();
    let callout_vector_count = signals
        .vectors
        .iter()
        .filter(|v| v.looks_like_callout)
        .count();

    json!({
        "page_num": signals.page_num,
        "char_count": h.char_count,
        "detected_lang": signals.detected_lang,
        "writing_direction": signals.writing_direction,
        "likely_two_column": signals.likely_two_column,
        "is_blank": signals.is_blank,
        "image_coverage_pct": signals.image_coverage_pct,
        "image_count": signals.images.len(),
        "vector_count": signals.vectors.len(),
        "table_vector_count": table_vector_count,
        "callout_vector_count": callout_vector_count,
        "text_health": {
            "verdict": verdict_str,
            "fffd_ratio": h.fffd_ratio,
            "pua_ratio": h.pua_ratio,
            "cid_unmapped_ratio": h.cid_unmapped_ratio,
            "kangxi_ratio": h.kangxi_ratio,
            "tr3_invisible_ratio": h.tr3_invisible_ratio,
            "nfd_repaired_count": h.nfd_repaired_count,
            "old_hangul_detected": h.old_hangul_detected,
            "tainted_span_ratio": h.tainted_span_ratio,
            "ks_x_1001_ratio": h.ks_x_1001_ratio,
        },
        "prev_tail": prev_tail.map(|t| truncate_utf8_tail_chars(t, 350)),
        "text_head": if hide_text_excerpt { Value::Null } else { Value::String(truncate_utf8_chars(&signals.sanitized_text, 400)) },
        "text_tail": if hide_text_excerpt { Value::Null } else { Value::String(truncate_utf8_tail_chars(&signals.sanitized_text, 350)) },
    })
}

fn build_page_questions(caps: ProviderCapabilities) -> BTreeMap<String, Question> {
    let mut qs = BTreeMap::new();
    qs.insert(
        "layout_type".into(),
        Question::Choice {
            instructions: "Classify the primary visual layout of this PDF page.".into(),
            criteria: BTreeMap::from([
                (
                    "text_only".into(),
                    "Continuous prose/headings with no figures, tables, or display math".into(),
                ),
                (
                    "mixed_text_figures".into(),
                    "Prose combined with photos, charts, diagrams, or callouts".into(),
                ),
                (
                    "table_heavy".into(),
                    "Dominated by structured data tables or grids".into(),
                ),
                (
                    "image_only".into(),
                    "Full-page photo or artwork with NO readable text paragraphs; do NOT choose for scanned book pages".into(),
                ),
                ("cover".into(), "Front or back book cover artwork".into()),
                (
                    "toc".into(),
                    "Table of contents or list of figures/tables".into(),
                ),
                (
                    "blank".into(),
                    "Blank or purely decorative spacer page".into(),
                ),
                (
                    "comic_fixed".into(),
                    "Comic, manga, poster, or fixed-layout graphic spread".into(),
                ),
            ]),
        },
    );
    qs.insert(
        "column_layout".into(),
        Question::Choice {
            instructions: "How are body text columns arranged on this page?".into(),
            criteria: BTreeMap::from([
                ("single".into(), "One main reading column".into()),
                ("two_column".into(), "Two parallel reading columns".into()),
                (
                    "multi_column".into(),
                    "Three or more reading columns".into(),
                ),
                (
                    "mixed".into(),
                    "Asymmetric sidebar, magazine wrap, or varied bands".into(),
                ),
            ]),
        },
    );
    qs.insert(
        "writing_direction".into(),
        Question::Choice {
            instructions: "What is the primary writing direction of body text?".into(),
            criteria: BTreeMap::from([
                (
                    "ltr_horizontal".into(),
                    "Left-to-right horizontal lines (EN/KO/modern ZH/JA)".into(),
                ),
                (
                    "vertical_rl".into(),
                    "Top-to-bottom vertical columns right-to-left (tategaki)".into(),
                ),
                (
                    "rtl_horizontal".into(),
                    "Right-to-left horizontal lines".into(),
                ),
            ]),
        },
    );
    qs.insert(
        "has_readable_text".into(),
        Question::Noul {
            instructions: "Does this page contain readable body prose, headings, or book text, including scanned book pages, two-up spreads, or vertical CJK text?".into(),
        },
    );
    qs.insert(
        "has_figures".into(),
        Question::Noul {
            instructions: "Does this page contain any photograph, chart, graph, or diagram?".into(),
        },
    );
    qs.insert(
        "has_tables".into(),
        Question::Noul {
            instructions: "Does this page contain any structured data table?".into(),
        },
    );
    qs.insert(
        "has_math".into(),
        Question::Noul {
            instructions:
                "Does this page contain any displayed/block math equation or complex formula?"
                    .into(),
        },
    );
    qs.insert(
        "has_footnotes".into(),
        Question::Noul {
            instructions: "Does this page contain footnotes or bottom/margin reference notes?"
                .into(),
        },
    );
    qs.insert(
        "is_chapter_break".into(),
        Question::Noul {
            instructions: "Does this page start a new major part or chapter?".into(),
        },
    );
    qs.insert(
        "continues_prev_page".into(),
        Question::Noul {
            instructions:
                "Does the top body line continue an unfinished paragraph from state.prev_tail?"
                    .into(),
        },
    );
    qs.insert(
        "native_text_trust".into(),
        Question::Score {
            instructions: "Rate trustworthiness of the native PDF text relative to the rendered page image.".into(),
            criteria: vec![
                "Missing: scanned bitmap or no usable native text layer".into(),
                "Broken: mojibake, unmapped CID/PUA, invisible OCR errors, or garbled CJK".into(),
                "Partial: readable base text but wrong glyphs, missing tables/math, or scrambled order".into(),
                "Mostly clean: minor header/footer leakage or negligible glyph noise".into(),
                "Trustworthy: clean born-digital prose accurately matching the page image".into(),
            ],
        },
    );
    qs.insert(
        "human_review_risk".into(),
        Question::Score {
            instructions: "Rate likelihood that automated conversion will silently ship a reader-breaking error.".into(),
            criteria: vec![
                "Minimal: clean standard prose".into(),
                "Low: minor formatting ambiguity only".into(),
                "Moderate: possible misordered element, caption drift, or table quirk".into(),
                "High: likely silent defect without review".into(),
                "Critical: high chance of dropped, unreadable, or scrambled content".into(),
            ],
        },
    );
    if caps.boxes {
        qs.insert(
            "figure_boxes".into(),
            Question::Boxes {
                instructions: "Locate every standalone photo, illustration, chart, graph, or diagram. Include axes, ticks, legends, and multi-panel (a)/(b) labels sharing a caption; exclude external prose captions.".into(),
                max: MAX_FIGURE_BOXES,
            },
        );
        qs.insert(
            "table_boxes".into(),
            Question::Boxes {
                instructions: "Locate every structured data table including header rows and borders; exclude external prose captions.".into(),
                max: MAX_TABLE_BOXES,
            },
        );
        qs.insert(
            "header_footer_boxes".into(),
            Question::Boxes {
                instructions: "Locate any top running header band or bottom running footer/page-number band. Do not include chapter headings or footnotes.".into(),
                max: MAX_HEADER_FOOTER_BOXES,
            },
        );
    }
    qs
}

fn synthesize_plan(
    signals: &PageSignals,
    answers: &BTreeMap<String, Answer>,
    caps: ProviderCapabilities,
    preset: Preset,
) -> PagePlan {
    let mut review_reasons: Vec<String> = Vec::new();
    for (k, v) in answers {
        if let Answer::Refusal { reason } = v
            && !matches!(
                k.as_str(),
                "figure_boxes" | "table_boxes" | "header_footer_boxes"
            )
        {
            review_reasons.push(format!("refusal:{k}:{reason}"));
        }
    }

    let (layout_type, layout_prob, layout_conf) = match answers.get("layout_type") {
        Some(Answer::Choice {
            choice,
            probabilities,
            confidence,
        }) => {
            let p = probabilities.get(choice).copied().unwrap_or(*confidence);
            (choice.as_str(), p, *confidence)
        }
        _ => ("mixed_text_figures", 0.0, 0.0),
    };

    let column_layout = match choice_str(answers, "column_layout") {
        Some("single") => ColumnLayout::Single,
        Some("two_column") => ColumnLayout::TwoColumn,
        Some("multi_column") => ColumnLayout::MultiColumn,
        Some("mixed") => ColumnLayout::Mixed,
        _ => {
            if signals.likely_two_column {
                ColumnLayout::TwoColumn
            } else {
                ColumnLayout::Single
            }
        }
    };

    let writing_direction = match choice_str(answers, "writing_direction") {
        Some("vertical_rl") => WritingDirection::VerticalRl,
        Some("rtl_horizontal") => WritingDirection::RtlHorizontal,
        Some("ltr_horizontal") => {
            if signals.writing_direction == WritingDirection::VerticalRl {
                WritingDirection::VerticalRl
            } else {
                WritingDirection::LtrHorizontal
            }
        }
        _ => signals.writing_direction,
    };

    let has_readable_text_p = noul_prob(answers, "has_readable_text").unwrap_or(0.50);
    let has_figures_p = noul_prob(answers, "has_figures").unwrap_or(0.5);
    let has_tables_p = noul_prob(answers, "has_tables").unwrap_or(0.5);
    let has_math_p = noul_prob(answers, "has_math").unwrap_or(0.5);
    let has_footnotes_p = noul_prob(answers, "has_footnotes").unwrap_or(0.5);
    let is_chapter_break = noul_prob(answers, "is_chapter_break").unwrap_or(0.0) >= 0.65;
    let continues_prev = noul_prob(answers, "continues_prev_page").unwrap_or(0.0) >= 0.60;
    let native_trust = score_val(answers, "native_text_trust").unwrap_or(0.0);
    let review_risk = score_val(answers, "human_review_risk").unwrap_or(4.0);

    let (regions, box_truncated, telemetry_mismatch) = build_regions(
        signals,
        answers,
        caps.boxes,
        layout_type,
        column_layout,
        writing_direction,
    );
    if box_truncated {
        review_reasons.push("boxes_at_least_truncated".into());
    }
    if telemetry_mismatch {
        review_reasons.push("unboxed_visual_telemetry_mismatch".into());
    }

    let has_figures = has_figures_p >= 0.50
        || regions.iter().any(|r| {
            matches!(
                r.kind,
                RegionKind::Figure | RegionKind::Chart | RegionKind::Diagram
            )
        });
    let has_tables = has_tables_p >= 0.50 || regions.iter().any(|r| r.kind == RegionKind::Table);
    let has_math = has_math_p >= 0.50;
    let has_footnotes = has_footnotes_p >= 0.50;

    let h = &signals.text_health;
    let any_span_tainted = signals.spans.iter().any(|s| {
        matches!(
            s.trust,
            SpanTrust::LegacyOcrTr3
                | SpanTrust::TaintedCMap
                | SpanTrust::Occluded
                | SpanTrust::Disagreement
        )
    });

    let is_broken_cmap = matches!(h.verdict, Some(CmapVerdict::BrokenCMap));
    let route = if (layout_type == "blank"
        || (signals.is_blank && h.char_count == 0 && signals.images.is_empty()))
        && (!is_broken_cmap || signals.is_blank)
    {
        PageRoute::SkipBlank
    } else if has_readable_text_p < 0.35
        && matches!(layout_type, "cover" | "comic_fixed" | "image_only")
    {
        PageRoute::FixedLayoutRaster
    } else if matches!(
        h.verdict,
        Some(CmapVerdict::BrokenCMap | CmapVerdict::InvisibleOcr)
    ) || h.tr3_invisible_ratio > 0.10
        || h.tainted_span_ratio > 0.30
        || h.char_count < 30
        || writing_direction == WritingDirection::VerticalRl
        || signals.writing_direction == WritingDirection::VerticalRl
    {
        PageRoute::VlmImageOnly
    } else if passes_native_fast_path_gate(FastPathInputs {
        signals,
        preset,
        calibrated: caps.calibrated,
        layout_type,
        layout_prob,
        layout_conf,
        column_layout,
        writing_direction,
        has_tables_p,
        has_math_p,
        has_footnotes_p,
        native_trust,
        review_risk,
        has_refusal: !review_reasons.is_empty(),
        box_truncated,
        telemetry_mismatch,
        any_span_tainted,
        regions: &regions,
    })
    .is_ok()
    {
        PageRoute::NativeFastPath
    } else {
        PageRoute::VlmAnchored
    };

    let anchor_trust = match route {
        PageRoute::SkipBlank | PageRoute::FixedLayoutRaster | PageRoute::VlmImageOnly => {
            AnchorTrust::None
        }
        PageRoute::NativeFastPath => AnchorTrust::High,
        PageRoute::VlmAnchored | PageRoute::NativePlusVlmRegion => {
            if h.tainted_span_ratio > 0.0
                || h.verdict == Some(CmapVerdict::PartialTaint)
                || any_span_tainted
                || h.tr3_invisible_ratio > 0.0
            {
                AnchorTrust::Partial
            } else {
                AnchorTrust::High
            }
        }
    };

    let risk_hitl_floor = match preset {
        Preset::Fast => 3.30,
        Preset::Balanced => 2.80,
        Preset::MaxAccuracy => 2.10,
    };
    if review_risk >= risk_hitl_floor {
        review_reasons.push(format!("human_review_risk:{review_risk:.2}"));
    }

    let needs_human_review = !review_reasons.is_empty();
    let review_reason = if review_reasons.is_empty() {
        None
    } else {
        Some(review_reasons.join(";"))
    };

    PagePlan {
        page_num: signals.page_num,
        route,
        anchor_trust,
        writing_direction,
        column_layout,
        is_chapter_break,
        chapter_title_hint: None,
        printed_folio: None,
        has_figures,
        has_tables,
        has_math,
        has_footnotes,
        needs_human_review,
        review_reason,
        confidence: layout_conf,
        regions,
        seam_hint: SeamHint {
            continues_prev,
            ..Default::default()
        },
    }
}

struct FastPathInputs<'a> {
    signals: &'a PageSignals,
    preset: Preset,
    calibrated: bool,
    layout_type: &'a str,
    layout_prob: f32,
    layout_conf: f32,
    column_layout: ColumnLayout,
    writing_direction: WritingDirection,
    has_tables_p: f32,
    has_math_p: f32,
    has_footnotes_p: f32,
    native_trust: f32,
    review_risk: f32,
    has_refusal: bool,
    box_truncated: bool,
    telemetry_mismatch: bool,
    any_span_tainted: bool,
    regions: &'a [RegionBox],
}

/// 12-clause fail-closed gate for `PageRoute::NativeFastPath`.
/// Returns the exact rejecting clause name when any condition fails.
fn passes_native_fast_path_gate(inp: FastPathInputs<'_>) -> Result<(), &'static str> {
    let h = &inp.signals.text_health;

    // Clause 1: Preset gate (MaxAccuracy allows only spotless calibrated text_only pages).
    if inp.preset == Preset::MaxAccuracy
        && !(inp.calibrated
            && inp.layout_type == "text_only"
            && inp.native_trust >= 3.85
            && inp.review_risk <= 0.60
            && inp.regions.is_empty())
    {
        return Err("max_accuracy_preset");
    }

    // Clause 2: Text health verdict must be Clean, RecoverableNfd, or unset (with clean metrics).
    if !matches!(
        h.verdict,
        None | Some(CmapVerdict::Clean | CmapVerdict::RecoverableNfd)
    ) {
        return Err("cmap_verdict");
    }

    // Clause 3: Strict zero invisible Tr=3 OCR text.
    if h.tr3_invisible_ratio > 0.0 {
        return Err("tr3_invisible_ocr");
    }

    // Clause 4: Strict zero tainted spans.
    if h.tainted_span_ratio > 0.0 || inp.any_span_tainted {
        return Err("tainted_spans");
    }

    // Clause 5: Clean Unicode / CMap ratios (plus Korean KS X 1001 plausibility when available).
    if h.fffd_ratio > 0.0
        || h.cid_unmapped_ratio >= 0.005
        || h.pua_ratio >= 0.005
        || h.kangxi_ratio >= 0.005
    {
        return Err("encoding_ratios");
    }
    if let Some(ks) = h.ks_x_1001_ratio
        && ks < 0.75
    {
        return Err("ks_x_1001_plausibility");
    }

    // Clause 6: Non-empty, non-blank page.
    if h.char_count < 30 || inp.signals.is_blank {
        return Err("too_few_chars_or_blank");
    }

    // Clause 7: Single column only (both deterministic signal and Decisions).
    if inp.signals.likely_two_column || inp.column_layout != ColumnLayout::Single {
        return Err("multi_column");
    }

    // Clause 8: LTR horizontal writing direction only.
    if inp.signals.writing_direction != WritingDirection::LtrHorizontal
        || inp.writing_direction != WritingDirection::LtrHorizontal
    {
        return Err("non_ltr_horizontal");
    }

    // Clause 9: Layout class and image coverage limits.
    let min_layout_p = if inp.calibrated { 0.80 } else { 0.85 };
    if !matches!(inp.layout_type, "text_only" | "mixed_text_figures")
        || inp.layout_prob < min_layout_p
        || inp.layout_conf < 0.70
        || inp.signals.image_coverage_pct > 25.0
    {
        return Err("layout_or_high_image");
    }

    // Clause 10: No tables, display math, footnotes, or structured non-prose regions.
    let has_complex_region = inp.regions.iter().any(|r| {
        matches!(
            r.kind,
            RegionKind::Table | RegionKind::Formula | RegionKind::Callout
        )
    });
    let has_table_vec = inp.signals.vectors.iter().any(|v| v.looks_like_table_grid);
    if inp.has_tables_p >= 0.20
        || inp.has_math_p >= 0.20
        || inp.has_footnotes_p >= 0.30
        || has_complex_region
        || has_table_vec
    {
        return Err("tables_math_or_footnotes");
    }

    // Clause 11: Decisions trust & risk thresholds (tightened when provider is uncalibrated).
    let min_trust = if inp.calibrated { 3.50 } else { 3.85 };
    let max_risk = if inp.calibrated { 1.20 } else { 0.90 };
    if inp.native_trust < min_trust || inp.review_risk >= max_risk {
        return Err("trust_or_risk_score");
    }

    // Clause 12: Zero refusals, zero truncated box lists, zero telemetry mismatch.
    if inp.has_refusal || inp.box_truncated || inp.telemetry_mismatch {
        return Err("refusal_or_box_anomaly");
    }

    Ok(())
}

fn build_regions(
    signals: &PageSignals,
    answers: &BTreeMap<String, Answer>,
    provider_supports_boxes: bool,
    layout_type: &str,
    column_layout: ColumnLayout,
    writing_direction: WritingDirection,
) -> (Vec<RegionBox>, bool, bool) {
    let mut regions: Vec<RegionBox> = Vec::new();
    let mut truncated = false;
    let mut telemetry_mismatch = false;

    if provider_supports_boxes {
        let mut fig_count = 0usize;
        if let Some(Answer::Boxes { boxes, at_least }) = answers.get("figure_boxes") {
            if *at_least {
                truncated = true;
            }
            let filtered = filter_and_sort_boxes(
                boxes,
                MIN_CONTENT_BOX_FOUND,
                column_layout,
                writing_direction,
            );
            for b in filtered {
                fig_count += 1;
                let mut anomalies = Vec::new();
                if *at_least {
                    anomalies.push(CropAnomaly::AtLeastTruncated);
                }
                regions.push(RegionBox {
                    id: format!("p{:04}_fig_{fig_count:02}", signals.page_num),
                    kind: RegionKind::Figure,
                    raw_bbox: Some(b.bbox),
                    snapped_bbox: b.bbox,
                    caption_bbox: None,
                    precision: BboxPrecision::Coarse,
                    reading_order: 0,
                    confidence: b.confidence,
                    source: BoxSource::LiquidBox,
                    anomalies,
                });
            }
        }

        if let Some(Answer::Boxes { boxes, at_least }) = answers.get("table_boxes") {
            if *at_least {
                truncated = true;
            }
            let filtered = filter_and_sort_boxes(
                boxes,
                MIN_CONTENT_BOX_FOUND,
                column_layout,
                writing_direction,
            );
            for (idx, b) in filtered.into_iter().enumerate() {
                let mut anomalies = Vec::new();
                if *at_least {
                    anomalies.push(CropAnomaly::AtLeastTruncated);
                }
                regions.push(RegionBox {
                    id: format!("p{:04}_tbl_{:02}", signals.page_num, idx + 1),
                    kind: RegionKind::Table,
                    raw_bbox: Some(b.bbox),
                    snapped_bbox: b.bbox,
                    caption_bbox: None,
                    precision: BboxPrecision::Coarse,
                    reading_order: 0,
                    confidence: b.confidence,
                    source: BoxSource::LiquidBox,
                    anomalies,
                });
            }
        }

        if let Some(Answer::Boxes { boxes, at_least }) = answers.get("header_footer_boxes") {
            if *at_least {
                truncated = true;
            }
            let filtered = filter_and_sort_boxes(
                boxes,
                MIN_HEADER_FOOTER_FOUND,
                column_layout,
                writing_direction,
            );
            for (idx, b) in filtered.into_iter().enumerate() {
                let cy = (b.bbox.top + b.bbox.bottom) * 0.5;
                let kind = if cy < 0.5 {
                    RegionKind::Header
                } else {
                    RegionKind::Footer
                };
                regions.push(RegionBox {
                    id: format!("p{:04}_hf_{:02}", signals.page_num, idx + 1),
                    kind,
                    raw_bbox: Some(b.bbox),
                    snapped_bbox: b.bbox,
                    caption_bbox: None,
                    precision: BboxPrecision::Coarse,
                    reading_order: 0,
                    confidence: b.confidence,
                    source: BoxSource::LiquidBox,
                    anomalies: Vec::new(),
                });
            }
        }

        // Cross-check Decisions boxes against independent native PDF telemetry.
        let non_table_vec_ops: u32 = signals
            .vectors
            .iter()
            .filter(|v| !v.looks_like_table_grid)
            .map(|v| v.op_count)
            .sum();
        if fig_count == 0
            && !matches!(
                layout_type,
                "image_only" | "cover" | "comic_fixed" | "blank"
            )
            && (signals.image_coverage_pct > 25.0 || non_table_vec_ops > 40)
        {
            telemetry_mismatch = true;
            append_native_proposals(signals, &mut regions, fig_count);
        }
    } else {
        append_native_proposals(signals, &mut regions, 0);
    }

    // Re-sort all regions into unified reading order and assign sequential reading_order indices.
    let order = reading_order_indices(
        &regions.iter().map(|r| r.snapped_bbox).collect::<Vec<_>>(),
        column_layout,
        writing_direction,
    );
    let snapshot = regions;
    let ordered: Vec<RegionBox> = order
        .into_iter()
        .enumerate()
        .map(|(pos, src_idx)| {
            let mut r = snapshot[src_idx].clone();
            r.reading_order = pos as u16;
            r
        })
        .collect();

    (ordered, truncated, telemetry_mismatch)
}

fn filter_and_sort_boxes(
    raw: &[RawDetectedBox],
    min_found: f32,
    columns: ColumnLayout,
    direction: WritingDirection,
) -> Vec<RawDetectedBox> {
    let mut kept: Vec<RawDetectedBox> = raw
        .iter()
        .filter(|b| {
            b.found >= min_found
                && b.bbox.width() >= MIN_BOX_SIDE
                && b.bbox.height() >= MIN_BOX_SIDE
        })
        .cloned()
        .collect();
    let order = reading_order_indices(
        &kept.iter().map(|b| b.bbox).collect::<Vec<_>>(),
        columns,
        direction,
    );
    let snap = kept.clone();
    for (pos, src) in order.into_iter().enumerate() {
        kept[pos] = snap[src].clone();
    }
    kept
}

fn append_native_proposals(
    signals: &PageSignals,
    regions: &mut Vec<RegionBox>,
    start_fig_idx: usize,
) {
    let mut fig_idx = start_fig_idx;
    let mut tbl_idx = regions
        .iter()
        .filter(|r| r.kind == RegionKind::Table)
        .count();
    let mut cal_idx = 0usize;

    for img in &signals.images {
        let area = img.bbox.area();
        if area < 0.0005 || (area >= 0.88 && signals.text_health.char_count >= 30) {
            continue;
        }
        fig_idx += 1;
        regions.push(RegionBox {
            id: format!("p{:04}_fig_{fig_idx:02}", signals.page_num),
            kind: RegionKind::Figure,
            raw_bbox: Some(img.bbox),
            snapped_bbox: img.bbox,
            caption_bbox: None,
            precision: BboxPrecision::Snapped,
            reading_order: 0,
            confidence: 0.70,
            source: BoxSource::NativeObject,
            anomalies: Vec::new(),
        });
    }

    for vec_r in &signals.vectors {
        if vec_r.bbox.area() < 0.0005 {
            continue;
        }
        if vec_r.looks_like_table_grid {
            tbl_idx += 1;
            regions.push(RegionBox {
                id: format!("p{:04}_tbl_{tbl_idx:02}", signals.page_num),
                kind: RegionKind::Table,
                raw_bbox: Some(vec_r.bbox),
                snapped_bbox: vec_r.bbox,
                caption_bbox: None,
                precision: BboxPrecision::Coarse,
                reading_order: 0,
                confidence: 0.65,
                source: BoxSource::NativeVector,
                anomalies: Vec::new(),
            });
        } else if vec_r.looks_like_callout {
            cal_idx += 1;
            regions.push(RegionBox {
                id: format!("p{:04}_cal_{cal_idx:02}", signals.page_num),
                kind: RegionKind::Callout,
                raw_bbox: Some(vec_r.bbox),
                snapped_bbox: vec_r.bbox,
                caption_bbox: None,
                precision: BboxPrecision::Coarse,
                reading_order: 0,
                confidence: 0.65,
                source: BoxSource::NativeVector,
                anomalies: Vec::new(),
            });
        } else if vec_r.op_count >= 20 {
            fig_idx += 1;
            regions.push(RegionBox {
                id: format!("p{:04}_fig_{fig_idx:02}", signals.page_num),
                kind: RegionKind::Diagram,
                raw_bbox: Some(vec_r.bbox),
                snapped_bbox: vec_r.bbox,
                caption_bbox: None,
                precision: BboxPrecision::Coarse,
                reading_order: 0,
                confidence: 0.60,
                source: BoxSource::NativeVector,
                anomalies: Vec::new(),
            });
        }
    }
}

fn should_default_insert_space(prev: &str, next: &str) -> bool {
    let last = prev.trim_end().chars().last();
    let first = next.trim_start().chars().next();
    match (last, first) {
        (Some(a), Some(b)) => !(is_no_space_cjk(a) && is_no_space_cjk(b)),
        _ => false,
    }
}

fn is_no_space_cjk(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x3000..=0x303F
    )
}

fn noul_prob(answers: &BTreeMap<String, Answer>, key: &str) -> Option<f32> {
    match answers.get(key) {
        Some(Answer::Noul { probability }) => Some(*probability),
        _ => None,
    }
}

fn choice_str<'a>(answers: &'a BTreeMap<String, Answer>, key: &str) -> Option<&'a str> {
    match answers.get(key) {
        Some(Answer::Choice { choice, .. }) => Some(choice.as_str()),
        _ => None,
    }
}

fn score_val(answers: &BTreeMap<String, Answer>, key: &str) -> Option<f32> {
    match answers.get(key) {
        Some(Answer::Score { score, .. }) => Some(*score),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decisions::compat::HeuristicDecisionsProvider;
    use unspine_core::{
        ImageObjectHint, LangTag, NormBox, PageTextHealth, PageTransform, RawTextSpan,
        VectorRegionHint,
    };

    fn clean_signals(page_num: u32) -> PageSignals {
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
            spans: vec![RawTextSpan {
                text: "Clean born-digital paragraph with enough characters to pass checks.".into(),
                bbox: NormBox::try_new(0.1, 0.2, 0.1, 0.9).expect("valid"),
                font_name: "NotoSans-Regular".into(),
                size_pt: 11.0,
                weight_est: 400,
                is_italic: false,
                is_mono: false,
                angle_deg: 0.0,
                tr_mode: 0,
                fill_alpha: 1.0,
                is_occluded: false,
                trust: SpanTrust::Clean,
            }],
            sanitized_text: "Clean born-digital paragraph with enough characters to pass checks."
                .into(),
            text_health: PageTextHealth {
                verdict: Some(CmapVerdict::Clean),
                char_count: 240,
                ..Default::default()
            },
            images: Vec::new(),
            vectors: Vec::new(),
            image_coverage_pct: 0.0,
            detected_lang: LangTag::En,
            writing_direction: WritingDirection::LtrHorizontal,
            likely_two_column: false,
            is_blank: false,
        }
    }

    fn calibrated_text_only_answers() -> BTreeMap<String, Answer> {
        BTreeMap::from([
            (
                "layout_type".into(),
                Answer::Choice {
                    choice: "text_only".into(),
                    probabilities: BTreeMap::from([("text_only".into(), 0.96)]),
                    confidence: 0.94,
                },
            ),
            (
                "column_layout".into(),
                Answer::Choice {
                    choice: "single".into(),
                    probabilities: BTreeMap::from([("single".into(), 0.97)]),
                    confidence: 0.95,
                },
            ),
            (
                "writing_direction".into(),
                Answer::Choice {
                    choice: "ltr_horizontal".into(),
                    probabilities: BTreeMap::from([("ltr_horizontal".into(), 0.99)]),
                    confidence: 0.99,
                },
            ),
            ("has_figures".into(), Answer::Noul { probability: 0.02 }),
            ("has_tables".into(), Answer::Noul { probability: 0.02 }),
            ("has_math".into(), Answer::Noul { probability: 0.01 }),
            ("has_footnotes".into(), Answer::Noul { probability: 0.05 }),
            (
                "is_chapter_break".into(),
                Answer::Noul { probability: 0.03 },
            ),
            (
                "continues_prev_page".into(),
                Answer::Noul { probability: 0.10 },
            ),
            (
                "native_text_trust".into(),
                Answer::Score {
                    score: 3.92,
                    confidence: 0.95,
                },
            ),
            (
                "human_review_risk".into(),
                Answer::Score {
                    score: 0.40,
                    confidence: 0.92,
                },
            ),
        ])
    }

    #[test]
    fn fast_path_gate_allows_spotless_calibrated_page_and_rejects_defects() {
        let caps = crate::decisions::liquid::liquid_capabilities();
        let answers = calibrated_text_only_answers();

        let ok_plan = synthesize_plan(&clean_signals(1), &answers, caps, Preset::Balanced);
        assert_eq!(ok_plan.route, PageRoute::NativeFastPath);

        // Broken CMap -> VlmImageOnly
        let mut broken = clean_signals(2);
        broken.text_health.verdict = Some(CmapVerdict::BrokenCMap);
        assert_eq!(
            synthesize_plan(&broken, &answers, caps, Preset::Balanced).route,
            PageRoute::VlmImageOnly
        );

        // Invisible OCR (Tr=3 > 0) -> NEVER NativeFastPath
        let mut tr3 = clean_signals(3);
        tr3.text_health.tr3_invisible_ratio = 0.02;
        assert_ne!(
            synthesize_plan(&tr3, &answers, caps, Preset::Balanced).route,
            PageRoute::NativeFastPath
        );

        // Tainted span ratio > 0 -> NEVER NativeFastPath
        let mut tainted = clean_signals(4);
        tainted.text_health.tainted_span_ratio = 0.05;
        let tp = synthesize_plan(&tainted, &answers, caps, Preset::Balanced);
        assert_eq!(tp.route, PageRoute::VlmAnchored);
        assert_eq!(tp.anchor_trust, AnchorTrust::Partial);

        // Two-column page -> VlmAnchored (never NativeFastPath)
        let mut two_col = clean_signals(5);
        two_col.likely_two_column = true;
        assert_eq!(
            synthesize_plan(&two_col, &answers, caps, Preset::Balanced).route,
            PageRoute::VlmAnchored
        );

        // Vertical Japanese tategaki -> VlmImageOnly
        let mut vert = clean_signals(6);
        vert.writing_direction = WritingDirection::VerticalRl;
        assert_eq!(
            synthesize_plan(&vert, &answers, caps, Preset::Balanced).route,
            PageRoute::VlmImageOnly
        );
    }

    #[test]
    fn non_box_provider_uses_native_image_and_vector_proposals_with_canonical_ids() {
        let caps = crate::decisions::openai::openai_capabilities();
        let mut sig = clean_signals(12);
        sig.images.push(ImageObjectHint {
            id: "im0".into(),
            bbox: NormBox::try_new(0.45, 0.70, 0.10, 0.90).expect("valid"),
            pixel_width: 800,
            pixel_height: 400,
            has_alpha: false,
        });
        sig.vectors.push(VectorRegionHint {
            id: "vec0".into(),
            bbox: NormBox::try_new(0.10, 0.30, 0.10, 0.90).expect("valid"),
            op_count: 60,
            looks_like_table_grid: true,
            looks_like_callout: false,
        });
        let plan = synthesize_plan(
            &sig,
            &calibrated_text_only_answers(),
            caps,
            Preset::Balanced,
        );
        assert_eq!(plan.route, PageRoute::VlmAnchored);
        assert_eq!(plan.regions.len(), 2);
        assert_eq!(plan.regions[0].id, "p0012_tbl_01");
        assert_eq!(plan.regions[0].reading_order, 0);
        assert_eq!(plan.regions[1].id, "p0012_fig_01");
        assert_eq!(plan.regions[1].reading_order, 1);
    }

    #[tokio::test]
    async fn heuristic_planner_works_offline_and_fails_closed() {
        let planner = PagePlanner::new();
        let provider = HeuristicDecisionsProvider::new();

        // Heuristic is uncalibrated -> clean page stays VlmAnchored rather than risking uncalibrated fast-path.
        let (plan, cost) = planner
            .plan_page(&provider, &clean_signals(7), &[], Preset::Balanced, None)
            .await
            .expect("plan");
        assert_eq!(cost.calls, 0);
        assert_eq!(plan.route, PageRoute::VlmAnchored);

        // Blank page skips with $0 cost.
        let mut blank = clean_signals(8);
        blank.is_blank = true;
        blank.text_health.char_count = 0;
        let (bplan, _) = planner
            .plan_page(&provider, &blank, &[], Preset::Balanced, None)
            .await
            .expect("blank");
        assert_eq!(bplan.route, PageRoute::SkipBlank);

        // Uncertain seam calls heuristic offline and returns valid SeamHint.
        let seam = planner
            .probe_cross_page_seam(
                &provider,
                &LineBoundary {
                    text: "This paragraph continues without punctuation".into(),
                    fill_ratio: 0.95,
                    has_indent: false,
                    is_heading_or_list: false,
                },
                &LineBoundary {
                    text: "onto the next page seamlessly.".into(),
                    fill_ratio: 0.60,
                    has_indent: false,
                    is_heading_or_list: false,
                },
            )
            .await
            .expect("seam");
        assert!(seam.continues_prev);
        assert!(!seam.hyphen_join);
    }

    #[tokio::test]
    async fn scanned_pages_route_to_vlm_image_only_not_fixed_layout_raster() {
        let caps = crate::decisions::liquid::liquid_capabilities();
        let qs = build_page_questions(caps);
        assert!(qs.contains_key("has_readable_text"));
        if let Some(Question::Choice { criteria, .. }) = qs.get("layout_type") {
            assert!(
                criteria["image_only"].contains("do NOT choose for scanned book pages"),
                "image_only criteria must exclude scanned book pages"
            );
        }

        let mut scanned = clean_signals(10);
        scanned.spans.clear();
        scanned.sanitized_text.clear();
        scanned.text_health.char_count = 0;
        scanned.image_coverage_pct = 96.0;

        // Scanned book page misclassified as image_only with readable text -> VlmImageOnly.
        let mut ans_scan = calibrated_text_only_answers();
        ans_scan.insert(
            "layout_type".into(),
            Answer::Choice {
                choice: "image_only".into(),
                probabilities: BTreeMap::from([("image_only".into(), 0.90)]),
                confidence: 0.90,
            },
        );
        ans_scan.insert(
            "has_readable_text".into(),
            Answer::Noul { probability: 0.85 },
        );
        assert_eq!(
            synthesize_plan(&scanned, &ans_scan, caps, Preset::Balanced).route,
            PageRoute::VlmImageOnly
        );

        // Vertical CJK scanned spread labeled comic_fixed with readable text -> VlmImageOnly.
        let mut ans_vertical = ans_scan.clone();
        ans_vertical.insert(
            "layout_type".into(),
            Answer::Choice {
                choice: "comic_fixed".into(),
                probabilities: BTreeMap::from([("comic_fixed".into(), 0.80)]),
                confidence: 0.80,
            },
        );
        ans_vertical.insert(
            "writing_direction".into(),
            Answer::Choice {
                choice: "vertical_rl".into(),
                probabilities: BTreeMap::from([("vertical_rl".into(), 0.95)]),
                confidence: 0.95,
            },
        );
        ans_vertical.insert(
            "has_readable_text".into(),
            Answer::Noul { probability: 0.70 },
        );
        assert_eq!(
            synthesize_plan(&scanned, &ans_vertical, caps, Preset::Balanced).route,
            PageRoute::VlmImageOnly
        );

        // Missing has_readable_text answer fails safe to VlmImageOnly for zero-char pages.
        let mut ans_missing = ans_scan.clone();
        ans_missing.remove("has_readable_text");
        assert_eq!(
            synthesize_plan(&scanned, &ans_missing, caps, Preset::Balanced).route,
            PageRoute::VlmImageOnly
        );

        // True cover / comic / artwork with NO readable text -> FixedLayoutRaster.
        for layout in ["cover", "comic_fixed", "image_only"] {
            let mut ans_art = calibrated_text_only_answers();
            ans_art.insert(
                "layout_type".into(),
                Answer::Choice {
                    choice: layout.into(),
                    probabilities: BTreeMap::from([(layout.into(), 0.95)]),
                    confidence: 0.95,
                },
            );
            ans_art.insert(
                "has_readable_text".into(),
                Answer::Noul { probability: 0.10 },
            );
            assert_eq!(
                synthesize_plan(&scanned, &ans_art, caps, Preset::Balanced).route,
                PageRoute::FixedLayoutRaster,
                "expected FixedLayoutRaster for textless {layout}"
            );
        }

        // Offline heuristic provider also routes scanned image-heavy zero-char pages to VlmImageOnly.
        let planner = PagePlanner::new();
        let heuristic = HeuristicDecisionsProvider::new();
        let (hplan, _) = planner
            .plan_page(&heuristic, &scanned, &[], Preset::Balanced, None)
            .await
            .expect("heuristic scan plan");
        assert_eq!(hplan.route, PageRoute::VlmImageOnly);
    }

    #[test]
    fn planner_preserves_vertical_rl_and_guards_skip_blank_on_broken_cmap() {
        let caps = crate::decisions::liquid::liquid_capabilities();

        // Low-confidence / wrong ltr_horizontal Decisions answer must not downgrade vertical-rl.
        let mut vert = clean_signals(1);
        vert.text_health.char_count = 80;
        vert.writing_direction = WritingDirection::VerticalRl;
        let mut ans_ltr = calibrated_text_only_answers();
        ans_ltr.insert(
            "writing_direction".into(),
            Answer::Choice {
                choice: "ltr_horizontal".into(),
                probabilities: BTreeMap::from([("ltr_horizontal".into(), 0.55)]),
                confidence: 0.55,
            },
        );
        let plan_v = synthesize_plan(&vert, &ans_ltr, caps, Preset::Balanced);
        assert_eq!(plan_v.writing_direction, WritingDirection::VerticalRl);
        assert_eq!(plan_v.route, PageRoute::VlmImageOnly);

        // BrokenCMap / Type3 page with visual ink must never route to SkipBlank.
        let mut type3 = clean_signals(2);
        type3.text_health.char_count = 12;
        type3.is_blank = false;
        type3.text_health.verdict = Some(CmapVerdict::BrokenCMap);
        type3.vectors.push(VectorRegionHint {
            id: "v1".into(),
            bbox: NormBox::from([0.1, 0.9, 0.1, 0.9]),
            op_count: 120,
            looks_like_table_grid: false,
            looks_like_callout: false,
        });
        let mut ans_blank = calibrated_text_only_answers();
        ans_blank.insert(
            "layout_type".into(),
            Answer::Choice {
                choice: "blank".into(),
                probabilities: BTreeMap::from([("blank".into(), 0.92)]),
                confidence: 0.92,
            },
        );
        let plan_t3 = synthesize_plan(&type3, &ans_blank, caps, Preset::Balanced);
        assert_eq!(plan_t3.route, PageRoute::VlmImageOnly);

        // Type3 BrokenCMap with empty images/vectors must STILL never SkipBlank when !is_blank.
        let mut type3_empty_vecs = clean_signals(4);
        type3_empty_vecs.spans.clear();
        type3_empty_vecs.sanitized_text.clear();
        type3_empty_vecs.text_health.char_count = 0;
        type3_empty_vecs.is_blank = false;
        type3_empty_vecs.text_health.verdict = Some(CmapVerdict::BrokenCMap);
        let plan_t3_empty = synthesize_plan(&type3_empty_vecs, &ans_blank, caps, Preset::Balanced);
        assert_eq!(plan_t3_empty.route, PageRoute::VlmImageOnly);

        // Genuinely blank BrokenCMap page with zero visual content may still SkipBlank.
        let mut blank_broken = clean_signals(3);
        blank_broken.spans.clear();
        blank_broken.sanitized_text.clear();
        blank_broken.text_health.char_count = 0;
        blank_broken.is_blank = true;
        blank_broken.text_health.verdict = Some(CmapVerdict::BrokenCMap);
        let plan_bb = synthesize_plan(&blank_broken, &ans_blank, caps, Preset::Balanced);
        assert_eq!(plan_bb.route, PageRoute::SkipBlank);
    }
}
