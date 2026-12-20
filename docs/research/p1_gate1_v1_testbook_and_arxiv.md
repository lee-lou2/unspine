# GATE-1 Verification: `v1/test-book` (All 8 Real Books) & `pub_en_arxiv_0009` p7–9 (`017d24d`)

- **Candidate Binary:** `m2/candidate` release `unspine` (`017d24d`)
- **Flags (Row A — Primary):** `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300`
- **Flags (Row B — `+#2` Titlepage Landmark):** Row A flags + `--titlepage-landmark` (copied `ai_cache`)
- **Model & Provider:** `muse-ember-1.1` (`reasoning_effort=low`, `max_tokens=6144`; zero Decisions API calls in `--vlm-first`)
- **Ruler & Oracle:** Official `unspine eval-book` **`eval-ruler-v2.1`** (`SHA-256: a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`) + W3C EPUBCheck **5.4.0** ON (`bench/.tools/epubcheck/epubcheck.jar`)
- **`FROZEN_BOOK.sha256` Integrity:** Verified for split `test-book` (8 books / 247 pages; `corpus/v2/test/` untouched)
- **Worker 19 Total Spend (logged in `bench/spend.jsonl`):** **`$0.564306`** (approved cap `$0.70 USD`, raised from initial `$0.45` cap via coordinator approval):
  - `GATE1-V1-TESTBOOK-ROWA`: **`$0.518467`** (`$0.500354` across 8 CLI rows + `$0.018113` for 9 pre-swap cached `book_ja_ruri` pages verified as `cache_hits: 9` on resume; **`$0.210/100p`**)
  - `GATE1-V1-TESTBOOK-ROWB`: **`$0.038607`** (`3/8` exact `$0.00` cache hits; `5/8` partial cache misses)
  - `GATE1-ARXIV-P7-9`: **`$0.007232`** (`3` pages, `1` BookEditor call)
- **Runtime Settings Note:** Row A books 1–6 (`148p`: `phwr_pcr`, `phwr_travel_scan`, `matcha_scan`, `geodiffusion`, `wp002`, `olmocr`) ran at `UNSPINE_VISION_CONCURRENCY=1`, `--timeout-s 480`. After coordinator Option A approval (to avoid 480s timeout on `39p`/`60p` books at `conc=1`), Row A books 7–8 (`book_ja_ruri` `39p` resuming 9 cached pages + `book_zh_hans_capproxies` `60p`) and all of Row B ran at `UNSPINE_VISION_CONCURRENCY=2`, `--timeout-s 900`. `0` timeouts across all runs.

---

## Executive Summary

