//! Pure-Rust table evaluation: TEDS (Zhong et al., 2020), TEDS-S, and Cell-Matrix F1.

use std::collections::{HashMap, HashSet};

use scraper::{ElementRef, Html, Selector};
use unspine_core::LangTag;

use crate::metrics::{canonicalize_cjk_text, grapheme_levenshtein};

#[derive(Debug, Clone)]
struct TableNode {
    tag: String,
    colspan: usize,
    rowspan: usize,
    text: String,
    children: Vec<TableNode>,
}

/// Parse an HTML table fragment into a canonical `table > tr > td` tree.
/// Flattens optional `<thead>`/`<tbody>`/`<tfoot>` wrappers so differing exporter styles compare fairly.
fn parse_canonical_table(html: &str, lang: LangTag, keep_text: bool) -> Option<TableNode> {
    let frag = Html::parse_fragment(html);
    let table_sel = Selector::parse("table").ok()?;
    let tr_sel = Selector::parse("tr").ok()?;
    let table_el = frag.select(&table_sel).next()?;

    let mut row_nodes = Vec::new();
    for tr in table_el.select(&tr_sel) {
        // Guard against nested tables inflating outer rows.
        let mut closest_table = tr.parent();
        let mut belongs_here = false;
        while let Some(node) = closest_table {
            if let Some(el) = ElementRef::wrap(node)
                && el.value().name() == "table"
            {
                belongs_here = el.id() == table_el.id();
                break;
            }
            closest_table = node.parent();
        }
        if !belongs_here {
            continue;
        }
        let mut cells = Vec::new();
        for child in tr.children() {
            let Some(cel) = ElementRef::wrap(child) else {
                continue;
            };
            let tag = cel.value().name();
            if tag != "td" && tag != "th" {
                continue;
            }
            let colspan = cel
                .value()
                .attr("colspan")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .filter(|&n| n >= 1)
                .unwrap_or(1);
            let rowspan = cel
                .value()
                .attr("rowspan")
                .and_then(|v| v.trim().parse::<usize>().ok())
                .filter(|&n| n >= 1)
                .unwrap_or(1);
            let text = if keep_text {
                let raw = cel.text().collect::<Vec<_>>().join(" ");
                canonicalize_cjk_text(&raw, lang)
            } else {
                String::new()
            };
            cells.push(TableNode {
                tag: "td".into(),
                colspan,
                rowspan,
                text,
                children: Vec::new(),
            });
        }
        if !cells.is_empty() {
            row_nodes.push(TableNode {
                tag: "tr".into(),
                colspan: 1,
                rowspan: 1,
                text: String::new(),
                children: cells,
            });
        }
    }

    Some(TableNode {
        tag: "table".into(),
        colspan: 1,
        rowspan: 1,
        text: String::new(),
        children: row_nodes,
    })
}

struct PostOrderTree<'a> {
    nodes: Vec<&'a TableNode>,
    leftmost_leaf: Vec<usize>,
    keyroots: Vec<usize>,
}

impl<'a> PostOrderTree<'a> {
    fn build(root: &'a TableNode) -> Self {
        let mut nodes = Vec::new();
        let mut leftmost_leaf = Vec::new();
        fn visit<'b>(
            node: &'b TableNode,
            nodes: &mut Vec<&'b TableNode>,
            lml: &mut Vec<usize>,
        ) -> usize {
            if node.children.is_empty() {
                let idx = nodes.len();
                nodes.push(node);
                lml.push(idx);
                return idx;
            }
            let mut first_leaf = None;
            for ch in &node.children {
                let lf = visit(ch, nodes, lml);
                if first_leaf.is_none() {
                    first_leaf = Some(lf);
                }
            }
            let idx = nodes.len();
            nodes.push(node);
            lml.push(first_leaf.unwrap_or(idx));
            first_leaf.unwrap_or(idx)
        }
        visit(root, &mut nodes, &mut leftmost_leaf);

