# Cycle 2 Final Verification & Single Blind `test` Report — Layer D-2 (`d2_tables`)

- **Track**: `controlled_experiment` (synthetic copyright-clean corpus; every doc and table tagged `"track": "controlled_experiment"`)
- **Cycle 2 Binary**: `./target/release/unspine` (`0.1.0`, commit `2cad6b3`, cumulative over `c2821ad` and `3dfb1c4`)
- **Baselines**: v0 (`2349a30`, `bench/campaign/raw/d2_tables/`), Cycle 1 (`3dfb1c4`, `bench/campaign/raw/d2_tables_c1/`)
- **Cycle 2 Raw Outputs (gitignored)**:
  - `dev`: `bench/campaign/raw/d2_tables_c2_dev/{offline,live}/`
  - Held-out blind `test`: `bench/campaign/raw/d2_tables_c2_test/{offline,live}/`
- **Live VLM Settings**: `--preset balanced`, `UNSPINE_VISION_CONCURRENCY=1`, **4 s sleep pacing** between every document (`muse-ember-1.1` + `liquid` Decisions; `dev` 4 docs = **`$0.0150`**, `test` 8 docs = **`$0.0208`**, total **`$0.0358`**)
- **Evaluators**: W3C EPUBCheck **5.4.0**, `unspine validate`, Cycle 2 `unspine eval` (10,000 seeded paired bootstrap resamples; `test` split integrity verified via `FROZEN.sha256`), and independent Python `gen_d2_tables_forms.py` metrics.
- **Note**: Offline and Live tables are strictly separated throughout. No files in `crates/` were modified.

---

## 1. Executive Summary (`v0 → C1 → C2` Progression & Blind `test`)

| Split | Mode | Docs | TEDS_F1 (`M4`) | `TEDS-S` | `CellF1` | `SpanF1` | Custom `CT_Incl` / `CT_Tbl` | Rust `CritTok` | `NES` | `RO` | `EPUBCheck 5.4.0` | Rust `Core/90` | Rust `Comp/100` | Cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`dev` (C2)** | **Offline (`--replay`)** | 40 | 0.000 | 0.000 | 0.000 | 0.000 | **0.869 / 0.850** | **0.849** | 0.163 | 0.619 | **40/40** (0E/0W) | 34.69 | 44.69 | $0.0000 |
| `dev` (C1) | Offline (`--replay`) | 40 | 0.000 | 0.000 | 0.000 | 0.000 | 0.657 / 0.594 | 0.643 | 0.255 | 0.681 | 40/40 (0E/0W) | **38.29** | **48.29** | $0.0000 |
| `dev` (v0) | Offline (`--replay`) | 40 | 0.000 | 0.000 | 0.000 | 0.000 | 0.776 / 0.735 | 0.758 | 0.166 | 0.581 | 40/40 (0E/0W) | 35.78 | 45.78 | $0.0000 |
| **`test` (C2, blind)** | **Offline (`--replay`)** | 20 | 0.000 | 0.000 | 0.000 | 0.000 | **0.894 / 0.878** | **0.873** | 0.167 | 0.642 | **20/20** (0E/0W) | **35.08** | **45.08** | $0.0000 |
| **`dev` (C2, shared 3)** | **Live VLM** | 3 | **1.000** | 1.000 | 1.000 | 1.000 | — | **0.989** | — | **1.000** | **3/3** (0E/0W) | **76.34** | **86.28** | $0.0088 |
| `dev` (C1, shared 3) | Live VLM | 3 | 0.728 | — | — | — | — | 0.989 | — | — | 3/3 (0E/0W) | 59.33 | 69.26 | $0.0118 |
| `dev` (v0, shared 3) | Live VLM | 3 | 0.472 | — | — | — | — | 0.569 | — | — | 3/3 (0E/0W) | 63.67 | 73.54 | $0.0108 |
| **`dev` (C2, key 4)** | **Live VLM** | 4 | **0.864** | **0.921** | **0.764** | **1.000** | **0.989 / 1.000** | **0.986** | 0.556 | **1.000** | **4/4** (0E/0W) | **73.91** | **83.86** | $0.0150 |
| `dev` (v0, key 4) | Live VLM | 4 | 0.400 | — | — | — | — | 0.638 | — | — | 4/4 (0E/0W) | 65.84 | 75.64 | $0.0169 |
| **`test` (C2, blind)** | **Live VLM (stratified 8)** | 8 | **0.428** | **0.467** | **0.505** | **0.625** | **0.869 / 0.842** | **0.845** | 0.466 | **0.875** | **8/8** (0E/0W) | **59.21** | **69.11** | $0.0208 |

