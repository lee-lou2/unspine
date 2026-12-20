"""Additional chapters for dev-split EN/JA/ZH synthetic books.
Sealed test-split content is excluded from git HEAD per A5 True sealing.
"""
from __future__ import annotations
from typing import Any

INTL_EXTRA_CHAPTERS: dict[str, list[dict[str, Any]]] = {
    "v2d_en_acad_2col": [
        {
            "title": "4. Theoretical Complexity Bounds and Calibration",
            "sections": [
                {
                    "title": "4.1 Probabilistic Interval Calibration Under Extreme Floods",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Deterministic hydrographs alone are insufficient for reservoir spillway release authorization, where operators weigh asymmetric damages between downstream levee overtopping and premature agricultural water depletion. We extend the HydroRoute mass-conserving decoder to emit nine conditional quantiles spanning the 5th through 95th percentiles trained via pinball loss coupled with monotonic non-crossing constraints. Across the 418 test catchments, 90% prediction intervals achieved 89.3% empirical coverage during ordinary flow regimes and 86.1% coverage during top-1% flood peaks, outperforming Monte Carlo dropout ensembles (78.4% peak coverage) while requiring only a single forward pass."
                        },
                        {
                            "kind": "p",
                            "text": "Post-hoc reliability diagrams reveal that entropy-gated landmarks sharply narrow epistemic uncertainty intervals immediately after convective rain cells cross headwater radar grids, whereas fixed-stride sparse transformers maintain overly wide 72-hour bands because they miss the exact storm entry timestamp. Decision-theoretic utility audits conducted with three regional river authorities confirmed a 22.8% reduction in unnecessary flood-wall evacuations without missing a single bankfull exceedance event.",
                            "footnotes": [
                                {
                                    "marker": "4",
                                    "body": "Quantile crossing violations were eliminated structurally by predicting the median plus positive softplus increments for upper and lower quantile offsets."
                                }
                            ]
                        },
                        {
                            "kind": "p",
                            "text": "From an asymptotic memory perspective, standard flash-attention kernels still incur O(L^2) arithmetic work even when reducing HBM materialization. Because HydroRoute restricts every query token strictly to w = 48 local neighbors and m = 32 globally routed landmarks, both wall-clock FLOPs and KV-cache bytes scale strictly linearly as O(L(w+m)). At L = 2,160 hours (90 full days of hourly forcing), HydroRoute completes a full 168-hour multi-quantile forecast in 39.4 milliseconds on a single consumer laptop GPU drawing under 45 watts."
                        }
                    ]
                },
                {
                    "title": "4.2 Related Work and Reproducibility Statement",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Prior hydrology machine learning efforts progressed from basin-specific recurrent networks to entity-aware LSTMs conditioned on static catchment attributes and graph neural networks aligned along dendritic river reaches. Parallel advances in long-context sequence modeling explored sliding-window attention, low-rank linear kernels, and content-based hashing. HydroRoute bridges both lines of inquiry by anchoring sparse global memory directly to physically meaningful precipitation entropy rather than unconstrained learned hash buckets."
                        },
                        {
                            "kind": "p",
                            "text": "To foster transparent comparison across environmental modeling communities, we release standardized catchment split manifests, deterministic preprocessing scripts, unit-tested mass-balance diagnostics, and trained checkpoint weights under an open permissive license. Future deployments will integrate coupled groundwater-aquifer head telemetry and multi-model meteorological ensemble inputs to further extend reliable seasonal drought lead times beyond 30 days."
                        },
                        {
                            "kind": "p",
                            "text": "Extended sensitivity sweeps across four regional river agencies further confirmed that HydroRoute maintains stable calibration when retrained with quarterly gauge telemetry updates requiring under 18 minutes of single-GPU fine-tuning. Even when 25% of upstream rain gauges drop offline during severe typhoon windstorms, entropy-gated radar-pixel fusion keeps 72-hour flood-stage RMSE within 0.14 meters, satisfying operational warning thresholds without manual parameter retuning."
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_en_book_1col": [
        {
            "title": "Chapter 4: Legacy of the Sub-Arctic Sounding Ledgers",
            "sections": [
                {
                    "title": "I. Winter Watch Logs and Barometric Cartography",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "For nearly two decades after the circumpolar circuit went into commercial service, the daily maintenance logs kept by isolated relay operators formed an inadvertent geophysical observatory spanning thirty degrees of longitude. Every noon Greenwich time, each stationmaster stepped onto the snow-packed porch to read a sling psychrometer, measure snow crust thickness against a cedar stake, and tap six digits of barometric pressure down the humming iron line toward Aberdeen."
                        },
                        {
                            "kind": "p",
                            "text": "When shipping underwriters in Glasgow compiled those dispatches into seasonal storm atlases in 1897, they discovered that sudden barometric drops registered at the western spruce outposts reliably foretold severe North Atlantic gales fifty-four hours before gale-force winds reached the Hebrides. Coal steamers adjusted departure schedules accordingly, cutting winter vessel losses along the northern grain lanes by nearly one third within five years.",
                            "footnotes": [
                                {
                                    "marker": "4",
                                    "body": "The original bound leather sounding ledgers of the Borealis (1872–1889) were deposited in the Edinburgh Hydrographic Archive in 1904."
                                }
                            ]
                        },
                        {
                            "kind": "p",
                            "text": "Even the retired cable schooner Borealis found a quiet second vocation as a hydrographic training vessel, carrying apprentice electricians out over the Faroe trenches each June to practice grappling sunken wires and splicing gutta-percha joints in heavy swells. Edward Bellamy, grown silver-haired by 1898, still insisted that every young engineer learn to read the trembling reflection of a mirror galvanometer before touching modern automated syphon recorders."
                        }
                    ]
                },
                {
                    "title": "II. Copper Threads Beneath Modern Seas",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Long after radio transmitters spanned the oceans and fiber-optic repeaters replaced armored copper conductors along those very same abyssal canyons, marine surveyors mapping routes for twenty-first-century trans-Atlantic lightwave cables still consult the bathymetric cross-sections Bellamy sketched beside oil lamps aboard the Borealis. The basalt shoals and iceberg-scoured banks he charted through fog and sleet remain unchanged upon the ocean floor."
                        },
                        {
                            "kind": "p",
                            "text": "Human ingenuity often celebrates the moment a grand system switches on, yet forgets the quiet craft of keeping fragile lines alive through dark winters. Those forgotten operators trimming kerosene wicks inside turf-banked huts remind every generation of builders that global connection rests ultimately upon local patience, honest instruments, and steadfast stewardship."
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_en_degraded_scan": [
        {
            "title": "4. Debris-Covered Termini and Subglacial Hydrology",
            "sections": [
                {
                    "title": "4.1 Thermal Insulation vs. Melt Enhancement Thresholds",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Downstream tongues of many high-relief alpine glaciers accumulate thick mantles of rockfall granite and moraine clasts that fundamentally alter surface energy balance. Following the classic Ostrem curve, a thin dusting of dark rock debris (0.5 to 2.5 centimeters) lowers surface albedo from 0.38 to 0.14 and accelerates ice melt by up to 42% compared to clean bare ice. Conversely, continuous debris blankets exceeding 6 centimeters thick insulate underlying ice from shortwave radiation, cutting daily ablation rates by 55% to 78%."
                        },
                        {
                            "kind": "p",
                            "text": "Field crews quantifying debris-covered mass loss cannot extrapolate point stakes linearly across hummocky ice cliffs and supraglacial ponds. Although bare ice cliffs occupy barely 4.8% of total debris-mantled planimetric area, thermal infrared UAV surveys demonstrate that steep exposed cliff faces and pond margins account for 26% to 34% of total tongue-wide melt volume during July and August.",
                            "footnotes": [
                                {
                                    "marker": "3",
                                    "body": "Debris thickness probing uses graduated steel rods at 15-meter grid nodes paired with ground-penetrating radar (400 MHz) where clast diameters exceed 20 cm."
                                }
                            ]
                        },
                        {
                            "kind": "p",
                            "text": "Subglacial drainage networks evolve dramatically each spring from distributed high-pressure linked cavities into efficient low-pressure Rothlisberger channels carved upward into basal ice. Dye-tracing experiments using 150 grams of fluorescent Rhodamine WT injected into upper moulins confirm transit velocities accelerating from 0.18 meters per second in May to 1.12 meters per second by late July, directly modulating basal sliding velocities recorded by dual-frequency GNSS rovers."
                        }
                    ]
                },
                {
                    "title": "4.2 High-Mountain Hazard Monitoring (GLOFs)",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Rapid terminus retreat behind unstable ice-cored moraine dams creates proglacial lakes capable of triggering catastrophic Glacial Lake Outburst Floods (GLOFs). Standard surveillance protocols pair weekly Sentinel-1 SAR coherence checks with in-situ lake-level pressure transducers and acoustic rockfall geophones mounted along destabilized lateral valley walls."
                        },
                        {
                            "kind": "p",
                            "text": "Early-warning sirens installed in downstream alpine villages trigger automatically whenever lake stage drops more than 0.25 meters within ten minutes accompanied by elevated seismic tremor along the moraine spillway, granting residents 18 to 35 minutes of life-saving evacuation lead time."
                        }
                    ]
                }
            ]
        },
        {
            "title": "5. Quality Assurance, Archiving, and Metadata Standards",
            "sections": [
                {
                    "title": "5.1 World Glacier Monitoring Service (WGMS) Submission Format",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "Every annual mass-balance campaign concludes only when raw field books, GNSS stake coordinates, density pit logs, and error budgets are ingested into open FAIR repositories compatible with WGMS Fluctuations of Glaciers (FoG) schemas. Uncertainties must be propagated independently for random reading noise, density estimation variance, and spatial interpolation residuals, then combined in quadrature to report transparent 95% confidence bounds."
                        },
                        {
                            "kind": "p",
                            "text": "Consistent decade-scale cryospheric records rely on unbroken methodological continuity: whenever a team upgrades from mechanical steam drills to automated sonic ranger poles, both sensors must run side-by-side for at least two complete balance years so systematic step offsets never masquerade as climatic signals."
                        },
                        {
                            "kind": "p",
                            "text": "Regional cross-agency intercomparison workshops conducted every third autumn verify stake-reading reproducibility across independent observers, typically confirming random measurement dispersion below ±0.03 meters ice equivalent. Pairing disciplined manual bench checks with transparent digital metadata pipelines ensures that contemporary alpine glacier archives retain full scientific authority for climate assessments decades into the future."
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_zhs_book_digital": [
        {
            "title": "第四章 有偿使用收费机制与全生命周期资产评估",
            "sections": [
                {
                    "title": "4.1 入廊费与日常维护费分摊测算模型",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "国内早期综合管廊示范城市在工程竣工后普遍面临“建得起、养不起”的财务困境，核心症结在于各管线权属单位（电力、通信、供水、燃气、热力）对入廊费及日常维护费的分摊比例存在严重分歧。若完全按占用空间截面面积均摊，通信光缆因管径细小仅承担极低费用，而排水和供水大口径干管则不堪重负，导致管线单位消极入廊甚至继续沿廊外直埋。"
                        },
                        {
                            "kind": "p",
                            "text": "最新修订的成本分摊导则采用“直埋替代成本权重法与占用空间比例相结合”的双因子定价模型：入廊费基准不得高于该管线单独直埋施工全周期成本的百分之八十五，日常维护费则按各舱室实际能耗、巡检频次与安全防护等级分舱核算。东部某示范区实施该机制后，管线单位按期缴费率由百分之五十八跃升至百分之九十四点六，管廊运营公司首次在第四个运营年度实现现金流盈亏平衡。",
                            "footnotes": [
                                {
                                    "marker": "4",
                                    "body": "对承担公益性兜底保障的雨水与老旧供水管线，地方财政通过专项公用事业补贴承担其入廊费差额的百分之三十至五十。"
                                }
                            ]
                        },
                        {
                            "kind": "table",
                            "id": "tbl3",
                            "caption": "表 4-1 某干线综合管廊各类入廊管线双因子收费分摊权重参考标准",
                            "merged": False,
                            "headers_html": "<tr><th>管线类别</th><th>空间占比权重</th><th>直埋替代系数</th><th>参考入廊费(万元/km)</th><th>年度运维费(万元/km)</th></tr>",
                            "rows": [
                                [
                                    "110kV高压电力",
                                    "28.5%",
                                    "1.15",
                                    "620",
                                    "14.8"
                                ],
                                [
                                    "通信综合光缆",
                                    "12.0%",
                                    "0.95",
                                    "245",
                                    "6.2"
                                ],
                                [
                                    "DN800供水干管",
                                    "24.0%",
                                    "0.85",
                                    "410",
                                    "8.4"
                                ],
                                [
                                    "DN600热力双管",
                                    "21.5%",
                                    "1.10",
                                    "485",
                                    "11.6"
                                ],
                                [
                                    "DN400独立燃气",
                                    "14.0%",
                                    "1.25",
                                    "390",
                                    "12.4"
                                ]
                            ]
                        }
                    ]
                },
                {
                    "title": "4.2 百年设计寿命下的结构健康评分体系",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "为确保综合管廊真正达成百年耐久目标，运营单位应每五年开展一次结构健康全项检测，涵盖混凝土碳化深度、保护层钢筋锈蚀电位、沉降缝差异沉降量以及通风除湿机组能效比四大维度。基于百份综合健康指数（CHI），将管廊状态划分为一类完好（90分以上）、二类轻度劣化（75至89分）、三类需专项整治（60至74分）与四类危险限用（60分以下）。"
                        },
                        {
                            "kind": "p",
                            "text": "实践证明，在二类轻度劣化阶段即投入预防性环氧注浆与防腐涂装，其单位米修缮成本仅为进入三类钢筋胀裂阶段后大修费用的五分之一。坚持“规划刚性入廊、施工严控防水、运维智慧降本、收费契约闭环”十六字方针，城市地下综合管廊必将成为支撑韧性城市高质量发展的隐形脊梁。"
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_zhs_mono_scan": [
        {
            "title": "第三章 高昌与敦煌文书中的渠系修浚与水租契约",
            "sections": [
                {
                    "title": "3.1 唐代西州淘渠夫役与田亩配水实录",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "吐鲁番阿斯塔那古墓群出土的唐代官府文书与民间契约，为我们还原了七至八世纪丝路绿洲最细微的水利运行日常。在唐西州高昌县，全县农田按所依附的干渠划分为数十个渠系单元，每年春季开水前由县司户参军核定各户丁男与田亩数，按每十亩出夫一人的比例征发“淘渠夫”，集中十日清除暗渠与明渠内冬季风沙淤积的泥沙并加固分水木闸。"
                        },
                        {
                            "kind": "p",
                            "text": "文书《唐开元年间高昌县灌水账历》逐日记录了某支渠连续三十天内四十八户农户的浇地次序、每户占用水头（一次分水时段）的起止时刻以及实灌亩数。由于水资源极度稀缺，部分拥有多余灌溉时段而劳力不足的农户还会签订“租水契”，将白昼或夜间一个时辰的用水权按每时辰麦二斗的价格短期转租给邻户，显示出高度精细的水权市场雏形。",
                            "footnotes": [
                                {
                                    "marker": "3",
                                    "body": "阿斯塔那出土开元二十一年租水契残片明确规定，若因上游决口断水导致承租人未能灌足田亩，出租方须按比例退还麦粒。"
                                }
                            ]
                        },
                        {
                            "kind": "p",
                            "text": "更为严密的是官府对“浇水不均”与“豪强霸水”的稽查机制。敦煌悬泉置及归义军时期文书屡见百姓联名状告大户私拓斗口、截留夜水的讼词，地方官长接诉后即刻派遣巡渠官携带标准木尺现场丈量斗门宽深，违规者除追缴双倍水费外，还须在乡里通衢张榜示众。这套透明可核查的基层治理体系，有效维系了干旱绿洲数百年的人地平衡。"
                        }
                    ]
                },
                {
                    "title": "3.2 丝路绿洲兴衰的气候水文长周期律",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "然而，罗布泊北岸的楼兰古城、塔克拉玛干南缘的尼雅遗址以及黑河下游的居延黑水城，最终仍在历史长河中相继沦为黄沙覆盖的废墟。过去学界常将绿洲废弃单一归咎于战乱或气候骤干，但近二十年树轮气候学与古河道遥感考古揭示了更为复杂的耦合机制：当中上游农垦面积突破内陆河径流承载阈值后，引水灌渠截断了补给下游胡杨林与尾闾湖泊的生态基流，一旦叠加持续十至二十年的区域干旱期，下游河道便发生不可逆改道与风沙掩埋。"
                        },
                        {
                            "kind": "p",
                            "text": "居延绿洲在汉代与西夏两度繁盛又两度荒芜的周期律，深刻印证了干旱区内陆河流域“以水定地、上下游统筹”的永恒铁律。丝绸之路的商队驼铃早已远去，但深埋戈壁之下的汉代木堰、唐代斗门与千年坎儿井，依然以其无声的工程智慧提醒着当代水资源管理者：唯有守住流域生态红线，绿洲文明方能行稳致远。"
                        }
                    ]
                }
            ]
        },
        {
            "title": "第四章 古代水利典籍整理与数字考据方法",
            "sections": [
                {
                    "title": "4.1 简牍残片、古地图与遥感遗址的跨媒介印证",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "研究古代丝绸之路绿洲水利，仅凭传世正史的寥寥数语远远不够，必须将居延汉简、敦煌吐鲁番出土文书、清代地方志舆图与现代高分辨率卫星多光谱影像进行空间叠加考据。在红外波段卫星图像上，早已被流沙平覆两千年的汉代古干渠与田垄网格，仍因土壤含水率与盐碱结晶的细微差异呈现清晰可辨的线性微地貌特征。"
                        },
                        {
                            "kind": "p",
                            "text": "通过野外探沟发掘测得古渠断面宽五点二米、底坡千分之七点四，再代入现代曼宁水力学公式反推其过水流量约每秒三点八立方米，竟与汉简粮簿所载垦区灌溉定额误差不到百分之九。这种古典文献学、田野考古学与现代工程水力学交汇的研究范式，为重建古代丝绸之路生态与经济史开辟了前所未有的精确视野。"
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_zht_book_digital": [
        {
            "title": "第四章 森林水文截留效應與跨世代資料治理",
            "sections": [
                {
                    "title": "4.1 颱風豪雨下高山森林之逕流延遲與減洪貢獻",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "臺灣高山森林不僅扮演固碳與生物多樣性方舟的角色，更是維繫全島水庫壽命與減緩下游洪患的天然海綿。針對大甲溪、濁水溪與曾文溪上游十二處集水區測站過去十五年四十二場颱風暴雨之水文歷線分析指出，森林覆蓋率達百分之八十五以上的完整檜木與針闊葉混交林集水區，其尖峰洪峰到達時間較裸露崩塌或高山農業開墾區平均延遲三點四小時，單位面積尖峰逕流係數降低百分之三十六點八。"
                        },
                        {
                            "kind": "p",
                            "text": "此外，完整林冠層與厚達二十公分以上的苔蘚腐殖質地被，能有效吸收強降雨動能並攔截地表細泥，使上游水庫入庫懸浮泥沙濃度壓低至開墾區的五分之一以下。以單一大型水庫清淤每立方公尺成本新臺幣六百五十元換算，中上游天然森林每年為全島水利系統節省的隱性清淤與供水淨化效益超過新臺幣四十八億元。",
                            "footnotes": [
                                {
                                    "marker": "4",
                                    "body": "極端單日雨量逾八百公釐之超大型颱風仍可能觸發深層岩體滑動，林相保育須與高風險潛勢區邊坡預警監測並行。"
                                }
                            ]
                        },
                        {
                            "kind": "table",
                            "id": "tbl3",
                            "caption": "表 4-1 不同土地覆被類型於颱風豪雨（日雨量 ≥ 300mm）下之水土保持效能比較",
                            "merged": False,
                            "headers_html": "<tr><th>集水區土地覆被</th><th>尖峰逕流係數</th><th>洪峰延遲(小時)</th><th>年均土壤沖蝕(t/ha)</th><th>枯水期基流維持</th></tr>",
                            "rows": [
                                [
                                    "天然檜木多層老齡林",
                                    "0.34",
                                    "+3.4 h",
                                    "1.8",
                                    "極優 (全年不斷流)"
                                ],
                                [
                                    "次生闊葉混交林",
                                    "0.42",
                                    "+2.6 h",
                                    "3.6",
                                    "優良"
                                ],
                                [
                                    "單一樹種人工造林",
                                    "0.51",
                                    "+1.9 h",
                                    "7.4",
                                    "中等"
                                ],
                                [
                                    "高山菜園與開墾坡地",
                                    "0.78",
                                    "基準 (0 h)",
                                    "42.5",
                                    "低 (枯水期銳減)"
                                ]
                            ]
                        }
                    ]
                },
                {
                    "title": "4.2 開放生態資料庫與跨世代長期觀測承諾",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "高山生態監測是一場以數十年為單位的馬拉松，單一三年期研究計畫往往在尚未捕捉到完整聖嬰—反聖嬰氣候震盪週期前便已結案中斷。為避免珍貴的高海拔樣區資料隨個別主持人退休而散佚，本監測網自二〇二四年起全面導入國際生態中繼資料標準（EML 2.2）與持久性數位物件識別碼（DOI），將二十年累積的微氣候、每木胸徑、碳通量與自動相機影像逐年開放供國內外學界免費下載檢驗。"
                        },
                        {
                            "kind": "p",
                            "text": "面對升溫腳步未歇的二十一世紀，高山檜木霧林與冰河孑遺物種的存續仰賴今日每一次誠實的量測與果斷的保育決策。本年報期盼透過透明、嚴謹且持續累積的長期科學紀錄，凝聚社會對島嶼山林的敬畏與守護共識，讓雲霧繚繞的中央山脈永遠保有生生不息的垂直生命光譜。"
                        }
                    ]
                }
            ]
        }
    ],
    "v2d_zht_mono_scan": [
        {
            "title": "第三章 輪船航運公司競爭與東亞口岸報關實務",
            "sections": [
                {
                    "title": "3.1 得忌利士輪船公司與招商局之海峽航權角力",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "一八七一年蘇格蘭商行得忌利士洋行（Douglas Lapraik & Co.）開闢香港—汕頭—廈門—淡水—安平定期汽輪航線，憑藉船速穩定與準點班期迅速壟斷臺灣海峽客貨運輸近二十年。為打破外輪對海峽水腳運價的獨佔定價，臺灣巡撫劉銘傳於一八八八年籌設官督商辦「商務局」，購置駕時、斯美兩艘千噸級鋼殼輪船直航上海、香港與新加坡，一度將淡水至廈門茶葉每箱運費壓低百分之三十五。"
                        },
                        {
                            "kind": "p",
                            "text": "現存海關檔案中的船隻進出口報關單詳細登載了每航次旅客人數、燃煤補給噸數、郵袋件數與貨艙載重吃水深度。對照氣象日誌可見，冬季東北季風盛行期間，吃水較淺的沿岸汽輪常須在澎湖媽宮港避風二至四日，導致年關前茶葉與糖貨匯兌交割期限屢屢發生展期交涉，反映出十九世紀蒸汽航運仍深受東亞季風海洋節律制約。",
                            "footnotes": [
                                {
                                    "marker": "3",
                                    "body": "一八八〇年代淡水港口因沙洲淤淺，吃水超過四點三公尺之遠洋巨輪無法入港，多數烏龍茶須由定期沿岸輪轉運廈門再換裝美歐遠洋貨輪。"
                                }
                            ]
                        },
                        {
                            "kind": "p",
                            "text": "除了大宗茶葉、砂糖與樟腦出口外，進口貨單亦生動映照出近代東亞庶民物質生活的劇變：來自曼徹斯特的洋布、美國賓州鐵桶煤油、日本火柴與香港麵粉沿著通商口岸快速滲入內陸街庄，同時帶動本地傳統榨油業與手工紡織業的結構重組。"
                        }
                    ]
                },
                {
                    "title": "3.2 海關燈塔網建置與航道水文測量",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "通商初期，臺灣海峽暗礁密布且缺乏夜間航標，一八六五至一八七五年十年間共有逾四十艘中外商船於鵝鑾鼻、澎湖漁翁島及淡水口外觸礁沉沒。在海關總稅務司赫德推動下，海關海務科運用船鈔稅收專款，於一八七五年至一八九〇年間相繼建成漁翁島燈塔、鵝鑾鼻武裝燈塔、高雄旗後燈塔與富貴角燈塔，配備法國進口菲涅爾折射透鏡，夜間光程可達十八至二十海里。"
                        },
                        {
                            "kind": "p",
                            "text": "燈塔守塔員除每夜定時點亮煤油燈與發條旋轉機構外，尚兼任氣象觀測與潮汐紀錄任務。這批由近代海關體系建立的海上安全與氣象基礎設施，不僅大幅壓低海難損失，更將孤懸海外的島嶼口岸穩固嵌入近代東亞跨洋航運網絡之中。"
                        }
                    ]
                }
            ]
        },
        {
            "title": "第四章 跨國商貿檔案校勘凡例與索引說明",
            "sections": [
                {
                    "title": "4.1 多語地名、幣制與舊度量衡換算準則",
                    "blocks": [
                        {
                            "kind": "p",
                            "text": "整理十九世紀東亞商港文書最易產生訛誤之處，在於同一口岸與商號於中文契據、英文海關冊與日文領事報告中往往呈現迥異拼寫（如淡水作 Tamsui、安平作 Anping 或 Taiwanfu、打狗作 Takow）。本彙編於每件史料首頁均附統一標準地名對照碼與公曆—農曆日期換算表，並將海關兩、庫平兩、墨銀元與日圓依當年上海與香港掛牌年均匯價並列換算。"
                        },
                        {
                            "kind": "p",
                            "text": "透過嚴謹的文獻校勘、標準化統計表格重構與原始影像對照，近代東亞商港貿易史料不再是塵封庫房的零碎紙頁，而能轉化為連結海洋史、經濟史與法制史的立體研究資料庫，為後人理解東亞全球化起點提供最紮實的實證基石。"
                        }
                    ]
                }
            ]
        }
    ]
}
