# Real-World Test Corpus Sources (`corpus/v1/test-real/`)

All **16** documents below are real-world, open-access publications explicitly licensed **CC BY 4.0** (`https://creativecommons.org/licenses/by/4.0/`), verified directly from each publisher's landing page (and printed inside PDFs where noted) on `2026-12-19`.

- **Balanced Split**: **4 `ko` · 4 `en` · 4 `ja` · 4 `zh`** (`2 zh_hans + 2 zh_hant`) — **8 digital-native + 8 skewed 190-DPI image-only scans** (`0` embedded native chars via `pdftotext`).
- **Hygiene**: Do **NOT** commit `corpus/v1/test-real/*.pdf` to git (gitignore `corpus/v1/test-real/*.pdf`). Reproduce anytime with:
  ```bash
  python3 corpus/v1/fetch_real_corpus.py
  cd corpus/v1 && shasum -a 256 -c FROZEN_REAL.sha256
  ```
- **Freeze Lockfile**: `corpus/v1/FROZEN_REAL.sha256` pins all **32** files (`16 PDFs + 16 ground_truth.json`).
- **Provenance & Honesty Note**:
  - The 8 `*_scan` PDFs are **real-layout documents rasterized at 190 DPI** with subtle paper tint, Gaussian grain, and deterministic skew (`1.0°–1.3°`), verified to contain `0` native text chars. They test OCR/VLM layout recovery on genuine publisher typography (not aged flatbed scans with bleed-through or gutter curvature).
  - Ground-truth `blocks` are curated against visually rendered page PNGs in natural human reading order (not raw `pdftotext` dumps, which scramble 2-column Korean/English text and Chinese `"间："` wraps, leak headers/footers/arXiv stamps, and keep `ﬁ`/`ﬀ` ligatures).
  - Note: Pillow writes `/CreationDate`/`/ModDate` timestamps inside newly generated scan PDFs, so freshly regenerated `*_scan.pdf` hashes differ from the frozen lockfile while source PDFs and `*.ground_truth.json` are byte-identical.

## Document Manifest (16 Real CC BY 4.0 Docs)

