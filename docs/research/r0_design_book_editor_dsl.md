# Proposal B: Decoupled Transcription + Book-Level Editor DSL (T5) + Minimal-HITL Arbitration (T8)

> **Track:** `R0-ARCH-B` (Round 0 Architecture Committee — Assumption-Inverting Design)  
> **Base Commit:** `bfff141` · **Design Spend:** `$0.00` · **Target:** `crates/unspine-app`, `unspine-verify`, `unspine-epub`, `unspine-core`

## Executive Thesis — Two Inverted Assumptions

Current `unspine` ties `pdf_craft` on `test-book` (`63.70` vs `64.33` Book/100, Δ `-0.63`, 95% CI `[-7.47, +4.02]`), leaving **~28.5 pts** of theoretical headroom directly in TOC/chapters (`13.18` pts), cross-page stitching (`14.76` pts), and running H/F cleanliness (`0.57` pts mean, up to `15%` leak on scanned CJK). This proposal inverts two core assumptions:

1. **Book Structure via Regex/Heuristics → T5 Book-Level Editor DSL.**  
   Instead of patching `strip_repeated_book_hf`, `score_cross_page`, `assemble_book_ir_with_map`, and `pack.rs` TOC filters with brittle rules, run fast parallel page transcription, serialize a compact **Book Structural Skeleton** (`< 30K` tokens per 200 pages), and ask one long-context model (`spark-1.3` or `wonder-1.0`) to emit **typed graph-edit ops only** — never prose — gated by an `O(N)` deterministic text-invariance proof (`NES >= 0.995`) with atomic rollback.
2. **Uncertainty → Human Modal → T8 Minimal-HITL Multi-Model Arbitration.**  
   Instead of flipping finished jobs to `WaitingReview` (blocking UI completion and pinning `epub_bytes` in RAM), route uncertain pages through `spark-1.3` → `wonder-1.0` consensus arbitration. Humans are notified **non-blockingly** ("Review Later") **only** on irreconcilable 3-way conflict, persistent critical digit/financial discrepancy, or exhausted recovery.

---

## 1. What to Delete (Code-Grounded Audit & LOC Inventory)

Every line range below is verified against `bfff141`. Code that remains live for `NativeFast` or deterministic integrity checks is explicitly preserved.

