# Phase 0 Metric & Ground-Truth Visual Audit (`M0-AUDIT`)

> **Date:** 2026-12-20  
> **Scope:** Visual side-by-side audit (rendered PDF PNGs vs ground-truth JSON vs produced EPUB XHTML) across `corpus/v1/test-book` (8 books, 247 pages), `bench/campaign/outputs/layer_b_c2_test_live/` (56 aligned + 4 unaligned docs), `bench/campaign/outputs/layer_c_test_c2_live/` (5 books), and scoring code in `crates/unspine-eval/src/book.rs` and `crates/unspine-eval/src/metrics.rs`.  
> **External API Spend:** `$0.00` (`0` Vision/Decisions calls).

---

## Executive Summary

Across the **30 primary audited low-scoring/losing cases** (`C01`–`C30`), **18 / 30 (60.0%)** are primarily **ground-truth or evaluator defects** (`12` `GT_ARTIFACT`, `6` `METRIC_BUG`), while **12 / 30 (40.0%)** are **genuine engine, routing, or model defects** (`5` `BOOK_STRUCTURE_ERR`, `4` `ROUTING_PREPROC_ERR`, `3` `MODEL_CAPACITY_ERR`).

| Question | Exact Finding |
|---|---|
| **1. Missing TOC pts** (`13.19 / 20.00` missing on `test-book`, mean F1 `0.341` → `6.81/20`) | **`8.83` pts (`67.0%`)** GT/metric brittleness (`6.89` pts precision drag from sparse/capped/bilingual GT vs full `nav.xhtml` — note a minor share is real FP nav noise — plus `1.94` pts from 4 Table-1 form fields in `book_ko_phwr_travel_scan` and `CHAPTER_PREFIX_RE`/4-char bug on `18 结论`) vs **`4.35` pts (`33.0%`)** true recall deficit (mostly secondary `<h1>` and `<h3>` headings dropped from `nav.xhtml`). Mean recall on valid GT is **`78.2%`**. |
| **2. Missing Cross-Page Stitch pts** (`14.75 / 20.00` missing on `test-book`, mean `26.2%` → `5.25/20`) | **`9.75` pts (`66.1%`)** GT/metric brittleness (`14/33` seams invalid GT pairs: 6 non-prose, 4 running H/F, 3 footnote URLs, 1 skipped line; `4/33` seams already stitched in `<p>` but rejected by `book.rs` UTF-8 **byte** gap `<= 20` or fullwidth `．` vs `.`) vs **`5.00` pts (`33.9%`)** real engine splits (`6/33` seams). On the **19 valid real-prose seams only**, `unspine` actually stitched **`13 / 19 = 68.4%`** (7-book unweighted mean **`67.4%`**). |
| **3. Why Layer B Korean Core is worst (`50.78`, `8` aligned docs)** | Double whammy: **6 / 8** docs suffer severe GT length mismatches (`0.22×` to `9.40×`), including clean digital court text (`ws_ko_b87a882c70_p1_8`: `9.40×`, CER `8.460`), bilingual KO+EN PHWR sheets (`phwr_ko_digital_671`/`691`: `4.33–4.40×`, KO-only GT), single-poem GT (`ws_ko_091920082a_p7_12`: `3.21×`), and 1512 Hanja woodblocks whose Wikisource GT includes modern Korean translations (`0.22×`). Real defects coexist on `ws_ko_21a5964e48_p34_42` (1920s vertical archaic Hangul OCR errors, CER `0.246`), woodblock Hanja OCR errors, and `vlm_length_exhausted` on PHWR p2 English chart pages. |
| **4. Headline CER `83.976` (`eval_official_aligned.md`) & `204.008` (`eval_1p.md`)** | Pure `dist / gt_len.max(1)` division-by-1 explosion on **3 docs with `gt_len == 0`** (`olmocr_en_headers_footers_34e2361c1a`, `ws_zh_hant_10d686158c_p4_8`, `olmocr_en_table_tests_663e413deb`). |
| **5. `c_ko_phwr_translate` timeout (`exit 124`, `0.00` Book/100)** | Reached `23/31` pages in `1,254s` (`~54.5s/p`, max `97.2s` on p23) despite clean born-digital text. Every page called `d1.3-ultra` (`plan_page`, often `2×`) + `muse-ember-1.1` (`vlm_primary`, avg `819` reasoning tokens/p on `low` effort) + `tier1_verify` + `tier1_crop_halo` + up to `2–3` `vlm_tile` calls. Total for 23 pages: `257,074` in / `46,420` out (`18,834` reasoning), `$0.0492`. |

---

## 1. Quantitative Breakdown: `test-book` (8 Books, 247 Pages, `unspine` v3)

### 1.1 TOC / Chapter F1 (`6.81 / 20.00` pts; missing `13.19` pts)

Comparison of actual `nav.xhtml` entries against `expected_chapters` in `corpus/v1/test-book/*.book_truth.json` (plus completed `layer_c_test_c2_live` books for corroboration):