| `doc_id` | Lang | Mode | Page | Title / Publisher | Verified License | Landing URL |
|---|---|---|---|---|---|---|
| `real_ko_phwr_digital` | `ko` | digital-native (`2,002` chars; 2-col gov journal) | p.1 | *2023년 국제 결핵 발생 현황* — KDCA (`PHWR.2025.18.11suppl.5`) | **CC BY 4.0** *(page+PDF)* | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.11suppl.5 |
| `real_ko_rrf_scan` | `ko` | scan (`190 DPI`, `1.2°`, `0` chars) | p.1 | *프로토콜에 결속된 관계반응지문과 보류 가능한 비교* — 이현승 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.22795712 |
| `real_ko_breakfast_digital` | `ko` | digital-native (`1,263` chars; dual charts + footnotes) | p.1 | *아침식사 결식률 추이, 2015–2024년* — KDCA (`PHWR.2026.19.2.5`) | **CC BY 4.0** *(page+PDF)* | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2026.19.2.5 |
| `real_ko_hypertension_scan` | `ko` | scan (`190 DPI`, `1.2°`, `0` chars; dual charts + footnotes) | p.1 | *고혈압 유병률 추이, 2015–2024년* — KDCA (`PHWR.2026.19.17.3`) | **CC BY 4.0** *(page+PDF)* | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2026.19.17.3 |
| `real_en_omnidocbench_digital` | `en` | digital-native (`2,436` chars; rotated arXiv stamp) | p.1 | *Real5-OmniDocBench* — Cui et al. (`arXiv:2603.04205v2`, 2026) | **CC BY 4.0** | https://arxiv.org/abs/2603.04205 |
| `real_en_olmocr_scan` | `en` | scan (`190 DPI`, `1.1°`, `0` chars; diagram + abstract box) | p.1 | *olmOCR* — Poznanski et al., AllenAI (`arXiv:2502.18443v3`, 2025) | **CC BY 4.0** | https://arxiv.org/abs/2502.18443 |
| `real_en_geodiffusion_digital` | `en` | digital-native (`3,442` chars; ICLR 2024, 2-panel Fig.1) | p.1 | *GeoDiffusion* — Chen et al. (`arXiv:2306.04607v8`, 2024) | **CC BY 4.0** | https://arxiv.org/abs/2306.04607 |
| `real_en_llm_survey_scan` | `en` | scan (`190 DPI`, `1.1°`, `0` chars; IEEE 2-col) | p.1 | *Large Language Models: A Survey* — Minaee et al. (`arXiv:2402.06196v3`, 2025) | **CC BY 4.0** | https://arxiv.org/abs/2402.06196 |
| `real_ja_ruri_digital` | `ja` | digital-native (`1,809` chars; bilingual, ligatures, NFD `Günther`) | p.1 | *Ruri：日本語に特化した汎用テキスト埋め込みモデル* — J-STAGE `jnlp/33/2/33_591` | **CC BY 4.0** *(page+PDF)* | https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_article/-char/ja |
| `real_ja_nlp2024_scan` | `ja` | scan (`190 DPI`, `1.3°`, `0` chars) | p.1 | *言語処理学会第30回年次大会 (NLP2024) にむけて* — J-STAGE `jnlp/30/4/30_1128` | **CC BY 4.0** | https://www.jstage.jst.go.jp/article/jnlp/30/4/30_1128/_article/-char/ja |
| `real_ja_matcha_digital` | `ja` | digital-native (`1,677` chars; bilingual, ligatures) | p.1 | *MATCHA：やさしい日本語パラレルコーパス* — J-STAGE `jnlp/31/2/31_590` | **CC BY 4.0** *(page+PDF)* | https://www.jstage.jst.go.jp/article/jnlp/31/2/31_590/_article/-char/ja |
| `real_ja_diachronic_scan` | `ja` | scan (`190 DPI`, `1.1°`, `0` chars; bilingual, 5 footnotes) | p.1 | *通時的な類似度行列に基づく単語の意味変化の分析* — J-STAGE `jnlp/32/4/32_1189` | **CC BY 4.0** *(page+PDF)* | https://www.jstage.jst.go.jp/article/jnlp/32/4/32_1189/_article/-char/ja |
| `real_zh_hans_book_digital` | `zh_hans` | digital-native (`726` chars; callout box, math `n→∞`) | p.16 | *遗忘的边界* — 李毅芃 (Zenodo, 2026) | **CC BY 4.0** *(page+PDF)* | https://doi.org/10.5281/zenodo.23323276 |
| `real_zh_hant_gov_scan` | `zh_hant` | scan (`190 DPI`, `1.0°`, `0` chars; TC+EN bilingual) | p.1 | *重新概念化人工智慧治理* (WP002) — 盧建旭 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.23104146 |
| `real_zh_hant_wp070_digital` | `zh_hant` | digital-native (`2,674` chars; TC+JA `稟議／根回し`+EN) | p.1 | *公共組織中的負面組織行為* (WP070) — 盧建旭 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.23321203 |
| `real_zh_hans_optbound_scan` | `zh_hans` | scan (`190 DPI`, `1.0°`, `0` chars; header/folio + callout) | p.1 | *优化的边界* — 李毅芃 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.23611781 |

## Frozen SHA-256 Checksums (`FROZEN_REAL.sha256`, 32 entries)

