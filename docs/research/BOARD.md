# Mission 2 Research & Architecture Redesign Board

> **Last Updated:** 2026-12-20 22:47 KST  
> **Current Phase:** `GATE-2: APPROVED & RC 0f73f03 LIVE IN PROD (21:57 KST) -> Tonight's Prep DONE (322p Chunked Editor PASS + 5/5 Competitors Ready) -> Tomorrow 09:00 KST: Phase 3 Supervisor Sealed v2.2 Eval`  
> **운영 SHA:** `0f73f03` *(M2 RC deployed & verified 21:57 KST; rollback: k3s-ops `f3927b5` revert → `b129f01`; prod config `UNSPINE_VISION_CONCURRENCY=2`, RC default `review_later`, zero `UNSPINE_DECISIONS_*`, full smoke PASS, zero PII logs, global cache 0)*  
> **Frozen Release Candidate (RC) SHA:** **`0f73f03`** *(frozen — zero `crates/` edits until Phase 3 sealed v2.2 eval completes; `run_sealed_v2_2.py`/`api_client.py`/`eval_sealed_v2.py` frozen at `3954222`)*

## Gate Status

GATE-0: APPROVED_CONDITIONAL
GATE-1: APPROVED_CONDITIONAL
GATE-2: APPROVED
운영 SHA: 0f73f03
- **RC `0f73f03` 운영 배포 완료 (21:57 KST, 롤백 `b129f01`, `advice-36`)**: 감독 독립 검증(292/292, 1,453 스윕 회귀 0, 공격 3종 400 `<0.2s`, 6권 플래그 없음 cold 90.04 동등, 운영 스모크 전원 통과).
- **Loop 2 백로그 (`advice-36`, Phase 3 봉인 평가 완료 후 처리 — 현재 `crates/` 동결)**:
  1. `compute_vlm_first_chunk_size`를 `concurrency`에서 분리해 쪽수만으로 결정 + 청크 크기 4/6/8 `dev` 절제 실험
  2. 한글 단음절 띄어쓰기 목록 보강(`본/후/데/간/할/될/된/몇/첫/볼/뿐/바/갈/긴` 등 253/24,343 경계) + 단위 테스트
  3. `app.js:597` 기본 HITL 모드 `"ask_on_uncertain"` → `"review_later"`
  4. `322p` 실문서 분할 BookEditor 라이브 검증 **완료 (`p2_322p_chunked_editor_verify.md`, `0f73f03`)**: `51,332` tok → `3` 윈도우(`<=25,882` tok), `282` ops 적용, `invariance=1.0`, `rolled_back=false`, `$0.0217`, `pending_vlm_asset` 0건, W3C EPUBCheck `0/0/0/0`, 본체 Peak RSS **`202.88 MiB`**(`-34.6%`); 내일 RC 기준 `dev` 29권 cold 2회·`v1/test-book` 최종 표 교체 예정
  5. Phase 3 BASE 실행 후 로컬 `.env` `UNSPINE_HITL_MODE` 정리 및 24시간 운영 모니터링 루프 2회+
  6. `unspine validate` L7 `CJK-003` Kangxi 부수(`U+2F00..=2FDF`) 잔여 2건(322p `gov_ja_digital_0002` `U+2F8F` `⾏`) XHTML 방출 전/후 정규화 보강
