//! Dedicated Architecture Grid / Tiered System Component layout engine.
//! Aligns architectural tiers to uniform editorial width with balanced card grids and clean inter-tier routing corridors.

use std::collections::{HashMap, HashSet};

use rulen_ast::{Diagram, LayoutGroup, LayoutNode, LayoutScene, Rect};

use crate::finalize_scene;
use crate::metrics::{measure_line, measure_node};
use crate::routing::route_edges;

pub fn layout_grid(diag: &Diagram, seed: u64) -> LayoutScene {
    if diag.nodes.is_empty() {
        return finalize_scene(diag, Vec::new(), Vec::new(), Vec::new(), seed);
    }

    let measures: Vec<_> = diag.nodes.iter().map(measure_node).collect();
    let pad_x = 26.0;
    let pad_bottom = 24.0;
    let cell_gap_x = 34.0;
    let cell_gap_y = 22.0;
    let tier_gap_y = 60.0;

    let mut layout_nodes: Vec<LayoutNode> = Vec::with_capacity(diag.nodes.len());
    let mut layout_groups: Vec<LayoutGroup> = Vec::new();

    // Organize by top-level groups/tiers (preserving declaration order), plus any ungrouped nodes
    let top_groups: Vec<&rulen_ast::Group> = diag
        .groups
        .iter()
        .filter(|g| g.parent.is_none())
        .collect();

    if !top_groups.is_empty() {
        // Collect nodes belonging to each top-level tier (including nested children of that tier)
        let parent_of: HashMap<&str, Option<&str>> = diag
            .groups
            .iter()
            .map(|g| (g.id.as_str(), g.parent.as_deref()))
            .collect();

        let mut tier_members: Vec<(Option<&rulen_ast::Group>, Vec<usize>)> = Vec::new();
        for g in &top_groups {
            let mut idxs = Vec::new();
            for (ni, n) in diag.nodes.iter().enumerate() {
                if let Some(ref p) = n.parent {
                    let mut gid = p.as_str();
                    for _ in 0..32 {
                        match parent_of.get(gid).copied().flatten() {
                            Some(par) => gid = par,
                            None => break,
                        }
                    }
                    if gid == g.id {
                        idxs.push(ni);
                    }
                }
            }
            tier_members.push((Some(*g), idxs));
        }

        let orphans: Vec<usize> = diag
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.parent.is_none())
            .map(|(i, _)| i)
            .collect();
        if !orphans.is_empty() {
            tier_members.push((None, orphans));
        }

        // On autofix seeds (`seed > 0`), optimize intra-tier card order to minimize
        // inter-tier edge crossings and total horizontal wire travel!
        if seed > 0 {
            optimize_tier_orders(diag, &mut tier_members, seed);
        }

        // First pass: compute the natural width of each tier so we can harmonize all tiers to a crisp uniform width!
        let mut tier_specs: Vec<(usize, f64)> = Vec::with_capacity(tier_members.len());
        let mut uniform_inner_w = 0.0_f64;

        for (grp_opt, members) in &tier_members {
            let count = members.len().max(1);
            let cols = grp_opt
                .and_then(|g| g.cols)
                .or(diag.grid_cols)
                .unwrap_or_else(|| count.min(4))
                .max(1);
            let max_card_w = members
                .iter()
                .map(|&ni| measures[ni].w)
                .fold(168.0_f64, f64::max);
            let natural_w = (cols as f64) * max_card_w + ((cols - 1) as f64) * cell_gap_x;
            let header_min = grp_opt
                .map(|g| measure_line(&g.label, 13.0, true, false) + 120.0)
                .unwrap_or(0.0);
            let w = natural_w.max(header_min);
            uniform_inner_w = uniform_inner_w.max(w);
            tier_specs.push((cols, max_card_w));
        }

        // Second pass: lay out each tier cleanly at `uniform_inner_w`
        let mut cur_y = 0.0;
        for ((grp_opt, members), (cols, _)) in tier_members.iter().zip(tier_specs.iter()) {
            let cols = *cols;
            let header_h = grp_opt
                .map(|g| if g.subtitle.is_some() { 44.0 } else { 36.0 })
                .unwrap_or(0.0);
            let pad_top = if grp_opt.is_some() { header_h + 18.0 } else { 0.0 };

            let rows = members.len().div_ceil(cols);
            let mut row_y = cur_y + pad_top;

            for r in 0..rows {
                let start = r * cols;
                let end = (start + cols).min(members.len());
                let slice = &members[start..end];
                let row_cols = slice.len().max(1);

                // Harmonize card height across the row and stretch card width cleanly across tier
                let row_h = slice
                    .iter()
                    .map(|&ni| measures[ni].h)
                    .fold(62.0_f64, f64::max);
                let total_spans: usize = slice.iter().map(|&ni| diag.nodes[ni].grid_span.max(1)).sum();
                let denom = total_spans.max(row_cols);
                let unit_w = (uniform_inner_w - ((row_cols - 1) as f64) * cell_gap_x) / (denom as f64);

                let mut cx = pad_x;
                for &ni in slice {
                    let n = &diag.nodes[ni];
                    let m = &measures[ni];
                    let cw = unit_w * (n.grid_span.max(1) as f64);
                    layout_nodes.push(LayoutNode {
                        id: n.id.clone(),
                        label: n.label.clone(),
                        subtitle: n.subtitle.clone(),
                        badge: n.badge.clone(),
                        shape: n.shape,
                        icon: n.icon.clone(),
                        tone: n.tone,
                        custom_fill: n.custom_fill.clone(),
                        custom_stroke: n.custom_stroke.clone(),
                        custom_text: n.custom_text.clone(),
                        custom_stroke_width: n.custom_stroke_width,
                        custom_dashed: n.custom_dashed,
                        parent: n.parent.clone(),
                        fields: n.fields.clone(),
                        rect: Rect::new(cx, row_y, cw, row_h),
                        label_lines: m.label_lines.clone(),
                        subtitle_lines: m.subtitle_lines.clone(),
                    });
                    cx += cw + cell_gap_x;
                }
                row_y += row_h + if r + 1 < rows { cell_gap_y } else { 0.0 };
            }

            if let Some(g) = grp_opt {
                let total_h = (row_y - cur_y) + pad_bottom;
                let rect = Rect::new(0.0, cur_y, uniform_inner_w + pad_x * 2.0, total_h);
                let title_w = measure_line(&g.label, 12.5, true, false)
                    + if g.icon.is_some() { 24.0 } else { 0.0 }
                    + 22.0;
                let header_rect = Rect::new(rect.x + 10.0, rect.y + 6.0, title_w.min(rect.w - 20.0), header_h);
                layout_groups.push(LayoutGroup {
                    id: g.id.clone(),
                    label: g.label.clone(),
                    subtitle: g.subtitle.clone(),
                    badge: g.badge.clone(),
                    icon: g.icon.clone(),
                    tone: g.tone,
                    parent: None,
                    depth: 0,
                    dashed: g.dashed,
                    rect,
                    header_rect,
                });
                cur_y += total_h + tier_gap_y;
            } else {
                cur_y = row_y + tier_gap_y;
            }
        }
    } else {
        // Pure flat architecture grid without tier containers
        let n = diag.nodes.len();
        let cols = diag
            .grid_cols
            .unwrap_or_else(|| ((n as f64).sqrt().ceil() as usize).clamp(2, 4))
            .max(1);
        let max_w = measures.iter().map(|m| m.w).fold(168.0_f64, f64::max);
        let rows = n.div_ceil(cols);
        let mut cur_y = 0.0;
        for r in 0..rows {
            let start = r * cols;
            let end = (start + cols).min(n);
            let row_h = (start..end)
                .map(|i| measures[i].h)
                .fold(62.0_f64, f64::max);
            for (c, ni) in (start..end).enumerate() {
                let node = &diag.nodes[ni];
                let m = &measures[ni];
                let x = (c as f64) * (max_w + cell_gap_x + 12.0);
                layout_nodes.push(LayoutNode {
                    id: node.id.clone(),
                    label: node.label.clone(),
                    subtitle: node.subtitle.clone(),
                    badge: node.badge.clone(),
                    shape: node.shape,
                    icon: node.icon.clone(),
                    tone: node.tone,
                    custom_fill: node.custom_fill.clone(),
                    custom_stroke: node.custom_stroke.clone(),
                    custom_text: node.custom_text.clone(),
                    custom_stroke_width: node.custom_stroke_width,
                    custom_dashed: node.custom_dashed,
                    parent: node.parent.clone(),
                    fields: node.fields.clone(),
                    rect: Rect::new(x, cur_y, max_w, row_h),
                    label_lines: m.label_lines.clone(),
                    subtitle_lines: m.subtitle_lines.clone(),
                });
            }
            cur_y += row_h + tier_gap_y;
        }
    }

    // Route cross-tier / inter-node edges cleanly
    let id_set: HashSet<&str> = layout_nodes.iter().map(|n| n.id.as_str()).collect();
    let mut resolved = Vec::new();
    let mut self_loops = HashSet::new();
    for (eidx, e) in diag.edges.iter().enumerate() {
        if id_set.contains(e.from.as_str()) && id_set.contains(e.to.as_str()) {
            resolved.push((eidx, e.from.clone(), e.to.clone()));
            if e.from == e.to {
                self_loops.insert(eidx);
            }
        }
    }

    let edges = route_edges(
        diag,
        &layout_nodes,
        &layout_groups,
        &resolved,
        &HashSet::new(),
        &self_loops,
        &HashMap::new(),
    );

    finalize_scene(diag, layout_nodes, layout_groups, edges, seed)
}

