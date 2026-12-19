# W6 Validation Report — Layer D-3 Parametric Optical Degradations & Compound Scans

- **Track**: `"track": "controlled_experiment"` (all generated fixtures, tables, and metrics)
- **Generator**: `corpus/campaign/gen_d3_scans_noise.py` (deterministic seeded RNG)
- **Data dir (gitignored)**: `corpus/campaign/data/layer_d/d3_scans/`
- **Raw outputs (gitignored)**: `bench/campaign/raw/d3_scans/`
- **Binary tested**: `./target/release/unspine` (`0.1.0`, commit `2349a30`), W3C EPUBCheck `v5.4.0`
- **Live VLM settings**: `UNSPINE_VISION_CONCURRENCY=1`, 3.0s inter-doc pacing, `.env` loaded at runtime (provider endpoints and credentials redacted), Decisions planner enabled (`d1.3-ultra`)

---

## 1. Corpus Summary (`track: controlled_experiment`)

| Split | Total Docs | KO | EN | JA | ZH-Hans | ZH-Hant | Pure Scans (`0` native chars) | Hybrid `3 Tr` Poisoned OCR | Compound (`3+` faults) | Live VLM Subset |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dev` | 40 | 8 | 8 | 8 | 8 | 8 | 35 (`35/35` verified `0` chars) | 5 (`5/5` verified `>20` chars) | 31 | 16 (17 physical pages) |
| `test` | 20 | 4 | 4 | 4 | 4 | 4 | 17 (`17/17` verified `0` chars) | 3 (`3/3` verified `>20` chars) | 14 | 0 (held out) |
| **Total** | **60** | **12** | **12** | **12** | **12** | **12** | **52/52 verified** | **8/8 verified** | **45** | **16** |

All 60 documents carry `"track": "controlled_experiment"` in both `.ground_truth.json` and `manifest.json`. Degradation axes span:
- **DPI & compression**: 96 / 120 / 150 / 180 DPI, heavy JPEG Q=25/Q=28 (4:2:0 ringing), 1-bit adaptive-threshold fax + speckle.
- **Geometry**: skew (`±2.5°`, `±4.0°`, `±5.0°`), baked raster rotation (`90°/180°/270°` CW, PDF `/Rotate 0`), PDF `/Rotate 90/180/270` metadata (compensating pre-rotated raster), 2-up LTR (KO/EN/ZH-Hans) and RTL `vertical-rl` (JA/ZH-Hant) spreads with dark/light curved spine gutter shadows, perspective keystone warp, tight raster margin crop (`3–4%`), and PDF `/CropBox` clipping (`-21%` width, `-6%` height on `d3_en_cmp_cropbox_fig_stamp`).
- **Optical artifacts**: horizontally mirrored reverse-page bleed-through (distinct fake tokens/numbers), aged yellowed mottled paper, Gaussian + salt-and-pepper noise, uneven vignette lighting, translucent red/blue official stamps (`CONFIDENTIAL`, `대외비`, `確認済`, `内部资料`, `機密`), translucent yellow/pink/green highlighter strokes, coffee ring stains, and horizontal/vertical fold creases.
- **Hybrid & multi-page traps**: poisoned invisible `3 Tr` legacy OCR layers (flipped digits + garbled Hangul/CJK), a 2-page scan with an aged noisy creased blank page 2 (`d3_en_cmp_multipage_blank_noisy`), and a 2-page mixed hybrid+pure scan (`d3_zh_hant_cmp_hybrid_mixed_2p`).

---

## 2. `unspine inspect` & Offline Baseline Audit (`dev`, `n=40`, `track: controlled_experiment`)

| Check | Result | Notes |
|---|---|---|
| Pure scan `char_count == 0` | **35/35** (`100%`) | All pure scans report `char_count=0`, `image_coverage_pct=100.0`, `verdict="clean"`. |
| Hybrid `3 Tr` detection (`tr3_invisible_ratio > 0.5`) | **5/5** (`100%`) | Every hybrid `3 Tr` page reported `tr3_invisible_ratio=1.0`, `verdict="invisible_ocr"`. On 2-page `d3_zh_hant_cmp_hybrid_mixed_2p`, p1=`invisible_ocr` (77 chars) and p2=`clean` (0 chars). |
| Noisy blank scan page (`is_blank`) | **0/1** (`0%`) | `d3_en_cmp_multipage_blank_noisy` p2 reported `is_blank=false` (`inspect.rs:598-601` requires `images.is_empty()`). However, live Decisions planner later recognized p2 as blank and skipped it (`sk=1`). |
| `rotation_deg` / `two_up_spread` in `inspect --json` | **0/40** (`0%`) | `inspect_pdf()` computes `transform.rotation_deg` (`inspect.rs:611`), but `cli.rs:304-314` omits `transform` from `--json`. `detect_two_up_spread()` only runs inside `pipeline.rs:2417` during `convert`. |
| Offline replay 2-up spread detection (`4` spreads in `dev`) | **4/4 detected, 2/4 wrong `rtl`, 4/4 off-center seam** | See F2 & F3 below: `d3_ja_cmp_twoup_rtl_gutter_ruby` (`x=0.552`, `rtl=false`), `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` (`x=0.465`, `rtl=false`), `d3_ko_cmp_twoup_ltr_dark_aged` (`x=0.450`, `rtl=false`), `d3_zh_hans_cmp_twoup_ltr_crease` (`x=0.445`, `rtl=false`). Zero false-positive splits on 36 non-spread pages (including rotated 90°/270° pages). |
| Offline replay routing (`40` docs / `42` physical pages) | `native_fast=5`, `vlm=8`, `fixed_raster=33`, `skipped=0` | `pipeline.rs:2698` routes all 5 hybrid `3 Tr` docs through `build_native_fast_draft` in replay mode (telemetry counts `native_fast=5`), though `inspect.rs:514` strips `LegacyOcrTr3` spans so no poisoned OCR text leaked into XHTML (images only). The 8 `vlm` units are the 4 split 2-up spreads (empty replay mock). |
| Offline EPUBCheck 5.4.0 | **40/40 passed** | Valid EPUB 3.3 containers across all 40 offline outputs. |

---

## 3. Evaluation Scores (`unspine-eval`, `track: controlled_experiment`)

### 3.1 Official `unspine eval` Output

| Suite / Tool | Docs | M1 Text | CER | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | Assert | EPUBCheck |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `unspine_offline` (`dev`, all 40) | 40/40 | 0.000 | 1.000 | 0.000 | 0.000 | 0.295 | 0.675 | 0.361 | 0.998 | 19.09 | **29.07** | 40/40 | 40/40 |
| `unspine_offline16` (`dev`, paired 16) | 16/16 | 0.000 | 1.000 | 0.000 | 0.000 | 0.300 | 0.688 | 0.375 | 0.995 | 19.53 | **29.48** | 16/16 | 16/16 |
| **`unspine_vlm`** (`dev`, paired 16) | **16/16** | **0.919** | **0.062** | **0.862** | **1.000** | **0.996** | **0.999** | **0.881** | **1.000** | **86.22** | **96.22** | **16/16** | **16/16** |

Paired bootstrap (10,000 resamples, `Core/90`): `unspine_vlm` vs `unspine_offline16` = **`+66.70`** (`95% CI [+63.41, +70.24]`, W-T-L `16-0-0`, significantly higher).

Per-language `Core/90` (`unspine_vlm`, `n=16`): `en` 86.32 (`n=5`), `ja` 87.28 (`n=2`), `ko` 87.78 (`n=3`), `zh-Hans` 83.75 (`n=4`), `zh-Hant` 87.50 (`n=2`).

> **Metric reconciliation note (caption accounting)**: Official `unspine-eval` parses `<figcaption>` as `EvalBlockKind::Caption` (`crates/unspine-eval/src/adapter.rs:926`), while `score_document()` filters out only `EvalBlockKind::Footnote` (`crates/unspine-eval/src/metrics.rs:437`). Because our generator placed figure captions in `gt.figures[].caption` rather than duplicating them inside `gt.blocks[]`, `unspine-eval` treated every correctly extracted `<figcaption>` as extra text/year tokens — shifting `CER` from **`0.0083` (body-only)** to **`0.062` (with figcaption)** and `CritTok_F1` from **`0.9750` (body-only)** to **`0.862` (with figcaption)**. Both sets are reported transparently; body-only exact diffs appear below.

### 3.2 Per-Document Breakdown — 16 Stratified Compound `dev` Docs (Live VLM, `track: controlled_experiment`)

Total live VLM cost: **`$0.0298`** (`$0.00186/doc`, **`$0.00175/physical page`** across 17 physical pages; 221,087 input / 19,270 output / 11,224 reasoning tokens; mean latency `31.3s/doc`).

| Doc ID | Lang | Degradation Combo | NES (body) | CER (body) | CritTok (body) | Route | Tbl | FigRec | Extra Fig | Img Files | EPUBCheck | $/page | Latency (ms) | Notes / Observed Error |
|---|---|---|---:|---:|---:|---|---:|---:|---:|---:|---|---:|---:|---|
| `d3_ko_cmp_skew4_120_bleed_2col` | ko | `dpi_120`, `skew(+4°)`, `bleed`, `yellowed`, `2col+chart+fn` | 0.997 | 0.003 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0015 | 25,919 | Space delta only in body; **chart crop bleeds into col-1 & col-2 prose** (F5). |
| `d3_ko_cmp_twoup_ltr_dark_aged` | ko | `twoup_ltr`, `gutter_dark(0.66)`, `skew(+2.5°)`, `yellowed` | 1.000 | 0.000 | 1.000 | `vlm=2` | — | — | 0 | 0 | passed | $0.0024 | 27,312 | Split `x=0.450` (**-5.0% off-center**, F2), `rtl=false`, order OK. |
| `d3_ko_cmp_hybrid_tr3_poison` | ko | `hybrid_tr3` (garbled Hangul+digits), `gauss`, `yellowed` | 1.000 | 0.000 | 1.000 | `vlm=1` | 1/1 | — | 0 | 1 | passed | $0.0015 | 91,959 | Poisoned `3 Tr` fully ignored; **92.0s latency spike**; unreferenced `tbl_01.png` (583 KB, F9). |
| `d3_en_cmp_rot90_raster_stamp_q28` | en | `raster_rot_90`, `stamp_red`, `jpeg_q28`, `gauss` | 1.000 | 0.000 | 1.000 | `vlm=1` | 1/1 | — | 0 | 1 | passed | $0.0018 | 23,730 | Body+table exact despite red seal over `$420.00`; unreferenced sideways `tbl_01.png` (358 KB, F9). |
| `d3_en_cmp_pdf_rot90_skew_aged` | en | `pdf_rot_90`, `yellowed`, `vignette`, `2col+chart+fn` | 1.000 | 0.000 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0016 | 21,219 | Upright render via `/Rotate 90`; **reading order swap**: `Figure 1` emitted before `1. Quarterly Throughput...` (F8). |
| `d3_en_cmp_cropbox_fig_stamp` | en | `cropbox_clip(-21% W)`, `stamp_blue`, `highlighter`, `coffee` | 0.918 | 0.082 | 0.800 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0015 | 23,997 | **Missing `18.2%`, `4.3%`, `2,840`** due to `-cropbox` clipping + no CropBox warning (F6); crop bleeds into prose (F5). |
| `d3_en_cmp_fax_speckle_fold` | en | `dpi_120`, `binarize_fax`, `salt_pepper`, `fold_crease(hv)` | 1.000 | 0.000 | 1.000 | `vlm=1` | 1/1 | — | 0 | 1 | passed | $0.0020 | 26,053 | Exact text & 4×4 table despite h+v creases; unreferenced `tbl_01.png` (146 KB, F9). |
| `d3_en_cmp_multipage_blank_noisy` | en | `2p`: p1 `skew+coffee+hl`; p2 noisy blank aged crease | 1.000 | 0.000 | 1.000 | `vlm=1,sk=1` | — | — | 0 | 0 | passed | $0.0009 | 38,424 | Decisions skipped noisy blank p2 (`sk=1`), though p2 failed `non_empty_content` check (`proxy=20.0`, F1). |
| `d3_ja_cmp_twoup_rtl_gutter_ruby` | ja | `twoup_rtl`, `vertical-rl`, `gutter_dark(0.68)`, `skew`, `ruby` | 1.000 | 0.000 | 1.000 | `vlm=2` | — | — | 0 | 0 | passed | $0.0028 | 35,407 | Split `x=0.552` (**+5.2%**, F2), `rtl=true`, ruby `2/2` preserved; **OPF `ppd="ltr"`** (F4). |
| `d3_ja_cmp_rot180_raster_bleed` | ja | `raster_rot_180`, `bleed`, `yellowed`, `gauss`, `ruby` | 0.986 | 0.014 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0020 | 47,928 | **`誤認識率`→`認識率`** (meaning inversion!), `年間`→`年`, `注記`→`法記`, **ruby `0/1` dropped**, **upside-down 180° chart embedded** (F3). |
| `d3_zh_hans_cmp_keystone_vignette_hl` | zh-Hans | `keystone(0.055)`, `vignette`, `highlighter`, `coffee` | 1.000 | 0.000 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0015 | 17,887 | Exact body & footnote text; crop verifier flagged `p_body_or_caption=0.938`. |
| `d3_zh_hans_cmp_rot270_table_seal` | zh-Hans | `raster_rot_270`, `stamp_blue`, `jpeg_q28`, `gauss` | 0.981 | 0.019 | 1.000 | `vlm=1` | 1/1 | 1.00 | **+1** | 2 | passed | $0.0018 | 29,236 | Table `幅`→`画`; **blue seal misclassified as `<figure>` & swallowed entire 270°-sideways invoice page** (F3, F7); unreferenced `tbl_01.png` (358 KB, F9). |
| `d3_zh_hans_cmp_hybrid_tr3_stamp` | zh-Hans | `hybrid_tr3`, `yellowed`, `stamp_red` | 1.000 | 0.000 | 1.000 | `vlm=1` | 1/1 | — | 0 | 1 | passed | $0.0017 | 15,312 | Poisoned `3 Tr` fully ignored; table `幅`→`画`; unreferenced `tbl_01.png` (364 KB, F9). |
| `d3_zh_hans_cmp_dpi96_q25_2col` | zh-Hans | `dpi_96`, `jpeg_q25`, `gauss`, `2col+chart+fn` | 0.995 | 0.005 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0016 | 15,271 | **`关键数字`→`关键字`** (dropped `数` from JPEG Q=25 ringing at 96 DPI, F10). |
| `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | zh-Hant | `twoup_rtl`, `vertical-rl`, `gutter_light`, `bleed`, `stamp_red` | 0.989 | 0.011 | **0.800** | `vlm=2` | — | — | 0 | 0 | passed | $0.0025 | 37,132 | **10× numeric error: `142.5`→`14.5`** under red `"機密"` seal (F11); split `x=0.465` (-3.5%, F2), `rtl=true`, **OPF `ppd="ltr"`** (F4). |
| `d3_zh_hant_cmp_skew5_vignette_coffee_hl` | zh-Hant | `dpi_120`, `skew(-5°)`, `vignette`, `coffee`, `hl`, `2col` | 1.000 | 0.000 | 1.000 | `vlm=1` | — | 1.00 | 0 | 1 | passed | $0.0017 | 23,595 | Exact TC text & digits; zero TC→SC drift; crop verifier flagged `p_body_or_caption=0.960`. |
| **Mean / Total (`n=16`, 17 phys. pages)** | 5 langs | Compound 3–6 fault overlaps | **0.9917** | **0.0083** | **0.9750** | `19 vlm, 1 sk, 0 fx` | **5/5** | **1.00** | **+1** | 13 | **16/16** | **$0.00175/p** | **31,274** | Note: `unspine-eval` w/ `<figcaption>`: `CER=0.062`, `CritTok=0.862`, `Core/90=86.22`. |

