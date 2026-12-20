# Phase 1 Ruler Upgrade (`eval-ruler-v2.1`: Level-Aware TOC, Negative Seam Scoring, Source-File SHA-256, Separate Timeout & Review Telemetry)

> **Date:** 2026-12-20  
> **Branch:** `m2/p1-ruler-v21`  
> **Ruler Version:** `eval-ruler-v2.1` *(supersedes `eval-ruler-v2.0`, spec hash `31830e94b6f596a08a31940259d2eb04c05308a070ee9fdb6b2bb295fde66e36`)*  
> **Rust Source SHA-256 (`rust_ruler_sha256`):** `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f` *(framed hash of `crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}` — verified identical between Rust `ruler_sha256()` and Python `rust_ruler_sha256()`)*  
> **Python Source SHA-256 (`python_ruler_sha256`):** `153947ac5df84647e2a7bba21c865202f10d83475803c10db00a706dff199fe6` *(SHA-256 of `bench/research/eval_sealed_v2.py`)*  
> **`FROZEN_V2.sha256` Seal:** Verified (`48` files, `0` sealed evaluations in both main and worktree logs)  
> **External API Spend:** `$0.00` (`0` API calls; `corpus/v2/test/` untouched; runtime crates untouched)

---

## 1. Summary of Ruler Changes (`v2.0` → `v2.1`, `advice-23` A1/A2/A3/A5-iv)

1. **A1 — Level-Aware `toc_hierarchy` Scoring** (`adapter.rs`, `book.rs`, `eval_sealed_v2.py`):
   - Extracted `(level, title)` directly from nested `<ol>` depth inside `<nav epub:type="toc">` / `role="doc-toc"` (`1` = top-level `<ol>/<li>`, `2` = nested `<ol>/<li>`, `3` = 3rd level). Retained `toc_entries` synced for legacy callers.
   - When `truth.toc_hierarchy` is non-empty:
     - **`toc_h1_f1`**: level-1 `nav` entries vs level-1 GT entries (`toc_hierarchy` where `level == 1`, falling back to `expected_chapters`).
     - **`toc_full_f1`**: level-aware optimal assignment across all `toc_hierarchy` entries (`|Δlevel| == 0` → `1.0`, `|Δlevel| == 1` → `0.5` partial credit, `|Δlevel| >= 2` or unmatched → `0.0`; title threshold `>= 0.65`, tie-broken by `title_sim`).
     - **Composite `toc_chapter_f1`**: `0.5 * toc_h1_f1 + 0.5 * toc_full_f1` when `toc_hierarchy` contains multi-level entries (`level > 1`), and `toc_h1_f1` when only level-1 entries exist. Both `toc_h1_f1` and `toc_full_f1` are emitted in JSON and Markdown reports.
   - When `truth.toc_hierarchy` is empty (legacy `v1/test-book`), falls back to flat `expected_chapters` vs all `nav` titles (`toc_full_f1 = None`), keeping legacy tool comparisons unbiased (`pdf_craft`/`mineru`/`marker`/`docling` wrap book title at depth 1 and chapters at depth 2).
   - Unit-test proof (`v2d_ko_essay_1col` shape, 4 L1 + 8 L2):
     - Perfect hierarchical nav: `toc_h1_f1 = 1.000`, `toc_full_f1 = 1.000`, **combined = `1.000`** *(was `0.500` in flat `v2.0`)*.
     - Stripping all 8 subsections: `toc_h1_f1 = 1.000`, `toc_full_f1 = 0.500`, **combined = `0.750`** *(drops instead of gaming upward)*.
     - Flattening all 12 entries to level 1: `toc_h1_f1 = 0.500`, `toc_full_f1 = 0.667`, **combined = `0.583`**.
2. **A2 — `negative_non_stitch_seams` Scored Inside `Book/100`** (`book.rs`, `eval_sealed_v2.py`):
   - Added `neg_non_stitch_acc = 1 - over_merged / total_neg` and combined `stitch_score` (weight `20` in `Book/100`):
     - Both positive & negative present: `stitch_score = 0.65 * pos_stitch_rate + 0.35 * neg_non_stitch_acc`.
     - Only positive present (`v1/test-book`): `stitch_score = pos_stitch_rate`.
     - Only negative present (`v2d_ko_journal_mixed`, `v2d_real_ko_healing_agri_scan`): `stitch_score = neg_non_stitch_acc`.
     - Both empty: `None` (excluded from denominator).
   - Unit-test proof: blind over-merging into one paragraph gives `pos = 1.000`, `neg = 0.000`, **`stitch_score = 0.650`** (`-7.0` Book/100 pts penalty vs `1.000`).
   - All three fields (`cross_page_stitch_rate`, `neg_non_stitch_acc`, `stitch_score`) are explicitly reported in JSON and Markdown.