- **Phase 2 RC 검증 (`0f73f03`, 상세 `docs/research/p2_pruning_behavior_proof.md`)**:
  - **빌드·테스트·위생**: `cargo test --workspace` **292/292 PASS**, `cargo clippy --workspace --all-targets -- -D warnings` **0 warnings**, `node --check crates/unspine-app/web/app.js` **0 errors**, `eval-ruler-v2.1` 3파일 무변경(`a806ee9c...`), `LIQUID_API_KEY`/Decisions/Tier-1/SoM 편집 가능 파일 참조 **0건**, OSS 위생 **0건**.
  - **대청소 동작 보존 증명 (`-7,015` net LOC, `$0.00`)**: `m2_final_r1` 동일 캐시 29권 재생(`--no-titlepage-landmark` 외 플래그 0개 — 기본값 동작 검증)에서 삭제 전(`7cc9aa1`) 대 삭제 후(`cb7141b`) **`+0.0000` 점수 차(`92.16 == 92.16`)**, **`0/29` 본문·목차·제목 차이**, `29/29` W3C EPUBCheck 5.4.0 PASS, `29/29` Tier-A PASS. 결정적 보강 효과: `54f01c9 → cb7141b` 정확 히트 23권 평균 **`93.22 → 93.85` (`+0.63`, 회귀 0)**, `phwr_walk_scan +14.40`, `phwr_workforce` R2 `+9.38`로 SD **`6.31 → 0.33`** 해소.
  - **골든 10권 (`docs/research/golden_manifest.json`)**: `10/10` W3C EPUBCheck 5.4.0 **`0/0/0/0`**, `dev` 8권 전부 `BASE-v2-LIVE` 대비 `+4.53 ~ +15.70`점.
  - **실서버 보안 E2E (`bench/campaign/test_p1_4_poppler_dos_e2e.py`)**: 공격 PDF 5종(10/10) HTTP **`400 invalid_file`** (`1.0–26.7ms`, `poppler=0`), 서버 생존·최대 RSS **`47.91 MiB`**, 직후 정상 PDF EPUBCheck 0 PASS.
  - **1,453-PDF `unspine inspect` 스윕**: `v2_dev` 29/29 PASS + `layer_a` 1,396/1,424 PASS (**비순환 회귀 0건**, 순환 Form XObject 1건만 차단).
  - **2-up RSS 실측 (`v2d_ko_twoup_scan.pdf`, 40ms 폴링)**: **`179.14 MiB` 본체 / `229.92 MiB` 트리**(`336.7 → 229.9 MiB`, `-106.8 MiB`, `< 250 MiB` 달성).
  - **문서 갱신 (`01d47f0`)**: `README.md`, `unspine.toml.example`, `.env.example` 최신화(표지 분리 전/후 2줄 보고, 실제 스캔·300p+·노후 스캔 ~10% CER 한계 명시, 구 Decisions/Liquid 설명 삭제).

## Frozen Phase 3 Supervisor Sealed Evaluation Spec (`advice-35`)

- **Frozen RC SHA:** `0f73f03` (default runtime flags = `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300 --hitl review-later --titlepage-landmark`)
- **Runner Script:** `bench/research/run_sealed_v2_2.py` (self-test PASS: SHA verify, zero truth leak, Rust `eval-book` authoritative, `--score-only` competitor mode, `MAX_TOTAL_EVALS=3`)
- **Frozen Ruler:** `eval-ruler-v2.1` (`rust_ruler_sha256: a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f`)
- **Active Sealed Test Bundle (`v2.2`, `0/3` accesses):** `corpus/v2/FROZEN_V2.2.sha256` (`422db794...`), `test_v2.2_pdfs.tar.gz.age` (`99ef71a5...`), `test_v2.2_truth.tar.gz.age` (`a79f3b7e...`)
- **Pinned Env:** `UNSPINE_VISION_MODEL` (configured proxy prefix + `muse-ember-1.1`), `UNSPINE_VISION_REASONING_EFFORT=low`, `UNSPINE_VISION_CONCURRENCY=2`, `UNSPINE_MAX_COST_USD=1.50`, `UNSPINE_POPPLER_MAX_MEM_MB=768`, `UNSPINE_MAX_POPPLER_PROCS=2`
- **Exact Supervisor Commands (sharing 1 access token `sealed-v22-batch-1`):**
  - RC Row A (no `#2`): `python3 bench/research/run_sealed_v2_2.py --pdf-dir <PDFS> --truth-dir <TRUTH> --binary <RC_BIN> --out-dir <OUT_R1> --frozen-sha corpus/v2/FROZEN_V2.2.sha256 --run-name rc_r1_rowa --exp-id SEALED-V2.2-RC-R1 --concurrency 2 --timeout-s 600 --max-cost-usd 1.50 --access-token sealed-v22-batch-1 --record-access --extra-args --no-titlepage-landmark` (repeat cold for `rc_r2_rowa`, plus `$0` cache-hit Row B default without `--no-titlepage-landmark`)
  - Baseline (`BASE-v2.1` `da0e54c` 1×): same flags with `--binary <BASE_BIN> --run-name base_v2_1 --exp-id SEALED-V2.2-BASE --access-token sealed-v22-batch-1 --record-access`
  - Competitors (`--score-only`): `python3 bench/research/run_sealed_v2_2.py --truth-dir <TRUTH> --epub-dir <COMP_EPUBS> --binary <RC_BIN> --out-dir <OUT_COMP> --frozen-sha corpus/v2/FROZEN_V2.2.sha256 --run-name <TOOL> --score-only`
