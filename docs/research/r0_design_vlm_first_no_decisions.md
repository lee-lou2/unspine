# Proposal A: VLM-First Architecture (Drop Decisions Pass + Multi-Page Sliding Window + Rolling State)

> **Track:** `R0-ARCH-A` (Round 0 Architecture Committee — Assumption-Inverting Design)  
> **Scope:** `crates/unspine-ai`, `crates/unspine-app`, `crates/unspine-pdf`, `crates/unspine-core`, `crates/unspine-verify`  
> **Core Thesis:** Rip out the two-provider `Decisions` planning/verification pass and `NativeFastPath` layout heuristics (**~6,150 LOC deleted**, 12.9% of workspace), and invert stateless per-page transcription into a **chunk-parallel multi-page sliding window with rolling document state**.

---

## 0. Why Both Legacy Assumptions Fail (Code & Telemetry Evidence)

| Legacy Assumption | Measured Reality in Current `main` (`bfff141`) | Structural Root Cause in Code |
|---|---|---|
| **1. Separate `Decisions` pass + 12-clause `NativeFastPath` saves cost & improves routing** | On Layer C blind `test` live (4 completed books, 145p, `$0.2870`): Decisions (`Planning $0.0233` + `Tier-1 Verify $0.0221` = **`$0.0454`**, 15.8% of total spend) routed only **8/145 pages (`5.5%`)** to `NativeFastPath` — saving `$0.0151` in VLM calls. **Net ROI = `-$0.0303` (3.0× negative)**. Even on Layer B live (146p), `NativeFast` was only `10.3%`. | Every VLM page pays 2–4 extra HTTP calls (`plan_page`, `tier1_verify`, `tier1_crop_halo` × figs, `seam_probe`), a 2nd `pdftoppm` render (`RenderPurpose::Planning`), a 2nd API key/timeout surface, and artificial `SlotViolation` retries from pre-VLM SoM boxes. Meanwhile `NativeFastPath` leaks shifted CMap (`c_zhs_cpp_design`), 100% H/F (`c_ko_phwr_measles`, `c_en_forging_obstacles`), 0 tables/footnotes, and 231 false `<h3>`s. |
| **2. Pages should be transcribed statelessly in isolation** | `test-book` baseline: **TOC F1 = `0.341` (`6.8/20`)**, **Stitch = `26.2%` (`5.2/20`)** (`12.5%` on Layer C live); `nav[toc]` over-generates **3×–8×** (`c_zhs_web6` 65 vs 0, `c_ja_soccer_thesis` 35 vs 6, `c_en_gazemem` 34 vs 11). | Four compounding stateless bugs in `pipeline.rs`: (a) `prev_tail_hint` (`:690-701`) reads raw `signals_list[i-1].sanitized_text` — empty on scans/broken-CMap, footer-polluted on digital; (b) `:801-872` **overwrites** VLM `continues_prev_page` with `score_cross_page` using hardcoded fake geometry (`fill_ratio: 0.90, has_indent: false` at `:821-835`); (c) `:5341-5343` hard-blocks stitching after `.`/`。` (killed by both natural full-line sentence ends and isolated-VLM hallucinated periods); (d) `open_thead_hint` (`:3206`) is dead code hardcoded to `None`. |

---

## 1. What to Delete (~6,150 LOC Removed)

Keep **only** what has proven non-VLM value: `inspect_pdf` PDF metadata + `/Outlines` + `3 Tr`/occluded/CMap taint filter (security & clean digital anchor text) + native `images`/`vectors` CTM bboxes + `detect_two_up_spread` + `is_image_visually_blank`; `crop_region` whitespace-valley snapper (and `render_halo_crop` solely for Web Studio HITL UI); Tier-0 deterministic invariants (`tier0.rs`); and the 54-LOC `build_native_fallback_draft` in `recovery.rs` strictly for emergency outage/budget fallback.