| Book | `exp` | `act` | `TP` | Recall | Precision | F1 | Root Diagnosis |
|---|---:|---:|---:|---:|---:|---:|---|
| `book_en_geodiffusion` | 6 | 9 | 2 | 0.333 | 0.222 | 0.267 | `<h1>1 INTRODUCTION</h1>` is in `ch-001.xhtml` but **dropped from `nav.xhtml`**; `2, 3, 5` missed; `3.3` nested under `4 EXPERIMENTS`. |
| `book_en_olmocr` | 24 | 49 | 19 | 0.792 | 0.388 | 0.521 | 4 of 5 missed subsections are `<h3>` (excluded from `nav`); duplicate entries (`B Cost Estimates...` + `Cost Estimates...`). |
| `book_ja_matcha_scan` | 5 | 16 | 4 | 0.800 | 0.250 | 0.381 | Missed `4 MATCHA コーパスの分析` on scan; extra valid subsections dilute P. |
| `book_ja_ruri` | 3 | 12 | 2 | 0.667 | 0.167 | 0.267 | GT omits chapters 2 and 3; `<h1>1 はじめに</h1>` dropped from `nav.xhtml`. |
| `book_ko_phwr_pcr` | 2 | 14 | 2 | **1.000** | 0.143 | 0.250 | Bilingual KO+EN paper; GT only lists 2 EN chapters. |
| `book_ko_phwr_travel_scan` | 6 | 20 | 2 | 0.333 | 0.100 | 0.154 | **4/6 GT entries** (`1. 일반 정보`..`4. 임상 정보`) are form fields inside **Table 1** (p5), not chapters. Real headings (`초록`, `ABSTRACT`) = `2/2` (`100%`). |
| `book_zh_hans_capproxies` | 9 | 54 | 5 | 0.556 | 0.093 | 0.159 | `18 结论` **is** in `nav.xhtml` (rejected by regex/4-char bug); `摘要`, `1 引言` emitted as `<h3>`; sparse GT vs 54 real subsections. |
| `book_zh_hant_wp002` | 24 | 42 | 24 | **1.000** | 0.571 | 0.727 | `extract_outline_chapters()` capped GT at `titles[:24]` (dropped `伍`, `陸`, `柒`). |
| **8-Book Mean** | **9.9** | **27.0** | **7.5** | **0.685** | **0.242** | **0.341** | **`6.81 / 20.00` pts (`13.19` missing)** |

Exact additive decomposition of the `13.19` missing TOC points (equal-weighted across 8 books, `2.5` pts/book):

- **Precision drag (`20 × (R − F1)`) = `6.89` pts (`52.2%` of missing)**: Driven primarily by sparse/capped/bilingual GT compared against flattened `h1+h2` `nav.xhtml` entries. *(Caveat: a minor portion is genuine false-positive nav noise such as duplicates in `book_en_olmocr`, reversed `3.3` under `4` in `book_en_geodiffusion`, and sentence-as-heading `'14 结果的边界：三种不能说的话。'` in `book_zh_hans_capproxies`.)*
- **Direct GT corruption + metric regex miss (`20 × (R_valid − R)`) = `1.94` pts (`14.7%` of missing)**: Excluding the 4 Table-1 form fields in `book_ko_phwr_travel_scan` (`2/2` instead of `2/6`) and crediting `'18 结论'` in `book_zh_hans_capproxies` (`6/9` instead of `5/9`).
- **True Recall deficit (`20 × (1 − R_valid)`) = `4.35` pts (`33.0%` of missing)**: Real `nav.xhtml` omissions (only the first `<h1>` per spine file promoted in `geodiffusion`/`ruri`; `<h3>` subsections omitted in `olmocr`/`capproxies`; genuine missed headings in `geodiffusion`/`matcha_scan`).

Corroborating Layer C live books show the same pattern:
- `c_en_gazemem`: `exp=11, act=34, TP=11` → **R=`1.000`, P=`0.324`, F1=`0.489`** (plus real FP fragment `'lenge is deciding which objects to preserve before future'`).
- `c_ja_soccer_thesis`: `exp=6, act=35, TP=6` → **R=`1.000`, P=`0.171`, F1=`0.293`** (GT truncated `'第1章 序'`, `'第4章 実'` missing `論`/`験`).
- `c_zhs_web6_whitepaper`: `exp=0, act=65` → **free F1=`1.000` (`20/20` pts)** because `compute_toc_f1` returns `1.0` on empty `expected`.
- `c_zht_bureaucracy_scan`: `exp=19, act=30, TP=17` → **R=`0.895`, P=`0.567`, F1=`0.694`** (real nav leaks: dot-leader line `'終章 秦檜、魏徽，還是空氣........................................383'` and filename `'c_zht_bureaucracy_scan'`).

### 1.2 Cross-Page Stitching (`5.25 / 20.00` pts; missing `14.75` pts)

Every single one of the **33 seams** in `corpus/v1/test-book/*.book_truth.json` was checked against unescaped `<p>` text in `unspine` v3 and `pdf_craft` (with visual PDF confirmation on representative failures):

