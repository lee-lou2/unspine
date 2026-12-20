# Corpus v2 Dev Evaluation — `M2-FINAL-R1` (`m2_final_r1`)

- **Evaluated UTC:** `2026-12-20T10:53:45Z`
- **Binary Git SHA:** `9fc2712` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.5705` (`$0.00190/p`, tokens `1,615,708` in / `546,933` out, reasoning `314,054`, cached `1,222,340`) | `1899.7s` total (`6332 ms/p`, book p50 `62.5s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **92.65** | 0.835 | 0.811 | 0.872 | 81.1% | 98.9% | 88.6% | 0.0% | 0.934 | 100.0% | 88.2% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **94.50** | 0.889 | 0.870 | 0.908 | 83.6% | 100.0% | 90.5% | 0.0% | 0.944 | 100.0% | 86.9% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **89.12** | 0.734 | 0.700 | 0.804 | 76.3% | 96.7% | 85.0% | 0.0% | 0.916 | 100.0% | 90.8% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **96.00** | 0.923 | 0.894 | 0.953 | 86.7% | 100.0% | 91.9% | 0.0% | 0.976 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **88.53** | 0.727 | 0.709 | 0.773 | 73.5% | 97.4% | 84.5% | 0.0% | 0.882 | 100.0% | 95.3% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+7.46** | +0.197 | +0.185 | +0.180 | +13.2%p | +2.6%p | +7.4%p | +0.0%p | +0.094 | +0.0%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **92.40** | 0.810 | 0.788 | 0.858 | 81.0% | 97.6% | 87.7% | 0.0% | 0.948 | 100.0% | 99.1% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **92.88** | 0.859 | 0.832 | 0.885 | 81.2% | 100.0% | 89.4% | 0.0% | 0.922 | 100.0% | 78.1% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **95.38** | 0.896 | 0.869 | 0.924 | 89.1% | 97.9% | 92.7% | 0.0% | 0.952 | 100.0% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **89.29** | 0.760 | 0.740 | 0.808 | 70.1% | 100.0% | 83.5% | 0.0% | 0.913 | 100.0% | 85.0% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **92.40** | 0.810 | 0.788 | 0.858 | 81.0% | 97.6% | 87.7% | 0.0% | 0.948 | 100.0% | 99.1% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **93.06** | 0.765 | 0.728 | 0.802 | 100.0% | 100.0% | 100.0% | 0.0% | 0.933 | 100.0% | 92.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **86.02** | 0.916 | 0.896 | 0.936 | 41.7% | 100.0% | 62.1% | 0.0% | 0.839 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **96.96** | 0.916 | 0.894 | 0.938 | 100.0% | 100.0% | 100.0% | 0.0% | 0.932 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **94.02** | 0.881 | 0.859 | 0.903 | 76.7% | 100.0% | 84.8% | 0.0% | 0.972 | 100.0% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 0 |
| VLM pages | 304 |
| FixedRaster pages | 1 |
| Skipped blank pages | 1 |
| Degraded pages | 1 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 1 / 300p (**0.33** / 100p) |
| `reviews_per_100p` — Digital | 0 / 171p (**0.00** / 100p) |
| `reviews_per_100p` — Scan | 1 / 129p (**0.78** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 11/29 |
| Total spend (USD) | `$0.5705` (`$0.00190/p`) |
| Tokens in / out / reasoning / cached | `1,615,708` / `546,933` / `314,054` / `1,222,340` |
| Total / per-page / p50 book time | `1899.7s` / `6332 ms/p` / `62.5s` |

### Review Kind Breakdown (`events.jsonl`)

| `review_kind` | Count |
|---|---:|
| `damaged_scan` | 1 |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 98 |
| `crit_tok_f1` | 73 |
| `footnote_bijection` | 26 |
| `unicode_nfc_and_mojibake` | 2 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +5.65 | [+3.79, +7.46] | 21-5-3 | **Significantly Higher (95% CI > 0)** |
| `dev-A` | 19 | +5.98 | [+3.89, +8.13] | 15-3-1 | **Significantly Higher (95% CI > 0)** |
| `dev-B` (holdout) | 10 | +5.01 | [+1.59, +8.39] | 6-2-2 | **Significantly Higher (95% CI > 0)** |
| `synthetic_exact` | 16 | +5.56 | [+2.88, +8.23] | 11-4-1 | **Significantly Higher (95% CI > 0)** |
| `real_public` | 13 | +5.76 | [+3.21, +8.14] | 10-1-2 | **Significantly Higher (95% CI > 0)** |
| `ko` | 14 | +6.36 | [+4.06, +8.61] | 11-2-1 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 15 | +4.98 | [+2.23, +7.72] | 10-3-2 | **Significantly Higher (95% CI > 0)** |
| Digital | 16 | +7.99 | [+5.79, +10.07] | 14-2-0 | **Significantly Higher (95% CI > 0)** |
| Scan | 13 | +2.76 | [+0.57, +4.98] | 7-3-3 | **Significantly Higher (95% CI > 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **98.49** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0125 | 43.0 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **97.82** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0139 | 46.5 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **98.72** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0093 | 41.3 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.42** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.961 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0175 | 52.9 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **78.48** | 0.817 | 0.800 | 0.833 | 0.0% | 100.0% | 35.0% | 0.0% | 0.919 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0145 | 63.8 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **98.22** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0196 | 63.4 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **97.76** | 0.936 | 0.909 | 0.963 | N/A | 100.0% | 100.0% | 0.0% | 0.952 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0124 | 38.3 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **97.67** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.961 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0189 | 53.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **95.98** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.907 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0129 | 50.4 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **98.42** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/8/0 | 0 | 0 | $0.0144 | 47.0 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **98.68** | 0.936 | 0.909 | 0.963 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0148 | 51.0 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **98.08** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.994 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0188 | 82.0 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **71.72** | 0.093 | 0.000 | 0.185 | N/A | 100.0% | 100.0% | 0.0% | 0.705 | 100.0% | 75.0% | 0/9/1 | 1 | 1 | $0.0261 | 94.3 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **98.54** | 0.950 | 0.952 | 0.947 | 100.0% | 100.0% | 100.0% | 0.0% | 0.977 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0312 | 90.5 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **88.16** | 0.932 | 0.889 | 0.976 | 75.0% | 100.0% | 83.8% | 0.0% | 0.638 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0241 | 62.5 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **94.48** | 1.000 | 1.000 | 1.000 | 75.0% | 100.0% | 83.8% | 0.0% | 0.928 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0263 | 83.6 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **85.26** | 1.000 | 1.000 | 1.000 | 20.0% | 100.0% | 48.0% | 0.0% | 0.894 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0200 | 58.7 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **93.18** | 0.867 | 0.800 | 0.933 | 71.4% | 100.0% | 81.4% | 0.0% | 0.978 | 100.0% | 86.7% | 0/12/0 | 0 | 0 | $0.0230 | 92.4 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **87.09** | 0.778 | 0.667 | 0.889 | 57.1% | 66.7% | 60.5% | 0.0% | 0.972 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0271 | 78.1 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **70.90** | 0.000 | 0.000 | 0.360 | 54.5% | 100.0% | 70.5% | 0.0% | 0.841 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0269 | 103.8 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **89.14** | 0.620 | 0.640 | 0.600 | 75.0% | 100.0% | 83.8% | 0.0% | 1.000 | 100.0% | 100.0% | 0/16/0 | 0 | 0 | $0.0356 | 94.5 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **88.71** | 0.591 | 0.667 | 0.516 | 100.0% | 100.0% | 100.0% | 0.0% | 0.844 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0228 | 77.2 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **95.93** | 0.889 | 0.889 | 0.889 | N/A | 100.0% | 100.0% | 0.0% | 0.907 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0279 | 104.5 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **95.11** | 0.931 | 0.909 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 0.825 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0270 | 76.3 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **92.68** | 0.800 | 0.800 | 0.800 | 80.0% | 100.0% | 87.0% | 0.0% | 0.964 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0245 | 72.9 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **98.41** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0135 | 51.0 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **98.39** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0114 | 42.0 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **98.41** | 0.921 | 0.889 | 0.952 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0124 | 39.0 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **90.96** | 0.923 | 0.889 | 0.957 | 50.0% | 100.0% | 67.5% | 0.0% | 0.951 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0113 | 45.4 | `passed` |
