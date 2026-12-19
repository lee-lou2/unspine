# Cycle 2 Offline Verification Report — Layer D-3 Scans & Noise (40 `dev` + 20 `test`)

- **Track**: `"track": "controlled_experiment"` (all fixtures, tables, and metrics)
- **Binary**: Cycle 2 release commit `2cad6b3` (`./target/release/unspine`, `22,666,896` bytes)
- **Mode**: **Offline only** (`inspect --json` + `--replay --decisions none`); **live VLM intentionally deferred** to the staggered live wave. Zero edits in `crates/`.
- **Outputs (gitignored)**:
  - `dev` (`40` docs): `bench/campaign/raw/d3_scans_c2_dev/`
  - `test` (`20` docs): `bench/campaign/raw/d3_scans_c2_test/`
- **Validator**: W3C EPUBCheck `v5.4.0`

---

## 1. Summary Table (`dev` 40 + `test` 20, `track: controlled_experiment`)

| Check | `dev` (`n=40`) | `test` (`n=20`, held out) | Total (`n=60`) | Notes / Delta vs C1 |
|---|---:|---:|---:|---|
| Offline `convert --replay` completion | **40/40** (`fail=0`) | **20/20** (`fail=0`) | **60/60** | `0` timeouts across all 60 docs |
| W3C EPUBCheck `5.4.0` | **40/40 passed** | **20/20 passed** | **60/60 passed** | `0` regressions |
| `inspect --json` pure zero-char scans | **35/35** | **17/17** | **52/52** | `char_count=0` |
| `inspect --json` hybrid `3 Tr` detection | **5/5** | **3/3** | **8/8** | `tr3_invisible_ratio=1.0`, `verdict=invisible_ocr` |
| `inspect --json` `rotation_deg` (`/Rotate` meta) | **3/3** (`0` FP) | **2/2** (`0` FP) | **5/5** (`0` FP) | Exact `90/180/270` |
| `inspect --json` `cropbox_clips_mediabox` | **1/1** (`0` FP) | **1/1** (`0` FP) | **2/2** (`0` FP) | Exact match |
| `inspect --json` noisy blank scan `is_blank` | `0/1` (`0` FP) | `0/1` (`0` FP) | **`0/2`** (`0` FP) | `is_image_visually_blank` not yet wired in (see §3) |
| 2-up spread detection (`TP / FN / FP`) | **4 / 0 / 0** | **3 / 0 / 0** | **7 / 0 / 0** | `0/53` false positives on non-spreads |
| 2-up seam centering (`0°` skew vs `±2.5°` skew) | `2/2` at `0.5000`; `0/2` skewed | `0/3` (all 3 skewed) | **`2/2` unskewed; `0/5` skewed** | Skew causes `±4.3–5.1%` shift (see §2) |
| Degraded `RasterFallback` `proxy_score <= 50.0` | **33/33** (`[50.0, 50.0]`) | **15/15** (`[50.0, 50.0]`) | **48/48** | **FIXED** (was misleading `100.0` in v0/C1) |
| Unreferenced images / `tbl_01` PNGs | **0** | **0** | **0** | Clean across all 60 EPUBs |
| Telemetry (`nf` / `vlm` / `fx` / `sk`) | `5 / 8 / 33 / 0` | `3 / 6 / 15 / 0` | `8 / 14 / 48 / 0` | Consistent across splits |
| Slowest offline doc | `d3_ko_cmp_hybrid_tr3_poison` (`35,924 ms`) | `d3_zh_hans_test_cmp_multipage_blank` (`32,894 ms`) | — | Well under `60s` render timeout |

---

## 2. 2-Up Spread Seam Centering (`v0 → C1 → C2`, `track: controlled_experiment`)

