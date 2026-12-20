# Independent Visual GT v2.1 Audit & True A5 Test Sealing (`P1-A5-AUDIT-AND-SEAL`)

> **Date:** 2026-12-20  
> **Branch:** `m2/p1-2b-test-gt`  
> **External API Spend:** `$0.00` (`0` LLM API calls; strict visual blindness — no model predictions or benchmark outputs inspected)  
> **Audited Pages:** **38 distinct pages** rendered at 150 DPI (`pdftoppm -png -r 150`) and visually audited side-by-side against `.truth.json`:  
> - **Core 32-Page Audit (existing v2.1 `real_public`):** `16` `dev` pages (covering all `13/13` `real_public` dev books, including all `5` authentic 0-char real scans) + `16` `test` pages (`2` pages from each of the `8` original `real_public` test books).  
> - **Extended +6-Page Audit (new `>= 60p` long `test` stratum):** `2` pages from each of the `3` newly added `>= 60`-page `real_public` test documents (including a `66`-page authentic 0-char real-world Korean scan) verified before sealing.  
> **Active Seal Lockfile:** `corpus/v2/FROZEN_V2.1.sha256` (`54` files = `27` PDFs + `27` `.truth.json`; SHA-256 `42bf156c4d9fa4a6745d1115880292bc7562cc45d75a37f735d2261e8388aafa`)

---

## 1. Executive Summary: Residual GT Defect Rates (Before vs. After Fixes)

Every audited page was checked across all four evaluation dimensions implemented in `crates/unspine-eval/src/book.rs` (`eval-ruler-v2.1`):
1. **`reference_text_pages` (Text):** missing lines/clauses, mid-paragraph truncation (which breaks `compute_sampled_text_nes` fallback matching), garbled CJK/Hanja/Hangul glyphs, leaked section numbers or headers/footers, and 2-column interleaving.
2. **`sample_cross_page_seams` & `negative_non_stitch_seams` (Seam):** false-negative continuations, footnote-contaminated endpoints, and Hangul/glyph mismatches against the rendered page.
3. **`toc_hierarchy` & `expected_chapters` (TOC):** missing headings/L3 subheadings visible on audited pages, Hanja/Hangul script mismatches, and mismatched/hallucinated titles.
4. **`running_hf_patterns` (H/F):** live false-positive collisions on clean body prose, unanchored heading collision risks, brittle separator glyphs, and redundant subset-duplicate regexes that double-count single leaked headers/footers under `compute_hf_leak_rate`.

### 1.1 Core 32-Page Residual Defect Rate (`16 dev + 16 existing test`)

| Dimension | `dev` Before (`n=16`) | `dev` After* (`n=16`) | `test` Before (`n=16`) | `test` After (`n=16`) | Combined Before (`n=32`) | Combined After (`n=32`) |
|---|---:|---:|---:|---:|---:|---:|
| **Text (`reference_text_pages`)** | `6 / 16` (`37.5%`) | `0 / 16` (`0.0%`) | `3 / 16` (`18.8%`) | `0 / 16` (`0.0%`) | `9 / 32` (`28.1%`) | `0 / 32` (`0.0%`) |
| **Seam (`+` / `-` cross-page)** | `2 / 16` (`12.5%`) | `0 / 16` (`0.0%`) | `0 / 16` (`0.0%`) | `0 / 16` (`0.0%`) | `2 / 32` (`6.3%`) | `0 / 32` (`0.0%`) |
| **TOC (`toc_hierarchy` / chapters)** | `2 / 16` (`12.5%`) | `0 / 16` (`0.0%`) | `1 / 16` (`6.3%`) | `0 / 16` (`0.0%`) | `3 / 32` (`9.4%`) | `0 / 32` (`0.0%`) |
| **H/F — Substantive (collision / brittle)** | `2 / 16` (`12.5%`) | `0 / 16` (`0.0%`) | `2 / 16` (`12.5%`) | `0 / 16` (`0.0%`) | `4 / 32` (`12.5%`) | `0 / 32` (`0.0%`) |
| **H/F — Redundant duplicate regex** | `6 / 16` (`37.5%`) | `0 / 16` (`0.0%`) | `4 / 16` (`25.0%`) | `0 / 16` (`0.0%`) | `10 / 32` (`31.3%`) | `0 / 32` (`0.0%`) |
| **H/F — Total (all H/F defects)** | `8 / 16` (`50.0%`) | `0 / 16` (`0.0%`) | `6 / 16` (`37.5%`) | `0 / 16` (`0.0%`) | `14 / 32` (`43.8%`) | `0 / 32` (`0.0%`) |
| **Any Substantive Defect (page-level)** | `10 / 16` (`62.5%`) | `0 / 16` (`0.0%`) | `6 / 16` (`37.5%`) | `0 / 16` (`0.0%`) | `16 / 32` (`50.0%`) | `0 / 32` (`0.0%`) |
| **Any Defect Incl. H/F Dedup (page-level)** | `15 / 16` (`93.8%`) | `0 / 16` (`0.0%`) | `9 / 16` (`56.3%`) | `0 / 16` (`0.0%`) | `24 / 32` (`75.0%`) | `0 / 32` (`0.0%`) |

