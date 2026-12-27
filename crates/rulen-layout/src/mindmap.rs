//! Balanced bilateral horizontal mindmap layout engine with smooth cubic Bezier limbs.

use std::collections::HashMap;

use rulen_ast::{
    ArrowKind, Diagram, EdgeStyle, LayoutEdge, LayoutNode, LayoutScene, Node, NodeShape, Point,
    Rect,
};

use crate::finalize_scene;
use crate::metrics::{measure_line, wrap_text};

pub fn layout_mindmap(diagram: &Diagram, seed: u64) -> LayoutScene {
    if diagram.nodes.is_empty() {
        return finalize_scene(diagram, Vec::new(), Vec::new(), Vec::new(), seed);
    }

    let n = diagram.nodes.len();
    let id_to_idx: HashMap<&str, usize> = diagram
        .nodes
        .iter()
        .enumerate()
        .map(|(i, nd)| (nd.id.as_str(), i))
        .collect();

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for e in &diagram.edges {
        if let (Some(&u), Some(&v)) = (id_to_idx.get(e.from.as_str()), id_to_idx.get(e.to.as_str()))
            && u != v
            && !children[u].contains(&v)
        {
            children[u].push(v);
            in_deg[v] += 1;
        }
    }

    // Root is the first node with in-degree 0 (fallback 0 if cyclic)
    let root = (0..n).find(|&i| in_deg[i] == 0).unwrap_or(0);

    // Cycle-safe spanning tree extraction (also attaches any disconnected nodes cleanly under root)
    let mut tree_children: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut visited = vec![false; n];
    let mut depth_of = vec![0usize; n];
    build_tree(root, 0, &children, &mut visited, &mut tree_children, &mut depth_of);
    for i in 0..n {
        if !visited[i] {
            tree_children[root].push(i);
            build_tree(i, 1, &children, &mut visited, &mut tree_children, &mut depth_of);
        }
    }

    // Measure every node with depth-appropriate studio proportions
    let mut dims: Vec<(f64, f64, Vec<String>, Vec<String>)> = Vec::with_capacity(n);
    for (i, node) in diagram.nodes.iter().enumerate() {
        dims.push(measure_mindmap_node(node, depth_of[i]));
    }

    // Compute bottom-up subtree vertical spans
    let mut sub_h = vec![0.0_f64; n];
    compute_subtree_h(root, &tree_children, &dims, &depth_of, &mut sub_h);

    // Partition top-level limbs cleanly into Right and Left hemispheres for balanced aspect ratio
    let top_limbs = &tree_children[root];
    let (right_limbs, left_limbs): (Vec<usize>, Vec<usize>) = if top_limbs.len() <= 1 {
        (top_limbs.clone(), Vec::new())
    } else if top_limbs.len() == 2 {
        (vec![top_limbs[0]], vec![top_limbs[1]])
    } else {
        let total: f64 = top_limbs.iter().map(|&c| sub_h[c]).sum();
        let mut best_split = top_limbs.len().div_ceil(2);
        let mut best_diff = f64::INFINITY;
        let mut acc = 0.0;
        for split in 1..top_limbs.len() {
            acc += sub_h[top_limbs[split - 1]];
            let diff = (acc - (total - acc)).abs();
            if diff < best_diff {
                best_diff = diff;
                best_split = split;
            }
        }
        (
            top_limbs[..best_split].to_vec(),
            top_limbs[best_split..].to_vec(),
        )
    };

    let mut rects = vec![Rect::default(); n];
    let mut dir_of = vec![1.0_f64; n];
    let (rw, rh, _, _) = &dims[root];
    rects[root] = Rect::new(-rw * 0.5, -rh * 0.5, *rw, *rh);

    place_siblings(
        &right_limbs,
        1.0,
        rects[root],
        1,
        &tree_children,
        &dims,
        &sub_h,
        &mut rects,
        &mut dir_of,
    );
    place_siblings(
        &left_limbs,
        -1.0,
        rects[root],
        1,
        &tree_children,
        &dims,
        &sub_h,
        &mut rects,
        &mut dir_of,
    );

    let mut layout_nodes = Vec::with_capacity(n);
    for (i, node) in diagram.nodes.iter().enumerate() {
        let (_, _, ref label_lines, ref subtitle_lines) = dims[i];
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
            parent: None,
            fields: Vec::new(),
            rect: rects[i],
            label_lines: label_lines.clone(),
            subtitle_lines: subtitle_lines.clone(),
        });
    }

    // Build smooth cubic Bezier limbs from every parent to child
    let mut layout_edges = Vec::with_capacity(n.saturating_sub(1));
    let mut edge_id = 0usize;
    for (u, kids) in tree_children.iter().enumerate() {
        let ur = rects[u];
        let parent_depth = depth_of[u];
        for &v in kids {
            let vr = rects[v];
            let d = dir_of[v];
            let p0 = Point::new(if d > 0.0 { ur.right() } else { ur.x }, ur.cy());
            let p3 = Point::new(if d > 0.0 { vr.x } else { vr.right() }, vr.cy());
            let dx = (p3.x - p0.x).abs().max(24.0);
            let c1 = Point::new(p0.x + d * dx * 0.52, p0.y);
            let c2 = Point::new(p3.x - d * dx * 0.52, p3.y);

            let stroke_w = match parent_depth {
                0 => 2.9,
                1 => 2.1,
                _ => 1.5,
            };

            layout_edges.push(LayoutEdge {
                id: edge_id,
                from: diagram.nodes[u].id.clone(),
                to: diagram.nodes[v].id.clone(),
                label: None,
                label_lines: Vec::new(),
                label_rect: None,
                style: EdgeStyle::Solid,
                start_arrow: ArrowKind::None,
                end_arrow: ArrowKind::None,
                tone: diagram.nodes[v].tone,
                custom_stroke: diagram.nodes[v].custom_stroke.clone(),
                custom_stroke_width: Some(stroke_w),
                points: vec![p0, c1, c2, p3],
                corner_radius: 0.0,
                is_self_loop: false,
                is_back_edge: false,
                is_bezier: true,
                seq_num: None,
            });
            edge_id += 1;
        }
    }

    finalize_scene(diagram, layout_nodes, Vec::new(), layout_edges, seed)
}

