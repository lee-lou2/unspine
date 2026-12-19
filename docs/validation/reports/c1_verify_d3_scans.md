# Cycle 1 Verification Report — Layer D-3 Scans, Noise & Optical Degradations

- **Track**: `"track": "controlled_experiment"`
- **Baseline (v0)**: commit `2349a30` (`bench/campaign/raw/d3_scans/`, report `docs/validation/reports/w6_scans_noise.md`)
- **Cycle 1 binary**: commit `3dfb1c4` (`./target/release/unspine`, `22,574,112` bytes)
- **Raw Cycle 1 outputs (gitignored)**: `bench/campaign/raw/d3_scans_c1/`
- **Scope**: **DEV ONLY** — 40 `dev` offline `inspect` + `--replay --decisions none` + 4 key live VLM `dev` docs (`UNSPINE_VISION_CONCURRENCY=1`, 3.0s pacing, `.env` loaded at runtime; endpoints and secrets redacted). Held-out 20 `test` PDFs and `crates/` were **not** touched.
- **Validator**: W3C EPUBCheck `v5.4.0`

---

## 1. Executive Summary (`v0 → Cycle 1` Deltas, `track: controlled_experiment`)

| Target Fix / Check | v0 (`2349a30`) | Cycle 1 (`3dfb1c4`) | Delta / Verdict |
|---|---|---|---|
| `inspect --json` `rotation_deg` (`3` PDF `/Rotate` docs) | `0/3` exposed (field omitted) | **`3/3`** exact (`90`, `180`, `270`), `0` FP on 37 others | **FIXED** |
| `inspect --json` `cropbox_clips_mediabox` (`1` clipped doc) | `0/1` exposed (field omitted) | **`1/1`** `true` (`d3_en_cmp_cropbox_fig_stamp`), `0` FP on 39 others | **FIXED** |
| `inspect --json` `pure_zero` / `hybrid_tr3` | `35/35` / `5/5` | `35/35` / `5/5` | Preserved |
| `inspect --json` noisy blank scan `is_blank` (`p2`) | `0/1` (`images.len()==1`) | `0/1` (`images.len()==1`) | Unchanged (expected; Decisions skips `p2`) |
| 2-up spread seam centering (light/moderate gutter) | `0.4454` (`-5.5%`), `0.4654` (`-3.5%`) | **`0.5000` (`0.0%`), `0.5000` (`0.0%`)** | **FIXED (2/2)** |
| 2-up spread seam centering (heavy dark gutter `0.66–0.68` + `+2.5°` skew) | `0.4496` (`-5.0%`), `0.5517` (`+5.2%`) | `0.4496` (`-5.0%`), `0.5504` (`+5.0%`) | **OPEN** (heavy dark + skew still ±5% off) |
| Vertical-rl RTL 2-up `content.opf` `page-progression-direction` + CSS `vertical-rl` | `0/2` (`ppd="ltr"`, `css_vrl=false`) | **`2/2` (`ppd="rtl"`, `css_vrl=true`)** | **FIXED (2/2 live)** |
| `SkipBlank` `non_empty_content` (`d3_en_cmp_multipage_blank_noisy` p2) | FAIL (`proxy=20.0`, doc `47.50`, `pending_review`) | **PASS (`proxy=100.0`, doc `94.29`, `verified`)** | **FIXED (`+46.79` doc proxy)** |
| Unreferenced `tbl_01` PNG pruning (`d3_ko_cmp_hybrid_tr3_poison` live) | Packed 583 KB `in_xhtml=False`, `orphan_assets=0` | **UNVERIFIED LIVE** (blocked by `pdftoppm` 25s timeout; `0` unref across 40 offline EPUBs) | **BLOCKED BY NEW REGRESSION** |
| **New Cycle 1 regression**: `pdftoppm` 25s timeout (`SEC-02/03`) | `d3_ko_cmp_hybrid_tr3_poison` OK in `92.0s` | **FAIL `rc=1`: `pdftoppm timed out after 25s`** (`28.06s` solo!) | **REGRESSION (P1)** |
| W3C EPUBCheck `5.4.0` (offline `40` / live `4`) | `40/40` / `4/4` passed | **`40/40` / `3/3` completed passed** (1 live failed before packaging) | No EPUB regression |

---

## 2. `inspect --json` Audit (`dev`, `n=40`, `track: controlled_experiment`)

Page JSON keys expanded from `9` to `11` (`+cropbox_clips_mediabox`, `+rotation_deg`):