*All `Core/90` and `Comp/100` values above are scored directly by the Cycle 2 `unspine eval` binary (`2cad6b3`). Python `teds_py` agreed with Rust `M4 Table` to 3 decimals on every slice (`0.864`, `0.428`).*

### Paired Bootstrap 95% CI Summary (10,000 resamples, `Core/90`, tie band `|Δ| < 0.5`)

| Slice | Mode | Comparison | Paired N | Mean Δ (`Core/90`) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---|---|---:|---:|---:|---:|---|
| `dev` | Live | **`live_c2` vs `live_c1`** (`d2_rot_02`, `d2_rcj_01`, `d2_mp_02`) | 3 | **`+17.02`** | **`[+10.17, +29.47]`** | **3-0-0** | **Significantly Higher (95% CI > 0)** |
| `dev` | Live | `live_c2` vs `live_v0` (`d2_rot_02`, `d2_rcj_01`, `d2_mp_02`) | 3 | `+12.67` | `[-9.91, +26.77]` | 2-0-1 | Statistically Tied (`d2_mp_02` `<p>` fn) |
| `dev` | Live | `live_c2` vs `live_v0` (incl. `d2_cmp_03`) | 4 | `+8.06` | `[-7.84, +23.96]` | 2-0-2 | Statistically Tied (`n=4`) |
| `dev` | Offline | `off_c1` vs `off_v0` | 40 | `+2.51` | `[+0.95, +4.27]` | 19-12-9 | Significantly Higher |
| `dev` | Offline | `off_c1` vs `off_c2` | 40 | `+3.60` | `[+1.44, +5.93]` | 24-8-8 | Significantly Higher (`C2` wins `CritTok` `+0.206` & rotated docs `+4.7..+7.9`, loses on `CER`/XY-cut) |

---

## 2. Targeted Cycle 2 Fix Verification (`dev`)

| Cycle 2 Target | Evidence | Status |
|---|---|---|
| **Rotated `/Rotate 90/270` table crop PNG (Poppler pre-rotation scale bug)** | Live `d2_rot_02`: `1565×231` (cut `4월`) → **`2220×317 px`** (all 10 cols crisp!). Live `d2_rcj_01`: `1565×243` (cut `5월`) → **`2220×317 px`** (all 12 cols crisp!). Blind `test`: `d2_rot_05` **`2220×317 px`** (all 14 cols!), `d2_rcj_06` (`/Rotate 270`, `zh-Hant`) **`2220×307 px`** (all 12 cols!). Offline PNGs widened `1147 → 1631 px`. Visually verified all 4 live PNGs. | **FIXED** |
| **Figure-only containment recovery (offline)** | Offline `dev` `CT_Incl`/`CT_Tbl` jumped `0.657/0.594 (C1) →` **`0.869/0.850 (C2)`** (Rust `CritTok 0.643 → 0.849`). `d2_mp_04` `¥49,458` restored (`False→True`), `d2_mp_02` `₩86,514`/`₩93,232` preserved, `d2_bdr_02` `H1=True`, `WM=0`. Tradeoff: table prose returned to `body_text` (`CER 5.947→8.404`, lowering offline `Core/90` `38.29→34.69`). | **FIXED** (numeric fidelity) |
| **Cross-page table merging (`3/1 → 1/1`)** | Live `d2_mp_02_ko_norepeat_hdr_3p`: **`3/1 → 1/1`, `TEDS_F1: 0.184 → 1.000` (`+0.816`), `CellF1: 0.533 → 1.000`, `Fn=2/2`!** Live `d2_cmp_03_ko_mp_chart_xpage_prose`: **`3/1 → 2/1` (`TEDS_F1: 0.184 → 0.456`, `+0.272`)** — merged pages 2+3 (15 rows), stopped at intervening page-2 `<figure>` chart (8 rows on p1). | **FIXED** (consecutive); **PARTIAL** (across intervening chart) |
| **2-column XY-cut (offline `NativeFastPath`)** | **Regression on 1-col tables**: `d2_span_01_ko_fin_depth3` (1-col page with 3-level merged table) was **falsely split into 2 vertical columns**, slicing both prose (`"총괄 매출 목표 대비 달성률은 104.8%이며 단"` / `"위 환산 오차를 검증한다."`) and table columns vertically in half. Meanwhile actual 2-col+spanning-table `d2_cmp_01_ko_2col_span_fn_hf` **still interleaved horizontally** (`"좌측 단 첫 문단이다. 2단 레이아웃 중간에 전폭(column- 본 문서는 3단계 병합 헤더..."`). | **REGRESSION / INCOMPLETE** |
| **`M5 Fig` exclusion of `figure.table-wrap`** | Live 3-doc `M5 Fig = 1.000`, Live 4-doc `M5 Fig = 0.953` (`v0`→`C2` parity restored). | **FIXED** |
| **Watermark suppression (offline)** | `WM = 0` on both `dev` (40/40) and `test` (20/20). | **FIXED** |
| **Residual Tier-0 `proxy_score=75.0` & `LINK-004`** | Running HF still flagged `unverified_dropped_elements` on `d2_mp_02`, `d2_cmp_03`, `d2_mp_06`, `d2_cmp_08`, `d2_rcj_06`. `LINK-004` warnings persist on `d2_rcj_01` (dev), `d2_cmp_08` (test), `d2_rcj_06` (test). | **OPEN** |

