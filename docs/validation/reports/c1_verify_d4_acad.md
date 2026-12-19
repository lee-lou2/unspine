# Cycle 1 Verification Report — Layer D-4 (`d4_acad` `dev` ONLY)

> **Track:** `"track": "controlled_experiment"`  
> **Binary:** `./target/release/unspine` at commit **`3dfb1c4`**  
> **Baseline (`v0`) Artifacts:** `bench/campaign/raw/d4_acad/`  
> **Cycle 1 (`C1`) Artifacts:** `bench/campaign/raw/d4_acad_c1/`  
> **Scope:** **40 `dev` offline** (`--replay --decisions none --profile universal`) + **3 key live footnote `dev` docs** (`d4_fn_dev_04`, `d4_fn_dev_05`, `d4_comp_dev_04`, `UNSPINE_VISION_CONCURRENCY=1`, `$0.0078`). All **20 held-out `test` PDFs** and `crates/` remain completely untouched.  
> **Apples-to-apples scoring:** Both `v0` and `C1` EPUBs were re-scored using the **exact same Cycle 1 `unspine eval`** binary (non-vacuous `noteref_bijection`, unary-minus & table-inclusive `CritTok_F1`, 10,000 paired bootstrap resamples) and **W3C EPUBCheck 5.4.0** + **`unspine validate`**.

---

## 1. Headline `v0 -> Cycle 1` Paired Deltas (`"track": "controlled_experiment"`)

| Metric | Cohort | `v0` | `Cycle 1` (`3dfb1c4`) | Delta (`C1 - v0`) | Verdict |
|---|---|---:|---:|---:|---|
| **EPUBCheck 5.4.0 Pass** | Offline 40 | 40/40 (100%) | **40/40 (100%)** | `0` | Maintained |
| **EPUBCheck 5.4.0 Pass** | Live 3 | 1/3 (33.3%) | **3/3 (100%)** | **`+2` docs** | **FIXED** |
| **`RSC-012` Occurrences (grouped / locs)** | Live 3 | `2 / 5` | **`0 / 0`** | **`-5` locs** | **FIXED** (`d4_fn_dev_04`: 1→0, `d4_fn_dev_05`: 4→0) |
| **Rust `validate` Errors (U & K)** | Live 3 | `10` errors, `1` warn | **`0` errors, `0` warn** | **`-10E / -1W`** | **FIXED** (incl. `d4_comp_dev_04` `LINK-004` warn 1→0) |
| **Cross-chapter endnote links (`ch-NNN.xhtml#fn-...`)** | Live 3 (`d4_fn_dev_05`) | 0 (4 broken `#fn-`) | 0 (`4` `<sup class="noteref-unresolved">`) | Safe downgrade | `RSC-012` eliminated; semantic link still blocked by `NativeFast` p4 routing |
| **`U+2010` (`‐`) Mid-Word Hyphens** | Offline 40 | `33` (`10` docs) | **`16` (`5` docs)** | **`-17` (`-51.5%`)** | **Partially Fixed** (all clean prose wraps fixed; remaining 16 are mid-line cross-col merges) |
| **`pagebreak` `aria-label` ` / N` Suffix** | Offline 40 / Live 3 | `0` / `0` | `0` / `0` | `0` | N/A in this rerun* |
| **Single-Page Header / Footer Leaks** | Offline 40 | `18` / `18` docs | `18` / `18` docs | `0` / `0` | Unchanged (Cycle 2 candidate) |
| **Duplicate XML IDs** | Offline 40 + Live 3 | `0` | `0` | `0` | Clean |
| **`unspine eval` `Core/90`** | Offline 40 | `47.44` | `46.68` | `-0.76` (CI `[-2.47, +0.79]`, 17-8-15) | **Statistically Tied (동급)** |
| **`unspine eval` `Comp/100`** | Offline 40 | `57.44` | `56.68` | `-0.76` | Tied |
| **`unspine eval` `M3 Struct` / `M5 Fig`** | Offline 40 | `0.353` / `0.343` | **`0.446` / `0.389`** | **`+0.093` / `+0.046`** | Improved (fewer false `<h3>` headings) |
| **`unspine eval` `M1 Text` / `CER`** | Offline 40 | `0.666` / `0.420` | `0.579` / `0.483` | **`-0.087` / `+0.063`** | Regression (see §3.2) |
| **`unspine eval` `Assert` (non-vacuous)** | Offline 40 | `24/40` | `24/40` | `0` | All 16 footnote docs honestly fail `noteref_bijection` |
| **`unspine eval` `Core/90`** | Live 3 | `80.72` | `79.41` | `-1.31` (CI `[-3.67, -0.10]`, 0-2-1) | Driven by `d4_comp_dev_04` VLM format drift (see §2) |
| **`unspine eval` `Comp/100`** | Live 3 | `86.32` | **`89.41`** | **`+3.09`** | **Improved** (`M6 EPUB`: `0.560 -> 1.000`, `Assert`: `0/3 -> 1/3`) |

