//! Smart port allocation, rounded orthogonal obstacle-avoiding routing,
//! parallel channel separation, self-loops, and zero-occlusion edge label placement.

use std::collections::{HashMap, HashSet};

use rulen_ast::{
    Diagram, Direction, LayoutEdge, LayoutGroup, LayoutNode, NodeShape, Point, Rect, RoutingMode,
};

use crate::metrics::measure_edge_label;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    fn normal(self) -> (f64, f64) {
        match self {
            Self::Top => (0.0, -1.0),
            Self::Bottom => (0.0, 1.0),
            Self::Left => (-1.0, 0.0),
            Self::Right => (1.0, 0.0),
        }
    }

    fn is_vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}

/// Route all edges for a laid-out set of nodes and containers.
#[allow(clippy::too_many_arguments)]
pub fn route_edges(
    diag: &Diagram,
    nodes: &[LayoutNode],
    groups: &[LayoutGroup],
    resolved_edges: &[(usize, String, String)],
    reversed_edges: &HashSet<usize>,
    self_loop_edges: &HashSet<usize>,
    edge_waypoints: &HashMap<usize, Vec<(f64, f64)>>,
) -> Vec<LayoutEdge> {
    let node_map: HashMap<&str, &LayoutNode> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let horizontal = diag.direction.is_horizontal();

    // Global bounding box for outer back-edge corridors
    let mut g_min_x = f64::INFINITY;
    let mut g_max_x = f64::NEG_INFINITY;
    let mut g_min_y = f64::INFINITY;
    let mut g_max_y = f64::NEG_INFINITY;
    for n in nodes {
        g_min_x = g_min_x.min(n.rect.x);
        g_max_x = g_max_x.max(n.rect.right());
        g_min_y = g_min_y.min(n.rect.y);
        g_max_y = g_max_y.max(n.rect.bottom());
    }
    for g in groups {
        g_min_x = g_min_x.min(g.rect.x);
        g_max_x = g_max_x.max(g.rect.right());
        g_min_y = g_min_y.min(g.rect.y);
        g_max_y = g_max_y.max(g.rect.bottom());
    }

    // Track pair multiplicity for parallel/reciprocal edges
    let mut pair_totals: HashMap<(String, String), usize> = HashMap::new();
    for (_, u, v) in resolved_edges {
        let key = if u <= v {
            (u.clone(), v.clone())
        } else {
            (v.clone(), u.clone())
        };
        *pair_totals.entry(key).or_insert(0) += 1;
    }

    // 1. Choose exit & entry sides for every edge
    struct EdgePlan {
        eidx: usize,
        from: String,
        to: String,
        src_side: Side,
        dst_side: Side,
        is_self: bool,
        is_back: bool,
        pair_slot: usize,
        pair_count: usize,
    }

    let mut pair_seen: HashMap<(String, String), usize> = HashMap::new();
    let mut plans: Vec<EdgePlan> = Vec::with_capacity(resolved_edges.len());

    for &(eidx, ref from_id, ref to_id) in resolved_edges {
        let (Some(u), Some(v)) = (node_map.get(from_id.as_str()), node_map.get(to_id.as_str()))
        else {
            continue;
        };
        let is_self = self_loop_edges.contains(&eidx);
        let is_back = reversed_edges.contains(&eidx);
        let key = if from_id <= to_id {
            (from_id.clone(), to_id.clone())
        } else {
            (to_id.clone(), from_id.clone())
        };
        let slot = *pair_seen.entry(key.clone()).or_insert(0);
        *pair_seen.get_mut(&key).unwrap() += 1;
        let count = pair_totals[&key];

        let (src_side, dst_side) = if is_self {
            (Side::Right, Side::Top)
        } else if is_back {
            choose_back_edge_sides(u.rect, v.rect, diag.direction, g_min_x, g_max_x, g_min_y, g_max_y)
        } else {
            choose_forward_sides(u.rect, v.rect, diag.direction)
        };

        plans.push(EdgePlan {
            eidx,
            from: from_id.clone(),
            to: to_id.clone(),
            src_side,
            dst_side,
            is_self,
            is_back,
            pair_slot: slot,
            pair_count: count,
        });
    }

    // 2. Allocate sorted non-crossing ports per `(node_id, Side)`
    // Key: (node_id, Side) -> Vec<(plan_idx, is_source, sort_coord)>
    type SideBucketMap = HashMap<(String, Side), Vec<(usize, bool, f64)>>;
    let mut side_buckets: SideBucketMap = HashMap::new();
    for (pi, plan) in plans.iter().enumerate() {
        let u = node_map[plan.from.as_str()];
        let v = node_map[plan.to.as_str()];
        let src_key = if plan.src_side.is_vertical() {
            v.rect.cx() + (plan.pair_slot as f64 - 0.5) * 4.0
        } else {
            v.rect.cy() + (plan.pair_slot as f64 - 0.5) * 4.0
        };
        let dst_key = if plan.dst_side.is_vertical() {
            u.rect.cx() + (plan.pair_slot as f64 - 0.5) * 4.0
        } else {
            u.rect.cy() + (plan.pair_slot as f64 - 0.5) * 4.0
        };
        side_buckets
            .entry((plan.from.clone(), plan.src_side))
            .or_default()
            .push((pi, true, src_key));
        side_buckets
            .entry((plan.to.clone(), plan.dst_side))
            .or_default()
            .push((pi, false, dst_key));
    }

    let mut src_ports: Vec<Point> = vec![Point::default(); plans.len()];
    let mut dst_ports: Vec<Point> = vec![Point::default(); plans.len()];

    for ((nid, side), mut list) in side_buckets {
        list.sort_by(|a, b| {
            a.2.partial_cmp(&b.2)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.0.cmp(&b.0))
        });
        let node = node_map[nid.as_str()];
        let count = list.len();
        for (slot, &(pi, is_src, _)) in list.iter().enumerate() {
            let t = if count <= 1 {
                0.5
            } else {
                0.20 + 0.60 * (slot as f64 / (count - 1) as f64)
            };
            let pt = shape_port_point(node, side, t);
            if is_src {
                src_ports[pi] = pt;
            } else {
                dst_ports[pi] = pt;
            }
        }
    }

    // 3. Route orthogonal (or straight) polylines with channel separation & obstacle avoidance
    let mut h_channels: HashMap<i32, usize> = HashMap::new(); // quantized Y -> count
    let mut v_channels: HashMap<i32, usize> = HashMap::new(); // quantized X -> count
    let mut back_lane_idx = 0usize;
    let mut self_loop_count: HashMap<String, usize> = HashMap::new();

    let mut out_edges: Vec<LayoutEdge> = Vec::with_capacity(plans.len());

    for (pi, plan) in plans.iter().enumerate() {
        let orig = &diag.edges[plan.eidx];
        let u = node_map[plan.from.as_str()];
        let v = node_map[plan.to.as_str()];
        let p0 = src_ports[pi];
        let p1 = dst_ports[pi];

        let points = if plan.is_self {
            let k = *self_loop_count.entry(plan.from.clone()).or_insert(0);
            *self_loop_count.get_mut(&plan.from).unwrap() += 1;
            route_self_loop(u.rect, p0, p1, k)
        } else if diag.routing == RoutingMode::Straight {
            vec![p0, p1]
        } else if plan.is_back {
            back_lane_idx += 1;
            route_back_edge(
                u.rect,
                v.rect,
                p0,
                p1,
                plan.src_side,
                plan.dst_side,
                back_lane_idx,
                nodes,
                &plan.from,
                &plan.to,
                horizontal,
            )
        } else {
            let wps = edge_waypoints.get(&plan.eidx);
            let raw = route_orthogonal_forward(
                p0,
                p1,
                plan.src_side,
                plan.dst_side,
                wps,
                plan.pair_slot,
                plan.pair_count,
                &mut h_channels,
                &mut v_channels,
            );
            avoid_obstacles(raw, nodes, &plan.from, &plan.to)
        };

        let points = simplify_polyline(points);
        let corner_radius = match diag.routing {
            RoutingMode::Ortho => 10.0,
            RoutingMode::Spline => 16.0,
            RoutingMode::Straight => 0.0,
        };

        out_edges.push(LayoutEdge {
            id: orig.id,
            from: plan.from.clone(),
            to: plan.to.clone(),
            label: orig.label.clone(),
            label_lines: Vec::new(),
            label_rect: None,
            style: orig.style,
            start_arrow: orig.start_arrow,
            end_arrow: orig.end_arrow,
            tone: orig.tone,
            points,
            corner_radius,
            is_self_loop: plan.is_self,
            is_back_edge: plan.is_back,
        });
    }

    // 4. Zero-occlusion edge label placement
    place_edge_labels(&mut out_edges, nodes, groups);

    out_edges
}

