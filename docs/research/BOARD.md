# Mission 2 Research & Architecture Redesign Board

> **Last Updated:** 2026-12-20 11:30 KST  
> **Current Phase:** `Phase 1 (Step 1A/1B) — P1-0 Prod Patch Pushed, Ruler v2.0 Frozen, Running Live BASE-v2 & E1/E6`  
> **P1-0 Prod Patch SHA (advice-18):** `bbcd797` (`182/182` tests, `0` clippy warnings, live 100-DPI KO PNG smoke: `0` reviews, EPUBCheck `0` errors, `fake.png` → `400 invalid_file`)

## Gate Status

GATE-0: APPROVED_CONDITIONAL
GATE-1: PENDING
GATE-2: PENDING
배포 요청: bbcd797

- **Frozen Ruler (`eval-ruler-v2.0`)**: SHA-256 `31830e94b6f596a08a31940259d2eb04c05308a070ee9fdb6b2bb295fde66e36` (Rust + Python byte-identical; `docs/research/p1_ruler_and_splits.md`). Re-scoring `v1/test-book` benefited `mineru_standard (+1.11)` & `pdf_craft (+1.04)` MORE than `unspine (+0.58)`, verifying tool neutrality.
- **Frozen `dev-A` / `dev-B` Split**: SHA-256 `d3f97e546a99d49d7acd1f1f6896cad44710db19c10f6206a863654bea8241f9` (`corpus/v2/dev_split.json`: `dev-A` = 16 tuning books / 160p; `dev-B` = 8 GATE-1 holdout books / 84p with **4 KO + 4 `real_public`**).
- **Sealed Test v2**: `corpus/v2/FROZEN_V2.sha256` (`48/48 OK`), global hard cap `<= 3` total runs across all candidate IDs (`0` runs recorded).

---

## Spend Ledger & Hard Caps

- **Spend Log:** `bench/spend.jsonl` (enforced via `bench/research/api_client.py` with `fcntl.flock`)
- **Hard Caps:** **$25.00 USD** cumulative / **$8.00 USD** per UTC day
- **Cumulative Spend:** `$1.3908 / $25.00` (`156` calls, `0` errors; remaining `$23.6092`)
- **Today (UTC) Spend:** `$1.3908 / $8.00` (remaining `$6.6092`; Phase 1 approved cap `$6.50`)
- **Available Runtime Vision Ladder:** `muse-ember-1.1`, `muse-spark-1.3`, `muse-wonder-1.0`, `muse-wonder-full-1.0`, plus `d1.3-ultra` (prefix configured exclusively via `UNSPINE_VISION_MODEL` env)
- **Strict Policy:** Helium / Neon XHigh are used strictly as researchers, visual auditors, GT labelers, and dev-only oracle upper-bound / judge — **never** as per-page runtime inference backends.

---

## Phase 0 Completed Tracks (7/7 DONE)

| Track | Model | Deliverable | Headline Result | Spend | Status |
|---|---|---|---|---:|---|
| **M0-AUDIT** | Helium XHigh | `docs/research/p0_metric_audit.md` | 30 cases visually audited: `18/30` (60%) GT/metric bugs (UTF-8 byte 20-char stitch cut, sparse TOC GT, `gt_len==0` CER explosion, KO Layer B GT mismatch); `12/30` (40%) real engine defects (silent `FixedLayoutRaster`, 2-col `NativeFastPath`, `c_ko_phwr_translate` 54.5s/p loop, missing `h1/h3` in `nav.xhtml`) | `$0.0000` | `DONE` |
| **T0-CORPUS** | Neon XHigh | `corpus/v2/` + `FROZEN_V2.sha256` + `bench/research/eval_sealed_v2.py` + `docs/research/p0_corpus_v2.md` | 48 books / 490 physical pages (`24` dev + `24` sealed test; **KO 45.8% books / 49% pages**; `16` synthetic_exact + `8` real_public per split incl. 2 authentic 0-char KO scans in sealed test); `48/48` `BookTruthDoc` OK; `48/48` SHA-256 OK; `0` sealed evals | `$0.0000` | `DONE` |
| **T1-ORACLE** | Helium XHigh | `bench/research/hard_page_bench/` + `run_t1_bakeoff.py` + `docs/research/p0_hard_page_oracle.md` | **Major inversion**: `ember-1.1 (low, 150 DPI)` hits **mCER `0.0035`, `Comp 88.10`, `$0.00191/p`** (19/20 pages within 1pt of oracle `92.83`); `medium` effort (`-10.30` SIG_LOWER) & `220 DPI` (`-1.25` SIG_LOWER) hurt; `16k` max_tokens solved the 1 hard table failing all 8 models (`spark_16k` `TblGrid 0.9743`) | `$1.2413` | `DONE` |
| **R0-ARCH-A** | Neon XHigh | `docs/research/r0_design_vlm_first_no_decisions.md` | **[Inverts assumptions]** Proved Decisions+Tier-1 has **3.0× negative ROI** (15.8% spend saving 5.5% VLM); proposes deleting `~6,144` net LOC (`decisions/*`, `tier1.rs`, `som.rs`) + chunk-parallel multi-page window (`BookContextSeed` + `RollingState`) | `$0.0000` | `DONE` |
| **R0-ARCH-B** | Helium XHigh | `docs/research/r0_design_book_editor_dsl.md` | **[Inverts assumptions]** Caught hardcoded `fill_ratio: 0.90, has_indent: false` (`pipeline.rs:823`) & WaitingReview RAM leak; proposes **T5 Book-Level Editor DSL** (`< 30K` tok/200p, `O(N)` `NES >= 0.995` invariance proof) + **T8 Minimal-HITL Arbitration** (`< 2` reviews/100p) | `$0.0000` | `DONE` |
| **R0-ARCH-C** | Neon XHigh | `docs/research/r0_design_fusion_cascade.md` | Caught 4 Digital Trust-Gate bugs (`/Subtype /Type3`, per-font CMap dilution, image-occluded `0 Tr`, `+1`-shift), `K1–K6` KO/CJK defects (`normalize_hf_key` journal leak, `tier0.rs:134` blind NFC), 5 wasted subprocess forks/p, and `pipeline.rs:483` filename log leak; designed T6 Fusion + T2 Router + T10/T11 | `$0.0000` | `DONE` |
| **T9-COMP** | Helium XHigh | `docs/research/p0_competitor_landscape.md` | Confirmed all installed Python baselines (`pdf-craft 2.7.1`, `mineru 4.4.6`, `docling 2.159.1`, `marker 2.2.1`) match latest upstream; `calibre` to add in Phase 3; audited `pdf2epub-ai`, `overcuriousity/pdf2epub`, `jarodise/pdf2epub-paddle`; confirmed classic word-ROVER fails on VLMs (use anchor-locked/disagreement escalation) | `$0.0000` | `DONE` |

