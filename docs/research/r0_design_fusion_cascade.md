# Proposal C: Digital Text-Layer Fusion, Calibrated Uncertainty / ROVER Cascade, Korean & CJK Hardening, and ARM64 Telemetry Architecture

> **Committee Track:** `R0-ARCH-C` (Mission 2 — Round 0 Architecture Committee)  
> **Base Commit:** `bfff141` (`m2/r0-arch-c`) · **Audit Spend:** `$0.00` (pure codebase & report forensics)  
> **Core Thesis:** Clean born-digital PDFs already contain a near-0% CER character oracle, while VLMs provide superior layout, reading order, tables, and visual structure. Rather than discarding the native text layer (VLM-only) or paying Decisions + VLM uniformly on every page, Proposal C fuses trusted native spans onto VLM structural output under a strict **per-font trust gate (T6)**, routes only measurable high-uncertainty pages up an **`ember-1.1` → `spark-1.3` → `wonder-1.0` cascade with localized ROVER span arbitration (T2)**, fixes six empirically isolated **Korean/CJK defects (T7)**, and hardens **ARM64 memory/latency (T10)** with **zero-PII operational telemetry (T11)**.

---

## 1. Executive Summary & Architectural Delta

| Pillar | Root Problem Observed in `bfff141` | Proposal C Design | Expected Impact |
|---|---|---|---|
| **T6 — Digital Fusion** | VLM drops IVS (`U+E0101`), JIS compat (`鶴`/`﨑`), Old Hangul (`U+1100–11FF`), and Korean spacing; `reconcile_special_cjk_from_anchor` (`schema.rs:1431-1677`) is a 2-char patch; `inspect.rs` misses `Type3` fonts, per-font broken CMaps (`c_zhs_cpp_design`), and image-over-text occlusion. | Per-font `TextLayerTrustGate` + block-localized banded Myers/NW **Deterministic Token-Alignment Fusion** (`unspine-ai/src/fusion.rs`): VLM owns topology/reading-order/tables; trusted PDF spans repair digits, CritTok, Korean spacing, IVS, JIS compat, and Old Hangul. | Digital prose CER `-35%` to `-60%`; CritTok F1 `>= 0.99`; `100%` IVS/JIS/Old-Hangul preservation; `0%` poison leakage (`3 Tr`, `Type3`, shifted CMap). |
| **T2 — Uncertainty Router & ROVER** | Unconditional `d1.3-ultra` Tier-1 calls burn `7.7%` cost without escalating hard pages; `ember-1.1` failures fall straight to `NativeFast` or `FixedLayoutRaster` (`4.8%` degraded in Layer B live, `11.8%` in KO); HITL parks avoidable warnings. | 14-feature `UncertaintyVector` + calibrated logistic router (`AUROC >= 0.85`) driving `NativeFast → ember-1.1+Fusion → spark-1.3 → wonder-1.0`, with **localized ROVER span arbitration** (`max_tokens=256`, `~4×` cheaper than full-page Wonder). | Captures `>= 75%` of Ember→Wonder quality gap at `<= 1.25×` Ember cost (`~$0.24–$0.30/100p`); auto-resolves `>= 70%` of non-critical HITL reviews. |
| **T7 — KO / CJK Deep Fixes** | KO live Core lowest at **`50.78`**; `c_ko_phwr_translate` (31p) timed out at **`1,200s`** (`exit 124`); PHWR/J-STAGE H/F leaked `50–100%` offline; `9/56` `noteref_bijection` fails; `3/3` vertical TOC `zero_dot_leaders` fails. | Compact table JSON (`-65%` tokens) + Hangul BPE adaptive `max_tokens`/parallel 2-col split; fix `normalize_hf_key` margin guard; Hangul density weighting + `/Catalog /Lang` prior; deterministic post-lowering `noteref` linker; dot-leader stripper. | `c_ko_phwr_translate` `1200s → <240s` (`0` length exhausts); KO live Core `50.78 → >= 72`; H/F leak `100% → <= 5%`; `noteref` fails `-70%`. |
| **T10 + T11 — ARM64 & Telemetry** | 3× `pdftoppm` + 3× `pdfinfo` per VLM page; eager full-page PNG raster asset pinned in `inner.asset_bytes` (`828 MB` peak RSS on 189p book); `7f`/`7h` `3×3=9` retry amplification; `pipeline.rs:483` leaks filename on error; stale VLM cache keys. | Single-render pipeline + disk-backed assets + global `Semaphore(2)` render cap + lazy Rung 4 raster; versioned/normalized `vlm_v2` `DiskCache` (incl. escalated tiers); per-page deadline + checkpointing; strict zero-PII JSON telemetry struct (`unspine.job_telemetry.v1`). | Peak RSS `828 MB → <= 250 MB` (safe for 2 concurrent jobs on `2 GiB`); subprocesses/page `6 → 1`; `0` PII bytes leaked across all logs. |

---

## 2. T6 — Digital PDF Text-Layer + VLM Fusion

### 2.1 Audit of Current Trust-Gate Gaps in `crates/unspine-pdf/src/inspect.rs` & `crates/unspine-core/src/cjk.rs`

1. **Missing `/Subtype /Type3` detection (`crates/unspine-pdf/src/inspect.rs:1403-1460`)**: `extract_page_fonts` inspects `is_type0 = subtype == b"Type0"` and never checks `subtype == b"Type3"`. A Type3 bitmap font with `/Encoding /WinAnsiEncoding` (or no `/Encoding` dict) evaluates `missing_tounicode = false`, allowing scrambled bitmap char codes into `RawTextSpan` (seen in `d1_c07`).
2. **Per-page dilution of per-font broken CMaps (`crates/unspine-core/src/cjk.rs:884-960`)**: `detect_broken_cmap_page` evaluates `in_6200_band / han >= 0.25` over the entire concatenated page. In `c_zhs_cpp_design` (`c2_final_layer_c_books.md`), `~20` garbled code-font chars in `U+6210..=U+6280` are diluted by `~800` clean Han prose chars (`2.5% < 25%`), so `2,644` corrupted chars pass silently through `NativeFast`.
3. **Pure shifted-Han and shifted-ASCII CMaps miss heuristics (`c2_final_d1_cjk.md` §3A)**: `d1_c06_dev_03_zhhant`, `d1_c06_test_05_ja`, and `d1_c06_test_06_en` pass `verdict: Clean` because `+1`-shifted Han stays outside narrow 128-cp clusters and `+1`-shifted English can still land inside vowel ratio `[0.15, 0.72]`.
4. **Image-over-text (`0 Tr`) occlusion blind spot (`crates/unspine-pdf/src/inspect.rs:475-486`)**: Occlusion checks `filled_rects` with `r.z_index > z_idx`, but does **not** check opaque `Image` XObjects painted at higher `z_index` over `0 Tr` hidden OCR text (common in scanned PDFs produced by Acrobat/FineReader).
5. **Brittle post-VLM reconciliation (`crates/unspine-ai/src/vlm/schema.rs:1431-1677`)**: `reconcile_special_cjk_from_anchor` only handles IVS + 23 hardcoded JIS compat mappings, requires an exact 2-char left **and** right match (breaking whenever VLM splits `<ruby>` or drops punctuation), and completely ignores Old Hangul (`U+1100–11FF`), `U+FA0E`/`U+FA11`, digits, and Korean spacing.
6. **Whole-document fallback on single-page `pdftotext` failure (`crates/unspine-pdf/src/inspect.rs:293-303`)**: A single Poppler `bbox-layout` error drops the entire PDF to `run_pdftotext_plain_fallback` (losing all real bboxes and `likely_two_column`, observed on `d1_c04` in `c2_final_d1_cjk.md`).

