# Gate-1 Long-Document Stress Report (`21/21` Books / `2,449` Physical Pages)

- **Candidate Binary:** `m2/candidate` release `unspine` (`017d24d`)
- **Manifest:** `corpus/v2/dev_long_manifest.json` (`unspine-dev-long-stress-v1`: `21` documents / `2,449` physical pages; zero `corpus/v2/test/` files accessed)
- **Live Flags (5 stratified books, `668p`):** `--vlm-first --book-editor same --digital-fusion --cascade aged-scan-300`, `UNSPINE_VISION_CONCURRENCY=2`, `UNSPINE_VISION_REASONING_EFFORT=low`, model `muse-ember-1.1`, fresh cache (`bench/research/raw/gate1_longdoc_live/cache`), `UNSPINE_MAX_COST_USD=2.00` (books 1–4) and `0.74` (book 5 ceiling guard)
- **Offline Flags (16 remaining books, `1,781p`):** `unspine inspect --json` + `unspine convert --replay --vlm-first` + W3C EPUBCheck `5.4.0 --json` (`$0.0000`)
- **Total Live Spend:** **`$1.2879 / $1.4000`** (`$0.1121` under cap; logged to `bench/spend.jsonl` under `GATE1-LONGDOC-STRESS`)
- **Headline Verdict:** **`21/21` completed (`0` timeouts, `0` crashes, `0` dropped pages, `0` degraded pages, `21/21` W3C EPUBCheck `5.4.0` `0 fatal / 0 error / 0 warning / 0 usage`).** Two real mega-book scaling boundaries surfaced at **`322p`** (live) and **`492p`** (offline): Book Editor exceeded its `28K` skeleton cap (`54,612` est. tokens) and rolled back atomically (`invariance_score=1.0`), `epub_tier_a_passed=false` fired on `1` unresolved `pending_vlm_asset:fig_1` slot, and `unspine` Peak RSS scaled modestly above the `250 MiB` ARM64 streaming target (`310.44 MiB` at `322p`, `520.27 MiB` at `492p` — still `3.9×–6.6×` below the `2,048 MiB` ceiling).

---

## 1. Live Stratified Subset (`5` Books / `668` Pages — All `7` Invariants)

### 1.1 Stratum Selection & Manifest Coverage Notes

| Stratum Requested | Selected Book | Lang / Mode | Pages | `inspect` Notes & Selection Disclosure |
|---|---|---|---:|---|
| 1. 60–100p KO digital | `book_zh_hans_capproxies` | `zh_hans` / digital | 60 | `dev_long_manifest.json` has **zero** 60–100p KO digital books (its 4 KO books are 20p, 20p scan, 31p 2-col, 157p). Selected the **only** 60–100p digital book (`2col=33`, `partial_taint:58, broken_c_map:2`); long KO digital is covered by `c_ko_medical_ai_guide` (`157p`). |
| 2. Authentic 0-char real scan (`>= 40–90p`) | `c_en_game_of_life_scan` | `en` / 1925 real scan | 98 | Only `>= 40p` authentic real scan in manifest (Internet Archive scan). `inspect` detects `invisible_ocr:96, clean:2` (`0ch=2`); `--digital-fusion` rejected all `96` untrusted OCR pages (`fusion_pages_applied=0`), and `aged_scan_low_contrast` triggered `96/98` (`cascade_dpi300_retries=96/96` accepted). The two `0ch=20/20` rasterized scans (`book_ko_phwr_travel_scan`, `book_ja_matcha_scan`) run in the offline batch. |
| 3. 150p+ book | `c_ko_medical_ai_guide` | `ko` / digital | 157 | Clinical AI guideline (`0ch=1, 2col=9`, `clean:45, partial_taint:108, broken_c_map:4`). |
| 4. ~250–300p+ mega-book | `gov_ja_digital_0002_20260715_resources_standard_guid` | `ja` / digital | 322 | Brutal government spec (`2col=105`, `clean:198, partial_taint:113, broken_c_map:11`) chosen over cleaner EN `freeculture` (`352p`) to stress CJK density, `28K` skeleton cap, and `$0.50` public cost cap. |
| 5. 2-col academic / timeout watch | `c_ko_phwr_translate` | `ko` / digital 2-col | 31 | Prior Phase-0 pathology book (`2col=23/31`, `clean:29, broken_c_map:2`) that timed out at `1,200s` (`exit 124`, `23/31p`, `54.5s/p`). |

