# Phase 1 Tool-Agnostic Eval Ruler & Frozen `dev-A` / `dev-B` Split (`P1-RULER`)

> **Date:** 2026-12-20  
> **Branch:** `m2/p1-ruler`  
> **Ruler Version:** `eval-ruler-v2.0`  
> **Ruler SHA-256:** `31830e94b6f596a08a31940259d2eb04c05308a070ee9fdb6b2bb295fde66e36` (verified byte-for-byte identical between `crates/unspine-eval/src/metrics.rs` and `bench/research/eval_sealed_v2.py`)  
> **`dev-A` / `dev-B` Split SHA-256:** `d3f97e546a99d49d7acd1f1f6896cad44710db19c10f6206a863654bea8241f9` (`corpus/v2/dev_split.json`)  
> **`FROZEN_V2.sha256` Seal:** Verified (`48` files, `0` sealed evaluations recorded)  
> **External API Spend:** `$0.00` (`0` API calls; `corpus/v2/test/` untouched)

---

## 1. Frozen `dev-A` / `dev-B` Split (`corpus/v2/dev_split.json`)

The 24 `corpus/v2/dev/` books (244 physical pages / 250 logical pages) are partitioned deterministically into disjoint tuning (`dev-A`) and GATE-1 holdout (`dev-B`) splits:

| Split | Books | Physical / Logical Pages | Track (`synth` / `real`) | Lang (`ko` / `en` / `ja` / `zh_hans` / `zh_hant`) | Mode (`digital` / `scan` / `2-up`) | Pos / Neg Seams | Tables / Figs / FNs |
|---|---:|---:|---|---|---|---:|---:|
| **`dev-A`** (tuning & parallel experiments) | **16** | 160 / 160 | 12 / 4 | 7 / 3 / 2 / 2 / 2 | 11 / 5 / 0 | 39 / 69 (`2` zero-seam books) | 33 / 15 / 46 |
| **`dev-B`** (GATE-1 holdout confirmation) | **8** | 84 / 90 | 4 / 4 | 4 / 1 / 1 / 1 / 1 | 5 / 3 / 1 | 28 / 33 (`0` zero-seam books) | 14 / 9 / 19 |
| **Total (`dev`)** | **24** | 244 / 250 | 16 / 8 | 11 / 4 / 3 / 3 / 3 | 16 / 8 / 1 | 67 / 102 | 47 / 24 / 65 |

`advice-20` Condition 4 verification on **`dev-B`**:
- Korean books: **`4 >= 3`** (`v2d_real_ko_phwr_walk_scan`, `v2d_real_ko_local_creators`, `v2d_ko_twoup_scan`, `v2d_ko_tables_report`)
- `real_public` books: **`4 >= 3`** (`v2d_real_ko_phwr_walk_scan`, `v2d_real_ko_local_creators`, `v2d_real_en_sae_annot`, `v2d_real_zhs_pubchoice`)
- Includes authentic-layout Korean scan (`v2d_real_ko_phwr_walk_scan`), 2-up spread scan (`v2d_ko_twoup_scan`), vertical-rl Japanese ruby scan (`v2d_ja_tategaki_scan`), and dense tables (`v2d_ko_tables_report`).

### Exact Book Membership

