# Corpus v2 Dev Evaluation — `BASE-v2-LIVE` (`base_v2_live`)

- **Evaluated UTC:** `2026-12-20T04:16:44Z`
- **Binary Git SHA:** `a640e09` (`unspine`)
- **Model / Decisions:** `muse-ember-1.1` / `liquid` (`d1.3-ultra`)
- **Concurrency / Timeout / Mode:** `UNSPINE_VISION_CONCURRENCY=2` / `360s` / `live`
- **Ruler:** `eval-ruler-v2.1` (Python SHA-256: `153947ac5df84647e2a7bba21c865202f10d83475803c10db00a706dff199fe6`, Rust SHA-256: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Timeout Gate (`timeouts == 0`):** `FAIL` (timeouts=`1`, failures=`5`; means exclude incomplete runs — NEVER folded as `0.0`)
- **Dev Split SHA-256:** `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c` (`corpus/v2/dev_split.json`)
- **EPUBCheck:** `enabled` (pass `23/29`, fail `0`)
- **Total Spend / Latency:** `$0.4384` (`$0.00146/p`, tokens `2,445,567` in / `340,262` out, reasoning `171,529`, cached `401,252`) | `2107.0s` total (`7023 ms/p`, book p50 `60.5s`)

## 1. All dev (29 books)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **All dev** | 23/29 | 1/5 | 300 | **88.68** | 0.658 | 0.560 | 0.762 | 82.5% | 98.6% | 88.6% | 2.6% | 0.935 | 99.2% | 87.5% | 23/23 |

## 2. `dev-A` (19 books — tuning) vs `dev-B` (10 books — GATE-1 holdout)

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev-A` (tuning) | 15/19 | 1/3 | 194 | **89.49** | 0.664 | 0.538 | 0.786 | 87.2% | 97.8% | 91.5% | 3.2% | 0.949 | 98.8% | 85.4% | 15/15 |
| `dev-B` (GATE-1 holdout) | 8/10 | 0/2 | 106 | **87.16** | 0.647 | 0.602 | 0.716 | 74.3% | 100.0% | 83.3% | 1.6% | 0.908 | 100.0% | 91.7% | 8/8 |

## 3. Track A (`synthetic_exact`) vs Track B (`real_public`) + Sim-to-Real Gap

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Track A: `synthetic_exact` | 16/16 | 0/0 | 140 | **91.93** | 0.751 | 0.649 | 0.853 | 88.3% | 97.9% | 92.2% | 1.7% | 0.965 | 100.0% | 82.5% | 16/16 |
| Track B: `real_public` | 7/13 | 1/5 | 160 | **81.24** | 0.445 | 0.356 | 0.553 | 70.1% | 100.0% | 80.5% | 4.8% | 0.866 | 97.5% | 99.1% | 7/7 |
| **Sim-to-Real Gap (`Synth - Real`)** | — | — | — | **+10.69** | +0.306 | +0.293 | +0.300 | +18.3%p | -2.1%p | +11.6%p | -3.1%p | +0.099 | +2.5%p | — | — |

## 4. Korean Subtotal vs Non-Korean, Languages, and Digital vs Scan

| Slice | OK/Tot | TO/Fail | Pages | **Completed Mean** | TOC F1 | H1 | Full | Pos% | Neg% | Stitch% | HF Leak% | Text NES | Media% | CritNum% | EC(ok) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | 10/14 | 1/3 | 151 | **89.00** | 0.657 | 0.573 | 0.762 | 83.9% | 100.0% | 90.6% | 5.2% | 0.936 | 100.0% | 100.0% | 10/10 |
| Non-Korean (`en/ja/zh`) | 13/15 | 0/2 | 149 | **88.44** | 0.658 | 0.550 | 0.762 | 81.5% | 97.4% | 87.1% | 0.6% | 0.934 | 98.7% | 78.0% | 13/13 |
| Digital native | 15/16 | 1/0 | 171 | **88.37** | 0.620 | 0.502 | 0.733 | 87.0% | 97.8% | 91.3% | 2.3% | 0.930 | 98.8% | 90.2% | 15/15 |
| Scan (incl. 2-up & real_layout) | 8/13 | 0/5 | 129 | **89.25** | 0.730 | 0.668 | 0.816 | 74.6% | 100.0% | 83.5% | 3.1% | 0.943 | 100.0% | 82.5% | 8/8 |
| lang=`ko` | 10/14 | 1/3 | 151 | **89.00** | 0.657 | 0.573 | 0.762 | 83.9% | 100.0% | 90.6% | 5.2% | 0.936 | 100.0% | 100.0% | 10/10 |
| lang=`en` | 4/5 | 0/1 | 47 | **87.75** | 0.439 | 0.202 | 0.676 | 100.0% | 100.0% | 100.0% | 0.0% | 0.982 | 100.0% | 97.4% | 4/4 |
| lang=`ja` | 3/3 | 0/0 | 32 | **83.25** | 0.799 | 0.741 | 0.858 | 50.0% | 100.0% | 67.5% | 2.8% | 0.780 | 100.0% | 97.8% | 3/3 |
| lang=`zh_hans` | 3/4 | 0/1 | 42 | **92.45** | 0.697 | 0.614 | 0.780 | 100.0% | 88.9% | 96.1% | 0.0% | 0.964 | 100.0% | 54.7% | 3/3 |
| lang=`zh_hant` | 3/3 | 0/0 | 28 | **90.53** | 0.772 | 0.759 | 0.762 | 70.0% | 100.0% | 80.5% | 0.0% | 0.993 | 94.2% | 55.5% | 3/3 |

## 5. Routing, Reliability & Cost Telemetry

| Metric | Value |
|---|---:|
| NativeFast pages | 32 |
| VLM pages | 199 |
| FixedRaster pages | 3 |
| Skipped blank pages | 0 |
| Degraded pages | 4 |
| Timeouts / Failures (excluded from means) | `1` / `5` (gate `timeouts==0`: `FAIL`) |
| Timeout book IDs | `v2d_real_ko_phwr_workforce` |
| Failed book IDs | `v2d_real_en_genzh_scan`, `v2d_real_ko_althusius_scan`, `v2d_real_ko_butterfly_ws_scan`, `v2d_real_ko_pm_whitepaper_scan`, `v2d_real_zhs_hanzi1956_scan` |
| Pending HITL reviews (All / completed pages) | 577 / 228p (**253.07** / 100p) |
| `reviews_per_100p` — Digital | 407 / 155p (**262.58** / 100p) |
| `reviews_per_100p` — Scan | 170 / 73p (**232.88** / 100p) |
| Tier-A valid EPUBs | 23/29 |
| EPUBCheck passed / failed | 23 / 0 |
| `slot_ledger_ok` | 5/29 |
| Total spend (USD) | `$0.4384` (`$0.00146/p`) |
| Tokens in / out / reasoning / cached | `2,445,567` / `340,262` / `171,529` / `401,252` |
| Total / per-page / p50 book time | `2107.0s` / `7023 ms/p` / `60.5s` |

### Failed Page Check Breakdown (`report.json` proxy)

| Check Name | Count |
|---|---:|
| `slot_accounting_bijection` | 128 |
| `transcription_complete` | 114 |
| `overall_fidelity` | 104 |
| `crit_tok_f1` | 99 |
| `reading_order_correct` | 79 |
| `needs_human_review` | 25 |
| `footnote_bijection` | 16 |
| `crop_includes_body_or_caption` | 8 |
| `crop_clips_content` | 3 |
| `tc_sc_drift` | 1 |

## 7. Per-Book Scores & Telemetry

| Book ID | Split | Track | Lang | Mode | P | Status | **Book/100** | TOC | H1 | Full | Pos% | Neg% | Stitch | HF% | NES | Media | CritNum | NF/VLM/FR | Deg | Rev | Cost | Sec | EC |
|---|---|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---|
| `v2d_en_acad_2col` | `dev-A` | synth | `en` | digital | 7 | OK | **87.62** | 0.381 | 0.000 | 0.762 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/7/0 | 0 | 31 | $0.0147 | 47.1 | `passed` |
| `v2d_en_book_1col` | `dev-A` | synth | `en` | digital | 12 | OK | **82.21** | 0.261 | 0.000 | 0.522 | 100.0% | 100.0% | 100.0% | 0.0% | 0.983 | 100.0% | 89.5% | 7/5/0 | 0 | 28 | $0.0081 | 32.4 | `passed` |
| `v2d_en_degraded_scan` | `dev-A` | synth | `en` | scan | 6 | OK | **93.33** | 0.667 | 0.500 | 0.833 | 100.0% | 100.0% | 100.0% | 0.0% | 1.000 | 100.0% | 100.0% | 0/6/0 | 0 | 20 | $0.0117 | 62.9 | `passed` |
| `v2d_ja_tategaki_digital` | `dev-A` | synth | `ja` | digital | 10 | OK | **89.02** | 1.000 | 1.000 | 1.000 | 50.0% | 100.0% | 67.5% | 0.0% | 0.858 | 100.0% | 100.0% | 0/10/0 | 0 | 10 | $0.0191 | 55.6 | `passed` |
| `v2d_ja_tategaki_scan` | `dev-B` | synth | `ja` | scan | 10 | OK | **82.54** | 0.903 | 0.889 | 0.917 | 25.0% | 100.0% | 51.2% | 0.0% | 0.843 | 100.0% | 100.0% | 0/10/0 | 0 | 15 | $0.0176 | 81.5 | `passed` |
| `v2d_ko_essay_1col` | `dev-A` | synth | `ko` | digital | 14 | OK | **91.34** | 0.750 | 0.667 | 0.833 | 100.0% | 100.0% | 100.0% | 14.3% | 0.989 | 100.0% | 100.0% | 2/12/0 | 0 | 31 | $0.0202 | 60.5 | `passed` |
| `v2d_ko_journal_mixed` | `dev-A` | synth | `ko` | digital | 6 | OK | **86.30** | 0.318 | 0.000 | 0.636 | N/A | 100.0% | 100.0% | 0.0% | 0.997 | 100.0% | 100.0% | 0/6/0 | 0 | 29 | $0.0139 | 42.2 | `passed` |
| `v2d_ko_law_statute` | `dev-A` | synth | `ko` | digital | 12 | OK | **93.38** | 0.742 | 0.667 | 0.818 | 100.0% | 100.0% | 100.0% | 0.0% | 0.927 | 100.0% | 100.0% | 3/9/0 | 0 | 40 | $0.0172 | 61.2 | `passed` |
| `v2d_ko_monograph_scan` | `dev-A` | synth | `ko` | scan | 9 | OK | **96.01** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.908 | 100.0% | 100.0% | 0/9/0 | 0 | 22 | $0.0153 | 78.1 | `passed` |
| `v2d_ko_tables_report` | `dev-B` | synth | `ko` | digital | 8 | OK | **96.15** | 0.903 | 0.889 | 0.917 | 100.0% | 100.0% | 100.0% | 12.5% | 0.998 | 100.0% | 100.0% | 1/7/0 | 0 | 33 | $0.0194 | 52.2 | `passed` |
| `v2d_ko_tech_2col` | `dev-A` | synth | `ko` | digital | 7 | OK | **95.03** | 0.773 | 0.667 | 0.880 | 100.0% | 100.0% | 100.0% | 0.0% | 0.978 | 100.0% | 100.0% | 0/7/0 | 0 | 31 | $0.0166 | 44.7 | `passed` |
| `v2d_ko_twoup_scan` | `dev-B` | synth | `ko` | 2up-scan | 6 | OK | **98.17** | 0.924 | 0.889 | 0.960 | 100.0% | 100.0% | 100.0% | 0.0% | 0.998 | 100.0% | 100.0% | 0/12/0 | 0 | 14 | $0.0210 | 90.0 | `passed` |
| `v2d_real_en_genzh_scan` | `dev-B` | real | `en` | scan | 10 | FAIL(1) | EXCL | 0.000 | 0.000 | 0.000 | N/A | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0000 | 0.0 | `missing_or_failed` |
| `v2d_real_en_sae_annot` | `dev-B` | real | `en` | digital | 12 | OK | **87.84** | 0.447 | 0.308 | 0.586 | 100.0% | 100.0% | 100.0% | 0.0% | 0.945 | 100.0% | 100.0% | 4/8/0 | 0 | 24 | $0.0204 | 59.1 | `passed` |
| `v2d_real_ja_vqa_gaze` | `dev-A` | real | `ja` | digital | 12 | OK | **78.17** | 0.495 | 0.333 | 0.656 | 75.0% | 100.0% | 83.8% | 8.3% | 0.639 | 100.0% | 93.3% | 0/12/0 | 0 | 31 | $0.0299 | 105.7 | `passed` |
| `v2d_real_ko_althusius_scan` | `dev-B` | real | `ko` | scan | 12 | FAIL(1) | EXCL | 0.000 | 0.000 | 0.000 | 0.0% | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0000 | 0.0 | `missing_or_failed` |
| `v2d_real_ko_butterfly_ws_scan` | `dev-A` | real | `ko` | scan | 9 | FAIL(1) | EXCL | 0.000 | 0.000 | 0.000 | 0.0% | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0000 | 0.0 | `missing_or_failed` |
| `v2d_real_ko_healing_agri_scan` | `dev-A` | real | `ko` | scan | 12 | OK | **85.86** | 0.575 | 0.400 | 0.750 | 85.7% | 100.0% | 90.7% | 25.0% | 0.998 | 100.0% | 100.0% | 0/12/0 | 0 | 19 | $0.0256 | 114.9 | `passed` |
| `v2d_real_ko_local_creators` | `dev-B` | real | `ko` | digital | 14 | OK | **79.23** | 0.667 | 0.667 | 0.667 | 33.3% | 100.0% | 56.7% | 0.0% | 0.728 | 100.0% | 100.0% | 8/6/0 | 0 | 19 | $0.0126 | 41.1 | `passed` |
| `v2d_real_ko_phwr_walk_scan` | `dev-B` | real | `ko` | scan | 14 | OK | **68.49** | 0.000 | 0.000 | 0.200 | 36.4% | 100.0% | 58.6% | 0.0% | 0.838 | 100.0% | 100.0% | 0/11/3 | 3 | 56 | $0.0282 | 312.8 | `passed` |
| `v2d_real_ko_phwr_workforce` | `dev-A` | real | `ko` | digital | 16 | TIMEOUT | EXCL | 0.000 | 0.000 | 0.000 | 0.0% | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0277 | 360.0 | `missing_or_failed` |
| `v2d_real_ko_pm_whitepaper_scan` | `dev-A` | real | `ko` | scan | 12 | FAIL(1) | EXCL | 0.000 | 0.000 | 0.000 | 0.0% | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0000 | 0.0 | `missing_or_failed` |
| `v2d_real_zhs_hanzi1956_scan` | `dev-A` | real | `zh_hans` | scan | 13 | FAIL(1) | EXCL | 0.000 | 0.000 | 0.000 | N/A | 0.0% | 0.0% | 100.0% | 0.000 | 0.0% | 0.0% | 0/0/0 | 0 | 0 | $0.0000 | 0.0 | `missing_or_failed` |
| `v2d_real_zhs_pubchoice` | `dev-B` | real | `zh_hans` | digital | 12 | OK | **86.97** | 0.434 | 0.286 | 0.583 | 100.0% | 100.0% | 100.0% | 0.0% | 0.914 | 100.0% | 100.0% | 3/9/0 | 0 | 12 | $0.0184 | 57.2 | `passed` |
| `v2d_real_zht_steel_asean` | `dev-A` | real | `zh_hant` | digital | 12 | OK | **82.13** | 0.500 | 0.500 | 0.429 | 60.0% | 100.0% | 74.0% | 0.0% | 0.998 | 82.5% | 100.0% | 2/10/0 | 1 | 29 | $0.0250 | 121.6 | `passed` |
| `v2d_zhs_book_digital` | `dev-A` | synth | `zh_hans` | digital | 9 | OK | **92.33** | 0.733 | 0.667 | 0.800 | 100.0% | 66.7% | 88.3% | 0.0% | 1.000 | 100.0% | 37.5% | 1/8/0 | 0 | 30 | $0.0148 | 47.7 | `passed` |
| `v2d_zhs_mono_scan` | `dev-A` | synth | `zh_hans` | scan | 8 | OK | **98.03** | 0.923 | 0.889 | 0.957 | 100.0% | 100.0% | 100.0% | 0.0% | 0.979 | 100.0% | 26.7% | 0/8/0 | 0 | 9 | $0.0135 | 64.9 | `passed` |
| `v2d_zht_book_digital` | `dev-B` | synth | `zh_hant` | digital | 8 | OK | **97.88** | 0.894 | 0.889 | 0.900 | 100.0% | 100.0% | 100.0% | 0.0% | 0.999 | 100.0% | 33.3% | 1/7/0 | 0 | 29 | $0.0139 | 44.8 | `passed` |
| `v2d_zht_mono_scan` | `dev-A` | synth | `zh_hant` | scan | 8 | OK | **91.57** | 0.923 | 0.889 | 0.957 | 50.0% | 100.0% | 67.5% | 0.0% | 0.981 | 100.0% | 33.3% | 0/8/0 | 0 | 15 | $0.0137 | 69.0 | `passed` |
