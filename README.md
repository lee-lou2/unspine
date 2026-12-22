# unspine

**Cut the rigid print spine off PDFs and book photos—turn them into clean, validated, reflowable EPUB 3.3 books.**

<div align="center">

https://github.com/user-attachments/assets/465e793b-400d-433d-9ccb-b77a16523f13

</div>

`unspine` is an open-source **PDF & Image → EPUB 3.3** converter written in **Rust** (`axum` visual Web Studio + CLI + library crates). Instead of relying on brittle OCR heuristics that scramble multi-column layouts, Korean spacing, Japanese vertical text, and broken CJK CMaps—or chaining slow, redundant planner/verifier APIs—`unspine` runs a pruned **VLM-first, chunk-parallel rolling-state pipeline** (defaulting to any OpenAI-compatible Vision LLM such as `muse-ember-1.1`), fused with **Trust-Gated digital PDF text layers**, a **Book-Level Editor DSL**, **1-pass 300-DPI aged-scan recovery**, **EXIF-aware multi-image packing**, and a **pure-Rust EPUB 3.3 validator**.

![unspine Live Optical Analysis & EPUB 3.3 Conversion Demo](docs/screenshots/demo-analysis.gif)

*Live optical analysis of a 2-column Korean technical report with charts and tables: layout & region detection → real-time EPUB 3.3 reflow → non-blocking human review → verified reader preview.*

---

## Architecture Highlights (M2 + Loop-2)

- **VLM-First + Chunk-Parallel Rolling State**: Zero external planner or OCR engine dependency. A single `BookContextSeed` + sliding `RollingState` coordinates deterministic page chunks (`total_pages.clamp(1, 8)`, decoupled from concurrency) while post-VLM figure snapping anchors crops directly beside their captions—cutting ~7,000 net LOC (`-7,015` in `cb7141b`) versus the legacy multi-pass architecture while raising quality and lowering cost.
- **PDF & Multi-Image Input (EXIF-Aware)**: Accepts born-digital PDFs, scanned PDFs, and single or multi-page images (`JPG`, `PNG`, `WebP`, `GIF`, `BMP`, multi-page `TIFF`). Smartphone photos with EXIF Orientation (`3`/`6`/`8`) are automatically rotated upright and packed into a single multi-page EPUB.
- **Pre-Analyzed Interactive Web Showcase (`$0` Instant Replay)**: Six diverse CC0 1.0 real-world examples (Korean ESG report with bar chart & merged table, CS math/code lecture notes, vertical Japanese novel with ruby, aged Korean 3-chapter scan, EXIF-rotated 4-photo Korean book, and light/dark Korean tech blog screenshots) are embedded directly in the binary via `rust-embed`—replaying the full optical-scanning beam, layout overlays, live reflow, and EPUB 3.3 download with zero API or Poppler cost.
- **Book-Level Editor DSL**: A structural book pass (single-call, automatically switching to overlapping `<26K`-token chunked windows when a full book skeleton exceeds 26K estimated tokens—verified live on a 322-page Japanese book with 3 windows, 282 applied ops, `invariance_score = 1.0`, `rolled_back = false`, `$0.0217` editor cost) reconciles TOC hierarchy, cross-page prose seams, running headers/footers, and split tables. Every rewrite is gated by `O(N)` **`NES >= 0.995`** deterministic text-invariance verification with **atomic rollback** on failure.
- **Digital PDF Text-Layer Surgical Fusion**: Born-digital PDF spans are aligned onto VLM output with bounded **Myers `O(ND)`** diff only after passing **4 fail-closed Trust-Gate checks**:
  1. Rejects `/Subtype /Type3` fonts.
  2. Audits per-font and script-isolated CMap integrity.
  3. Rejects image-occluded `0 Tr`, degenerate clip, white-on-white, and zero-alpha spans.
  4. Detects Caesar / `±1`-shifted CMaps and protects Korean Hangul mid-word spacing (including monosyllable boundary guards).