*\*Note on `aria-label` ` / N`:* Neither offline `NativeFast` nor the 3 re-run live docs (`d4_fn_dev_04`, `d4_fn_dev_05`, `d4_comp_dev_04`) produced ` / N` folios in `v0`; the `v0` `aria-label="3 / 3"` and `"2 / 2"` defects were on `d4_fn_dev_01` and `d4_comp_dev_01` (not in this 3-doc live rerun). `d4_fn_dev_04` emitted clean `aria-label="2"`, and `strip_page_prefix("3 / 3", 3) == "3"` is verified by unit tests in `crates/unspine-epub`.

---

## 2. Live 3 Footnote Docs — Exact Per-Doc Comparison (`$0.0078`)

| `doc_id` | Pages (`vlm`/`nat`) | Cost ($) | EPUBCheck `v0 → C1` | Rust `validate` (`U` & `K`) `v0 → C1` | `Core/90` `v0 → C1` | Footnote Outcome & Detailed Observation |
|---|---:|---:|---|---|---:|---|
| `d4_fn_dev_04` | 2 (`1`/`1`) | $0.0016 | **FAIL (`1` `RSC-012`) → PASS (`0`)** | **2E/0W → 0E/0W** | `74.69 → 74.53` (`-0.16`) | Page 2 still routed `NativeFast` (Note 2 flattened to `<p>`). C1 safely downgraded dangling `#fn-p0001_fn_2` to `<sup class="noteref-unresolved">2</sup>`, eliminating `RSC-012`. `noteref_bijection` honestly remains FAIL. |
| `d4_fn_dev_05` | 4 (`3`/`1`) | $0.0041 | **FAIL (`4` `RSC-012`) → PASS (`0`)** | **8E/0W → 0E/0W** | `80.24 → 80.14` (`-0.10`) | Ch 1–3 split across `ch-001..003.xhtml`; Page 4 (`Endnotes`) still routed `NativeFast`, collapsing `[1]..[4]` into one `<p>`. With 0 `FootnoteDef` targets in `ch-004.xhtml`, C1 safely downgraded all 4 refs to `<sup class="noteref-unresolved">1..4</sup>`, eliminating all 4 `RSC-012` occurrences. `noteref_bijection` honestly remains FAIL. |
| `d4_comp_dev_04` | 1 (`1`/`0`) | $0.0022 | PASS (`0`) → PASS (`0`) | **0E/1W (`LINK-004`) → 0E/0W** | `87.22 → 83.55` (`-3.67`) | **Major semantic wins:** `‡` now properly links to `#fn-p0001_fn_2` (`noteref_bijection`: FAIL→**PASS**, `Assert`: `0/3 → 1/3`), Python `else:` restored from 12 → **8 spaces** (`100%` indent survival!), Katakana typo `インドント` → **`インデント`**, per-kanji `<ruby>` preserved. `Core/90` `-3.67` reflects VLM formatting drift only (`Listing 1` emitted as `<p>` instead of `<h2>`, inline math emitted as `\alpha_i + \beta^2 = \sqrt{x}` instead of `α_i + β^2 = \sqrt{x}`). |

**Total Live 3 `unspine eval`:**
- `v0_live3`: `Core/90 = 80.72`, `Comp/100 = 86.32` (`M1=0.885`, `CER=0.121`, `CritTok=0.861`, `M2=0.880`, `M3=0.784`, `M4=1.000`, `M5=1.000`, `M6=0.560`, `Assert=0/3`)
- `c1_live3`: `Core/90 = 79.41`, `Comp/100 = 89.41` (`M1=0.855`, `CER=0.158`, `CritTok=0.836`, `M2=0.880`, `M3=0.757`, `M4=1.000`, `M5=1.000`, `M6=1.000`, `Assert=1/3`)
- `v0` vs `C1` paired bootstrap (`Core/90`, 10,000 resamples): `Δ = -1.31` (95% CI `[-3.67, -0.10]`, W-T-L `0-2-1`).

