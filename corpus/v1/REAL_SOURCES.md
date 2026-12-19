# Real-World Test Corpus Sources (`corpus/v1/test-real/`)

All 8 documents below are real-world, open-access publications explicitly licensed **CC BY 4.0** (`https://creativecommons.org/licenses/by/4.0/`), verified directly from each publisher's landing page (and printed inside the PDFs where noted) on `2026-12-19`.

- **Hygiene**: Do **NOT** commit `corpus/v1/test-real/*.pdf` to git (add `corpus/v1/test-real/*.pdf` to `.gitignore`). Reproduce them anytime with:
  ```bash
  python3 corpus/v1/fetch_real_corpus.py
  cd corpus/v1 && shasum -a 256 -c FROZEN_REAL.sha256
  ```
- **Freeze Lockfile**: `corpus/v1/FROZEN_REAL.sha256` pins all 16 files (`8 PDFs + 8 ground_truth.json`).
- **Provenance & Honesty Note**:
  - Four documents (`*_scan`) are **real-layout documents rasterized at 190 DPI** with subtle warm paper tint, Gaussian grain, and deterministic skew (`1.0°–1.3°`), verified to have **`0` embedded native text chars** via `pdftotext`. They test OCR/VLM layout recovery on genuine publisher typography with exact verified text ground truth from the original digital PDFs (note: they are *not* aged flatbed book scans with bleed-through or gutter curvature).
  - Ground-truth `blocks` are manually verified against visually rendered page PNGs in natural human reading order (not raw `pdftotext` dumps, which scramble 2-column layouts, leak running headers/footers/rotated arXiv margin stamps, and leave ligatures like `ﬁ`/`ﬀ`).
  - Page 1 excerpts occasionally end mid-sentence at the natural page break (matching OmniDocBench / olmOCR-Bench single-page protocol).

## Document Manifest (2 KO · 2 EN · 2 JA · 2 ZH)

| `doc_id` | Lang | Mode | Page | Title / Publisher | Verified License | Landing URL | Download URL |
|---|---|---|---|---|---|---|---|
| `real_ko_phwr_digital` | `ko` | digital-native (`2,002` chars; 2-col gov journal, fake heading spacing, footnotes, CC badge) | p.1 | *2023년 국제 결핵 발생 현황* — KDCA 질병관리청 (*주간 건강과 질병 / PHWR*, Vol.18 No.11 Suppl.5, 2025) | **CC BY 4.0** *(page + PDF)* | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.11suppl.5 | https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.11suppl.5 |
| `real_ko_rrf_scan` | `ko` | scan (`190 DPI`, `1.2°` skew, `0` native chars) | p.1 | *프로토콜에 결속된 관계반응지문과 보류 가능한 비교* — 이현승 (Zenodo technical preprint v1.0, 2026) | **CC BY 4.0** *(Zenodo)* | https://doi.org/10.5281/zenodo.22795712 | https://zenodo.org/records/22795713/files/03_KR_RRF.pdf |
| `real_en_omnidocbench_digital` | `en` | digital-native (`2,436` chars; rotated arXiv stamp, footnote URL) | p.1 | *Real5-OmniDocBench* — Cui et al. (arXiv:2603.04205v2, 2026) | **CC BY 4.0** *(arXiv)* | https://arxiv.org/abs/2603.04205 | https://arxiv.org/pdf/2603.04205 |
| `real_en_olmocr_scan` | `en` | scan (`190 DPI`, `1.1°` skew, `0` native chars; diagram fig, shaded abstract, rotated arXiv stamp) | p.1 | *olmOCR: Unlocking Trillions of Tokens in PDFs with Vision Language Models* — Poznanski et al., AllenAI (arXiv:2502.18443v3, 2025) | **CC BY 4.0** *(arXiv)* | https://arxiv.org/abs/2502.18443 | https://arxiv.org/pdf/2502.18443 |
| `real_ja_ruri_digital` | `ja` | digital-native (`1,809` chars; bilingual JA+EN, ligatures `ﬁ`/`ﬀ`, NFD `Günther`, footnotes) | p.1 | *Ruri：日本語に特化した汎用テキスト埋め込みモデル* — 塚越 駿・笹野 遼平 (*自然言語処理* Vol.33 No.2, J-STAGE, 2026) | **CC BY 4.0** *(J-STAGE + PDF)* | https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_article/-char/ja | https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_pdf |
| `real_ja_nlp2024_scan` | `ja` | scan (`190 DPI`, `1.3°` skew, `0` native chars) | p.1 | *言語処理学会第30回年次大会 (NLP2024) にむけて* — (*自然言語処理* Vol.30 No.4, J-STAGE, 2023) | **CC BY 4.0** *(J-STAGE)* | https://www.jstage.jst.go.jp/article/jnlp/30/4/30_1128/_article/-char/ja | https://www.jstage.jst.go.jp/article/jnlp/30/4/30_1128/_pdf |
| `real_zh_hans_book_digital` | `zh_hans` | digital-native (`726` chars; callout box `第零号命题`, math `n→∞`) | p.16 | *遗忘的边界* (*有限系统的取舍*) — 李毅芃 (Zenodo monograph, 2026) | **CC BY 4.0** *(Zenodo + PDF)* | https://doi.org/10.5281/zenodo.23323276 | https://zenodo.org/records/24227371/files/capacity-cascade-ereader.pdf |
| `real_zh_hant_gov_scan` | `zh_hant` | scan (`190 DPI`, `1.0°` skew, `0` native chars; TC+EN bilingual heading & terms) | p.1 | *重新概念化人工智慧治理* (Working Paper 002) — 盧建旭 Lancelot Lu (Zenodo, 2026) | **CC BY 4.0** *(Zenodo)* | https://doi.org/10.5281/zenodo.23104146 | https://zenodo.org/records/23104147/files/WP002_zh.pdf |

