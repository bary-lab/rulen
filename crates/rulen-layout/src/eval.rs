//! Quantitative layout quality evaluator (`eval`) and multi-seed `--autofix` optimizer.

use rulen_ast::{Diagram, LayoutEdge, LayoutEval, LayoutScene, Point, Rect};

use crate::layout;

/// Evaluate geometric & visual layout quality on a 0..100 scale.
pub fn evaluate_scene(scene: &LayoutScene) -> LayoutEval {
    // 1. Node-node overlaps
    let mut node_overlaps = 0usize;
    for i in 0..scene.nodes.len() {
        for j in (i + 1)..scene.nodes.len() {
            if scene.nodes[i].rect.intersects(scene.nodes[j].rect) {
                node_overlaps += 1;
            }
        }
    }

    // 2. Edge-edge geometric segment crossings (excluding shared endpoints)
    let edge_polylines: Vec<Vec<Point>> = scene.edges.iter().map(edge_eval_points).collect();
    let edge_bboxes: Vec<(f64, f64, f64, f64)> = edge_polylines
        .iter()
        .map(|pts| {
            let mut min_x = f64::INFINITY;
            let mut min_y = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut max_y = f64::NEG_INFINITY;
            for p in pts {
                min_x = min_x.min(p.x);
                min_y = min_y.min(p.y);
                max_x = max_x.max(p.x);
                max_y = max_y.max(p.y);
            }
            (min_x, min_y, max_x, max_y)
        })
        .collect();
    let mut edge_crossings = 0usize;
    for i in 0..scene.edges.len() {
        let (ix0, iy0, ix1, iy1) = edge_bboxes[i];
        let pi = &edge_polylines[i];
        for j in (i + 1)..scene.edges.len() {
            let (jx0, jy0, jx1, jy1) = edge_bboxes[j];
            if ix1 < jx0 - 0.1 || jx1 < ix0 - 0.1 || iy1 < jy0 - 0.1 || jy1 < iy0 - 0.1 {
                continue;
            }
            let pj = &edge_polylines[j];
            for si in 0..pi.len().saturating_sub(1) {
                let a = pi[si];
                let b = pi[si + 1];
                for sj in 0..pj.len().saturating_sub(1) {
                    let c = pj[sj];
                    let d = pj[sj + 1];
                    if segments_properly_cross(a, b, c, d) {
                        edge_crossings += 1;
                    }
                }
            }
        }
    }

    // 3. Edge segments slicing through non-endpoint node bodies (strict 0-inset border check!)
    let mut edge_node_crossings = 0usize;
    for (ei, e) in scene.edges.iter().enumerate() {
        let pts = &edge_polylines[ei];
        for s in 0..pts.len().saturating_sub(1) {
            let a = pts[s];
            let b = pts[s + 1];
            for n in &scene.nodes {
                if n.id == e.from || n.id == e.to {
                    continue;
                }
                if segment_intersects_rect(a, b, n.rect) {
                    edge_node_crossings += 1;
                }
            }
        }
    }

    // 4. Label overlaps (label vs node, label vs group header, label vs label)
    let mut label_overlaps = 0usize;
    let label_rects: Vec<Rect> = scene.edges.iter().filter_map(|e| e.label_rect).collect();
    for (idx, &lr) in label_rects.iter().enumerate() {
        for n in &scene.nodes {
            if lr.intersects(n.rect) {
                label_overlaps += 1;
            }
        }
        for g in &scene.groups {
            if lr.intersects(g.header_rect) {
                label_overlaps += 1;
            }
        }
        for &other in &label_rects[idx + 1..] {
            if lr.intersects(other) {
                label_overlaps += 1;
            }
        }
    }
    if let Some(ref q) = scene.quadrant {
        for i in 0..q.points.len() {
            for j in (i + 1)..q.points.len() {
                if q.points[i].label_rect.intersects(q.points[j].label_rect) {
                    label_overlaps += 1;
                }
            }
        }
    }

    // 5. Total edge length and bend count
    let mut total_edge_length = 0.0_f64;
    let mut bend_count = 0usize;
    for (ei, e) in scene.edges.iter().enumerate() {
        let pts = &edge_polylines[ei];
        for s in 0..pts.len().saturating_sub(1) {
            total_edge_length += pts[s].dist(pts[s + 1]);
        }
        if !e.is_bezier && e.points.len() > 2 {
            bend_count += e.points.len() - 2;
        }
    }
    let avg_edge_length = if scene.edges.is_empty() {
        0.0
    } else {
        total_edge_length / (scene.edges.len() as f64)
    };

    // 6. Canvas aspect ratio quality (ideal around 1.1..2.1; penalize extreme ribbon shapes)
    let aspect_ratio = if scene.height > 1.0 {
        scene.width / scene.height
    } else {
        1.0
    };
    let aspect_pen = if aspect_ratio > 2.8 {
        ((aspect_ratio - 2.8) * 3.5).min(12.0)
    } else if aspect_ratio < 0.45 {
        ((0.45 - aspect_ratio) * 18.0).min(12.0)
    } else {
        0.0
    };

    // Composite 0..100 quality score
    let mut score = 100.0;
    score -= (node_overlaps as f64) * 20.0;
    score -= (edge_node_crossings as f64) * 10.0;
    score -= (label_overlaps as f64) * 8.0;
    score -= (edge_crossings as f64) * 4.5;
    let avg_bends = if scene.edges.is_empty() {
        0.0
    } else {
        bend_count as f64 / scene.edges.len() as f64
    };
    if avg_bends > 2.5 {
        score -= ((avg_bends - 2.5) * 2.2).min(8.0);
    }
    if avg_edge_length > 260.0 {
        score -= (((avg_edge_length - 260.0) / 100.0) * 1.8).min(8.0);
    }
    score -= aspect_pen;
    let score = score.clamp(0.0, 100.0);

    let mut notes = Vec::new();
    if node_overlaps > 0 {
        notes.push(format!("{node_overlaps} node overlap(s) detected"));
    }
    if edge_node_crossings > 0 {
        notes.push(format!("{edge_node_crossings} edge segment(s) pass through a node"));
    }
    if label_overlaps > 0 {
        notes.push(format!("{label_overlaps} edge label overlap(s) detected"));
    }
    if edge_crossings > 0 {
        notes.push(format!("{edge_crossings} edge crossing(s)"));
    }
    if notes.is_empty() {
        notes.push("Clean layout: zero overlaps, zero edge-node collisions, zero crossings".to_string());
    }

    LayoutEval {
        score: (score * 10.0).round() / 10.0,
        edge_crossings,
        node_overlaps,
        label_overlaps,
        edge_node_crossings,
        bend_count,
        total_edge_length: total_edge_length.round(),
        avg_edge_length: avg_edge_length.round(),
        width: scene.width,
        height: scene.height,
        aspect_ratio: (aspect_ratio * 100.0).round() / 100.0,
        seed: scene.seed_used,
        notes,
    }
}