        // Keyroots: highest post-order index sharing each leftmost leaf descendant.
        let mut seen = HashSet::new();
        let mut keyroots = Vec::new();
        for idx in (0..nodes.len()).rev() {
            if seen.insert(leftmost_leaf[idx]) {
                keyroots.push(idx);
            }
        }
        keyroots.reverse();
        Self {
            nodes,
            leftmost_leaf,
            keyroots,
        }
    }
}

fn node_sub_cost(a: &TableNode, b: &TableNode) -> f64 {
    if a.tag != b.tag || a.colspan != b.colspan || a.rowspan != b.rowspan {
        return 1.0;
    }
    if a.tag == "td" {
        if a.text == b.text {
            return 0.0;
        }
        let max_len = a.text.chars().count().max(b.text.chars().count()).max(1);
        let dist = grapheme_levenshtein(&a.text, &b.text);
        return (dist as f64 / max_len as f64).min(1.0);
    }
    0.0
}

fn zhang_shasha_distance(a: &TableNode, b: &TableNode) -> (f64, usize) {
    let ta = PostOrderTree::build(a);
    let tb = PostOrderTree::build(b);
    let n = ta.nodes.len();
    let m = tb.nodes.len();
    let max_size = n.max(m).max(1);

    let mut td = vec![vec![0.0_f64; m + 1]; n + 1];
    let mut fd = vec![vec![0.0_f64; m + 1]; n + 1];

    for &i_kr in &ta.keyroots {
        let li = ta.leftmost_leaf[i_kr];
        for &j_kr in &tb.keyroots {
            let lj = tb.leftmost_leaf[j_kr];
            let rows = i_kr - li + 1;
            let cols = j_kr - lj + 1;

            fd[0][0] = 0.0;
            for r in 1..=rows {
                fd[r][0] = fd[r - 1][0] + 1.0;
            }
            for c in 1..=cols {
                fd[0][c] = fd[0][c - 1] + 1.0;
            }

            for r in 1..=rows {
                let i = li + r - 1;
                let li_i = ta.leftmost_leaf[i];
                for c in 1..=cols {
                    let j = lj + c - 1;
                    let lj_j = tb.leftmost_leaf[j];
                    let del = fd[r - 1][c] + 1.0;
                    let ins = fd[r][c - 1] + 1.0;
                    if li_i == li && lj_j == lj {
                        let sub = fd[r - 1][c - 1] + node_sub_cost(ta.nodes[i], tb.nodes[j]);
                        let val = del.min(ins).min(sub);
                        fd[r][c] = val;
                        td[i + 1][j + 1] = val;
                    } else {
                        let pr = li_i - li;
                        let pc = lj_j - lj;
                        let sub = fd[pr][pc] + td[i + 1][j + 1];
                        fd[r][c] = del.min(ins).min(sub);
                    }
                }
            }
        }
    }

    (td[n][m], max_size)
}

/// Tree-Edit-Distance-based Similarity (TEDS, Zhong et al., 2020) over canonical HTML tables.
/// Returns a score in `[0.0, 1.0]`.
pub fn teds_score(gt_html: &str, pred_html: &str, lang: LangTag) -> f64 {
    teds_impl(gt_html, pred_html, lang, true)
}

/// Structure-only TEDS (`TEDS-S`): ignores cell text to isolate row/col/span accuracy.
pub fn teds_struct_score(gt_html: &str, pred_html: &str, lang: LangTag) -> f64 {
    teds_impl(gt_html, pred_html, lang, false)
}

fn teds_impl(gt_html: &str, pred_html: &str, lang: LangTag, keep_text: bool) -> f64 {
    let Some(gt_tree) = parse_canonical_table(gt_html, lang, keep_text) else {
        return 0.0;
    };
    let Some(pred_tree) = parse_canonical_table(pred_html, lang, keep_text) else {
        return 0.0;
    };
    let gt_nodes = count_nodes(&gt_tree);
    let pred_nodes = count_nodes(&pred_tree);
    // Bound worst-case O(n^2 m^2) Zhang-Shasha memory/time on giant financial sheets.
    if gt_nodes.saturating_mul(pred_nodes) > 400_000 {
        return cell_matrix_f1(gt_html, pred_html, lang);
    }
    let (dist, max_size) = zhang_shasha_distance(&gt_tree, &pred_tree);
    (1.0 - dist / max_size as f64).clamp(0.0, 1.0)
}