\* `dev` fixes are packaged in an isolated apply script (dry-run verified on all 13 `dev` `real_public` files with `0` HF collisions) so the coordinator can apply them cleanly to `main` without mixing `dev` edits into the sealed-test branch commit. All `test` fixes were applied directly prior to `age` encryption and verified at `0 / 22` residual defects across all audited test pages (`16` original + `6` new long-doc pages = **`38` total audited pages**; `0 / 38` = `0.0%` after fixes).

---

## 2. Dev Split Detailed Audit Findings (`16` Pages Across All `13` `real_public` Dev Books)

| # | `book_id` | Page | Text | Seam | TOC | H/F | Exact Visual Finding & Patch Specification |
|---|---|---:|---|---|---|---|---|
| 1 | `v2d_real_ko_althusius_scan` | p1 | OK | OK | **DEFECT** | OK | Printed L1 heading on scan uses Hanja `I. 문제의 提起`; GT wrote Hangul `I. 문제의 제기`. Update both `expected_chapters[0]` and `toc_hierarchy[0].title` to `I. 문제의 提起`. |
| 2 | `v2d_real_ko_althusius_scan` | p2 | **DEFECT** | OK | OK | OK | Double open-parenthesis typo `((10)` in `reference_text_pages` p2 (printed glyph is `(10)`). Replace `((10)` → `(10)`. |
| 3 | `v2d_real_ko_butterfly_ws_scan` | p2 | OK | **DEFECT** | OK | OK | `seam_p2_p3.tail` wrote `검은테떠들석팔랑`, disagreeing with both the 1947 scan image and p2 ref text (`검은태떠들석팔랑`). Fix `seam_p2_p3.tail` to `검은태떠들석팔랑`. |
| 4 | `v2d_real_ko_butterfly_ws_scan` | p3 | **DEFECT** | OK | OK | OK | Wikisource transcription misread Hanja `絹` (silk, 명주 견) as `細` twice (`細尾蝶` and `(細의膠質)`). Scan glyphs clearly show `絹` matching sericin/명주. Fix both occurrences to `絹尾蝶` and `(絹의膠質)`. |
| 5 | `v2d_real_ko_pm_whitepaper_scan` | p2 | **DEFECT** | OK | OK | OK | Omitted 5 lines (`《 '04.3.9 국무회의 》`, `《 '04.8.13 지시메모 》`, `《 '04.8.16 청와대 수석보좌관회의 》`, `《 '04.10.12 총리와 오찬 시 》`, and `- 이를 위하여,`), garbled 2 middle dots as `○` (`타협 ○ 협의과정` → `타협·협의과정`, `보상 ○ 지원` → `보상·지원`), and dropped leading year apostrophes (`'04.12.28일`, `'05.1.17일`). Restore full p2 text verbatim. |
| 6 | `v2d_real_ko_pm_whitepaper_scan` | p3 | **DEFECT** | OK | OK | OK | Entire bottom section `【 문서공개 내역 】` + 5 bullet items omitted from `reference_text_pages` p3 (despite `neg_p3_p4.tail` quoting bullet 5); mismatched closing corner bracket `「공공기관의정보공개에관한법률』` → `」`. Restore full p3 text verbatim. |
| 7 | `v2d_real_en_genzh_scan` | p4 | **DEFECT** | OK | OK | **DEFECT** | Text: 3 typos (`vacabulary.` → `vocabulary.`, `(eg. no change` → `(e.g. no change`, `words of morphemes` → `words or morphemes`). H/F: unanchored `'Relation to Other Works on Chinese'` collides with the L1 section heading on p4 if emitted as paragraph; anchor all running header regexes (`^\s*(?:\d{1,2}\s+)?...$`). |
| 8 | `v2d_real_zhs_hanzi1956_scan` | p3 | OK | OK | OK | OK | Clean (`0` defects; transitional 1956 simplified/traditional glyphs verified character-by-character). |
| 9 | `v2d_real_en_sae_annot` | p9 | OK | OK | OK | **DEFECT** | Redundant subset-duplicate header patterns (`Published as a conference paper at ICLR` + `Published\ as\ a\ conference\ paper\ at\ ICLR\ \d+`) double-count leaked p9 headers. Collapse into single `Published\s+as\s+a\s+conference\s+paper\s+at\s+ICLR(?:\s+\d+)?`. |
| 10 | `v2d_real_ja_vqa_gaze` | p4 | **DEFECT** | OK | OK | **DEFECT** | Text: stray section number `2.1 ` leaked onto paragraph start (`2.1 Visual Question Answering...` → `Visual Question Answering...`). H/F: unanchored `'自然言語処理'` **directly collides with clean body prose on p4** (false-positive HF leak), plus duplicate `Vol...` and paper-title patterns. Anchor `'^\s*自然言語処理\s*$'` & title, deduplicate `Vol`. |
| 11 | `v2d_real_ko_healing_agri_scan` | p4 | OK | OK | OK | **DEFECT** | Redundant subset-duplicate footer patterns (`자연치유와\s*심리사회연구` vs full journal regex; generic folio regex vs `-\ \d+\ -`) double-count leaked p4 footers. Deduplicate to 3 disjoint patterns. |
| 12 | `v2d_real_ko_local_creators` | p7 | OK | **DEFECT** | OK | **DEFECT** | Seam (verified against auxiliary p6 PNG): `neg_p6_p7` was contaminated by Footnote 4 on p6; actual p6→p7 body boundary is an unbroken cross-page sentence (`...지방소멸의 위기 상황은` → `우리 사회가 현재 직면한...`). Remove `neg_p6_p7` and add positive `seam_p6_p7`. H/F: deduplicate redundant `-\ \d+\ -` subset pattern. |
| 13 | `v2d_real_ko_phwr_walk_scan` | p11 | OK | OK | OK | **DEFECT** | Redundant subset-duplicate footer pattern (`Vol\ \d+,\ No\ \d+,\ \d+` alongside `Vol\.?\s*18...`). Keep single specific volume regex. |
| 14 | `v2d_real_ko_phwr_workforce` | p9 | OK | OK | OK | **DEFECT** | Redundant subset-duplicate footer pattern (`Vol\ \d+,\ No\ \d+,\ \d+` alongside `Vol\.?\s*18...`). Keep single specific volume regex. |
| 15 | `v2d_real_zhs_pubchoice` | p7 | OK | OK | **DEFECT** | OK | Visible L3 subheading `（4）相位干涉：公共政策的动态福利效应` on p7 (and 6 sibling L3 subheadings across pp. 5, 6, 10, 11) missing from `toc_hierarchy`. Add all 7 L3 entries (`13 → 20` entries). |
| 16 | `v2d_real_zht_steel_asean` | p6 | OK | OK | OK | **DEFECT** | Redundant subset-duplicate running header patterns (`貿易政策論叢` + `貿易政策論叢\ 第\ \d+\ 期`, `超越依賴與互賴` + full title). Collapse into anchored single-match regexes. |