3. **A5-iv — True Source-Code SHA-256** (`metrics.rs`, `lib.rs`, `eval_sealed_v2.py`):
   - Replaced static constant-string hashing with deterministic SHA-256 over the actual scoring source files:
     - Rust (`ruler_sha256()`): hashes `include_str!("book.rs")`, `include_str!("metrics.rs")`, `include_str!("adapter.rs")` with filename + u64-BE length framing. Unit test verifies byte-exact match against the files on disk.
     - Python (`eval_sealed_v2.py`): emits both `python_ruler_sha256` (SHA-256 of `eval_sealed_v2.py` bytes) and `rust_ruler_sha256` (identical framed hash of `crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}`).
4. **A3 — Separate Timeout/Failure Reporting & `reviews_per_100p` Split** (`run_v2_dev_eval.py`):
   - Timeouts (`exit_code == 124`) and failures (`exit_code not in (0, 124)`) are **never folded as `0.0`** into dev means. Every slice table reports `OK/Tot`, `TO/Fail`, and `Completed Mean` side by side (`gate_zero_timeouts = (timeouts == 0)`).
   - Paired bootstrap compares completed-only matched books and records `excluded_incomplete`.
   - Added `reviews_per_100p` split by `digital` vs `scan` (over completed pages), `reviews_by_kind` / `reviews_by_rule_key` / `reviews_by_severity` from `cli_*/events.jsonl`, and `failed_checks_by_name` proxy breakdown from `reports/*.report.json` when `events.jsonl` is unavailable.
   - Preserved original `exit_code` (e.g., `124`) during `--score-only` runs when an output EPUB is missing.

---

## 2. Re-Scored `corpus/v1/test-book` (All 7 Tools, 8 Books / 247 Pages — Zero API Cost)

Re-scored saved EPUBs from `bench/results/v3-test-book-final/` with `unspine eval-book` (`epubcheck=SKIP`, matching `v2.0` run):

| Tool | Packaging | `v2.0` Comp/100 | **`v2.1` Comp/100** | Δ | `v2.1` TOC F1 (`H1` / `Full`) | `v2.1` Pos / Neg / Stitch% | Text NES |
|---|---|---:|---:|---:|---|---|---:|
| `pdf_craft` (`deepseek-ai/DeepSeek-OCR`) | `Native EPUB3` | 64.31 | **64.31** | `0.00` | `0.315` (`0.315` / `N/A`) | `43.8%` / `N/A` / `43.8%` | 0.643 |
| `unspine` (`muse-ember-1.1`) | `Native EPUB3` | 62.53 | **62.53** | `0.00` | `0.345` (`0.345` / `N/A`) | `28.8%` / `N/A` / `28.8%` | 0.733 |
| `mineru_standard` (+pandoc wrap) | `(+pandoc wrap)` | 48.77 | **48.77** | `0.00` | `0.304` (`0.304` / `N/A`) | `10.0%` / `N/A` / `10.0%` | 0.665 |
| `docling` (+pandoc wrap) | `(+pandoc wrap)` | 46.49 | **46.49** | `0.00` | `0.243` (`0.243` / `N/A`) | `2.5%` / `N/A` / `2.5%` | 0.592 |
| `mineru_flash` (+pandoc wrap) | `(+pandoc wrap)` | 46.02 | **46.02** | `0.00` | `0.333` (`0.333` / `N/A`) | `11.2%` / `N/A` / `11.2%` | 0.662 |
| `marker` (+pandoc wrap) | `(+pandoc wrap)` | 45.70 | **45.70** | `0.00` | `0.256` (`0.256` / `N/A`) | `18.8%` / `N/A` / `18.8%` | 0.751 |
| `pdftotext_pandoc` | `(+pandoc wrap)` | 23.02 | **23.02** | `0.00` | `0.000` (`0.000` / `N/A`) | `0.0%` / `N/A` / `0.0%` | 0.632 |

- **Zero regression / zero bias on legacy flat truth:** All 7 tools are identical to `0.00` points vs `eval-ruler-v2.0`; `unspine` vs `pdf_craft` remains `-1.78` (`95% CI [-8.40, +3.03]`, `5-0-3`, `Statistically Tied (동급)`).

---

