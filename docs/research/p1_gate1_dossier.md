# Mission 2 — GATE-1 Decision Dossier (`M2-FINAL` Frozen Candidate `54f01c9`)

- **Date:** `2026-12-20`
- **Frozen Candidate Branch / SHA:** `m2/final` @ `54f01c99494c1b2084cfff754883eca125c5e1f9` (`54f01c9`, `314/314` tests PASS, `0` clippy warnings, `0` OSS hygiene hits)
- **Frozen Ruler:** `eval-ruler-v2.1` (`rust_ruler_sha256: a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`, `git diff main -- crates/unspine-eval/src/{book.rs,metrics.rs,adapter.rs}` empty)
- **Active Sealed Test Set:** `test v2.2` (`27` books / `519` physical pages, supervisor-verified `0/476` ref paragraphs, `0/16` titles, `0/124` seams, `0/11` URLs in git history; **`0 / 3` sealed evals consumed**)
- **Total Mission Spend to GATE-1:** **`$10.1826 / $25.00`** cumulative (`$10.1826 / $12.00` UTC day `2026-12-20`, `675` logged rows, `0` cap breaches)

---

## 1. Frozen Cold 2× Repeat Benchmark (`ALL 29 dev books / 300p`, `timeouts == 0`, `58/58` EPUBCheck PASS)

Full per-book tables & CIs in `docs/research/p1_m2_final_2x_cold_summary.md`. Per `advice-32` #1, **Row A (WITHOUT `--titlepage-landmark`)** is the primary accuracy comparison; **Row B (WITH `--titlepage-landmark`)** is reported strictly separately.

| Configuration | All dev (29b) | `dev-A` (19b) | **`dev-B` Holdout (10b)** | `synth` (16b) | `real_public` (13b) | `5 Real Scans` | `ko` (14b) | TOC (H1/Full) | Pos% / Neg% | HF% | NES | `rev/100p` | `$/p` |
|---|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| `BASE-v2.1` (`da0e54c`, 2× cold) | `87.32 ± 0.45` | `88.60 ± 0.11` | `84.87 ± 1.08` | `90.98 ± 0.76` | `82.81 ± 0.06` | `84.59 ± 1.20` | `86.85 ± 1.15` | `0.673` (`0.585`/`0.752`) | `72.3%` / `97.0%` | `1.4%` | `0.918` | `133.0` | `$0.00206` |
| `Wave C pre-fix` (`017d24d`, 2× cold) | `91.27 ± 0.18` | `92.20 ± 0.63` | `89.51 ± 0.68` | `94.55 ± 0.80` | `87.23 ± 0.58` | `85.88 ± 0.88` | `90.47 ± 0.22` | `0.796` (`0.759`/`0.845`) | `74.2%` / `100.0%` | `0.6%` | `0.947` | `0.0` | `$0.00184` |
| **`M2-FINAL` Row A** (`54f01c9`, 2× cold, **no `#2`**) | **`92.47 ± 0.26`** | **`94.16 ± 0.49`** | **`89.25 ± 0.18`** | **`95.83 ± 0.23`** | **`88.32 ± 0.30`** | **`86.59 ± 0.89`** | **`91.75 ± 0.91`** | **`0.829`** (`0.802`/`0.868`) | **`79.6%` / `99.4%`** | **`0.1%`** | **`0.941`** | **`0.2`** | **`$0.00189`** |
| `M2-FINAL` Row B (`54f01c9`, R1 **`+#2 TP`**) | `93.93` | `95.75` | `90.46` | `97.50` | `89.54` | `86.99` | `92.90` | `0.888` (`0.880`/`0.903`) | `79.6%` / `99.4%` | `0.1%` | `0.941` | `0.0` | `$0.00189` |