```text
['cropbox_clips_mediabox', 'image_count', 'image_coverage_pct', 'is_blank', 'lang',
 'likely_two_column', 'page_num', 'rotation_deg', 'text_health', 'vector_count', 'writing_direction']
```

| Doc ID | Check | Expected | v0 | Cycle 1 (`3dfb1c4`) |
|---|---|---:|---|---|
| `d3_en_cmp_pdf_rot90_skew_aged` | `rotation_deg` | `90` | omitted | **`90`** |
| `d3_ko_cmp_rot180_pdfmeta_stamp` | `rotation_deg` | `180` | omitted | **`180`** |
| `d3_zh_hant_cmp_pdf_rot270_bleed` | `rotation_deg` | `270` | omitted | **`270`** |
| `d3_en_cmp_cropbox_fig_stamp` | `cropbox_clips_mediabox` | `true` | omitted | **`true`** |
| Remaining 36 `dev` docs | FP check | `rot=0`, `cb=false` | — | **`0` false positives** |
| All 35 pure scans | `char_count == 0` | `35/35` | `35/35` | **`35/35`** |
| All 5 hybrid `3 Tr` docs | `tr3_invisible_ratio > 0.5` | `5/5` | `5/5` | **`5/5`** |
| `d3_en_cmp_multipage_blank_noisy` p2 | `is_blank` | `true` | `false` | `false` (still raster XObject) |

---

## 3. Offline Replay (`dev`, `n=40`, `track: controlled_experiment`)

- **Completed**: `40/40` (`0` failures, `0` timeouts in replay mode).
- **W3C EPUBCheck `5.4.0`**: **`40/40` passed**.
- **Telemetry totals**: `native_fast=5`, `vlm=8`, `fixed_raster=33`, `skipped=0` (identical to v0).
- **Unreferenced `tbl_01` PNGs**: `0` across all 40 offline EPUBs.
- **False-positive 2-up splits**: `0/36` non-spread pages (including rotated `90°/270°` pages).

### 2-Up Spread Seam Centering Deltas (`v0 → Cycle 1`)

| Doc ID | Gutter / Skew | True Spine | v0 `split_x_norm` (off) | C1 `split_x_norm` (off) | v0 → C1 `rtl` (offline / live) |
|---|---|---:|---|---|---|
| `d3_zh_hans_cmp_twoup_ltr_crease` | moderate (`0.45`) + crease + bleed | `0.5000` | `0.4454` (`-5.46%`) | **`0.5000` (`0.00%`)** | `false` / (not run live) |
| `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | light (`0.35`) + bleed + red stamp | `0.5000` | `0.4654` (`-3.46%`) | **`0.5000` (`0.00%`)** | `false` → `false` / `true` → `true` |
| `d3_ko_cmp_twoup_ltr_dark_aged` | **heavy dark (`0.66`) + `+2.5°` skew** | `0.5000` | `0.4496` (`-5.04%`) | **`0.4496` (`-5.04%`)** | `false` / (not run live) |
| `d3_ja_cmp_twoup_rtl_gutter_ruby` | **heavy dark (`0.68`) + `+2.5°` skew** | `0.5000` | `0.5517` (`+5.17%`) | **`0.5504` (`+5.04%`)** | `false` → `false` / `true` → `true` |

> **Diagnosis**: Moderate/light gutter shadows (`0.35`, `0.45`) now snap cleanly to `0.5000`, while **heavy dark curved gutters (`0.66–0.68`) combined with `+2.5°` skew** still repel the seam to the edge of the search window (`0.4496` / `0.5504`).

---

## 4. Key Live VLM Re-Run (`4` Stratified `dev` Docs, `UNSPINE_VISION_CONCURRENCY=1`, `track: controlled_experiment`)

Total live cost for the 3 completed docs: **`$0.0071`** (`36.3s–51.3s/doc`).

| Doc ID | Status | v0 → C1 Seam / `rtl` | v0 → C1 OPF `ppd` / CSS `vertical-rl` | v0 → C1 Exact Body Diff | v0 → C1 Proxy Score | v0 → C1 `tbl_01` / Img / Orphan | v0 → C1 Cost / Latency | EPUBCheck |
|---|---|---|---|---|---|---|---|---|
| `d3_ja_cmp_twoup_rtl_gutter_ruby` | **OK** | `0.5517` → **`0.5504`** (`rtl=true`) | `ltr`/no → **`rtl`/`true`** | `[]` → **`[]`** (`ruby=2`→`2`, per-kanji) | `91.10` → **`93.21`** (`+2.11`) | `0` / `0` / `0` → `0` / `0` / `0` | `$0.0028`/`35.4s` → `$0.0025`/`36.3s` | `passed` → **`passed`** |
| `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | **OK** | `0.4654` → **`0.5000`** (`rtl=true`) | `ltr`/no → **`rtl`/`true`** | `del '2'` (`14.5`) → **`[]` (`142.5`)** | `82.73` → **`83.70`** (`+0.97`) | `0` / `0` / `0` → `0` / `0` / `0` | `$0.0025`/`37.1s` → `$0.0027`/`38.3s` | `passed` → **`passed`** |
| `d3_en_cmp_multipage_blank_noisy` | **OK** | `sk=1` → `sk=1` | `ltr`/no → `ltr`/no | `[]` → **`[]`** | `47.50` → **`94.29`** (`p2`: `20.0`→**`100.0` `verified`**) | `0` / `0` / `0` → `0` / `1` / `0` (p1 kept coffee-ring crop) | `$0.0017`/`38.4s` → `$0.0019`/`51.3s` | `passed` → **`passed`** |
| `d3_ko_cmp_hybrid_tr3_poison` | **FAIL (`rc=1`)** | — | — | v0 exact (`[]`) → **no EPUB** | v0 `95.48` → **ERR** | v0 unref `tbl_01.png` (583 KB, `orphan=0`) → **unverified live** | v0 `$0.0015`/`92.0s` → **`46.9s` abort** | v0 `passed` → **N/A** |

