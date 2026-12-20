"""Verified open-license real-world PDF specifications for Corpus v2 Track B (`real_public`).

16 multi-page open-license books (8 dev + 8 test; 4 KO + 1 EN + 1 JA + 1 ZH-Hans + 1 ZH-Hant per split):
- Every source carries an explicitly verified CC BY 4.0 or Public Domain Mark 1.0 license.
- ZERO overlap with `corpus/v1/` (`test-real`, `test-book`, `dev-book`) or `corpus/campaign/`.
- ZERO overlap between `corpus/v2/dev/` and `corpus/v2/test/`.
- Sealed `test` includes TWO authentic 0-char real-world Korean scanned PDFs:
    1) `v2t_real_ko_dh_trier_scan` (Zenodo 13293696, 14p full, CC BY 4.0)
    2) `v2t_real_ko_civdef_scan`   (Internet Archive 1995 Korean flatbed book scan, 12p Ch.1, PD 1.0)
  whose ground truth was visually curated directly from rendered page PNGs (zero circularity).
"""

from __future__ import annotations

from typing import Any

# Tokens already used in corpus/v1 or corpus/campaign; assert zero overlap on every build.
EXCLUDED_V1_AND_CAMPAIGN_TOKENS: tuple[str, ...] = (
    # corpus/v1
    "PHWR.2025.18.45.3",
    "PHWR.2025.18.38.1",
    "PHWR.2025.18.11suppl.5",
    "PHWR.2026.19.2.5",
    "PHWR.2026.19.17.3",
    "2306.04607",
    "2502.18443",
    "2603.04205",
    "2402.06196",
    "jnlp/33/2/33_591",
    "jnlp/31/2/31_590",
    "jnlp/30/4/30_1128",
    "jnlp/32/4/32_1189",
    "zenodo.23104146",
    "zenodo.23611798",
    "zenodo.22795712",
    "zenodo.23323276",
    "zenodo.23321203",
    "zenodo.23611781",
    # corpus/campaign layer_c
    "PHWR.2026.19.45.1",
    "PHWR.2026.19.44.1",
    "PHWR.2026.19.45.3",
    "zenodo.8309280",
    "zenodo.22339326",
    "zenodo.17963127",
    "zenodo.21333257",
    "zenodo.21332887",
    "2607.13285",
    "2612.27941",
    "2604.19794",
    "2612.14510",
    "2612.27975",
    "2608.26742",
    "gameoflifehowtop00shin",
    "kybalionstudyofh00init",
    "zenodo.5095171",
    "zenodo.16963317",
    "jnlp/33/4/33_1991",
    "zenodo.19136073",
    "zenodo.10652744",
    "zenodo.13328721",
    "jnlp/29/3/29_925",
    "zenodo.21388943",
    "zenodo.23230110",
    "zenodo.6364006",
    "zenodo.14675599",
    "zenodo.8437350",
    "zenodo.23387010",
    "zenodo.14883077",
    "zenodo.3518079",
    "zenodo.24647867",
    "zenodo.24657389",
    "zenodo.24456099",
    "zenodo.19280314",
    "zenodo.24454949",
    "zenodo.24249986",
    "zenodo.24455107",
)


