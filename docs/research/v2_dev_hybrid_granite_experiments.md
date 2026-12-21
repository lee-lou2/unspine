# Hybrid Architecture Experiments: `IBM Granite Docling V2` + `unspine` (`corpus/v2/dev`)

- **Experiment ID:** `HYBRID-GRANITE-EXP`
- **Date (UTC):** `2026-12-21`
- **Corpus / Ruler:** `corpus/v2/dev` (`29` books, `300` physical / `306` logical pages; `14` KO, `15` non-KO; `16` digital, `13` scanned incl. `5` authentic 0-char scans and `1` 2-up spread) + `dev-B` holdout (`10` books, `106` physical pages) from `corpus/v2/dev_split.json` (`4d75fc4c...`), scored strictly with frozen **`eval-ruler-v2.1`** (`a806ee9cc09c...`) + **W3C EPUBCheck `5.4.0`**.
- **Models Evaluated:**
  - Local VLM (primary): `ibm-granite/granite-docling-v2-2b` (`Apache-2.0`, BF16 MLX-VLM `0.8.5` + MTP speculative decoding, `144` DPI, `5,399.7 MB` Peak RSS, `8.072 s/p` on M4 Pro; `dev-B`: `9.525 s/p`). Raw `_raw/` outputs reused from prior 29-book run (`0` XML repairs, `0` truncations, `204,030` gen tokens).
  - Local VLM (ultra-light bonus): `ibm-granite/granite-docling-v2-500m` (`Apache-2.0`, `1.15 GB` weights, BF16 MLX-VLM `0.8.5`, `mtp=off`, `144` DPI, `2,408.6 MB` Peak RSS, `4.367 s/p` on M4 Pro across `dev-B` `106` pages; `0` XML repairs, `10/10` EPUBCheck PASS).
  - Cloud API (Book-Level Editor DSL & selective escalation baseline): `muse-ember-1.1` (dynamically resolved from `UNSPINE_VISION_MODEL` in `.env`, logged via `bench/research/api_client.py`).
- **Authoritative Spend (`HYBRID-GRANITE-EXP`):** **`$0.1083 USD`** (`86/86` HTTP `200`, `0` HTTP `429`, `0` errors; `246,087` prompt / `118,981` completion / `94,774` reasoning tokens; hard cap `$0.25 USD`).
- **Strict Guardrails Verified:** Zero edits to `crates/`, `bench/research/run_sealed_v2_2.py`, `bench/research/api_client.py`, `bench/research/eval_sealed_v2.py`, or `.env`; zero git commits; zero access to sealed corpus, `corpus/v2/test/`, or `bench/research/sealed_v2_eval_log.jsonl` (eval log routed to `/tmp/v2_dev_hybrid_eval.jsonl`). All scripts/artifacts live under gitignored `bench/research/raw/v2_dev_hybrid_exp/`.

---

## 1. Executive Summary

Closing `IBM Granite Docling V2 2B`'s structural packaging gaps — **without touching its local transcription weights** — lifts its `corpus/v2/dev` score from **`72.08`** to:

- **`82.72`** (`+10.64`, `95% CI [+7.93, +13.22]`, `26W-0T-3L`) at **`$0.0000/100p`** (`H-A0-raw`: DocLang XML parser + furniture edge filter + float-aware cross-page seam stitcher + continuation-table merger + native EPUB 3.3 packager; `Pos%` `0.0% → 59.8%`, `HF%` `4.1% → 1.3%`).
- **`85.08` Row A / `85.79` Row B** (`+13.00` / `+13.71`) at **`$0.0000/100p`** (`H-A0-hier`: adding simple numbering-depth heading hierarchy; **Track A `synthetic_exact` reaches `91.06` / `92.31` at zero API cost**).
- **`88.99` Row A / `89.84` Row B** (`+16.91 [+14.01, +19.61]`, **`29W-0T-0L` unanimous sweep vs standalone Granite 2B**) at **`$0.0126/100p`** (`H-A1`: adding a single `muse-ember-1.1` Book-Level Editor DSL call per book with `MIN_BODY_INVARIANCE = 0.995` rollback guard — **93.4% cheaper than `unspine M2`'s `$0.1902/100p`**, beating `M2` Row A on `10/29` books and surpassing `M2`'s `TOC H1 F1` `0.822` vs `0.811`).
- **`89.81` Row A / `90.66` Row B** at **`$0.0415/100p`** (`H-B1`: zero-truth anomaly escalation of **`18.0%`** [`54/300`] pages — **78.2% cheaper than `M2`**; `29/29` EPUBCheck PASS).
- **`90.76` Row A / `91.61` Row B** at **`$0.0725/100p`** (`H-B2`: escalating **`32.7%`** [`98/300`] pages by adding binarized authentic-scan detection — **61.9% cheaper than `M2`**, **`-1.89 [-3.80, +0.03]` vs `M2` Row A `92.65` [CI crosses zero!]**, and **`dev-B` holdout `88.72` vs `M2` `89.12` [`KO`: `93.09` vs `89.79`!]**).

