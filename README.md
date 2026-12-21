# unspine

**Cut the rigid print spine off PDFs and turn them into clean, validated, reflowable EPUB 3.3 books.**

`unspine` is an open-source **PDF → EPUB 3.3** converter written in **Rust** (`axum` visual Web Studio + CLI + library crates). Instead of relying on brittle heuristic extractors that scramble multi-column layouts, Korean spacing, Japanese vertical text, and broken CJK CMaps—or chaining slow, redundant planner/verifier APIs—`unspine` runs a pruned **VLM-first, chunk-parallel rolling-state pipeline** (defaulting to any OpenAI-compatible Vision LLM such as `muse-ember-1.1`), fused with **Trust-Gated digital PDF text layers**, a **Book-Level Editor DSL**, **1-pass 300-DPI aged-scan recovery**, and a **pure-Rust EPUB 3.3 validator**.

![unspine Live Optical Analysis & EPUB 3.3 Conversion Demo](docs/screenshots/demo-analysis.gif)

*Live optical analysis of a 2-column Korean technical report with charts and tables: layout & region detection → real-time EPUB 3.3 reflow → non-blocking human review → verified reader preview.*

---

## Architecture Highlights (M2 Release Candidate)

- **VLM-First + Chunk-Parallel Rolling State**: Zero external planner or OCR engine dependency. A single `BookContextSeed` + sliding `RollingState` coordinates parallel page chunks while post-VLM figure snapping anchors crops directly beside their captions—cutting ~7,000 net LOC (`-7,015` in `cb7141b`) versus the legacy multi-pass architecture while raising quality and lowering cost.
- **Book-Level Editor DSL**: A structural book pass (single-call, automatically switching to overlapping `<26K`-token chunked windows when a full book skeleton exceeds 26K estimated tokens—verified live on a 322-page Japanese book with 3 windows, 282 applied ops, `invariance_score = 1.0`, `rolled_back = false`, `$0.0217` editor cost) reconciles TOC hierarchy, cross-page prose seams, running headers/footers, and split tables. Every rewrite is gated by `O(N)` **`NES >= 0.995`** deterministic text-invariance verification with **atomic rollback** on failure.
- **Digital PDF Text-Layer Surgical Fusion**: Born-digital PDF spans are aligned onto VLM output with bounded **Myers `O(ND)`** diff only after passing **4 fail-closed Trust-Gate checks**:
  1. Rejects `/Subtype /Type3` fonts.
  2. Audits per-font and script-isolated CMap integrity.
  3. Rejects image-occluded `0 Tr`, degenerate clip, white-on-white, and zero-alpha spans.
  4. Detects Caesar / `±1`-shifted CMaps and protects Korean Hangul mid-word spacing.
- **`R4b` 1-Pass Aged-Scan 300-DPI Cascade**: `aged-scan-300` is the default for 0-character archival scans—retrying flagged low-contrast pages at 300 DPI for a fraction of a cent per page. Opt into `--cascade archival` when historical scan fidelity outweighs API cost, or `--cascade off` to disable retries.
- **Zero-Blocking `ReviewLater` UX & 5 Zero-Cost Diagnostic Badges**: Conversions complete and emit a valid EPUB immediately by default (`--hitl review-later`), attaching actionable review cards and 5 deterministic zero-cost badges:
  - `aged_scan_low_contrast` — 0-char low-contrast archival scan detected
  - `tc_sc_mixed_warning` — unexpected Traditional/Simplified Chinese script mixing
  - `repetition_loop_fallback` — VLM repetition loop caught and recovered
  - `low_text_coverage` — extracted text coverage fell below page-signal expectation
  - `mid_word_splice_warning` — suspicious mid-word cross-page or inline splice
