# Full-Book Evaluation Report (`eval-book`)

> Weights: TOC/Chapters 20 + Cross-Page Stitching 20 + HF Cleanliness 15 + Text Fidelity 20 + Figures/Tables 15 + EPUB3 Validity 10.
> Failed runs remain in the denominator scored as `0.0`.

## 1. Summary by Tool (Full Multi-Page Books)

| Tool | Packaging | Books | Pages | **Mean Book/100** | TOC F1 | Stitch% | HF Leak% | Text NES | Fig% | EPUBCheck | Total Time | Sec/Page | API $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `Native EPUB3` | 2/2 | 53 | **59.62** | 0.247 | 10.0% | 0.0% | 0.700 | 100.0% | 2/2 | 3m 10.0s | 3.58s | $0.162 | 35.8% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `(+pandoc wrap)` | 2/2 | 53 | **41.34** | 0.302 | 0.0% | 0.0% | 0.643 | 8.3% | 0/2 | 2m 08.6s | 2.43s | $0.171 | N/A |

## 2. Paired Statistical Comparison (Book Comp/100)

> Paired bootstrap 95% CI (10,000 deterministic resamples) over matched `book_id`s. Tie band: `|Δ| < 0.5`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.

| Comparison | Paired Books | Mean Δ (Book/100) | 95% Bootstrap CI | W-T-L | Verdict |
|---|---:|---:|---:|---:|---|
| `unspine [`muse-ember-1.1`]` vs `raw_vlm (+pandoc wrap) [`muse-ember-1.1`]` | 2 | +18.28 | [+17.83, +18.72] | 2-0-0 | **Significantly Higher (95% CI > 0)** |

## 3. Per-Book Detailed Results

| Tool | Book | Pages | **Book Comp/100** | TOC F1 | Stitch% | HF Leak% | Fig% | EPUBCheck | Total Time | Sec/Page | API $/Book | $/100p | NativeFast% |
|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|
| unspine [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **66.61** | 0.404 | 20.0% | 0.0% | 100.0% | PASS | 1m 40.4s | 3.04s | $0.0467 | $0.141 | 57.6% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `book_en_olmocr` | 33 | **47.89** | 0.533 | 0.0% | 0.0% | 16.7% | FAIL(5e/0w) | 1m 11.0s | 2.15s | $0.0589 | $0.179 | N/A |
| unspine [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **52.62** | 0.089 | 0.0% | 0.0% | 100.0% | PASS | 1m 29.6s | 4.48s | $0.0394 | $0.197 | 0.0% |
| raw_vlm (+pandoc wrap) [`muse-ember-1.1`] | `book_ko_phwr_travel_scan` | 20 | **34.79** | 0.071 | 0.0% | 0.0% | 0.0% | FAIL(2e/0w) | 57.6s | 2.88s | $0.0315 | $0.157 | N/A |
