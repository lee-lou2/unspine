# Full-Book Evaluation Report (`eval-book`)

> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + HF Cleanliness 15 + Text Fidelity 20 + Figures/Tables 15 + EPUB3 Validity 10.
> Failed runs remain in the denominator scored as `0.0`.

## 1. Summary by Tool (Full Multi-Page Books)

| Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Total Time | Sec/Page | API $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `Native EPUB3` | 2/2 | 53 | **56.97** | 0.273 | 10.0% | 0.0% | 0.739 | 58.3% | 2/2 | 2m 29.9s | 2.83s | $0.116 | 52.8% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `(+pandoc wrap)` | 1/2 | 53 | **17.39** | 0.036 | 0.0% | 0.0% | 0.290 | 0.0% | 0/2 | 2m 08.6s | 2.43s | $0.171 | N/A |

## 2. Paired Statistical Comparison (Book Comp/100)

> Paired bootstrap 95% CI (10,000 deterministic resamples) over matched `book_id`s. Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `unspine [`muse-ember-1.1`]` vs `raw_vlm (+pandoc wrap) [`muse-ember-1.1`]` | 2 | +39.58 | [+17.91, +61.24] | 2-0-0 | **Significantly Higher (95% CI > 0)** |

## 3. Per-Book Detailed Results

| Tool | Book | Pages | **Book Comp/100** | TOC F1 | Stitch% | HF Leak% | Fig% | EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **61.24** | 0.455 | 20.0% | 0.0% | 16.7% | PASS | 51.4s | 1.56s | $0.0142 | $0.043 | 84.8% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **0.00** | 0.000 | 0.0% | 0.0% | 0.0% | FAIL(exit 64) | 1m 11.0s | 2.15s | $0.0589 | $0.179 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **52.70** | 0.091 | 0.0% | 0.0% | 100.0% | PASS | 1m 38.4s | 4.92s | $0.0471 | $0.236 | 0.0% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **34.79** | 0.071 | 0.0% | 0.0% | 0.0% | FAIL(2e/0w) | 57.6s | 2.88s | $0.0315 | $0.157 | N/A |
