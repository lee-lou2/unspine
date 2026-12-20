# Phase 0 — Competitor Landscape & New LLM-Repo Audit (`T9-COMP`)

> **Date:** 2026-12-20  
> **Spend:** `$0.00` (read-only local venv inspection, PyPI/GitHub API checks, source review, and web research; zero LLM API calls)  
> **Scope:** Audit installed baselines in `bench/`, deep-dive `pdf-craft 2.7.1`, audit `overcuriousity/pdf2epub`, `tajirhas9/pdf2epub-ai`, and `jarodise/pdf2epub-paddle`, review 2025–2026 OCR-free VLM / consensus advances, and lock a reproducible, fair Phase 3 runner plan.

## Executive Summary

- **Installed Python baselines are already at upstream head (2026-12-20):** `pdf-craft 2.7.1`, `mineru 4.4.6`, `docling 2.159.1`, `marker-pdf 2.2.1`, `pymupdf4llm 2.3`, and `epubcheck v5.4.0` all match the latest PyPI / GitHub releases. **Zero Python baseline upgrades are required before Phase 3.**
- **One local tool gap:** `calibre` (`ebook-convert`) is **not installed** (`kovidgoyal/calibre` latest is `v9.21.0` on 2026-12-18; Homebrew cask currently serves `9.20.0`).
- **Why `pdf-craft 2.7.1` hit `38.8%` stitch & `3.2%` HF leak with `llm=None`:** Its Colab L4 run disabled both LLM and TypeSafe JEV refinement, yet still tied `unspine` on `test-book` (v1, 247p: `64.33` vs `63.70`, `2W-0T-6L` for `pdf-craft`, 95% CI `[-7.47, +4.02]`). The gain came from **deterministic book-assembly engineering**: MinerU-derived punctuation/hyphen/numbering `check_mergeable()`, SQLite `PageAssembly` with **authoritative incoming continuation edges**, Poppler-backed `PageFurniture`/folio detection, and Aho-Corasick self-matching TOC page detection — not just its slow `DeepSeek-OCR` backbone (`44.89 s/page`, `30.0–31.6 GiB` host RAM).
- **Clear winner among the 3 new LLM repos (architecturally):** **`tajirhas9/pdf2epub-ai`** is a genuine engineering leap over naive MD wrappers — *however*, it is licensed **`PolyForm-Noncommercial-1.0.0`** (architectural inspiration only; **never copy code**). `overcuriousity/pdf2epub` wraps stale `marker-pdf==1.10.2` with an orphaned LLM-regex generator and interactive stdin prompts. `jarodise/pdf2epub-paddle` is a single 1,398-line script calling Baidu AIStudio's cloud `PaddleOCR-VL 1.6` Jobs API (token-gated, daily page cap, hardcodes `lang="en"`).
- **Critical 2025–2026 consensus lesson:** Classical discrete word-level **ROVER fails on open-ended VLMs** due to formatting/paraphrase drift. Zero-HITL arbitration in Phase 1 should adopt **lexicon/token-constrained plurality (LV-ROVER)** or **Consensus Entropy / anchor-locked edit ops** (`ops.py` pattern) rather than naive string voting.

---

## 1. Version Audit Table (Verified 2026-12-20)

Verified directly against local `bench/.venv-*/`, `epubcheck.jar`, system binaries, PyPI JSON API, GitHub Releases API, and `brew info --cask calibre`.

### 1.1 Existing `bench/` Baselines & System Tools

| Tool / Baseline | Installed (`bench/`) | Latest Upstream (Date) | Key Sub-Components / Weights | License | Phase 3 Action |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **EPUBCheck (Oracle)** | `v5.4.0` | `v5.4.0` (2026-09-15) | `w3c/epubcheck` JAR (`-Duser.language=en`) | BSD-3-Clause | **Keep** (current) |
| **Poppler / Pandoc (Floor)** | `pdftotext 26.04.0` \| `pandoc 3.10` | system Homebrew | Strips `\x0c`, `--metadata lang=...` | GPL-2.0 / GPL-3.0 | **Keep** (current) |
| **`pymupdf4llm`** | `2.3` | `2.3` (2026-12-18) | `pymupdf==2.3`, `pymupdf-layout==2.3`, `onnxruntime==1.32.0` | **AGPL-3.0** *(bench-only!)* | **Keep** (current) |
| **`docling[ocrmac]`** | `2.159.1` | `2.159.1` (2026-12-16) | `docling-core==2.110.0`, `docling-parse==7.29.1`, `docling-ibm-models==4.0.6`, Apple Vision `[ocrmac]` | **MIT** | **Keep** (current) |
| **`marker-pdf`** | `2.2.1` | `2.2.1` (2026-11-27 PyPI / 12-07 GH) | `indra-ocr==1.3.1` (2026-12-15), `surya-ocr==0.24.1` | Apache-2.0 *(verify weight cards separately)* | **Keep** (current) |
| **`mineru`** | `4.4.6` | `4.4.6` (2026-12-13) | `docvortex==0.8.13` (12-18), `mineru-llama-cpp==0.2.3`, `mineru-vl-utils==2.1.0`, `transformers==5.27.1`, `MinerU2.5-Pro-2605-1.2B-GGUF` | `LicenseRef-MinerU-Open-Source-License` *(Apache-2.0 + commercial caps)* | **Keep** (current) |
| **`pdf-craft[local]`** | `2.7.1` | `2.7.1` (2026-12-12; `main` pushed 12-18) | `doc-page-extractor==1.2.4` (11-26), `epub-generator==0.1.7` (02-06), `transformers==4.47.1`, `deepseek-ai/DeepSeek-OCR` | **MIT** | **Keep** (CUDA-only via Colab L4; keep isolated venv due to `transformers<4.48` pin) |
| **`calibre` (`ebook-convert`)** | **Not installed** | GitHub `v9.21.0` (2026-12-18); Homebrew cask `9.20.0` | Historical non-AI PDF→EPUB conversion floor | GPL-3.0 | **Install before Phase 3** (`brew install --cask calibre` or upstream DMG for `9.21.0`) |

