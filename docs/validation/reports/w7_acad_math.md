# W7 (`val-acad-math`) — Layer D-4 Controlled Parametric Academic / Math / Code / Footnotes Report

> **Track:** `"track": "controlled_experiment"` (all 60 synthetic documents, all tables, and all evaluation tables below)  
> **Generator:** [`corpus/campaign/gen_d4_acad_math.py`](../../../corpus/campaign/gen_d4_acad_math.py) (deterministic seed `20261219`, Playwright Chromium + STIX Two Math/Text + CJK system fonts)  
> **Dataset:** `corpus/campaign/data/layer_d/d4_acad/` (gitignored: **40 `dev`** evaluated, **20 `test`** held out untouched)  
> **Raw Artifacts:** `bench/campaign/raw/d4_acad/` (gitignored)  
> **Rust Engine Under Test:** `./target/release/unspine` (no Rust files edited during this wave)  
> **Validator:** W3C EPUBCheck **5.4.0** + `unspine validate` (7-layer Rust validator) + `unspine eval`

---

## 1. Executive Summary

- **Suite size:** **60** original synthetic PDFs (**40 `dev`**, **20 `test`**), **58 / 60** containing **3+ overlapping academic/technical faults** (range `2–10`, min-2 docs are `d4_mc_dev_04` and `d4_fn_dev_03`). Languages: `en` (24), `ko` (12), `ja` (9), `zh-Hans` (9), `mixed` (6).
- **Offline mode (`--replay --decisions none`, all 40 `dev` docs, `$0.0000`):**
  - `universal`: **40/40 exit 0**, **EPUBCheck 5.4.0: 40/40 PASS (0 errors, 0 warnings)**, `unspine eval` **Core/90 = 47.17 / Comp/100 = 57.17** (`M1=0.657`, `CER=0.420`, `CritTok_F1=0.658`, `M2=0.454`, `M3=0.353`, `M4=0.725` [0/11 real `<table>` elements], `M5=0.343`, `M6=1.000`).
  - `kindle_friendly`: **40/40 exit 0**, **EPUBCheck 5.4.0: 40/40 PASS (0 errors, 0 warnings)**, identical extraction scores (`Core/90 = 47.17 / Comp/100 = 57.17`); stylesheet diff is **-209 bytes** (`prefers-color-scheme` dark-mode CSS omitted for Kindle). Zero `KINDLE-001` (`<menclose>`) emitted.
  - **Academic structural reality offline:** `col_before` = **3/27 (11.1%)**, `ro_tau_recalled` = **0.554** (`matched` = `0.942`, `recall` = `0.594`), `footnote bijection` = **0/16**, `<pre><code>` blocks = **0/13** (`indent survival` = **0.0%**), `tables` = **0/11**, single/multi-page `running header leaks` = **18/40 (45.0%)**, code line-number gutter leaked into body prose = **7/13**.
- **Live VLM mode (`UNSPINE_VISION_CONCURRENCY=1`, 12 complex `dev` docs, `$0.0309` total):**
  - **EPUBCheck 5.4.0: 10/12 PASS (83.3%)** — **2 real failures**, both **`RSC-012`** (5 total broken fragment occurrences: `d4_fn_dev_04` = 1, `d4_fn_dev_05` = 4; note EPUBCheck `--json` collapses identical IDs into `nError: 1` with multiple `locations`).
  - **Rust 7-layer validator (`universal` and `kindle_friendly`):** accurately caught both failures (`d4_fn_dev_04`: 2 errors `LINK-003`/`LINK-004`; `d4_fn_dev_05`: 8 errors `4× LINK-003` + `4× LINK-004`), plus **1 semantic warning** (`d4_comp_dev_04`: `LINK-004` unreferenced `#fn-p0001_fn_2`).
  - **Matched 12-doc `unspine eval` (10,000 paired bootstrap resamples):**
    - `live_universal_12`: **Core/90 = 81.15 / Comp/100 = 90.05** (`M1=0.880`, `CER=0.093`, `CritTok=0.807`, `M2=0.831`, `M3=0.913`, `M4=0.995`, `M5=0.933`, `M6=0.890`, `Assert=9/12`).
    - `offline_universal_12`: **Core/90 = 55.04 / Comp/100 = 65.04** (`M1=0.723`, `CER=0.303`, `CritTok=0.691`, `M2=0.543`, `M3=0.424`, `M4=0.917`, `M5=0.381`, `M6=1.000`, `Assert=12/12` — note vacuous `noteref_bijection` pass; see **F-10**).
    - **Gain:** **Δ Core/90 = +26.11**, 95% CI **`[+18.03, +33.91]`**, **12–0–0** (Statistically Higher).
  - **Academic metrics live (12 docs):** `col_before` = **6/6 (100%)**, `ro_tau_matched` = **1.000**, `ro_tau_recalled` = **0.781**, `present` assertions = **26/26 (100%)**, `running header leaks` = **0/12**, `footnote bijection` = **3/6** (text rate `1.000`), `code <pre>` = **3/3**, `code indent survival` = **0.933** (`d4_comp_dev_04` shifted `else:` 4 spaces right — silent Python bug!), `code gutter pollution` = **0/3**, `angle-bracket survival` = **4/4**, `tables` = **1/1**, `eq_img` = **0**, raw LaTeX `<span class="math-fallback">` = **21/21** equations (no rendered MathML/SVG/PNG, all equation labels `(1)..(5)` dropped!).

