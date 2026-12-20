# Mission 2 Research & Architecture Redesign Board

> **Last Updated:** 2026-12-20 10:22 KST  
> **Current Phase:** `Phase 0 — Diagnosis, Metric Audit, Sealed Corpus v2, Round 0 Committee`  
> **Base Main SHA:** `bfff141` (includes verified PDF + single/multi-image + folder input support; `180/180` cargo tests, `0` clippy warnings, live CLI + Web + W3C EPUBCheck pass)

## Gate Status

GATE-0: IN_PROGRESS
GATE-1: PENDING
GATE-2: PENDING

- `GATE-0`: Phase 0 metric audit (30 cases visual inspection), Sealed v2 Corpus (`FROZEN_V2.sha256` with BOTH exact-GT synthetic books AND real public-license PDFs incl. Korean scans), Hard-Page Bench + Oracle prep, and Round 0 Architecture Committee (6+ competing designs including >=2 assumption-inverting tracks).
- `GATE-1`: Phase 1 parallel experiments & winning architecture candidate selection.
- `GATE-2`: Phase 2 integration/pruning/docs + Phase 3 single-shot Sealed v2 evaluation & fresh competitor baselines.
- Image-input commit `bfff141` / board init `7447df3` deployed by supervisor (rollback tag `757c28d`).

---

## Spend Ledger & Hard Caps

- **Spend Log:** `bench/spend.jsonl` (enforced via `bench/research/api_client.py` with `fcntl.flock`)
- **Hard Caps:** **$25.00 USD** cumulative / **$8.00 USD** per UTC day
- **Cumulative Spend:** `$0.0000 / $25.00` (`0` calls)
- **Today (UTC) Spend:** `$0.0000 / $8.00`
- **Available Runtime Vision Ladder (verified on configured proxy):**
  - `muse-ember-1.1` (current baseline, `low` effort)
  - `muse-spark-1.3` (`-contributor`)
  - `muse-wonder-1.0` (`-contributor`)
  - `muse-wonder-full-1.0` (`-contributor`)
  - `d1.3-ultra` (Decisions engine)
- **Strict Policy:** Helium / Neon XHigh are used strictly as researchers, visual auditors, GT labelers, and dev-only oracle upper-bound / judge — **never** as per-page runtime inference backends.

---

## Round 0 & Phase 0 Parallel Tracks

| Track | Owner / Model | Worktree / Deliverable | Hypothesis / Focus | Status |
|---|---|---|---|---|
| **M0-AUDIT** | Helium XHigh | `docs/research/p0_metric_audit.md` | Visual audit of 30 low-scoring / losing cases across `test-book`, Layer B live, and `test-real` to separate **GT/metric flaws** (TOC/stitch/CER) from **real engine defects** | `RUNNING` |
| **T0-CORPUS** | Neon XHigh | `corpus/v2/` + `corpus/v2/FROZEN_V2.sha256` + `docs/research/p0_corpus_v2.md` | Build exact-GT book-scale dev & **sealed v2 test** from public-domain EPUB/HTML/law/KO-literature typeset to multi-format PDFs (1-col, 2-col, running H/F, footnotes, tables, CJK vertical-rl, 150–300 DPI skewed/noisy scans) + measure sim-to-real gap; heavy Korean share | `RUNNING` |
| **T1-ORACLE** | Helium XHigh | `docs/research/p0_hard_page_oracle.md` + `bench/research/hard_page_bench/` | Build 20-page multilingual `hard-page-bench` (heavy KO, CJK, 2-col, dense tables, scan, broken-CMap, length-exhausted); run pilot model ladder bakeoff (`ember-1.1` vs `spark-1.3` vs `wonder-1.0` vs `wonder-full-1.0` × effort × DPI) + **dev-only Helium visual oracle upper bound** | `RUNNING` |
| **R0-ARCH-A** | Neon XHigh | `docs/research/r0_design_vlm_first_no_decisions.md` | **[Inverts current assumption]** Rip out the Decisions pass + native heuristics; single-pass direct VLM + multi-page sliding window (`k=3` with rolling chapter/HF state) vs current per-page architecture | `RUNNING` |
| **R0-ARCH-B** | Helium XHigh | `docs/research/r0_design_book_editor_dsl.md` | **[Inverts current assumption]** Decouple page transcription from book structure: fast page extraction + long-context **Book-Level Editor DSL** (`merge/split/relabel/drop/toc`) gated by deterministic text-invariance (`NES ≈ 1.0`) + zero-HITL multi-model arbitration | `RUNNING` |
| **R0-ARCH-C** | Neon XHigh | `docs/research/r0_design_fusion_cascade.md` | **Digital text-layer fusion + ROVER/uncertainty cascade**: native text-layer token preservation fused with VLM structure/reading-order + calibrated router (AUROC) escalating only hard pages to Spark/Wonder + auto-arbitration minimizing HITL | `RUNNING` |
| **T9-COMP** | Helium XHigh | `docs/research/p0_competitor_landscape.md` | Audit latest versions & architectures of `pdf-craft`, `MinerU`, `Docling`, `Marker`, `Calibre`, plus new LLM repos (`overcuriousity/pdf2epub`, `tajirhas9/pdf2epub-ai`, `jarodise/pdf2epub-paddle`) to harvest proven ideas and prepare fair Phase 3 baselines | `RUNNING` |

---

## Experiment Table

| ID | Track | Hypothesis | Change | Result & 95% CI | Cost (USD) | Decision |
|---|---|---|---|---|---|---|
| `BASE-v2` | Baseline | Current `main` (`bfff141`) baseline reference (`ember-1.1` low + `d1.3-ultra`) | None (existing Cycle 2 + image input) | `test-book` (v1, exposed): Book/100 `63.70` (TOC `0.341`, Stitch `26.2%`, NES `0.733`); Layer B live (v1): median CER `0.209`, KO Core `50.8` | `$0.0000` | Reference |

---

## Helium Upper Bound (Dev-Only Teacher Reference)

| Slice | Current Baseline (`ember-1.1` low) | Best Proxy Model (`spark`/`wonder`) | Helium Visual Oracle (Dev-Only) | Gap Breakdown (Model vs Structure/GT) |
|---|---|---|---|---|
| `hard-page-bench` (pending T1) | — | — | — | Pending `T1-ORACLE` |

---

## Decision Log

- **2026-12-20 10:20 KST**: Committed and pushed verified image-input feature (`bfff141`) to `origin/main` (`180/180` tests, `0` clippy warnings, live multi-image CLI & Web Studio EPUBCheck pass).
- **2026-12-20 10:22 KST**: Created hard-capped spend logger (`bench/research/api_client.py`, `$25` total / `$8` daily) and `docs/research/BOARD.md`. Launching Phase 0 parallel committee & audit wave (7 concurrent Neon/Helium XHigh workers, well within `<= 10` limit).