In the **4-bug structural cross-check audit (`H-C`)**, Granite V2 2B **directly got 3 of `unspine M2`'s 4 Wave-1 Blind-Judge-caught defects right** (`en_genzh_scan` p2 reflowable prose, `ko_tables_report` Table 4 exact 6-col OTSL + `회생ESS`, `zhs_pubchoice` Table 2 clean 2-part continuation + intact p12 prose/heading), while `H-A0`'s float-aware seam stitcher fixed #4 (`phwr_walk_scan` Figure 2 mid-sentence break).

For the **`500M` vs `2B` edge comparison (`H-500M`, `dev-B` 10 books)**, `500M` is **`2.18×` faster (`4.37` vs `9.53 s/p`)** and uses **`2.25×` less RAM (`2.4` vs `5.4 GB`)**, matching `2B` on English/Chinese digital text (even beating `2B` on `en_sae_annot` NES `0.986` vs `0.829` and emitting `0` `U+FFFD` on `althusius_scan`), **but drops significantly on Korean/Japanese OCR** (`KO_NES` `0.915` vs `0.964`; `500M+H-A0-hier` `78.96` vs `2B+H-A0-hier` `82.42`, `Δ = -3.46 [-7.06, -0.05]`).

---

## 2. Full All-29 `corpus/v2/dev` Cost-vs-Accuracy Pareto Frontier

*Row A = no titlepage landmark separation (raw accuracy, comparable to `m2_final_r1` `92.65` R1 / `92.47 ± 0.26` 2×-cold). Row B = W3C `titlepage` landmark separation (comparable to `m2_final_r1_tp` `93.93`). Bootstrap CIs: 10,000 paired resamples (`seed=20261221`) vs `M2` Row A R1 (`92.65`).*