### 2.2 Exact Per-Font / Per-Span Trust Gate (`TextLayerTrustGate`)

Extend `FontMeta` (`inspect.rs:64`) with `is_type3: bool`, `has_tounicode: bool`, `has_custom_differences: bool`, and `ImageObjectHint` with `z_index: usize` (during `walk_content_bytes` at `inspect.rs:1858`).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FusionMode {
    /// Clean born-digital text layer: all fusion rules (R1–R4) active.
    Full,
    /// Mixed fonts (e.g., clean body + 1 tainted code/symbol font): only spans from
    /// verified-clean fonts enter the fusion pool; tainted spans stay VLM-owned.
    Selective,
    /// Scans, BrokenCMap, InvisibleOcr, or plain-fallback with Tr=3: fusion disabled.
    Disabled,
}
```

**Gate Criteria (fail-closed, zero API calls):**

1. **Per-Font Taint Check** (grouped by `font_key` on each page, minimum `>= 8` non-ws chars for statistical checks):
   - **Hard structural taint**: `font.is_type3` **OR** `font.missing_tounicode` **OR** (`font.has_custom_differences && !font.has_tounicode`).
   - **Per-font CMap plausibility** (`detect_broken_cmap_font`):
     - `fffd_ratio > 0.01` OR `pua_ratio > 0.02` OR `cid_literal_count > 0`.
     - **Han cluster**: `in_6200_band >= 6 && ratio >= 0.25` OR any non-`0x4E00` 128-cp band `>= 10 && ratio >= 0.30` (catches `c_zhs_cpp_design` at the font level!).
     - **Top-1,000 common Han membership** (static `u32` sorted table, ~4 KB): if `han >= 15` and `top1000_hit_ratio < 0.22` (normal `zh-Hans`/`zh-Hant`/`ja` prose scores `0.78–0.94`; `+1`-shifted Han scores `< 0.12`; Classical Hanja scores `0.55–0.75`), mark font tainted.
     - **Korean KS X 1001**: if `!old_hangul && hangul_syl >= 10 && ksx1001_ratio < 0.72`, mark font tainted.
     - **Latin bigram plausibility** (static top-256 English/Latin ASCII bigram bitset, 32 bytes): on `>= 24` non-code/non-URL/non-acronym alpha chars, if `bigram_hit_ratio < 0.45` (normal EN/Latin scores `0.84–0.95`; `+1` Caesar shift like `UpVojdpef` scores `0.10–0.28`), mark font tainted.
2. **Per-Span Exclusion (Hard Fusion Invariant)**: A `RawTextSpan` is admitted to `TrustedSpanPool` **if and only if**:
   - `span.trust ∈ {SpanTrust::Clean, SpanTrust::RecoverableNfd, SpanTrust::NeedsKangxiMap}`
   - `span.tr_mode != 3` AND `!span.is_occluded` (including new **image-over-text check**: any non-alpha `ImageObjectHint` with `img.z_index > span.z_index && containment(span.bbox, img.bbox) >= 0.75`)
   - Its font passed the Per-Font Taint Check above
   - Not inside a `Figure` crop bbox (`containment >= 0.80`) and not matched to a VLM-verified `dropped_elements` H/F/watermark bbox
3. **Page `FusionMode` Selection**:
   - `Disabled` if `verdict ∈ {BrokenCMap, InvisibleOcr}` OR `tr3_invisible_ratio > 0.15` OR `trusted_chars < 30` OR `type3_char_ratio > 0.35` OR (`used_plain_fallback && tr3_invisible_ratio > 0.0`).
   - `Full` if `verdict ∈ {Clean, RecoverableNfd}` AND `tainted_span_ratio == 0.0` AND `tr3_invisible_ratio == 0.0` AND `type3_char_ratio == 0.0` AND `!used_plain_fallback`.
   - `Selective` otherwise (strictly when `tainted_span_ratio <= 0.25 && trusted_chars >= 40`).

*(Also patch `inspect.rs:293`: if whole-PDF `pdftotext -bbox-layout` fails, retry per-page `-f p -l p -bbox-layout` for bad pages before falling back to plain text, restoring 2-column geometry on `d1_c04`.)*

### 2.3 Deterministic Token-Alignment / Fusion Algorithm (`crates/unspine-ai/src/fusion.rs`)

**Invariant:** *VLM owns document topology* (block types, reading order, 2-col/vertical-rl flow, table grid/spans, inline style nesting, ruby `<rt>`, H/F removal). *Trusted PDF spans own exact codepoints and Korean eojeol spacing* inside high-similarity aligned islands.

```text
TrustedSpanPool (normalized, lossless IVS/JIS/OldHangul + bbox + x_gap)
        │
        ▼ (1) Build reading-ordered VisualLines + 3-gram inverted index (< 0.5 ms)
        │
For each text-bearing VLM unit U (Paragraph, Heading, List item, TableCell, FootnoteDef, Caption):
        │   [Skip Figure.alt, Equation.latex; preserve inline style spans as offset intervals]
        ▼ (2) Coarse localization: retrieve top-3 candidate windows in TrustedSpanPool
        │     using folded-key 3-gram votes (whitespace/IVS stripped, JIS→NFC, CompatJamo→Hangul)
        │     + soft-penalty on already-consumed PDF spans (prevents cross-column theft)
        ▼ (3) Banded Myers / Needleman-Wunsch alignment (band = max(12, 0.15*|U|))
        │     on grapheme atoms (keeping base+IVS and Old-Hangul L*V*T* as single PDF atoms)
        │     Compute unit similarity: sim = 1 - edit_dist / max(|U_fold|, |W_fold|)
        │
        ├── if sim < 0.82 (or |U_fold| < 4 without row/col neighbor lock):
        │       DO NOT FUSE! Record BlockDivergence(block_id, sim, vlm_excerpt, pdf_excerpt)
        │       → feeds directly into T2 Uncertainty Router!
        │
        └── if sim >= 0.82:
                Apply Surgical Substitution Rules R1–R4 in-place on Inline::Text / Ruby.base leaves:
                - R1 (Lossless Unicode): Restore PDF IVS (U+E0100..E01EF), JIS compat
                     (U+FA0E..FA2D, U+FA6B..FA6D), and Old Hangul (U+1100..11FF/A960..A97F/D7B0..D7FF).
                - R2 (CritTok Repair): Replace 1–2 char digit/currency/date/URL/acronym diffs
                     (and truncated wrapped TCY like `2026-` → `2026-105`) when flanked by >= 2 exact
                     matching anchor chars (unless logged in `anchor_discrepancies` on Selective mode).
                - R3 (Same-Script Confusable Fix): Replace len<=2 VLM↔PDF substitutions
                     (e.g. `手綴`→`手続`, `0/O`, `l/1`, missing vertical leading `一`) ONLY when
                     flanked by >= 2 exact matching chars AND same script family (Han↔Han, Hangul↔Hangul,
                     Latin↔Latin, Digit↔Digit). Never edits `<rt>` or `Link.href`.
                - R4 (Korean Eojeol Spacing): For LangTag::Ko units with whitespace-stripped
                     similarity >= 0.96, project `pdftotext -bbox-layout` word boundaries onto
                     VLM text (verified by `x_gap >= 0.22 * median_glyph_w`), repairing VLM spacing
                     merges/splits (`할수있다` ↔ `할 수 있다`) without crossing inline tags.
