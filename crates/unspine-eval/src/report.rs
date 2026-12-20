//! Run ledger persistence, frozen corpus SHA-256 verification, Markdown tables, and Pareto SVG.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use unspine_core::AppError;

use crate::metrics::{DocScore, RULER_VERSION, bootstrap_ci_95, ruler_sha256};

pub const BOOTSTRAP_ITERS: usize = 10_000;
pub const TIE_BAND_CORE_90: f64 = 0.5;
const DEFAULT_BOOTSTRAP_SEED: u64 = 0x554E_5350_494E_4501;

/// Paired statistical comparison between two tools on shared `doc_id`s (Core/90).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairwiseComparison {
    pub tool_a: String,
    pub tool_b: String,
    pub paired_docs: usize,
    pub mean_diff: f64,
    pub ci_low: f64,
    pub ci_high: f64,
    pub wins: usize,
    pub ties: usize,
    pub losses: usize,
    pub verdict: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunLedger {
    pub tool: String,
    pub tool_version: String,
    #[serde(default)]
    pub model_id: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    pub split: String,
    pub doc_id: String,
    pub cold_ms: u64,
    pub warm_ms: u64,
    pub api_usd: f64,
    pub tokens: u64,
    pub exit_code: i32,
    #[serde(default)]
    pub score: Option<DocScore>,
}

/// Verify every file listed in `<corpus_dir>/FROZEN.sha256` AND ensure no unhashed files
/// were quietly added under `<corpus_dir>/test/`.
pub fn verify_frozen_sha256(corpus_dir: &Path) -> Result<(), AppError> {
    verify_frozen_manifest(corpus_dir, "FROZEN.sha256")
}

/// Verify every file listed in `<corpus_dir>/<filename>` (e.g., `FROZEN.sha256`,
/// `FROZEN_REAL.sha256`, `FROZEN_BOOK.sha256`) and reject unhashed extra files inside every
/// top-level split directory referenced by the manifest.
pub fn verify_frozen_manifest(corpus_dir: &Path, filename: &str) -> Result<(), AppError> {
    let fname = Path::new(filename);
    if filename.trim().is_empty()
        || fname.is_absolute()
        || fname
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(AppError::Eval(format!(
            "invalid manifest filename `{filename}`"
        )));
    }

    let manifest_path = corpus_dir.join(fname);
    let content = fs::read_to_string(&manifest_path).map_err(|e| {
        AppError::Eval(format!(
            "missing or unreadable frozen lockfile {}: {e}",
            manifest_path.display()
        ))
    })?;

    let mut errors = Vec::new();
    let mut listed_files: HashSet<String> = HashSet::new();
    let mut watched_subdirs: BTreeSet<String> = BTreeSet::new();
    let mut entries_checked = 0usize;

    for (line_no, raw_line) in content.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((expected_hex, rel_raw)) = line
            .split_once("  ")
            .or_else(|| line.split_once(' '))
            .map(|(h, p)| (h.trim(), p.trim()))
        else {
            errors.push(format!("line {}: malformed entry `{line}`", line_no + 1));
            continue;
        };
        if expected_hex.len() != 64 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            errors.push(format!(
                "line {}: invalid SHA-256 hex `{expected_hex}`",
                line_no + 1
            ));
            continue;
        }
        let rel_path = Path::new(rel_raw);
        if rel_path.is_absolute()
            || rel_path
                .components()
                .any(|c| matches!(c, Component::ParentDir))
        {
            errors.push(format!("line {}: unsafe path `{rel_raw}`", line_no + 1));
            continue;
        }
        let posix_rel = rel_raw.replace('\\', "/");
        if let Some((top, _)) = posix_rel.split_once('/')
            && !top.is_empty()
        {
            watched_subdirs.insert(top.to_string());
        }
        listed_files.insert(posix_rel.clone());
        let full = corpus_dir.join(rel_path);
        match fs::read(&full) {
            Ok(bytes) => {
                let actual = hex::encode(Sha256::digest(&bytes));
                if !actual.eq_ignore_ascii_case(expected_hex) {
                    errors.push(format!(
                        "hash mismatch `{posix_rel}`: expected {expected_hex}, got {actual}"
                    ));
                }
                entries_checked += 1;
            }
            Err(e) => errors.push(format!("missing frozen file `{posix_rel}`: {e}")),
        }
    }

    if entries_checked == 0 {
        return Err(AppError::Eval(format!("{filename} contains zero entries")));
    }

    if filename == "FROZEN.sha256" && corpus_dir.join("test").is_dir() {
        watched_subdirs.insert("test".into());
    }

    for sub in watched_subdirs {
        let sub_dir = corpus_dir.join(&sub);
        if sub_dir.is_dir() {
            let mut disk_files = Vec::new();
            collect_relative_files(corpus_dir, &sub_dir, &mut disk_files)?;
            for f in disk_files {
                if !listed_files.contains(&f) {
                    errors.push(format!("unhashed file inside frozen {sub}/: `{f}`"));
                }
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Eval(format!(
            "frozen corpus integrity check failed ({filename}):\n- {}",
            errors.join("\n- ")
        )))
    }
}