- **Zero-Poisoning CJK & Multilingual Engine**: Deterministic 8-step Unicode hygiene runs before health scoring, fusion, and EPUB emission—repairing macOS Hangul NFD decomposition while preserving Old Hangul (*옛한글*), mapping all 214 Kangxi Radicals (`U+2F00..=2FDF`) to Unified Ideographs, preserving Japanese IVS (`U+E0100..=E01EF`), stripping invisible `3 Tr` legacy OCR layers & faux-bold overstrikes, and splitting 2-up landscape RTL/LTR book spreads.
- **4-Rung Length/Error Recovery**: Reasoning-model `finish_reason: "length"`, repetition loops, or empty responses traverse budget escalation → 2-strip spatial split & stitch → optional supervisor VLM → clean native / lossless raster fallback, preventing silent blank or dropped pages.
- **Publication-Grade EPUB 3.3 + Hardened Public Demo Security**: Pure-Rust OCF/ZIP packager (`content.opf`, `nav.xhtml` with `toc`/`landmarks`/`page-list`, `toc.ncx`, W3C `titlepage` landmark separation by default, theme-neutral `:lang(ko)` `keep-all` and Japanese `vertical-rl`/`<ruby>` CSS) paired with:
  - Poppler resource containment: Linux `RLIMIT_AS=768 MiB` (`UNSPINE_POPPLER_MAX_MEM_MB`), global concurrency semaphore (`UNSPINE_MAX_POPPLER_PROCS=2`), and per-subprocess timeouts.
  - Pre-Poppler `lopdf` **`O(V+E)` Form XObject DAG preflight** (blocks cyclic/deeply nested Form XObjects, `q`-stack bombs, op floods, and giant `/MediaBox` explosions before Poppler runs).
  - Bounded font-key interning (`127 B` cap) and streaming `Content::decode_iter` parsing.
  - Zero-retention per-job VLM cache in server public mode (`UNSPINE_PUBLIC_MODE=true`, stored under `<job_dir>/cache` and wiped atomically with the TTL reaper) and `HttpOnly; Secure; SameSite=Lax` cookie visitor isolation.

| Clean Landing & 1-Click Samples | Live Split-Screen Optical Scan & Reflow | Plain-Language Human Review Modal |
| :---: | :---: | :---: |
| ![Landing](docs/screenshots/01-landing.png) | ![Split Studio](docs/screenshots/03-split-studio.png) | ![HITL Review Modal](docs/screenshots/02-hitl-modal.png) |

---

## Benchmarks (`eval-ruler-v2.1`)

All scores use the frozen deterministic **`eval-ruler-v2.1`** evaluator (`rust_ruler_sha256: a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`) at **`UNSPINE_VISION_CONCURRENCY=2`** with **10,000-resample paired bootstrap 95% CIs**. Failed, crashed, or timed-out books are excluded from completed means and reported separately (`timeouts == 0` gate); EPUB 3.3 `titlepage` landmark separation is always reported in a separate row from raw accuracy.

### 1. Two-Row Reporting on `corpus/v2/dev` (29 Books, 300 Pages)

Measured via 2× cold repeat on frozen pre-RC `54f01c9` (`UNSPINE_VISION_CONCURRENCY=2`; pruned RC `0f73f03` verified at `$0` cache parity `+0.63` on 23 exact-hit books + 6-book cold check `90.04`; full 29-book RC cold 2× refresh scheduled alongside Phase 3):

| Pipeline | Mode | **Book/100** | Δ vs `BASE-v2.1` | 95% Bootstrap CI | Key Sub-Slices | Rev/100p | Silent True-Defect | API $/p | EPUBCheck 5.4.0 |
|---|---|---:|---:|---:|---|---:|---:|---:|---:|
| `BASE-v2.1` (`da0e54c`) | Legacy reference | `87.32 ± 0.45` | — | — | — | `133.0` | — | `$0.00206` | `29/29` PASS |
| **M2 Pre-RC (`54f01c9`) — Row A** | `--no-titlepage-landmark` *(raw accuracy)* | **`92.47 ± 0.26`** | **`+5.15`** | **`[+3.43, +6.86]` `SIG_HIGHER`** | `dev-B` holdout `+4.37` · `real_public` `+5.51` · `ko` `+4.91` | **`0.2`** | **`0.0%`** | **`$0.00189`** *(`$0.113/60p`)* | **`29/29` PASS** |
| **M2 Pre-RC (`54f01c9`) — Row B** | Default `--titlepage-landmark` | **`93.93`** | *(includes `+1.11` isolated W3C `landmarks` titlepage separation)* | — | — | **`0.2`** | **`0.0%`** | **`$0.00189`** | **`29/29` PASS** |