fn choose_forward_sides(u: Rect, v: Rect, dir: Direction) -> (Side, Side) {
    let dx = v.cx() - u.cx();
    let dy = v.cy() - u.cy();
    match dir {
        Direction::Tb => {
            if v.y >= u.bottom() - 8.0 {
                (Side::Bottom, Side::Top)
            } else if u.y >= v.bottom() - 8.0 {
                (Side::Top, Side::Bottom)
            } else if dx >= 0.0 {
                (Side::Right, Side::Left)
            } else {
                (Side::Left, Side::Right)
            }
        }
        Direction::Bt => {
            if u.y >= v.bottom() - 8.0 {
                (Side::Top, Side::Bottom)
            } else if v.y >= u.bottom() - 8.0 {
                (Side::Bottom, Side::Top)
            } else if dx >= 0.0 {
                (Side::Right, Side::Left)
            } else {
                (Side::Left, Side::Right)
            }
        }
        Direction::Lr => {
            if v.x >= u.right() - 8.0 {
                (Side::Right, Side::Left)
            } else if u.x >= v.right() - 8.0 {
                (Side::Left, Side::Right)
            } else if dy >= 0.0 {
                (Side::Bottom, Side::Top)
            } else {
                (Side::Top, Side::Bottom)
            }
        }
        Direction::Rl => {
            if u.x >= v.right() - 8.0 {
                (Side::Left, Side::Right)
            } else if v.x >= u.right() - 8.0 {
                (Side::Right, Side::Left)
            } else if dy >= 0.0 {
                (Side::Bottom, Side::Top)
            } else {
                (Side::Top, Side::Bottom)
            }
        }
    }
}