- **`R4b` 1-Pass Aged-Scan 300-DPI Cascade**: `aged-scan-300` is the default for 0-character archival scans—using interior-cropped, dark-mode-safe, grain/speckle-calibrated detection (`0` false positives on crisp PNG screenshots/slides) to retry genuine low-contrast archival pages at 300 DPI. Opt into `--cascade archival` when historical scan fidelity outweighs API cost, or `--cascade off` to disable retries.
- **Zero-Blocking `ReviewLater` UX & 5 Zero-Cost Diagnostic Badges**: Conversions complete and emit a valid EPUB immediately by default (`--hitl review-later`), attaching actionable review cards and 5 deterministic zero-cost badges (`aged_scan_low_contrast`, `tc_sc_mixed_warning`, `repetition_loop_fallback`, `low_text_coverage`, `mid_word_splice_warning`)—backed by a **CJK-weighted visual text-density under-extraction guard** that catches silent VLM drops on dense scans.
- **Zero-Poisoning CJK, Table Grid & Inline Math Renderer**: Deterministic 8-step Unicode hygiene runs before health scoring, fusion, and EPUB emission—repairing macOS Hangul NFD decomposition while preserving Old Hangul (*옛한글*), mapping all 214 Kangxi Radicals (`U+2F00..=2FD5`) to Unified Ideographs at the XHTML choke point, preserving Japanese IVS (`U+E0100..=E01EF`), stripping invisible `3 Tr` legacy OCR layers & faux-bold overstrikes, sanitizing HTML `<table>` `rowspan`/`colspan` occupancy grids (`0` column overflows), rendering simple inline LaTeX (`10⁻⁴`, `F₁`, `M̂ₙ`, `\mathcal{D}`, Greek/operators) to XHTML5-safe HTML, and splitting 2-up landscape RTL/LTR book spreads.
- **4-Rung Length/Error Recovery**: Reasoning-model `finish_reason: "length"`, invalid JSON, silent under-extraction, or repetition loops traverse budget escalation → 2-strip spatial split & stitch (with `VerticalRl` right-to-left tiling, vertical-gutter verification, and single-failing-tile retry) → optional supervisor VLM → clean native / lossless raster fallback.
- **Publication-Grade EPUB 3.3 + Hardened Public Demo Security**: Pure-Rust OCF/ZIP packager (`content.opf`, `nav.xhtml` with `toc`/`landmarks`/`page-list`, `toc.ncx`, chapter-safe W3C `titlepage` landmark separation by default, theme-neutral `:lang(ko)` `keep-all` and Japanese `vertical-rl`/`<ruby>` CSS) paired with:
  - Poppler resource containment: Linux `RLIMIT_AS=768 MiB` (`UNSPINE_POPPLER_MAX_MEM_MB`), global concurrency semaphore (`UNSPINE_MAX_POPPLER_PROCS=2`), and per-subprocess timeouts.
  - Pre-Poppler `lopdf` **`O(V+E)` Form XObject DAG preflight** (blocks cyclic/deeply nested Form XObjects, `q`-stack bombs, op floods, and giant `/MediaBox` explosions before Poppler runs).
  - Bounded font-key interning (`127 B` cap) and streaming `Content::decode_iter` parsing.
  - Zero-retention per-job VLM cache in server public mode (`UNSPINE_PUBLIC_MODE=true`, stored under `<job_dir>/cache` and wiped atomically with the TTL reaper) and `HttpOnly; SameSite=Lax` (`; Secure` over HTTPS) cookie visitor isolation.

| 6 Pre-Analyzed Real-World Showcases (`$0`) | Live Split-Screen Chart & Merged Table Reflow | EXIF Smartphone Photo → Korean EPUB |
| :---: | :---: | :---: |
| ![Landing](docs/screenshots/01-landing.png) | ![Split Studio](docs/screenshots/03-split-studio.png) | ![Phone Photo EPUB](docs/screenshots/04-phone-photo.png) |

---

## Custom Conversion Rules & Post-Analysis AI Chat Editing

Guide conversions before analysis with reusable rules, then refine any converted EPUB 3.0.1 book through a persistent, block-targeted AI chat studio—with deterministic validation and multi-step Undo at every turn.

