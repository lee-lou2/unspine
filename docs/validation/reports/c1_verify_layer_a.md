# Cycle 1 Verification — Layer A Affected PDFs (`v0` → `3dfb1c4`)

- **Binary**: `./target/release/unspine` (`3dfb1c4`)
- **Scope**: **131** unique previously failing/affected Layer A PDFs (`inspect --json`, `convert --replay --preset fast --decisions none`, garbled-text audit, W3C EPUBCheck 5.4.0 via single-JVM batch, harness timeout `40s`, `6` workers) + **2** live docs (`--preset balanced`, `UNSPINE_VISION_CONCURRENCY=1`, `sleep 4s`).
- **Raw outputs** (gitignored): `bench/campaign/raw/layer_a_c1/` (`inspect.jsonl`, `convert.jsonl`, `epubcheck.jsonl`, `live_slice.jsonl`, `targets.json`, `epubs/`, `reports/`).
- **Zero `crates/` edits** performed during verification.

---

## 1. Before / After Summary Table

| Bucket (n) | `v0` Baseline | Cycle 1 (`3dfb1c4`) | Status |
|---|---|---|---|
| **Rust panics** (`2`: `pdfjs_0419`, `pub_en_arxiv_0009_arxiv_2612`) | `2` panics (`rc=101`, `cmp_row_then_x`) | **`0` panics**; both `rc=0`, `ta=True`, `ec=passed` (`arxiv_2612`: `59,463` chars) | **FIXED** |
| **Kangxi leak / Tier-A fail** (`1`: `gov_ja_soumu_0006_n2110000`) | `11` Kangxi chars, `ta=False` (`CJK-003`) | **`0` Kangxi chars, `ta=True`, `ec=passed`** (`4,880` chars) | **FIXED** |
| **EPUBCheck 5.4.0** (`109` offline + `2` live EPUBs) | `1,365/1,365` passed | **`109/109` offline + `2/2` live passed** (`0` fatal / `0` error / `0` warn) | **HOLD (100%)** |
| **Leading junk `%PDF-`** (`1`: `qpdf_0205_leading-junk`, offset 14) | `rc=1` `rejected_pdf_magic_prefix` | **`rc=0`, `347` chars, `ta=True`, `ec=passed`** | **FIXED** |
| **H/F-wiped empty text** (`80` docs w/ PyMuPDF text) | `80` empty; **`69` scored `100.0`** | **`58/80` recovered non-empty**; `22` still empty (`12` scored `100.0`) | **MOSTLY FIXED** |
| **`inspect` timeouts** (`3`: `pdfjs_0103`, `qpdf_0188`, `qpdf_0334`) | `3/3` external SIGKILL (`30.0s`) | `pdfjs_0103` `15.1s` & `qpdf_0334` `30.2s` internal `pdftotext timed out after 15s`; `qpdf_0188` hit `40.0s` harness cap | **PARTIAL** (RSS alert below) |
| **`convert` timeouts** (`16` docs) | `16/16` external SIGKILL (`30.0s`) | **`5/16` now `rc=0`** (`31–37s`, `ta=True`, `ec=passed`); **`5/16` internal 15s/25s timeout**; `6/16` large 108–492p docs hit `40s` harness cap | **PARTIAL** |
| **RSS spike** (`1`: `pdfjs_0132_bug1978317`, 32,768 annots) | `inspect` `493.1 MB` (`2.4s`), `convert` `494.6 MB` | `inspect` **`465.8 MB`** (`1.3s`, `−5.5%`), `convert` **`422.0 MB`** (`−14.7%`, still `rc=1` pdfinfo dims) | **NOT FIXED** |
| **Arabic lang detection** (`9` docs) | `9/9` `en` | `5/9` `mixed`, `4/9` `en` (`0/9` `ar`; no `LangTag::Ar`) | **PARTIAL** |
| **ZH-Hant gov lang detection** (`14` docs) | `0` `zh_hant`, `31` Chinese pages tagged `zh_hans` | **`0` `zh_hans`, `30` pages tagged `zh_hant`** (`ird`: `16/16`, `rvd` TC Chinese pages all `zh_hant`) | **FIXED** |
| **Other `v0` `valid` errors** (`9` docs) | `9/9` `rc=1` (Poppler Brotli/dims/trailer/issue-99) | `9/9` `rc=1` (unchanged) | **OPEN** |
| **Live: `pdfjs_0151_bug_jpx`** (`concurrency=1`) | `rc=1` `error_poppler_render` | **`rc=0`**, `1,415 ms`, `112.3 MB`, `sk=1`, `$0.00017`, `ta=True`, `ec=0` | **FIXED** |
| **Live: `pdfjs_0012_Type3WordSpacing`** (`concurrency=1`) | `rc=0`, `sk=1`, `0` chars | `rc=0`, `sk=1`, `0` chars (`798 ms`, `$0.00009`, `ta=True`, `ec=0`) | **OPEN** (`SkipBlank`) |