| Split | Doc ID | Gutter | Skew | True Spine | v0 `split_x` | C1 `split_x` | C2 `split_x` (off) | Offline `rtl` |
|---|---|---:|---:|---:|---|---|---|---|
| `dev` | `d3_zh_hans_cmp_twoup_ltr_crease` | `0.45` | `0.0°` | `0.5000` | `0.4454` | `0.5000` | **`0.5000` (`0.00%`)** | `false` |
| `dev` | `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | `0.35` | `0.0°` | `0.5000` | `0.4654` | `0.5000` | **`0.5000` (`0.00%`)** | `false`* |
| `dev` | `d3_ko_cmp_twoup_ltr_dark_aged` | `0.66` | `+2.5°` | `0.5000` | `0.4496` | `0.4496` | `0.4496` (`-5.04%`) | `false` |
| `dev` | `d3_ja_cmp_twoup_rtl_gutter_ruby` | `0.68` | `+2.5°` | `0.5000` | `0.5517` | `0.5504` | `0.5504` (`+5.04%`) | `false`* |
| `test` | `d3_zh_hant_test_cmp_twoup_rtl_skew_bleed` | `0.42` | `+2.5°` | `0.5000` | — | — | `0.5425` (`+4.25%`) | `false`* |
| `test` | `d3_ko_test_cmp_twoup_ltr_dark` | `0.68` | `-2.5°` | `0.5000` | — | — | `0.4487` (`-5.13%`) | `false` |
| `test` | `d3_ja_test_cmp_twoup_rtl_dark_ruby` | `0.65` | `-2.5°` | `0.5000` | — | — | `0.5496` (`+4.96%`) | `false`* |

*\*Offline `--replay --decisions none` disables Decisions, so zero-char scanned pages default `lang=en` / `ltr` (`rtl=false`). Live VLM wave checks `rtl=true` + `ppd="rtl"`.*

**Key root-cause proof**: The Cycle 1 illumination-normalized column detector (`crates/unspine-pdf/src/inspect.rs:946-992`) completely fixed **unskewed** spreads (`0.5000` exact), but **all 5 skewed spreads (`±2.5°`) shifted `±4.25–5.13%` off center — even `d3_zh_hant_test_cmp_twoup_rtl_skew_bleed` with only moderate `0.42` gutter**. A tilted gutter crosses multiple columns diagonally, so per-column 85th-percentile baselines do not flatten it; pre-deskewing (or angled projection) is needed to center skewed 2-up spreads.

---

## 3. `is_image_visually_blank` Verification Gap (Two Concrete Findings)

1. **Not yet wired into `inspect.rs` or `pipeline.rs`**: Grep across `crates/` shows `is_image_visually_blank` (`crates/unspine-pdf/src/render.rs:784`) is only exported and unit-tested in `crates/unspine-pdf/src/lib.rs:1061`. As a result, `inspect --json` still reports `is_blank: false` on both `d3_en_cmp_multipage_blank_noisy` p2 (`dev`) and `d3_zh_hans_test_cmp_multipage_blank` p2 (`test`).
2. **Threshold too tight for noisy creased blank scans**: Simulating the exact `render.rs:784-856` algorithm (inner 86% crop, 8×8 grid 85th-percentile baseline, `paper - lum > 32`, cutoff `< 0.0015`) on 150 DPI renders of both docs yields:

| Split | Doc ID | Page | Simulated `ink_ratio` | Threshold `< 0.0015` |
|---|---|---:|---:|---|
| `dev` | `d3_en_cmp_multipage_blank_noisy` | p1 (content) | `0.03312` | `false` (OK) |
| `dev` | `d3_en_cmp_multipage_blank_noisy` | p2 (noisy blank + crease) | **`0.00771`** | **`false` (MISS — 5.1× over cutoff)** |
| `test` | `d3_zh_hans_test_cmp_multipage_blank` | p1 (content) | `0.01707` | `false` (OK) |
| `test` | `d3_zh_hans_test_cmp_multipage_blank` | p2 (noisy blank + crease) | **`0.00864`** | **`false` (MISS — 5.8× over cutoff)** |

Salt-and-pepper speckle (`0.003`) plus a dark horizontal fold crease produce `0.77–0.86%` dark outlier pixels, so even after wiring `is_image_visually_blank` into `inspect`/`pipeline`, the `0.0015` threshold will miss heavily speckled/creased blank scans unless speckle filtering (median/morphological open) or a higher threshold/line-component filter is used.

---

## 4. `60s` Timeout Verification & Minor Offline Note

- **Timeout configuration confirmed**: `crates/unspine-pdf/src/render.rs:33` now defaults `UNSPINE_RENDER_TIMEOUT_SECS` to **`60s`** (clamped `[10, 600]`), `UNSPINE_PDFTOTEXT_TIMEOUT_SECS` to `20s`, and `UNSPINE_PDFINFO_TIMEOUT_SECS` to `15s`.
- **`d3_ko_cmp_hybrid_tr3_poison` offline**: Completed cleanly in **`35,924 ms`**, `EPUBCheck: passed`, `0` unreferenced images, `0` timeouts (live VLM `VlmHd` render measured `28.06s` solo in Cycle 1, which fits inside the new `60s` default and awaits live confirmation in the staggered live wave).
- **Minor Tier-0 offline note**: `d3_ko_cmp_hybrid_tr3_poison` offline scored `proxy=83.3` because `crit_tok_f1` flagged `extra=["1"] (native=0, draft=1)` — the `"1"` came from generated fallback alt text `"Figure from page 1"` on `Block::Figure` when `3 Tr` spans were stripped from `sanitized_text`.

---

## 5. Pending Live VLM Wave

Not executed yet (per staggered wave instruction). Next wave should verify live on `2cad6b3`:
1. `d3_ko_cmp_hybrid_tr3_poison` succeeds under the `60s` render timeout AND confirms unreferenced `tbl_01` PNG pruning end-to-end.
2. Live `rtl=true`, `ppd="rtl"`, and `vertical-rl` CSS on both `dev` (`d3_ja_cmp_twoup_rtl_gutter_ruby`, `d3_zh_hant_cmp_twoup_rtl_bleed_stamp`) and held-out `test` RTL spreads.
3. Live `SkipBlank` on `d3_en_cmp_multipage_blank_noisy` p2 and `d3_zh_hans_test_cmp_multipage_blank` p2.
