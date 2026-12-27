//! Compound nested container bounding-box calculation, header clearance, and sibling collision separation.

use std::collections::{HashMap, HashSet};

use rulen_ast::{Diagram, LayoutGroup, LayoutNode, Rect};

use crate::metrics::measure_line;

pub fn group_depth_map(diag: &Diagram) -> HashMap<String, usize> {
    let parent_of: HashMap<&str, Option<&str>> = diag
        .groups
        .iter()
        .map(|g| (g.id.as_str(), g.parent.as_deref()))
        .collect();
    let mut depths = HashMap::new();
    for g in &diag.groups {
        let mut d = 0usize;
        let mut seen = HashSet::new();
        seen.insert(g.id.as_str());
        let mut cur = g.parent.as_deref();
        while let Some(p) = cur {
            if !seen.insert(p) || d >= 64 {
                break;
            }
            d += 1;
            cur = parent_of.get(p).copied().flatten();
        }
        depths.insert(g.id.clone(), d);
    }
    depths
}

pub fn root_group_of<'a>(diag: &'a Diagram, mut gid: &'a str) -> &'a str {
    let parent_of: HashMap<&str, Option<&str>> = diag
        .groups
        .iter()
        .map(|g| (g.id.as_str(), g.parent.as_deref()))
        .collect();
    let mut seen = HashSet::new();
    seen.insert(gid);
    for _ in 0..64 {
        match parent_of.get(gid).copied().flatten() {
            Some(p) if seen.insert(p) => gid = p,
            _ => return gid,
        }
    }
    gid
}

