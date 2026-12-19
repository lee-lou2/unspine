# Cycle 2 Verification — Layer A Affected PDFs (`v0` → `C1` → `C2`)

- **Binary**: `./target/release/unspine` (`2cad6b3`)
- **Scope**: Same **131** previously failing/affected Layer A PDFs (`inspect --json`, `convert --replay --preset fast --decisions none`, garbled-text audit, W3C EPUBCheck 5.4.0 via single-JVM batch, harness timeout **`90s`**, `6` workers) + **1** live doc (`pdfjs_0012_Type3WordSpacing`, `--preset balanced`, `UNSPINE_VISION_CONCURRENCY=1`).
- **Raw outputs** (gitignored): `bench/campaign/raw/layer_a_c2/` (`inspect.jsonl`, `convert.jsonl`, `epubcheck.jsonl`, `live_slice.jsonl`, `epubs/`, `reports/`).
- **Zero `crates/` edits** performed during verification.

---

## 1. `v0` → `C1` → `C2` Comparison Table

| Bucket (n) | `v0` Baseline | Cycle 1 (`3dfb1c4`, `40s` cap) | Cycle 2 (`2cad6b3`, `90s` cap) | Status |
|---|---|---|---|---|
| **Regressions** (vs `v0` / vs `C1`) | — | 1 (`rvd_0002` 25s cap) | **`0` vs `v0`, `0` vs `C1`** | **CLEAN** |
| **`gov_zh_hant_hk_rvd_0002_02_Overview_TC`** (8p) | `rc=0`, `24.9s`, `258.5 MB` | `rc=1` `pdftoppm 25s` (`30.9s`) | **`rc=0`, `39.1s`, `262.1 MB`, `ta=True`, `ec=passed`, `10,250` ch** | **FIXED** |
| **Rust panics** (`2`: `pdfjs_0419`, `arxiv_2612`) | `2` (`rc=101`) | `0` | **`0`** (`arxiv_2612`: `60,133` ch, `ec=passed`) | **HOLD** |
| **Kangxi / Tier-A fail** (`1`: `gov_ja_soumu_0006`) | `11` Kangxi, `ta=False` | `0` Kangxi, `ta=True` (`4,880` ch) | **`0` Kangxi, `ta=True`, `ec=passed` (`8,010` ch)** | **HOLD** |
| **EPUBCheck 5.4.0** (offline + live) | `1,365/1,365` passed | `109/109` + `2/2` live passed | **`113/113` + `1/1` live passed** (`0` fatal/error/warn) | **HOLD (100%)** |
| **Leading junk `%PDF-`** (`qpdf_0205_leading-junk`) | `rc=1` magic prefix | `rc=0`, `347` ch, `ec=passed` | **`rc=0`, `347` ch, `ta=True`, `ec=passed`** | **HOLD** |
| **H/F-wiped empty text** (`80` docs w/ PyMuPDF text) | `0/80` non-empty (`69` scored `100`) | `58/80` recovered (`12` scored `100`) | **`58/80` recovered** (`22` empty, `12` scored `100`) | **HOLD** |
| **Arabic lang detection** (`9` manifest `ar` docs) | `0/9 ar` (`9/9 en`) | `0/9 ar` (`5 mixed`, `4 en`) | **`5/9 ar`, `4/9 en` (`5/5` genuinely Arabic-dominant = `100%`!)** | **FIXED** (see §2) |
| **ZH-Hant gov lang detection** (`14` docs) | `0` `zh_hant` (`31` `zh_hans`) | `13/14` ok, `30` `zh_hant`, `0` `zh_hans` | **`14/14` ok, `70` `zh_hant` pages, `0` `zh_hans`** | **FIXED** |
| **`inspect` timeouts** (`3`: `pdfjs_0103`, `qpdf_0188`, `0334`) | `3/3` ext SIGKILL (`30.0s`) | `2` internal `15s` + `1` ext `40s` | **`0` ext timeouts** (`pdfjs_0103` `20.1s` `2.39 GB`, `qpdf_0334` `35.1s`, `qpdf_0188` `rc=0` `45.4s`) | **IMPROVED** (see §2) |
| **`convert` timeouts** (`16` docs) | `0/16` ok (`16` ext `30s`) | `5/16` ok, `5` internal, `6` ext `40s` | **`8/16` ok**, `5` internal `20s/60s`, `3` ext `90s` (322–492p) | **IMPROVED** |
| **RSS spike** (`pdfjs_0132_bug1978317`) | `ins 493.1` / `conv 494.6 MB` | `ins 465.8` / `conv 422.0 MB` | `ins 432.4` / `conv 427.8 MB` (still `rc=1` pdfinfo dims) | **OPEN** |
| **Live `pdfjs_0012_Type3WordSpacing`** (`concurrency=1`) | `rc=0`, `sk=1`, `0` ch | `rc=0`, `sk=1`, `0` ch | **`rc=0`, `sk=1`, `0` ch** (`883 ms`, `$0.00009`, `ta=True`, `ec=0`) | **OPEN** (see §2) |

