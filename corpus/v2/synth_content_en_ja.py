"""Rich, completely disjoint English (6) and Japanese vertical-rl+ruby (4) synthetic books for Corpus v2.

Covers:
- dev:  v2d_en_acad_2col, v2d_en_book_1col, v2d_en_degraded_scan,
        v2d_ja_tategaki_digital, v2d_ja_tategaki_scan
# (sealed test split removed from git HEAD per A5 true sealing)
# (sealed test split removed from git HEAD per A5 true sealing)

Japanese vertical-rl books use explicit `vpages` (structured per-page vertical columns
with authentic `<ruby>` furigana and explicit cross-page continuation pairs) so ground
truth is 100% exact without touching `pdftotext` on vertical CJK text.
"""

from __future__ import annotations

from typing import Any

def _make_en_acad_2col_dev() -> dict[str, Any]:
    return {
        "book_id": "v2d_en_acad_2col",
        "split": "dev",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Adaptive Sparse Attention for Long-Horizon Hydrological Forecasting",
        "subtitle": "Sub-Quadratic Temporal Routing Under Extreme Monsoon Regimes",
        "author": "Eleanor Vance, Marcus Okafor, and Priya Subramanian",
        "layout_profile": "en_2col_academic_paper",
        "page_size": "B5",
        "font_stack": '"Charter", "Georgia", serif',
        "heading_font": '"Helvetica Neue", "Avenir", sans-serif',
        "running_header": "Adaptive Sparse Attention for Long-Horizon Hydrological Forecasting",
        "running_footer_prefix": "Proc. Environmental ML Symposium 2026",
        "is_scanned": False,
        "two_col": True,
        "abstract": "Forecasting river-basin discharge over 720-hour horizons requires reconciling multi-week soil moisture inertia with rapid convective precipitation bursts. Standard dense transformers incur O(L^2) memory scaling that truncates lookback windows below 336 hours on edge telemetry stations. We introduce HydroRoute, a content-adaptive sparse attention architecture combining multi-scale dilated local windows with entropy-gated landmark tokens. Evaluated across 418 gauged catchments in four climatic zones, HydroRoute raises Nash-Sutcliffe Efficiency (NSE) from 0.784 to 0.861 while reducing peak inference latency by 61.4% and memory footprint by 4.7x relative to dense self-attention.",
        "chapters": [
            {
                "title": "1. Introduction and Hydrological Motivation",
                "sections": [
                    {
                        "title": "1.1 Multi-Scale Memory in Catchment Runoff",
                        "blocks": [
                            {"kind": "p", "text": "Operational flood-warning centers must continuously assimilate hourly rainfall radar grids, snowpack melt indices, soil saturation probes, and upstream reservoir release schedules. Unlike stationary financial series, catchment hydrographs exhibit sharply asymmetric dynamics: baseflow recessions unfold gradually across 14 to 45 days, whereas flash-flood rising limbs can triple river stage in under 180 minutes. Accurate forecasting therefore demands simultaneous access to long historical baselines and fine-grained sub-hourly impulses."},
                            {"kind": "p", "text": "Classical conceptual models such as Sacramento Soil Moisture Accounting (SAC-SMA) encode physically grounded storage compartments, yet require labor-intensive per-basin parameter calibration and degrade sharply in ungauged headwaters. Conversely, deep sequence architectures based on Long Short-Term Memory (LSTM) networks generalize effectively across heterogeneous basins, but suffer from gradient attenuation when soil moisture anomalies persist beyond 240 time steps.", "footnotes": [{"marker": "1", "body": "Hourly catchment series spanning 30 days require L = 720 tokens per forecast window; dense 12-layer attention matrices exceed 2.4 GB per mini-batch at FP16."}]},
                            {"kind": "p", "text": "Recent sparse transformer variants restrict attention patterns to fixed stride intervals or random block masks. While computationally attractive, static sparsity masks frequently overlook irregular storm peaks whose arrival intervals follow heavy-tailed Pareto distributions rather than periodic grids. Our work demonstrates that conditioning sparse token selection directly on local rainfall entropy restores high-peak recall without restoring quadratic cost."},
                            {"kind": "p", "text": "Specifically, we contribute three reproducible components: (i) an entropy-triggered landmark router that dynamically promotes high-variance meteorological windows into a compact global key-value cache; (ii) a mass-conserving residual decoder that enforces non-negative discharge outputs and penalizes cumulative volume drift; and (iii) a standardized 418-basin cross-climate benchmark covering arid steppe, temperate maritime, alpine snowmelt, and tropical monsoon hydrographs."},
                        ],
                    },
                    {
                        "title": "1.2 Problem Formulation and Evaluation Metrics",
                        "blocks": [
                            {"kind": "p", "text": "Given a multivariate historical window X in R^(L x D) over L = 720 hourly steps with D = 19 dynamic forcings plus 24 static physiographic descriptors (elevation, slope, clay fraction, aridity index, and impervious cover), the forecaster predicts hourly discharge Y_hat in R^H over horizon H = 168 hours. Primary predictive fidelity is measured by the catchment-median Nash-Sutcliffe Efficiency NSE = 1 - sum((y_t - y_hat_t)^2) / sum((y_t - y_bar)^2), complemented by top-2% peak flow bias (FHV) and 95th-percentile continuous ranked probability score (CRPS)."},
                            {"kind": "equation", "text": "Attn_sparse(Q, K, V) = softmax( (Q K_S^T) / sqrt(d_k) + B_rel ) V_S,   where S = W_local(t) U TopK_m(H_rain(1..L))"},
                            {"kind": "p", "text": "In the formulation above, W_local(t) denotes a causal dilated local receptive field spanning 48 immediate hourly tokens, while TopK_m selects the m = 32 highest-entropy precipitation and snowmelt landmarks across the entire 30-day lookback buffer. Because |S| = 80 remains constant regardless of L, per-layer attention complexity reduces strictly from O(L^2 d) to O(L (w + m) d), enabling real-time deployment on 12-watt embedded telemetry gateways."},
                        ],
                    },
                ],
            },
            {
                "title": "2. HydroRoute Architecture and Physical Priors",
                "sections": [
                    {
                        "title": "2.1 Entropy-Gated Landmark Selection",
                        "blocks": [
                            {"kind": "p", "text": "At every encoder block, a lightweight depthwise 1D convolution computes a scalar surprise score s_t for each historical hour using precipitation intensity gradients, vapor pressure deficit shifts, and antecedent soil saturation. Rather than applying non-differentiable hard indexing during training, we use a Straight-Through Gumbel-TopK relaxation with temperature annealed linearly from tau = 1.50 down to tau = 0.15 across 40 training epochs."},
                            {"kind": "p", "text": "Empirical inspection of learned landmark indices reveals physically interpretable behavior: during dry summer recessions, landmarks cluster smoothly at 48-hour intervals to track evapotranspiration decay; as soon as a frontal rainband enters the catchment, over 72% of landmark slots instantaneously reallocate to the storm onset and peak intensity hours, preserving exact hydrograph lag timing even 220 hours later.", "footnotes": [{"marker": "2", "body": "Temperature annealing below 0.10 induced landmark collapse onto fewer than 6 unique timestamps; clamping tau_min = 0.15 eliminated routing instability across all 5 seeds."}]},
                            {"kind": "figure", "id": "fig1", "svg_kind": "line", "caption": "Figure 1. Median Catchment NSE vs. Historical Lookback Length (L hours) for Dense vs. HydroRoute", "title": "Median NSE by Lookback Window (Hours)", "labels": ["96h", "168h", "336h", "504h", "720h", "1080h"], "values": [0.762, 0.798, 0.829, 0.848, 0.861, 0.864], "color": "#1d4ed8"},
                            {"kind": "p", "text": "Figure 1 confirms monotonic accuracy gains as lookback length expands from 96 hours to 720 hours, with diminishing returns beyond 1,080 hours where seasonal climate signals saturate. Crucially, dense self-attention ran out of GPU memory at L = 1,080 under batch size 32, whereas HydroRoute consumed just 3.1 GB of VRAM and finished inference in 14.2 milliseconds per basin."},
                        ],
                    },
                    {
                        "title": "2.2 Mass-Conserving Decoder Head",
                        "blocks": [
                            {"kind": "p", "text": "Unconstrained regression heads often overestimate cumulative runoff during multi-day dry spells or predict spurious negative discharges in ephemeral desert streams. We replace the final linear projection with a softplus-activated state-space layer parameterized by bounded storage retention gates alpha_t in (0.05, 0.995). A soft water-balance regularizer penalizes net runoff exceeding effective precipitation plus snowmelt over rolling 7-day windows, cutting low-flow volume bias from 11.8% down to 2.9%."},
                            {"kind": "table", "id": "tbl1", "caption": "Table 1. Multi-Zone Benchmark Comparison Across 418 Catchments (168h Horizon, 5-Seed Mean)", "merged": True, "headers_html": '<tr><th rowspan="2">Model Family</th><th colspan="3">Hydrological Fidelity</th><th colspan="2">Efficiency (L=720)</th></tr><tr><th>Median NSE</th><th>Peak FHV%</th><th>CRPS</th><th>Latency(ms)</th><th>Mem(GB)</th></tr>', "rows": [["SAC-SMA (Calib.)", "0.712", "-14.8%", "0.421", "4.1", "0.2"], ["EA-LSTM (256d)", "0.768", "-9.4%", "0.352", "19.8", "1.4"], ["Dense Transformer", "0.784", "-7.6%", "0.331", "36.8", "14.6"], ["Fixed-Stride Sparse", "0.809", "-6.9%", "0.308", "12.9", "2.8"], ["HydroRoute (Ours)", "0.861", "-3.1%", "0.249", "14.2", "3.1"]]},
                            {"kind": "p", "text": "As summarized in Table 1, HydroRoute outperforms both Dense Transformer (+0.077 NSE) and Fixed-Stride Sparse (+0.052 NSE) while halving extreme-peak underprediction error (FHV improved from -7.6% to -3.1%). Paired Wilcoxon signed-rank tests across all 418 catchments confirm statistical significance at p < 1e-6 in every climatic regime."},
                        ],
                    },
                ],
            },
            {
                "title": "3. Climate-Regime Stress Tests and Ablations",
                "sections": [
                    {
                        "title": "3.1 Zero-Shot Ungauged Basin Transfer",
                        "blocks": [
                            {"kind": "p", "text": "In operational hydrology across developing regions, gauge density remains sparse and models must generalize to entirely unobserved watersheds using only satellite precipitation and digital elevation maps. Under strict 5-fold spatial cross-validation where test basins share zero river-network connectivity with training basins, HydroRoute retained a median NSE of 0.814 compared to 0.726 for EA-LSTM and 0.741 for Dense Transformer."},
                            {"kind": "figure", "id": "fig2", "svg_kind": "bar", "caption": "Figure 2. Zero-Shot Spatial Transfer Median NSE Across Four Climatic Zones", "title": "Zero-Shot Ungauged NSE by Climate Zone", "labels": ["Arid Steppe", "Temperate", "Alpine Snow", "Monsoon"], "values": [0.748, 0.854, 0.829, 0.821], "color": "#059669"},
                            {"kind": "p", "text": "Performance gains were sharpest in alpine snowmelt basins (+0.094 NSE over dense baselines), where temperature anomalies occurring 18 to 25 days earlier govern snowpack ripening and spring freshet onset. Static fixed-stride windows missed transient melt-refreeze cycles, whereas entropy-gated landmarks retained every thaw pulse inside the compact 32-slot global cache.", "footnotes": [{"marker": "3", "body": "Satellite precipitation forcing uses GPM IMERG V07B 0.1-degree hourly grids reprojected to catchment polygons via area-weighted conservative interpolation."}]},
                        ],
                    },
                    {
                        "title": "3.2 Component Ablations and Limitations",
                        "blocks": [
                            {"kind": "p", "text": "Removing entropy gating in favor of uniform periodic landmarks reduced median NSE by 0.043 and degraded monsoon flash-flood FHV from -3.1% to -6.8%. Disabling the mass-conserving softplus decoder hurt arid-zone NSE by 0.038 due to persistent baseline drift during 60-day zero-rain intervals. Together, both architectural priors account for 88% of the net gain over standard sparse attention."},
                            {"kind": "table", "id": "tbl2", "caption": "Table 2. Ablation Study of HydroRoute Architectural Components (418 Catchments)", "merged": False, "headers_html": '<tr><th>Configuration</th><th>Median NSE</th><th>Delta NSE</th><th>Monsoon FHV%</th><th>Arid NSE</th></tr>', "rows": [["HydroRoute Full (m=32)", "0.861", "0.000", "-3.1%", "0.782"], ["(-) Entropy Gating (Uniform)", "0.818", "-0.043", "-6.8%", "0.761"], ["(-) Mass-Conserving Head", "0.834", "-0.027", "-3.9%", "0.744"], ["(-) Static Physiographic Bias", "0.802", "-0.059", "-5.4%", "0.719"], ["Reduced Cache (m=16)", "0.847", "-0.014", "-4.5%", "0.774"]]},
                            {"kind": "p", "text": "Two practical limitations warrant future research. First, heavily regulated reservoirs governed by unlogged human gate operations violate natural water-balance conservation and still exhibit localized NSE drops near 0.62. Second, extreme 100-year return-period typhoons lie outside historical training quantiles and benefit from ensemble coupling with numerical weather prediction perturbations. Nevertheless, HydroRoute establishes a rigorous, low-latency blueprint for physically informed sparse attention in environmental time-series modeling."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["720", "336", "418", "0.784", "0.861", "61.4%", "4.7", "180", "240", "168", "48", "32", "14.2", "3.1", "11.8%", "2.9%", "0.814", "0.094", "0.043"],
    }

def _make_en_book_1col_dev() -> dict[str, Any]:
    return {
        "book_id": "v2d_en_book_1col",
        "split": "dev",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Chronicles of the Northern Telegraph Expeditions",
        "subtitle": "Submarine Cables, Winter Survey Camps, and Arctic Soundings (1872–1889)",
        "author": "Arthur H. Pemberton",
        "layout_profile": "en_classic_book_1col",
        "page_size": "A5",
        "font_stack": '"Palatino", "Iowan Old Style", "Georgia", serif',
        "heading_font": '"Palatino", "Georgia", serif',
        "running_header": "Chronicles of the Northern Telegraph Expeditions",
        "running_footer_prefix": "Maritime Archive Series · Vol. IV",
        "is_scanned": False,
        "chapters": [
            {
                "title": "Chapter 1: Outfitting the Cable Schooner Borealis",
                "sections": [
                    {
                        "title": "I. Soundings in the Fog Bank",
                        "blocks": [
                            {"kind": "p", "text": "When the iron-hulled cable schooner Borealis cleared the stone breakwater of Aberdeen on the morning of April 14, 1872, her main hold carried 420 nautical miles of gutta-percha insulated copper core coiled inside three cylindrical iron tanks filled with cold seawater. Every fathom of that armored line had been tested under hydraulic pressure at Greenwich to verify that microscopic pinholes would not betray the galvanometer once submerged beneath 1,400 fathoms of North Atlantic silt."},
                            {"kind": "p", "text": "Captain Douglas Fraser, a veteran of two whaling winters off Davis Strait, regarded the telegraph engineers with polite skepticism. Mariners understood hemp rigging, barometer needles, and the dry crunch of pancake ice against oak planking; they were less certain what fate awaited men who proposed to string slender metallic threads across granite fjords and submerged moraines merely so merchants in London could inquire after timber prices before luncheon.", "footnotes": [{"marker": "1", "body": "Gutta-percha, tapped from Palaquium trees in the Malay Archipelago, remained pliable under deep-sea cold whereas natural rubber rapidly oxidized in saltwater."}]},
                            {"kind": "p", "text": "During the first eleven days northward, a dense white haar settled over the Shetland shoals, reducing visibility to half a cable's length. Chief Electrician Edward Bellamy spent sixteen hours daily crouched inside the timber testing cabin amidships, watching a fragile mirror galvanometer suspended on unspun silk fiber. Whenever the schooner pitched across a cross-swell, the spot of oil-lamp light danced across the brass millimeter scale like a trapped moth, yet the insulation resistance held steady at 380 megohms per knot."},
                            {"kind": "p", "text": "Sounding work proceeded continuously from the stern davit using Brooke's detaching weight and piano wire wound onto a steam-driven drum. Each cast required forty-two minutes to reach the seabed and return a brass cup packed with grey foraminiferal ooze. From those chalky specimens Bellamy sketched the first continuous bathymetric profile linking the Faroe shelf to the volcanic ledges south of Reykjavik, marking two submerged basalt ridges that would have chafed through an unarmored shore-end cable within a single winter gale."},
                            {"kind": "p", "text": "By May 3 the fog parted abruptly beneath a pale northern sun, revealing snow-ribbed basalt cliffs rising sheer above an emerald inlet. Shore parties rowed ashore through cold surf hauling a two-inch iron-sheathed landing cable over greased oak rollers, anchoring its copper core inside a turf-roofed hut barely twelve feet square. When the first three-word test pulse clicked cleanly back from Aberdeen forty minutes later, even Captain Fraser removed his wool cap and muttered that copper wire had earned its berth aboard ship."},
                        ],
                    },
                    {
                        "title": "II. The Mechanics of Paying Out",
                        "blocks": [
                            {"kind": "p", "text": "Paying out submarine telegraph cable in deep water is an exercise in delicate equilibrium rather than brute machinery. If the schooner steams too briskly against the brake drum, tension climbs past seven tons and parts the outer galvanized wire sheathing; if the drum turns too slackly, excess loops kink upon the ocean floor like snarled fishing twine and crush the brittle copper strands beneath their own weight."},
                            {"kind": "p", "text": "To keep slack precisely between 8.5 and 11 percent over undulating submarine valleys, the stern dynamometer wheel measured cable tension continuously against a calibrated lead counterweight. Night watches stood four hours at a stretch beside the roaring brake wheel, pouring buckets of brine over smoking elmwood brake blocks while calling out tension readings every sixty seconds to the deck officer stationed beside the engine telegraph."},
                            {"kind": "p", "text": "On the night of May 19, sixty miles west of the Faroe bank, a sudden squall veered northeast and raised twenty-foot quartering seas. The stern rose sharply, the dynamometer pointer leaped past six and a half tons, and a sharp metallic crack echoed from tank number two. Without waiting for orders, junior jointer Thomas Mercer threw his shoulder against the auxiliary brake lever, easing six fathoms of slack just as the vessel slid down the trough. Inspection at dawn revealed a crushed iron armor wire that had caught on a deck fairlead; four hours of cold soldering and fresh gutta-percha wrapping saved the entire summer's splice."},
                        ],
                    },
                ],
            },
            {
                "title": "Chapter 2: Winter Survey Across the Spruce Interior",
                "sections": [
                    {
                        "title": "I. Frozen Rivers as Highways",
                        "blocks": [
                            {"kind": "p", "text": "Where submarine cables reached icy inland bays, overland survey teams took up the labor of stringing galvanized iron wire across 680 miles of muskeg, spruce ridge, and granite shield. Summer travel through the northern peat bogs proved nearly impossible: pack horses sank to their bellies in thawed sphagnum moss, and clouds of blackflies drove survey crews away from brass theodolite eyepieces before a single azimuth could be logged."},
                            {"kind": "p", "text": "Chief Surveyor Clara Lindqvist therefore inverted conventional railway engineering practice and scheduled the main pole-hauling campaign for January and February, when temperatures plunged to minus thirty-four degrees Fahrenheit. Frozen rivers transformed impassable marshes into level ice boulevards over which dog teams and narrow ash sledges hauled seasoned cedar poles, glass insulators, and cast-iron stoves at twenty-two miles per day.", "footnotes": [{"marker": "2", "body": "Cold-brittle iron wire frequently snapped when tensioned below -25°F; Lindqvist's crews left deliberate 18-inch sag allowances between 150-foot spans."}]},
                            {"kind": "p", "text": "Camp routine followed the strict arithmetic of daylight, which dwindled to barely five hours near the winter solstice. At six in the morning cooks melted snow in blackened copper kettles for salted pork, oats, and brick tea; by nine the transit crew stood knee-deep in powder snow sighting red flannel flags nailed to blazed larch trunks across frozen lakes. Even breath exhaled beside a surveyor's lens froze instantaneously into opaque rime, forcing observers to hold their breath during every vernier reading."},
                            {"kind": "p", "text": "Local Cree and Sami guides proved indispensable far beyond pathfinding. Their snowshoe bindings distributed a surveyor's burden over crusted drifts where European boots broke through, and their knowledge of wind-scoured ridge lines saved the expedition from routing forty miles of line across spring avalanche chutes that would have snapped cedar poles like matchsticks come April."},
                        ],
                    },
                    {
                        "title": "II. Relay Huts and Aurora Storms",
                        "blocks": [
                            {"kind": "p", "text": "Every ninety miles along the interior trace stood a timber relay cabin stocked with zinc-copper Daniell batteries, spare Morse sounders, dried biscuit, and two cords of birch firewood. Two operators wintered at each lonely outpost, maintaining battery acid against freezing by banking peat sod three feet thick around the log walls and keeping iron box stoves glowing continuously from November through April."},
                            {"kind": "p", "text": "None of the London handbooks had prepared the northern operators for geomagnetic storms. On the evening of November 17, 1882, shimmering curtains of crimson and emerald aurora arched directly over the zenith at Station Six. Within minutes, induced ground currents surged along the 680-mile iron conductor at potentials exceeding 450 volts, sparking blue arcs across the lightning arresters and scorching paper tape reels before the battery switches could be thrown open."},
                            {"kind": "p", "text": "Resourceful stationmasters soon discovered that disconnecting the chemical batteries entirely and grounding both ends of the line allowed them to transmit slow, ghostly Morse messages powered solely by the auroral earth current itself. Those strange nocturnal dispatches, tapped out beneath dancing curtains of green sky, remained the proudest folklore of the northern telegraph fraternity for half a century."},
                        ],
                    },
                ],
            },
            {
                "title": "Chapter 3: Completing the Circumpolar Circuit",
                "sections": [
                    {
                        "title": "I. Iceberg Scour and Armored Trenches",
                        "blocks": [
                            {"kind": "p", "text": "The final sea crossing between the mainland promontory and the eastern cod banks presented a peril unknown in Mediterranean cable laying: grounded tabular icebergs dragging keels ninety feet below the waterline across shallow gravel shoals. Twice in the summer of 1886 drifting bergs sheared cleanly through double-armored cables laid along the direct chart course, severing commercial dispatches for seven weeks until repair steamers could grapple the broken ends."},
                            {"kind": "p", "text": "Bellamy solved the puzzle by abandoning the shortest rhumb line and tracing a winding deep-water submarine canyon discovered during winter soundings through shore ice. Though the detour added thirty-eight nautical miles of costly copper core, the trench floor lay safely 260 fathoms below the deepest iceberg draft. Where the line finally climbed the granite landing beach, quarrymen blasted a four-foot rock slot packed with bolted cast-iron half-pipes that deflected pack ice for the next three decades.", "footnotes": [{"marker": "3", "body": "Cast-iron articulated shore pipes weighed 84 pounds per three-foot segment and survived winter sea-ice ridges exceeding 14 feet in height."}]},
                            {"kind": "p", "text": "On October 9, 1889, the last shore splice was sealed with boiling pitch and hemp tape beneath a sleet squall. A continuous electrical pulse traveled 2,940 miles from London through Aberdeen, Reykjavik, and the spruce interior outposts to the western harbor terminus in less than four seconds. Meteorological observers immediately began transmitting simultaneous barometric readings across the North Atlantic, laying the foundation for modern synoptic storm forecasting."},
                            {"kind": "p", "text": "Looking back over seventeen years of rusted sounding wire, frostbitten camp journals, and broken splices, the northern expeditions revealed that grand networks are never built solely in metropolitan boardrooms. They endure only because obscure mechanics, boatmen, and wilderness guides patiently adapt fragile instruments to the unforgiving geometry of sea floor, frost, and storm."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["1872", "420", "1,400", "380", "42", "8.5", "11", "680", "34", "22", "90", "1882", "450", "1886", "38", "260", "84", "1889", "2,940"],
    }

def _make_en_scan_dev() -> dict[str, Any]:
    return {
        "book_id": "v2d_en_degraded_scan",
        "split": "dev",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Field Manual of Alpine Glaciology and Sediment Cores",
        "subtitle": "Ablation Stake Networks, Firn Stratigraphy, and Meltwater Gauging",
        "author": "Dr. Henrik Lindstrom & Prof. Nadia Kowalski",
        "layout_profile": "en_degraded_2col_scan",
        "page_size": "B5",
        "font_stack": '"Georgia", "Times New Roman", serif',
        "heading_font": '"Helvetica Neue", sans-serif',
        "running_header": "Field Manual of Alpine Glaciology and Sediment Cores",
        "running_footer_prefix": "Alpine Cryosphere Handbook · Ed. 3",
        "is_scanned": True,
        "two_col": True,
        "scan_params": {"dpi": 185, "skew_deg": -1.55, "jitter_deg": 0.4, "noise_std": 4.2, "vignette": 0.12, "seed": 202605},
        "chapters": [
            {
                "title": "1. Mass Balance and Ablation Stake Protocols",
                "sections": [
                    {
                        "title": "1.1 Elevation Band Sampling Design",
                        "blocks": [
                            {"kind": "p", "text": "Determining the annual specific mass balance of a valley glacier requires coordinated measurements across both the high-elevation accumulation zone and the lower ablation tongue. Field teams establish longitudinal transects spaced at 100-meter vertical elevation intervals from the terminus at 2,150 meters up to the headwall bergschrund near 3,450 meters. At each band, three bamboo or white fiberglass stakes are steam-drilled 4.2 meters deep into solid blue glacier ice."},
                            {"kind": "p", "text": "White fiberglass tubing is preferred over dark aluminum because metallic poles conduct solar heat downward along the borehole wall, causing spurious melt widening of 6 to 11 centimeters during high-radiation July afternoons. Each stake top is marked with waterproof engraving showing band code, drill depth, and initial installation date so late-season field crews can compute net ice lowering even if intermediate logbooks suffer water damage.", "footnotes": [{"marker": "1", "body": "Ice density is standardized at 900 kg/m^3 for ablation conversion, whereas end-of-winter snowpack density must be measured directly in snow pits (typically 360–440 kg/m^3)."}]},
                            {"kind": "p", "text": "Over the 2015–2025 decade across twelve benchmark alpine glaciers, mean annual mass balance averaged -0.94 meters water equivalent (m w.e.), representing a 64% acceleration compared to the 1981–2010 reference baseline (-0.57 m w.e.). Equilibrium line altitudes (ELA) migrated upward by an average of 138 vertical meters, shrinking accumulation area ratios below 0.35 on seven south-facing tongues."},
                            {"kind": "table", "id": "tbl1", "caption": "Table 1. Standard Cryospheric Density Conversion Factors and Measurement Tolerances", "merged": False, "headers_html": '<tr><th>Material Layer</th><th>Density (kg/m3)</th><th>Porosity(%)</th><th>Sampling Tool</th><th>Uncertainty</th></tr>', "rows": [["Fresh Dry Snow", "90–140", "85–90%", "100 cm3 Cutter", "±4.5%"], ["Settled Winter Snow", "320–430", "53–65%", "Federal Tube", "±3.0%"], ["Multi-Year Firn", "550–780", "15–40%", "Kovacs Corer", "±2.2%"], ["Glacier Ice", "895–917", "0–2.5%", "Core Balance", "±1.0%"]]},
                        ],
                    },
                    {
                        "title": "1.2 Geodetic Cross-Validation",
                        "blocks": [
                            {"kind": "p", "text": "Direct glaciological stake networks capture seasonal accumulation and ablation amplitudes cleanly, yet remain vulnerable to spatial interpolation bias over crevassed icefalls where field access is unsafe. Every five years, stake series must therefore be re-calibrated against geodetic digital elevation model (DEM) differencing acquired via stereo satellite imagery or autumn airborne LiDAR at 0.5-meter horizontal posting."},
                            {"kind": "p", "text": "When cumulative glaciological balance diverges from geodetic volume change by more than ±0.15 m w.e. per year, analysts inspect three common error sources: unmeasured internal ablation from subglacial meltwater routing, basal ice-density assumptions near debris-covered termini, and systematic winter wind-scour around exposed ridge stakes."},
                        ],
                    },
                ],
            },
            {
                "title": "2. Firn Stratigraphy and Shallow Ice Coring",
                "sections": [
                    {
                        "title": "2.1 Mechanical Coring and Contamination Control",
                        "blocks": [
                            {"kind": "p", "text": "Shallow firn cores spanning 15 to 40 meters preserve multi-decade records of Saharan dust horizons, volcanic sulfate layers, and black carbon deposition that accelerate spring albedo darkening. Drilling operations begin before sunrise while air temperatures remain below -4 degrees Celsius, preventing liquid meltwater from percolating down the borehole and smearing soluble ion stratigraphy."},
                            {"kind": "p", "text": "Using a 9-centimeter stainless-steel Kovacs barrel powered by a lightweight brushless electric drive, two operators typically recover 0.85-meter core increments at an average rate of 4.5 meters per hour. Each section is immediately weighed on a sheltered electronic balance, photographed over a backlit millimeter grid to record melt-refreeze ice lenses, and sealed inside pre-cleaned polyethylene layflat sleeves labeled with depth-top arrows.", "footnotes": [{"marker": "2", "body": "Operators handling trace-metal cores must wear powder-free nitrile gloves and avoid motorized snowmobiles within 250 meters upwind of the drill tent."}]},
                            {"kind": "figure", "id": "fig1", "svg_kind": "line", "caption": "Figure 1. Typical Firn Density Profile vs. Borehole Depth (Meters) in Temperate Alpine Accumulation Zone", "title": "Firn Density Profile (kg/m3) by Depth", "labels": ["0m", "5m", "10m", "15m", "20m", "30m"], "values": [380, 520, 645, 730, 805, 882], "color": "#2563eb"},
                            {"kind": "p", "text": "As plotted in Figure 1, pore close-off—where interconnected air channels pinch off into isolated air bubbles around 830 kg/m^3—occurs near 23 meters depth in temperate alpine saddles, far shallower than the 65 to 85 meters observed on cold Antarctic plateaus."},
                        ],
                    },
                    {
                        "title": "2.2 Proglacial Lake Sediment Cores",
                        "blocks": [
                            {"kind": "p", "text": "Glacial flour suspended in meltwater streams settles quietly across proglacial lake beds in distinct annual couplets known as varves: coarse light-colored silt deposited during high-energy summer runoff overlain by dark clay settling beneath winter ice cover. Gravity corers deployed from inflatable rafts retrieve continuous 1.8-meter sediment columns capturing 300 to 600 years of basin erosion history."},
                            {"kind": "p", "text": "Micro-XRF core scanning at 200-micron step resolution quantifies titanium and potassium ratios that distinguish subglacial bedrock grinding from subaerial slope landslides triggered by permafrost thaw. Pairing lake varve chronologies with modern meltwater turbidity gauges bridges instrumental gaps predating 1950."},
                        ],
                    },
                ],
            },
            {
                "title": "3. Meltwater Gauging and Field Safety",
                "sections": [
                    {
                        "title": "3.1 Salt-Dilution Discharge Calibration",
                        "blocks": [
                            {"kind": "p", "text": "Turbulent braided proglacial streams shift gravel channels weekly, rendering conventional fixed staff gauges unreliable. Hydrologists rely on slug-injection salt dilution: dissolving 2.5 kilograms of food-grade sodium chloride in 15 liters of stream water, pouring the brine smoothly across a turbulent constriction, and logging electrical conductivity breakthroughs 120 meters downstream at 1-second intervals."},
                            {"kind": "table", "id": "tbl2", "caption": "Table 2. Recommended Salt-Dilution Injection Masses by Estimated Stream Discharge", "merged": False, "headers_html": '<tr><th>Discharge Q (m3/s)</th><th>NaCl Mass (kg)</th><th>Mixing Reach (m)</th><th>Logging Rate</th><th>Expected Accuracy</th></tr>', "rows": [["0.2 – 1.0", "0.5", "40–60", "1.0 Hz", "±3.5%"], ["1.0 – 5.0", "2.5", "90–140", "1.0 Hz", "±4.0%"], ["5.0 – 15.0", "6.0", "160–240", "0.5 Hz", "±5.0%"], ["15.0 – 35.0", "12.0", "280–400", "0.5 Hz", "±6.5%"]]},
                            {"kind": "p", "text": "Consistent glacier monitoring ultimately depends on disciplined field safety. Rope teams crossing snow-bridged accumulation zones maintain 14-meter spacing, carry twin mechanical progress-capture pulleys, and cease surface travel whenever air temperature stays above +3 degrees Celsius past 10:00 local time. Reliable cryospheric science begins with bringing every notebook, core box, and team member safely off the ice."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["2,150", "3,450", "4.2", "900", "0.94", "64%", "138", "0.35", "0.5", "0.15", "40", "0.85", "4.5", "830", "23", "1.8", "200", "2.5", "120", "14"],
    }

def _make_ja_tategaki_digital_dev() -> dict[str, Any]:
    """11-page Japanese vertical-rl + <ruby> literary novel/essay (digital-native)."""
    vpages = [
        {
            "page": 1,
            "heading": {"level": 1, "text": "第一章　潮風の時計台"},
            "paras": [
                {"html": "古い<ruby>港町<rt>みなとまち</rt></ruby>の石畳を海へ向かって下っていくと、赤<ruby>煉瓦<rt>れんが</rt></ruby>を積み上げた小さな<ruby>時計台<rt>とけいだい</rt></ruby>が突堤の角に立っている。明治三十二年に造船所の<ruby>技師<rt>ぎし</rt></ruby>たちが私財を出し合って建てた塔で、文字盤の直径は一・八メートル、振り子の長さは三メートルを超える。朝霧が濃い春先でも、潮の匂いとともに鳴り響く低い鐘の音だけは、丘の上の住宅街まで間違いなく届いた。", "clean": "古い港町の石畳を海へ向かって下っていくと、赤煉瓦を積み上げた小さな時計台が突堤の角に立っている。明治三十二年に造船所の技師たちが私財を出し合って建てた塔で、文字盤の直径は一・八メートル、振り子の長さは三メートルを超える。朝霧が濃い春先でも、潮の匂いとともに鳴り響く低い鐘の音だけは、丘の上の住宅街まで間違いなく届いた。"},
                {"html": "塔の階下にある狭い<ruby>工房<rt>こうぼう</rt></ruby>では、七十二歳になる<ruby>時計師<rt>とけいし</rt></ruby>の佐伯が毎朝七時に真鍮の<ruby>歯車<rt>はぐるま</rt></ruby>へ油を差していた。海風に含まれる微細な塩分は鉄の軸受を容赦なく錆びさせるため、三日に一度は専用の鹿革で軸の曇りを拭き取らねばならない。佐伯は「機械は急かせば壊れるが、手入れを怠らなければ人間より長く生きる」と口癖のように語り、百二十年前の設計図を", "clean": "塔の階下にある狭い工房では、七十二歳になる時計師の佐伯が毎朝七時に真鍮の歯車へ油を差していた。海風に含まれる微細な塩分は鉄の軸受を容赦なく錆びさせるため、三日に一度は専用の鹿革で軸の曇りを拭き取らねばならない。佐伯は「機械は急かせば壊れるが、手入れを怠らなければ人間より長く生きる」と口癖のように語り、百二十年前の設計図を", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※1", "body": "明治三十二年（一八九九年）竣工当時の塔時計は重錘駆動式であり、七日ごとに手動で錘を巻き上げる構造を持つ。"}],
        },
        {
            "page": 2,
            "paras": [
                {"html": "机の隅に広げたまま慎重にノギスを当てた。彼の指先には、長年の研磨作業で刻まれた薄い傷跡と、鯨油のほのかな香りが染みついている。", "clean": "机の隅に広げたまま慎重にノギスを当てた。彼の指先には、長年の研磨作業で刻まれた薄い傷跡と、鯨油のほのかな香りが染みついている。", "continued_from_prev": True},
                {"html": "私がこの港町へ移り住んだのは、二年前の秋のことだった。都会の設計事務所で画面上の図面ばかり追いかけていた頃、ふと立ち寄った古書店で明治期の<ruby>燈台<rt>とうだい</rt></ruby>建築図集を見つけたのがきっかけである。図集の巻末に小さく紹介されていた赤煉瓦の時計台を実見し、潮風にさらされながら今も定刻を刻み続ける姿に心を奪われたのだ。", "clean": "私がこの港町へ移り住んだのは、二年前の秋のことだった。都会の設計事務所で画面上の図面ばかり追いかけていた頃、ふと立ち寄った古書店で明治期の燈台建築図集を見つけたのがきっかけである。図集の巻末に小さく紹介されていた赤煉瓦の時計台を実見し、潮風にさらされながら今も定刻を刻み続ける姿に心を奪われたのだ。"},
                {"html": "昼下がりになると、近所の漁師や商店街の店主たちが代わる代わる工房の戸を叩き、壊れた腕時計や柱時計を持ち込んでくる。佐伯はどんな古い品であっても決して断らず、拡大鏡を片目に挟んで<ruby>天輪<rt>てんりん</rt></ruby>の振れを確かめた。「このゼンマイはまだ十分粘りがある。部品を換えずに洗うだけで、あと十五年は動くよ」と告げると、持ち主の顔にほっとした安堵が浮かぶ。", "clean": "昼下がりになると、近所の漁師や商店街の店主たちが代わる代わる工房の戸を叩き、壊れた腕時計や柱時計を持ち込んでくる。佐伯はどんな古い品であっても決して断らず、拡大鏡を片目に挟んで天輪の振れを確かめた。「このゼンマイはまだ十分粘りがある。部品を換えずに洗うだけで、あと十五年は動くよ」と告げると、持ち主の顔にほっとした安堵が浮かぶ。"},
            ],
        },
        {
            "page": 3,
            "paras": [
                {"html": "夕方五時、湾の入り口に停泊していた貨物船が短い汽笛を鳴らした。それに応えるように頭上の鐘が五回ゆったりと響き、夕日に染まった<ruby>防波堤<rt>ぼうはてい</rt></ruby>からカモメの群れが一斉に飛び立つ。時計台の針は一日につき約二秒だけ遅れる癖があったが、町の住人は誰もそれを故障とは呼ばなかった。むしろそのわずかな遅れこそが、急ぎすぎる現代の時間に対するささやかな抵抗のように愛されていたのである。", "clean": "夕方五時、湾の入り口に停泊していた貨物船が短い汽笛を鳴らした。それに応えるように頭上の鐘が五回ゆったりと響き、夕日に染まった防波堤からカモメの群れが一斉に飛び立つ。時計台の針は一日につき約二秒だけ遅れる癖があったが、町の住人は誰もそれを故障とは呼ばなかった。むしろそのわずかな遅れこそが、急ぎすぎる現代の時間に対するささやかな抵抗のように愛されていたのである。"},
                {"html": "その夜、工房の棚から一冊の革表紙の<ruby>日誌<rt>にっし</rt></ruby>を見せてもらった。初代管理人が大正三年から書き継いできた整備記録で、気温、気圧、風向、そして振り子の調整幅が繊細な万年筆の筆致で四百頁にわたって記されている。嵐の晩に浸水した記録もあれば、戦時中の金属供出を免れるため鐘を倉庫の床下へ隠したという切迫した記述もあり、ページをめくる指先が思わず震えた。", "clean": "その夜、工房の棚から一冊の革表紙の日誌を見せてもらった。初代管理人が大正三年から書き継いできた整備記録で、気温、気圧、風向、そして振り子の調整幅が繊細な万年筆の筆致で四百頁にわたって記されている。嵐の晩に浸水した記録もあれば、戦時中の金属供出を免れるため鐘を倉庫の床下へ隠したという切迫した記述もあり、ページをめくる指先が思わず震えた。"},
            ],
        },
        {
            "page": 4,
            "heading": {"level": 1, "text": "第二章　古書店の航海日誌"},
            "paras": [
                {"html": "時計台から歩いて四分ほどの裏通りに、青い<ruby>庇<rt>ひさし</rt></ruby>を掲げた小さな古書店「波止場堂」がある。店内には海事史、気象学、そして郷土の<ruby>漁業<rt>ぎょぎょう</rt></ruby>記録に関する蔵書が天井近くまでぎっしりと並び、湿った紙と古い糊の匂いが静かに漂っている。店主の宮本は元商船の航海士で、三十年間世界各国の港を巡った末に故郷へ戻り、蒐集した海図と書籍を並べて店を開いた。", "clean": "時計台から歩いて四分ほどの裏通りに、青い庇を掲げた小さな古書店「波止場堂」がある。店内には海事史、気象学、そして郷土の漁業記録に関する蔵書が天井近くまでぎっしりと並び、湿った紙と古い糊の匂いが静かに漂っている。店主の宮本は元商船の航海士で、三十年間世界各国の港を巡った末に故郷へ戻り、蒐集した海図と書籍を並べて店を開いた。"},
                {"html": "ある雨の午後、店の奥の書棚で昭和八年の日付が入った<ruby>航海日誌<rt>こうかいにっし</rt></ruby>を見つけた。北洋航路を往復していた木造帆船の記録で、毎日の<ruby>緯度<rt>いど</rt></ruby>と経度、海面水温、流氷の目撃位置に加えて、余白には乗組員がスケッチしたクジラや海鳥の鉛筆画が丁寧に添えられていた。単なる業務記録を超えて、遠い海上で過ごした人々の孤独と驚嘆が墨の濃淡から", "clean": "ある雨の午後、店の奥の書棚で昭和八年の日付が入った航海日誌を見つけた。北洋航路を往復していた木造帆船の記録で、毎日の緯度と経度、海面水温、流氷の目撃位置に加えて、余白には乗組員がスケッチしたクジラや海鳥の鉛筆画が丁寧に添えられていた。単なる業務記録を超えて、遠い海上で過ごした人々の孤独と驚嘆が墨の濃淡から", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※2", "body": "昭和八年（一九三三年）の北洋漁業船団では、六分儀とクロノメーターによる天測航法が標準的に用いられていた。"}],
        },
        {
            "page": 5,
            "paras": [
                {"html": "鮮やかに伝わってくるようだった。宮本は番茶を差し出しながら、「海図の深さは百年経ってもそう変わらないが、港町の人の暮らしは十年で影も形もなくなる。だから紙に残った小さなメモほど値打ちがあるんだ」と静かに笑った。", "clean": "鮮やかに伝わってくるようだった。宮本は番茶を差し出しながら、「海図の深さは百年経ってもそう変わらないが、港町の人の暮らしは十年で影も形もなくなる。だから紙に残った小さなメモほど値打ちがあるんだ」と静かに笑った。", "continued_from_prev": True},
                {"html": "日誌の後半には、本港の赤煉瓦時計台に関する意外な記述が挟まっていた。濃霧のため入港をためらっていた帆船が、時計台の鐘の反響音と燈台の霧笛の<ruby>間隔<rt>かんかく</rt></ruby>を頼りに岩礁をかわし、無事に錨を下ろしたというのである。音速が毎秒三百四十メートルであることを知る船長は、鐘が聞こえた秒数から岸までの距離を暗算し、夜の海峡を乗り切ったのだった。", "clean": "日誌の後半には、本港の赤煉瓦時計台に関する意外な記述が挟まっていた。濃霧のため入港をためらっていた帆船が、時計台の鐘の反響音と燈台の霧笛の間隔を頼りに岩礁をかわし、無事に錨を下ろしたというのである。音速が毎秒三百四十メートルであることを知る船長は、鐘が聞こえた秒数から岸までの距離を暗算し、夜の海峡を乗り切ったのだった。"},
                {"html": "店の窓ガラスを叩く雨脚が強まるにつれ、通りを歩く人影は途絶え、店内には古い掛時計の規則正しい秒音だけが満ちた。私はノートを取り出し、航海日誌に記された明治・大正・昭和の港湾施設の位置を現代の地図へ重ね合わせる作業を始めた。埋立地の奥に消えた旧桟橋の線が見えてくるにつれ、町全体が何層もの記憶で織り上げられた立体地図のように感じられた。", "clean": "店の窓ガラスを叩く雨脚が強まるにつれ、通りを歩く人影は途絶え、店内には古い掛時計の規則正しい秒音だけが満ちた。私はノートを取り出し、航海日誌に記された明治・大正・昭和の港湾施設の位置を現代の地図へ重ね合わせる作業を始めた。埋立地の奥に消えた旧桟橋の線が見えてくるにつれ、町全体が何層もの記憶で織り上げられた立体地図のように感じられた。"},
            ],
        },
        {
            "page": 6,
            "paras": [
                {"html": "雨上がりの夕刻、波止場堂を出ると西の空が鮮やかな<ruby>茜色<rt>あかねいろ</rt></ruby>に割れ、濡れた石畳が鏡のように空を映していた。桟橋の先端では小学生たちが釣り糸を垂れ、その背後を定期連絡船が白い航跡を引きながら静かに滑っていく。観光案内書に載る名所ではなくとも、暮らしの延長線上に歴史が息づいている風景には、見る者の背筋をすっと伸ばす品格がある。", "clean": "雨上がりの夕刻、波止場堂を出ると西の空が鮮やかな茜色に割れ、濡れた石畳が鏡のように空を映していた。桟橋の先端では小学生たちが釣り糸を垂れ、その背後を定期連絡船が白い航跡を引きながら静かに滑っていく。観光案内書に載る名所ではなくとも、暮らしの延長線上に歴史が息づいている風景には、見る者の背筋をすっと伸ばす品格がある。"},
                {"html": "その晩、私は佐伯の工房を再訪し、昭和八年の航海日誌に見つけた鐘の逸話を読み上げた。佐伯は作業の手を止めてしばらく天井を見上げた後、「そうか、あの鐘は町の時刻を知らせるだけでなく、船乗りの命を導く音でもあったんだな」と呟いた。これまで以上に歯車の噛み合わせを正確に保たねばならない理由が、また一つ増えた瞬間であった。", "clean": "その晩、私は佐伯の工房を再訪し、昭和八年の航海日誌に見つけた鐘の逸話を読み上げた。佐伯は作業の手を止めてしばらく天井を見上げた後、「そうか、あの鐘は町の時刻を知らせるだけでなく、船乗りの命を導く音でもあったんだな」と呟いた。これまで以上に歯車の噛み合わせを正確に保たねばならない理由が、また一つ増えた瞬間であった。"},
            ],
        },
        {
            "page": 7,
            "heading": {"level": 1, "text": "第三章　大潮の嵐と歯車の修復"},
            "paras": [
                {"html": "九月下旬、観測史上でも稀な大型台風が南西海上から接近し、満潮の大潮と重なって港には高さ四メートルを超えるうねりが押し寄せた。深夜二時、突堤の防潮扉が閉じられる直前、時計台の頂上から金属が軋む異様な音が響き渡り、百二十年間動き続けてきた大針が二時十七分でぴたりと停止した。強風で煽られた<ruby>風見鶏<rt>かざみどり</rt></ruby>の支柱が傾き、内部の連動軸を圧迫したのである。", "clean": "九月下旬、観測史上でも稀な大型台風が南西海上から接近し、満潮の大潮と重なって港には高さ四メートルを超えるうねりが押し寄せた。深夜二時、突堤の防潮扉が閉じられる直前、時計台の頂上から金属が軋む異様な音が響き渡り、百二十年間動き続けてきた大針が二時十七分でぴたりと停止した。強風で煽られた風見鶏の支柱が傾き、内部の連動軸を圧迫したのである。"},
                {"html": "翌朝、暴風警報が解除されるのを待って塔の階段を駆け上がると、三階の機械室は吹き込んだ飛沫で床一面が濡れていた。懐中電灯で照らし出すと、時刻を打つ<ruby>打鐘<rt>だしょう</rt></ruby>機構の主歯車に三枚の歯欠けが生じており、そのまま回せば主軸全体が歪む危険な状態だった。しかも明治期の特注規格であるモジュールの歯車は、既製品ではどこを探しても手に入らない。", "clean": "翌朝、暴風警報が解除されるのを待って塔の階段を駆け上がると、三階の機械室は吹き込んだ飛沫で床一面が濡れていた。懐中電灯で照らし出すと、時刻を打つ打鐘機構の主歯車に三枚の歯欠けが生じており、そのまま回せば主軸全体が歪む危険な状態だった。しかも明治期の特注規格であるモジュールの歯車は、既製品ではどこを探しても手に入らない。", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※3", "body": "十九世紀末の輸入塔時計はインチ系ピッチを採用しており、現代のメートル法歯車規格とは噛み合い形状が異なる。"}],
        },
        {
            "page": 8,
            "paras": [
                {"html": "市役所の担当者は電子モーター式の現代ムーブメントへ換装する案を提示したが、佐伯は首を横に振った。「中身の心臓を取り替えてしまえば、それはもう百二十年の時計ではなく、ただの飾り箱になる」。その言葉に背中を押され、私は町の鉄工所と造船所の熟練旋盤工に声をかけ、原寸の実測図面を起こして真鍮の塊から歯車を削り出す協同修復計画を立ち上げた。", "clean": "市役所の担当者は電子モーター式の現代ムーブメントへ換装する案を提示したが、佐伯は首を横に振った。「中身の心臓を取り替えてしまえば、それはもう百二十年の時計ではなく、ただの飾り箱になる」。その言葉に背中を押され、私は町の鉄工所と造船所の熟練旋盤工に声をかけ、原寸の実測図面を起こして真鍮の塊から歯車を削り出す協同修復計画を立ち上げた。", "continued_from_prev": True},
                {"html": "修復作業には延べ二十四日間を要した。古い歯車の残存部から<ruby>歯形曲線<rt>はがたきょくせん</rt></ruby>を百分の一ミリ単位で光学計測し、真鍮合金の配合を当時の硬度に近づけるため三度も試作を繰り返した。旋盤工の若者たちは最初は懐疑的だったが、明治時代の職人がヤスリだけで仕上げた歯面の滑らかさを顕微鏡で覗いた瞬間、目の色が真剣な敬意へと変わった。", "clean": "修復作業には延べ二十四日間を要した。古い歯車の残存部から歯形曲線を百分の一ミリ単位で光学計測し、真鍮合金の配合を当時の硬度に近づけるため三度も試作を繰り返した。旋盤工の若者たちは最初は懐疑的だったが、明治時代の職人がヤスリだけで仕上げた歯面の滑らかさを顕微鏡で覗いた瞬間、目の色が真剣な敬意へと変わった。"},
                {"html": "十月のよく晴れた日曜日、新しい真鍮歯車を機械室へ運び込み、佐伯の手で慎重に軸へ嵌め込んだ。重錘の鎖を巻き上げ、三メートルの大振り子をそっと右へ引いて放すと、乾いた「カチ、コチ」という規則正しい脈動が再び煉瓦の壁に響き渡った。立ち会った十数人の職人たちの間から、言葉にならない拍手が自然と沸き起こった。", "clean": "十月のよく晴れた日曜日、新しい真鍮歯車を機械室へ運び込み、佐伯の手で慎重に軸へ嵌め込んだ。重錘の鎖を巻き上げ、三メートルの大振り子をそっと右へ引いて放すと、乾いた「カチ、コチ」という規則正しい脈動が再び煉瓦の壁に響き渡った。立ち会った十数人の職人たちの間から、言葉にならない拍手が自然と沸き起こった。"},
            ],
        },
        {
            "page": 9,
            "heading": {"level": 1, "text": "第四章　受け継がれる時間の調律"},
            "paras": [
                {"html": "正午ちょうど、修理を終えた時計台の鐘がひと月ぶりに港全体へ響き渡った。魚市場で箱を積んでいた仲買人たちが手を止めて塔を見上げ、波止場堂の宮本は店先で深く頷いた。失われて初めて気づく音があるように、日常の背景に溶け込んでいた鐘の余韻は、町の背骨を支える目に見えない拍子木であったのだ。", "clean": "正午ちょうど、修理を終えた時計台の鐘がひと月ぶりに港全体へ響き渡った。魚市場で箱を積んでいた仲買人たちが手を止めて塔を見上げ、波止場堂の宮本は店先で深く頷いた。失われて初めて気づく音があるように、日常の背景に溶け込んでいた鐘の余韻は、町の背骨を支える目に見えない拍子木であったのだ。"},
                {"html": "修復の記録をまとめた小冊子を作ったところ、地元の工業高校の生徒五人が週末に工房を訪ねてくるようになった。佐伯は嬉しそうに拡大鏡を貸し与え、油の差し方や<ruby>脱進機<rt>だっしんき</rt></ruby>の仕組みを一から教えている。老いた職人の技術が途絶える寸前で、新しい世代の掌へ静かに手渡されていく光景は、どんな大規模な再開発事業よりも確かな希望を港町へもたらした。", "clean": "修復の記録をまとめた小冊子を作ったところ、地元の工業高校の生徒五人が週末に工房を訪ねてくるようになった。佐伯は嬉しそうに拡大鏡を貸し与え、油の差し方や脱進機の仕組みを一から教えている。老いた職人の技術が途絶える寸前で、新しい世代の掌へ静かに手渡されていく光景は、どんな大規模な再開発事業よりも確かな希望を港町へもたらした。", "continues_to_next": True},
            ],
        },
        {
            "page": 10,
            "paras": [
                {"html": "冬が近づき、北西からの季節風が波しぶきを石畳へ運ぶ季節になった。私も週に一度、佐伯の代わりに三階の機械室へ昇り、四百頁を超える革表紙の日誌へその日の気温と振り子の調子を書き込む役目を引き継いだ。万年筆のインクが紙に染み込むわずかな感触は、百二十年前の管理人と見えない机を共有しているような不思議な温もりがある。", "clean": "冬が近づき、北西からの季節風が波しぶきを石畳へ運ぶ季節になった。私も週に一度、佐伯の代わりに三階の機械室へ昇り、四百頁を超える革表紙の日誌へその日の気温と振り子の調子を書き込む役目を引き継いだ。万年筆のインクが紙に染み込むわずかな感触は、百二十年前の管理人と見えない机を共有しているような不思議な温もりがある。", "continued_from_prev": True},
                {"html": "便利なデジタル時計は衛星電波を受信して百万分の一秒の狂いもなく現在を示す。だが、手作業で削られた真鍮の歯車が潮風に耐えながら刻む一秒には、手入れを重ねた人の体温と、この港を行き交った無数の船の記憶が折り重なっている。正確さだけが時間の価値ではないことを、古い塔の振り子は今日も無言のまま教え続けている。", "clean": "便利なデジタル時計は衛星電波を受信して百万分の一秒の狂いもなく現在を示す。だが、手作業で削られた真鍮の歯車が潮風に耐えながら刻む一秒には、手入れを重ねた人の体温と、この港を行き交った無数の船の記憶が折り重なっている。正確さだけが時間の価値ではないことを、古い塔の振り子は今日も無言のまま教え続けている。"},
                {"html": "夕闇が降りた突堤の角で、文字盤の内側から柔らかな電球色の灯りがともる。海へ向かって歩き出す私の背後で、六時の鐘が澄んだ余韻を残しながらゆっくりと沖合へ溶けていった。", "clean": "夕闇が降りた突堤の角で、文字盤の内側から柔らかな電球色の灯りがともる。海へ向かって歩き出す私の背後で、六時の鐘が澄んだ余韻を残しながらゆっくりと沖合へ溶けていった。"},
            ],
        },
    ]
    return {
        "book_id": "v2d_ja_tategaki_digital",
        "split": "dev",
        "lang": "ja",
        "track": "synthetic_exact",
        "title": "港町の古時計と潮風の記憶",
        "subtitle": "縦組ルビ付き随想集",
        "author": "高橋澄子",
        "layout_profile": "ja_vertical_rl_ruby_digital",
        "page_size": "A5",
        "font_stack": '"Hiragino Mincho ProN", "Noto Sans CJK JP", serif',
        "heading_font": '"Hiragino Mincho ProN", serif',
        "running_header": "港町の古時計と潮風の記憶",
        "running_footer_prefix": "潮風随想文庫",
        "is_scanned": False,
        "vertical_rl": True,
        "vpages": vpages,
        "critical_numeric_tokens": ["三十二", "一・八", "七十二", "百二十", "十五", "四百", "三百四十", "二時十七分", "二十四"],
    }

def _make_ja_tategaki_scan_dev() -> dict[str, Any]:
    """10-page Japanese vertical-rl + <ruby> historical monograph (195 DPI skewed scan)."""
    vpages = [
        {
            "page": 1,
            "heading": {"level": 1, "text": "第一講　塵劫記と庶民の算術"},
            "paras": [
                {"html": "寛永四年（一六二七年）に京都の<ruby>吉田光由<rt>よしだみつよし</rt></ruby>が刊行した『<ruby>塵劫記<rt>じんこうき</rt></ruby>』は、日本の数学史において画期的な役割を果たした実用算術書である。それまで一部の公家や僧侶に限られていた計算知識を、そろばんの珠の動かし方から米の売買、利息計算、土地の面積測量に至るまで豊富な挿絵とともに平易な日本語で解説し、江戸時代を通じて三百種を超える類書を生む大ベストセラーとなった。", "clean": "寛永四年（一六二七年）に京都の吉田光由が刊行した『塵劫記』は、日本の数学史において画期的な役割を果たした実用算術書である。それまで一部の公家や僧侶に限られていた計算知識を、そろばんの珠の動かし方から米の売買、利息計算、土地の面積測量に至るまで豊富な挿絵とともに平易な日本語で解説し、江戸時代を通じて三百種を超える類書を生む大ベストセラーとなった。"},
                {"html": "とりわけ画期的だったのは、巻末に解答を伏せた十二問の難題、いわゆる「<ruby>遺題<rt>いだい</rt></ruby>」を掲げて読者へ挑戦状を突きつけた点である。この仕掛けが諸国の算術家の競争心に火をつけ、次の著者が遺題を解いた上でさらに高度な新題を提示するという「遺題継承」の連鎖が約五十年にわたり続き、日本の独自数学である<ruby>和算<rt>わさん</rt></ruby>を", "clean": "とりわけ画期的だったのは、巻末に解答を伏せた十二問の難題、いわゆる「遺題」を掲げて読者へ挑戦状を突きつけた点である。この仕掛けが諸国の算術家の競争心に火をつけ、次の著者が遺題を解いた上でさらに高度な新題を提示するという「遺題継承」の連鎖が約五十年にわたり続き、日本の独自数学である和算を", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※1", "body": "『塵劫記』の書名は仏典の「塵点劫」に由来し、永遠に尽きぬ数と計算の広がりを象徴している。"}],
        },
        {
            "page": 2,
            "paras": [
                {"html": "実用計算の枠を超えた高度な代数学・幾何学へと押し上げる原動力となった。出版文化の成熟と庶民の識字率向上が、学問の裾野を劇的に広げた好例といえる。", "clean": "実用計算の枠を超えた高度な代数学・幾何学へと押し上げる原動力となった。出版文化の成熟と庶民の識字率向上が、学問の裾野を劇的に広げた好例といえる。", "continued_from_prev": True},
                {"html": "当時の寺子屋では「読み・書き・そろばん」が初等教育の三本柱とされ、商家の子弟だけでなく農村の庄屋や職人も積極的に計算術を学んだ。年貢の検見や用水路の掘削土量を見積もる実務において、正確な面積・体積算定能力は村落共同体の死活を左右する切実な教養だったのである。", "clean": "当時の寺子屋では「読み・書き・そろばん」が初等教育の三本柱とされ、商家の子弟だけでなく農村の庄屋や職人も積極的に計算術を学んだ。年貢の検見や用水路の掘削土量を見積もる実務において、正確な面積・体積算定能力は村落共同体の死活を左右する切実な教養だったのである。"},
                {"html": "また『塵劫記』の中には「ねずみ算」や「油分け算」のような遊戯的パズルも数多く収められていた。一組のねずみが毎月十二匹の子を産み続けると一年後には二百七十六億匹に達するという指数関数的増加の比喩は、現代のアルゴリズム入門書にも通じる直感的な数理教育の工夫である。", "clean": "また『塵劫記』の中には「ねずみ算」や「油分け算」のような遊戯的パズルも数多く収められていた。一組のねずみが毎月十二匹の子を産み続けると一年後には二百七十六億匹に達するという指数関数的増加の比喩は、現代のアルゴリズム入門書にも通じる直感的な数理教育の工夫である。"},
            ],
        },
        {
            "page": 3,
            "heading": {"level": 1, "text": "第二講　関孝和と点竄術の発明"},
            "paras": [
                {"html": "十七世紀後半に登場した<ruby>関孝和<rt>せきたかかず</rt></ruby>は、中国から伝来した算木計算の「天元術」を根本から刷新し、筆算によって複数の未知数を自在に操る「<ruby>点竄術<rt>てんざんじゅつ</rt></ruby>」を創始した。従来の算木では盤面上に一度に一変数しか表現できず、高次連立方程式の消去には膨大な手数を要したが、傍書法と呼ばれる文字記号表現の導入によって多項式演算が紙上で体系的に処理できるようになった。", "clean": "十七世紀後半に登場した関孝和は、中国から伝来した算木計算の「天元術」を根本から刷新し、筆算によって複数の未知数を自在に操る「点竄術」を創始した。従来の算木では盤面上に一度に一変数しか表現できず、高次連立方程式の消去には膨大な手数を要したが、傍書法と呼ばれる文字記号表現の導入によって多項式演算が紙上で体系的に処理できるようになった。"},
                {"html": "関は一六八三年の著書『解伏題之法』において、連立一次方程式の解を判定する<ruby>行列式<rt>ぎょうれつしき</rt></ruby>の概念をヨーロッパのライプニッツより十年早く定式化したことで国際的にも高く評価されている。さらに円に内接する正多角形の周長を二の十七乗角形（十三万一千七十二角形）まで反復計算し、エイトケン加速法に相当する補外術を用いて円周率を小数点以下十一位（三・一四一五九二六五三五九）まで正確に", "clean": "関は一六八三年の著書『解伏題之法』において、連立一次方程式の解を判定する行列式の概念をヨーロッパのライプニッツより十年早く定式化したことで国際的にも高く評価されている。さらに円に内接する正多角形の周長を二の十七乗角形（十三万一千七十二角形）まで反復計算し、エイトケン加速法に相当する補外術を用いて円周率を小数点以下十一位（三・一四一五九二六五三五九）まで正確に", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※2", "body": "関孝和の弟子である建部賢弘は、さらに無限級数展開を用いて円周率を小数点以下四十一位まで算出した。"}],
        },
        {
            "page": 4,
            "paras": [
                {"html": "求め上げた。西洋の微分積分学と直接の接触を持たない鎖国下の日本において、極限の収束を加速する数値解析技法が独立に到達された事実は、数学史上の驚異といえる。", "clean": "求め上げた。西洋の微分積分学と直接の接触を持たない鎖国下の日本において、極限の収束を加速する数値解析技法が独立に到達された事実は、数学史上の驚異といえる。", "continued_from_prev": True},
                {"html": "関流をはじめとする和算の諸流派は、江戸中期以降、神社や仏閣の軒下へ美しい彩色の幾何学問題板である「<ruby>算額<rt>さんがく</rt></ruby>」を奉納する独自の習慣を育てた。現存する算額は全国に約九百面を数え、複雑な円の接触問題や立体切断の体積公式が武士から農民、さらには女性や十代の少年によって競うように掲げられている。", "clean": "関流をはじめとする和算の諸流派は、江戸中期以降、神社や仏閣の軒下へ美しい彩色の幾何学問題板である「算額」を奉納する独自の習慣を育てた。現存する算額は全国に約九百面を数え、複雑な円の接触問題や立体切断の体積公式が武士から農民、さらには女性や十代の少年によって競うように掲げられている。"},
                {"html": "算額は現代における学術誌と公開掲示板の役割を兼ねていた。旅の和算家が地方の鎮守の森で未知の難問を見つけて書き写し、数年後に別解を記した新たな額を隣に掲げるといった知的交流が、街道網を通じて全国規模で展開されていたのである。", "clean": "算額は現代における学術誌と公開掲示板の役割を兼ねていた。旅の和算家が地方の鎮守の森で未知の難問を見つけて書き写し、数年後に別解を記した新たな額を隣に掲げるといった知的交流が、街道網を通じて全国規模で展開されていたのである。"},
            ],
        },
        {
            "page": 5,
            "heading": {"level": 1, "text": "第三講　伊能忠敬と実測地図の精度"},
            "paras": [
                {"html": "和算の理論と天文学的観測が最も劇的な実用的成果を結実させたのが、寛政十二年（一八〇〇年）から十七年間に及んだ<ruby>伊能忠敬<rt>いのうただたか</rt></ruby>の全国沿岸測量である。五十五歳で隠居後に幕府天文方の高橋至時へ入門した忠敬は、子午線一度の正確な長さを決定するという純粋な科学的好奇心から蝦夷地測量へ出発し、結果として日本列島全体の精密な実測図『大日本沿海輿地全図』を完成させた。", "clean": "和算の理論と天文学的観測が最も劇的な実用的成果を結実させたのが、寛政十二年（一八〇〇年）から十七年間に及んだ伊能忠敬の全国沿岸測量である。五十五歳で隠居後に幕府天文方の高橋至時へ入門した忠敬は、子午線一度の正確な長さを決定するという純粋な科学的好奇心から蝦夷地測量へ出発し、結果として日本列島全体の精密な実測図『大日本沿海輿地全図』を完成させた。"},
                {"html": "伊能隊の測量法は、地上を歩く<ruby>導線法<rt>どうせんほう</rt></ruby>（距離と方位角の連続計測）と、要所から遠方の山頂や島影を見通す交会法、さらに夜間の恒星高度観測による緯度決定の三つを厳密に組み合わせたものであった。歩測の誤差を抑えるため、鉄鎖や間縄で校正した自身の歩幅六十九センチを一定に保ちながら総歩行距離は地球一周に匹敵する約四万キロメートルに達した。", "clean": "伊能隊の測量法は、地上を歩く導線法（距離と方位角の連続計測）と、要所から遠方の山頂や島影を見通す交会法、さらに夜間の恒星高度観測による緯度決定の三つを厳密に組み合わせたものであった。歩測の誤差を抑えるため、鉄鎖や間縄で校正した自身の歩幅六十九センチを一定に保ちながら総歩行距離は地球一周に匹敵する約四万キロメートルに達した。", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※3", "body": "伊能忠敬が導出した子午線一度の長さ二十八・二里（約一一〇・七五キロメートル）は、現代の測地値との誤差わずか〇・一パーセントである。"}],
        },
        {
            "page": 6,
            "paras": [
                {"html": "とりわけ驚くべきは、象限儀を用いた夜間天体観測によって地上導線の累積誤差を絶えず補正した系統的な誤差管理思想である。単なる職人的な勘に頼らず、複数系統の独立測定を突き合わせて矛盾を洗い出す姿勢は、現代の測地学やデータ検証工学の原則と完全に一致している。", "clean": "とりわけ驚くべきは、象限儀を用いた夜間天体観測によって地上導線の累積誤差を絶えず補正した系統的な誤差管理思想である。単なる職人的な勘に頼らず、複数系統の独立測定を突き合わせて矛盾を洗い出す姿勢は、現代の測地学やデータ検証工学の原則と完全に一致している。", "continued_from_prev": True},
                {"html": "文政四年（一八二一年）に幕府へ上呈された大図（縮尺三万六千分の一）二百十四枚、中図八枚、小図三枚の精度は、幕末に来航した英国海軍測量艦アクテオン号の艦長を驚嘆させ、そのまま西洋の国際海図の基礎資料として採用された。鎖国期の日本が独自の測量器具製作技術と和算の三角法で世界水準の地図を仕上げていたことの揺るぎない証左である。", "clean": "文政四年（一八二一年）に幕府へ上呈された大図（縮尺三万六千分の一）二百十四枚、中図八枚、小図三枚の精度は、幕末に来航した英国海軍測量艦アクテオン号の艦長を驚嘆させ、そのまま西洋の国際海図の基礎資料として採用された。鎖国期の日本が独自の測量器具製作技術と和算の三角法で世界水準の地図を仕上げていたことの揺るぎない証左である。"},
            ],
        },
        {
            "page": 7,
            "heading": {"level": 1, "text": "第四講　明治の洋算移行と和算の遺産"},
            "paras": [
                {"html": "明治五年（一八七二年）の学制頒布にあたり、新政府は学校教育における数学を従来の和算から西洋数学（洋算）へと全面的に切り替える決断を下した。軍事・鉄道・造船・電信といった近代工業技術を急速に導入するためには、国際標準の記号法と物理法則に直結した解析学の習得が不可欠と判断されたためである。", "clean": "明治五年（一八七二年）の学制頒布にあたり、新政府は学校教育における数学を従来の和算から西洋数学（洋算）へと全面的に切り替える決断を下した。軍事・鉄道・造船・電信といった近代工業技術を急速に導入するためには、国際標準の記号法と物理法則に直結した解析学の習得が不可欠と判断されたためである。"},
                {"html": "一見すると和算は明治初期に急速に姿を消したかのように語られがちだが、実際には日本がわずか二十年足らずで西洋の高等数学と工学を完全に消化し、独自研究を生み出せた背景には、二百五十年間培われてきた和算の厚い素地があった。東京数学会社（後の日本数学会）の創立会員の過半数が和算の素養を持つ学者であった事実は、その連続性を雄弁に物語っている。", "clean": "一見すると和算は明治初期に急速に姿を消したかのように語られがちだが、実際には日本がわずか二十年足らずで西洋の高等数学と工学を完全に消化し、独自研究を生み出せた背景には、二百五十年間培われてきた和算の厚い素地があった。東京数学会社（後の日本数学会）の創立会員の過半数が和算の素養を持つ学者であった事実は、その連続性を雄弁に物語っている。", "continues_to_next": True},
            ],
        },
        {
            "page": 8,
            "paras": [
                {"html": "和算が現代に遺した最大の教訓は、数理的思考が決して象牙の塔の専有物ではなく、市井の暮らしと美的鑑賞の場においてこそ豊かに花開くという事実である。算額に描かれた幾何学図形の均整と、測量器具の細部に宿る誠実な精度への執着は、今も日本の科学技術文化の底流に脈々と息づいている。", "clean": "和算が現代に遺した最大の教訓は、数理的思考が決して象牙の塔の専有物ではなく、市井の暮らしと美的鑑賞の場においてこそ豊かに花開くという事実である。算額に描かれた幾何学図形の均整と、測量器具の細部に宿る誠実な精度への執着は、今も日本の科学技術文化の底流に脈々と息づいている。", "continued_from_prev": True},
                {"html": "近年、各地の郷土資料館や大学図書館において、傷みの進んだ和算写本や算額の高精細デジタル保存が進められている。木版刷りの変体仮名や傍書式数式を正確に読み解く作業は容易ではないが、それらが開かれた電子資料として再構成されるとき、江戸の算術家たちが楽しんだ知的対話の輪は再び現代の読者へと繋がっていくであろう。", "clean": "近年、各地の郷土資料館や大学図書館において、傷みの進んだ和算写本や算額の高精細デジタル保存が進められている。木版刷りの変体仮名や傍書式数式を正確に読み解く作業は容易ではないが、それらが開かれた電子資料として再構成されるとき、江戸の算術家たちが楽しんだ知的対話の輪は再び現代の読者へと繋がっていくであろう。"},
            ],
        },
        {
            "page": 9,
            "heading": {"level": 2, "text": "補論　和算書に見る木版組版の工夫"},
            "paras": [
                {"html": "江戸期の和算書は主に桜材の<ruby>版木<rt>はんぎ</rt></ruby>を用いた整版印刷で製作された。活字印刷とは異なり、彫師が版下をそのまま彫刻する整版方式は、複雑な幾何学円弧や分数線、算木の縦横配列、さらには漢字の傍らに振る細かいルビを自由に配置できるという大きな利点を持っていた。", "clean": "江戸期の和算書は主に桜材の版木を用いた整版印刷で製作された。活字印刷とは異なり、彫師が版下をそのまま彫刻する整版方式は、複雑な幾何学円弧や分数線、算木の縦横配列、さらには漢字の傍らに振る細かいルビを自由に配置できるという大きな利点を持っていた。"},
                {"html": "特に『塵劫記』の初期版では、黒一色だけでなく朱と墨を重ね刷りする二色刷りを採用し、そろばんの珠の移動手順や立体の補助線を視覚的に際立たせている。紙面の限られた余白の中で情報密度と可読性を両立させたその組版設計は、今日のインフォグラフィックスの先駆と呼ぶにふさわしい完成度を誇っている。", "clean": "特に『塵劫記』の初期版では、黒一色だけでなく朱と墨を重ね刷りする二色刷りを採用し、そろばんの珠の移動手順や立体の補助線を視覚的に際立たせている。紙面の限られた余白の中で情報密度と可読性を両立させたその組版設計は、今日のインフォグラフィックスの先駆と呼ぶにふさわしい完成度を誇っている。"},
            ],
        },
        {
            "page": 10,
            "heading": {"level": 2, "text": "主要年表と参考文献案内"},
            "paras": [
                {"html": "一六二七年吉田光由『塵劫記』初版刊行。一六七四年関孝和『発微算法』刊行により点竄術を公開。一六八三年『解伏題之法』で行列式理論を体系化。一八〇〇年伊能忠敬が蝦夷地沿岸の第一次測量へ出発。一八二一年『大日本沿海輿地全図』二百二十五葉が完成。一八七二年学制頒布に伴い学校教育が洋算へ移行。", "clean": "一六二七年吉田光由『塵劫記』初版刊行。一六七四年関孝和『発微算法』刊行により点竄術を公開。一六八三年『解伏題之法』で行列式理論を体系化。一八〇〇年伊能忠敬が蝦夷地沿岸の第一次測量へ出発。一八二一年『大日本沿海輿地全図』二百二十五葉が完成。一八七二年学制頒布に伴い学校教育が洋算へ移行。"},
                {"html": "本講義録の執筆にあたっては、国立国会図書館デジタルコレクション所蔵の近世和算書影印、および日本学士院編『明治前日本数学史』全五巻の校訂記録を参照した。", "clean": "本講義録の執筆にあたっては、国立国会図書館デジタルコレクション所蔵の近世和算書影印、および日本学士院編『明治前日本数学史』全五巻の校訂記録を参照した。"},
            ],
        },
    ]
    return {
        "book_id": "v2d_ja_tategaki_scan",
        "split": "dev",
        "lang": "ja",
        "track": "synthetic_exact",
        "title": "江戸期和算書と測量術の系譜",
        "subtitle": "塵劫記から伊能図に至る近世数理文化講義",
        "author": "中村正明",
        "layout_profile": "ja_vertical_rl_ruby_scan",
        "page_size": "A5",
        "font_stack": '"Hiragino Mincho ProN", "Noto Sans CJK JP", serif',
        "heading_font": '"Hiragino Mincho ProN", serif',
        "running_header": "江戸期和算書と測量術の系譜",
        "running_footer_prefix": "近世科学史講義録",
        "is_scanned": True,
        "vertical_rl": True,
        "scan_params": {"dpi": 195, "skew_deg": 1.25, "jitter_deg": 0.3, "noise_std": 3.5, "vignette": 0.09, "seed": 202607},
        "vpages": vpages,
        "critical_numeric_tokens": ["一六二七", "三百", "十二", "一六八三", "九百", "一八〇〇", "六十九", "四万", "一八二一", "二百十四", "一八七二"],
    }

def get_en_ja_synthetic_books() -> list[dict[str, Any]]:
    return [
        # dev (3 EN + 2 JA)
        _make_en_acad_2col_dev(),
        _make_en_book_1col_dev(),
        _make_en_scan_dev(),
        _make_ja_tategaki_digital_dev(),
        _make_ja_tategaki_scan_dev(),
        # test (3 EN + 2 JA)
    ]