---

## 3. Sealed Test Split Audit Summary (Aggregate / Structural Only — Zero Spoilers)

Per the A5 non-spoiler sealing rule, **no book titles, verbatim prose, seam quotes, or exact TOC strings** from any sealed test document are disclosed below.

### 3.1 Existing 8 `real_public` Test Books (`16` Audited Pages, `2` per Book)

- **Clean pages (`7 / 16`):** `4` of the `8` original `real_public` test books (`8` audited pages across `en`, `zh_hans`, `zh_hant`, plus `1` of `2` audited pages on `ja`) passed all four dimensions with `0` defects; `1` `ko` authentic scan page passed text/seam/TOC cleanly (only redundant H/F subset regex).
- **Text defects fixed (`3 / 16` pages across `2` authentic `ko` scan books):**
  - `1` scan page had a mid-sentence inline parenthetical clause omitted and its final 2 sentences truncated; both the parenthetical clause and full intact paragraph were restored directly from the 150 DPI PNG.
  - `2` scan pages had sampled paragraphs truncated mid-paragraph (2–4 sentences dropped per paragraph, which penalizes `compute_sampled_text_nes` whenever fallback Levenshtein scoring triggers) plus 1 quote-character mismatch; all affected paragraphs were expanded to full, visually verified intact paragraphs.