### 2. Full Multi-Page Books (`corpus/v1/test-book` — 8 Real CC BY 4.0 Books, 247 Pages)

Measured on Wave C (`017d24d`) under `eval-ruler-v2.1` with EPUBCheck ON *(final RC re-benchmark + sealed `test v2.2` run in progress)*:

| Tool | **Row A Book/100** | EPUBCheck 5.4.0 | vs `pdf-craft 2.7.1` |
|---|---:|---:|---|
| **`unspine` Wave C (`017d24d`)** | **`68.31`** | **`8/8` PASS** | **`+2.94 [+2.04, +3.88]`**, **`8W–0T–0L` `SIG_HIGHER`** |
| `pdf-craft 2.7.1` *(Colab L4 CUDA)* | `65.37` | `7/8` PASS | — |
| `BASE-v2` *(legacy reference)* | `64.28` | — | — |

### 3. 2-Family Blind A/B Judge (`dev-B`, 10 Books)

Position-swapped blind comparison of Wave C (`017d24d`) vs `BASE-v2.1`:

- **Meta judge**: **`7W–0T–3L`**
- **Gemini judge**: **`7W–1T–2L`**
- **Position-swap consistency**: **`100%`** (`ρ = 0.916`)

### 4. Long-Document Stress Suite

- **`21/21` books / `2,453` pages**: W3C EPUBCheck `0/0/0/0` errors/warnings across every book.
- **Peak RSS**: `101–229 MiB` self (`< 250 MiB` 2-up spread tree).

> **Judge-Curated Real-World PDF & Image Suite (`unspine-realworld-v1`)**: For ongoing regression and release gating across real-world PDFs and smartphone/screenshot images (EXIF-rotated multi-photo books, Korean reports, arXiv 2-col papers, vertical Japanese with ruby, aged scans, 2-up spreads, tech blog/slide PNGs), see [`docs/benchmarks/realworld_corpus.md`](docs/benchmarks/realworld_corpus.md) and [`docs/benchmarks/realworld_v1_results.md`](docs/benchmarks/realworld_v1_results.md) (`16/16` EPUBCheck 5.4.0 & Rust L1–L7 PASS, `0` table grid overflows, `0` degraded pages; runner: `python3 bench/realworld_eval.py`).
>
> **Archival Baseline Reports**: Earlier v1 single-page/book/adversarial runs and the pre-M2 4-layer robustness campaign remain preserved untouched for reproducibility in [`docs/benchmarks/`](docs/benchmarks/), [`docs/validation/REPORT.md`](docs/validation/REPORT.md), and [`bench/VERSIONS.md`](bench/VERSIONS.md) (corpus manifests in [`corpus/v1/`](corpus/v1/)).

### Honest Limitations & Trade-Offs

- **Authentic historical scans**: On the 5 authentic 0-char `dev` scans, improvement is `+2.00` (statistically tied). Severe bleed-through and mixed-script archival scans (e.g., 1938/1986 printings) still exhibit **`~9–10%` CER** under the default `aged-scan-300` pass—use `--cascade archival` when archival precision outweighs cost.
- **Mega-books (`>= 300p`)**: VLM cost scales linearly (`~$0.66` cold for `322p`, exceeding the `$0.50` / `60p` public demo budget), though chunked BookEditor now completes cleanly (`$0.0217` editor cost, `rolled_back = false`) and self Peak RSS dropped to **`202.88 MiB`** at `322p` (tree RSS `~804 MiB` including Poppler workers).
- **Run-to-run VLM variance**: Complex scanned journals show `mean SD 1.09` with occasional `3–5 pt` swings driven by single-character OCR or heading-level differences.
- **`titlepage` landmark convention (`+1.11` pts)**: Separating page-1 cover/titlepage from `nav[epub:type="toc"]` into `landmarks` is a W3C EPUB 3.3 convention choice and is always reported separately (`Row B`) from raw accuracy (`Row A`).
- **Pending verification**: The `v2/dev` cold 2× numbers (`54f01c9`) and `v1/test-book` numbers (`017d24d`) predate the pruned RC (`0f73f03`); full RC cold 2× re-benchmarks and supervisor-executed sealed `test v2.2` evaluation are scheduled in Phase 3.