| File & Lines | Symbols / Logic | Why Delete / Slim | Gross LOC | Net Δ LOC |
|---|---|---|---:|---:|
| `crates/unspine-app/src/pipeline.rs:787-799` | `collect_frequent_book_hf` + `strip_repeated_book_hf` call site | Replaced by unified T5 `drop_hf` across both NativeFast and VLM drafts | 13 | −13 |
| `crates/unspine-app/src/pipeline.rs:802-873` | Sequential `score_cross_page` seam loop | **Bug found at L823–830**: hardcodes `fill_ratio: 0.90, has_indent: false`, blinding the scorer; also issues serial Decisions calls | 72 | −72 |
| `crates/unspine-app/src/pipeline.rs:4547-4709` | `collect_frequent_book_hf` (55) + `strip_repeated_book_hf` (107) | Only checks first/last `Paragraph`, misses `Heading`-typed headers, asymmetric odd/even H/F, and chapter-scoped running titles `< 30%` frequency | 162 | −162 |
| `crates/unspine-app/src/pipeline.rs:4988-5469` | `assemble_book_ir_with_map` heuristic split/stitch rules | Outline/H1/H2 `fallback_to_h2` guesses + inline seam stitching (~320 LOC) replaced by DSL applier (~120 LOC); keep metadata/lang/asset-pruning/page-break packing (~160 LOC) | ~320 | −200 |
| `crates/unspine-app/src/pipeline.rs:6141-6258` | `SeamDupAction`, `find_seam_duplicate_prefix_chars`, `trim_leading_inline_chars`, `normalize_chapter_headings` | Heuristic duplicate-prefix chopping & blind heading clamping replaced by T5 ops + schema check (keep `try_merge_continuation_table` L6088–6139 until Phase 2 table op) | 118 | −118 |
| `crates/unspine-app/src/pipeline.rs:1002-1014` | `JobStatus::WaitingReview` blocking gate + `epub_bytes` RAM pin | Immediate `Completed` once `epub_ready`; always evict `epub_bytes` and `asset_bytes` | 13 | −8 |
| `crates/unspine-app/src/pipeline.rs:1718-1746` | `ReviewAction::AutoApproveRest` batch loop | Obsolete once T8 auto-arbitrates routine warnings | 29 | −29 |
| `crates/unspine-core/src/cjk.rs:628-703, 1853-1898` | `score_cross_page` (76) + its unit test (46) | Superseded by full-book T5 seam context | 122 | −122 |
| `crates/unspine-ai/src/decisions/planner.rs:102-195` | `probe_cross_page_seam` / `probe_cross_page_seam_with_cost` | Eliminates per-seam HTTP roundtrips | 94 | −94 |
| `crates/unspine-epub/src/pack.rs:824-945` | `has_leading_numbering`, `is_valid_toc_subheading`, `norm_toc_title`, `h12_count >= 8` H3 drop | Blindly truncates H3s in longer books and rejects valid short/punctuated headings; render `BookIr.toc_override` directly | ~120 | −95 |
| `crates/unspine-verify/src/hitl.rs` (895 total) | `AlwaysReviewComplex` advisory spam (L119–141), `AutoApproveRest` (L174–188, L424–440), `check_to_review_spec` (L527–852), `classify_reason_kind` (L854–873) | Replace bloated modal queue builder with lean ~180 LOC post-arbitration escalation packet builder | ~715 | −715 |
| `crates/unspine-verify/src/tier0.rs:983-1097` | Page-local `check_footnote_bijection` deferral logic | Move bijection check strictly post-T5 into `book_audit.rs` where cross-page `relink_footnote` has run | 115 | −90 |
| `crates/unspine-app/web/app.js:1607-1626` | `isWaitingReview` completion blocker | Completed pill always shown; render passive `"Review Later (k)"` badge | ~20 | −10 |
| **Totals** | *(Retain `collect_repeated_margin_lines` L4516, `normalize_hf_key` L4711, `is_page_number_line` L4760, `tier0` digit/script/slot guards)* | Inline deltas sum to `−1,728`; adding **~520 LOC** (Skeleton serializer, DSL applier/guard, `BookIr.toc_override`, T8 arbiter) yields **`~−1,208` net** | **~1,913** | **~−1,208 net** |

*Keep intact:* `crates/unspine-verify/src/tier0.rs` integrity guards (`non_empty_content`, `unicode_nfc_and_mojibake`, `crit_tok_f1`, `tc_sc_drift`, `script_preservation`, `slot_accounting_bijection`, `repetition_and_refusal`, plus `extract_critical_tokens` L244 and `has_financial_or_multi_numeric_tokens` L399) and `collect_repeated_margin_lines` / `normalize_hf_key` / `is_page_number_line` (reused as `drop_hf` admissibility checks and `NativeFast` candidate tagging).

---

## 2. T5 Book-Level Editor DSL, Invariance Proof & T8 State Machine

### 2.1 Compact Book Structural Skeleton (`< 30K` Tokens for 200 Pages)

Assign every block a short monotonic base36/integer `block_id` (`b1..bN`, saving ~70% ID tokens vs `p0042_blk_0007`) and serialize compact pipe-delimited rows (`id|p|kind|pos|chars|text`), alongside any embedded PDF outline:

- **Tier A — Full text (or capped edge snippet):**
  - Headings (`h1..h6`), footnotes (`fn`), captions, and short blocks (`chars <= 160`, covering running H/F, folios, and short transitions): full text (cap 160 chars).
  - Page-seam prose (`pos == first`: head `120` chars EN / `80` chars CJK; `pos == last`: tail `120` chars EN / `80` chars CJK; single-block page: head+tail). Sending only the relevant seam end halves token cost without losing continuation context.
- **Tier B — Interior long prose (`pos == mid`, `chars > 160`):** metadata stub only (`b42|12|p|mid|480`). The editor DSL never needs interior body wording to fix H/F, chapter breaks, seams, or TOC.
- **Token budget check (200 pages, ~1,600 blocks):**
  - ~1,000 Tier B stubs × 8 tok ≈ `8,000` tok
  - ~400 seam snippets × 25 tok (EN) / 40 tok (KO) ≈ `10,000–16,000` tok
  - ~120 headings × 18 tok + ~80 footnotes/short blocks × 25 tok ≈ `4,160` tok
  - Schema + PDF outline header ≈ `1,200` tok
  - **Total: `~23.4K` tok (EN) / `~29.4K` tok (KO/CJK)** — strictly `< 30K` tokens. Books exceeding `skeleton_token_cap = 28_000` (e.g., 350p KO) slice into 100–120p overlapping windows (10p overlap, carry-over running-HF/TOC summary).