### 1.2 New LLM / Cloud PDF→EPUB Repos (Mission 2 Targets)

| Repo | Stars | Last Push / Release | License | Core Stack & Pinned Versions | Native EPUB3? | Phase 3 Baseline Role |
| :--- | ---: | :--- | :--- | :--- | :--- | :--- |
| **`overcuriousity/pdf2epub`** | 398 | 2026-12-18 / `v1.1.0` (2026-07-16) | **MIT** | `marker-pdf==1.10.2` *(stale!)*, `transformers==4.57.6`, `markdown==3.11`, `latex2mathml==3.81.0` | Custom XML builder (EPUB 3 `dcterms:modified`, NCX+nav) | **Exclude as primary baseline** (strictly superseded by our `marker-pdf==2.2.1`, plus interactive stdin blocks headless CLI); audit `latex2mathml` masking only |
| **`tajirhas9/pdf2epub-ai`** | 393 | 2026-12-17 / no tag (`v0.1.0` in `pyproject.toml`) | **`PolyForm-Noncommercial-1.0.0`** *(non-commercial only; NO code copying)* | `paddleocr==3.7.0` *(latest PyPI: `3.8.0`)*, `pyobjc-framework-Vision>=11` (macOS), `pymupdf>=1.28.2`, `wordfreq>=3.1.1`, `openai>=3.31.0`, `playwright>=1.64.0`, Vue/Vite SSR EPUB3 builder, Python `3.11` | **Yes** (real EPUB3 + EPUBCheck + embedded fonts + print page markers) | **High-value optional Phase 3 baseline** (`--no-llm` local Apple Vision/Paddle + optional `--llm` mode using configured OpenAI-compat endpoint) — **non-commercial bench run only** |
| **`jarodise/pdf2epub-paddle`** | 361 | 2026-08-22 / no tag (`v0.1.0`) | **MIT** | Baidu AIStudio cloud `PaddleOCR-VL-1.6` async Jobs API, `EbookLib>=0.17.1`, `pymupdf>=1.23.0`, `markdown>=3.5`, `requests` | **Yes** (`EbookLib`; hardcodes `lang="en"`) | **Optional cloud-API baseline** (only if `PADDLE_API_TOKEN` is provisioned; **not** self-hostable as-is; note daily page quota limit) |

### 1.3 Reference 2025–2026 OCR/VLM Model & Toolkit Releases

| Project | Latest (Date) | License | Relevance to `unspine` |
| :--- | :--- | :--- | :--- |
| **`allenai/olmocr`** | `v0.4.27` (2026-03-12) | Apache-2.0 | `olmOCR-2-7B-1025` (Qwen2.5-VL-7B + RLVR/GRPO on binary unit tests; `82.4` olmOCR-Bench). Strong evaluation-design pattern. |
| **`deepseek-ai/DeepSeek-OCR-2`** | No tag (`pushed 2026-02-03`) | Apache-2.0 | `Visual Causal Flow` / `DeepEncoder V2` (reorders visual tokens semantically inside encoder). Note `pdf-craft 2.7.1` still defaults to v1 `DeepSeek-OCR`. |
| **`PaddlePaddle/PaddleOCR`** | `v3.8.0` (2026-12-03) | Apache-2.0 | `PaddleOCR-VL` 1.5/1.6 (~0.9B, PP-DocLayoutV3, ~94–96% OmniDocBench reported); newer than `pdf2epub-ai`'s pin (`3.7.0`). |

### 1.4 Anchor Baseline Snapshot (`corpus/v1/test-book`, 8 Books, 247 Pages)

From `docs/benchmarks/test-book-report.md` (exposed v1 set, for architectural diagnosis only — **not** Sealed v2):

| Tool | Packaging | Mean Book/100 | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Sec/Page | API $/100p |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `pdf_craft 2.7.1` (`DeepSeek-OCR`, Colab L4) | `Native EPUB3` | **64.33** | 0.313 | **38.8%** | **3.2%** | 0.643 | 100.0% | 7/8 | 44.89s | $0.000 *(GPU)* |
| `unspine` (default VLM baseline + Decisions) | `Native EPUB3` | **63.70** | **0.341** | 26.2% | 3.8% | **0.733** | 100.0% | 7/8 | 3.49s | $0.163 |
| `mineru_standard 4.4.6` (`MinerU2.5-Pro-1.2B`) | `(+pandoc wrap)` | 51.41 | 0.299 | 5.0% | 9.3% | 0.665 | 99.0% | 4/8 | 2.37s | $0.000 |
| `docling 2.159.1` | `(+pandoc wrap)` | 51.15 | 0.242 | 2.5% | 4.4% | 0.592 | 100.0% | 5/8 | 0.63s | $0.000 |
| `mineru_flash 4.4.6` | `(+pandoc wrap)` | 50.61 | 0.328 | 11.2% | 10.0% | 0.662 | 100.0% | 5/8 | 0.43s | $0.000 |
| `marker 2.2.1` (`indra-ocr 1.3.1`) | `(+pandoc wrap)` | 49.40 | 0.253 | 18.8% | 8.9% | **0.751** | 25.0% | 4/8 | 0.35s | $0.000 |
| `pdftotext_pandoc` | `(+pandoc wrap)` | 25.83 | 0.000 | 0.0% | 38.3% | 0.632 | 25.0% | 3/8 | 0.01s | $0.000 |

