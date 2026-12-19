# Cycle 2 Follow-Up: Full-Book `pdf-craft 2.7.1` & Cycle 2 (`2cad6b3`) Position-Swapped Blind A/B

## 1. Scope & Guardrails

- **Calibrated Rubric Axes ONLY (4/6)**: `text_completeness`, `reading_order`, `tables_figures`, `reading_experience`. Excluded per W10 calibration gate: `structure_headings` (ρ=0.441 < 0.50) and `toc_navigation` (κ=0.226 < 0.40). Book TOC trees were stripped from all packets so judges scored solely on the 4 calibrated axes.
- **Judge Panel (2 Distinct Model Families)**:
  - **Family 1 (Meta API Judge)**: `muse-wonder-full-1.0` (separate from transcription `muse-ember-1.1` & verifier `d1.3-ultra`), dynamic prefix from `UNSPINE_VISION_MODEL`, `concurrency=1`, `>= 7.6s` interval (`<= 7.9 RPM`), `429` backoff `30s->60s->120s`. Executed `16 + 8 = 24` calls with **0 errors and 0 HTTP 429s**.
  - **Family 2 (Gemini Helium Direct Visual Judge)**: Direct inspection of rendered PDF page JPEGs + anonymized Order-1 / Order-2 packets (`8 + 4 = 12` pairs × 2 orders = 24 inspections).
- **Methodological Disclosures**:
  1. **Same-family bias (Family 1)** and **single-session cross-turn memory caveat (Family 2)** remain as disclosed in `w10_judge_calibration.md`.
  2. **Part (B) 1-Page Slice Caveat**: Cycle 2 (`2cad6b3`) converted 1-page PDF slices (`pdfseparate`) cleanly with `VLM: 1`, `NativeFast: 0`, whereas `mineru_standard (+pandoc)` outputs came from the pre-existing `v2-test-real-16` / `v3-test-book-final` EPUBs (sliced to the target page). Page-level comparison omits book-wide table/image totals to prevent 1p-vs-book leakage; however, **multi-page cross-page seam duplication (`book_en_geodiffusion` p5) and cross-page truncation/splice (`book_ja_ruri` p9) can still occur in full-book runs** and must be re-verified on a full-book Cycle 2 run before claiming book-scale closure.
  3. **Source Parity Check**: Verified `v3-test-book-final/outputs/unspine` matches `v3-test-book-unspine` across all 8 SHA-256 hashes, and verified **100% XML `<table>` extraction parity** on all 8 `pdf_craft` and all 8 `mineru_standard` books.
  4. **Subtle stylistic cue**: `unspine` emits descriptive English image `alt` text whereas `pdf_craft`/`mineru_standard` emit generic/blank `alt` text; kept as genuine accessibility output quality.

## 2. Part (A): Full-Book `unspine` (v3) vs `pdf-craft 2.7.1` (8/8 Books)

- **Meta `muse-wonder-full-1.0`**: `unspine` **4W – 3L – 0T – 1 Pos-Inc** | Consistency: **7/8 (87.5%)** | Positions: `A=9, B=7, TIE=0` | Mean latency: `16.26s`
- **Gemini Helium (direct visual)**: `unspine` **2W – 6L – 0T – 0 Pos-Inc** | Consistency: **8/8 (100.0%)** | Positions: `A=8, B=8, TIE=0`
- **Exact cross-family swapped-verdict agreement**: **5/8 (62.5%)**

| Code | Book (Page) | Lang | Scan | Meta Verdict (O1/O2) | Gemini Verdict (O1/O2) | Agree? | Key Evidence |
|---|---|---|---:|---|---|---|---|
| `FA01` | `book_en_geodiffusion` (p5) | `en` | False | `WIN` (unspine/unspine) | `LOSS` (pdf_craft/pdf_craft) | **NO** | A preserves Eqn (5) and Fig 3 caption+alt, but duplicates seam paragraph, has raw LaTeX, and only 2 vs 10 book tables; B has 10 book tables, Unicode m |
| `FA02` | `book_en_olmocr` (p8) | `en` | False | `WIN` (unspine/unspine) | `LOSS` (pdf_craft/pdf_craft) | **NO** | A has 12 vs 5 book HTML tables and no duplicate Table 4 raster image (spaced equation and Thiscaptures typo); B keeps clean LaTeX equation and cleaner |
| `FA03` | `book_ja_matcha_scan` (p10) | `ja` | True | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES | A preserves Japanese prose, Table 5, and Table 6 with caption; B has severe OCR corruption (单数/评基), drops Table 5, and introduces Simplified Chinese c |
| `FA04` | `book_ja_ruri` (p9) | `ja` | False | `TIE_POS_INCONSISTENT` (unspine/pdf_craft) | `LOSS` (pdf_craft/pdf_craft) | **NO** | B preserves full p9 prose and Table 4 HTML (24 vs 21 tables, minor ** leak/バディング/</sub>); A truncates mid-sentence, splices wrong page, and falls back |
| `FA05` | `book_ko_phwr_pcr` (p5) | `ko` | False | `LOSS` (pdf_craft/pdf_craft) | `LOSS` (pdf_craft/pdf_craft) | YES | B preserves exact column order and clean HTML Table 3 (6 vs 4 book tables); A interleaves two columns and flattens Table 3 to plain text. |
| `FA06` | `book_ko_phwr_travel_scan` (p5) | `ko` | True | `LOSS` (pdf_craft/pdf_craft) | `LOSS` (pdf_craft/pdf_craft) | YES | B extracts Korean Table 1 form text on p5 (missing 2-4..2-6, minor OCR typos, untabled, merged tail); A falls back to facsimile on p5 and slice matche |
| `FA07` | `book_zh_hans_capproxies` (p45) | `zh_hans` | False | `LOSS` (pdf_craft/pdf_craft) | `LOSS` (pdf_craft/pdf_craft) | YES | B preserves the complete 9-row checklist HTML table (37 vs 35 tables) and exact Simplified Chinese 前后; A drops all 9 checklist rows and drifts to Trad |
| `FA08` | `book_zh_hant_wp002` (p1) | `zh_hant` | False | `WIN` (unspine/unspine) | `WIN` (unspine/unspine) | YES | B cleanly separates metadata/email/banner/壹、緒論 with fullwidth punctuation; A merges author/email/statement on one line, drops 壹、緒論 and header banner. |