fn choose_back_edge_sides(
    u: Rect,
    v: Rect,
    dir: Direction,
    g_min_x: f64,
    g_max_x: f64,
    g_min_y: f64,
    g_max_y: f64,
) -> (Side, Side) {
    if dir.is_horizontal() {
        let mid_y = 0.5 * (u.cy() + v.cy());
        let dist_top = (mid_y - g_min_y).abs();
        let dist_bot = (g_max_y - mid_y).abs();
        if dist_bot <= dist_top {
            (Side::Bottom, Side::Bottom)
        } else {
            (Side::Top, Side::Top)
        }
    } else {
        let mid_x = 0.5 * (u.cx() + v.cx());
        let dist_left = (mid_x - g_min_x).abs();
        let dist_right = (g_max_x - mid_x).abs();
        if dist_right <= dist_left {
            (Side::Right, Side::Right)
        } else {
            (Side::Left, Side::Left)
        }
    }
}

/// Exact perimeter attachment point on any node shape so arrowheads kiss the shape edge cleanly.
pub fn shape_port_point(node: &LayoutNode, side: Side, t: f64) -> Point {
    let r = node.rect;
    let t = t.clamp(0.15, 0.85);
    match node.shape {
        NodeShape::Diamond => {
            // Keep diamond ports near vertices so arrows connect crisply at diamond tips
            match side {
                Side::Top => Point::new(r.cx(), r.y),
                Side::Bottom => Point::new(r.cx(), r.bottom()),
                Side::Left => Point::new(r.x, r.cy()),
                Side::Right => Point::new(r.right(), r.cy()),
            }
        }
        NodeShape::Circle | NodeShape::DoubleCircle | NodeShape::Initial | NodeShape::Final => {
            let rad = r.w.min(r.h) * 0.5;
            let spread = (t - 0.5) * 0.9; // radians offset
            let base_angle = match side {
                Side::Right => 0.0,
                Side::Bottom => std::f64::consts::FRAC_PI_2,
                Side::Left => std::f64::consts::PI,
                Side::Top => -std::f64::consts::FRAC_PI_2,
            };
            let a = base_angle + spread;
            Point::new(r.cx() + rad * a.cos(), r.cy() + rad * a.sin())
        }
        NodeShape::Hexagon => {
            let dx = 16.0_f64.min(r.w * 0.16);
            match side {
                Side::Top => Point::new(r.x + dx + (r.w - 2.0 * dx) * t, r.y),
                Side::Bottom => Point::new(r.x + dx + (r.w - 2.0 * dx) * t, r.bottom()),
                Side::Left => Point::new(r.x, r.cy()),
                Side::Right => Point::new(r.right(), r.cy()),
            }
        }
        _ => match side {
            Side::Top => Point::new(r.x + r.w * t, r.y),
            Side::Bottom => Point::new(r.x + r.w * t, r.bottom()),
            Side::Left => Point::new(r.x, r.y + r.h * t),
            Side::Right => Point::new(r.right(), r.y + r.h * t),
        },
    }
}