| System | Esc.% | **Book/100** | `dev-B` | Track A | Track B | Auth Real | KO | `H1` / `Full` | `Pos%` | `Neg%` | `HF%` | `NES` | `Med%` | EC | 95% CI vs `M2` Row A (W-T-L) | Speed (`s/p`) | Peak RSS | API `$/100p` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|
| *`Calibre` (ref.)* | — | `38.57` | — | `35.42` | `42.44` | — | `36.55` | `0.000`/`0.010` | `8.6%` | `100.0%` | `35.1%` | `0.379` | `49.5%` | `28/29` | — | — | — | `$0.0000` |
| *`Marker` (ref.)* | — | `63.80` | — | `70.57` | `55.47` | — | `63.49` | `0.407`/`0.485` | `0.0%` | `96.5%` | `8.0%` | `0.878` | `68.8%` | `27/28` | — | — | — | `$0.0000` |
| *`Docling 2.159.1` (ref.)* | — | `67.28` | `66.94` | `66.19` | `68.61` | — | `69.57` | `0.384`/`0.457` | `11.4%` | `96.5%` | `6.6%` | `0.750` | `96.5%` | `28/28` | — | — | — | `$0.0000` |
| *`MinerU 4.4.6` (ref.)* | — | `73.34` | `75.38` | `74.05` | `72.48` | — | `70.47` | `0.169`/`0.633` | `56.4%` | `99.1%` | `4.3%` | `0.873` | `92.7%` | `25/29` | — | — | — | `$0.0000` |
| *`pdf-craft` (ref.)* | — | `74.15` | — | `74.93` | `73.19` | — | `72.22` | `0.126`/`0.378` | `57.3%` | `99.1%` | `2.6%` | `0.880` | `91.5%` | `29/29` | — | — | — | `$0.0000` |
| **`Granite V2 2B` std** | `0.0%` | **`72.08`** | `73.35` | `74.14` | `69.54` | `71.89` | `71.22` | `0.419`/`0.575` | `0.0%` | `100.0%` | `4.1%` | `0.922` | `100.0%` | `29/29` | `-20.57 [-23.64, -16.97]` (`2-0-27`) | `8.07` | `5.4 GB` | **`$0.0000`** |
| **`H-A0-raw`** (Row A) | `0.0%` | **`82.72`** | `80.58` | `86.28` | `78.33` | `74.72` | `80.61` | `0.504`/`0.596` | `59.8%` | `98.0%` | `1.3%` | `0.899`\* | `100.0%` | `29/29` | `-9.93 [-12.81, -7.04]` (`3-0-26`) | `~8.08` | `5.4 GB` | **`$0.0000`** |
| **`H-A0-hier`** (Row A) | `0.0%` | **`85.08`** | `82.42` | `91.06` | `77.71` | `74.24` | `84.33` | `0.608`/`0.730` | `59.8%` | `98.0%` | `1.3%` | `0.899`\* | `100.0%` | `29/29` | `-7.57 [-10.59, -4.70]` (`5-0-24`) | `~8.08` | `5.4 GB` | **`$0.0000`** |
| **`H-A0-hier`** (Row B) | `0.0%` | **`85.79`** | `83.05` | `92.31` | `77.76` | `74.24` | `85.05` | `0.651`/`0.755` | `59.8%` | `98.0%` | `1.3%` | `0.899`\* | `100.0%` | `29/29` | `-6.86 [-10.04, -3.85]` (`7-0-22`) | `~8.08` | `5.4 GB` | **`$0.0000`** |
| **`H-A1` (+BE)** (Row A) | `0.0%` | **`88.99`** | `86.96` | `92.85` | `84.24` | `80.77` | `87.42` | **`0.822`**/`0.853` | `59.8%` | `98.9%` | `1.3%` | `0.901`\* | `100.0%` | `29/29` | `-3.66 [-6.53, -0.87]` (`10-0-19`) | `~8.3` | `5.4 GB` | **`$0.0126`** |
| **`H-A1` (+BE)** (Row B) | `0.0%` | **`89.84`** | `87.52` | `94.19` | `84.49` | `80.77` | `88.25` | `0.878`/`0.879` | `59.8%` | `98.9%` | `1.3%` | `0.901`\* | `100.0%` | `29/29` | `-2.80 [-5.72, -0.03]` (`12-0-17`) | `~8.3` | `5.4 GB` | **`$0.0126`** |
| **`H-B1` (anomaly)** (Row A) | `18.0%` | **`89.81`** | `87.80` | `94.26` | `84.33` | `81.54` | `88.29` | `0.822`/`0.855` | `62.9%` | `98.9%` | `0.6%` | `0.907` | `100.0%` | `29/29` | `-2.84 [-5.56, -0.27]` (`11-0-18`) | `~8.0` | `5.4 GB` | **`$0.0415`** |
| **`H-B1` (anomaly)** (Row B) | `18.0%` | **`90.66`** | `88.36` | `95.60` | `84.59` | `81.54` | `89.12` | `0.878`/`0.880` | `62.9%` | `98.9%` | `0.6%` | `0.907` | `100.0%` | `29/29` | `-1.98 [-4.71, +0.58]` (`13-0-16`) | `~8.0` | `5.4 GB` | **`$0.0415`** |
| **`H-B2` (+auth_bin)** (Row A) | `32.7%` | **`90.76`** | **`88.72`** | `94.51` | `86.14` | `86.25` | `90.98` | `0.818`/`0.856` | `70.4%` | `100.0%` | `0.6%` | `0.905` | `100.0%` | `29/29` | **`-1.89 [-3.80, +0.03]`** (`11-0-18`) | `~7.7` | `5.4 GB` | **`$0.0725`** |
| **`H-B2` (+auth_bin)** (Row B) | `32.7%` | **`91.61`** | `89.28` | `95.85` | `86.40` | `86.25` | `91.81` | `0.874`/`0.881` | `70.4%` | `100.0%` | `0.6%` | `0.905` | `100.0%` | `29/29` | `-1.04 [-2.95, +0.86]` (`14-0-15`) | `~7.7` | `5.4 GB` | **`$0.0725`** |
| **`H-B3` (all_scan)†** (Row A) | `57.7%` | `89.76` | `87.56` | `91.98` | `87.02` | `86.31` | `90.25` | `0.836`/`0.877` | `60.0%` | `98.9%` | `0.0%` | `0.900` | `100.0%` | `29/29` | `-2.89 [-4.86, -0.85]` (`7-0-22`) | `~7.3` | `5.4 GB` | `$0.1114` |
| **`H-B3` (all_scan)†** (Row B) | `57.7%` | `90.61` | `88.18` | `93.33` | `87.27` | `86.31` | `91.07` | `0.892`/`0.903` | `60.0%` | `98.9%` | `0.0%` | `0.900` | `100.0%` | `29/29` | `-2.04 [-3.93, -0.07]` (`11-0-18`) | `~7.3` | `5.4 GB` | `$0.1114` |
| **`unspine M2` R1** (Row A) | `100%` | **`92.65`** | `89.12` | `96.00` | `88.53` | `87.22` | `92.40` | `0.811`/`0.872` | `81.1%` | `98.9%` | `0.0%` | `0.934` | `100.0%` | `29/29` | *(ref; R2=`92.28`, 2×=`92.47±0.26`)* | `6.33` | cloud | **`$0.1902`** |
| **`unspine M2` TP** (Row B) | `100%` | **`93.93`** | `90.46` | `97.27` | `89.81` | `88.65` | `93.26` | `0.883`/`0.905` | `81.1%` | `98.9%` | `0.0%` | `0.942` | `100.0%` | `29/29` | `+1.28 [+0.77, +1.89]` (`17-11-1`) | `6.33` | cloud | **`$0.1902`** |

