# Corpus v2 Dev Evaluation — `WAVEC-CAND-R1-TP` (`wavec_cand_r1_tp`)

- **Evaluated UTC:** `2026-12-20T08:25:16Z`
- **Binary Git SHA:** `b759ff6` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `PASS` (timeouts=`0`, failures=`0`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `29/29`, fail `0`)
- **Total Spend / Latency:** `$0.0208` (`$0.00007/p`, tokens `1,484,308` in / `21,488` out, reasoning `12,560`, cached `1,540,198`) | `286.0s` total (`953 ms/p`, book p50 `5.3s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 29/29 | 0/0 | 300 | **92.55** | 0.862 | 0.849 | 0.884 | 74.7% | 100.0% | 85.2% | 0.6% | 0.943 | 100.0% | 89.5% | 29/29 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 19/19 | 0/0 | 194 | **94.22** | 0.910 | 0.900 | 0.917 | 78.0% | 100.0% | 87.2% | 0.9% | 0.948 | 100.0% | 87.6% | 19/19 |
| `dev-B` (GATE-1 holdout) | 10/10 | 0/0 | 106 | **89.39** | 0.769 | 0.751 | 0.823 | 68.4% | 100.0% | 81.5% | 0.0% | 0.934 | 100.0% | 93.3% | 10/10 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **96.27** | 0.984 | 0.981 | 0.987 | 80.0% | 100.0% | 87.8% | 0.0% | 0.972 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 13/13 | 0/0 | 160 | **87.98** | 0.711 | 0.686 | 0.758 | 67.5% | 100.0% | 82.1% | 1.3% | 0.907 | 100.0% | 98.2% | 13/13 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+8.29** | +0.272 | +0.294 | +0.229 | +12.5%p | +0.0%p | +5.7%p | -1.3%p | +0.065 | +0.0%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 14/14 | 0/0 | 151 | **91.94** | 0.822 | 0.804 | 0.865 | 74.0% | 100.0% | 84.3% | 1.2% | 0.961 | 100.0% | 100.0% | 14/14 |
| Non-Korean (`en/ja/zh`) | 15/15 | 0/0 | 149 | **93.13** | 0.899 | 0.890 | 0.902 | 75.4% | 100.0% | 86.1% | 0.0% | 0.927 | 100.0% | 79.8% | 15/15 |
| Digital native | 16/16 | 0/0 | 171 | **95.40** | 0.945 | 0.930 | 0.959 | 79.9% | 100.0% | 87.7% | 0.0% | 0.955 | 100.0% | 90.8% | 16/16 |
| Scan (incl. 2-up & real_layout) | 13/13 | 0/0 | 129 | **89.05** | 0.760 | 0.749 | 0.792 | 67.7% | 100.0% | 82.2% | 1.3% | 0.929 | 100.0% | 87.9% | 13/13 |
| lang=`ko` | 14/14 | 0/0 | 151 | **91.94** | 0.822 | 0.804 | 0.865 | 74.0% | 100.0% | 84.3% | 1.2% | 0.961 | 100.0% | 100.0% | 14/14 |
| lang=`en` | 5/5 | 0/0 | 47 | **95.13** | 0.834 | 0.831 | 0.838 | 100.0% | 100.0% | 100.0% | 0.0% | 0.958 | 100.0% | 97.9% | 5/5 |
| lang=`ja` | 3/3 | 0/0 | 32 | **82.86** | 0.882 | 0.842 | 0.921 | 33.3% | 100.0% | 56.7% | 0.0% | 0.788 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 4/4 | 0/0 | 42 | **94.10** | 0.917 | 0.917 | 0.896 | 66.7% | 100.0% | 83.8% | 0.0% | 0.951 | 100.0% | 61.9% | 4/4 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **98.77** | 1.000 | 1.000 | 1.000 | 93.3% | 100.0% | 95.7% | 0.0% | 0.982 | 100.0% | 55.5% | 3/3 |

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
| `slot_ledger_ok` | 9/29 |
| Total spend (USD) | `$0.0208` (`$0.00007/p`) |
| Tokens in / out / reasoning / cached | `1,484,308` / `21,488` / `12,560` / `1,540,198` |
| Total / per-page / p50 book time | `286.0s` / `953 ms/p` / `5.3s` |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 99 |
| `crit_tok_f1` | 73 |
| `footnote_bijection` | 31 |
| `tc_sc_drift` | 1 |

## 6. Paired Bootstrap 95% CI & W-T-L vs `BASE-v2.1-AUDITED`

> 10,000 resamples; tie band `|Δ| < 0.5` Book/100.

| Slice | Paired | Mean Δ | 95% CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| All dev | 29 | +5.55 | [+3.11, +7.91] | 22-1-6 | **Significantly Higher (95% CI > 0)** |
| `dev-A` | 19 | +5.70 | [+2.73, +8.67] | 15-0-4 | **Significantly Higher (95% CI > 0)** |
| `dev-B` (holdout) | 10 | +5.28 | [+1.26, +9.16] | 7-1-2 | **Significantly Higher (95% CI > 0)** |
| `synthetic_exact` | 16 | +5.83 | [+2.20, +9.50] | 12-0-4 | **Significantly Higher (95% CI > 0)** |
| `real_public` | 13 | +5.21 | [+2.35, +7.95] | 10-1-2 | **Significantly Higher (95% CI > 0)** |
| `ko` | 14 | +5.90 | [+3.16, +8.61] | 11-1-2 | **Significantly Higher (95% CI > 0)** |
| Non-`ko` | 15 | +5.22 | [+1.46, +8.99] | 11-0-4 | **Significantly Higher (95% CI > 0)** |
| Digital | 16 | +8.02 | [+5.00, +10.68] | 14-0-2 | **Significantly Higher (95% CI > 0)** |
| Scan | 13 | +2.52 | [-0.54, +6.04] | 8-1-4 | **Statistically Tied** |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0000 | 3.4 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **99.64** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.985 | 100.0% | 89.5% | 0/12/0 | 0 | 0 | $0.0000 | 2.6 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **100.00** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0000 | 11.1 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **86.84** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.928 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0000 | 2.6 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **75.77** | 0.817 | 0.800 | 0.833 | 0.0% | 100.0% | 35.0% | 0.0% | 0.803 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0028 | 24.0 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **99.99** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 2.8 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **99.96** | 1.000 | 1.000 | 1.000 | N/A | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/6/0 | 0 | 0 | $0.0000 | 2.8 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **99.25** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.963 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 2.6 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **97.80** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.906 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0000 | 8.7 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **98.43** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 100.0% | 0/8/0 | 0 | 0 | $0.0000 | 2.8 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **99.83** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.992 | 100.0% | 100.0% | 0/7/0 | 0 | 0 | $0.0000 | 3.2 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **95.99** | 1.000 | 1.000 | 1.000 | 75.0% | 100.0% | 83.8% | 0.0% | 0.992 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 19.6 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | OK | **77.01** | 0.207 | 0.200 | 0.214 | N/A | 100.0% | 100.0% | 0.0% | 0.816 | 100.0% | 100.0% | 0/10/0 | 0 | 0 | $0.0000 | 5.7 | `passed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **99.00** | 0.963 | 0.952 | 0.973 | 100.0% | 100.0% | 100.0% | 0.0% | 0.988 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 5.3 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **85.98** | 0.829 | 0.727 | 0.930 | 75.0% | 100.0% | 83.8% | 0.0% | 0.632 | 100.0% | 93.3% | 0/12/0 | 0 | 0 | $0.0000 | 4.7 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | OK | **86.60** | 1.000 | 1.000 | 1.000 | 25.0% | 100.0% | 51.2% | 0.0% | 0.918 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0074 | 45.0 | `passed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | OK | **82.50** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 0.906 | 100.0% | 100.0% | 0/9/0 | 0 | 0 | $0.0000 | 3.6 | `passed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **85.51** | 0.575 | 0.400 | 0.750 | 71.4% | 100.0% | 81.4% | 8.3% | 0.949 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 17.5 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **86.93** | 0.778 | 0.667 | 0.889 | 42.9% | 100.0% | 62.9% | 0.0% | 0.940 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 3.8 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **76.17** | 0.000 | 0.000 | 0.360 | 72.7% | 100.0% | 82.3% | 0.0% | 0.986 | 100.0% | 100.0% | 0/14/0 | 0 | 0 | $0.0000 | 24.3 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | OK | **89.14** | 0.620 | 0.640 | 0.600 | 75.0% | 100.0% | 83.8% | 0.0% | 0.999 | 100.0% | 100.0% | 0/16/0 | 0 | 0 | $0.0074 | 26.3 | `passed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **89.03** | 0.609 | 0.667 | 0.552 | 100.0% | 100.0% | 100.0% | 8.3% | 0.905 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 6.7 | `passed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | OK | **91.44** | 0.667 | 0.667 | 0.583 | N/A | 100.0% | 100.0% | 0.0% | 0.905 | 100.0% | 83.3% | 0/12/0 | 0 | 0 | $0.0000 | 16.0 | `passed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **97.97** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.899 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0032 | 16.6 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **96.43** | 1.000 | 1.000 | 1.000 | 80.0% | 100.0% | 87.0% | 0.0% | 0.952 | 100.0% | 100.0% | 0/12/0 | 0 | 0 | $0.0000 | 3.6 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **87.00** | 1.000 | 1.000 | 1.000 | 0.0% | 100.0% | 35.0% | 0.0% | 1.000 | 100.0% | 37.5% | 0/9/0 | 0 | 0 | $0.0000 | 2.8 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **99.98** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 26.7% | 0/8/0 | 0 | 0 | $0.0000 | 7.5 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **99.99** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0000 | 2.7 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **99.89** | 1.000 | 1.000 | 1.000 | 100.0% | 100.0% | 100.0% | 0.0% | 0.994 | 100.0% | 33.3% | 0/8/0 | 0 | 0 | $0.0000 | 7.7 | `passed` |