fn route_self_loop(rect: Rect, p0: Point, p1: Point, idx: usize) -> Vec<Point> {
    let out = 28.0 + (idx as f64) * 16.0;
    let top_y = rect.y - out;
    let right_x = rect.right() + out;
    vec![
        p0,
        Point::new(right_x, p0.y),
        Point::new(right_x, top_y),
        Point::new(p1.x, top_y),
        p1,
    ]
}

#[allow(clippy::too_many_arguments)]
fn route_back_edge(
    u: Rect,
    v: Rect,
    p0: Point,
    p1: Point,
    src_side: Side,
    dst_side: Side,
    lane_idx: usize,
    nodes: &[LayoutNode],
    from_id: &str,
    to_id: &str,
    horizontal: bool,
) -> Vec<Point> {
    let lane_pad = 24.0 + (lane_idx as f64) * 14.0;
    if !horizontal {
        let go_right = src_side == Side::Right && dst_side == Side::Right;
        let lo_y = u.y.min(v.y) - 10.0;
        let hi_y = u.bottom().max(v.bottom()) + 10.0;
        let mut bound_x = if go_right {
            u.right().max(v.right())
        } else {
            u.x.min(v.x)
        };
        for n in nodes {
            if n.id == from_id || n.id == to_id {
                continue;
            }
            if n.rect.bottom() >= lo_y && n.rect.y <= hi_y {
                if go_right {
                    bound_x = bound_x.max(n.rect.right());
                } else {
                    bound_x = bound_x.min(n.rect.x);
                }
            }
        }
        let lane_x = if go_right {
            bound_x + lane_pad
        } else {
            bound_x - lane_pad
        };
        vec![p0, Point::new(lane_x, p0.y), Point::new(lane_x, p1.y), p1]
    } else {
        let go_bottom = src_side == Side::Bottom && dst_side == Side::Bottom;
        let lo_x = u.x.min(v.x) - 10.0;
        let hi_x = u.right().max(v.right()) + 10.0;
        let mut bound_y = if go_bottom {
            u.bottom().max(v.bottom())
        } else {
            u.y.min(v.y)
        };
        for n in nodes {
            if n.id == from_id || n.id == to_id {
                continue;
            }
            if n.rect.right() >= lo_x && n.rect.x <= hi_x {
                if go_bottom {
                    bound_y = bound_y.max(n.rect.bottom());
                } else {
                    bound_y = bound_y.min(n.rect.y);
                }
            }
        }
        let lane_y = if go_bottom {
            bound_y + lane_pad
        } else {
            bound_y - lane_pad
        };
        vec![p0, Point::new(p0.x, lane_y), Point::new(p1.x, lane_y), p1]
    }
}

