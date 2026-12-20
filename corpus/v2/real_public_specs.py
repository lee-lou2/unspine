"""Dev-split Track B real public PDF specifications for Corpus v2.
Sealed test-split specs and curated truths are removed from git HEAD per A5 True sealing.
"""
from __future__ import annotations
from typing import Any

EXCLUDED_V1_AND_CAMPAIGN_TOKENS: tuple[str, ...] = ('PHWR.2025.18.45.3', 'PHWR.2025.18.38.1', 'PHWR.2025.18.11suppl.5', 'PHWR.2026.19.2.5', 'PHWR.2026.19.17.3', '2306.04607', '2502.18443', '2603.04205', '2402.06196', 'jnlp/33/2/33_591', 'jnlp/31/2/31_590', 'jnlp/30/4/30_1128', 'jnlp/32/4/32_1189', 'zenodo.23104146', 'zenodo.23611798', 'zenodo.22795712', 'zenodo.23323276', 'zenodo.23321203', 'zenodo.23611781', 'PHWR.2026.19.45.1', 'PHWR.2026.19.44.1', 'PHWR.2026.19.45.3', 'zenodo.8309280', 'zenodo.22339326', 'zenodo.17963127', 'zenodo.21333257', 'zenodo.21332887', '2607.13285', '2612.27941', '2604.19794', '2612.14510', '2612.27975', '2608.26742', 'gameoflifehowtop00shin', 'kybalionstudyofh00init', 'zenodo.5095171', 'zenodo.16963317', 'jnlp/33/4/33_1991', 'zenodo.19136073', 'zenodo.10652744', 'zenodo.13328721', 'jnlp/29/3/29_925', 'zenodo.21388943', 'zenodo.23230110', 'zenodo.6364006', 'zenodo.14675599', 'zenodo.8437350', 'zenodo.23387010', 'zenodo.14883077', 'zenodo.3518079', 'zenodo.24647867', 'zenodo.24657389', 'zenodo.24456099', 'zenodo.19280314', 'zenodo.24454949', 'zenodo.24249986', 'zenodo.24455107')

AUTHENTIC_SCAN_CURATED_TRUTH: dict[str, dict[str, Any]] = {}

REAL_PUBLIC_SPECS: list[dict[str, Any]] = [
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
        "slice_pages": None,
        "extra_hf_patterns": [
            "www\\.phwr\\.org",
            "Vol\\.?\\s*18,?\\s*No\\.?\\s*1,?\\s*2025",
            "^\\s*\\d{1,4}\\s*$"
        ],
        "curated_chapters": [
            "초 록",
            "1. 조사 개요",
            "2. 주요 조사 내용",
            "1. 광역지방자치단체 현황",
            "2. 기초지방자치단체(보건소) 현황",
            "Introduction",
            "Methods",
            "Results",
            "Discussion"
        ]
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
        "slice_pages": [
            11,
            24
        ],
        "extra_hf_patterns": [
            "^\\s*[-–—]?\\s*[ivxlcdm\\d]{1,4}\\s*[-–—]?\\s*$"
        ],
        "curated_chapters": [
            "제1장 서론",
            "제1절 연구 배경 및 연구 목적",
            "1. 연구 배경",
            "2. 연구 목적"
        ]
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
        "scan_params": {
            "dpi": 190,
            "skew_deg": 1.15,
            "jitter_deg": 0.3,
            "noise_std": 2.6,
            "vignette": 0.08,
            "seed": 202621
        },
        "slice_pages": None,
        "extra_hf_patterns": [
            "www\\.phwr\\.org",
            "Vol\\.?\\s*18,?\\s*No\\.?\\s*2,?\\s*2025",
            "^\\s*\\d{1,4}\\s*$"
        ],
        "curated_chapters": [
            "초 록",
            "서 론",
            "방 법",
            "결 과",
            "논 의",
            "Introduction",
            "Methods",
            "Results",
            "Discussion"
        ]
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
        "scan_params": {
            "dpi": 200,
            "skew_deg": -1.25,
            "jitter_deg": 0.35,
            "noise_std": 3.0,
            "vignette": 0.09,
            "seed": 202622
        },
        "slice_pages": [
            1,
            12
        ],
        "extra_hf_patterns": [
            "자연치유와\\s*심리사회연구",
            "^\\s*[-–—]?\\s*\\d{1,3}\\s*[-–—]?\\s*$"
        ],
        "curated_chapters": [
            "서론",
            "연구방법",
            "연구 설계",
            "연구 절차",
            "연구 대상"
        ]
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
        "slice_pages": [
            1,
            12
        ],
        "extra_hf_patterns": [
            "Published as a conference paper at ICLR",
            "^\\s*\\d{1,2}\\s*$"
        ]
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
        "slice_pages": [
            1,
            12
        ],
        "extra_hf_patterns": [
            "自然言語処理",
            "Vol\\.\\s*32\\s*No\\.\\s*1",
            "March\\s+2025",
            "稲積，河野，湯口，川西，吉野",
            "Visual\\s+Question\\s+Answering\\s+における視線情報を用いた質問の曖昧性解消",
            "^\\s*\\d{1,3}\\s*$"
        ],
        "curated_chapters": [
            "はじめに",
            "関連研究",
            "LookVQA: 視線情報付き VQA データセット",
            "データ収集"
        ]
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
        "slice_pages": [
            1,
            12
        ],
        "extra_hf_patterns": [
            "^\\s*\\d{1,3}\\s*$"
        ]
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
        "slice_pages": [
            1,
            12
        ],
        "extra_hf_patterns": [
            "超越依賴與互賴",
            "貿易政策論叢",
            "^\\s*\\d{1,3}\\s*$"
        ],
        "curated_chapters": [
            "壹、前言",
            "貳、越南鋼鐵產業的「依賴發展」",
            "一、透過保護政策吸引外資",
            "二、設立貿易障礙"
        ]
    }
]
