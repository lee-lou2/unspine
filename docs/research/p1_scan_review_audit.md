# P1-SCAN-REVIEW-AUDIT: 3-Page Scanned PDF Review Audit (`advice-21`)

- **Date**: 2026-12-20
- **Document**: `corpus/v1/test-book/book_ko_phwr_travel_scan.pdf` pages 1–3 (printed pp. 1411–1413, PHWR Korean 2-column academic scan; `anchor_trust=none`, `signals.spans=[]`)
- **Mode**: Local `unspine serve` with `UNSPINE_HITL_MODE=ask_on_uncertain`, `preset=balanced`, `vision=muse-ember-1.1` (`reasoning_effort=low`), `decisions=d1.3-ultra`, shared `UNSPINE_CACHE_DIR`
- **Commits compared**: Pre-P1-0 `eb8b160` vs Post-P1-0 `d4affe8` (binary built from P1-0 `bbcd797` / `f4b357a`; `bbcd797..d4affe8` did not modify `unspine-ai`, `unspine-app`, or `unspine-verify`)
- **Total Spend**: **$0.016248** (`$0.007619` post-P1-0 + `$0.008629` pre-P1-0; cap `$0.05`)

> **Executive Summary**
> 1. **No P1-0 regression — P1-0 improved the result.** Review count dropped **16 → 14 (−12.5%)** by eliminating all 3 full-page scan `Figure` slots (`p0001_fig_01`, `p0002_fig_01`, `p0003_fig_01`), their 3 `unverified_discards` sub-violations, and all 3 `crop_includes_body_or_caption` false-alarm reviews, cutting Tier 1 verification spend **−59.6%** (`$0.001214 → $0.000491`).
> 2. **Live production triggers are overwhelmingly noisy**: on `d4affe8` (14 reviews, matching live prod exactly), **Precision = 2/14 (14.3%)**, **Strict False-Alarm Rate = 7/14 (50.0%)**, and **Unnecessary-Human-Interruption Rate (`FALSE_ALARM + MODEL_ARBITRABLE`) = 12/14 (85.7%)**. Pages 2 and 3 have **zero** substantive EPUB defects yet generated **9 of the 14 reviews (64.3%)**, including **2 Critical** blocks.
> 3. **Fix deterministic trigger bugs and Tier 1 fan-out BEFORE building E5 model arbitration**: four targeted code fixes eliminate all 7 false alarms immediately (and make the remaining 5 cleanly routable to `spark-1.3`).

---

## 1. Regression Check: Pre-P1-0 (`eb8b160`) vs Post-P1-0 (`d4affe8` / `bbcd797`)

Both runs reached `waiting_review` (`3/3` pages). Sharing `UNSPINE_CACHE_DIR` populated 9 entries on post-P1-0 and grew to 21 on pre-P1-0 because P1-0 removed the 3 full-page scan `Figure` slots from the planner output, which changed the transcription prompt slot list and therefore the content-addressed VLM cache keys.

| Metric | Pre-P1-0 (`eb8b160`) | Post-P1-0 (`d4affe8`) | Delta |
| --- | ---: | ---: | ---: |
| Total Pending Reviews | **16** | **14** | **−2 (−12.5%)** |
| Severity (`Critical` / `Warn` / `Info`) | 4 / 12 / 0 | 4 / 10 / 0 | −2 Warn |
| By Page (p.1 / p.2 / p.3) | 6 / 5 / 5 | 5 / 5 / 4 | −1 p.1, −1 p.3 |
| `structure_proxy_score` | 71.53 | 73.33 | +1.80 |
| Full-page scan `Figure` slots (`assets/`) | 3 (all discarded) | **0** | **−3** |
| `planning_usd` (`d1.3-ultra`) | $0.000499 | $0.000500 | +$0.000001 |
| `transcription_usd` (`muse-ember-1.1`) | $0.006917 | $0.006628 | −$0.000288 |
| `verification_usd` (`d1.3-ultra`) | $0.001214 | **$0.000491** | **−59.6%** |
| Total Cost (USD) | $0.008629 | **$0.007619** | −11.7% |

### Review Breakdown by `auto_rule_key`