---

## Experiment Table

| ID | Track | Hypothesis | Change | Result & 95% CI | Cost (USD) | Decision |
|---|---|---|---|---|---:|---|
| `BASE-v2` | Baseline | Current `main` (`bfff141`) reference (`ember-1.1` low + `d1.3-ultra`) | None | `test-book` (v1 exposed): Book/100 `63.70` (TOC `0.341`, Stitch `26.2%`, NES `0.733`); Layer B live (v1): mCER `0.209`, KO Core `50.8` | `$0.0000` | Reference |
| `T1-C1` | T1-ORACLE | `ember-1.1` (`low`, 150 DPI) raw image-only baseline on 20 hard pages | Clean direct VLM prompt, no Decisions | Comp `88.10`, NES `0.8632`, **mCER `0.0035`**, TblGrid `0.8740`, p50 `7.82s`, `$0.00191/p` (19/20 within 1pt of oracle) | `$0.0382` | **KEEP as default primary** |
| `T1-C2` | T1-ORACLE | Raising `ember-1.1` effort `low -> medium` improves hard pages | `reasoning_effort=medium` | Comp `77.80` (`Δ = -10.30`, 95% CI `[-24.82, -0.03]`, **SIG_LOWER**; reasoning tokens steal output cap) | `$0.0430` | **REJECT** |
| `T1-C3` | T1-ORACLE | `spark-1.3` (`low`, 150 DPI) improves hard pages over `ember-1.1` | `model=muse-spark-1.3` | Comp `91.79` (`Δ = +3.69`, 95% CI `[-1.80, +13.19]`, TIED; `$0.00499/p`, p50 `22.71s`) | `$0.0998` | **KEEP for targeted escalation** |
| `T1-C4` | T1-ORACLE | `spark-1.3` (`medium`, 150 DPI) improves over `spark-1.3` (`low`) | `reasoning_effort=medium` | Comp `81.66` (`Δ = -10.13`, 95% CI `[-24.79, +0.04]`, 3 length exhaustions) | `$0.1218` | **REJECT** |
| `T1-C5` | T1-ORACLE | `wonder-1.0` (`low`, 150 DPI) justifies 3.8× cost vs `spark-1.3` | `model=muse-wonder-1.0` | Comp `91.88` (`Δ vs C3 = +0.09`, 95% CI `[-0.39, +0.71]`, TIED; `$0.01892/p`) | `$0.3784` | **REJECT global; optional <=5% arbiter** |
| `T1-C6` | T1-ORACLE | `wonder-full-1.0` (`low`, 150 DPI) on 10 hardest pages | `model=muse-wonder-full-1.0` | Comp `87.04` (`Δ vs C5 = -0.25`, 95% CI `[-1.52, +0.79]`, TIED; `$0.04837/p`) | `$0.4837` | **REJECT** |
| `T1-C7` | T1-ORACLE | Higher resolution `220 DPI` improves dense KO/table pages (`n=6`) | `dpi=220` (`ember` & `spark`) | `ember`: `-1.25 [-3.51, -0.05]` (**SIG_LOWER**); `spark`: `64.01` (2 length exhaustions) | `$0.0600` | **REJECT (keep 150 DPI)** |
| `T1-C8` | T1-ORACLE | Causal test: `max_tokens=16384` solves giant table truncation (`odb_zh_hant_0da5ee88_p1`) | `max_tokens=6144 -> 16384` | `ember_16k`: `fin=stop`, `TblGrid 0.8939`, `CT 0.9889` (`$0.0054`); `spark_16k`: **`TblGrid 0.9743`**, **`CT 0.9945`** (`$0.0111`) | `$0.0165` | **ADOPT (compact schema + 16k cap)** |
| `T1-16K-R` | T1-16K-RETEST | De-confounded re-test of `medium` effort & `220 DPI` at `max_tokens=16384` (`n=8`, `0/32` truncations) | `16384` cap, `low` vs `medium`, `150` vs `220` DPI | `R1` (`ember low 150`) `90.70` vs `R2` (`med`) `70.50` (`TIED`, `JSON 75%`) vs `R3` (`220`) `70.55` (`TIED`); on valid `dpi6` `5/6` pages tied (`97.42/97.43/97.44`); caught real JSON bug = **spurious extra `}`** (`5/5`) | `$0.1494` | **CONFIRMED REJECT global `medium`/`220 DPI`; fix extra-`}` repair in E1** |
| `P1-0` | Prod Patch (`advice-18`) | Suppress full-page scan/image `Figure` slot + clean `invalid_file` error (`bbcd797`) | `planner.rs`, `pipeline.rs`, `handlers.rs` | `182/182` tests, `0` clippy warns; live 100-DPI KO PNG: `0` reviews, `slot_ledger_ok=true`, EPUBCheck `0/0`, `fake.png` → `400 invalid_file` | `$0.0012` | **PUSHED (`bbcd797`) — 배포 요청** |