/// Multi-seed automatic layout optimizer (`eval --autofix`).
/// Evaluates `seeds` candidate layouts and returns `(best_scene, best_eval, baseline_eval)`.
pub fn layout_autofix(diagram: &Diagram, seeds: u64) -> (LayoutScene, LayoutEval, LayoutEval) {
    let count = seeds.max(1);
    let baseline_scene = layout(diagram, 0);
    let baseline_eval = evaluate_scene(&baseline_scene);

    let mut best_scene = baseline_scene;
    let mut best_eval = baseline_eval.clone();

    // Short-circuit if baseline is already near-perfect (zero overlaps, zero crossings)
    if best_eval.node_overlaps == 0
        && best_eval.label_overlaps == 0
        && best_eval.edge_node_crossings == 0
        && best_eval.edge_crossings == 0
        && best_eval.score >= 98.5
    {
        return (best_scene, best_eval, baseline_eval);
    }

    for seed in 1..count {
        let cand_scene = layout(diagram, seed);
        let cand_eval = evaluate_scene(&cand_scene);
        if is_better(&cand_eval, &best_eval) {
            best_scene = cand_scene;
            best_eval = cand_eval;
        }
    }

    (best_scene, best_eval, baseline_eval)
}

fn is_better(a: &LayoutEval, b: &LayoutEval) -> bool {
    if (a.score - b.score).abs() > 0.05 {
        return a.score > b.score;
    }
    if a.edge_crossings != b.edge_crossings {
        return a.edge_crossings < b.edge_crossings;
    }
    if a.edge_node_crossings != b.edge_node_crossings {
        return a.edge_node_crossings < b.edge_node_crossings;
    }
    a.total_edge_length < b.total_edge_length
}