fn collect_relative_files(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), AppError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_relative_files(root, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| AppError::Eval(format!("strip prefix error: {e}")))?;
            let posix = rel.to_string_lossy().replace('\\', "/");
            if !posix.ends_with(".DS_Store") {
                out.push(posix);
            }
        }
    }
    Ok(())
}

#[derive(Clone)]
struct ToolKey {
    tool: String,
    version: String,
    model: String,
    provider: String,
}

impl ToolKey {
    fn from_ledger(l: &RunLedger) -> Self {
        Self {
            tool: l.tool.clone(),
            version: l.tool_version.clone(),
            model: l.model_id.clone().unwrap_or_else(|| "none".into()),
            provider: l.provider.clone().unwrap_or_else(|| "local".into()),
        }
    }

    fn sort_key(&self) -> (&str, &str, &str, &str) {
        (&self.tool, &self.version, &self.model, &self.provider)
    }

    fn display_label(&self) -> String {
        let ver = self.version.replace('|', "/");
        let model = self.model.replace('|', "/");
        if self.model == "none" {
            format!("{} ({ver})", self.tool)
        } else {
            format!("{} [{model}]", self.tool)
        }
    }
}

struct ToolAgg {
    key: ToolKey,
    total_docs: usize,
    ok_docs: usize,
    m1: f64,
    cer: Option<f64>,
    cer_median: Option<f64>,
    cer_micro: Option<f64>,
    empty_gt_docs: usize,
    empty_gt_hallucination_chars: usize,
    crit: f64,
    m2: f64,
    m3: f64,
    m4: f64,
    m5: f64,
    m6: f64,
    core_90: f64,
    comp_100: f64,
    cost_usd: f64,
    cold_ms_avg: f64,
    warm_ms_avg: f64,
    tokens: u64,
    assertions_pass: usize,
    has_epub_score: bool,
    doc_scores: BTreeMap<String, f64>,
}

fn is_wrapped_tool_name(tool: &str) -> bool {
    let t = tool.to_ascii_lowercase();
    t.ends_with("_epub_wrap")
        || t.contains("pandoc")
        || matches!(
            t.as_str(),
            "mineru"
                | "mineru_standard"
                | "mineru_flash"
                | "mineru_vlm"
                | "marker"
                | "docling"
                | "raw_vlm"
                | "pymupdf4llm"
        )
}

fn is_explicit_epub_wrapper(tool: &str) -> bool {
    let t = tool.to_ascii_lowercase();
    t.ends_with("_epub_wrap") || t.contains("pandoc")
}

fn is_native_epub_tool_name(tool: &str) -> bool {
    let t = tool.to_ascii_lowercase();
    t == "unspine"
        || t.starts_with("unspine-")
        || matches!(t.as_str(), "pdf_craft" | "pdf-craft" | "calibre")
}

fn epub_display_name(tool: &str, wrapped: bool) -> String {
    if let Some(base) = tool.strip_suffix("_epub_wrap") {
        format!("{base} (+pandoc wrap)")
    } else if wrapped && !tool.to_ascii_lowercase().contains("pandoc") {
        format!("{tool} (+pandoc wrap)")
    } else {
        tool.to_string()
    }
}

fn filter_core_aggs(aggs: &[ToolAgg]) -> Vec<&ToolAgg> {
    let present: HashSet<&str> = aggs.iter().map(|a| a.key.tool.as_str()).collect();
    aggs.iter()
        .filter(|a| {
            if let Some(base) = a.key.tool.strip_suffix("_epub_wrap") {
                !present.contains(base)
            } else {
                true
            }
        })
        .collect()
}

fn verdict_from_ci(ci_low: f64, ci_high: f64) -> &'static str {
    if ci_low > 0.0 {
        "Significantly Higher (95% CI > 0)"
    } else if ci_high < 0.0 {
        "Significantly Lower (95% CI < 0)"
    } else {
        "Statistically Tied (동급)"
    }
}

fn compare_aggs(a: &ToolAgg, b: &ToolAgg, seed: u64) -> Option<PairwiseComparison> {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    let mut wins = 0usize;
    let mut ties = 0usize;
    let mut losses = 0usize;

    for (doc_id, &sa) in &a.doc_scores {
        if let Some(&sb) = b.doc_scores.get(doc_id) {
            xs.push(sa);
            ys.push(sb);
            let diff = sa - sb;
            if diff >= TIE_BAND_CORE_90 {
                wins += 1;
            } else if diff <= -TIE_BAND_CORE_90 {
                losses += 1;
            } else {
                ties += 1;
            }
        }
    }

    if xs.is_empty() {
        return None;
    }

    let (mean_diff, ci_low, ci_high) = bootstrap_ci_95(&xs, &ys, BOOTSTRAP_ITERS, seed);
    let verdict = verdict_from_ci(ci_low, ci_high).to_string();

    Some(PairwiseComparison {
        tool_a: a.key.display_label(),
        tool_b: b.key.display_label(),
        paired_docs: xs.len(),
        mean_diff,
        ci_low,
        ci_high,
        wins,
        ties,
        losses,
        verdict,
    })
}