Across all `113` Cycle 2 offline EPUBs: **`0` panics, `0` signal crashes, `0` Tier-A failures, `0` Kangxi, `0` `U+FFFD`, `0` PUA, `0` Compat Jamo.**

---

## 2. Specific Check Findings

1. **Arabic `ar` detection (`5/9` overall, `5/5` Arabic-dominant)**:
   - All **5** Arabic-dominant PDFs are now strictly `ar`: `pdfjs_0001_ArabicCIDTrueType`, `pdfjs_0316_issue5677`, `pypdf_samples_0019_habibi-oneline-cmap`, `pypdf_samples_0020_habibi-rotated` (4/4 pages), `pypdf_samples_0021_habibi`.
   - The **4** remaining `en` files are NOT Arabic-dominant in `pdftotext` output:
     - `pdfjs_0010_ThuluthFeatures`: broken CMap (`18` Arabic vs `167` Latin/garbled chars)
     - `pdfjs_0050_arabic-fit`: English test doc with short Arabic example (`27` Arabic vs `192` Latin)
     - `pdfjs_0488_text_layer_arabic_forms`: English test doc with short Arabic example (`14` Arabic vs `342` Latin)
     - `pdfjs_0185_freetext_no_appearance`: punctuation-only in `pdftotext` (`0` Arabic, `0` Latin; text sits inside an unrendered annotation)

2. **`qpdf_0188_issue-5fxp` / `qpdf_0334_shared-unnamed-field` timeout timing**:
   - **No `pdftotext` double-timeout chain occurred** (`20s + 20s = 40s` did NOT happen).
   - Both `convert` runs exited cleanly at **`35.1s` / `35.2s`** with `pdftotext timed out after 20s` — the extra **`15s`** is the separate preceding `pdfinfo` timeout (`15s + 20s = 35s`).
   - In `inspect`: `qpdf_0334` exited cleanly at `35.1s` (`pdftotext timed out after 20s`); `qpdf_0188` succeeded (`rc=0`, `45.4s`, `15.0 MB` RSS).
   - **Residual risk**: `pdfjs_0103_bomb_giant` still spikes to **`2,394.0 MB` RSS** during the `20s` wait before `pdftotext` is killed (up from `15s` in C1).

3. **Live `pdfjs_0012_Type3WordSpacing` still routes `SkipBlank` — exact root cause**:
   - `unspine inspect --json` confirms: `char_count: 48` (real Type3 text `ab baba abba abab...`), `cid_unmapped_ratio: 1.0`, `tainted_span_ratio: 1.0`, `verdict: "broken_c_map"`, `image_count: 0`, `vector_count: 0`, **`is_blank: true`**.
   - Because all 48 chars are untrusted, `sanitized_text` is empty, and `inspect.rs` marks `is_blank = sanitized_text.trim().is_empty() && images.is_empty() && vector_op_count < 3 && tr3_invisible_ratio < 0.05` without checking `text_health.char_count == 0` — causing pure-Type3 / broken-CMap text-only pages to be skipped as blank by Decisions.

4. **Remaining `convert` timeouts (from original 16)**:
   - **Newly passing in C2 (`+3` vs C1, `8/16` total)**: `gov_ja_digital_0001` (`47.0s`, `305.9 MB`), `gov_ja_digital_0005` (`50.4s`, `447.2 MB`), `gov_ja_ipa_0006` (`88.7s`, `379.1 MB`), alongside C1's 5 (`gov_ja_ipa_0001` `34.3s`, `gov_zh_hans_hk_rvd_0003` `36.7s`, `GeoTopo-komprimiert` `35.9s`, `GeoTopo` `39.3s`, `qpdf_0121_fax-decode-parms` `43.4s`).
   - **Internal Rust timeouts (`5/16`)**: `pdfjs_0103_bomb_giant` (`20.1s` `pdftotext`, `2,394 MB`), `pdfjs_0495`/`0496` (`60.3s` `pdftoppm`), `qpdf_0188` (`35.2s` `pdftotext`), `qpdf_0334` (`35.1s` `pdftotext`).
   - **90s harness cap (`3/16`)**: only giant 322–492p docs (`gov_en_nist_0003` 492p, `pdfjs_0184_freeculture` 352p, `gov_ja_digital_0002` 322p).
