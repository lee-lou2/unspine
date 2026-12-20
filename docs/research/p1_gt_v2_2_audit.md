# Independent Visual GT v2.2 Audit & Zero-History A5 Sealing (`A5-SEAL-V2.2`)

> **Date:** 2026-12-20  
> **Branch:** `m2/a5-seal-v2-2`  
> **External API Spend:** `$0.00` (`0` LLM API calls; zero model predictions or benchmark outputs inspected)  
> **Background (`advice-28`):** The previous `test_v2.1` encrypted bundles were preserved unchanged as `test_v2.1a_{pdfs,truth}.tar.gz.age`, and a 100% fresh, zero-git-history-exposure **`test_v2.2`** corpus (`27` books, `519` physical / `524` logical pages) was constructed strictly outside git using opaque non-spoiler book IDs (`v2t2_r01..r11`, `v2t2_s01..s16`). Full source provenance, licenses, URLs, DOIs, and raw source digests reside strictly inside the encrypted archive (`truth/PROVENANCE_V2.2.json`).  
> **Active Seal Lockfile:** `corpus/v2/FROZEN_V2.2.sha256` (`54` files = `27` PDFs + `27` `.truth.json`; SHA-256 `422db79406aaccf989d7807d507230f9305c760c0ba115676553d2edfc167e6a`)

---

## 1. Independent Visual GT Audit Summary (`22` Audited Pages Across All `11` `real_public` Books)

Every `real_public` book (`11 / 11`) had at least `2` pages rendered at 150 DPI (`pdftoppm -png -r 150`; `22` primary audited pages plus seam-partner pages) and visually inspected side-by-side against its `.truth.json` across all four evaluation dimensions in `crates/unspine-eval/src/book.rs` (`eval-ruler-v2.1`):

1. **`reference_text_pages` (Text):** intact body-only paragraphs, 2-column left-to-right reading order, zero concatenated headings/captions/table cells/equations, zero mid-paragraph truncation, and zero leaked running headers/footers.
2. **`sample_cross_page_seams` & `negative_non_stitch_seams` (Seam):** visually confirmed prose continuations and clean non-stitch boundaries, zero table/figure/footnote/H/F contamination, and `>= 8` characters on every tail and head.
3. **`toc_hierarchy` & `expected_chapters` (TOC):** multi-level heading completeness (L1–L3) and exact printed title matching.
4. **`running_hf_patterns` (H/F):** complete coverage of observed running headers, running footers, and page numbers using disjoint, anchored Rust-compatible regexes with `0` collisions on clean body prose.

### 1.1 Pre-Audit vs. Post-Audit Residual Defect Rates (`n = 22` Audited Pages)

| Dimension | Authentic Real Scans (`n=6`, 3 books)* | Digital `real_public` Drafts Before (`n=16`, 8 books) | Digital `real_public` After Patch (`n=16`, 8 books) | Combined Before (`n=22`) | Combined After (`n=22`) |
|---|---:|---:|---:|---:|---:|
| **Text (`reference_text_pages`)** | `0 / 6` (`0.0%`) | `16 / 16` (`100.0%`) | `0 / 16` (`0.0%`) | `16 / 22` (`72.7%`) | **`0 / 22` (`0.0%`)** |
| **Seam (`+` / `-` cross-page)** | `0 / 6` (`0.0%`) | `10 / 16` (`62.5%`) | `0 / 16` (`0.0%`) | `10 / 22` (`45.5%`) | **`0 / 22` (`0.0%`)** |
| **TOC (`toc_hierarchy` / chapters)** | `0 / 6` (`0.0%`) | `2 / 16` (`12.5%`) | `0 / 16` (`0.0%`) | `2 / 22` (`9.1%`) | **`0 / 22` (`0.0%`)** |
| **H/F (`running_hf_patterns` leaks/gaps)** | `0 / 6` (`0.0%`) | `7 / 16` (`43.8%`) | `0 / 16` (`0.0%`) | `7 / 22` (`31.8%`) | **`0 / 22` (`0.0%`)** |
| **Any Defect (page-level)** | `0 / 6` (`0.0%`) | `16 / 16` (`100.0%`) | `0 / 16` (`0.0%`) | `16 / 22` (`72.7%`) | **`0 / 22` (`0.0%`)** |