- **Pre-Analysis Rules & Global Rules Settings**: Attach optional per-document instructions or toggle quick chips (`Tables as images`, `Math as images`, `Strip headers & footers`, `Preserve original terms`) right under the upload box. View active rules in a compact summary bar + **"View all"** drawer, and manage full CRUD in **Settings** (server-persisted locally in `<data_dir>/global_rules.json` up to `50` stored / `20` active; strictly in-memory per `HttpOnly; SameSite=Lax` cookie session bucket in `UNSPINE_PUBLIC_MODE=true`). The same `RuleSet` schema works from the CLI via `--rules <path>` and repeatable `--rule "<instruction>"`.
- **Post-Analysis AI Chat Studio (1 Session per Document)**: Click any block in the EPUB preview, target a single page, or edit the whole book in a persistent multi-turn conversation (typed `EditOp` DSL + safe `StyleOverrides` CSS allowlist with no arbitrary CSS, `color`/`background`, `url()`, `@import`, or `writing-mode`). Every turn rebuilds a valid EPUB 3.0.1 package in-place with scroll-preserving preview refresh and a `30`-step Undo stack that prunes reverted image assets.
- **Global Rule Promotion**: When a chat instruction expresses a reusable preference (e.g., `"Keep all tables as images"`), `unspine` offers a non-intrusive modal / bottom-sheet to promote it into Global Rules—deduplicated against active rules and suppressed for one-off typo, deletion, metadata, or single-page fixes.

| Global Rules Settings & Presets Drawer | AI Chat Studio & Global Rule Promotion Modal | Mobile AI Editor Bottom Sheet |
| :---: | :---: | :---: |
| ![Global Rules Drawer](docs/screenshots/05-rules-bar-and-drawer.png) | ![AI Chat and Promote Modal](docs/screenshots/06-ai-chat-and-promote.png) | ![Mobile Chat Sheet](docs/screenshots/07-mobile-chat-sheet.png) |

### Verified E2E & Security Summary ([`docs/validation/rules_chat_e2e_report.md`](docs/validation/rules_chat_e2e_report.md))

| Check | Result | Notes |
|---|---|---|
| Global rule `Tables as images` (`rw_ko_annual_report_pdf`, Before vs After) | **PASS (`0E/0W`)** | 2 lossless cropped PNG tables (`1199×220`, `1184×405`) + accessible `<details>` fallback, **`7/7`** critical tokens retained, `EPUBCheck 5.4.0` `0E/0W` *(post-analysis fallback crops on jobs converted without initial table bboxes can capture neighboring blocks — non-blocking polish item)* |
| Multi-turn chat + Promotion + Undo (live 2p PDF & showcase) | **PASS (`0E/0W`)** | Page-scoped p2 PNG conversion, document-wide promotion (`201`), Undo reverts p1 & prunes reverted PNG (`0` orphans), showcase & EXIF-6 Undo preserve titles/UUIDs (`0E/0W`) |
| Global Rule Promotion precision benchmark (10 prompts) | **`TP 5/5` · `FP 0/5` · `dup 0`** | `100%` precision/recall across 5 positive/duplicate and 5 negative (typo, delete, merge, metadata, single-page) prompts |
| Offline integration & adversarial security suite (`rules_chat_tests.rs`) | **`12/12` PASS** | Public-mode visitor isolation (no disk write + TTL eviction), rate/budget/body-limit guards, XSS/CSS/prompt-injection defense, byte-equal Undo, `EPUBCheck 5.4.0` |

---

## Benchmarks (`eval-ruler-v2.1`)

All scores use the frozen deterministic **`eval-ruler-v2.1`** evaluator (`rust_ruler_sha256: a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`) at **`UNSPINE_VISION_CONCURRENCY=2`** with **10,000-resample paired bootstrap 95% CIs**. Failed, crashed, or timed-out books are excluded from completed means and reported separately (`timeouts == 0` gate); EPUB 3.3 `titlepage` landmark separation is always reported in a separate row from raw accuracy.

### 1. Head-to-Head Open-Source Comparison on `corpus/v2/dev` (29 Books, 300 Pages)

All 7 tools scored identically under frozen **`eval-ruler-v2.1`** (`rust_ruler_sha256: a806ee9cc09c...`) with W3C EPUBCheck `5.4.0` ON. Markdown-only tools (`MinerU`, `Granite`, `Docling`, `Marker`) use fair Pandoc EPUB 3.3 wrapping with `--shift-heading-level-by` so top headings are never penalized by a synthetic wrapper node:

| System | Runtime | **Book/100** | Real Docs (13) | Auth. Scans (5) | Korean (14) | Text NES | Pos Stitch | EPUBCheck 5.4.0 | Speed (`s/p`) | API `$/100p` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`unspine` M2 — Row A** (`54f01c9` 2× cold, no `#2`) | Cloud VLM | **`92.47 ± 0.26`** | **`88.53`** | **`87.22`** | **`92.40`** | **`0.934`** | **`81.1%`** | **`29/29`** | ~4–8s | `$0.189` |
| **`unspine` M2 — Row B** (default `--titlepage-landmark`) | Cloud VLM | **`93.93`** | `89.81` | `88.65` | `93.26` | `0.942` | `81.1%` | **`29/29`** | ~4–8s | `$0.189` |
| `unspine` `BASE-v2.1` (legacy reference, `da0e54c`) | Cloud VLM+Dec. | `87.32 ± 0.45` | `82.77` | `85.54` | `86.84` | `0.916` | `69.5%` | `29/29` | ~5–9s | `$0.206` |
| `pdf-craft 2.7.1` | Colab L4 CUDA | **`74.15`** | `73.19` | — | — | `0.880` | `57.3%` | `29/29` | `34.34s` | `$0` *(GPU)* |
| `MinerU 4.4.6` (`standard`) | M4 Pro local | **`73.34`** | — | `67.36` | `69.53` | `0.873` | `56.4%` | `25/29` | `2.53s` | `$0` |
| `IBM Granite Docling V2 2B` (BF16) | M4 Pro MLX | **`72.08`** | `69.54` | `71.89` | `71.22` | `0.922` | `0.0%` | `29/29` | `8.07s` | `$0` |
| `Docling 2.159.1` (multilingual `ocrmac`) | M4 Pro local | **`67.28`** | `64.48` | `59.58` | `65.87` | `0.750` | `11.4%` | `28/29` *(1 fail)* | `1.06s` | `$0` |
| `Marker 2.2.1` (`auto`) | M4 Pro local | **`63.80`** | `52.89` | `45.27` | `60.64` | `0.878` | `0.0%` | `27/29` *(1 crash)* | `0.39s` | `$0` |
| `Calibre 9.21.0` (`ebook-convert`) | CPU | **`38.57`** | `42.44` | `40.83` | `36.55` | `0.379` | `8.7%` | `28/29` | `0.10s` | `$0` |

- **Loop-2 Root-Cause Gain (5 Bug-Target `v2/dev` Books, Cold Live):** Mean Row A rose **`86.94 → 92.05` (`+5.11`)** (`v2d_real_ko_phwr_walk_scan` **`+20.19`**, `v2d_real_en_genzh_scan` **`+4.68`** with `0` raster fallback, `v2d_ko_tables_report` table grid overflows **`4 → 0`**, `v2d_real_zhs_pubchoice` tables **`4 → 2`** + intact final TOC + `M̂ₙ`/`10⁻⁴`/`F₁` HTML math).
- **Hybrid Research Note (`Granite Docling V2 2B` + `unspine` Book Engine):** Combining local Granite V2 2B pages (`$0`) with `unspine`'s cross-page stitching & BookEditor DSL lifts Granite from `72.08` to **`85.08`** (`$0` API) / **`88.99`** (`-93.4%` API cost) / **`90.76`** (`32.7%` selective escalation, `-61.9%` API cost, statistically tied with M2); full Pareto analysis in [`docs/research/v2_dev_hybrid_granite_experiments.md`](docs/research/v2_dev_hybrid_granite_experiments.md). For pure peak accuracy, cloud `unspine` M2 remains #1.

### 2. 2-Family Position-Swapped Blind Visual Judge (`dev-B` Holdout, 140 PDF-Image Audits)

Every blind evaluation showed the **actual rendered source PDF page PNGs** alongside strictly anonymized EPUB markup & full `nav.xhtml` TOC in both A/B and B/A orders (100% XML `<table>` parity, zero tool/generator leaks):