- **GATE-1 검증 요약 (`54f01c9`, 상세 `docs/research/p1_gate1_dossier.md`)**:
  - **Cold 2× Repeat (`ALL 29 dev / 300p`, `timeouts=0`, `58/58` EPUBCheck PASS)**: Row A (표지 분리 미적용) **`92.47 ± 0.26`** vs `BASE-v2.1` `87.32 ± 0.45` → **`+5.15 [+3.43, +6.86]` `SIG_HIGHER`** (`24-1-4`, 4/4 실행 쌍 전부 유의) | **홀드아웃 `dev-B` 10권**: **`89.25 ± 0.18`** (**`+4.37 [+1.16, +7.53]` `SIG_HIGHER`**) | `real_public` 13권: **`88.32`** (**`+5.51` `SIG_HIGHER`**) | `ko` 14권: **`91.75`** (**`+4.91` `SIG_HIGHER`**) | Row B (`+#2 --titlepage-landmark`): **`93.93`** (격리 효과 `+1.11`점) | 검수 **`133.0 → 0.2`/100쪽**, 실제 결함 완전 무표시율 **`0.0%`**, 비용 **`-8.3%`** (`$0.00189/p`, `60p` = `$0.113`).
  - **회귀 3건·흔들림·RSS·오염**: `zhs_book_digital 85.4→98.41`, `hanzi1956 92.1→96.15`, `ko_twoup 94.2→96.13`; 책별 SD 평균 `1.774→1.090` (`ko_journal 9.84→0.64`, `zht_mono 9.57→0.48`, 잔여 최악 `6.31` 투명 공개); `travel_scan` p1 `말라리아` 복원·`mid_word_splice_warning` FPR `0.33%`; `althusius` 300 DPI RSS `277.4→101.5 MiB` 본체(`171.0` 트리), 2-up 최대 `228.9 MiB` 본체(`336.7` 트리, Phase 2에서 `<250` 트리 절감 예정).
  - **`v1/test-book` (8권 247p) & `arXiv p7–9`**: Row A **`68.31`** vs **`pdf-craft 2.7.1` `65.37`** → **`+2.94 [+2.04, +3.88]` `8W–0T–0L` `SIG_HIGHER`** (`8/8` EC, 중립 TOC 규칙 확인); `arXiv p7–9` **1회 3/3 통과 `$0.0072`**(`3.57×` 절감).
  - **2계열 블라인드 A/B Judge (`dev-B` 10권)**: Meta **`7W–0T–3L`** (`100%` 위치 일관성, TOC `+1.25`), Gemini **`7W–1T–2L`** (`100%` 일관성, TOC `+1.30`), 계열 간 상관 **ρ=`0.916` / r=`0.915`**, TOC κ=`0.756`.
  - **긴 문서 계층 (`21/21`권, `2,453p`)**: 5권 라이브(`668p`, `$1.288`, `phwr_translate 205.5s` `8.2×` 가속, `157p` RSS `221.7 MiB`, `322p` 원자적 롤백 `inv=1.0`, `5/5` EC `0/0/0/0`) + 16권 오프라인(`1,785p`, `492p` NIST 포함, `16/16` EC `0/0/0/0`).
  - **Phase 2 삭제 예정 (`~6,000+ LOC`)·골든 10권 보호·운영 기본값 제안**: `docs/research/p1_gate1_dossier.md` §3–§4 참조.

- **Frozen Ruler (`eval-ruler-v2.1`, true source SHA-256)**:
  - `rust_ruler_sha256`: `a806ee9cc09cc1b9e00de21f0c71cc87072c782aaa7ec5053db0a7ebdaaf951f` (framed SHA-256 of `book.rs` + `metrics.rs` + `adapter.rs`, byte-identical in Rust & Python)
  - `python_ruler_sha256`: `54c74e95a48a13ae5000986fb075c24389e2128521e2e9b75e8a102810054623`
  - Level-aware `toc_hierarchy` (`toc_h1_f1` + `toc_full_f1`), `negative_non_stitch_seams` scored in Book/100 (`0.65*pos + 0.35*neg`), timeouts separated from means (`timeouts == 0` gate), `reviews/100p` split `digital`/`scan` (`docs/research/p1_ruler_v2_1.md`).
