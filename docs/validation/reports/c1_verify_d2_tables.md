# Cycle 1 Verification Report — Layer D-2 (`d2_tables`, `dev` only)

- **Cycle 1 Binary**: `./target/release/unspine` (`0.1.0`, commit `3dfb1c4`, including `c2821ad`)
- **Baseline (v0)**: `bench/campaign/raw/d2_tables/` (commit `2349a30`)
- **Cycle 1 Outputs (gitignored)**: `bench/campaign/raw/d2_tables_c1/{offline,live}/`
- **Scope (DEV ONLY)**: 40 `dev` offline (`--replay`, `$0.0000`) + 4 key `dev` live docs (`--preset balanced`, `UNSPINE_VISION_CONCURRENCY=1`, total **`$0.0138`**). **20 held-out `test` PDFs and `crates/` were NOT touched.**
- **Track**: `controlled_experiment`
- **EPUB Validator**: W3C EPUBCheck **5.4.0** + `unspine validate` + Cycle 1 `unspine eval` (10,000 seeded paired bootstrap resamples)

---

## 1. Executive Summary (`v0 → Cycle 1` Deltas)

| Metric / Suite | v0 | Cycle 1 | Δ | Verdict / Key Driver |
|---|---:|---:|---:|---|
| **Offline 40 — Rust `Core/90`** | 35.78* | **38.29** | **`+2.51`** | **Significantly Higher** (95% CI **`[+0.95, +4.27]`**, W-T-L `19-12-9`) |
| Offline 40 — Rust `Comp/100` | 45.78* | **48.29** | **`+2.51`** | `M1 0.344→0.372`, `M2 0.616→0.637`, `M3 0.499→0.569`, `M5 0.505→0.514`, `M6 1.000→1.000` |
| Offline 40 — `EPUBCheck 5.4.0` | 40/40 | **40/40** | `0` | 0 errors, 0 warnings |
| Offline 40 — `TEDS_F1` | 0.000 | 0.000 | `0.000` | Offline `--replay` still emits 0/40 HTML `<table>` elements |
| Offline 40 — Custom `CT_Incl` / `CT_Tbl` | 0.776 / 0.735 | **0.657 / 0.594** | **`-0.119 / -0.141`** | Tradeoff: `containment_ratio > 0.80` dropped cropped table text without HTML fallback (see R2) |
| Offline 40 — Custom `NES` / `RO` | 0.166 / 0.581 | **0.255 / 0.681** | **`+0.089 / +0.100`** | Removing duplicated scrambled table text improved `NES`/`RO` |
| Offline 40 — HF / WM leaks | 10 / 1 | **5 / 0** | **`-5 / -1`** | Diagonal watermark `社外秘` completely eliminated |
| **Live 4 — Custom `TEDS_F1` / `M4 Table`** | 0.604 | **0.796** | **`+0.192`** | **Both `/Rotate 90` tables jumped to `1.000`** (`d2_rot_02` `+0.538`, `d2_rcj_01` `+0.228`) |
| **Live 4 — Rust `CritTok`** | 0.677* | **0.992** | **`+0.315`** | All 10/12 rotated table columns & currencies recovered (`misses=[]` on all 4 docs) |
| Live 4 — Rust `Core/90` | **67.21*** | 60.90 | **`-6.31`** | **v0 Higher** on 4-doc slice (95% CI `[+0.61, +16.25]`, W-T-L `3-1-0`) — see R1/R3/R4 |
| Live 4 — `EPUBCheck 5.4.0` | 4/4 | **4/4** | `0` | 0 errors, 0 warnings (`M6`: `0.990→0.995`) |

*\*Both `v0` and `c1` EPUBs were re-scored side-by-side under the Cycle 1 `unspine eval` binary (`3dfb1c4`), which expanded `CritTok` scoring relative to W5's v0 binary (explaining why `off_v0` reads `35.78` here vs `33.26` in W5).*

---

## 2. Targeted Cycle 1 Fix Verification Matrix