| Target File / Module | Exact Deletions (Structs, Enums, Functions, Flags) | Est. LOC Removed |
|---|---|---:|
| `crates/unspine-ai/src/decisions/*` (**entire directory**) | Delete `mod.rs` (842), `planner.rs` (1,462 — `PagePlanner`, 12-clause `passes_native_fast_path_gate`, `probe_cross_page_seam*`), `compat.rs` (635), `liquid.rs` (570), `openai.rs` (483). Remove `pub mod decisions;` from `unspine-ai/src/lib.rs`. | **3,992** |
| `crates/unspine-app/src/pipeline.rs` | Delete `is_spotless_digital_prose`, `should_use_local_fast_path`, `looks_like_borderless_table`, `has_bottom_footnote_hint`, `has_display_math_symbols`, `crop_halo_to_checks` (`:2243-2482`, 240); Decisions planning branch & `decisions_limiter`/`decisions_auth_failed` (`:2631-2745`, 115); post-hoc `score_cross_page` overwrite & `seam_probe` loop (`:801-874`, 74); Tier-1 Decisions verify + halo calls (`:3411-3484`, 74); `DecisionsTier1Judge` + `answer_*` (`:3631-3814`, 184); `build_native_fast_draft`, `VisualLine`, `group_spans_into_lines`, `detect_two_column_gutter`, `order_lines_two_column`, `classify_heading_level` (`:3904-4515`, `:4841-4890`, 662); associated deleted-path unit tests (~320). | **~1,669** |
| `crates/unspine-ai/src/vlm/som.rs` | Delete Set-of-Mark box painting (`draw_som_overlay`, `draw_rect_border`, `draw_badge`, `glyph_5x7`, `is_som_slot`, `requires_slot_accounting`, `project_regions_to_tile`). Keep `encode_clean_page_jpeg` + `split_page_tiles` (~90 LOC, rename to `image_prep.rs`). | **~336** |
| `crates/unspine-verify/src/tier1.rs` + `lib.rs` | Delete `tier1.rs` (`Tier1Judge`, `Tier1Judgment`, `CropHaloJudgment`, `run_tier1_verify`, 197) + `MockJudge` tests in `lib.rs` (~70). | **~267** |
| `crates/unspine-core/src/{config,types,cjk}.rs` | Delete `DecisionsProviderKind`, `DecisionsConfig`, `SafeDecisionsConfigView`, 5 env vars (`UNSPINE_DECISIONS_*`, `LIQUID_API_KEY`); dead `PageRoute::NativePlusVlmRegion` & `PageRoute::NativeFastPath` (keep only `SkipBlank`, `FixedLayoutRaster`, `VlmAnchored`, `VlmImageOnly`); dead `BoxSource::LiquidBox` & `BoxSource::VlmFallback`; `PagePlan` (collapsed into 6-field `LocalTriage`); `JoinDecision::AskDecisions` + `score_cross_page`. | **~240** |
| `crates/unspine-app/src/{cli,engine_api,server/*}.rs` + `web/app.js` | Delete `--decisions` / `DecisionsArg`, `ConfigPatch.decisions_*`, `ConnectionTestResult.decisions_*`, doctor Decisions probe, and Web Studio Decisions settings form. | **~180** |
| `crates/unspine-pdf/src/{render,inspect}.rs` | Delete `RenderPurpose::Planning`, 32px Liquid alignment (`align_32`, `round_to_32`), and the fake hardcoded `[0.12, 0.62, 0.10, 0.90]` `pdfimages` fallback hack (`inspect.rs:376`, which existed solely to guard `NativeFastPath`). | **~90** |
| `crates/unspine-ai/src/vlm/schema.rs` + `tier0.rs` | Delete `VlmSlotAccounting`, pre-VLM `slot_accounting` bijection enforcement (`AppError::SlotViolation` retries), keeping direct `VlmBlock::Figure { bbox }` lowering. | **~160** |
| **Total Removed (Net after ~790 LOC new window/state code)** | **Gross deleted: ~6,934 LOC; Net reduction: ~6,144 LOC** (single AI provider, single API key, single render path). | **~6,144 net** |