- **Frozen `dev-A` / `dev-B` Split**: `corpus/v2/dev_split.json` (`29` books / `300p`: `dev-A` `19b`/`194p`, `dev-B` `10b`/`106p` incl. 5 authentic 0-char real scans; SHA-256 `4d75fc4c7eeb7ab4596a64e314a3aa6abae626936770a39f4f6fd3e75801e75c`) + Long-Doc Stress Tier `corpus/v2/dev_long_manifest.json` (`21` books / `2,449p`).
- **Sealed Test v2.2 (`advice-26` + `advice-28` Zero-History-Exposure True A5 Sealing — COMPLETE, `0` sealed evals)**:
  - **Independent Visual GT Audit (`docs/research/p1_gt_v2_2_audit.md`)**: `22` primary 150 DPI pages across all `11/11` brand-new `real_public` books audited pre-seal → **`72.7%` → `0.0%` (`0/22` defects)**; **full git-history self-check (`git log --all -p`, `13.1 MB`)**: `0/27` book IDs, **`0/483` reference paragraphs**, `0/323` seams, `0/142` synth TOC titles, `0/324` distinctive real TOC titles, `0/26` URLs/DOIs!
  - **Encrypted Supervisor Handoff (`age -R ~/dev/rust/unspine-sealed/supervisor.pub`, opaque IDs `v2t2_*`, provenance inside `truth/`, plaintext wiped)**:
    - `test_v2.2_pdfs.tar.gz.age` (`51 MiB`, `pdfs/` 27 PDFs + `SHA256SUMS`): SHA-256 `99ef71a5fb5d71f61d2d63016830945ec221263439785da15c2affb855f40a50`
    - `test_v2.2_truth.tar.gz.age` (`162 KiB`, `truth/` 27 `.truth.json` + `PROVENANCE_V2.2.json` + `SHA256SUMS`): SHA-256 `a79f3b7eefc27691dc67b79d4e1d7424f37ebe1bea925d973708b42eab44a291`
    - `corpus/v2/FROZEN_V2.2.sha256` (`54` hash lines only): SHA-256 `422db79406aaccf989d7807d507230f9305c760c0ba115676553d2edfc167e6a`
  - **Non-Spoiler Stratum Breakdown (`v2.2`)**: **`27` books / `519` physical pages (`524` logical)** — Track: `16` brand-new `synthetic_exact` (`117p`) + `11` brand-new `real_public` (`402p`) | Lang: **`ko` `13b` (`48.1%`) / `294p` (`56.6%`)**, `en` `5b`/`106p`, `zh_hans` `3b`/`42p`, `zh_hant` `3b`/`40p`, `ja` `3b`/`37p` | Scan type: `digital_native` `18b` (`338p`), **`authentic_real_scan` (0-char KO) `3b` (`135p`, `26.0%`)**, `synthetic_rasterized` `5b` (`40p`), `synthetic_2up` `1b` (`6p`/`11` logical) | Length: **`long (>= 60p)` `3b` (`202p`, `38.9%`: `68p` KO scan, `65p` KO digital, `69p` EN digital)**, `medium (11–59p)` `8b` (`200p`), `short (<= 10p)` `16b` (`117p`).
  - **Preserved Legacy `v2.1a` Archive (auxiliary only, untouched)**: `test_v2.1a_pdfs.tar.gz.age` (`e6fd2a52...`) & `test_v2.1a_truth.tar.gz.age` (`bb2f6570...`), `corpus/v2/FROZEN_V2.1.sha256` (`42bf156c...`), audit `docs/research/p1_gt_v2_1_audit.md` (`38` pages: `50.0%` → `0.0%`).

---

## Spend Ledger & Hard Caps