---

## 3. Cycle 2 `dev` Detailed Tables (Offline vs Live Separated)

### 3.1 `dev` Offline (`40 docs`, `--replay`, `$0.0000`, EPUBCheck 5.4.0 `40/40`)

| Category | N | `CT_Incl` | `CT_Tbl` | `NES` | `RO` | HF Leak | WM Leak | EC 5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `borderless_zebra` | 5 | 1.000 | 0.981 | 0.234 | 0.800 | 0 | 0 | 5/5 |
| `business_forms_invoices` | 6 | 1.000 | 0.929 | 0.225 | 0.583 | 0 | 0 | 6/6 |
| `compound_layout` | 6 | 0.983 | 0.970 | 0.205 | 0.458 | 2 | 0 | 6/6 |
| `compound_rotated_cjk` | 4 | **1.000** | **0.993** | 0.149 | 0.375 | 4 | 0 | 4/4 |
| `compound_scanned_wm` | 5 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0 | 5/5 |
| `multipage_split` | 5 | 0.976 | 0.976 | 0.028 | 1.000 | 2 | 0 | 5/5 |
| `nested_spans` | 5 | 1.000 | 0.973 | 0.269 | 0.800 | 0 | 0 | 5/5 |
| `rotated_landscape` | 4 | **1.000** | **0.996** | 0.173 | 1.000 | 2 | 0 | 4/4 |
| **Overall** | **40** | **0.869** | **0.850** | **0.163** | **0.619** | **10** | **0** | **40/40** |

*Rust `unspine eval` (`off_c2` 40 docs): `M1=0.369`, `CER=8.404`, `CritTok=0.849`, `M2=0.592`, `M3=0.430`, `M4=0.000`, `M5=0.496`, `M6=1.000`, `Core/90=34.69`, `Comp/100=44.69`, `Assert=24/40`.*

### 3.2 `dev` Live VLM (`4 key docs`, `balanced`, `concurrency=1`, `4s pacing`, `$0.0150`, EC `4/4`)

| Doc ID | Category | Tbl P/G | `TEDS_F1` | `TEDS-S` | `CellF1` | `SpanF1` | `CT_Incl` | `CT_Tbl` | `NES` | `RO` | HF | Fn | `unspine validate` | EC 5.4.0 | Crop PNG | Cost |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|---:|
| `d2_rot_02_ko_10col_rot90` | `rotated_landscape` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.719 | 1.000 | 0 | - | 0E/0W | PASS | **`2220×317`** | $0.0027 |
| `d2_rcj_01_ko_rot90_12col_math_fn` | `compound_rotated_cjk` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.691 | 1.000 | 0 | 1/1 | 0E/1W (`LINK-004`) | PASS | **`2220×317`** | $0.0041 |
| `d2_mp_02_ko_norepeat_hdr_3p` | `multipage_split` | **1/1** | **1.000** | 1.000 | 1.000 | 1.000 | 0.977 | 1.000 | 0.212 | 1.000 | 0 | 2/2 | 0E/0W | PASS | — | $0.0020 |
| `d2_cmp_03_ko_mp_chart_xpage_prose` | `compound_layout` | **2/1** | 0.456 | 0.684 | 0.054* | 1.000 | 0.978 | 1.000 | 0.601 | 1.000 | 0 | 2/2 | 0E/0W | PASS | `1136×345` (chart) | $0.0061 |
| **Mean / Total** | — | — | **0.864** | **0.921** | **0.764** | **1.000** | **0.989** | **1.000** | **0.556** | **1.000** | **0** | **5/5** | **4/4 Valid** | **4/4** | — | **$0.0150** |