| Classification | Seams (`/33`) | Book-Weighted Pts (`/20`) | Share of Missing `14.75` | Examples |
|---|---:|---:|---:|---|
| **HIT (correctly scored)** | `9` | `5.25` | — | `geo` `[1,2,3]`, `olm` `[4]`, `ruri` `[3]`, `pcr` `[1]`, `cap` `[0,1]`, `wp002` `[3]` |
| `GT_NONPROSE` (table/title/bullet) | `6` | `3.25` | `22.0%` | `geo` `[0,4]` (Table 3 caption, table row), `olm` `[0]` (PDF transform matrix figure), `ruri` `[0]` (table note), `pcr` `[0]` (ref URL → EN H1 title), `cap` `[3]` (semicolon bullet item) |
| `GT_HF` (running header as `head`) | `4` | `2.00` | `13.6%` | `matcha` `[0,1,3,4]` (`専門家が平易化した記事を用いたやさしい日本語パラレルコーパス`) |
| `GT_FN` (footnote URL as `tail`) | `3` | `1.50` | `10.2%` | `matcha` `[2]` (fn 12), `ruri` `[1,4]` (fn 15, fn 26 URLs) |
| `GT_SKIP` (truncated non-seam) | `1` | `0.50` | `3.4%` | `cap` `[2]` (p5 actually ends sentence `显式检验。`, p6 starts new paragraph `边界有四条。`) |
| `METRIC_BYTEGAP` (stitched! byte gap > 20) | `3` | `1.50` | `10.2%` | `wp002` `[0,2,4]`: **both `unspine` and `pdf_craft` merged into one `<p>`**; GT skipped line 1 (`37–39` chars < `45` heuristic) and `book.rs` checked UTF-8 **byte** gap `<= 20` (`109–111` bytes > `20`)! |
| `METRIC_PUNCT` (stitched! `．` vs `.`) | `1` | `0.50` | `3.4%` | `ruri` `[2]`: stitched verbatim in `p26`, rejected because `とした.` used ASCII `.` instead of fullwidth `．` |
| **`ENG_SPLIT` (real split in EPUB)** | `5` | `4.50` | `30.5%` | `olm` `[1,2,3]` (`SPLIT(d=1)`), `cap` `[4]` (`SPLIT(d=1)` inside callout), `travel` `[0]` (split in EN `ch-002`, though stitched in KO `ch-001`!) |
| **`ENG_ORDER` (real heading leak)** | `1` | `0.50` | `3.4%` | `wp002` `[1]`: `貳、理論基礎與文獻回顧` leaked between `分析命` and `題。` |
| **Total** | **`33`** | **`20.00`** | **`100.0%`** | **GT+Metric = `9.75` pts (`66.1%` of missing) · Real Engine = `5.00` pts (`33.9%` of missing)** |

- **Valid prose-only stitch accuracy:** Excluding the 14 invalid GT seams and fixing the 4 already-stitched metric bugs yields **`13 / 19 = 68.4%`** (unweighted mean across the 7 books with `>= 1` valid seam = **`67.4%`**; `book_ja_matcha_scan` has `0` valid seams).
- **Exact root cause in `corpus/v1/fetch_book_corpus.py`:** `head = p_to[1] if len(p_to[0]) < 45 else p_to[0]` treats any short CJK body line (`30–39` Chinese chars) as a running header and skips it, while `p_to[0]` running headers `>= 45` bytes or secondary header lines slip through. And `len(ln) >= 12` drops dangling 2-char tails like `題。` (`wp002` p3).
- **Exact root cause in `crates/unspine-eval/src/book.rs`:** Lines 407–420 use `after.find(&head_c)` returning **UTF-8 byte offset** and compare `hi <= 40` (`<= 13` CJK chars) and `hi <= 20` (`<= 6` CJK chars). On `wp002` and `c_zht_bureaucracy_scan`, 30–39 CJK chars = `90–111` bytes, falsely rejecting merged paragraphs for every tool including `pdf_craft`.

---

## 2. 30 Audited Concrete Cases (`C01`–`C30`)

Root categories: `GT_ARTIFACT` (12) · `METRIC_BUG` (6) · `BOOK_STRUCTURE_ERR` (5) · `ROUTING_PREPROC_ERR` (4) · `MODEL_CAPACITY_ERR` (3).

