# Phase 1 Live AI Baseline (`BASE-v2-LIVE`) & Golden EPUB Reference Set

> **Date:** 2026-12-20  
> **Branch:** `m2/base-v2-live`  
> **Binary Under Test:** `./target/release/unspine` @ `d4affe8` (`P1-0` + `eval-ruler-v2.0`, prior to `E1-COMPACT`)  
> **Runtime Config:** `muse-ember-1.1` (`reasoning_effort=low`, `max_tokens=6144`) + `liquid` (`d1.3-ultra`), `UNSPINE_VISION_CONCURRENCY=2`, `360s` per-book timeout, fresh `UNSPINE_CACHE_DIR`  
> **Ruler:** `eval-ruler-v2.0` (SHA-256: `31830e94b6f596a08a31940259d2eb04c05308a070ee9fdb6b2bb295fde66e36`)  
> **Frozen Dev Split:** `corpus/v2/dev_split.json` (SHA-256: `d3f97e546a99d49d7acd1f1f6896cad44710db19c10f6206a863654bea8241f9`) — `corpus/v2/test/` untouched  
> **EPUBCheck:** Enabled (`bench/.tools/epubcheck/epubcheck.jar`) — **`23/24`** dev books passed (`0` failures, `1` timeout), **`10/10`** Golden EPUBs passed  
> **Total Spend (`BASE-v2-LIVE`):** **`$0.4415`** (`$0.4384` across 24 dev books + `$0.00313` across 2 golden image conversions; cap `<= $0.85`, logged as `26` entries in `bench/spend.jsonl`)

Raw outputs, EPUBs, per-book JSON reports, and logs are saved in gitignored `bench/research/raw/base_v2_live/`. The 10 Golden Reference EPUBs are saved in gitignored `bench/research/raw/golden_epubs/` with SHA-256 integrity tracked in [`golden_manifest.json`](golden_manifest.json).

---

## 1. All dev (24 books, 244 physical / 250 logical pages)

| Slice | OK/Tot | Pages | **Book/100** | TOC F1 | Stitch% | Neg% | HF Leak% | Text NES | Media% | CritNum% | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 23/24 | 244 | **76.83** | 0.419 | 73.1% | 94.4% | 6.3% | 0.829 | 95.1% | 83.9% | 23/24 |

*Failed/timed-out book `v2d_real_ko_phwr_workforce` (exit `124` at `360.0s`) is scored as `0.00` per `eval_sealed_v2.zero_score_for_missing`, while its `$0.0277` partial spend is included in telemetry and `bench/spend.jsonl`.*

---

## 2. `dev-A` (16 books — tuning) vs `dev-B` (8 books — GATE-1 holdout)

| Slice | OK/Tot | Pages | **Book/100** | TOC F1 | Stitch% | Neg% | HF Leak% | Text NES | Media% | CritNum% | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 15/16 | 160 | **76.17** | 0.358 | 78.6% | 91.7% | 8.7% | 0.845 | 92.7% | 80.0% | 15/16 |
| `dev-B` (GATE-1 holdout) | 8/8 | 84 | **78.15** | 0.541 | 63.5% | 100.0% | 1.6% | 0.798 | 100.0% | 91.7% | 8/8 |

- `dev-A` routing (`NF/VLM/FR`): `15 / 129 / 0`, `1` degraded page, `375` pending reviews, `$0.2869` spend.
- `dev-B` routing (`NF/VLM/FR`): `17 / 70 / 3`, `3` degraded pages, `202` pending reviews, `$0.1515` spend.

---

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | Pages | **Book/100** | TOC F1 | Stitch% | Neg% | HF Leak% | Text NES | Media% | CritNum% | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 140 | **84.24** | 0.431 | 88.3% | 97.9% | 1.7% | 0.965 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 7/8 | 104 | **62.01** | 0.395 | 40.5% | 87.5% | 15.6% | 0.558 | 85.3% | 86.7% | 7/8 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | **+22.24** | +0.037 | +47.9%p | — | -14.0%p | +0.406 | +14.7%p | — | — |

The **+22.24 pt Sim-to-Real Gap** (`+47.9%p` stitch, `+0.406` NES, `+14.7%p` media, `-14.0%p` HF leak) quantifies why synthetic-only dev tuning would severely overstate real-world performance. Track B drags are concentrated in `v2d_real_ko_phwr_workforce` (`0.00`, timeout), `v2d_real_ko_phwr_walk_scan` (`55.69`, `3` FixedRaster degraded pages), `v2d_real_zht_steel_asean` (`55.51`, `1` degraded page, `82.5%` media), and `v2d_real_zhs_pubchoice` (`68.13`, `33.3%` stitch).