/// Compute a deterministic paired bootstrap 95% CI (10,000 resamples) and Win-Tie-Loss
/// (`|Δ| < 0.5`) comparing `tool_a` against `tool_b` on matched `doc_id`s (Core/90).
pub fn compare_paired_tools(
    ledgers: &[RunLedger],
    tool_a: &str,
    tool_b: &str,
    seed: u64,
) -> Option<PairwiseComparison> {
    let aggs = aggregate_tools(ledgers);
    let a = aggs
        .iter()
        .find(|x| x.key.tool == tool_a || x.key.display_label() == tool_a)?;
    let b = aggs
        .iter()
        .find(|x| x.key.tool == tool_b || x.key.display_label() == tool_b)?;
    compare_aggs(a, b, seed)
}

fn aggregate_tools(ledgers: &[RunLedger]) -> Vec<ToolAgg> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<&RunLedger>> = BTreeMap::new();
    for l in ledgers {
        let k = ToolKey::from_ledger(l);
        groups
            .entry((k.tool, k.version, k.model, k.provider))
            .or_default()
            .push(l);
    }
    let mut aggs = Vec::new();
    for ((tool, version, model, provider), rows) in groups {
        let total = rows.len().max(1) as f64;
        let mut ok = 0usize;
        let mut m1 = 0.0;
        let mut cer_vals: Vec<f64> = Vec::new();
        let mut edit_dist_sum = 0usize;
        let mut gt_chars_sum = 0usize;
        let mut empty_gt_docs = 0usize;
        let mut empty_gt_hallucination_chars = 0usize;
        let mut crit = 0.0;
        let mut m2 = 0.0;
        let mut m3 = 0.0;
        let mut m4 = 0.0;
        let mut m5 = 0.0;
        let mut m6 = 0.0;
        let mut core = 0.0;
        let mut comp = 0.0;
        let mut asserts = 0usize;
        let mut has_epub = false;
        let mut doc_scores = BTreeMap::new();

        // Failed/missing docs stay in denominator as 0.0 (no silent exclusion!).
        for r in &rows {
            let doc_core = if r.exit_code == 0
                && let Some(sc) = &r.score
            {
                ok += 1;
                m1 += sc.m1_text;
                if let Some(c) = sc.cer {
                    cer_vals.push(c);
                    edit_dist_sum += sc.edit_dist;
                    gt_chars_sum += sc.gt_chars;
                } else {
                    empty_gt_docs += 1;
                    empty_gt_hallucination_chars += sc.empty_gt_hallucination_chars;
                }
                crit += sc.crit_tok_f1;
                m2 += sc.m2_reading_order;
                m3 += sc.m3_structure;
                m4 += sc.m4_tables;
                m5 += sc.m5_figures;
                m6 += sc.m6_epub_valid;
                core += sc.core_score_90;
                comp += sc.composite_100;
                if sc.m6_epub_valid > 0.0 {
                    has_epub = true;
                }
                if sc.binary_assertions.all_pass() {
                    asserts += 1;
                }
                sc.core_score_90
            } else {
                0.0
            };
            doc_scores.insert(r.doc_id.clone(), doc_core);
        }
        cer_vals.sort_by(|a, b| a.total_cmp(b));
        let cer_macro = (!cer_vals.is_empty())
            .then(|| cer_vals.iter().sum::<f64>() / cer_vals.len() as f64);
        let cer_median = if cer_vals.is_empty() {
            None
        } else {
            let mid = cer_vals.len() / 2;
            Some(if cer_vals.len() % 2 == 1 {
                cer_vals[mid]
            } else {
                0.5 * (cer_vals[mid - 1] + cer_vals[mid])
            })
        };
        let cer_micro =
            (gt_chars_sum > 0).then(|| edit_dist_sum as f64 / gt_chars_sum as f64);
        let cost_usd: f64 = rows.iter().map(|r| r.api_usd).sum();
        let cold_ms_avg: f64 = rows.iter().map(|r| r.cold_ms as f64).sum::<f64>() / total;
        let warm_ms_avg: f64 = rows.iter().map(|r| r.warm_ms as f64).sum::<f64>() / total;
        let tokens: u64 = rows.iter().map(|r| r.tokens).sum();

        aggs.push(ToolAgg {
            key: ToolKey {
                tool,
                version,
                model,
                provider,
            },
            total_docs: rows.len(),
            ok_docs: ok,
            m1: m1 / total,
            cer: cer_macro,
            cer_median,
            cer_micro,
            empty_gt_docs,
            empty_gt_hallucination_chars,
            crit: crit / total,
            m2: m2 / total,
            m3: m3 / total,
            m4: m4 / total,
            m5: m5 / total,
            m6: m6 / total,
            core_90: core / total,
            comp_100: comp / total,
            cost_usd,
            cold_ms_avg,
            warm_ms_avg,
            tokens,
            assertions_pass: asserts,
            has_epub_score: has_epub,
            doc_scores,
        });
    }
    aggs.sort_by(|a, b| {
        b.core_90
            .total_cmp(&a.core_90)
            .then_with(|| a.key.sort_key().cmp(&b.key.sort_key()))
    });
    aggs
}