\* All `3` authentic 0-character real-world scans (`6` audited pages) were visually transcribed directly from 150 DPI PNGs and verified at `0 / 6` defects; `2` short (`< 8`-char) seam heads detected by automated length enforcement were subsequently tightened/pruned so `0` short seams remain across all `27` books.

### 1.2 Aggregate Categories of Pre-Audit Defects Remediated (Zero Spoilers)

- **2-column interleaving & callout mixing (`2` digital 2-col journals/papers):** raw text extraction interleaved left/right columns and mixed top-of-column callout boxes or bibliography columns into prose; rebuilt using exact geometric column-crop extraction verified against rendered PNGs, replacing a bibliography sample page with a visually audited body prose page.
- **Unstripped running headers & vertical footers (`4` digital books):** visual inspection uncovered running chapter/section headers, standalone date/issue header lines, section-label top headers, and vertical footer tokens leaking into draft reference prose and cross-page seam boundaries; added anchored, disjoint `running_hf_patterns` and stripped every leak (`0` H/F collisions across all `27` books).
- **Heading/caption/table/equation contamination (`5` digital books):** separated intact body paragraphs cleanly from inline display equations, figure captions, table rows, and section headings; eliminated false-positive table-to-table and TOC-to-body cross-page seams and added visually confirmed positive prose seams.
- **Missing L3 hierarchy & truncated chapter title (`2` digital books):** expanded multi-level `toc_hierarchy` to capture all L3 subheadings visible on audited pages and restored a truncated L1 chapter title.

---

## 2. Git-History Zero-Exposure Self-Check

Before encryption, every book ID, reference paragraph (`>= 20` chars), positive/negative seam endpoint (`>= 12` chars), TOC title (`>= 6` chars), and source identifier from `test_v2.2` was checked against the complete git history (`git log --all -p`, `13,105,544` chars across all commits and branches):

| Exposure Check Category | Matches / Checked | Status |
|---|---:|---|
| **Opaque Book IDs (`v2t2_*`)** | **`0 / 27`** | PASS (`0.0%`) |
| **Track A (`synthetic_exact`) reference paragraphs (`>= 20` chars)** | **`0 / 232`** | PASS (`0.0%`) |
| **Track B (`real_public`) reference paragraphs (`>= 20` chars)** | **`0 / 251`** | PASS (`0.0%`) |
| **All reference paragraphs combined (`27` books)** | **`0 / 483`** | PASS (`0.0%`) |
| **All cross-page positive & negative seam strings (`>= 12` chars)** | **`0 / 323`** | PASS (`0.0%`) |
| **Track A (`synthetic_exact`) TOC titles (`>= 6` chars)** | **`0 / 142`** | PASS (`0.0%`) |
| **Track B (`real_public`) distinctive TOC titles (`>= 6` chars)** | **`0 / 324`**\* | PASS (`0.0%`) |
| **All `real_public` source IDs (DOIs / repository IDs / archive IDs)** | **`0 / 11`** | PASS (`0.0%`) |
| **All `real_public` landing URLs & DOI strings** | **`0 / 26`** | PASS (`0.0%`) |

\* `11 / 335` `real_public` TOC strings matched universal boilerplate section headers already present in `dev` papers (standard academic IMRaD headings and generic statute chapter labels); `0 / 324` distinctive `real_public` TOC titles appeared anywhere in git history.

---

## 3. Rust Schema, Invariant, and Evaluator Verification

- **`unspine_eval::load_book_truth` (`BookTruthDoc` v2.1 schema via compiled `unspine eval-book`):** **`27 / 27` OK** (`494` `toc_hierarchy` entries, `69` positive cross-page seams, `96` negative non-stitch seams, `132` reference pages / `497` reference paragraphs; negative control test confirmed schema parse errors abort immediately).
- **Regex & Seam Invariants:** `78 / 78` `running_hf_patterns` are Rust `regex`-compatible; **`0` H/F collisions** on all reference prose and seam endpoints across all `27` books; **`0` short seams** (`< 8` chars) across all `165` positive + negative seams.
- **Scan Authenticity Check (`pdftotext`):** **`9 / 9`** scanned PDFs (`3` authentic real-world scans + `5` synthetic rasterized scans + `1` synthetic 2-up spread scan) verified at **`0` native text characters**.
- **Lockfile Verification (`bench/research/eval_sealed_v2.py --verify-only`):** **`54 / 54` files OK** (`27` PDFs + `27` `.truth.json`), `0 / 3` sealed evaluations consumed.
- **Plaintext Staging Wipe:** All plaintext staging directories outside the encrypted `.age` bundles were removed (`rm -rf`) after verifying both encrypted archives.