| ID | Source Doc / Page(s) | Metric / Score | Visual Evidence (PDF PNG vs GT JSON vs EPUB XHTML) | Root Category | Exact Fix |
|---|---|---|---|---|---|
| `C01` | `book_en_geodiffusion` p1–2 | TOC F1 `0.267` (R `0.333`, P `0.222`) | `ch-001.xhtml` contains `<h1>1 INTRODUCTION</h1>`, yet `nav.xhtml` omits it (keeps only first `<h1>` per spine file). `2, 3, 5` missed; `3.3` nested under `4 EXPERIMENTS`. | `BOOK_STRUCTURE_ERR` | Emit **all** `<h1>`–`<h3>` headings in document order into `nav.xhtml`, not just first `<h1>` per spine file; enforce monotonic heading hierarchy. |
| `C02` | `book_en_olmocr` p2–4, p15+ | TOC F1 `0.521` (R `0.792`, P `0.388`) | 4 of 5 missed GT entries (`Crawling PDFs`, `Model Training`, `Scoring`, `Cost Evaluation`) exist as `<h3>` but are excluded from `nav.xhtml`. Duplicates appear (`Cost Estimates...` and `B Cost Estimates...`). | `BOOK_STRUCTURE_ERR` | Deduplicate adjacent/unnumbered-vs-numbered headings when building `nav.xhtml`; match nav depth to document outline depth. |
| `C03` | `book_ja_matcha_scan` p4, p10 | TOC F1 `0.381` (R `0.800`, P `0.250`) | Visual p4 clearly shows `3 MATCHA コーパスの構築` (recovered), while `4 MATCHA コーパスの分析` was missed between `3.3` and `4.2`. | `BOOK_STRUCTURE_ERR` | Recover missing numbered section headings via whole-book sequence check (`3.x` → `4.2` gap flags missing `4`). |
| `C04` | `book_ja_ruri` p1–3 | TOC F1 `0.267` (R `0.667`, P `0.167`) | GT `expected_chapters` has only `['1 はじめに', '4 まとめ', '参考文献']` — omits entire chapters 2 & 3 and subsections (`2.1`, `3.1`, etc.). *(Secondary: `1 はじめに` is `<h1>` but dropped from `nav.xhtml`.)* | `GT_ARTIFACT` | Build v2 book TOC GT from authoritative source EPUB/HTML outline or manually audited full heading tree (`H1` and `H1–H2` separately). |
| `C05` | `book_ko_phwr_travel_scan` p5 | TOC F1 `0.154` (R `0.333`, P `0.100`) | Verified in `book_ko_phwr_travel_scan.book_truth.json`: `1. 일반 정보`, `2. 최근 여행 정보`, `3. 여행 전 정보 획득 및 예방접종`, `4. 임상 정보` are checklist items inside **Table 1** (`표 1. 건강정보 수집 목록`), not chapters. Real headings (`초록`, `ABSTRACT`) scored `2/2`. | `GT_ARTIFACT` | Exclude table interiors when deriving chapter GT; annotate chapters from visual audit or source XML/EPUB. |
| `C06` | `book_zh_hans_capproxies` p50+ | TOC F1 `0.159` (R `0.556`, P `0.093`) | `'18 结论'` **is** in `nav.xhtml` verbatim, yet `compute_toc_f1` scored `sim=0.40 < 0.65` because `CHAPTER_PREFIX_RE` fails to strip bare numeric prefix `18 ` and `contains_bonus` requires `short.chars().count() >= 4` (`结论` is 2 chars). *(Secondary: `摘要`, `1 引言` are `<h3>`.)* | `METRIC_BUG` | Strip leading numeric/CJK section markers (`^\d+(?:\.\d+)*\s+`, `^第[0-9一二三四五六七八九十]+[章節]`) and allow `contains_bonus` for 2–3 char CJK labels when exact-token matched. |
| `C07` | `book_zh_hant_wp002` p1–32 | TOC F1 `0.727` (R **`1.000`**, P `0.571`) | `fetch_book_corpus.py` capped `extract_outline_chapters()` at `titles[:24]`, truncating right at `肆、四、小結` and omitting `伍`, `陸`, `柒`. `unspine` recovered all 24/24 plus 18 valid remaining sections. | `GT_ARTIFACT` | Remove arbitrary `[:24]` cap and compare TOC strictly at matching hierarchy depth (`H1` vs `H1`, `H1–H2` vs `H1–H2`). |
| `C08` | `c_zhs_web6_whitepaper` p1–31 | TOC F1 **`1.000`** (`20/20` pts!) | `expected_chapters` is `[]` (0 entries). `compute_toc_f1` returns `1.0` unconditionally, awarding a free `20/20` points regardless of `65` emitted nav entries. | `METRIC_BUG` | Never treat empty `expected_chapters` as `1.0`; either omit from denominator or fail corpus validation gate (require non-empty audited TOC for multi-page books). |
| `C09` | `book_zh_hant_wp002` p1–2, p4–5, p7–8 | Stitch `0.20` (`1/5`), actually **`4/5`** | Rendered `wp002_p1_2-01/02.png`: p2 line 1 (`與民眾陳情等...`, `37` chars) was skipped by `len < 45` heuristic. **Both `unspine` and `pdf_craft` merged it seamlessly** (`cgap=37..39`), but `book.rs` checks **UTF-8 byte offset** `<= 20` (`109–111` bytes > `20`)! | `METRIC_BUG` | Fix `book.rs` to measure **char/grapheme** gap (not UTF-8 bytes) and fix GT builder to never skip prose lines via length `< 45`. Better: verify adjacent sentence tokens from exact source EPUB/HTML. |
| `C10` | `c_zht_bureaucracy_scan` p11–13 | Stitch `0.333` (`2/6`), actually **`4/6`** | Rendered `bur_p11_12-11/12.png`: p12 line 1 (`例多到用不完...`, `31` chars) skipped by GT; `unspine` stitched both seams 1 & 2 into single `<p>` tags (`bgap=93, 90 > 20` bytes). | `METRIC_BUG` | Same `book.rs` byte-offset fix + eliminate `< 45` heuristic in `fetch_layer_c_books.py`. |
| `C11` | `book_ja_matcha_scan` p3–4, 5–6, 7–8, 9–10 | Stitch `0.00` (`0/5`) | Rendered `matcha_p4-04.png`: top line `専門家が平易化した記事を用いたやさしい日本語パラレルコーパス` is the **running page header**. `4/5` seams used it as `seam.head`; seam 2 used footnote 12 as `seam.tail`. Stripping H/F properly guarantees `0%` stitch! | `GT_ARTIFACT` | Construct cross-page seams exclusively from verified body-prose continuation pairs (never running H/F, footnotes, captions, or tables). |
| `C12` | `book_en_geodiffusion` p6–7, p15–16 | Stitch `0.60` (`3/5`), valid **`3/3`** | Rendered `geo_p6_7-07.png`: top of p7 is `Table 3: Comparison of generation trainability on NuImages`. Seam 4 `head` is `'Real w/ Query Layout'` (table row). Neither is a cross-page prose continuation. | `GT_ARTIFACT` | Same: derive seams from exact source paragraph boundaries spanning page breaks. |
| `C13` | `book_ko_phwr_pcr` p9–10 | Stitch `0.50` (`1/2`), valid **`1/1`** | Rendered `pcr_p9_10-09/10.png`: p9 ends with Korean-paper Ref #32 URL; p10 begins the **English translation paper** (`Overview of PCR-based Diagnostic Assays for`). Merging them would be a catastrophic bug. | `GT_ARTIFACT` | Never create seams across H1/title/language boundaries or ending on reference URLs. |
| `C14` | `book_ja_ruri` p7–8 | Stitch `0.20` (`1/5`), valid **`2/2`** | `unspine` stitched seam 2 verbatim into `p26`, except ASCII `.` replaced fullwidth `．` in `とした.`. Exact-substring match in `book.rs` rejected the entire seam. *(Seams 0,1,4 are table note / fn URLs = `GT_ARTIFACT`.)* | `METRIC_BUG` | Use punctuation-folded / fuzzy similarity (`NES >= 0.90` across the seam window) inside `compute_cross_page_stitch_rate` instead of brittle exact substring matching. |
| `C15` | `book_en_olmocr` p7–10 | Stitch `0.20` (`1/5`), valid `1/4` | Rendered `olm_p8_9-08/09.png`: p8 ends mid-sentence `...As shown`; p9 opens `in Table 5, replacing...` (above Table 5 float). `unspine` left seams 1, 2, 3 as `SPLIT(d=1)`. (`pdf_craft` stitched seam 3.) | `BOOK_STRUCTURE_ERR` | Add cross-page paragraph stitcher (LLM/heuristic boundary check across page-break float interruptions like top-of-page tables). |
| `C16` | `book_zh_hans_capproxies` p13–14 | Stitch `0.40` (`2/5`), valid `2/3` | Rendered `cap_p13_14-13/14.png`: callout box splits mid-word across pages (`前十门占七` ‖ `成）。因此...`). `unspine` left it `SPLIT(d=1)`. | `BOOK_STRUCTURE_ERR` | Extend cross-page stitcher to detect CJK unpunctuated mid-clause endings inside shaded callout boxes as well as prose. |
| `C17` | `c_zhs_web6_whitepaper` p5–6 & ref pages | NES `0.343`, Stitch `0/4` (`0%`) | Verified `226` **Kangxi Radicals** (`U+2E80–2FDF`, e.g., `⾮`, `⾏`, `⽤`, `⼾`) directly inside `.book_truth.json` (`200` in ref pages + `26` in seams). `unspine` normalized them to standard CJK (as required by `zero_kangxi`!), causing massive self-inflicted mismatch. Rendered `web6_p5-05.png` is spotless digital PDF. | `GT_ARTIFACT` | Normalize GT text through the same Kangxi→CJK compatibility table (and/or re-extract GT without PDF font-cmap Kangxi radicals). Also verify `zero_kangxi` is never penalized by raw GT! |
| `C18` | `ws_ko_b87a882c70_p1_8` p1–3 | Layer B KO CER **`8.460`**, NES `0.100` | Rendered `ko_b87_p1-1.png`: spotless born-digital Supreme Court ruling (`NativeFastPath`, `$0.00`). EPUB has `2,022` chars across 3 pages; GT has only `215` chars (**`9.40×` ratio**), skipping the entire case caption (`사건... 원고... 피고...`) and pages 2–3! | `GT_ARTIFACT` | Align every Layer B doc strictly to exact full-page GT (verify `0.8 <= ep_len/gt_len <= 1.25` during corpus QA before freezing). |
| `C19` | `phwr_ko_digital_671` p1–2 | Layer B KO CER **`3.345`**, NES `0.227` | Rendered `ko_671-1/2.png`: p1 is Korean (`영양소 섭취기준...`, near-perfect extraction!), p2 is full English `QuickStats` translation. GT holds p1 only (`417` chars vs EPUB `1,805` chars, **`4.33×`**). *(Secondary: p2 English chart triggered `vlm_length_exhausted` → `NativeFastPath`.)* | `GT_ARTIFACT` | Include both KO & EN pages in GT (or slice PDF to p1 only). Separately diagnose `vlm_length_exhausted` reasoning loop on sparse chart pages. |
| `C20` | `phwr_ko_digital_691` p1–2 | Layer B KO CER **`3.423`**, NES `0.223` | Rendered `ko_691-1.png`: exact duplicate pattern of `C19` (`459` vs `2,021` chars, **`4.40×`**). Also `opf_lang=en` (bilingual document dominated by p2 English char count) and `vlm_length_exhausted` on p2. | `GT_ARTIFACT` | Same bilingual GT fix; also detect primary language from title/p1 rather than English-weighted byte count. |
| `C21` | `ws_ko_091920082a_p7_12` p1–3 | Layer B KO CER **`2.239`**, NES `0.302` | Rendered `ko_091-1/2.png`: Yun Dong-ju vertical-rl poetry. GT holds only p1 `序詩` (`134` chars); 3-page PDF includes p2 `自畫像` (under a **giant red collector seal!**) + p3 (`430` chars, **`3.21×`**). `muse-ember-1.1` read straight through the red seal with minor typos (`살모퉁이를 돌아본가`, `떨치고`). | `GT_ARTIFACT` | Transcribe all pages in the sliced PDF; keep a separate stamped/degraded archaic vertical Hangul slice with full GT. |
| `C22` | `ws_ko_f7e31e2235_p31_39` p1–3 | Layer B KO CER **`0.815`**, NES `0.185` | Rendered `ko_f7e_p1-1.png`: 1512 *Samguk Yusa* woodblock print (`1512년 규장각본`, pure vertical classical Hanja, zero Hangul on page). **Mixed cause:** Wikisource GT includes modern KO translation (`2,806` chars vs `619` EPUB, **`0.22×`** → `GT_ARTIFACT`), AND `muse-ember-1.1` made real Hanja OCR errors (`膺將命` vs `膺符命`, `能兼大變` vs `能乗大變`, `何出圖` vs `故河出圖`, `湯公` vs `沛公`, `周虎王` vs `周武王`) + `opf_lang=zh-Hant`. | `MODEL_CAPACITY_ERR` | Separate Hanja-only GT from Wikisource modern translations; test `muse-spark-1.3` / `muse-wonder-1.0` on classical woodblock Hanja in `T1-ORACLE`. |
| `C23` | `ws_ko_21a5964e48_p34_42` p1–3 | Layer B KO CER `0.246`, NES `0.754` | Rendered `ko_21a_p1-1.png`: 1920s vertical 2-tier Hangul print (*Ben-Hur*). **Clean GT** (`0.95×` length ratio)! Reading order followed vertical-rl accurately, but `muse-ember-1.1` made genuine archaic-Hangul OCR errors: `멧살라`→`벳살라`, `약탈자`→`약할자`, `퇴보`→`회보`, `이제알었네`→`이츰알었네`, `이로써는`→`인으로 썰은`. | `MODEL_CAPACITY_ERR` | Keep in hard-page Korean bench! Evaluate DPI bump (`200→300`), vertical column cropping, and `muse-spark-1.3` / `muse-wonder-1.0` ladder. |
| `C24` | `olmocr_en_multi_column_0ef4ec7ec8` p1 | Layer B EN CER **`2.528`**, NES `0.245` | Rendered `en_mc_p1-1.png`: textbook 2-column academic paper routed to `NativeFastPath` (`nf=1, vlm=0`). Extracted lines **interleave left and right columns horizontally** (`"but oper- rent existing models for language generation, gesates at the phrase level..."`). *(Also partial GT: `3.35×` length.)* | `ROUTING_PREPROC_ERR` | Gate `NativeFastPath` strictly against multi-column x-gutter detection (never bypass VLM/XY-cut on 2-column layouts without column-aware extraction). |
| `C25` | `olmocr_en_old_scans_5808765c72` p1 | Layer B EN CER **`1.000`**, NES **`0.000`** | Rendered `en_old_p1-1.png`: legible 1862 cursive letter (`St. Louis January 10, '62 — Dear Sir, My rent due 19th Dec...`). `plan_page` routed directly to `FixedLayoutRaster` (`vlm=0, transcription_usd=0.0`), emitting empty text (`ep_len=1`). Internal Tier-1 verifier flagged `p_complete=0.125`, `fidelity=0.82/4.00`, `pending_review`. | `ROUTING_PREPROC_ERR` | Never short-circuit readable document scans straight to `FixedLayoutRaster` with zero VLM attempt; attempt transcription first and fallback only on repeated failure/verification loss. |
| `C26` | `odb_zh_hant_research_repor_0da5ee88f572` p1 | Layer B ZH-Hant CER **`1.000`**, NES **`0.000`** | Rendered `zht_rep_p1-1.png`: spotless **born-digital** financial table (2012 bank report, p. 199). Routed straight to `FixedLayoutRaster` (`degraded: raster_fallback`, `vlm=0, nf=0`, `opf_lang=en`), emitting `0` text and `0` tables! | `ROUTING_PREPROC_ERR` | Fix routing trigger for dense digital tables; route high-table-density digital pages to VLM/structured table extraction instead of silent rasterization. |
| `C27` | `c_ko_phwr_translate` (31p, Layer C live) | Book/100 **`0.00`** (`exit 124` timeout) | Rendered `c_ko_p1-01.png`: clean born-digital KDCA PHWR 2026 Korean paper. `state.json` shows `23/31` pages completed in `1,254s` (`~54.5s/p`, max `97.2s`). `events.jsonl` shows `d1.3-ultra plan_page` (often `2×`) + `muse-ember-1.1` (`819` reasoning tok/p avg!) + `tier1_verify` + `tier1_crop_halo` + `2–3` `vlm_tile` calls per page. | `ROUTING_PREPROC_ERR` | Increase page concurrency + route clean single/two-column born-digital Korean PDFs to fast text/column extractor (or drop Decisions loop + cap reasoning effort on digital pages). |
| `C28` | `ws_ja_347b16c434_p26_35` p1–3 | Layer B JA CER **`20.093`**, NES `0.041` | Rendered `ja_347_p1-1.png`: 1889 Meiji Official Gazette vertical-rl law. `unspine` transcribed `3,276` chars cleanly (`第二十六條..第八十五條`), while Wikisource GT had only `2` blocks / `152` chars (**`21.55×`** length ratio)! | `GT_ARTIFACT` | Re-align/discard partial-snippet Wikisource slices in v2 corpus; enforce full-page GT completeness QA gate. |
| `C29` | `odb_zh_hans_colorful_textb_752ef6c4b394` p1 | Layer B ZH-Hans CER `0.824`, NES `0.180` | Rendered `zh_chem_p1-1.png`: colorful chemistry textbook page. **Three flaws:** GT covers top 2 paragraphs only (`548` vs `1,201` chars, `2.19×`); GT uses LaTeX `$ +\frac{8}{3} $` while EPUB emits `+8/3`; GT itself has OCR typo `Fe0` (digit zero!). | `METRIC_BUG` | Add math-expression canonicalization (or separate math scoring) and audit ODB GT for OCR typos (`Fe0`) and missing sidebars/tables. |
| `C30` | `ws_zh_hant_4e395793d3_p4_11` p1–3 | Layer B ZH-Hant CER **`7.660`**, NES `0.107` | Rendered `zht_4e3-1.png`: vertical TOC of *Communist Manifesto*. Top horizontal stroke `一` IS visibly faded/clipped across all 4 columns (`八七二年`..`八九〇年`); `unspine` dropped `一` and emitted `…………` dot leaders (failing `zero_dot_leaders`). *(Also `8.01×` GT artifact: GT holds p1 TOC only = `110` chars vs 3p `881` chars.)* | `MODEL_CAPACITY_ERR` | Add TOC dot-leader stripping before emission + keep faint-glyph scan slice (with full 3p GT) for VLM ladder evaluation. |