| Matchup (`unspine` M2 Row A vs) | Books × Swaps | Meta `wonder-full` W–T–L | Gemini Helium Direct Visual W–T–L | Mean 4-Axis Δ (`U−C`) | Mean TOC Δ (`U−C`) | Detailed Report |
|---|---:|---:|---:|---:|---:|---|
| vs **`pdf-craft 2.7.1`** | `10 × 2` | **`8W – 0T – 0L`** *(2 Pos-Inc)* | **`9W – 0T – 1L`** *(100%)* | `+1.03` / `+0.80` | `+1.65` / `+1.60` | [`v2_dev_pdfcraft_blind_judge.md`](docs/research/v2_dev_pdfcraft_blind_judge.md) |
| vs **`MinerU 4.4.6`** | `10 × 2` | **`9W – 0T – 1L`** *(100%)* | **`10W – 0T – 0L`** *(100%)* | `+0.70` / `+0.95` | `+1.20` / `+1.00` | [`v2_dev_oss_blind_judge.md`](docs/research/v2_dev_oss_blind_judge.md) |
| vs **`Granite Docling V2 2B`** | `10 × 2` | **`8W – 0T – 1L`** *(1 Pos-Inc)* | **`9W – 0T – 1L`** *(100%)* | `+0.94` / `+0.98` | `+1.90` / `+1.70` | [`v2_dev_granite_blind_judge.md`](docs/research/v2_dev_granite_blind_judge.md) |
| vs **`Docling 2.159.1`** | `5 × 2` | **`5W – 0T – 0L`** *(100%)* | **`5W – 0T – 0L`** *(100%)* | `+1.40` / `+1.55` | `+2.50` / `+2.20` | [`v2_dev_oss_blind_judge.md`](docs/research/v2_dev_oss_blind_judge.md) |
| vs `BASE-v2.1` (internal) | `10 × 2` | **`7W – 0T – 3L`** *(100%)* | **`7W – 1T – 2L`** *(100%)* | `+0.44` / `+0.78` | `+1.25` / `+1.30` | [`p1_gate1_blind_judge_devb.md`](docs/research/p1_gate1_blind_judge_devb.md) |

*Note: Across all three top OSS tools (`pdf-craft`, `MinerU`, `Granite V2 2B`), `unspine`'s lone pre-Loop-2 loss was the exact same single book (`v2d_real_en_genzh_scan` p2 raster fallback), which has since been fixed in Loop 2 (`0` raster fallback).*

### 3. Full Multi-Page Books (`corpus/v1/test-book` — 8 Real CC BY 4.0 Books, 247 Pages)

Scored under `eval-ruler-v2.1` with W3C EPUBCheck `5.4.0` ON:

| Tool | **Row A Book/100** | EPUBCheck 5.4.0 | vs `pdf-craft 2.7.1` |
|---|---:|---:|---|
| **`unspine` Wave C (`017d24d`)** | **`68.31`** | **`8/8` PASS** | **`+2.94 [+2.04, +3.88]`**, **`8W–0T–0L` `SIG_HIGHER`** |
| `pdf-craft 2.7.1` *(Colab L4 CUDA)* | `65.37` | `7/8` PASS | — |
| `BASE-v2` *(legacy reference)* | `64.28` | `7/8` PASS | — |
| `MinerU 4.4.6` (`standard`) | `52.52` | `4/8` PASS | — |
| `Docling 2.159.1` | `51.18` | `5/8` PASS | — |
| `Marker 2.2.1` | `49.45` | `4/8` PASS | — |
| `Calibre 9.21.0` | `41.46` | `6/8` PASS | — |

### 4. Judge-Curated Real-World PDF & Image Suite (`unspine-realworld-v1`) & Long-Doc Stress

- **`unspine-realworld-v1` (16 Judge-Admitted Items: 11 PDFs + 5 Image/Multi-Image Sets):** Curated from 24 candidates via 2-family blind judge (User Realism & Eval Signal; 3/3 trap controls unanimously rejected). Live verified across CLI & HTTP multipart upload: **`16/16` W3C EPUBCheck 5.4.0 PASS (`0/0/0`), `16/16` Rust L1–L7 PASS (`0` errors), `0` table grid overflows, `0` degraded raster pages**, EXIF-rotated 4-photo Korean novel **`NES = 1.000`**. See [`docs/benchmarks/realworld_corpus.md`](docs/benchmarks/realworld_corpus.md) and [`docs/benchmarks/realworld_v1_results.md`](docs/benchmarks/realworld_v1_results.md).
- **Long-Document Stress Tier (`21/21` books / `2,453` pages):** W3C EPUBCheck `0/0/0/0` across every book; `322p` chunked BookEditor verified live (`202.88 MiB` self Peak RSS, `0` L7 Kangxi errors after Loop 2).