# Visually curated, non-circular ground truth for the two authentic 0-char real Korean scans in test/.
AUTHENTIC_SCAN_CURATED_TRUTH: dict[str, dict[str, Any]] = {
    "v2t_real_ko_dh_trier_scan": {
        "expected_chapters": [
            "Ⅰ. 들어가며",
            "Ⅱ. 디지털인문학에서의 데이터의 유형",
            "Ⅲ. 스마트 빅데이터 구축을 위한 제언",
            "Ⅳ. 나오며",
            "참고문헌",
        ],
        "toc_hierarchy": [
            {"level": 1, "title": "Ⅰ. 들어가며", "start_page": 2},
            {"level": 2, "title": "가. TCDH와 CLS INFRA 펠로우십 소개", "start_page": 2},
            {"level": 2, "title": "나. 대표 연구 프로젝트(MiMoText)", "start_page": 4},
            {"level": 1, "title": "Ⅱ. 디지털인문학에서의 데이터의 유형", "start_page": 5},
            {"level": 2, "title": "가. 빅데이터와 스마트 데이터", "start_page": 6},
            {"level": 2, "title": "나. 빅데이터와 한국의 디지털인문학 연구", "start_page": 7},
            {"level": 1, "title": "Ⅲ. 스마트 빅데이터 구축을 위한 제언", "start_page": 8},
            {"level": 1, "title": "Ⅳ. 나오며", "start_page": 10},
            {"level": 1, "title": "참고문헌", "start_page": 12},
        ],
        "running_hf_patterns": [
            r"\d+\s+Digital\+Humanities\s+Vol\.30",
            r"디지털인문학의 미래,\s*스마트 빅데이터:.*펠로우 후기\s*\d*",
            r"^\s*\d{1,3}\s*$",
        ],
        "running_hf_details": [
            {
                "kind": "header_even",
                "pattern": r"\d+\s+Digital\+Humanities\s+Vol\.30",
                "literal_examples": ["58 Digital+Humanities Vol.30", "60 Digital+Humanities Vol.30"],
                "pages": [2, 4, 6, 8, 10, 12, 14],
            },
            {
                "kind": "header_odd",
                "pattern": r"디지털인문학의 미래,\s*스마트 빅데이터:.*펠로우 후기\s*\d*",
                "literal_examples": ["디지털인문학의 미래, 스마트 빅데이터: 독일 트리어 디지털인문학 센터 CLS 연구 펠로우 후기 59"],
                "pages": [3, 5, 7, 9, 11, 13],
            },
        ],
        "min_expected_figures": 2,
        "min_expected_tables": 2,
        "expected_footnotes": 14,
        "sample_cross_page_seams": [
            {
                "id": "seam_p2_p3",
                "page_from": 2,
                "page_to": 3,
                "tail": "이러한 맥락에서, 대한민국이 2025년부터 아시아 최초",
                "head": "로 호라이즌 유럽의 준회원국 지위를 획득한 것은 큰 의미를 지닌다.",
            },
            {
                "id": "seam_p4_p5",
                "page_from": 4,
                "page_to": 5,
                "tail": "MiMoText에는 문학 관련 학술 자료(논문, 단행본",
                "head": "등)에 대한 간단한 메타데이터(저자, 제목, 발행연도 등)가 포함되어 있는데",
            },
            {
                "id": "seam_p5_p6",
                "page_from": 5,
                "page_to": 6,
                "tail": "그의 논문을 찾아 읽어보니, 쇼흐 교수가 주창한 스마트 데이터와",
                "head": "스마트 빅데이터로의 전환이야말로 이번 독일 연수를 관통하는 핵심 키워드였다.",
            },
            {
                "id": "seam_p7_p8",
                "page_from": 7,
                "page_to": 8,
                "tail": "성균관대학교 대동문화연구원의 호적데이터 전산화 프로젝트(호적DB)는",
                "head": "'스마트 빅데이터'의 좋은 예시라고 할 수 있다.",
            },
            {
                "id": "seam_p8_p9",
                "page_from": 8,
                "page_to": 9,
                "tail": "스마트 빅데이터는 다른 데이터베이스와의 연결을 고려하여 구축해야 한다. 이를",
                "head": "위해서는 최소한 CSV, JSON, XML과 같은 3단계 이상의 포맷을 채택해야 하며",
            },
            {
                "id": "seam_p10_p11",
                "page_from": 10,
                "page_to": 11,
                "tail": "해외 DH 연구기관에서의 직접적인 연구 경험은 매우 귀중한 자산이 된다. 최신",
                "head": "연구 동향을 파악하고 국제적 연구 네트워크를 구축함으로써",
            },
        ],
        "negative_non_stitch_seams": [
            {
                "id": "neg_p3_p4",
                "page_from": 3,
                "page_to": 4,
                "tail": "직접 연락하여 연구 펠로우 지원을 타진했고 다행히 합격할 수 있었다.",
                "head": "TCDH는 \"인문학 전자 목록 및 출판 프로세스를 위한 역량 센터\"라는 명칭으로 설립되었다.",
                "should_stitch": False,
            },
            {
                "id": "neg_p6_p7",
                "page_from": 6,
                "page_to": 7,
                "tail": "이는 인문학 연구에서 데이터의 규모와 정밀도를 모두 확보하여 더욱 심도 있고 포괄적인 분석을 가능하게 한다.",
                "head": "예를 들어, 셰익스피어의 작품을 연구하는 경우를 생각해보자.",
                "should_stitch": False,
            },
            {
                "id": "neg_p9_p10",
                "page_from": 9,
                "page_to": 10,
                "tail": "RAG는 LLM에 외부 지식베이스를 연동하여 더욱 정확하고 풍부한 정보를 가능케 한다(Lewis et al., 2020).",
                "head": "국내 DH 연구자들도 이러한 기술의 중요성을 인식하고 있다.",
                "should_stitch": False,
            },
        ],
        "footnote_pairs": [
            {"id": "fn1", "marker": "1)", "page": 2, "definition": "https://tcdh.uni-trier.de/"},
            {"id": "fn2", "marker": "2)", "page": 2, "definition": "https://clsinfra.io/"},
            {"id": "fn3", "marker": "3)", "page": 3, "definition": "지금까지 뽑힌 연구 펠로우 목록은 다음을 참고할 것. https://clsinfra.io/opportunities/tnafellowships/"},
            {"id": "fn5", "marker": "5)", "page": 4, "definition": "https://mimotext.uni-trier.de/"},
            {"id": "fn10", "marker": "10)", "page": 4, "definition": "https://openalex.org/"},
            {"id": "fn12", "marker": "12)", "page": 7, "definition": "https://skb.skku.edu/ddmh/db/intro.do"},
        ],
        "critical_numeric_tokens": ["2015", "2024", "2025", "2027", "130", "48", "1751", "1800", "200", "72", "2013", "2020", "2023"],
        "reference_text_pages": [
            {
                "page_num": 1,
                "text": (
                    "이 글은 독일 트리어 디지털인문학 센터(TCDH)에서의 연구 펠로우십 경험을 바탕으로, 디지털인문학(DH) 연구의 새로운 패러다임인 \"스마트 빅데이터\" 개념을 소개하고 한국 DH 연구의 발전 방향을 제시한다. 최근 한국의 DH 연구에서 빅데이터 활용이 증가하는 추세이나, 데이터의 질적 수준과 인문학적 특성에 대한 고려가 부족하다는 우려가 제기되고 있다. 이에 대한 대안으로 스마트 빅데이터 개념을 제안하며, 이는 빅데이터의 규모와 다양성, 스마트 데이터의 질적 우수성을 결합한 것이다. 이 연구는 고급 기계가독형 데이터 포맷의 도입과 인공지능 기술, 특히 대규모 언어 모델(LLM)과 검색 증강 생성(RAG)을 활용한 스마트 빅데이터 구축 방안을 제시한다. 또한 해외 DH 연구 경험의 중요성을 강조하면서, 한국 인문학의 고유한 맥락을 고려한 창조적 수용과 발전의 필요성을 주장한다."
                ),
            },
            {
                "page_num": 2,
                "text": (
                    "지난 10년간, 2015년 석사과정을 시작한 이래로 2024년 현재에 이르기까지 나는 디지털인문학을 연구하고 교육해왔다. 남들보다 일찍 디지털인문학 공부를 시작했다는 이유로 국내외 디지털인문학 연구사례를 소개하는 강연과 발표를 자주 하게 되었다. 그 자리에서 늘 제기되는 질문은 국내 디지털인문학(이하 DH)과 비교했을 때, 해외는 얼마나 더 앞선 연구를 하고 있느냐는 것이었다.\n"
                    "2023년 가을부터 해외에서 DH 연구 경력을 쌓고자 여러 기관을 조사하고 지원을 반복했다. 주로 1년 내외의 박사후 연구원이나 6개월 미만의 펠로우 및 방문연구자 프로그램에 지원했는데, 우연히 CLS INFRA(Computational Literary Studies Infrastructure, 전산문학연구 인프라) 프로그램을 알게 되었다."
                ),
            },
            {
                "page_num": 7,
                "text": (
                    "이러한 접근은 셰익스피어 작품의 언어적 특성, 주제의 고유성, 다른 작가들과의 관계 등을 더욱 깊이 있고 광범위하게 이해할 수 있게 해준다. 즉 스마트 빅데이터는 빅데이터의 규모와 다양성, 스마트 데이터의 질적 수준을 동시에 확보한 데이터를 가리킨다. 즉, 대규모 데이터를 수집하되 체계적인 메타데이터와 주석을 통해 품질을 높이는 것이 핵심이다.\n"
                    "최근 한국의 DH 연구는 주로 빅데이터의 관점에서 접근되어 왔다. 비록 현재는 인공지능이라는 새로운 '시대정신'으로 초점이 이동하고 있지만, 대량의 데이터를 수집하고 처리하는 것이 DH 연구에서 매우 중요시되어 온 것은 사실이다."
                ),
            },
            {
                "page_num": 10,
                "text": (
                    "국내 DH 연구자들도 이러한 기술의 중요성을 인식하고 있다. 김현(2023)은 온톨로지 기반의 시맨틱 데이터 편찬이 인공지능, 특히 LLM과 함께 발전해야 함을 강조하였다. 그는 협업을 통해 구축한 지식 그래프를 LLM에 학습시켜 활용하는 것이 인문지식의 디지털 큐레이션 교육의 미래 방향이라고 제시하였다.\n"
                    "이 글은 독일 TCDH에서의 연구 펠로우 경험을 토대로, 스마트 빅데이터라는 새로운 데이터 패러다임을 소개하고 이를 통해 한국 DH 연구의 현주소와 나아갈 방향을 짚어보고자 했다."
                ),
            },
            {
                "page_num": 14,
                "text": (
                    "This paper introduces the concept of \"smart big data\" as a new paradigm in Digital Humanities (DH) research, based on the author's fellowship experience at the Trier Center for Digital Humanities (TCDH) in Germany. It addresses the current trend of increasing big data utilization in Korean DH research, while highlighting concerns about the lack of consideration for data quality and humanistic characteristics."
                ),
            },
        ],
    },
    "v2t_real_ko_civdef_scan": {
        "expected_chapters": [
            "제1장 전쟁없이 하는 방위",
            "방어의 필요성",
            "민간주도의 방위 (Civilian-based Defense)",
            "역사에 나타난 원형들",
            "쿠데타에 저항했던 즉흥적인 투쟁들",
        ],
        "toc_hierarchy": [
            {"level": 1, "title": "제1장 전쟁없이 하는 방위", "start_page": 1},
            {"level": 2, "title": "방어의 필요성", "start_page": 1},
            {"level": 2, "title": "민간주도의 방위 (Civilian-based Defense)", "start_page": 6},
            {"level": 2, "title": "역사에 나타난 원형들", "start_page": 8},
            {"level": 2, "title": "쿠데타에 저항했던 즉흥적인 투쟁들", "start_page": 12},
        ],
        "running_hf_patterns": [
            r"—\s*\d+\s*—",
            r"^\s*[-–—]?\s*\d{1,3}\s*[-–—]?\s*$",
        ],
        "running_hf_details": [
            {
                "kind": "footer_folio",
                "pattern": r"—\s*\d+\s*—",
                "literal_examples": ["— 19 —", "— 20 —", "— 24 —", "— 30 —"],
                "pages": list(range(1, 13)),
            },
        ],
        "min_expected_figures": 0,
        "min_expected_tables": 0,
        "expected_footnotes": 0,
        "sample_cross_page_seams": [
            {
                "id": "seam_p2_p3",
                "page_from": 2,
                "page_to": 3,
                "tail": "전체 사회가 군사적 행동을 하거나 준비하는 데 참여함을 거부해야",
                "head": "한다고 주장한다. 이 두 종류의 극단적인 견해들외에도",
            },
            {
                "id": "seam_p5_p6",
                "page_from": 5,
                "page_to": 6,
                "tail": "수단을 대신하는 경우가 있었",
                "head": "다. 따라서 비군사적 투쟁의 가능성을 어떻게 개발함으로써",
            },
            {
                "id": "seam_p8_p9",
                "page_from": 8,
                "page_to": 9,
                "tail": "1956년, 1970-71년, 그리고 1976년의 폴란드 운동 : 독립노조와 정치",
                "head": "민주화를 위한 1980-89년의 폴란드 노동자운동",
            },
            {
                "id": "seam_p9_p10",
                "page_from": 9,
                "page_to": 10,
                "tail": "6월 4일의 잔인한 대학살은 공산당 지도부가 이 비폭력 저항을 얼마나",
                "head": "심각하게 생각하였는가를 입증하는 동시에 비폭력행위를 조직하는",
            },
        ],
        "negative_non_stitch_seams": [
            {
                "id": "neg_p11_p12",
                "page_from": 11,
                "page_to": 12,
                "tail": "또한 이러한 사례들이 그런분쟁의 진행과정이나 문제점에 관한 중요한 지식을 제공한다.",
                "head": "쿠데타에 저항했던 즉흥적인",
                "should_stitch": False,
            },
        ],
        "footnote_pairs": [],
        "critical_numeric_tokens": ["1956", "1970", "1976", "1980", "1989", "1940", "1945", "1917", "1922", "1957", "1978", "1981"],
        "reference_text_pages": [
            {
                "page_num": 3,
                "text": (
                    "이 책은 그런 다양한 견해들 중에서 어느 한 견해를 옹호하려는 것은 아니다.\n"
                    "어떤 사람은 군부대를 오로지 방어적인 형태로 재구성하자고 주장해 왔다. 스위스에 무기 및 전략계획도 전적으로 방어적 목적에 맞도록 개발되어 있어서 침략자의 영토를 반격할 능력도, 준비도 갖추고 있지 않다."
                ),
            },
            {
                "page_num": 5,
                "text": (
                    "그러므로 군사력에 의존하는 방어적 방위는 억지 혹은 방위와 현존 군사기술 사이의 딜레마에 대한 만족할 만한 해결책이 되지 못한다. 군사적 수단 전반에 대한 우리의 견해가 어떠하든간에, 외부의 침략이나 국내의 권력탈취를 억제하고 방어하려는 사회의 요구를 충족시키기 위해 어떠한 비군사적 수단이 존재하는지 혹은 개발될 수 있는지를 알아보는 것은 매우 바람직하다."
                ),
            },
            {
                "page_num": 6,
                "text": (
                    "이와 같은 방위 정책을 미국에서는 민간주도의 방위(civilian-based defense)라 하며 유럽에서는 흔히 시민방위(civilian defense) 또는 사회적 방위(social defense) 라고 부르고 있다. 이런 용어는 민간인의 투쟁수단을 사용하는 민간인에 의한 방위를 의미한다. 이것은 외국군대의 침략이나 점령, 국내의 권력탈취를 억제하거나 실패하게 만드는 정책이다."
                ),
            },
            {
                "page_num": 10,
                "text": (
                    "1989년 말에 비폭력적 혁명은 놀라운 속도로 동독, 체코슬로바키아, 불가리아를 뒤흔들었으며, 결국 이들 국가에서 공산당 통치가 끝나고 말았다(그리고 종국적으로 동독이 해체되어 서독과 재통합되었다).\n"
                    "1980년대 후반 이후 소련내에서 일어난 민족독립운동들은 주로 비폭력 수단을 이용하여 공산당의 정통성과 모스크바의 통제력을 약화시켜 나갔다."
                ),
            },
            {
                "page_num": 12,
                "text": (
                    "여기서 기술되는 쿠데타에 저항하는 시민투쟁의 두 가지 사례는 매우 다른 내용을 지니고 있다. 그러나 둘 다 모두 정통성을 가진 정부가 일반 민중이나 공무원 또는 정규군의 비폭력 행위를 통해서 유지될 수가 있다는 것을 보여준다. 독일과 프랑스의 사례들도 많은 것 중 한 가지 사례만 든 것이다."
                ),
            },
        ],
    },
}