### Corroborating Cases (Beyond Primary 30)

| Doc | Metric | Finding |
|---|---|---|
| `olmocr_en_headers_footers_34e2361c1a`, `ws_zh_hant_10d686158c_p4_8`, `olmocr_en_table_tests_663e413deb` | Mean CER **`83.976`** (56 docs), **`204.008`** (16 docs) | All three have `gt_len == 0` (`ep_len = 3,870 / 1,804 / 136`). `dist / gt_len.max(1)` produces single-doc CERs of `~100` to `~3,800`, destroying the macro-mean! |
| `ws_ko_805106dfda_p6_13` | Layer B KO CER `0.805` | Rendered `ko_805_p1-1.png`: 1512 *Samguk Sagi* Jeongdeok woodblock (pure vertical Hanja, zero Hangul). Identical pattern to `C22`: `0.22×` length (GT adds modern KO translation) + real Hanja errors (`南州`/`下校`/`嘉歐`/`穀正`/`亦牙`/`景德壬`) + `opf_lang=zh-Hant`. |
| `ws_ko_5f5343e949_p10_18` | Layer B KO CER **`0.055`**, NES **`0.947`** | Control case: clean modern digital Constitutional Court ruling (`NativeFastPath`, `$0.00`, `1.03×` GT ratio) — confirms modern digital Korean works well when GT is aligned and layout is 1-column! |
| `book_ko_phwr_pcr` (TOC) | TOC F1 `0.250` (R **`1.000`**, P `0.143`) | Bilingual KO+EN paper; GT only lists 2 EN chapter headings. |
| `book_ja_ruri` (seams 0, 1, 4) | Stitch `0.20` (`1/5`) | Rendered `ruri_p5_6-05.png`: bottom line of p5 is footnote #15 URL (`https://build.nvidia.com/...`), wrongly chosen as `seam.tail`. |
| `book_ko_phwr_travel_scan` (seam 0) | Stitch `0.00` (`0/1`) | Rendered `travel_p19_20-19.png`: Ref #14 genuinely split in EN `ch-002` (though stitched in KO `ch-001`) + missing `"14. "` marker. |
| `c_en_gazemem` (seam 2 + TOC) | Stitch `1/6`, TOC F1 `0.489` | Rendered `gaze_p8_9-08.png`: `seam.tail` ends at col-1 bottom (continues in col-2!), jumping to p9 bibliography. TOC leaks body fragment `'lenge is deciding...'`. |
| `c_ja_soccer_thesis` (TOC) | TOC F1 `0.293` (R **`1.000`**, P `0.171`) | Truncated GT (`'第1章 序'`, `'第4章 実'`) + 6 top-level chapters vs 35 emitted subsections. |
| `c_zht_bureaucracy_scan` (TOC) | TOC F1 `0.694` (R `0.895`, P `0.567`) | Real nav leaks: dot-leader line `終章…383` and filename `c_zht_bureaucracy_scan`. |
| `phwr_ko_scan_{344,660,757,1262}` | Excluded from official 56 | 3-page slices of 14-page papers (unaligned); only `17–20 / 47–48` GT blocks match as expected. |