---

## 2. New Architecture & Data Flow

### 2.1 High-Level Pipeline (Single Render, Zero Decisions, Chunk-Parallel Context)

```text
PDF / Images
  │
  ▼
[1. Ultra-Light Local Triage — 0ms, $0]
  ├─ inspect_pdf: metadata, PDF /Outlines, PageGeom (/CropBox, /Rotate), native images/vectors CTM bboxes
  ├─ Text anchor sanitizer: keep 3 Tr / occluded / broken-CMap taint filter -> AnchorTrust::{High, Partial, None}
  ├─ Route (4 deterministic cases, ZERO heuristics):
  │    • SkipBlank: char_count == 0 && images.is_empty() && is_image_visually_blank(img)
  │    • FixedLayoutRaster: cover (p1 full-bleed image, <20 chars) or explicit comic mode
  │    • SpreadSplit -> 2× VlmImageOnly (existing detect_two_up_spread)
  │    • Default: VlmAnchored (clean/partial anchor) or VlmImageOnly (scan / broken CMap / Tr=3 / vertical-rl)
  └─ Single Render: render VlmHd ONCE per page (1600px JPEG ~220KB; preview reuses JPEG; Rung-4 PNG is LAZY!)
  │
  ▼
[2. Wave 0 Bootstrap — Chunk 0 (pages 1..min(6, N))]
  ├─ Extracts BookContextSeed: printed TOC skeleton (merged with PDF /Outlines), heading level style rules,
  │  confirmed running H/F candidates (verso/recto), dominant script & writing direction
  │
  ▼
[3. Wave 1 Chunk-Parallel Execution — Chunks 1..M-1 in parallel (chunk size C = clamp(ceil(N/conc), 2, 6))]
  ├─ Prefix-cache-pinned prompt order: [system_prompt_v2 (static)] -> [BookContextSeed (book-constant)] -> [volatile]
  ├─ Chunk boundary handoff (zero duplicate output!): first call of Chunk k receives last page of Chunk k-1
  │  as a read-only 768px visual context image (~350 tok) + text tail so chunk seams have full visual continuity
  ├─ Inside each chunk: sequential pages/pairs passing compact RollingState (~180 tokens)
  │    • Variant A1: k=1 page/call + RollingState (+ optional 120px bottom-strip seam image of page i-1)
  │    • Variant A2 (Recommended): Adaptive k ∈ {1, 2} multi-image calls (k=2 paired when combined density <= 3,200 chars
  │      and <= 1 table; auto-downshift to k=1 + A1 RollingState for dense pages -> avoids length cliff)
  │
  ▼
[4. Post-VLM Grounding, Lazy Cropping & Tier-0 Escalation]
  ├─ Figure/Fallback-Table cropping ONLY for VLM-emitted blocks:
  │    1) Snap VLM normalized bbox [t,b,l,r] to native PDF images/vectors when IoU >= 0.35 (digital exactness)
  │    2) Otherwise run crop_region(hd_img, seed=vlm_bbox, hard_walls=text_spans) (whitespace-valley pixel snap)
  │    3) Drop hd_img immediately after chunk page completes (zero RAM retention!)
  ├─ Tier-0 deterministic invariants + VLM self-uncertainty & char-ratio check -> escalate worst ~5% pages to mid-tier VLM
  └─ Book assembly: honor VLM seam_decisions directly (remove !ends_with_terminal_punct hard block & fake 0.90 overwrite);
     global footnote namespace (fn_book_<seq> + page-local resolution); TOC from active heading stack + skeleton
```

### 2.2 Concrete State & Output Schemas (`PageTranscriptionV2`)

