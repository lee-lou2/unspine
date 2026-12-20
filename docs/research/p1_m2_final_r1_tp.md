# Corpus v2 Dev Evaluation — `M2-FINAL-R1-TP` (`m2_final_r1_tp`)

- **Evaluated UTC:** `2026-12-20T11:01:38Z`
- **Binary Git SHA:** `9fc2712` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.0283` (`$0.00009/p`, tokens `1,498,287` in / `27,397` out, reasoning `16,144`, cached `1,546,713`) | `374.1s` total (`1247 ms/p`, book p50 `7.8s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **93.93** | 0.888 | 0.883 | 0.905 | 81.1% | 98.9% | 88.6% | 0.0% | 0.942 | 100.0% | 89.1% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **95.75** | 0.949 | 0.952 | 0.946 | 83.6% | 100.0% | 90.5% | 0.0% | 0.944 | 100.0% | 86.9% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **90.46** | 0.772 | 0.753 | 0.827 | 76.3% | 96.7% | 85.0% | 0.0% | 0.938 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **97.27** | 0.984 | 0.981 | 0.987 | 86.7% | 100.0% | 91.9% | 0.0% | 0.976 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **89.81** | 0.770 | 0.763 | 0.805 | 73.5% | 97.4% | 84.5% | 0.0% | 0.899 | 100.0% | 97.2% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+7.45** | +0.213 | +0.217 | +0.182 | +13.2%p | +2.6%p | +7.4%p | +0.0%p | +0.077 | +0.0%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **93.26** | 0.851 | 0.847 | 0.880 | 81.0% | 97.6% | 87.7% | 0.0% | 0.947 | 100.0% | 99.1% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **94.54** | 0.923 | 0.917 | 0.929 | 81.2% | 100.0% | 89.4% | 0.0% | 0.936 | 100.0% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **96.58** | 0.950 | 0.940 | 0.961 | 89.1% | 97.9% | 92.7% | 0.0% | 0.957 | 100.0% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **90.66** | 0.812 | 0.814 | 0.837 | 70.1% | 100.0% | 83.5% | 0.0% | 0.923 | 100.0% | 86.9% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **93.26** | 0.851 | 0.847 | 0.880 | 81.0% | 97.6% | 87.7% | 0.0% | 0.947 | 100.0% | 99.1% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **95.41** | 0.841 | 0.835 | 0.847 | 100.0% | 100.0% | 100.0% | 0.0% | 0.962 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **86.02** | 0.916 | 0.896 | 0.936 | 41.7% | 100.0% | 62.1% | 0.0% | 0.839 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **98.46** | 0.972 | 0.972 | 0.972 | 100.0% | 100.0% | 100.0% | 0.0% | 0.951 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **96.40** | 1.000 | 1.000 | 1.000 | 76.7% | 100.0% | 84.8% | 0.0% | 0.972 | 100.0% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 0 |
| VLM pages | 305 |
| FixedRaster pages | 0 |
| Skipped blank pages | 1 |
| Degraded pages | 0 |
| Timeouts / Failures (excluded from means) | `0` / `0` (gate `timeouts==0`: `PASS`) |
| Pending HITL reviews (All / completed pages) | 0 / 300p (**0.00** / 100p) |
| `reviews_per_100p` — Digital | 0 / 171p (**0.00** / 100p) |
| `reviews_per_100p` — Scan | 0 / 129p (**0.00** / 100p) |
| Tier-A valid EPUBs | 29/29 |
| EPUBCheck passed / failed | 29 / 0 |
| `slot_ledger_ok` | 11/29 |
| Total spend (USD) | `$0.0283` (`$0.00009/p`) |
| Tokens in / out / reasoning / cached | `1,498,287` / `27,397` / `16,144` / `1,546,713` |
| Total / per-page / p50 book time | `374.1s` / `1247 ms/p` / `7.8s` |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 98 |
| `crit_tok_f1` | 75 |
| `footnote_bijection` | 26 |
| `unicode_nfc_and_mojibake` | 2 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +6.92 | [+5.10, +8.72] | 25-2-2 | **Significantly Higher (95% CI > 0)** |
| `dev-A` | 19 | +7.22 | [+5.04, +9.46] | 16-2-1 | **Significantly Higher (95% CI > 0)** |
| `dev-B` (holdout) | 10 | +6.35 | [+3.27, +9.29] | 9-0-1 | **Significantly Higher (95% CI > 0)** |
| `synthetic_exact` | 16 | +6.83 | [+4.05, +9.53] | 14-1-1 | **Significantly Higher (95% CI > 0)** |
| `real_public` | 13 | +7.04 | [+4.73, +9.13] | 11-1-1 | **Significantly Higher (95% CI > 0)** |
| `ko` | 14 | +7.23 | [+4.98, +9.39] | 13-0-1 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 15 | +6.64 | [+3.81, +9.38] | 12-2-1 | **Significantly Higher (95% CI > 0)** |
| Digital | 16 | +9.20 | [+7.04, +11.17] | 15-1-0 | **Significantly Higher (95% CI > 0)** |
| Scan | 13 | +4.13 | [+1.81, +6.39] | 10-1-2 | **Significantly Higher (95% CI > 0)** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0000 | 3.5 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **99.64** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0000 | 2.6 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0000 | 12.0 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **91.42** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.961 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0000 | 2.7 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **78.48** | 0.817 | 0.800 | 0.833 | 0.0% | 100.0% | 35.0% | 0.0% | 0.919 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0000 | 9.6 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 2.9 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **99.04** | 1.000 | 1.000 | 1.000 | N/A | 100.0% | 100.0% | 0.0% | 0.952 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0000 | 2.9 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **99.21** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.961 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0013 | 8.9 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **97.80** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.907 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0000 | 8.9 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **98.42** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/8/0 | 0 | 0 | $0.0000 | 2.8 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **99.96** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0000 | 3.2 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **99.86** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.994 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 24.3 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **78.89** | 0.254 | 0.222 | 0.286 | N/A | 100.0% | 100.0% | 0.0% | 0.849 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0107 | 66.9 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **98.54** | 0.950 | 0.952 | 0.947 | 100.0% | 100.0% | 100.0% | 0.0% | 0.977 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0036 | 22.7 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **88.16** | 0.932 | 0.889 | 0.976 | 75.0% | 100.0% | 83.8% | 0.0% | 0.638 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0000 | 4.8 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **94.45** | 1.000 | 1.000 | 1.000 | 75.0% | 100.0% | 83.8% | 0.0% | 0.927 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0068 | 48.0 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **85.26** | 1.000 | 1.000 | 1.000 | 20.0% | 100.0% | 48.0% | 0.0% | 0.894 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0027 | 22.4 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **95.85** | 1.000 | 1.000 | 1.000 | 71.4% | 100.0% | 81.4% | 0.0% | 0.978 | 100.0% | 86.7% | 0/12/0 | 0 | 0 | $0.0000 | 17.8 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **87.09** | 0.778 | 0.667 | 0.889 | 57.1% | 66.7% | 60.5% | 0.0% | 0.972 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 3.9 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **70.90** | 0.000 | 0.000 | 0.360 | 54.5% | 100.0% | 70.5% | 0.0% | 0.841 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 25.1 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **89.14** | 0.620 | 0.640 | 0.600 | 75.0% | 100.0% | 83.8% | 0.0% | 1.000 | 100.0% | 100.0% | 0/16/0 | 0 | 0 | $0.0000 | 4.5 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **88.71** | 0.591 | 0.667 | 0.516 | 100.0% | 100.0% | 100.0% | 0.0% | 0.844 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 7.9 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **95.93** | 0.889 | 0.889 | 0.889 | N/A | 100.0% | 100.0% | 0.0% | 0.907 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0000 | 22.8 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **97.97** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.898 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0032 | 18.1 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **96.68** | 1.000 | 1.000 | 1.000 | 80.0% | 100.0% | 87.0% | 0.0% | 0.964 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 3.8 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0000 | 2.9 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **99.94** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0000 | 7.6 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0000 | 2.7 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **92.51** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.951 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0000 | 7.8 | `passed` |