### 3.3 Aggregated Summary by Degradation Axis (`track: controlled_experiment`, body-only metrics)

| Degradation Axis | Docs (`n`) | Mean NES | Mean CER | Mean CritTok F1 | Mean FigRec | Extra Figs | Mean $/page |
|---|---:|---:|---:|---:|---:|---:|---:|
| PDF `/Rotate` Metadata (90°) | 1 | 1.0000 | 0.0000 | 1.0000 | 1.00 | 0 | $0.0016 |
| Hybrid Poisoned `3 Tr` OCR | 2 | 1.0000 | 0.0000 | 1.0000 | 1.00 | 0 | $0.0016 |
| Perspective Keystone | 1 | 1.0000 | 0.0000 | 1.0000 | 1.00 | 0 | $0.0015 |
| Noisy Blank Page (2p doc) | 1 | 1.0000 | 0.0000 | 1.0000 | 1.00 | 0 | $0.0009 |
| Skew (`±2.5°..±5°`) | 5 | 0.9994 | 0.0006 | 1.0000 | 1.00 | 0 | $0.0019 |
| Low DPI (96 / 120 DPI) | 4 | 0.9980 | 0.0020 | 1.0000 | 1.00 | 0 | $0.0017 |
| 2-up Spread (LTR & RTL) | 3 | 0.9964 | 0.0036 | 0.9333 | 1.00 | 0 | $0.0026 |
| Gutter Shadow (dark/light) | 3 | 0.9964 | 0.0036 | 0.9333 | 1.00 | 0 | $0.0026 |
| Heavy JPEG Q=25/Q=28 / 1-bit Fax | 4 | 0.9940 | 0.0060 | 1.0000 | 1.00 | 1 | $0.0018 |
| Bleed-through (mirrored reverse text) | 3 | 0.9908 | 0.0092 | 0.9333 | 1.00 | 0 | $0.0020 |
| Raster Rotation (90°/180°/270°) | 3 | 0.9891 | 0.0109 | 1.0000 | 1.00 | 1 | $0.0019 |
| Highlighter + Coffee + Vignette | 5 | 0.9836 | 0.0164 | 0.9600 | 1.00 | 0 | $0.0014 |
| Stamp Occlusion (red/blue) | 5 | 0.9776 | 0.0224 | 0.9200 | 1.00 | 1 | $0.0019 |
| **PDF `/CropBox` Clip (-21% W)** | **1** | **0.9178** | **0.0822** | **0.8000** | **1.00** | **0** | **$0.0015** |