### Root Cause of `d3_ko_cmp_hybrid_tr3_poison` Failure (`pdftoppm` 25s Timeout Regression)

- **Exact error**: `Error: invalid or unsupported PDF: pdftoppm timed out after 25s`
- **Constant introduced in Cycle 1**: `PDFTOPPM_TIMEOUT: Duration = Duration::from_secs(25)` (`crates/unspine-pdf/src/render.rs:28`, message emitted at `render.rs:115`).
- **Solo reproduction (zero CPU contention)**:
  - `pdftoppm -cropbox -png -singlefile -f 1 -l 1 -scale-to-x 1697 -scale-to-y 2400 d3_ko_cmp_hybrid_tr3_poison.pdf ...` → **`real 28.06s`, `user 9.63s`, `sys 0.03s`**.
  - Same command on `d3_zh_hans_cmp_hybrid_tr3_stamp.pdf` (same generator, `AAAAAA+STHeitiTC-Medium-0` instead of `AAAAAA+AppleGothic`) → **`real 0.69s`, `user 0.51s`, `sys 0.00s`**.
- **Retrospective insight on v0**: This also explains W6's `92.0s` latency outlier on `d3_ko_cmp_hybrid_tr3_poison` — v0 had no timeout, so multiple Poppler `pdftoppm` renders over the subsetted `AAAAAA+AppleGothic` `3 Tr` font completed slowly (`~28s` per `VlmHd` render), whereas Cycle 1's `25s` hard timeout aborted live conversion while offline replay passed in `35.8s` (replay skips `VlmHd` 2400px rendering for `native_fast`!).
- **Recommended follow-up**: Either raise `PDFTOPPM_TIMEOUT` (e.g. `45–60s` for `VlmHd` / single-page renders while keeping fast bounds for bombs) or detect/skip redundant `3 Tr` font rendering / lower-scale fallback when a subset CJK TrueType font stalls Poppler; then re-run `d3_ko_cmp_hybrid_tr3_poison` live to confirm `tbl_01` PNG pruning end-to-end.

### Additional Cycle 1 Observations

- **JA ruby style shift (valid)**: `d3_ja_cmp_twoup_rtl_gutter_ruby` switched from compound ruby (`図書館(としょかん)`, `木扉(きとびら)`) to per-kanji ruby (`図(と)書(しょ)館(かん)`, `木(き)扉(とびら)`), both valid XHTML ruby with `body_diffs=[]`.
- **ZH-Hant red seal digit read (`14.5` → `142.5`)**: Improved to exact GT in Cycle 1 live run; note no chroma-channel stamp removal was added in Cycle 1, so this reflects either the centered `0.5000` seam giving cleaner crop context or VLM sampling variance.
- **Noisy coffee-ring crop retention**: On `d3_en_cmp_multipage_blank_noisy` p1, Cycle 1 live VLM kept `a_p0001_fig_01_9b7d2c07.png` (`unref=[]`), though Tier-1 still flagged `crop_is_decorative=0.765` and `crop_includes_body_or_caption=0.761`.