/// Generate transparent End-to-End EPUB3 (M1–M6) and Core Extraction (M1–M5) Markdown tables,
/// per-language breakdown, and an honest loss/failure report.
pub fn generate_markdown_report(ledgers: &[RunLedger]) -> String {
    if ledgers.is_empty() {
        return "# Benchmark Report\n\nNo benchmark runs recorded.\n".into();
    }
    let aggs = aggregate_tools(ledgers);
    let mut out = String::new();
    out.push_str("# Benchmark Report (Deterministic Evaluation)\n\n");
    out.push_str(&format!(
        "> Ruler: `{RULER_VERSION}` (SHA-256: `{}`)  \n",
        ruler_sha256()
    ));
    out.push_str(
        "> Failed, crashed, or timed-out documents stay in the denominator as `0.0` (no silent exclusions).  \n",
    );
    out.push_str(
        "> CER excludes `gt_chars == 0` docs (reported separately as `Empty-GT Chars`).  \n",
    );
    out.push_str(
        "> Markdown-only parsers are scored fairly in the **Core Extraction (M1–M5 / 90)** table and are never penalized for lacking native EPUB3 packaging.\n\n",
    );
    let fmt_cer = |v: Option<f64>| v.map_or_else(|| "N/A".into(), |x| format!("{x:.3}"));
    let fmt_empty_gt = |chars: usize, docs: usize| {
        if docs == 0 {
            "0".into()
        } else {
            format!("{chars} ({docs}d)")
        }
    };

    // Table 1: End-to-End EPUB 3.3 (M1–M6 / 100) — native + thin-wrapped baselines transparently labeled
    let mut epub_aggs: Vec<_> = aggs
        .iter()
        .filter(|a| {
            a.has_epub_score
                || is_native_epub_tool_name(&a.key.tool)
                || is_explicit_epub_wrapper(&a.key.tool)
        })
        .collect();
    epub_aggs.sort_by(|a, b| {
        b.comp_100
            .total_cmp(&a.comp_100)
            .then_with(|| a.key.sort_key().cmp(&b.key.sort_key()))
    });
    if !epub_aggs.is_empty() {
        out.push_str("## 1. End-to-End PDF → EPUB3 (M1–M6 / 100)\n\n");
        out.push_str(
            "> Clearly distinguishes **Native EPUB3** converters from Markdown converters packaged via **`(+pandoc wrap)`**.\n\n",
        );
        out.push_str(
            "| Tool | Packaging | Version | Model / Provider | Docs | M1 Text | CER | Med CER | Micro CER | Empty-GT Chars | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | M6 EPUB | Core/90 | **Comp/100** | API $ | Cold/Warm ms | Tokens | Assert |\n",
        );
        out.push_str(
            "|---|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n",
        );
        for a in epub_aggs {
            let wrapped = is_wrapped_tool_name(&a.key.tool);
            let pkg_badge = if wrapped {
                "`(+pandoc wrap)`"
            } else {
                "`Native EPUB3`"
            };
            let display_tool = epub_display_name(&a.key.tool, wrapped);
            out.push_str(&format!(
                "| {display_tool} | {pkg_badge} | `{}` | `{}` / `{}` | {}/{} | {:.3} | {} | {} | {} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2} | **{:.2}** | ${:.4} | {:.0}/{:.0} | {} | {}/{} |\n",
                a.key.version.replace('|', "/"),
                a.key.model.replace('|', "/"),
                a.key.provider.replace('|', "/"),
                a.ok_docs,
                a.total_docs,
                a.m1,
                fmt_cer(a.cer),
                fmt_cer(a.cer_median),
                fmt_cer(a.cer_micro),
                fmt_empty_gt(a.empty_gt_hallucination_chars, a.empty_gt_docs),
                a.crit,
                a.m2,
                a.m3,
                a.m4,
                a.m5,
                a.m6,
                a.core_90,
                a.comp_100,
                a.cost_usd,
                a.cold_ms_avg,
                a.warm_ms_avg,
                a.tokens,
                a.assertions_pass,
                a.total_docs
            ));
        }
        out.push('\n');
    }

    // Table 2: Core Extraction (M1–M5 / 90) — deduplicate redundant *_epub_wrap rows when base exists
    let core_aggs = filter_core_aggs(&aggs);
    let core_tool_names: HashSet<&str> = core_aggs.iter().map(|a| a.key.tool.as_str()).collect();
    out.push_str("## 2. Core Extraction Comparison (M1–M5 / 90, EPUB-agnostic)\n\n");
    out.push_str(
        "| Tool | Version | Model / Provider | Docs | M1 Text | CER | Med CER | Micro CER | Empty-GT Chars | CritTok | M2 Order | M3 Struct | M4 Table | M5 Fig | **Core/90** | API $ | Cold/Warm ms | Tokens |\n",
    );
    out.push_str("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for a in &core_aggs {
        out.push_str(&format!(
            "| {} | `{}` | `{}` / `{}` | {}/{} | {:.3} | {} | {} | {} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | **{:.2}** | ${:.4} | {:.0}/{:.0} | {} |\n",
            a.key.tool,
            a.key.version.replace('|', "/"),
            a.key.model.replace('|', "/"),
            a.key.provider.replace('|', "/"),
            a.ok_docs,
            a.total_docs,
            a.m1,
            fmt_cer(a.cer),
            fmt_cer(a.cer_median),
            fmt_cer(a.cer_micro),
            fmt_empty_gt(a.empty_gt_hallucination_chars, a.empty_gt_docs),
            a.crit,
            a.m2,
            a.m3,
            a.m4,
            a.m5,
            a.core_90,
            a.cost_usd,
            a.cold_ms_avg,
            a.warm_ms_avg,
            a.tokens
        ));
    }
    out.push('\n');

    // Section 3: Statistical Significance & Honest Verdict Table
    if core_aggs.len() >= 2 {
        out.push_str("## 3. Statistical Significance & Honest Verdict Table\n\n");
        out.push_str(&format!(
            "> Paired bootstrap 95% CI ({BOOTSTRAP_ITERS} deterministic seeded resamples) over matched `doc_id`s (Core/90). Tie band: `|Δ| < {TIE_BAND_CORE_90:.1}`. Whenever the 95% CI crosses 0, the verdict is **`Statistically Tied (동급)`**.\n\n"
        ));
        out.push_str(
            "| Comparison | Paired Docs | Mean Δ (Core/90) | 95% Bootstrap CI | W-T-L | Verdict |\n",
        );
        out.push_str("|---|---:|---:|---:|---:|---|\n");

        let mut seen_pairs: HashSet<(usize, usize)> = HashSet::new();
        let mut focus_indices: Vec<usize> = vec![0];
        if let Some(u_idx) = core_aggs
            .iter()
            .position(|a| a.key.tool == "unspine" || a.key.tool.starts_with("unspine-"))
            && u_idx != 0
        {
            focus_indices.push(u_idx);
        }

        let mut pair_seq = 0u64;
        let mut low_power_warning = false;
        for fi in focus_indices {
            for oi in 0..core_aggs.len() {
                if fi == oi {
                    continue;
                }
                if seen_pairs.contains(&(fi, oi)) || seen_pairs.contains(&(oi, fi)) {
                    continue;
                }
                seen_pairs.insert((fi, oi));
                let seed = DEFAULT_BOOTSTRAP_SEED ^ pair_seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                pair_seq += 1;
                if let Some(cmp) = compare_aggs(core_aggs[fi], core_aggs[oi], seed) {
                    if cmp.paired_docs < 3 {
                        low_power_warning = true;
                    }
                    out.push_str(&format!(
                        "| `{}` vs `{}` | {} | {:+.2} | [{:+.2}, {:+.2}] | {}-{}-{} | **{}** |\n",
                        cmp.tool_a,
                        cmp.tool_b,
                        cmp.paired_docs,
                        cmp.mean_diff,
                        cmp.ci_low,
                        cmp.ci_high,
                        cmp.wins,
                        cmp.ties,
                        cmp.losses,
                        cmp.verdict
                    ));
                }
            }
        }
        if low_power_warning {
            out.push_str(
                "\n*Note: Comparisons with `Paired Docs < 3` have very low statistical power; treat narrow bootstrap CIs as descriptive only.*\n",
            );
        }
        out.push('\n');
    }

    // Table 4: Per-Language Breakdown (Core/90)
    let mut by_lang: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    for l in ledgers {
        if !core_tool_names.contains(l.tool.as_str()) {
            continue;
        }
        let lang_str = l
            .score
            .as_ref()
            .map(|s| s.lang.as_bcp47().to_string())
            .unwrap_or_else(|| "unknown".into());
        let val = if l.exit_code == 0 {
            l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
        } else {
            0.0
        };
        by_lang
            .entry((ToolKey::from_ledger(l).display_label(), lang_str))
            .or_default()
            .push(val);
    }
    if !by_lang.is_empty() {
        out.push_str("## 4. Per-Language Core/90 Breakdown\n\n");
        out.push_str("| Tool | Lang | Docs | Mean Core/90 |\n|---|---|---:|---:|\n");
        for ((tool, lang), vals) in by_lang {
            let mean = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
            out.push_str(&format!(
                "| {tool} | `{lang}` | {} | {:.2} |\n",
                vals.len(),
                mean
            ));
        }
        out.push('\n');
    }

    // Section 5: Honest Failures, Assertion Misses & Losses
    out.push_str("## 5. Failures, Assertion Misses & Losses\n\n");
    let mut flagged = 0usize;
    for l in ledgers {
        if l.exit_code != 0 || l.score.is_none() {
            flagged += 1;
            out.push_str(&format!(
                "- **FAIL** `{}` on `{}` (`{}`): exit_code={}, score=none\n",
                l.tool, l.doc_id, l.split, l.exit_code
            ));
        } else if let Some(sc) = &l.score
            && !sc.binary_assertions.all_pass()
        {
            flagged += 1;
            let ba = &sc.binary_assertions;
            let mut failed_names = Vec::new();
            if !ba.zero_nfd_jamo {
                failed_names.push("zero_nfd_jamo");
            }
            if !ba.zero_pua_fffd {
                failed_names.push("zero_pua_fffd");
            }
            if !ba.zero_kangxi {
                failed_names.push("zero_kangxi");
            }
            if !ba.noteref_bijection {
                failed_names.push("noteref_bijection");
            }
            if !ba.zero_dot_leaders {
                failed_names.push("zero_dot_leaders");
            }
            if !ba.zero_raw_figure_placeholders {
                failed_names.push("zero_raw_figure_placeholders");
            }
            out.push_str(&format!(
                "- **ASSERTION** `{}` on `{}` (`{}`): failed `{}` (Core/90={:.2})\n",
                l.tool,
                l.doc_id,
                l.split,
                failed_names.join(", "),
                sc.core_score_90
            ));
        }
    }

    // Per-doc head-to-head loss report against the highest-scoring aggregate tool.
    if aggs.len() >= 2 {
        let leader = &aggs[0].key.tool;
        let mut leader_scores: BTreeMap<&str, f64> = BTreeMap::new();
        for l in ledgers {
            if l.tool == *leader {
                let val = if l.exit_code == 0 {
                    l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
                } else {
                    0.0
                };
                leader_scores.insert(l.doc_id.as_str(), val);
            }
        }
        for l in ledgers {
            if l.tool == *leader {
                continue;
            }
            let rival = if l.exit_code == 0 {
                l.score.as_ref().map(|s| s.core_score_90).unwrap_or(0.0)
            } else {
                0.0
            };
            if let Some(&ls) = leader_scores.get(l.doc_id.as_str())
                && rival > ls + 0.01
            {
                flagged += 1;
                out.push_str(&format!(
                    "- **LOSS** leader `{leader}` ({:.2}) trailed `{}` ({:.2}) on `{}` (Δ={:+.2})\n",
                    ls,
                    l.tool,
                    rival,
                    l.doc_id,
                    ls - rival
                ));
            }
        }
    }

    if flagged == 0 {
        out.push_str("- None recorded.\n");
    }
    out
}