| `doc_id` | Frozen PDF SHA-256 | Ground-Truth JSON SHA-256 |
|---|---|---|
| `real_ko_phwr_digital` | `d2ae64dce27c225ad465f52eaf285cca283d96146b1ef3eee2903dd0a3b0ae5a` | `8f187dd48b5c999fedf41b03198e2e0564baaf8d3782f6910e64fae7b1579dbd` |
| `real_ko_rrf_scan` | `dab20db2c0ee7fb07e6fbafd05f6c24e6ba8b709fd1d8032dc89bd9afe0da15b` | `842d33c56ae5d6f47f452d94c20fcc24bda046ecb9629b8bb97e8417a380b0c7` |
| `real_ko_breakfast_digital` | `e2879dfebf5bb773e3603aca315225dc5d8a3ad3e95d015dc8dd78eb9df0ff01` | `10dbdd14919378c2b290184fedabbb41a9e54ae52cc5c7f2a00f2b5ea8fac77f` |
| `real_ko_hypertension_scan` | `a29ebf7baa00e59ab8671503d8919f2afdd75ed51cbb63911b555d64bd428a86` | `410df9e96cc4b595c9d7a2066c0a5520644e2b1ef3ebd6f2fe49dfdca00afe1b` |
| `real_en_omnidocbench_digital` | `b236827bd902ce594ad3e84fbcdbf55aabd18b3e36edd12dc2586501fe8f418a` | `26b48185cb99d716c8fecabc54558b066e279b7b8c8cf03630da854200c3124d` |
| `real_en_olmocr_scan` | `ba41e5f39e13a8df5be61a0ad8c723563e35d2de174d59c08ef05ba54843513d` | `99ca7bd6e660d76af6142ba9f3faf624a96f3a03559dc0a68abbdb77241e6ac4` |
| `real_en_geodiffusion_digital` | `addf57717eca9764c9f4ed79c29c065f196dc2e4cdf7dff84ea05b618550857f` | `a2700142aa2debe0837c194b8f1ae1272a0b2530b8a9d4ac473f3bcb245fca33` |
| `real_en_llm_survey_scan` | `cd40dfedae69710e85ccedf9ed9e0197eeced4c6050df20cc92090dd06876b92` | `7b0d06bf316f63bb9c27075902e6a759395fffbb8962e2ff722e99df44fa1f31` |
| `real_ja_ruri_digital` | `9fb5a3626245dfb398b7ccf6fbb8e2885044a8d92de61d1f60cd9880e184f2c0` | `ef1f90db0a3e8fbfd08b548b5d2e6647d194b7b6fe384dc681da856e581935ca` |
| `real_ja_nlp2024_scan` | `7d1b53d043cff64ef51a48006dc81097cec323d3ff18e2781cc5f62a2e1ece8d` | `8c24aa3b6fbc546e1dbad11b465c815208166792995af561b9728a1d0e4f0164` |
| `real_ja_matcha_digital` | `23b8c4094efb6a835ff1155a23b224af46f96c945561aeb84ca2c65b7976f35f` | `e60729588d4572b236c86a6f684c2064596c221346cecebbe32c16991d8d486c` |
| `real_ja_diachronic_scan` | `59bcb34a6061287c67d5b1861c58cf8c1a61ac91c6279ce6016330b40f57b43c` | `9b27ce6e6b401d8235ea337622aae779c36b315a0d97abd16a63340bdee2f223` |
| `real_zh_hans_book_digital` | `c287a93bc1671e2318551779c99ad35f3a8abeab9d8f86545063890280b20a75` | `1d370b628f5041fccb0a23cf6564be768d1b2f72ee79e8c7b0ab2532a23cd8ac` |
| `real_zh_hant_gov_scan` | `21dc778355774bb5c3245e51b74132a7b85ada45928971f805bbb26e826ec69b` | `9a14649b4750d3e4e6ae5fdde0af6fb3939574c2f94786c639d0d7987db97c3c` |
| `real_zh_hant_wp070_digital` | `1751c4cd88e56198e2d35d52034be5382a358d98d828a3a9ea5bad96984aebb3` | `2dcd32ad54a5b7ba3ac5dc82f128ef72b30e9474e16cc9a7b2733bd3f1ba9361` |
| `real_zh_hans_optbound_scan` | `84f377f6d6c74c8a18eb0cb9947c7169b6fcc029bfbb6ad47e6064d258dd7e70` | `8f1305efc91a87e12e3fba152bfc4226c03a99fd0661c8ff47081420429221ee` |

Each source retains its original author attribution under **CC BY 4.0**. Only the fetcher script, metadata manifest, and short canonical ground truths are kept in git.