| Split | `book_id` | Track | Lang | Mode | Pages (Log.) | Chapters | `+Seam / -Seam` | Tables / Figs / FNs |
|---|---|---|---|---|---:|---:|---:|---:|
| `dev-A` | `v2d_en_acad_2col` | `synthetic_exact` | `en` | digital | 7 | 4 | 2 / 3 | 2 / 2 / 4 |
| `dev-A` | `v2d_en_book_1col` | `synthetic_exact` | `en` | digital | 12 | 4 | 4 / 6 | 0 / 0 / 4 |
| `dev-A` | `v2d_en_degraded_scan` | `synthetic_exact` | `en` | scan | 6 | 5 | 1 / 3 | 2 / 1 / 3 |
| `dev-A` | `v2d_ja_tategaki_digital` | `synthetic_exact` | `ja` | digital | 10 | 4 | 4 / 5 | 0 / 0 / 3 |
| `dev-A` | `v2d_ko_essay_1col` | `synthetic_exact` | `ko` | digital | 14 | 4 | 5 / 5 | 0 / 0 / 5 |
| `dev-A` | `v2d_ko_journal_mixed` | `synthetic_exact` | `ko` | digital | 6 | 5 | 0 / 5 | 3 / 2 / 3 |
| `dev-A` | `v2d_ko_law_statute` | `synthetic_exact` | `ko` | digital | 12 | 4 | 6 / 4 | 2 / 0 / 5 |
| `dev-A` | `v2d_ko_monograph_scan` | `synthetic_exact` | `ko` | scan | 9 | 4 | 3 / 4 | 0 / 0 / 4 |
| `dev-A` | `v2d_ko_tech_2col` | `synthetic_exact` | `ko` | digital | 7 | 5 | 2 / 3 | 3 / 3 / 4 |
| `dev-A` | `v2d_real_ja_vqa_gaze` | `real_public` | `ja` | digital | 12 | 4 | 1 / 4 | 5 / 4 / 0 |
| `dev-A` | `v2d_real_ko_healing_agri_scan` | `real_public` | `ko` | scan (`real_layout_rasterized`) | 12 | 5 | 0 / 4 | 2 / 0 / 0 |
| `dev-A` | `v2d_real_ko_phwr_workforce` | `real_public` | `ko` | digital | 16 | 9 | 6 / 4 | 3 / 0 / 0 |
| `dev-A` | `v2d_real_zht_steel_asean` | `real_public` | `zh_hant` | digital | 12 | 4 | 1 / 4 | 6 / 1 / 1 |
| `dev-A` | `v2d_zhs_book_digital` | `synthetic_exact` | `zh_hans` | digital | 9 | 4 | 1 / 6 | 3 / 2 / 4 |
| `dev-A` | `v2d_zhs_mono_scan` | `synthetic_exact` | `zh_hans` | scan | 8 | 4 | 1 / 5 | 1 / 0 / 3 |
| `dev-A` | `v2d_zht_mono_scan` | `synthetic_exact` | `zh_hant` | scan | 8 | 4 | 2 / 4 | 1 / 0 / 3 |
| `dev-B` | `v2d_ja_tategaki_scan` | `synthetic_exact` | `ja` | scan | 10 | 4 | 4 / 5 | 0 / 0 / 3 |
| `dev-B` | `v2d_ko_tables_report` | `synthetic_exact` | `ko` | digital | 8 | 4 | 1 / 5 | 7 / 2 / 4 |
| `dev-B` | `v2d_ko_twoup_scan` | `synthetic_exact` | `ko` | 2-up scan | 6 (12) | 4 | 4 / 6 | 0 / 0 / 4 |
| `dev-B` | `v2d_real_en_sae_annot` | `real_public` | `en` | digital | 12 | 6 | 1 / 4 | 2 / 4 / 0 |
| `dev-B` | `v2d_real_ko_local_creators` | `real_public` | `ko` | digital | 14 | 4 | 6 / 4 | 0 / 0 / 3 |
| `dev-B` | `v2d_real_ko_phwr_walk_scan` | `real_public` | `ko` | scan (`real_layout_rasterized`) | 14 | 9 | 5 / 4 | 0 / 2 / 1 |
| `dev-B` | `v2d_real_zhs_pubchoice` | `real_public` | `zh_hans` | digital | 12 | 5 | 6 / 2 | 2 / 0 / 0 |
| `dev-B` | `v2d_zht_book_digital` | `synthetic_exact` | `zh_hant` | digital | 8 | 4 | 1 / 3 | 3 / 1 / 4 |

---