fn build_tree(
    u: usize,
    depth: usize,
    adj: &[Vec<usize>],
    visited: &mut [bool],
    tree: &mut [Vec<usize>],
    depth_of: &mut [usize],
) {
    visited[u] = true;
    depth_of[u] = depth;
    for &v in &adj[u] {
        if !visited[v] {
            tree[u].push(v);
            build_tree(v, depth + 1, adj, visited, tree, depth_of);
        }
    }
}

fn vgap_for_depth(depth: usize) -> f64 {
    match depth {
        1 => 26.0,
        2 => 14.0,
        _ => 10.0,
    }
}

fn hgap_for_depth(depth: usize) -> f64 {
    match depth {
        1 => 68.0,
        2 => 52.0,
        _ => 42.0,
    }
}

fn compute_subtree_h(
    u: usize,
    tree: &[Vec<usize>],
    dims: &[(f64, f64, Vec<String>, Vec<String>)],
    depth_of: &[usize],
    sub_h: &mut [f64],
) -> f64 {
    let self_h = dims[u].1;
    let kids = &tree[u];
    if kids.is_empty() {
        sub_h[u] = self_h;
        return self_h;
    }
    let child_depth = depth_of[u] + 1;
    let vg = vgap_for_depth(child_depth);
    let mut sum = 0.0;
    for (i, &c) in kids.iter().enumerate() {
        if i > 0 {
            sum += vg;
        }
        sum += compute_subtree_h(c, tree, dims, depth_of, sub_h);
    }
    let h = self_h.max(sum);
    sub_h[u] = h;
    h
}

