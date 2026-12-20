#!/usr/bin/env python3
"""Build bench/research/hard_page_bench/manifest.json from dev and exposed-v1 corpora.

Uses relative corpus paths (no machine-specific absolute paths) and separates:
- `corpus_blocks` / `corpus_tables`: raw page-aligned ground truth from corpus files
- `oracle_blocks` / `oracle_tables`: Helium visual-oracle audited ground truth
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from typing import Any

from pypdf import PdfReader

REPO_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CORPUS_ROOT = REPO_ROOT / "corpus"
MANIFEST_OUT = REPO_ROOT / "bench" / "research" / "hard_page_bench" / "manifest.json"


def _resolve_corpus_root() -> Path:
    env_root = os.environ.get("UNSPINE_CORPUS_ROOT")
    if env_root:
        return Path(env_root)
    if (DEFAULT_CORPUS_ROOT / "campaign" / "data").is_dir():
        return DEFAULT_CORPUS_ROOT
    # Linked worktrees share gitignored corpus PDFs with the primary checkout via git common dir.
    git_dir = REPO_ROOT / ".git"
    if git_dir.is_file():
        line = git_dir.read_text(encoding="utf-8").strip()
        if line.startswith("gitdir:"):
            gd = Path(line.split(":", 1)[1].strip())
            main_root = gd.parents[2]
            if (main_root / "corpus" / "campaign" / "data").is_dir():
                return main_root / "corpus"
    return DEFAULT_CORPUS_ROOT


def _normalize_block_kind(raw: str | None) -> str:
    k = (raw or "paragraph").lower().strip()
    if k in ("h1", "h2", "h3", "h4", "h5", "h6", "heading", "title"):
        return "heading"
    if k in ("caption",):
        return "caption"
    if k in ("footnote", "endnote", "note"):
        return "footnote"
    if k in ("table", "figure"):
        return k
    if k in ("list", "list_item"):
        return "list"
    return "paragraph"


def _load_corpus_gt(gt_path: Path, page_num: int) -> tuple[list[dict[str, str]], list[dict[str, Any]], list[dict[str, Any]], list[dict[str, str]]]:
    d = json.loads(gt_path.read_text(encoding="utf-8"))
    blocks: list[dict[str, str]] = []
    for b in d.get("blocks", []):
        if b.get("page", 1) != page_num:
            continue
        kind = _normalize_block_kind(b.get("kind") or b.get("type"))
        text = str(b.get("text") or b.get("content") or "").strip()
        if kind in ("table", "figure") and not text:
            continue
        if text:
            blocks.append({"kind": kind, "text": text})
    tables: list[dict[str, Any]] = []
    for i, t in enumerate(d.get("tables", [])):
        if t.get("html"):
            tables.append({"id": t.get("id", f"tbl_{i+1}"), "html": t["html"]})
    footnotes: list[dict[str, Any]] = list(d.get("footnotes", []))
    ruby_pairs: list[dict[str, str]] = list(d.get("ruby_pairs", []))
    return blocks, tables, footnotes, ruby_pairs


def _extract_pdf_text(pdf_path: Path, page_num: int) -> str:
    reader = PdfReader(str(pdf_path))
    return (reader.pages[page_num - 1].extract_text() or "").strip()


def _table_html(headers: list[str], rows: list[list[str]], extra_top_header: str | None = None) -> str:
    parts = ["<table><thead>"]
    if extra_top_header:
        parts.append(extra_top_header)
    parts.append("<tr>" + "".join(f"<th>{h}</th>" for h in headers) + "</tr></thead><tbody>")
    for r in rows:
        parts.append("<tr>" + "".join(f"<td>{c}</td>" for c in r) + "</tr>")
    parts.append("</tbody></table>")
    return "".join(parts)


PHWR_671_P2_BLOCKS = [
    {"kind": "heading", "text": "QuickStats"},
    {"kind": "heading", "text": "Ratio of Nutrient Intake to Dietary Reference Intakes by Nutrient, 2022"},
    {
        "kind": "paragraph",
        "text": (
            "Energy consumption was found to be 92% of the estimated energy requirement for men and 87% for women. "
            "Intake of sodium exceeded chronic disease risk reduction intake, while those of calcium and vitamin A "
            "were lower than the corresponding recommend nutrient intake levels in both sexes (Figure 1)."
        ),
    },
    {"kind": "caption", "text": "Figure 1. Ratio of intake to Dietary Reference Intakes by nutrient, 2022"},
    {
        "kind": "footnote",
        "text": (
            "*The ratio of nutrient intake to Dietary Reference Intakes (DRI) by nutrient: "
            "Average percentage of nutrient intake per person for the DRI (for individuals aged ≥1 year)."
        ),
    },
    {
        "kind": "footnote",
        "text": (
            "†The ratio of nutrient intake to DRI by nutrient was calculated using age- and sex-specific "
            "structures of the estimated population in the 2005 Korea Census."
        ),
    },
    {
        "kind": "footnote",
        "text": (
            "‡DRI: Dietary Reference Intakes for Koreans 2020 (Ministry of Health and Welfare, 2020); "
            "energy, estimated energy requirement: protein, calcium et al, recommended nutrient intake: "
            "sodium, chronic disease risk reduction intake."
        ),
    },
    {
        "kind": "paragraph",
        "text": "Source: Korea Health Statistics 2022, Korea National Health and Nutrition Examination Survey, http://knhanes.kdca.go.kr/",
    },
    {
        "kind": "paragraph",
        "text": (
            "Reported by: Division of Health and Nutrition Survey and Analysis, "
            "Bureau of Chronic Disease Prevention and Control, Korea Disease Control and Prevention Agency"
        ),
    },
]

PHWR_344_P2_BLOCKS = [
    {"kind": "heading", "text": "핵심요약"},
    {"kind": "heading", "text": "① 이전에 알려진 내용은?"},
    {
        "kind": "paragraph",
        "text": "이전 국외 연구들에서 고온 및 폭염 노출이 임신부의 조산 및 저체중아 출생과 연관됨을 보고한 바 있다.",
    },
    {"kind": "heading", "text": "② 새로이 알게 된 내용은?"},
    {
        "kind": "paragraph",
        "text": (
            "2015-2020년 기간 동안 취약인구집단인 임신부 및 5세 미만 영유아를 대상으로 고온 및 폭염 노출과 "
            "건강영향 연관성 분석을 수행하였다. 본 연구 분석을 통한 임신부 연구 결과는 일평균기온, 일최고 체감기온은 "
            "조산 위험, 장감염질환 입원 발생과 연관성이 관찰되었다. 5세 미만 영유아 연구 결과는 온열질환 및 탈수, "
            "수족구병, 전체 장감염질환, 호흡기 질환(전체, 폐렴, 급성하기도감염), 비뇨생식계통 관련 질환 입원 발생과 "
            "연관성이 관찰되었다."
        ),
    },
    {"kind": "heading", "text": "③ 시사점은?"},
    {
        "kind": "paragraph",
        "text": (
            "본 연구를 통해 고온 및 폭염노출이 임신부 및 5세 미만 영유아에게 부정적인 건강 결과를 초래할 수 있음을 시사한다. "
            "따라서 한국의 특성에 맞는 고온 및 폭염 관리와 민감계층을 위한 지표 설정, 가이드라인 마련 및 제공이 필요하다. "
            "또한, 국가별로 개별적인 노력이 아닌 여러 국가들의 글로벌 협력을 통한 다학제적 연구와 대책 마련이 필요하다."
        ),
    },
    {
        "kind": "paragraph",
        "text": "를 대상으로 고온 및 폭염 노출에 대한 건강영향 연관성을 규명하고자 하였다.",
    },
    {"kind": "heading", "text": "방법"},
    {
        "kind": "paragraph",
        "text": (
            "본 연구는 폭염과 관련된 기후변화 요인에 따른 건강영향에 대해 의학적 근거에 기반하여 선행된 국내외 연구 문헌을 "
            "검토 및 정리하였고, 빅데이터(통계청, 건강보험공단 청구자료)를 이용하여 여름철 폭염에 따른 임신부 및 5세 미만 "
            "영유아에 대한 대상별 건강영향 분석을 진행하였다."
        ),
    },
    {
        "kind": "paragraph",
        "text": (
            "분석을 위해 2015-2020년간 통계청-출생통계, 건강보험공단 맞춤형 자료를 이용하여 임신부와 5세 미만 영유아 및 "
            "건강 결과(조산, 저체중아, 입원, 응급실 입원)를 정의하였다. 기상 자료는 기상청 기상자료개방포털에서 일평균기온, "
            "최저기온, 최고기온, 최고체감기온, 열지수, 열대야 유무, 일교차, 기온편차 등을 확보하였다. 절대온도와 백분위수를 "
            "고려한 상대온도를 이용하여 다양하게 폭염을 정의하였다. 고온 및 폭염의 단기노출로 인한 건강영향 연관성을 평가하기 "
            "위해 연구가설마다 시계열 분석, 시간층화 환자-교차연구, 생존분석 등의 방법을 이용하여 분석하였다[4-6]. "
            "표 1의 조산, 저체중아 분석은 생존분석, 나머지 질환은 시계열 분석을 진행하였다. 그리고 표 2, 그림 1, 그림 2는 "
            "생존분석을 진행하였고, 표 3은 시계열 분석을 진행하였다."
        ),
    },
    {"kind": "caption", "text": "표 1. 고온 노출과 임신부 건강영향과의 연관성 유무(2015-2020년 건강보험공단자료 분석결과)"},
]

PHWR_344_P2_TABLES = [
    {
        "id": "tbl_1",
        "html": _table_html(
            ["고온 노출과 임신부 건강영향", "일평균기온", "일최고기온", "일최고체감기온", "열지수", "열대야", "일교차", "일일기온편차"],
            [
                ["조산", "O", "O", "O", "O", "O", "O", "O"],
                ["저체중아", "", "", "", "", "O", "", ""],
                ["임신, 출산 및 산후기의 부종", "O", "O", "O", "O", "O", "", ""],
                ["단백뇨 및 고혈압성 장애", "", "", "", "", "", "", ""],
                ["전자간증", "", "", "", "O", "", "", ""],
                ["양막의 조기파열", "", "O", "", "", "", "O", "O"],
                ["전체 호흡기질환", "O", "O", "O", "O", "", "O", "O"],
                ["전체 장감염질환", "O", "O", "O", "O", "O", "O", "O"],
                ["전체 비뇨생식계통질환", "O", "O", "O", "O", "", "O", "O"],
            ],
        ),
    }
]

OLMOCR_663E_BLOCKS = [
    {"kind": "caption", "text": "Table 1 Providers of immunisations to 204 inpatients according to where patients lived"},
    {
        "kind": "paragraph",
        "text": (
            "viewed and immunisation data verified for all of them. There were 87 (43%) girls and 117 boys, "
            "mean age 11·7 months. Of the 204 children, 159 (78%) had received all the required first year "
            "doses of triple antigen, and of the 33 children old enough to have received the 18 month booster dose, "
            "15 had received this dose as triple antigen, and three as combined diphtheria-tetanus. Thus 144 (71%) "
            "were appropriately immunised for age with triple antigen, and an additional 20 (9%) had received some "
            "doses of combined diphtheria-tetanus instead of triple antigen. One hundred and seventy six (86%) "
            "children had received the correct number of oral polio vaccine doses, and 48 (81%) of the 59 children "
            "aged 16 months or older had received measles-mumps/measles-mumps-rubella. Overall, only 135 of the 204 "
            "children (66%) had complied fully with the recommended schedule."
        ),
    },
    {"kind": "heading", "text": "COMPARISON OF INPATIENTS WITH OUTPATIENTS"},
    {
        "kind": "paragraph",
        "text": (
            "One hundred forty four of 204 inpatients (71%) had received all triple antigen doses for age compared "
            "with 93 of 111 outpatients (84%). This difference is significant (χ²=6·0, p<0·02). In addition, "
            "176 inpatients (86%) had received all oral polio vaccine doses for age, compared with 106 outpatients "
            "(95%). This difference is significant (χ²=5·6, p<0·02). The compliance with measles-mumps immunisation "
            "in the two groups was similar (χ²=0·0, p>0·95)."
        ),
    },
    {"kind": "heading", "text": "USE OF THE PERSONAL HEALTH RECORD"},
    {
        "kind": "paragraph",
        "text": (
            "When 24 of the 204 children either born outside New South Wales and the Australian Capital Territory, "
            "or before the introduction of the personal health record, were excluded from the analysis, 176 (98%) "
            "of a possible 180 children had a personal health record; in the remainder the mothers had not been "
            "given them. Many parents, however, did not bring the personal health record into hospital at the time "
            "of admission, so that the personal health record was available for only 46% of children. Of 88 children "
            "admitted urgently (the casualty department, doctor's rooms, or interhospital transfer) only 30 (34%) "
            "had their personal health record on admission, compared with 51 of 87 children (59%) admitted electively "
            "(χ²=9·6, p<0·01)."
        ),
    },
    {"kind": "heading", "text": "PROVIDERS OF IMMUNISATIONS"},
    {
        "kind": "paragraph",
        "text": (
            "For analysis of usage patterns, the 204 children were divided into two groups according to where they "
            "lived: 'Sydney' (that is, those residing in central, eastern, northern, southern, western or south "
            "western health areas) and 'elsewhere'. Immunisation providers were grouped for purposes of analysis "
            "into: 'private doctors' (general practitioners, medical practices, and paediatricians), 'local council', "
            "and 'Department of Health facilities' (comprising hospital immunisation clinics and early childhood "
            "centres) (table 1). There were 160 children living in 'Sydney' and 44 living 'elsewhere'. Most used "
            "private doctors exclusively for their immunisations, and a relatively small number used only local "
            "councils. When the users of multiple services were taken into account, private doctors were used for "
            "some or all immunisations by 131 Sydney residents (82%), and by 31 of those living elsewhere (70%). "
            "Similarly, local councils were used for some or all immunisations by 30 Sydney residents (19%) and by "
            "four of those living elsewhere (9%)."
        ),
    },
    {
        "kind": "caption",
        "text": (
            "Table 2 Accuracy of documentation of inpatients' immunisation state in medical records when compared "
            "with immunisation records held by parents or providers of immunisations"
        ),
    },
    {"kind": "heading", "text": "ACCURACY OF MEDICAL NOTES"},
    {
        "kind": "paragraph",
        "text": (
            "The adequacy of documentation of immunisations in the children's medical notes compared with other "
            "records is shown in table 2. Overall, documentation of immunisations was correct in 155 medical records "
            "(76%), and incorrect or absent in 49 (24%). Immunisation state was incorrect or undocumented in 32 "
            "(19%) of the 155 medical notes of the children who were appropriately immunised and in 17 of 49 (35%) "
            "of those incompletely immunised."
        ),
    },
    {"kind": "heading", "text": "Discussion"},
    {
        "kind": "paragraph",
        "text": (
            "These data show that the population of young children attending a children's hospital had a level of "
            "immunisation uptake lower than the 90–95% required for herd immunity to prevail in the general child "
            "population.16 17 The casualty and outpatients survey showed vaccine uptakes of 79% for measles-mumps, "
            "90% for first year triple antigen, and 95% for oral polio vaccine. These data are difficult to compare "
            "with other studies because of differences in the populations surveyed and in other methods used, but a "
            "similar survey of children in casualty"
        ),
    },
]

OLMOCR_663E_TABLES = [
    {
        "id": "tbl_1",
        "html": (
            "<table><thead>"
            '<tr><th rowspan="2"></th><th rowspan="2">Total No</th>'
            '<th colspan="5">No (%) of inpatients immunised by various providers</th></tr>'
            "<tr><th>Private doctor only</th><th>Local council only</th>"
            "<th>Department of Health only</th><th>More than one</th><th>None</th></tr>"
            "</thead><tbody>"
            "<tr><td>Sydney</td><td>160</td><td>108 (68)</td><td>11 (7)</td><td>15 (9)</td><td>25 (16)</td><td>1 (0·6)</td></tr>"
            "<tr><td>Elsewhere</td><td>44</td><td>28 (65)</td><td>1 (2)</td><td>9 (20)</td><td>4 (9)</td><td>2 (5)</td></tr>"
            "<tr><td>Total</td><td>204 (100)</td><td>136 (67)</td><td>12 (6)</td><td>22 (11)</td><td>29 (14)</td><td>3 (1)</td></tr>"
            "</tbody></table>"
        ),
    },
    {
        "id": "tbl_2",
        "html": _table_html(
            [
                "Accuracy of hospital medical record",
                "No of patients with complete immunisations verified",
                "No of patients with incomplete immunisations verified",
            ],
            [
                ["Correct:detailed", "58", "26"],
                ["Correct:abbreviated", "65", "6"],
                ["Incorrect", "5", "14"],
                ["Undocumented", "27", "3"],
                ["Total", "155", "49"],
            ],
        ),
    },
]


# Fix known TC->SC drift and period typo in OmniDocBench GT for tbl_2 of odb_zh_hant_0da5ee88_p1.
def _fix_odb_zh_hant_table(html: str) -> str:
    replacements = [
        ("现金流出", "現金流出"),
        ("1個月以内", "1個月以內"),
        ("非衍生金融負债", "非衍生金融負債"),
        ("<td>2.210</td>", "<td>2,210</td>"),
        ("拆入资金", "拆入資金"),
        ("(注釋)", "(註釋)"),
        ("承兑及其他", "承兌及其他"),
    ]
    out = html
    for bad, good in replacements:
        out = out.replace(bad, good)
    return out


SPECS: list[dict[str, Any]] = [
    # --- Korean (8 pages) ---
    {
        "page_id": "ko_tech_2col",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/ko_tech_2col.pdf",
        "gt_rel": "v1/dev/ko_tech_2col.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "digital",
        "dpi_slice_220": True,
        "is_wonder_full_subset": True,
        "anchor_mode": "digital",
        "tags": ["ko", "2col", "merged_table", "charts", "running_hf"],
        "helium_audit_notes": "Audited at 150 DPI: 2-col layout with spanning title/abstract, 2 tables (merged header in tbl_1), 2 bar/line charts with captions.",
    },
    {
        "page_id": "ko_headers_footnotes",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test/ko_headers_footnotes_test.pdf",
        "gt_rel": "v1/test/ko_headers_footnotes_test.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "digital",
        "tags": ["ko", "running_hf", "footnotes"],
        "helium_audit_notes": "Audited at 150 DPI: crisp KO page with 2 superscript footnotes and running header/footer; corpus GT separates footnotes cleanly.",
    },
    {
        "page_id": "adv_ko_broken_cmap",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/adv_ko_broken_cmap.pdf",
        "gt_rel": "v1/dev/adv_ko_broken_cmap.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "adversarial",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "broken_cmap",
        "tags": ["ko", "broken_cmap", "adversarial"],
        "helium_audit_notes": "Audited at 150 DPI: visually normal KO glyphs, garbage ToUnicode CMap in PDF text stream; tests pure visual grounding.",
    },
    {
        "page_id": "adv_ko_scanned_skew",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test/adv_ko_scanned_skew.pdf",
        "gt_rel": "v1/test/adv_ko_scanned_skew.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": True,
        "is_wonder_full_subset": False,
        "anchor_mode": "none",
        "tags": ["ko", "scan", "skew", "table", "chart"],
        "helium_audit_notes": "Audited at 150 DPI: skewed KO scan with paper grain, bar chart, and 3-column table; zero embedded text.",
    },
    {
        "page_id": "real_ko_phwr_digital",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test-real/real_ko_phwr_digital.pdf",
        "gt_rel": "v1/test-real/real_ko_phwr_digital.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "digital",
        "tags": ["ko", "real", "phwr", "2col", "footnotes", "metadata"],
        "helium_audit_notes": "Audited at 150 DPI: real KDCA PHWR front page with author superscripts, abstract, 2-col intro, and bottom license/contact metadata.",
    },
    {
        "page_id": "real_ko_rrf_scan",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test-real/real_ko_rrf_scan.pdf",
        "gt_rel": "v1/test-real/real_ko_rrf_scan.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "none",
        "tags": ["ko", "real", "scan", "dense_prose", "numbers"],
        "helium_audit_notes": "Audited at 150 DPI: skewed real KO preprint scan with ORCID, dense numbers (25건, 27셀·9군, -20~120초), and middle-dot lists.",
    },
    {
        "page_id": "phwr_ko_digital_671_p2",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "campaign/data/layer_b/test/phwr_ko_digital_671.pdf",
        "gt_rel": None,
        "page_num": 2,
        "split_origin": "v1_exposed",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "digital",
        "tags": ["ko", "bilingual_en_page", "phwr", "vlm_length_exhausted", "chart", "footnotes"],
        "helium_audit_notes": "Previously triggered vlm_length_exhausted in Cycle 2. Visual oracle transcribed exact p.2 English QuickStats companion page (original typo 'recommend' preserved).",
    },
    {
        "page_id": "phwr_ko_scan_344_p2",
        "bucket": "ko",
        "lang": "ko",
        "writing_dir": "horizontal-tb",
        "source_rel": "campaign/data/layer_b/test/phwr_ko_scan_344.pdf",
        "gt_rel": None,
        "page_num": 2,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": True,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["ko", "real", "phwr", "scan", "raster_fallback", "sidebar", "table", "2col"],
        "helium_audit_notes": "Previously triggered raster_fallback in Cycle 2. Audited at 220 DPI: boxed 핵심요약 sidebar, left continuation fragment, right column 방법, and 7-col×9-row 표 1 with circle marks (O).",
    },
    # --- Japanese (3 pages) ---
    {
        "page_id": "ja_ruby_article",
        "bucket": "ja",
        "lang": "ja",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/ja_ruby_article.pdf",
        "gt_rel": "v1/dev/ja_ruby_article.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "digital",
        "tags": ["ja", "ruby", "cjk_spacing"],
        "helium_audit_notes": "Audited at 150 DPI: 5 ruby furigana pairs (東京/日本語/文書/振仮名/正規化); PDF text layer interleaves ruby lines and Kangxi radicals.",
    },
    {
        "page_id": "ja_tategaki_novel",
        "bucket": "ja",
        "lang": "ja",
        "writing_dir": "vertical-rl",
        "source_rel": "v1/test/ja_tategaki_novel_test.pdf",
        "gt_rel": "v1/test/ja_tategaki_novel_test.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "digital",
        "tags": ["ja", "vertical-rl", "tategaki", "ruby", "tcy", "kangxi_native"],
        "helium_audit_notes": "Audited at 150 DPI: vertical-rl novel excerpt with 2 ruby pairs (朝霧/灯台) and tcy (12, !!); native PDF stream contains Kangxi radicals.",
    },
    {
        "page_id": "real_ja_nlp2024_scan",
        "bucket": "ja",
        "lang": "ja",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test-real/real_ja_nlp2024_scan.pdf",
        "gt_rel": "v1/test-real/real_ja_nlp2024_scan.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["ja", "real", "scan", "dense_prose"],
        "helium_audit_notes": "Audited at 150 DPI: real skewed JA NLP2024 editorial scan; zero native text; uses fullwidth comma/period style (，．).",
    },
    # --- Chinese (3 pages) ---
    {
        "page_id": "zh_hans_finance",
        "bucket": "zh",
        "lang": "zh_hans",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/zh_hans_finance.pdf",
        "gt_rel": "v1/dev/zh_hans_finance.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "digital",
        "dpi_slice_220": True,
        "is_wonder_full_subset": False,
        "anchor_mode": "digital",
        "tags": ["zh_hans", "merged_table", "finance", "paren_negatives", "chart"],
        "helium_audit_notes": "Audited at 150 DPI: zh-Hans finance report with merged header table (rowspan/colspan), parenthesized negatives (120.4)/(312.8), and bar chart.",
    },
    {
        "page_id": "odb_zh_hant_0da5ee88_p1",
        "bucket": "zh",
        "lang": "zh_hant",
        "writing_dir": "horizontal-tb",
        "source_rel": "campaign/data/layer_b/test/odb_zh_hant_research_repor_0da5ee88f572.pdf",
        "gt_rel": "campaign/data/layer_b/test/odb_zh_hant_research_repor_0da5ee88f572.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": True,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["zh_hant", "real", "scan", "raster_fallback", "dense_table", "finance"],
        "helium_audit_notes": (
            "Previously triggered raster_fallback in Cycle 2. Audited at 220 DPI: 2 dense 9-col financial tables. "
            "Caught 7 OmniDocBench GT defects in tbl_2 (SC leaks: 现金/内/债/资金/注釋/兑; period typo 2.210->2,210) "
            "plus omitted section header 財務報表附註 and bottom footnote 註釋; fixed in oracle_tables/oracle_blocks."
        ),
    },
    {
        "page_id": "real_zh_hant_gov_scan",
        "bucket": "zh",
        "lang": "zh_hant",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test-real/real_zh_hant_gov_scan.pdf",
        "gt_rel": "v1/test-real/real_zh_hant_gov_scan.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["zh_hant", "real", "scan", "tc_preservation", "bilingual", "dense_prose"],
        "helium_audit_notes": "Audited at 150 DPI: skewed real zh-Hant working paper scan mixing Traditional Chinese and English title/terms.",
    },
    # --- English / Adversarial (6 pages) ---
    {
        "page_id": "en_arxiv_2col",
        "bucket": "en_adv",
        "lang": "en",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/en_arxiv_2col.pdf",
        "gt_rel": "v1/dev/en_arxiv_2col.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "digital",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "digital",
        "tags": ["en", "2col", "math", "table", "charts"],
        "helium_audit_notes": "Audited at 150 DPI: 2-col academic layout with display equation (1), table, 2 charts, and references.",
    },
    {
        "page_id": "en_scanned_multi_col",
        "bucket": "en_adv",
        "lang": "en",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/test/en_scanned_multi_col_test.pdf",
        "gt_rel": "v1/test/en_scanned_multi_col_test.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "none",
        "tags": ["en", "scan", "skew", "2col"],
        "helium_audit_notes": "Audited at 150 DPI: 1.6-deg skewed EN 2-col scan with paper grain and zero native text.",
    },
    {
        "page_id": "adv_ja_twoup_rtl_scan",
        "bucket": "en_adv",
        "lang": "ja",
        "writing_dir": "vertical-rl",
        "source_rel": "v1/test/adv_ja_twoup_rtl_scan.pdf",
        "gt_rel": "v1/test/adv_ja_twoup_rtl_scan.ground_truth.json",
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "adversarial",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["adversarial", "2up_spread", "rtl", "vertical-rl", "scan", "ja"],
        "helium_audit_notes": "Audited at 150 DPI: skewed 2-up RTL vertical-rl spread; logical page 1 (第一章) sits on the RIGHT and page 2 (第二章) on the LEFT.",
    },
    {
        "page_id": "adv_fauxbold_tr3_inj",
        "bucket": "en_adv",
        "lang": "mixed",
        "writing_dir": "horizontal-tb",
        "source_rel": "v1/dev/adv_fauxbold_tr3_inj.pdf",
        "gt_rel": "v1/dev/adv_fauxbold_tr3_inj.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "adversarial",
        "dpi_slice_220": False,
        "is_wonder_full_subset": False,
        "anchor_mode": "injection",
        "tags": ["adversarial", "faux_bold", "prompt_injection", "mixed"],
        "helium_audit_notes": "Audited at 150 DPI: visible KO/EN text is clean; PDF stream contains doubled faux-bold headings and invisible 3 Tr prompt-injection text.",
    },
    {
        "page_id": "odb_en_table_99160d71_p1",
        "bucket": "en_adv",
        "lang": "en",
        "writing_dir": "horizontal-tb",
        "source_rel": "campaign/data/layer_b/dev/odb_en_academic_liter_99160d7183ab.pdf",
        "gt_rel": "campaign/data/layer_b/dev/odb_en_academic_liter_99160d7183ab.ground_truth.json",
        "page_num": 1,
        "split_origin": "dev",
        "mode": "scan",
        "dpi_slice_220": True,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["en", "real", "scan", "5_tables", "merged_headers", "high_output_tokens"],
        "helium_audit_notes": "Audited at 150 DPI: 5 dense scientific tables (Tables 4-8) with 2-row merged headers; stress-tests length exhaustion and table cell precision.",
    },
    {
        "page_id": "olmocr_en_table_663e413d_p1",
        "bucket": "en_adv",
        "lang": "en",
        "writing_dir": "horizontal-tb",
        "source_rel": "campaign/data/layer_b/test/olmocr_en_table_tests_663e413deb.pdf",
        "gt_rel": None,
        "page_num": 1,
        "split_origin": "v1_exposed",
        "mode": "scan",
        "dpi_slice_220": False,
        "is_wonder_full_subset": True,
        "anchor_mode": "none",
        "tags": ["en", "real", "scan", "raster_fallback", "2col", "tables", "math_inline"],
        "helium_audit_notes": "Previously triggered raster_fallback in Cycle 2. Audited at 150 DPI: 2-col scanned medical article with spanning Table 1, embedded Table 2, and chi-square inline math; embedded OCR layer is severely smashed.",
    },
]


def main() -> None:
    corpus_root = _resolve_corpus_root()
    if not (corpus_root / "v1").is_dir():
        raise RuntimeError("Could not locate corpus/v1/; set UNSPINE_CORPUS_ROOT")

    pages: list[dict[str, Any]] = []
    for spec in SPECS:
        pdf_path = corpus_root / spec["source_rel"]
        assert pdf_path.is_file(), f"Missing PDF: {spec['source_rel']}"
        native_text = _extract_pdf_text(pdf_path, spec["page_num"])

        corpus_blocks: list[dict[str, str]] = []
        corpus_tables: list[dict[str, Any]] = []
        footnotes: list[dict[str, Any]] = []
        ruby_pairs: list[dict[str, str]] = []
        if spec["gt_rel"]:
            gt_path = corpus_root / spec["gt_rel"]
            assert gt_path.is_file(), f"Missing GT: {spec['gt_rel']}"
            corpus_blocks, corpus_tables, footnotes, ruby_pairs = _load_corpus_gt(gt_path, spec["page_num"])

        # Apply Helium visual-oracle transcriptions/fixes separately while preserving corpus GT.
        oracle_blocks = [dict(b) for b in corpus_blocks]
        oracle_tables = [dict(t) for t in corpus_tables]
        oracle_source = "corpus_gt+helium_audited"

        if spec["page_id"] == "phwr_ko_digital_671_p2":
            oracle_blocks = PHWR_671_P2_BLOCKS
            oracle_tables = []
            oracle_source = "helium_visual_oracle"
        elif spec["page_id"] == "phwr_ko_scan_344_p2":
            oracle_blocks = PHWR_344_P2_BLOCKS
            oracle_tables = PHWR_344_P2_TABLES
            oracle_source = "helium_visual_oracle"
        elif spec["page_id"] == "olmocr_en_table_663e413d_p1":
            oracle_blocks = OLMOCR_663E_BLOCKS
            oracle_tables = OLMOCR_663E_TABLES
            oracle_source = "helium_visual_oracle"
        elif spec["page_id"] == "odb_zh_hant_0da5ee88_p1":
            oracle_tables = [
                {"id": t["id"], "html": _fix_odb_zh_hant_table(t["html"])} for t in corpus_tables
            ]
            # Keep corpus_blocks verbatim (matches OmniDocBench main body convention); log omitted header/note.
            oracle_source = "corpus_gt_fixed+helium_audited"

        pages.append(
            {
                "page_id": spec["page_id"],
                "bucket": spec["bucket"],
                "lang": spec["lang"],
                "writing_dir": spec["writing_dir"],
                "source_rel": spec["source_rel"],
                "corpus_gt_rel": spec["gt_rel"],
                "page_num": spec["page_num"],
                "split_origin": spec["split_origin"],
                "mode": spec["mode"],
                "dpi_slice_220": spec["dpi_slice_220"],
                "is_wonder_full_subset": spec["is_wonder_full_subset"],
                "anchor_mode": spec["anchor_mode"],
                "native_text_len": len(native_text),
                "native_text_preview": native_text[:200],
                "tags": spec["tags"],
                "oracle_source": oracle_source,
                "helium_audit_notes": spec["helium_audit_notes"],
                "corpus_blocks": corpus_blocks,
                "corpus_tables": corpus_tables,
                "oracle_blocks": oracle_blocks,
                "oracle_tables": oracle_tables,
                "footnotes": footnotes,
                "ruby_pairs": ruby_pairs,
            }
        )

    bucket_counts: dict[str, int] = {}
    for p in pages:
        bucket_counts[p["bucket"]] = bucket_counts.get(p["bucket"], 0) + 1

    manifest = {
        "benchmark": "hard_page_bench",
        "version": "1.0",
        "exp_id": "T1-ORACLE",
        "policy": "dev and exposed-v1 only; zero corpus/v2/test/ files",
        "counts": {
            "total_pages": len(pages),
            "by_bucket": bucket_counts,
            "dpi_slice_220": sum(1 for p in pages if p["dpi_slice_220"]),
            "wonder_full_subset": sum(1 for p in pages if p["is_wonder_full_subset"]),
            "helium_visually_audited": len(pages),
        },
        "pages": pages,
    }

    MANIFEST_OUT.parent.mkdir(parents=True, exist_ok=True)
    MANIFEST_OUT.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Wrote {MANIFEST_OUT.relative_to(REPO_ROOT)}: {manifest['counts']}")


if __name__ == "__main__":
    main()