---

## 3. Offline 40 Forensic Breakdown (`v0 -> Cycle 1`)

### 3.1 `U+2010` (`‐`) Hyphen Removal — `33 → 16` (`10 → 5` docs)

- **Cleared to `0` (5 docs):** `d4_fn_dev_01` (`2→0`), `d4_fn_dev_05` (`2→0`), `d4_comp_dev_01` (`3→0`), `d4_comp_dev_08` (`1→0`), `d4_comp_dev_12` (`3→0`). All clean end-of-line prose wraps (`in‐side`, `ref‐erence`, `colli‐sions`) are now stripped cleanly.
- **Remaining `16` occurrences (5 docs):** `d4_mc_dev_03` (`9→9`, 3-col horizontal merge like `lauses,bound‐base‐`), `d4_mc_dev_01` (`6→3`, 2-col merge), `d4_fn_dev_03` (`3→2`), `d4_mc_dev_04` (`2→1`, `cross-ref‐destroys`), `d4_fn_dev_04` (`2→1`). These sit mid-line inside horizontally merged multi-column lines, so line-boundary `join_lines` never sees them at EOL.

### 3.2 Why `M1 Text` Dropped `0.666 → 0.579` While `M3 Struct` Jumped `0.353 → 0.446`

- **Positive improvement (`+0.093` on `M3 Struct`, `+0.046` on `M5 Fig`):** False `<h3>` promotions on code/equation lines dropped sharply across `code_syntax`, `math_latex`, and `compound_overlap` (`17/40` docs scored higher in C1, e.g. `d4_comp_dev_12` `+8.35`, `d4_comp_dev_01` `+6.58`, `d4_comp_dev_11` `+4.71`, `d4_fn_dev_06` `+4.43`, `d4_comp_dev_03` `+4.28`).
- **Root cause of `M1 Text` drop (`-0.087`, `CER` `0.420 → 0.483`):** Cycle 1 tightened `NativeFast`'s span exclusion inside cropped `tbl_*` boxes (removing duplicate garbled text underneath PNG crops). However, `NativeFast` still misclassifies bordered **code listings** and **equation boxes** as `tbl_*` raster PNGs (`alt="Table from page 1"`):
  - `d4_code_dev_01`: `body_len 2669 → 1456` (`-45%`)
  - `d4_code_dev_03`: `body_len 1873 → 1208` (`-35%` — entire HTML listing now exists **only as a PNG**; zero searchable code text!)
  - `d4_math_dev_08`: `body_len 2592 → 1772` (`-32%` — `"Equation (1)..(5) defines the estimator..."` prose lines near/inside the padded `tbl_*` boxes were also stripped!)
- **Net paired bootstrap (`Core/90`, 40 docs, 10,000 resamples):** `v0 = 47.44` vs `C1 = 46.68`, `Δ = -0.76`, 95% CI `[-2.47, +0.79]`, **W-T-L = `17-8-15` (C1 wins 17, ties 8, v0 wins 15) — Statistically Tied (동급)**.

---

## 4. Remaining Cycle 2 Priorities Surfaced by Verification

1. **Force VLM routing for continuation/endnotes pages (`pipeline.rs`):** `d4_fn_dev_04` p2 and `d4_fn_dev_05` p4 (`Endnotes`) still fell into `NativeFast`, leaving `FootnoteDef`s as plain `<p>` text so `render.rs` had to downgrade `NoteRef`s to `<sup class="noteref-unresolved">` instead of emitting live cross-chapter `ch-004.xhtml#fn-...` links.
2. **Stop `NativeFast` from dropping text inside misclassified code/equation `tbl_*` boxes (`pipeline.rs`):** Either detect monospace code blocks / equation rows before visual-box cropping, or avoid stripping high-trust native text inside non-table boxes (would recover the entire `-0.087` `M1 Text` drop while keeping the `+0.093` `M3 Struct` gain!).
3. **Offline multi-column XY-cut & single-page H/F suppression:** Remaining `16` `U+2010` artifacts, `col_before`, and `18/40` single-page header/footer leaks all remain unchanged.
4. **Live math rendering (`math-fallback`):** Raw LaTeX without `eq-img` fallback and dropped `Equation.label` `(1)..(5)` remain open (outside the 3-doc footnote rerun).