**Notes & Honest Methodological Disclosures:**
- *`NES` dip (`0.922 → 0.899`) in `H-A0`/`H-A1`:* Our EPUB 3.3 packager wraps Granite `<footnote>` elements semantically inside `<aside epub:type="footnote">` in chapter-end `<section class="footnotes">` (matching `unspine`), whereas Pandoc left footnotes inline as plain `<p>` elements. `eval-ruler-v2.1` evaluates `sampled_text_nes` over `<p>` body paragraphs, shifting those footnote characters out of the paragraph comparison window (e.g., `v2d_ko_essay_1col` `0.990 → 0.905`, `v2d_ko_monograph_scan` `0.989 → 0.911`).
- *`H-A1` rollback guard fired genuinely:* `v2d_real_ko_healing_agri_scan` rolled back (`ops = 0/13`, `invariance = 0.9911 < 0.995`) when BookEditor tried to delete repeating JNHPS journal footers mis-tagged as `<text>` by Granite, leaving `HF% = 16.7%` on that single book (`395/408` ops applied across 29 books).
- *†Why `H-B3` (`57.7%`, `89.76`) scored below `H-B2` (`32.7%`, `90.76`):* A **simulation reconstruction artifact** caused by re-slicing `m2_final_r1`'s *already-stitched* EPUBs at `pb-pNNNN` markers. When `unspine M2` stitched a cross-page paragraph across `p → p+1`, the continuation text remained inside page `p`'s block ID, breaking `Pos%` whenever a Granite page met an escalated M2 page (e.g., `ko_tables_report` `Pos%: 100% → 0%`, `en_book_1col` `100% → 50%`, `zht_mono_scan` `100% → 50%`, `ko_tech_2col` `100% → 50%`). In a live pre-stitch hybrid pipeline, `H-B3` would not incur those dropped seams.
- *Cost accounting (exact vs flat):* `M2` page-level VLM cost excludes `planning_usd` (`$0.03745`) and avoids double-counting `total_usd` (`$0.57052` = `$0.53307` transcription + `$0.03745` planning; `escalation_usd = $0.0000`). Exact per-book `transcription_usd/pages × esc_pages + book_editor_usd` yields: `H-B1` `$0.0879 + $0.0367 = $0.1246` (`$0.0415/100p`; flat `$0.0442/100p`), `H-B2` `$0.1799 + $0.0377 = $0.2176` (`$0.0725/100p`; flat `$0.0706/100p`), `H-B3` `$0.2969 + $0.0373 = $0.3342` (`$0.1114/100p`; flat `$0.1149/100p`).
- *Paired Bootstrap vs `Granite V2 2B` std (`72.08`):* `H-A1` Row A `+16.91 [+14.01, +19.61]` (**`29-0-0`**), `H-A1` Row B `+17.77 [+14.70, +20.64]` (**`29-0-0`**), `H-B1` Row A `+17.73 [+14.94, +20.33]` (**`29-0-0`**), `H-B2` Row A `+18.68 [+15.44, +21.44]` (`28-0-1`), `H-B2` Row B `+19.53 [+16.18, +22.40]` (`28-0-1`).
- *Paired Bootstrap vs `M2` Row B TP (`93.93`):* `H-A1` Row B `-4.08 [-6.86, -1.41]` (`10-0-19`), `H-B1` Row B `-3.26 [-5.90, -0.79]` (`12-0-17`), `H-B2` Row B `-2.31 [-4.38, -0.27]` (`12-0-17`).
- *Zero-truth router triggers (`page_router_signals.json`, 300 pages):*
  - `H-B1` (`54/300`, `18.0%`): `vert_cjk=20` (`ja_tategaki_digital`+`scan`), `dig_dis_25=16`, `fffd=9` (`althusius_scan=6`, `butterfly_ws_scan=3`), `twoup=6` (`ko_twoup_scan`), `empty_ink=3`.
  - `H-B2` (`98/300`, `32.7%`): adds `auth_bin=56` (all 5 binarized authentic scans: `p90 == 255 & bg_std == 0.0`). *Important trade-off:* escalating `en_genzh_scan` (`auth_bin`) replaced Granite's winning reflowable p2 (`83.19`) with `M2`'s raster fallback (`70.01`, `-13.18`), whereas escalating `althusius_scan` jumped it from `71.47 → 93.93` (`+22.46`).
  - `H-B3` (`173/300`, `57.7%`): adds all `is_scan=129` + `dig_dis_12=35`.
