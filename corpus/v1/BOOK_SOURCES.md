# Multi-Page Real Book Corpus Sources (`corpus/v1/test-book/`)

All **8** multi-page books / technical reports / full academic papers below are explicitly licensed **CC BY 4.0** (`https://creativecommons.org/licenses/by/4.0/`), verified directly on each authoritative landing page on `2026-12-19`.

- **Total Volume**: **247 real pages** (`20–60` pages per book: **2 KO · 2 EN · 2 JA · 2 ZH**; **6 digital-native + 2 full 20-page 180-DPI skewed image-only scans**).
- **Hygiene**: Do **NOT** commit `corpus/v1/test-book/*.pdf` to git (gitignore `corpus/v1/test-book/*.pdf`). Reproduce anytime with:
  ```bash
  python3 corpus/v1/fetch_book_corpus.py
  cd corpus/v1 && shasum -a 256 -c FROZEN_BOOK.sha256
  ```
- **Freeze Lockfile**: `corpus/v1/FROZEN_BOOK.sha256` pins all **16** files (`8 PDFs + 8 book_truth.json`).
- **Truth Provenance Note**:
  - `expected_chapters` uses native PDF `/Outlines` bookmarks when available (`book_en_olmocr`, `book_zh_hant_wp002`) or curated section titles verified directly from extracted PDF text for outline-free publisher PDFs.
  - `min_expected_figures` / `min_expected_tables` count unique numbered captions (`Figure/Fig./그림/図/图/圖`, `Table/표/表`) in the source PDF — conservative lower bounds for book-scale recall checks.
  - `sample_cross_page_seams` and `reference_text_pages` (4 sampled pages per book) are captured deterministically from the authoritative digital PDF **before** rasterizing the 2 scanned books (`book_ko_phwr_travel_scan`, `book_ja_matcha_scan`).
  - Note: Pillow embeds `/CreationDate`/`/ModDate` timestamps inside generated scan PDFs, so freshly regenerated scanned PDF hashes differ from `FROZEN_BOOK.sha256`.

## Book Manifest (8 Real CC BY 4.0 Books · 247 Pages)

| `book_id` | Lang | Pages | Size | Mode | Ch | Figs≥ | Tbls≥ | FN~ | Seams | Title / Publisher | Verified License | Landing URL |
|---|---|---:|---:|---|---:|---:|---:|---:|---:|---|---|---|
| `book_ko_phwr_pcr` | `ko` | 20 | 1.63 MB | digital-native | 2 | 1 | 3 | 18 | 2 | *신종 감염병 원인병원체 규명을 위한 PCR 기반 검사법 소개* — KDCA (`PHWR.2025.18.45.3`) | **CC BY 4.0** | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.45.3 |
| `book_ko_phwr_travel_scan` | `ko` | 20 | 7.98 MB | **scan (`180 DPI`, `0.9°`, `0` chars)** | 6 | 2 | 1 | 0 | 1 | *해외 유입 감염병의 예방과 조기 발견을 위한 여행의학 클리닉 네트워크* — KDCA (`PHWR.2025.18.38.1`) | **CC BY 4.0** | https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.38.1 |
| `book_en_geodiffusion` | `en` | 23 | 17.57 MB | digital-native | 6 | 13 | 10 | 4 | 5 | *GeoDiffusion* — Chen et al. (ICLR 2024 / `arXiv:2306.04607v8`) | **CC BY 4.0** | https://arxiv.org/abs/2306.04607 |
| `book_en_olmocr` | `en` | 33 | 13.83 MB | digital-native | 24 | 12 | 10 | 2 | 5 | *olmOCR* — Poznanski et al., AllenAI (`arXiv:2502.18443v3`) | **CC BY 4.0** | https://arxiv.org/abs/2502.18443 |
| `book_ja_ruri` | `ja` | 39 | 0.48 MB | digital-native | 3 | 0 | 24 | 4 | 5 | *Ruri：日本語に特化した汎用テキスト埋め込みモデル* — J-STAGE `jnlp/33/2/33_591` | **CC BY 4.0** | https://www.jstage.jst.go.jp/article/jnlp/33/2/33_591/_article/-char/ja |
| `book_ja_matcha_scan` | `ja` | 20 | 6.12 MB | **scan (`180 DPI`, `0.9°`, `0` chars)** | 5 | 2 | 11 | 3 | 5 | *MATCHA：やさしい日本語パラレルコーパス* — J-STAGE `jnlp/31/2/31_590` | **CC BY 4.0** | https://www.jstage.jst.go.jp/article/jnlp/31/2/31_590/_article/-char/ja |
| `book_zh_hant_wp002` | `zh_hant` | 32 | 1.77 MB | digital-native | 24 | 2 | 4 | 0 | 5 | *重新概念化人工智慧治理* (WP002) — 盧建旭 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.23104146 |
| `book_zh_hans_capproxies` | `zh_hans` | 60 *(p.1–60/62)* | 1.90 MB | digital-native | 9 | 0 | 5 | 16 | 5 | *容量的三个代理* — 李毅芃 (Zenodo, 2026) | **CC BY 4.0** | https://doi.org/10.5281/zenodo.23611798 |