/// Optimize horizontal card ordering within each architectural tier to minimize
/// inter-tier crossings and total wire span while preserving every card's tier membership.
fn optimize_tier_orders(
    diag: &Diagram,
    tier_members: &mut [(Option<&rulen_ast::Group>, Vec<usize>)],
    seed: u64,
) {
    let n_tiers = tier_members.len();
    if n_tiers <= 1 {
        return;
    }

    let id_to_idx: HashMap<&str, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();

    // Map each node index to its tier index
    let mut node_tier: HashMap<usize, usize> = HashMap::new();
    for (ti, (_, members)) in tier_members.iter().enumerate() {
        for &ni in members {
            node_tier.insert(ni, ti);
        }
    }

    // Collect directed/undirected inter-tier edges as (tier_u, node_u, tier_v, node_v)
    let mut inter_edges: Vec<(usize, usize, usize, usize)> = Vec::new();
    for e in &diag.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
            && let (Some(&tu), Some(&tv)) = (node_tier.get(&u), node_tier.get(&v))
            && tu != tv
        {
            if tu < tv {
                inter_edges.push((tu, u, tv, v));
            } else {
                inter_edges.push((tv, v, tu, u));
            }
        }
    }
    if inter_edges.is_empty() {
        return;
    }

    // Helper: normalized horizontal slot in [0, 1] for every node given current tier orders
    let build_pos = |tiers: &[(Option<&rulen_ast::Group>, Vec<usize>)]| -> HashMap<usize, f64> {
        let mut pos = HashMap::new();
        for (_, members) in tiers {
            let m = members.len().max(1);
            for (slot, &ni) in members.iter().enumerate() {
                let norm = (slot as f64 + 0.5) / (m as f64);
                pos.insert(ni, norm);
            }
        }
        pos
    };

    // Score a full tier layout: crossings (heavily weighted) + horizontal span squared
    let eval_cost = |tiers: &[(Option<&rulen_ast::Group>, Vec<usize>)], span_weight: f64| -> f64 {
        let pos = build_pos(tiers);
        let mut crossings = 0.0_f64;
        for i in 0..inter_edges.len() {
            let (tu1, u1, tv1, v1) = inter_edges[i];
            let x_u1 = pos[&u1];
            let x_v1 = pos[&v1];
            for &(tu2, u2, tv2, v2) in &inter_edges[i + 1..] {
                // Edges overlap vertically if their tier intervals intersect
                if tu1 < tv2 && tu2 < tv1 {
                    let x_u2 = pos[&u2];
                    let x_v2 = pos[&v2];
                    // Same endpoints don't cross
                    if u1 == u2 || v1 == v2 {
                        continue;
                    }
                    // Linear interpolation crossing check across their overlapping vertical band
                    let (a_top, a_bot) = if tu1 == tu2 && tv1 == tv2 {
                        (x_u1 - x_u2, x_v1 - x_v2)
                    } else {
                        let y_top = tu1.max(tu2) as f64;
                        let y_bot = tv1.min(tv2) as f64;
                        let interp = |y: f64, y0: usize, x0: f64, y1: usize, x1: f64| {
                            let t = (y - y0 as f64) / ((y1 - y0).max(1) as f64);
                            x0 + (x1 - x0) * t
                        };
                        let ax0 = interp(y_top, tu1, x_u1, tv1, x_v1);
                        let ax1 = interp(y_bot, tu1, x_u1, tv1, x_v1);
                        let bx0 = interp(y_top, tu2, x_u2, tv2, x_v2);
                        let bx1 = interp(y_bot, tu2, x_u2, tv2, x_v2);
                        (ax0 - bx0, ax1 - bx1)
                    };
                    if a_top * a_bot < -1e-6 {
                        crossings += 1.0;
                    }
                }
            }
        }
        let mut span = 0.0_f64;
        for &(tu, u, tv, v) in &inter_edges {
            let dx = (pos[&u] - pos[&v]).abs();
            let tier_mult = if tv - tu > 1 { 1.4 } else { 1.0 };
            span += dx * dx * tier_mult;
        }
        crossings * 100.0 + span * span_weight
    };

    let span_weight = match seed % 3 {
        1 => 12.0,
        2 => 28.0,
        _ => 18.0,
    };

    // Deterministic slight perturbation on higher seeds to escape local minima
    if seed >= 3 {
        let target_t = ((seed - 3) as usize) % n_tiers;
        let len = tier_members[target_t].1.len();
        if len >= 2 {
            let i = ((seed / 3) as usize) % (len - 1);
            tier_members[target_t].1.swap(i, i + 1);
        }
    }

    // Iterative exact-tier-permutation coordinate descent (exact for <= 6 cards per tier,
    // adjacent-swap + barycenter for larger tiers)
    let top_down_first = seed % 2 == 1;
    for sweep in 0..5 {
        let mut changed = false;
        let order: Vec<usize> = if (sweep % 2 == 0) == top_down_first {
            (0..n_tiers).collect()
        } else {
            (0..n_tiers).rev().collect()
        };

        for ti in order {
            let m = tier_members[ti].1.len();
            if m <= 1 {
                continue;
            }
            if m <= 6 {
                let mut best_perm = tier_members[ti].1.clone();
                let mut best_cost = eval_cost(tier_members, span_weight);
                let mut cur = best_perm.clone();
                // Heap's algorithm to inspect all m! permutations (at most 720)
                let mut c = vec![0usize; m];
                let mut i = 0;
                while i < m {
                    if c[i] < i {
                        if i % 2 == 0 {
                            cur.swap(0, i);
                        } else {
                            cur.swap(c[i], i);
                        }
                        tier_members[ti].1.clone_from(&cur);
                        let cost = eval_cost(tier_members, span_weight);
                        if cost + 1e-6 < best_cost {
                            best_cost = cost;
                            best_perm.clone_from(&cur);
                            changed = true;
                        }
                        c[i] += 1;
                        i = 0;
                    } else {
                        c[i] = 0;
                        i += 1;
                    }
                }
                tier_members[ti].1 = best_perm;
            } else {
                // Greedy adjacent swap pass for wide tiers (> 6 cards)
                let mut best_cost = eval_cost(tier_members, span_weight);
                for i in 0..m - 1 {
                    tier_members[ti].1.swap(i, i + 1);
                    let cost = eval_cost(tier_members, span_weight);
                    if cost + 1e-6 < best_cost {
                        best_cost = cost;
                        changed = true;
                    } else {
                        tier_members[ti].1.swap(i, i + 1);
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
}