**Per-Axis Swapped W–L–T (`unspine` vs `pdf-craft 2.7.1`, 4 Calibrated Axes Only)**:

| Axis | Meta W–L–T | Gemini W–L–T |
|---|---:|---:|
| `text_completeness` | 4–3–1 | 3–4–1 |
| `reading_order` | 2–5–1 | 1–3–4 |
| `tables_figures` | 3–4–1 | 1–5–2 |
| `reading_experience` | 5–3–0 | 2–5–1 |

### Notable Part (A) Findings
- **Sharp reversal vs `test-real`**: On `test-real` single pages (W10), `unspine` beat `pdf-craft 2.7.1` (Meta `7W–1L`, Gemini `5W–1L`). On full `test-book` books, `pdf-craft 2.7.1` wins **6/8** under Gemini Helium (`unspine` `2W–6L`) and **3/8** under Meta (`unspine` `4W–3L–1 Pos-Inc`) — strongest on `book_ko_phwr_pcr` p5, `book_ko_phwr_travel_scan` p5, and `book_zh_hans_capproxies` p45 (where `unspine` dropped all 9 checklist table rows and drifted Simplified `前后` → Traditional `前後`).
- **Real position-flip caught by swapping**: Meta flipped on `fa_04` (`book_ja_ruri` p9), picking Candidate A in both orders (`unspine` in O1, `pdf_craft` in O2), correctly neutralized to `TIE_POS_INCONSISTENT`.
- **Cross-family disagreements (`fa_01`, `fa_02`)**: Meta favored `unspine` on `book_en_geodiffusion` p5 (Eqn 5 + Fig 3 alt/caption) and `book_en_olmocr` p8 (LaTeX equation + cleaner spacing), whereas Gemini slightly favored `pdf_craft` for book-wide HTML table completeness (`10` vs `2` and `12` vs `5` HTML tables) and avoiding seam duplication / duplicate Table 4 raster image.
- **`unspine` clear wins (`fa_03`, `fa_08`)**: Both families agreed `unspine` decisively beats `pdf_craft` on scanned Japanese (`book_ja_matcha_scan` p10 — `pdf_craft` had severe OCR corruption & SC drift `单数`/`评基` and dropped Table 5) and born-digital Traditional Chinese (`book_zh_hant_wp002` p1 — `pdf_craft` smashed metadata/author/email onto one line and dropped `壹、緒論`).

## 3. Part (B): Cycle 2 (`2cad6b3`) `unspine` vs `mineru_standard (+pandoc)` (4 Previously Lost Slices)

### 3.1 Cycle 2 Conversion Telemetry (`UNSPINE_CACHE_DIR=bench/campaign/raw/judge_c2_cache`, `concurrency=1`)

| Slice | Basis | Proxy Score | Tier-A Valid | EPUBCheck | Slot Ledger OK | Orphan Assets | EPUB Size | Notes |
|---|---|---:|---|---|---|---:|---:|---|
| `real_en_geodiffusion_digital_p1` | `scan_unverified` | 68.2 | True | Passed | False | 0 | 107.5 KB | — |
| `book_ko_phwr_pcr_p5` | `native_diff` | 75.0 | True | Passed | False | 0 | 6.7 KB | — |
| `book_en_geodiffusion_p5` | `native_diff` | 91.5 | True | Passed | True | 0 | 62.1 KB | — |
| `book_ja_ruri_p9` | `scan_unverified` | 75.0 | True | Passed | False | 0 | 6.6 KB | — |