*\*`d2_cmp_03` matched the merged 15-row table (pages 2–3) against the 22-row GT table (pages 1–3), shifting row indices by 7 and driving grid `CellF1=0.054` despite `CT_Tbl=1.000` and `SpanF1=1.000`.*

---

## 4. Single Blind Final Evaluation — Held-Out `test` Split (20 PDFs)

### 4.1 `test` Offline (`20 docs`, `--replay`, `$0.0000`, EPUBCheck 5.4.0 `20/20`)

| Category | N | `CT_Incl` | `CT_Tbl` | `NES` | `RO` | HF Leak | WM Leak | EC 5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `borderless_zebra` | 2 | 1.000 | 0.974 | 0.245 | 1.000 | 0 | 0 | 2/2 |
| `business_forms_invoices` | 3 | 1.000 | 0.947 | 0.197 | 0.667 | 0 | 0 | 3/3 |
| `compound_layout` | 3 | 0.986 | 0.967 | 0.210 | 0.500 | 1 | 0 | 3/3 |
| `compound_rotated_cjk` | 2 | 1.000 | 0.993 | 0.131 | 0.000 | 1 | 0 | 2/2 |
| `compound_scanned_wm` | 2 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | 0 | 2/2 |
| `multipage_split` | 3 | 0.975 | 0.975 | 0.035 | 1.000 | 0 | 0 | 3/3 |
| `nested_spans` | 3 | 1.000 | 0.988 | 0.290 | 0.778 | 0 | 0 | 3/3 |
| `rotated_landscape` | 2 | 1.000 | 0.996 | 0.200 | 1.000 | 2 | 0 | 2/2 |
| **Overall** | **20** | **0.894** | **0.878** | **0.167** | **0.642** | **4** | **0** | **20/20** |

*Rust `unspine eval` (`off_c2` 20 docs, `FROZEN.sha256` verified): `M1=0.380`, `CER=7.405`, `CritTok=0.873`, `M2=0.556`, `M3=0.446`, `M4=0.000`, `M5=0.533`, `M6=1.000`, `Core/90=35.08`, `Comp/100=45.08`, `Assert=11/20`.*

### 4.2 `test` Live VLM (`8 stratified hard compound docs`, `balanced`, `concurrency=1`, `4s pacing`, `$0.0208`, EC `8/8`)