---

## 4. Open-Coding Failure Taxonomy (Root Causes Verified in Rust)

| ID | Severity | Failure Mode | Affected Doc IDs | Observed Evidence | Exact Rust Root-Cause Pointer |
|---|---|---|---|---|---|
| **F1** | Medium | **Noisy blank scan missed by `inspect`; false error on skip** | `d3_en_cmp_multipage_blank_noisy` (p2) | `unspine inspect` reports `is_blank=false` because the blank scan is a full-page raster XObject (`images.len()==1`). Live Decisions caught it and emitted `sk=1`, yet Tier-0 still failed `non_empty_content: non-blank PDF page produced empty blocks without RasterFallback` (`proxy=20.0`, doc proxy dropped to `47.5`). | `crates/unspine-pdf/src/inspect.rs:598-601` (`images.is_empty()` gate without pixel ink/variance probe); downstream check reads `signals.is_blank`. |
| **F2** | High | **Dark/curved gutter shadow pushes 2-up split seam ±3.5–5.5% off-center** | `d3_ko_cmp_twoup_ltr_dark_aged` (`x=0.450`), `d3_ja_cmp_twoup_rtl_gutter_ruby` (`x=0.552`), `d3_zh_hans_cmp_twoup_ltr_crease` (`x=0.445`), `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` (`x=0.465`) | All 4 spreads shifted away from true spine (`0.500`). The detector compares column luminance to border median `bg` with `ink_tol=28`, so a dark curved gutter shadow scores as heavy ink and forces the split valley into the outer margin of the search window `[0.43w, 0.57w]`. | `crates/unspine-pdf/src/inspect.rs:837-904` (`detect_two_up_spread` uses fixed `ink_tol=28` vs border median without local illumination/shadow flattening or parabolic spine valley modeling). |
| **F3** | High | **Baked raster 90°/180°/270° scans never oriented before VLM or cropping** | `d3_ja_cmp_rot180_raster_bleed`, `d3_en_cmp_rot90_raster_stamp_q28`, `d3_zh_hans_cmp_rot270_table_seal` | VLM read upside-down 180° JA with semantic inversion (`誤認識率`→`認識率`), dropped ruby (`0/1`), and wrote `注記`→`法記`. Worse, **extracted EPUB figures shipped upside-down (180°) and sideways (90°/270°)**. No orientation detection or deskew exists (`deskew_deg` is hardcoded `0.0`). | `crates/unspine-pdf/src/inspect.rs:612` (`deskew_deg: 0.0`); no pixel orientation stage in `crates/unspine-pdf/src/render.rs` or `crates/unspine-app/src/pipeline.rs` before VLM/crop. |
| **F4** | High | **RTL `vertical-rl` 2-up books ship with `page-progression-direction="ltr"`** | `d3_ja_cmp_twoup_rtl_gutter_ruby`, `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` (both live VLM & offline) | Live VLM logged `rtl=true` and emitted `<span class="tcy">`, yet both EPUBs wrote `<spine page-progression-direction="ltr">` and omitted `vertical-rl` CSS. In offline mode, `is_rtl_spread()` also returned `false` for both JA and ZH-Hant (`char_count==0` defaults `lang=en`, and `is_rtl_spread` does not check `LangTag::ZhHant`). | `crates/unspine-ai/src/vlm/schema.rs:850` (`tx.writing_direction.unwrap_or_default()` discards `plan.writing_direction` when VLM omits the field); `crates/unspine-app/src/pipeline.rs:4426-4431` & `4958-4962`; `crates/unspine-epub/src/pack.rs:699-702`. |
| **F5** | High | **Figure crops bleed into adjacent columns/prose under skew, bleed-through, coffee ring & highlighter** | `d3_ko_cmp_skew4_120_bleed_2col`, `d3_en_cmp_cropbox_fig_stamp`, `d3_zh_hans_cmp_keystone_vignette_hl`, `d3_zh_hant_cmp_skew5_vignette_coffee_hl`, `d3_zh_hans_cmp_dpi96_q25_2col` | Extracted JPEG of `d3_ko_cmp_skew4_120_bleed_2col` captures col-1 text on the left and col-2 prose below; `d3_en_cmp_cropbox_fig_stamp` captures two lines of body prose below the coffee ring. Tier-1 flagged `crop_includes_body_or_caption` (`0.76–0.96`) on 8/16 docs, yet shipped the polluted crops unmodified. | `crates/unspine-app/src/pipeline.rs:2497-2501` (`hard_walls` only includes `SpanTrust::Clean` spans — empty on scans!); `crates/unspine-pdf/src/crop.rs:120-200` (axis-aligned ink expansion without deskew or stain/tint filtering). |
| **F6** | High | **Silent PDF `/CropBox` truncation vs `/MediaBox` with zero telemetry warning** | `d3_en_cmp_cropbox_fig_stamp` | `-cropbox` physically sheared off the right 21% of the page (`MediaBox` 595.28pt vs `CropBox` 470.27pt), silently losing `18.2%`, `4.3%`, and `2,840`. `inspect --json` and `report.json` emit no `cropbox != mediabox` warning (`deg=0`, `epubcheck=passed`). | `crates/unspine-pdf/src/render.rs:163,268` enforces `-cropbox`; `crates/unspine-pdf/src/inspect.rs:603-624` does not surface `CropBox`-vs-`MediaBox` clip flags; `crates/unspine-app/src/cli.rs:304-314` omits `transform`. |
| **F7** | Medium | **Translucent blue official seal misclassified as `<figure>`, absorbing entire sideways page** | `d3_zh_hans_cmp_rot270_table_seal` | Emitted a spurious extra figure (`alt="Blue oval stamp reading 内部资料 overlapping the right side of the table"`) whose crop expanded outward across the entire 270°-sideways invoice (title, prose, table, footnote, seal). | `crates/unspine-pdf/src/crop.rs:151-180` outward whitespace expansion + `pipeline.rs:2497-2501` empty `hard_walls` on scans; no stamp/seal suppression class in figure slot filtering. |
| **F8** | Medium | **2-column reading order swap on PDF `/Rotate 90` aged scan** | `d3_en_cmp_pdf_rot90_skew_aged` | `Figure 1` block appeared before `1. Quarterly Throughput and Error Rate` heading in XHTML. (Tier-1 caught `reading_order_correct: p_order_ok=0.643` and routed `pending_review`.) | VLM layout ordering under vignette + 2-column chart; no post-hoc heading/column order check on scans. |
| **F9** | Medium | **Unreferenced `tbl_01` raster PNGs bloat EPUBs while `orphan_assets` reports `0`** | All 5 `invoice_table` live VLM docs (`d3_ko_cmp_hybrid_tr3_poison`, `d3_en_cmp_rot90_raster_stamp_q28`, `d3_en_cmp_fax_speckle_fold`, `d3_zh_hans_cmp_rot270_table_seal`, `d3_zh_hans_cmp_hybrid_tr3_stamp`) | Semantic HTML `<table>` rendered cleanly in all 5 docs, yet `a_p0001_tbl_01_*.png` (146–583 KB each, **1.81 MB total**) is packed in `OEBPS/images/` and declared in `content.opf` with **`in_xhtml=False`**, while `report.json` claims `orphan_assets=0`. | `crates/unspine-app/src/pipeline.rs:4712-4725` & `crates/unspine-verify/src/book_audit.rs:104` count `Block::Table.fallback_asset_id` as referenced even though `render.rs` never emits it when HTML table rendering succeeds. |
| **F10** | Low–Med | **Ultra-low 96 DPI + JPEG Q=25 Hanzi stroke drop** | `d3_zh_hans_cmp_dpi96_q25_2col` (plus minor `幅`→`画` on `rot270` & `hybrid_tr3`) | `关键数字`→`关键字` (dropped `数`), likely exacerbated by 96 DPI DCT ringing merging dense strokes. Note: `table` OCR also read `大幅面扫描`→`大画面扫描` in 2 ZH-Hans docs (`rot270` and `hybrid_tr3_stamp`). | Optical resolution floor; no super-resolution / contrast enhancement pre-pass for `<120 DPI` scans. |
| **F11** | High | **Red seal overlapping digits causes silent 10× numeric drop (`142.5` → `14.5`)** | `d3_zh_hant_cmp_twoup_rtl_bleed_stamp` | Red `"機密"` seal stroke crossed the digit `2` in `142.5毫米`, dropping `2` → `14.5`. `report.json` kept `deg=0`, `epubcheck=passed` (though `slot_accounting_bijection` flagged `watermark(機密)` and `overall_fidelity=3.07/4.00`, marking `pending_review`). | No red/blue channel stamp removal (chroma attenuation) before VLM transcription, so high-opacity stamp ink merges with foreground black numerals. |