1. **`v1/test-book` (8 real books, 247p, `eval-ruler-v2.1` + EPUBCheck 5.4.0 ON):**
   - **`WAVEC Row A` (NO `--titlepage-landmark`)**: **`68.31`**, **`8/8` EPUBCheck PASS (`0` errors, `0` fatals, `0` warnings)**, **`0.0` reviews/100p**, **`0` degraded pages**.
   - **vs `pdf-craft 2.7.1` (`65.37`, Colab L4 CUDA, `184m 48.7s` / `44.89s/p`, EC `7/8`):** **`Δ = +2.94`**, paired bootstrap 95% CI **`[+2.04, +3.88]`**, **`W-T-L = 8-0-0`** (**`SIG_HIGHER`** — beats `pdf-craft` on all 8/8 books even **without** `--titlepage-landmark`).
   - **vs `BASE-v2` (`64.28`, `14m 22.6s` / `3.49s/p`, EC `7/8`, `$0.163/100p`):** **`Δ = +4.03`**, paired bootstrap 95% CI **`[+0.02, +10.06]`**, **`W-T-L = 2-5-1`** (**`SIG_HIGHER`**).
   - **Convention-neutral TOC audit (`advice-34` #4-②):** Applying symmetric book-title/cover wrapper removal across **all** tools shifts F1 by only `+0.001` to `+0.019`, confirming the win is **not** a titlepage-convention artifact. `WAVEC Row A` also achieves the **highest raw TOC recall (`0.917`)** across all 9 systems (vs `pdf-craft 0.829`, `BASE-v2 0.699`).
2. **`WAVEC Row B` (`+#2 --titlepage-landmark`):** **`67.98`** (`-0.33` vs Row A, 95% CI `[-1.19, +0.15]`, **TIED**; beats `pdf-craft` `+2.61 [+0.97, +3.95]`, `7-0-1`). The `-0.33` dip is caused entirely by a partial cache miss on `book_ko_phwr_travel_scan` (`$0.00710`, `NES 0.733 → 0.569`, `-3.27` pts, where `titlepage` did **not** fire). Across the 4 books where `titlepage` landmark actually triggered, pure `#2` effect was tiny and positive (`+0.13` to `+0.24` pts, `+0.007` to `+0.012` TOC F1; `~+0.09` pts amortized over 8 books).
3. **`advice-30` #1 (`pub_en_arxiv_0009_arxiv_2612.pdf` p7–9):** **PASS** — `3/3` pages verified in **1 attempt each** (`0` `repetition_loop` retries, `0` escalations, `0` degraded/fallback pages, `0` reviews, `3/3` digital fusion applied with `0` char edits, **`EPUBCheck: passed`**). Total cost **`$0.007232`** (`$0.00241/p` incl. `$0.00067` BookEditor) — **`3.57×` cheaper** than `b129f01` prod (`$0.0258` / `$0.0086/p`). Root cause of `b129f01`'s empty `degraded_raster_pages` confirmed in source: crisp digital pages took `Rung 3b` (`RecoveryRung::Rung3NativeFallback`) and were disclosed in `text_layer_fallback_pages`, not `degraded_raster_pages`.

---

## Part 1: `corpus/v1/test-book` (All 8 Real Books, 247 Pages)

### 1.1 Headline Comparison (`eval-ruler-v2.1` + EPUBCheck 5.4.0 ON)

All saved competitor EPUBs from `bench/results/v3-test-book-final/` were **re-scored** under the exact same `017d24d` `unspine eval-book` binary (`eval-ruler-v2.1`, EPUBCheck 5.4.0 ON) for a 100% apple-to-apple comparison. Historical `v2.0` (`epubcheck=SKIP`, from `docs/research/p1_ruler_v2_1.md`) and `v2.0` campaign (`epubcheck=ON`, from `docs/validation/REPORT.md`) columns are shown alongside for traceability.

| System | Packaging | Books | Pages | **Hist `v2.0` (EC SKIP)** | **Hist `v2.0` (EC ON)** | **`v2.1` (EC ON)** | TOC F1 (`H1` / `Full`)* | Stitch% (`Pos`)* | HF Leak% | Text NES | Fig% | `rev/100p` | EC | Wall Time (`s/p`) | Cost (`$/100p`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`WAVEC Row A` (no `#2`)** | **`Native EPUB3`**† | **8/8** | **247** | — | — | **68.31** | `0.327` (`0.327`/N/A) | `38.8%` | `5.2%` | **`0.740`** | **`100.0%`** | **`0.0`** | **`8/8`** | `35m 06.3s` (`8.53s`)‡ | `$0.5185` (`$0.210`)§ |
| `WAVEC Row B` (`+#2` TP) | `Native EPUB3`† | 8/8 | 247 | — | — | 67.98 | `0.331` (`0.331`/N/A) | `38.8%` | `5.2%` | `0.720` | `100.0%` | `0.0` | `8/8` | `3m 33.5s` (`0.86s`)*cache* | `$0.0386` (`$0.016`)*miss* |
| `pdf-craft 2.7.1` *(Colab L4)* | `Native EPUB3` | 8/8 | 247 | 64.31 | 64.33 | **65.37** | `0.315` (`0.315`/N/A) | **`43.8%`** | **`3.2%`** | `0.643` | `100.0%` | N/A | `7/8` | `184m 48.7s` (`44.89s`) | `$0.000` *(GPU)* |
| `BASE-v2` (`unspine`, default) | `Native EPUB3` | 8/8 | 247 | 62.53 | 63.70 | **64.28** | **`0.345`** (`0.345`/N/A) | `28.8%` | `3.8%` | `0.733` | `100.0%` | — | `7/8` | `14m 22.6s` (`3.49s`) | `$0.4037` (`$0.163`) |
| `mineru_standard` (`4.4.6`) | `(+pandoc wrap)` | 8/8 | 247 | 48.77 | 51.41 | 52.52 | `0.304` (`0.304`/N/A) | `10.0%` | `9.3%` | `0.665` | `99.0%` | N/A | `4/8` | `9m 44.9s` (`2.37s`) | `$0.000` |
| `docling` (`2.159.1`) | `(+pandoc wrap)` | 8/8 | 247 | 46.49 | 51.15 | 51.18 | `0.243` (`0.243`/N/A) | `2.5%` | `4.4%` | `0.592` | `100.0%` | N/A | `5/8` | `2m 34.5s` (`0.63s`) | `$0.000` |
| `mineru_flash` (`4.4.6`) | `(+pandoc wrap)` | 8/8 | 247 | 46.02 | 50.61 | 50.71 | `0.333` (`0.333`/N/A) | `11.2%` | `10.0%` | `0.662` | `100.0%` | N/A | `5/8` | `1m 46.2s` (`0.43s`) | `$0.000` |
| `marker` (`2.2.1`) | `(+pandoc wrap)` | 8/8 | 247 | 45.70 | 49.40 | 49.45 | `0.256` (`0.256`/N/A) | `18.8%` | `8.9%` | **`0.751`** | `25.0%` | N/A | `4/8` | `1m 25.7s` (`0.35s`) | `$0.000` |
| `pdftotext + pandoc` | `(+pandoc wrap)` | 8/8 | 247 | 23.02 | 25.83 | 25.83 | `0.000` (`0.000`/N/A) | `0.0%` | `38.3%` | `0.632` | `25.0%` | N/A | `3/8` | `1.4s` (`0.01s`) | `$0.000` |

*\*Legacy `v1/test-book` `book_truth.json` files have empty `toc_hierarchy` and no `negative_non_stitch_seams`, so `eval-ruler-v2.1` evaluates flat `TOC F1` and positive-only `Stitch%` symmetrically across all tools (`Full = N/A`, `Neg% = N/A`).*  
*†Note: `eval-book`'s Markdown table formatter labels any tool name other than literal `unspine`/`pdf_craft` as `(+pandoc wrap)`, but both `wavec_row_a` and `wavec_row_b` are native EPUB 3.3 (`pandoc_wrapped: false`).*  
*‡Mixed concurrency (`conc=1` on first `148p`: `9.1–14.7s/p`; `conc=2` on final `99p`: `4.4–5.1s/p`).*  
*§True Row A spend includes `$0.018113` for 9 pre-swap cached `book_ja_ruri` pages (`cache_hits: 9` on resume); `eval-book` prints `$0.203/100p` from `runs.jsonl`'s resumed delta (`$0.500354`).*

### 1.2 Paired Bootstrap 95% CIs (10,000 Resamples, `seed=42`, Tie Band `|Δ| < 0.5`)

| Comparison | `n` | Mean Δ `Book/100` | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| **`WAVEC Row A` vs `pdf-craft 2.7.1`** | 8 | **`+2.94`** | **`[+2.04, +3.88]`** | **`8-0-0`** | **`SIG_HIGHER`** |
| **`WAVEC Row A` vs `BASE-v2`** | 8 | **`+4.03`** | **`[+0.02, +10.06]`** | `2-5-1` | **`SIG_HIGHER`** |
| `WAVEC Row B` vs `pdf-craft 2.7.1` | 8 | `+2.61` | `[+0.97, +3.95]` | `7-0-1` | `SIG_HIGHER` |
| `WAVEC Row B` vs `BASE-v2` | 8 | `+3.70` | `[+0.08, +8.91]` | `4-3-1` | `SIG_HIGHER` |
| `WAVEC Row B` vs `WAVEC Row A` | 8 | `-0.33` | `[-1.19, +0.15]` | `0-7-1` | `TIED` *(partial miss)* |
| `BASE-v2` vs `pdf-craft 2.7.1` | 8 | `-1.09` | `[-7.78, +3.28]` | `6-0-2` | `TIED` |
| `WAVEC Row A` vs `mineru_standard` | 8 | `+15.79` | `[+10.43, +20.97]` | `8-0-0` | `SIG_HIGHER` |
| `WAVEC Row A` vs `docling` | 8 | `+17.13` | `[+12.49, +21.79]` | `8-0-0` | `SIG_HIGHER` |
| `WAVEC Row A` vs `mineru_flash` | 8 | `+17.60` | `[+8.98, +25.94]` | `7-0-1` | `SIG_HIGHER` |
| `WAVEC Row A` vs `marker` | 8 | `+18.86` | `[+14.86, +22.73]` | `8-0-0` | `SIG_HIGHER` |
| `WAVEC Row A` vs `pdftotext + pandoc` | 8 | `+42.48` | `[+37.10, +48.12]` | `8-0-0` | `SIG_HIGHER` |

### 1.3 Per-Book Breakdown (`WAVEC Row A` vs `WAVEC Row B` vs `pdf-craft 2.7.1` vs `BASE-v2`)

| `book_id` | P | `Row A` | `Row B` | `pdf-craft` | `BASE-v2` | `A − PC` | `A − BASE` | `B − A` | `Row A` TOC / Stitch / HF / NES / EC | `Row A` Cost / Time / Peak RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---|
| `book_en_geodiffusion` | 23 | **70.81** | 71.05 | 66.93 | 70.45 | **+3.88** | +0.36 | +0.24 | `0.375` / `40.0%` / `0.0%` / `0.766` / PASS | `$0.0513` / `281.0s` / `197.7 MiB` |
| `book_en_olmocr` | 33 | **69.43** | 69.57 | 67.94 | 68.94 | **+1.49** | +0.49 | +0.14 | `0.578` / `20.0%` / `0.0%` / `0.693` / PASS | `$0.0711` / `336.5s` / `135.8 MiB` |
| `book_ja_matcha_scan` | 20 | **56.11** | 56.30 | 51.86 | 48.35 | **+4.25** | **+7.76** | +0.19 | `0.303` / `0.0%` / `30.0%` / `0.728` / PASS | `$0.0390` / `215.7s` / `140.2 MiB` |
| `book_ja_ruri` | 39 | **63.35** | 63.48 | 60.96 | 63.24 | **+2.39** | +0.11 | +0.13 | `0.200` / `40.0%` / `10.3%` / `0.645` / PASS | `$0.0828`* / `170.7s`† / `66.1 MiB` |
| `book_ko_phwr_pcr` | 20 | **68.10** | 68.10 | 64.67 | 68.97 | **+3.43** | -0.87 | +0.00 | `0.098` / `50.0%` / `0.0%` / `0.808` / PASS | `$0.0438` / `211.5s` / `108.8 MiB` |
| `book_ko_phwr_travel_scan` | 20 | **77.73** | 74.46 | 76.77 | 53.92 | **+0.96** | **+23.81** | -3.27‡ | `0.154` / `100.0%` / `0.0%` / `0.733` / PASS | `$0.0494` / `294.8s` / `226.8 MiB` |
| `book_zh_hans_capproxies` | 60 | **64.91** | 64.82 | 62.92 | 64.73 | **+1.99** | +0.18 | -0.09 | `0.202` / `40.0%` / `1.7%` / `0.656` / PASS | `$0.1213` / `304.0s` / `129.4 MiB` |
| `book_zh_hant_wp002` | 32 | **76.04** | 76.04 | 70.92 | 75.64 | **+5.12** | +0.40 | +0.00 | `0.706` / `20.0%` / `0.0%` / `0.896` / PASS | `$0.0597` / `292.1s` / `109.1 MiB` |

*\*`book_ja_ruri` true cost = `$0.018113` (9 pre-swap cached pages) + `$0.064732` (resumed run, `cache_hits: 9`) = `$0.082845`.*  
*†Resumed runtime (`30` uncached pages at `conc=2`).*  
*‡`book_ko_phwr_travel_scan` Row B partial cache miss (`3` fresh API calls / `18` cache hits, `$0.007099`, `book_editor` cache miss; `titlepage` did NOT fire, `NAV 20 → 20`).*

### 1.4 Wave C Diagnostics & Runtime Telemetry (Row A)

| `book_id` | Route (`anc`/`img`) | `fusion` applied (`edits`) | `aged_scan` (`dpi300` acc) | `tc_sc_mixed` | `low_text_cov` | `rep_loop` | `BookEditor` ops (`rej`) | `slot_ledger_ok` (`orphan ph/a`) |
|---|---|---:|---|---|---|---:|---|---|
| `book_en_geodiffusion` | `22 / 1` | `0 (0)` | `[]` (`1/1`) | `[]` | `[18,19,20,21,22,23]` | `[]` | `8/8 (0)` | `false (0/0)` |
| `book_en_olmocr` | `29 / 4` | `30 (20)` | `[]` (`0/0`) | `[]` | `[19]` | `[]` | `9/10 (1)` | `false (0/0)` |
| `book_ja_matcha_scan` | `0 / 20` | `0 (0)` | `[5,9]` (`2/2`) | `[]` | `[]` | `[]` | `28/28 (0)` | `true (0/0)` |
| `book_ja_ruri` | `3 / 36` | `0 (0)` | `[]` (`0/0`) | `[39]` | `[]` | `[]` | `29/29 (0)` | `false (0/0)` |
| `book_ko_phwr_pcr` | `20 / 0` | `18 (8)` | `[]` (`0/0`) | `[]` | `[]` | `[]` | `30/31 (1)` | `false (0/0)` |
| `book_ko_phwr_travel_scan` | `0 / 20` | `0 (0)` | `[4,5,6,14,15,16]` (`6/6`) | `[]` | `[]` | `[]` | `15/18 (3)` | `true (0/0)` |
| `book_zh_hans_capproxies` | `44 / 16` | `0 (0)` | `[]` (`0/0`) | `[]` | `[]` | `[]` | `46/46 (0)` | `true (0/0)` |
| `book_zh_hant_wp002` | `32 / 0` | `32 (7)` | `[]` (`0/0`) | `[4,5]` | `[29]` | `[]` | `20/21 (1)` | `true (0/0)` |

- **Totals across all 247p:** `0` HITL reviews (`0.0/100p`), `0` degraded/fallback pages, `0` `repetition_loop_fallback`, `80/247` digital-fusion pages (`35` char edits), `9/9` aged-scan 300 DPI retries accepted, `8/8` `BookEditor` runs `invariance=1.0000` (`0` rollbacks).
- **Row B (`--titlepage-landmark`) exact isolation:** Fired on **4/8** books (`book_ja_matcha_scan`, `book_en_geodiffusion`, `book_en_olmocr`, `book_ja_ruri`, removing exactly `1` cover/titlepage nav entry each). On the 3 exact `$0.00` cache hits (`phwr_pcr`, `matcha_scan`, `wp002`), `NES` delta was **`0.000`** (`matcha_scan`: `+0.19` pts / `+0.009` TOC F1; `phwr_pcr` & `wp002`: `0.00`). Across the 4 books where `titlepage` fired, deltas were `+0.13` to `+0.24` pts (`+0.007` to `+0.012` TOC F1; `~+0.09` pts mean over 8 books).

### 1.5 Convention-Neutral TOC F1 Audit (`advice-34` #4-② — Symmetric Across ALL Tools)

Because `v1/test-book` `book_truth.json` stores flat partial chapter lists (`expected_chapters`, e.g., `book_ko_phwr_pcr` has only `2` entries, `book_ja_ruri` only `3` entries) and `pdf-craft`/`mineru`/`docling`/`marker`/`unspine` all wrap depth-1 book titles differently, we evaluated **all 9 systems symmetrically** under three treatments using a uniform Python matcher (`analyze_gate1_v1.py`; small raw-F1 diffs vs Rust `eval-ruler-v2.1` are noted):

| Tool | Avg `nav` Entries | Raw F1 (Recall) | `(b)` Drop First Titlepage/Wrapper (`Δ`) | `(c)` Drop Depth-1 Title Wrappers (`Δ`) |
|---|---:|---:|---:|---:|
| **`WAVEC Row A` (no `#2`)** | 40.4 | `0.327` (**`0.917`**) | `0.331` (`+0.004`) | `0.335` (`+0.008`) |
| `WAVEC Row B` (`+#2` TP) | 40.1 | `0.331` (**`0.917`**) | `0.332` (`+0.001`) | `0.336` (`+0.005`) |
| `pdf-craft 2.7.1` | 43.2 | `0.308` (`0.829`) | `0.313` (`+0.005`) | `0.317` (`+0.009`) |
| `BASE-v2` (`unspine`) | 27.0 | `0.345` (`0.699`) | `0.349` (`+0.004`) | `0.364` (`+0.019`) |
| `mineru_standard` | 43.8 | `0.304` (`0.892`) | `0.308` (`+0.004`) | `0.313` (`+0.010`) |
| `docling` | 52.8 | `0.243` (`0.771`) | `0.248` (`+0.004`) | `0.248` (`+0.005`) |
| `mineru_flash` | 39.9 | `0.333` (`0.877`) | `0.340` (`+0.007`) | `0.343` (`+0.010`) |
| `marker` | 49.8 | `0.250` (`0.776`) | `0.255` (`+0.005`) | `0.255` (`+0.005`) |
| `pdftotext + pandoc` | 1.0 | `0.000` (`0.000`) | `0.000` (`+0.000`) | `0.000` (`+0.000`) |

- **Takeaway:** Dropping book-title/cover wrapper entries moves `WAVEC Row A` (`+0.004`/`+0.008`) and `pdf-craft` (`+0.005`/`+0.009`) identically, and boosts `BASE-v2` slightly more (`+0.004`/`+0.019`). The `+2.94` (`8-0-0`) margin over `pdf-craft` is driven by **higher `Text NES` (`0.740` vs `0.643`), `EPUBCheck 8/8 vs 7/8`, and stronger `TOC Recall` (`0.917` vs `0.829`)**, not by titlepage omission.
- **Measurement Caveat:** On books with sparse flat GT (`book_ko_phwr_pcr`: `2` GT chapters vs `39` emitted nav entries in `Row A` / `36` in `pdf-craft` / `14` in `BASE-v2`), precision heavily penalizes thorough multi-level TOCs (`Row A` `0.098` vs `BASE-v2` `0.250`).

### 1.6 Honest Remaining Gaps on `v1/test-book`

- **`HF Leak%` slightly higher:** `5.2%` (`Row A`) vs `3.8%` (`BASE-v2`) and `3.2%` (`pdf-craft`), driven by `book_ja_matcha_scan` (`30.0%` vs `15.0%`).
- **`Stitch%` still behind `pdf-craft` by `-5.0pp`:** `38.8%` vs `43.8%` (though `+10.0pp` ahead of `BASE-v2`'s `28.8%`, driven by `travel_scan` `0% → 100%`).
- **Per-book `NES` variance on two EN papers:** `book_en_olmocr` (`0.858 → 0.693`) and `book_en_geodiffusion` (`0.866 → 0.766`), though overall mean `NES` improved (`0.733 → 0.740`).
- **Cost vs `BASE-v2`:** `$0.210/100p` (`+28.4%` vs `BASE-v2`'s `$0.163/100p`) because `--vlm-first` transcribes 100% of pages via VLM + `BookEditor` instead of routing simple digital pages through `NativeFastPath`.
- **`slot_ledger_ok = false` on 4/8 books:** `geodiffusion`, `olmocr`, `ruri`, `phwr_pcr` (all `0` orphan placeholders & `0` orphan assets; cross-page footnote linkage remains a follow-up item).

---

## Part 2: `advice-30` #1 — `pub_en_arxiv_0009_arxiv_2612.pdf` Pages 7–9 Repro (`017d24d`)

Extracted pages 7–9 (`3` crisp born-digital pages: `cmap=Clean`, `tr3=0.00`, `chars=3074/2792/3398`, `p8–9` 2-col) using `pypdf` into `/tmp/arxiv_p7_9.pdf` (deleted after run), then converted with `WAVEC-CANDIDATE` (`017d24d`, `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300`, `UNSPINE_VISION_CONCURRENCY=1`, fresh cache, EPUBCheck 5.4.0 ON).

### 2.1 Verification Summary (`017d24d` vs `b129f01` Prod)

| Metric | `b129f01` Prod (`advice-30` #1) | **`WAVEC-CAND` `017d24d`** | Delta / Verdict |
|---|---:|---:|---|
| Pages completed | 3/3 (p7–8 fell back) | **3/3 (`verified`, 1 attempt each)** | **FIXED** |
| `repetition_loop` retries / fallbacks | Fired on p7 & p8 | **`0` retries / `0` fallbacks** | **FIXED** |
| `escalations` (`budget_or_flip`/`tile`/`sup`/`nf`/`rf`) | Non-zero fallback | **`0 / 0 / 0 / 0 / 0` (total `0`)** | **CLEAN** |
| `degraded_pages` / `degraded_raster_pages` / `text_layer_fallback_pages` | `text_layer_fallback` (see §2.2) | **`[] / [] / []` (`0`)** | **CLEAN** |
| `review_requests` | — | **`0`** | **CLEAN** |
| Diagnostic badges (`aged_scan`/`tc_sc`/`rep_loop`/`low_cov`) | N/A | **all `[]`** | **CLEAN** |
| Digital fusion (`applied` / `char_edits`) | — | **`3/3` (`0` char edits)** | **EXACT MATCH** |
| `BookEditor` | N/A | `ops=0/0`, `inv=1.0000`, `rollback=false`, `$0.000667` | **CLEAN** |
| W3C EPUBCheck 5.4.0 | — | **`passed` (`0` errors, `0` fatals)** | **PASS** |
| Wall elapsed | — | **`39.8s`** (`inspect 0.55s`, `render 1.95s`, `vlm 29.88s`, `pack 1.85s`) | — |
| Tokens (`in` / `out` / `reasoning` / `cached`) | — | `18,975 / 7,310 / 2,846 / 6,108` (`4` calls: `3` VLM + `1` Editor) | — |
| **Total cost (`$/page`)** | **`$0.0258` (`$0.00860/p`)** | **`$0.007232` (`$0.00241/p`)** | **`3.57×` cheaper (`-72.0%`)** |

- **Per-page T0 check note:** Subset p1 (PDF p7) `proxy_score=99.87` (`crit_tok_f1=0.9922` PASS). Subset p2 (PDF p8) `proxy_score=97.91` (`crit_tok_f1=0.8746`; missing tokens `["0", "0.5", "0.6", "0.7", "0.76", "0.8", "0.9", "1"]` — `0.76` is the `Median 0.76` label inside **Figure 3** chart, preserved as cropped PNG `OEBPS/images/a_fig_1_f7593dbe.png`). Subset p3 (PDF p9) `proxy_score=99.60` (`crit_tok_f1=0.9762`; `12,083` and `EN-BPE` are present in `OEBPS/text/ch-002.xhtml` — comma formatting difference for `12083`). All 3 pages output `6` HTML `<table>`s in `ch-002.xhtml` + `1` in `ch-001.xhtml`.

### 2.2 Why `degraded_raster_pages` Was Empty on `b129f01` (`advice-30` #1 Supervisor Question)

Verified directly in `b129f01` source:
1. **`crates/unspine-ai/src/vlm/recovery.rs` (`Rung 3b — Clean Native Fallback`, lines 560–588):** When VLM transcription exhausted retries (triggered in `b129f01` by the overly strict `detect_repetition_loop` thresholds `MIN_PAT=20, MIN_REPEATS=3`), `Rung 3b` evaluated `native_text_healthy` (`Clean | RecoverableNfd` or low-taint `PartialTaint`, `tr3 < 0.25`, `fffd < 0.02`, `char_count >= 40`). Because `pub_en_arxiv_0009` p7–8 have clean born-digital text layers (`cmap=Clean`, `tr3=0.00`, `2,792–3,074` chars), `Rung 3b` returned `RecoveryRung::Rung3NativeFallback` via `build_native_fallback_draft` (`lines 639–692`), producing `route: PageRoute::NativeFastPath`, `verify_state: PageVerifyState::Degraded`, `degraded: Some(DegradedReason::VlmLengthExhausted)` — **not** `Rung4RasterFallback`.
2. **`crates/unspine-app/src/pipeline.rs` (`collect_page_disclosures`, lines 4177–4192):**
   - `degraded_raster_pages` only collects pages where `verify_state == FallbackRaster`, `degraded == Some(RasterFallback)`, or `(route == FixedLayoutRaster && degraded.is_some())`.
   - `else if d.route == PageRoute::NativeFastPath && d.degraded.is_some()` routes the page exclusively into **`text_layer_fallback_pages`**, leaving `degraded_raster_pages` empty by design.
3. **Why `017d24d` no longer trips at all:** Commit `4c2b3cf` tightened `detect_repetition_loop` (`crates/unspine-ai/src/vlm/client.rs`, lines 674–716) to require `>= 6` consecutive repeats of a `24..=160`-char non-template chunk (Check 1a), `>= 3` consecutive repeats of an `80..=320`-char pure-prose chunk (Check 1b), or `>= 8` occurrences of a `>= 40`-char pure-prose chunk in `600` chars (Check 2). Additionally, when a genuine repetition loop ever does exhaust recovery in `017d24d`, `recovery.rs` (`lines 641–644`) now emits a distinct `DegradedReason::VlmRepetitionLoop` (`repetition_loop_fallback` diagnostic badge) rather than mislabeling it `VlmLengthExhausted`.

---

## Reproducibility & Artifact Paths

- `bench/research/raw/gate1_v1_testbook/`: `run_gate1_v1.py`, `analyze_gate1_v1.py`, `baseline_eval_v2_1.md`, `row_a_eval_v2_1.md`, `row_b_eval_v2_1.md`, `analysis_v2_1.json`, `row_a/` & `row_b/` (`runs.jsonl`, `book_telemetry.jsonl`, `reports/`, `logs/`, `outputs/`), `row_a_stdout.log`, `row_a_part2_stdout.log`, `row_b_stdout.log`
- `bench/research/raw/gate1_arxiv_p7_9/`: `arxiv_p7_9.epub`, `arxiv_p7_9.report.json`, `run.log`
- Temporary input `/tmp/arxiv_p7_9.pdf` deleted after completion.