/// Bottom-up recursive bounding-box calculation for arbitrary-depth nested containers.
pub fn compute_group_bounds(diag: &Diagram, nodes: &[LayoutNode]) -> Vec<LayoutGroup> {
    if diag.groups.is_empty() {
        return Vec::new();
    }

    let depths = group_depth_map(diag);
    // Process deepest containers first so parent containers accurately wrap child containers
    let mut order: Vec<usize> = (0..diag.groups.len()).collect();
    order.sort_by(|&a, &b| {
        let da = depths.get(&diag.groups[a].id).copied().unwrap_or(0);
        let db = depths.get(&diag.groups[b].id).copied().unwrap_or(0);
        db.cmp(&da).then_with(|| a.cmp(&b))
    });

    let mut rects: HashMap<String, Rect> = HashMap::new();
    let mut header_rects: HashMap<String, Rect> = HashMap::new();

    for &gi in &order {
        let g = &diag.groups[gi];
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;

        for n in nodes {
            if n.parent.as_deref() == Some(g.id.as_str()) {
                min_x = min_x.min(n.rect.x);
                min_y = min_y.min(n.rect.y);
                max_x = max_x.max(n.rect.right());
                max_y = max_y.max(n.rect.bottom());
            }
        }
        for child_g in &diag.groups {
            if child_g.parent.as_deref() == Some(g.id.as_str())
                && let Some(cr) = rects.get(&child_g.id)
            {
                min_x = min_x.min(cr.x);
                min_y = min_y.min(cr.y);
                max_x = max_x.max(cr.right());
                max_y = max_y.max(cr.bottom());
            }
        }

        // Handle empty container gracefully
        if !min_x.is_finite() {
            min_x = 0.0;
            min_y = 0.0;
            max_x = 180.0;
            max_y = 70.0;
        }

        let header_h = if g.subtitle.is_some() { 44.0 } else { 34.0 };
        let pad_x = 24.0;
        let pad_bottom = 22.0;
        let pad_top = header_h + 18.0;

        let label_pill_w = measure_line(&g.label, 12.5, true, false)
            + if g.icon.is_some() { 24.0 } else { 0.0 }
            + 20.0;
        let title_w = label_pill_w
            + g.badge
                .as_deref()
                .map(|b| measure_line(b, 9.5, true, true) + 32.0)
                .unwrap_or(0.0)
            + 16.0;

        let content_w = max_x - min_x;
        let total_w = (content_w + pad_x * 2.0).max(title_w);
        let extra_w = (total_w - (content_w + pad_x * 2.0)).max(0.0);

        let rect = Rect::new(
            min_x - pad_x - extra_w * 0.5,
            min_y - pad_top,
            total_w,
            (max_y - min_y) + pad_top + pad_bottom,
        );
        let hrect = Rect::new(
            rect.x + 10.0,
            rect.y + 6.0,
            label_pill_w.min(rect.w - 20.0),
            header_h,
        );

        rects.insert(g.id.clone(), rect);
        header_rects.insert(g.id.clone(), hrect);
    }

    // Emit outermost groups first (ascending depth) so painter draws parents behind children!
    let mut out: Vec<LayoutGroup> = diag
        .groups
        .iter()
        .map(|g| LayoutGroup {
            id: g.id.clone(),
            label: g.label.clone(),
            subtitle: g.subtitle.clone(),
            badge: g.badge.clone(),
            icon: g.icon.clone(),
            tone: g.tone,
            parent: g.parent.clone(),
            depth: depths.get(&g.id).copied().unwrap_or(0),
            dashed: g.dashed,
            rect: rects[&g.id],
            header_rect: header_rects[&g.id],
        })
        .collect();
    out.sort_by(|a, b| a.depth.cmp(&b.depth).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Separate any overlapping sibling containers (and outside nodes colliding with a container)
/// by shifting entire subtrees cleanly, then recomputing bounds.
pub fn separate_sibling_groups(
    diag: &Diagram,
    nodes: &mut [LayoutNode],
    groups: &mut Vec<LayoutGroup>,
    horizontal: bool,
) {
    let descendants = collect_group_node_indices(diag, nodes);
    let min_gap = 28.0;

    for _ in 0..12 {
        let mut changed = false;
        // 1. Separate overlapping sibling groups (same parent)
        for i in 0..groups.len() {
            for j in (i + 1)..groups.len() {
                if groups[i].parent != groups[j].parent {
                    continue;
                }
                let a = groups[i].rect.expand(min_gap * 0.5);
                let b = groups[j].rect.expand(min_gap * 0.5);
                if a.intersects(b) {
                    let ox = a.right().min(b.right()) - a.x.max(b.x);
                    let oy = a.bottom().min(b.bottom()) - a.y.max(b.y);
                    let (dx, dy) = if (!horizontal && ox <= oy) || (horizontal && ox < oy * 0.8) {
                        let s = ox * 0.55 + 2.0;
                        if groups[i].rect.cx() <= groups[j].rect.cx() {
                            (s, 0.0)
                        } else {
                            (-s, 0.0)
                        }
                    } else {
                        let s = oy * 0.55 + 2.0;
                        if groups[i].rect.cy() <= groups[j].rect.cy() {
                            (0.0, s)
                        } else {
                            (0.0, -s)
                        }
                    };

                    if let Some(list_a) = descendants.get(&groups[i].id) {
                        for &ni in list_a {
                            nodes[ni].rect.x -= dx;
                            nodes[ni].rect.y -= dy;
                        }
                    }
                    if let Some(list_b) = descendants.get(&groups[j].id) {
                        for &ni in list_b {
                            nodes[ni].rect.x += dx;
                            nodes[ni].rect.y += dy;
                        }
                    }
                    changed = true;
                }
            }
        }

        // 2. Push non-member nodes out of container bounding boxes
        for g in groups.iter() {
            let members = descendants.get(&g.id);
            let box_exp = g.rect.expand(18.0);
            for (ni, node) in nodes.iter_mut().enumerate() {
                if members.is_some_and(|m| m.contains(&ni)) {
                    continue;
                }
                // Ignore if node belongs to an ancestor group that wraps `g` only when outside `g`
                if box_exp.intersects(node.rect) {
                    let ox = box_exp.right().min(node.rect.right()) - box_exp.x.max(node.rect.x);
                    let oy = box_exp.bottom().min(node.rect.bottom()) - box_exp.y.max(node.rect.y);
                    if ox < oy {
                        if node.rect.cx() < g.rect.cx() {
                            node.rect.x -= ox + 4.0;
                        } else {
                            node.rect.x += ox + 4.0;
                        }
                    } else if node.rect.cy() < g.rect.cy() {
                        node.rect.y -= oy + 4.0;
                    } else {
                        node.rect.y += oy + 4.0;
                    }
                    changed = true;
                }
            }
        }

        if !changed {
            break;
        }
        *groups = compute_group_bounds(diag, nodes);
    }
}

fn collect_group_node_indices(
    diag: &Diagram,
    nodes: &[LayoutNode],
) -> HashMap<String, Vec<usize>> {
    let parent_of: HashMap<&str, Option<&str>> = diag
        .groups
        .iter()
        .map(|g| (g.id.as_str(), g.parent.as_deref()))
        .collect();
    let mut map: HashMap<String, Vec<usize>> = HashMap::new();
    for (ni, n) in nodes.iter().enumerate() {
        let mut seen = HashSet::new();
        let mut cur = n.parent.as_deref();
        let mut guard = 0;
        while let Some(gid) = cur {
            if !seen.insert(gid) || guard >= 64 {
                break;
            }
            map.entry(gid.to_string()).or_default().push(ni);
            cur = parent_of.get(gid).copied().flatten();
            guard += 1;
        }
    }
    map
}
