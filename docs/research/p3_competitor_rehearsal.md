# Phase 3 Competitor Preparation & Rehearsal (`P3-COMPETITOR-REHEARSAL`)

> **Date:** 2026-12-20  
> **Spend:** `$0.00` (zero LLM API calls; zero paid Colab VMs launched)  
> **Runner:** `bench/research/run_competitors_v2_2.py`  
> **Rehearsal Corpus:** 2 `dev` PDFs (`v2d_en_acad_2col.pdf` 7p digital + `v2d_ko_monograph_scan.pdf` 9p scan = **16 pages**)  
> **Host:** Apple M4 Pro, 64.0 GiB RAM, macOS 26.6.2 (`arm64`), OpenJDK `17.0.20`, `pandoc 3.10`, `EPUBCheck v5.4.0`

## 1. Installed Tool & Version Matrix

| Competitor | Local Status | Exact Version | Key Sub-Packages / Models | License | Local Device / Mode | EPUB Packaging |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`calibre`** (`ebook-convert`) | **READY** (`/Applications/calibre.app`) | `9.21.0` | Native `ebook-convert` CLI (installed via `brew install --cask calibre`) | GPL-3.0 | CPU | Native EPUB |
| **`docling`** | **READY** (`bench/.venv-docling`) | `2.159.1` | `docling-core==2.110.0`, `docling-parse==7.29.1`, `ocrmac==1.0.1`, `torch==2.16.0`, `transformers==5.27.1`, `pypdfium2==5.15.2` | MIT | `auto` + Apple Vision `ocrmac` (`ko-KR,ja-JP,zh-Hans,zh-Hant,en-US`) | Pandoc `3.10` EPUB 3.3 |
| **`mineru`** (`mineru-kit`) | **READY** (`bench/.venv-mineru`) | `4.4.6` | `docvortex==0.8.13`, `mineru-llama-cpp==0.2.3`, `mineru-vl-utils==2.1.0`, `torch==2.16.0`, `transformers==5.27.1`, `pypdfium2==5.15.2`; `~/.mineru/models/MinerU2.5-Pro-2605-1.2B-GGUF` + `MinerU-4_models_torch` present | `LicenseRef-MinerU-Open-Source-License` | `--tier standard` (`mps_torch+metal_llamacpp`) | Pandoc `3.10` EPUB 3.3 |
| **`marker`** (`marker_single`) | **READY** (`bench/.venv-marker`) | `2.2.1` | `indra-ocr==1.3.1`, `surya-ocr==0.24.1`, `pypdfium2==5.10.1` | Apache-2.0 (code; verify weight cards separately) | `--mode auto` (picks `fast` / Indra ONNX on CPU/MPS) | Pandoc `3.10` EPUB 3.3 |
| **`pdf_craft`** | **CUDA-ONLY** (`bench/.venv-pdfcraft` installed; Colab L4 ready) | `2.7.1` | `doc-page-extractor==1.2.4`, `epub-generator==0.1.7`, `torch==2.16.0`, `transformers==4.47.1`, `pypdf==6.21.4`, `pdf2image==1.17.1` | MIT | Blocked on macOS; run via Google Colab **NVIDIA L4** | Native EPUB 3 |

### Supporting Tooling

- **`pandoc`:** `3.10` (`/opt/homebrew/bin/pandoc`, Lua `5.4`) — wraps Markdown-only tools (`docling`, `mineru`, `marker`) using `-f markdown-yaml_metadata_block -t epub3 --resource-path <md_dir:image_dirs> --metadata title=<book_id> --metadata lang=<auto_script> --toc` (with `gfm-yaml_metadata_block` fallback and ASCII control-char stripping).
  - `<auto_script>` is computed strictly from the **tool's own extracted Markdown** via Unicode script counts (Hangul -> `ko`, Kana -> `ja`, Han -> `zh`, else `en`) — **zero truth-file usage**, works on opaque sealed IDs.
- **`EPUBCheck`:** `v5.4.0` (`bench/.tools/epubcheck/epubcheck.jar`, invoked with `-Duser.language=en`).
- **`google-colab-cli` (`colab`):** `v0.8.0` installed *(update `0.8.1` available; not upgraded tonight)*. Authenticated via `oauth2` (account redacted), **`4,435.85` compute units** available, **`0` active assignments**, **`0.00/hr`** usage rate. No paid VM was launched tonight.

## 2. Dry Rehearsal Results (`dev` 2 Books, 16 Pages, `$0.00`)

Staged via symlinks into a temporary handoff layout (`/tmp/p3_comp_rehearsal/pdfs/`, zero PDFs copied into repo), executed via `bench/research/run_competitors_v2_2.py`, and scored end-to-end with `bench/research/run_sealed_v2_2.py --score-only` (isolated temp truth dir + isolated `--eval-log`, ruler `a806ee9cc09c`, `cost=$0.0000`).

### 2.1 Runner Telemetry & Projected 519-Page Wall Time