## 3. Re-Scored `BASE-v2-LIVE` (`corpus/v2/dev`, 24 Books — Zero API Cost, EPUBCheck ON)

Re-scored saved EPUBs from `bench/research/raw/base_v2_live/epubs/` with `eval-ruler-v2.1` + `bench/.tools/epubcheck/epubcheck.jar`.

### Slice Summary (`v2.0` Zero-Folded vs `v2.0` Completed-Only vs `v2.1` Completed-Only)

| Slice | OK/Tot | TO/Fail | `v2.0` Folded | `v2.0` Completed | **`v2.1` Completed** | Δ (`v2.1-v2.0` ok) | `v2.1` TOC F1 (`H1` / `Full`) | `v2.1` Stitch (`+Pos` / `-Neg`) |
|---|---:|---:|---:|---:|---:|---:|---|---|
| **All dev** | 23/24 | 1/0 | 76.83 | 80.17 | **85.53** | **`+5.35`** | `0.607` (`0.523` / `0.716`) | `85.6%` (`76.6%` / `98.6%`) |
| `dev-A` (tuning) | 15/16 | 1/0 | 76.17 | 81.25 | **87.13** | `+5.88` | `0.599` (`0.494` / `0.714`) | `90.6%` (`84.6%` / `97.8%`) |
| `dev-B` (holdout) | 8/8 | 0/0 | 78.15 | 78.15 | **82.52** | `+4.38` | `0.623` (`0.577` / `0.721`) | `76.3%` (`63.5%` / `100.0%`) |
| **Track A: `synthetic_exact`** | 16/16 | 0/0 | 84.24 | 84.24 | **91.93** | **`+7.69`** | `0.751` (`0.649` / `0.853`) | `92.2%` (`88.3%` / `97.9%`) |
| **Track B: `real_public`** *(pre-v2.1 GT)* | 7/8 | 1/0 | 62.01 | 70.86 | **70.88** | `+0.02` | `0.277` (`0.235` / `0.404`) | `70.6%` (`47.2%` / `100.0%`) |
| `ko` | 10/11 | 1/0 | 74.13 | 81.55 | **86.03** | `+4.49` | `0.592` (`0.525` / `0.711`) | `90.2%` (`81.2%` / `100.0%`) |
| `non_ko` | 13/13 | 0/0 | 79.11 | 79.11 | **85.14** | `+6.02` | `0.619` (`0.522` / `0.720`) | `82.0%` (`73.7%` / `97.4%`) |
| `digital` | 15/16 | 1/0 | 75.30 | 80.32 | **84.92** | `+4.60` | `0.563` (`0.456` / `0.689`) | `87.7%` (`81.0%` / `97.8%`) |
| `scan` | 8/8 | 0/0 | 79.89 | 79.89 | **86.66** | `+6.77` | `0.689` (`0.649` / `0.767`) | `81.7%` (`67.9%` / `100.0%`) |

- **Sim-to-Real Gap (`Synth - Real`, completed-only):** `v2.0` `+13.38` → `v2.1` **`+21.05`** (`TOC +0.474`, `H1 +0.414`, `Full +0.449`, `Pos Stitch +41.1%p`, `Neg Acc -2.1%p`, `Stitch Score +21.6%p`, `HF Leak -1.9%p`, `NES +0.327`, `Media +2.5%p`). *(Note: `v2.0` zero-folded gap was `+22.24` because the `v2d_real_ko_phwr_workforce` timeout was folded as `0.0`.)*
- **Timeout Gate (`timeouts == 0`):** **`FAIL`** (`1` timeout: `v2d_real_ko_phwr_workforce`, `exit=124`; `0` non-timeout failures).

### Key Diagnostic Findings Exposed by `v2.1`