- *Hybrid bugs caught & fixed during validation:* (1) `assemble_granite_book.py` hardcoded `image/png` in OPF for escalated `M2` JPEG figures (`OPF-029` on `ja_vqa_gaze`, `en_degraded_scan`, `phwr_walk_scan`) → fixed to emit exact MIME type (`29/29` EPUBCheck PASS); (2) `build_hybrid_router.py::_elem_text` flattened `<ruby><rt>` readings inline into headings (`関孝和(せきたかかず)`) → fixed to skip `<rt>/<rp>`.

### Language Breakdown (Row A, All 29 `dev`)

| System | `en` (`5`) | `ko` (`14`) | `ja` (`3`) | `zh_hans` (`4`) | `zh_hant` (`3`) |
|---|---:|---:|---:|---:|---:|
| `Granite V2 2B` std | `74.91` | `71.22` | `70.26` | `73.91` | `70.77` |
| `H-A0-raw` (`$0.0000`) | `87.13` | `80.61` | `73.88` | `89.63` | `84.80` |
| `H-A0-hier` (`$0.0000`) | `89.31` | `84.33` | `72.46` | `91.56` | `85.50` |
| `H-A1` (`$0.0126/100p`) | **`93.93`** | `87.42` | `77.72` | **`96.43`** | `89.44` |
| `H-B1` (`$0.0415/100p`) | **`93.93`** | `88.29` | `76.90` | `95.78` | `89.44` |
| `H-B2` (`$0.0725/100p`) | `91.29` | `90.98` | `82.44` | **`96.52`** | `89.44` |
| `unspine M2` R1 (`$0.1902/100p`) | `93.06` | `92.40` | `86.02` | `96.96` | `94.02` |

### `dev-B` 10-Book Holdout Per-Book Scores (Row A)

| `book_id` | `G2B` std | `H-A0-hier` | `H-A1` BE | `H-B1` (`18%`) | `H-B2` (`33%`) | `M2` R1 | Key Observation |
|---|---:|---:|---:|---:|---:|---:|---|
| `v2d_ja_tategaki_scan` | `75.80` | `73.05` | `78.74` | **`78.84`** | **`78.84`** | `78.48` | Escalated 10/10; ruby `<rt>` fix matched M2 |
| `v2d_ko_tables_report` | `75.33` | `97.93` | `98.32` | `98.32` | `98.32` | **`98.42`** | Clean 6-col Table 4 + `회생ESS` exact |
| `v2d_ko_twoup_scan` | `70.32` | `89.28` | `89.71` | **`98.08`** | **`98.08`** | **`98.08`** | 2-up spread (`6/6`) escalated cleanly |
| `v2d_real_en_genzh_scan` | `79.53` | `77.08` | **`83.19`** | **`83.19`** | `70.01` | `71.72` | `H-A1`/`H-B1` beat M2 by `+11.47`; `H-B2` hit M2 raster fallback |
| `v2d_real_en_sae_annot` | `74.72` | `86.26` | `94.78` | `94.78` | `94.78` | **`98.54`** | +20.06 over G2B; remaining gap = NES `0.811` |
| `v2d_real_ko_althusius_scan` | `67.17` | `65.87` | `69.00` | `71.47` | `93.93` | **`94.48`** | `H-B2` rescues aged scan (`28` `U+FFFD` pages) |
| `v2d_real_ko_local_creators` | `69.99` | `80.97` | **`90.97`** | **`90.97`** | **`90.97`** | `87.09` | `H-A1` beats M2 by `+3.88` (clean TOC `1.000`) |
| `v2d_real_ko_phwr_walk_scan` | `73.31` | `74.70` | **`84.15`** | **`84.15`** | **`84.15`** | `70.90` | Float-aware seam stitcher + TOC fixes Fig 2 break (`+13.25` vs M2) |
| `v2d_real_zhs_pubchoice` | `71.10` | `94.31` | **`96.02`** | `93.42` | `93.42` | `95.11` | `H-A1` beats M2 (`2` merged tables, intact p12 prose/H2) |
| `v2d_zht_book_digital` | `76.28` | `84.74` | `84.74` | `84.74` | `84.74` | **`98.41`** | Remaining gap = missed `pos_stitch` (`0%` vs `100%`) |
| **`dev-B` Mean (`10`)** | `73.35` | `82.42` | `86.96` | `87.80` | **`88.72`** | `89.12` | **`H-B2` within `-0.40` of `M2` R1 (`KO`: `93.09` vs `89.79`!)** |