## Frozen SHA-256 Checksums (`FROZEN_BOOK.sha256`, 16 entries)

| `book_id` | Frozen PDF SHA-256 | `book_truth.json` SHA-256 |
|---|---|---|
| `book_ko_phwr_pcr` | `7e8cc1da198c00f995b73862c42dca29d2cd34b3ee31e07b165aafaa8ac42ac3` | `665e80a2a30364045af9e7ee6a507d77eba201a6baca78702f4b4ae0b0ddcf33` |
| `book_ko_phwr_travel_scan` | `87e31f12c5ab649ff9ffa5961f101b79e8e85f95da49238702eccdfcb6d7a106` | `7d308ce17778f73bec0950fbd36cc2703b893fa5bee6cb110b4338f234b536e4` |
| `book_en_geodiffusion` | `e8e6d1d302ffb00f29a6b2e44ed5d143f0bbb888197a9a00d0dd9b846e14fccf` | `9a110d5568914b4cb50b65c23e6d8552ffb96c0f688d2e4ffbeb19a586b71300` |
| `book_en_olmocr` | `630a0fe6a3914d81be6fef76cada7748b2d4ccaf35fcf1443e8df11a89d57b0c` | `a12caef6182641e5064ab363be2b930c1e1e3d9e4a58421b352cec8d0da2bf8e` |
| `book_ja_ruri` | `beda5fae76983c77b0025df2960c09c6dbddb93e1f873add454f8e043b2d6dc8` | `4a25b338968d1a3d431615c4582f452ef3710eecad87ea1df4e13d9bf88acd09` |
| `book_ja_matcha_scan` | `0f8a2b1732ee98b1b8e6f548eb214d97fe83a98cd01bf35be5078e325301514c` | `d74ba5c889668b9be6aaa17d9b8da4a9af4929cf059cb43c7118874ee73e3e17` |
| `book_zh_hant_wp002` | `610fcfd140e88965c3faeb65896b3d81e6b0fc42a76435a5f229d5276c6bf8de` | `1d78ea47cc6f64db426e3410ec889bdf9451cddbda8d1fed838dda5baea8b792` |
| `book_zh_hans_capproxies` | `257be1a6d6e07e9e0f516f3ce3724697c8bc39b44d0e69808cc0103fe0fa1fdf` | `9f5948b54ac2811678c4b63ac1c800f2b2bca0e14440a7278bdcedef5bc9fa15` |

Each source retains its original author attribution under **CC BY 4.0**. Only the fetcher script, metadata manifest, and deterministic `book_truth.json` files are kept in git.