---

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | Pages | **Book/100** | TOC F1 | Stitch% | Neg% | HF Leak% | Text NES | Media% | CritNum% | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 10/11 | 118 | **74.13** | 0.429 | 72.2% | 90.9% | 13.0% | 0.794 | 90.9% | 90.9% | 10/11 |
| Non-Korean (`en/ja/zh`) | 13/13 | 126 | **79.11** | 0.411 | 73.7% | 97.4% | 0.6% | 0.860 | 98.7% | 78.0% | 13/13 |
| Digital native | 15/16 | 171 | **75.30** | 0.379 | 75.6% | 91.7% | 8.4% | 0.812 | 92.7% | 84.6% | 15/16 |
| Scan (incl. 2-up & real_layout) | 8/8 | 73 | **79.89** | 0.499 | 67.9% | 100.0% | 2.1% | 0.864 | 100.0% | 82.5% | 8/8 |
| `lang=ko` | 10/11 | 118 | **74.13** | 0.429 | 72.2% | 90.9% | 13.0% | 0.794 | 90.9% | 90.9% | 10/11 |
| `lang=en` | 4/4 | 37 | **80.70** | 0.151 | 100.0% | 100.0% | 0.0% | 0.929 | 100.0% | 97.4% | 4/4 |
| `lang=ja` | 3/3 | 32 | **77.61** | 0.642 | 58.3% | 100.0% | 2.8% | 0.779 | 100.0% | 97.8% | 3/3 |
| `lang=zh_hans` | 3/3 | 29 | **82.09** | 0.434 | 77.8% | 88.9% | 0.0% | 0.892 | 100.0% | 54.7% | 3/3 |
| `lang=zh_hant` | 3/3 | 28 | **75.52** | 0.505 | 50.0% | 100.0% | 0.0% | 0.814 | 94.2% | 55.5% | 3/3 |

---

## 5. Routing, Reliability, Cost & Latency Telemetry (24 Dev Books)

| Metric | Value |
|---|---:|
| NativeFast / VLM / FixedRaster / Skipped pages | `32` / `199` / `3` / `0` *(234 pages from 23 finished books)* |
| Degraded pages | `4` (`v2d_real_ko_phwr_walk_scan`: `3`, `v2d_real_zht_steel_asean`: `1`) |
| Pending HITL reviews | **`577`** (`253.1` / 100 completed pages — `synth`: `387` / `276.4` per 100p; `real`: `190` / `215.9` per 100p) |
| Tier-A valid EPUBs | `23/24` |
| EPUBCheck passed / failed / timed out | `23` / `0` / `1` |
| `slot_ledger_ok` | **`5/24`** (`18/23` finished books `false`, all with `orphan_placeholders=0` & `orphan_assets=0`) |
| Dev-book spend (USD) | **`$0.4384`** (`$0.00180/p`; `synth`: `$0.2506`, `real`: `$0.1878`) |
| Golden image-input spend (USD) | **`$0.00313`** (`$0.00162` single PNG + `$0.00151` 2-page bundle; page 1 cache-warm on bundle) |
| Total `BASE-v2-LIVE` spend | **`$0.4415`** (`26` entries in `bench/spend.jsonl`) |
| Tokens (`in` / `out` / `reasoning` / `cached`) | `2,445,567` / `340,262` / `171,529` / `401,252` |
| Total / per-page / p50 book latency | `2107.0s` / `8,635 ms/p` / `60.5s` |

---

## 6. Key Failure Modes Identified for Phase 1