| Target Area | Test Doc(s) | v0 | Cycle 1 | Status |
|---|---|---|---|---|
| **`/Rotate 90/270` anchor text (`CT_Tbl`)** | 7/7 rotated offline (`d2_rot_01/02/04`, `d2_rcj_01..04`) | `0.382–0.417` | **`0.993–0.996`** (`misses=[]`) | **FIXED** (`inspect.rs:795-816`) |
| **`/Rotate 90` Live VLM table (`TEDS_F1` / `CT_Tbl`)** | `d2_rot_02_ko_10col_rot90` | `0.462` / `0.250` | **`1.000` / `1.000`** | **FIXED** (all 10 cols) |
| **`/Rotate 90` Live VLM table (`TEDS_F1` / `CT_Tbl`)** | `d2_rcj_01_ko_rot90_12col_math_fn` | `0.772` / `0.421` | **`1.000` / `1.000`** | **FIXED** (all 12 cols, HF `1→0`) |
| **`/Rotate 90` table crop PNG** | `d2_rot_02` (`1565×231`), `d2_rcj_01` (`1565×243`) | clipped @ `4월`/`5월` | **STILL clipped @ `4월`/`5월`** | **NOT FIXED** (`render.rs:285-303`, see R1) |
| **Continuation row preservation** | `d2_mp_02` (`₩86,514`, `₩93,232`, `Item-08/16`) | dropped (`False`) | **all 4 `True`** | **FIXED** |
| **Continuation row preservation** | `d2_mp_05` (`¥65,559`, `Item-08/16`) | dropped (`False`) | **all 3 `True`** | **FIXED** |
| **Continuation row preservation** | `d2_mp_04` (`¥49,458`) | `False` | `False` (inside cropped PNG) | **PARTIAL** (blocked by R2) |
| **1-page `<h1>` preservation** | `d2_bdr_02`, `d2_bdr_03`, `d2_bdr_05` | `count_h1=0` | **`has_H1=True`, `count_h1=1` (3/3)** | **FIXED** |
| **`zh-Hant` TC/SC classification** | `d2_mp_05` p1/p3, `d2_span_05` p1 | `ZhHans`, `purity=0.000` | **`ZhHant`, `purity=1.000` (3/3)** | **FIXED** |
| **Diagonal watermark filter** | `d2_rcj_02_ja_rot90_12col_merged_wm` (`社外秘`) | leaked + `<h1>社 外 秘</h1>` | **`0` occurrences** (`±0.05%`, `≤1.2%` clean) | **FIXED** (`inspect.rs:450-455`) |
| **Cross-page table stitching** | `d2_mp_02` live (`Tbl P/G`) | `3/1` (`TEDS_F1=0.184`) | **`3/1` (`TEDS_F1=0.184`)** | **NOT FIXED** |
| **2-column line interleaving** | `d2_cmp_01` offline | interleaved | still interleaved | **NOT FIXED** |
| **Orphan footnote (`LINK-004`)** | `d2_rcj_01` live / `d2_mp_02` live | warn / warn | warn (`#fn-p0002_fn_1`) / 0 warns (`<p>` downgrade) | **PARTIAL** (see R4) |

---

## 3. Detailed Breakdown Tables

### 3.1 Offline 40 `dev` Docs by Category (`v0 → Cycle 1`)

| Category | N | `CT_Incl` (`v0→c1`) | `CT_Tbl` (`v0→c1`) | `NES` (`v0→c1`) | `RO` (`v0→c1`) | HF (`v0→c1`) | WM (`v0→c1`) | EC 5.4.0 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `borderless_zebra` | 5 | 1.000 → 0.791 | 0.981 → 0.750 | 0.200 → 0.401 | 0.700 → 1.000 | 0 → 0 | 0 → 0 | 5/5 |
| `business_forms_invoices` | 6 | 1.000 → 0.704 | 0.929 → 0.615 | 0.226 → 0.388 | 0.583 → 0.750 | 0 → 0 | 0 → 0 | 6/6 |
| `compound_layout` | 6 | 0.983 → 0.681 | 0.970 → 0.566 | 0.209 → 0.272 | 0.625 → 0.625 | 2 → 2 | 0 → 0 | 6/6 |
| `compound_rotated_cjk` | 4 | **0.536 → 1.000** | **0.401 → 0.993** | 0.174 → 0.149 | **0.000 → 0.500** | **4 → 1** | **1 → 0** | 4/4 |
| `compound_scanned_wm` | 5 | 0.000 → 0.000 | 0.000 → 0.000 | 0.000 → 0.000 | 0.000 → 0.000 | 0 → 0 | 0 → 0 | 5/5 |
| `multipage_split` | 5 | 0.911 → 0.712 | 0.886 → 0.629 | 0.030 → 0.042 | 1.000 → 1.000 | 1 → 1 | 0 → 0 | 5/5 |
| `nested_spans` | 5 | 1.000 → 0.490 | 0.973 → 0.361 | 0.277 → 0.537 | 0.800 → 0.733 | 0 → 0 | 0 → 0 | 5/5 |
| `rotated_landscape` | 4 | **0.607 → 1.000** | **0.549 → 0.996** | 0.203 → 0.185 | 0.875 → 0.833 | **3 → 1** | 0 → 0 | 4/4 |