```

**Post-Fusion Coverage Diagnostic (Read-Only):** After all VLM units are processed, compute `unmatched_body_pdf_ratio` over all unconsumed non-margin, non-figure trusted PDF chars (`top ∈ [0.09, 0.90]`). **Never** blindly append unmatched PDF spans (which would reintroduce figure labels or dropped banners); instead feed `unmatched_body_pdf_ratio` straight into T2! On `ws_ko_f7e31e2235_p31_39` (truncated at `625 / 2,806` chars), `unmatched_body_pdf_ratio = 0.78` triggers immediate deterministic escalation at `$0` verification cost.

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FusionMetrics {
    pub mode: FusionMode,
    pub aligned_block_ratio: f32,
    pub pre_fusion_char_ned: f32,
    pub unmatched_body_pdf_ratio: f32,
    pub crit_tok_f1_pre: f32,
    pub crit_tok_f1_post: f32,
    pub repairs_ivs: u32,
    pub repairs_jis_compat: u32,
    pub repairs_old_hangul: u32,
    pub repairs_crit_tok: u32,
    pub repairs_char_sub: u32,
    pub repairs_ko_spacing: u32,
    pub divergent_blocks: Vec<BlockDivergence>,
}
```

---

## 3. T2 — Calibrated Uncertainty Router & ROVER Cascade

### 3.1 Escalation Ladder & Unit Economics

Using the verified proxy rates (`bench/research/api_client.py:33-42`) and observed token profiles (`c2_final_layer_c_books.md`):

| Tier | Route / Model | Typical Cost / Page | Typical Role | Target Page Share (`Balanced`) |
|---|---|---:|---|---:|
| **L0** | `NativeFastPath` | `$0.0000` | Spotless single-col born-digital prose passing `TextLayerTrustGate` | `30–50%` (digital books) / `0%` (scans) |
| **L1** | `ember-1.1` (`low`) + **T6 Fusion** | `$0.0020–$0.0024` | Primary workhorse for digital mixed/2-col/tables and clean scans | `80–85%` of VLM pages |
| **L2** | `spark-1.3` (`low`/`medium`) + **T6 Fusion** | `$0.0045–$0.0060` | Escalation for high-uncertainty pages, dense tables, noisy scans, length-exhausts | `12–18%` of VLM pages |
| **L3a** | `wonder-1.0` **Localized ROVER Arbitration** | `$0.0038–$0.0050` | Targeted arbitration (`max_tokens=256`) on `<= 6` contested spans where `L1 != L2` on scans | `2–5%` of VLM pages |
| **L3b** | `wonder-1.0` Full-Page (`medium`) | `$0.018–$0.025` | Full re-transcription ONLY when `L2` fails topology/tables/invariants (budget-capped) | `<= 2%` of VLM pages |

**Blended Balanced Economics:** `0.83 × $0.0022 + 0.14 × ($0.0022 + $0.0052) + 0.025 × $0.0045 + 0.015 × $0.020 ≈ $0.0032 / VLM page`. Combined with skipping redundant `d1.3-ultra` Tier-1 calls on high-agreement fused digital pages (`-$0.0004/p`) and routing spotless digital prose to L0 (`$0`), book-scale cost stays **`$0.22–$0.30 / 100p`** while eliminating the worst tail failures (`raster_fallback`, dense-table collapse, noisy KO scans).

### 3.2 Measurable Uncertainty Signals (`UncertaintyVector`)

Every signal is computed deterministically (no gut-feel thresholds) and logged per page for calibration:

| Family | Feature | Source | Failure Mode Targeted |
|---|---|---|---|
| **Pre-VLM (`u_pre`)** | `is_scan_or_untrusted` | `FusionMode == Disabled` | Scans, broken CMap, Type3 (no T6 anchor safety net) |
| | `layout_complexity` | `2col + vertical_rl + table_vecs + borderless_tbl + math_syms + img_cov` | Reading-order flips, table TEDS collapse |
| | `est_token_pressure` | `(ko*2.2 + han_kana*1.8 + latin*0.35 + tbl_cells*28) / max_tokens` | Pre-emptively catches `vlm_length_exhausted` |
| | `scan_noise_score` | 2 ms Laplacian variance + paper-contrast bimodal spread on preview | Blurry/skewed/watermarked scans (`phwr_ko_scan_344`, `d2_scn_06`) |
| **Exec (`u_exec`)** | `finish_reason_length` | `AppError::TokenBudgetExhausted` | Truncation / dense bilingual pages |
| | `repetition_or_refusal` | `detect_repetition_loop` / Tier-0 refusal check | Model collapse loops |
| | `json_repaired` | Expose `repaired: bool` from `parse_transcription_json` (`schema.rs:473`) | Fragile/borderline schema emissions |
| | `vlm_uncertainty_flags` | `tx.uncertainty_flags.len()` (`illegible_scan`, `dense_table`, etc.) | Explicit model self-doubt |
| **Fusion/T0 (`u_div`)** | `pre_fusion_char_ned` | `FusionMetrics.pre_fusion_char_ned` | Character hallucinations vs trusted PDF |
| | `unmatched_body_pdf_ratio` | `FusionMetrics.unmatched_body_pdf_ratio` | Silent paragraph/column truncation (`ws_ko_f7e31e2235`) |
| | `crit_tok_deficit` | `1.0 - crit_tok_f1_post` (and pre-post delta) | Numeric/date/currency corruption |
| | `tier0_hard_fail` | Any fail in `nfc`, `slot_bijection`, `tc_sc_drift`, `script_pres`, `footnote_bijection` | Structural & CJK contract violations |
| **ROVER (`u_rover`)** | `order_tau_disagreement` | `1.0 - kendall_tau(H1_blocks, H2_blocks)` | 2-col / vertical-rl reading-order swap |
| | `rover_divergent_ratio` | Fraction of WTN tokens where `H1 != H2` | Scan glyph/table cell ambiguity |

### 3.3 Routing Policy & Localized ROVER Span Arbitration