fn segments_properly_cross(a: Point, b: Point, c: Point, d: Point) -> bool {
    // Ignore segments sharing an endpoint
    let eps = 1.5;
    if a.dist(c) < eps || a.dist(d) < eps || b.dist(c) < eps || b.dist(d) < eps {
        return false;
    }
    // Quick AABB reject
    if a.x.max(b.x) < c.x.min(d.x) - 0.1
        || c.x.max(d.x) < a.x.min(b.x) - 0.1
        || a.y.max(b.y) < c.y.min(d.y) - 0.1
        || c.y.max(d.y) < a.y.min(b.y) - 0.1
    {
        return false;
    }
    let o1 = cross(a, b, c);
    let o2 = cross(a, b, d);
    let o3 = cross(c, d, a);
    let o4 = cross(c, d, b);
    (o1 * o2 < -1e-6) && (o3 * o4 < -1e-6)
}

fn cross(a: Point, b: Point, c: Point) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

fn segment_intersects_rect(a: Point, b: Point, r: Rect) -> bool {
    if r.w <= 0.0 || r.h <= 0.0 {
        return false;
    }
    if a.x.max(b.x) <= r.x || a.x.min(b.x) >= r.right() || a.y.max(b.y) <= r.y || a.y.min(b.y) >= r.bottom() {
        return false;
    }
    if r.contains_point(a) || r.contains_point(b) {
        return true;
    }
    // Orthogonal fast path + general Liang-Barsky clip
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let mut t0 = 0.0_f64;
    let mut t1 = 1.0_f64;
    for &(p, q) in &[
        (-dx, a.x - r.x),
        (dx, r.right() - a.x),
        (-dy, a.y - r.y),
        (dy, r.bottom() - a.y),
    ] {
        if p.abs() < 1e-9 {
            if q < 0.0 {
                return false;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                if t > t1 {
                    return false;
                }
                if t > t0 {
                    t0 = t;
                }
            } else {
                if t < t0 {
                    return false;
                }
                if t < t1 {
                    t1 = t;
                }
            }
        }
    }
    t0 < t1
}

fn edge_eval_points(e: &LayoutEdge) -> Vec<Point> {
    if e.is_bezier && e.points.len() == 4 {
        let (p0, c1, c2, p3) = (e.points[0], e.points[1], e.points[2], e.points[3]);
        const STEPS: usize = 12;
        let mut pts = Vec::with_capacity(STEPS + 1);
        for i in 0..=STEPS {
            let t = i as f64 / STEPS as f64;
            let u = 1.0 - t;
            let x = u * u * u * p0.x
                + 3.0 * u * u * t * c1.x
                + 3.0 * u * t * t * c2.x
                + t * t * t * p3.x;
            let y = u * u * u * p0.y
                + 3.0 * u * u * t * c1.y
                + 3.0 * u * t * t * c2.y
                + t * t * t * p3.y;
            pts.push(Point::new(x, y));
        }
        pts
    } else {
        e.points.clone()
    }
}
