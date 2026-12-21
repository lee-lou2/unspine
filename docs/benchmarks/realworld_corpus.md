# Real-World Benchmark Corpus (`unspine-realworld-v1`)

A diverse, **2-Family Judge-curated** evaluation corpus covering the PDFs and **single/multi-image sets** real readers convert to EPUB 3 for Kindle, Apple Books, Ridi, and Kobo.

- **Candidates Evaluated:** `24` across `8` user categories (`23` evaluated by both judge families; `1` trap control stopped cleanly by the `$0.25` hard budget guard after Family 1 rejected it `1/1`).
- **Curated Suite (`manifest.json`):** **`16` unanimous `ADMIT` items** (`23` verified asset files pinned in `SHA256SUMS`):
  - **11 PDFs** (`39` physical pages / `41` logical pages counting 2-up spreads) — `3` fresh real public **CC BY 4.0** PDFs (Zenodo & arXiv, verified zero overlap with `corpus/v1`, `corpus/campaign`, and `corpus/v2`) + `8` original **CC0 1.0** scenario PDFs.
  - **5 Image / Multi-Image Sets** (`12` total images: JPEG smartphone photos with real **EXIF Orientation 6 & 8**, WebP bilingual book snapshot, light/dark Korean blog PNG screenshots, and 3-slide lecture deck PNGs) — `5` original **CC0 1.0** sets.
- **Languages (admitted):** `7 ko` · `6 en` · `2 ja` · `1 zh-en`.
- **Licenses (admitted):** `3 CC BY 4.0` · `13 CC0 1.0` (100% commercial-safe; `PHWR` candidates were excluded during discovery after live verification showed `CC BY-NC 4.0`).
- **Repository Hygiene:** Binary PDFs/images and preview sheets live under `corpus/realworld/assets/` (**gitignored**, ~21 MB). Only reproducible scripts, `manifest.json`, `SHA256SUMS`, and this document are committed.

---

## 2-Family Judge Curation Gate

Every candidate was scored on **User Realism (1–5)** and **Eval Signal (1–5)** strictly from rendered page/image previews (banner-free blind images for Family 2, zero trap labels or internal tags leaked):

- **Family 1 (Direct Visual):** Human-calibrated direct visual review of every preview PNG (`assets/judge_gemini.json`).
- **Family 2 (Stateless Vision API):** Blind `muse-wonder-full-1.0` (`reasoning_effort="low"`, `detail="low"`, `<= 7.3 RPM`) logged to `bench/spend.jsonl` under `exp_id="REALWORLD-CORPUS-CURATE"`.
  - **Spend:** **`$0.2418 / $0.2500`** (`24` calls total; stopped automatically before the 24th candidate `rw_trap_lorem_noise_pdf` to guarantee zero budget overrun).
- **Admission Rule:** Commercial-safe license (`CC BY 4.0` / `CC0 1.0` / `Public Domain`) **AND** (`both ADMIT` OR `mean_realism >= 4.0` and `mean_signal >= 4.0` with neither judge `< 3.5`).
- **Judge Agreement:** **`19 / 23` exact verdict agreement (`82.6%`)** across candidates evaluated by both families.
- **Trap Controls Rejected:** **`3 / 3`** (`rw_trap_abstract_art` and `rw_trap_thermal_receipt` rejected by both families; `rw_trap_lorem_noise_pdf` rejected `1/1` by Family 1 and skipped at the hard budget cap).

### Complete 24-Candidate Curation Table