1. **Pathological KO real-world latency & timeout:** `v2d_real_ko_phwr_workforce` (16p digital) hit the `360.0s` timeout (`exit=124`) after finishing `13/16` pages (`page 13` alone took **`101.6s`**; `$0.0277` spent). Similarly, `v2d_real_ko_phwr_walk_scan` (14p scan) took **`312.8s`** (`22.3s/p`) and fell back to `3` `FixedRaster` degraded pages with `56` pending reviews.
2. **Excessive HITL review noise (`253.1` / 100p):** Target for `E5-CASCADE` / `R0-ARCH-B` is `< 2` reviews/100p; current baseline emits `577` reviews across `228` finished pages (every single completed book ended in `waiting_review`).
3. **Footnote linkage breaks `slot_ledger_ok` (`5/24`):** All `18` completed books with `slot_ledger_ok=false` had `0` orphan placeholders and `0` orphan assets — every caveat flagged dangling footnote references or orphan footnote definitions.
4. **Missing `<h1>` in `nav.xhtml` (`v2d_en_acad_2col` `TOC F1 = 0.000`):** The engine extracted all 4 `<h1>` chapter titles (`1. Introduction...`–`4. Theoretical...`) into XHTML content, but `nav.xhtml` omitted every `<h1>` and emitted only the document title and `<h2>` subsections (`1.1`, `1.2`, ...).
5. **`NativeFastPath` heading drift (`v2d_en_book_1col` `TOC F1 = 0.000`):** With `7/12` pages on `NativeFastPath`, chapter titles were missed while split cover lines and body noise (`luncheon. 1`, `Arthur H. Pemberton`) were promoted into `nav.xhtml`.
6. **Low `CritNum%` on synthetic ZH (`26.7%`–`37.5%`):** `v2d_zhs_book_digital` emitted all `3/3` HTML `<table>` elements (`2,138` chars, `0` `<img>` inside tables), yet `10/16` `critical_numeric_tokens` were absent from `all_raw_text`. Worth checking in `E1`/`E4` whether those numbers were dropped during VLM transcription or reside in figure graphics.

---

## 7. Per-Book Scores & Telemetry (All 24 Dev Books)