---

## 2. Suite Composition (`"track": "controlled_experiment"`)

| Category | `dev` | `test` (held out) | Total | Key Hazards Covered |
|---|---:|---:|---:|---|
| `multicolumn` | 8 | 4 | 12 | 2-col academic paper + spanning abstract/figure/table + column-bottom footnotes, 3-col newsletter/reference sheet, asymmetric left/right margin sidebar |
| `math_latex` | 8 | 4 | 12 | Inline MathML (`α_i + β² = √x`), numbered display Eq. (1)–(5), matrices, fractions, integrals/sums, Kindle-unsafe `<menclose>` (box / updiagonalstrike), KO/JA/ZH prose + EN variables |
| `code_syntax` | 6 | 3 | 9 | Python, Rust (`Vec<Option<&'a T>>`, turbofish), SQL (`p_value < 0.001`, `<>`), JSON escapes, HTML (`<script>`, `<!-- comment -->`, `&lt;&amp;&gt;`), line-number gutters, callout boxes |
| `footnotes_endnotes` | 6 | 3 | 9 | Per-page resetting numeric/paren `1`,`2`, symbolic `†`/`‡`/`§`, cross-page split footnote, 4-page endnotes chapter |
| `compound_overlap` | 12 | 6 | 18 | 4–10 simultaneous hazards: 2-col + sub-fig `(a)/(b)` or `(a)/(b)/(c)` + MathML + resetting footnotes; textbook sidebar + Rust/HTML + cross-page paragraph; KO/EN ML paper + `p < 0.001` table + SVG + multi-page bibliography; JA 3-col + ruby + code gutter + `†`/`‡`; ZH 2-col SQL/JSON + matrix + `<menclose>` + endnotes |
| **Total** | **40** | **20** | **60** | **58/60 docs with ≥ 3 overlapping faults; 11 `<menclose>`, 19 angle-bracket code, 16 gutter-numbered** |

*Note on rendering:* Chromium `math[display="block"]` stretches `<mfrac>` across container width; `gen_d4_acad_math.py` uses `<math displaystyle="true">` with STIX Two Math so PDFs render with publication-grade typography (visually verified on PNG renders before evaluation). Every `tables[i]` object and doc metadata entry carries `"track": "controlled_experiment"`.

---

## 3. Evaluation Breakdown Tables (`"track": "controlled_experiment"`)

### Table A — Offline `universal` vs `kindle_friendly` (All 40 `dev` Docs, `$0.0000`)

Both profiles yielded **identical** extraction metrics and **40/40 EPUBCheck 5.4.0 PASS** (0 errors, 0 warnings, 0 duplicate IDs). Only `OEBPS/styles/unspine.css` differed (6,682 B vs 6,473 B, `DARK_MEDIA_CSS` removed in `kindle_friendly`).