| `auto_rule_key` | Tier | Pre-P1-0 (`eb8b160`) | Post-P1-0 (`d4affe8`) | Notes |
| --- | ---: | ---: | ---: | --- |
| `tier0:slot_violation` | 0 | 3 (3 Crit) | 3 (3 Crit) | Pre also had `unverified_discards=["p000N_fig_01"]` on all 3 pages; Post removed all 3 |
| `tier0:footnote_mismatch` | 0 | 1 (1 Warn) | 1 (1 Warn) | Page 1 orphan `*` footnote |
| `figure_crop:caption_leak_warn` | 1 | **3 (3 Warn)** | **0** | Eliminated by P1-0 full-page scan Figure suppression |
| `tier1:incomplete_transcription` | 1 | 3 (1 Crit, 2 Warn) | 3 (1 Crit, 2 Warn) | Page 2 Critical (`p_complete=0.395 → 0.359`) |
| `tier1:reading_order` | 1 | 3 (3 Warn) | 3 (3 Warn) | 2-column Korean academic layout |
| `tier1:overall_fidelity` | 1 | 3 (3 Warn) | 3 (3 Warn) | Mislabeled `kind=low_conf_cjk` |
| `tier1:needs_human_review` | 1 | 0 | 1 (1 Warn) | Page 2 `p_review`: `0.440` (Pre) → `0.512` (Post), crossing `0.45` threshold |
| **Total** | | **16** | **14** | **−2 net (−3 P1-0 figure reviews, +1 stochastic p.2 `p_review`)** |

**Why did pre-P1-0 not emit `<figure>` tags in `ch-001.xhtml`?** The VLM marked all three full-page scan slots (`p0001_fig_01`, `p0002_fig_01`, `p0003_fig_01`) as `"status": "discard"` (`discard_reason: "logo"` on p.3, etc.), after the server had already cropped them to `assets/` and paid `$0.000717` for three `tier1_crop_halo` calls. P1-0 cleanly fixed this root waste.

**Verdict**: P1-0 (`bbcd797` / `f4b357a`) caused **zero regressions** and strictly reduced both review noise and Tier 1 verification cost.

---

## 2. Visual Ground-Truth Output Audit (Post-P1-0 `d4affe8`)

Rendered source pages (150 DPI PNGs) were inspected side-by-side against `OEBPS/text/ch-001.xhtml` (every heading, paragraph, number, citation, italic span, and footnote):

- **Page 1 (printed p.1411)** — title, affiliation, `초록` (`목적/방법/결과/결론/주요 검색어`), and 2-column `서론` text are **100% accurate** (two negligible cosmetic artifacts: ORCID icon rendered as `iD` in `오홍상<sup>1,2,*</sup> iD`, and one extra space in `있다 [5]`).
  - **One real content/structure defect**: At page bottom, the image has two distinct lines:
    1. `Received August 11, 2025  Revised August 22, 2025  Accepted August 25, 2025`
    2. `*Corresponding author: 오홍상, Tel: +82-2-870-3240, E-mail: elvis5@snu.ac.kr`
    The EPUB emitted `<aside id="fn-p0001_fn_bottom"><span>*</span> <strong>Received</strong> August 11, 2025 <strong>Revised</strong> August 22, 2025 <strong>Accepted</strong> August 25, 2025</aside>` with **no `<a epub:type="noteref">`** linking `오홍상<sup>1,2,*</sup>`, and **dropped** `*Corresponding author: 오홍상, Tel: +82-2-870-3240, E-mail: elvis5@snu.ac.kr` into `dropped_elements` (`running_footer`).
- **Page 2 (printed p.1412)** — **100% accurate text and reading order.** Crisp clean scan (not damaged). Boxed `핵심요약` (`①`, `②`, `③`), `서론` continuation (`아, 뎅기열...`), right-column prose, `해외 유입 감염병과 공중보건 위협`, and all numbers (`2024년`, `606건`, `54건`, `196건`, `23건`, `10건`, `3건`, `[6]–[8]`) match verbatim (`surveil-lance` de-hyphenated cleanly; one minor space `2025년 부터`).
  - *Note*: `Block::plain_text()` (`crates/unspine-core/src/ir.rs:325-329`) omits `Callout.title` (`"핵심요약"`), even though `<p class="callout-title">핵심요약</p>` **is** present in the EPUB XHTML. This causes `summary_json.text_excerpt` sent to Tier 1 `d1.3-ultra` to miss `"핵심요약"`.