| Doc ID | Category | Lang | Tbl P/G | `TEDS_F1` | `TEDS-S` | `CellF1` | `SpanF1` | `CT_Incl` | `CT_Tbl` | `NES` | `RO` | HF | Fn | Deg / Notes | EC 5.4.0 | Crop PNG | Cost |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|---:|
| `d2_bdr_06_ja_balance_borderless` | `borderless_zebra` | `ja` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0 | - | 0 (0E/0W) | PASS | — | $0.0018 |
| `d2_rot_05_ko_14col_rot90` | `rotated_landscape` | `ko` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.618 | 1.000 | 0 | - | 0 (0E/0W) | PASS | **`2220×317`** | $0.0056 |
| `d2_rcj_06_zh_hant_rot270_12col_fn_hf` | `compound_rotated_cjk` | `zh-Hant` | 1/1 | **1.000** | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 0.461 | 1.000 | 1 | 1/1 | 0 (`LINK-004`) | PASS | **`2220×307`** | $0.0029 |
| `d2_cmp_08_en_mp_midrow_chart_xpage` | `compound_layout` | `en` | 3/1 | 0.182 | 0.368 | 0.520 | 1.000 | 0.978 | 1.000 | 1.000 | 1.000 | 0 | 2/2 | 0 (`LINK-004`×2) | PASS | `1141×345` (chart) | $0.0061 |
| `d2_mp_06_en_midrow_3p` | `multipage_split` | `en` | **2/1** | 0.243 | 0.368 | 0.520 | 1.000 | 0.977 | 0.775 | 0.117 | 1.000 | 0 | 2/2 | 0 (rows `[8, 7]`) | PASS | — | $0.0039 |
| `d2_frm_09_bilingual_ja_zh_contract` | `business_forms_invoices` | `ja` | **0/1** | 0.000 | 0.000 | 0.000 | 0.000 | 1.000 | 0.971 | 0.289 | 1.000 | 0 | - | **VLM bypassed** (`$0.0000`, `verified`) | PASS | — | $0.0000 |
| `d2_span_08_ja_sales_depth4` | `nested_spans` | `ja` | **0/1** | 0.000 | 0.000 | 0.000 | 0.000 | 1.000 | 0.988 | 0.245 | 1.000 | 0 | - | **`vlm_length_exhausted`** (136 s) | PASS | `1517×415` | $0.0002 |
| `d2_scn_06_ko_invoice_wm_scan` | `compound_scanned_wm` | `ko` | **0/1** | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0 | - | **`raster_fallback`** (106 s, `MEDIA-003`) | PASS | `1696×2400` | $0.0004 |
| **Mean / Total** | — | — | — | **0.428** | **0.467** | **0.505** | **0.625** | **0.869** | **0.842** | **0.466** | **0.875** | **1** | **5/5** | **8/8 Valid** | **8/8** | — | **$0.0208** |

*Rust `unspine eval` (`live_c2` 8 docs, `FROZEN.sha256` verified): `M1=0.566`, `CER=1.999`, `CritTok=0.845`, `M2=0.819`, `M3=0.690`, `M4=0.428`, `M5=0.851`, `M6=0.990`, `Core/90=59.21`, `Comp/100=69.11`, `Assert=5/8` (by lang: `en 63.70`, `ja 63.47`, `zh-Hant 58.67`, `ko 48.59`).*

---

## 5. Open Remaining Defects Uncovered in Blind `test` & `dev`

1. **[P0] VLM fast-path bypass on captionless/inline-caption CJK table (`d2_frm_09_bilingual_ja_zh_contract`)**: `is_spotless_digital_prose` routed a 3-column JA/ZH-Hant bilingual contract table directly to `NativeFastPath` (`$0.0000`, `state=verified`, `proxy=100.0`, `0/1` table), flattening it into `<p>`. Because `表1.日中並列契約条項` was merged onto the end of the intro line, `has_figure_or_table_caption` missed it.
2. **[P0] VLM `vlm_length_exhausted` & `raster_fallback` on hard 1-page docs**: `d2_span_08_ja_sales_depth4` (4-level nested 9-col table, 136 s, `$0.0002`) exhausted output tokens and degraded to `NativeFastPath`; `d2_scn_06_ko_invoice_wm_scan` (watermarked scanned multi-currency invoice, 106 s, `$0.0004`) degraded to `FixedLayoutRaster` (`1696×2400`, `MEDIA-003` >4 MP warning, `0.000` text/table).
3. **[P1] 2-column XY-cut false positive on 1-col tables (`d2_span_01`) & miss on spanning 2-col (`d2_cmp_01`)**: XY-cut sliced a single-column merged table and intro sentence vertically in half while leaving real 2-col + spanning table text horizontally interleaved.
4. **[P1] Cross-page table merging across intervening `<figure>` / mid-row splits (`d2_cmp_03` `2/1`, `d2_cmp_08` `3/1`, `d2_mp_06` `2/1` missing 6 rows `[8, 7]`)**: Consecutive tables (`d2_mp_02`: `3/1→1/1`, `TEDS_F1=1.000`) merge cleanly, but intervening charts or mid-row breaks stop merging (and `d2_mp_06` dropped a page slice, `CT_Tbl=0.775`).
5. **[P2] Tier-0 `unverified_dropped_elements` capping `proxy_score` at `75.0`** on pages with valid running HF, plus **`LINK-004` orphan table footnote warnings** (`d2_rcj_01`, `d2_cmp_08`, `d2_rcj_06`; EPUBCheck 5.4.0 still passes 12/12 live & 60/60 offline with `0E/0W`).