| Category (`controlled_experiment`) | `n` | EPUBCheck (`U` / `K`) | `τ_recalled` (`τ_matched`) | `col_before` | `hf_leaked` docs | `fn_bij` (`fn_text`) | `<pre>` / `indent` | `angle` | `tbl` | `eq_img` / `math_fb` / `menclose` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `code_syntax` | 6 | 6/6 / 6/6 | 0.812 (0.971) | — | **6/6** | — | 0/6 / 0.000 | 13/13 | — | — |
| `compound_overlap` | 12 | 12/12 / 12/12 | 0.440 (0.935) | 2/13 | 2/12 | 0/6 (0.71) | 0/7 / 0.000 | 17/18 | 0/6 | 0 / 0 / 0 |
| `footnotes_endnotes` | 6 | 6/6 / 6/6 | 0.739 (0.958) | — | 1/6 | 0/6 (0.69) | — | — | — | — |
| `math_latex` | 8 | 8/8 / 8/8 | 0.576 (0.962) | — | **6/8** | — | — | — | — | 0 / 0 / 0 |
| `multicolumn` | 8 | 8/8 / 8/8 | 0.373 (0.896) | **1/14** | 3/8 | 0/4 (0.79) | — | — | 0/5 | — |
| **Overall (`dev` offline)** | **40** | **40/40 / 40/40** | **0.554 (0.942)** | **3/27** | **18/40** | **0/16 (0.725)** | **0/13 / 0.000** | **30/31** | **0/11** | **0 / 0 / 0** |

`unspine eval` overall (40 `dev` docs): `Core/90 = 47.17`, `Comp/100 = 57.17` (`en`: 49.83 [23], `ko`: 51.05 [7], `ja`: 39.47 [5], `zh-Hans`: 37.22 [5]).

### Table B — Live VLM `universal` (12 Complex `dev` Docs, `UNSPINE_VISION_CONCURRENCY=1`, `$0.0309`)

| Category (`controlled_experiment`) | `n` | EPUBCheck | `RSC-*` (grouped / total locs) | `τ_recalled` (`τ_matched`) | `col_before` | `hf_leaked` | `fn_bij` (`fn_text`) | `<pre>` / `indent` | `angle` | `tbl` | `eq_img` / `math_fb` / `menclose` | Cost ($) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `code_syntax` | 2 | 2/2 | 0 | 0.775 (1.000) | — | 0/2 | — | 2/2 / **1.000** | 4/4 | — | — | $0.0033 |
| `compound_overlap` | 3 | 3/3 | 0 | 0.691 (1.000) | **4/4** | 0/3 | **1/2** (1.00) | 1/1 / **0.800** | — | 1/1 | 0 / 7 / 0 | $0.0084 |
| `footnotes_endnotes` | 3 | **1/3** | `RSC-012`: **2 / 5** | 0.933 (1.000) | — | 0/3 | **1/3** (1.00) | — | — | — | — | $0.0103 |
| `math_latex` | 3 | 3/3 | 0 | 0.650 (1.000) | — | 0/3 | — | — | — | — | 0 / 14 / 0 | $0.0056 |
| `multicolumn` | 1 | 1/1 | 0 | 1.000 (1.000) | **2/2** | 0/1 | 1/1 (1.00) | — | — | — | — | $0.0032 |
| **Overall (12 live)** | **12** | **10/12** | **`RSC-012`: 2 / 5** | **0.781 (1.000)** | **6/6** | **0/12** | **3/6 (1.000)** | **3/3 / 0.933** | **4/4** | **1/1** | **0 / 21 / 0** | **$0.0309** |

*Why `τ_recalled` < 1.000 on `math_latex` (0.650) and `compound_overlap` (0.691) despite `τ_matched = 1.000`:* (1) `render_equation` wraps raw LaTeX inside `<div><span class="math-fallback">` rather than `<math>` or `<p>`, so block extraction skips display equations; (2) `d4_comp_dev_03` page 2 (`References`) routed to `NativeFast`, collapsing `[1]..[12]` into one `<p>`.

#### Per-Doc Live VLM Ledger (12 Docs, `"track": "controlled_experiment"`)