- **Page 3 (printed p.1413)** — **100% accurate text and reading order.** Crisp clean 2-column scan with zero boxes/figures/footnotes. First paragraph (`를 방문한 여행자의 경우...`) stitched cleanly onto page 2's trailing paragraph (`...유행하는 국가`), leaving one cross-page join space (`국가 를`). Italicized `extended-spectrum beta-lactamase-producing Escherichia coli` and `TEM, CTX-M, SHV`, `β-lactam`, `76.5%`, `1995년`, `60개`, `[7]`, `[9]–[16]` all match verbatim.
- **Extra Tier 1 check (suppressed by `AskOnUncertain`)**: Page 1 `header_footer_leaked` returned `p_leaked=0.266` (`score=0.734 < 0.80`), which `hitl.rs:785-790` downgrades to `Info` when `score >= 0.50`, so it did not emit a review card. (Good — no header/footer actually leaked into Page 1 prose.)
- **Input length check**: Pre-stitch VLM plain-text lengths were `1,287` (p.1), `1,944` (p.2), and `2,126` (p.3) chars — all well under `SUMMARY_TEXT_MAX_CHARS = 4_000` (`tier1.rs:10`). Truncation did **not** cause the low `transcription_complete` scores.

---

## 3. Item-by-Item Classification of All 14 Post-P1-0 Review Items

Classification rubric:
- `TRUE_ERROR_NEEDS_FIX`: EPUB output has a genuine defect requiring correction.
- `FALSE_ALARM_BAD_TRIGGER`: EPUB output is already accurate/acceptable (or item is strictly redundant / mis-triggered by a code bug).
- `MODEL_ARBITRABLE`: Genuine layout/confidence uncertainty from `d1.3-ultra` that a 2nd/stronger vision model (`spark-1.3`) can resolve automatically without interrupting a human.