1. **Pre-Flight Fast-Fail / Budget Sizing (before L1)**:
   - If `est_token_pressure > 0.85` on a digital/2-col page: start L1 directly with `max_tokens = 12288` + compact table JSON (or parallel 2-col tile split via `tokio::try_join!` if `likely_two_column && est_token_pressure > 1.15`). Never waste 35s on a doomed `6144`-token attempt.
   - If `FusionMode == Disabled && scan_noise_score > 0.70 && layout_complexity >= 2` (hard noisy scan with tables/2-col): in `Balanced`/`MaxAccuracy`, skip L1 and start directly at L2 (`spark-1.3`).
2. **Post-L1 Risk Score `p_err = sigmoid(w^T * u + b)`**:
   - **Hard triggers → L2 (`spark-1.3`)**: `finish_reason_length`, `repetition_or_refusal`, `unmatched_body_pdf_ratio > 0.12`, `tier0_hard_fail`, or `crit_tok_f1_post < 0.96`.
   - **Soft calibrated trigger → L2**: `p_err >= τ_spark` (`Fast: 0.75`, `Balanced: 0.35`, `MaxAccuracy: 0.20`).
   - **Conditional Tier-1 Decisions pruning**: When `FusionMode == Full && pre_fusion_char_ned < 0.04 && unmatched_body_pdf_ratio < 0.05 && crit_tok_f1_post >= 0.99 && !tier0_hard_fail && plan.regions.is_empty()`, **skip `d1.3-ultra` Tier-1 verification completely** (deterministic fusion agreement already certifies transcription completeness & accuracy with higher precision than `d1.3-ultra`!). Keep `d1.3-ultra` Tier-1 + crop-halo strictly for figure-bearing pages and `FusionMode::Disabled` scans.
3. **Localized ROVER Alignment & Span Arbitration (L1 `ember-1.1` vs L2 `spark-1.3`)**:
   - Align `H1` and `H2` block-by-block (LCS on normalized block text), then token-by-token within matched blocks via Myers diff to build confusion sets `S = [(h1_i, h2_i, left_ctx, right_ctx)]`:
     - **Case 1 — Digital page (`FusionMode != Disabled`)**: Use **Trusted PDF Span Pool as a deterministic 3rd voter** (`(H1, H2, PDF)` majority vote) → resolves `>90%` of character/digit/table-cell disagreements in `0 ms, $0`!
     - **Case 2 — Structural mismatch (`order_tau < 0.88` or table count mismatch)**: Adopt `H2` (`spark-1.3`) if `H2` passes Tier-0 & `p_err(H2) < τ_wonder`; otherwise escalate full page to L3b (`wonder-1.0`).
     - **Case 3 — Scan/untrusted page with localized disagreements (`1 <= |S| <= 6` and `rover_divergent_ratio <= 0.20`)**: Invoke **L3a `wonder-1.0` Span Arbitrator** — send the page image (or tight horizontal strips around contested spans) + a minimal JSON array of contested `{id, left_ctx, cand_a, cand_b, right_ctx}` pairs with `max_tokens = 256`, requesting `{"picks":[{"id":0,"choice":"a"|"b"|"fix","text":"..."}]}`. Cost `~$0.004` (`4×` cheaper than full-page Wonder!).
     - **Case 4 — Severe disagreement (`rover_divergent_ratio > 0.20`) on scan**: Invoke **L3b full-page `wonder-1.0`** (if under per-job and daily budget cap).
4. **HITL Minimization**: Pages resolved via T6 Fusion (`crit_tok_f1_post >= 0.99`) or ROVER consensus (`|S_unresolved| == 0`) are marked `PageVerifyState::Repaired` and counted under `auto_resolved_reviews` instead of emitting `Warn` HITL items. Only irreducible `Critical` defects (`RasterFallback`, budget cap exhaustion, unresolved slot violations, `p_err(L3) >= 0.70`) enter the user review queue.

### 3.4 Router Evaluation Methodology (AUROC + Accuracy-vs-Budget Curve)

No threshold is tuned by intuition. On `hard-page-bench` (`24–30p`) + stratified `corpus/v2` dev slice (`~60p`), cache `ember-1.1`, `spark-1.3`, `wonder-1.0`, and `d1.3-ultra` outputs once, then score against exact page-level ground truth:

- **Binary Error Ground Truth**: `y_i = 1` iff `page_CER > 0.05 || CritTok_F1 < 0.95 || (has_table && TEDS < 0.80) || (blocks >= 4 && kendall_tau < 0.90) || hard_assert_fail`.
- **Metric 1 — Discrimination & Calibration**:
  - 5-fold **document-grouped** cross-validated **AUROC** and **PR-AUC** for: (a) each single signal (`d1.3-ultra` alone, `fusion_char_ned`, `unmatched_body_pdf_ratio`, `u_pre`, `rover_divergent_ratio`), and (b) L2-regularized logistic router `p_err(u)`.
  - **ECE (10-bin Expected Calibration Error)** using temperature scaling on out-of-fold logits.
  - **Success bar**: `AUROC >= 0.85` AND statistically beats `d1.3-ultra` alone (`Δ AUROC >= +0.10`, paired bootstrap `p < 0.05`).
- **Metric 2 — Accuracy-vs-Budget Curve (Decision Utility)**:
  - Sweep `τ ∈ [0, 1]` to plot `(Mean Cost $/100p, Mean Composite Quality)` comparing:
    1. Always-`ember-1.1` (baseline)
    2. Random escalation at rate `r` (null baseline)
    3. `d1.3-ultra`-only escalation
    4. **Proposal C (`Fusion + Logistic Router + Localized ROVER`)**
    5. Always-`spark-1.3`, Always-`wonder-1.0`, and **Oracle Router** (escalates exact top-`r%` worst pages)
  - Compute **Normalized Area Over Random (NAOR)** = `(AUC_router - AUC_random) / (AUC_oracle - AUC_random)` and verify `>= 75%` of Ember→Wonder gain is captured at `<= 1.25×` Ember cost.

---

## 4. T7 — Korean & CJK Deep Error Taxonomy & Exact Fixes

### 4.1 Forensic Breakdown: Why KO Live Core Was Lowest (`50.78`) and Why `c_ko_phwr_translate` Timed Out (`1,200s`)

Cross-referencing `docs/validation/reports/c2_final_layer_b_live_test.md`, `c2_final_layer_c_books.md`, `c2_final_d1_cjk.md`, and `c2_final_d2_tables.md`, Korean's low score splits into **3 GT/harness artifacts** and **6 real, code-verified engine defects**:

#### A. GT / Evaluation Artifacts (Isolated — Do NOT Overfit Engine to These)
1. `ws_ko_b87a882c70_p1_8` (`CER=8.46`): Clean Supreme Court PDF routed to `NativeFastPath` (`$0.00`, `2.4s`), emitting metadata table cells (`2,044` chars) excluded from prose-only GT (`215` chars).
2. `phwr_ko_digital_671` / `691` (`CER=3.35`/`3.42`): Bilingual PHWR articles whose page 2 English translation (`~2,060` chars) is absent from KO-only GT (`459` chars).
3. `phwr_ko_scan_*` (`4/12` KO docs): Excluded from official `unspine eval` (`n=8` vs `12`) because frozen GT lacks `block.page`.

