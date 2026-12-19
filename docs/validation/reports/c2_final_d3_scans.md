# Cycle 2 Final Validation Report — Layer D-3 Scans, Noise & Blind Held-Out Test

- **Track**: `"track": "controlled_experiment"` (all fixtures, tables, and metrics)
- **Progression**:
  - **v0**: commit `2349a30` (`bench/campaign/raw/d3_scans/`, `docs/validation/reports/w6_scans_noise.md`)
  - **Cycle 1 (C1)**: commit `3dfb1c4` (`bench/campaign/raw/d3_scans_c1/`, `docs/validation/reports/c1_verify_d3_scans.md`)
  - **Cycle 2 (C2)**: commit `2cad6b3` (`bench/campaign/raw/d3_scans_c2_dev/`, `bench/campaign/raw/d3_scans_c2_test/`, `bench/campaign/raw/d3_scans_c2_dev_live/`, `bench/campaign/raw/d3_scans_c2_test_live/`)
- **Live VLM settings**: `UNSPINE_VISION_CONCURRENCY=1`, `4.0s` inter-doc pacing, `.env` loaded at runtime (endpoints and credentials redacted), Decisions planner enabled.
- **Validator**: W3C EPUBCheck `v5.4.0`. Zero edits in `crates/`.

---

## 1. Executive Scorecard (`v0 → C1 → C2 + Blind Test`, `track: controlled_experiment`)

| Capability / Gate | v0 (`2349a30`) | C1 (`3dfb1c4`) | C2 (`2cad6b3`) `dev` | C2 (`2cad6b3`) Blind `test` |
|---|---|---|---|---|
| **Offline** `inspect --json` `pure_zero` | `35/35` | `35/35` | **`35/35`** | **`17/17`** |
| **Offline** `inspect --json` `hybrid_tr3` | `5/5` | `5/5` | **`5/5`** | **`3/3`** |
| **Offline** `inspect --json` `rotation_deg` (`/Rotate` meta) | `0/3` (omitted) | `3/3` (`0` FP) | **`3/3`** (`0` FP) | **`2/2`** (`0` FP) |
| **Offline** `inspect --json` `cropbox_clips_mediabox` | `0/1` (omitted) | `1/1` (`0` FP) | **`1/1`** (`0` FP) | **`1/1`** (`0` FP) |
| **Offline** `inspect --json` noisy blank `is_blank` | `0/1` | `0/1` | `0/1` (`0` FP) | `0/1` (`0` FP) |
| **Offline** degraded `RasterFallback` `proxy_score` | `100.0` (misleading) | `100.0` (misleading) | **`50.0` (`33/33`)** | **`50.0` (`15/15`)** |
| **Offline** EPUBCheck `5.4.0` | `40/40` | `40/40` | **`40/40`** | **`20/20`** |
| **Live** `d3_ko_cmp_hybrid_tr3_poison` (`AppleGothic` `3 Tr`) | OK (`92.0s`, 583 KB unref PNG) | **FAIL (`25s` timeout)** | **`OK (26.0s, imgs=0, $0.0014)`** | `d3_ko_test_cmp_hybrid_tr3_rot90`: **`OK (12.0s, imgs=0)`** |
| **Live** unreferenced `tbl_01` PNG bloat (invoice tables) | `5/5` bloated (`1.81 MB`, `orphan=0`) | blocked on KO live | **`0/1` bloated (`imgs=[]`)** | **`0/4` bloated (`imgs=[]`)** |
| **Live** `vertical-rl` RTL 2-up `ppd` + CSS | `0/2` (`ppd=ltr`, no CSS) | `2/2` (`ppd=rtl`, CSS) | **`2/2`** (`ppd=rtl`, CSS) | **`2/2`** (`ppd=rtl`, CSS) |
| **Live** `SkipBlank` p2 (`d3_en_cmp_multipage_blank_noisy`) | FAIL (`20.0`, doc `47.5`) | PASS (`100.0`, doc `94.3`) | **`PASS (100.0, doc 94.3)`** | — (not in blind 8) |
| **Live** 2-up seam centering (`0°` / `±2.5°` skew) | `0/2` (`-3.5%`) / `0/2` (`±5.1%`) | `1/1` (`0.0%`) / `0/1` (`+5.0%`) | **`1/1` (`0.0%`)** / `0/1` (`+5.0%`) | `0/2` skewed (`+4.25%`, `+4.96%`) |
| **Live** body-only `NES` / `CER` / `CritTok_F1` | `0.9917` / `0.0083` / `0.9750` (`n=16`) | `3/3` ok (`1` fail) | **`1.0000` / `0.0000` / `1.0000`** (`n=4`) | **`0.9866` / `0.0135` / `0.9926`** (`n=8`) |
| **Live** EPUBCheck `5.4.0` | `16/16` | `3/3` completed (`1` abort) | **`4/4`** | **`8/8`** |