fn pareto_indices(points: &[(f64, f64)]) -> Vec<usize> {
    // Minimize x (cost or latency), maximize y (score).
    let mut keep = Vec::new();
    for (i, &(xi, yi)) in points.iter().enumerate() {
        let dominated = points
            .iter()
            .enumerate()
            .any(|(j, &(xj, yj))| j != i && xj <= xi && yj >= yi && (xj < xi || yj > yi));
        if !dominated {
            keep.push(i);
        }
    }
    keep.sort_by(|&a, &b| points[a].0.total_cmp(&points[b].0));
    keep
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Generate a crisp, self-contained publication-grade dual-panel Pareto SVG:
/// left = Core/90 vs API Cost ($), right = Core/90 vs Warm Latency (s/doc).
pub fn generate_pareto_svg(ledgers: &[RunLedger]) -> String {
    const W: f64 = 880.0;
    const H: f64 = 400.0;
    const PALETTE: &[&str] = &[
        "#1f6feb", "#d9480f", "#2b8a3e", "#6741d9", "#0b7285", "#c2255c", "#5c7cfa", "#e67700",
    ];
    let all_aggs = aggregate_tools(ledgers);
    let aggs: Vec<ToolAgg> = filter_core_aggs(&all_aggs)
        .into_iter()
        .map(|a| ToolAgg {
            key: a.key.clone(),
            total_docs: a.total_docs,
            ok_docs: a.ok_docs,
            m1: a.m1,
            cer: a.cer,
            cer_median: a.cer_median,
            cer_micro: a.cer_micro,
            empty_gt_docs: a.empty_gt_docs,
            empty_gt_hallucination_chars: a.empty_gt_hallucination_chars,
            crit: a.crit,
            m2: a.m2,
            m3: a.m3,
            m4: a.m4,
            m5: a.m5,
            m6: a.m6,
            core_90: a.core_90,
            comp_100: a.comp_100,
            cost_usd: a.cost_usd,
            cold_ms_avg: a.cold_ms_avg,
            warm_ms_avg: a.warm_ms_avg,
            tokens: a.tokens,
            assertions_pass: a.assertions_pass,
            has_epub_score: a.has_epub_score,
            doc_scores: a.doc_scores.clone(),
        })
        .collect();

    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {W} {H}\" width=\"{W}\" height=\"{H}\" font-family=\"ui-sans-serif, -apple-system, BlinkMacSystemFont, sans-serif\">\n"
    );
    svg.push_str(&format!(
        "<rect width=\"{W}\" height=\"{H}\" fill=\"#ffffff\" rx=\"10\" stroke=\"#e5e7eb\"/>\n"
    ));
    svg.push_str(
        "<text x=\"28\" y=\"34\" font-size=\"16\" font-weight=\"700\" fill=\"#111827\">unspine Benchmark — Quality vs Cost &amp; Latency Pareto Frontier</text>\n",
    );
    svg.push_str(
        "<text x=\"28\" y=\"52\" font-size=\"11\" fill=\"#6b7280\">Core Extraction Score (M1–M5 / 90, higher is better) · Failed docs scored 0.0</text>\n",
    );

    if aggs.is_empty() {
        svg.push_str(
            "<text x=\"440\" y=\"215\" text-anchor=\"middle\" font-size=\"13\" fill=\"#6b7280\">No run ledger entries available</text>\n</svg>\n",
        );
        return svg;
    }

    let cost_pts: Vec<(f64, f64)> = aggs.iter().map(|a| (a.cost_usd, a.core_90)).collect();
    let lat_pts: Vec<(f64, f64)> = aggs
        .iter()
        .map(|a| (a.warm_ms_avg / 1000.0, a.core_90))
        .collect();

    render_panel(
        &mut svg,
        58.0,
        82.0,
        355.0,
        245.0,
        "API Cost ($ / run)",
        &aggs,
        &cost_pts,
        PALETTE,
        "$",
    );
    render_panel(
        &mut svg,
        488.0,
        82.0,
        355.0,
        245.0,
        "Warm Latency (s / doc)",
        &aggs,
        &lat_pts,
        PALETTE,
        "s",
    );

    // Bottom legend
    let mut lx = 28.0;
    let ly = 376.0;
    for (idx, a) in aggs.iter().enumerate() {
        let color = PALETTE[idx % PALETTE.len()];
        let label = escape_xml(&a.key.display_label());
        svg.push_str(&format!(
            "<circle cx=\"{lx:.1}\" cy=\"{:.1}\" r=\"5\" fill=\"{color}\"/>\n",
            ly - 4.0
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{ly:.1}\" font-size=\"11\" fill=\"#374151\">{label}</text>\n",
            lx + 10.0
        ));
        lx += (label.len() as f64 * 6.5 + 32.0).max(95.0);
        if lx > W - 120.0 {
            break;
        }
    }

    svg.push_str("</svg>\n");
    svg
}

