# Layer A — 1,424 Real PDF Robustness Sweep & Technical Edge Diagnosis

- **Wave / Worker**: W1 (`val-robust-pdf`)
- **Binary tested**: `./target/release/unspine` (read-only; zero `crates/` edits)
- **Date**: 2026-12-19
- **Artifacts**:
  - Fetcher: `corpus/campaign/fetch_layer_a_robustness.py`
  - Manifest: `corpus/campaign/layer_a_manifest.json` (1,424 unique PDFs, 352.8 MiB)
  - Runner: `bench/campaign/run_layer_a.py`
  - Raw outputs (gitignored): `bench/campaign/raw/layer_a/` (`inspect.jsonl`, `convert.jsonl`, `epubcheck.jsonl`, `live_slice.jsonl`, `summary.json`, `epubs/`, `reports/`)

> **CLI Note**: `unspine convert` has no `--offline` flag in this revision. Offline deterministic sweep ran with `--replay --preset fast --decisions none`, stripped API environment variables, `cwd=bench/campaign/raw/layer_a/workdir` (so `convert`'s internal `EPUBCheck` call did not distort `unspine` RSS/latency), and a per-doc `30s` process-group timeout. W3C **EPUBCheck 5.4.0** (`bench/.tools/epubcheck/epubcheck.jar`) was then executed separately against every produced EPUB via single-JVM `com.adobe.epubcheck.api.EpubCheck` + `CheckingReport` (`19.1s` total for 1,365 EPUBs), and cross-checked with the standalone `epubcheck.jar` CLI.

---

## 1. Executive Summary

| Metric | `inspect --json` | `convert --replay` | Live VLM slice (20 docs / 30p) |
|---|---:|---:|---:|
| Total PDFs attempted | 1,424 | 1,424 | 20 (30 sliced pages) |
| `valid` PDFs (PyMuPDF or `pdfinfo` openable) | 1,388 | 1,388 | 20 |
| `valid` succeeded (`rc=0`) | **1,384 (99.71%)** | **1,359 (97.91%)** | **19 (95.0%)** / 29 of 30 pages |
| `valid` failed (`rc!=0`) | 4 (0.29%) | 29 (2.09%) | 1 (5.0%) |
| Non-valid PDFs rejected cleanly (`damaged`/`encrypted`/`zero_page`) | 24 / 36 | 30 / 36 | n/a |
| **Rust panics (`panicked at`)** | **0** | **2** | **0** |
| **Signal crashes (non-timeout)** | **0** | **0** | **0** |
| **Timeouts** | **3** (30s) | **16** (30s) | **0** (150s) |
| Latency p50 / p95 / p99 / max | 90 / 271 / 2,601 / 9,437 ms | 416 / 8,408 / 17,218 / 29,788 ms | avg 14,459 ms/page (303 ms – 69,588 ms/doc) |
| Peak RSS p50 / p95 / p99 / max | 12.1 / 31.6 / 125.2 / **493.1 MB** | 48.4 / 126.3 / 186.8 / **494.6 MB** | max 165.7 MB |
| EPUBs produced | n/a | **1,365** (214.7 MiB) | **19** |
| **Tier-A Rust validator pass** | n/a | 1,364 / 1,365 (99.93%) | **19 / 19 (100%)** |
| **W3C EPUBCheck 5.4.0 pass** (0 fatal/error/warn) | n/a | **1,365 / 1,365 (100.0%)** | **19 / 19 (100.0%)** |
| Total live API cost | $0 | $0 | **$0.03462** ($0.00119/page; $0.00199/VLM page) |

Key takeaways:
1. **Zero signal crashes and 100% W3C EPUBCheck 5.4.0 conformance** across all **1,365** offline EPUBs and **19** live EPUBs (`0 fatal / 0 error / 0 warning / 0 usage`).
2. **2 reproducible Rust panics** hit the exact same non-transitive `sort_by` comparator in `unspine_ai::decisions::reading_order_indices` — including on a **real 2026 arXiv paper** (`pub_en_arxiv_0009_arxiv_2612`).
3. **Unbounded Poppler subprocesses** cause **3 `inspect` hangs** (2.4–120 KB PDFs hanging `pdftotext` indefinitely) and **16 `convert` timeouts** (including 700-byte tiling-pattern PDFs and real multi-page JA/ZH/EN gov reports).
4. **Silent content loss with `proxy_score = 100.0`**: `strip_repeated_book_hf` wiped every block on dozens of clean pages *after* Tier-0 verification ran, leaving **80 EPUBs with 0 characters** despite PyMuPDF extracting text (**69 of 80 still reported `structure_proxy_score: 100.0`**).
5. **Kangxi radical leak (`CJK-003`)** on a real Japanese government whitepaper (`gov_ja_soumu_0006_n2110000`): `inspect_pdf` normalized spans for `sanitized_text` but never assigned `span.text = norm_text`, causing 11 Kangxi radicals (`U+2F12`, `U+2F24`, `U+2F29`) to leak into `ch-010.xhtml` and fail `unspine`'s own Tier-A validator.

---

## 2. Corpus Composition (1,424 Unique Real PDFs)

- **Deduplication**: SHA-256 across all sources removed **8 duplicates** (including 4 `ird.gov.hk/chs` files byte-identical to `/chi`). **1 file > 12 MiB** was skipped (`lopdf/assets/test.pdf`, 37 MiB). Total pages inspected: **6,627**.
- **Header check**: 5 files missing `%PDF-` magic (`damaged_malformed`); **1 file has non-zero `%PDF-` offset** (`qpdf_0205_leading-junk.pdf`, offset 14, valid 30 pages).
- **Expected-class labeling** (objective, via PyMuPDF + `pdfinfo`, never filename guessing):
  - `valid`: **1,388** (openable by PyMuPDF or `pdfinfo` with ≥1 page)
  - `encrypted_password`: **21** (PyMuPDF `needs_pass=True`)
  - `zero_page`: **9** (0 pages in both PyMuPDF and `pdfinfo`)
  - `damaged_malformed`: **6** (5 missing `%PDF-` magic, 1 corrupt stream/unopenable)

### By Source

| Source | License | PDFs | Pages (PyMuPDF) | `convert` OK | Timeouts | Panics | Errors/Rejects | Lat p50 / p95 (ms) | Peak RSS p50 / max (MB) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `pdfjs` (`mozilla/pdf.js test/pdfs/`) | Apache-2.0 repo (3rd-party bug PDFs) | 520 | 1,157 | 502 | 4 | 1 | 13 | 303 / 5,600 | 36.8 / **494.6** |
| `verapdf` (`veraPDF-corpus`, stratified) | CC-BY-4.0 | 380 | 383 | **380** | 0 | 0 | 0 | 329 / 745 | 35.9 / 91.9 |
| `qpdf` (`qpdf/qtest/qpdf/`) | Apache-2.0 | 376 | 2,275 | 347 | 3 | 0 | 26 | 559 / 8,412 | 77.9 / 203.2 |
| `pypdf_samples` (`py-pdf/sample-files`) | CC-BY-SA-4.0 | 41 | 301 | 37 | 2 | 0 | 2 | 468 / 2,199 | 41.0 / 161.6 |
| `lopdf` (`J-F-Liu/lopdf assets/`) | MIT | 5 | 5 | **5** | 0 | 0 | 0 | 420 / 1,256 | 76.5 / 85.4 |
| `gov_ko_kma` (kma.go.kr press releases) | KOGL / Public | 22 | 122 | **22** | 0 | 0 | 0 | 3,472 / 6,849 | 61.6 / 200.5 |
| `gov_ko_fsc` (fsc.go.kr releases) | KOGL / Public | 9 | 44 | **9** | 0 | 0 | 0 | 2,327 / 4,804 | 58.8 / 165.5 |
| `gov_ja_soumu` (MIC Whitepaper 2024) | Gov JP PDL | 10 | 50 | **10** | 0 | 0 | 0 | 4,687 / 11,657 | 71.8 / 138.7 |
| `gov_ja_digital` (Digital Agency) | Gov JP PDL | 7 | 672 | 4 | 3 | 0 | 0 | 9,445 / 13,924 | 96.6 / 189.7 |
| `gov_ja_ipa` (IPA 10Threats 2025) | IPA Public | 6 | 283 | 4 | 2 | 0 | 0 | 13,544 / 23,215 | 162.7 / 186.8 |
| `gov_ja_boj` (Bank of Japan 2026 WP) | BOJ Public | 5 | 94 | **5** | 0 | 0 | 0 | 4,924 / 14,121 | 89.6 / 114.8 |
| `gov_zh_hant_hk_rvd` (HK RVD TC 2026) | HK Gov Public | 10 | 68 | **10** | 0 | 0 | 0 | 8,096 / 25,403 | 174.1 / 284.1 |
| `gov_zh_hant_hk_ird` (HK IRD TC) | HK Gov Public | 4 | 16 | **4** | 0 | 0 | 0 | 1,686 / 2,192 | 46.9 / 53.9 |
| `gov_zh_hans_hk_rvd` (HK RVD SC 2026) | HK Gov Public | 10 | 68 | 9 | 1 | 0 | 0 | 8,093 / 29,034 | 170.2 / 284.0 |
| `pub_zh_hans_un` (UN Chinese) | UN Public | 2 | 3 | **2** | 0 | 0 | 0 | 1,351 / 1,744 | 47.1 / 61.6 |
| `pub_en_arxiv` (arXiv 2026 papers) | arXiv preprint | 14 | 398 | 13 | 0 | 1 | 0 | 10,760 / 17,643 | 118.2 / 147.5 |
| `gov_en_nist` (NIST AI/SP) | US Public Domain | 3 | 584 | 2 | 1 | 0 | 0 | 18,487 / 18,545 | 175.7 / 183.8 |
| **Total** | | **1,424** | — | **1,365** | **16** | **2** | **41** | **416 / 8,408** | **48.4 / 494.6** |

Total **multilingual public real-world PDFs**: **102** (`ko`: 31, `ja`: 28, `zh-Hant`: 14, `zh-Hans`: 12, `en`: 17).

### By Language (Manifest Script / Source Bucket)

| Language | Total | `convert` OK | Timeouts | Panics | Errors/Rejects |
|---|---:|---:|---:|---:|---:|
| `en` | 512 | 500 | 6 | 1 | 5 |
| `ja` | 40 | 35 | 5 | 0 | 0 |
| `ko` | 31 | **31** | 0 | 0 | 0 |
| `zh-Hant` | 14 | **14** | 0 | 0 | 0 |
| `zh-Hans` | 12 | 11 | 1 | 0 | 0 |
| `zh` | 8 | **8** | 0 | 0 | 0 |
| `ar` | 9 | **9** | 0 | 0 | 0 |
| `unknown` (image/form/symbolic test PDFs) | 798 | 757 | 4 | 1 | 36 |

### By Technical Edge Tag (`convert --replay` & `inspect` Page Verdicts)

| Edge Tag | PDFs | `convert` OK | Timeouts | Panics | Errors | `inspect` Page Verdicts |
|---|---:|---:|---:|---:|---:|---|
| `tagged_pdfa` | 404 | 402 | 2 | 0 | 0 | clean 388, broken_c_map 242, partial_taint 20, invisible_ocr 2 |
| `annot_outline` | 134 | 134 | 0 | 0 | 0 | clean 431, broken_c_map 71 |
| `forms` | 125 | 124 | 1 | 0 | 0 | clean 165, broken_c_map 16, invisible_ocr 3 |
| `objstm_xref` | 114 | 110 | 2 | 0 | 2 | clean 660, broken_c_map 217, partial_taint 26 |
| `transparency_color` | 93 | 90 | 2 | 1 | 0 | clean 265, broken_c_map 4 |
| `cmap_cid` | 78 | 78 | 0 | 0 | 0 | clean 48, broken_c_map 28, invisible_ocr 2, partial_taint 1 |
| `malformed_name` | 50 | 45 | 0 | 0 | 5 | clean 181, broken_c_map 3 |
| `encrypted` | 31 | 23 | 0 | 0 | 8 | clean 304 |
| `rotated_crop` | 30 | 29 | 0 | 0 | 1 | clean 126, broken_c_map 1 |
| `scanned_ocr` | 15 | 14 | 1 | 0 | 0 | clean 21, invisible_ocr 3 |
| `incremental` | 14 | 14 | 0 | 0 | 0 | clean 130 |
| `type3` | 12 | 12 | 0 | 0 | 0 | **broken_c_map 21 / 21 (100%)** |
| `rtl_complex` | 9 | 9 | 0 | 0 | 0 | clean 12 |
| `cjk` | 7 | 6 | 0 | 0 | 1 | clean 26 |
| `vertical` | 3 | 3 | 0 | 0 | 0 | clean 4, broken_c_map 1 |

---

## 3. Text Quality, Garbled-Char Audit & EPUBCheck 5.4.0

Across **1,365 offline EPUBs** (**2,405,448** total XHTML body characters):

| Audit Check | EPUBs Affected | Total Hits | Assessment |
|---|---:|---:|---|
| W3C EPUBCheck 5.4.0 (`FATAL`/`ERROR`/`WARNING`/`USAGE`) | **0** | 0 | **100.0% pass** (confirmed with standalone CLI) |
| Tier-A Rust Validator (`unspine validate`) | **1** | 1 | `gov_ja_soumu_0006_n2110000` (`CJK-003` Kangxi leak) |
| Replacement char (`U+FFFD`) | 0 | 0 | Clean |
| Private Use Area (`U+E000..U+F8FF`) | 0 | 0 | Clean |
| Unrepaired NFD (`NFC != raw`) | 0 | 0 | Clean |
| Literal `(cid:N)` | 0 | 0 | Clean |
| Illegal XML control chars | 0 | 0 | Clean |
| XHTML parse errors | 0 | 0 | Clean |
| **Kangxi radicals (`U+2F00..U+2FDF`)** | **1** | **11** | **REAL BUG (FM-04)**: `gov_ja_soumu_0006_n2110000` (`0x2F24`, `0x2F12`, `0x2F29`) |
| Hangul Compat Jamo (`U+3131..U+318E`) | 10 | 55 | **Benign / Intentional**: KO gov bullet `ㅇ` (`0x3147`) and middle dot `ㆍ` (`0x318D`) in 9 KMA/FSC PDFs; linguistic morphemes `ㄴ`/`ㅂ` in `pub_en_arxiv_0003_arxiv_2612` |
| Replay placeholder text | 140 | 140 | Expected offline replay fallback when page lacked ≥30 clean chars or was a spread half |
| **Empty XHTML body (0 chars)** | **482** | — | 402 had no text in PyMuPDF; **80 DID have text in PyMuPDF** (see **FM-05**) |

---

## 4. Rate-Limited Live VLM Slice (20 Diverse Edge PDFs, ≤2 Pages Each)

Config: `--preset balanced`, `.env` loaded at runtime (no secrets or endpoints persisted), `UNSPINE_VISION_CONCURRENCY=1`, `sleep 4s` between docs, sliced to first 2 pages each (`30` total pages <= `40` cap).

- **Outcome**: **19 / 20 docs succeeded** (29 / 30 pages), **1 failed** (`pdfjs_0151_bug_jpx`, see **FM-09**), **0 panics**, **0 timeouts**.
- **Routing**: `vlm_pages=17`, `native_fast_pages=6`, `fixed_raster_pages=2`, `skipped_pages=4`.
- **Tokens & Cost**: `252,297` input / `24,238` output tokens; total **$0.03462** (`$0.03388` on 17 VLM pages = **$0.00199/VLM page**; `$0.00074` decisions-only; **$0.00119/page** overall).
- **Latency & RSS**: `419,305 ms` total across succeeded docs (**14,458.8 ms/page** avg at concurrency 1; fastest `303 ms` on 2p `pub_en_arxiv_0001_arxiv_2612` local fast-triage; slowest `69,588 ms` on 2p `gov_ja_soumu_0006_n2110000`). Peak RSS max **165.7 MB**.
- **Validation & Text Quality**: **19 / 19** passed Tier-A **and** W3C EPUBCheck 5.4.0 (`0` errors). **`0` `fffd` / `0` `pua` / `0` `kangxi` / `0` `compat_jamo` / `0` `nfd_diff`**.
- **Notable Live Win**: `pdfjs_0010_ThuluthFeatures` (Arabic calligraphy, `broken_c_map`) recovered **1,937 clean chars** via VLM (vs `0` offline). `gov_ja_soumu_0006_n2110000` produced **1,132 chars with 0 Kangxi** via VLM (confirming the offline Kangxi bug is strictly in `NativeFastPath`).

| # | Bucket | Doc ID | Pages | Route (`nf/vlm/fx/sk`) | ms | Cost ($) | Chars | Degraded / EC Err |
|---:|---|---|---:|---|---:|---:|---:|---|
| 1 | `ko_gov` | `gov_ko_kma_0001_ATC202612181506453...` | 2 | 0/2/0/0 | 33,931 | 0.00428 | 1,559 | 0 / 0 |
| 2 | `ko_gov` | `gov_ko_fsc_0001_fsc_p1_40` | 2 | 1/1/0/0 | 23,984 | 0.00200 | 1,922 | 0 / 0 |
| 3 | `ja_gov` | `gov_ja_soumu_0006_n2110000` | 2 | 0/2/0/0 | 69,588 | 0.00677 | 1,132 | 0 / 0 |
| 4 | `ja_gov` | `gov_ja_boj_0001_wp26j12` | 2 | 1/1/0/0 | 10,639 | 0.00173 | 1,668 | 0 / 0 |
| 5 | `zh_hant_gov` | `gov_zh_hant_hk_rvd_0001_01_Foreword_TC` | 2 | 0/2/0/0 | 34,069 | 0.00364 | 2,133 | 0 / 0 |
| 6 | `zh_hant_gov` | `gov_zh_hant_hk_rvd_0002_02_Overview_TC` | 2 | 0/1/1/0 | 42,791 | 0.00179 | 12 | 0 / 0 |
| 7 | `zh_hans_gov` | `gov_zh_hans_hk_rvd_0001_01_Foreword_SC` | 2 | 0/2/0/0 | 64,301 | 0.00352 | 2,133 | 0 / 0 |
| 8 | `zh_hans_gov` | `gov_zh_hans_hk_rvd_0002_02_Overview_SC` | 2 | 0/1/1/0 | 36,863 | 0.00132 | 11 | 0 / 0 |
| 9 | `broken_cmap` | `pdfjs_0009_Test-plusminus` | 1 | 0/1/0/0 | 37,840 | 0.00188 | 116 | 0 / 0 |
| 10 | `broken_cmap` | `pdfjs_0010_ThuluthFeatures` | 1 | 0/1/0/0 | 16,808 | 0.00272 | 1,937 | 0 / 0 |
| 11 | `broken_cmap` | `pdfjs_0012_Type3WordSpacing` | 1 | 0/0/0/1 | 660 | 0.00009 | **0** | 0 / 0 (`SkipBlank` **FM-10**) |
| 12 | `scanned_ocr` | `pdfjs_0059_basicapi` | 2 | 1/1/0/0 | 6,761 | 0.00114 | 168 | 0 / 0 |
| 13 | `scanned_ocr` | `pdfjs_0112_bug1473809` | 1 | 0/0/0/1 | 724 | 0.00016 | 0 | 0 / 0 (`SkipBlank`) |
| 14 | `scanned_ocr` | `pdfjs_0151_bug_jpx` | 1 | — | 853 | 0.00000 | — | **`rc=1` `error_poppler_render` (FM-09)** |
| 15 | `type3` | `pdfjs_0003_ContentStreamCycleType3...` | 1 | 0/0/0/1 | 949 | 0.00016 | 0 | 0 / 0 (`SkipBlank`) |
| 16 | `type3` | `pdfjs_0004_ContentStreamNoCycleType3...` | 1 | 0/0/0/1 | 1,077 | 0.00016 | 0 | 0 / 0 (`SkipBlank`) |
| 17 | `rotated_crop` | `pdfjs_0060_bigboundingbox` | 1 | 0/1/0/0 | 12,832 | 0.00190 | 996 | 0 / 0 |
| 18 | `vertical_cjk` | `pdfjs_0512_vertical-text-selection` | 1 | 0/1/0/0 | 7,088 | 0.00120 | 54 | 0 / 0 |
| 19 | `rtl_arabic` | `pdfjs_0001_ArabicCIDTrueType` | 1 | 1/0/0/0 | 18,097 | 0.00017 | **0** | **`vlm_length_exhausted` → wiped (FM-05)** |
| 20 | `en_arxiv` | `pub_en_arxiv_0001_arxiv_2612` | 2 | 2/0/0/0 | 303 | 0.00000 | 2,323 | 0 / 0 |

---

## 5. Open-Coding Failure Analysis (All Distinct Modes + Rust Root Causes)

### **FM-01 [P0 — Panic] Non-transitive `sort_by` comparator crashes `unspine` in release mode**
- **Affected**: `pdfjs_0419_perf_images_stencil_masks`, `pub_en_arxiv_0009_arxiv_2612` (**real 2026 arXiv paper**, 16p).
- **Symptom**: `user-provided comparison function does not correctly implement a total order` (`core::slice::sort::shared::smallsort::panic_on_ord_violation`).
- **Root cause**: `crates/unspine-ai/src/decisions/mod.rs:519-531` (`cmp_row_then_x`, called by `reading_order_indices:454`).
  - `same_row = (v_overlap / min_h) >= 0.45 || (a.top - b.top).abs() < 0.03` is **not transitive**, allowing cycles (`A < B < C < A`) when comparing `left` on `same_row` pairs vs `top` otherwise. Rust's `driftsort` detects this and panics.

### **FM-02 [P0 — DoS/Hang] Unbounded `pdftotext` subprocess hangs `inspect` & `convert` forever**
- **Affected**: `pdfjs_0103_bomb_giant` (120 KB, 1p), `qpdf_0188_issue-5fxp` (10.7 KB, 1p), `qpdf_0334_shared-unnamed-field` (2.4 KB, 1p).
- **Symptom**: Timed out at 30s in both `inspect` and `convert`. Direct reproduction confirms `pdfinfo` exits `0` quickly while `pdftotext -bbox-layout` hits `SIGALRM` at 3s on all 3 files.
- **Root cause**: `crates/unspine-pdf/src/inspect.rs:961` (`run_pdftotext_bbox_layout`) and `:980` (`run_pdftotext_plain_fallback`) call `Command::new("pdftotext").output()` with **no timeout**.

### **FM-03 [P1 — Timeout] Unbounded `pdftoppm` rendering & slow sequential/full-page previews**
- **Affected (13 additional `convert` timeouts beyond FM-02)**:
  - Tiny pathological PDFs where `inspect` took `67–71 ms`: `pdfjs_0495_tiling-pattern-tiny-steps-large` (0.7 KB, 1p), `pdfjs_0496_tiling-pattern-tiny-steps` (0.7 KB, 1p), `qpdf_0121_fax-decode-parms` (1.5 MB, 10p).
  - Real multi-page public/doc PDFs (>30s): `gov_ja_ipa_0001_kaisetsu_2025_soshiki` (60p), `gov_ja_ipa_0006_setsumei_2025_soshiki` (108p), `gov_ja_digital_0001` (116p), `gov_ja_digital_0002` (322p), `gov_ja_digital_0005` (123p), `gov_zh_hans_hk_rvd_0003_03_Domestic_SC` (14p, sibling TC finished in 24.4s at 273 MB RSS), `gov_en_nist_0003_NIST.SP.800-53r5` (492p), `pdfjs_0184_freeculture` (352p), `pypdf_samples_0012_GeoTopo-komprimiert` (117p), `pypdf_samples_0013_GeoTopo` (117p).
- **Root cause**: `crates/unspine-pdf/src/render.rs:161` and `:266` call `Command::new(&self.pdftoppm_bin).output()` with **no timeout**, and `crates/unspine-app/src/pipeline.rs:2198` renders 150 DPI preview PNGs even on `fast`/replay native prose pages.

### **FM-04 [P1 — CJK Data Integrity] `inspect_pdf` discards `normalize_span` output for `final_spans`, leaking Kangxi radicals**
- **Affected**: `gov_ja_soumu_0006_n2110000` (real Japanese MIC Whitepaper 2024) — **11 Kangxi radicals** (`U+2F24` `⼤`, `U+2F12` `⼒`, `U+2F29` `⼩`) in `OEBPS/text/ch-010.xhtml`; **only** EPUB failing `unspine validate` (`CJK-003`).
- **Root cause**: `crates/unspine-pdf/src/inspect.rs:519-522` pushes `norm_text` into `sanitized_parts` and sets `SpanTrust::NeedsKangxiMap`, **but pushes unmodified `span` (`span.text` untouched)** into `final_spans`. `build_native_fast_draft` (`crates/unspine-app/src/pipeline.rs:3494`) reads `signals.spans`, leaking raw Kangxi (and likely un-NFC'd text / ligatures) whenever `NativeFastPath` runs. Note: `gov_ja_soumu_0006_n2110000` had 0 Kangxi in live mode only because it routed via VLM.

### **FM-05 [P1 — Silent Content Loss + False 100.0 Score] `strip_repeated_book_hf` empties entire pages after verification**
- **Affected**: **80** offline EPUBs emitted `0` chars despite `pymupdf_has_text=True` (**38** multi-page clean, **20** single-page clean, **11** `broken_c_map`, **5** `fixed_raster`, **4** `invisible_ocr`, **2** skipped blank). Examples: `pdfjs_0001_ArabicCIDTrueType` (both **offline AND live!**), `pdfjs_0192_hello_world_rotated` (5p `"Hello world"`). **69 of 80 reported `structure_proxy_score: 100.0`**!
- **Root cause**: `crates/unspine-app/src/pipeline.rs:4002-4032` (`strip_repeated_book_hf`):
  1. Removes *any* short non-terminal line appearing `>=2` times on a single page even without a margin-band check and without a "don't wipe the entire page" guard (wiping `pdfjs_0001_ArabicCIDTrueType`).
  2. `collect_frequent_book_hf` (`:3946-3971`) strips short lines across `>=30%` of pages (wiping all 5 pages of `pdfjs_0192_hello_world_rotated`).
  3. Runs **after** Tier-0 `non_empty_content` scoring, leaving `proxy_score: 100.0` intact.

### **FM-06 [P1 — Spec Mismatch] Strict `starts_with(b"%PDF-")` rejects ISO 32000-valid leading bytes**
- **Affected**: `qpdf_0205_leading-junk` (30 valid pages, `%PDF-` at offset 14). `inspect` succeeded (`rc=0, 30p`); `convert` rejected.
- **Root cause**: `crates/unspine-app/src/pipeline.rs:261` checks `if !pdf_bytes.starts_with(b"%PDF-")` instead of searching the first `1024` bytes per ISO 32000-1 §7.5.2.

### **FM-07 [P1 — Memory Spike] 493–495 MB RSS on a 1.5 MB single-page PDF**
- **Affected**: `pdfjs_0132_bug1978317` (1,535 KB, 1p, 32,768 malformed annotation objects): **493.1 MB** in `inspect` (41× p50 of 12.1 MB), **494.6 MB** in `convert` (then failed `pdfinfo` dims).
- **Secondary spikes**: `gov_zh_hant_hk_rvd_0007_04_Office_TC` (284.1 MB), `gov_zh_hans_hk_rvd_0007_04_Office_SC` (284.0 MB), `pdfjs_0216_issue12295` (228.4 MB, 367 KB PDF), `pdfjs_0218_issue12823` (212.3 MB, 69 KB PDF!).
- **Root cause**: `lopdf::Document::load` parses huge annotation/object arrays without budget, and `MAX_CONTENT_DECOMPRESS_BYTES = 32 MiB` (`crates/unspine-pdf/src/inspect.rs:26`) is applied per stream rather than per page/document.

### **FM-08 [P1 — `inspect` vs `convert` Divergence] 9 `valid` PDFs pass `inspect` (or open in PyMuPDF) but fail `convert`**
- `pdfjs_0002_Brotli-Prototype-FileA` (25p): `pdfinfo failed on page 3: Unknown filter 'BrotliDecode'` (Poppler lacks BrotliDecode).
- `pdfjs_0104_boundingBox_invalid`, `pdfjs_0132_bug1978317`, `pdfjs_0457_poppler-937-0-fuzzed`, `qpdf_0093_direct-pages` (`Page size: 0 x 0 pts`), `qpdf_0094_dr-with-indirect-item-out`, `qpdf_0190_issue-m6gha` (`Kid object is wrong type (null)`), `pypdf_samples_0023_unreadablemetadata`: `could not determine page dimensions for page N from pdfinfo` (`crates/unspine-pdf/src/render.rs:216-220`).
- `pdfjs_0133_bug1980958` (219 B): `Couldn't find trailer dictionary`.
- `qpdf_0189_issue-99`: rejected by both `inspect` and `convert` (`PDF reports zero pages`) even though PyMuPDF opens 1 page.

### **FM-09 [P1 — Live-Only Poppler Failure] `pdfjs_0151_bug_jpx` fails live `Planning` render**
- **Affected**: `pdfjs_0151_bug_jpx` (passed `inspect` in 81 ms and `convert --replay` in 436 ms as `fixed_raster_pages=1`, **failed live** in 853 ms).
- **Symptom**: `pdftoppm failed on page 1: Syntax Error: Malformed JP2 file format: first box must be JPEG 2000 signature box` (`crates/unspine-pdf/src/render.rs:180-185`).
- **Note**: Bare `pdftoppm -cropbox -png -singlefile -r 300` exits `0` on both the original and sliced PDF (same stderr warning). The live failure occurred in `RenderPurpose::Planning` (`-scale-to-x`/`-scale-to-y` path).

### **FM-10 [P2 — Live Decisions Misrouting] Type3 page skipped as `SkipBlank`**
- **Affected**: `pdfjs_0012_Type3WordSpacing` (live slice: `pymupdf_has_text=True`, `inspect` verdict `broken_c_map`, yet Decisions routed to `SkipBlank`, emitting `0` chars). `pdfjs_0003` / `pdfjs_0004` / `pdfjs_0112` were also routed `SkipBlank` (`0` chars).
- **Note**: In `inspect`, **21 / 21 `type3` pages (100%)** were flagged `broken_c_map`. That conservative default protects against corrupted Type3 text, so when Decisions overrides it to `SkipBlank` based on empty `sanitized_text`, real glyphs vanish silently.

### **FM-11 [P2 — Language Detection Gaps] Arabic 100% mislabeled `en`; ZH-Hant 100% mislabeled `zh_hans`**
- **Affected**:
  - **9 / 9 Arabic PDFs (100%)** (`pdfjs_0001_ArabicCIDTrueType`, `pdfjs_0010_ThuluthFeatures`, `pdfjs_0050_arabic-fit`, `pdfjs_0488_text_layer_arabic_forms`, `pypdf_samples_0019..0021_habibi*`, etc.) detected as `en`.
  - **31 / 31 Chinese-text pages in HK TC gov docs** (`gov_zh_hant_hk_ird`: 16/16; `gov_zh_hant_hk_rvd`: 15/15) detected as `zh_hans` instead of `zh_hant`.
- **Root cause**: `crates/unspine-core/src/cjk.rs:763` (`detect_dominant_lang`) counts only Hangul, Kana, Han (no TC/SC marker check), and ASCII Latin (no Arabic `U+0600..06FF` or Presentation Forms `U+FB50..FEFF`).

### **FM-12 [P2 — Vector/Figure Over-Segmentation & Inconsistent Non-Valid Acceptance]**
- **Over-segmentation**: `gov_ja_soumu_0006_n2110000.epub` emitted **60 cropped figure/table PNGs on page 1 alone** (89 total assets for 10p), inflating EPUB size and live latency (`69.6s` for 2p).
- **`zero_page` inconsistency**: 5 of 9 `zero_page` PDFs (`pdfjs_0454_poppler-67295-0` with corrupt `Page count (1410065407)`, `pdfjs_0456_poppler-91414-0-53`, `qpdf_0046_bad40`, `qpdf_0222_many-nulls`, `qpdf_0259_object-stream-self-ref`) returned `rc=0` in `inspect` (falling back to `lopdf`'s 1-page object count) and then failed `convert` via `pdfinfo`.
- **`encrypted_password` partial opens**: 6 of 21 PDFs flagged `needs_pass=True` by PyMuPDF (attachment-only encryption / custom crypt filters: `pdfjs_0055`, `pdfjs_0119`, `pdfjs_0170`, `qpdf_0106`, `qpdf_0253`, `qpdf_0356`) succeeded via Poppler with unencrypted page streams (`rc=0`, 0–28 chars).

### **FM-13 [P2 — VLM Token Exhaustion Fallback]**
- **Affected**: `pdfjs_0001_ArabicCIDTrueType` (live slice) reported `degraded: vlm_length_exhausted`, fell back to `NativeFastPath`, and then hit **FM-05** (`0` chars emitted, `ta=True`, `ec=0`).

---

## 6. Recommended Fix Priority (for Next Implementation Wave)

1. **P0**: Fix `cmp_row_then_x` (`crates/unspine-ai/src/decisions/mod.rs:519`) to use a strict weak ordering (pre-bin into row buckets with a single deterministic key, then sort by `(row_id, x)`).
2. **P0**: Add hard subprocess timeouts + process-group kill to `pdftotext` (`inspect.rs:961,980`), `pdfinfo` (`render.rs:195`), and `pdftoppm` (`render.rs:161,266`).
3. **P1**: Assign `span.text = norm_text;` in `crates/unspine-pdf/src/inspect.rs:522` so `NativeFastPath` receives normalized NFC/Kangxi-mapped text.
4. **P1**: Guard `strip_repeated_book_hf` (`pipeline.rs:4002`) so it never removes the last remaining blocks on a page (and require margin bands), and re-run Tier-0 `non_empty_content` after stripping.
5. **P1**: Scan the first `1024` bytes for `%PDF-` in `pipeline.rs:261` instead of `starts_with`.
6. **P1**: Cap total decompressed bytes & annotation count per document/page in `inspect.rs` (`pdfjs_0132_bug1978317` 493 MB spike), and fall back to `lopdf` page boxes or graceful page skip when `pdfinfo` fails on malformed kids/BrotliDecode/JP2.
7. **P2**: Extend `detect_dominant_lang` (`cjk.rs:763`) for Arabic/RTL (including presentation forms) and ZH-Hant vs ZH-Hans markers; add a `broken_c_map` guard preventing Decisions from routing Type3/non-blank pages to `SkipBlank`; cap per-page vector-cluster crops to prevent 60-PNG explosions.