> **Archival Baseline Reports**: Earlier v1 single-page/book/adversarial runs and the pre-M2 4-layer robustness campaign remain preserved untouched for reproducibility in [`docs/benchmarks/`](docs/benchmarks/), [`docs/validation/REPORT.md`](docs/validation/REPORT.md), and [`bench/VERSIONS.md`](bench/VERSIONS.md) (corpus manifests in [`corpus/v1/`](corpus/v1/)).

### Honest Limitations & Trade-Offs

- **Authentic historical scans**: On the 5 authentic 0-char `dev` scans, improvement is `+2.00` (statistically tied). Severe bleed-through and mixed-script archival scans (e.g., 1938/1986 printings) still exhibit **`~9–10%` CER** under the default `aged-scan-300` pass—use `--cascade archival` when archival precision outweighs cost.
- **Mega-books (`>= 300p`)**: VLM cost scales linearly (`~$0.66` cold for `322p`, exceeding the `$0.50` / `60p` public demo budget), though chunked BookEditor now completes cleanly (`$0.0217` editor cost, `rolled_back = false`) and self Peak RSS dropped to **`202.88 MiB`** at `322p` (tree RSS `~804 MiB` including Poppler workers).
- **Run-to-run VLM variance**: Complex scanned journals show `mean SD 1.09` with occasional `3–5 pt` swings driven by single-character OCR or heading-level differences.
- **`titlepage` landmark convention (`+1.11` pts)**: Separating page-1 cover/titlepage from `nav[epub:type="toc"]` into `landmarks` is a W3C EPUB 3.3 convention choice and is always reported separately (`Row B`) from raw accuracy (`Row A`).
- **Complex multi-level math & warm-lit phone photos**: Simple inline LaTeX renders natively to XHTML5 (`<sup>`/`<sub>`/Greek/operators), while complex multi-level display equations (`\frac`, `\sum`, `\begin{...}`) fall back to escaped `<span class="math-fallback">` text. Warm-lit smartphone book photos still trigger `R4b` 300-DPI retries due to genuine yellow paper lighting + camera grain (preserving `NES = 1.000` at slightly higher latency).
- **Sealed benchmark status**: Full 29-book `v2/dev` cold 2× baselines (`54f01c9`) and 8-book `v1/test-book` baselines (`017d24d`) predate Loop-2/2b fixes (verified `+5.11` on the 5 bug-target books and `16/16` PASS on `unspine-realworld-v1`); supervisor-executed sealed `test v2.2` evaluation remains scheduled in Phase 3.

---

## Cost & Capacity Estimates (`muse-ember-1.1`, With Prompt Caching)

Measured across **`1,268` cold live pages** (`29`-book `v2/dev` 2× cold + `5` long-document books `31–322p`) on default `muse-ember-1.1` (`reasoning_effort=low`, `balanced` preset). Because `unspine` reuses a deterministic system prompt + `BookContextSeed` across pages, observed prompt-cache hit rates average **`~54%`** (`50–70%` by language).

- **Actual Meta Model API rates (`muse-ember-1.1`)**: `$0.07 / 1M` uncached input · **`$0.002 / 1M` cached input** · `$0.35 / 1M` output (including reasoning tokens).
- *Note on benchmark table cost (`$0.189/100p`)*: `unspine`'s built-in budget estimator intentionally uses a conservative upper-bound rate (`$0.15/1M` input, `$0.60/1M` output, ignoring cache discounts) so safety caps trigger early. Actual billed API cost with caching is **`~$0.07–$0.083 / 100 pages`** (~2.3× lower).

### Per-Language Token Usage & API Cost (`1,268` Cold Live Pages)