#[allow(clippy::too_many_arguments)]
fn route_orthogonal_forward(
    p0: Point,
    p1: Point,
    src_side: Side,
    dst_side: Side,
    waypoints: Option<&Vec<(f64, f64)>>,
    pair_slot: usize,
    pair_count: usize,
    h_channels: &mut HashMap<i32, usize>,
    v_channels: &mut HashMap<i32, usize>,
) -> Vec<Point> {
    let pair_bias = if pair_count > 1 {
        (pair_slot as f64 - (pair_count - 1) as f64 * 0.5) * 14.0
    } else {
        0.0
    };

    // Direct aligned straight line when cleanly opposing and nearly aligned
    if src_side.is_vertical() && dst_side.is_vertical() && (p0.x - p1.x).abs() < 2.0 && pair_count == 1
    {
        return vec![p0, Point::new(p0.x, p1.y)];
    }
    if !src_side.is_vertical() && !dst_side.is_vertical() && (p0.y - p1.y).abs() < 2.0 && pair_count == 1
    {
        return vec![p0, Point::new(p1.x, p0.y)];
    }

    // If multi-rank dummy waypoints exist, route smoothly through the first & last channel
    if let Some(wps) = waypoints
        && !wps.is_empty()
    {
        if src_side.is_vertical() && dst_side.is_vertical() {
            let lead_y1 = p0.y + src_side.normal().1 * 18.0;
            let lead_y2 = p1.y + dst_side.normal().1 * 18.0;
            let mid_x = wps[0].0 + pair_bias;
            return vec![
                p0,
                Point::new(p0.x, lead_y1),
                Point::new(mid_x, lead_y1),
                Point::new(mid_x, lead_y2),
                Point::new(p1.x, lead_y2),
                p1,
            ];
        } else if !src_side.is_vertical() && !dst_side.is_vertical() {
            let lead_x1 = p0.x + src_side.normal().0 * 18.0;
            let lead_x2 = p1.x + dst_side.normal().0 * 18.0;
            let mid_y = wps[0].1 + pair_bias;
            return vec![
                p0,
                Point::new(lead_x1, p0.y),
                Point::new(lead_x1, mid_y),
                Point::new(lead_x2, mid_y),
                Point::new(lead_x2, p1.y),
                p1,
            ];
        }
    }

    if src_side.is_vertical() && dst_side.is_vertical() {
        let raw_mid_y = 0.5 * (p0.y + p1.y) + pair_bias;
        let bucket = (raw_mid_y / 14.0).round() as i32;
        let slot = *h_channels.entry(bucket).or_insert(0);
        *h_channels.get_mut(&bucket).unwrap() += 1;
        let nudge = alternating_offset(slot) * 10.0;
        let lo = p0.y.min(p1.y) + 14.0;
        let hi = p0.y.max(p1.y) - 14.0;
        let mid_y = if lo < hi {
            (raw_mid_y + nudge).clamp(lo, hi)
        } else {
            raw_mid_y
        };
        vec![p0, Point::new(p0.x, mid_y), Point::new(p1.x, mid_y), p1]
    } else if !src_side.is_vertical() && !dst_side.is_vertical() {
        let raw_mid_x = 0.5 * (p0.x + p1.x) + pair_bias;
        let bucket = (raw_mid_x / 14.0).round() as i32;
        let slot = *v_channels.entry(bucket).or_insert(0);
        *v_channels.get_mut(&bucket).unwrap() += 1;
        let nudge = alternating_offset(slot) * 10.0;
        let lo = p0.x.min(p1.x) + 14.0;
        let hi = p0.x.max(p1.x) - 14.0;
        let mid_x = if lo < hi {
            (raw_mid_x + nudge).clamp(lo, hi)
        } else {
            raw_mid_x
        };
        vec![p0, Point::new(mid_x, p0.y), Point::new(mid_x, p1.y), p1]
    } else {
        // L-shape perpendicular connection (vertical exit -> horizontal entry or vice versa)
        if src_side.is_vertical() {
            vec![p0, Point::new(p0.x, p1.y), p1]
        } else {
            vec![p0, Point::new(p1.x, p0.y), p1]
        }
    }
}

fn alternating_offset(slot: usize) -> f64 {
    if slot == 0 {
        0.0
    } else {
        let k = slot.div_ceil(2) as f64;
        if slot % 2 == 1 { k } else { -k }
    }
}