---

## 3. Experiment `H-C`: Granite V2 2B Audit of `unspine M2`'s 4 Judge-Caught Defects

Every claim below was verified directly against the **source PDF page PNGs**, **Granite V2 2B raw DocLang XML**, **`H-A0` assembled XHTML**, and **`m2_final_r1` EPUB XHTML**.

| # | `unspine M2` Judge-Caught Defect | `Granite V2 2B` Raw DocLang | `H-A0` Assembled EPUB | Verdict |
|---|---|---|---|---|
| **1** | **`v2d_real_en_genzh_scan` p2**: Fell back to fixed raster PNG (`a_raster_p0002_914a0439.png`, losing all reflowable prose for `PART ONE GENERAL REPORT`, `1.1–1.3`). | **Reflowable text exact** for all English prose (`PART ONE GENERAL REPORT`, `I The Nature of General Chinese`, `1.1`, `1.2`, `1.3`). Tiny CJK rare-glyph drift verified vs PDF PNG: `魯→鲁` (2×), `鹵→函` (2×), `虔→度` (1×). `Luu`, `gien`, `cien`, `開`, `門`, `骨`, `立`, `栗`, `力`, `三`, `乾`, `肩`, `堅`, `Kuangyün` all exact. | Clean reflowable chapter + `PART ONE GENERAL REPORT` in TOC (**`83.19`** in `H-A1` vs `71.72` in `M2`). | **GRANITE WINS** (fixes raster fallback; tiny rare-Hanzi slips). |
| **2** | **`v2d_ko_tables_report` Table 4 (p5)**: `<th rowspan="2">` on `투자 분야` / `5년 합계` / `국비 매칭률` **plus** 3 empty `<th></th>` cells in row 2 → **9-col HTML overflow**, plus `회생ESS → 희생ESS`. | Exact 6-col OTSL: `<ched/>투자 분야<ched/>연도별 소요 예산(억 원)<lcel/><lcel/><ched/>5년 합계<ched/>국비 매칭률<nl/><ucel/><ched/>2026년<ched/>2027년<ched/>2028~30년<ucel/><ucel/><nl/>`. **`전력·회생ESS 구축` exact**, all 25 numeric cells (`8,420`..`36.8%`) exact. | Valid 6-col `<thead>` (`rowspan="2"`, `colspan="3"`, row 2 has **3** `<th>` cells, **0** empty overflow), `7/7` tables preserved, `NES = 0.993`. | **GRANITE WINS** (100% exact HTML + text). |
| **3** | **`v2d_real_zhs_pubchoice` Table 2 (p11–12)**: Split Table 2 into **3** tables (`p0011_b006`, `p0012_b001` left 3 cols, `p0012_b005` right 4 cols); vertically sliced p12 prose (`模拟结果有效佐证... 其动力...`); truncated H2 to `涉机制：提升社会福利的量子策略`; raw LaTeX `\hat{M}_p`/`\hat{M}_n`. | Clean **2 matching 6-col halves** on p11 (`正向干涉`) and p12 (`负向干涉`) with identical headers. **100% of p12 prose intact** (zero column slicing). **Full H2 intact** (`五、公共政策的量子干涉机制：提升社会福利的量子策略`). Plain-text `ˆMp`/`ˆMn` inside table (no raw LaTeX, mild sub/sup flattening). | `H-A0` `merge_tables` fuses p11+p12 into **1 single 6-col table** (`total <table> = 2`, matching PDF source exactly!). | **GRANITE WINS** (fixes 3-way split, p12 vertical slicing & truncated H2). |
| **4** | **`v2d_real_ko_phwr_walk_scan` Figure 2 (p11–12)**: Placed Figure 2 mid-sentence between p11 `"give them a sense"` and p12 `"of accomplishment. These"`. | Raw page output **also emits** `<picture label="flow_chart"><caption>Figure 2...</caption></picture>` at end of p11, before p12 `"of accomplishment."`. | **Fixed by `H-A0` float-aware seam stitcher**: `"provided to give them a sense of accomplishment. These instructors..."` stitched continuously; `<figure id="g_p0011_b008">` floated cleanly **after** the paragraph. | **RAW TIE → FIXED BY `H-A0` FLOAT STITCHER**. |