---

## 3. Concrete, Honest Fixes to `unspine-eval` (Zero Gaming)

Every fix below eliminates a proven bug without lowering quality standards or hiding real failures:

1. **Fix `compute_cross_page_stitch_rate` (`crates/unspine-eval/src/book.rs`):**
   - Measure **character/grapheme** offset (`pc[ti + tail_c.len()..].chars()`), **never** raw UTF-8 byte offset (`str::find`), so CJK characters are not penalized `3×` more harshly than ASCII.
   - Normalize CJK/ASCII punctuation equivalence (`．`↔`.`, `，`↔`,`, `；`↔`;`, `：`↔`:`, `＆`↔`&`) and strip leading list markers (`^\d+\.\s+`) before matching seam endpoints.
   - Also check adjacency with `NES >= 0.90` fallback inside a ±25-char window so a single OCR typo elsewhere on the line does not zero out a genuinely stitched paragraph.
   - **Corpus gate (v2):** Reject any seam whose `tail` is a URL/footnote/caption/table row or whose `head` matches a running H/F pattern or starts with a new `<h1>`/language switch. Derive seams from authoritative source EPUB/HTML paragraph spans crossing typeset page breaks.

2. **Fix `compute_toc_f1` (`crates/unspine-eval/src/book.rs`):**
   - **Empty GT guard:** When `expected_chapters.is_empty()`, exclude TOC from the weighted denominator (just like `reference_text_pages`) rather than awarding a free `1.000` (`20/20` pts).
   - **Prefix & short-CJK matching:** Extend `CHAPTER_PREFIX_RE` to strip bare numeric/hierarchical prefixes (`^\d+(?:\.\d+)*\s+`, `^第[0-9一二三四五六七八九十]+[章節节]\s*`, `^[壹貳參肆伍陸柒捌玖拾一二三四五六七八九十]+、`). Allow `contains_bonus` for 2–3 char CJK headings (`摘要`, `结论`, `序論`, `方法`) when the normalized label equals the stripped candidate.
   - **Hierarchy-matched F1:** Report **both** `H1-only TOC F1` (compared only against top-level chapters) and `Full-outline F1` (compared against full `H1–H2` or `H1–H3` GT). Never cap GT outlines at 24 entries.
   - **Keep noise penalties honest:** Retain a strict precision penalty for real FP nav garbage (dot leaders, body sentence fragments, filenames, duplicate titles).

