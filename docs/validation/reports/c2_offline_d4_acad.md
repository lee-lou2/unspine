# Cycle 2 Offline Verification Report — Layer D-4 (`d4_acad` `40 dev` + `20 held-out test`)

> **Track:** `"track": "controlled_experiment"`  
> **Binary:** `./target/release/unspine` at commit **`2cad6b3`**  
> **Mode:** Offline replay ONLY (`--replay --decisions none --profile universal`); **zero live VLM calls** (staggered wave follows after W4/W5); **zero `crates/` edits**.  
> **Raw Artifacts:** `bench/campaign/raw/d4_acad_c2_dev/` (40 `dev`), `bench/campaign/raw/d4_acad_c2_test/` (20 held-out `test`)  
> **Apples-to-apples scoring:** All 3 `dev` cohorts (`v0_dev`, `c1_dev`, `c2_dev`) and `c2_test` were scored with the **exact same Cycle 2 `unspine eval`** binary (10,000 paired bootstrap resamples) + **W3C EPUBCheck 5.4.0**. *(Note: `c2_test` was staged under `--split d4-test` in scratch so no synthetic lockfile was written to `corpus/`.)*

---

## 1. Headline `v0 → C1 → C2` Trajectory (`"track": "controlled_experiment"`)

### 1.1 Official `unspine eval` Comparison