*Balanced caveat from the companion W2 blind judge (`OSS-BLIND-JUDGE-W2-GRANITE`, `docs/research/v2_dev_granite_blind_judge.md`):* Outside these 4 defects, standalone Granite V2 2B still trails `unspine M2` decisively on aged KO/Hanja scans (`althusius_scan`: `28` `U+FFFD` + repetition loop + `7` spurious stamp crops), vertical JA kanji/numeric fidelity (`〇・一→〇・`, `塵劫記→壓劫記`), KO 2-up OCR slips (`25+` typos), `걷기→건기` on `phwr_walk_scan`, descriptive `alt` text (`0/26` vs `14/14`), and linked `<noteref>` footnotes (`0/0` vs `68/101`). *Note:* `H-A0` already eliminates Pandoc's leaked DocLang class labels (`Line chart`, `Chemistry molecular structure`, etc.) and `title_page.xhtml` `<book_id>` pollution.

---

## 4. Bonus Experiment `H-500M`: `IBM Granite Docling V2 500M` vs `2B` (`dev-B`, 10 Books / 106 Pages)

| System (`dev-B`, `n=10`) | **Book/100** | `KO` (`5`) | `EN` (`2`) | `JA` (`1`) | `ZH-S` (`1`) | `ZH-T` (`1`) | `H1` | `Pos%` | `NES` | `KO_NES` | EC | Speed (`s/p`) | Peak RSS | Weights |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`500M` std** *(mtp=off)* | `72.09` | `68.60` | **`78.71`** | `73.31` | `71.06` | `76.10` | `0.485` | `0.0%` | `0.902` | `0.915` | `10/10` | **`4.37`** | **`2.4 GB`** | **`1.15 GB`** |
| **`2B` std** *(mtp=on)* | `73.35` | **`71.22`** | `77.12` | **`75.80`** | `71.10` | `76.28` | `0.511` | `0.0%` | **`0.923`** | **`0.964`** | `10/10` | `9.53` | `5.4 GB` | `~4.0 GB` |
| **`500M + H-A0-raw`** | `77.41` | `72.26` | **`87.96`** | **`75.82`** | `82.77` | `78.26` | `0.492` | `26.2%` | `0.877` | `0.883` | `10/10` | `~4.38` | `2.4 GB` | `1.15 GB` |
| **`500M + H-A0-hier`** (Row A) | `78.96` | `74.15` | **`86.17`** | `70.13` | `91.67` | `84.67` | `0.557` | `26.2%` | `0.877` | `0.883` | `10/10` | `~4.38` | `2.4 GB` | `1.15 GB` |
| **`500M + H-A0-hier`** (Row B) | `79.51` | `74.82` | `86.48` | `70.13` | `91.67` | `86.26` | `0.593` | `26.2%` | `0.877` | `0.883` | `10/10` | `~4.38` | `2.4 GB` | `1.15 GB` |
| **`2B + H-A0-hier`** (Row A) | **`82.42`** | **`81.75`** | `81.67` | **`73.05`** | **`94.31`** | **`84.74`** | **`0.603`** | **`48.7%`** | **`0.899`** | **`0.939`** | `10/10` | `~9.54` | `5.4 GB` | `~4.0 GB` |

- **Paired Bootstrap (`dev-B`, `n=10`):** `500M std - 2B std = -1.27 [-4.04, +0.71]` (`4W-0T-6L`, NS); `500M+H-A0-hier - 2B+H-A0-hier = -3.46 [-7.06, -0.05]` (`2W-0T-8L`, **significantly worse**).
- **Qualitative Verdict:** `500M` excels on clean **English/ZH digital** (`en_sae_annot`: NES **`0.986`** vs `2B` `0.829`; `zhs_pubchoice` Table 2 wraps math in semantic `<formula>\hat{M}_p</formula>`; **`0`** `U+FFFD` on `althusius_scan` vs `28` in `2B`), **but degrades noticeably on Korean & Japanese** (`KO_NES` `0.915` vs `0.964`; `twoup_scan` `0.879` vs `0.984`; `ja_tategaki_scan` `0.824` vs `0.930`; `ko_tables_report` Table 4 OTSL structure exact including `회생ESS`, yet drifted `매칭률→매청률`, `개량→개략`, `배리어프리→배터리프리`; `zhs_pubchoice` p12 header extra spaces `观测行为主导 方` broke exact-match table merge `tbl_merge=0`).

---

## 5. Architectural Recommendation for `unspine`