| Tool | Books OK | EN 7p (s) | KO Scan 9p (s) | Total (s) | Mean s/p | Peak RSS (MB) | Imgs (EN/KO) | Detected `lang` (EN/KO) | EPUBCheck `v5.4.0` | Est. 519p Wall (Local) |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | :---: | :---: | :---: | ---: |
| **`docling`** *(default `ocr-lang`, first pass)* | 2/2 | 8.10 | 8.35 | 16.45 | 1.028 | — | 2 / 0 | `en` / `en` *(bug!)* | 2/2 PASS (`0/0/0`) | ~8.9 min |
| **`docling`** *(fixed multilingual `ocrmac`)* | 2/2 | **6.94** | **11.62** | **18.56** | **1.160** | 1,376.5 | **2 / 0** (`file*.png`) | **`en` / `ko`** | **2/2 PASS (`0/0/0`)** | **~10.0 min** |
| **`mineru`** (`--tier standard`) | 2/2 | **9.41** | **27.89** | **37.30** | **2.331** | 3,217.5 | **2 / 0** (`file*.webp`) | **`en` / `ko`** | **2/2 PASS (`0/0/0`)** | **~20.2 min** *(~26.8m if scan-heavy)* |
| **`marker`** (`--mode auto` -> Indra ONNX) | 2/2 | **3.59** | **3.79** | **7.38** | **0.461** | 2,145.0 | 0 / 0 *(missed figs)* | **`en` / `ko`** | **2/2 PASS (`0/0/0`)** | **~4.0 min** |
| **`calibre`** (`ebook-convert 9.21.0`) | **2/2** | **0.65** | **0.55** | **1.20** | **0.075** | 171.4 | 1 / 10 *(raw scan imgs)* | `auto` / `auto` | **2/2 PASS (`0/0/0`)** | **~0.6 min** |
| **`pdf_craft`** | `blocked` (local) | — | — | — | **44.89** *(prior Colab L4)* | ~30–32 GiB host RAM *(L4)* | — | — | — | **~388 min (~6.5h)** single L4; **~100–110 min** w/ 4 L4 shards |

### 2.2 End-to-End `--score-only` Verification (Ruler `a806ee9cc09c`)

| Tool | Mean **Book/100** | EN (`v2d_en_acad_2col`, 7p) | EN NES / Media% / EC | KO (`v2d_ko_monograph_scan`, 9p) | KO NES / Stitch% / EC |
| :--- | ---: | ---: | :---: | ---: | :---: |
| **`mineru`** (`--tier standard`) | **73.38** | 74.13 | `0.927` / `90.0%` / `passed` | **72.62** | `0.787` / `78.3%` / `passed` |
| **`docling`** *(fixed multilingual `ocrmac`)* | **70.36** | **77.01** | `0.930` / `100.0%` / `passed` | 63.72 | `0.858` / `35.0%` / `passed` |
| **`marker`** (`--mode auto`) | **62.17** | 59.20 | `0.889` / `45.0%` / `passed` | 65.14 | **`0.919`** / `35.0%` / `passed` |
| **`calibre`** (`9.21.0`, CPU, no OCR) | **32.30** | *(2-book mean)* | `NES 0.348` / `Media 55.0%` / `passed` | *(scan: 10 raw imgs)* | `TOC 0.000` / `Stitch 35.0%` / `passed` |
| *`docling` (default `ocr-lang`, before fix)* | *56.34* | *77.01* | *`0.930` / `100.0%` / `passed`* | ***35.66*** | ***`0.040` / `35.0%` / `passed`*** |

### 2.3 Key Rehearsal Findings (Saved Tomorrow's Run)

1. **Critical `docling` Korean OCR catch (`+28.06 pt` on KO scan):** Running `docling convert` with default OCR language settings (even with `--ocr-engine ocrmac`) defaults Apple Vision to English-only, emitting 117 B of garbled ASCII on `v2d_ko_monograph_scan.pdf` (`Book/100 = 35.66`, `NES = 0.040`).
   - Fix applied in `run_competitors_v2_2.py`: default on macOS to `--ocr-engine ocrmac --ocr-lang ko-KR,ja-JP,zh-Hans,zh-Hant,en-US` — a **single fixed multilingual list applied identically to all 27 books** (zero truth leakage). Score jumped from `35.66` -> **`63.72`** (`NES 0.040 -> 0.858`, `TOC 0.000 -> 0.375`, `11.62s`), while EN remained **`77.01`**.