Across all `109` Cycle 1 offline EPUBs: **`0` Tier-A failures, `0` Kangxi, `0` `U+FFFD`, `0` PUA, `0` Compat Jamo, `0` panics, `0` signal crashes.**

---

## 2. Notable Residual Issues & 1 Regression

1. **Regression (1 doc)**: `gov_zh_hant_hk_rvd_0002_02_Overview_TC` (8p complex vector PDF) regressed from `v0` `rc=0` (`24,857 ms`) to Cycle 1 `rc=1` (`pdftoppm timed out after 25s` at `30,927 ms`) because the new `25s` `pdftoppm` timeout fired on a legitimately slow page under 6-worker contention.
2. **Severe `pdftotext` memory blowup before 15s kill**: `pdfjs_0103_bomb_giant` reached **`2,394.0 MB` RSS** during the `15.1s` before `pdftotext` was killed (both `inspect` and `convert`).
3. **`qpdf_0188_issue-5fxp` / `qpdf_0334_shared-unnamed-field` chained 15s timeouts**: `qpdf_0334` took `30.2s` in `inspect` (two sequential `15s` subprocess waits: `pdftotext` + `pdfimages`/`pdfinfo`), and `qpdf_0188` reached `40.0s` in `inspect` while hitting `30.1s` internal `pdftotext timed out after 15s` in `convert`.
4. **`pdfjs_0132_bug1978317` still allocates 466 MB in `inspect`**: `lopdf` parses the malformed 32,768-annotation objects before `filter_inspect_object` drops them (`493.1 MB → 465.8 MB`).
5. **12 of 22 still-empty EPUBs keep `structure_proxy_score = 100.0`**: 10/12 are `broken_c_map` Type3/CID pages (`pdfjs_0012`, `0053`, `0105`, `0160`, `0238`, `0325`, `0358`, `0445`, `0446`, `verapdf_0344`) routed `nf=1` in offline replay after untrusted spans were stripped; 2/12 (`pdfjs_0148`, `pdfjs_0291`) were skipped as blank (`sk=1`).
6. **Sample H/F recoveries** (offline replay): `pdfjs_0001_ArabicCIDTrueType` `0 → 79` chars, `pdfjs_0192_hello_world_rotated` `0 → 59` chars, `pdfjs_0168_doc_1_3_pages` `0 → 53` chars, `qpdf_0001_11-pages-with-labels` `0 → 177` chars.
7. **Live `SkipBlank` gap**: `pdfjs_0012_Type3WordSpacing` still skips as blank (`sk=1`, `0` chars) under live Decisions despite `pymupdf_has_text=True` and `broken_c_map` verdict.

---

## 3. Exact Timeouts Breakdown (v0 → Cycle 1)

| Doc ID | `v0` `convert` | Cycle 1 `convert` (`40s` harness cap) |
|---|---|---|
| `gov_ja_ipa_0001_kaisetsu_2025_soshiki` (60p) | timeout (`30.0s`) | **`rc=0`**, `36.8s`, `216.5 MB`, `ta=True` |
| `gov_zh_hans_hk_rvd_0003_03_Domestic_SC` (14p) | timeout (`30.0s`) | **`rc=0`**, `31.4s`, `261.1 MB`, `ta=True` |
| `pypdf_samples_0012_GeoTopo-komprimiert` (117p) | timeout (`30.0s`) | **`rc=0`**, `33.3s`, `195.5 MB`, `ta=True` |
| `pypdf_samples_0013_GeoTopo` (117p) | timeout (`30.0s`) | **`rc=0`**, `34.0s`, `207.7 MB`, `ta=True` |
| `qpdf_0121_fax-decode-parms` (10p) | timeout (`30.0s`) | **`rc=0`**, `33.6s`, `322.6 MB`, `ta=True` |
| `pdfjs_0103_bomb_giant` (1p) | timeout (`30.0s`) | `rc=1` `pdftotext timed out after 15s` (`15.1s`, **`2,394.0 MB`**) |
| `pdfjs_0495_tiling-pattern-tiny-steps-large` (1p) | timeout (`30.0s`) | `rc=1` `pdftoppm timed out after 25s` (`25.2s`, `22.7 MB`) |
| `pdfjs_0496_tiling-pattern-tiny-steps` (1p) | timeout (`30.0s`) | `rc=1` `pdftoppm timed out after 25s` (`25.2s`, `18.3 MB`) |
| `qpdf_0188_issue-5fxp` (1p) | timeout (`30.0s`) | `rc=1` `pdftotext timed out after 15s` (`30.1s`, `18.1 MB`) |
| `qpdf_0334_shared-unnamed-field` (1p) | timeout (`30.0s`) | `rc=1` `pdftotext timed out after 15s` (`30.1s`, `32.7 MB`) |
| `gov_en_nist_0003` (492p), `pdfjs_0184` (352p), `gov_ja_digital_0002` (322p), `gov_ja_digital_0005` (123p), `gov_ja_digital_0001` (116p), `gov_ja_ipa_0006` (108p) | timeout (`30.0s`) | harness timeout (`40.0s`; multi-page render load, not a hang) |