| # | Review ID | P | Sev | Kind | Rule Key / Check | Score / Thr | Raw Evidence | Class | Rationale & Exact Trigger Site |
| ---: | --- | - | --- | --- | --- | --- | --- | --- | --- |
| 01 | `rev_p0001_01_t0` | 1 | `critical` | `tier0_mismatch` | `tier0:slot_violation` / `slot_accounting_bijection` | `0.333 / 1.00` | `unverified_dropped_elements=["running_header(리뷰와 전망 eISSN 2586-…)", "running_footer(*Corresponding aut…)"]` | **`TRUE_ERROR_NEEDS_FIX`** *(mixed; got lucky)* | `running_header` (`eISSN`/`DOI`) is a **false alarm** (`has_financial_or_multi_numeric_tokens` counts digits in eISSN/DOI). However, `running_footer` genuinely swallowed `*Corresponding author: 오홍상, Tel: +82-2-870-3240, E-mail: elvis5@snu.ac.kr`. Badly labeled `"Figure/table slot invariant failed"` with `recommended_action=crop_override`. Trigger: `tier0.rs:399-415, 879-896`, `hitl.rs:612`. |
| 02 | `rev_p0002_01_t0` | 2 | `critical` | `tier0_mismatch` | `tier0:slot_violation` / `slot_accounting_bijection` | `0.667 / 1.00` | `unverified_dropped_elements=["running_footer(www.phwr.org Vol 1…)"]` | **`FALSE_ALARM_BAD_TRIGGER`** | Dropped text is literally `www.phwr.org Vol 18, No 38, 2025` (legitimate journal running footer; `bbox=null` from VLM). `Vol 18, No 38, 2025` has 3 digits so `has_financial_or_multi_numeric_tokens()` blocks `tolerated_rot_or_empty` on `signals.spans.is_empty()`. Trigger: `tier0.rs:399-415, 879-896`, `hitl.rs:612`. |
| 03 | `rev_p0002_02_scan` | 2 | `critical` | `damaged_scan` | `tier1:incomplete_transcription` / `transcription_complete` | `0.359 / 0.85` | `p_complete=0.359` (raw `review_reason`: `reading_order_ambiguous=0.741`, `missing_or_garbled_text=0.072`) | **`FALSE_ALARM_BAD_TRIGGER`** | Crisp clean scan; **100%** of visible body text is faithfully emitted in the EPUB. `d1.3-ultra` fired a Critical `damaged_scan` (`< 0.50`) even though `missing_or_garbled_text` was only `0.072`. Compounded by `ir.rs:325-329` dropping `Callout.title` (`"핵심요약"`) from `summary.text_excerpt`. Trigger: `ir.rs:325-329`, `tier1.rs:105-111`, `hitl.rs:741-761`. |
| 04 | `rev_p0003_01_t0` | 3 | `critical` | `tier0_mismatch` | `tier0:slot_violation` / `slot_accounting_bijection` | `0.667 / 1.00` | `unverified_dropped_elements=["running_footer(www.phwr.org Vol 1…)"]` | **`FALSE_ALARM_BAD_TRIGGER`** | Identical bug to #02: legitimate journal running footer `www.phwr.org Vol 18, No 38, 2025` wrongly treated as financial/multi-numeric laundering on a scanned page (`bbox=null`, `spans=[]`). Trigger: `tier0.rs:399-415, 879-896`, `hitl.rs:612`. |
| 05 | `rev_p0001_02_t0` | 1 | `warn` | `tier0_mismatch` | `tier0:footnote_mismatch` / `footnote_bijection` | `0.000 / 1.00` | `orphan_defs=["p0001_fn_bottom"]` | **`TRUE_ERROR_NEEDS_FIX`** | Real defect: `<aside id="fn-p0001_fn_bottom">` carries `<span>*</span> Received August 11, 2025...` with no `noteref` on `오홍상<sup>1,2,*</sup>`, while the real `*Corresponding author` text was dropped into `running_footer`. **Keep this trigger** (`tier0.rs:983, 1029`, `hitl.rs:700`). |
| 06 | `rev_p0001_03_scan` | 1 | `warn` | `damaged_scan` | `tier1:incomplete_transcription` / `transcription_complete` | `0.682 / 0.85` | `p_complete=0.682` (`reading_order_ambiguous=0.542`, `none=0.253`, `missing_or_garbled_text=0.139`) | **`MODEL_ARBITRABLE`** | Main body text is 100% intact; only `*Corresponding author` was dropped (already flagged by #01/#05). Clean scan mislabeled `damaged_scan`. `spark-1.3` can verify completeness & check dropped footer metadata automatically. Trigger: `tier1.rs:105-111`, `hitl.rs:741-761`. |
| 07 | `rev_p0001_04_ord` | 1 | `warn` | `reading_order` | `tier1:reading_order` / `reading_order_correct` | `0.721 / 0.85` | `p_order_ok=0.721` (`reading_order_ambiguous=0.542`) | **`MODEL_ARBITRABLE`** | Reading order is **100% correct** (Title → Author → Affiliation → Abstract → `서론` col 1 → col 2). `d1.3-ultra` low-confidence uncertainty on 2-column Korean academic layout; trivially resolvable by `spark-1.3`. Trigger: `tier1.rs:113-119`, `hitl.rs:763-783`. |
| 08 | `rev_p0001_05_cjk` | 1 | `warn` | `low_conf_cjk` | `tier1:overall_fidelity` / `overall_fidelity` | `0.760 / 0.80` | `fidelity=3.04/4.00` (conf `0.435`) | **`FALSE_ALARM_BAD_TRIGGER`** | `3.04` literally matches rubric level `"3: Clean and readable with negligible cosmetic issues"` (`pipeline.rs:3721`). Duplicates #06/#07 from the same `judge_page` call. Missing `match` arm causes `classify_reason_kind()` to default to `ReviewKind::LowConfCjk` on a Hangul page with zero Hanja! Trigger: `tier1.rs:137-143`, `hitl.rs:825-835, 854-871`. |
| 09 | `rev_p0002_03_ord` | 2 | `warn` | `reading_order` | `tier1:reading_order` / `reading_order_correct` | `0.463 / 0.85` | `p_order_ok=0.463` (`reading_order_ambiguous=0.741`) | **`MODEL_ARBITRABLE`** | Reading order is visually natural (top-left `핵심요약` box → bottom-left `아, 뎅기열...` → right column). Callout-above-continuation is a genuine layout ambiguity that `spark-1.3` can arbitrate automatically. Trigger: `tier1.rs:113-119`, `hitl.rs:763-783`. |
| 10 | `rev_p0002_04_cjk` | 2 | `warn` | `low_conf_cjk` | `tier1:overall_fidelity` / `overall_fidelity` | `0.665 / 0.80` | `fidelity=2.66/4.00` (conf `0.246`) | **`FALSE_ALARM_BAD_TRIGGER`** | Duplicates #03/#09/#11 from the same single `judge_page` call; very low confidence (`0.246`) on a 100%-accurate page; mislabeled `low_conf_cjk` via catch-all default. Trigger: `tier1.rs:137-143`, `hitl.rs:825-835, 854-871`. |
| 11 | `rev_p0002_05_ord` | 2 | `warn` | `reading_order` | `tier1:needs_human_review` / `needs_human_review` | `0.488 / 0.55` | `p_review=0.512; reason=reading_order_ambiguous` | **`FALSE_ALARM_BAD_TRIGGER`** | Strictly redundant meta-check duplicating #09 (`reading_order_correct`, exact same page and `reading_order_ambiguous` reason), barely above `0.45`. `needs_human_review` should route to E5 arbitration, never emit a duplicate review card. Trigger: `tier1.rs:145-151`, `hitl.rs:825-835`. |
| 12 | `rev_p0003_02_scan` | 3 | `warn` | `damaged_scan` | `tier1:incomplete_transcription` / `transcription_complete` | `0.783 / 0.85` | `p_complete=0.783` (`reading_order_ambiguous=0.634`, `none=0.214`, `missing_or_garbled_text=0.095`) | **`MODEL_ARBITRABLE`** | **100% accurate** crisp clean 2-column scan; borderline below `0.85` threshold and mislabeled `damaged_scan`. `spark-1.3` resolves trivially. Trigger: `tier1.rs:105-111`, `hitl.rs:741-761`. |
| 13 | `rev_p0003_03_ord` | 3 | `warn` | `reading_order` | `tier1:reading_order` / `reading_order_correct` | `0.616 / 0.85` | `p_order_ok=0.616` (`reading_order_ambiguous=0.634`) | **`MODEL_ARBITRABLE`** | **100% accurate** clean 2-column flow (zero boxes/figures/footnotes); `d1.3-ultra` uncertain on 2-column layout. Trigger: `tier1.rs:113-119`, `hitl.rs:763-783`. |
| 14 | `rev_p0003_04_cjk` | 3 | `warn` | `low_conf_cjk` | `tier1:overall_fidelity` / `overall_fidelity` | `0.765 / 0.80` | `fidelity=3.06/4.00` (conf `0.216`) | **`FALSE_ALARM_BAD_TRIGGER`** | `3.06` matches rubric `"3: Clean and readable"`; 100% accurate Hangul page mislabeled `low_conf_cjk`; duplicates #12/#13. Trigger: `tier1.rs:137-143`, `hitl.rs:825-835, 854-871`. |

---

## 4. Summary Metrics (Post-P1-0 `d4affe8`, `N = 14`)

| Classification | Count | Share | Critical (4) | Warn (10) |
| --- | ---: | ---: | ---: | ---: |
| `TRUE_ERROR_NEEDS_FIX` | **2** | **14.3%** | 1 (`#01`*) | 1 (`#05`) |
| `FALSE_ALARM_BAD_TRIGGER` | **7** | **50.0%** | 3 (`#02, #03, #04`) | 4 (`#08, #10, #11, #14`) |
| `MODEL_ARBITRABLE` | **5** | **35.7%** | 0 | 5 (`#06, #07, #09, #12, #13`) |

*\*`#01` is counted conservatively as `TRUE_ERROR_NEEDS_FIX` because `running_footer` swallowed `*Corresponding author`, even though its `running_header(eISSN/DOI)` part is a false alarm from the same multi-numeric heuristic bug that caused `#02` and `#04`.*

- **Trigger Precision** (`TRUE_ERROR_NEEDS_FIX / Total`): **14.3%** (`2/14`) — Critical precision **25.0%** (`1/4`), Warn precision **10.0%** (`1/10`).
- **Strict False-Alarm Rate** (`FALSE_ALARM_BAD_TRIGGER / Total`): **50.0%** (`7/14`) — Critical false-alarm rate **75.0%** (`3/4`).
- **Unnecessary-Human-Interruption Rate** (`(FALSE_ALARM + MODEL_ARBITRABLE) / Total`): **85.7%** (`12/14`).
- **Per-page true defect check**: Pages 2 and 3 have **0 real EPUB defects** yet produced **9 / 14 reviews (64.3%)**, including **2 / 4 Criticals**.

---

## 5. Noisy Triggers to Fix or Delete BEFORE Designing E5 Model Arbitration

Do **not** ask `spark-1.3` to arbitrate noise created by deterministic bugs or duplicate fan-out. Fix these 4 root causes first (in priority order):

1. **Exempt bibliographic running H/F tokens — and catch `*Corresponding author` explicitly — in `slot_accounting_bijection`**
   - *Where*: `crates/unspine-verify/src/tier0.rs:399-415` (`has_financial_or_multi_numeric_tokens`), `tier0.rs:879-896` (`tolerated_rot_or_empty`), `crates/unspine-verify/src/hitl.rs:612-631`.
   - *Why*: On scanned pages (`spans.is_empty()`), VLM `dropped_elements` have `bbox: null`, and academic headers/footers almost always contain 2+ numbers (`eISSN`, `DOI`, `Vol 18, No 38, 2025`), causing **100% Critical failure rate per page** (`~100 false Criticals / 100 pages`). Meanwhile, real dropped author-contact lines (`Corresponding author`, `E-mail`, `Tel:`) should be rejected on semantic cues (or kept by prompt instruction), not accidental digit count.
   - *Also fix message/action*: Split `unverified_dropped_elements` from `missing_slots` / `unverified_discards` so H/F drop warnings do not say `"Figure/table slot invariant failed"` or recommend `CropOverride`.
   - *Expected impact*: Eliminates `#02`, `#04` (2 Criticals) and cleans up `#01`.

2. **Delete duplicate Tier 1 fan-out (`overall_fidelity` + `needs_human_review` as standalone review cards)**
   - *Where*: `crates/unspine-verify/src/tier1.rs:137-151`, `crates/unspine-verify/src/hitl.rs:825-835, 854-871`.
   - *Why*: A single `judge_page` response currently emits up to **4 overlapping review cards** for the same underlying uncertainty (`transcription_complete` + `reading_order_correct` + `overall_fidelity` + `needs_human_review`), and `overall_fidelity` lacks a `match` arm so it falls through `classify_reason_kind()` to **`ReviewKind::LowConfCjk`** on Korean/Latin text!
   - *Fix*: Treat `overall_fidelity` and `needs_human_review` as **E5 arbitration / routing signals only** (not standalone human review cards in `AskOnUncertain` mode), collapse multiple Tier 1 failures on the same page into **at most 1 consolidated page review** (citing all failing sub-scores), and fix `classify_reason_kind` so `overall_fidelity` never defaults to `LowConfCjk`.
   - *Expected impact*: Eliminates `#08`, `#10`, `#11`, `#14` (4 Warns immediately), and avoids multiplying review counts 3–4× on every complex page.

3. **Include `Callout.title` in `Block::plain_text()`**
   - *Where*: `crates/unspine-core/src/ir.rs:325-329`.
   - *Why*: Currently `Self::Callout { blocks, .. }` drops `title` (`"핵심요약"`), hiding prominent boxed headings from Tier 1 `summary.text_excerpt` and distorting `transcription_complete` on callout pages like Page 2 (`p_complete=0.359` → Critical).
   - *Fix*: Prepend `title` (when `Some`) in `Block::Callout::plain_text()`.

4. **Do not promote low `transcription_complete` probability alone to `Critical` `damaged_scan` when `missing_or_garbled_text` is low**
   - *Where*: `crates/unspine-verify/src/tier1.rs:105-111`, `crates/unspine-verify/src/hitl.rs:741-761`.
   - *Why*: On Page 2, `d1.3-ultra` scored `p_complete=0.359` (**Critical**) while assigning `missing_or_garbled_text=0.072` and `damaged_scan=0.022` (its real reason was `reading_order_ambiguous=0.741`). Calling a crisp scan `Critical / damaged_scan` blocks export and misleads the reviewer.
   - *Fix*: Route `transcription_complete < 0.85` (and `reading_order_correct < 0.85`) to **E5 arbitration (`spark-1.3`) first** rather than directly parking `waiting_review`, and only label `damaged_scan` when `review_reason == "damaged_scan"`.

**Projected result on `travel_p1_3.pdf` after fixes 1–4 (before E5 arbitration)**: `14` reviews (**4 Crit, 10 Warn**) → **`2`–`3` targeted items** (Page 1 `*Corresponding author` drop + Page 1 orphan `*` footnote; Page 2–3 noise drops from `9` to **`0`**, plus E5 `spark-1.3` only called on genuine layout uncertainty instead of spamming humans).

---

## 6. Triggers to KEEP

- **`footnote_bijection` (`tier0.rs:983`, `hitl.rs:700`)**: Correctly caught the real Page 1 defect (`#05`: orphan `<aside id="fn-p0001_fn_bottom">` with `<span>*</span> Received...` and missing `noteref`).
- **Semantic `running_footer` drop guard**: Once separated from bibliographic digits (`eISSN`/`DOI`/`Vol`/`No`/year), guarding against accidental dropping of `*Corresponding author` / contact / substantive prose remains genuinely valuable.