## 2. Tool-Agnostic Ruler Changes (`eval-ruler-v2.0`)

Applied identically to `crates/unspine-eval/src/{metrics,book,report,lib}.rs` and `bench/research/eval_sealed_v2.py`:

1. **Cross-page stitch grapheme distance (`<= 24` chars):** Replaced UTF-8 byte offset (`str::find <= 20` bytes, which penalized 3-byte CJK chars 3× vs ASCII) with minimum Unicode grapheme distance (`<= 24` graphemes) across all occurrences of `tail`.
2. **Fullwidth CJK punctuation & list-marker folding (match-only):** Fold `．`→`.`, `，`→`,`, `；`→`;`, `：`→`:`, `（`→`(`, `）`→`)`, `＆`→`&` and strip optional leading `^\d{1,3}[.)．]\s+` from `seam.head` strictly during stitch/heading matching (preserving fullwidth punctuation in `canonicalize_cjk_text`).
3. **CJK & numeric heading matching:** Extended `CHAPTER_PREFIX_RE` to strip Korean (`제N장`/`제N절`), JA/ZH (`第N章`/`節`/`講`/`篇`/`回`...), Chinese numeral bullets (`一、`, `壹、`), and bare hierarchical numeric prefixes (`18 结论`, `4.2 Analysis`, max 3 digits so 4-digit years stay intact). Allowed 2–3 char pure-CJK heading matches (`结论`, `결론`, `序言`, `摘要`) via `contains_bonus = 0.80` strictly when exact or start/end-bounded within `short_len + 6` chars (rejecting long noisy sentence fragments and 2-char ASCII substrings).
4. **Empty-GT exclusion (zero vacuous `1.000`):** Empty `expected_chapters`, `sample_cross_page_seams`, `negative_non_stitch_seams`, `running_hf_patterns`, and `reference_text_pages` now return `None` (`N/A` in reports), excluded from both `book_composite_100` denominators and tool summary averages.
5. **Empty-GT CER explosion guard:** `compute_cer_stats` and `DocScore` record `cer: Option<f64>`, `gt_chars`, `edit_dist`, and `empty_gt_hallucination_chars`. Docs with `gt_chars == 0` are excluded from macro-mean CER, median CER, and length-weighted micro CER (`Σ edit_dist / Σ gt_chars`), and their hallucinated char counts are summed and reported separately.
6. **Eval-only Kangxi radical folding:** `canonicalize_cjk_text` folds all 214 Kangxi Radicals (`U+2F00..=U+2FD5`, verified 0-diff vs Unicode 15.0 NFKC) plus `U+2E9F`→`母` and `U+2EF3`→`龟` before NFC (no blind NFKC; `x² + y²` and Han IVS preserved). Raw output assertion `zero_kangxi` runs before canonicalization and remains strict.
7. **Deterministic ruler provenance:** `ruler_version` and `ruler_sha256` are emitted in `DocScore`, `BookScore`, `eval_sealed_v2.py` JSON outputs, and all Markdown report headers.

---

## 3. Before vs. After Ruler Fairness Check (`corpus/v1/test-book`, 8 Books / 247 Pages)

Re-scored existing `v3-test-book-final` EPUBs across all 7 tools with identical `epubcheck=SKIP` status using `target/release/unspine` (old ruler) vs `target/debug/unspine` (`eval-ruler-v2.0`):

### Summary by Tool (Old Ruler → `eval-ruler-v2.0`)