### 2.2 Typed Edit-Op DSL Schema (JSON, `strict: true`)

```json
{
  "schema_version": 1,
  "ops": [
    { "op": "merge_paragraph", "left_block_id": "b18", "right_block_id": "b19", "join_mode": "space|direct|dehyphenate" },
    { "op": "split_chapter",   "before_block_id": "b42", "title": "Chapter 2: Methods", "level": 1 },
    { "op": "relabel_block",   "block_id": "b42", "new_kind": "paragraph|heading|caption|blockquote|footnote_def|list_item", "level": 2 },
    { "op": "drop_hf",         "block_ids": ["b1", "b11", "b23"], "reason": "running_header|running_footer|page_number|watermark_repeat" },
    { "op": "set_toc",         "entries": [{ "title": "Methods", "target_block_id": "b42", "level": 1 }] },
    { "op": "relink_footnote", "ref_block_id": "b55", "def_block_id": "b63", "label": "1" }
  ]
}
```

*IR change:* Add `pub toc_override: Option<Vec<TocEntry>>` on `BookIr` (`crates/unspine-core/src/ir.rs`) so `nav.xhtml` and `toc.ncx` render validated `set_toc` entries verbatim instead of guessing from heading levels in `pack.rs`.

### 2.3 Deterministic Text-Invariance Guard & Proof

Let $\pi(S)$ be the canonical text projection: flatten all non-structural (`!PageBreak`, `!ThematicBreak`) blocks in reading order into Unicode NFC, stripping whitespace (`\p{White_Space}`) and soft hyphens (`\u{00AD}`). Let $B_0$ be pre-DSL blocks, $H_v$ be IDs removed by **admissible** `drop_hf` ops, and $B_1$ be post-DSL blocks.

**Admissibility of `drop_hf`:** A block `id` enters $H_v$ iff: (1) `!human_locked`, (2) edge position (`<= 2` non-float blocks from page top/bottom) OR normalized text matches `>= 2` pages OR `is_page_number_line(text)`, (3) `!has_financial_or_multi_numeric_tokens(text)` (`tier0.rs:399`), and (4) dropping $H_v$ leaves every non-blank page non-empty.

**Theorem (Text Invariance by Construction):** None of the 6 DSL ops carries replacement body text (`title` populates chapter/TOC metadata only; `relink_footnote` updates `note_id`/`target_href` without rewriting marker glyphs). Every valid op preserves immutable leaf payloads:
- `split_chapter`, `relabel_block`, `set_toc`, `relink_footnote`: edit distance $d = 0$.
- `drop_hf`: removes only $H_v$, so $\pi(B_0 \setminus H_v)$ has $d = 0$.
- `merge_paragraph(l, r, join_mode)`: concatenates leaf payloads; `space`/`direct` add $0$ chars under $\pi$, and `dehyphenate` strips **at most 1** trailing `{'-', '\u{00AD}', '\u{2010}'}` at the seam ($d \le 1$).

Let $k_{\text{dehyph}}$ be the count of `dehyphenate` merges and $N = |\pi(B_0 \setminus H_v)|$. Then:
$$\mathrm{NES}\big(\pi(B_0 \setminus H_v), \pi(B_1)\big) = 1 - \frac{d_{\text{lev}}}{\max(|X|, |Y|)} \ge 1 - \frac{k_{\text{dehyph}}}{N} \ge 0.995$$
whenever $k_{\text{dehyph}} / N \le 0.005$ (typical books: `0.02%–0.2%`). If $k_{\text{dehyph}} / N > 0.005$, the guard checks that every stripped char is strictly in `{'-', '\u{00AD}', '\u{2010}'}`, keeping non-hyphen body text `1.000` invariant.