- **Hierarchical Cluster Bootstrap 95% CIs (`M2-FINAL Row A − BASE-v2.1`, 10k resamples, Book + Run variance):**
  - **All dev (29b):** **`+5.15 [+3.43, +6.86]` `SIG_HIGHER`** (`24W–1T–4L`; all 4/4 per-run pairings `SIG_HIGHER`: `+5.65`, `+4.65`, `+5.02`, `+5.28`)
  - **`dev-A` (19b):** **`+5.55 [+3.67, +7.58]` `SIG_HIGHER`** (`18–0–1`) | **`dev-B` Holdout (10b):** **`+4.37 [+1.16, +7.53]` `SIG_HIGHER`** (`6–1–3`)
  - **`real_public` (13b):** **`+5.51 [+3.17, +7.74]` `SIG_HIGHER`** (`12–0–1`) | **`synthetic_exact` (16b):** **`+4.86 [+2.44, +7.47]` `SIG_HIGHER`**
  - **`ko` (14b):** **`+4.91` `SIG_HIGHER`** | **`non-ko` (15b):** **`+5.37` `SIG_HIGHER`** | **Digital (16b):** **`+7.28` `SIG_HIGHER` (`15–1–0`)** | **Scan (13b):** **`+2.52` `SIG_HIGHER`**
  - **5 Authentic Real Scans (5b, 56p):** **`+2.00`** (Book-Avg `[+0.07, +4.64]`, Hier `[-0.59, +5.38]` `TIED`, `4–0–1`; `10/10 = 100%` structural seam stitch, `Pos% 45.8% → 53.3%`, `0` KO seam spacing bugs).
  - **Isolated `#2` (`--titlepage-landmark`) effect:** `+1.108` pts / `+0.0530` TOC F1 on the `23/29` exact `$0.00` cache-hit books.
- **All 3 `advice-34` Regressions Resolved:**
  1. `v2d_zhs_book_digital`: `85.41` → **`98.41 / 98.41`** (`+13.00` vs Wave C, `+6.62` vs BASE)
  2. `v2d_real_zhs_hanzi1956_scan`: `92.06` → **`95.93 / 96.38 (96.15)`** (`+4.09` vs Wave C, `0` BookEditor rollbacks)
  3. `v2d_ko_twoup_scan`: `94.24` → **`98.08 / 94.18 (96.13)`** (`+1.89` vs Wave C; `완벽히` & `선택되었다` healed)