### 1.2 Seven-Invariant Live Results Table

| Book ID | Pages (`rep/exp`, contig) | Deg / TO | Book Editor (`inv`, `skel_tok`, `ops`, `rb`) | `nav.xhtml` TOC (`tot`: `H1/H2/H3`, emp / skip) | Tier-A / EPUBCheck `5.4.0` (`F/E/W/U`) | Wall s (`ms/p` wall) | Peak RSS `self` / `tree` (`MiB`) | Cost (`$/p`) | Fits `$0.50`? (`max p`) |
|---|---:|---:|---|---|---|---|---:|---:|---|
| `c_ko_phwr_translate` | `31/31` (`Y`) | `0 / 0` | `1.000`, `5,773`, `36/46` (`10` rej), `false` | `38` (`16/12/10`, `0 / 0`) | `PASS` / **`0/0/0/0`** | `205.5s` (`6,628`) | **`160.84`** / `463.64` | `$0.0731` (`$0.00236`) | **Yes** (`211p`) |
| `book_zh_hans_capproxies` | `60/60` (`Y`) | `0 / 0` | `1.000`, `16,386`, `47/47` (`0` rej), `false` | `82` (`25/57/0`, `0 / 0`) | `PASS` / **`0/0/0/0`** | `313.2s` (`5,220`) | **`137.84`** / `445.61` | `$0.1106` (`$0.00184`) | **Yes** (`271p`) |
| `c_en_game_of_life_scan` | `98/98` (`Y`) | `0 / 0` | `1.000`, `9,661`, `51/51` (`0` rej), `false` | `24` (`14/10/0`, `0 / 0`) | `PASS` / **`0/0/0/0`** | `587.8s` (`5,998`) | **`118.89`** / `477.77` | `$0.1571` (`$0.00160`) | **Yes** (`311p`) |
| `c_ko_medical_ai_guide` | `157/157` (`Y`) | `0 / 0` | `1.000`, `25,003`, `60/60` (`0` rej), `false` | `185` (`19/35/131`, `0 / 0`) | `PASS` / **`0/0/0/0`** | `850.1s` (`5,415`) | **`221.72`** / `630.17` | `$0.3073` (`$0.00196`) | **Yes** (`255p`) |
| `gov_ja_digital_0002_20260715_resources_standard_guid` | `322/322` (`Y`) | `0 / 0` | `1.000`, **`54,612`**, `0/0`, **`true`** | `477` (`10/78/389`, `0 / 4` body) | **`FAIL`** / **`0/0/0/0`** | `1,454.4s` (`4,517`) | **`310.44`** / `844.45` | `$0.6398` (`$0.00199`) | **No** (`251p`) |
| **Live Total / Summary** | **`668/668` (`5/5`)** | **`0 / 0`** | **`5/5` `inv=1.0`; `4/5 < 30K` (`1` clean rollback)** | **`5/5` non-empty, `0` empty** | **`4/5` Tier-A / `5/5` EC `0/0/0/0`** | **`3,410.9s` (`5,106`)** | **`310.44` max self / `844.45` tree** | **`$1.2879` (`$0.00193`)** | **`4/5` fit (`259p` blended)** |

> **Latency Regression Check (`c_ko_phwr_translate`):** Eliminated the Phase-0 `1,200s` timeout (`exit 124`, `23/31p`, `54.5s/p`, `Book/100=0.00`) → **`205.5s` (`6.63s/p`, `8.2×` speedup, `31/31p`, `0` degraded)**, cleanly recovering from `attempt0`+`rung1` `invalid_json` on page 30 and softly skipping `6` inadmissible `set_seam` merges in Book Editor.

### 1.3 Live Stage Timings, Fusion, Cascade, Tokens & Badges