2. **`mineru` inline base64 WebP images embedded cleanly:** `mineru-kit` emits `data:image/webp;base64,...` inside Markdown; Pandoc extracted and embedded them into `EPUB/media/file0.webp` and `EPUB/media/file1.webp` (`Media% = 90.0%`).
3. **`docling` referenced PNG images embedded cleanly:** `--image-export-mode referenced` writes `*_artifacts/*.png`; our collector adds all image-containing subdirectories to `--resource-path`, embedding `EPUB/media/file0.png` and `EPUB/media/file1.png` (`Media% = 100.0%`).
4. **`marker` `--mode auto` misses vector figures (`imgs=0`):** `--MarkdownRenderer_extract_images` is already `True` by default; Indra ONNX simply did not crop the 2 figures in `v2d_en_acad_2col.pdf` (`Media% = 45.0%`), matching the prior v1 `test-book` pattern (`Fig% = 25.0%`). Optional GPU mode (`--marker-mode balanced`, Surya VLM) can be tested on Colab if desired, though standard CPU/MPS `--mode auto` is fast (`~4 min`) and strong on Korean text (`NES = 0.919`).
5. **`--skip-existing` and `--shard 0/2` verified:** Re-running `docling --skip-existing` skipped both books cleanly and preserved `manifest.json` / `RUN.md`. `--shard 0/2` ran LPT page-balanced assignment cleanly.
6. **`--score-only` discovery verified:** Placing `<book_id>.epub` directly under `<out-root>/<tool>/` works natively with `run_sealed_v2_2.py --score-only --epub-dir <out-root>/<tool>`. No `runs.jsonl` required.
7. **Zero LLM leakage guard:** `run_competitors_v2_2.py` scrubs `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GOOGLE_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY`, `LIQUID_API_KEY`, and `UNSPINE_*` from subprocess environments before launching any competitor.

## 3. Tomorrow's Execution Plan (27 Books / 519 Pages)

### 3.1 Pre-Flight Checklist (ALL READY)

- **All 4 local competitors installed & rehearsed (`2/2` EPUBCheck `v5.4.0` PASS):** `calibre 9.21.0`, `docling 2.159.1` (fixed multilingual `ocrmac`), `mineru 4.4.6`, `marker 2.2.1`.
- **Cloud GPU competitor ready:** `pdf-craft 2.7.1` via Google Colab CLI `v0.8.0` (`4,435.85 CU`, `--gpu L4`, `--emit-colab-script` verified).
- **No upgrades needed** for `calibre`, `docling`, `mineru`, `marker`, `pdf-craft`, `pandoc`, or `EPUBCheck`.

### 3.2 Local Run (4 Competitors: `calibre`, `docling`, `mineru`, `marker` — ~40–55 min total)

```bash
python3 bench/research/run_competitors_v2_2.py \
  --pdf-dir ~/dev/rust/unspine-sealed/handoff/pdfs \
  --out-root ~/dev/rust/unspine-sealed/handoff/competitors \
  --tools calibre,docling,mineru,marker \
  --timeout-s 900 \
  --skip-existing
```

Outputs per tool:
- `~/dev/rust/unspine-sealed/handoff/competitors/<tool>/<book_id>.epub`
- `~/dev/rust/unspine-sealed/handoff/competitors/<tool>/RUN.md`
- `~/dev/rust/unspine-sealed/handoff/competitors/<tool>/manifest.json`

### 3.3 Google Colab NVIDIA L4 Run (`pdf_craft 2.7.1`, 519 Pages)

> **CRITICAL:** Do **NOT** use `--gpu T4` (12 GiB host RAM OOM-killed `DeepSeek-OCR` with SIGKILL `-9` in prior verification; peak host RSS is **30.0–31.6 GiB**, peak VRAM **7.2 GiB**). Always allocate **`--gpu L4`** (52 GiB host RAM, 23,034 MiB VRAM).

Emit the standalone, syntax-checked CUDA worker script:
```bash
python3 bench/research/run_competitors_v2_2.py \
  --emit-colab-script /tmp/colab_pdfcraft_worker.py
tar -C ~/dev/rust/unspine-sealed/handoff/pdfs -cf /tmp/sealed_pdfs.tar .
```

Run on **1 L4 (~6.5h sequential)** or **4 parallel L4 shards (~1.7h wall clock, if account concurrency permits 4 L4s)**:
```bash
# Single L4 example (repeat per shard K in 0..3 with SHARD=K/4 and --config /tmp/colab-sK.json):
colab new -s pdfcraft-l4 --gpu L4
colab ssh -s pdfcraft-l4 -- 'apt-get update -qq && apt-get install -y -qq libpoppler-glib8' </dev/null
colab install -s pdfcraft-l4 'pdf-craft[local]==2.7.1'
colab upload -s pdfcraft-l4 /tmp/sealed_pdfs.tar /content/pdfs.tar
colab upload -s pdfcraft-l4 /tmp/colab_pdfcraft_worker.py /content/colab_pdfcraft_worker.py
colab exec -s pdfcraft-l4 --timeout 0 -f /tmp/colab_pdfcraft_worker.py
colab download -s pdfcraft-l4 /content/pdf_craft_out.tar.gz /tmp/pdf_craft_out.tar.gz
colab stop -s pdfcraft-l4
colab sessions  # confirm 0 lingering VMs!
```

Notes for Colab `pdf_craft`:
- Always pass `--timeout 0` to `colab exec` (default 30s idle timeout will drop the kernel during model download / OCR).
- Delete `/tmp/sealed_pdfs.tar` after run completion.
- Unpack `/tmp/pdf_craft_out.tar.gz` into `~/dev/rust/unspine-sealed/handoff/competitors/pdf_craft/` (merge shard `manifest.json` `books` lists if sharded), then run EPUBCheck `v5.4.0` locally and record results in `RUN.md`.
- `pdf_craft` compute budget estimate: ~6.5 L4-hours across 519p is negligible relative to the `4,435.85 CU` balance.
