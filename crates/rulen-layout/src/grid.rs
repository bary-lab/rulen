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
            let pad_top = if grp_opt.is_some() { header_h + 14.0 } else { 0.0 };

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
                let title_w = measure_line(&g.label, 12.5, true, false) + 72.0;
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