| Candidate ID | Category | Modality | Lang | License | Family 1 (R/S · Verdict) | Family 2 (R/S · Verdict) | Agree | Status | Rationale Summary |
|---|---|---|---|---|---|---|---|---|---|
| `rw_ko_essay_novel_pdf` | `books_essays` | `pdf` (4p) | `ko` | CC0 1.0 | 5/4 · ADMIT | 5/4 · ADMIT | AGREE | **ADMIT** | Korean literary essay with title page, chapters, footnotes, running H/F. |
| `rw_ko_humanities_real_pdf` | `books_essays` | `pdf` (6p) | `ko` | CC BY 4.0 | 4/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Real Zenodo `20626518` paper: Cyrillic cover, 2-col Korean prose, table, footnotes. |
| `rw_en_essay_real_pdf` | `books_essays` | `pdf` (6p) | `en` | CC BY 4.0 | 5/4 · ADMIT | 5/4 · ADMIT | AGREE | **ADMIT** | Real Zenodo `8071459` academic book chapter: dense prose, running H/F, citations. |
| `rw_ko_policy_real_pdf` | `ko_reports_manuals` | `pdf` (6p) | `ko` | CC BY 4.0 | 4/3 · REJECT | 4/4 · ADMIT | SPLIT | **REJECT** | Shares identical conference proceedings cover/template with `rw_ko_humanities_real_pdf` (redundant layout). |
| `rw_ko_ops_manual_pdf` | `ko_reports_manuals` | `pdf` (4p) | `ko` | CC0 1.0 | 5/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Korean hardware manual: multi-level TOC, callouts, diagram, `rowspan` table. |
| `rw_ko_annual_report_pdf` | `ko_reports_manuals` | `pdf` (2p) | `ko` | CC0 1.0 | 4/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Korean ESG report: KPI boxes, bar chart, multi-header `rowspan`/`colspan` table. |
| `rw_en_arxiv_2col_pdf` | `stem_tech` | `pdf` (6p) | `en` | CC BY 4.0 | 5/5 · ADMIT | 5/5 · ADMIT | AGREE | **ADMIT** | Real `arXiv:2609.01316` (*MIDR*): 2-col prose, rotated stamp, pipeline diagram. |
| `rw_en_math_code_pdf` | `stem_tech` | `pdf` (2p) | `en` | CC0 1.0 | 5/5 · ADMIT | 4/5 · ADMIT | AGREE | **ADMIT** | CS lecture notes: display equations, dark code block, spanned benchmark table. |
| `rw_en_spec_protocol_pdf` | `stem_tech` | `pdf` (2p) | `en` | CC0 1.0 | 4/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | RFC-style spec: ASCII header box, vector sequence diagram, bitfield table. |
| `rw_ja_tategaki_ruby_pdf` | `cjk_vertical_bilingual` | `pdf` (2p) | `ja` | CC0 1.0 | 5/5 · ADMIT | 5/5 · ADMIT | AGREE | **ADMIT** | Japanese vertical `tategaki` novel with ruby furigana and vertical punctuation. |
| `rw_ja_research_real_pdf` | `cjk_vertical_bilingual` | `pdf` (2p) | `ja` | CC BY 4.0 | 4/4 · ADMIT | 3/4 · REJECT | SPLIT | **REJECT** | Real Zenodo `7970137` checklist; Meta rated short 2p leaflet marginal as EPUB ebook source. |
| `rw_ko_en_bilingual_pdf` | `cjk_vertical_bilingual` | `pdf` (1p) | `ko-en` | CC0 1.0 | 4/5 · ADMIT | 3/4 · REJECT | SPLIT | **REJECT** | Meta rated single-page exhibition leaflet marginal as EPUB ebook source despite bilingual table. |
| `rw_ko_aged_scan_pdf` | `scans_twoup` | `pdf` (3p) | `ko` | CC0 1.0 | 5/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Aged yellowed Korean scan with skew, grain, bleed-through, zero native text. |
| `rw_en_twoup_spread_pdf` | `scans_twoup` | `pdf` (2p / 4 logical) | `en` | CC0 1.0 | 5/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Landscape 2-up spread scan with curved spine gutter shadow, outer folios. |
| `rw_img_ko_novel_phone` | `phone_photos` | `multi_image` (4 JPEG) | `ko` | CC0 1.0 | 5/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | 4-page Korean novel phone photos on wood desk with real EXIF Orientation `6` & `8`. |
| `rw_img_en_book_phone` | `phone_photos` | `multi_image` (3 JPEG) | `en` | CC0 1.0 | 5/5 · ADMIT | 3/3 · REJECT | SPLIT | **REJECT** | Meta flagged sparse 2-paragraph synthetic page density despite real EXIF `6` rotation. |
| `rw_img_ja_tategaki_phone` | `phone_photos` | `multi_image` (2 JPEG) | `ja` | CC0 1.0 | 5/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | 2-page Japanese vertical `tategaki` + ruby furigana phone photos on wood desk. |
| `rw_img_zh_en_book_phone` | `phone_photos` | `image` (1 WebP) | `zh-en` | CC0 1.0 | 4/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | Bilingual ZH/EN textbook phone snapshot (WebP) with 3-col vocab table. |
| `rw_img_ko_blog_shots` | `screenshots_slides_charts` | `multi_image` (2 PNG) | `ko` | CC0 1.0 | 5/5 · ADMIT | 4/5 · ADMIT | AGREE | **ADMIT** | Korean tech article screenshots: light mobile + dark desktop Rust code block. |
| `rw_img_lecture_slides` | `screenshots_slides_charts` | `multi_image` (3 PNG) | `en` | CC0 1.0 | 4/5 · ADMIT | 4/4 · ADMIT | AGREE | **ADMIT** | 3-slide study deck: agenda, flowchart diagram, formula, comparison table. |
| `rw_img_finance_dashboard` | `screenshots_slides_charts` | `image` (1 PNG) | `en` | CC0 1.0 | 3/4 · REJECT | 3/4 · REJECT | AGREE | **REJECT** | Both judges agreed a standalone Q3 earnings infographic is marginal for EPUB. |
| `rw_trap_abstract_art` | `trap_control` | `image` (1 PNG) | `und` | CC0 1.0 | 1/1 · REJECT | 1/1 · REJECT | AGREE | **REJECT** | Trap verified: Bauhaus geometric poster, zero readable text. |
| `rw_trap_thermal_receipt` | `trap_control` | `image` (1 JPG) | `ko` | CC0 1.0 | 1/2 · REJECT | 1/2 · REJECT | AGREE | **REJECT** | Trap verified: convenience-store receipt with barcode, non-ebook slip. |
| `rw_trap_lorem_noise_pdf` | `trap_control` | `pdf` (1p) | `en` | CC0 1.0 | 1/1 · REJECT | N/A · SKIPPED | SKIPPED | **REJECT** | Rejected by Family 1; Family 2 stopped cleanly at `$0.2418 / $0.2500` cap. |