3. **Fix `CER` aggregation & `canonicalize_cjk_text` (`crates/unspine-eval/src/metrics.rs`):**
   - **Zero-GT guard:** Do **not** include `gt_len == 0` docs in macro-mean CER (`dist / gt_len.max(1)` blows up to `3,870.0`). Report **both** median CER (robust to outliers) and length-weighted micro CER (`Σ dist / Σ |gt|`), while separately reporting false-positive hallucination chars on empty-GT docs!
   - **Kangxi/Compatibility folding in evaluation:** Fold Kangxi Radicals (`U+2E80–2FDF`) to their unified CJK equivalents inside **eval canonicalization only** (while keeping the `zero_kangxi` binary assertion strictly enforced on tool outputs!), so tools that clean Kangxi radicals are never punished against dirty PDF-extracted GT.
   - **Strict v2 GT completeness gate:** Before freezing `corpus/v2/FROZEN_V2.sha256`, verify every document has exact page-level alignment (`0.80 <= oracle_len / gt_len <= 1.25` when verified) and zero untranscribed pages, missing translations, or unstripped running headers.
   - **Add `math_mode` / LaTeX normalization** for formula-heavy pages (or score math expressions separately from prose CER).

---

## 4. Immediate Engineering Priorities Unlocked by This Audit