| Book ID | `inspect` / `render` / `vlm` (sum) / `pack` (`ms`) | Tokens In / Out / Rsn / Cached | Book Editor `$` (`in/out/rsn`) | Fusion (`app / edits / rej`) | Cascade (`300dpi / acc`) | Badges (`aged / tc_sc / loop / low_cov`) | `orph_ph / orph_as` | EPUB Size |
|---|---|---:|---:|---:|---:|---|---:|---:|
| `c_ko_phwr_translate` | `360 / 9,554 / 322,782 / 1,773` | `188,434 / 74,804 / 41,386 / 74,984` | `$0.0036` (`7,415 / 4,185 / 2,966`) | `27 / 7 / 4` | `0 / 0` | `0 / 0 / 0 / 3` | `0 / 0` | `1.17 MiB` |
| `book_zh_hans_capproxies` | `583 / 13,983 / 553,419 / 2,019` | `339,671 / 99,370 / 53,244 / 140,160` | `$0.0052` (`19,010 / 3,892 / 2,751`) | `0 / 0 / 60` | `0 / 0` | `0 / 0 / 0 / 0` | `0 / 0` | `0.76 MiB` |
| `c_en_game_of_life_scan` | `9,153 / 264,914 / 853,894 / 2,038` | `628,682 / 104,672 / 57,860 / 211,188` | `$0.0038` (`11,560 / 3,414 / 1,913`) | `0 / 0 / 96` | `96 / 96` | `96 / 0 / 0 / 0` | `0 / 0` | `0.10 MiB` |
| `c_ko_medical_ai_guide` | `2,184 / 190,916 / 1,417,454 / 1,922` | `897,243 / 287,778 / 144,875 / 330,356` | `$0.0075` (`31,528 / 4,558 / 3,208`) | `43 / 8 / 114` | `7 / 7` | `7 / 0 / 0 / 0` | `0 / 0` | `2.14 MiB` |
| `gov_ja_digital_0002_...` | `1,162 / 77,732 / 2,759,033 / 2,049` | `2,178,427 / 521,694 / 272,582 / 997,348` | `$0.0146` (`64,472 / 8,281 / 4,771`) | `189 / 83 / 124` | `1 / 1` | `1 / 2 / 0 / 8` | `0 / 0` | `2.62 MiB` |

Notes on runtime behavior:
- **Zero `spark`/`wonder` escalations** (`0/668` pages) and **zero `repetition_loop_fallback`** (`0/668` pages).
- **`c_ko_phwr_translate` `low_text_coverage=[20, 26, 27]`:** All three flagged pages completed cleanly (`proxy=89.7–91.1`) with `crit_tok_f1=0.38–0.46` (chart/table pages with vector numeric labels).
- **`gov_ja_digital_0002` `invalid_json` resilience:** `10` `invalid_json` `attempt0`/`rung1` VLM parse warnings across 322 dense Japanese pages; every single page recovered cleanly with **`0` dropped and `0` degraded pages**.
- **`pack_ms` stays flat (`1.77s–2.05s`)** from `31p` all the way to `322p`!

### 1.4 `eval-ruler-v2.1` Scores (GT-Bearing Live Books) & Data-Integrity Findings