Additional minor diagnostic notes:
- **`inspect --json` observability gap**: `crates/unspine-app/src/cli.rs:304-314` drops `PageTransform` (`rotation_deg`, `deskew_deg`, `width_pt`, `height_pt`) from JSON output, hiding `/Rotate 90/180/270` from automated pre-flight checks.
- **Offline replay `native_fast` telemetry miscount**: `crates/unspine-app/src/pipeline.rs:2698` routes hybrid `3 Tr` pages to `build_native_fast_draft` during `--replay`, reporting `native_fast=5` even though `verdict=invisible_ocr`.
- **Single latency outlier**: `d3_ko_cmp_hybrid_tr3_poison` took **`91,959 ms`** (~3× suite mean `31.3s`) despite `attempts=1` and normal token counts (`11,096/995`), consistent with upstream queue/timeout jitter.
- **Duplicate element IDs across split 2-up chapters**: Both chapters emitted `id="p0001_b001"` / `p0001_b002` (EPUBCheck passes since files differ, but breaks global-ID uniqueness assumptions).

---

## 5. What Held Up Well (Balanced Findings)

- **EPUB 3.3 validity**: **40/40** offline + **16/16** live VLM passed W3C EPUBCheck `v5.4.0`.
- **Zero `FixedLayoutRaster` false fallbacks in live mode**: `fx=0` across all 16 compound docs (19 transcribed logical units, 1 skipped blank page).
- **Zero bleed-through token hallucinations**: None of the reverse-page poison tokens (`987654`, `999888`, `87,654.32`, `998877`, `997766`, `996655`, `1999-09-09`, `44.4%`, `77.7%`, `88.8%`) leaked into any live VLM EPUB.
- **Hybrid `3 Tr` poisoned OCR immunity**: **5/5** detected by `inspect` (`tr3_invisible_ratio=1.0`), **2/2** live VLM runs completely ignored the poisoned OCR layer (`NES=1.000`, `CritTok=1.000`).
- **Extreme optical resilience on prose**: `d3_en_cmp_fax_speckle_fold` (1-bit fax + speckle + h/v creases), `d3_zh_hans_cmp_keystone_vignette_hl` (keystone + vignette + coffee + highlighter), and `d3_zh_hant_cmp_skew5_vignette_coffee_hl` (`-5°` skew + 120 DPI + vignette + coffee + highlighter) all achieved **`NES=1.000, CER=0.000, CritTok=1.000`**, with zero TC→SC drift on ZH-Hant.
- **Tier-1 risk flagging**: **14/16** live VLM docs (including the `142.5→14.5` numeric drop, the `CropBox` clip, the `180°` JA inversion, and the `270°` spurious seal figure) were routed to `pending_review` rather than silently marked `verified`.
- **Cost efficiency**: **`$0.00175/physical page`** (`$0.0298` total for 16 heavy compound docs).