- **Seam defects (`0 / 16` pages):** All positive and negative seams touching the 16 audited test pages matched the rendered 150 DPI layouts accurately (`0` flips required).
- **TOC defects fixed (`1 / 16` pages; full-book remediation on `1` `ja` digital book):**
  - Visual inspection of an audited `ja` page exposed `3` visible L3 (`x.y.z`) subheadings missing from `toc_hierarchy`. A full-book structural verification of that PDF uncovered `4` mismatched/hallucinated L2 titles and `15` missing L2/L3 entries total (`14 → 29` entries, `0` hallucinated titles remaining).
- **H/F defects fixed (`6 / 16` pages across `3` `ko` books):**
  - `1` `ko` digital report (`2` audited pages) had an exact duplicate running-header pattern (double-counting leaks) and rigid single-glyph footer separators lacking optional whitespace/pipe tolerance; consolidated into `4` disjoint, separator-tolerant regexes with `0` body-prose collisions.
  - `2` `ko` books (`4` audited pages) had redundant subset-duplicate footer/volume regexes; deduplicated to disjoint single-match regexes.

### 3.2 Newly Added Long-Document (`>= 60p`) Real-Public Test Stratum (`+6` Audited Pages, `2` per Book)

To enforce `advice-26` long-document and authentic-scan coverage in sealed `test v2.1`, **3 non-overlapping open-license real-world documents (`>= 60` pages each; `223` pages total)** were added and visually audited (`2` pages each, plus adjacent seam-partner pages for the authentic scan) prior to sealing:
- `1` authentic 0-char real-world Korean flatbed scan (`66` pages, Public Domain; multi-level chapter/section hierarchy, mixed script, embedded table, cross-page prose stitches, verified `0` native text chars via `pdftotext`).
- `1` modern Korean digital research monograph (`91` pages, CC BY 4.0; multi-level hierarchy, dense tables & figures, cross-page prose stitches & non-stitch boundaries).
- `1` modern English open-access textbook (`66` pages, CC BY 4.0; 9 complete chapters, multi-level headings, tables, figures, running headers & footers).
- All `6` primary audited pages across these `3` books were verified at **`0 / 6` residual defects** before sealing.

---

## 4. True A5 Sealing & Non-Spoiler Sealed Test v2.1 Inventory

### 4.1 Fresh Synthetic Regeneration & Zero-Overlap Verification
- All **16 synthetic test books** (`synthetic_exact`) were regenerated from scratch via an external script (outside git, deleted after encryption) with **100% fresh domains, titles, chapter hierarchies, prose, tables, charts, footnotes, headers/footers, and cross-page seams**.
- Automated overlap audit against prior git history (`HEAD:corpus/v2/test/*.truth.json`): **`0` shared titles, `0` shared chapters, `0` shared seams, `0` shared sentences (`>= 16` chars)**, and **`0` HF collisions** on clean reference prose.
- Every synthetic book has `>= 1` positive cross-page seam and `>= 1` negative non-stitch seam; all scanned synthetic PDFs verified at `0` native text characters.