| Language | Sample Pages | Input tok/p (Cache Hit) | Output tok/p | **Actual API $/100p (w/ Cache)** | API $/100p (No Cache) | Pages per **$10** API | **200p Books / $10** |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Korean (`ko`)** | `490p` | `5,614` (`56.5%`) | `1,875` | **`$0.083`** | `$0.105` | `~12,000p` | `~60 books` |
| **Japanese (`ja`)** | `386p` | `6,365` (`50.2%`) | `1,656` | **`$0.081`** | `$0.103` | `~12,400p` | `~62 books` |
| **Chinese Simplified (`zh-Hans`)** | `144p` | `5,439` (`55.4%`) | `1,705` | **`$0.077`** | `$0.098` | `~12,900p` | `~65 books` |
| **English (`en`)** | `192p` | `6,142` (`52.8%`) | `1,450` | **`$0.072`** | `$0.094` | `~13,900p` | `~70 books` |
| **Chinese Traditional (`zh-Hant`)** | `56p` | `4,825` (`70.1%`) | `1,670` | **`$0.069`** | `$0.092` | `~14,400p` | `~72 books` |
| **Overall Average** | **`1,268p`** | **`5,868` (`54.2%`)** | **`1,716`** | **`$0.080`** | **`$0.101`** | **`~12,600p`** | **`~63 books`** |

### Estimated Monthly Capacity by Meta Muse Code Subscription Tier