---

## 6. Recommended Remediation Order (Out of Scope for This Wave)

1. **Preserve `plan.writing_direction` in `schema.rs:850`** (`tx.writing_direction.unwrap_or(plan_dir)`) and add `LangTag::ZhHant` to `is_rtl_spread` (`pipeline.rs:4958`) so vertical-rl RTL EPUBs emit `page-progression-direction="rtl"` and vertical CSS.
2. **Add illumination-normalized gutter shadow handling in `detect_two_up_spread`** (`inspect.rs:837-904`) so dark spine shadows do not repel the split seam ±5% off center.
3. **Add pre-VLM / pre-crop raster orientation (0/90/180/270) + deskew** (`render.rs` / `pipeline.rs`) and optional red/blue stamp chroma attenuation before VLM transcription of numeric regions.
4. **Stop packing unreferenced `Block::Table.fallback_asset_id` PNGs** when HTML `<table>` rendering succeeds (`pipeline.rs:4712-4725`, `book_audit.rs:104`).
5. **Surface `transform.rotation_deg` and `CropBox != MediaBox` in `inspect --json`** (`cli.rs:304-314`, `inspect.rs:603-624`) and add pixel-variance blank-page detection (`inspect.rs:598-601`).
6. **Guard `crop_region` on pure scans** (`pipeline.rs:2497-2501`, `crop.rs:120-200`) using detected layout/VLM text boxes as `hard_walls` so skewed/stained charts stop bleeding into adjacent prose.
7. **Align `unspine-eval` caption handling** (`metrics.rs:437` or corpus GT convention) so `<figcaption>` isn't penalized as extra body CER.
