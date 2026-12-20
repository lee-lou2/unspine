"""Rich, completely disjoint English (6) and Japanese vertical-rl+ruby (4) synthetic books for Corpus v2.

Covers:
- dev:  v2d_en_acad_2col, v2d_en_book_1col, v2d_en_degraded_scan,
        v2d_ja_tategaki_digital, v2d_ja_tategaki_scan
- test: v2t_en_acad_2col, v2t_en_book_1col, v2t_en_degraded_scan,
        v2t_ja_tategaki_digital, v2t_ja_tategaki_scan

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


def _make_en_acad_2col_test() -> dict[str, Any]:
    return {
        "book_id": "v2t_en_acad_2col",
        "split": "test",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Spectral Graph Coarsening for Dynamic Urban Mobility Networks",
        "subtitle": "Preserving Multi-Modal Bottleneck Cuts Under Real-Time Demand Shocks",
        "author": "Claire Lindholm, Kenji Takahashi, and Samuel Osei",
        "layout_profile": "en_2col_academic_paper",
        "page_size": "B5",
        "font_stack": '"Baskerville", "Georgia", serif',
        "heading_font": '"Avenir Next", "Helvetica Neue", sans-serif',
        "running_header": "Spectral Graph Coarsening for Dynamic Urban Mobility Networks",
        "running_footer_prefix": "Trans. Computational Urban Systems 2026",
        "is_scanned": False,
        "two_col": True,
        "abstract": "Real-time multimodal transit routing across metropolitan road-and-rail graphs exceeding 180,000 directed edges cannot execute full-graph message passing within 250-millisecond dispatch budgets. Naive geographic grid pooling destroys bridge bottlenecks and tunnel capacities, inflating congestion prediction error by 29.4%. We present SpecCoarse-Mob, a streaming spectral coarsening algorithm that maintains resistance-preserving supernodes via incremental Laplacian updates. Across six metropolitan mobility benchmarks, SpecCoarse-Mob compresses active graphs by 18.5x while preserving 97.6% of low-frequency Fiedler spectrum energy and cutting travel-time MAE from 4.82 minutes to 2.94 minutes.",
        "chapters": [
            {
                "title": "1. Introduction and Metropolitan Scale Constraints",
                "sections": [
                    {
                        "title": "1.1 Structural Fragility of Naively Pooled Transit Graphs",
                        "blocks": [
                            {"kind": "p", "text": "Modern metropolitan mobility engines jointly model arterial roadways, bus rapid transit corridors, commuter rail lines, and shared micro-mobility docks as a coupled multilayer directed graph G_t = (V, E_t, W_t). During peak commute periods, edge travel-time weights W_t fluctuate every 60 seconds in response to signal phasing, weather slowdowns, and sudden lane closures. Running deep graph neural networks directly on raw street topologies containing 180,000 to 420,000 edges exceeds strict dispatch SLA budgets."},
                            {"kind": "p", "text": "Practitioners frequently fall back on hexagonal spatial indexing (H3 resolution 7 or 8) to aggregate nearby intersections into coarse traffic zones. Although fast, purely Euclidean clustering merges opposing riverbanks separated by a single congested bridge or collapses parallel expressway and local frontage roads into one undifferentiated node. Once topological cut bottlenecks vanish from the compressed representation, downstream congestion propagators systematically miss cascading gridlock spillbacks.", "footnotes": [{"marker": "1", "body": "On the Seoul-Incheon multimodal road graph (214,600 edges), H3-r7 spatial clustering merged 14 Han River bridge approaches with adjacent shoreline arterials, doubling cross-river ETA error."}]},
                            {"kind": "p", "text": "Spectral graph coarsening offers a principled alternative by contracting node pairs whose merge minimizes perturbation to the lowest k non-trivial Laplacian eigenvectors. However, classical eigendecomposition requires O(|V|^3) operations and must be recomputed from scratch whenever an accident halts an arterial corridor. Our paper closes this gap with a streaming effective-resistance sketch that updates coarsened hierarchies in under 19 milliseconds."},
                            {"kind": "p", "text": "Our primary contributions are: (i) an incremental Johnson-Lindenstrauss resistance oracle updated via rank-1 Sherman-Morrison-Woodbury steps upon traffic incidents; (ii) a capacity-weighted directional contraction rule preventing illegal turn-restriction merges; and (iii) open evaluation across six global cities totaling 1.94 billion anonymized trip trajectories."},
                        ],
                    },
                    {
                        "title": "1.2 Restricted Spectral Approximation Objective",
                        "blocks": [
                            {"kind": "p", "text": "Let L_t denote the symmetrized flow-weighted graph Laplacian of the active mobility network at minute t, and let P in R^(n x N) be a coarsening projection mapping N original intersections into n << N supernodes with compression ratio rho = N / n. We seek a coarse Laplacian L_c = P L_t P^T minimizing relative quadratic-form distortion epsilon across the smooth congestion subspace U_k spanned by the bottom k = 64 eigenvectors."},
                            {"kind": "equation", "text": "(1 - eps) x^T L_t x  <=  (P x)^T L_c (P x)  <=  (1 + eps) x^T L_t x,   forall x in span(U_k)"},
                            {"kind": "p", "text": "To keep updates sub-linear in N, we maintain a sparse sketching matrix Z_t of dimension 48 x N updated incrementally whenever an edge conductance changes by more than 15%. Pairwise effective resistance R_eff(u, v) = ||Z_t(e_u - e_v)||_2^2 then accurately ranks low-resistance internal edges for contraction while forbidding merges across high-resistance bridges and rail transfer hubs."},
                        ],
                    },
                ],
            },
            {
                "title": "2. Streaming Coarsening and Multi-Modal Coupling",
                "sections": [
                    {
                        "title": "2.1 Incident-Triggered Local Refinements",
                        "blocks": [
                            {"kind": "p", "text": "Full re-coarsening every 60 seconds is unnecessary because 93.2% of urban street segments exhibit slowly varying free-flow speeds outside localized bottlenecks. SpecCoarse-Mob monitors incoming probe-vehicle speed streams and triggers local supernode un-merging only within a 3-hop resistance neighborhood of any edge experiencing a speed drop exceeding 35%. Once the incident clears and variance subsides for 10 consecutive minutes, local nodes lazily re-contract."},
                            {"kind": "p", "text": "Crucially, inter-modal transfer edges linking subway platforms to surface bus bays carry explicit dwell-time distributions rather than symmetric road conductances. We introduce mode-partition constraints guaranteeing that rail stations never merge with roadway intersections, preserving exact transfer penalties during multi-modal shortest-path search and dispatch optimization.", "footnotes": [{"marker": "2", "body": "Mode-partition constraints add less than 0.4% overhead to contraction scoring while reducing multi-modal transfer ETA bias by 41.6%."}]},
                            {"kind": "figure", "id": "fig1", "svg_kind": "line", "caption": "Figure 1. Retained Fiedler Spectral Energy (%) Across Graph Compression Ratios (rho)", "title": "Spectral Energy Retained vs. Compression Ratio", "labels": ["4x", "8x", "12x", "18.5x", "25x", "40x"], "values": [99.6, 99.1, 98.5, 97.6, 95.8, 91.2], "color": "#4f46e5"},
                            {"kind": "p", "text": "Figure 1 demonstrates that SpecCoarse-Mob retains 97.6% of low-frequency spectral energy even at an aggressive 18.5x compression ratio (collapsing 214,600 edges down to 11,600 super-edges). Beyond 25x compression, arterial collector hierarchies begin collapsing and travel-time MAE climbs steeply, confirming 16x to 20x as the Pareto-optimal operating band."},
                        ],
                    },
                    {
                        "title": "2.2 Six-City Experimental Evaluation",
                        "blocks": [
                            {"kind": "p", "text": "We benchmark SpecCoarse-Mob against uncoarsened spatio-temporal GNNs (ST-GCN Full), H3-r7 hexagonal grid pooling, Louvain modularity clustering, and offline Kron reduction across six urban networks (London, Tokyo, Chicago, Singapore, Berlin, and Busan) over 90-day autumn test windows including 142 major weather and concert demand shocks."},
                            {"kind": "table", "id": "tbl1", "caption": "Table 1. Six-City 45-Minute Travel-Time Forecast Accuracy and Dispatch Latency", "merged": True, "headers_html": '<tr><th rowspan="2">Coarsening Method</th><th colspan="3">45-Min Forecast Error</th><th colspan="2">Runtime Profile</th></tr><tr><th>MAE(min)</th><th>Shock MAE</th><th>MAPE(%)</th><th>Update(ms)</th><th>Infer(ms)</th></tr>', "rows": [["ST-GCN Full (1x)", "3.08", "6.42", "9.8%", "—", "684.0"], ["H3-r7 Hex Pooling", "4.82", "10.95", "15.4%", "2.4", "18.2"], ["Louvain Modularity", "4.15", "8.74", "13.1%", "146.5", "24.6"], ["Offline Kron Red.", "3.26", "7.18", "10.4%", "4120.0", "21.9"], ["SpecCoarse-Mob (18.5x)", "2.94", "5.38", "9.1%", "18.4", "22.7"]]},
                            {"kind": "p", "text": "Remarkably, Table 1 reveals that SpecCoarse-Mob not only accelerates inference by 30.1x over the full-resolution ST-GCN (22.7 ms vs. 684.0 ms), but also lowers overall MAE from 3.08 to 2.94 minutes and incident shock MAE from 6.42 to 5.38 minutes. Compressing noisy residential cul-de-sacs into clean spectral supernodes acts as an effective topological regularizer that suppresses overfitting to transient GPS probe sparsity."},
                        ],
                    },
                ],
            },
            {
                "title": "3. Robustness Diagnostics and Deployment Trade-offs",
                "sections": [
                    {
                        "title": "3.1 Sensitivity to Probe Telemetry Dropouts",
                        "blocks": [
                            {"kind": "p", "text": "Real municipal traffic feeds routinely lose 15% to 40% of connected-vehicle GPS pings during heavy rainstorms or cellular tower congestion. Under synthetic random telemetry masking up to 40% dropout, SpecCoarse-Mob suffered only a 0.31-minute MAE degradation compared to 1.48 minutes for uncoarsened ST-GCN, because aggregating redundant neighborhood edges stabilizes local velocity estimates."},
                            {"kind": "figure", "id": "fig2", "svg_kind": "bar", "caption": "Figure 2. Incident Shock MAE (Minutes) by Metropolitan Network Under 18.5x Compression", "title": "Incident Shock MAE by City (Minutes)", "labels": ["Singapore", "Busan", "Berlin", "Tokyo", "Chicago", "London"], "values": [4.42, 4.96, 5.18, 5.54, 5.88, 6.30], "color": "#0d9488"},
                            {"kind": "p", "text": "City-level breakdown in Figure 2 indicates strongest gains in topologically constrained coastal cities (Singapore 4.42 min, Busan 4.96 min) characterized by tunnels, peninsulas, and limited bridge crossings where naive spatial grids fail most severely. Dense gridiron networks such as Chicago exhibit smaller relative margins yet still gain 1.8x faster re-routing convergence.", "footnotes": [{"marker": "3", "body": "All benchmark trajectories were anonymized into 5-minute edge-speed aggregates with minimum k-anonymity threshold k >= 15 vehicles per bin."}]},
                        ],
                    },
                    {
                        "title": "3.2 Ablations and Open Challenges",
                        "blocks": [
                            {"kind": "p", "text": "Ablating incident-triggered local refinement while holding compression fixed at 18.5x degraded shock MAE from 5.38 to 6.91 minutes, proving that static spectral coarsening cannot track moving congestion waves around unexpected lane closures. Disabling mode-partition guards similarly worsened rail-bus transfer accuracy by 1.12 minutes during evening rush peaks."},
                            {"kind": "table", "id": "tbl2", "caption": "Table 2. Ablation of SpecCoarse-Mob Mechanisms (6-City Mean)", "merged": False, "headers_html": '<tr><th>Variant</th><th>Overall MAE</th><th>Shock MAE</th><th>Update(ms)</th><th>Spectral Ret.%</th></tr>', "rows": [["SpecCoarse-Mob Full", "2.94", "5.38", "18.4", "97.6%"], ["(-) Local Incident Refine", "3.21", "6.91", "3.2", "96.4%"], ["(-) Mode-Partition Guard", "3.48", "6.24", "17.9", "97.8%"], ["(-) Incremental Sketch (Rebuild)", "2.93", "5.35", "942.0", "97.9%"]]},
                            {"kind": "p", "text": "Future extensions will incorporate asymmetric directed Laplacians to model reversible tidal commuter lanes and integrate pedestrian sidewalk accessibility graphs for wheelchair-safe multimodal dispatch. SpecCoarse-Mob demonstrates that mathematically faithful streaming graph reduction enables city-scale predictive routing on modest municipal hardware."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["180,000", "250", "29.4%", "18.5", "97.6%", "4.82", "2.94", "214,600", "19", "1.94", "64", "48", "93.2%", "35%", "41.6%", "30.1", "22.7", "684.0", "5.38", "4.42"],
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


def _make_en_book_1col_test() -> dict[str, Any]:
    return {
        "book_id": "v2t_en_book_1col",
        "split": "test",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Letters from the Maritime Observatory at Cape Meridian",
        "subtitle": "Chronometer Trials, Tidal Gauges, and Southern Star Charts (1894–1908)",
        "author": "Margaret E. Halstead",
        "layout_profile": "en_classic_book_1col",
        "page_size": "A5",
        "font_stack": '"Hoefler Text", "Baskerville", "Georgia", serif',
        "heading_font": '"Baskerville", "Georgia", serif',
        "running_header": "Letters from the Maritime Observatory at Cape Meridian",
        "running_footer_prefix": "Observatory Monograph Series · Vol. IX",
        "is_scanned": False,
        "chapters": [
            {
                "title": "Chapter 1: Raising the Limestone Transit Pier",
                "sections": [
                    {
                        "title": "I. Bedrock Vibrations and Surf",
                        "blocks": [
                            {"kind": "p", "text": "We selected the eastern bluff of Cape Meridian in March 1894 not for its shelter—for the southwest trade wind howls uninterrupted across the headland nine months of the year—but because the exposed Devonian limestone rises directly from deep water free of industrial coal smoke. For a transit circle tasked with timing meridian passages to two hundredths of a second, clear sky transparency outweighs every domestic convenience."},
                            {"kind": "p", "text": "Yet our first season with the six-inch brass transit telescope brought an unexpected puzzle. Whenever winter swells broke heavily against the submerged reefs four hundred yards below the lighthouse, the mercury trough used to determine the exact nadir shimmered with concentric ripples barely wider than a hair's breadth. Until we isolated the limestone pier by excavating an eighteen-inch air trench down to solid unfractured bedrock and surrounding the plinth with damp sandbags, not a single dependable zenith reflection could be logged during gale weeks.", "footnotes": [{"marker": "1", "body": "A mercury horizon trough reflects the illuminated crosshairs straight back into the eyepiece, establishing true vertical without mechanical plumb-line drift."}]},
                            {"kind": "p", "text": "The observatory dome itself was framed from seasoned Tasmanian eucalyptus ribs sheathed in painted copper panels, rolling smoothly upon sixteen cast-iron cannonballs turned true on a harbor lathe. Two assistants could rotate the twelve-ton hemisphere a full 360 degrees in seventy seconds using an endless hemp pulley, allowing us to swing swiftly from southern circumpolar stars to occultations along the lunar limb before coastal clouds rolled ashore."},
                            {"kind": "p", "text": "Every evening at dusk the shutters parted with a dry metallic rumble that startled nesting petrels along the cliff ledge. Inside the unheated chamber, wearing sheepskin mittens with the right forefinger cut away for the chronograph key, I learned to count pendulum beats by ear alone while tracking bright star images drifting steadily across nine fine spider-silk vertical wires."},
                            {"kind": "p", "text": "Those spider threads—spun by garden orb-weavers collected each autumn and stretched taut across the brass micrometer frame with tiny drops of shellac—remained superior to any drawn platinum wire of the era. Measuring barely two microns in diameter, they bisected sixth-magnitude stars cleanly without obscuring the faint pinpoint of light at the decisive millisecond of transit."},
                        ],
                    },
                    {
                        "title": "II. The Time-Ball Above the Customhouse",
                        "blocks": [
                            {"kind": "p", "text": "Astronomical precision meant little to the harbor unless merchant captains moored three miles away could calibrate their deck chronometers before weighing anchor. Twice daily, at five minutes before noon, a galvanized copper sphere five feet across painted vermilion red was winched slowly to the top of a forty-foot iron mast atop the customhouse turret, clearly visible through brass spyglasses from every berth in the outer anchorage."},
                            {"kind": "p", "text": "At precisely twelve hours zero minutes zero seconds local mean time, an electrical pulse dispatched by our sidereal master clock released an electromagnetic catch, dropping the bright sphere twelve feet into a pneumatic leather buffer. Should a wire fault or gale wind delay the drop by even three tenths of a second, a blue-and-white checkered pennant broke out instantly from the signal yardarm warning navigators to disregard the drop and await a corrected signal at one o'clock."},
                            {"kind": "p", "text": "During fourteen years of uninterrupted service, the Cape Meridian time-ball missed its noon mark fewer than eleven times—seven owing to salt corrosion along the harbor telegraph insulators and four to lightning strikes during February squalls. Merchant masters bound around Cape Horn frequently sent crates of smoked tea and citrus up the cliff road in quiet gratitude for a signal that kept their longitude error within half a nautical mile after ninety days at sea."},
                        ],
                    },
                ],
            },
            {
                "title": "Chapter 2: Chronometer Ovens and Thermal Compensation",
                "sections": [
                    {
                        "title": "I. Testing Brass Springs Against the Tropics",
                        "blocks": [
                            {"kind": "p", "text": "No mechanical marine chronometer keeps perfectly uniform rate across the forty-degree thermal span separating sub-Antarctic latitudes from the equatorial doldrums. Even with bimetallic brass-and-steel split balance rims designed to shrink inward as heat softens the helical hairspring, subtle secondary errors of 0.4 to 1.2 seconds per day accumulate unless each timepiece receives an individualized thermal calibration curve."},
                            {"kind": "p", "text": "In the basement vault beneath the transit room we constructed a cedar-lined thermal chamber warmed by circulating hot-water copper pipes and chilled during summer trials with blocks of ice hauled by mule cart from the mountain reservoirs. Forty-eight ship chronometers rested inside gimbaled mahogany boxes for twelve-week trials, cycled methodically across 40, 55, 70, 85, and 95 degrees Fahrenheit while our assistants recorded daily gains against the observatory's Riefler vacuum pendulum.", "footnotes": [{"marker": "2", "body": "The Riefler precision clock operated inside a sealed glass cylinder evacuated to 610 mmHg, eliminating barometric air-drag changes on the invar pendulum rod."}]},
                            {"kind": "p", "text": "Each captain departing Cape Meridian carried not merely a wound clock, but a hand-inked parchment certificate plotting quadratic rate coefficients against cabin temperature. When a schooner logged sixty days in the Indian Ocean, multiplying daily thermometer readings by those three tiny decimals often shaved twelve miles off her estimated landfall uncertainty—the margin between clearing an unlit coral atoll and wrecking in darkness."},
                            {"kind": "p", "text": "Among the watchmakers whose instruments passed through our vault, a quiet rivalry developed over oil viscosity. Ordinary porpoise-jaw oil thickened sluggishly below forty-five degrees, introducing erratic pivot friction; an enterprising apprentice blended refined mineral fractions that held steady rates through three consecutive winter voyages without gumming a single jeweled bearing."},
                        ],
                    },
                    {
                        "title": "II. Recording the Pulse of the Tides",
                        "blocks": [
                            {"kind": "p", "text": "Three hundred steps down the cliff path, bolted inside a stone masonry well connected to the open ocean through a narrow six-inch damping pipe, stood our self-registering Kelvin tide gauge. A hollow copper float suspended by fine platinum wire rose and fell smoothly with the ocean swell—the narrow intake pipe filtering out choppy five-second surface waves while faithfully admitting the slow twelve-hour-twenty-five-minute lunar tide."},
                            {"kind": "p", "text": "Through a reduction gear train, the float drove an aniline-ink glass pen horizontally across a rotating brass drum wrapped in ruled foolscap paper turning one inch per hour. Over ten continuous years those crimson ink curves revealed not only the familiar spring and neap cycles, but faint twenty-two-minute harbor seiche oscillations triggered by distant submarine earthquakes across the Pacific basin."},
                            {"kind": "p", "text": "When the great Valparaiso tremor struck in August 1906, our tide pen traced a violent forty-two-inch surge across the quiet midnight sheet nearly sixteen hours later—providing oceanographers with one of the earliest exact trans-oceanic tsunami velocity measurements recorded in the Southern Hemisphere."},
                        ],
                    },
                ],
            },
            {
                "title": "Chapter 3: Photographic Plates of the Southern Milky Way",
                "sections": [
                    {
                        "title": "I. Glass Negatives and Silver Halide Patience",
                        "blocks": [
                            {"kind": "p", "text": "In 1901 the Admiralty supplied Cape Meridian with a thirteen-inch twin astrographic refractor intended for the international Carte du Ciel survey. Unlike visual micrometric observing, glass-plate celestial photography demanded motionless guiding over three-hour winter exposures while the clockwork equatorial drive tracked the earth's rotation across frigid night air."},
                            {"kind": "p", "text": "Any sudden temperature drop of four degrees contracted the brass lens cell enough to blur star disks from crisp two-arcsecond pinpoints into fuzzy comets, wasting an entire night's dry gelatin emulsion. My assistant Henrik Lind and I developed a focus-compensation scale engraved in half-millimeters along the drawtube, adjusting the plate holder between exposures by lantern light wrapped in ruby glass.", "footnotes": [{"marker": "3", "body": "Each 16-by-16-centimeter glass plate covered four square degrees of sky and recorded stars down to photographic magnitude 14.5."}]},
                            {"kind": "p", "text": "Between 1901 and 1908 we exposed, developed, washed in rainwater cisterns, and measured 612 acceptable southern sky plates cataloging 148,400 star positions and nineteen previously unrecorded open star clusters tucked behind the dark dust lanes of Carina. Measuring those glass negatives under a traveling microscope during overcast afternoons required as much endurance as the freezing midnight exposures themselves."},
                            {"kind": "p", "text": "Now, as wireless telegraph time signals begin replacing coastal time-balls and larger silvered reflectors rise upon desert mountains, our limestone headland already feels like a relic of quieter brass-and-ink astronomy. Yet every cataloged star coordinate and crimson tide trace packed into our cedar vaults testifies to what patient, unhurried measurement can wrest from wind, salt, and starlight."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["1894", "18", "16", "360", "70", "9", "40", "11", "48", "610", "1906", "42", "1901", "1908", "612", "148,400", "14.5"],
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


def _make_en_scan_test() -> dict[str, Any]:
    return {
        "book_id": "v2t_en_degraded_scan",
        "split": "test",
        "lang": "en",
        "track": "synthetic_exact",
        "title": "Compendium of Botanical Taxonomy in Temperate Wetlands",
        "subtitle": "Sedge Identification Keys, Peatland Flora, and Herbarium Preservation",
        "author": "Dr. Beatrice Holloway & Dr. Tomas Novak",
        "layout_profile": "en_degraded_2col_scan",
        "page_size": "B5",
        "font_stack": '"PT Serif", "Georgia", serif',
        "heading_font": '"Avenir", "Helvetica Neue", sans-serif',
        "running_header": "Compendium of Botanical Taxonomy in Temperate Wetlands",
        "running_footer_prefix": "Wetland Flora Reference · Vol. II",
        "is_scanned": True,
        "two_col": True,
        "scan_params": {"dpi": 195, "skew_deg": 1.4, "jitter_deg": 0.4, "noise_std": 4.4, "vignette": 0.13, "seed": 202606},
        "chapters": [
            {
                "title": "1. Diagnostic Keys for Wetland Cyperaceae",
                "sections": [
                    {
                        "title": "1.1 Distinguishing Sedges, Rushes, and True Grasses",
                        "blocks": [
                            {"kind": "p", "text": "Accurate floristic surveys of temperate marshes and calcareous fens depend heavily on separating three superficially similar graminoid families: Cyperaceae (sedges), Juncaceae (rushes), and Poaceae (true grasses). While field botanists repeat the classic mnemonic that sedges have triangular solid stems and three-ranked leaves, reliable species-level identification requires inspecting microscopic floral perigynia under a 10x achromatic triplet hand lens."},
                            {"kind": "p", "text": "In the hyper-diverse genus Carex—comprising over 2,000 recognized species worldwide and 164 obligate wetland taxa across northern temperate basins—each female achene is enclosed within a sac-like modified bract termed the perigynium. Diagnostic separation hinges on perigynium length (typically 2.2 to 7.8 millimeters), surface nervation density, beak bidentation depth, and whether stigmas occur in pairs (producing lenticular achenes) or threes (producing trigonous achenes).", "footnotes": [{"marker": "1", "body": "Immature perigynia collected prior to mid-June frequently shrink upon pressing and yield misleading width-to-length ratios; collect mature fruiting culms whenever possible."}]},
                            {"kind": "p", "text": "Leaf-sheath morphology provides essential secondary characters when fruiting spikes have shattered late in the season. In Carex stricta and allied tussock sedges, basal sheaths break apart into intricate ladder-like fibrillose networks (ladder-fibrillose fronts), whereas Carex lacustris displays wine-red septate-nodulose sheaths bearing conspicuous transverse cross-veins visible against bright daylight."},
                            {"kind": "table", "id": "tbl1", "caption": "Table 1. Primary Structural Characters Separating Temperate Wetland Graminoid Families", "merged": False, "headers_html": '<tr><th>Character</th><th>Cyperaceae (Sedges)</th><th>Juncaceae (Rushes)</th><th>Poaceae (Grasses)</th></tr>', "rows": [["Culm Cross-Section", "Triangular, solid", "Terete, pith-filled", "Hollow, jointed nodes"], ["Leaf Arrangement", "3-ranked", "Basal / 3-ranked", "2-ranked"], ["Leaf Sheath", "Closed tube", "Open or closed", "Usually split open"], ["Perianth Parts", "Bristles or absent", "6 chaffy tepals", "Lodicules (2–3)"]]},
                        ],
                    },
                    {
                        "title": "1.2 Aquatic Indicator Coefficients (C-Values)",
                        "blocks": [
                            {"kind": "p", "text": "Restoration ecologists score wetland integrity using Floristic Quality Assessment (FQA), assigning each native plant a Coefficient of Conservatism (C) ranging from 0 (disturbance-tolerant generalists) to 10 (strict specialists confined to intact remnant peatlands). Multiplying mean C by the square root of native species richness yields the Floristic Quality Index (FQI), where values above 35.0 signify regionally irreplaceable wetland habitat."},
                            {"kind": "p", "text": "Invasive clones such as hybrid cattail (Typha x glauca) and non-native Phragmites australis drive rapid FQI collapse—from 42.6 down to 14.8 within eight years of hydrological ditching—by forming dense litter mats exceeding 18 centimeters thick that block germination of diminutive bog orchids and sundews."},
                        ],
                    },
                ],
            },
            {
                "title": "2. Peatland Bryophytes and Hydrochemical Gradients",
                "sections": [
                    {
                        "title": "2.1 Sphagnum Micro-Topography and Acidification",
                        "blocks": [
                            {"kind": "p", "text": "Ombrotrophic raised bogs derive 100% of their mineral nutrition from atmospheric precipitation, maintaining pore-water pH between 3.6 and 4.3 and electrical conductivity below 45 microsiemens per centimeter. Sphagnum mosses actively engineer this acidic sanctuary through polyuronic acid cell walls that exchange hydrogen ions for dissolved calcium and magnesium cations."},
                            {"kind": "p", "text": "Micro-habitat zonation unfolds across mere decimeters of vertical relief: Sphagnum cuspidatum floats submerged inside anoxic hollows, Sphagnum magellanicum builds mid-elevation lawns 15 to 25 centimeters above the summer water table, and Sphagnum fuscum caps dry rust-brown hummocks standing 45 centimeters high where decomposition slows to less than 0.08 millimeters per year.", "footnotes": [{"marker": "2", "body": "Hyaline water-storage cells reinforced by spiral fibrils allow living Sphagnum mats to retain 18 to 26 times their dry weight in rainwater."}]},
                            {"kind": "figure", "id": "fig1", "svg_kind": "bar", "caption": "Figure 1. Mean Pore-Water pH Across Five Temperate Wetland Hydrochemical Classes", "title": "Wetland Pore-Water pH by Hydrochemical Class", "labels": ["Raised Bog", "Poor Fen", "Mod. Fen", "Rich Fen", "Calc. Marsh"], "values": [3.9, 4.7, 5.8, 6.9, 7.6], "color": "#059669"},
                            {"kind": "p", "text": "Figure 1 illustrates the sharp biogeochemical transition separating rainwater-fed bogs (pH 3.9) from groundwater-fed calcareous rich fens (pH 6.9 to 7.6), where brown Amblystegiaceae mosses replace Sphagnum and calcium-loving sedges such as Carex flava reach peak density."},
                        ],
                    },
                    {
                        "title": "2.2 Carnivorous Flora and Nitrogen Limitation",
                        "blocks": [
                            {"kind": "p", "text": "Because cold, waterlogged, acidic peat inhibits microbial nitrification, available inorganic nitrogen remains scarce. Vascular specialists including round-leaved sundew (Drosera rotundifolia), northern pitcher plant (Sarracenia purpurea), and bladderworts (Utricularia intermedia) supplement root uptake through arthropod capture, obtaining 32% to 68% of annual foliar nitrogen from invertebrate prey."},
                            {"kind": "p", "text": "Long-term atmospheric nitrogen deposition exceeding 10 kilograms N per hectare per year undermines this competitive niche, enabling tall Molinia grasses and birch saplings to shade out low-stature carnivorous rosettes within two decades."},
                        ],
                    },
                ],
            },
            {
                "title": "3. Archival Herbarium Pressing and Voucher Standards",
                "sections": [
                    {
                        "title": "3.1 Pressing Aquatic Specimens Without Maceration",
                        "blocks": [
                            {"kind": "p", "text": "Submerged macrophytes such as Potamogeton pondweeds and fine-leaved Utricularia collapse into featureless gelatinous lumps if placed directly between dry newsprint. Proper curation requires floating each freshly collected shoot inside a shallow white enamel tray filled with clean water, slipping rag-content herbarium mounting paper underneath, and lifting gently at a 20-degree angle so delicate submerged stipules spread naturally across the sheet."},
                            {"kind": "table", "id": "tbl2", "caption": "Table 2. Recommended Drying Temperatures and Blotter Change Intervals by Plant Guild", "merged": False, "headers_html": '<tr><th>Specimen Guild</th><th>Vent Temp (°C)</th><th>Blotter Interval</th><th>Dry Duration</th><th>Special Sheet</th></tr>', "rows": [["Sedges & Grasses", "45–50", "24 hours", "36–48 h", "Standard rag"], ["Submerged Aquatics", "38–42", "12 hours", "48–60 h", "Waxed interleaving"], ["Sphagnum Mosses", "35–40", "Air-dry packets", "72 h", "Acid-free packet"], ["Fleshy Bulbs/Rhizomes", "50–55", "12 hours", "72–96 h", "Split longitudinally"]]},
                            {"kind": "p", "text": "Every permanent voucher label deposited in a regional herbarium must record decimal WGS84 coordinates to 0.0001-degree accuracy, substrate pH, associated dominant taxa within a 5-meter plot radius, collector number, and determination date. High-resolution archival specimens remain the irreplaceable physical anchor verifying taxonomic concepts across centuries of climate and land-use change."},
                        ],
                    },
                ],
            },
        ],
        "critical_numeric_tokens": ["2,000", "164", "2.2", "7.8", "35.0", "42.6", "14.8", "18", "3.6", "4.3", "45", "0.08", "26", "6.9", "7.6", "32%", "68%", "10", "20", "0.0001"],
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


def _make_ja_tategaki_digital_test() -> dict[str, Any]:
    """10-page Japanese vertical-rl + <ruby> literary novel/essay (digital-native, disjoint)."""
    vpages = [
        {
            "page": 1,
            "heading": {"level": 1, "text": "第一章　雪明かりの停車場"},
            "paras": [
                {"html": "十二月の下旬、北国の<ruby>幹線<rt>かんせん</rt></ruby>から枝分かれする単線鉄道の終着駅に降り立つと、木造駅舎の<ruby>軒先<rt>のきさき</rt></ruby>から長さ一メートル近い氷柱が簾のように垂れ下がっていた。標高四百六十メートルの盆地に位置するこの停車場は、昭和十一年の開業以来、豪雪地帯の暮らしを支える唯一の動脈として八十余年の歳月を刻んできた。午後四時を過ぎると早くも空は藍色を帯び、新雪が街灯の光を柔らかく跳ね返す雪明かりがホーム全体を包み込む。", "clean": "十二月の下旬、北国の幹線から枝分かれする単線鉄道の終着駅に降り立つと、木造駅舎の軒先から長さ一メートル近い氷柱が簾のように垂れ下がっていた。標高四百六十メートルの盆地に位置するこの停車場は、昭和十一年の開業以来、豪雪地帯の暮らしを支える唯一の動脈として八十余年の歳月を刻んできた。午後四時を過ぎると早くも空は藍色を帯び、新雪が街灯の光を柔らかく跳ね返す雪明かりがホーム全体を包み込む。"},
                {"html": "待合室の中央には鋳鉄製のダルマストーブが据えられ、割ったナラの薪が赤い炎を立てて爆ぜている。ストーブの上のアルミ製やかんからは絶えず白い湯気が昇り、凍えた頬に温かい湿気をもたらしてくれる。駅長を退いた後もボランティアで除雪と案内を続ける篠原さんは、毎日始発の三十分前に改札の鍵を開け、雪かきスコップを手にホームの白線が", "clean": "待合室の中央には鋳鉄製のダルマストーブが据えられ、割ったナラの薪が赤い炎を立てて爆ぜている。ストーブの上のアルミ製やかんからは絶えず白い湯気が昇り、凍えた頬に温かい湿気をもたらしてくれる。駅長を退いた後もボランティアで除雪と案内を続ける篠原さんは、毎日始発の三十分前に改札の鍵を開け、雪かきスコップを手にホームの白線が", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※1", "body": "昭和十一年（一九三六年）建設の木造駅舎は豪雪荷重に耐えるため、太いカラマツの梁と急勾配の亜鉛鉄板屋根を備える。"}],
        },
        {
            "page": 2,
            "paras": [
                {"html": "はっきりと見えるまで丁寧に雪を払う。「汽車が定刻に着くだけで、この谷の人は冬を越せる気持ちになるんだよ」と語る声には、雪国で鉄道を守り抜いてきた誇りが静かに滲んでいた。", "clean": "はっきりと見えるまで丁寧に雪を払う。「汽車が定刻に着くだけで、この谷の人は冬を越せる気持ちになるんだよ」と語る声には、雪国で鉄道を守り抜いてきた誇りが静かに滲んでいた。", "continued_from_prev": True},
                {"html": "改札口横の古い黒板には、列車の発着時刻とともに峠の積雪深と翌朝の最低気温が白チョークで記されている。今日の記録は積雪百四十五センチ、予想気温は氷点下十二度である。スマートフォンの気象画面より先にこの黒板を見上げる高校生たちの姿が、この停車場の変わらぬ風景になっていた。", "clean": "改札口横の古い黒板には、列車の発着時刻とともに峠の積雪深と翌朝の最低気温が白チョークで記されている。今日の記録は積雪百四十五センチ、予想気温は氷点下十二度である。スマートフォンの気象画面より先にこの黒板を見上げる高校生たちの姿が、この停車場の変わらぬ風景になっていた。"},
                {"html": "やがて谷の奥から二両編成のディーゼル気動車が白い雪煙を巻き上げながら姿を現した。ヘッドライトの二条の光が闇を切り裂き、鉄輪が凍った<ruby>軌条<rt>レール</rt></ruby>を噛む重厚な響きが構内へ広がる。わずかな乗客と新聞の束を降ろした列車は、五分間の停車ののち再び低いエンジン音を響かせて南の町へと折り返していった。", "clean": "やがて谷の奥から二両編成のディーゼル気動車が白い雪煙を巻き上げながら姿を現した。ヘッドライトの二条の光が闇を切り裂き、鉄輪が凍った軌条を噛む重厚な響きが構内へ広がる。わずかな乗客と新聞の束を降ろした列車は、五分間の停車ののち再び低いエンジン音を響かせて南の町へと折り返していった。"},
            ],
        },
        {
            "page": 3,
            "heading": {"level": 1, "text": "第二章　雪解け水と木橋の記憶"},
            "paras": [
                {"html": "四月の半ば、南風が二日続けて吹き込むと、駅裏の<ruby>渓流<rt>けいりゅう</rt></ruby>は一晩で轟々たる濁流へと姿を変える。冬のあいだ山肌に蓄えられていた膨大な雪が一斉に融け出し、水量を平時の六倍近くまで押し上げるのである。線路沿いの土手では黒々とした泥の中からフキノトウが顔を覗かせ、長いモノトーンの季節に初めての鮮やかな黄緑色を添える。", "clean": "四月の半ば、南風が二日続けて吹き込むと、駅裏の渓流は一晩で轟々たる濁流へと姿を変える。冬のあいだ山肌に蓄えられていた膨大な雪が一斉に融け出し、水量を平時の六倍近くまで押し上げるのである。線路沿いの土手では黒々とした泥の中からフキノトウが顔を覗かせ、長いモノトーンの季節に初めての鮮やかな黄緑色を添える。"},
                {"html": "かつてこの川には、地元の林業組合が架けた全長三十八メートルの木造トラス橋が懸かっていた。今は鉄筋コンクリートの橋に架け替えられたが、上流側の河原には当時の石積みの<ruby>橋脚<rt>きょうきゃく</rt></ruby>が二つだけ苔むした姿で残っている。春の水位が下がる五月初旬になると、古い石積みの隙間にセキレイが巣を作り、橋を渡る通学路の子どもたちを", "clean": "かつてこの川には、地元の林業組合が架けた全長三十八メートルの木造トラス橋が懸かっていた。今は鉄筋コンクリートの橋に架け替えられたが、上流側の河原には当時の石積みの橋脚が二つだけ苔むした姿で残っている。春の水位が下がる五月初旬になると、古い石積みの隙間にセキレイが巣を作り、橋を渡る通学路の子どもたちを", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※2", "body": "融雪出水の最盛期には、保線班が一日三回、橋脚周辺の洗掘状況と線路盛土の含水状態を巡回点検する。"}],
        },
        {
            "page": 4,
            "paras": [
                {"html": "賑やかな囀りで見送るのだ。土地の古老によれば、昭和三十年代までこの駅から毎日三十両近い木材貨車が仕立てられ、ブナやスギの丸太が都心へ向けて出荷されていたという。", "clean": "賑やかな囀りで見送るのだ。土地の古老によれば、昭和三十年代までこの駅から毎日三十両近い木材貨車が仕立てられ、ブナやスギの丸太が都心へ向けて出荷されていたという。", "continued_from_prev": True},
                {"html": "構内の隅には今も使われなくなった貨物用の<ruby>転車台<rt>てんしゃだい</rt></ruby>と赤錆びた給水塔が残されている。雑草に半ば埋もれた円形のピットを覗き込むと、蒸気機関車が白煙を吐きながら方向転換していた時代の熱気がかすかに蘇る気がする。産業の構造が移り変わり輸送の主役がトラックへ移った後も、これらの遺構は谷の歴史を無言で語り続ける証人となっている。", "clean": "構内の隅には今も使われなくなった貨物用の転車台と赤錆びた給水塔が残されている。雑草に半ば埋もれた円形のピットを覗き込むと、蒸気機関車が白煙を吐きながら方向転換していた時代の熱気がかすかに蘇る気がする。産業の構造が移り変わり輸送の主役がトラックへ移った後も、これらの遺構は谷の歴史を無言で語り続ける証人となっている。"},
                {"html": "五月二十日過ぎ、ホームの端に植えられた三本のオオヤマザクラがようやく満開を迎える。都心よりひと月半も遅い春の訪れに、住民たちは駅前の広場へ折り畳みの机を並べ、山菜の天ぷらと握り飯を持ち寄って小さな花見を開く。列車の到着に合わせて一斉に手を振る光景は、都会の効率的な通勤路線では決して味わえない温かな儀式である。", "clean": "五月二十日過ぎ、ホームの端に植えられた三本のオオヤマザクラがようやく満開を迎える。都心よりひと月半も遅い春の訪れに、住民たちは駅前の広場へ折り畳みの机を並べ、山菜の天ぷらと握り飯を持ち寄って小さな花見を開く。列車の到着に合わせて一斉に手を振る光景は、都会の効率的な通勤路線では決して味わえない温かな儀式である。"},
            ],
        },
        {
            "page": 5,
            "heading": {"level": 1, "text": "第三章　夏霧の保線点検と夜行の記憶"},
            "paras": [
                {"html": "盆地の夏は短いが、日中の気温が三十一度まで上がった日の夕方には、山間から冷たい<ruby>川霧<rt>かわぎり</rt></ruby>が急速に流れ下りて線路を真っ白に覆い隠す。湿度九十パーセントを超える濃霧の中、保線員たちは懐中電灯と打音ハンマーを携えて枕木と締結ボルトを一本ずつ点検して回る。日中の強い日射で金属レールが膨張し、わずかな歪みが生じやすくなる季節だからである。", "clean": "盆地の夏は短いが、日中の気温が三十一度まで上がった日の夕方には、山間から冷たい川霧が急速に流れ下りて線路を真っ白に覆い隠す。湿度九十パーセントを超える濃霧の中、保線員たちは懐中電灯と打音ハンマーを携えて枕木と締結ボルトを一本ずつ点検して回る。日中の強い日射で金属レールが膨張し、わずかな歪みが生じやすくなる季節だからである。"},
                {"html": "保線区の詰所で見せてもらった昭和四十五年の運転時刻表には、当時まだこの線区を走っていた夜行普通列車の記録が残っていた。夜十一時に終着駅を発車し、暗い峠を三時間かけて越えて翌朝の県庁所在地へ到着する便である。木製ベンチの座席に毛布を掛けて眠った出稼ぎの労働者や、大学受験へ向かう若者たちの期待と不安を乗せて、夜行列車は", "clean": "保線区の詰所で見せてもらった昭和四十五年の運転時刻表には、当時まだこの線区を走っていた夜行普通列車の記録が残っていた。夜十一時に終着駅を発車し、暗い峠を三時間かけて越えて翌朝の県庁所在地へ到着する便である。木製ベンチの座席に毛布を掛けて眠った出稼ぎの労働者や、大学受験へ向かう若者たちの期待と不安を乗せて、夜行列車は", "continues_to_next": True},
            ],
        },
        {
            "page": 6,
            "paras": [
                {"html": "毎晩欠かさず鉄橋を渡っていった。今の高速バスならわずか七十五分で抜けてしまう距離だが、夜の車窓に揺られながら過ごした三時間には、人生の節目を静かに受け止める余白があったに違いない。", "clean": "毎晩欠かさず鉄橋を渡っていった。今の高速バスならわずか七十五分で抜けてしまう距離だが、夜の車窓に揺られながら過ごした三時間には、人生の節目を静かに受け止める余白があったに違いない。", "continued_from_prev": True},
                {"html": "八月の盆踊りの夜、駅前通りには百張りの提灯が灯され、遠方から帰省した家族連れが最終列車から次々と降りてくる。普段は一日平均四十二人しか乗降しない静かな停車場が、この三日間だけは三百人を超える笑顔と荷物で溢れかえる。篠原さんは浴衣姿の子どもたちに手作りの紙切符を配りながら、誰よりも穏やかな表情で改札口に立ち続けていた。", "clean": "八月の盆踊りの夜、駅前通りには百張りの提灯が灯され、遠方から帰省した家族連れが最終列車から次々と降りてくる。普段は一日平均四十二人しか乗降しない静かな停車場が、この三日間だけは三百人を超える笑顔と荷物で溢れかえる。篠原さんは浴衣姿の子どもたちに手作りの紙切符を配りながら、誰よりも穏やかな表情で改札口に立ち続けていた。"},
            ],
        },
        {
            "page": 7,
            "heading": {"level": 1, "text": "第四章　紅葉の鉄橋と存続への対話"},
            "paras": [
                {"html": "十月に入ると、線路の両脇を囲むブナとカエデの原生林が黄金色と<ruby>深紅<rt>しんく</rt></ruby>の錦を織り上げ、週末には写真愛好家や旅行者が県外からも訪れるようになる。しかし観光シーズンの賑わいとは裏腹に、赤字ローカル線の維持費は年々重荷となり、沿線自治体と鉄道事業者の間では存続かバス転換かを巡る協議会が何度も開かれてきた。", "clean": "十月に入ると、線路の両脇を囲むブナとカエデの原生林が黄金色と深紅の錦を織り上げ、週末には写真愛好家や旅行者が県外からも訪れるようになる。しかし観光シーズンの賑わいとは裏腹に、赤字ローカル線の維持費は年々重荷となり、沿線自治体と鉄道事業者の間では存続かバス転換かを巡る協議会が何度も開かれてきた。"},
                {"html": "数字だけを見れば、輸送密度が一日二百人を下回る支線の採算は極めて厳しい。それでも冬季の暴風雪で国道が通行止めになった際、ラッセル車の除雪によって定時運行を保てる鉄道の存在は、高齢化率四十八パーセントを超えた山間集落にとって命綱に等しい。地域の高校生たちは通学定期の利用実績を自ら調査し、協議会へ二百頁の提言書を提出した。", "clean": "数字だけを見れば、輸送密度が一日二百人を下回る支線の採算は極めて厳しい。それでも冬季の暴風雪で国道が通行止めになった際、ラッセル車の除雪によって定時運行を保てる鉄道の存在は、高齢化率四十八パーセントを超えた山間集落にとって命綱に等しい。地域の高校生たちは通学定期の利用実績を自ら調査し、協議会へ二百頁の提言書を提出した。", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※3", "body": "上下分離方式とは、線路や駅舎などのインフラを自治体が保有・管理し、列車運行のみを鉄道事業者が担う地域交通維持モデルである。"}],
        },
        {
            "page": 8,
            "paras": [
                {"html": "その結果、沿線三町村が線路の保守費を分担する上下分離方式と、駅舎の一部を地域の図書室・珈琲店として開放する複合活用計画が合意された。単なる移動手段から「谷の居間」へと駅舎の役割を広げたことで、平日の午後にもお年寄りや子どもが集う温かな拠点へと生まれ変わりつつある。", "clean": "その結果、沿線三町村が線路の保守費を分担する上下分離方式と、駅舎の一部を地域の図書室・珈琲店として開放する複合活用計画が合意された。単なる移動手段から「谷の居間」へと駅舎の役割を広げたことで、平日の午後にもお年寄りや子どもが集う温かな拠点へと生まれ変わりつつある。", "continued_from_prev": True},
                {"html": "十一月の初雪が舞い降りた朝、木造駅舎の待合室では再びダルマストーブに火が入った。新しい薪の香りと珈琲の湯気が混じり合う空間で、篠原さんは黒板の積雪欄に「三センチ」と今年最初の数字を書き込んだ。", "clean": "十一月の初雪が舞い降りた朝、木造駅舎の待合室では再びダルマストーブに火が入った。新しい薪の香りと珈琲の湯気が混じり合う空間で、篠原さんは黒板の積雪欄に「三センチ」と今年最初の数字を書き込んだ。"},
            ],
        },
        {
            "page": 9,
            "paras": [
                {"html": "季節が一巡する間に、私はこの小さな停車場で何度もの別れと再会を見届けてきた。春に大学へ旅立った若者が盆に日焼けした顔で戻り、秋には観光客が紅葉の切符を大切に手帳へ挟んでいく。レールの幅わずか千六十七ミリの鉄の道は、効率だけでは測れない人と土地の結び目を今も確かに繋ぎ止めている。", "clean": "季節が一巡する間に、私はこの小さな停車場で何度もの別れと再会を見届けてきた。春に大学へ旅立った若者が盆に日焼けした顔で戻り、秋には観光客が紅葉の切符を大切に手帳へ挟んでいく。レールの幅わずか千六十七ミリの鉄の道は、効率だけでは測れない人と土地の結び目を今も確かに繋ぎ止めている。"},
                {"html": "夕方五時の列車が灯りを点してホームへ滑り込む頃、屋根の雪庇からは再び細長い氷柱が伸び始めていた。雪明かりに浮かび上がる木造駅舎の輪郭を背に、私は次の冬もまたこの谷を訪れる約束を胸の内でそっと交わした。", "clean": "夕方五時の列車が灯りを点してホームへ滑り込む頃、屋根の雪庇からは再び細長い氷柱が伸び始めていた。雪明かりに浮かび上がる木造駅舎の輪郭を背に、私は次の冬もまたこの谷を訪れる約束を胸の内でそっと交わした。"},
            ],
        },
        {
            "page": 10,
            "heading": {"level": 2, "text": "あとがき"},
            "paras": [
                {"html": "本書に収めた四章の記録は、二〇二四年から二〇二五年にかけて北日本の山間終着駅に滞在しながら書き溜めた観察ノートをもとに再構成したものである。取材にあたり快く保線日誌や旧時刻表の閲覧を許してくださった関係各位、ならびに冬の待合室で温かいお茶を振る舞ってくださった地域の皆さまへ心より御礼申し上げる。", "clean": "本書に収めた四章の記録は、二〇二四年から二〇二五年にかけて北日本の山間終着駅に滞在しながら書き溜めた観察ノートをもとに再構成したものである。取材にあたり快く保線日誌や旧時刻表の閲覧を許してくださった関係各位、ならびに冬の待合室で温かいお茶を振る舞ってくださった地域の皆さまへ心より御礼申し上げる。"},
                {"html": "地方鉄道の未来を語る議論はともすれば収支計算書の数字ばかりに傾きがちだが、一本の線路が八十年以上かけて育ててきた風景と信頼の重みを忘れることなく、次の世代へ手渡す知恵をこれからも探り続けたい。", "clean": "地方鉄道の未来を語る議論はともすれば収支計算書の数字ばかりに傾きがちだが、一本の線路が八十年以上かけて育ててきた風景と信頼の重みを忘れることなく、次の世代へ手渡す知恵をこれからも探り続けたい。"},
            ],
        },
    ]
    return {
        "book_id": "v2t_ja_tategaki_digital",
        "split": "test",
        "lang": "ja",
        "track": "synthetic_exact",
        "title": "北国の雪明かりと停車場の四季",
        "subtitle": "単線終着駅の暮らしと記録",
        "author": "佐藤健一",
        "layout_profile": "ja_vertical_rl_ruby_digital",
        "page_size": "A5",
        "font_stack": '"Hiragino Mincho ProN", "Noto Sans CJK JP", serif',
        "heading_font": '"Hiragino Mincho ProN", serif',
        "running_header": "北国の雪明かりと停車場の四季",
        "running_footer_prefix": "北国紀行双書",
        "is_scanned": False,
        "vertical_rl": True,
        "vpages": vpages,
        "critical_numeric_tokens": ["四百六十", "昭和十一", "百四十五", "十二", "三十八", "三十一", "九十", "七十五", "四十二", "四十八", "千六十七"],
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


def _make_ja_tategaki_scan_test() -> dict[str, Any]:
    """10-page Japanese vertical-rl + <ruby> typography history monograph (205 DPI skewed scan, disjoint)."""
    vpages = [
        {
            "page": 1,
            "heading": {"level": 1, "text": "第一講　鉛活字の導入と明朝体の成立"},
            "paras": [
                {"html": "幕末から明治初頭にかけて、日本の出版世界は二百五十年続いた木版整版から金属の<ruby>活版印刷<rt>かっぱんいんさつ</rt></ruby>へと劇的な技術転換を遂げた。その中心人物である長崎の<ruby>本木昌造<rt>もときしょうぞう</rt></ruby>は、上海の美華書館から招いた米国人技師ガンブルの指導のもと、電胎法による母型製作技術を習得し、明治三年（一八七〇年）に長崎新町活版製造所を設立した。", "clean": "幕末から明治初頭にかけて、日本の出版世界は二百五十年続いた木版整版から金属の活版印刷へと劇的な技術転換を遂げた。その中心人物である長崎の本木昌造は、上海の美華書館から招いた米国人技師ガンブルの指導のもと、電胎法による母型製作技術を習得し、明治三年（一八七〇年）に長崎新町活版製造所を設立した。"},
                {"html": "アルファベット二十六文字で済む欧文活版と異なり、日本語の商業印刷には漢字数千字に加えてひらがな、カタカナ、約物、そして総ルビ用の極小活字まで膨大な種類を揃えねばならない。とりわけ本文の可読性を決める「五号活字」（約十・五ポイント）の<ruby>明朝体<rt>みんちょうたい</rt></ruby>は、横画を細く縦画を太く設計し、終筆に「うろこ」と呼ばれる三角形の飾りを", "clean": "アルファベット二十六文字で済む欧文活版と異なり、日本語の商業印刷には漢字数千字に加えてひらがな、カタカナ、約物、そして総ルビ用の極小活字まで膨大な種類を揃えねばならない。とりわけ本文の可読性を決める「五号活字」（約十・五ポイント）の明朝体は、横画を細く縦画を太く設計し、終筆に「うろこ」と呼ばれる三角形の飾りを", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※1", "body": "築地活版製造所の五号明朝体は、一辺約三・六八ミリの正方形ボディに収められ、明治期の新聞・書籍の事実上の標準書体となった。"}],
        },
        {
            "page": 2,
            "paras": [
                {"html": "残すことで、鉛合金が摩耗しやすい印刷現場でも輪郭が潰れにくい造形美と耐久性を両立させた。これが今日の日本語書籍デザインの直接の原型となっている。", "clean": "残すことで、鉛合金が摩耗しやすい印刷現場でも輪郭が潰れにくい造形美と耐久性を両立させた。これが今日の日本語書籍デザインの直接の原型となっている。", "continued_from_prev": True},
                {"html": "活版工場の心臓部であった文選室には、高さ二メートルを超える傾斜棚「ウマ」が幾列も並び、約七千種の鉛活字が部首と画数ごとに整然と分類されていた。熟練の<ruby>文選工<rt>ぶんせんこう</rt></ruby>は左手に木製の文選箱を抱え、右手の親指と人差し指だけで一時間に千五百字以上の活字を迷いなく拾い上げ、次の植字工へと手渡したのである。", "clean": "活版工場の心臓部であった文選室には、高さ二メートルを超える傾斜棚「ウマ」が幾列も並び、約七千種の鉛活字が部首と画数ごとに整然と分類されていた。熟練の文選工は左手に木製の文選箱を抱え、右手の親指と人差し指だけで一時間に千五百字以上の活字を迷いなく拾い上げ、次の植字工へと手渡したのである。"},
                {"html": "明治二十年代に入ると、日刊新聞の輪転機導入によって発行部数が一挙に十万部規模へ膨らみ、大量の新聞記事を数時間で組み上げるための「総ルビ」規格や段組ルールが洗練されていった。限られた紙幅に最大量の情報を押し込みながら目の疲れを抑えるため、行間や字間のわずか〇・二ミリ単位の調整に職人の美意識が注ぎ込まれた。", "clean": "明治二十年代に入ると、日刊新聞の輪転機導入によって発行部数が一挙に十万部規模へ膨らみ、大量の新聞記事を数時間で組み上げるための「総ルビ」規格や段組ルールが洗練されていった。限られた紙幅に最大量の情報を押し込みながら目の疲れを抑えるため、行間や字間のわずか〇・二ミリ単位の調整に職人の美意識が注ぎ込まれた。"},
            ],
        },
        {
            "page": 3,
            "heading": {"level": 1, "text": "第二講　日本語組版における禁則とルビの美学"},
            "paras": [
                {"html": "縦組の日本語組版には、文章の意味の流れを視覚的に妨げないための精巧な約束事が数多く存在する。句読点や閉じ括弧、促音・拗音が決して行頭へ来てはならない「行頭禁則」、開き括弧が行末で取り残されてはならない「行末禁則」は、活版時代の植字工が鉛の<ruby>込物<rt>こめもの</rt></ruby>（スペース材）を出し入れしながら一字一字追い込み・追い出しで調整してきた職人技の結晶である。", "clean": "縦組の日本語組版には、文章の意味の流れを視覚的に妨げないための精巧な約束事が数多く存在する。句読点や閉じ括弧、促音・拗音が決して行頭へ来てはならない「行頭禁則」、開き括弧が行末で取り残されてはならない「行末禁則」は、活版時代の植字工が鉛の込物（スペース材）を出し入れしながら一字一字追い込み・追い出しで調整してきた職人技の結晶である。"},
                {"html": "また日本語特有の<ruby>振り仮名<rt>ふりがな</rt></ruby>（ルビ）は、英国の五・五ポイント活字の通称「ルビー」に由来する名称であり、難読漢字の読みを示す実用機能を超えて、近代文学においては言葉に二重の意味を重ねる表現装置としても活躍した。本文五号活字に対し、ルビにはちょうど半分の大きさにあたる七号活字を組み合わせる「二対一」の比率が最も美しい調和を生むと", "clean": "また日本語特有の振り仮名（ルビ）は、英国の五・五ポイント活字の通称「ルビー」に由来する名称であり、難読漢字の読みを示す実用機能を超えて、近代文学においては言葉に二重の意味を重ねる表現装置としても活躍した。本文五号活字に対し、ルビにはちょうど半分の大きさにあたる七号活字を組み合わせる「二対一」の比率が最も美しい調和を生むと", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※2", "body": "ルビが親文字より長い場合は前後の仮名文字の上へ半角分だけ張り出させる「肩付き・中付きルビ」の繊細な組版規則が定められた。"}],
        },
        {
            "page": 4,
            "paras": [
                {"html": "されてきた。行間が狭すぎればルビが隣の行へ干渉し、広すぎれば紙面全体が間延びするため、本文一字の大きさと行送りの比率を一対一・六から一・七五の範囲に収めるのが長年の経験則であった。", "clean": "されてきた。行間が狭すぎればルビが隣の行へ干渉し、広すぎれば紙面全体が間延びするため、本文一字の大きさと行送りの比率を一対一・六から一・七五の範囲に収めるのが長年の経験則であった。", "continued_from_prev": True},
                {"html": "さらに縦組の文中に二桁の算用数字を横並びで収める「<ruby>縦中横<rt>たてちゅうよこ</rt></ruby>」や、見開き二頁のノド側と小口側の余白配分にも細やかな計算が働いていた。読者が本を両手で開いた際、中央の綴じ代（ノド）が湾曲して文字が沈み込まないよう、ノド余白を小口より数ミリ広めに取る設計は、紙の厚みと製本様式を熟知した造本家の知恵である。", "clean": "さらに縦組の文中に二桁の算用数字を横並びで収める「縦中横」や、見開き二頁のノド側と小口側の余白配分にも細やかな計算が働いていた。読者が本を両手で開いた際、中央の綴じ代（ノド）が湾曲して文字が沈み込まないよう、ノド余白を小口より数ミリ広めに取る設計は、紙の厚みと製本様式を熟知した造本家の知恵である。"},
                {"html": "紙の繊維方向（紙目）を書籍の背と平行に揃える「縦目」仕立てを徹底することで、頁をめくる際の反発力が抑えられ、長時間読み続けても手が疲れにくい柔らかな開き心地が実現される。良い組版とは読者にその存在を意識させず、透明な器のように言葉そのものを心へ届ける設計なのである。", "clean": "紙の繊維方向（紙目）を書籍の背と平行に揃える「縦目」仕立てを徹底することで、頁をめくる際の反発力が抑えられ、長時間読み続けても手が疲れにくい柔らかな開き心地が実現される。良い組版とは読者にその存在を意識させず、透明な器のように言葉そのものを心へ届ける設計なのである。"},
            ],
        },
        {
            "page": 5,
            "heading": {"level": 1, "text": "第三講　写真植字からデジタル組版への跳躍"},
            "paras": [
                {"html": "大正十三年（一九二四年）、石井茂吉と森澤信夫が共同で邦文<ruby>写真植字機<rt>しゃしんしょくじき</rt></ruby>（写植機）の特許を出願した出来事は、鉛と熱から解放された「コールドタイプ」時代の幕開けとなった。ガラス文字盤に焼き付けた原字へ光を当て、レンズ倍率を切り替えることで一枚の盤面から大小二十段階以上の文字サイズと長体・平体の変形を自在に印画紙へ焼き付けることができた。", "clean": "大正十三年（一九二四年）、石井茂吉と森澤信夫が共同で邦文写真植字機（写植機）の特許を出願した出来事は、鉛と熱から解放された「コールドタイプ」時代の幕開けとなった。ガラス文字盤に焼き付けた原字へ光を当て、レンズ倍率を切り替えることで一枚の盤面から大小二十段階以上の文字サイズと長体・平体の変形を自在に印画紙へ焼き付けることができた。"},
                {"html": "写植の普及に伴って「級（Q）」（一級＝〇・二五ミリ）と「歯（H）」という日本独自のメートル法系組版単位が広く定着し、広告デザインや雑誌編集の表現力は飛躍的に拡大した。一九六〇年代後半には電算写植システムが登場し、コンピュータによる自動禁則処理と高速出力が実現される一方で、職人が手動で行っていた微妙な<ruby>文字詰め<rt>カーニング</rt></ruby>の美感をいかにアルゴリズムへ", "clean": "写植の普及に伴って「級（Q）」（一級＝〇・二五ミリ）と「歯（H）」という日本独自のメートル法系組版単位が広く定着し、広告デザインや雑誌編集の表現力は飛躍的に拡大した。一九六〇年代後半には電算写植システムが登場し、コンピュータによる自動禁則処理と高速出力が実現される一方で、職人が手動で行っていた微妙な文字詰めの美感をいかにアルゴリズムへ", "continues_to_next": True},
            ],
            "footnotes": [{"marker": "※3", "body": "一級（〇・二五ミリ）は四級でちょうど一ミリとなるため、メートル法規格の紙面レイアウト計算と極めて相性が良い。"}],
        },
        {
            "page": 6,
            "paras": [
                {"html": "落とし込むかが新たな研究課題となった。活版から写植、さらに一九九〇年代のDTP（卓上出版）へと道具が三度入れ替わっても、読みやすさの本質を巡る問いかけは一貫して変わらなかった。", "clean": "落とし込むかが新たな研究課題となった。活版から写植、さらに一九九〇年代のDTP（卓上出版）へと道具が三度入れ替わっても、読みやすさの本質を巡る問いかけは一貫して変わらなかった。", "continued_from_prev": True},
                {"html": "二〇〇〇年代に入るとOpenTypeフォント仕様とUnicodeの整備が進み、異体字セレクタや縦組専用グリフ置換（vert機能）によって、括弧類や長音符「ー」、句読点の自動回転が電子環境でも高精度に再現されるようになった。さらにW3Cが策定した『日本語組版処理の要件（JLREQ）』は、百五十年近い近代組版の知見を国際ウェブ標準へ接続する記念碑的文書となった。", "clean": "二〇〇〇年代に入るとOpenTypeフォント仕様とUnicodeの整備が進み、異体字セレクタや縦組専用グリフ置換（vert機能）によって、括弧類や長音符「ー」、句読点の自動回転が電子環境でも高精度に再現されるようになった。さらにW3Cが策定した『日本語組版処理の要件（JLREQ）』は、百五十年近い近代組版の知見を国際ウェブ標準へ接続する記念碑的文書となった。"},
            ],
        },
        {
            "page": 7,
            "heading": {"level": 1, "text": "第四講　電子書籍時代のリフロー縦組"},
            "paras": [
                {"html": "固定頁の紙書籍をスマートフォンや電子ペーパー端末へ移行させる際、最大の難関となるのが「文字サイズを変更しても崩れない<ruby>リフロー<rt>再流し込み</rt></ruby>縦組」の実現である。PDFのように座標を固定したままでは小さな画面で何度も拡大縮小を繰り返さねばならず、長文読書の没入感が大きく損なわれてしまう。", "clean": "固定頁の紙書籍をスマートフォンや電子ペーパー端末へ移行させる際、最大の難関となるのが「文字サイズを変更しても崩れないリフロー縦組」の実現である。PDFのように座標を固定したままでは小さな画面で何度も拡大縮小を繰り返さねばならず、長文読書の没入感が大きく損なわれてしまう。"},
                {"html": "EPUB3規格がCSSの縦書きモードとHTMLルビ要素、さらに脚注ポップアップ参照を正式に採用したことで、日本語の電子書籍はようやく紙の文庫本に匹敵する自然な読書体験を手に入れつつある。だが既存の膨大な紙書籍や絶版学術書を正確な構造化データへ変換する工程では、縦組の列順誤認、ルビと本文の混線、頁を跨ぐ段落の分断といった課題が依然として立ち塞がっている。", "clean": "EPUB3規格がCSSの縦書きモードとHTMLルビ要素、さらに脚注ポップアップ参照を正式に採用したことで、日本語の電子書籍はようやく紙の文庫本に匹敵する自然な読書体験を手に入れつつある。だが既存の膨大な紙書籍や絶版学術書を正確な構造化データへ変換する工程では、縦組の列順誤認、ルビと本文の混線、頁を跨ぐ段落の分断といった課題が依然として立ち塞がっている。", "continues_to_next": True},
            ],
        },
        {
            "page": 8,
            "paras": [
                {"html": "とりわけ明治・大正期の鉛活版印刷物では、紙の黄変やインクの裏写り、活字のわずかな傾きが重なるため、単なる文字認識だけでなく「どこが見出しで、どこが柱やノンブルで、どのルビがどの親文字に属するか」という組版文法の深い理解が不可欠となる。", "clean": "とりわけ明治・大正期の鉛活版印刷物では、紙の黄変やインクの裏写り、活字のわずかな傾きが重なるため、単なる文字認識だけでなく「どこが見出しで、どこが柱やノンブルで、どのルビがどの親文字に属するか」という組版文法の深い理解が不可欠となる。", "continued_from_prev": True},
                {"html": "本木昌造が鉛の母型に込めた工夫も、写植機の光学設計も、そして現代のEPUB3標準も、すべては「書き手の言葉を最も澄んだかたちで読者へ届ける」という一つの目的に向かって連なっている。過去の組版史を学ぶことは、未来の読書環境を設計するための最良の羅針盤にほかならない。", "clean": "本木昌造が鉛の母型に込めた工夫も、写植機の光学設計も、そして現代のEPUB3標準も、すべては「書き手の言葉を最も澄んだかたちで読者へ届ける」という一つの目的に向かって連なっている。過去の組版史を学ぶことは、未来の読書環境を設計するための最良の羅針盤にほかならない。"},
            ],
        },
        {
            "page": 9,
            "heading": {"level": 2, "text": "付録　活字号数とポイント・級数対照"},
            "paras": [
                {"html": "日本の近代活版で用いられた号数制では、初号が約四十二ポイント（五十八級）、一号が二十七・五ポイント、二号が二十一ポイント、四号が十三・七五ポイント、標準本文の五号が十・五ポイント（十五級）、そして総ルビ用の七号が五・二五ポイント（七・五級）に相当する。", "clean": "日本の近代活版で用いられた号数制では、初号が約四十二ポイント（五十八級）、一号が二十七・五ポイント、二号が二十一ポイント、四号が十三・七五ポイント、標準本文の五号が十・五ポイント（十五級）、そして総ルビ用の七号が五・二五ポイント（七・五級）に相当する。"},
                {"html": "この体系は一見不規則に見えるが、初号の半分が二号、二号の半分が五号、五号の半分が七号という厳密な二等分系列（倍数構造）をなしており、複雑な見出しや割注を隙間なく組み上げる上で驚くほど合理的な幾何学比率を備えていた。", "clean": "この体系は一見不規則に見えるが、初号の半分が二号、二号の半分が五号、五号の半分が七号という厳密な二等分系列（倍数構造）をなしており、複雑な見出しや割注を隙間なく組み上げる上で驚くほど合理的な幾何学比率を備えていた。"},
            ],
        },
        {
            "page": 10,
            "heading": {"level": 2, "text": "結語と参照資料"},
            "paras": [
                {"html": "百五十年に及ぶ近代日本語組版の変遷を振り返ると、印刷媒体が鉛から光、さらに電子画素へと移り変わっても、人間の視覚が心地よいと感じる字面率や行間の黄金比には普遍的な一貫性があることがわかる。", "clean": "百五十年に及ぶ近代日本語組版の変遷を振り返ると、印刷媒体が鉛から光、さらに電子画素へと移り変わっても、人間の視覚が心地よいと感じる字面率や行間の黄金比には普遍的な一貫性があることがわかる。"},
                {"html": "本稿の作成にあたっては、印刷博物館収蔵の築地活版見本帳、ならびにW3C技術ノート『日本語組版処理の要件』第三版の規定を参照した。", "clean": "本稿の作成にあたっては、印刷博物館収蔵の築地活版見本帳、ならびにW3C技術ノート『日本語組版処理の要件』第三版の規定を参照した。"},
            ],
        },
    ]
    return {
        "book_id": "v2t_ja_tategaki_scan",
        "split": "test",
        "lang": "ja",
        "track": "synthetic_exact",
        "title": "近代活版印刷と日本語組版の変遷",
        "subtitle": "鉛活字・写真植字から電子リフロー縦組まで",
        "author": "林真由美",
        "layout_profile": "ja_vertical_rl_ruby_scan",
        "page_size": "A5",
        "font_stack": '"Hiragino Mincho ProN", "Noto Sans CJK JP", serif',
        "heading_font": '"Hiragino Mincho ProN", serif',
        "running_header": "近代活版印刷と日本語組版の変遷",
        "running_footer_prefix": "印刷文化史双書",
        "is_scanned": True,
        "vertical_rl": True,
        "scan_params": {"dpi": 205, "skew_deg": -1.35, "jitter_deg": 0.3, "noise_std": 3.7, "vignette": 0.10, "seed": 202608},
        "vpages": vpages,
        "critical_numeric_tokens": ["一八七〇", "三・六八", "七千", "千五百", "十万", "一九二四", "〇・二五", "四十二", "十・五", "五・二五"],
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
        _make_en_acad_2col_test(),
        _make_en_book_1col_test(),
        _make_en_scan_test(),
        _make_ja_tategaki_digital_test(),
        _make_ja_tategaki_scan_test(),
    ]