1. **`synthetic_exact` flat-TOC penalty eliminated (`+7.69` pts):** Books with well-nested EPUB3 TOCs jumped to realistic scores (`v2d_ko_twoup_scan` `87.49 → 98.17`, `v2d_ko_tables_report` `87.50 → 96.15`, `v2d_ko_monograph_scan` `86.06 → 96.01`, `v2d_ko_essay_1col` `82.52 → 91.34`).
2. **Missing-`<h1>`-in-`nav.xhtml` pinpointed cleanly:** `v2d_en_acad_2col` (`H1 = 0.000`, `Full = 0.762`), `v2d_ko_journal_mixed` (`H1 = 0.000`, `Full = 0.636`), and `v2d_en_book_1col` (`H1 = 0.000`, `Full = 0.522`) now clearly separate missing top-level chapters from preserved subsections.
3. **Pre-v2.1 flattened `real_public` GT exposed:** Four `real_public` books dropped under strict level-1 matching (`v2d_real_ko_local_creators` `0.889 → 0.333`, `v2d_real_ko_healing_agri_scan` `0.571 → 0.250`, `v2d_real_ko_phwr_walk_scan` `0.400 → 0.000`, `v2d_real_ja_vqa_gaze` `0.125 → 0.000`) because their pre-v2.1 truth files list subsections as `level=1` even though the EPUB correctly nested them at `level=2` (e.g., `v2d_real_ko_local_creators` emits `제1장 서론` at L1 and `제1절`/`1.`/`2.` at L2). Awaits `P1-2A`/`P1-2B` non-circular GT rebuild.
4. **Over-merge penalty working as intended:** `v2d_zhs_book_digital` (`Pos = 100.0%`, `Neg = 66.7%`) dropped from `100.0%` to `88.3%` stitch score.

### A3 Review Rate Split & Failed-Check Proxy (`BASE-v2-LIVE`, 23 Completed Books / 228p)

| Metric | Value |
|---|---:|
| `reviews_per_100p` (All completed) | **`253.07`** (`577` / `228p`) |
| `reviews_per_100p` — Digital | **`262.58`** (`407` / `155p`) |
| `reviews_per_100p` — Scan | **`232.88`** (`170` / `73p`) |
| `reviews_by_kind` (`events.jsonl`) | *(unavailable — `jobs/` cache not retained for `BASE-v2-LIVE`; live `run_v2_dev_eval.py` populates automatically)* |

*Failed page checks (`report.json` proxy across 23 finished books):* `slot_accounting_bijection`: `128`, `transcription_complete`: `114`, `overall_fidelity`: `104`, `crit_tok_f1`: `99`, `reading_order_correct`: `79`, `needs_human_review`: `25`, `footnote_bijection`: `16`, `crop_includes_body_or_caption`: `8`, `crop_clips_content`: `3`, `tc_sc_drift`: `1`.

### Per-Book `v2.0` → `v2.1` Comparison (All 24 Dev Books)