Meta Muse Code subscriptions enforce rolling **5-hour** and **weekly** allowances scaled by tier (`1× / 5× / 20× / 80×`). Based on empirical real-world measurements of **Max Usage (`$200/mo`)** accounts with prompt caching enabled, the effective allowance corresponds to roughly **`~$820–$1,180/mo` (~4.1×–5.9×, conservative `~5×` midpoint = `$1,000/mo`)** in direct `muse-ember-1.1` API value. The table below scales conservatively from that empirical `5×` Max midpoint (`Everyday / High / Power` extrapolated via Meta's published tier multipliers):

| Plan | Monthly Price | Quota Multiplier | Est. Monthly API Equiv. (w/ Cache) | Est. Pages / Month (Avg) | **Korean** (`200p` books) | **English** (`200p` books) | **Chinese (`zh-Hans`)** (`200p` books) | **Japanese** (`200p` books) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Everyday Usage** | `$5/mo` | `1×` | `~$12.5` *(~2.5×)* | `~15,700p` | `~75 books` | `~87 books` | `~80 books` | `~77 books` |
| **High Usage** | `$15/mo` | `5×` | `~$62.5` *(~4.2×)* | `~78,600p` | `~375 books` | `~435 books` | `~405 books` | `~385 books` |
| **Power Usage** | `$50/mo` | `20×` | `~$250` *(~5.0×)* | `~314,500p` | `~1,500 books` | `~1,740 books` | `~1,615 books` | `~1,545 books` |
| **Max Usage** | `$200/mo` | `80×` | `~$1,000` *(~5.0×)* | `~1,258,000p` | `~6,000 books` | `~6,970 books` | `~6,470 books` | `~6,190 books` |

*Note: These figures are approximate estimates derived from empirical measurements and **actual capacity in practice may differ** depending on document density, image/table complexity, prompt-cache hit rate, rolling 5-hour/weekly usage patterns (unused quota does not roll over), Contributor Mode settings, and provider pricing/quota policy updates. Dense scans triggering 300-DPI retries or `--cascade auto`/`archival` (`muse-spark-1.3` / `muse-wonder-1.0`) consume proportionally more quota per page. Without prompt caching, multiply page/book counts by `~0.79`.*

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
| `unspine-core` | Canonical `BookIr`, `NormBox`, `PageDraft`, `ReviewItem`, `JobEvent`, `AppConfig`, `PipelineOptions`, pure 8-step `cjk` normalizer, `rules` (`RuleSet` + safe `StyleOverrides` allowlist), and `chat` (`EditOp` + session/DTO types) |
| `unspine-pdf` | Pre-Poppler `lopdf` DAG `preflight`, bounded font-key interning & streaming decode `inspect`, Poppler `RLIMIT_AS`/semaphore `render`, 2-up spread split, whitespace-snap `crop`, EXIF-aware image-to-PDF packer |
| `unspine-ai` | OpenAI-schema `VlmClient`, chunk-parallel `context`, `image_encode`, 4-rung `recovery` (incl. `VerticalRl` tiling & silent under-extraction guard), `R4b` `cascade`, `book_editor` DSL, `DiskCache`, `AimdLimiter`, offline `ReplayProvider` |
| `unspine-verify` | 4-check Trust-Gate & Myers `fusion`, `tier0` deterministic invariants, `hitl` CAS queue (`ReviewLater` default), `book_audit` |
| `unspine-epub` | Pure-Rust EPUB 3.3 `pack`, single-renderer Preview/EPUB XHTML5 parity (with table occupancy-grid sanitizer, Kangxi normalization & inline LaTeX→HTML), theme-neutral CJK/`vertical-rl` `css`, 7-layer `validate` + EPUBCheck bridge |
| `unspine-eval` | Frozen `eval-ruler-v2.1` single-page & full-book (`eval-book`) evaluator, pure-Rust table `TEDS`, CJK canonicalization, SHA-256 gates, paired bootstrap 95% CI, Markdown/SVG reporter |
| `unspine-app` | `unspine` binary: bounded-parallel pipeline engine, CLI (`convert`, `serve`, `inspect`, `validate`, `doctor`, `eval`, `eval-book`), Axum 0.8 REST/SSE server, dual-mode `rules_store`, persistent `chat_edit` engine, security guards, `rust-embed` Web Studio & 6 pre-analyzed `$0` showcase samples |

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

# Apply conversion rules from a JSON/TOML RuleSet file and/or inline rules (repeatable)
./target/release/unspine convert input.pdf -o output.epub --rules rules.json
./target/release/unspine convert input.pdf -o output.epub --rule "Keep all tables as images" --rule "Preserve original technical terms"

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
| `--rules <PATH>` | none | — | Load a JSON or TOML `RuleSet` file of conversion rules |
| `--rule <TEXT>` | none | — | Inline natural-language conversion rule (repeatable) |
| `--replay` | `false` | — | Run offline replay mode (zero external API calls) |
| `--report <PATH>` | none | — | Write JSON verification report |

### Rules & AI Chat HTTP API Overview

| Method & Path | Purpose |
|---|---|
| `GET` / `POST /api/rules` | List active/stored rules + built-in presets, or create a rule (disk JSON locally; per-session memory in public mode) |
| `PUT` / `PATCH` / `DELETE /api/rules/{id}` | Update, toggle, or delete a stored conversion rule |
| `GET /api/jobs/{id}/chat` | Fetch the job's persistent chat session, Undo availability, and editable page summaries |
| `POST /api/jobs/{id}/chat` | Submit a scoped (`document` / `page` / `block`) edit instruction (`64 KiB` body cap); returns applied ops, optional `suggested_rule`, and preview summary |
| `POST /api/jobs/{id}/chat/undo` | Revert the latest chat turn (`30`-deep snapshot stack) and prune orphaned assets |
| `GET /api/jobs/{id}/pages/{page}/blocks` | List selectable blocks (`id`, `kind`, `render_mode`, `bbox`, `asset_id`) for block-level chat targeting |

*Default server limits (`ServerConfig` in `unspine.toml`): `20` active rules (`50` stored locally), `300` chars/rule, `20` chat turns/job (`40`/day), `2,000` chars/message, `$0.25` chat spend/job.*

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
# 1. Judge-curated Real-World PDF & Image Suite (unspine-realworld-v1, 16 items)
python3 corpus/realworld/build_realworld_corpus.py
python3 corpus/realworld/curate_with_judge.py --verify-checksums
python3 bench/realworld_eval.py --binary ./target/release/unspine --out-dir bench/results/realworld-latest
# Or test a live Web Studio server end-to-end (PDFs + multi-image upload):
python3 bench/realworld_eval.py --server-url http://127.0.0.1:8787 --out-dir bench/results/realworld-server

# 2. Fetch copyright-clean v1 CC BY 4.0 corpora
python3 corpus/v1/fetch_real_corpus.py   # verifies FROZEN_REAL.sha256 (16 docs)
python3 corpus/v1/fetch_book_corpus.py   # verifies FROZEN_BOOK.sha256 (8 books, 247 pages)

# 3. Install isolated baseline virtualenvs & W3C EPUBCheck 5.4.0
bash bench/setup_baselines.sh

# 4. Run unspine + baselines & score deterministically (eval-ruler-v2.1 + 10k bootstrap 95% CI)
python3 bench/run_baselines.py --corpus corpus/v1 --splits test-book --timeout 600 --unspine-bin ./target/release/unspine --env-file .env
./target/release/unspine eval-book --corpus corpus/v1 --results bench/results/<book-run-id> --out-md book-report.md
```

---

## License

MIT © 2026 JAKE