**Compact Rolling State (`~180` tokens injected per chunk step, AFTER cached `BookContextSeed`):**
```rust
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BookContextSeed {
    pub toc_skeleton: Vec<(u8, String)>,        // <= 30 entries from PDF /Outlines or Wave-0 printed TOC
    pub heading_style_hint: String,             // e.g. "H1='제N장 ...', H2='N.N ...', bold labels are H3/body"
    pub confirmed_hf: Vec<String>,              // strings seen >=2 times in margins (incl. verso/recto pair)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RollingState {
    pub heading_stack: Vec<(u8, String)>,       // active [H1, H2, H3] ancestor path
    pub prev_tail: Option<String>,              // VLM-transcribed, H/F-stripped last 220 chars of prev page
    pub prev_last_block_kind: Option<String>,   // "paragraph" | "table" | "list" | "footnote"
    pub prev_line_visually_full: bool,          // true if prev page's last line reached right/bottom margin
    pub open_table: Option<OpenTableState>,     // { table_id, caption, col_count, headers: Vec<Vec<String>> }
    pub open_footnote: Option<(String, String)>,// (global_note_id, tail_120_chars) for cross-page footnotes
    pub hf_candidates: Vec<(String, u8)>,       // margin text -> seen_count (promoted to confirmed at >=2)
}
```