#[allow(clippy::too_many_arguments)]
fn render_panel(
    svg: &mut String,
    px: f64,
    py: f64,
    pw: f64,
    ph: f64,
    x_label: &str,
    aggs: &[ToolAgg],
    points: &[(f64, f64)],
    palette: &[&str],
    unit: &str,
) {
    let max_x = points
        .iter()
        .map(|p| p.0)
        .fold(0.0_f64, f64::max)
        .max(if unit == "$" { 0.05 } else { 1.0 })
        * 1.15;

    svg.push_str(&format!(
        "<rect x=\"{px}\" y=\"{py}\" width=\"{pw}\" height=\"{ph}\" fill=\"#f9fafb\" stroke=\"#d1d5db\"/>\n"
    ));

    // Horizontal Y grid (0, 30, 60, 90)
    for yv in [0.0, 30.0, 60.0, 90.0] {
        let yy = py + ph - (yv / 90.0) * ph;
        svg.push_str(&format!(
            "<line x1=\"{px}\" y1=\"{yy:.1}\" x2=\"{:.1}\" y2=\"{yy:.1}\" stroke=\"#e5e7eb\" stroke-dasharray=\"3,3\"/>\n",
            px + pw
        ));
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"10\" fill=\"#6b7280\">{yv:.0}</text>\n",
            px - 8.0,
            yy + 3.0
        ));
    }

    // X ticks (0, 50%, 100%)
    for frac in [0.0, 0.5, 1.0] {
        let xx = px + frac * pw;
        let val = frac * max_x;
        let lbl = if unit == "$" {
            format!("${val:.2}")
        } else {
            format!("{val:.1}s")
        };
        svg.push_str(&format!(
            "<text x=\"{xx:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"10\" fill=\"#6b7280\">{lbl}</text>\n",
            py + ph + 16.0
        ));
    }
    svg.push_str(&format!(
        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" font-size=\"11\" font-weight=\"600\" fill=\"#374151\">{x_label}</text>\n",
        px + pw / 2.0,
        py + ph + 34.0
    ));

    let map_xy = |(x, y): (f64, f64)| -> (f64, f64) {
        let sx = px + (x.clamp(0.0, max_x) / max_x) * pw;
        let sy = py + ph - (y.clamp(0.0, 90.0) / 90.0) * ph;
        (sx, sy)
    };

    // Pareto frontier dashed line
    let frontier = pareto_indices(points);
    if frontier.len() >= 2 {
        let poly = frontier
            .iter()
            .map(|&i| {
                let (sx, sy) = map_xy(points[i]);
                format!("{sx:.1},{sy:.1}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        svg.push_str(&format!(
            "<polyline points=\"{poly}\" fill=\"none\" stroke=\"#111827\" stroke-width=\"1.6\" stroke-dasharray=\"5,4\" opacity=\"0.75\"/>\n"
        ));
    }

    // Data points
    for (idx, a) in aggs.iter().enumerate() {
        let (sx, sy) = map_xy(points[idx]);
        let color = palette[idx % palette.len()];
        let is_pareto = frontier.contains(&idx);
        let stroke = if is_pareto { "#111827" } else { "#ffffff" };
        let short = escape_xml(&a.key.tool);
        svg.push_str(&format!(
            "<circle cx=\"{sx:.1}\" cy=\"{sy:.1}\" r=\"6.5\" fill=\"{color}\" stroke=\"{stroke}\" stroke-width=\"1.8\"/>\n"
        ));
        let anchor = if sx > px + pw - 70.0 { "end" } else { "start" };
        let dx = if anchor == "end" { -9.0 } else { 9.0 };
        svg.push_str(&format!(
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{anchor}\" font-size=\"10\" fill=\"#111827\">{short} ({:.1})</text>\n",
            sx + dx,
            sy - 5.0,
            a.core_90
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metrics::BinaryAssertions;
    use unspine_core::LangTag;

    fn make_ledger(tool: &str, doc_id: &str, core: f64, m6: f64) -> RunLedger {
        RunLedger {
            tool: tool.into(),
            tool_version: "1.0.0".into(),
            model_id: None,
            provider: Some("local".into()),
            split: "test".into(),
            doc_id: doc_id.into(),
            cold_ms: 500,
            warm_ms: 300,
            api_usd: 0.01,
            tokens: 1000,
            exit_code: 0,
            score: Some(DocScore {
                doc_id: doc_id.into(),
                lang: LangTag::Ko,
                m1_text: 0.9,
                cer: Some(0.05),
                gt_chars: 100,
                edit_dist: 5,
                empty_gt_hallucination_chars: 0,
                crit_tok_f1: 0.95,
                m2_reading_order: 0.9,
                m3_structure: 0.9,
                m4_tables: 0.9,
                m5_figures: 0.9,
                m6_epub_valid: m6,
                core_score_90: core,
                composite_100: core + 10.0 * m6,
                binary_assertions: BinaryAssertions {
                    zero_nfd_jamo: true,
                    zero_pua_fffd: true,
                    zero_kangxi: true,
                    noteref_bijection: true,
                    zero_dot_leaders: true,
                    zero_raw_figure_placeholders: true,
                },
                ruler_version: RULER_VERSION.to_string(),
                ruler_sha256: ruler_sha256(),
                notes: vec![],
            }),
        }
    }

    #[test]
    fn paired_bootstrap_distinguishes_significant_vs_tied_and_labels_wrappers() {
        let mut ledgers = Vec::new();
        // Clearly superior vs pdftotext_pandoc (+15 on every doc)
        let u_scores = [84.0, 82.0, 80.2, 79.0, 83.0, 81.5];
        // Statistically tied vs mineru_standard (mixed +/- noise crossing 0, plus 1 exact tie within 0.5)
        let m_scores = [81.0, 85.0, 80.0, 82.0, 79.5, 83.0];
        let p_scores = [69.0, 67.0, 65.2, 64.0, 68.0, 66.5];

        for i in 0..u_scores.len() {
            let doc = format!("doc_{i}");
            ledgers.push(make_ledger("unspine", &doc, u_scores[i], 1.0));
            ledgers.push(make_ledger("mineru_standard", &doc, m_scores[i], 0.9));
            ledgers.push(make_ledger("pdftotext_pandoc", &doc, p_scores[i], 0.5));
        }

        let sig = compare_paired_tools(&ledgers, "unspine", "pdftotext_pandoc", 42)
            .expect("paired comparison present");
        assert_eq!(sig.paired_docs, 6);
        assert_eq!((sig.wins, sig.ties, sig.losses), (6, 0, 0));
        assert!(sig.ci_low > 0.0);
        assert_eq!(sig.verdict, "Significantly Higher (95% CI > 0)");

        let rev = compare_paired_tools(&ledgers, "pdftotext_pandoc", "unspine", 42)
            .expect("reverse comparison present");
        assert!(rev.ci_high < 0.0);
        assert_eq!(rev.verdict, "Significantly Lower (95% CI < 0)");

        let tied = compare_paired_tools(&ledgers, "unspine", "mineru_standard", 42)
            .expect("tied comparison present");
        assert_eq!(tied.paired_docs, 6);
        assert!(tied.ci_low <= 0.0 && tied.ci_high >= 0.0);
        assert_eq!(tied.ties, 1); // 80.2 vs 80.0 -> |Δ| = 0.2 < 0.5
        assert_eq!(tied.verdict, "Statistically Tied (동급)");

        let md = generate_markdown_report(&ledgers);
        assert!(md.contains("Statistical Significance & Honest Verdict Table"));
        assert!(md.contains("Statistically Tied (동급)"));
        assert!(md.contains("mineru_standard (+pandoc wrap)"));
        assert!(md.contains("`Native EPUB3`"));
        assert!(md.contains("`(+pandoc wrap)`"));
        assert!(md.contains("pdftotext_pandoc"));
    }

    #[test]
    fn verify_frozen_manifest_handles_real_and_book_splits()
    -> Result<(), Box<dyn std::error::Error>> {
        let root =
            std::env::temp_dir().join(format!("unspine_manifest_test_{}", std::process::id()));
        let real_dir = root.join("test-real");
        let book_dir = root.join("test-book");
        fs::create_dir_all(&real_dir)?;
        fs::create_dir_all(&book_dir)?;

        let r_bytes = b"real-doc-content";
        fs::write(real_dir.join("r1.pdf"), r_bytes)?;
        let r_hash = hex::encode(Sha256::digest(r_bytes));
        fs::write(
            root.join("FROZEN_REAL.sha256"),
            format!("{r_hash}  test-real/r1.pdf\n"),
        )?;

        let b_bytes = b"book-doc-content";
        fs::write(book_dir.join("b1.pdf"), b_bytes)?;
        let b_hash = hex::encode(Sha256::digest(b_bytes));
        fs::write(
            root.join("FROZEN_BOOK.sha256"),
            format!("{b_hash}  test-book/b1.pdf\n"),
        )?;

        assert!(verify_frozen_manifest(&root, "FROZEN_REAL.sha256").is_ok());
        assert!(verify_frozen_manifest(&root, "FROZEN_BOOK.sha256").is_ok());
        assert!(verify_frozen_manifest(&root, "../escape.sha256").is_err());

        // Adding an unhashed file to test-book fails FROZEN_BOOK.sha256.
        fs::write(book_dir.join("sneaky.pdf"), b"extra")?;
        assert!(verify_frozen_manifest(&root, "FROZEN_BOOK.sha256").is_err());
        let _ = fs::remove_dir_all(&root);
        Ok(())
    }
}