/// Detect any interior orthogonal segment slicing through a non-endpoint node body
/// and detour around the nearest unobstructed side with generous clearance.
fn avoid_obstacles(
    mut pts: Vec<Point>,
    nodes: &[LayoutNode],
    from_id: &str,
    to_id: &str,
) -> Vec<Point> {
    let pad = 10.0;
    let obstacles: Vec<Rect> = nodes
        .iter()
        .filter(|n| n.id != from_id && n.id != to_id)
        .map(|n| n.rect.expand(pad))
        .collect();

    if obstacles.is_empty() {
        return pts;
    }

    for _pass in 0..4 {
        let mut modified = false;
        let mut next = Vec::with_capacity(pts.len() + 4);
        next.push(pts[0]);

        for i in 0..pts.len().saturating_sub(1) {
            let a = pts[i];
            let b = pts[i + 1];
            let is_vert = (a.x - b.x).abs() < 0.5;
            let is_horiz = (a.y - b.y).abs() < 0.5;

            if is_vert {
                let x = a.x;
                let y_lo = a.y.min(b.y);
                let y_hi = a.y.max(b.y);
                if let Some(hit) = obstacles
                    .iter()
                    .find(|o| x > o.x && x < o.right() && y_hi > o.y && y_lo < o.bottom())
                {
                    let go_left = (x - hit.x) <= (hit.right() - x);
                    let detour_x = if go_left { hit.x - 10.0 } else { hit.right() + 10.0 };
                    let (enter_y, exit_y) = if a.y < b.y {
                        (hit.y.max(a.y + 4.0), hit.bottom().min(b.y - 4.0))
                    } else {
                        (hit.bottom().min(a.y - 4.0), hit.y.max(b.y + 4.0))
                    };
                    if (enter_y - a.y).abs() > 2.0 && (b.y - exit_y).abs() > 2.0 {
                        next.push(Point::new(x, enter_y));
                        next.push(Point::new(detour_x, enter_y));
                        next.push(Point::new(detour_x, exit_y));
                        next.push(Point::new(x, exit_y));
                        modified = true;
                    }
                }
            } else if is_horiz {
                let y = a.y;
                let x_lo = a.x.min(b.x);
                let x_hi = a.x.max(b.x);
                if let Some(hit) = obstacles
                    .iter()
                    .find(|o| y > o.y && y < o.bottom() && x_hi > o.x && x_lo < o.right())
                {
                    let go_top = (y - hit.y) <= (hit.bottom() - y);
                    let detour_y = if go_top { hit.y - 10.0 } else { hit.bottom() + 10.0 };
                    let (enter_x, exit_x) = if a.x < b.x {
                        (hit.x.max(a.x + 4.0), hit.right().min(b.x - 4.0))
                    } else {
                        (hit.right().min(a.x - 4.0), hit.x.max(b.x + 4.0))
                    };
                    if (enter_x - a.x).abs() > 2.0 && (b.x - exit_x).abs() > 2.0 {
                        next.push(Point::new(enter_x, y));
                        next.push(Point::new(enter_x, detour_y));
                        next.push(Point::new(exit_x, detour_y));
                        next.push(Point::new(exit_x, y));
                        modified = true;
                    }
                }
            }
            next.push(b);
        }

        pts = simplify_polyline(next);
        if !modified {
            break;
        }
    }

    pts
}

pub fn simplify_polyline(pts: Vec<Point>) -> Vec<Point> {
    if pts.len() <= 2 {
        return pts;
    }
    let mut dedup: Vec<Point> = Vec::with_capacity(pts.len());
    for p in pts {
        if let Some(&last) = dedup.last()
            && last.dist(p) < 0.5
        {
            continue;
        }
        dedup.push(p);
    }
    if dedup.len() <= 2 {
        return dedup;
    }
    let mut out: Vec<Point> = Vec::with_capacity(dedup.len());
    out.push(dedup[0]);
    for i in 1..dedup.len() - 1 {
        let a = *out.last().unwrap();
        let b = dedup[i];
        let c = dedup[i + 1];
        let collinear_x = (a.x - b.x).abs() < 0.5 && (b.x - c.x).abs() < 0.5;
        let collinear_y = (a.y - b.y).abs() < 0.5 && (b.y - c.y).abs() < 0.5;
        if !(collinear_x || collinear_y) {
            out.push(b);
        }
    }
    out.push(*dedup.last().unwrap());
    out
}