#[allow(clippy::too_many_arguments)]
fn place_siblings(
    siblings: &[usize],
    dir: f64,
    parent_rect: Rect,
    depth: usize,
    tree: &[Vec<usize>],
    dims: &[(f64, f64, Vec<String>, Vec<String>)],
    sub_h: &[f64],
    rects: &mut [Rect],
    dir_of: &mut [f64],
) {
    if siblings.is_empty() {
        return;
    }
    let vg = vgap_for_depth(depth);
    let hg = hgap_for_depth(depth);
    let total_h: f64 =
        siblings.iter().map(|&c| sub_h[c]).sum::<f64>() + vg * (siblings.len().saturating_sub(1) as f64);
    let mut cur_y = parent_rect.cy() - total_h * 0.5;

    for &c in siblings {
        let (cw, ch, _, _) = dims[c];
        let cy = cur_y + sub_h[c] * 0.5;
        let cx = if dir > 0.0 {
            parent_rect.right() + hg
        } else {
            parent_rect.x - hg - cw
        };
        rects[c] = Rect::new(cx, cy - ch * 0.5, cw, ch);
        dir_of[c] = dir;
        place_siblings(
            &tree[c],
            dir,
            rects[c],
            depth + 1,
            tree,
            dims,
            sub_h,
            rects,
            dir_of,
        );
        cur_y += sub_h[c] + vg;
    }
}

fn measure_mindmap_node(node: &Node, depth: usize) -> (f64, f64, Vec<String>, Vec<String>) {
    let font_size = match depth {
        0 => 14.0,
        1 => 13.0,
        _ => 12.2,
    };
    let max_text_w = match depth {
        0 => 170.0,
        1 => 176.0,
        _ => 186.0,
    };
    let label_lines = wrap_text(&node.label, font_size, depth <= 1, false, max_text_w);
    let subtitle_lines = node
        .subtitle
        .as_deref()
        .map(|s| wrap_text(s, 11.0, false, false, max_text_w))
        .unwrap_or_default();

    let title_w = label_lines
        .iter()
        .map(|l| measure_line(l, font_size, depth <= 1, false))
        .fold(0.0_f64, f64::max);
    let sub_w = subtitle_lines
        .iter()
        .map(|l| measure_line(l, 11.0, false, false))
        .fold(0.0_f64, f64::max);
    let text_w = title_w.max(sub_w);
    let icon_reserve = if node.icon.is_some() { 30.0 } else { 0.0 };

    let line_h = if depth == 0 { 18.0 } else { 16.5 };
    let content_h = (label_lines.len().max(1) as f64) * line_h
        + if subtitle_lines.is_empty() {
            0.0
        } else {
            4.0 + (subtitle_lines.len() as f64) * 14.5
        };

    let (w, h) = match node.shape {
        NodeShape::Circle | NodeShape::DoubleCircle => {
            let min_d = if depth == 0 { 108.0 } else { 78.0 };
            let side = (text_w + 34.0).max(content_h + 34.0).max(min_d);
            (side.ceil(), side.ceil())
        }
        NodeShape::Cloud => {
            let w = (text_w + icon_reserve + 50.0).max(132.0);
            let h = (content_h + 34.0).max(56.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Bang => {
            let w = (text_w + icon_reserve + 74.0).max(148.0);
            let h = (content_h + 44.0).max(62.0);
            (w.ceil(), h.ceil())
        }
        NodeShape::Hexagon => {
            let w = (text_w + icon_reserve + 48.0).max(126.0);
            let h = (content_h + 22.0).max(44.0);
            (w.ceil(), h.ceil())
        }
        _ => {
            let (pad_x, pad_y, min_w, min_h) = match depth {
                0 => (24.0, 16.0, 148.0, 52.0),
                1 => (18.0, 11.0, 112.0, 40.0),
                _ => (14.0, 9.0, 92.0, 34.0),
            };
            let w = (text_w + icon_reserve + pad_x * 2.0).max(min_w);
            let h = (content_h + pad_y * 2.0).max(min_h);
            (w.ceil(), h.ceil())
        }
    };

    (w, h, label_lines, subtitle_lines)
}