**`O(N)` verification (ARM64-safe, avoids `O(N²)` Levenshtein matrix on 300K chars):**
1. **Leaf-ID conservation & order:** every immutable leaf ID in $B_0 \setminus H_v$ appears **exactly once** in $B_1$ in strictly non-decreasing source `(page_num, block_idx)` order (no silent drops, duplications, or reordering).
2. **Per-merge exact string identity:** `merged_leaf == strip_optional_seam_hyphen(l) + sep + r`.
3. **Graph/schema checks:** valid existing IDs; disjoint `drop_hf` vs mutated IDs; `merge_paragraph` only on adjacent `Paragraph` pairs (skipping `PageBreak`/`Figure`/`Table`/dropped $H_v$); DAG linearity (`in_deg <= 1`, `out_deg <= 1`, no cycles); `human_locked` immutable; `set_toc` monotonic & non-empty; `relink_footnote` has `ref != def`, `def` is/relabeled `FootnoteDef`, normalized marker matches `label`.

**Two-level atomic fallback:** Any JSON/schema error, leaf-conservation failure, or `> 20%` rejected ops triggers **full transaction rollback** to zero-loss minimal assembly (all blocks kept, PDF outline `>= 2` or `H1` split only, page-number lines only, tagged `degraded_structure = true`). Isolated bad semantic ops (e.g., 1 inadmissible ID inside a `drop_hf` batch) reject **that op atomically** without partial mutation.

### 2.4 T8 Minimal-HITL Multi-Model Arbitration State Machine

```mermaid
stateDiagram-v2
    [*] --> S0_Primary: Fast page VLM + Tier 0 + Tier 1 (d1.3-ultra)
    S0_Primary --> AutoAccepted: All Tier 0 & Tier 1 pass
    S0_Primary --> S2a_Spark: Tier 0 fail | Tier 1 uncertain | LengthExhausted
    S2a_Spark --> AutoAccepted: NES(P0,P1)>=0.96 & crit_tok_eq & Tier0 pass (Consensus-2)
    S2a_Spark --> S2b_Wonder: Disagree | !crit_tok_eq | both fail Tier0 (cap <=5% pages)
    S2b_Wonder --> AutoAccepted: Majority NES>=0.96 & crit_tok_eq & Tier0 pass (Consensus-3)
    S2b_Wonder --> ReviewLater: 3-way conflict | digit/currency mismatch | cap hit
    AutoAccepted --> PackCompleted
    ReviewLater --> PackCompleted: Non-blocking EPUB ready + RAM evicted
    PackCompleted --> [*]: Optional user review triggers lazy rebuild
```

- **Anchor-poisoning break:** `S2a_Spark` flips anchor mode (`Anchored` → `ImageOnly` or vice versa) and runs independently from `P0`.
- **Hard financial/digit rule:** Use `extract_critical_tokens` (`tier0.rs:244`). If currency/numeric/percent tokens (`₩`, `$`, `€`, `¥`, `%`, quantities) differ between `P2` and **both** `P0` and `P1`, **never auto-accept** even if `NES >= 0.98` (a single flipped digit like `10,000` vs `100,000` scores `NES > 0.99`). Emit a non-blocking `Critical` Review-Later item and preserve the safer fallback (best Tier-0-passing candidate or cropped raster).
- **Non-blocking UX contract:** Once EPUB packs, transition directly to `JobStatus::Completed` with `review_badge_count: k` (no `WaitingReview` stall, no auto-popup modal). Evict `epub_bytes`/`asset_bytes` immediately. The Studio displays a passive `"Review Later (k)"` pill opening a `P0 / P1 / P2` diff highlighting digit disagreements.
- **T8 metrics:**
  - `review_requests_per_100_pages = 100 * (# pages with >= 1 ReviewItem) / total_pages` — **Target: `< 2.0 / 100p`** (stretch `< 1.0`).
  - `auto_accept_precision = TP / (TP + FP)` (**Target: `>= 0.95`**, with critical digit `FP = 0`).
  - `auto_accept_recall = TP / (TP + FN)` (share of clean flagged pages successfully kept out of human queue).
  - `false_safe_rate` (auto-accepted critical digit/financial error; **hard pilot gate: `0`**).

---

## 3. Expected Quantitative Gain, Cost/Latency & ARM64 2GiB Fit