- All 4 slices routed to `VLM: 1` (`NativeFast: 0`), `Degraded: 0`, `EPUBCheck: Passed` (4/4). Total API cost across all 4 conversions: **$0.0127** (`$0.0055 + $0.0028 + $0.0024 + $0.0020`).

### 3.2 Blind 4-Axis Position-Swapped A/B (`Cycle 2 unspine` vs `mineru_standard (+pandoc)`)

- **Meta `muse-wonder-full-1.0`**: `unspine_c2` **3W – 1L – 0T – 0 Pos-Inc** | Consistency: **4/4 (100.0%)** | Positions: `A=4, B=4, TIE=0` | Mean latency: `15.16s`
- **Gemini Helium (direct visual)**: `unspine_c2` **3W – 1L – 0T – 0 Pos-Inc** | Consistency: **4/4 (100.0%)** | Positions: `A=4, B=4, TIE=0`
- **Exact cross-family swapped-verdict agreement**: **4/4 (100.0%)**

| Code | Slice | Lang | W10 (v3) Verdict | Cycle 2 Meta (O1/O2) | Cycle 2 Gemini (O1/O2) | Agree? | Gap Closed? |
|---|---|---|---|---|---|---|---|
| `FB01` | `real_en_geodiffusion_digital` (p1) | `en` | `LOSS` (both) | `LOSS` (mineru_standard/mineru_standard) | `LOSS` (mineru_standard/mineru_standard) | YES | PARTIAL — 0-image & watermark bugs fixed, but dup `ABSTRACT`/caption tail + `dyyeeung` typo + 2 orphan footnotes remain |
| `FB02` | `book_ko_phwr_pcr` (p5) | `ko` | `LOSS` (both) | `WIN` (unspine_c2/unspine_c2) | `WIN` (unspine_c2/unspine_c2) | YES | YES — exact 2-col order, clean `<caption>`/`<th>` Table 3, exact Korean spacing |
| `FB03` | `book_en_geodiffusion` (p5) | `en` | `LOSS` (both) | `WIN` (unspine_c2/unspine_c2) | `WIN` (unspine_c2/unspine_c2) | YES | YES (1p) — crisp Fig 3 + all 3 numbered equations (5)–(7); re-verify full-book seam |
| `FB04` | `book_ja_ruri` (p9) | `ja` | `LOSS` (both) | `WIN` (unspine_c2/unspine_c2) | `WIN` (unspine_c2/unspine_c2) | YES | YES (1p) — exact p9 boundaries, `<footnote>` 23–26, exact `プーリング`; re-verify full-book |

**Per-Axis Swapped W–L–T (`unspine_c2` vs `mineru_standard (+pandoc)`, 4 Calibrated Axes Only)**:

| Axis | Meta W–L–T | Gemini W–L–T |
|---|---:|---:|
| `text_completeness` | 3–1–0 | 2–1–1 |
| `reading_order` | 3–1–0 | 3–1–0 |
| `tables_figures` | 3–0–1 | 2–0–2 |
| `reading_experience` | 3–1–0 | 3–1–0 |

## 4. Summary & Next Actions

1. **Part (A) (`unspine` v3 vs `pdf-craft 2.7.1`, 8 full books)**: `pdf-craft 2.7.1` outperformed `unspine` v3 on **6/8** books under Gemini Helium (`2W–6L`) and `3/8` under Meta (`4W–3L–1 Pos-Inc`, `5/8` exact agreement). Priority full-book fixes: `book_zh_hans_capproxies` p45 dropped 9-row checklist table + `前后→前後` SC-to-TC drift, `book_ko_phwr_travel_scan` p5 rasterized Korean form table, and `book_ko_phwr_pcr` p5 / `book_ja_ruri` p9.
2. **Part (B) (Cycle 2 `2cad6b3`, 4 previously lost slices vs `mineru_standard`)**: Both judges unanimously flipped **`0W–4L` → `3W–1L`** (`4/4` = `100%` cross-family agreement, `100%` position consistency). `real_en_geodiffusion_digital` p1 fixed the catastrophic 0-image + arXiv watermark bug but still loses slightly due to duplicated `<h2>ABSTRACT</h2>`, duplicated caption tail, `dyyeeung` typo, and 2 orphan footnote definitions (`p0001_fn_1`, `p0001_fn_2`).
3. **Before claiming full-book closure**: Re-run Cycle 2 on the full multi-page `test-book` corpus (especially `book_en_geodiffusion`, `book_ja_ruri`, `book_ko_phwr_pcr`, `book_zh_hans_capproxies`) to verify that seam duplication, cross-page truncation, and dropped tables remain fixed at book scale, not only on 1-page slices.

## 5. Artifacts (Gitignored Raw Logs)

- `bench/campaign/raw/judge/followup/`: `manifest_a.json`, `fa_meta.jsonl`, `fa_gemini.jsonl`, `manifest_b.json`, `fb_meta.jsonl`, `fb_gemini.jsonl`
- `bench/campaign/raw/judge/c2_slices/`, `bench/campaign/raw/judge/c2_outputs/`, `bench/campaign/raw/judge_c2_cache/`