- **Offline `/Rotate 90/270` per-doc `CT_Tbl` (`v0→c1`, all `misses=[]` in c1)**: `d2_rot_01` `0.385→0.996`, `d2_rot_02` `0.396→0.995`, `d2_rot_03` (`/Rotate 0` control) `0.997→0.997`, `d2_rot_04` (`/Rotate 270`) `0.417→0.996`, `d2_rcj_01` `0.414→0.993`, `d2_rcj_02` `0.414→0.993`, `d2_rcj_03` `0.393→0.993`, `d2_rcj_04` `0.382→0.993`.
- **Offline Rust `unspine eval` notable losses (`off_c1` trailed `off_v0`, 9/40 docs)**: `d2_cmp_06` (`-7.48`), `d2_rot_04` (`-2.60`), `d2_mp_01` (`-2.46`), `d2_mp_04` (`-1.97`), `d2_span_05` (`-0.98`), `d2_mp_05` (`-0.87`), `d2_mp_02` (`-0.71`), `d2_cmp_04` (`-0.63`), `d2_bdr_04` (`-0.55`). Driven by R2 (table text dropped inside cropped PNGs).

### 3.2 Live VLM 4 Key `dev` Docs (`v0 → Cycle 1`, total `$0.0138`)

| Doc ID | Tbl P/G | `TEDS_F1` (`v0→c1`) | `CellF1` (`v0→c1`) | `CT_Tbl` (`v0→c1`) | `NES` (`v0→c1`) | `RO` (`v0→c1`) | HF (`v0→c1`) | `LINK-004` | EC 5.4.0 | Cost |
|---|---:|---:|---:|---:|---:|---:|---:|---|---|---:|
| `d2_rot_02_ko_10col_rot90` | 1/1 → 1/1 | **0.462 → 1.000** | **0.571 → 1.000** | **0.250 → 1.000** | 0.719 → 0.719 | 0.833 → 0.833 | 0 → 0 | 0 | PASS | $0.0028 |
| `d2_rcj_01_ko_rot90_12col_math_fn` | 1/1 → 1/1 | **0.772 → 1.000** | **0.857 → 1.000** | **0.421 → 1.000** | 0.460 → 0.523 | **1.000 → 0.000** | **1 → 0** | 1 warn | PASS | $0.0031 |
| `d2_mp_02_ko_norepeat_hdr_3p` | 3/1 → 3/1 | 0.184 → 0.184 | 0.533 → 0.533 | 1.000 → 1.000 | **1.000 → 0.212** | 1.000 → 1.000 | 0 → 0 | 0 (was 1) | PASS | $0.0059 |
| `d2_bdr_02_ko_balance_borderless` | 1/1 → 1/1 | 1.000 → 1.000 | 1.000 → 1.000 | 1.000 → 1.000 | 0.990 → 0.980 | 1.000 → 1.000 | 0 → 0 | 0 | PASS | $0.0020 |

- **Paired Rust `unspine eval` (live 4 docs, 10,000 resamples)**:
  - `live_v0`: `Core/90 = 67.21` (`Comp/100 = 77.11`), `M1=0.758`, `CER=0.362`, `CritTok=0.677`, `M2=0.841`, `M3=0.744`, `M4=0.604`, `M5=0.750`, `M6=0.990`, Assert `2/4`.
  - `live_c1`: `Core/90 = 60.90` (`Comp/100 = 70.85`), `M1=0.693`, `CER=1.282`, `CritTok=0.992`, `M2=0.728`, `M3=0.624`, `M4=0.796`, `M5=0.500`, `M6=0.995`, Assert `2/4`.
  - `Δ = -6.31` (`live_v0` ahead by `+6.31`, 95% CI `[+0.61, +16.25]`, W-T-L `3-1-0`).
  - Per-doc Rust `Core/90`: `d2_mp_02` `77.13 → 55.80` (`-21.33`), `d2_rcj_01` `41.89 → 39.19` (`-2.70`).

---

## 4. Residual Bugs & Cycle 1 Regressions (for Cycle 2)