REAL_PUBLIC_SPECS: list[dict[str, Any]] = [
    # ===================== DEV REAL_PUBLIC (8 books: 4 KO, 1 EN, 1 JA, 1 ZH-Hans, 1 ZH-Hant) =====================
    {
        "book_id": "v2d_real_ko_phwr_workforce",
        "split": "dev",
        "lang": "ko",
        "track": "real_public",
        "title": "코로나바이러스감염증-19 유행 전후 지역 감염병 대응 인력 현황",
        "publisher": "KDCA 질병관리청 (PHWR Vol.18 No.1, 2025)",
        "license": "CC BY 4.0",
        "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.1.1",
        "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.1.1",
        "layout_profile": "real_ko_2col_gov_journal",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": None,  # 16p full
        "extra_hf_patterns": [r"www\.phwr\.org", r"Vol\.?\s*18,?\s*No\.?\s*1,?\s*2025", r"^\s*\d{1,4}\s*$"],
        "curated_chapters": [
            "초 록",
            "1. 조사 개요",
            "2. 주요 조사 내용",
            "1. 광역지방자치단체 현황",
            "2. 기초지방자치단체(보건소) 현황",
            "Introduction",
            "Methods",
            "Results",
            "Discussion",
        ],
    },
    {
        "book_id": "v2d_real_ko_local_creators",
        "split": "dev",
        "lang": "ko",
        "track": "real_public",
        "title": "지역 활성화에 기여하는 로컬크리에이터에 관한 연구: 지역성과 역량을 중심으로",
        "publisher": "Zenodo 19130238 (박사학위논문, 2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.19130238",
        "zenodo_id": 19130238,
        "layout_profile": "real_ko_thesis_1col",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (11, 24),  # 14p body chapters slice (skips blank/frontmatter)
        "extra_hf_patterns": [r"^\s*[-–—]?\s*[ivxlcdm\d]{1,4}\s*[-–—]?\s*$"],
        "curated_chapters": [
            "제1장 서론",
            "제1절 연구 배경 및 연구 목적",
            "1. 연구 배경",
            "2. 연구 목적",
        ],
    },
    {
        "book_id": "v2d_real_ko_phwr_walk_scan",
        "split": "dev",
        "lang": "ko",
        "track": "real_public",
        "title": "건강의 사회적 결정요인 모형을 적용한 지역사회 걷기실천율 개선을 위한 중재 사례",
        "publisher": "KDCA 질병관리청 (PHWR Vol.18 No.2, 2025)",
        "license": "CC BY 4.0",
        "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.2.1",
        "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.2.1",
        "layout_profile": "real_ko_2col_scan",
        "scan_authenticity": "real_layout_rasterized",
        "is_scanned": True,
        "scan_params": {"dpi": 190, "skew_deg": 1.15, "jitter_deg": 0.3, "noise_std": 2.6, "vignette": 0.08, "seed": 202621},
        "slice_pages": None,  # 14p full
        "extra_hf_patterns": [r"www\.phwr\.org", r"Vol\.?\s*18,?\s*No\.?\s*2,?\s*2025", r"^\s*\d{1,4}\s*$"],
        "curated_chapters": [
            "초 록",
            "서 론",
            "방 법",
            "결 과",
            "논 의",
            "Introduction",
            "Methods",
            "Results",
            "Discussion",
        ],
    },
    {
        "book_id": "v2d_real_ko_healing_agri_scan",
        "split": "dev",
        "lang": "ko",
        "track": "real_public",
        "title": "지역농촌진흥기관을 위한 치유농업 역량개발 교육과정 개발",
        "publisher": "Zenodo 23966028 (한국치유복지농업진흥원, 2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.23966028",
        "zenodo_id": 23966028,
        "layout_profile": "real_ko_report_scan",
        "scan_authenticity": "real_layout_rasterized",
        "is_scanned": True,
        "scan_params": {"dpi": 200, "skew_deg": -1.25, "jitter_deg": 0.35, "noise_std": 3.0, "vignette": 0.09, "seed": 202622},
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [
            r"자연치유와\s*심리사회연구",
            r"^\s*[-–—]?\s*\d{1,3}\s*[-–—]?\s*$",
        ],
        "curated_chapters": [
            "서론",
            "연구방법",
            "연구 설계",
            "연구 절차",
            "연구 대상",
        ],
    },
    {
        "book_id": "v2d_real_en_sae_annot",
        "split": "dev",
        "lang": "en",
        "track": "real_public",
        "title": "Executable Annotations of SAE Features",
        "publisher": "arXiv:2612.29416 (ICLR 2027)",
        "license": "CC BY 4.0",
        "landing_url": "https://arxiv.org/abs/2612.29416",
        "source_url": "https://arxiv.org/pdf/2612.29416.pdf",
        "layout_profile": "real_en_iclr_paper",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p main paper
        "extra_hf_patterns": [r"Published as a conference paper at ICLR", r"^\s*\d{1,2}\s*$"],
    },
    {
        "book_id": "v2d_real_ja_vqa_gaze",
        "split": "dev",
        "lang": "ja",
        "track": "real_public",
        "title": "Visual Question Answering における視線情報を用いた質問の曖昧性解消",
        "publisher": "J-STAGE 自然言語処理 Vol.32 No.1 (jnlp/32/1/32_3)",
        "license": "CC BY 4.0",
        "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/32/1/32_3/_article/-char/ja",
        "source_url": "https://www.jstage.jst.go.jp/article/jnlp/32/1/32_3/_pdf/-char/ja",
        "layout_profile": "real_ja_nlp_journal",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [
            r"自然言語処理",
            r"Vol\.\s*32\s*No\.\s*1",
            r"March\s+2025",
            r"稲積，河野，湯口，川西，吉野",
            r"Visual\s+Question\s+Answering\s+における視線情報を用いた質問の曖昧性解消",
            r"^\s*\d{1,3}\s*$",
        ],
        "curated_chapters": [
            "はじめに",
            "関連研究",
            "LookVQA: 視線情報付き VQA データセット",
            "データ収集",
        ],
    },
    {
        "book_id": "v2d_real_zhs_pubchoice",
        "split": "dev",
        "lang": "zh_hans",
        "track": "real_public",
        "title": "量子公共选择理论：不确定性时代的政治决策范式革命",
        "publisher": "Zenodo 20098330 (汕头大学, 2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.20098330",
        "zenodo_id": 20098330,
        "layout_profile": "real_zhs_academic_monograph",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [r"^\s*\d{1,3}\s*$"],
    },
    {
        "book_id": "v2d_real_zht_steel_asean",
        "split": "dev",
        "lang": "zh_hant",
        "track": "real_public",
        "title": "超越依賴與互賴：台灣與東協鋼鐵產業連結的政治經濟分析",
        "publisher": "Zenodo 13957799 (戴萬平・劉一郎)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.13957799",
        "zenodo_id": 13957799,
        "layout_profile": "real_zht_policy_monograph",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [r"超越依賴與互賴", r"貿易政策論叢", r"^\s*\d{1,3}\s*$"],
        "curated_chapters": [
            "壹、前言",
            "貳、越南鋼鐵產業的「依賴發展」",
            "一、透過保護政策吸引外資",
            "二、設立貿易障礙",
        ],
    },
    # ===================== TEST REAL_PUBLIC (SEALED, 8 books: 4 KO [incl. 2 authentic 0-char scans!], 1 EN, 1 JA, 1 ZH-Hans, 1 ZH-Hant) =====================
    {
        "book_id": "v2t_real_ko_phwr_hcv",
        "split": "test",
        "lang": "ko",
        "track": "real_public",
        "title": "부산광역시, 울산광역시, 경상남도 지역의 C형간염 발생 현황 및 특성, 2018–2023년",
        "publisher": "KDCA 질병관리청 (PHWR Vol.18 No.6, 2025)",
        "license": "CC BY 4.0",
        "landing_url": "https://www.phwr.org/journal/view.html?doi=10.56786/PHWR.2025.18.6.1",
        "source_url": "https://www.phwr.org/journal/download_pdf.php?doi=10.56786/PHWR.2025.18.6.1",
        "layout_profile": "real_ko_2col_gov_journal",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": None,  # 19p full
        "extra_hf_patterns": [r"www\.phwr\.org", r"Vol\.?\s*18,?\s*No\.?\s*6,?\s*2025", r"^\s*\d{1,4}\s*$"],
        "curated_chapters": [
            "초 록",
            "1. 신고 기준",
            "2. 분석 대상",
            "3. 분석 방법",
            "1. 경남권 지역 C형간염 인구학적 특성",
            "2. 경남권 지역 C형간염 임상적 특성",
            "3. 경남권 지역 C형간염 발생 추이",
            "Introduction",
            "Methods",
            "Results",
            "Discussion",
        ],
    },
    {
        "book_id": "v2t_real_ko_teacher_rights",
        "split": "test",
        "lang": "ko",
        "track": "real_public",
        "title": "교사 정치기본권에 관한 종합 연구 (제1장 서론 및 선행연구)",
        "publisher": "Zenodo 22925309 (정책연구원, 2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.22925309",
        "zenodo_id": 22925309,
        "layout_profile": "real_ko_policy_monograph",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (21, 34),  # 14p clean body chapter slice
        "extra_hf_patterns": [r"교사 정치기본권에 관한 종합 연구", r"^\s*서론\s*$", r"^\s*\d{1,3}\s*$"],
        "curated_chapters": [
            "제1장 서론",
            "제1절 연구의 배경과 문제 제기",
            "제2절 선행연구 검토",
        ],
    },
    {
        "book_id": "v2t_real_ko_dh_trier_scan",
        "split": "test",
        "lang": "ko",
        "track": "real_public",
        "title": "디지털인문학의 미래, 스마트 빅데이터: 독일 트리어 디지털인문학 센터 CLS 연구 펠로우 후기",
        "publisher": "Zenodo 13293696 (Digital+Humanities Vol.30, 김병준)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.13293696",
        "zenodo_id": 13293696,
        "layout_profile": "real_ko_authentic_image_only_journal",
        "scan_authenticity": "authentic_real_scan",
        "is_scanned": True,
        "slice_pages": None,  # 14p full, authentic 0-char image-only PDF untouched!
        "curated_truth_key": "v2t_real_ko_dh_trier_scan",
    },
    {
        "book_id": "v2t_real_ko_civdef_scan",
        "split": "test",
        "lang": "ko",
        "track": "real_public",
        "title": "민간주도방위 제1장: 전쟁없이 하는 방위 (Gene Sharp 한국어판 1995)",
        "publisher": "Internet Archive (고려대 아세아문제연구소, 1995)",
        "license": "Public Domain Mark 1.0",
        "landing_url": "https://archive.org/details/Gene-Sharp_1990-Civilian-Based-Defense_korean",
        "source_url": "https://archive.org/download/Gene-Sharp_1990-Civilian-Based-Defense_korean/Gene-Sharp_1990_Civilian-Based-Defense_Korean.pdf",
        "layout_profile": "real_ko_authentic_flatbed_book_scan",
        "scan_authenticity": "authentic_real_scan",
        "is_scanned": True,
        "slice_pages": (16, 27),  # 12p Chapter 1 slice (printed pp. 19-30), authentic 1995 flatbed scan!
        "curated_truth_key": "v2t_real_ko_civdef_scan",
    },
    {
        "book_id": "v2t_real_en_crisp_cot",
        "split": "test",
        "lang": "en",
        "track": "real_public",
        "title": "CRISP: Validity Criteria for Intervention-Based Chain-of-Thought Faithfulness",
        "publisher": "arXiv:2612.29399 (2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://arxiv.org/abs/2612.29399",
        "source_url": "https://arxiv.org/pdf/2612.29399.pdf",
        "layout_profile": "real_en_arxiv_paper",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p main paper
        "extra_hf_patterns": [r"^\s*\d{1,2}\s*$"],
    },
    {
        "book_id": "v2t_real_ja_ner_uncert",
        "split": "test",
        "lang": "ja",
        "track": "real_public",
        "title": "データ拡張による固有表現抽出の不確実性推定",
        "publisher": "J-STAGE 自然言語処理 Vol.32 No.3 (jnlp/32/3/32_829)",
        "license": "CC BY 4.0",
        "landing_url": "https://www.jstage.jst.go.jp/article/jnlp/32/3/32_829/_article/-char/ja",
        "source_url": "https://www.jstage.jst.go.jp/article/jnlp/32/3/32_829/_pdf/-char/ja",
        "layout_profile": "real_ja_nlp_journal",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [
            r"自然言語処理",
            r"Vol\.\s*32\s*No\.\s*3",
            r"September\s+2025",
            r"橋本，上垣外，渡辺",
            r"データ拡張による固有表現抽出の不確実性推定",
            r"^\s*\d{1,3}\s*$",
        ],
        "curated_chapters": [
            "はじめに",
            "関連研究",
            "データ拡張",
            "実験設定",
        ],
    },
    {
        "book_id": "v2t_real_zhs_inst_econ",
        "split": "test",
        "lang": "zh_hans",
        "track": "real_public",
        "title": "制度：从“外生制度”到“量子制度”",
        "publisher": "Zenodo 20687421 (汕头大学, 2026)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.20687421",
        "zenodo_id": 20687421,
        "layout_profile": "real_zhs_academic_monograph",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": None,  # 13p full
        "extra_hf_patterns": [r"^\s*\d{1,3}\s*$"],
        "curated_chapters": [
            "一、传统制度理论的反思：外生、静态、孤立的“机械制度”",
            "二、量子制度理论的构建：内生、动态、关联的“量子制度”",
            "三、外生制度VS量子制度——制度理论的范式升级",
            "四、应用案例：量子制度视角下的中国制度改革解析",
            "五、研究结论与展望",
        ],
    },
    {
        "book_id": "v2t_real_zht_class_tw",
        "split": "test",
        "lang": "zh_hant",
        "track": "real_public",
        "title": "階級分析的隱沒：試論台灣政治經濟學討論之一側面",
        "publisher": "Zenodo 15429528 (邱士杰)",
        "license": "CC BY 4.0",
        "landing_url": "https://doi.org/10.5281/zenodo.15429528",
        "zenodo_id": 15429528,
        "layout_profile": "real_zht_academic_monograph",
        "scan_authenticity": "digital_native",
        "is_scanned": False,
        "slice_pages": (1, 12),  # 12p
        "extra_hf_patterns": [r"階級分析的隱沒", r"^\s*\d{1,3}\s*$"],
        "curated_chapters": [
            "第一節、「隱沒」的歷史背景：1986 年以前",
            "第二節、「過渡」進行時的論述：半封建政權論與資產階級革命性討論（1960-70 年代）",
            "第三節、「壟斷」出現後的爭論：反壟斷聯盟論與工農聯盟論的對話（1970-80 年代）",
        ],
    },
]