## Exact SHA-256 Checksums

| `doc_id` | Full Source PDF SHA-256 | Sliced Output PDF SHA-256 | Ground-Truth JSON SHA-256 |
|---|---|---|---|
| `real_ko_phwr_digital` | `463115aa458088e94c94c63a39b4fd59c633c12fab68a30f4089a2b92aeef603` | `d2ae64dce27c225ad465f52eaf285cca283d96146b1ef3eee2903dd0a3b0ae5a` | `8f187dd48b5c999fedf41b03198e2e0564baaf8d3782f6910e64fae7b1579dbd` |
| `real_ko_rrf_scan` | `ff3217a0b8b0eda784b572da3950116ea35bf5cb6386f12ca15c088cb2bdaf1f` | `a3353fed7a9c9c7c045df7ede26be093a6dceb5982e976a43775200ed86e3fe5` | `842d33c56ae5d6f47f452d94c20fcc24bda046ecb9629b8bb97e8417a380b0c7` |
| `real_en_omnidocbench_digital` | `ea3a656329d2e6ea1094ae690c709a52ab5edb639d4a4bb0c6819c5e4c964c22` | `b236827bd902ce594ad3e84fbcdbf55aabd18b3e36edd12dc2586501fe8f418a` | `26b48185cb99d716c8fecabc54558b066e279b7b8c8cf03630da854200c3124d` |
| `real_en_olmocr_scan` | `630a0fe6a3914d81be6fef76cada7748b2d4ccaf35fcf1443e8df11a89d57b0c` | `dd0d59b9d5dda7d611cc0a2fb775c4e6f6a546dc2003f6a6e698521d61f61f0a` | `99ca7bd6e660d76af6142ba9f3faf624a96f3a03559dc0a68abbdb77241e6ac4` |
| `real_ja_ruri_digital` | `beda5fae76983c77b0025df2960c09c6dbddb93e1f873add454f8e043b2d6dc8` | `9fb5a3626245dfb398b7ccf6fbb8e2885044a8d92de61d1f60cd9880e184f2c0` | `ef1f90db0a3e8fbfd08b548b5d2e6647d194b7b6fe384dc681da856e581935ca` |
| `real_ja_nlp2024_scan` | `89471088ab7428e2fcdbdccf512465faa3232cfefd4197d0843c23358b777d5a` | `0cff86e4637552dcaf0ab58828a98a0249e65b92025b606a26b52705f3abb171` | `8c24aa3b6fbc546e1dbad11b465c815208166792995af561b9728a1d0e4f0164` |
| `real_zh_hans_book_digital` | `e26059a5e6abd449a96b065af052ed9cb66e608df82f5400d36ebce53a1395b6` | `c287a93bc1671e2318551779c99ad35f3a8abeab9d8f86545063890280b20a75` | `1d370b628f5041fccb0a23cf6564be768d1b2f72ee79e8c7b0ab2532a23cd8ac` |
| `real_zh_hant_gov_scan` | `610fcfd140e88965c3faeb65896b3d81e6b0fc42a76435a5f229d5276c6bf8de` | `93e53b7d2656f6db3dbfb0c72efcffa40bd57872b70eda0beccb06259be5264b` | `9a14649b4750d3e4e6ae5fdde0af6fb3939574c2f94786c639d0d7987db97c3c` |

## Attribution Note

Each source retains its original author attribution under **CC BY 4.0**. Because this repository distributes only the downloader script, metadata manifest, and short canonical evaluation ground truths (not the third-party PDFs themselves), users running `fetch_real_corpus.py` download the originals directly from the authoritative host.