| Book ID | Split | Track | Lang | Mode | P | **Book/100** | TOC | Stitch | Neg% | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | **80.00** | 0.000 | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 31 | $0.0147 | 47.1 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | **76.07** | 0.000 | 100.0% | 100.0% | 0.0% | 0.983 | 100.0% | 89.5% | 7/5/0 | 0 | 28 | $0.0081 | 32.4 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | **85.00** | 0.250 | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 20 | $0.0117 | 62.9 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | **84.90** | 1.000 | 50.0% | 100.0% | 0.0% | 0.858 | 100.0% | 100.0% | 0/10/0 | 0 | 10 | $0.0191 | 55.6 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | **73.95** | 0.800 | 25.0% | 100.0% | 0.0% | 0.843 | 100.0% | 100.0% | 0/10/0 | 0 | 15 | $0.0176 | 81.5 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | **82.52** | 0.375 | 100.0% | 100.0% | 14.3% | 0.989 | 100.0% | 100.0% | 2/12/0 | 0 | 31 | $0.0202 | 60.5 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | **82.07** | 0.286 | N/A | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 29 | $0.0139 | 42.2 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | **86.54** | 0.400 | 100.0% | 100.0% | 0.0% | 0.927 | 100.0% | 100.0% | 3/9/0 | 0 | 40 | $0.0172 | 61.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | **86.06** | 0.500 | 100.0% | 100.0% | 0.0% | 0.908 | 100.0% | 100.0% | 0/9/0 | 0 | 22 | $0.0153 | 78.1 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | **87.50** | 0.471 | 100.0% | 100.0% | 12.5% | 0.998 | 100.0% | 100.0% | 1/7/0 | 0 | 33 | $0.0194 | 52.2 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | **86.62** | 0.353 | 100.0% | 100.0% | 0.0% | 0.978 | 100.0% | 100.0% | 0/7/0 | 0 | 31 | $0.0166 | 44.7 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | **87.49** | 0.471 | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/12/0 | 0 | 14 | $0.0210 | 90.0 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | **81.73** | 0.353 | 100.0% | 100.0% | 0.0% | 0.734 | 100.0% | 100.0% | 4/8/0 | 0 | 24 | $0.0204 | 59.1 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | **73.99** | 0.125 | 100.0% | 100.0% | 8.3% | 0.637 | 100.0% | 93.3% | 0/12/0 | 0 | 31 | $0.0299 | 105.7 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | **81.70** | 0.571 | N/A | 100.0% | 16.7% | 0.822 | 100.0% | 100.0% | 0/12/0 | 0 | 19 | $0.0256 | 114.9 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | **79.29** | 0.889 | 50.0% | 100.0% | 0.0% | 0.731 | 100.0% | 100.0% | 8/6/0 | 0 | 19 | $0.0126 | 41.1 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | **55.69** | 0.400 | 0.0% | 100.0% | 0.0% | 0.385 | 100.0% | 100.0% | 0/11/3 | 3 | 56 | $0.0282 | 312.8 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | **0.00** | 0.000 | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0277 | 360.0 | `missing_or_failed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | **68.13** | 0.375 | 33.3% | 100.0% | 0.0% | 0.698 | 100.0% | 100.0% | 3/9/0 | 0 | 12 | $0.0184 | 57.2 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | **55.51** | 0.444 | 0.0% | 100.0% | 0.0% | 0.463 | 82.5% | 100.0% | 2/10/0 | 1 | 29 | $0.0250 | 121.6 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | **88.57** | 0.429 | 100.0% | 66.7% | 0.0% | 1.000 | 100.0% | 37.5% | 1/8/0 | 0 | 30 | $0.0148 | 47.7 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | **89.58** | 0.500 | 100.0% | 100.0% | 0.0% | 0.979 | 100.0% | 26.7% | 0/8/0 | 0 | 9 | $0.0135 | 64.9 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | **91.42** | 0.571 | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 1/7/0 | 0 | 29 | $0.0139 | 44.8 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | **79.62** | 0.500 | 50.0% | 100.0% | 0.0% | 0.981 | 100.0% | 33.3% | 0/8/0 | 0 | 15 | $0.0137 | 69.0 | `passed` |

---

## 8. Golden Reference EPUB Verification Table (10 EPUBs — Condition 7)

All 10 EPUBs were copied into gitignored `bench/research/raw/golden_epubs/` and SHA-256 verified against [`golden_manifest.json`](golden_manifest.json).

| ID | Category | Pages | Chapters | Chars | Assets | EPUBCheck | Book/100 | Text NES | SHA-256 (prefix) | Spend | Sec |
|---|---|---:|---:|---:|---:|---|---:|---:|---|---:|---:|
| `v2d_ko_essay_1col` | `ko_1col_digital` | 14 | 5 | 4,917 | 0 | `passed` | 82.52 | 0.989 | `c59f6d06880d` | $0.0202 | 60.5s |
| `v2d_ko_tech_2col` | `ko_2col_tech` | 7 | 4 | 4,446 | 3 | `passed` | 86.62 | 0.978 | `c2c4c314d6af` | $0.0166 | 44.7s |
| `v2d_ko_monograph_scan` | `ko_scan` | 9 | 5 | 3,419 | 0 | `passed` | 86.06 | 0.908 | `68ce62774b50` | $0.0153 | 78.1s |
| `v2d_ko_twoup_scan` | `ko_2up_spread` | 6 | 5 | 4,638 | 0 | `passed` | 87.49 | 0.998 | `f3e3ff9337ed` | $0.0210 | 90.0s |
| `v2d_ko_tables_report` | `ko_dense_table` | 8 | 5 | 2,730 | 3 | `passed` | 87.50 | 0.998 | `ff68a5bf9e52` | $0.0194 | 52.2s |
| `v2d_ja_tategaki_scan` | `ja_vertical_rl_scan` | 10 | 5 | 3,225 | 0 | `passed` | 73.95 | 0.843 | `a1f822962c9a` | $0.0176 | 81.5s |
| `v2d_real_en_sae_annot` | `en_2col_real_public` | 12 | 3 | 32,695 | 6 | `passed` | 81.73 | 0.734 | `65d85f946657` | $0.0204 | 59.1s |
| `v2d_zht_book_digital` | `zh_hant_digital` | 8 | 5 | 2,068 | 1 | `passed` | 91.42 | 0.999 | `e7fa1f821760` | $0.0139 | 44.8s |
| `img_single_ko_novel_p1` | `single_png_ko` | 1 | 1 | 279 | 0 | `passed` | N/A | 0.939* | `22754e7aabe9` | $0.0016 | 16.0s |
| `img_bundle_ko_novel_p1_p2` | `multi_png_bundle_ko` | 2 | 1 | 475 | 0 | `passed` | N/A | 0.941* | `6f3f648ebb99` | $0.0015 | 10.6s |

*\*Image-input `Text NES` is scored against `corpus/v1/dev/ko_novel_essay.ground_truth.json` (page 1 for `img_single_ko_novel_p1`, pages 1–2 for `img_bundle_ko_novel_p1_p2`). Both returned `0` pending reviews (confirming `P1-0` full-page scan `Figure` suppression). `img_bundle_ko_novel_p1_p2` reused page 1 from the `ai_cache` populated by `img_single_ko_novel_p1`.*