| Book ID | `exit` | `v2.0` | **`v2.1`** | Δ | `v2.0` TOC → `v2.1` TOC (`H1` / `Full`) | `v2.0` Pos/Neg → `v2.1` Stitch% |
|---|---:|---:|---:|---:|---|---|
| `v2d_en_acad_2col` | 0 | 80.00 | **87.62** | `+7.62` | `0.000 → 0.381` (`0.000` / `0.762`) | `100.0% / 100.0% → 100.0%` |
| `v2d_en_book_1col` | 0 | 76.07 | **82.21** | `+6.14` | `0.000 → 0.261` (`0.000` / `0.522`) | `100.0% / 100.0% → 100.0%` |
| `v2d_en_degraded_scan` | 0 | 85.00 | **93.33** | `+8.33` | `0.250 → 0.667` (`0.500` / `0.833`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ja_tategaki_digital` | 0 | 84.90 | **89.02** | `+4.12` | `1.000 → 1.000` (`1.000` / `1.000`) | `50.0% / 100.0% → 67.5%` |
| `v2d_ja_tategaki_scan` | 0 | 73.95 | **82.54** | `+8.59` | `0.800 → 0.903` (`0.889` / `0.917`) | `25.0% / 100.0% → 51.2%` |
| `v2d_ko_essay_1col` | 0 | 82.52 | **91.34** | `+8.82` | `0.375 → 0.750` (`0.667` / `0.833`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ko_journal_mixed` | 0 | 82.07 | **86.30** | `+4.24` | `0.286 → 0.318` (`0.000` / `0.636`) | `N/A / 100.0% → 100.0%` |
| `v2d_ko_law_statute` | 0 | 86.54 | **93.38** | `+6.85` | `0.400 → 0.742` (`0.667` / `0.818`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ko_monograph_scan` | 0 | 86.06 | **96.01** | `+9.95` | `0.500 → 0.923` (`0.889` / `0.957`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ko_tables_report` | 0 | 87.50 | **96.15** | `+8.64` | `0.471 → 0.903` (`0.889` / `0.917`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ko_tech_2col` | 0 | 86.62 | **95.03** | `+8.41` | `0.353 → 0.773` (`0.667` / `0.880`) | `100.0% / 100.0% → 100.0%` |
| `v2d_ko_twoup_scan` | 0 | 87.49 | **98.17** | `+10.68` | `0.471 → 0.924` (`0.889` / `0.960`) | `100.0% / 100.0% → 100.0%` |
| `v2d_real_en_sae_annot` | 0 | 81.73 | **85.92** | `+4.19` | `0.353 → 0.562` (`0.444` / `0.680`) | `100.0% / 100.0% → 100.0%` |
| `v2d_real_ja_vqa_gaze` | 0 | 73.99 | **71.49** | `-2.50` | `0.125 → 0.000` (`0.000` / `0.062`) | `100.0% / 100.0% → 100.0%` |
| `v2d_real_ko_healing_agri_scan` | 0 | 81.70 | **78.93** | `-2.77` | `0.571 → 0.250` (`0.250` / `0.357`) | `N/A / 100.0% → 100.0%` |
| `v2d_real_ko_local_creators` | 0 | 79.29 | **70.33** | `-8.95` | `0.889 → 0.333` (`0.333` / `0.556`) | `50.0% / 100.0% → 67.5%` |
| `v2d_real_ko_phwr_walk_scan` | 0 | 55.69 | **54.69** | `-1.00` | `0.400 → 0.000` (`0.000` / `0.200`) | `0.0% / 100.0% → 35.0%` |
| `v2d_real_ko_phwr_workforce` | 124 | EXCL (0.00) | **TIMEOUT** | — | `TIMEOUT (excluded from means)` | `TIMEOUT` |
| `v2d_real_zhs_pubchoice` | 0 | 68.13 | **74.51** | `+6.39` | `0.375 → 0.461` (`0.286` / `0.636`) | `33.3% / 100.0% → 56.7%` |
| `v2d_real_zht_steel_asean` | 0 | 55.51 | **60.29** | `+4.78` | `0.444 → 0.333` (`0.333` / `0.333`) | `0.0% / 100.0% → 35.0%` |
| `v2d_zhs_book_digital` | 0 | 88.57 | **92.33** | `+3.76` | `0.429 → 0.733` (`0.667` / `0.800`) | `100.0% / 66.7% → 88.3%` |
| `v2d_zhs_mono_scan` | 0 | 89.58 | **98.03** | `+8.45` | `0.500 → 0.923` (`0.889` / `0.957`) | `100.0% / 100.0% → 100.0%` |
| `v2d_zht_book_digital` | 0 | 91.42 | **97.88** | `+6.46` | `0.571 → 0.894` (`0.889` / `0.900`) | `100.0% / 100.0% → 100.0%` |
| `v2d_zht_mono_scan` | 0 | 79.62 | **91.57** | `+11.95` | `0.500 → 0.923` (`0.889` / `0.957`) | `50.0% / 100.0% → 67.5%` |

---

## 4. Rust ↔ Python Parity Spot-Check (`EPUBCheck` ON)

| Book ID | Rust `Book/100` | Python `Book/100` | `TOC F1` (`H1` / `Full`) | `Pos / Neg / Stitch%` |
|---|---:|---:|---|---|
| `v2d_en_acad_2col` | **87.62** | **87.62** | `0.381` (`0.000` / `0.762`) — exact | `100.0% / 100.0% / 100.0%` — exact |
| `v2d_ko_essay_1col` | **91.34** | **91.34** | `0.750` (`0.667` / `0.833`) — exact | `100.0% / 100.0% / 100.0%` — exact |
| `v2d_zhs_book_digital` | **92.33** | **92.33** | `0.733` (`0.667` / `0.800`) — exact | `100.0% / 66.7% / 88.3%` — exact |
| `v2d_real_ko_local_creators` | 67.78 | 70.33 | `0.333` (`0.333` / `0.556`) — exact | Rust `33.3% / 100.0% / 56.7%` vs Py `50.0% / 100.0% / 67.5%` *(pre-existing `v2.0` noteref-in-`<p>` parser diff on `seam_p7_p8`)* |

- `rust_ruler_sha256` matches Rust binary's `ruler_sha256()` byte-for-byte (`a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`).

---

## 5. Verification

- `cargo test -p unspine-eval`: **26 passed, 0 failed**.
- `cargo clippy -p unspine-eval --all-targets -- -D warnings`: **0 warnings, 0 errors**.
- `cargo build -p unspine-app --bin unspine`: **0 warnings, 0 errors**.
- `eval_sealed_v2.py` `--self-test` (verified against main checkout's gitignored PDFs): `SELF-TEST PASSED`, `FROZEN_V2.sha256` verified (`48` files), `0` sealed evaluations in main and worktree logs.
- `python3 -m py_compile bench/research/eval_sealed_v2.py bench/research/run_v2_dev_eval.py`: OK.