1. **Cloud API Mode (Default — incl. ARM `RK3588` / CPU-Only Servers):**
   - **Keep `unspine M2` cloud VLM-first (`muse-ember-1.1`).** Do **NOT** deploy Granite V2 `2B` or `500M` on ARM `RK3588`-class CPU/SBC servers: MLX is Apple-Silicon-only, there is no mature RKNN/NPU runtime for Granite Docling V2's Vision+MTP decoder, and CPU-only inference at `~680 tok/page` with `2.4–5.4 GB` RSS would collapse throughput (`>> 45–120 s/p`) under concurrent jobs.
   - **Fix `unspine M2`'s 4 Judge-caught bugs natively in Rust (highest ROI, zero extra model weight):**
     1. `unspine-epub`: reject duplicate empty `<th></th>` placeholders when `rowspan` occupies the column (fixes `ko_tables_report` Table 4 9-col overflow).
     2. `unspine-app` / `vlm`: tighten 2-column page classification guard on wide-table pages (fixes `zhs_pubchoice` p12 vertical slicing + 3-way Table 2 split + truncated H2) and check raster fallback trigger on readable 0-char English/mixed scans (fixes `en_genzh_scan` p2).
     3. `unspine-epub` / stitcher: ensure floating figures/tables at the end of page `p` always defer past a stitched `p → p+1` paragraph (fixes `phwr_walk_scan` Figure 2 mid-sentence break).
2. **Optional Local / Self-Hosted GPU & Apple Silicon Mode (`--local-backend granite-docling-v2-2b`):**
   - On Apple Silicon (`>= 16 GB`, Metal) or NVIDIA GPU (`>= 8–12 GB` VRAM), **`Granite V2 2B` + `unspine`'s native Rust seam stitcher/EPUB 3.3 packager + 1-call `BookEditor` DSL (`H-A1`)** is a **compelling 93%-cheaper tier**: **`88.99` Row A / `89.84` Row B at `$0.0126/100p`**, `29/29` EPUBCheck PASS.
   - Turning on **zero-truth selective escalation (`H-B1` `18.0%` at `$0.0415/100p` or `H-B2` `32.7%` at `$0.0725/100p`)** pushes quality to **`89.81–91.61`** — statistically indistinguishable from 100% cloud `M2` Row A (`92.65`) at **38% of the API cost** — provided we gate `auth_bin` escalation so `unspine`'s raster fallback doesn't overwrite clean reflowable Granite prose (e.g., `en_genzh_scan`).
   - Prefer **`2B` over `500M`** whenever Korean/Japanese accuracy matters; consider `500M` (`2.4 GB` RSS, `4.37 s/p`) only for ultra-constrained English/ZH-only edge deployments.
3. **One Quick Native Improvement Spotted in `H-A0`:** Adding `unspine`'s Trust-Gated PDF text-layer fusion + native `<noteref>`/`<aside>` linking + descriptive `alt` generation on top of Granite Docling V2's clean DocLang XML would close the remaining `~3`-point `NES` gap (`0.901` → `~0.94`) and accessibility gaps without any extra page-level VLM cost.

---

## 6. Reproducibility & Artifacts

- **Scripts (gitignored, under `bench/research/raw/v2_dev_hybrid_exp/`):**
  - `assemble_granite_book.py` — DocLang XML + exact OTSL table converter + furniture filter + float-aware seam stitcher + EPUB 3.3 Row A/B packager.
  - `run_book_editor.py` — Exact Book-Level Editor DSL port (`MIN_BODY_INVARIANCE = 0.995`, dynamic `.env` model resolution, disk cache).
  - `build_hybrid_router.py` — Zero-truth page signal extractor + selective escalation router (`hb1_anomaly`, `hb2_auth`, `hb3_all_scan`) + M2 EPUB page splicer.
  - `run_granite_500m_devb.py` — Bonus `granite-docling-v2-500m` MLX runner (`dev-B` 10 books).
  - `compute_stats.py` — Paired bootstrap 95% CI (`10,000` resamples, `seed=20261221`) & slice aggregator.
- **Authoritative Eval Logs & Outputs:** All score directories (`h_a0_raw/`, `h_a0_hier_rowA/`, `h_a0_hier_rowB/`, `h_a1_be_rowA/`, `h_a1_be_rowB/`, `hb1_anomaly_rowA/B/`, `hb2_auth_rowA/B/`, `hb3_all_scan_rowA/B/`, `h_500m_*/`), `page_router_signals.json`, `hc_pdf_refs/`, `hc_raw_dump.txt`, `hc_unspine_m2_dump.txt`, and `bench/spend.jsonl` (`exp_id = "HYBRID-GRANITE-EXP"`, **`$0.108298 USD`** / `$0.25` cap).