> **Key diagnostic:** Paired vs `pdf_craft`, `unspine` actually won **6 of 8 books** (`Δ = -0.63`, 95% CI `[-7.47, +4.02]`). The entire mean deficit came from `book_ko_phwr_travel_scan` (Korean scanned book: `pdf_craft` `76.77` / Stitch `100%` / TOC `0.294` vs `unspine` `53.92` / Stitch `0%` / TOC `0.154`, **+22.85 pt swing**). Also note `marker` led on **Text NES (`0.751`)** while losing heavily on `Fig%` (`25.0%`) and `EPUBCheck` (`4/8`) via Pandoc wrapping — underscoring why Phase 3 must report extraction vs packaging separately (§3.3).

---

## 2. Architecture Deep-Dive & Harvest Matrix

### 2.1 `pdf-craft 2.7.1` Book-Assembly Deep Dive (Inspected Local Source)

What actually exists inside `bench/.venv-pdfcraft/.../pdf_craft/`:

1. **Authoritative-Incoming-Edge Cross-Page Stitching (`extractor/chapter/assembly.py`):**
   - Streams adopted pages through a SQLite disk spool (`adopted`, `edges`, `bodies`, `refs`) so only unfinished natural paragraphs stay in RAM.
   - **Design invariant:** *"Incoming edges are authoritative. Outgoing edges are a projection, never a competing edit from an earlier concurrently repaired page."* — Eliminates bidirectional merge conflicts when neighboring pages are repaired concurrently.
   - Assets (figures/tables) can sit **inside** an open paragraph as anchored floats without breaking continuation; only display formulas (`ref == 'formula'`) act as hard paragraph boundaries.
2. **Deterministic Multilingual Merge Gate (`extractor/chapter/mergeable.py`, adapted from MinerU):**
   - Checks `last(content1)` vs `first(content2)` across 4 ordered rules:
     1. `_LINE_STOP_FLAGS` (`. ! ? 。 ！ ？ ) ） ” ; ； ] 】 } > 》`) → do not merge.
     2. `_LINE_CONTINUE_FLAGS` (`[ 【 { < 《 、 , ，`) → force merge.
     3. Cross-line Latin hyphenation (`LINK_FLAGS`: `‐ ‑ ‒ – — ―`) when surrounded by Latin letters → merge and de-hyphenate.
     4. `_NUMBERING_PATTERNS` (Arabic / Roman upper+lower / Chinese numerals × `()`, `（）`, `[]`, `<>`, `.`, `)`, `、`) at start of `content2` → do not merge.
   - *(Note: missing Korean list/sentence markers like `다.`, `요.`, `·`, `①` — extend if adapted for Korean-heavy v2!)*
3. **Statistical TOC-Page Detection & Relative-Level Alignment (`extractor/toc/toc_pages.py`, `toc_levels.py`, `llm_analyser.py`):**
   - Registers normalized candidate headings in an **Aho-Corasick** automaton (`ahocorasick`) and scans body pages; each match scores `matched_count / total_doc_occurrences`, **automatically down-weighting running headers/book titles** that repeat across many pages.
   - Uses coefficient-of-variation clustering (`split_by_cv`) on heading bounding-box heights to propose preliminary hierarchy levels before optional LLM refinement (`request_guaranteed_json` + `json_repair` + strict Pydantic validator).
4. **Native-Text Geometry Furniture & Folio Extraction (`pdf/furniture.py`):**
   - Separates running header/footer/folio projection from raw OCR labels; models `Folio(style, offset, prefix, suffix)` across Arabic & Roman numerals (`D/R/r/A/a`) and decorated labels (`Page N`, `p. N`).
5. **Risk-Gated Page Semantic Review & Strict Repair (`jev.py`, `extractor/chapter/page_review.py`, `page_repair.py`):**
   - **Notable finding:** `pdf-craft 2.7.1` already ships a **TypeSafe JEV** integration (`JEV_REVIEW_THRESHOLD = 0.70`, `noul` predicate `page_passes_strict_standard`) gating an LLM repair loop with a 3-page window (`previous_page`, `target_page`, `next_page`, only `target_page` editable).
   - Repairs are validated against deterministic invariants (`[GAP_ASSET]`, `[GAP_FORMULA]`, `[GAP_MISMATCH]`, `[GAP_PARAGRAPH_METADATA]`, footnote reference anchors `⟦REF⟧` scored via suffix/prefix context windows).
   - **Our benchmark caveat:** None of this JEV/LLM layer ran in our `test-book` Colab run — `38.8%` stitch was achieved by the **deterministic** stages alone.
6. **Two-Stage Redact-and-Re-OCR (`doc_page_extractor`):**
   - Supports 3 adapters (`deepseek`, `minicpm`, `unlimited`). Second-stage OCR runs after redacting already-extracted rectangles (`_redact_rectangles`) to isolate hard regions without double-reading.