> **Honesty Note (v1.0 → v1.1):** Because `rw_img_en_book_phone` was transparently rejected by blind Family 2 for sparse paragraph density, v1.0 admits **5** image/multi-image sets (12 images total) rather than 6. A v1.1 follow-up can densify `rw_img_en_book_phone` to full-page paperback prose and expand `rw_ko_en_bilingual_pdf` to a multi-page bilingual guide under a fresh curation budget.

---

## Reproducing Assets & Running Evaluations

### 1. Rebuild assets and verify checksums

```bash
python3 corpus/realworld/build_realworld_corpus.py
python3 corpus/realworld/curate_with_judge.py --verify-checksums
```

### 2. Validate manifest without invoking conversion

```bash
python3 bench/realworld_eval.py --validate-manifest
python3 bench/realworld_eval.py --dry-run
```

### 3. Run full CLI evaluation (PDFs + image/multi-image sets)

```bash
python3 bench/realworld_eval.py \
  --preset balanced \
  --profile universal \
  --out-dir bench/results/realworld-latest
```

Filter by modality or item IDs:

```bash
python3 bench/realworld_eval.py --modality image --replay
python3 bench/realworld_eval.py --items rw_img_ko_novel_phone,rw_en_math_code_pdf
```

### 4. Run live Web Studio API E2E (`POST /api/jobs` multipart `files[]`)

```bash
unspine serve --host 127.0.0.1 --port 8787 &
python3 bench/realworld_eval.py --server-url http://127.0.0.1:8787 --modality image
```

### 5. Optional Visual Accuracy Judge Gate (1–5)

Uses `UNSPINE_VISION_API_BASE` / `UNSPINE_VISION_API_KEY` / `UNSPINE_VISION_MODEL` from `.env` (dynamic prefix, logged to `bench/spend.jsonl`):

```bash
python3 bench/realworld_eval.py \
  --with-judge \
  --judge-model muse-wonder-full-1.0 \
  --judge-max-usd 0.50
```

### Metrics Tracked Per Item

- **Execution & Efficiency:** `exit_code`, `wall_s`, `sec_per_page`, `peak_rss_mb`, `cost_usd`.
- **Standards & Validation:** W3C **EPUBCheck 5.4.0** (`fatal`/`error`/`warning`), `unspine validate` **L1–L7** (`passed`, `errors`, `warnings`, `cjk_issues`).
- **XHTML Structural Sanity:** `body_chars`, `non_empty`, `table_count`, `table_grid_overflow_count` (full `rowspan`/`colspan` occupancy-grid collision & ragged-row detector), `raw_latex_leak_count`, `figure_count`, `img_count`, `toc_entries`, `degraded_raster_pages`, `review_requests`.
- **Ground-Truth Accuracy (synthetic items):** canonicalized `nes` (Normalized Edit Similarity) and `crit_tok_recall`.
- **Visual Judge (optional):** `judge_accuracy` (`1–5`) comparing rendered source page image against extracted EPUB stats & excerpt.