---

## Architecture Overview

```text
PDF / Images Input
  │
  ▼
[unspine-pdf]    Pre-Poppler lopdf O(V+E) Form XObject DAG preflight + Poppler containment
  │              CMapHealth, 3 Tr / faux-bold / occlusion guard, 2-up spread split, 300-DPI crops
  ▼
[unspine-core]   8-step CJK Normalizer (NFC, 214 Kangxi map, Old Hangul & IVS safe)
  │
  ▼
[unspine-ai]     VLM-First Chunk-Parallel Rolling State (BookContextSeed + RollingState)
  │              OpenAI-schema Vision LLM (default muse-ember-1.1), 4-rung recovery, R4b cascade
  │              + Book-Level Editor DSL (single-call or >26K-token chunked windows, NES >= 0.995)
  ▼
[unspine-verify] 4-Check Digital PDF Fusion Trust-Gate + bounded Myers O(ND) surgical alignment
  │              Tier-0 deterministic invariants, 5 diagnostic badges, ReviewLater HITL queue
  ▼
[unspine-epub]   Single-Renderer BookIr → XHTML5 + Theme-Neutral CJK / vertical-rl CSS
  │              Pure-Rust EPUB 3.3 Packager + 7-Layer Validator (+ optional EPUBCheck 5.x)
  ▼
Validated .epub  +  [unspine-app] Axum 0.8 Live Scanning Web Studio & CLI
```

### Workspace Crates

| Crate | Purpose |
|---|---|
| `unspine-core` | Canonical `BookIr`, `NormBox`, `PageDraft`, `ReviewItem`, `JobEvent`, `AppConfig`, `PipelineOptions`, and pure 8-step `cjk` normalizer |
| `unspine-pdf` | Pre-Poppler `lopdf` DAG `preflight`, bounded font-key interning & streaming decode `inspect`, Poppler `RLIMIT_AS`/semaphore `render`, 2-up spread split, whitespace-snap `crop`, image-to-PDF packer |
| `unspine-ai` | OpenAI-schema `VlmClient`, chunk-parallel `context`, `image_encode`, 4-rung `recovery`, `R4b` `cascade`, `book_editor` DSL, `DiskCache`, `AimdLimiter`, offline `ReplayProvider` |
| `unspine-verify` | 4-check Trust-Gate & Myers `fusion`, `tier0` deterministic invariants, `hitl` CAS queue (`ReviewLater` default), `book_audit` |
| `unspine-epub` | Pure-Rust EPUB 3.3 `pack`, single-renderer Preview/EPUB XHTML5 parity, theme-neutral CJK/`vertical-rl` `css`, 7-layer `validate` + EPUBCheck bridge |
| `unspine-eval` | Frozen `eval-ruler-v2.1` single-page & full-book (`eval-book`) evaluator, pure-Rust table `TEDS`, CJK canonicalization, SHA-256 gates, paired bootstrap 95% CI, Markdown/SVG reporter |
| `unspine-app` | `unspine` binary: bounded-parallel pipeline engine, CLI (`convert`, `serve`, `inspect`, `validate`, `doctor`, `eval`, `eval-book`), Axum 0.8 REST/SSE server, security guards, and `rust-embed` Web Studio |

---

## Quick Start

### Prerequisites

- **Rust** `1.89+`
- **Poppler** (`pdftoppm`, `pdftotext`, `pdfinfo`):
  - macOS: `brew install poppler`
  - Ubuntu/Debian: `sudo apt-get install poppler-utils`