### 4.2 Rust Schema & Evaluator Verification
- **`unspine_eval::load_book_truth` (`BookTruthDoc` v2.1 schema):** **`27 / 27` OK** (`459` physical pages, `331` `toc_hierarchy` entries, `110` positive seams, `85` negative non-stitch seams).
- **`bench/research/eval_sealed_v2.py`:** updated to support `--test-dir` (both split `pdfs/`+`truth/` and flat layouts) and `--frozen-sha` (default `corpus/v2/FROZEN_V2.1.sha256`), strictly preserving the global `MAX_TOTAL_EVALS = 3` and per-candidate `MAX_EVALS_PER_CANDIDATE = 2` atomic lock on `sealed_v2_eval_log.jsonl`. Verified with `--verify-only` (`54/54 OK`, `0/3` sealed evals consumed) and `--self-test` (`PASS`).

### 4.3 Sealed Test v2.1 Stratum Breakdown (Non-Spoiler Metadata Only)

| Stratum Dimension | Category | Books | Book Share | Physical Pages | Page Share |
|---|---|---:|---:|---:|---:|
| **Total** | **Sealed Test v2.1 (`464` logical pages)** | **27** | **100.0%** | **459** | **100.0%** |
| **Track** | `synthetic_exact` (100% fresh v2.1 prose) | 16 | 59.3% | 128 | 27.9% |
| | `real_public` (8 audited + 3 new `>=60p`) | 11 | 40.7% | 331 | 72.1% |
| **Language** | `ko` (Korean) | **13** | **48.1%** | **272** | **59.3%** |
| | `en` (English) | 5 | 18.5% | 100 | 21.8% |
| | `ja` (Japanese) | 3 | 11.1% | 32 | 7.0% |
| | `zh_hans` (Simplified Chinese) | 3 | 11.1% | 29 | 6.3% |
| | `zh_hant` (Traditional Chinese) | 3 | 11.1% | 26 | 5.7% |
| **Scan Authenticity** | `digital_native` | 18 | 66.7% | 322 | 70.2% |
| | `authentic_real_scan` (`0` native chars) | **3** | **11.1%** | **92** | **20.0%** |
| | `synthetic_rasterized_scan` (`0` native chars) | 5 | 18.5% | 39 | 8.5% |
| | `synthetic_2up_spread_scan` (`0` native chars) | 1 | 3.7% | 6 *(11 log)* | 1.3% |
| **Page-Count Stratum** | `long (>= 60p)` (`66p` KO scan, `91p` KO digital, `66p` EN digital) | **3** | **11.1%** | **223** | **48.6%** |
| | `medium (11–59p)` | 10 | 37.0% | 132 | 28.8% |
| | `short (<= 10p)` | 14 | 51.9% | 104 | 22.7% |

### 4.4 Encrypted Supervisor Handoff Checksums (`age` Public-Key Encryption)

| Artifact | Scope | SHA-256 |
|---|---|---|
| `test_v2.1_pdfs.tar.gz.age` | `pdfs/` (`27` sealed PDFs + `SHA256SUMS`), encrypted to supervisor `age` pubkey | `e6fd2a52c17a9c7ac14f2364b2f88197e3c8033e8017e05a5a0e2e987584e916` |
| `test_v2.1_truth.tar.gz.age` | `truth/` (`27` sealed `.truth.json` + `SHA256SUMS`), encrypted to supervisor `age` pubkey | `bb2f6570753d48116d979367262a6564e083680ea9ac67a5ba09fe271bcaad25` |
| `corpus/v2/FROZEN_V2.1.sha256` | Combined hashes-only lockfile (`54` entries: `pdfs/*.pdf` + `truth/*.truth.json`) | `42bf156c4d9fa4a6745d1115880292bc7562cc45d75a37f735d2261e8388aafa` |

### 4.5 Git HEAD Hygiene
- Removed all `corpus/v2/test/*.truth.json` and legacy `corpus/v2/FROZEN_V2.sha256` from git tracking; added `corpus/v2/test/` to `.gitignore`.
- Stripped all test-split prose, specs, and curated truths from `corpus/v2/build_corpus_v2.py`, `corpus/v2/real_public_specs.py`, `corpus/v2/synth_content_*.py`, `corpus/v2/synth_chapters_extra_*.py`, and `corpus/v2/manifest.json` while verifying all `dev` generators remain 100% functional (`16` dev synthetic + `8` dev real_public specs).
- Deleted all plaintext staging directories, external test generators, and rendered test audit PNGs from `/tmp/`.