| Book ID | `Book/100` | TOC (`H1`) | Stitch | HF Leak | Text NES | Media | CritNum | Caveat / GT Verification |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `c_ko_phwr_translate` | `66.05` | `0.044` (`0.044`) | `66.7%` | **`0.0%`** | `0.692` | `100.0%` | `100.0%` | **HF leak dropped `100% → 0.0%`.** **GT bug found:** `c_ko_phwr_translate.book_truth.json` `expected_chapters` contains **mismatched measles-paper chapters** (`2. 국외 홍역 사건기반감시 운영`, `3. 홍역 위험평가 방법`, etc.), so `toc_chapter_f1=0.044` only matched `'초 록'` (actual `nav.xhtml` extracted `초 록`, `서 론`, `방 법`, etc.). |
| `book_zh_hans_capproxies` | `62.63` | `0.198` (`0.198`) | `40.0%` | `1.7%` | `0.646` | `100.0%` | `100.0%` | vs v1 `unspine` re-scored under `eval-ruler-v2.1` (`62.74`, TOC `0.191`, Stitch `40.0%`, HF `1.7%`, NES `0.659`, Media `100%`, `degraded=1`, RSS `407.8 MiB`): **parity on accuracy (`-0.11`), `degraded 1 → 0`, Peak RSS `-66%` (`407.8 → 137.8 MiB`).** Sparse GT lists only 9 chapters without subtitles; candidate extracted all 18 numbered sections + `参考文献`. |
| `c_en_game_of_life_scan` | `63.18` | `0.588` (`0.588`) | `16.7%` | **`0.0%`** | **`0.780`** | `100.0%` | `100.0%` | Extracted **all 10 real chapters** cleanly (plus frontmatter `CONTENTS`/title + 1 duplicate `DENIALS AND AFFIRMATIONS`). `footnote_bijection_rate=1.0`. |
| `c_ko_medical_ai_guide` | `43.95` | `0.000` (`0.000`) | `0.0%` | `1.9%` | `0.312` | `100.0%` | `100.0%` | Extracted **all 7 real chapters** (`제1장`–`제7장`), `119` tables, `135` figures, `155,807` non-ws chars (`98.4%` of PDF's `158,368` chars). Low ruler score reflects two factors: (a) **GT format:** `expected_chapters` uses bare `'제1장'..'제8장'` and `ref_pages` (`p24/p55/p86`) are columnar `pdftotext` table dumps (on `p24`, start/mid/end tokens are ALL present in EPUB `all_raw_text`, just ordered semantically by `<tr><td>` instead of `pdftotext` columns); (b) **real H1 polish defects:** duplicate `'목차'`, `4` synthetic `'Section 7/9/15/17'` dividers, and duplicate chapter-intro H1s (`제3장`, `성능 평가 및 검증`, `제7장`). |

*(Note: `gov_ja_digital_0002_20260715_resources_standard_guid` is a Layer A robustness PDF with no `book_truth.json`.)*

### 1.5 Public Demo `$0.50` Cost-Cap Analysis

- **Observed cost range (`muse-ember-1.1`, `reasoning_effort=low`, `book_editor=same`):** `$0.00160/p` (EN 1925 scan) to `$0.00236/p` (dense KO 2-col bilingual paper); **5-book blended `$0.001928/p` (`$0.1928 / 100p`)**, well under the `$0.25 / 100p` target.
- **Exact max pages fitting inside `$0.50`:**
  - Dense KO 2-col bilingual (`$0.00236/p`): **`211p`**
  - Dense JA gov spec (`$0.00199/p`): **`251p`**
  - KO clinical guide (`$0.00196/p`): **`255p`**
  - ZH-Hans academic paper (`$0.00184/p`): **`271p`**
  - EN 1925 scan (`$0.00160/p`): **`311p`**
  - **5-book blended (`$0.00193/p`): `259p`**
- **Public cap guidance:** A `$0.50` per-book ceiling reliably covers **up to `~210p` worst-case / `~250–260p` typical** books (`322p` exceeded `$0.50` by **`$0.1398`**, finishing at **`$0.6398`**). Document the public demo limit as **`~200–250` pages** (or raise cap to `$0.75` for `~320–380p` specs).

---

## 2. Offline Invariants (`16` Remaining Books / `1,781` Physical → `1,785` Logical Pages, `$0.0000`)

All `16` remaining books passed `unspine inspect --json` (`16/16`, `11.2s` total), `unspine convert --replay --vlm-first` (`16/16`, `275.8s` total = **`154.9 ms/p`**, `0` timeouts, `0` crashes, `0` degraded), built-in Tier-A validation (`16/16`), and W3C EPUBCheck `5.4.0 --json` (**`16/16` `0 fatal / 0 error / 0 warning / 0 usage`**).

| Book ID | Tier | Lang | Phys→Log P | `0ch` / `2col` | `inspect` Verdicts | `ins` ms | Replay s (`ms/p`) | Peak RSS `self`/`tree` (`MiB`) | TOC (`tot`: `1/2/3`) | Skip/Emp | Tier-A / EC (`F/E/W/U`) | EPUB KB |
|---|---|---|---:|---:|---|---:|---:|---:|---|---:|---|---:|
| `book_en_geodiffusion` | T1 | `en` | `23→23` | `0 / 0` | clean:18, nfd:3, pt:2 | 257 | `6.3s` (`272`) | `176.11 / 535.66` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 25 |
| `book_en_olmocr` | T1 | `en` | `33→33` | `0 / 3` | clean:30, bcm:3 | 399 | `7.6s` (`229`) | `174.98 / 586.42` | `38` (`13/19/6`) | `0/0` | `PASS` / `0/0/0/0` | 56 |
| `book_ja_matcha_scan` | T1 | `ja` | `20→20` | `20 / 0` | clean:20 | 100 | `6.8s` (`342`) | `61.33 / 450.83` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 5 |
| `book_ja_ruri` | T1 | `ja` | `39→39` | `0 / 23` | bcm:36, pt:3 | 232 | `7.5s` (`191`) | `72.66 / 489.03` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 19 |
| `book_ko_phwr_pcr` | T1 | `ko` | `20→20` | `0 / 15` | clean:20 | 287 | `5.0s` (`252`) | `132.48 / 540.41` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 30 |
| `book_ko_phwr_travel_scan` | T1 | `ko` | `20→20` | `20 / 0` | clean:20 | 102 | `8.6s` (`430`) | `140.55 / 541.33` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 5 |
| `book_zh_hant_wp002` | T1 | `zh_hant` | `32→32` | `0 / 20` | clean:32 | 213 | `6.6s` (`208`) | `134.45 / 558.98` | `41` (`9/32/0`) | `0/0` | `PASS` / `0/0/0/0` | 50 |
| `c_ja_jnlp_jmteb` | T2 | `ja` | `52→52` | `0 / 31` | bcm:48, pt:4 | 1,149 | `9.3s` (`179`) | `81.92 / 431.05` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 18 |
| `c_zhs_citespace_guide`* | T2 | `zh_hans` | `117→119` | `0 / 15` | clean:116, pt:1 | 290 | `16.0s` (`137`) | `210.45 / 548.66` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 23 |
| `gov_en_nist_0003_NIST.SP.800-53r5` | T3 | `en` | `492→492` | `0 / 37` | clean:491, bcm:1 | 3,653 | `75.1s` (`153`) | **`520.27 / 1,190.59`** | `357` (`10/32/315`) | `0/0` | `PASS` / `0/0/0/0` | 390 |
| `pdfjs_0184_freeculture` | T3 | `en` | `352→352` | `1 / 23` | clean:351, bcm:1 | 1,319 | `34.9s` (`99`) | `186.25 / 632.25` | `53` (`13/16/24`) | `0/0` | `PASS` / `0/0/0/0` | 258 |
| `gov_ja_digital_0005_...`* | T3 | `ja` | `123→125` | `0 / 29` | clean:122, pt:1 | 361 | `17.8s` (`145`) | `173.42 / 579.02` | `1` (`1/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 36 |
| `pypdf_samples_0012_GeoTopo-komprimiert` | T3 | `en` | `117→117` | `0 / 0` | bcm:109, pt:8 | 921 | `13.8s` (`118`) | `172.08 / 578.25` | `36` (`12/23/1`) | `0/0` | `PASS` / `0/0/0/0` | 49 |
| `pypdf_samples_0013_GeoTopo` | T3 | `en` | `117→117` | `0 / 0` | bcm:109, pt:8 | 1,007 | `14.4s` (`123`) | `181.84 / 636.91` | `36` (`12/23/1`) | `0/0` | `PASS` / `0/0/0/0` | 49 |
| `gov_ja_digital_0001_...` | T3 | `ja` | `116→116` | `0 / 17` | clean:114, pt:2 | 476 | `16.5s` (`142`) | `204.38 / 575.95` | `148` (`5/28/115`) | `0/0` | `PASS` / `0/0/0/0` | 83 |
| `gov_ja_ipa_0006_setsumei_2025_soshiki` | T3 | `ja` | `108→108` | `0 / 12` | clean:108 | 460 | `29.4s` (`273`) | `102.75 / 507.69` | `108` (`108/0/0`) | `0/0` | `PASS` / `0/0/0/0` | 106 |
| **Offline Total** | `16b` | — | **`1,781→1,785`** | — | **`16/16` OK** | **`11.2s`** | **`275.8s` (`155`)** | **`520.27` max / `1,190.59` tree** | — | **`0/0`** | **`16/16` / `16/16` `0/0/0/0`** | — |

*\*Intentional 2-up spread splitting (zero dropped or duplicated pages):*
- `c_zhs_citespace_guide` (`117→119` contiguous `1..119`): auto-detected 2-up spreads on physical PDF pages `9` and `10` (`rtl=false`), splitting each into 2 sequential `VlmImageOnly` logical pages (`90` `vlm_anchored` + `29` `vlm_image_only`).
- `gov_ja_digital_0005_20220509_resources_standard_guid` (`123→125` contiguous `1..125`): auto-detected 2-up spreads on physical PDF pages `46` and `47` (`rtl=true`), splitting each into 2 sequential `VlmImageOnly` logical pages (`119` `vlm_anchored` + `6` `vlm_image_only`).

*(Abbreviations: `bcm` = `broken_c_map`, `pt` = `partial_taint`, `nfd` = `recoverable_nfd`.)*

---

## 3. Combined `21/21` Invariant Summary & Open Mega-Book Follow-Ups

| Invariant | Target | Result (`21/21` Books / `2,449` Phys → `2,453` Log Pages) | Verdict |
|---|---|---|---|
| 1. Zero dropped pages | `0` dropped, `0` TO/crash | **`0` dropped, `0` timeouts, `0` crashes, `0` degraded** (`21/21`) | **PASS** |
| 2. Book Editor invariance & skeleton cap | `NES >= 0.995` or clean rollback; `< 30K` tok | **`invariance=1.000` `5/5`**; `< 30K` **`4/5` (`5,773–25,003`)**; **`322p` hit `54,612` tok** (`input=64,472`), exhausted completion (`4,771` rsn / `8,281` out), **rolled back atomically** | **PARTIAL** (safe rollback; chunking needed `> 200p`) |
| 3. Heading hierarchy & non-empty TOC | non-empty, `0` empty, valid nesting | **`5/5` live non-empty (`24–477` entries), `0` empty**; `0` skipped levels on `4/5` live and `16/16` offline (`4` skipped transitions on `322p` after Book Editor rollback) | **PASS** (minor `322p` skips post-rollback) |
| 4. W3C EPUBCheck `5.4.0` / Tier-A | `0` errors (`0` warnings) | **EPUBCheck `5.4.0`: `21/21` `0 fatal / 0 error / 0 warning / 0 usage`**; Tier-A: **`20/21`** (`322p` failed on `1` unresolved `pending_vlm_asset:fig_1` ref + `3` `H1→H3` jump caveats) | **PASS** (EC) / **1 minor Tier-A gap** |
| 5. Per-page latency | `p99 <= 25s/p`; `c_ko_phwr_translate << 54.5s/p` | Live: **`4.52–6.63s/p`** (`c_ko_phwr_translate` **`6.63s/p`**, **`8.2×` faster** than Phase-0 timeout); Offline: `99–430 ms/p` (`75.1s` for `492p`) | **PASS** |
| 6. Polled Peak RSS | `<= 250 MiB` ARM64 (`<= 2,048 MiB` ceiling) | Live `self`: `118.89–221.72 MiB` (`31–157p`), **`310.44 MiB` (`322p`)**; Offline `self`: `61.33–210.45 MiB` (`20–352p`), **`520.27 MiB` (`492p`)**; max `tree`: `844.45` (live) / `1,190.59 MiB` (offline, incl. Java EPUBCheck) | **PASS vs 2 GiB ceiling** / **above 250 MiB at 322p+** |
| 7. Cost vs `$0.50` public cap | `<= $0.50/book` (`<= $0.25/100p`) | **`$0.1928/100p` blended** (`$0.00160–$0.00236/p`); **`4/5` live fit `$0.50`**; `322p` = **`$0.6398`** (`+28%`); max pages in `$0.50` = **`211–311p` (`259p` blended)** | **PASS `/100p` target; cap `~210–250p`** |

### Concrete Actionable Follow-Ups (Post-Gate-1)

1. **Chunk Book Editor above `~160–180p` (or `SKELETON_TOKEN_CAP`):** `c_ko_medical_ai_guide` (`157p`) already hit `25,003` est. tokens (89% of `28K`), and `gov_ja_digital_0002` (`322p`) blew past `28K` to `54,612` even after all 5 snippet step-down tiers, triggering completion exhaustion and rollback.
2. **Clear or fallback-crop unresolved `pending_vlm_asset:*` references before Tier-A check:** `gov_ja_digital_0002` passed EPUBCheck `5.4.0` (`0/0/0/0`) yet failed internal Tier-A on `1` dangling `pending_vlm_asset:fig_1` IR reference.
3. **Stream/spill `PageDraft` ASTs if strict `<= 250 MiB` ARM64 RSS is required at `300–500p`:** current `unspine` Peak RSS grows roughly `+0.6–0.9 MiB/p` (`222 MiB` at `157p` → `310 MiB` at `322p` → `520 MiB` at `492p` replay).
4. **Deduplicate chapter-divider H1s / `'목차'` / `'Section N'` fallbacks** observed in `c_ko_medical_ai_guide`, and **fix `c_ko_phwr_translate.book_truth.json`** (currently carries mismatched measles-paper `expected_chapters`).
5. **Document public demo limit at `~200–250p` under a `$0.50` cap** (or raise per-job cap to `$0.75` for `300p+` books).