- Optional: Java 17+ and [W3C EPUBCheck 5.x](https://github.com/w3c/epubcheck/releases) for external EPUBCheck certification.

### Configure Vision Provider

Copy `.env.example` to `.env` and configure any **OpenAI-compatible Vision LLM** (`muse-ember-1.1`, OpenAI, OpenRouter, Ollama, vLLM, etc.)—only `UNSPINE_VISION_*` credentials are needed.

```bash
cp .env.example .env
# Edit .env with UNSPINE_VISION_API_BASE, UNSPINE_VISION_API_KEY, UNSPINE_VISION_MODEL
# (optional: UNSPINE_SUPERVISOR_* for flagged hard-page escalation)
```

### Build & Run

The winning M2 RC pipeline (`VLM-first` + `Book-Level Editor DSL` + `Digital Fusion` + `aged-scan-300` + `titlepage` landmark separation + `review-later` HITL) is **enabled by default**—no extra flags required.

```bash
# Build release binary (includes embedded Web Studio)
cargo build --release

# Verify local Poppler, EPUBCheck, and Vision provider connectivity
./target/release/unspine doctor

# Launch the visual Axum Web Studio (http://127.0.0.1:8787)
./target/release/unspine serve --port 8787

# Convert a PDF with defaults (zero extra flags needed)
./target/release/unspine convert input.pdf -o output.epub

# Convert images or an image directory into one multi-page EPUB
./target/release/unspine convert page_1.jpg page_2.png page_3.webp -o book.epub
./target/release/unspine convert ./scanned_pages/ -o book.epub

# Key opt-out / opt-in overrides
./target/release/unspine convert input.pdf -o output.epub --no-titlepage-landmark   # Row A raw-accuracy layout
./target/release/unspine convert input.pdf -o output.epub --book-editor off         # disable Book-Level Editor DSL
./target/release/unspine convert input.pdf -o output.epub --no-digital-fusion       # disable PDF text-layer fusion
./target/release/unspine convert scan.pdf  -o output.epub --cascade archival        # aggressive archival scan recovery
./target/release/unspine convert input.pdf -o output.epub --hitl ask-on-uncertain   # blocking review on uncertain pages

# Inspect PDF health & CMap diagnostics offline ($0)
./target/release/unspine inspect input.pdf

# Validate any EPUB 3.3 file (7-layer Rust validator + optional EPUBCheck)
./target/release/unspine validate output.epub --epubcheck
```

### Key CLI Flags (`unspine convert`)

| Flag | Default | Env Var | Purpose |
|---|---|---|---|
| `--no-titlepage-landmark` / `--titlepage-landmark=false` | `true` | `UNSPINE_TITLEPAGE_LANDMARK` | Keep page-1 cover/titlepage inside `nav[epub:type="toc"]` instead of separating to `landmarks` (`Row A`) |
| `--book-editor <MODE>` | `same` | `UNSPINE_BOOK_EDITOR` | Structural Book-Level Editor DSL: `same`, `off`, `spark`, `wonder`, or explicit model ID |
| `--no-digital-fusion` / `--digital-fusion=false` | `true` | `UNSPINE_DIGITAL_FUSION` | Disable 4-check Trust-Gated PDF text-layer surgical fusion |
| `--cascade <MODE>` | `aged-scan-300` | `UNSPINE_CASCADE_MODE` | Scan retry cascade: `off`, `aged-scan-300`, `archival`, `auto`, `aged-scan-wonder` |
| `--escalation-budget-pct <0..=100>` | `15` | `UNSPINE_ESCALATION_BUDGET_PCT` | Cap percentage of book pages eligible for Tier-2 model escalation |
| `--hitl <MODE>` | `review-later` | `UNSPINE_HITL_MODE` | `review-later` (non-blocking), `auto`, `ask-on-uncertain`, `always-review-complex` |
| `--cache-dir <PATH>` | OS cache dir | `UNSPINE_CACHE_DIR` | Override local VLM disk cache directory |
| `--replay` | `false` | — | Run offline replay mode (zero external API calls) |
| `--report <PATH>` | none | — | Write JSON verification report |

### Docker & Public Deployment

```bash
docker build -t unspine .
docker run --rm -p 8787:8787 --env-file .env unspine
```

The container builds natively for `linux/arm64` and `linux/amd64`, binds `0.0.0.0:8787`, exposes `GET /api/health`, and enforces server-side cost, memory, and abuse guards (also documented in [`.env.example`](.env.example)):

| Env Var | Default | Public Recommended | Purpose |
|---|---:|---:|---|
| `UNSPINE_PUBLIC_MODE` | `false` | `true` | Locks provider URLs/API keys (`403`), isolates VLM cache inside `<job_dir>/cache`, and enforces `HttpOnly; Secure; SameSite=Lax` cookie isolation (`404` across visitors) |
| `UNSPINE_TRUST_PROXY_HEADERS` | `false` | `true` | Honors `CF-Connecting-IP` only when peer is a private/loopback proxy |
| `UNSPINE_MAX_COST_USD_CAP` | `2.0` | `1.5`–`2.0` | Hard server ceiling on per-job `max_cost_usd` |
| `UNSPINE_DAILY_BUDGET_USD` | `10.0` | `5.0`–`10.0` | Server-wide UTC daily budget; rejects new jobs (`402`) |
| `UNSPINE_MAX_CONCURRENT_JOBS` | `2` | `1`–`2` | Global concurrent job cap |
| `UNSPINE_IP_MAX_JOBS_PER_DAY` | `10` | `5`–`10` | Max paid jobs per client IP per UTC day |
| `UNSPINE_IP_MAX_FREE_JOBS_PER_DAY` | `20` | `10`–`20` | Max zero-cost replay/dry-run jobs per IP per UTC day |
| `UNSPINE_IP_MAX_CONCURRENT_JOBS` | `1` | `1` | Max simultaneous active jobs per client IP |
| `UNSPINE_MAX_UPLOAD_MB` | `25` | `25` | Max size (MiB) per uploaded PDF |
| `UNSPINE_MAX_PAGES_PER_PDF` | `80` | `60`–`80` | Max page count per uploaded PDF |
| `UNSPINE_MAX_FILES_PER_UPLOAD` | `3` | `3` | Max PDFs per batch upload |
| `UNSPINE_JOB_TTL_SECS` | `3600` | `3600` | Auto-deletes finished/expired job artifacts & per-job cache |
| `UNSPINE_POPPLER_MAX_MEM_MB` | `768` | `768` | Linux `RLIMIT_AS` per Poppler child (`0` disables) |
| `UNSPINE_MAX_POPPLER_PROCS` | `2` | `2` | Global simultaneous Poppler child semaphore (`1..=16`) |
| `UNSPINE_RENDER_TIMEOUT_SECS` | `60` | `90`–`120` | `pdftoppm` render timeout |
| `UNSPINE_PDFTOTEXT_TIMEOUT_SECS` | `20` | `20`–`30` | `pdftotext` subprocess timeout |
| `UNSPINE_PDFINFO_TIMEOUT_SECS` | `15` | `15`–`20` | `pdfinfo` / `pdfimages` subprocess timeout |
| `UNSPINE_VISION_TIMEOUT_SECS` | `120` | `120` | Vision API request timeout |

### Reproducing Benchmarks

```bash
# 1. Fetch copyright-clean CC BY 4.0 corpora
python3 corpus/v1/fetch_real_corpus.py   # verifies FROZEN_REAL.sha256 (16 docs)
python3 corpus/v1/fetch_book_corpus.py   # verifies FROZEN_BOOK.sha256 (8 books, 247 pages)

# 2. Install isolated baseline virtualenvs & W3C EPUBCheck 5.4.0
bash bench/setup_baselines.sh

# 3. Run unspine + baselines
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-real --unspine-bin ./target/release/unspine --env-file .env
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-book --timeout 600 --unspine-bin ./target/release/unspine --env-file .env

# 4. Score deterministically (eval-ruler-v2.1 + 10,000-resample paired bootstrap 95% CI)
./target/release/unspine eval --corpus corpus/v1 --results bench/results/<real-run-id> --split test-real --out-md report.md --out-svg pareto.svg
./target/release/unspine eval-book --corpus corpus/v1 --results bench/results/<book-run-id> --out-md book-report.md
```

---

## License

MIT © 2026 Seungguk Jang