#### B. Six Real Engine Defects (Exact Code Root Causes & Fixes)

| # | Defect & Empirical Evidence | Exact Root Cause in Code | Exact Proposal C Fix |
|---|---|---|---|
| **K1** | **`vlm_length_exhausted` + `1,200s` book timeout**: `c_ko_phwr_translate` (31p, `exit 124`), `phwr_ko_digital_671/691` (`97.2s`/`91.9s` on 3p), `c_ko_phwr_measles` (`3/28` p), `d2_span_08_ja_sales_depth4` (`136s`). | **(1)** Hangul tokenizes at `~1.8–2.5` BPE tokens/syllable; combined with verbose table JSON (`{"content":[...],"colspan":1,"rowspan":1,"is_header":false}`) and reasoning tokens, dense 2-col bilingual pages overflow `max_tokens = 6144` (`recovery.rs:91`). **(2)** Rung 1 (`recovery.rs:168-195`) doubles to `14,336` **and drops the clean anchor**, burning `45–90s` before failing again. **(3)** Rung 2 (`recovery.rs:308-316`) runs 2 tiles **sequentially** (`req_a.await; req_b.await`). **(4)** `client.rs:453` returns `AppError::Transient` on repetition loops, causing `3×3=9` retry amplification inside `RetryingCachedVlmProvider`! | **(a)** Add compact table wire syntax in `PageTranscriptionV1` (`"rows":[["a","b"]]` shorthand when `colspan=1, rowspan=1`, cutting table output tokens `~65%`, backward-compatible via `#[serde(untagged)]`). **(b)** Pre-flight `est_token_pressure` starts dense KO/bilingual pages at `max_tokens = 12288` or parallel 2-col split (`tokio::try_join!`). **(c)** Never drop a `FusionMode::Full` anchor on length overflow — switch to parallel tiles or escalate to `spark-1.3`. **(d)** Split `AppError::ModelOutputDefect` from `AppError::Transient` so `with_retry` never retries loops/bad JSON `3×`. |
| **K2** | **KO Scan `raster_fallback` collapse (`11.8%` KO degraded rate vs `0%` `zh_hans`)**: `phwr_ko_scan_344` (`p.2-3`, `262.5s`), `d2_scn_06_ko_invoice_wm_scan` (`106s`, `Core=0`). | `ember-1.1` low effort struggles on noisy/watermarked Korean glyphs and drops straight to `FixedLayoutRaster` (`CER=1.0`) because no `spark-1.3`/`wonder-1.0` escalation ladder exists (`recovery.rs:367` requires static `supervisor` config). | Wire T2 Uncertainty Router (`ember-1.1 → spark-1.3 → wonder-1.0`) with `scan_noise_score` pre-routing on degraded/watermarked scans; keep raster fallback strictly as terminal L4. |
| **K3** | **100% H/F wipe-guard leak on PHWR & J-STAGE journals**: `c_ko_phwr_measles` (`100%`), `c_ko_phwr_translate` (`100%`), `c_en_forging_obstacles` (`100%`), `c_ja_jnlp_jmteb` (`50%`), `c_ja_jnlp_patent_mt` (`49.2%`). | `normalize_hf_key` (`pipeline.rs:4711-4738`) returns `""` whenever `numeric_tokens >= 3` to protect financial table rows. Academic journal headers (`Public Health Weekly Report 2026 Vol. 19 No. 45` / `주간 건강과 질병 제19권 제45호 (2026)`) contain `>= 3` numeric tokens, so they are **silently exempted** from cross-page H/F stripping! | Pass `in_margin_band: bool` (`top < 0.085 || bottom > 0.905`) into `normalize_hf_key`: only apply `numeric_tokens >= 3` protection to **body-band** lines OR lines with currency symbols / `wide_gap_count >= 2` (table rows). Margin-band journal headers containing `Vol/No/ISSN/권/호/20XX` normalize digits to `#` and strip cleanly across all pages! |
| **K4** | **Bilingual KO/EN & Classical Hanja `dc:language` mislabeling**: `phwr_ko_digital_691` → `en`; `ws_ko_f7e31e2235_p31_39` (*Samguk Yusa*) → `zh-Hant` + truncated (`625/2806` chars). | `detect_dominant_lang` (`cjk.rs:1066`) uses `ko * 4 >= latin`. Because 1 Hangul syllable carries `~3.5–4.5` English letters of content, a 50/50 KO-EN page has `latin > 4 * ko` and flips to `En`! Also `inspect.rs:1258` extracts PDF `/Catalog /Lang` into `metadata.language`, but `detect_book_language` (`pipeline.rs:5723`) **ignores it completely**! | Weight Hangul `×3.0` and Han/Kana `×2.5` vs Latin in `detect_dominant_lang` and `detect_book_language`; use valid BCP-47 `metadata.language` as a tie-break prior when Hangul >= 5% is present; let T6 `unmatched_body_pdf_ratio` catch *Samguk Yusa*-style truncation and escalate to `spark-1.3`. |
| **K5** | **Orphan Footnote `noteref_bijection` (`9/56` Layer B live, `2/3` D-1 blind test live — #1 assertion failure)**. | VLM emits `Block::FootnoteDef` but leaves Korean/CJK markers (`1)`, `주1)`, `※`, `①`, `[1]`, `¹`) as plain text; lowering (`schema.rs:1135`) never reconciles orphan `FootnoteDef`s against body paragraphs. | Add deterministic **Post-Lowering Footnote Linker** (`unspine-ai/src/vlm/footnote_link.rs`, ~120 LOC): for each orphan `FootnoteDef(id, label)`, match unambiguous body markers in priority order (`Inline::Sup(label)` → `주{label})` / `{label})` / `[{label}]` / circled numerals `①–⑳` / `※`/`†`, excluding dates/equations/URLs) and rewrite to `Inline::NoteRef`. If still orphan after cross-page check, downgrade from `epub:type="footnote"` to unlinked editorial `<aside class="note-box">` (zero broken bijection). |
| **K6** | **Vertical ZH-Hant TOC dot leaders (`3/3` Layer B fails), vertical `一` drop, wrapped TCY truncation (`2026-105。`→`2026-`), Old Hangul / JIS / IVS flattening, & `tier0.rs` blind `.nfc()`**. | **(1)** No post-lowering dot-leader stripper (`…{3,}` / `·{4,}` / `\.{4,}`) for TOC/list items. **(2)** VLM pixel-blindness drops IVS, JIS compat (`﨎`/`鶴`/`﨑`), Old Hangul (`U+1100–11FF`), leading vertical `一`, and wrapped TCY digits. **(3)** `tier0.rs:134-137` (`has_composable_nfd`) still calls blind `s.nfc()`, falsely flagging preserved JIS compat `鶴` (`U+FA2D`) as `composable_nfd`! | **(a)** Strip TOC/list dot leaders (`…{3,}`, `·{4,}`, `\.{4,}`) while preserving prose ellipses (`...`, `……`). **(b)** T6 Fusion automatically restores IVS, all JIS compat (`U+FA0E..FA2D | U+FA6B..FA6D`), Old Hangul clusters, leading vertical `一`, and wrapped TCY digits on digital PDFs. **(c)** Delete duplicate `tier0.rs:134-165` helpers and call `unspine_core::cjk::has_composable_nfd`. |

---

## 5. T10 — ARM64 (`2 vCPU`, `2 GiB RAM`, `120s` Render Cap) Speed & Reliability

### 5.1 Root-Cause Audit of Memory, CPU, and Cache Waste in `bfff141`

1. **5 redundant subprocess spawns per VLM page (`pipeline.rs:2564, 2593, 2768` + `render.rs:432`)**:
   - Every VLM page invokes `pdftoppm` **3 times** (Preview 150 DPI → Planning 150 DPI → VlmHd 240 DPI) AND `pdfinfo -box` **3 times** inside `PopplerRenderer::render_page_image`, even though `inspect_pdf` already captured `(width_pt, height_pt, rotation_deg)` in `PageSignals.transform`! On an 80-page book, that is **400 wasted subprocess forks** on a 2-vCPU ARM64 container.
2. **Eager full-page raster PNG pinned in RAM (`pipeline.rs:3031-3078`)**:
   - Before calling the VLM, `process_physical_page` encodes every `VlmAnchored`/`VlmImageOnly` page as a lossless 2400px PNG (`~1.5–3.0 MB`), writes it to `assets/`, and holds it in `inner.asset_bytes` for the entire book — even though `>95%` of pages never fall back to Rung 4! Combined with keeping `LogicalPageUnit.image: DynamicImage` (`~15 MB` RGB) alive across 30s VLM `.await` calls (`pipeline.rs:2978-3037`), peak RSS climbs to **`828.2 MB`** (`c_ja_nspire_manual` 189p) — risking container OOM at `max_concurrent_jobs = 2` on `2 GiB RAM`.
3. **Uncoupled CPU vs I/O concurrency (`pipeline.rs:731`) + slow ARM64 Lanczos3 (`som.rs:174`)**:
   - `buffer_unordered(cfg.vision.concurrency)` (default `6`) spawns up to 6 simultaneous `pdftoppm` processes on 2 vCPUs while downscaling 2400px → 1600px with slow `FilterType::Lanczos3`.
4. **DiskCache staleness, false misses, and uncached escalations (`pipeline.rs:6358-6405`, `cache.rs`)**:
   - Hardcoded `b"vlm_v1"` omits a hash of `system_prompt_v1()` and schema/fusion version (causing stale Cycle 1 cache hits in `c2_final_d1_cjk.md` §5).
   - Key hashes volatile `page_num`, `prev_tail`, raw `expected_slots` floats (`confidence`), and unnormalized `base_url` — causing spurious cache misses on re-sliced or re-uploaded PDFs.
   - `!req.is_supervisor` (`pipeline.rs:6400`) skips caching for expensive escalated tiers (`spark-1.3`, `wonder-1.0`)!
   - `DiskCache` has no size ceiling on `/data/cache` (unbounded disk growth).
5. **No Decisions timeout circuit breaker (`c2_verify_system_se.md` #2) & no long-book checkpointing**:
   - Decisions timeout stalls `10` calls per page; killed or timed-out books lose all completed page progress.

### 5.2 Concrete ARM64 Hardening Design

| Mechanism | Concrete Design | Resource / Latency Win |
|---|---|---|
| **Single-Render + Zero Per-Page `pdfinfo`** | Expose `PopplerRenderer::render_page_with_dims_and_rot` (`render.rs:333`) using `sig.transform.(width_pt, height_pt, rotation_deg)`. Render **once** per page: `Preview` (150 DPI) if `use_local_fast_path`, else `VlmHd` (220 DPI, capped `2048px` on ARM64). Derive `Planning` JPEG (1024–1280px, 32px-aligned) and `Preview` PNG in-memory via `FilterType::Triangle` (replacing `Lanczos3` in `som.rs:174`). | Subprocesses/page: **`6 → 1`** (`-83%` fork overhead); downscale CPU **`-3.5×`**. |
| **Lazy Raster Fallback + Disk-Backed Assets** | Delete eager full-page PNG registration (`pipeline.rs:3031-3078`); only encode `raster_pXXXX` if Rung 4 fires or route is `FixedLayoutRaster`. Drop `DynamicImage` **before** `.await`ing VLM/Decisions (pass only compact JPEG bytes + cropped asset IDs). Stop caching `inner.asset_bytes` in RAM; stream asset files from `job_dir/assets/` during `pack_epub_bytes`. | Peak RSS on 189p book: **`828 MB → <= 250 MB`** (`-70%`); safe `2` concurrent jobs in `2 GiB`. |
| **Two-Stage Bounded Concurrency** | Add a server-wide `render_sem: Arc<Semaphore>` (`permits = min(available_parallelism, 2)`) shared across all jobs strictly around `pdftoppm` + crop/JPEG encode. Keep network I/O governed by `AimdLimiter` (`vlm_concurrency = 4..6`, `decisions_concurrency = 6`), with page fan-out `buffer_unordered(4)`. | Eliminates 2-vCPU thrashing while keeping `4–6` VLM HTTP requests saturated (`~3–4×` faster than `concurrency=1`). |
| **Versioned, High-Hit, Bounded `DiskCache` (`vlm_v2`)** | Cache **all** tiers (`ember`, `spark`, `wonder`) keyed by: `SHA256("vlm_v2" \| prompt_sha256 \| schema_ver \| norm_base_url \| model \| effort \| mode \| tile_label \| img_sha256 \| anchor_sha256 \| quantized_slot_boxes_2dp \| writing_dir \| lang_hint \| max_tokens \| temp_bits)`. Drop `page_num`, raw `confidence`, and `prev_tail` (except when `open_thead_hint.is_some()`). Add LRU eviction (`UNSPINE_CACHE_MAX_MB`, default `512 MB`) on the existing TTL reaper tick (`server/mod.rs:132`). | Zero stale prompt hits; `+35–60%` hit rate on re-uploads/slices; caches all Spark/Wonder calls; bounded disk. |
| **Page Wall-Clock Cap + Circuit Breakers + Checkpointing** | (1) Per-page soft deadline `UNSPINE_PAGE_DEADLINE_SECS` (default `90s`, `< 120s` render cap) wrapping VLM cascade so no single page stalls a book. (2) Decisions circuit breaker: `3` consecutive timeouts/5xx flip `job.decisions_degraded = true` (falls back to deterministic `TextLayerTrustGate` + `u_pre`). (3) Atomic per-page checkpoint (`job_dir/pages/pXXXX_draft.json`) + CLI `--resume` / startup orphan inspection (`s3` in `c2_verify_system_se.md`). | Zero 1200s book timeouts; zero wasted spend on crash/restart; `7e` Decisions hang capped at `3` calls. |

---

## 6. T11 — Privacy-Safe Structured JSON Operational Telemetry

### 6.1 Privacy Audit of Current Logging (`bfff141`)

Three concrete privacy leaks exist today and must be eliminated alongside T11:
1. **Filename leakage on error (`crates/unspine-app/src/pipeline.rs:483`)**: `tracing::error!(job_id = %job_clone.job_id, error = %err, "conversion job failed")` prints `AppError::InvalidPdf` strings that embed the raw uploaded `filename` (`pipeline.rs:370`, `1330`, `1344`).
2. **HTTP trace layer (`crates/unspine-app/src/server/mod.rs:107` + `main.rs:13`)**: Default `TraceLayer::new_for_http()` at `tower_http=info` can emit request headers/query strings; replace with a minimal custom span recording only `method`, `matched_path` (route template, e.g. `/api/jobs/{id}`), `status`, and `latency_ms` — never raw URI queries, cookies, or `CF-Connecting-IP`/`X-Forwarded-For`.
3. **Raw client IP on disk (`crates/unspine-app/src/server/guard.rs:103, 166`)**: `daily_budget.json` persists plaintext `ip_jobs: HashMap<String, u32>`. Hash client IPs with a per-UTC-day random ephemeral salt (`HMAC-SHA256(day_salt, client_ip)[..16]`) so rate limiting works identically while storing **zero raw client IPs** on disk or in memory dumps.

### 6.2 Exact Zero-PII JSON Schema (`unspine.job_telemetry.v1`)

Emitted once per terminal job state (`completed`, `waiting_review`, `failed`, `cancelled`) as a single-line JSON record via `tracing::info!(target: "unspine_telemetry", "{json}")` (works with zero new crate dependencies; compatible with `UNSPINE_LOG_FORMAT=json`, Loki, Datadog, and `jq`).

```json
{
  "schema": "unspine.job_telemetry.v1",
  "ts_utc": "2026-12-20T01:30:00Z",
  "job_id": "job_01jfk9w2n7x3p4m8q6r5t2v1w0",
  "outcome": "completed",
  "preset": "balanced",
  "input_kind": "pdf",
  "source_pages": 31,
  "total_pages": 31,
  "pages_by_route": {
    "native_fast": 6,
    "fusion_ember": 20,
    "vlm_image_only": 1,
    "escalated_spark": 3,
    "escalated_wonder": 1,
    "fixed_raster": 0,
    "skipped_blank": 0
  },
  "models_used": {
    "d1.3-ultra": {
      "calls": 18,
      "cache_hits": 2,
      "input_tokens": 92000,
      "output_tokens": 0,
      "reasoning_tokens": 0,
      "cost_usd": 0.0039
    },
    "ember-1.1": {
      "calls": 24,
      "cache_hits": 1,
      "input_tokens": 68400,
      "output_tokens": 41200,
      "reasoning_tokens": 7100,
      "cost_usd": 0.0350
    },
    "spark-1.3": {
      "calls": 3,
      "cache_hits": 0,
      "input_tokens": 9100,
      "output_tokens": 5800,
      "reasoning_tokens": 1100,
      "cost_usd": 0.0113
    },
    "wonder-1.0": {
      "calls": 1,
      "cache_hits": 0,
      "input_tokens": 2400,
      "output_tokens": 140,
      "reasoning_tokens": 0,
      "cost_usd": 0.0044
    }
  },
  "escalations": {
    "to_spark": 3,
    "to_wonder_rover": 1,
    "to_wonder_full": 0,
    "tile_splits": 1,
    "native_fallbacks": 0,
    "raster_fallbacks": 0,
    "by_reason": {
      "unmatched_body_pdf_ratio": 1,
      "est_token_pressure": 1,
      "rover_span_conflict": 1,
      "scan_noise": 1
    }
  },
  "cost_usd": {
    "total": 0.0546,
    "planning": 0.0039,
    "transcription": 0.0350,
    "verification": 0.0000,
    "escalation": 0.0157
  },
  "stage_latencies_ms": {
    "total": 48210,
    "inspect": 640,
    "render": 4120,
    "plan": 3890,
    "vlm": 35400,
    "fusion": 84,
    "verify": 1220,
    "pack_validate": 2856
  },
  "error_code": null,
  "review_requests": 4,
  "auto_resolved_reviews": 4,
  "degraded_pages": 0,
  "cache_hit_ratio": 0.065,
  "epubcheck_passed": true
}
```

**Hard Zero-PII Enforcement Rules (Type-Level + CI Canary):**
- **ZERO `filename`**, **ZERO document text / titles / excerpts**, **ZERO `client_ip` / cookies / headers**, **ZERO internal URLs / account prefixes**.
- `job_id` is strictly a random ULID (never derived from filename, PDF SHA-256, or IP).
- `models_used` keys are passed through `strip_account_prefix` (`crates/unspine-core/src/config.rs:673`) so provider prefixes never appear in logs.
- `error_code` is a closed `&'static str` enum (`TelemetryErrorCode`) mapped cleanly from `AppError` (`invalid_pdf`, `budget_cap_hit`, `rate_limited`, `provider_auth`, `provider_unavailable`, `token_budget_exhausted`, `render_timeout`, `page_deadline_exceeded`, `epub_error`, `cancelled`, `internal_error`) — **never** `err.to_string()`.
- **CI Privacy Regression Test**: Run a full conversion + error path with canary filename `CANARY_SECRET_DOC_991.pdf`, canary PDF body `CANARY_TEXT_PAYLOAD_XYZ`, and canary IP `203.0.113.77`; capture all `tracing` output and assert **0 matches** for all three canaries.

---

## 7. Exact Modules to Delete / Simplify

Following the minimal-code principle (*delete before adding*):

| Action | Exact File & Lines | Why Remove / Simplify | Replaced By |
|---|---|---|---|
| **DELETE** | `crates/unspine-ai/src/vlm/schema.rs:1431-1677` (`reconcile_special_cjk_from_anchor`, ~245 LOC) | Brittle 2-char exact-context patch; only covers IVS + 23 JIS chars; misses Old Hangul, `U+FA0E`/`U+FA11`, digits, KO spacing. | `crates/unspine-ai/src/fusion.rs` (unified T6 DP token-alignment fusion). |
| **DELETE** | `crates/unspine-ai/src/vlm/recovery.rs:500-553` (`build_native_fallback_draft`, ~54 LOC) | Dead output: `pipeline.rs:3246-3258` immediately discards it and rebuilds via `build_native_fast_draft`. | Return `RecoveryOutcome::NeedsNativeFallback(reason)` directly. |
| **DELETE** | `crates/unspine-verify/src/tier0.rs:134-165` (duplicate `has_composable_nfd`, `is_kangxi_radical`, `is_old_hangul_jamo`, `is_ivs`) | Duplicates `cjk.rs` AND contains a live bug: blind `s.nfc()` flags preserved JIS compat `鶴` (`U+FA2D`) as `composable_nfd`! | Import `unspine_core::cjk::{has_composable_nfd, ...}` directly. |
| **SIMPLIFY** | `crates/unspine-epub/src/render.rs:1221-1290` (`normalize_text_for_epub`) | Duplicates segment-aware NFC logic from `cjk.rs:793-870`. | Filter `!is_xml10_valid_char` then call `unspine_core::cjk::nfc_preserving_protected`. |
| **SIMPLIFY** | `crates/unspine-ai/src/decisions/planner.rs:661-775` + `crates/unspine-app/src/pipeline.rs:2269-2295` (`passes_native_fast_path_gate` + `is_spotless_digital_prose`) | Two divergent fast-path gates with conflicting thresholds (`char_count >= 120` vs `>= 30`). | Single `TextLayerTrustGate` in `unspine-core` feeding both `NativeFast` and T6 `FusionMode`. |
| **DELETE / SIMPLIFY** | `crates/unspine-app/src/pipeline.rs:2560-2610, 2765-2785, 3031-3078` (triple `pdftoppm` render + eager full-page raster asset registration) | Wastes 5 subprocesses/page and pins `~150–400 MB` unused raster PNGs in RAM. | Single-render + in-memory `Triangle` derive + lazy Rung 4 raster + disk-backed assets. |
| **SIMPLIFY** | `crates/unspine-ai/src/vlm/recovery.rs:72-415` (6-rung blind ladder + sequential Rung 2 tiles + anchor-dropping Rung 1) | Burns `90–136s` on dense pages and amplifies `7f`/`7h` errors `3×3=9×`. | Failure-dispatched 3-step Cascade (`ember-1.1` → `spark-1.3` → `wonder-1.0` ROVER) + parallel `tokio::try_join!` tiles + `ModelOutputDefect` error variant. |

Net complexity check: ~500 LOC deleted/consolidated across `schema.rs`, `recovery.rs`, `tier0.rs`, `render.rs`, `planner.rs`, and `pipeline.rs`, funding clean, single-purpose modules (`fusion.rs`, `router.rs`, `footnote_link.rs`, `telemetry.rs`) with stronger invariants and fewer moving parts.

---

## 8. Falsifiable Phase 1 Pilot Experiments (Total Budget `<= $1.50`)

All experiments execute via `bench/research/api_client.py` (hard-capped, spend-logged) on **dev / `hard-page-bench` splits only** (never touching frozen test splits):

| Exp ID | Pillar | Dataset & Protocol | Est. Cost | Concrete PASS Criterion | Concrete KILL Criterion |
|---|---|---|---:|---|---|
| **P1-A** | **T6 Fusion + Gate** | **40 pages**: 30 clean/mixed digital pages (10 KO incl. PHWR/Old Hangul, 8 JA IVS/JIS/ruby, 6 ZH incl. `c_zhs_cpp_design` & `zh-Hant` TOC, 6 EN tables) + **10 poison negative controls** (`cat04` `3 Tr`, `cat06` shifted CMap, `cat07` Type3, `0 Tr` image-occluded OCR). Compare `ember-1.1` raw vs `ember-1.1 + T6 Fusion`. | **`$0.18`** *(or `$0.00` reusing T1 cache)* | Digital CER `-35%` relative; `CritTok F1 >= 0.990`; IVS/JIS/Old Hangul = `100%`; KO spacing errors `-50%`; **`0/10` poison leakage**. | Any (`>= 1/10`) poison byte re-injected OR `Kendall τ` regression `> 0.01` on clean digital pages. |
| **P1-B** | **T2 Router (AUROC) + Localized ROVER** | **30-page `hard-page-bench`** (heavy KO/CJK, dense tables, 2-col, noisy scans). Run `ember-1.1` (30p, `$0.07`), `spark-1.3` (30p, `$0.17`), `wonder-1.0` full reference (15 hardest p, `$0.30`), `wonder-1.0` localized ROVER arbitration (12 contested p, `$0.05`), `d1.3-ultra` baseline (30p, `$0.02`), + headroom (`$0.07`). Compute 5-fold doc-grouped CV **AUROC**, **ECE**, and **Accuracy-vs-Budget curve**. | **`$0.68`** | Router **`AUROC >= 0.85`** (beats `d1.3-ultra` alone by `>= +0.10`); at `<= 1.25×` Ember cost captures **`>= 75%`** of Ember→Wonder quality gap; localized ROVER achieves `>= 90%` of full-Wonder CER gain at `<= 30%` Wonder cost; `>= 70%` non-critical HITL auto-resolved. | `AUROC < 0.75` OR localized ROVER loses to Always-Spark at equal budget. |
| **P1-C** | **T7 KO / CJK Hardening** | **52 `dev` pages** (strictly keeping frozen `test` untouched): `c_ko_phwr_measles` (28p dense 2-col bilingual PHWR dev book) + 6p bilingual/table dev slices + 3p KO scan dev + 3p Hanja/vertical-TOC dev + 12p `d1_cjk` dev compound. Test compact table JSON + adaptive `max_tokens`/parallel 2-col + H/F margin fix + `noteref` linker + `dc:language` weights + dot-leader strip. | **`$0.28`** | Dense 28p KO bilingual journal finishes **`< 210s`** (`0` length exhausts, H/F leak `<= 5%` down from `100%` offline); KO Core **`>= 72.0`** (`+21` vs `50.78`); `noteref_bijection` fails `-70%`; `zero_dot_leaders = 100%` pass. | Compact table JSON drops `ember-1.1` TEDS by `> 0.02` OR 28p KO book exceeds `400s`. |
| **P1-D** | **T10 ARM64 + T11 Privacy** | Pure offline/mock-server benchmark: 189p `c_ja_nspire_manual` + 2 concurrent 80p books + mock `7e`/`7f`/`7h` fault injection + T11 canary test (`CANARY_SECRET_DOC_991.pdf`, `CANARY_TEXT_PAYLOAD_XYZ`, `203.0.113.77`). | **`$0.00`** | Peak RSS `<= 250 MB` (down from `828 MB`); subprocesses/page `6 → 1`; `7f`/`7h` calls `9 → <= 3`; `7e` stops at 3 timeouts; **0 canary bytes** in all logs. | RSS `> 350 MB` OR any canary string appears in stdout/stderr/JSON logs. |
| **TOTAL** | | **All 4 Pilots Combined** | **`$1.14`** | Safely within **`<= $1.50`** pilot cap (`$0.36` reserve). | |

---

## 9. Synthesis Notes for Round 1 Committee Integration

Proposal C is explicitly composable with competing Round 0 tracks:
- **With Proposal A (VLM-first / no Decisions):** Proposal C already prunes Decisions Tier-1 calls on high-agreement fused digital pages and makes Decisions optional behind the circuit breaker — if `P1-B` shows `u_pre + u_div` beats `d1.3-ultra` alone (`AUROC >= 0.85`), Decisions can be made strictly opt-in (boxes-only for figure-bearing pages) or dropped completely without changing T6 Fusion or ROVER.
- **With Proposal B (Book-Level Editor DSL):** Proposal C's **page-level** `Fusion + ROVER Cascade` delivers clean, near-0% CER page drafts with exact `FusionMetrics` and `noteref` links that feed directly into a book-level TOC / cross-page stitching / chapter-structure pass, guaranteeing text-invariance (`NES ≈ 1.0`) at both page and book granularity.