In priority order (strictly separating **real engine bugs** from audit noise):

1. **Fix `NativeFastPath` & `FixedLayoutRaster` routing (`ROUTING_PREPROC_ERR`)**:
   - Never route 2-column PDFs to horizontal line-interleaving `NativeFastPath` (`C24`).
   - Never short-circuit readable scans (`C25`) or crisp digital tables (`C26`) directly to textless `FixedLayoutRaster`.
   - Fix `c_ko_phwr_translate` `1,200s` timeout (`C27`) via page concurrency + fast column-aware digital path (eliminating redundant `2× plan_page` + `819` reasoning-token VLM calls on clean digital pages).
2. **Fix `nav.xhtml` builder & TOC hygiene (`BOOK_STRUCTURE_ERR`)**:
   - Emit **all** `<h1>`–`<h3>` headings in document order (not only first `<h1>` per spine file — `C01`), deduplicate duplicate entries (`C02`), strip dot leaders (`C11`/`C30`), and reject filenames/body fragments (`C11`/`C12`).
3. **Fix real cross-page stitching (`BOOK_STRUCTURE_ERR`)**:
   - Handle mid-sentence splits interrupted by floating top-of-page tables (`C15`), callout boxes (`C16`), and cross-page references (`travel_scan`), and prevent heading insertion mid-sentence (`wp002` seam 1).
4. **Target real model bottlenecks (`MODEL_CAPACITY_ERR`)**:
   - Test `muse-spark-1.3` / `muse-wonder-1.0` + DPI/cropping on genuinely hard Korean/CJK scans (`C22` woodblock Hanja, `C23` 1920s vertical archaic Hangul, `C30` faint glyphs) in `T1-ORACLE`.
   - Diagnose `vlm_length_exhausted` on sparse PHWR English chart pages (`C19`/`C20`).
5. **Do NOT waste budget chasing the ~66% phantom gap** on `corpus/v1/test-book` — re-evaluate architecture candidates on exact-GT `corpus/v2` with the fixed `unspine-eval`.