| `doc_id` | Cat | Lang | Pages (`vlm`/`nat`) | Cost | EPUBCheck | Rust `validate` (`U` & `K`) | Key Observation |
|---|---|---|---:|---:|---|---|---|
| `d4_mc_dev_01` | `multicolumn` | `en` | 2 (`2`/`0`) | $0.0032 | PASS | Valid (0E/0W) | Exact 2-col order & chart crop; duplicate `<sup>1</sup><a ...>1)</a>` |
| `d4_math_dev_03` | `math_latex` | `en` | 1 (`1`/`0`) | $0.0017 | PASS | Valid (0E/0W) | Raw LaTeX fallback ×5; `\sqrt{n}` → `\sqrt{\pi}`; Eq. labels dropped |
| `d4_math_dev_05` | `math_latex` | `ko` | 1 (`1`/`0`) | $0.0019 | PASS | Valid (0E/0W) | KO prose exact; raw LaTeX fallback ×4; Eq. labels dropped |
| `d4_math_dev_08` | `math_latex` | `en` | 1 (`1`/`0`) | $0.0020 | PASS | Valid (0E/0W) | 2-col Eq. (1)–(5) exact order; raw LaTeX fallback ×7; labels dropped |
| `d4_code_dev_02` | `code_syntax` | `en` | 1 (`1`/`0`) | $0.0018 | PASS | Valid (0E/0W) | Rust generics + turbofish + indent 100%; callout clean |
| `d4_code_dev_03` | `code_syntax` | `en` | 1 (`1`/`0`) | $0.0015 | PASS | Valid (0E/0W) | HTML `<script>`, `<!-- comment -->`, `&lt;&amp;&gt;`, indent 100% |
| `d4_fn_dev_01` | `footnotes_endnotes` | `en` | 3 (`3`/`0`) | $0.0046 | PASS | Valid (0E/0W) | All 6 resetting notes namespaced (`p0001..p0003`); `aria-label="3 / 3"` |
| `d4_fn_dev_04` | `footnotes_endnotes` | `en` | 2 (`1`/`1`) | $0.0014 | **FAIL (`RSC-012` ×1)** | **Invalid (2E/0W)** | Page 2 routed `NativeFast`; `#fn-p0001_fn_2` dangling |
| `d4_fn_dev_05` | `footnotes_endnotes` | `en` | 4 (`3`/`1`) | $0.0043 | **FAIL (`RSC-012` ×4)** | **Invalid (8E/0W)** | Ch 1–3 split across XHTML files; Page 4 `Endnotes` went `NativeFast` |
| `d4_comp_dev_01` | `compound_overlap` | `en` | 2 (`2`/`0`) | $0.0037 | PASS | Valid (0E/0W) | Dual `(a)/(b)` figs cropped; reset notes clean; caption fused + `single-channel` typo |
| `d4_comp_dev_03` | `compound_overlap` | `mixed` | 2 (`1`/`1`) | $0.0022 | PASS | Valid (0E/0W) | Table `rowspan="2"` header `"Model"` dropped; p2 `[1]..[12]` collapsed |
| `d4_comp_dev_04` | `compound_overlap` | `ja` | 1 (`1`/`0`) | $0.0025 | PASS | Valid (0E/**1W `LINK-004`**) | Ruby & 3-col spotless; **`else:` indented +4 spaces**; `‡` linked to `fn_1` |

### Table C — Matched 12-Doc `unspine eval` Comparison (`"track": "controlled_experiment"`)

| Tool | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | Comp/100 | Assert |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `live_universal_12` | 12/12 | **0.880** | **0.093** | **0.807** | **0.831** | **0.913** | **0.995** | **0.933** | 0.890 | **81.15** | **90.05** | 9/12 |
| `offline_universal_12` | 12/12 | 0.723 | 0.303 | 0.691 | 0.543 | 0.424 | 0.917 | 0.381 | **1.000** | 55.04 | 65.04 | 12/12* |

`*` Vacuous pass on `noteref_bijection` (see **F-10**). Paired bootstrap (10,000 resamples): **Δ Core/90 = +26.11**, 95% CI `[+18.03, +33.91]`, W-T-L `12-0-0`.

*(Note: Live VLM runs stayed strictly within the 12-doc cap. Kindle-profile validation on live outputs was performed by running `unspine validate --profile kindle_friendly` across all 12 generated EPUBs — zero additional `KINDLE-*` errors or warnings occurred; offline `kindle_friendly` was run end-to-end across all 40 `dev` docs.)*

---

## 4. Open-Coding Failure Catalog

| ID | Severity | Mode | Concrete Evidence | Rust Root-Cause Pointer | Fix Direction |
|---|---|---|---|---|---|
| **F-01** | **P0 (EPUBCheck `RSC-012`)** | Hybrid VLM/NativeFast split breaks cross-page & endnote footnote bijection | `d4_fn_dev_04`: p1 VLM emitted `#fn-p0001_fn_2`, p2 NativeFast flattened Note 2 to `<p>` → `1 × RSC-012` (`LINK-003`/`LINK-004`). `d4_fn_dev_05`: p1–p3 VLM split into `ch-001..003.xhtml`, p4 `Endnotes` went NativeFast → **`4 × RSC-012`** (8 Rust validator errors). Tier-0 deferred them as `open_cross_page_refs` (`passed: true, score: 0.9`), and Tier-3 flagged them in `caveats`, yet packaging proceeded without escalation. | `crates/unspine-ai/src/vlm/schema.rs:891` (`namespace_note_id`), `crates/unspine-verify/src/tier0.rs:1032-1064`, `crates/unspine-app/src/pipeline.rs:4585` | Keep a running `open_cross_page_refs` set in `pipeline.rs`: when non-empty, force the next page / back-matter endnotes page onto VLM and emit cross-chapter `../text/ch-NNN.xhtml#fn-...` hrefs (or reconcile/strip dangling links before pack). |
| **F-02** | **P0 (Reader UX / Math)** | All display & inline equations emit raw LaTeX text, zero `eq-img`, and drop equation numbers `(1)..(5)` | Every live math doc (`d4_math_dev_03`/`05`/`08`, `d4_comp_dev_01`/`03`/`04`: **21/21** equations) rendered literal `<div class="equation"><span class="math-fallback">\hat{\mu}=\frac{1}{N}...</span></div>` with **0** `eq-img` PNGs and **0** labels `(1)..(5)`. `Decisions` proposed no `eq_*` bounding boxes, leaving `fallback_asset_id = None`. | `crates/unspine-core/src/ir.rs:246-251` (`Block::Equation` lacks `label`), `crates/unspine-ai/src/vlm/schema.rs:1069` (drops `label`), `crates/unspine-epub/src/render.rs:709-742` (`render_equation`) | Add `label: Option<String>` to `Block::Equation` and lower it; either guarantee `eq_*` crop fallback when `has_math=true` or render Kindle-safe SVG/PNG (never raw LaTeX `\boxed{...}` without visual fallback, and never `<menclose>`). |
| **F-03** | **P1 (Silent Semantic Bug)** | Live VLM shifted Python `else:` indentation +4 spaces (silent control-flow corruption) | `d4_comp_dev_04` `ch-001.xhtml`: `else:` jumped from 8 spaces (matching outer `if row['score']`) to **12 spaces** (binding to inner `if 'tag' in row`). Passed XML & EPUBCheck silently. Also `d4_math_dev_03` misread `\sqrt{n}` inside `<menclose>` box as `\sqrt{\pi}`, and `d4_comp_dev_04` read `インデント` → `インドント`, `d4_comp_dev_01` read `single-chapter` → `single-channel`. | `crates/unspine-ai/src/vlm/schema.rs:34` (prompt grounding; no native-anchor indent/code verifier), `crates/unspine-verify/src/tier0.rs` | Add deterministic whitespace-indent check comparing code block indent histogram vs PDF span `x`-coordinates when native text layer is trustworthy; escalate math symbol crops when inside boxed/low-contrast regions. |
| **F-04** | **P1 (Silent Semantic Bug)** | Duplicate symbolic footnote target masked by `alloc_id` deduplication | `d4_comp_dev_04`: both `†` and `‡` emitted `href="#fn-p0001_fn_1"`; `render.rs:944` renamed the second `ref-id` to `ref-fn-p0001_fn_1-2` so EPUBCheck passed with 0 errors while `‡` jumped to `†` and `fn-p0001_fn_2` sat orphaned (Rust `LINK-004` warning!). | `crates/unspine-epub/src/render.rs:940-953` (`alloc_id` hides double-mapping) | Warn/re-escalate in Tier-0 when two distinct `NoteRef` labels map to the same `note_id` while another `FootnoteDef` on the same page has zero incoming refs. |
| **F-05** | **P1 (Offline Multi-Col)** | `NativeFast` merges 2/3 columns horizontally line-by-line | `d4_mc_dev_01`: `<p>1. Left Column Analysis 2. Right Column Results When inline mathematics...</p>`. Across all 40 offline `dev` docs: `col_before` = **3/27 (11.1%)**, `multicolumn` `τ_recalled` = **0.373**. | `crates/unspine-app/src/pipeline.rs:3464-3700` (`build_native_fast_draft` sorts lines globally by `y`, no XY-cut / gutter detection) | Add simple vertical-gutter XY-cut column splitting in `build_native_fast_draft` before `group_spans_into_lines` (or route detected multi-column pages away from `NativeFast`). |
| **F-06** | **P1 (Offline Code/Math/Table)** | `NativeFast` drops `<pre><code>`, `<table>`, and `FootnoteDef` entirely; shaded code/equation boxes misclassified as `Table` PNGs | Offline `40` docs: `<pre>` = **0/13** (`indent` = **0.0%**), `<table>` = **0/11**, `FootnoteDef` = **0/16** (`fn_text` = `0.725`). In `d4_code_dev_03` and `d4_math_dev_03`, code and equation boxes became `<img alt="Table from page 1">` PNGs **plus** flattened garbled text underneath (`𝐿 ( 𝜃 ) = 𝜎 𝛥𝐸√ 𝑛 ≥ 𝜏 0 (1)`, `𝜇^ = 𝑁1 𝑖 ∑=1𝑁...`, `78 console.log(msg);`). **7/13** code docs leaked gutter line numbers into body text. | `crates/unspine-app/src/pipeline.rs:3464-3740` (`build_native_fast_draft` only emits `Heading`/`Paragraph`/cropped `Figure`) | Keep monospace indented blocks as `Block::CodeBlock`, exclude narrow numeric gutters via `x`-column check, and stop mislabeling `code`/`equation` borders as `alt="Table from page N"`. |
| **F-07** | **P2 (Offline Headings)** | Median `body_pt` skew promotes code lines, equation lines, and footnote-marked prose lines to `<h3>` | `d4_code_dev_03`: `<h3>2 &lt;section...&gt;</h3>`, `<h3>9 }</h3>`; `d4_fn_dev_01`: `<h3>note 1. 1</h3>`, `<h3>cites note 2. 2</h3>`; `d4_mc_dev_01`: `<h3>accessibility. 1 headers. 2</h3>`. Small code/footnote font pulls `body_pt` median down, making normal lines pass `ratio >= 1.18`. | `crates/unspine-app/src/pipeline.rs:3549-3558` (median `body_pt`), `:4202-4231` (`classify_heading_level`) | Compute `body_pt` as character-weighted mode rather than unweighted line median, and reject lines containing code punctuation/brackets or trailing superscript footnote digits. |
| **F-08** | **P2 (Offline Typography)** | Unicode hyphen `U+2010` (`‐`) left intact mid-word after `JoinDecision::StripHyphen` | `d4_fn_dev_01`: `in‐side`, `colli‐sions`; `d4_mc_dev_01`: `signifi‐cance`, `inden‐tation`. `cjk.rs:558` returns `StripHyphen` for `U+2010`, but `pipeline.rs:3689` trims only `['-', '\u{00AD}']`. | `crates/unspine-core/src/cjk.rs:558` vs `crates/unspine-app/src/pipeline.rs:3689` | Add `'\u{2010}'` to `trim_end_matches` at `pipeline.rs:3689`. |
| **F-09** | **P2 (Offline Headers)** | Single-page running headers leak 100% of the time in `NativeFast` | **18/40 (45.0%)** offline docs leaked running headers (`code_syntax`: **6/6**, `math_latex`: **6/8**), because `repeated_hf` requires cross-page repetition. | `crates/unspine-app/src/pipeline.rs:437`, `:3521-3527` (`repeated_hf.contains(&norm_key)`) | On 1-page PDFs, detect isolated small-font text in `top < 0.085` separated by whitespace/rule (or keep single-page margin heuristic conservative). |
| **F-10** | **P2 (Eval Blind Spot)** | `unspine-eval` `noteref_bijection` passes vacuously when `pred.footnotes` is empty | All **16** offline footnote docs emitted **0** `<a epub:type="noteref">` / `<aside>`, yet `unspine eval` reported `Assert = 40/40` (and `12/12` in the matched slice). | `crates/unspine-eval/src/metrics.rs:703-709` (`pred.footnotes.iter().all(...)` is `true` on empty slice!) | Require `pred.footnotes.len() >= gt.footnotes.len()` when `!gt.footnotes.is_empty()` (at least check non-empty when GT expects footnotes). |
| **F-11** | **P2 (Live Minor Defects)** | Duplicate `<sup>1</sup><a ...>1)</a>` marker, `aria-label="3 / 3"`, missing `rowspan="2"` header `"Model"`, fused sub-fig caption, collapsed bibliography | `d4_mc_dev_01`: `<sup>1</sup><a ...>1)</a>` (mimicked `"1)"` from `schema.rs` few-shot prompt); `d4_fn_dev_01`/`d4_comp_dev_01`: `aria-label="3 / 3"` / `"2 / 2"`; `d4_comp_dev_03`: `<th scope="col" rowspan="2"></th>` dropped `"Model"` + p2 NativeFast merged `[1]..[12]` into one `<p>`; `d4_comp_dev_01`: `(b) ConvergenceFigure 1. Spanning...`. | `crates/unspine-epub/src/render.rs:1088` (`strip_page_prefix` ignores ` / N`), `crates/unspine-ai/src/vlm/schema.rs:71` (few-shot `"1)"`), `crates/unspine-app/src/pipeline.rs:3464` | Strip trailing `\s*/\s*\d+` in `strip_page_prefix`; deduplicate `<sup>1</sup>` immediately preceding `<a class="noteref">`; add space/block break around sub-figure captions; route bibliography pages with `[N]` hanging indents cleanly. |
| **F-12** | **P3 (Reporting Caveat)** | `parse_epubcheck_output` reports `errors: 1` for `d4_fn_dev_05` even though 4 `RSC-012` locations fail | EPUBCheck 5.4.0 `--json -` emits 1 grouped message object with `nError: 1` and a 4-element `locations[]` array; plain-text CLI prints 4 `ERROR(RSC-012)` lines. Also `unspine doctor` reports EPUBCheck missing when `bench/.tools/epubcheck/epubcheck.jar` exists (while `run_epubcheck_cli` finds it). | `crates/unspine-epub/src/validate.rs:1697-1715` (`parse_epubcheck_output`) | Sum `max(1, msg.locations.len())` per error message (or note grouped vs occurrence counts explicitly) and align `doctor` lookup with `find_bench_epubcheck_jar`. |

---

## 5. Notable Wins

1. **Zero XML corruption from code angle brackets & comments:** Live `d4_code_dev_02` and `d4_code_dev_03` preserved `Vec<Option<&'a T>>`, turbofish `::<String, Vec<Option<i32>>>`, `<!-- safety comment: do not strip or parse -->`, `<script type="text/javascript">`, `&lt;&amp;&gt;`, and exact 2/4/6-space indentation with **0** gutter pollution and **0** EPUBCheck errors. Even offline `NativeFast` escaped **30/31** angle-bracket checks cleanly.
2. **Per-page resetting footnotes solved cleanly when all pages use VLM:** `d4_fn_dev_01` (3p, resetting `1`,`2`) and `d4_comp_dev_01` (2p, 2-col + resetting `1`,`2`) emitted unique page-namespaced IDs (`fn-p0001_fn_1`, `fn-p0002_fn_1`, `fn-p0003_fn_1`) with **0** duplicate IDs and **0** `RSC-012` errors.
3. **Kindle `<menclose>` safety held 100%:** Across 11 `<menclose>` source docs (all 80 offline + 3 live `<menclose>` docs), **0** `<menclose>` elements or `KINDLE-001` violations were emitted.
4. **Live multi-column & Japanese ruby excellence:** Live VLM achieved **6/6** `col_before` (100%), **0/12** running header leaks, **1.000** matched Kendall τ, clean dual sub-figure crops (`d4_comp_dev_01`), and exact `<ruby><rb>漢字</rb><rp>(</rp><rt>かんじ</rt><rp>)</rp></ruby>` preservation (`d4_comp_dev_04`).
5. **Rust 7-layer validator parity with W3C EPUBCheck:** Caught **100%** of EPUBCheck failures (`d4_fn_dev_04`, `d4_fn_dev_05`) *plus* surfaced the silent semantic orphan in `d4_comp_dev_04` (`LINK-004` warning) that EPUBCheck alone allowed through.

---

## 6. Reproducibility & Holdout Hygiene

- **Regenerate 60 PDFs (40 `dev` / 20 `test`):** `python3 corpus/campaign/gen_d4_acad_math.py`
- **Holdout status:** All **20 `test`** PDFs remain **unrun** and untouched for final regression verification after Rust fixes.
- **No secrets / internal domains:** Synthetic fixtures use only `.example` / `example.edu` / `doi.org/10.5555/...`; `.env` was loaded at runtime only for the 12 live VLM calls (`$0.0309`).
- **Artifacts written (exclusive scope only):**
  - `corpus/campaign/gen_d4_acad_math.py`
  - `docs/validation/reports/w7_acad_math.md`
  - Gitignored outputs: `corpus/campaign/data/layer_d/d4_acad/`, `bench/campaign/raw/d4_acad/`
