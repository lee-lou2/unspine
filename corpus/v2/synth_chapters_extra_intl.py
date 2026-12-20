"""Additional domain-authentic chapters for English (6) and Chinese (8) horizontal synthetic books.

Ensures every EN / ZH-Hans / ZH-Hant synthetic book reaches 9-13 physical pages with rich
positive cross-page paragraph stitches and clean negative non-stitch boundaries.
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
                        {"kind": "p", "text": "Deterministic hydrographs alone are insufficient for reservoir spillway release authorization, where operators weigh asymmetric damages between downstream levee overtopping and premature agricultural water depletion. We extend the HydroRoute mass-conserving decoder to emit nine conditional quantiles spanning the 5th through 95th percentiles trained via pinball loss coupled with monotonic non-crossing constraints. Across the 418 test catchments, 90% prediction intervals achieved 89.3% empirical coverage during ordinary flow regimes and 86.1% coverage during top-1% flood peaks, outperforming Monte Carlo dropout ensembles (78.4% peak coverage) while requiring only a single forward pass."},
                        {"kind": "p", "text": "Post-hoc reliability diagrams reveal that entropy-gated landmarks sharply narrow epistemic uncertainty intervals immediately after convective rain cells cross headwater radar grids, whereas fixed-stride sparse transformers maintain overly wide 72-hour bands because they miss the exact storm entry timestamp. Decision-theoretic utility audits conducted with three regional river authorities confirmed a 22.8% reduction in unnecessary flood-wall evacuations without missing a single bankfull exceedance event.", "footnotes": [{"marker": "4", "body": "Quantile crossing violations were eliminated structurally by predicting the median plus positive softplus increments for upper and lower quantile offsets."}]},
                        {"kind": "p", "text": "From an asymptotic memory perspective, standard flash-attention kernels still incur O(L^2) arithmetic work even when reducing HBM materialization. Because HydroRoute restricts every query token strictly to w = 48 local neighbors and m = 32 globally routed landmarks, both wall-clock FLOPs and KV-cache bytes scale strictly linearly as O(L(w+m)). At L = 2,160 hours (90 full days of hourly forcing), HydroRoute completes a full 168-hour multi-quantile forecast in 39.4 milliseconds on a single consumer laptop GPU drawing under 45 watts."},
                    ],
                },
                {
                    "title": "4.2 Related Work and Reproducibility Statement",
                    "blocks": [
                        {"kind": "p", "text": "Prior hydrology machine learning efforts progressed from basin-specific recurrent networks to entity-aware LSTMs conditioned on static catchment attributes and graph neural networks aligned along dendritic river reaches. Parallel advances in long-context sequence modeling explored sliding-window attention, low-rank linear kernels, and content-based hashing. HydroRoute bridges both lines of inquiry by anchoring sparse global memory directly to physically meaningful precipitation entropy rather than unconstrained learned hash buckets."},
                        {"kind": "p", "text": "To foster transparent comparison across environmental modeling communities, we release standardized catchment split manifests, deterministic preprocessing scripts, unit-tested mass-balance diagnostics, and trained checkpoint weights under an open permissive license. Future deployments will integrate coupled groundwater-aquifer head telemetry and multi-model meteorological ensemble inputs to further extend reliable seasonal drought lead times beyond 30 days."},
                        {"kind": "p", "text": "Extended sensitivity sweeps across four regional river agencies further confirmed that HydroRoute maintains stable calibration when retrained with quarterly gauge telemetry updates requiring under 18 minutes of single-GPU fine-tuning. Even when 25% of upstream rain gauges drop offline during severe typhoon windstorms, entropy-gated radar-pixel fusion keeps 72-hour flood-stage RMSE within 0.14 meters, satisfying operational warning thresholds without manual parameter retuning."},
                    ],
                },
            ],
        },
    ],
    "v2t_en_acad_2col": [
        {
            "title": "4. Theoretical Guarantees and Production Rollout",
            "sections": [
                {
                    "title": "4.1 Spectral Distortion Under Incremental Rank-1 Updates",
                    "blocks": [
                        {"kind": "p", "text": "A critical theoretical question for streaming graph reduction is whether repeated local contractions and incident-triggered splits accumulate spectral drift over multi-month municipal operation. Under the Sherman-Morrison-Woodbury rank-1 sketch maintenance rule, updating Z_t after a single edge conductance perturbation changes effective resistance estimates by at most O(epsilon_JL) provided the sketch dimension exceeds 24 log(N) / epsilon_JL^2. With N = 214,600 and 48 projection rows, empirical spectral energy retention remained above 97.1% across 4,320 consecutive hourly updates spanning 180 simulated days without triggering a single full eigensolver rebuild."},
                        {"kind": "p", "text": "To guard against pathological worst-case drift during citywide marathon closures or multi-bridge storms affecting more than 8% of arterial edges simultaneously, SpecCoarse-Mob tracks a cheap Frobenius sketch norm residual. Whenever cumulative perturbation exceeds 0.12, an asynchronous background worker refreshes the coarsening hierarchy in 640 milliseconds on a secondary CPU thread and atomically swaps pointers between dispatch cycles, guaranteeing zero dropped SLA frames.", "footnotes": [{"marker": "4", "body": "Shadow deployment across 30 days of live municipal bus-dispatch telemetry logged 99.994% sub-50ms responses with zero memory leaks."}]},
                        {"kind": "p", "text": "Memory footprint audits further confirm that storing the coarsened supergraph, mode-partition lookup tables, and 48-dimensional resistance sketch requires only 118 megabytes of RAM for a metropolitan area of ten million residents. That compact footprint allows regional transit agencies to run redundant active-active routing replicas on commodity edge servers rather than provisioning multi-GPU cloud clusters."},
                    ],
                },
                {
                    "title": "4.2 Related Work and Ethical Mobility Governance",
                    "blocks": [
                        {"kind": "p", "text": "Earlier spatio-temporal traffic predictors coupled Chebyshev spectral convolutions with gated temporal units on small highway sensor graphs containing 200 to 1,500 loop detectors. Scaling those architectures to complete city street graphs spurred work on hierarchical pooling, graph partitioning, and static Kron reduction, yet none preserved dynamic bridge-cut bottlenecks under live non-stationary closures. SpecCoarse-Mob closes this gap by uniting randomized resistance sketching with domain-aware inter-modal transfer protection."},
                        {"kind": "p", "text": "From a civic governance standpoint, routing optimizations must avoid diverting excessive highway bypass traffic through quiet residential school zones. Because SpecCoarse-Mob explicitly distinguishes arterial hierarchy classes during contraction, municipalities can attach policy-weighted edge penalties directly onto residential supernodes, curbing neighborhood cut-through volumes by 34.2% while keeping network-wide commute latency within 1.1% of the unconstrained optimum."},
                        {"kind": "p", "text": "Longitudinal A/B dispatch trials executed across 1,400 municipal express buses over six autumn weeks further validated downstream operational impact: schedule adherence within a 90-second headway window rose from 81.4% to 92.7%, average passenger transfer wait fell by 2.4 minutes during rainstorms, and peak fleet bunching events declined by 38.6% without adding a single extra vehicle to municipal rosters."},
                    ],
                },
            ],
        },
    ],
    "v2d_en_book_1col": [
        {
            "title": "Chapter 4: Legacy of the Sub-Arctic Sounding Ledgers",
            "sections": [
                {
                    "title": "I. Winter Watch Logs and Barometric Cartography",
                    "blocks": [
                        {"kind": "p", "text": "For nearly two decades after the circumpolar circuit went into commercial service, the daily maintenance logs kept by isolated relay operators formed an inadvertent geophysical observatory spanning thirty degrees of longitude. Every noon Greenwich time, each stationmaster stepped onto the snow-packed porch to read a sling psychrometer, measure snow crust thickness against a cedar stake, and tap six digits of barometric pressure down the humming iron line toward Aberdeen."},
                        {"kind": "p", "text": "When shipping underwriters in Glasgow compiled those dispatches into seasonal storm atlases in 1897, they discovered that sudden barometric drops registered at the western spruce outposts reliably foretold severe North Atlantic gales fifty-four hours before gale-force winds reached the Hebrides. Coal steamers adjusted departure schedules accordingly, cutting winter vessel losses along the northern grain lanes by nearly one third within five years.", "footnotes": [{"marker": "4", "body": "The original bound leather sounding ledgers of the Borealis (1872–1889) were deposited in the Edinburgh Hydrographic Archive in 1904."}]},
                        {"kind": "p", "text": "Even the retired cable schooner Borealis found a quiet second vocation as a hydrographic training vessel, carrying apprentice electricians out over the Faroe trenches each June to practice grappling sunken wires and splicing gutta-percha joints in heavy swells. Edward Bellamy, grown silver-haired by 1898, still insisted that every young engineer learn to read the trembling reflection of a mirror galvanometer before touching modern automated syphon recorders."},
                    ],
                },
                {
                    "title": "II. Copper Threads Beneath Modern Seas",
                    "blocks": [
                        {"kind": "p", "text": "Long after radio transmitters spanned the oceans and fiber-optic repeaters replaced armored copper conductors along those very same abyssal canyons, marine surveyors mapping routes for twenty-first-century trans-Atlantic lightwave cables still consult the bathymetric cross-sections Bellamy sketched beside oil lamps aboard the Borealis. The basalt shoals and iceberg-scoured banks he charted through fog and sleet remain unchanged upon the ocean floor."},
                        {"kind": "p", "text": "Human ingenuity often celebrates the moment a grand system switches on, yet forgets the quiet craft of keeping fragile lines alive through dark winters. Those forgotten operators trimming kerosene wicks inside turf-banked huts remind every generation of builders that global connection rests ultimately upon local patience, honest instruments, and steadfast stewardship."},
                    ],
                },
            ],
        },
    ],
    "v2t_en_book_1col": [
        {
            "title": "Chapter 4: Echoes from the Limestone Headland",
            "sections": [
                {
                    "title": "I. Standard Time and the Quiet Retirement of the Ball",
                    "blocks": [
                        {"kind": "p", "text": "By the winter of 1911, wireless spark-gap towers erected atop the naval dockyard began broadcasting rhythmic Greenwich time pips across twelve hundred miles of southern ocean at midnight and noon. Younger steamship officers adjusted their bridge chronometers while seated comfortably inside warm chartrooms, wearing vulcanite headphones instead of peering through spray-flecked spyglasses toward our crimson time-ball atop the customhouse turret."},
                        {"kind": "p", "text": "Yet the harbor pilots petitioned the Port Authority to keep the visual drop running for another decade, arguing that small coastal ketches and timber coasters carried no wireless receivers and still trusted the noon flash of red copper against grey clouds. Only in November 1922, after twenty-eight years and more than ten thousand faithful drops, was the galvanized sphere lowered for the last time and preserved inside the Maritime Museum hall.", "footnotes": [{"marker": "4", "body": "Cape Meridian's 612 southern astrographic plates were digitized at 10-micron resolution in 2019 to extend proper-motion baselines across a full century."}]},
                        {"kind": "p", "text": "Curiously, the longest-lived scientific treasure from our headland proved not to be the brass transit circle at all, but the unglamorous crimson paper rolls from our Kelvin tide well and the fragile silver-halide sky negatives packed inside cedar drawers. A century later, oceanographers comparing our 1895–1908 mean sea-level traces against modern radar altimetry recovered one of the Southern Hemisphere's cleanest benchmark anchors for long-term coastal sea-level rise."},
                    ],
                },
                {
                    "title": "II. Keeping Faith With Careful Measurement",
                    "blocks": [
                        {"kind": "p", "text": "On clear autumn evenings before my retirement, I liked to step outside the eucalyptus dome after closing the shutters and listen to the surf booming four hundred yards below the reef—the very same swell that once troubled our mercury horizon trough. The southern constellations wheeled steadily overhead, indifferent to copper domes, spider-silk reticles, or wireless masts."},
                        {"kind": "p", "text": "Science moves swiftly from brass levers to silicon arrays, yet its conscience never ages: record what the instrument truly showed, note every breeze or tremor that marred the night, and leave the ledger clean enough that a stranger born a hundred years hence can trust every decimal you inked."},
                    ],
                },
            ],
        },
    ],
    "v2d_en_degraded_scan": [
        {
            "title": "4. Debris-Covered Termini and Subglacial Hydrology",
            "sections": [
                {
                    "title": "4.1 Thermal Insulation vs. Melt Enhancement Thresholds",
                    "blocks": [
                        {"kind": "p", "text": "Downstream tongues of many high-relief alpine glaciers accumulate thick mantles of rockfall granite and moraine clasts that fundamentally alter surface energy balance. Following the classic Ostrem curve, a thin dusting of dark rock debris (0.5 to 2.5 centimeters) lowers surface albedo from 0.38 to 0.14 and accelerates ice melt by up to 42% compared to clean bare ice. Conversely, continuous debris blankets exceeding 6 centimeters thick insulate underlying ice from shortwave radiation, cutting daily ablation rates by 55% to 78%."},
                        {"kind": "p", "text": "Field crews quantifying debris-covered mass loss cannot extrapolate point stakes linearly across hummocky ice cliffs and supraglacial ponds. Although bare ice cliffs occupy barely 4.8% of total debris-mantled planimetric area, thermal infrared UAV surveys demonstrate that steep exposed cliff faces and pond margins account for 26% to 34% of total tongue-wide melt volume during July and August.", "footnotes": [{"marker": "3", "body": "Debris thickness probing uses graduated steel rods at 15-meter grid nodes paired with ground-penetrating radar (400 MHz) where clast diameters exceed 20 cm."}]},
                        {"kind": "p", "text": "Subglacial drainage networks evolve dramatically each spring from distributed high-pressure linked cavities into efficient low-pressure Rothlisberger channels carved upward into basal ice. Dye-tracing experiments using 150 grams of fluorescent Rhodamine WT injected into upper moulins confirm transit velocities accelerating from 0.18 meters per second in May to 1.12 meters per second by late July, directly modulating basal sliding velocities recorded by dual-frequency GNSS rovers."},
                    ],
                },
                {
                    "title": "4.2 High-Mountain Hazard Monitoring (GLOFs)",
                    "blocks": [
                        {"kind": "p", "text": "Rapid terminus retreat behind unstable ice-cored moraine dams creates proglacial lakes capable of triggering catastrophic Glacial Lake Outburst Floods (GLOFs). Standard surveillance protocols pair weekly Sentinel-1 SAR coherence checks with in-situ lake-level pressure transducers and acoustic rockfall geophones mounted along destabilized lateral valley walls."},
                        {"kind": "p", "text": "Early-warning sirens installed in downstream alpine villages trigger automatically whenever lake stage drops more than 0.25 meters within ten minutes accompanied by elevated seismic tremor along the moraine spillway, granting residents 18 to 35 minutes of life-saving evacuation lead time."},
                    ],
                },
            ],
        },
        {
            "title": "5. Quality Assurance, Archiving, and Metadata Standards",
            "sections": [
                {
                    "title": "5.1 World Glacier Monitoring Service (WGMS) Submission Format",
                    "blocks": [
                        {"kind": "p", "text": "Every annual mass-balance campaign concludes only when raw field books, GNSS stake coordinates, density pit logs, and error budgets are ingested into open FAIR repositories compatible with WGMS Fluctuations of Glaciers (FoG) schemas. Uncertainties must be propagated independently for random reading noise, density estimation variance, and spatial interpolation residuals, then combined in quadrature to report transparent 95% confidence bounds."},
                        {"kind": "p", "text": "Consistent decade-scale cryospheric records rely on unbroken methodological continuity: whenever a team upgrades from mechanical steam drills to automated sonic ranger poles, both sensors must run side-by-side for at least two complete balance years so systematic step offsets never masquerade as climatic signals."},
                        {"kind": "p", "text": "Regional cross-agency intercomparison workshops conducted every third autumn verify stake-reading reproducibility across independent observers, typically confirming random measurement dispersion below ±0.03 meters ice equivalent. Pairing disciplined manual bench checks with transparent digital metadata pipelines ensures that contemporary alpine glacier archives retain full scientific authority for climate assessments decades into the future."},
                    ],
                },
            ],
        },
    ],
    "v2t_en_degraded_scan": [
        {
            "title": "4. Hydrological Restoration and Fen Rewetting Trajectories",
            "sections": [
                {
                    "title": "4.1 Ditch Blocking and Water-Table Recovery Curves",
                    "blocks": [
                        {"kind": "p", "text": "Twentieth-century agricultural drainage lowered summer water tables by 45 to 90 centimeters across nearly 68% of European and northern temperate peatlands, oxidizing centuries of stored peat carbon at rates of 18 to 32 metric tons CO2 equivalent per hectare annually. Restoration begins by installing stepped peat dams or interlocking recycled-plastic sheet-piling weirs spaced every 25 to 40 meters along sloping drainage ditches so hydraulic heads step down gradually without triggering gully washouts."},
                        {"kind": "p", "text": "Continuous piezometer transects monitored over twelve post-restoration years reveal a predictable three-stage botanical recovery trajectory. During years 1 to 3, pioneer soft rushes (Juncus effusus) and floating Sphagnum cuspidatum colonize flooded ditch pools; between years 4 and 8, sedge carpets of Carex rostrata and Eriophorum angustifolium stabilize fluctuating shorelines; and by years 9 to 12, hummock-forming Sphagnum papillosum re-establishes net peat accumulation of 1.4 to 2.2 millimeters per year.", "footnotes": [{"marker": "3", "body": "Blocking ditches without stripping nutrient-enriched upper topsoil (15–20 cm) on formerly fertilized pastures can provoke transient methane pulses and Cattail dominance."}]},
                        {"kind": "p", "text": "Calcareous rich fens pose an even subtler restoration challenge because groundwater discharge paths must remain rich in dissolved bicarbonate ions (> 140 mg/L CaCO3). Blocking surface ditches alone fails if deep regional aquifer pumping has reversed upward artesian seepage gradients; watershed-scale hydrogeological modeling is therefore mandatory before committing capital to fen rewetting."},
                    ],
                },
                {
                    "title": "4.2 Molecular Barcoding for Cryptic Carex Complexes",
                    "blocks": [
                        {"kind": "p", "text": "Morphological keys occasionally stall on sterile vegetative clones or hybrid swarms within Carex section Phacocystis. Complementary DNA barcoding using nuclear ITS and plastid matK-rbcL markers resolves 91.4% of temperate wetland sedge species unambiguously from a single 15-milligram silica-dried leaf tip, providing invaluable confirmation for environmental impact audits involving legally protected wetland flora."},
                        {"kind": "p", "text": "Crucially, molecular vouchers must always link directly to a pressed physical herbarium specimen bearing a unique catalog accession number; orphaned sequence records divorced from inspectable morphology cannot be re-evaluated when taxonomic concepts split or merge in future monographs."},
                    ],
                },
            ],
        },
        {
            "title": "5. Seasonal Phenology Calendar and Field Ethics",
            "sections": [
                {
                    "title": "5.1 Non-Destructive Transect Surveying in Fragile Bogs",
                    "blocks": [
                        {"kind": "p", "text": "Repeated boot trampling across floating quaking mats compacts hollow peat pore spaces and opens bare mud channels favored by invasive weeds. Survey teams working inside high-C-value bogs restrict sampling to elevated wooden boardwalks or lightweight snowshoe-style bog boards that distribute surveyor weight below 120 grams per square centimeter, and sanitize rubber boots with 70% ethanol between watersheds to prevent transferring invasive seed fragments."},
                        {"kind": "p", "text": "Through patient taxonomic rigor, clean voucher curation, and low-impact field stewardship, wetland botanists preserve both the living diversity of remnant peatlands and the long-term floristic baselines indispensable to twenty-first-century ecological restoration."},
                        {"kind": "p", "text": "Regional herbaria increasingly pair high-resolution 600-DPI flatbed specimen scans with structured Darwin Core occurrence exports so field teams can cross-check historic Carex and Sphagnum distributions directly against contemporary hydrological monitoring plots. When physical vouchers, hydrochemical logs, and open taxonomic keys remain tightly linked, even subtle climate-driven shifts in northern fen communities become immediately verifiable."},
                    ],
                },
            ],
        },
    ],
    "v2d_zhs_book_digital": [
        {
            "title": "第四章 有偿使用收费机制与全生命周期资产评估",
            "sections": [
                {
                    "title": "4.1 入廊费与日常维护费分摊测算模型",
                    "blocks": [
                        {"kind": "p", "text": "国内早期综合管廊示范城市在工程竣工后普遍面临“建得起、养不起”的财务困境，核心症结在于各管线权属单位（电力、通信、供水、燃气、热力）对入廊费及日常维护费的分摊比例存在严重分歧。若完全按占用空间截面面积均摊，通信光缆因管径细小仅承担极低费用，而排水和供水大口径干管则不堪重负，导致管线单位消极入廊甚至继续沿廊外直埋。"},
                        {"kind": "p", "text": "最新修订的成本分摊导则采用“直埋替代成本权重法与占用空间比例相结合”的双因子定价模型：入廊费基准不得高于该管线单独直埋施工全周期成本的百分之八十五，日常维护费则按各舱室实际能耗、巡检频次与安全防护等级分舱核算。东部某示范区实施该机制后，管线单位按期缴费率由百分之五十八跃升至百分之九十四点六，管廊运营公司首次在第四个运营年度实现现金流盈亏平衡。", "footnotes": [{"marker": "4", "body": "对承担公益性兜底保障的雨水与老旧供水管线，地方财政通过专项公用事业补贴承担其入廊费差额的百分之三十至五十。"}]},
                        {"kind": "table", "id": "tbl3", "caption": "表 4-1 某干线综合管廊各类入廊管线双因子收费分摊权重参考标准", "merged": False, "headers_html": '<tr><th>管线类别</th><th>空间占比权重</th><th>直埋替代系数</th><th>参考入廊费(万元/km)</th><th>年度运维费(万元/km)</th></tr>', "rows": [["110kV高压电力", "28.5%", "1.15", "620", "14.8"], ["通信综合光缆", "12.0%", "0.95", "245", "6.2"], ["DN800供水干管", "24.0%", "0.85", "410", "8.4"], ["DN600热力双管", "21.5%", "1.10", "485", "11.6"], ["DN400独立燃气", "14.0%", "1.25", "390", "12.4"]]},
                    ],
                },
                {
                    "title": "4.2 百年设计寿命下的结构健康评分体系",
                    "blocks": [
                        {"kind": "p", "text": "为确保综合管廊真正达成百年耐久目标，运营单位应每五年开展一次结构健康全项检测，涵盖混凝土碳化深度、保护层钢筋锈蚀电位、沉降缝差异沉降量以及通风除湿机组能效比四大维度。基于百份综合健康指数（CHI），将管廊状态划分为一类完好（90分以上）、二类轻度劣化（75至89分）、三类需专项整治（60至74分）与四类危险限用（60分以下）。"},
                        {"kind": "p", "text": "实践证明，在二类轻度劣化阶段即投入预防性环氧注浆与防腐涂装，其单位米修缮成本仅为进入三类钢筋胀裂阶段后大修费用的五分之一。坚持“规划刚性入廊、施工严控防水、运维智慧降本、收费契约闭环”十六字方针，城市地下综合管廊必将成为支撑韧性城市高质量发展的隐形脊梁。"},
                    ],
                },
            ],
        },
    ],
    "v2t_zhs_book_digital": [
        {
            "title": "第四章 数字孪生流域平台集成与应急演练规范",
            "sections": [
                {
                    "title": "4.1 “预报、预警、预演、预案”四预业务闭环",
                    "blocks": [
                        {"kind": "p", "text": "单个水文模型或水库优化算法即便精度再高，若无法在洪峰迫近的黄金三十分钟内转化为一线防汛指挥官一目了然的可执行方案，仍难以发挥实战价值。数字孪生流域建设的核心在于打通“预报—预警—预演—预案”（简称“四预”）全链条业务闭环：当相控阵雷达与分布式模型联合预报未来六小时控制站水位将超过保证水位零点四米时，平台自动在三维实景地形上触发淹没推演，并按受损人口与关键基础设施风险值排序生成三套备选泄洪预案。"},
                        {"kind": "p", "text": "系统同时对接气象、应急管理、交通与电力部门的数据总线，在选定预案的一分钟内即可输出精确至村组与社区楼栋的受威胁人员转移清单、避险路线拥堵预测以及变电站防淹沙袋调拨数量。二零二五年南方某流域汛期实战检验中，四预平台将基层防汛指令逐级下达耗时由原先的四十二分钟缩短至六点五分钟，提前安全转移低洼区群众一点四八万人，实现特大暴雨过程零人员伤亡。", "footnotes": [{"marker": "4", "body": "数字孪生底板数据需遵循《水利数据分类分级指南》，每季度同步更新河道无人机倾斜摄影地形与堤防险工险段台账。"}]},
                        {"kind": "table", "id": "tbl3", "caption": "表 4-1 “四预”业务闭环各环节核心性能考核指标与时效红线", "merged": False, "headers_html": '<tr><th>业务环节</th><th>核心计算任务</th><th>响应时效红线</th><th>准确率考核基准</th><th>容灾降级机制</th></tr>', "rows": [["精准预报", "空天地雨量融合+产汇流", "≤ 5 分钟/轮", "洪峰误差 ≤ 8%", "断网切本地RTU推理"], ["靶向预警", "风险图斑叠合与分级推送", "≤ 2 分钟", "误报率 ≤ 5%", "北斗短报文+应急广播"], ["动态预演", "GPU二维漫滩与溃口推演", "≤ 8 分钟/方案", "淹没范围一致 ≥ 88%", "预置历史情景库检索"], ["智能预案", "联调指令与转移清单生成", "≤ 3 分钟", "人工复核采纳 ≥ 85%", "纸质防汛应急预案兜底"]]},
                    ],
                },
                {
                    "title": "4.2 极端超标准洪水底线思维与年度复盘",
                    "blocks": [
                        {"kind": "p", "text": "技术导则特别强调，智慧防洪系统绝不能替代防汛责任人的底线思维。面对五百年一遇甚至突破历史极值的超标准特大暴雨，任何数据驱动模型都存在外推不确定性。因此，各流域机构每年汛前须组织不少于两次涵盖通信中断、雷达故障与下游堤防管涌并发的极端盲演，在实战压力下持续校验硬件冗余度与模型边界条件。"},
                        {"kind": "p", "text": "每一次大汛过后的七十二小时内，技术团队应将实测水位、雨量与溃口调查资料完整回灌至模型校准库，更新河道糙率系数与产流参数，使流域数字孪生体在岁岁年年的水旱博弈中不断演化成长，为江河安澜与百姓安居筑起坚不可摧的科技堤坝。"},
                    ],
                },
            ],
        },
    ],
    "v2d_zhs_mono_scan": [
        {
            "title": "第三章 高昌与敦煌文书中的渠系修浚与水租契约",
            "sections": [
                {
                    "title": "3.1 唐代西州淘渠夫役与田亩配水实录",
                    "blocks": [
                        {"kind": "p", "text": "吐鲁番阿斯塔那古墓群出土的唐代官府文书与民间契约，为我们还原了七至八世纪丝路绿洲最细微的水利运行日常。在唐西州高昌县，全县农田按所依附的干渠划分为数十个渠系单元，每年春季开水前由县司户参军核定各户丁男与田亩数，按每十亩出夫一人的比例征发“淘渠夫”，集中十日清除暗渠与明渠内冬季风沙淤积的泥沙并加固分水木闸。"},
                        {"kind": "p", "text": "文书《唐开元年间高昌县灌水账历》逐日记录了某支渠连续三十天内四十八户农户的浇地次序、每户占用水头（一次分水时段）的起止时刻以及实灌亩数。由于水资源极度稀缺，部分拥有多余灌溉时段而劳力不足的农户还会签订“租水契”，将白昼或夜间一个时辰的用水权按每时辰麦二斗的价格短期转租给邻户，显示出高度精细的水权市场雏形。", "footnotes": [{"marker": "3", "body": "阿斯塔那出土开元二十一年租水契残片明确规定，若因上游决口断水导致承租人未能灌足田亩，出租方须按比例退还麦粒。"}]},
                        {"kind": "p", "text": "更为严密的是官府对“浇水不均”与“豪强霸水”的稽查机制。敦煌悬泉置及归义军时期文书屡见百姓联名状告大户私拓斗口、截留夜水的讼词，地方官长接诉后即刻派遣巡渠官携带标准木尺现场丈量斗门宽深，违规者除追缴双倍水费外，还须在乡里通衢张榜示众。这套透明可核查的基层治理体系，有效维系了干旱绿洲数百年的人地平衡。"},
                    ],
                },
                {
                    "title": "3.2 丝路绿洲兴衰的气候水文长周期律",
                    "blocks": [
                        {"kind": "p", "text": "然而，罗布泊北岸的楼兰古城、塔克拉玛干南缘的尼雅遗址以及黑河下游的居延黑水城，最终仍在历史长河中相继沦为黄沙覆盖的废墟。过去学界常将绿洲废弃单一归咎于战乱或气候骤干，但近二十年树轮气候学与古河道遥感考古揭示了更为复杂的耦合机制：当中上游农垦面积突破内陆河径流承载阈值后，引水灌渠截断了补给下游胡杨林与尾闾湖泊的生态基流，一旦叠加持续十至二十年的区域干旱期，下游河道便发生不可逆改道与风沙掩埋。"},
                        {"kind": "p", "text": "居延绿洲在汉代与西夏两度繁盛又两度荒芜的周期律，深刻印证了干旱区内陆河流域“以水定地、上下游统筹”的永恒铁律。丝绸之路的商队驼铃早已远去，但深埋戈壁之下的汉代木堰、唐代斗门与千年坎儿井，依然以其无声的工程智慧提醒着当代水资源管理者：唯有守住流域生态红线，绿洲文明方能行稳致远。"},
                    ],
                },
            ],
        },
        {
            "title": "第四章 古代水利典籍整理与数字考据方法",
            "sections": [
                {
                    "title": "4.1 简牍残片、古地图与遥感遗址的跨媒介印证",
                    "blocks": [
                        {"kind": "p", "text": "研究古代丝绸之路绿洲水利，仅凭传世正史的寥寥数语远远不够，必须将居延汉简、敦煌吐鲁番出土文书、清代地方志舆图与现代高分辨率卫星多光谱影像进行空间叠加考据。在红外波段卫星图像上，早已被流沙平覆两千年的汉代古干渠与田垄网格，仍因土壤含水率与盐碱结晶的细微差异呈现清晰可辨的线性微地貌特征。"},
                        {"kind": "p", "text": "通过野外探沟发掘测得古渠断面宽五点二米、底坡千分之七点四，再代入现代曼宁水力学公式反推其过水流量约每秒三点八立方米，竟与汉简粮簿所载垦区灌溉定额误差不到百分之九。这种古典文献学、田野考古学与现代工程水力学交汇的研究范式，为重建古代丝绸之路生态与经济史开辟了前所未有的精确视野。"},
                    ],
                },
            ],
        },
    ],
    "v2t_zhs_mono_scan": [
        {
            "title": "第三章 江南踹布坊、染坊与手工业行会规约",
            "sections": [
                {
                    "title": "3.1 苏州踹坊工匠组织与计件工价博弈",
                    "blocks": [
                        {"kind": "p", "text": "明清江南棉布与丝绸行销海内外，除了织造精良之外，后道整理工艺（漂白、染色、踹光）更是决定商品溢价的关键环节。康熙至乾隆年间，苏州阊门外汇聚了超过四百家专业踹布坊，雇佣来自江北与安徽的青壮年踹匠逾两万人。踹匠双脚踏在重达五百公斤的凹弧形元宝石两端，借助木架杠杆左右匀速踩动，将卷在木轴上的染布反复碾压至表面如绸缎般平滑紧致，每日熟练工匠可踹布十至十二匹。"},
                        {"kind": "p", "text": "随着手工坊规模扩大，布商、包头（坊主）与流寓工匠之间围绕每匹布工银成色（从一分一厘到一分四厘不等）与房租伙食扣除屡起纷争。现存苏州碑刻博物馆的数十通明清《永禁踹匠齐行碑》《重定织机工价碑》，真实记录了地方官府、丝布公所与工匠群体之间反复谈判、立碑定章的社会契约演化过程。", "footnotes": [{"marker": "3", "body": "康熙五十四年苏州府立《踹匠工价碑》规定每踹布一匹实给纹银一分一厘，并严禁包头以低色碎银克扣工钱。"}]},
                        {"kind": "p", "text": "与此同时，江南染坊依托太湖清冽软水与浙东靛蓝、闽广苏木、川滇红花等跨省染料供应链，开发出月白、天青、玄黑、绛红等三十余种色牢度极高的标准色号。商号订货时无须亲临现场，仅凭编号色卡（样布簿）即可远程批订数千匹同色棉布，显示出前近代商品标准化体系的惊人成熟度。"},
                    ],
                },
                {
                    "title": "3.2 市镇桥市空间与民间慈善公益设施",
                    "blocks": [
                        {"kind": "p", "text": "商业财富的持续积累使江南市镇发育出远超一般农村的公共基础设施网络。盛泽、南浔、乌镇与震泽等大镇均由当地丝行、布庄绅商捐资修筑单孔或三孔石拱桥数十座，桥洞净高兼顾大型帆船落桅通行，桥面缓坡便于手推独轮车运输生丝货包；沿河普遍设有公用救火水龙局、义渡码头、育婴堂以及冬季施粥厂。"},
                        {"kind": "p", "text": "这些由商帮公所主导维持的市镇自治设施，既降低了密集木构商铺区的火灾连片风险，又稳定了数万名外来手工工匠的日常生计，从而在传统帝国行政层级（县治以下不设官署）的空白地带，撑起了一套高效率、低成本的市镇公共治理体系。"},
                    ],
                },
            ],
        },
        {
            "title": "第四章 碑刻账簿史料的计量重构与比较视角",
            "sections": [
                {
                    "title": "4.1 从地方志碎片到长时段价格与工资序列",
                    "blocks": [
                        {"kind": "p", "text": "过去关于明清江南是否存在“早期工业化”或“内卷化增长”的学术争论，往往因缺乏连续可比的量化史料而各执一词。近年来，研究者通过系统数字化太湖流域九十余部乡镇志、三百余通工商碑刻以及存世绸庄典当账簿，成功拼接出明万历至清道光年间长达二百五十年的米价、生丝价、棉布价与机匠日工资连续序列。"},
                        {"kind": "p", "text": "计量分析表明，在十八世纪中叶以前，江南熟练丝织机匠的实际购买力（以大米斗数折算）与同期西欧荷兰、英格兰手工业工匠基本处于同一量级；直至十九世纪初江南人口密度突破每平方公里六百人、同时英国完成煤炭与珍妮纺纱机的能源技术跃迁之后，东西方劳动生产率才真正拉开了历史性的大分流。回望江南市镇的运河波光，我们看到的既不是停滞不前的封闭农耕，也不是线性的西方镜像，而是一套独具韧性与精巧分工的东亚水乡商业文明。"},
                    ],
                },
            ],
        },
    ],
    "v2d_zht_book_digital": [
        {
            "title": "第四章 森林水文截留效應與跨世代資料治理",
            "sections": [
                {
                    "title": "4.1 颱風豪雨下高山森林之逕流延遲與減洪貢獻",
                    "blocks": [
                        {"kind": "p", "text": "臺灣高山森林不僅扮演固碳與生物多樣性方舟的角色，更是維繫全島水庫壽命與減緩下游洪患的天然海綿。針對大甲溪、濁水溪與曾文溪上游十二處集水區測站過去十五年四十二場颱風暴雨之水文歷線分析指出，森林覆蓋率達百分之八十五以上的完整檜木與針闊葉混交林集水區，其尖峰洪峰到達時間較裸露崩塌或高山農業開墾區平均延遲三點四小時，單位面積尖峰逕流係數降低百分之三十六點八。"},
                        {"kind": "p", "text": "此外，完整林冠層與厚達二十公分以上的苔蘚腐殖質地被，能有效吸收強降雨動能並攔截地表細泥，使上游水庫入庫懸浮泥沙濃度壓低至開墾區的五分之一以下。以單一大型水庫清淤每立方公尺成本新臺幣六百五十元換算，中上游天然森林每年為全島水利系統節省的隱性清淤與供水淨化效益超過新臺幣四十八億元。", "footnotes": [{"marker": "4", "body": "極端單日雨量逾八百公釐之超大型颱風仍可能觸發深層岩體滑動，林相保育須與高風險潛勢區邊坡預警監測並行。"}]},
                        {"kind": "table", "id": "tbl3", "caption": "表 4-1 不同土地覆被類型於颱風豪雨（日雨量 ≥ 300mm）下之水土保持效能比較", "merged": False, "headers_html": '<tr><th>集水區土地覆被</th><th>尖峰逕流係數</th><th>洪峰延遲(小時)</th><th>年均土壤沖蝕(t/ha)</th><th>枯水期基流維持</th></tr>', "rows": [["天然檜木多層老齡林", "0.34", "+3.4 h", "1.8", "極優 (全年不斷流)"], ["次生闊葉混交林", "0.42", "+2.6 h", "3.6", "優良"], ["單一樹種人工造林", "0.51", "+1.9 h", "7.4", "中等"], ["高山菜園與開墾坡地", "0.78", "基準 (0 h)", "42.5", "低 (枯水期銳減)"]]},
                    ],
                },
                {
                    "title": "4.2 開放生態資料庫與跨世代長期觀測承諾",
                    "blocks": [
                        {"kind": "p", "text": "高山生態監測是一場以數十年為單位的馬拉松，單一三年期研究計畫往往在尚未捕捉到完整聖嬰—反聖嬰氣候震盪週期前便已結案中斷。為避免珍貴的高海拔樣區資料隨個別主持人退休而散佚，本監測網自二〇二四年起全面導入國際生態中繼資料標準（EML 2.2）與持久性數位物件識別碼（DOI），將二十年累積的微氣候、每木胸徑、碳通量與自動相機影像逐年開放供國內外學界免費下載檢驗。"},
                        {"kind": "p", "text": "面對升溫腳步未歇的二十一世紀，高山檜木霧林與冰河孑遺物種的存續仰賴今日每一次誠實的量測與果斷的保育決策。本年報期盼透過透明、嚴謹且持續累積的長期科學紀錄，凝聚社會對島嶼山林的敬畏與守護共識，讓雲霧繚繞的中央山脈永遠保有生生不息的垂直生命光譜。"},
                    ],
                },
            ],
        },
    ],
    "v2t_zht_book_digital": [
        {
            "title": "第四章 潮間帶微塑膠監測與永續漁村共管模式",
            "sections": [
                {
                    "title": "4.1 四大海岸底泥微塑膠分布特徵與溯源分析",
                    "blocks": [
                        {"kind": "p", "text": "除了海岸水泥化與氣候暖化帶來的熱白化威脅，微塑膠（粒徑小於五公釐之合成高分子碎屑）已成為滲透潮間帶食物網的隱形壓力源。二〇二五年度全島四十八處潮間帶表層五公分底泥與濾食性牡蠣樣本之拉曼顯微光譜普查顯示，西部感潮河口與漁港鄰近沙灘之微塑膠平均豐度為每公斤乾底泥一百四十二顆，顯著高於東部礫石開放海岸之二十八顆。"},
                        {"kind": "p", "text": "材質溯源結果揭露，聚丙烯（PP）與聚乙烯（PE）纖維與碎片合佔百分之六十一，其中近四成來自老化破損之養殖浮球保麗龍、廢棄尼龍漁網及海漂繩索，而非單純陸源飲料容器。自地方政府推行高密度HDPE環保浮具汰換補助（累計汰換率達百分之八十四）與漁港廢漁網定點押金回收制度後，近兩年西部養殖區沙灘發泡塑膠碎片量已顯著銳減百分之五十三點六。", "footnotes": [{"marker": "4", "body": "顯微拉曼光譜可辨識粒徑低至十微米之微塑膠聚合物類型，並同步檢出附著於塑膠表面之持久性有機污染物。"}]},
                        {"kind": "table", "id": "tbl3", "caption": "表 4-1 二〇二三年與二〇二五年全島海岸微塑膠密度與主要來源組成變動", "merged": False, "headers_html": '<tr><th>海岸分區</th><th>2023密度(顆/kg)</th><th>2025密度(顆/kg)</th><th>變動幅度</th><th>首要污染來源</th></tr>', "rows": [["西部河口與養殖區", "238", "142", "-40.3%", "破損漁具與養殖浮材"], ["北部岬灣迎風岸", "116", "94", "-19.0%", "洋流漂移綜合塑膠碎片"], ["南部珊瑚礁休憩岸", "74", "58", "-21.6%", "陸源包材與紡織微纖維"], ["東部斷層開放礫岸", "34", "28", "-17.6%", "遠洋航運漂流碎片"]]},
                    ],
                },
                {
                    "title": "4.2 社區自主保育區（OECM）與生態旅遊回饋機制",
                    "blocks": [
                        {"kind": "p", "text": "單純依靠中央法令劃設禁入型保護區，往往因缺乏在地漁民認同而陷入執法成本高昂與私採頻傳的僵局。近年於小琉球杉福、貢寮卯澳與臺東富山推動的「漁村社區自主保育與生態導覽共管模式」，將潮間帶巡守、總量管制預約與專業生態解說權交由在地協會營運，並將導覽收益的百分之三十固定提撥為海草床復育與廢網清除基金。"},
                        {"kind": "p", "text": "實施五年追蹤結果顯示，共管示範區之潮間帶螺貝與硨磲貝資源量平均回升三點一倍，在地青年返鄉從事永續海洋導覽與海洋教育之人數成長兩倍以上。這證明保育與生計並非零和拉鋸：當守護海岸成為漁村世代安身立命的榮譽與經濟基石，島嶼的潮間帶便能擁有最持久、最溫柔也最堅韌的保護力量。"},
                        {"kind": "p", "text": "展望未來十年，海岸治理機構規劃將本誌建立的潮間帶生物相基線、藻礁地形三維點雲與海草床藍碳儲量清單整併至跨部會開放海域資訊平臺，每半年自動更新侵蝕熱點與珊瑚熱壓力預警燈號。當科學監測、柔性生態工程與在地漁村自主守護三者緊密相扣，島嶼綿延千里的藍色邊界必能在氣候變遷浪潮中穩健前行。"},
                    ],
                },
            ],
        },
    ],
    "v2d_zht_mono_scan": [
        {
            "title": "第三章 輪船航運公司競爭與東亞口岸報關實務",
            "sections": [
                {
                    "title": "3.1 得忌利士輪船公司與招商局之海峽航權角力",
                    "blocks": [
                        {"kind": "p", "text": "一八七一年蘇格蘭商行得忌利士洋行（Douglas Lapraik & Co.）開闢香港—汕頭—廈門—淡水—安平定期汽輪航線，憑藉船速穩定與準點班期迅速壟斷臺灣海峽客貨運輸近二十年。為打破外輪對海峽水腳運價的獨佔定價，臺灣巡撫劉銘傳於一八八八年籌設官督商辦「商務局」，購置駕時、斯美兩艘千噸級鋼殼輪船直航上海、香港與新加坡，一度將淡水至廈門茶葉每箱運費壓低百分之三十五。"},
                        {"kind": "p", "text": "現存海關檔案中的船隻進出口報關單詳細登載了每航次旅客人數、燃煤補給噸數、郵袋件數與貨艙載重吃水深度。對照氣象日誌可見，冬季東北季風盛行期間，吃水較淺的沿岸汽輪常須在澎湖媽宮港避風二至四日，導致年關前茶葉與糖貨匯兌交割期限屢屢發生展期交涉，反映出十九世紀蒸汽航運仍深受東亞季風海洋節律制約。", "footnotes": [{"marker": "3", "body": "一八八〇年代淡水港口因沙洲淤淺，吃水超過四點三公尺之遠洋巨輪無法入港，多數烏龍茶須由定期沿岸輪轉運廈門再換裝美歐遠洋貨輪。"}]},
                        {"kind": "p", "text": "除了大宗茶葉、砂糖與樟腦出口外，進口貨單亦生動映照出近代東亞庶民物質生活的劇變：來自曼徹斯特的洋布、美國賓州鐵桶煤油、日本火柴與香港麵粉沿著通商口岸快速滲入內陸街庄，同時帶動本地傳統榨油業與手工紡織業的結構重組。"},
                    ],
                },
                {
                    "title": "3.2 海關燈塔網建置與航道水文測量",
                    "blocks": [
                        {"kind": "p", "text": "通商初期，臺灣海峽暗礁密布且缺乏夜間航標，一八六五至一八七五年十年間共有逾四十艘中外商船於鵝鑾鼻、澎湖漁翁島及淡水口外觸礁沉沒。在海關總稅務司赫德推動下，海關海務科運用船鈔稅收專款，於一八七五年至一八九〇年間相繼建成漁翁島燈塔、鵝鑾鼻武裝燈塔、高雄旗後燈塔與富貴角燈塔，配備法國進口菲涅爾折射透鏡，夜間光程可達十八至二十海里。"},
                        {"kind": "p", "text": "燈塔守塔員除每夜定時點亮煤油燈與發條旋轉機構外，尚兼任氣象觀測與潮汐紀錄任務。這批由近代海關體系建立的海上安全與氣象基礎設施，不僅大幅壓低海難損失，更將孤懸海外的島嶼口岸穩固嵌入近代東亞跨洋航運網絡之中。"},
                    ],
                },
            ],
        },
        {
            "title": "第四章 跨國商貿檔案校勘凡例與索引說明",
            "sections": [
                {
                    "title": "4.1 多語地名、幣制與舊度量衡換算準則",
                    "blocks": [
                        {"kind": "p", "text": "整理十九世紀東亞商港文書最易產生訛誤之處，在於同一口岸與商號於中文契據、英文海關冊與日文領事報告中往往呈現迥異拼寫（如淡水作 Tamsui、安平作 Anping 或 Taiwanfu、打狗作 Takow）。本彙編於每件史料首頁均附統一標準地名對照碼與公曆—農曆日期換算表，並將海關兩、庫平兩、墨銀元與日圓依當年上海與香港掛牌年均匯價並列換算。"},
                        {"kind": "p", "text": "透過嚴謹的文獻校勘、標準化統計表格重構與原始影像對照，近代東亞商港貿易史料不再是塵封庫房的零碎紙頁，而能轉化為連結海洋史、經濟史與法制史的立體研究資料庫，為後人理解東亞全球化起點提供最紮實的實證基石。"},
                    ],
                },
            ],
        },
    ],
    "v2t_zht_mono_scan": [
        {
            "title": "第三章 交趾陶剪黏屋脊與大木棟架比例法式",
            "sections": [
                {
                    "title": "3.1 屋面起翹燕尾脊與剪黏泥塑工藝",
                    "blocks": [
                        {"kind": "p", "text": "傳統寺廟建築自遠處映入眼簾的第一道剪影，便是如飛鳥展翅般向上揚起的燕尾屋脊與五彩斑斕的屋頂剪黏裝飾。剪黏工藝先以鐵絲紮出武將騎馬或雙龍搶珠之立體骨架，再敷以石灰、麻絨與黑糖水調和的灰泥塑形，趁灰漿未乾前將色彩鮮豔的彩色瓷碗敲碎修剪成弧形甲片與花瓣逐片鑲嵌，使作品在南國烈日與豪雨沖刷下歷經數十年依舊晶瑩閃耀。"},
                        {"kind": "p", "text": "屋脊兩端高翹的「燕尾」與圓潤低垂的「馬背」不僅區分建築的官民禮制等級，在結構上亦透過加重屋脊兩端配重來平衡中央大樑的彎矩應力。匠師們深諳屋頂裝飾距離地面逾十公尺的仰視透視規律，刻意將屋脊人物的頭部與手部比例放大百分之十五，並調整戲齣動作朝向廟埕下方傾斜二十度，讓仰望的信眾得以清晰辨識每一尊神將的威儀神態。", "footnotes": [{"marker": "3", "body": "傳統剪黏灰泥須經三個月以上陳化發酵（養灰），方能避免日曬收縮龜裂並牢牢咬合瓷片與鐵絲骨架。"}]},
                        {"kind": "p", "text": "在木作與泥作的交接線上，大木匠師還運用「步口通隨」、「束隨」與「雞舌」等層疊雕花構件承托屋面桁木，使室內抬樑式穿斗木構架在視覺上由粗壯柱樑層層過渡為輕盈細膩的透雕花鳥，消解了大跨距屋頂的沉重壓迫感。"},
                    ],
                },
                {
                    "title": "3.2 篙尺法式與魯班尺吉數體系",
                    "blocks": [
                        {"kind": "p", "text": "傳統大木司阜開工營造前，並不繪製現代正投影施工圖，而是將整座廟宇的進深、面寬、柱高、舉折屋坡度與門窗淨尺寸，全數以墨線與暗號刻畫在一根約三公尺長的方木棒——「篙尺」（又稱丈篙）之上。篙尺上的每一組尺寸皆須同時滿足建築比例美學與「門公尺」（魯班尺，每尺折合約四十二點九公分，分財、病、離、義、官、劫、害、本八字）之吉利紅字區間。"},
                        {"kind": "p", "text": "這套融合幾何模數與民俗宇宙觀的尺寸系統，使同一匠派即便跨海赴不同城鎮承建廟宇，也能在極短時間內讓數十名木工、石工與泥水工依據同一把篙尺精準備料，現場組裝榫卯分毫不差。"},
                    ],
                },
            ],
        },
        {
            "title": "第四章 寺廟木作劣化診斷與當代傳習工房",
            "sections": [
                {
                    "title": "4.1 白蟻防治、含水率監測與最小干預修護",
                    "blocks": [
                        {"kind": "p", "text": "亞熱帶高溫高濕環境下的木構寺廟，長期面臨臺灣家白蟻蛀蝕、屋面漏水腐朽與香火油煙沉積三大隱患。當代古蹟修護揚棄過去「抽換全根新柱」的大拆大建作法，改採微鑽阻力儀（Resistograph）檢測樑柱內部中空截面，僅就結構喪失承載力的局部區段施行「墩接」（以同樹種乾燥老材精雕燕尾榫銜接）或碳纖維隱藏補強，最大程度保留原件的歷史歲月肌理與原匠刀痕。"},
                        {"kind": "p", "text": "同時，修護現場越來越重視「工地即教室」的公開理念：在鷹架外設置安全參觀動線，邀請在地社區居民與美術設計系學生近距離觀看鑿花修補、地仗批灰與彩繪清洗實作。當傳統工藝不再被鎖在神秘高牆之後，而能成為當代人可親近、可理解、可驕傲的文化日常，百年前名匠留在樟木與彩漆上的刀筆光華，便能跨越時代長河繼續閃耀於每一座香火綿延的百年古剎之中。"},
                    ],
                },
            ],
        },
    ],
}