**Unified `WindowTranscriptionV2` JSON contract (supports both `k=1` A1 and `k=2` A2 seamlessly):**
```json
{
  "schema_version": "2.0",
  "pages": [
    {
      "page_num": 7,
      "printed_folio": "7",
      "writing_direction": "ltr_horizontal",
      "continues_from_prev": {
        "paragraph": true,
        "join_mode": "space",
        "table_id": null,
        "footnote_id": null
      },
      "last_line_visually_full": true,
      "blocks": [
        {"type": "heading", "level": 2, "toc_worthy": true, "content": ["2.1 Experimental Setup"]},
        {"type": "paragraph", "content": ["continuing directly from page 6..."]},
        {"type": "figure", "bbox": [0.18, 0.54, 0.08, 0.92], "alt": "Pipeline diagram", "caption": ["Fig. 2. Architecture"]},
        {"type": "table", "table_id": "tbl_p07_01", "continues_table_id": null, "caption": ["Table 1"], "headers": [...], "rows": [...]}
      ],
      "dropped_hf": [{"band": "header", "text": "Chapter 2: Methods"}, {"band": "footer", "text": "7"}],
      "uncertainty_flags": []
    }
  ],
  "state_delta": {
    "heading_stack": [[1, "2 Methods"], [2, "2.1 Experimental Setup"]],
    "open_table": null,
    "open_footnote": null
  }
}
```
*Key prompt-contract changes vs `v1`*: (1) `toc_worthy: bool` + injected `BookContextSeed.toc_skeleton` + `heading_stack` stops VLM from promoting bold callout labels/table titles to `H1`/`H2`; (2) `continues_from_prev` is explicitly evaluated against **both** visual geometry (previous page's `last_line_visually_full` + current first-line indent) and semantic continuation — and is **no longer overwritten** by `fill_ratio: 0.90`; (3) `bbox: [top, bottom, left, right]` on `figure`/`image_fallback` blocks replaces pre-VLM Liquid `Boxes` + SoM badges + `slot_accounting` bijection; (4) `open_table` finally activates cross-page table header continuity (`pipeline.rs:3206`).

### 2.3 Variant A1 vs Variant A2 Trade-Off Analysis

| Dimension | Variant A1 (`k=1` + Chunked Rolling State + 768px Boundary Lookback) | Variant A2 (Adaptive `k ∈ {1, 2}` Multi-Image + Rolling State) |
|---|---|---|
| **HTTP Calls / 100p** | ~100 calls (vs ~260–300 today with Decisions) | **~65 calls** (70% paired `k=2` + 30% dense `k=1`) |
| **Cross-Page Visual Proof** | Indirect inside chunk (text tail + `last_line_visually_full` + optional 120px bottom strip); full visual at chunk boundaries | **Direct full-page visual** across paired seams (`p_i, p_{i+1}` side-by-side) + verso/recto H/F visible simultaneously |
| **`finish_reason: length` Risk** | Same or lower than baseline (no `SlotViolation` retries) | **Medium if naive** → mitigated by **density gate** (`k=2` iff combined chars `<= 3,200` and `<= 1` table; instant split to `k=1` on `length`, never retrying `k=2`) |
| **Parallelism** | `M = min(concurrency, ceil(N/C))` chunks in parallel after Wave 0 (`C=2..6`) | Identical chunk parallelism, with **half the sequential steps** per chunk (`C/2 = 3` sequential hops for a 6-page chunk!) |
| **Token Cost & Cache** | `+220` input tok/p (`RollingState` + amortized boundary lookback); **0%** duplicate output | **Lowest cost**: amortizes ~1,400-tok system+seed prefix over 2 pages; **0%** duplicate output (rejects naive 2× overlapping transcription) |
| **ARM64 2 GiB Compatibility** | Peak RSS **~240–300 MB** (single render + lazy Rung-4 PNG + drop `hd_img` per page) | Peak RSS **~260–330 MB** (only 2 × 220 KB encoded JPEGs per worker; max 1 decoded `hd_img` at a time) |

---

## 3. Expected Quantitative Gain & Risk Matrix

Baseline anchors from `test-book` (247p, `conc=6`, `$0.163/100p`) and Layer C blind `test` live (145p completed, `conc=1`, `$0.198/100p`, fast vision tier `$0.15/$0.60` per 1M).

| Metric | Current Baseline (`main`) | Variant A1 (`k=1` + Rolling State) | Variant A2 (Adaptive `k ∈ {1,2}` + State) | Mechanism Driving Change |
|---|---:|---:|---:|---|
| **TOC F1** *(20 pts)* | `0.341` (`6.8/20`) | **`0.55 – 0.65`** (`11–13/20`) | **`0.60 – 0.72`** (`12–14.4/20`) | `BookContextSeed` + `heading_stack` + `toc_worthy` eliminates 3×–8× heading bloat |
| **Cross-Page Stitch%** *(20 pts)* | `26.2%` (`5.2/20`) | **`65 – 75%`** (`13–15/20`) | **`75 – 85%`** (`15–17/20`) | Real VLM `prev_tail` + visual line-fill/indent + removing `.`/`。` hard block & `0.90` overwrite |
| **H/F Leak%** *(15 pts)* | `3.8%` (`13.2%` offline) | **`<= 1.0%`** | **`<= 0.5%`** | `confirmed_hf` state + side-by-side verso/recto visibility; drops leaky `NativeFast` |
| **Text NES** *(20 pts)* | `0.733` | **`0.78 – 0.83`** | **`0.79 – 0.84`** | No broken-CMap `NativeFast` pass-through; fewer `SlotViolation`/truncation degradations |
| **Figures & Tables** *(15 pts)* | `100%` fig / `0` offline tbl | `95–100%` fig / **higher multi-page TEDS** | `95–100%` fig / **highest multi-page TEDS** | Active `open_table` continuity; **key risk to test**: VLM figure bbox recall on scans |
| **Projected `Book/100`** | `63.70` | **`74 – 80`** (`+10` to `+16`) | **`77 – 84`** (`+13` to `+20`) | Largest jumps directly in the two weakest axes (TOC + Stitch = 40/100 weight) |
| **API Cost / 100p** *(fast tier)* | `$0.163 – $0.198` | **`$0.175 – $0.190`** | **`$0.165 – $0.185`** | Drops `$0.031/100p` Decisions spend; offsets +5–10% pages moving from `NativeFast` to VLM |
| **Latency / 100p** *(`conc=6` / `conc=1`)* | `349s` / `1,656s` | **`250s`** (`-28%`) / **`1,050s`** (`-37%`) | **`210s`** (`-40%`) / **`820s`** (`-50%`) | Eliminates 2nd `pdftoppm` render, 2–4 Decisions round-trips, and ~35% of VLM calls (A2) |
| **Peak RSS (100–200p, ARM64)** | `442 – 828 MB` | **`240 – 300 MB`** (`-55%`) | **`260 – 330 MB`** (`-50%`) | Lazy Rung-4 PNG (fixes eager full-page PNG registration at `pipeline.rs:3031`) + single render |

### Risk Matrix & Mitigations

| Risk / Failure Mode | Likelihood | Impact | Concrete Mitigation & Escape Hatch |
|---|---:|---:|---|
| **R1. VLM figure `bbox` drift/miss on scanned pages** (no Liquid `Boxes`) | Medium | High | Snap to native PDF XObjects/vectors on digital PDFs (`IoU >= 0.35`); use `crop_region` whitespace-valley snapping on scans; Tier-0 checks image coverage vs emitted figures. **Escape hatch:** if pilot scan `Fig%` drops `>5 pp`, retain a local lightweight layout box detector *only* on image-only pages while keeping Decisions deleted. |
| **R2. `finish_reason: length` cliff in `A2` (`k=2`)** | Medium | High | Strict density gate (`k=2` only when combined `char_count <= 3,200` and `table_vectors <= 1`; on scans check ink density). On `TokenBudgetExhausted`, immediately split pair into two `k=1` calls (never waste Rung-1 retry on `k=2`). |
| **R3. Rolling-state error cascade inside a 6-page chunk** | Low–Med | Medium | Cap `heading_stack` depth `<= 3`; promote `hf_candidates` to `confirmed_hf` only at count `>= 2`; anchor heading levels to PDF `/Outlines` / Wave-0 TOC skeleton; reset corrupt state on any degraded page. |
| **R4. Cost regression on 100% plain-prose digital novels** | Medium | Low | At fast-tier rates, 100% VLM is still `~$0.17/100p` (`<$0.35` for a 200-page book) with zero CMap/H/F bugs; optionally keep a zero-Decisions, 30-LOC plain-text fast bypass *only* under `--preset fast` if needed. |
| **R5. Short-book parallelism loss (6–12p docs)** | Low | Low | Dynamic chunk sizing `C = clamp(ceil(N / concurrency), 2, 6)` + skip Wave-0 barrier when `N <= 10` (or when PDF `/Outlines` already supplies `toc_skeleton`). |

---

## 4. Falsifiable Phase 1 Pilot Experiment (Budget `<= $1.50`)

**Design:** Controlled 4-arm paired A/B/C/D ablation strictly on non-sealed **`dev` books** (never touching any frozen `test` split; directly re-runnable on `corpus/v2/dev/` once `T0-CORPUS` completes). Prototype runs as a standalone Python harness over `bench/research/api_client.py` + unmodified `unspine eval-book` / W3C `epubcheck` before touching `crates/`.

### 4.1 Exact 30-Page / 3-Book Quick-Kill Dataset (+ 78p Full-Book Confirmation)

| Book (`corpus/campaign` `dev` split) | Lang & Type | Quick-Kill Window | Baseline Live Weakness (`v0 dev` / offline) | What Hypothesis It Stress-Tests |
|---|---|---:|---|---|
| `c_ko_phwr_measles` | `ko` 2-col digital journal (28p) | **10p** (`p1–10`) | `TOC F1 0.200`, `Stitch 0.0%`, `3` degraded, `100%` offline H/F leak | 2-col order, H/F stripping, cross-page stitch, dense-page truncation |
| `c_en_harness_handbook` | `en` born-digital tech book (29p) | **10p** (`p1–10`, ≥2 chapters + figs) | `NativeFast 51.7%`, `TOC F1 0.377`, `Stitch 33.3%`, `Fig 83.3%` | Dropping `NativeFastPath` + Decisions boxes on high-NativeFast digital book |
| `c_ja_nanzan_verb_scan` *(or `c_ko_phwr_korglass_scan`)* | `ja` real scan, 0 text layer (21p) | **10p** (`p1–10`) | `TOC F1 0.364`, zero native text, scanned figures/footnotes | VLM-only figure `bbox` + `crop_region` snapping + scan stitching + TOC without outline |

### 4.2 Arms & Exact Cost Estimate (Hard-Capped via `bench/research/api_client.py`)

| Phase | Arm | Scope | Est. API Cost |
|---|---|---:|---:|
| **Stage 1: Quick-Kill (30p)** | `Arm 0 (Baseline)`: current `main` (Decisions + stateless VLM, fast tier) | 30p | `$0.06` |
| | `Arm 1 (A1)`: VLM-First `k=1` + Chunked Rolling State (`C=5`, 768px boundary lookback), fast tier | 30p | `$0.06` |
| | `Arm 2 (A2)`: VLM-First Adaptive `k ∈ {1,2}` + Rolling State, fast tier | 30p | `$0.06` |
| | `Arm 3 (A2-Mid)`: Identical `A2` on mid vision tier (`$0.35/$1.40`) — separates architecture vs model ceiling | 30p | `$0.13` |
| **Stage 2: Confirmation (78p)** | Winning arm (`A1` or `A2`, fast tier) + `Baseline` on **full 3 dev books** (28+29+21 = 78p) | 2 × 78p | `$0.31` |
| **Buffer (retries / crop visual audit)** | 2× safety margin on Stage 1 + diagnostic reruns | — | `$0.38` |
| **Total Pilot Spend** | | **108 unique pages** | **`~$1.00` (hard cap `<= $1.50`)** |

### 4.3 Metrics & Go / No-Go Thresholds (Paired Bootstrap 95% CI, 10,000 Resamples, Seed `4242`)

Because 3 books alone yield wide cluster CIs, primary significance tests use **unit-level paired bootstrap** over matched seams (`N >= 18` in Stage 1, `>= 40` in Stage 2), pages (`N = 30 / 78`), and crops (`N >= 15`), plus book-level `eval-book` composite:

| Metric | Go Threshold (MUST PASS ALL) | Kill / Pivot Trigger |
|---|---|---|
| **Cross-Page Stitch%** | **`Δ >= +20 pp`** AND **95% CI lower bound `> 0`** (target absolute `>= 60%`) | `Δ < +10 pp` or CI crosses `0` → rolling state / A2 seam prompt is insufficient; pivot to post-pass Book Editor (Proposal B) |
| **TOC F1 & Heading Bloat** | Macro **`Δ TOC F1 >= +0.15`** AND `emitted_toc / expected_toc <= 1.5×` | Over-generation remains `>2.5×` → enforce strict `toc_skeleton` reconciliation pass |
| **Text NES (page-paired)** | Non-inferior: **95% CI lower bound of `Δ NES >= -0.015`** (target `>= +0.02`) | Significant `NES` drop → audit anchor-text injection & `A2` cross-page drift |
| **Figure/Table & Crop Audit** | `Fig% >= baseline - 2 pp`, `Table count >= baseline`, visual crop clip/miss rate **`<= 10%`** | Scan `Fig%` drops `>5 pp` or clip rate `>15%` → keep VLM-First & Decisions deletion, but add local layout box proposal for scans |
| **H/F Leak% & Reliability** | `HF Leak% <= 2.0%`, `vlm_length_exhausted <= 5%`, W3C EPUBCheck **`100% PASS`** | `A2` length-exhaustion `>8%` → **kill `A2`**, advance **`A1`** (`k=1` + Rolling State) |
| **Unit Economics & Speed** | Fast-tier cost **`<= $0.22 / 100p`**, wall-clock **`<= 0.85×`** baseline | Cost `> $0.25 / 100p` → add `--preset fast` zero-Decisions pure-prose bypass |