- **Spend Log:** `bench/spend.jsonl` (enforced via `bench/research/api_client.py` with `fcntl.flock`)
- **Hard Caps:** **$25.00 USD** cumulative (unchanged) / **$12.00 USD** per UTC day *(감독 승인 `advice-33`, 총액 불변)*
- **Cumulative Spend (after tonight's 322p verify):** **`$11.0833 / $25.00`** (`0` cap breaches; remaining **`$13.9167`**)
- **Today (UTC 2026-12-20) Spend:** **`$11.0833 / $12.00`** (remaining `$0.9167` before 09:00 KST UTC reset)
- **Tonight's Prep Complete (`$0.6857` spend, zero `crates/` or frozen-script edits):**
  - `P2-322P-CHUNKED-EDITOR-VERIFY` (`docs/research/p2_322p_chunked_editor_verify.md`, `$0.6857`): `gov_ja_digital_0002` 322p PASS (`3` windows, `282` ops, `inv=1.0`, `rolled_back=false`, `pending_vlm_asset=0`, EPUBCheck `0/0/0/0`, self RSS `202.88 MiB`).
  - `P3-COMPETITOR-REHEARSAL` (`docs/research/p3_competitor_rehearsal.md`, `$0.00`): All **5/5 competitors READY** (`calibre 9.21.0`, `docling 2.159.1` fixed multilingual `ocrmac`, `mineru 4.4.6`, `marker 2.2.1` locally rehearsed 2/2 EPUBCheck PASS + `--score-only` verified; `pdf-craft 2.7.1` Colab L4 script verified, `4,435.85 CU`).
- **GATE-1 Package Actual Spend:** `$5.0967` across Wave C cold 2× (`$1.7477`), `v1/test-book`+arXiv (`$0.5643`), 2-Family Blind Judge (`$0.3282`), Long-Doc 5 live (`$1.2879`), and final frozen `54f01c9` cold 2× (`$1.1686`) — cleanly under the `$6.00` ceiling!
- **Phase 3 Pre-Execution Budget Estimate (`advice-35`/`advice-36`, scheduled after 09:00 KST UTC reset):** **`~$5.40`** *(cumulative est. `~$16.48 / $25.00`, `$8.52` headroom under `$25.00` total cap)*:
  - Supervisor-executed Sealed `test v2.2` (`27b / 519p`): RC cold 2× (`~$2.05`) + `BASE-v2.1` 1× (`~$1.15`) = **`~$3.20`** (counts as `1/3` sealed access)
  - 2-Family Blind A/B Judge (`RC` vs `pdf-craft 2.7.1`, no truth access): **`~$0.50`**
  - RC `0f73f03` `dev` 29-book cold 2× + `v1/test-book` refresh (`advice-36` #4): **`~$1.70`**
  - Competitor 5-tool batch (`calibre`, `docling`, `mineru`, `marker`, `pdf-craft` L4 on `pdfs` only): **`$0.00` API**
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
| `P1-0` | Prod Patch (`advice-18`) | Suppress full-page scan/image `Figure` slot + clean `invalid_file` error (`bbcd797` / deployed `d4affe8`) | `planner.rs`, `pipeline.rs`, `handlers.rs` | `182/182` tests, `0` clippy warns; live prod smoke: 100-DPI KO PNG `0` reviews, EPUBCheck `0/0`, `fake.png` → `400 invalid_file` | `$0.0012` | **DEPLOYED (`d4affe8`)** |
| `P1-1` | Privacy Patch (`advice-22` #1) | Zero-retention public-mode cache (`<job_dir>/cache`, startup+reaper purge) + bomb PNG `400 invalid_file` (`e695b71`) | `cache.rs`, `pipeline.rs`, `handlers.rs`, `server/mod.rs` | `191/191` tests, `0` clippy warns; live prod verified: 12 legacy cache files purged on startup, global cache `0`, bomb PNG `400 invalid_file` | `$0.0000` | **DEPLOYED (`e695b71`)** |
| `P1-2` | Security Patch (`advice-23` B1–B5) | Pause deadline/public disable, `dry_run`/replay admission + decode Semaphore(2) + PDF `q` stack 128, failed VLM cost ledger, visible raster warning + ink blank guard + multi-TIFF + 2-up review IDs, sanitized SSE repair reason (`5501750`) | `pipeline.rs`, `guard.rs`, `handlers.rs`, `client.rs`, `recovery.rs`, `inspect.rs`, `image_pack.rs`, `hitl.rs`, `web/app.js` | `203/203` tests (+12 B1–B5 regressions), `0` clippy warns, live prod smoke PASS (`advice-25`, 64MP 159Mi RSS, pause 403, 2p TIFF) | `$0.0000` | **DEPLOYED (`5501750`, rollback `e695b71`)** |
| `P1-3` | Security & UX Patch (`advice-24` #1–#7) | Font key 127B intern (`10.91 MiB` RSS), streaming `decode_iter` (`0.06 MiB` RSS), owned decode permit in `spawn_blocking`, post-admission PDF page count + rollback, separate `20/day` free quota, intentional vs degraded raster + 2-up dedup, `blank_skipped`/`text_layer_fallback` UI (`9a0d8d9`) | `config.rs`, `event.rs`, `review.rs`, `inspect.rs`, `book_audit.rs`, `pipeline.rs`, `guard.rs`, `handlers.rs`, `server/mod.rs`, `web/{app.js,index.html}` | `214/214` tests PASS, `0` clippy warns, `node --check` 0 errors; deployed `9a0d8d9` (font-key 85Mi OK; `pdftotext` OOM moved to `P1-4`) | `$0.0000` | **DEPLOYED (`9a0d8d9`, rollback `5501750`)** |
| `P1-4b` | Poppler OOM & Calibrated Preflight (`advice-27` + `advice-29`) | Global Poppler semaphore (`2`), Linux `RLIMIT_AS` (`768 MiB`), O(V+E) Form XObject DAG preflight calibrated on 2,897 PDFs (`100k` Do / `8,192` distinct / depth `24` / `16 MiB` Form), optional vs essential Poppler signal isolation (`b129f01`) | `preflight.rs`, `render.rs`, `inspect.rs`, `config.rs`, `cli.rs`, `pipeline.rs`, `handlers.rs`, `server/mod.rs`, `test_p1_4_poppler_dos_e2e.py` | `225/225` tests, `0` clippy; **1,453-PDF sweep 0 non-cyclic regressions**; live prod smoke PASS (`advice-30`: 3/3 attacks 400 in <0.1s, 0 restarts, 600DPI A4 & arXiv p7-9 OK under RLIMIT_AS) | `$0.0000` | **DEPLOYED (`b129f01`, rollback `9a0d8d9`)** |
| `P1-A4` | Aged KO Real Scans (`advice-23` A4) | 6 authentic 0-char KO scan pages × 3 models (`ember`/`spark`/`wonder`) × 3 DPIs (`150/200/300`) (`54/54` calls, `0` errors) | `run_a4_ko_scans.py`, `p1_a4_ko_real_scans.md` | Crisp 2007 flat (`0.31–0.52%` CER); **Aged 4p**: `ember 150→300` **`-31%` rel CER** (`5.03%→3.47%`, **SIG_LOWER**, `4-0-0`, `+$0.0002/p`!); `"illegible_scan"` flag `4/4` recall / `0/2` FP; `spark 300` tied `ember 300` (2.5× cost); `wonder 200` **`2.11%` CER** (**SIG_LOWER**) | `$0.4043` | **ADOPT for E5 (`illegible_scan → ember 300 DPI`; archival → `wonder 200 DPI`)** |
| `P1-SCAN-REV` | `advice-21` Audit | Regression check (`eb8b160` vs `d4affe8`) + 14-item visual classification on `travel_scan` p1–3 | Read-only audit (`p1_scan_review_audit.md`) | `16 -> 14` reviews (`0` P1-0 regression, `-59.6%` Tier-1 cost); `2/14` (14.3%) true fix, **`7/14` (50.0%) pure false-alarm trigger**, `5/14` (35.7%) model-arbitrable | `$0.0162` | **PRUNED in `m2/base-v2-1`** |
| `BASE-v2-LIVE` | Baseline (`d4affe8`) | Live AI baseline on `corpus/v2/dev` (24 books / 244p) + 10 Golden EPUBs (`ruler v2.1` `a806ee9c`) | `p1_base_v2_live.md`, `p1_base_v2_live_v21_gt.md`, `golden_manifest.json` | **`synthetic_exact` (16/16 ok): `91.93`**; `real_public` (`v2.1` GT, `7/8` orig ok, `1` timeout `phwr_workforce`): **`81.24`**; **`253.07` rev/100p** (`262.58` dig / `232.88` scan); 10/10 Goldens EPUBCheck PASS | `$0.4415` | **Reference v2.0** |
| `BASE-v2.1` | Integrated Baseline (`da0e54c`) | `E1+E6+P1-2` + 3 review prunes on ALL `29` dev books (`300p`), `ember-1.1` + `d1.3-ultra` (`p1_base_v2_1_live.md`, audited GT `p1_base_v2_1_live_audited_gt.md`) | `m2/base-v2-1` (`da0e54c`) | **`29/29` OK (`timeouts=0` PASS!, `phwr_workforce` fixed `190.6s`), `29/29` EPUBCheck, peak RSS `204.28 MiB`**; All dev **`87.00`** (`dev-A 88.53` / `dev-B 84.11` / `synth 90.44` / `real 82.77` / `5 real scans 85.54`); **`reviews/100p 253.07→132.67 (-47.6%)`**; caught scan absent-geom stitch bug (`Pos% 82.5→69.5%`, fixed in `E5/m2/candidate`) | `$0.6207` | **Locked Phase 1 Baseline** |
| `SPARK-v2.1` | Condition 3 Gap (`da0e54c`) | `muse-spark-1.3` + `d1.3-ultra` on `21` books (`19 dev-A` + `2 dev-B` real scans, `216p`) (`p1_spark_v2_1_deva.md`, `ember_vs_spark_paired.json`) | `model=muse-spark-1.3` (`480s` cap) | `20/21` OK (`1` timeout `phwr_workforce`), `SPARK − EMBER` **`-2.59 [-5.64, +0.21]`** (`6-4-10`, Tied), `2.53×` cost (`$1.128` vs `$0.446`), `2.33×` slower (`15.2s/p`); **`85.8%` (`115/134`) GT pages within `±1.0` pt**, `SPARK >=+5` on only `1.5%` (`2/134`); Decisions `needs_human_review` AUROC `0.77` (negative ROI on 1.5% base rate) | `$1.1283` | **REJECT global `spark` & Decisions; keep `ember` primary** |
| `WAVEB-B1` | `E2` (`--vlm-first`) | Bypass Decisions (`$0` Liquid), Wave-0 `BookContextSeed` + chunk-parallel `RollingState` on ALL `19 dev-A` (`194p`, `5d26469`) | `p1_waveb_e2_deva.md` | `19/19` OK (`0` TO, `19/19` EC); `dev-A` **`88.51`** (`ko` **`90.20`, `+2.13 [+0.60, +3.96]` SIG_HIGHER `6-3-0`**; `NES 0.926→0.942`); **`rev/100p 143.81→3.61 (-97.5%`, scan `0.00`)**; cost **`-11.4%`** (`$0.3532`), input tokens `-55.4%`, p50 `-10.4%` (`51.0s`); ALL 7 remaining degraded/rev pages traced to `detect_repetition_loop` FP | `$0.3532` | **KEEP (`--vlm-first`)** |
| `WAVEB-B2` | `E2+E4` (`--digital-fusion`) | 4 Trust-Gate fixes + Myers surgical alignment on identical `E2` cache (`19 dev-A`, `5d26469`) | `p1_waveb_e2_e4_deva.md` | `19/19` OK; `dev-A` **`89.29`** (`+0.79` vs `E2`, `synth 92.44`, `Pos% 65.5→73.3%`, `zhs_book_digital 83.08→96.08` @ `$0` E4 API cost); `applied=48 / rejected=138 / edits=123`; caught `pdftotext` mid-word Hangul space bug (`기울기를→기 울기를`) → fixing in `fusion.rs` | `$0.0680` | **KEEP (after Hangul space guard)** |
| `WAVEB-B3a` | `E2+E3(ember)` (`--book-editor same`) | Single-call Book-Level Editor DSL (`muse-ember-1.1`) + `O(N)` `NES >= 0.995` invariance on `E2` cache (`19 dev-A`) | `p1_waveb_e2_e3_ember_deva.md` | **`dev-A 89.84`** (`+1.31` vs BASE-v2.1, `10-6-3`), **`real_public 86.43` (`+3.12` vs `E2`!)**, **`ko 90.39` (`+2.32` SIG_HIGHER)**, **`TOC 0.789 (+0.100!)`**, **`HF 0.4%`**, `inv=1.0000`, **`$0.0014`/book** (`+$0.0262`); beats `E3-spark` by `+1.37` at `2.68×` lower cost; tightening `SetSeam` Neg% guard (`96.9→90.2%`) | `$0.0812` | **KEEP (`--book-editor same`)** |
| `WAVEB-B3b` | `E2+E3(spark)` (`--book-editor spark`) | Single-call Book-Level Editor DSL (`muse-spark-1.3`) on `E2` cache (`19 dev-A`) | `p1_waveb_e2_e3_spark_deva.md` | `dev-A 88.47` (`-1.37` vs `E3-ember`, `real 83.68`, `Neg% 88.2%`), `2.68×` cost (`+$0.0701`), `2.24×` slower (`31.4s` vs `14.0s`) | `$0.1245` | **REJECT (dominated by `E3-ember`)** |
| `WAVEB-B4` | `E2+E5(auto)` (`--cascade auto 15%`) | 300-DPI aged-scan retry + `<=15%` `spark` structural escalation on `E2` cache (`19 dev-A`) | `p1_waveb_e2_e5_auto_deva.md` | `dev-A 88.29` (`-0.22` vs `E2`, `0-18-1`), `+$0.0618` (`+17.5%`), `spark=16` (`phwr_workforce 78.96→74.62`), `dpi300_retries=0` | `$0.1372` | **REJECT default-on (keep opt-in)** |
| `WAVEC-AGED` | Layer B Aged Scans (`advice-32` #3) | `R4b` pixel detector (`n_unique_lum<=16`) + 15p `ember 150/300` vs `wonder 200` (`45/45` calls) | `run_wavec_aged_scans.py`, `p1_wavec_aged_scan_validation.md` | `R4b` **`99.1%` recall / `0/53` synth FP**; Layer B KO (`n=10`): `ember 300` **`fCER -58.6%` (`SIG_LOWER`), `Rec +0.138` (`SIG_HIGHER`)** @ `+$0.000032/p` 1-pass; `wonder 200` TIED (`+150%` cost) | `$0.3200` | **ADOPT `aged-scan-300` 1-pass** |
| `WAVEC-2X` | Wave C Cold 2× (`017d24d`) | Block H1 split, float seams, 3-level TOC, `R4b` 1-pass `aged-scan-300`, 4 badges across ALL `29 dev` (`2×` cold + `BASE R2`) | `p1_wavec_2x_cold_summary.md` | Row A **`91.27 ± 0.18`** (`+3.95 [+2.02, +5.91]` `SIG_HIGHER`, **`dev-B +4.63` `SIG_HIGHER`**), Row B **`92.55`**, `0` TO, `0.0` rev/100p | `$1.7477` | **Promoted to `m2/final` stabilization** |
| `GATE1-V1` | `v1/test-book` + `arXiv p7–9` (`017d24d`) | All 8 real books (`247p`) vs `pdf-craft 2.7.1` & `BASE-v2` on `eval-ruler-v2.1` + `pub_en_arxiv_0009` p7–9 | `p1_gate1_v1_testbook_and_arxiv.md` | Row A **`68.31`** vs **`pdf-craft 65.37`** (**`+2.94 [+2.04, +3.88]` `8W–0T–0L` `SIG_HIGHER`**), vs `BASE-v2 64.28` (`+4.03` `SIG_HIGHER`), `8/8` EC; `arXiv p7–9` **1-shot 3/3 `$0.0072`** (`3.57×` cheaper) | `$0.5643` | **PASS (GATE-1)** |
| `GATE1-JUDGE` | 2-Family Blind Judge (`dev-B` 10b) | Position-swapped `20` `muse-wonder-full-1.0` + `20` Gemini Helium visual blind A/B (`WAVEC Row A` vs `BASE-v2.1`) | `run_gate1_blind_judge.py`, `p1_gate1_blind_judge_devb.md` | Meta **`7W–0T–3L`** (`100%` consistent, TOC `+1.25`), Gemini **`7W–1T–2L`** (`100%` consistent, TOC `+1.30`), inter-family **ρ=`0.916` / r=`0.915`**, TOC κ=`0.756` | `$0.3282` | **PASS (GATE-1)** |
| `GATE1-LONG` | Long-Doc Stress Tier (`21/21` books) | 5 stratified live (`668p`: 31p/60p/98p scan/157p/322p) + 16 offline (`1,785p` incl. 492p NIST) | `p1_gate1_longdoc_stress.md` | **`21/21` EPUBCheck 5.4.0 `0/0/0/0`**, `0` TO (`phwr_translate 205.5s` `8.2×` faster), `0` dropped/degraded, `$0.00193/p` (`$0.50` covers `211–259p`), `157p` RSS `221.7 MiB` | `$1.2879` | **PASS (GATE-1)** |
| `M2-FINAL-2X` | **Frozen GATE-1 Candidate (`54f01c9`)** | Stabilized `E2+E3-ember+E4+R4b` (3 regressions fixed, jitter stabilized, mid-word splice healed, RSS trimmed) cold 2× ALL `29 dev` | `p1_m2_final_2x_cold_summary.md`, `p1_gate1_dossier.md` | **Row A `92.47 ± 0.26` (`+5.15 [+3.43, +6.86]` `SIG_HIGHER`, `24-1-4`)**, **`dev-B 89.25 (+4.37 SIG_HIGHER)`**, `real 88.32 (+5.51)`, `ko 91.75 (+4.91)`, Row B **`93.93`**, `0.2 rev/100p`, **`0.0%` fully-silent true defects**, **`$0.00189/p`** (`$0.113/60p`), `althusius` RSS `101.5/171.0 MiB` | `$1.1686` | **FROZEN FOR GATE-1: READY** |

---

## Helium Upper Bound (Dev-Only Teacher Reference)

| Slice | Current Baseline (`ember-1.1` low) | Best Fixed Proxy (`wonder-1.0` / `spark-1.3`) | Proxy Ladder Oracle (`C1`–`C5`) | Helium Visual Oracle (Dev-Only) | Gap Breakdown |
|---|---:|---:|---:|---:|---|
| `hard-page-bench` (`n=20`, **modern clean print only** — aged/degraded Korean scans open per A4!) | `88.10` (`$0.00191/p`) | `91.88` / `91.79` | `92.83` (`$0.00445/p`) | `~98.5` *(caught 7 OmniDocBench GT errors on `odb_zh_hant` `tbl_2`)* | On **modern clean print**: ~`7.3` pts was verbose-JSON `6144` truncation + extra `}` syntax bug; `< 1.0` pt remaining proxy gap on 19/20 pages. **Aged/degraded Korean scans (Wikisource `ws_ko_*`) being added & re-tested (`ember` vs `spark` vs `wonder`, 150/200/300 DPI) in A4!** |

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