---

## 2. Offline Evaluation Table (Zero Live VLM, `track: controlled_experiment`)

> Kept strictly separate from live VLM results. `unspine inspect --json` + `unspine convert --replay --decisions none`.

| Split / Version | Docs | `EPUBCheck` | `pure_zero` | `hybrid_tr3` | `rot_deg` | `cropbox` | `is_blank` (noisy) | `2-up` TP/FN/FP | `RasterFallback` proxy | Unref imgs | Timeouts | Telemetry (`nf`/`vlm`/`fx`/`sk`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| v0 `dev` | 40 | `40/40` | `35/35` | `5/5` | omitted | omitted | `0/1` | `4/0/0` | `100.0` (cap N/A) | `0` | `0` | `5 / 8 / 33 / 0` |
| C1 `dev` | 40 | `40/40` | `35/35` | `5/5` | `3/3` (`0` FP) | `1/1` (`0` FP) | `0/1` | `4/0/0` | `100.0` (cap N/A) | `0` | `0` | `5 / 8 / 33 / 0` |
| **C2 `dev`** | **40** | **`40/40`** | **`35/35`** | **`5/5`** | **`3/3` (`0` FP)** | **`1/1` (`0` FP)** | `0/1` | **`4/0/0`** | **`50.0` (`33/33`)** | **`0`** | **`0`** | `5 / 8 / 33 / 0` |
| **C2 `test` (held out)** | **20** | **`20/20`** | **`17/17`** | **`3/3`** | **`2/2` (`0` FP)** | **`1/1` (`0` FP)** | `0/1` | **`3/0/0`** | **`50.0` (`15/15`)** | **`0`** | **`0`** | `3 / 6 / 15 / 0` |

### 2-Up Seam Centering Across All 7 Spreads (Offline Logs, `v0 → C1 → C2`)

| Split | Doc ID | Gutter | Skew | True Spine | v0 | C1 | C2 (error) |
|---|---|---:|---:|---:|---|---|---|
| `dev` | `d3_zh_hans_cmp_twoup_ltr_crease` | `0.45` | `0.0°` | `0.5000` | `0.4454` | `0.5000` | **`0.5000` (`0.00%`)** |
| `dev` | `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | `0.35` | `0.0°` | `0.5000` | `0.4654` | `0.5000` | **`0.5000` (`0.00%`)** |
| `dev` | `d3_ko_cmp_twoup_ltr_dark_aged` | `0.66` | `+2.5°` | `0.5000` | `0.4496` | `0.4496` | `0.4496` (`-5.04%`) |
| `dev` | `d3_ja_cmp_twoup_rtl_gutter_ruby` | `0.68` | `+2.5°` | `0.5000` | `0.5517` | `0.5504` | `0.5504` (`+5.04%`) |
| `test` | `d3_zh_hant_test_cmp_twoup_rtl_skew_bleed` | `0.42` | `+2.5°` | `0.5000` | — | — | `0.5425` (`+4.25%`) |
| `test` | `d3_ko_test_cmp_twoup_ltr_dark` | `0.68` | `-2.5°` | `0.5000` | — | — | `0.4487` (`-5.13%`) |
| `test` | `d3_ja_test_cmp_twoup_rtl_dark_ruby` | `0.65` | `-2.5°` | `0.5000` | — | — | `0.5496` (`+4.96%`) |

---

## 3. Live VLM — Cycle 2 `dev` Key Re-Run (`n=4`, `track: controlled_experiment`)

> `UNSPINE_VISION_CONCURRENCY=1`, `4s` pacing. Docs 1–3 served from C1 disk cache (`$0.0000`, verifying updated Cycle 2 Tier-0 scoring); doc 4 (`d3_ko_cmp_hybrid_tr3_poison`) executed live end-to-end (`$0.0014`, `26.0s`).

| Doc ID | v0 → C1 → C2 Status | Seam / `rtl` | OPF `ppd` / CSS `vrl` | Body `NES` / `CER` / `Crit` | `tbl` / `imgs` / `unref` | Proxy (`v0 → C1 → C2`) | `EPUBCheck` | Cost / Time (C2) |
|---|---|---|---|---|---|---|---|---|
| `d3_ja_cmp_twoup_rtl_gutter_ruby` | OK → OK → **OK** | `0.5504`, `rtl=true` | `rtl` / `true` | `1.000` / `0.000` / `1.000` (`ruby=2/2`) | `—` / `0` / `[]` | `91.1 → 93.2 → 93.2` | `passed` | `$0.0000`* / `2.6s` |
| `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | OK (`14.5`) → OK (`142.5`) → **OK (`142.5`)** | **`0.5000`**, `rtl=true` | `rtl` / `true` | `1.000` / `0.000` / `1.000` | `—` / `0` / `[]` | `82.7 → 83.7 →` **`93.1`** (`+10.4` vs v0) | `passed` | `$0.0000`* / `3.3s` |
| `d3_en_cmp_multipage_blank_noisy` | OK (`p2=20`) → OK (`p2=100`) → **OK (`p2=100`)** | `sk=1` | `ltr` / `false` | `1.000` / `0.000` / `1.000` | `—` / `1` / `[]` (p1 coffee-ring) | `47.5 → 94.3 →` **`94.3`** (`+46.8` vs v0) | `passed` | `$0.0000`* / `6.3s` |
| **`d3_ko_cmp_hybrid_tr3_poison`** | OK (`92.0s`, 583 KB) → **FAIL (`25s` timeout)** → **OK (`26.0s`)** | — | `ltr` / `false` | **`1.000` / `0.000` / `1.000`** | **`1/1 EXACT` / `0` / `[]`** | `95.5 → ERR →` **`94.9`** | **`passed`** | **`$0.0014` / `26.0s`** |
| **Mean / Total (`n=4`)** | **`4/4 OK`** | — | `2/2` RTL | **`1.0000` / `0.0000` / `1.0000`** | **`1/1 EXACT`, `0` unref** | **`93.89`** | **`4/4`** | `$0.0014` / `9.6s` |

*\*Docs 1–3 hit C1 cache on identical VLM request keys; their original live costs in C1 were `$0.0025`, `$0.0027`, `$0.0019` (`$0.0071` combined).*

**Key Cycle 2 `dev` confirmations**:
1. **`60s` render timeout fixed `d3_ko_cmp_hybrid_tr3_poison`**: Failed in C1 under `25s`, passed cleanly in C2 under default `UNSPINE_RENDER_TIMEOUT_SECS=60` in **`26.0s`** (3.5× faster than v0's `92.0s`!).
2. **`tbl_01` PNG pruning confirmed live**: `d3_ko_cmp_hybrid_tr3_poison` dropped from `1` unreferenced 583 KB `a_p0001_tbl_01_*.png` in v0 to **`imgs=[]`** (`0` dead bytes!) while retaining `1/1 EXACT` semantic HTML `<table>`.
3. **H/F/watermark Tier-0 tolerance confirmed**: `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` proxy jumped `83.7 → 93.1` (`+9.4` from C1, `+10.4` vs v0) without failing `slot_accounting_bijection` on `watermark(機密)`.

---

## 4. SINGLE BLIND Live VLM Evaluation — 8 Stratified Hard Compound Held-Out `test` PDFs (`track: controlled_experiment`)

> First and only live VLM pass on the held-out `test` split (`UNSPINE_VISION_CONCURRENCY=1`, `4s` pacing, zero tuning on `test`). Total live cost: **`$0.0163`** (`$0.0020/doc`, 8 physical pages / 10 logical units, mean latency `18.3s/doc`).
>
> *Tooling note*: `unspine eval --split test` enforces `FROZEN.sha256` (applicable only to `corpus/v1/test`), so official `eval` CLI refused the synthetic split without a lockfile; metrics below are exact NFC/script-aware body-only Levenshtein `NES`, `CER`, `CritTok_F1` plus exact cell-level HTML `<table>`, `<figure>`, `<ruby>`, `<aside>`, bleed-through token, and W3C EPUBCheck `5.4.0` verification directly on the produced EPUB 3.3 archives.

| Blind `test` Doc ID | Lang | Degradation Combo | `NES` | `CER` | `CritTok` | `tbl` | `fig` / `ruby` / `fn` | `imgs` / `unref` | `ppd` / `vrl` / seam | Bleed Leak | Proxy | `EPUBCheck` | Cost / ms |
|---|---|---|---:|---:|---:|---|---|---|---|---|---:|---|---:|
| `d3_ko_test_cmp_skew4_bleed_hl` | ko | `dpi_120`, `skew(-4°)`, `bleed`, `yellowed`, `hl`, `2col` | **1.000** | **0.000** | **1.000** | — | `1/1` / — / `1/1` | `1` / `[]` | `ltr` / `false` | `[]` | `88.0` | `passed` | `$0.0017` / `14,647` |
| `d3_ko_test_cmp_hybrid_tr3_rot90` | ko | `pdf_rot_90`, `stamp_red`, `hybrid_tr3` (`AppleGothic`) | **1.000** | **0.000** | **1.000** | **`1/1 EXACT`** | — | **`0` / `[]`** | `ltr` / `false` | `[]` | **`94.5`** | `passed` | `$0.0017` / `12,035` |
| `d3_en_test_cmp_fax_cropbox_table` | en | `dpi_120`, `binarize_fax`, `cropbox_clip`, `s&p`, `crease` | `0.911` | `0.089` | `0.941` | `DIFF` (`LineTota`, 2 `$` empty)* | — | **`0` / `[]`** | `ltr` / `false` | `[]` | `74.8` | `passed` | `$0.0020` / `20,849` |
| `d3_en_test_cmp_rot180_q25_stamp` | en | `jpeg_q25`, `raster_rot_180`, `gauss`, `stamp_red` | **1.000** | **0.000** | **1.000** | **`1/1 EXACT`** | — | **`0` / `[]`** | `ltr` / `false` | `[]` | `75.0` | `passed` | `$0.0021` / `19,043` |
| `d3_ja_test_cmp_twoup_rtl_dark_ruby` | ja | `skew(-2.5°)`, `twoup_rtl`, `gutter_dark`, `ruby` | `0.982` | `0.019` | **1.000** | — | — / `2/2` / — | `0` / `[]` | `rtl` / `true` / `x=0.5496` | `[]` | `89.2` | `passed` | `$0.0028` / `19,683` |
| `d3_ja_test_cmp_rot270_bleed_seal` | ja | `jpeg_q28`, `raster_rot_270`, `bleed`, `stamp_blue` | **1.000** | **0.000** | **1.000** | **`1/1 EXACT`** | — | **`0` / `[]`** | **`rtl` / `true`** (FP!) | `[]` | `75.0` | `passed` | `$0.0021` / `15,861` |
| `d3_zh_hans_test_cmp_dpi96_q25_crease` | zh-Hans | `dpi_96`, `jpeg_q25`, `gauss`, `crease`, `2col` | **1.000** | **0.000** | **1.000** | — | `1/1` / — / `1/1` | `1` / `[]` | `ltr` / `false` | `[]` | `88.1` | `passed` | `$0.0015` / `11,807` |
| `d3_zh_hant_test_cmp_twoup_rtl_skew_bleed` | zh-Hant | `skew(+2.5°)`, `twoup_rtl`, `gutter_light`, `bleed` | **1.000** | **0.000** | **1.000** | — | — | `0` / `[]` | `rtl` / `true` / `x=0.5425` | `[]` | **`91.9`** | `passed` | `$0.0025` / `32,320` |
| **Blind `test` Mean / Total (`n=8`)** | **5 langs** | **3–6 overlapping faults** | **`0.9866`** | **`0.0135`** | **`0.9926`** | **`3/4 EXACT`** | **`100%`** | **`0` unref** | `rtl` 2/2 TP + 1 FP | **`0/8` leaks** | **`84.56`** | **`8/8`** | **`$0.0163` (`$0.0020/p`)** |

*\*Visual check of `pdftoppm -cropbox` on `d3_en_test_cmp_fax_cropbox_table.pdf` confirmed `Payment terms a...`, `Line Tota`, and all 4 `Line Total` cells are physically sheared off by PDF `/CropBox` (`inspect --json` correctly set `cropbox_clips_mediabox: true`), while `"Issued on "` was visible on the left and dropped by the VLM (Tier-1 flagged `transcription_complete=0.301`, `overall_fidelity=2.07/4.00`, `pending_review`).*

**Blind held-out `test` highlights**:
- **6 of 8** hard multi-fault docs achieved **perfect `NES=1.000, CER=0.000, CritTok=1.000`** with **`0` bleed-through leaks** and **`0` unreferenced images** (all `4/4` invoice tables emitted `imgs=[]`, completely eliminating v0's `tbl_01` PNG bloat!).
- **`d3_ko_test_cmp_hybrid_tr3_rot90`** (`/Rotate 90` + red seal + `AppleGothic` `3 Tr` poisoned OCR) passed in **`12.0s`** with **`1/1 EXACT` table**, `NES=1.000`, `imgs=0`, `proxy=94.5`!
- **`d3_zh_hans_test_cmp_dpi96_q25_crease`** (96 DPI + JPEG Q=25 + Gaussian + h/v creases + 2col+chart+fn) hit **`1.000`** (even better than v0 `dev` `0.995`!).
- **Both blind RTL 2-up `vertical-rl` spreads** (JA & ZH-Hant) correctly ordered `ch-001` before `ch-002`, emitted `page-progression-direction="rtl"` and `class="vertical-rl"`, and preserved `2/2` ruby pairs on JA!

---

## 5. Remaining Open Issues (Grounded for Next Cycle)

| Priority | Issue | Evidence | Root Cause Pointer |
|---|---|---|---|
| **P1** | **Baked raster `270°` horizontal JA invoice misclassified as `vertical-rl` / `ppd="rtl"`** | `d3_ja_test_cmp_rot270_bleed_seal` emitted `class="vertical-rl"` and `page-progression-direction="rtl"` on a horizontal LTR invoice! | No pre-VLM/pre-plan raster orientation (`0/90/180/270°`) correction; sideways horizontal lines mimic vertical columns. |
| **P1** | **Skewed (`±2.5°`) 2-up spreads still shift split seam `±4.25–5.13%` off center** | All `5/5` skewed spreads (`dev` KO/JA, `test` KO/JA/ZH-Hant) shifted off `0.5000`, whereas `2/2` unskewed spreads snapped to `0.5000` exactly. | `crates/unspine-pdf/src/inspect.rs:946-992` normalizes columns vertically without pre-deskewing tilted gutters. |
| **P2** | **`is_image_visually_blank` not wired in & threshold too tight for speckled/creased blank scans** | `inspect --json` missed `2/2` blank `p2` scans; simulating `render.rs:784` (`< 0.0015`) gave `0.00771` (`dev`) and `0.00864` (`test`). | `crates/unspine-pdf/src/render.rs:784-856` unused by `inspect.rs`/`pipeline.rs`; needs speckle filtering or higher cutoff. |
| **P2** | **Blind `test` minor VLM duplication on dark skewed JA 2-up spread** | `d3_ja_test_cmp_twoup_rtl_dark_ruby`: `第二章` → `第二一章` (extra `一`), `重い木扉` → `重い木木扉` (extra `木`, `NES=0.982`, `CritTok=1.000`). | Dark gutter + `-2.5°` skew (`x=0.5496`) plus VLM character duplication on vertical ruby line. |
| **P2** | **Silent `/CropBox` clipping & `fax` omission** | `d3_en_test_cmp_fax_cropbox_table`: right column physically clipped (now visible in `inspect --json` `cropbox_clips_mediabox=true`, still no `report.json` caveat/degraded flag); VLM also dropped `"Issued on "`. | `crates/unspine-pdf/src/render.rs` enforces `-cropbox` without surfacing a `report.json` caveat. |
| **P2** | **Figure crops on skewed/stained 2-col scans still flagged for prose bleed** | `d3_ko_test_cmp_skew4_bleed_hl` (`p_body_or_caption=0.884`) and `d3_zh_hans_test_cmp_dpi96_q25_crease` (`0.946`). | Empty `hard_walls` on pure scans (`pipeline.rs:2497-2501`) + axis-aligned expansion (`crop.rs`). |
| **P3** | **Offline `crit_tok_f1` false extra `"1"` on stripped `3 Tr` page** | `d3_ko_cmp_hybrid_tr3_poison` offline `proxy=83.3` due to fallback alt text `"Figure from page 1"`. | Generated alt text included in `crit_tok_f1` comparison against empty sanitized text. |