- **Per-Book Run-to-Run SD (`advice-34` #2):** Mean SD **`1.090`** (down from `1.774` BASE / `1.284` Wave C), RMS SD **`2.001`** (down from `2.777`), median `0.276`; previous worst jitter books fixed (`ko_journal_mixed 9.84 → 0.64`, `zht_mono_scan 9.57 → 0.48`, `healing_agri 2.83 → 0.02`). Remaining `4/29` books `>= 3.0` SD transparently reported (`phwr_workforce 6.31`, `althusius 5.65`, `phwr_walk 3.68`, `genzh 3.16`).
- **Mid-Word Splice & Zero-Review Silent-Defect Audit (`advice-34` #3):**
  - Cold `travel_scan` p1–3 (`$0.00683`): healed **`말라리아`** cleanly, relocated `Received...Accepted...` to `<aside class="margin-note">`, `*Corresponding author` kept, `EPUBCheck passed`, `0` reviews, `mid_word_splice_warning == []`. `phwr_walk_scan` p1→p2 (`확인하고 있다.`) healed in both R1 & R2.
  - **Fully Silent `true_recall < 0.95` (`HITL ∪ 5 Badges`):** **`0/5 (0.0%)`** in R1 and **`0/4 (0.0%)`** in R2 across all `143` ref pages (`tc_sc_mixed_warning` + `aged_scan_low_contrast` catch 100% of true content drops; `mid_word_splice_warning` `100%` recall / `0.33%` FPR `1/300` on benign MIT/Apache license quote; `repetition_loop_fallback` & `low_text_coverage` `0/300`).

---

## 2. External, Holdout & Stress Validation (`advice-34` #4-①, ②, ③)

### ① Long-Doc Stress Tier (`docs/research/p1_gate1_longdoc_stress.md`, `21/21` Books / `2,449 → 2,453` Pages, `$1.2879`)
- **5 Stratified Live Books (`668p`, blended `$0.001928/p`, `0` timeouts, `0` dropped/degraded pages, `5/5` W3C EPUBCheck 5.4.0 `0F/0E/0W/0U`):**
  - `c_ko_phwr_translate` (`31p` 2-col KO, prior `1,200s` timeout): **`205.5s` (`8.2×` faster!)**, `HF 100%→0%`, RSS `160.8 MiB`, `$0.0731`
  - `book_zh_hans_capproxies` (`60p` digital): `313.2s`, RSS `137.8 MiB` (`-66%`), `$0.1106`
  - `c_en_game_of_life_scan` (`98p` 1925 authentic scan): `aged-scan-300` `96/96` accepted, `fusion` safely rejected `96/96` invisible OCR, RSS `118.9 MiB`, `$0.1571`
  - `c_ko_medical_ai_guide` (`157p` KO digital): BookEditor `25,003` tok (`<28K`), `60/60 ops inv=1.0`, RSS `221.7 MiB` (`<= 250 MiB`), `$0.3073`
  - `gov_ja_digital_0002` (`322p` JA mega-book): `322/322` contig, `EC 0/0/0/0`, `$0.6398`, RSS `310.4 MiB`; BookEditor skeleton hit `54,612` tok and **atomically rolled back (`inv=1.0`)** with 1 unresolved `pending_vlm_asset:fig_1` internal Tier-A flag → both scheduled for clean Phase 2 fixes (chunked BookEditor above `~160p` + pending-asset cleanup).
- **16 Remaining Offline Books (`1,781 → 1,785p`, up to `492p` NIST SP 800-53r5):** `16/16` `inspect` exit 0, `16/16` `convert --replay --vlm-first` exit 0, `16/16` Tier-A PASS, `16/16` EPUBCheck `0/0/0/0`.

### ② `v1/test-book` (All 8 Real Books, `247p`) vs `pdf-craft 2.7.1` & `arXiv p7–9` (`docs/research/p1_gate1_v1_testbook_and_arxiv.md`, `$0.5643`)
- **`WAVEC Row A` (NO `#2`): `68.31`**, **`8/8` EPUBCheck PASS**, `0.0` rev/100p, `0` degraded, `TOC Rec 0.917`, `NES 0.740`.
- **vs `pdf-craft 2.7.1` (`65.37`, `7/8` EC, 184m L4 GPU):** **`+2.94 [+2.04, +3.88]`**, **`8W – 0T – 0L`**, **`SIG_HIGHER`** (convention-neutral TOC check confirms symmetric `+0.004` vs `+0.005` across all 9 tools).
- **vs `BASE-v2` (`64.28`, `7/8` EC):** **`+4.03 [+0.02, +10.06]`**, **`SIG_HIGHER`** (`travel_scan 53.92→77.73`, `matcha_scan 48.35→56.11` & EC `FAIL→PASS`).
- **`pub_en_arxiv_0009` p7–9 (`advice-30` #1):** **`3/3` in 1 attempt**, **`$0.007232`** (**`3.57×` cheaper** than prod `b129f01` `$0.0258`), `0` retries/degraded/reviews, EPUBCheck PASS.

### ③ 2-Family Position-Swapped Blind A/B Judge on ALL 10 `dev-B` Holdout Books (`docs/research/p1_gate1_blind_judge_devb.md`, `$0.3282`)
- **Family 1 (`muse-wonder-full-1.0`):** **`7W – 0T – 3L`** (`10/10 = 100%` position-swap consistency; full-book `toc_navigation Δ = +1.25`, `7W–1T–2L`).
- **Family 2 (`Gemini Helium XHigh`):** **`7W – 1T – 2L`** (`10/10 = 100%` position-swap consistency; full-book `toc_navigation Δ = +1.30`, `8W–1T–1L`).
- **Cross-Family Agreement:** 4-axis continuous correlation **`Spearman ρ = 0.916, Pearson r = 0.915`**; exact `toc_navigation` agreement **`9/10` (`κ = 0.756`)**.

---

## 3. Phase 2 Pruning Plan & Golden EPUB Protection Scope (`advice-34` #4-④)

Evidence from `R0-ARCH-A` (3.0× negative ROI), `SPARK-v2.1` (Decisions AUROC `0.77` on `1.5%` base rate), `Wave B` (`E2` `-97.5%` reviews, `-11%` cost, `-55%` input tokens), and `M2-FINAL` (`+5.15` pts `SIG_HIGHER`, `0.2` rev/100p) justifies **deleting ~6,000+ LOC of negative-ROI Decisions/Tier-1/SoM code in Phase 2**:

| Target to Delete / Prune | LOC | Disposition | Safety / Replacement |
|---|---:|---|---|
| `crates/unspine-ai/src/decisions/{liquid,openai,compat,mod,planner}.rs` | `4,528` | **DELETE** LLM clients & planner; extract ~120-line pure deterministic `reading_order_indices` + blank helper | Replaced by deterministic VLM-first routing + `R4b` pixel aged-scan pre-route |
| `crates/unspine-verify/src/tier1.rs` | `204` | **DELETE** | Replaced by deterministic Tier-0 + 5 zero-cost diagnostic badges (`0.0%` fully-silent true-defect rate) |
| `crates/unspine-ai/src/vlm/som.rs` | `470` | **DELETE** SoM overlay drawing; extract ~100-line streaming `encode_image_for_vlm_with_cap` to `vlm/image_encode.rs` | Replaced by direct post-VLM figure bbox snapping + false-figure hygiene |
| Legacy Decisions/SoM/Tier-1 branches in `pipeline.rs`, `cli.rs`, `handlers.rs`, `config.rs` | `~1,100` | **PRUNE** (keep clean deprecation/ignore of legacy `--decisions` CLI flag or clean migration note; zero `LIQUID_API_KEY` required!) | Single unified VLM-first pipeline |
| **Total Net Deletion** | **`~6,000+ LOC`** | — | **100% verified before GATE-2** |

- **Golden EPUB Protection Scope (`docs/research/golden_manifest.json`, 10 Golden EPUBs in `bench/research/raw/golden_epubs/`):**
  - Every Phase 2 deletion commit is gated against ALL 10 Golden EPUBs (covering KO/EN/JA/ZH-Hans/ZH-Hant, digital + scan + 2-up + tategaki + tables + footnotes + math/code): **W3C EPUBCheck 5.4.0 `0/0/0/0`**, zero text/figure/footnote/table regression, `cargo test --workspace` 100% PASS, `clippy -D warnings` 0 warnings, and the 66-check security adversarial + `P1-4b` E2E regression suite PASS.
  - Also fix in Phase 2: (1) chunked BookEditor skeleton window above `~160p` (prevents rollback on 322p books), (2) clear unresolved `pending_vlm_asset:*` before Tier-A check, (3) tighten `v2d_ko_twoup_scan` 2-up spread RSS (`336.7 MiB` tree → `<= 250 MiB` via sequential left/right crop encoding instead of full-spread 3200px RGBA retention).

---

## 4. Production Default Proposal (`advice-34` #4-⑤)

| Parameter | Proposed Production Default | Rationale & Evidence |
|---|---|---|
| Core Pipeline | **`--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300`** | `+5.15` All dev (`+4.37` holdout `dev-B`, `+2.94` 8-0-0 vs `pdf-craft`), `0.2` rev/100p, `-8.3%` cost, zero `LIQUID_API_KEY` dependency |
| HITL Mode | **`review_later`** (non-blocking in web/public mode) | Immediate EPUB download with full visibility into optional review cards & 5 diagnostic badges |
| Diagnostic Badges | **All 5 zero-cost badges ON** (`aged_scan_low_contrast`, `tc_sc_mixed_warning`, `repetition_loop_fallback`, `low_text_coverage`, `mid_word_splice_warning`) | `0.0%` fully-silent true-defect rate on `dev`, `0.0–0.33%` FPR on non-aged digital/synth pages |
| `#2` `--titlepage-landmark` | **ON for product UX** *(always evaluated BOTH off & on in benchmarks)* | Standard W3C EPUB 3.3 `<nav epub:type="landmarks">`, cleaner e-reader TOC (`+1.11` pts isolated); zero-cost |
| Opt-In Archival Mode | `--cascade archival` (`wonder-1.0 @ 200 DPI`) — **OFF by default** | `+150%` cost; reserved for explicit archival/historical scan quality toggle |
| Cost & Public Cap (`$0.50` / `60p`) | **`$0.00189/p`** dev avg / **`$0.00193/p`** long-doc avg → **`$0.113 / 60p`** (`22.7%` of `$0.50` cap; worst dev rate `$0.189 / 60p`; `$0.50` covers **`~211–259p`**) | Comfortably inside `$0.50`/job & `60p` public limits with `> 4×` cost headroom |
| Peak RSS (`2 GiB` ARM64 pod) | `101.5 MiB` self / `171.0 MiB` tree on `althusius` 300 DPI (`-106 MiB` vs Wave C); `221.7 MiB` self on `157p` KO guide; **`228.9 MiB` self / `336.7 MiB` tree on 2-up spread** (being trimmed `< 250 MiB` tree in Phase 2) | Safely under `2 GiB` pod limit (`2` concurrent jobs + `UNSPINE_MAX_POPPLER_PROCS=2` + `RLIMIT_AS=768 MiB`) |