---

## 4. Non-Spoiler Sealed Test v2.2 Stratum Breakdown

| Stratum Dimension | Category | Books | Book Share | Physical Pages | Page Share |
|---|---|---:|---:|---:|---:|
| **Total** | **Sealed Test v2.2 (`524` logical pages)** | **27** | **100.0%** | **519** | **100.0%** |
| **Track** | `synthetic_exact` (100% fresh v2.2 prose) | 16 | 59.3% | 117 | 22.5% |
| | `real_public` (11 brand-new open-license PDFs) | 11 | 40.7% | 402 | 77.5% |
| **Language** | `ko` (Korean) | **13** | **48.1%** | **294** | **56.6%** |
| | `en` (English) | 5 | 18.5% | 106 | 20.4% |
| | `zh_hans` (Simplified Chinese) | 3 | 11.1% | 42 | 8.1% |
| | `zh_hant` (Traditional Chinese) | 3 | 11.1% | 40 | 7.7% |
| | `ja` (Japanese) | 3 | 11.1% | 37 | 7.1% |
| **Scan Authenticity** | `digital_native` | 18 | 66.7% | 338 | 65.1% |
| | `authentic_real_scan` (`0` native chars, KO) | **3** | **11.1%** | **135** | **26.0%** |
| | `synthetic_rasterized_scan` (`0` native chars) | 5 | 18.5% | 40 | 7.7% |
| | `synthetic_2up_spread_scan` (`0` native chars) | 1 | 3.7% | 6 *(11 log)* | 1.2% |
| **Page-Count Stratum** | `long (>= 60p)` (`68p` KO scan, `65p` KO digital, `69p` EN digital) | **3** | **11.1%** | **202** | **38.9%** |
| | `medium (11–59p)` | 8 | 29.6% | 200 | 38.5% |
| | `short (<= 10p)` | 16 | 59.3% | 117 | 22.5% |

---

## 5. Encrypted Supervisor Handoff Checksums (`age` Post-Quantum Public-Key Encryption)

All archives are encrypted with the supervisor's `age` public key (`mlkem768x25519` / `supervisor.pub`). Prior `v2.1` bundles are preserved untouched as `v2.1a`.

| Artifact | Contents | Size | SHA-256 |
|---|---|---:|---|
| `test_v2.2_pdfs.tar.gz.age` | `pdfs/` (`27` `.pdf` + sorted `SHA256SUMS` [27 lines]) | 51 MiB | `99ef71a5fb5d71f61d2d63016830945ec221263439785da15c2affb855f40a50` |
| `test_v2.2_truth.tar.gz.age` | `truth/` (`27` `.truth.json` + `PROVENANCE_V2.2.json` + sorted `SHA256SUMS` [28 lines]) | 162 KiB | `a79f3b7eefc27691dc67b79d4e1d7424f37ebe1bea925d973708b42eab44a291` |
| `corpus/v2/FROZEN_V2.2.sha256` | `54` sorted non-spoiler digests (`pdfs/*.pdf` + `truth/*.truth.json`) | 4.8 KiB | `422db79406aaccf989d7807d507230f9305c760c0ba115676553d2edfc167e6a` |
| `test_v2.1a_pdfs.tar.gz.age` *(preserved)* | Prior `test_v2.1` PDF archive (renamed, untouched) | 53 MiB | `e6fd2a52c17a9c7ac14f2364b2f88197e3c8033e8017e05a5a0e2e987584e916` |
| `test_v2.1a_truth.tar.gz.age` *(preserved)* | Prior `test_v2.1` truth archive (renamed, untouched) | 162 KiB | `bb2f6570753d48116d979367262a6564e083680ea9ac67a5ba09fe271bcaad25` |
