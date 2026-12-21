# Real-World Corpus Evaluation Results (`unspine-realworld-v1`, Loop 2)

End-to-end live evaluation of the `unspine` release binary across all **16 curated items** (`11 PDFs` + `5 image/multi-image sets`, `51` physical pages / images total) via **CLI**, **live Web Studio HTTP multipart API**, and **direct visual inspection** against source previews and extracted figures.

> **Evaluation Scope:** Release binary (`balanced` default profile, `universal` EPUB 3.3 output, `meta2/muse-ember-1.1` VLM with `reasoning_effort=low`). Raw artifacts live under gitignored `bench/research/raw/realworld_v1_loop2/`. Zero sealed corpora were touched. Total API spend across CLI, probe, and HTTP server runs: **`$0.1476` USD** (`23` entries logged under `exp_id="REALWORLD-V1-LIVE-EVAL"` in `bench/spend.jsonl`, hard cap `$0.40`).

---

## Executive Summary

| Check | CLI (11 PDFs) | CLI (5 Image Sets) | HTTP Server (5 Image Sets) |
|---|---:|---:|---:|
| Completed (`exit 0`) | **11 / 11** | **5 / 5** | **5 / 5** *(local mode)*; **0 / 5** *(plain-HTTP `public_mode=true`, see Defect #2)* |
| W3C EPUBCheck 5.4.0 (`0 fatal / 0 error`) | **11 / 11** *(0 warn)* | **5 / 5** *(0 warn)* | **5 / 5** *(0 warn)* |
| `unspine validate` L1–L7 (`0 error`) | **11 / 11** *(4 `LINK-004` warn)* | **5 / 5** *(0 warn)* | **5 / 5** *(0 warn)* |
| `CJK-003` Kangxi issues | **0** | **0** | **0** |
| Table grid overflows | **0** | **0** | **0** |
| Degraded / raster fallback pages | **0** | **0** | **0** |
| Total API cost (USD) | **`$0.0856`** | **`$0.0300`** | **`$0.0179`** *(4-img + waiting_review)* + **`$0.0124`** *(4 items, cached ja)* |
| Wall time | `483.8 s` | `233.1 s` | `84.0 s` (`ko_novel`) + `96.5 s` (4 items) |

**Verdict before deploying to production:** **1 critical defect** (Japanese vertical `tategaki` horizontal Rung-2 tile splitting) and **3 high/moderate defects** (plain-HTTP `Secure` owner cookie / `.env` HITL mode interaction, `titlepage` heuristic dropping real chapters/blog openings from TOC, and 100% false-positive `aged_scan_low_contrast` 300 DPI retries on images) should be fixed in Loop 2b prior to production release.

---

## Full 16-Item Results Table (CLI)

| Item | Mod | Lang | Pgs | Wall(s) | s/pg | RSS(MB) | Cost($) | EC | Rust (w) | BodyCh | Tbl(ovf) | LaTeX | Fig/Img | TOC | Deg/Rev | NES | CritTok |
|---|---|---|---:|---:|---:|---:|---:|---|---|---:|---|---:|---|---:|---|---:|---:|
| `rw_ko_essay_novel_pdf` | pdf | ko | 4 | 30.1 | 7.51 | 464.8 | 0.0071 | PASS | PASS (2) | 1900 | 0(0) | 0 | 0/0 | 3 | 0/0 | 0.996 | 1.000 |
| `rw_ko_humanities_real_pdf` | pdf | ko | 6 | 50.7 | 8.46 | 444.3 | 0.0127 | PASS | PASS (0) | 6061 | 1(0) | 0 | 3/2 | 14 | 0/0 | - | - |
| `rw_en_essay_real_pdf` | pdf | en | 6 | 45.6 | 7.59 | 470.5 | 0.0114 | PASS | PASS (0) | 20306 | 0(0) | 0 | 0/0 | 2 | 0/0 | - | - |
| `rw_ko_ops_manual_pdf` | pdf | ko | 4 | 32.0 | 8.00 | 461.5 | 0.0064 | PASS | PASS (0) | 998 | 1(0) | 0 | 2/1 | 7 | 0/0 | 0.541\* | 0.857† |
| `rw_ko_annual_report_pdf` | pdf | ko | 2 | 15.8 | 7.91 | 411.9 | 0.0035 | PASS | PASS (0) | 543 | 2(0) | 0 | 3/1 | 2 | 0/0 | 0.381\* | 1.000 |
| `rw_en_arxiv_2col_pdf` | pdf | en | 6 | 50.8 | 8.47 | 440.1 | 0.0132 | PASS | PASS (0) | 22208 | 1(0) | 0‡ | 3/2 | 15 | 0/0 | - | - |
| `rw_en_math_code_pdf` | pdf | en | 2 | 16.0 | 8.00 | 464.8 | 0.0036 | PASS | PASS (0) | 1203 | 1(0) | 4 | 1/0 | 4 | 0/0 | 0.197\* | 1.000 |
| `rw_en_spec_protocol_pdf` | pdf | en | 2 | 15.0 | 7.50 | 443.8 | 0.0030 | PASS | PASS (0) | 853 | 1(0) | 0 | 2/1 | 4 | 0/0 | 0.223\* | 0.833† |
| `rw_ja_tategaki_ruby_pdf` | pdf | ja | 2 | 46.1 | 23.06 | 459.8 | 0.0139 | PASS | PASS (0) | 589 | 0(0) | 0 | 0/0 | 1 | 0/0 | 0.348 | 0.857 |
| `rw_ko_aged_scan_pdf` | pdf | ko | 3 | 61.1 | 20.36 | 452.1 | 0.0046 | PASS | PASS (2) | 580 | 0(0) | 0 | 0/0 | 2 | 0/0 | 0.919 | 1.000 |
| `rw_en_twoup_spread_pdf` | pdf | en | 2 (4 log.) | 120.6 | 60.32 | 471.3 | 0.0062 | PASS | PASS (0) | 1393 | 0(0) | 0 | 0/0 | 2 | 0/0 | 0.966 | 1.000 |
| `rw_img_ko_novel_phone` | multi_image | ko | 4 | 70.5 | 17.63 | 464.6 | 0.0055 | PASS | PASS (0) | 462 | 0(0) | 0 | 0/0 | 1 | 0/0 | **1.000** | **1.000** |
| `rw_img_ja_tategaki_phone` | multi_image | ja | 2 | 84.5 | 42.25 | 445.2 | 0.0134 | PASS | PASS (0) | 395 | 0(0) | 0 | 0/0 | 1 | 0/0 | 0.309 | 0.800 |
| `rw_img_zh_en_book_phone` | image | zh-en | 1 | 18.8 | 18.84 | 453.9 | 0.0018 | PASS | PASS (0) | 346 | 1(0) | 0 | 1/0 | 2 | 0/0 | 0.749\* | 1.000 |
| `rw_img_ko_blog_shots` | multi_image | ko | 2 | 23.8 | 11.88 | 454.9 | 0.0043 | PASS | PASS (0) | 703 | 0(0) | 0 | 0/0 | 3 | 0/0 | 0.448\* | 1.000 |
| `rw_img_lecture_slides` | multi_image | en | 3 | 35.5 | 11.84 | 429.1 | 0.0050 | PASS | PASS (0) | 682 | 1(0) | 0 | 2/1 | 3 | 0/0 | 0.167\* | 0.800† |

- `*` **Ground-truth scope note:** These synthetic items store short summary/excerpt `ground_truth.json` strings while the converted EPUB faithfully extracted the full document (tables, code listings, bullets, KPI cards, footnotes). Use visual judge scores below for true fidelity.
- `†` **Diagram alt-text note:** The single missing raw body token in `rw_ko_ops_manual_pdf` (`TLS 1.3`), `rw_en_spec_protocol_pdf` (`0xA4F1`), and `rw_img_lecture_slides` (`EPUB 3.3`) resides inside a cropped diagram image **and** is accurately transcribed verbatim in its `<img alt="...">` attribute (100% effective preservation).
- `‡` `rw_en_arxiv_2col_pdf` contains 1 `<span class="math-fallback">\mathcal{D}</span>` not matched by `realworld_eval.py`'s LaTeX regex.
- All 4 Rust validator warnings are `L5 LINK-004: unreferenced footnote definition` (2 in `rw_ko_essay_novel_pdf`, 2 in `rw_ko_aged_scan_pdf`).
- Additional initial CLI probe on `rw_img_zh_en_book_phone`: `16.5 s`, `$0.0017`, EPUBCheck PASS, Rust PASS, `NES 0.749`, `CritTok 1.000`.

---

## Live Web Studio HTTP Server E2E (5 Image / Multi-Image Sets)

Tested against `unspine serve --host 127.0.0.1 --port 18791` using `POST /api/jobs` multipart `files[]` upload, polling `GET /api/jobs/{id}`, and downloading `/epub` and `/report`.

1. **Run A — `UNSPINE_PUBLIC_MODE=true` over plain `http://127.0.0.1:18791`:**
   - `GET /` returned `200` (`34,894` bytes). `GET /api/config` returned `200` with `public_mode: true`, `base_url` / `key_hint` properly masked, `max_files_per_upload: 3`, and `hitl_mode: "ask_on_uncertain"` (loaded from workspace `.env`, overriding the code default `review_later`).
   - `POST /api/jobs` **accepted** the 4-file `rw_img_ko_novel_phone` multi-image upload (`p01.jpg`–`p04.jpg`, EXIF `6` & `8`), proving multi-image uploads bundle into a single job.
   - However, `handlers.rs:219` emits `Set-Cookie: unspine_owner=...; HttpOnly; Secure; SameSite=Lax`, so Python's RFC-6265 `CookieJar` refused to return the cookie over plain `http://127.0.0.1`. Consequently, `GET /api/jobs/{id}` returned `404 Not Found` (`0/5` completed) and items 2–5 hit `429 ip_concurrency_limit` while job 1 held the active slot. *(HTTPS production behind TLS works as expected, but local plain-HTTP testing with `public_mode=true` cannot hold the owner cookie.)*
2. **Run B — `UNSPINE_PUBLIC_MODE=false`, `.env` HITL (`ask_on_uncertain`):**
   - `rw_img_ko_novel_phone` (4 JPEGs, EXIF `6` & `8`) completed cleanly (`84.0 s`, `$0.0055`, EPUBCheck `0/0/0`, Rust `0/0`, **`NES = 1.000`**, **`CritTok = 1.000`**).
   - `rw_img_ja_tategaki_phone` parked in `status: "waiting_review"` (`review_requests: 2`, `$0.0124`) due to `ask_on_uncertain` + Rung-2 tile-split escalation; `realworld_eval.py` polled until cancelled.
3. **Run C — `UNSPINE_PUBLIC_MODE=false`, `UNSPINE_HITL_MODE=review_later` (remaining 4 image sets):**
   - `GET /api/config` confirmed `hitl_mode: "review_later"`. All **4 / 4** completed with EPUBCheck `0/0/0`, Rust `0/0`, `0` table overflows, `$0.0124` total (2 cached pages on `ja_tategaki`):

| Item | Mod | Lang | Pgs | Wall(s) | Cost($) | EC | Rust | BodyCh | Tbl(ovf) | Fig/Img | TOC | NES | CritTok |
|---|---|---|---:|---:|---:|---|---|---:|---|---:|---:|---:|---:|
| `rw_img_ko_novel_phone` *(Run B)* | multi_image | ko | 4 | 84.0 | 0.0055 | PASS | PASS | 462 | 0(0) | 0/0 | 1 | **1.000** | **1.000** |
| `rw_img_ja_tategaki_phone` *(Run C)* | multi_image | ja | 2 | 28.6 | 0.0018\* | PASS | PASS | 384 | 0(0) | 0/0 | 1 | 0.318 | 0.800 |
| `rw_img_zh_en_book_phone` *(Run C)* | image | zh-en | 1 | 19.6 | 0.0016 | PASS | PASS | 346 | 1(0) | 1/0 | 1 | 0.749 | 1.000 |
| `rw_img_ko_blog_shots` *(Run C)* | multi_image | ko | 2 | 21.1 | 0.0042 | PASS | PASS | 685 | 0(0) | 0/0 | 3 | 0.460 | 1.000 |
| `rw_img_lecture_slides` *(Run C)* | multi_image | en | 3 | 27.1 | 0.0048 | PASS | PASS | 686 | 1(0) | 2/1 | 4 | 0.166 | 0.800 |

- `*` Included `8` VLM cache hits from Run B (`$0.0124` cold in Run B; `$0.0134` cold in CLI).

---

## Direct Visual Judge Ratings (1–5, `$0.00` API)

Every EPUB's XHTML, metadata, TOC, and extracted figure PNGs were visually audited directly against the source preview images:

| Item | Text | Order | Tbl/Fig | UX | TOC | Key Visual Notes |
|---|---:|---:|---:|---:|---:|---|
| `rw_ko_essay_novel_pdf` | 5 | 5 | N/A | 4 | 5 | Clean prose/epigraph/quotes; footnotes 2 & 3 missing inline `noteref` (`LINK-004`). |
| `rw_ko_humanities_real_pdf` | 5 | 5 | 3 | 4 | 5 | 2-col prose & table exact; **emblem image `a_fig_2` horizontally mirrored**; `<dc:title>paper</dc:title>`. |
| `rw_en_essay_real_pdf` | 5 | 5 | N/A | 4 | 5 | Verbatim through final word (`remains`), pagebreaks `240`–`244` exact; `<dc:title>essay</dc:title>`. |
| `rw_ko_ops_manual_pdf` | 5 | 5 | 5 | 5 | 5 | Warning/tip callouts, `1.5mm²`, razor-sharp topology diagram, exact `rowspan` table. |
| `rw_ko_annual_report_pdf` | 5 | 5 | 5 | 5 | 5 | KPI grid, crisp bar chart, exact multi-header `rowspan`/`colspan` emissions table. |
| `rw_en_arxiv_2col_pdf` | 4 | 5 | 5 | 4 | 4 | 2-col reflow, rotated arXiv stamp stripped, both diagrams sharp, Table 1 exact; **Sec 3 heading corrupted (`with and` vs `with MIDR`)**, 1 `\mathcal{D}` fallback. |
| `rw_en_math_code_pdf` | 4 | 5 | 5 | 3 | 5 | Code block & spanned Table 7.1 exact; **Eqs. 1–2 emit raw LaTeX text** in `.math-fallback`. |
| `rw_en_spec_protocol_pdf` | 5 | 5 | 5 | 5 | 5 | ASCII header box `<pre>`, crisp sequence diagram, exact bitfield table. |
| `rw_ja_tategaki_ruby_pdf` | **2** | **1** | N/A | **2** | 4 | **CRITICAL:** horizontal Rung-2 tile split chops bottom chars of vertical columns; `ppd="ltr"`; ruby split `夕(ゆうぐ)暮れ`. |
| `rw_ko_aged_scan_pdf` | 4 | 5 | N/A | 4 | **2** | High OCR fidelity (`누렁게`→`누렇게` 1 char); **Ch. 4 misclassified as `titlepage` and dropped from TOC**. |
| `rw_en_twoup_spread_pdf` | 5 | 5 | N/A | 4 | 5 | Both open spreads split cleanly into 4 logical pages, gutter shadow stripped, blockquote exact; `<dc:title>twoup</dc:title>`. |
| `rw_img_ko_novel_phone` | 5 | 5 | N/A | 4 | 5 | EXIF `6` & `8` normalized flawlessly (`NES 1.000` CLI & server); `<dc:title>p01_4p</dc:title>`. |
| `rw_img_ja_tategaki_phone` | **2** | **1** | N/A | **2** | 4 | **CRITICAL:** identical horizontal Rung-2 tile split chopping vertical columns + empty `<rt></rt>` ruby + `ppd="ltr"`. |
| `rw_img_zh_en_book_phone` | 5 | 5 | 5 | 4 | 5 | 100% ZH+EN prose & 3-col vocab table exact; `<dc:title>p01</dc:title>`. |
| `rw_img_ko_blog_shots` | 5 | 5 | 5 | 4 | **3** | Recovered `。` from tofu glyph inside Rust code block; minor tip quote swap; **opening article misclassified as `titlepage`**. |
| `rw_img_lecture_slides` | 5 | 5 | 5 | 4 | 5 | Crisp flowchart crop, exact formula & table; `<dc:title>slide_01_3p</dc:title>`. |

---

## Prioritized Defect List for Loop 2b

### Critical (Must Fix Before Production Deploy)

1. **Vertical Japanese (`tategaki`) destroyed by horizontal Rung-2 tile splitting** (`rw_ja_tategaki_ruby_pdf`, `rw_img_ja_tategaki_phone`)
   - **Root cause verified:**
     - `detect_silent_under_extraction` (`crates/unspine-ai/src/vlm/recovery.rs:352`) false-alarms on sparse vertical Japanese pages (`chars=74, bands=26` and `chars=71, bands=33`), and one `attempt0` ruby JSON emitted a stray `]` (`{"ruby":"取","rt":"と"}]`) that `final_repair[bracket_drop]` failed to recover.
     - Both escalate to Rung 2 (`tile_splits: 2`). `recovery.rs:554-564` chooses `use_two_col = planned_two_col && has_vertical_gutter(img)` and **never checks `WritingDirection::VerticalRl`**, so single-column `tategaki` pages are sliced into overlapping **top 55% / bottom 55% horizontal bands**, severing the bottom characters of every vertical column into trailing garbled paragraphs.
     - Additionally, `content.opf` emitted `page-progression-direction="ltr"` instead of `"rtl"` with `horizontalize_vertical=false`, and ruby splitting produced `夕(ゆうぐ)暮れ` and empty `<rt></rt>` tags.
   - **Fix direction:** Disable horizontal top/bottom tiling for `VerticalRl` (use vertical RTL column-gutter split or skip tiling), calibrate `detect_silent_under_extraction` for vertical CJK character counts, handle stray `]` after `{"ruby":...}` in JSON repair, and preserve `page-progression-direction="rtl"` when not horizontalizing.

### High / Moderate

2. **Plain-HTTP `public_mode=true` cookie rejection + `.env` HITL override**
   - `crates/unspine-app/src/server/handlers.rs:219` sets `Secure` unconditionally on `unspine_owner`, breaking plain-HTTP local `public_mode=true` clients (`404` on poll + `429` slot lock). Consider gating `Secure` on HTTPS (`X-Forwarded-Proto` / config) or documenting TLS-only for `public_mode=true`.
   - Workspace `.env` sets `UNSPINE_HITL_MODE=ask_on_uncertain`, overriding the code default `review_later`; confirm production deploy env explicitly sets `UNSPINE_HITL_MODE=review_later`.

3. **`titlepage` landmark heuristic drops real chapters / blog openings from TOC** (`rw_ko_aged_scan_pdf`, `rw_img_ko_blog_shots`)
   - `is_standalone_titlepage_chapter` (`crates/unspine-app/src/pipeline.rs:10047-10101`) misclassified `제4장 오래된 도서관의 기록` (2 full paragraphs + blockquote + footnote) and the opening Korean blog article (+ Key Takeaway callout, via Rule 2) as `frontmatter titlepage`, omitting them from `<nav epub:type="toc">`.
   - **Fix direction:** Recognize Korean chapter prefixes (`제\d+장`, `제\d+절`) in `starts_with_chapter_or_section_marker`, tighten Rule 2 so prose + callout/blockquote openings are not treated as frontmatter, and sync the stale comment at `pipeline.rs:7917`.

4. **100% false-positive `aged_scan_low_contrast` 300 DPI retries on images** (`12/12` images across all 5 image sets + `2/2` crisp cream `tategaki` PDF pages)
   - `detect_aged_scan_low_contrast` (`crates/unspine-pdf/src/render.rs:1168`) triggered `cascade_dpi300_retries` even on crisp digital PNG lecture slides (`rw_img_lecture_slides`) and blog screenshots (`rw_img_ko_blog_shots`), adding ~2× latency and extra cost per image.
   - **Fix direction:** Guard `aged_scan_low_contrast` away from crisp digital screenshots/slides and photo desk borders (high-contrast edge sharpness / border-cropped interior luminance).

5. **Corrupted wrapped heading in `rw_en_arxiv_2col_pdf`**
   - Section 3 heading rendered as `3 Enrichment-Augmented Indexing with and` instead of `3 Enrichment-Augmented Indexing with MIDR` (propagated into `<title>` and `nav.xhtml`). Likely caused by VLM or digital-fusion alignment on the two-line wrapped heading (`with / MIDR` above `3.1 Problem Setup and Design Objective`).

6. **Horizontally mirrored extracted emblem image** (`rw_ko_humanities_real_pdf`)
   - `OEBPS/images/a_fig_2_9600fc4e.png` is horizontally flipped compared to the source PDF page rendering (likely missing negative X-scale CTM handling during embedded-image extraction).

7. **Raw LaTeX fallback in math PDFs** (`rw_en_math_code_pdf`, `rw_en_arxiv_2col_pdf`)
   - Equations `(1)` and `(2)` in `rw_en_math_code_pdf` and `\mathcal{D}` in `rw_en_arxiv_2col_pdf` emit raw LaTeX text inside `<span class="math-fallback">` rather than MathML/rendered SVG.

### Minor / Polish

- **Filename-stem `<dc:title>` & `"anonymous"` `<dc:creator>`:** `arxiv`, `essay`, `paper`, `twoup`, `tategaki`, `aged_scan`, `p01`, `p01_4p`, `p01_2p`, `01_mobile_light_2p`, `slide_01_3p` — fall back to extracted document `<h1>` when PDF metadata is missing or matches the filename stem, and omit placeholder `"anonymous"` author.
- **Unreferenced footnote warnings (`L5 LINK-004`):** 2 each in `rw_ko_essay_novel_pdf` and `rw_ko_aged_scan_pdf` (missing inline `noteref` markers for footnotes 2/3 and 1/2).
- **Minor hygiene:** Empty `<caption></caption>` / `<figcaption></figcaption>` tags on captionless tables/figures; em-space `\u2003` in `rw_en_arxiv_2col_pdf` TOC; 1-char OCR typo `누렁게`→`누렇게` (`rw_ko_aged_scan_pdf`); 1-char quote drop in `rw_img_ko_blog_shots` tip; double spaces & `<strong>` inside `<h1>` in `rw_en_twoup_spread_pdf`; `realworld_eval.py` returns exit `0` when items fail, misses `alt` text during `crit_tok_recall`, misses `\mathcal` in `RAW_LATEX_PATTERNS`, and reads `review_requests` as `0` on server reports where `server.log` logs `2`.

---

## Spend Accounting (`exp_id="REALWORLD-V1-LIVE-EVAL"`)

| Batch | Items / Pages | Cost (USD) |
|---|---:|---:|
| `cli_probe` (`rw_img_zh_en_book_phone`) | 1 / 1 | `$0.001712` |
| `cli_pdf` (all 11 PDFs) | 11 / 39 | `$0.085557` |
| `cli_img` (all 5 image sets) | 5 / 12 | `$0.030046` |
| `server_img` (`public_mode=true`, 404/429) | 0 | `$0.000000` |
| `server_img_local` (`ko_novel` + `ja_tategaki` `waiting_review`) | 2 / 6 | `$0.017904` |
| `server_img_rl` (4 image sets, `review_later`, cached `ja`) | 4 / 8 | `$0.012414` |
| **Total Logged (`bench/spend.jsonl`)** | **23 entries** | **`$0.147634`** *(cap `$0.4000`)* |

---

## Loop-2b Re-Verification (Post-Fix Live Check, `exp_id="REALWORLD-V1-LOOP2B-VERIFY"`, `$0.0322`)

After fixing all 4 critical/high/moderate issues caught above (CJK-weighted silent under-extraction + RTL right-then-left Rung-2 vertical tiling + stray-`]` inline ruby JSON repair, `is_standalone_titlepage_chapter` chapter/prose guard, `R4b` inner-crop/dark-mode/grain/speckle calibration, plain-HTTP loopback cookie `Secure` flag, `\mathcal`/operator LaTeX rendering, and `realworld_eval.py` non-zero exit + server review count), all 6 affected items were re-run cold live (`UNSPINE_VISION_CONCURRENCY=2`, `UNSPINE_HITL_MODE=review_later`):

| Item | Wall (Old → New) | Cost (Old → New) | TOC (Old → New) | NES (Old → New) | EC / Rust | Verified Fix |
|---|---:|---:|---:|---:|---|---|
| `rw_ja_tategaki_ruby_pdf` | `46.1s → 18.4s` (**2.5×**) | `$0.0139 → $0.0038` (**-73%**) | `1 → 1` | `0.348 → 0.442`* | PASS / PASS | Zero Rung-2 chop; intact vertical prose & `<ruby>` |
| `rw_img_ja_tategaki_phone` | `84.5s → 43.0s` (**2.0×**) | `$0.0134 → $0.0037` (**-72%**) | `1 → 1` | `0.309 → 0.457`* | PASS / PASS | Zero Rung-2 chop; intact phone photo prose & `<ruby>` |
| `rw_ko_aged_scan_pdf` | `61.1s → 76.4s` | `$0.0046 → $0.0044` | **`2 → 3`** | `0.919 → 0.921` | PASS / PASS | `제4장 오래된 도서관의 기록` restored to TOC (`3/3` chapters); `누렇게` fixed |
| `rw_img_ko_blog_shots` | `23.8s → 27.3s` | `$0.0043 → $0.0032` (**-26%**) | `3 → 3` | `0.448 → 0.460` | PASS / PASS | Nested H1+H2 TOC intact; `0/2` false `aged_scan` retries |
| `rw_img_lecture_slides` | `35.5s → 31.8s` | `$0.0050 → $0.0035` (**-30%**) | `3 → 3` | `0.167 → 0.167` | PASS / PASS | `0/3` false `aged_scan` retries; `0` table overflows |
| `rw_en_arxiv_2col_pdf` | `50.8s → 59.2s` | `$0.0132 → $0.0135` | `15 → 15` | — | PASS / PASS | **`LaTeX: 0`** (`\mathcal{D}` rendered cleanly) |

*\*Ruby `<rt>` reading characters inside `<ruby><rb>...</rb><rt>...</rt></ruby>` are included in extracted XHTML text vs plain-kanji GT string; direct XHTML inspection verified clean unchopped Japanese text.*