/// Zero-occlusion edge label placement against nodes, container headers, arrowheads, and sibling labels.
pub fn place_edge_labels(
    edges: &mut [LayoutEdge],
    nodes: &[LayoutNode],
    groups: &[LayoutGroup],
) {
    let node_boxes: Vec<Rect> = nodes.iter().map(|n| n.rect.expand(6.0)).collect();
    let header_boxes: Vec<Rect> = groups.iter().map(|g| g.header_rect.expand(5.0)).collect();
    let endpoint_boxes: Vec<Rect> = edges
        .iter()
        .flat_map(|e| {
            let mut v = Vec::new();
            if let Some(&p) = e.points.first() {
                v.push(Rect::new(p.x - 10.0, p.y - 10.0, 20.0, 20.0));
            }
            if let Some(&p) = e.points.last() {
                v.push(Rect::new(p.x - 12.0, p.y - 12.0, 24.0, 24.0));
            }
            v
        })
        .collect();

    let mut placed_labels: Vec<Rect> = Vec::new();

    for edge in edges.iter_mut() {
        let Some(ref raw_label) = edge.label else {
            continue;
        };
        if raw_label.trim().is_empty() || edge.points.len() < 2 {
            continue;
        }
        let (lw, lh, lines) = measure_edge_label(raw_label);
        edge.label_lines = lines;

        // Gather segments sorted by length descending (prefer placing on the longest clear trunk!)
        let mut segs: Vec<(usize, Point, Point, f64)> = (0..edge.points.len() - 1)
            .map(|i| {
                let a = edge.points[i];
                let b = edge.points[i + 1];
                (i, a, b, a.dist(b))
            })
            .collect();
        segs.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

        let mut candidates: Vec<(Rect, f64)> = Vec::new();
        for &(seg_rank, a, b, len) in segs.iter().take(3) {
            if len < 4.0 {
                continue;
            }
            let is_horiz = (a.y - b.y).abs() < (a.x - b.x).abs();
            let base_bias = if seg_rank == 0 { 0.0 } else { 6.0 };
            for &frac in &[0.5, 0.36, 0.64, 0.25, 0.75] {
                let cx = a.x + (b.x - a.x) * frac;
                let cy = a.y + (b.y - a.y) * frac;
                let frac_pen = (frac - 0.5).abs() * 14.0;
                // Directly centered on segment + perpendicular offsets
                let offsets: &[f64] = &[0.0, -14.0, 14.0, -26.0, 26.0, -40.0, 40.0];
                for &off in offsets {
                    let (rx, ry) = if is_horiz {
                        (cx - lw * 0.5, cy - lh * 0.5 + off)
                    } else {
                        (cx - lw * 0.5 + off, cy - lh * 0.5)
                    };
                    let cand = Rect::new(rx, ry, lw, lh);
                    let dist_pen = base_bias + frac_pen + off.abs() * 0.35;
                    candidates.push((cand, dist_pen));
                }
            }
        }

        let mut best_rect = candidates
            .first()
            .map(|c| c.0)
            .unwrap_or_else(|| Rect::new(edge.points[0].x, edge.points[0].y, lw, lh));
        let mut best_cost = f64::INFINITY;

        for (cand, dist_pen) in candidates {
            let mut cost = dist_pen;
            for nb in &node_boxes {
                let area = cand.overlap_area(*nb);
                if area > 0.0 {
                    cost += 10_000.0 + area * 10.0;
                }
            }
            for hb in &header_boxes {
                let area = cand.overlap_area(*hb);
                if area > 0.0 {
                    cost += 8_000.0 + area * 10.0;
                }
            }
            for pl in &placed_labels {
                let area = cand.expand(3.0).overlap_area(*pl);
                if area > 0.0 {
                    cost += 6_000.0 + area * 10.0;
                }
            }
            for ep in &endpoint_boxes {
                if cand.intersects(*ep) {
                    cost += 1_500.0;
                }
            }
            if cost < best_cost {
                best_cost = cost;
                best_rect = cand;
            }
        }

        // If still colliding in an ultra-dense graph, spiral search outward for a completely clear slot
        if best_cost >= 5_000.0 {
            let orig_cx = best_rect.cx();
            let orig_cy = best_rect.cy();
            'spiral: for radius in [22.0, 38.0, 56.0, 76.0, 96.0] {
                for step in 0..12 {
                    let ang = (step as f64) * std::f64::consts::TAU / 12.0;
                    let cand = Rect::new(
                        orig_cx + radius * ang.cos() - lw * 0.5,
                        orig_cy + radius * ang.sin() - lh * 0.5,
                        lw,
                        lh,
                    );
                    let clear_nodes = !node_boxes.iter().any(|b| cand.intersects(*b));
                    let clear_headers = !header_boxes.iter().any(|b| cand.intersects(*b));
                    let clear_labels = !placed_labels.iter().any(|b| cand.expand(3.0).intersects(*b));
                    if clear_nodes && clear_headers && clear_labels {
                        best_rect = cand;
                        break 'spiral;
                    }
                }
            }
        }

        placed_labels.push(best_rect);
        edge.label_rect = Some(best_rect);
    }
}