*Baseline (`BASE-v2`, `bfff141` on `test-book`, 8 books / 247p):* Book/100 **`63.70`** (TOC `0.341`, Stitch `26.2%`, HF Leak `3.8%`, NES `0.733`, Fig `100.0%`, EPUBCheck `7/8`), `3.49s/p`, **`$0.163/100p`**. Component headroom formula uses `book.rs` weights (`20/20/15/20/15/10`; weighted mean of rounded aggregates is `65.21`, delta vs `63.70` reflects per-book denominator differences).

| Dimension | Baseline (`bfff141`) | Projected T5 + T8 *(Hypothesis)* | Derivation / Notes |
|---|---|---|---|
| **TOC F1** (wt 20) | `0.341` (`6.82/20`) | `0.70–0.85` (**`+7.2..+10.2` pts**) | Full-book heading visibility eliminates `fallback_to_h2` & H3 drop bugs |
| **Stitch%** (wt 20) | `26.2%` (`5.24/20`) | `70–85%` (**`+8.8..+11.8` pts**) | Fixes blinded `fill_ratio`/`has_indent` bug with semantic seam context |
| **HF Leak%** (wt 15) | `3.8%` (`14.43/15`) | `< 1.0%` (**`+0.4` pts**; larger on scans) | Targets `book_ja_matcha_scan` (`15.0%`) & `book_ja_ruri` (`10.3%`) |
| **Text NES** (wt 20) | `0.733` (`14.66/20`) | `0.75–0.80` (**`+0.5..+1.5` pts**) | Indirect via seam dedup & HF cleanup; main CER gain comes from transcription model |
| **EPUBCheck** (wt 10) | `7/8` (`9.06/10`) | `8/8` (`+0..+0.9` pts) | Pending M0-AUDIT root cause of `book_ja_matcha_scan` 2 errors |
| **Mean Book/100** | **`63.70`** | **`78–84` (`+14..+20` pts)** | Projected on **same `ember-1.1` transcripts** — clears `pdf_craft` `64.33` decisively |
| **API Cost / 100p** | **`$0.163`** | **`$0.225`** (`spark`-T5) / **`$0.251`** (`wonder`-T5) | T5 `15K in / 2K out`: `$0.008` (`spark-1.3`) or `$0.035` (`wonder-1.0`). T8 (15% `spark` @ `$0.0019/p` + 3% `wonder` @ `$0.0083/p`): `+$0.054`. Hard cap worst-case (30%/5% + `wonder`-T5): `$0.297/100p` |
| **Latency / page** | `3.49s/p` + human stall | `~3.9–4.5s/p` + **`0s` human stall** | T5 = 1 tail call (`~0.10–0.25s/p` amortized); T8 overlaps page concurrency; serial seam HTTP calls removed |
| **ARM64 2GiB RAM** | Holds `epub_bytes` in `WaitingReview` | **Lower peak (−10 to −80 MiB/job)** | Zero local ML added. 200p skeleton `< 120 KiB`, DSL `< 32 KiB`, staged patch `< 2 MiB`, `O(N)` invariance check; immediate buffer eviction |

*(Token rates per `bench/research/api_client.py`: `ember-1.1` $0.15/$0.60, `spark-1.3` $0.35/$1.40, `wonder-1.0` $1.50/$6.00 per 1M in/out tokens.)*

---

## 4. Falsifiable Phase 1 Pilot Experiment (`<= $1.00` Budget)

### 4.1 Dataset (6 Dev Books, 164 Pages — Never Touch Sealed v2)

Use the 6 dev-split equivalents from `corpus/v2/dev` once `T0-CORPUS` completes (or, if run prior, the 6 exposed v1 books below covering KO/EN/JA/ZH, digital + scan, footnotes, HF leaks):

| Book ID | Pages | Lang / Type | Baseline Book/100 | Baseline Weak Spot |
|---|---:|---|---:|---|
| `book_ko_phwr_pcr` | 20 | KO digital multi-section | `68.97` | TOC `0.250`, Stitch `50%` |
| `book_ko_phwr_travel_scan` | 20 | KO scanned | `53.92` | TOC `0.154`, Stitch `0%` |
| `book_en_olmocr` | 33 | EN technical + footnotes | `68.94` | TOC `0.521`, Stitch `20%` |
| `book_ja_matcha_scan` | 20 | JA scanned | `48.35` | HF Leak `15.0%`, Stitch `0%`, EPUBCheck FAIL |
| `book_ja_ruri` | 39 | JA prose | `59.24` | HF Leak `10.3%`, Stitch `20%`, TOC `0.267` |
| `book_zh_hant_wp002` | 32 | ZH-Hant report | `75.64` | Stitch `20%`, HF Leak `3.1%` |