fn count_nodes(node: &TableNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

/// Expand `colspan`/`rowspan` into `(row, col) -> canonical text` slots.
fn expand_grid(tree: &TableNode) -> HashMap<(usize, usize), String> {
    let mut grid: HashMap<(usize, usize), String> = HashMap::new();
    for (r, tr) in tree.children.iter().enumerate() {
        let mut c = 0usize;
        for cell in &tr.children {
            while grid.contains_key(&(r, c)) {
                c += 1;
            }
            for dr in 0..cell.rowspan {
                for dc in 0..cell.colspan {
                    grid.insert((r + dr, c + dc), cell.text.clone());
                }
            }
            c += cell.colspan;
        }
    }
    grid
}

/// Exact grid Cell-Matrix F1 after expanding `rowspan`/`colspan` and applying CJK canonicalization.
pub fn cell_matrix_f1(gt_html: &str, pred_html: &str, lang: LangTag) -> f64 {
    let Some(gt_tree) = parse_canonical_table(gt_html, lang, true) else {
        return 0.0;
    };
    let Some(pred_tree) = parse_canonical_table(pred_html, lang, true) else {
        return 0.0;
    };
    let gt_grid = expand_grid(&gt_tree);
    let pred_grid = expand_grid(&pred_tree);
    if gt_grid.is_empty() && pred_grid.is_empty() {
        return 1.0;
    }
    if gt_grid.is_empty() || pred_grid.is_empty() {
        return 0.0;
    }
    let tp = gt_grid
        .iter()
        .filter(|(k, v)| pred_grid.get(*k) == Some(*v))
        .count();
    (2.0 * tp as f64) / (gt_grid.len() + pred_grid.len()) as f64
}

/// Solve maximum-weight bipartite matching via Kuhn-Munkres (Hungarian) algorithm.
/// Returns matched `(row_idx, col_idx)` pairs for `min(rows, cols)` assignments.
pub(crate) fn hungarian_max_weight(weights: &[Vec<f64>]) -> Vec<(usize, usize)> {
    let rows = weights.len();
    if rows == 0 {
        return Vec::new();
    }
    let cols = weights.iter().map(Vec::len).max().unwrap_or(0);
    if cols == 0 {
        return Vec::new();
    }
    let n = rows.max(cols);
    let mut max_w = 0.0_f64;
    for row in weights {
        for &w in row {
            if w > max_w {
                max_w = w;
            }
        }
    }
    // Convert maximization to minimization over square n x n cost matrix.
    let mut cost = vec![vec![max_w; n]; n];
    for (r, row) in weights.iter().enumerate() {
        for (c, &w) in row.iter().enumerate() {
            cost[r][c] = max_w - w;
        }
    }

    // 1-indexed standard Hungarian algorithm (O(n^3)).
    let mut u = vec![0.0_f64; n + 1];
    let mut v = vec![0.0_f64; n + 1];
    let mut p = vec![0usize; n + 1];
    let mut way = vec![0usize; n + 1];

    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0usize;
        let mut minv = vec![f64::INFINITY; n + 1];
        let mut used = vec![false; n + 1];
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;
            for j in 1..=n {
                if !used[j] {
                    let cur = cost[i0 - 1][j - 1] - u[i0] - v[j];
                    if cur < minv[j] {
                        minv[j] = cur;
                        way[j] = j0;
                    }
                    if minv[j] < delta {
                        delta = minv[j];
                        j1 = j;
                    }
                }
            }
            for j in 0..=n {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }

    let mut pairs = Vec::new();
    for (j, &i) in p.iter().enumerate().skip(1) {
        if i >= 1 && i <= rows && j <= cols {
            pairs.push((i - 1, j - 1));
        }
    }
    pairs.sort_by_key(|&(r, _)| r);
    pairs
}