### R1 [P0 — Exact Root Cause Reproduced]: Poppler `-scale-to-x/-y` distorts & clips `/Rotate 90/270` table crop PNGs to `1565 px`
- **Observed**: Both live rotated fallback PNGs are **exactly `1565 px` wide** and visually stretched ~2× horizontally, slicing straight through **`4월`** (`d2_rot_02`, `1565×231 px`, `a_p0002_tbl_01_9c4834a4.png`) and **`5월`** (`d2_rcj_01`, `1565×243 px`, byte-identical `a_p0002_tbl_01_5ee549fb.png`). Note that Cycle 1 HTML `<details><table>` fallbacks are now 100% accurate (`TEDS_F1=1.000`, `CT_Tbl=1.000`), so the reader sees a clipped distorted PNG above complete HTML text.
- **Verified Poppler reproduction**:
  - `pdftoppm -png -r 150 -f 2 -l 2 d2_rcj_01.pdf` → **`(1756, 1242)`** (correct landscape!)
  - `pdftoppm -png -scale-to-x 1700 -scale-to-y 1200 -f 2 -l 2 d2_rcj_01.pdf` → **`(1200, 1700)`** (Poppler applies `-scale-to-x` / `-scale-to-y` to the **unrotated** portrait MediaBox `595.92×842.88` BEFORE `/Rotate 90`!)
  - `pdftoppm -png -scale-to-x 1700 -scale-to-y 2400 -f 2 -l 2 d2_rcj_01.pdf` → **`(2400, 1700)`** (correct!).
- **Root-cause pointer**: `crates/unspine-pdf/src/render.rs:285-303` (`render_page_with_dims` passes swapped upright `(target_w=2400, target_h=1697)` to `-scale-to-x/-y`, producing a distorted `1697×2400` `hd_img`; `1697 × 0.922 = 1565 px`!). Fix: pass `-scale-to <long_px>` (single uniform flag) or unswap `target_w/target_h` when `rot_deg ∈ {90, 270}`.

### R2 [P1 — Offline Tradeoff Regression]: `containment_ratio > 0.80` removes table text inside cropped PNGs with no HTML fallback
- **Observed**: Offline `CT_Incl` dropped `0.776 → 0.657` (`nested_spans` `CT_Tbl 0.973 → 0.361`, `business_forms_invoices` `0.929 → 0.615`, `d2_mp_04` `¥49,458` absent) while `NES` rose `0.166 → 0.255` and `RO` rose `0.581 → 0.681`.
- **Root-cause pointer**: `crates/unspine-app/src/pipeline.rs:3675-3677` (`3dfb1c4`) correctly eliminated duplicate prose inside `visual_boxes`, exposing that offline `--replay` has no HTML/text fallback inside table `<figure>` blocks (and `visual_boxes` itself sometimes covers only the upper rows, e.g., `d2_span_01` emitted rows 4–6 below the crop).

### R3 [P1 — Tier-0 Verification Regression]: `unverified_dropped_elements` flags real running headers/footers, capping `proxy_score` at `75.0`
- **Observed**: On Cycle 1 live, `d2_rot_02` p1–p3, `d2_rcj_01` p1–p2, and `d2_mp_02` p1–p3 all fell from `proxy_score=100.0` (v0) to **`72.2–75.0`** with `slot_accounting_bijection: unverified_dropped_elements=["running_header(...)", "running_footer(...)"]` and `crit_tok_f1` complaining about missing header/footer digits (`"02", "1", "10", "2026.12", "REV"`).

### R4 [P1 — Residual Live Structure Issues]: `d2_mp_02` footnotes & unmerged split tables, `d2_rcj_01` p1 H1 merge & `LINK-004`, `M5 Fig` penalty
- `d2_mp_02`: Tables remain **`3/1`** (`TEDS_F1=0.184`); VLM emitted `주1)`/`주2)` as `<p class="prose">` instead of `<aside epub:type="footnote">` (eliminating `LINK-004` warning at the cost of `NES 1.000 → 0.212` and `CER` spike, driving Rust `Core/90 77.13 → 55.80`).
- `d2_rcj_01`: p1 `<h1>` title merged into `<p id="p0001_n001">` (`RO 1.000 → 0.000`); p2 still triggers `LINK-004` (`#fn-p0002_fn_1`, `noteref=0, aside=1`).
- `M5 Fig` (`0.750 → 0.500` on live 4): `d2_rot_02` switched from unlinked PNG (`v0`: `details=0`, `pred_figs=0`) to `ImageWithAccessibleFallback` `<figure class="table-wrap"><img/>` (`c1`: `details=1`, counted as `pred_figs=1` against `gt.figures=[]`). `unspine-eval` should exclude `figure.table-wrap` from `M5 Fig` when evaluating figures.
- `d2_cmp_01` offline: 2-column line interleaving remains in `NativeFastPath`.