| Cohort | Docs | EPUBCheck 5.4.0 | `M1 Text` | `CER` | `CritTok` | `M2 Order` | `M3 Struct` | `M4 Table` | `M5 Fig` | `M6 EPUB` | **`Core/90`** | **`Comp/100`** | `Assert` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0_dev`** | 40/40 | 40/40 | `0.666` | `0.420` | `0.690` | `0.454` | `0.353` | `0.725` | `0.343` | `1.000` | **`47.44`** | **`57.44`** | `24/40` |
| **`c1_dev`** | 40/40 | 40/40 | `0.579` | `0.483` | `0.655` | `0.424` | `0.446`* | `0.725` | `0.389` | `1.000` | **`46.68`** | **`56.68`** | `24/40` |
| **`c2_dev`** | 40/40 | **40/40** | **`0.659`** | **`0.440`** | **`0.697`** | `0.445` | `0.354` | `0.725` | `0.350` | **`1.000`** | **`47.18`** | **`57.18`** | `24/40` |
| **`c2_test` (held-out)** | 20/20 | **20/20** | `0.649` | `0.473` | `0.710` | `0.403` | `0.352` | `0.750` | `0.351` | **`1.000`** | **`46.46`** | **`56.46`** | `12/20` |

`*` `c1_dev` `M3 Struct = 0.446` was inflated because C1 dropped entire bordered code/equation boxes (removing the misclassified `<h3>` lines along with their text). All `Assert` misses (`16/40` `dev`, `8/20` `test`) are footnote-bearing docs honestly failing non-vacuous `noteref_bijection` in offline `NativeFast` mode.

**Paired Bootstrap 95% CI (`Core/90`, 40 matched `dev` docs, 10,000 resamples):**
- **`v0_dev` vs `c2_dev`:** `Δ = +0.25`, 95% CI **`[-0.84, +1.51]`**, `W-T-L = 5-30-5` → **Statistically Tied (동급)**
- **`v0_dev` vs `c1_dev`:** `Δ = +0.76`, 95% CI **`[-0.81, +2.51]`**, `W-T-L = 15-8-17` → **Statistically Tied (동급)**
- **Net `C1 → C2` recovery:** `Core/90 +0.50`, `M1 Text +0.080` (`0.579 → 0.659`), `CER -0.043` (`0.483 → 0.440`), `CritTok +0.042` (`0.655 → 0.697`, highest across all runs). Biggest `v0 → C2` per-doc gains: `d4_comp_dev_12` (`+9.66`), `d4_comp_dev_01` (`+8.73`), `d4_mc_dev_08` (`+3.12`), `d4_code_dev_05` (`+1.88`).

**Per-language `Core/90` (`c2_dev` vs `v0_dev` / `c2_test`):**
- `en`: `50.28` (`v0`: `50.02`, 23 docs) | `test`: `47.15` (7 docs)
- `ko`: `49.78` (`v0`: `51.29`, 7 docs) | `test`: `49.93` (5 docs)
- `ja`: `39.48` (`v0`: `39.70`, 5 docs) | `test`: `45.05` (4 docs)
- `zh-Hans`: `37.01` (`v0`: `37.89`, 5 docs) | `test`: `42.30` (4 docs)

### 1.2 Targeted Cycle 2 Feature Verification (`dev` 40 + `test` 20)

| Feature Metric | `v0_dev` (40) | `c1_dev` (40) | **`c2_dev` (40)** | **`c2_test` (20)** | Status |
|---|---:|---:|---:|---:|---|
| **EPUBCheck 5.4.0 Pass** | 40/40 | 40/40 | **40/40** | **20/20** | **PASS (60/60)** |
| **Total XHTML `body_len` (B)** | `93,204` | `72,211` (`-22.5%`) | **`96,040`** (`+3.0%` vs `v0`) | `45,887` | **Figure-only containment 100% RECOVERED** |
| **Equation text `(1)..(5)` hits** | `45/45` | `23/45` | **`45/45`** | **`22/22`** | **100% RECOVERED** |
| **`<span class="eq-label">` emitted** | `0` | `0` | `0` | `0` | Offline `NativeFast` emits no `Block::Equation` (verify in live wave!) |
| **`present` assertions** | `94/105` | `46/105` | **`87/105`** | `41/50` | Recovered from C1 drop (`+41`) |
| **False `<h3>` headings (GT `h3 = 0`)** | `231` | `54`* | **`177`** (`-23.4%` vs `v0`) | `74` | **Char-weighted `body_pt` improved** |
| **2-col XY-cut `col_before`** | `3/27` | `1/27` | **`3/27`** | `1/14` | **NOT triggered on D-4 (see §3)** |
| **Reading Order `τ_recalled` (`τ_matched`)** | `0.554 (0.942)` | `0.476 (0.884)` | `0.547 (0.937)` | `0.537 (0.935)` | Flat offline |
| **`U+2010` (`‐`) mid-word hyphens** | `33` (`10` docs) | `16` (`5` docs) | `18` (`6` docs) | `3` (`1` doc) | Still blocked by horizontal cross-col merges |
| **Header / Footer leaked docs** | `18 / 18` | `18 / 18` | `18 / 18` | `8 / 8` | Unchanged on 1-page PDFs |
| **`<pre>` / `<table>` / `<a noteref>`** | `0 / 0 / 0` | `0 / 0 / 0` | `0 / 0 / 0` | `0 / 0 / 0` | Offline `NativeFast` emits prose/PNG only |
| **Duplicate XML IDs** | `0` | `0` | **`0`** | **`0`** | Clean |

---

## 2. Focus-Doc Recovery Proof (Figure-Only Containment + Char-Weighted `body_pt`)

| `doc_id` | `body_len` (`v0 → C1 → C2`) | False `<h3>` (`v0 → C1 → C2`) | `eq_txt` (`v0 → C1 → C2`) | `col_before` | `U+2010` |
|---|---:|---:|---:|---:|---:|
| `d4_code_dev_01` | `2669 → 1456 → 2769` | `21 → 0* → 18` | `—` | `—` | `0→0→0` |
| `d4_code_dev_03` | `1873 → 1208 → 1859` | `7 → 0* → 2` | `—` | `—` | `0→0→0` |
| `d4_math_dev_03` | `1970 → 1805 → 1970` | `3 → 0* → 2` | `3 → 3 → 3` | `—` | `0→0→0` |
| `d4_math_dev_08` | `2592 → 1772 → 2592` | `1 → 0* → 0` | `5 → 2 → 5` | `—` | `0→0→0` |
| `d4_mc_dev_01` | `2975 → 2786 → 2984` | `4 → 1 → 2` | `—` | `0/2 → 0/2 → 0/2` | `6→3→3` |
| `d4_mc_dev_03` | `1891 → 1891 → 1891` | `0 → 0 → 0` | `—` | `0/2 → 0/2 → 0/2` | `9→9→9` |
| `d4_fn_dev_01` | `2774 → 2772 → 2772` | `4 → 4 → 4` | `—` | `—` | `2→0→0` |

Inspection of `d4_code_dev_03` confirms the full HTML listing (`<!-- safety comment -->`, `<script type="text/javascript">`, `&lt;&amp;&gt;`) is searchable text again in `C2`, and `d4_math_dev_08` recovered all `"Equation (1)..(5)"` prose and symbols (note a standalone `<h2>∞</h2>` still triggered heading promotion).

---

## 3. Root Cause: Why 2-Column XY-Cut Stayed at `col_before = 3/27` (`pipeline.rs`)

Direct inspection of `d4_mc_dev_01.pdf` (`unspine inspect --json` + `pdftotext -bbox-layout`) exposed **two exact blockers** in `crates/unspine-app/src/pipeline.rs`:

1. **Page 1 skipped `order_lines_two_column` completely:** `unspine inspect` returned `likely_two_column = false` on page 1, so `pipeline.rs:3838` (`if signals.likely_two_column { order_lines_two_column(...) }`) never executed. Even if invoked, 4 centered `width <= 0.55` lines cross `x = 0.50` — running header `(0.390, 0.610)`, chart title `(0.421, 0.581)`, centered caption `(0.325, 0.676)`, and running footer `(0.428, 0.572)` — giving `min_cov = 4 >= 2`.
2. **Page 2 ran `order_lines_two_column` *before* stripping H/F bands, so centered H/F vetoed XY-cut:** Page 2 returned `likely_two_column = true`, yet `detect_two_column_gutter` (`pipeline.rs:4266-4298`) received the raw page spans including running header `(0.390, 0.610)` and running footer `(0.428, 0.572)`. Those two lines alone produced `min_cov = 2 >= 2` at `pipeline.rs:4296`, returning `None` and falling back to horizontal row merging (`3. Continuation & Discussion Documententific proselayoutwhen...`).

**Recommended Cycle 3 fix (3 lines):** Filter out header/footer bands (`top < HEADER_BAND_MAX_TOP || bottom > FOOTER_BAND_MIN_BOTTOM`) and figure-box spans *before* probing `detect_two_column_gutter`, and switch `min_cov < 2` to a small relative coverage ratio (e.g., allowing centered captions without vetoing 20+ clean two-column body lines).

---

## 4. Held-Out `test` Split (20 Docs) Category Breakdown (`c2_test`)

| Category (`controlled_experiment`) | `n` | EPUBCheck | `τ_recalled` (`τ_matched`) | `col_before` | `present` | `h3` (GT=0) | `u2010` | `hf` (hdr, ftr) | `eq_txt` | `body_len` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `code_syntax` | 3 | 3/3 | `0.794 (0.921)` | `0/0` | `14/16` | `21` | `0` | `(3, 3)` | `0/0` | `8,106` |
| `compound_overlap` | 6 | 6/6 | `0.411 (0.946)` | `1/7` | `10/15` | `36` | `0` | `(1, 1)` | `8/8` | `17,749` |
| `footnotes_endnotes` | 3 | 3/3 | `0.636 (0.952)` | `0/0` | `0/0` | `1` | `0` | `(1, 1)` | `0/0` | `4,790` |
| `math_latex` | 4 | 4/4 | `0.571 (0.950)` | `0/0` | `16/18` | `12` | `0` | `(2, 2)` | `14/14` | `7,704` |
| `multicolumn` | 4 | 4/4 | `0.428 (0.899)` | `0/7` | `1/1` | `4` | `3` | `(1, 1)` | `0/0` | `7,538` |
| **Total (`c2_test`)** | **20** | **20/20** | **`0.537 (0.935)`** | **`1/14`** | **`41/50`** | **`74`** | **`3`** | **`(8, 8)`** | **`22/22`** | **`45,887`** |

Held-out `test` generalizes identically to `dev` (`Core/90 = 46.46` vs `47.18`, `EPUBCheck = 20/20`, `0` duplicate IDs, `eq_txt = 22/22`).

---

## 5. Pending Live VLM Wave

- Deferred per staggered-wave instruction until after W4/W5 complete.
- Priority live checks for the upcoming wave: `<span class="eq-label">` `(1)..(5)` emission on `d4_math_dev_03`/`05`/`08`, cross-chapter endnote links on `d4_fn_dev_05` (`ch-004.xhtml#fn-...`) + `d4_fn_dev_04` continuation routing, and `d4_comp_dev_04` code indentation + `‡` footnote bijection.
