# Corpus v2 Dev Evaluation — `BASE-v2.1` (`base_v2_1_ember`)

- **Evaluated UTC:** `2026-12-20T04:55:08Z`
- **Binary Git SHA:** `da0e54c` (`m2/base-v2-1` release `unspine`; evaluator script invoked from main `84ee2a5` with shared `.env` and `bench/spend.jsonl`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `153947ac5df84647e2a7bba21c865202f10d83475803c10db00a706dff199fe6`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.6207` (`$0.00207/p`, tokens `3,315,827` in / `550,533` out, reasoning `307,150`, cached `646,016`) | `1939.8s` total (`6466 ms/p`, book p50 `58.7s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **86.87** | 0.677 | 0.591 | 0.747 | 69.5% | 96.3% | 80.4% | 2.5% | 0.913 | 99.8% | 88.7% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **88.29** | 0.689 | 0.573 | 0.767 | 76.3% | 96.9% | 85.2% | 3.8% | 0.928 | 99.7% | 86.2% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **84.17** | 0.656 | 0.626 | 0.709 | 56.7% | 95.0% | 71.3% | 0.0% | 0.885 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **90.44** | 0.745 | 0.628 | 0.861 | 77.2% | 97.9% | 85.4% | 0.9% | 0.958 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **82.47** | 0.595 | 0.546 | 0.606 | 59.1% | 94.2% | 74.2% | 4.5% | 0.858 | 99.6% | 96.3% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+7.96** | +0.149 | +0.082 | +0.255 | +18.2%p | +3.7%p | +11.2%p | -3.6%p | +0.100 | +0.4%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **86.07** | 0.685 | 0.610 | 0.752 | 59.8% | 98.2% | 75.1% | 2.8% | 0.913 | 100.0% | 98.2% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **87.62** | 0.671 | 0.574 | 0.742 | 79.2% | 94.4% | 85.3% | 2.2% | 0.913 | 99.6% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **87.19** | 0.631 | 0.499 | 0.749 | 77.3% | 94.8% | 84.3% | 3.0% | 0.927 | 99.6% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **86.47** | 0.735 | 0.705 | 0.745 | 59.0% | 98.1% | 75.5% | 1.9% | 0.896 | 100.0% | 86.0% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **86.07** | 0.685 | 0.610 | 0.752 | 59.8% | 98.2% | 75.1% | 2.8% | 0.913 | 100.0% | 98.2% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **84.88** | 0.428 | 0.250 | 0.606 | 100.0% | 95.0% | 95.0% | 0.0% | 0.933 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **83.30** | 0.809 | 0.741 | 0.877 | 50.0% | 91.7% | 64.6% | 2.8% | 0.798 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **92.70** | 0.733 | 0.660 | 0.766 | 100.0% | 91.7% | 97.1% | 0.0% | 0.931 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **89.73** | 0.853 | 0.830 | 0.800 | 60.0% | 100.0% | 74.0% | 8.3% | 0.971 | 98.1% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 39 |
| VLM pages | 261 |
| FixedRaster pages | 5 |
| Skipped blank pages | 1 |
| Degraded pages | 13 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 398 / 300p (**132.67** / 100p) |
| `reviews_per_100p` — Digital | 280 / 171p (**163.74** / 100p) |
| `reviews_per_100p` — Scan | 118 / 129p (**91.47** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 9/29 |
| Total spend (USD) | `$0.6207` (`$0.00207/p`) |
| Tokens in / out / reasoning / cached | `3,315,827` / `550,533` / `307,150` / `646,016` |
| Total / per-page / p50 book time | `1939.8s` / `6466 ms/p` / `58.7s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `tier0_mismatch` | 216 |
| `damaged_scan` | 128 |
| `reading_order` | 38 |
| `length_exhausted` | 8 |
| `figure_crop` | 6 |
| `low_conf_cjk` | 2 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `transcription_complete` | 159 |
| `overall_fidelity` | 148 |
| `reading_order_correct` | 114 |
| `slot_accounting_bijection` | 103 |
| `crit_tok_f1` | 100 |
| `needs_human_review` | 66 |
| `footnote_bijection` | 13 |
| `crop_includes_body_or_caption` | 8 |
| `any_unboxed_visual` | 5 |
| `header_footer_leaked` | 3 |
| `crop_clips_content` | 2 |
| `script_preservation` | 1 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2-LIVE`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 23 | -1.13 | [-2.63, +0.19] | 5-8-10 | **Statistically Tied** |
| `dev-A` | 15 | -0.70 | [-2.32, +0.81] | 4-4-7 | **Statistically Tied** |
| `dev-B` (holdout) | 8 | -1.93 | [-4.96, +0.12] | 1-4-3 | **Statistically Tied** |
| `synthetic_exact` | 16 | -1.49 | [-3.46, +0.04] | 4-5-7 | **Statistically Tied** |
| `real_public` | 7 | -0.29 | [-2.28, +2.12] | 1-3-3 | **Statistically Tied** |
| `ko` | 10 | -2.09 | [-4.64, -0.20] | 2-3-5 | **Significantly Lower (95% CI < 0)** |
| Non-`ko` | 13 | -0.38 | [-2.20, +1.20] | 3-5-5 | **Statistically Tied** |
| Digital | 15 | -0.56 | [-2.59, +1.06] | 5-5-5 | **Statistically Tied** |
| Scan | 8 | -2.19 | [-4.39, -0.45] | 0-3-5 | **Significantly Lower (95% CI < 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **87.38** | 0.385 | 0.000 | 0.769 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 100.0% | 0/7/0 | 0 | 18 | $0.0155 | 46.0 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **81.96** | 0.250 | 0.000 | 0.500 | 100.0% | 100.0% | 100.0% | 0.0% | 0.983 | 100.0% | 89.5% | 7/5/0 | 0 | 21 | $0.0072 | 26.9 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.52** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 10 | $0.0105 | 42.7 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.34** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.957 | 100.0% | 100.0% | 0/10/0 | 0 | 10 | $0.0191 | 60.0 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **81.66** | 0.903 | 0.889 | 0.917 | 25.0% | 100.0% | 51.2% | 0.0% | 0.805 | 100.0% | 100.0% | 0/10/0 | 0 | 8 | $0.0174 | 63.2 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **92.00** | 0.776 | 0.667 | 0.885 | 100.0% | 100.0% | 100.0% | 14.3% | 0.992 | 100.0% | 100.0% | 2/12/0 | 0 | 30 | $0.0197 | 58.7 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **87.71** | 0.389 | 0.000 | 0.778 | N/A | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 10 | $0.0140 | 47.1 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **90.52** | 0.750 | 0.667 | 0.833 | 83.3% | 100.0% | 89.2% | 0.0% | 0.884 | 100.0% | 100.0% | 3/9/0 | 0 | 19 | $0.0193 | 65.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **96.18** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.915 | 100.0% | 100.0% | 0/9/0 | 0 | 14 | $0.0142 | 56.9 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **84.42** | 0.884 | 0.889 | 0.880 | 0.0% | 100.0% | 35.0% | 0.0% | 0.987 | 100.0% | 100.0% | 1/7/0 | 0 | 23 | $0.0144 | 47.3 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **93.34** | 0.676 | 0.500 | 0.852 | 100.0% | 100.0% | 100.0% | 0.0% | 0.991 | 100.0% | 100.0% | 0/7/0 | 0 | 12 | $0.0154 | 41.8 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **98.18** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/12/0 | 0 | 7 | $0.0181 | 77.9 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **73.52** | 0.368 | 0.444 | 0.292 | N/A | 75.0% | 75.0% | 0.0% | 0.756 | 100.0% | 100.0% | 0/10/0 | 0 | 5 | $0.0219 | 62.6 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **88.03** | 0.463 | 0.308 | 0.618 | 100.0% | 100.0% | 100.0% | 0.0% | 0.939 | 100.0% | 100.0% | 5/7/0 | 1 | 11 | $0.0252 | 64.3 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **76.89** | 0.524 | 0.333 | 0.714 | 75.0% | 75.0% | 75.0% | 8.3% | 0.633 | 100.0% | 93.3% | 0/12/0 | 0 | 9 | $0.0296 | 92.8 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **86.41** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.910 | 100.0% | 100.0% | 0/12/0 | 0 | 11 | $0.0254 | 69.8 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **81.07** | 1.000 | 1.000 | 0.667 | 0.0% | 100.0% | 35.0% | 0.0% | 0.846 | 100.0% | 75.0% | 0/9/0 | 0 | 7 | $0.0158 | 55.9 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **82.60** | 0.575 | 0.400 | 0.750 | 71.4% | 100.0% | 81.4% | 25.0% | 0.928 | 100.0% | 100.0% | 0/12/0 | 0 | 15 | $0.0244 | 92.0 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **79.48** | 0.667 | 0.667 | 0.667 | 33.3% | 75.0% | 47.9% | 0.0% | 0.828 | 100.0% | 100.0% | 8/6/0 | 0 | 13 | $0.0128 | 36.2 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **64.60** | 0.000 | 0.000 | 0.235 | 27.3% | 100.0% | 52.7% | 0.0% | 0.703 | 100.0% | 100.0% | 0/10/4 | 4 | 12 | $0.0550 | 157.7 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **77.80** | 0.422 | 0.308 | 0.537 | 37.5% | 100.0% | 59.4% | 0.0% | 0.874 | 100.0% | 100.0% | 6/10/0 | 6 | 40 | $0.0744 | 190.6 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **90.61** | 0.601 | 0.667 | 0.536 | 100.0% | 100.0% | 100.0% | 0.0% | 0.929 | 100.0% | 100.0% | 0/11/1 | 1 | 6 | $0.0246 | 78.5 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **96.08** | 0.889 | 0.889 | 0.727 | N/A | 100.0% | 100.0% | 0.0% | 0.915 | 100.0% | 83.3% | 0/12/0 | 0 | 12 | $0.0270 | 91.6 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **87.03** | 0.426 | 0.286 | 0.567 | 100.0% | 100.0% | 100.0% | 0.0% | 0.926 | 100.0% | 100.0% | 3/9/0 | 0 | 6 | $0.0199 | 53.1 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **88.05** | 0.800 | 0.800 | 0.571 | 80.0% | 100.0% | 87.0% | 25.0% | 0.964 | 94.2% | 100.0% | 2/10/0 | 1 | 13 | $0.0268 | 76.5 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **90.68** | 0.762 | 0.667 | 0.857 | 100.0% | 66.7% | 88.3% | 0.0% | 0.889 | 100.0% | 37.5% | 1/8/0 | 0 | 22 | $0.0162 | 47.9 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **97.00** | 0.857 | 0.800 | 0.913 | 100.0% | 100.0% | 100.0% | 0.0% | 0.994 | 100.0% | 26.7% | 0/8/0 | 0 | 5 | $0.0128 | 50.5 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.40** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 1/7/0 | 0 | 23 | $0.0120 | 37.0 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **82.74** | 0.838 | 0.800 | 0.875 | 0.0% | 100.0% | 35.0% | 0.0% | 0.950 | 100.0% | 33.3% | 0/8/0 | 0 | 6 | $0.0121 | 49.2 | `passed` |

## 8. Authentic Real Scans Subtotal (5 × 0-char scans)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **5 Authentic Real Scans** | 5/5 | 0/0 | 56 | **85.54** | 0.772 | 0.800 | 0.644 | 41.7% | 95.0% | 72.2% | 0.0% | 0.871 | 100.0% | 91.7% | 5/5 |
| 3 KO Authentic Scans | 3/3 | 0/0 | 33 | **86.03** | 0.867 | 0.889 | 0.734 | 41.7% | 100.0% | 62.1% | 0.0% | 0.895 | 100.0% | 91.7% | 3/3 |
| 2 Non-KO Authentic Scans | 2/2 | 0/0 | 23 | **84.80** | 0.628 | 0.667 | 0.509 | N/A | 87.5% | 87.5% | 0.0% | 0.836 | 100.0% | 91.7% | 2/2 |

- **Authentic 5 scans telemetry:** `5/5` completed, `56` completed pages, `1` degraded pages, `41` pending reviews (`73.21` / 100p), `$0.1147` total (`$0.00205/p`), `358.3s` total.

## 9. `BASE-v2-LIVE` (`d4affe8`) vs `BASE-v2.1` (`da0e54c`) Delta & Timeout Gate

- **Shared completed books paired set:** `23` books (all `BASE-v2-LIVE` completed books intersect `BASE-v2.1` completed books; see Section 6 for 10,000-resample paired bootstrap 95% CIs).

| Telemetry Metric | `BASE-v2-LIVE` (`d4affe8`) | `BASE-v2.1` (`da0e54c`) | Delta |
|---|---:|---:|---:|
| Completed / Total books | 23/29 | 29/29 | +6 |
| Timeouts / Failures | 1/5 | 0/0 | -1 / -5 |
| `reviews/100p` (All completed) | 253.07 (577/228p) | 132.67 (398/300p) | -120.40 |
| `reviews/100p` (Digital) | 262.58 (407/155p) | 163.74 (280/171p) | -98.84 |
| `reviews/100p` (Scan) | 232.88 (170/73p) | 91.47 (118/129p) | -141.41 |
| `reviews/100p` (5 Authentic Scans) | N/A | 73.21 (41/56p) | — |
| Degraded pages | 4 | 13 | +9 |
| `slot_ledger_ok` | 5/29 | 9/29 | +4 |
| Total spend (USD) | $0.4384 | $0.6207 | $+0.1824 |
| Cost / page (USD) | $0.00146 | $0.00207 | $+0.00061 |
| ms / page | 7023 | 6466 | -558 |

### `v2d_real_ko_phwr_workforce` Timeout Resolution Check

- `BASE-v2-LIVE` (`d4affe8`): exit=`124` (`TIMEOUT` at `360.0s`), cost=`$0.0277`.
- `BASE-v2.1` (`da0e54c`): exit=`0` (**OK**), `Book/100=77.80`, elapsed=`190.6s`, route=`6/10/0`, degraded=`6`, reviews=`40`, cost=`$0.0744`, EPUBCheck=`passed`.

### Paired Shared Completed Books (`n=23`) — Component Deltas

| Component | `BASE-v2-LIVE` | `BASE-v2.1` | Mean Δ |
|---|---:|---:|---:|
| Book/100 (`n=23`) | 88.68 | 87.55 | -1.13 |
| TOC F1 (`n=23`) | 0.658 | 0.668 | +0.010 |
| TOC H1 (`n=23`) | 0.560 | 0.558 | -0.002 |
| TOC Full (`n=23`) | 0.762 | 0.778 | +0.017 |
| Pos Stitch (`n=22`) | 82.5% | 74.8% | -7.7%p |
| Neg Non-Stitch (`n=23`) | 98.6% | 96.4% | -2.2%p |
| Stitch Score (`n=23`) | 88.6% | 83.1% | -5.6%p |
| HF Leak (`n=23`) | 2.6% | 3.2% | +0.5%p |
| Text NES (`n=23`) | 0.935 | 0.924 | -0.011 |
| Media Score (`n=23`) | 99.2% | 99.7% | +0.5%p |
| CritNum Recall (`n=23`) | 87.5% | 87.5% | +0.0%p |

## 10. Peak RSS Memory Telemetry

- **Polled `unspine` process peak RSS (0.25s interval):** **`204.28 MiB`** (`214,204,416` bytes across `29` books)
- **Kernel `RUSAGE_CHILDREN.ru_maxrss` (incl. `java` EPUBCheck if larger):** **`536.34 MiB`**

| Book ID | Exit | Peak RSS (MiB) | Wall (s) | Samples |
|---|---:|---:|---:|---:|
| `v2d_real_ko_phwr_workforce` | 0 | 204.28 | 190.6 | 723 |
| `v2d_real_ko_althusius_scan` | 0 | 194.62 | 69.9 | 263 |
| `v2d_real_ko_phwr_walk_scan` | 0 | 173.72 | 157.7 | 590 |
| `v2d_real_ko_healing_agri_scan` | 0 | 166.28 | 92.0 | 349 |
| `v2d_real_en_sae_annot` | 0 | 163.06 | 64.3 | 242 |

### Interpretive Notes & Key Regressions

- **Cost/latency denominator caveat:** In `BASE-v2-LIVE`, `run_v2_dev_eval.py` divided `$0.4384` and `2107.0s` over all `300` catalog pages (including 5 un-run authentic scans at `$0`/`0s`). Over the `244` actually attempted pages (`24` books), `BASE-v2-LIVE` was **`$0.00180/p`** and **`8635 ms/p`** (so `BASE-v2.1` `$0.00207/p` is `+$0.00027/p`, largely from `max_tokens=16384`/B3 billed failed-attempt accounting and `phwr_workforce` running to completion, while latency improved **`-2169 ms/p`**!).
- **Paired regressions driving `SIG_LOWER` on `ko` (`-2.09 [-4.64, -0.20]`) and `scan` (`-2.19 [-4.39, -0.45]`):** Driven mainly by positive cross-page stitch drops (`Pos%` `82.5% → 74.8%`, `-7.7%p` across `22` shared seam books):
  - `v2d_ko_tables_report`: `96.15 → 84.42` (`-11.72`, `Pos%` `100% → 0%`)
  - `v2d_zht_mono_scan`: `91.57 → 82.74` (`-8.83`, `Pos%` `50% → 0%`)
  - `v2d_real_ko_phwr_walk_scan`: `68.49 → 64.60` (`-3.89`, `Pos%` `36.4% → 27.3%`, `NES` `0.838 → 0.703`, `deg` `3 → 4`, cost `$0.0282 → $0.0550`)
  - `v2d_real_ko_healing_agri_scan`: `85.86 → 82.60` (`-3.26`, `Pos%` `85.7% → 71.4%`, `NES` `0.998 → 0.928`)
  - `v2d_ko_law_statute`: `93.38 → 90.52` (`-2.86`, `Pos%` `100% → 83.3%`, `NES` `0.927 → 0.884`)
- **Top paired gains:** `v2d_real_zht_steel_asean` (`+5.91`, `TOC` `0.500 → 0.800`, `Pos%` `60% → 80%`), `v2d_ja_tategaki_digital` (`+2.32`, `NES` `0.858 → 0.957`), `v2d_ko_journal_mixed` (`+1.41`).
- **Operational wins:** `29/29` completed (`0` timeouts, `0` failures, `29/29` EPUBCheck PASS), `phwr_workforce` timeout resolved (`360.0s` timeout → `190.6s` OK), `reviews/100p` dropped **`253.07 → 132.67` (`-47.6%`)** and scans **`232.88 → 91.47` (`-60.7%`)**, and polled `unspine` peak RSS stayed at **`204.28 MiB`** (`<= 250 MB` ARM64 streaming target).