| Tool | Old Comp/100 | New Comp/100 | Δ Comp | Old → New TOC F1 | Old → New Stitch% | Text NES (unchanged) |
|---|---:|---:|---:|---|---|---:|
| `pdf_craft` (`DeepSeek-OCR`) | 63.27 | **64.31** | **`+1.04`** | `0.313 → 0.315` (`+0.002`) | `38.8% → 43.8%` (`+5.0%p`) | 0.643 |
| `unspine` (`muse-ember-1.1`) | 61.95 | **62.53** | **`+0.58`** | `0.341 → 0.345` (`+0.004`) | `26.2% → 28.8%` (`+2.6%p`) | 0.733 |
| `mineru_standard` (+pandoc wrap) | 47.66 | **48.77** | **`+1.11`** | `0.299 → 0.304` (`+0.005`) | `5.0% → 10.0%` (`+5.0%p`) | 0.665 |
| `docling` (+pandoc wrap) | 46.46 | **46.49** | **`+0.03`** | `0.242 → 0.243` (`+0.001`) | `2.5% → 2.5%` | 0.592 |
| `mineru_flash` (+pandoc wrap) | 45.92 | **46.02** | **`+0.10`** | `0.328 → 0.333` (`+0.005`) | `11.2% → 11.2%` | 0.662 |
| `marker` (+pandoc wrap) | 45.65 | **45.70** | **`+0.05`** | `0.253 → 0.256` (`+0.003`) | `18.8% → 18.8%` | 0.751 |
| `pdftotext_pandoc` | 23.02 | **23.02** | `0.00` | `0.000 → 0.000` | `0.0% → 0.0%` | 0.632 |

- **Fairness confirmed:** `mineru_standard` (`+1.11`) and `pdf_craft` (`+1.04`) benefited **more** than `unspine` (`+0.58`); `unspine` vs `pdf_craft` shifted honestly from `-1.32` to `-1.78` (`95% CI [-8.40, +3.03]`, still Statistically Tied).
- **Every changed `(tool, book)` row:**
  - `book_ja_ruri` (fullwidth `．`→`.` + grapheme gap): `pdf_craft` Stitch `0% → 40%` (`+8.00`), `mineru_standard` Stitch `0% → 40%` (`+8.00`), `unspine` Stitch `20% → 40%` (`+4.00`).
  - `book_zh_hans_capproxies` (numeric prefix `18 结论` + 2-char CJK match): `mineru_standard` TOC `0.128 → 0.170` (`+0.85`), `mineru_flash` `0.118 → 0.157` (`+0.78`), `unspine` `0.159 → 0.190` (`+0.63`), `marker` `0.148 → 0.167` (`+0.38`), `pdf_craft` `0.034 → 0.052` (`+0.34`), `docling` `0.098 → 0.110` (`+0.24`).
  - `book_zh_hant_wp002` stayed at `20.0%` Stitch across `unspine`, `pdf_craft`, and `mineru_standard` intentionally: v1 GT skipped line 1 (`37–39` chars due to the v1 `< 45` bug), exceeding the honest `<= 24` grapheme-char stitch limit. We kept `<= 24` strict rather than inflating the ruler gap for defective v1 GT.
- **Rust ↔ Python parity spot-check (`book_ja_ruri`, `book_zh_hans_capproxies`, `book_zh_hant_wp002`):** Exact match on `TOC F1` (within `0.001` rounding) and `Stitch%` across `unspine`, `pdf_craft`, and `mineru_standard`. *(Note: `eval_sealed_v2.py`'s `tier_a_valid` is a lightweight ZIP/container check whereas Rust runs full `validate_epub_bytes`, so pandoc-wrapped `mineru_standard` differs on the EPUB-validity component when `epubcheck` is skipped — unrelated to ruler v2 changes.)*

---

## 4. Verification Summary

- `cargo test -p unspine-eval`: **22 passed, 0 failed**.
- `cargo clippy -p unspine-eval --all-targets -- -D warnings`: **0 warnings, 0 errors**.
- `cargo build -p unspine-app --bin unspine`: **0 warnings, 0 errors**.
- `eval_sealed_v2.py` `--self-test` & `--verify-only` (executed against main checkout's gitignored PDFs because worktree omits PDF binaries): `SELF-TEST PASSED`, `FROZEN_V2.sha256` verified (`48` files), `0` sealed evaluations recorded.