### 4.2 Arms & Budget (`$0.56` Warm / `$0.65` w/ Retry Buffer / `$0.92` Cold-Cache Worst Case `<= $1.00`)

1. **P1-A (T5 isolated ablation — cached `ember-1.1` page transcripts):**
   - `Arm 0`: Current heuristic assembly (`bfff141`, `$0.00`).
   - `Arm 1`: `spark-1.3` T5 DSL + `O(N)` guard (`~24K in / 3K out` total across 6 books ≈ `$0.013`; budgeted `$0.05` w/ prompt iterations).
   - `Arm 2`: `wonder-1.0` T5 DSL + `O(N)` guard (≈ `$0.054`; budgeted `$0.10` w/ iterations).
2. **P1-B (T8 arbitration pilot — ~35–40 flagged pages across 164p):**
   - `S2a` `spark-1.3` (max 40p, conservative 2.5K/1.8K tok = `$0.0034/p`): `<= $0.14`.
   - `S2b` `wonder-1.0` (max 15p, conservative 2.5K/1.8K tok = `$0.0146/p`): `<= $0.22`.
   - `d1.3-ultra` re-check: `<= $0.05`.
   - **Evaluation labels (dev-only oracle, never runtime):** label all ~40 flagged pages + 30 stratified auto-accepted pages (`n ≈ 70`) using M0-AUDIT / dev-only visual oracle to measure `auto_accept_precision`, `auto_accept_recall`, and `false_safe_rate`.
3. **Total cost:** `$0.56` sub-budget sum (`$0.65` incl. `$0.09` retry margin) warm cache; `+$0.27` if `ember-1.1` cache is cold (`~$0.83–$0.92 <= $1.00`).

### 4.3 Pre-Registered Go / No-Go Thresholds (Paired Bootstrap 95% CI, 10,000 Resamples)

| Experiment | GO Criterion (All Required) | KILL / Pivot Criterion |
|---|---|---|
| **P1-A (T5 DSL)** | `mean Δ Book/100 >= +6.0` with **95% CI lower bound `> 0`**; **≥ 2 of 3** structural metrics improve with CI `> 0` (`Δ TOC F1 >= +0.15`, `Δ Stitch% >= +25 pp`, `Δ HF Leak% <= -1.0 pp` or non-inferior where `0%`); **100%** committed books pass `NES >= 0.995` and body/financial `crit_tok` recall loss `= 0%` (excluding verified folios); `Δ Cost/100p <= +$0.05` (pick `spark-1.3` if within `±1.5` pts of `wonder-1.0`) | Both `spark-1.3` and `wonder-1.0` fail `Δ Book/100 >= +4.0` (or CI crosses `0`), **OR** atomic rollback rate `> 25%` → kill T5 and patch deterministic bugs (`pipeline.rs:823-830`) directly |
| **P1-B (T8 Arbiter)** | `review_requests_per_100_pages < 2.0` (at `2/164 = 1.22%`, Wilson 95% CI `[0.34%, 4.34%] <= 5.0%`); `auto_accept_precision >= 0.95` (at `67/70 = 95.7%`, Wilson CI `[88.1%, 98.5%]`); **`false_safe_rate = 0/n`** on critical digits/currency; total cost `<= $0.27/100p` | `review_requests_per_100_pages >= 5.0`, **OR** `>= 1` critical digit error auto-accepted, **OR** `auto_accept_precision < 0.90` → disable T8 auto-accept in default mode; retain non-blocking UX + single-step Spark repair |

**Statistical-power caveat:** `n = 6` books detects large `+10..+20` pt structural gains cleanly but is underpowered for `< 3` pt model differences (`spark` vs `wonder`) or rare digit errors (`0/70` only bounds true error rate to Wilson 95% upper `5.2%`). Winning arm(s) must pass full `corpus/v2/dev` and single-shot `corpus/v2/sealed` validation in Phase 3 before becoming the default.