7. **Observed Defects / Bottlenecks (Root-Caused in Source):**
   - **EPUBCheck `RSC-005` on Japanese vertical/two-up docs (`ja_tategaki_novel_test`, `adv_ja_twoup_rtl_scan`):** `epub_generator/templates/nav.xhtml.jinja` unconditionally emits `<ol>...</ol>` even when `has_cover`, `has_head_chapter`, and `toc_body` are all empty (producing invalid empty `<ol></ol>`).
   - **Hardcoded `<html xml:lang="zh" lang="zh">` in `nav.xhtml.jinja`** — ignores actual book language on non-Chinese PDFs.
   - **CUDA-only local OCR & extreme latency:** `doc-page-extractor 1.2.4` refuses macOS MPS/CPU; `DeepSeek-OCR` on Colab L4 took `44.89 s/page` (`184m 48.7s` for 247p), `30.0–31.6 GiB` host RAM (OOM'd T4 12 GiB).
   - **No digital text-layer fast path** in `OCR.recognize` — re-OCRs crisp digital PDFs slowly and lowers `NES` (`0.643` vs `unspine` `0.733` and `marker` `0.751`).

### 2.2 Three New LLM / Cloud PDF→EPUB Repos

#### A. `overcuriousity/pdf2epub` (MIT — Thin `marker-pdf 1.10.2` Wrapper)
- **Architecture:** `main.py` → `modules/pdf2md.py` (calls `marker.converters.pdf.PdfConverter`, saves `.md`, `_metadata.json`, and `images/`) → `modules/mark2epub.py` (converts MD to XHTML, runs `latex2mathml`, optimizes images to max 1800px, builds OPF/NCX/nav ZIP).
- **Prompts & LLM usage:** Contains `modules/postprocessing/prompt.txt` and `template.py` asking an external LLM to emit a JSON error-pattern catalog or **a complete standalone Python regex script with hard-coded absolute paths**. Crucially, **neither file is imported anywhere in `main.py`, `pdf2md.py`, or `mark2epub.py`** — it is a manual, orphaned copy-paste workflow.
- **Multi-page / TOC / stitch / tables:** Zero book-level stitching, zero printed-TOC detection, zero cross-page state; inherits everything from stale `marker-pdf==1.10.2`.
- **Worth noticing:** `convert_math_to_mathml()` masks `<pre>`/`<code>` blocks before scanning `$`/`$$`, and replaces standalone `<p>$$...$$</p>` blocks cleanly to prevent invalid `<p><div>...</div></p>` XHTML.
- **CLI:** `python main.py [input_path] [output_path] [--max-pages INT] [--start-page INT] [--skip-epub] [--skip-md]`. Interactive `input()` prompts crash with `EOFError` in headless mode unless `--skip-epub` is passed.

#### B. `tajirhas9/pdf2epub-ai` (`PolyForm-Noncommercial-1.0.0` — Strongest New Architecture)
> **License warning:** Non-commercial only. Treat strictly as **architectural prior art**; do not copy code or prompts verbatim.

- **Pipeline & IR (`pipeline.py`, `ir.py`):** Strongly typed Pydantic IR (`Document` → `Page` → `Block`/`Span`/`Word`/`GlyphHit`/`Spread`). Checkpointed per-stage runner (`rasterize → layout → text → running → figures → spreads → order → glyphs → review → codegen → vite EPUB3 build → epubcheck`), resumable per page via `PagePartials`.
- **Digital Text-Layer Quality Gate (`textutil.py` + `stages/text.py`):**
  - Scores text layers `0..1` using **3 signals**: single-Latin-letter split-word rate (`M uham m ad`), junk/PUA/`U+FFFD` token rate, and **`wordfreq` zipf dictionary hit-rate** (`zipf > 1.0`, `min(1.0, kr/0.9)`).
  - Only trusts vector PDF text layer when `kind == VECTOR`, `quality >= min_quality`, AND `>= 90%` of words are visible (rejects hidden/invisible OCR layers). Otherwise runs OCR and treats the PDF text layer strictly as a **repair hint**.
- **Hardware-Aware Hybrid OCR:** Uses **Apple Vision (`pyobjc-framework-Vision`)** on macOS Neural Engine (~0.3 s/page) for supported scripts; falls back per-line (`LOW_CONF = 0.80`) to secondary script models in **PaddleOCR 3.7.0** (always uses Paddle for layout).
- **Running H/F & Page Labels (`stages/running.py`):** Combines layout-model roles with positional zone verification (if the layout model calls something header/footer *inside the body zone*, reclassifies it back to `CONTENT`!), strips rotated margin text (`vertical` in `SIDE`), and infers printed page labels via **dominant `num - idx` offset voting** (also deduces left/right page parity from x-position of page numbers!).
- **Reading Order & Cross-Page Continuation (`stages/order.py`):** Recursive `xycut` (RTL-aware), figure/caption-skipping paragraph merge (does not break on intervening `FIGURE`/`CAPTION`), and footnote linking via `NOTE_LABEL_RE` (excludes mid-citation numbers like `1/69`, `2:185`).
- **Two-Page Spread Stitching (`stages/spreads.py` + `prompts/spread_check.md`):** Pairs facing pages via detected page-label parity; registers gutter halves via **seam-column NCC + drift + edge continuity** (not keypoint matching, because binding gaps lack shared features). Strong seam (`NCC >= 0.6`) stitches deterministically with photometric matching; ambiguous seam sends **left crop + right crop + joined preview** to an LLM (`{"same_picture": bool, "confidence": 0..1}`).
- **Inline Special-Glyph Clustering (`stages/glyphs.py` + `prompts/glyph_resolve.md`):** Detects suspicious inline symbols/PUA glyphs, tightly crops ink runs, clusters visually identical marks by normalized correlation (`MATCH = 0.80`, cross-cluster `FAMILY = 0.50` harmonization), and verifies **each distinct glyph cluster once** with an LLM. Low confidence → **embeds the printed glyph crop as an inline image** rather than risking a hallucinated character!
- **Validated Edit-Op LLM Review (`review.py`, `llm/ops.py`, `prompts/page_review.md`):**
  - **The LLM never emits markup or rewrites whole pages unnecessarily.** It receives the page image, optional **phone-rendered EPUB screenshot**, optional zoomed block crops, and compact one-line-per-block text, and outputs structured JSON ops: `edit` (exact unique `find`/`replace`!), `fix_text`, `set_role`, `set_type`, `set_lang`, `set_layout`, `alt_text`, `reorder`, `merge`, `flag`.
  - **Hard deterministic guards in `OpApplier`:** `SequenceMatcher` similarity `>= 0.55`, length ratio `0.4..2.5` (unless block is flagged `low-confidence`/`no-text`), **locked verified glyph tokens `⟦g:…⟧` must survive unchanged and in order**, footnote markers preserved and reattached, cannot flip between text and visual block types, newly inserted special marks downgraded to `PLACEHOLDER` (`\uf8ff`) for visual re-verification!
- **EPUB3 Assembly (`web/plugins/epub/chapters.ts`):** Groups continuous pages into chapters (splits on `h1` or `MAX_PAGES_PER_CHAPTER = 40`), emits print-page `pagebreak` markers, and rewrites cross-chapter `#id` links to `chNNN.xhtml#id`.
- **Self-Reported Performance & Cost:**
  - `--no-llm` (Apple M3 Pro, Vision OCR, 200 dpi): `2.5–4 s/page` (`13–25 s/page` on two-page spreads). CPU-only Paddle: `~5–8 s/page`.
  - With LLM review (2.5–7k prompt tokens, 150–1,400 output tokens/page): cloud `deepseek-flash` (thinking off) **`~3 s/page`**; local quantized `Qwen 3.8 flash IQ2_XS` (1 slot) **`70–110 s/page`** (60% spent in uncached image prefill — 300p scan takes 6–9 hours!).
- **CLI (exact):**
  - `pdf2epub run book.pdf [--langs ko,en] [-o out.epub] [--llm | --no-llm] [--ocr-engine auto|apple|paddle] [--keep-work] [--restart] [--from-stage STAGE]`
  - Subcommands: `convert`, `review [--policy all]`, `build`, `dev`, `ui`, `init`, `llm-check`, `eval [--llm]`.
  - OpenAI-compat env/config: `LLM_BASE_URL`, `LLM_MODEL`, `LLM_API_KEY`, `llm.extra_body` (supports disabling thinking mode!), adaptive schema fallback (`json_schema → json_object → prompt-only`).

#### C. `jarodise/pdf2epub-paddle` (MIT — Cloud Jobs API Script)
- **Architecture:** Single 1,398-line file (`pdf2epub_paddle.py`) submitting the whole PDF to Baidu AIStudio's async v2 Jobs API (`https://paddleocr.aistudio-app.com/api/v2/ocr/jobs`, default model `PaddleOCR-VL-1.6`), polling `extractedPages / totalPages`, checkpointing `jobId` + JSON results locally, downloading referenced images, building EPUB via `EbookLib`.
- **Smart TOC Engine (worth noting, simple & effective):**
  - **Tier 1 (`extract_printed_toc`):** Scans first 25 pages for `Contents`/`目录` or `>= 3` lines matching trailing page numbers (`is_toc_page_num_line`), joins multi-line `Part I` + subtitle entries, and matches them to body headings (`find_matching_heading`).
  - **Tier 2 (`extract_and_filter_body_headings`):** Extracts `#`/`##`/`###` headings, strips publisher/copyright/ISBN noise, and **counts normalized heading frequencies to drop any heading appearing `>= 2` times** (catches running headers promoted to `#`).
- **Weaknesses / Anti-Patterns:**
  - Hardcodes `book.set_language("en")` and `media_type = "image/jpeg"` for every embedded image.
  - Naive line-joining reflow (`current_ends + " " + stripped` — breaks CJK without spaces!).
  - Cross-page continuation only checks `!full_stripped.endswith(terminal_chars)` with Latin punctuation.
  - No table/formula special XHTML handling beyond `markdown` library; cloud-only (requires Baidu AIStudio token + daily quota cap); `pushed 2026-08-22` (no recent maintenance).
- **CLI (exact):** `uv run pdf2epub_paddle.py [--output out.epub] [--title T] [--author A] [--auto-toc | --no-toc] [--model PaddleOCR-VL-1.6] [--url URL] input.pdf`.

### 2.3 Notable 2025–2026 VLM & Consensus Techniques

1. **`olmOCR 2` (`olmOCR-2-7B-1025`, RLVR + Binary Unit Tests):**
   - Replaces continuous edit-distance rewards (which unfairly penalize floating figures/valid formatting shifts) with **programmatic binary unit tests** via GRPO: text presence, **forbidden running H/F absence**, reading-order pair precedence, table-cell neighborhood checks, and KaTeX math checks.
   - **Direct takeaway for `unspine`:** Adopt binary unit-test assertions (especially reading-order pairs, forbidden H/F phrases, and table cell adjacency) inside `eval-book` / Sealed v2 so Phase 1–2 decisions stop overfitting to noisy global edit distance.
2. **`DeepSeek-OCR 2` (`Visual Causal Flow`, Jan/Feb 2026):**
   - Replaces fixed CLIP raster-scan patch order with `DeepEncoder V2` (compact LLM-style encoder using **bidirectional attention on visual tokens + causal attention on learnable query tokens**), constructing reading order inside the encoder before decoding.
   - **Implication:** Validates that reading-order errors originate before text generation — matching why `unspine`'s per-page VLM alone struggles on multi-column/Korean-scan layouts without stronger visual causal ordering or post-extraction layout ordering.
3. **Coarse-to-Fine Compact Document VLMs (0.9B–3B) vs General VLMs:**
   - Specialized compact parsers (`PaddleOCR-VL 1.6`, `MinerU2.5-Pro 1.2B`, `dots.ocr`, `Chandra`) achieve top OmniDocBench single-page scores (reported 90–96%+) at far lower compute than large general VLMs, **yet** on `test-book` (247p), `MinerU2.5-Pro` (`51.41`) lagged `unspine` (`63.70`) and `pdf-craft` (`64.33`) by 12+ points because **single-page parsers lack book-level stitching, HF elimination, and EPUB3 packaging**.
4. **ROVER vs Consensus Entropy / LV-ROVER (2025–2026):**
   - Classical discrete word-level **ROVER breaks down on open-ended VLMs** because minor formatting/markdown/paraphrase divergence corrupts edit-graph voting alignments (*Consensus Entropy*, arXiv 2026).
   - Two workable 2026 patterns for `unspine` zero-HITL arbitration:
     - **Anchor-locked edit-op consensus / LV-ROVER** (*DocEng 2026*): gate plurality votes with a dictionary/morphology check (and lock native text-layer tokens or verified glyphs!) when arbitrating 2+ OCR/VLM streams.
     - **Consensus Entropy / disagreement-triggered escalation:** run fast cheap extraction first; only escalate blocks/pages with high cross-stream disagreement (e.g., native layer vs VLM token mismatch, or `text_layer_quality < threshold`) to higher-tier vision models.

### 2.4 Consolidated Harvest Matrix

#### Worth Adopting into `unspine`

| # | Concrete Technique | Source | Target in `unspine` / Track | Expected Impact | Effort / Risk |
|---|---|---|---|---|---|
| 1 | **Authoritative incoming continuation edges** (single-writer merge; assets don't break paragraph flow; display formulas are hard stops) | `pdf-craft 2.7.1` (`assembly.py`) | Book stitcher (`R0-ARCH-A/B/C`) | Eliminates race/disagreement bugs when neighboring pages are repaired; lifts Stitch% toward `pdf-craft`'s `38.8%+` | Low / Low |
| 2 | **Extended multilingual `check_mergeable()`** (stop/continue punctuation + cross-line Latin hyphenation + Arabic/Roman/CJK **+ Korean** numbering) | `pdf-craft` (`mergeable.py`, MinerU) | Deterministic pre/post stitch gate | Cheap deterministic stitch win on English, CJK, and Korean scans (`book_ko_phwr_travel_scan` gap!) | Low / Low |
| 3 | **Aho-Corasick self-matching TOC-page detector** + `count / total_doc_occurrences` IDF scoring + CV height clustering + heading frequency `>= 2` H/F filter | `pdf-craft` (`toc_pages.py`, `toc_levels.py`) + `pdf2epub-paddle` | TOC builder (`R0-ARCH-B`) | Recovers printed TOC structure & suppresses running headers promoted to `<h1>`/`<h2>` | Medium / Low |
| 4 | **`text_layer_quality()` 3-signal gate** (split-word ratio + PUA/`U+FFFD`/junk ratio + `wordfreq` dictionary hit-rate + `>= 90%` visible check; treat bad hidden OCR as hint-only) | `tajirhas9/pdf2epub-ai` (`textutil.py`, `stages/text.py`) | Native text-layer router (`R0-ARCH-C`) | Higher `NES` (protects clean digital text) while avoiding poisoned OCR layers; cuts API cost dramatically | Low / Low |
| 5 | **Constrained JSON Edit-Op contract** (`edit` exact find/replace + `set_role` + `reorder` + `merge`) gated by `SequenceMatcher` similarity, length ratio, locked tokens, and footnote preservation | `tajirhas9/pdf2epub-ai` (`ops.py`) + `pdf-craft` (`page_repair.py`) | Book/page LLM repair (`R0-ARCH-B`) | Hard-caps hallucinations (`NES ≈ 1.0` invariance) and slashes output tokens vs full-page rewrites | Medium / Low |
| 6 | **Positional-zone sanity override + folio offset voting** (body-zone blocks can't be running H/F; dominant `num - idx` voting yields printed page labels & L/R parity) | `pdf2epub-ai` (`running.py`) + `pdf-craft` (`furniture.py`) | HF cleaner & `epub:type="pagebreak"` | Cuts false-positive header drops and enables print page-list navigation | Low / Low |
| 7 | **Inline glyph ink-clustering → verify once → keep-as-image fallback** (plus `PLACEHOLDER` downgrade for LLM-inserted symbols) | `tajirhas9/pdf2epub-ai` (`glyphs.py`, `ops.py`) | Rare CJK/Kangxi/symbol/PUA handling | Eliminates silent PUA/`U+FFFD`/garbled honorific bugs without per-occurrence LLM cost | Medium / Medium |
| 8 | **Binary unit-test assertions** (reading-order pairs, forbidden H/F strings, table-cell adjacency) + **cross-chapter `#id` rewriting** | `olmOCR 2` + `pdf2epub-ai` (`eval/`, `chapters.ts`) | Sealed v2 evaluator + EPUB3 writer | Prevents metric gaming and guarantees zero broken cross-chapter footnote links | Low / Low |
| 9 | **Disagreement-gated escalation / LV-ROVER** (native vs cheap VLM vs escalated VLM; lexicon-gated plurality) | 2025–2026 DocEng / Consensus Entropy | Cascade router (`R0-ARCH-C`) | Higher accuracy per dollar without paying frontier VLM cost on easy pages | Medium / Medium |
| 10 | **Two-page spread seam-NCC + LLM tie-breaker** *(optional P2+)* & **MathML `<pre>/<code>` masking** | `pdf2epub-ai` (`spreads.py`) + `overcuriousity` (`mark2epub.py`) | Scanned two-up / STEM books | Handles gutter-split plates and avoids `<p><div>` invalid XHTML around `$$...$$` | Medium / Low |

#### Anti-Patterns to Avoid

| Anti-Pattern | Source | Why It Hurts `unspine` |
| :--- | :--- | :--- |
| **LLM generating executable regex scripts w/ hard-coded paths** | `overcuriousity/pdf2epub` (`postprocessing/template.py`) | Unsafe (arbitrary code execution), fragile, non-reproducible, and not even wired into the repo's main CLI |
| **Interactive `input()` prompts / mandatory GUI TOC review** | `overcuriousity`, `pdf2epub-paddle` | Breaks headless automation, CI benchmarking, and server/API deployment |
| **Hardcoded EPUB metadata (`lang="zh"` or `lang="en"`, `image/jpeg`) & unconditional empty `<ol></ol>`** | `pdf-craft`/`epub-generator`, `pdf2epub-paddle` | Fails W3C EPUBCheck (`RSC-005`), breaks CJK/RTL rendering, mislabels PNG/WebP assets |
| **Unconditional OCR / ignoring crisp digital text layers** | `pdf-craft 2.7.1`, `pdf2epub-paddle` | 10–13× slower, huge GPU RAM (`30+ GiB`), *worse* `NES` (`0.643` vs `0.733–0.751`) on born-digital books |
| **Cloud-only proprietary OCR lock-in w/ daily page caps** | `jarodise/pdf2epub-paddle` (Baidu AIStudio API) | Breaks offline/self-host ethos, reproducibility, privacy, and large-book throughput |
| **Running quantized local thinking VLMs per page with uncached image prefill** | `pdf2epub-ai` README (`70–110 s/page` local RTX 5070 Ti) | 6–9 hours for one 300-page book; disable thinking mode for structured edit/transcription calls |
| **Classical discrete word-level ROVER across generative VLMs** | 2025–2026 OCR consensus literature | Formatting/markdown/paraphrase divergence breaks edit-graph voting and degrades output vs single best VLM |
| **Bundling `AGPL-3.0` (`pymupdf`) or `PolyForm-NC-1.0.0` (`pdf2epub-ai`) code** | `pymupdf4llm`, `pdf2epub-ai` | Violates commercial/MIT OSS hygiene — keep strictly as external benchmarks or clean-room architectural ideas |
| **Pinning stale engines (`marker-pdf==1.10.2`) or conflating `(+pandoc wrap)` bugs with extraction quality** | `overcuriousity/pdf2epub`, ad-hoc MD benchmarks | Produces unfair, misleading comparisons (e.g., penalizing `marker`'s `0.751` NES for Pandoc `4/8` EPUBCheck failures) |

---

## 3. Reproducible Phase 3 Runner Plan

### 3.1 Setup & Upgrade Commands

All existing Python venvs (`bench/.venv-{pymupdf,docling,marker,mineru,pdfcraft}`) and `epubcheck v5.4.0` are **already current**. Do **not** upgrade them unless a new release lands before Phase 3 execution.

```bash
# 1. Verify existing baselines + EPUBCheck 5.4.0 (already current)
./bench/setup_baselines.sh all
./bench/.venv-mineru/bin/mineru-kit models download --tier standard --source huggingface

# 2. Add Calibre floor (currently missing; brew cask = 9.20.0, upstream DMG = 9.21.0)
brew install --cask calibre
ebook-convert --version

# 3. Optional non-commercial Phase 3 challenger: tajirhas9/pdf2epub-ai (isolated Python 3.11 tool; DO NOT merge into repo)
#    --no-llm mode uses Apple Vision on macOS Neural Engine + PaddleOCR layout; --llm uses OpenAI-compat env vars.
uv tool install --python 3.11 "pdf2epub @ git+https://github.com/tajirhas9/pdf2epub-ai"
# Headless CLI (no-llm fast baseline):
pdf2epub run input.pdf -o out.epub --langs ko,en --no-llm --ocr-engine auto
# Headless CLI (with LLM review — pass credentials via runtime env only, never commit or log):
#   LLM_BASE_URL=... LLM_MODEL=... LLM_API_KEY=... pdf2epub run input.pdf -o out.epub --langs ko,en --llm

# 4. Optional cloud baseline (only if PADDLE_API_TOKEN is provisioned externally):
#    git clone https://github.com/jarodise/pdf2epub-paddle <scratch>/pdf2epub-paddle
#    cd <scratch>/pdf2epub-paddle && uv run pdf2epub_paddle.py --auto-toc --title "$ID" --author "bench" -o out.epub input.pdf

# 5. pdf-craft 2.7.1 (CUDA-only; run on Google Colab NVIDIA L4, NOT T4 12 GiB RAM)
#    Install: pdf-craft[local]==2.7.1 (isolated Python 3.12/3.13, transformers==4.47.1) + apt install libpoppler-glib8
#    Note: Always write extraction to *.pcex and run with NO per-book timeout on full books (~45 s/page).
#    Record explicitly whether JEV/LLM refinement is OFF (default local) or ON (separate "pdf_craft_jev_llm" row).
```

> **Skip `overcuriousity/pdf2epub` in Phase 3:** It adds zero signal over `marker 2.2.1` (we already benchmark `marker` at `2.2.1` vs its stale `1.10.2`), requires interactive stdin unless `--skip-epub`, and leaves its LLM postprocessor unwired.

### 3.2 Exact `bench/run_baselines.py` Invocations (Sealed v2)

```bash
# Smoke verify Calibre + all local baselines on 1 PDF
./bench/run_baselines.py --smoke <sample.pdf> \
  --tools pdftotext_pandoc,calibre,pymupdf4llm,marker,docling,mineru_flash,mineru_standard

# Sealed v2 single-shot test (keep --wrap-epub ON for dual MD + EPUB3 scoring; increase --timeout for full books)
./bench/run_baselines.py --corpus corpus/v2 --splits test-book --timeout 1800 \
  --tools pdftotext_pandoc,calibre,pymupdf4llm,marker,docling,mineru_flash,mineru_standard,unspine,raw_vlm

# Optional: core single-page/short-doc Sealed v2 splits
./bench/run_baselines.py --corpus corpus/v2 --splits test,test-real --timeout 600 --tools all
```

### 3.3 Fair Comparison Protocol: `Native EPUB3` vs `(+pandoc wrap)`

On `test-book` (v1), Pandoc-wrapped baselines suffered severe packaging penalties (`mineru_standard` 4/8, `docling` 5/8, `mineru_flash` 5/8, `marker` 4/8 EPUBCheck; `marker` `Fig%` dropped to `25.0%` from relative image-path mismatches). To prevent misleading claims in Phase 3:

1. **Always publish TWO side-by-side views:**
   - **Table A — End-to-End Book-to-EPUB3 (`Native EPUB3` vs `(+pandoc wrap)`):** Clearly tag the `Packaging` column (`Native EPUB3`: `unspine`, `pdf-craft`, `calibre`, `pdf2epub-ai`, `pdf2epub-paddle`; `(+pandoc wrap)`: `mineru_*`, `docling`, `marker`, `pymupdf4llm`, `raw_vlm`, `pdftotext_pandoc`). Keep failed runs scored `0.0` in denominator.
   - **Table B — Packaging-Independent Extraction Core (untouched `out.md` vs extracted XHTML body text):** Scores `Text NES / CER`, `Reading Order`, `Table TEDS / Cell Accuracy`, `HF Leak%`, and `Figure Count` **before** Pandoc wrapping so `marker`'s strong OCR (`0.751` NES) or `mineru_standard`'s layout fidelity is never obscured by Pandoc `RSC-005`/image-path errors.
2. **Audit Pandoc wrapper hygiene before Sealed v2:** `run_baselines.py` already passes `-f markdown-yaml_metadata_block` (fallback `gfm-yaml_metadata_block`), `--resource-path <md_dir:images:img:assets>`, `--metadata lang=<lang>`, and `--toc`. Verify why `marker` emitted `Fig% = 25.0%` on `test-book` (likely `marker_single` puts images in `<out_dir>/<stem>/` while `out.md` sits adjacent or uses different relative paths) and log Pandoc error taxonomy separately (`missing-resource` vs `raw-html` vs `empty-nav`).
3. **Compute, Latency & Cost Parity Disclosures:** Every Phase 3 table must report hardware tier (`CPU`, `Apple Silicon Metal/MPS`, `Colab NVIDIA L4`), cold vs warm timing, `sec/page`, peak RSS / VRAM, and **exact API `$/100p`** (`raw_vlm` and `pdf2epub-ai --llm` must match the same proxy/model budget tier or clearly label `local GPU` vs `cloud API`).
4. **Same-Class `pdf-craft` Transparency:** If reporting `pdf-craft 2.7.1`, explicitly label `pdf_craft (deterministic assembly, llm=None, jev=None)` vs any future `pdf_craft (jev+llm)` run — never mix them.
5. **Re-run Hygiene:** Run `python3 -m json.tool` / SHA-256 verification on `corpus/v2/FROZEN_V2.sha256` before scoring, pass `-Duser.language=en` to EPUBCheck, and verify zero secrets/private endpoints in `manifest.json` and `runs.jsonl`.