---

## Helium Upper Bound (Dev-Only Teacher Reference)

| Slice | Current Baseline (`ember-1.1` low) | Best Fixed Proxy (`wonder-1.0` / `spark-1.3`) | Proxy Ladder Oracle (`C1`–`C5`) | Helium Visual Oracle (Dev-Only) | Gap Breakdown |
|---|---:|---:|---:|---:|---|
| `hard-page-bench` (`n=20`) | `88.10` (`$0.00191/p`) | `91.88` / `91.79` | `92.83` (`$0.00445/p`) | `~98.5` *(caught 7 OmniDocBench GT errors on `odb_zh_hant` `tbl_2`)* | ~`7.3` pts was verbose-JSON `6144` truncation + 1 missing comma (fixed by `C8`+repair); `< 1.0` pt remaining proxy-model capacity gap on 19/20 pages! |

---

## Phase 1 Active Portfolio (Next Up)

Full specification in `docs/research/p0_synthesis_portfolio.md`:
- **`P1-0`** *(Immediate prod patch from `advice-18` + `M0-AUDIT` eval fixes)*: Suppress full-page scan/image raster `Figure` slot (`0` HITL reviews on text-only PNG/JPEG), fix `invalid_file` error message/code, apply honest non-gaming `unspine-eval` fixes → push SHA for supervisor redeploy.
- **`E1-COMPACT`**: Compact table JSON + missing-comma repair + adaptive `16k` cap + `K1–K6` KO/CJK fixes.
- **`E2-NODEC`**: [Assumption-Inverting] Drop Decisions + Tier-1; VLM-first + Chunk-Parallel Rolling State (`BookContextSeed` + `RollingState` + post-VLM figure snapping).
- **`E3-DSL`**: [Assumption-Inverting] Decoupled Book-Level Editor DSL (`spark-1.3` / `wonder-1.0`) + `O(N)` `NES >= 0.995` text-invariance guard.
- **`E4-FUSION`**: Digital PDF Text-Layer + VLM Fusion (4 Trust-Gate fixes + Myers surgical alignment).
- **`E5-CASCADE`**: Uncertainty Router (AUROC `>= 0.85`) + targeted `spark-1.3` escalation + minimal-HITL auto-arbitration (`< 2` reviews/100p).
- **`E6-PERF-OBS`**: ARM64 RSS `<= 250 MB` (single render, no eager HD PNG pin) + T11 Zero-PII JSON telemetry (`unspine.job_telemetry.v1`).

---

## Decision Log

- **2026-12-20 10:20 KST**: Committed and pushed verified image-input feature (`bfff141`) to `origin/main` (`180/180` tests, `0` clippy warnings).
- **2026-12-20 10:22 KST**: Initialized `bench/research/api_client.py` and `BOARD.md` (`7447df3`); removed proxy prefix literal and switched to bare gate lines (`cc9ecdb`).
- **2026-12-20 11:15 KST**: Merged all 7 Phase 0 worktrees (`M0-AUDIT`, `T0-CORPUS`, `T1-ORACLE`, `R0-ARCH-A/B/C`, `T9-COMP`), verified `FROZEN_V2.sha256` (`48/48 OK`, `0` sealed evals), verified zero OSS leaks, synthesized Phase 1 portfolio (`p0_synthesis_portfolio.md`), and transitioned **`GATE-0: READY`**.
