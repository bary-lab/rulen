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
        // For concentric rainbow back-edges (same side Top/Top or Bottom/Bottom going right-to-left),
        // reverse target port ordering by span so shorter arcs nest strictly inside longer arcs (ZERO crossings!)
        let is_rainbow_horiz = plan.is_back
            && plan.src_side == plan.dst_side
            && plan.src_side.is_vertical();
        let is_rainbow_vert = plan.is_back
            && plan.src_side == plan.dst_side
            && !plan.src_side.is_vertical();

        let src_key = if is_rainbow_horiz {
            // Farther target gets outer port
            if u.rect.cx() > v.rect.cx() {
                v.rect.cx()
            } else {
                -v.rect.cx()
            }
        } else if is_rainbow_vert {
            if u.rect.cy() > v.rect.cy() {
                v.rect.cy()
            } else {
                -v.rect.cy()
            }
        } else if plan.src_side.is_vertical() {
            v.rect.cx() + (plan.pair_slot as f64 - 0.5) * 4.0
        } else {
            v.rect.cy() + (plan.pair_slot as f64 - 0.5) * 4.0
        };

        let dst_key = if is_rainbow_horiz {
            // Shorter span (smaller u.cx when u > v) gets RIGHTMOST (inner) port -> larger sort key!
            if u.rect.cx() > v.rect.cx() {
                -u.rect.cx()
            } else {
                u.rect.cx()
            }
        } else if is_rainbow_vert {
            if u.rect.cy() > v.rect.cy() {
                -u.rect.cy()
            } else {
                u.rect.cy()
            }
        } else if plan.dst_side.is_vertical() {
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

    // 3. Pre-rank back-edges by span ascending per outer side so shorter arcs nest strictly inside longer arcs!
    let mut back_lane_rank: HashMap<usize, usize> = HashMap::new();
    {
        let mut by_side: HashMap<Side, Vec<(usize, f64)>> = HashMap::new();
        for (pi, plan) in plans.iter().enumerate() {
            if plan.is_back {
                let u = node_map[plan.from.as_str()];
                let v = node_map[plan.to.as_str()];
                let span = if horizontal {
                    (u.rect.cx() - v.rect.cx()).abs()
                } else {
                    (u.rect.cy() - v.rect.cy()).abs()
                };
                by_side.entry(plan.src_side).or_default().push((pi, span));
            }
        }
        for (_, mut list) in by_side {
            list.sort_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.0.cmp(&b.0))
            });
            for (rank, &(pi, _)) in list.iter().enumerate() {
                back_lane_rank.insert(pi, rank + 1);
            }
        }
    }

    // Route orthogonal (or straight) polylines with channel separation & obstacle avoidance
    let mut h_channels: HashMap<i32, usize> = HashMap::new(); // quantized Y -> count
    let mut v_channels: HashMap<i32, usize> = HashMap::new(); // quantized X -> count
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
            let lane = back_lane_rank.get(&pi).copied().unwrap_or(1);
            route_back_edge(
                u.rect,
                v.rect,
                p0,
                p1,
                plan.src_side,
                plan.dst_side,
                lane,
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
                nodes,
                &plan.from,
                &plan.to,
                pi,
                &mut h_channels,
                &mut v_channels,
            );
            avoid_obstacles(raw, nodes, &plan.from, &plan.to, pi)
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
        NodeShape::Queue => {
            let sk = 14.0;
            match side {
                Side::Top => Point::new(r.x + sk + (r.w - sk) * t, r.y),
                Side::Bottom => Point::new(r.x + (r.w - sk) * t, r.bottom()),
                Side::Left => Point::new(r.x + sk * (1.0 - t), r.y + r.h * t),
                Side::Right => Point::new(r.right() - sk * t, r.y + r.h * t),
            }
        }
        NodeShape::Cylinder => {
            let ry = 10.0_f64.min(r.h * 0.16);
            let u = (2.0 * t - 1.0).clamp(-0.92, 0.92);
            let arc = (1.0 - u * u).sqrt();
            match side {
                Side::Top => Point::new(r.x + r.w * t, r.y + ry * (1.0 - arc)),
                Side::Bottom => Point::new(r.x + r.w * t, r.bottom() - ry * (1.0 - arc)),
                Side::Left => Point::new(r.x, r.y + ry + (r.h - 2.0 * ry) * t),
                Side::Right => Point::new(r.right(), r.y + ry + (r.h - 2.0 * ry) * t),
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
    nodes: &[LayoutNode],
    from_id: &str,
    to_id: &str,
    edge_ord: usize,
    h_channels: &mut HashMap<i32, usize>,
    v_channels: &mut HashMap<i32, usize>,
) -> Vec<Point> {
    let pair_bias = if pair_count > 1 {
        (pair_slot as f64 - (pair_count - 1) as f64 * 0.5) * 14.0
    } else {
        0.0
    };

    // Check whether intermediate non-endpoint nodes exist in the span between p0 and p1!
    let margin = 6.0;
    let obstacles: Vec<Rect> = nodes
        .iter()
        .filter(|n| n.id != from_id && n.id != to_id)
        .map(|n| n.rect)
        .collect();

    // Clean corridor-bus routing when vertical edge spans across intermediate rows/tiers!
    if src_side.is_vertical() && dst_side.is_vertical() {
        let y_lo = p0.y.min(p1.y) + 6.0;
        let y_hi = p0.y.max(p1.y) - 6.0;
        let between_obs: Vec<&Rect> = obstacles
            .iter()
            .filter(|o| o.bottom() > y_lo && o.y < y_hi)
            .collect();

        if !between_obs.is_empty() {
            // If the simple 3-segment vertical-horizontal-vertical path is already clear of all obstacles, prefer it!
            let simple_mid_y = 0.5 * (p0.y + p1.y) + pair_bias;
            let simple_pts = if (p0.x - p1.x).abs() < 2.0 && pair_count == 1 {
                vec![p0, Point::new(p0.x, p1.y)]
            } else {
                vec![p0, Point::new(p0.x, simple_mid_y), Point::new(p1.x, simple_mid_y), p1]
            };
            if polyline_is_clear(&simple_pts, &between_obs, margin) {
                return simple_pts;
            }

            // Pick a guaranteed-clear vertical corridor X spanning ALL intermediate tiers!
            let blocked_x = merge_intervals(
                between_obs
                    .iter()
                    .map(|o| (o.x - margin, o.right() + margin))
                    .collect(),
            );
            let target_x = if let Some(wps) = waypoints
                && !wps.is_empty()
            {
                wps[0].0 + pair_bias
            } else {
                0.5 * (p0.x + p1.x) + pair_bias
            };
            let lane_jit = if p1.x >= p0.x { 4.5 } else { -4.5 }
                + alternating_offset(edge_ord % 3) * 2.0;
            let corridor_x = pick_clear_corridor(target_x, &blocked_x, lane_jit);

            // Place exit horizontal rail right below source tier and entry rail right above target tier,
            // ordering rails monotonically by horizontal travel direction to avoid double-crossings!
            let top_obs_y = between_obs.iter().map(|o| o.y).fold(f64::INFINITY, f64::min);
            let bot_obs_y = between_obs
                .iter()
                .map(|o| o.bottom())
                .fold(f64::NEG_INFINITY, f64::max);

            let dir_bias = if p1.x >= p0.x { -6.0 } else { 6.0 };
            let (exit_y, enter_y) = if p0.y < p1.y {
                let ey = safe_clamp(0.5 * (p0.y + top_obs_y) + dir_bias, p0.y + 12.0, top_obs_y - 10.0);
                let ny = safe_clamp(0.5 * (bot_obs_y + p1.y) + dir_bias, bot_obs_y + 10.0, p1.y - 12.0);
                (ey, ny)
            } else {
                let ey = safe_clamp(0.5 * (p0.y + bot_obs_y) + dir_bias, bot_obs_y + 10.0, p0.y - 12.0);
                let ny = safe_clamp(0.5 * (top_obs_y + p1.y) + dir_bias, p1.y + 12.0, top_obs_y - 10.0);
                (ey, ny)
            };

            return vec![
                p0,
                Point::new(p0.x, exit_y),
                Point::new(corridor_x, exit_y),
                Point::new(corridor_x, enter_y),
                Point::new(p1.x, enter_y),
                p1,
            ];
        }
    } else if !src_side.is_vertical() && !dst_side.is_vertical() {
        let x_lo = p0.x.min(p1.x) + 6.0;
        let x_hi = p0.x.max(p1.x) - 6.0;
        let between_obs: Vec<&Rect> = obstacles
            .iter()
            .filter(|o| o.right() > x_lo && o.x < x_hi)
            .collect();

        if !between_obs.is_empty() {
            let simple_mid_x = 0.5 * (p0.x + p1.x) + pair_bias;
            let simple_pts = if (p0.y - p1.y).abs() < 2.0 && pair_count == 1 {
                vec![p0, Point::new(p1.x, p0.y)]
            } else {
                vec![p0, Point::new(simple_mid_x, p0.y), Point::new(simple_mid_x, p1.y), p1]
            };
            if polyline_is_clear(&simple_pts, &between_obs, margin) {
                return simple_pts;
            }

            let blocked_y = merge_intervals(
                between_obs
                    .iter()
                    .map(|o| (o.y - margin, o.bottom() + margin))
                    .collect(),
            );
            let target_y = if let Some(wps) = waypoints
                && !wps.is_empty()
            {
                wps[0].1 + pair_bias
            } else {
                0.5 * (p0.y + p1.y) + pair_bias
            };
            let lane_jit = alternating_offset(edge_ord % 5) * 4.5;
            let corridor_y = pick_clear_corridor(target_y, &blocked_y, lane_jit);

            let left_obs_x = between_obs.iter().map(|o| o.x).fold(f64::INFINITY, f64::min);
            let right_obs_x = between_obs
                .iter()
                .map(|o| o.right())
                .fold(f64::NEG_INFINITY, f64::max);

            let rail_off = alternating_offset(edge_ord % 5) * 5.0;
            let (exit_x, enter_x) = if p0.x < p1.x {
                let ex = safe_clamp(0.5 * (p0.x + left_obs_x) + rail_off, p0.x + 12.0, left_obs_x - 10.0);
                let nx = safe_clamp(0.5 * (right_obs_x + p1.x) + rail_off, right_obs_x + 10.0, p1.x - 12.0);
                (ex, nx)
            } else {
                let ex = safe_clamp(0.5 * (p0.x + right_obs_x) + rail_off, right_obs_x + 10.0, p0.x - 12.0);
                let nx = safe_clamp(0.5 * (left_obs_x + p1.x) + rail_off, p1.x + 12.0, left_obs_x - 10.0);
                (ex, nx)
            };

            return vec![
                p0,
                Point::new(exit_x, p0.y),
                Point::new(exit_x, corridor_y),
                Point::new(enter_x, corridor_y),
                Point::new(enter_x, p1.y),
                p1,
            ];
        }
    }

    // Direct aligned straight line when cleanly opposing and nearly aligned
    if src_side.is_vertical() && dst_side.is_vertical() && (p0.x - p1.x).abs() < 2.0 && pair_count == 1
    {
        return vec![p0, Point::new(p0.x, p1.y)];
    }
    if !src_side.is_vertical() && !dst_side.is_vertical() && (p0.y - p1.y).abs() < 2.0 && pair_count == 1
    {
        return vec![p0, Point::new(p1.x, p0.y)];
    }

    // Standard adjacent-rank orthogonal 3-segment channel routing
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
        // L-shape perpendicular connection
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

/// Oscillation-free merged-interval corridor obstacle avoidance.
/// Finds genuinely clear routing corridors between or outside blocking cards in a single clean detour.
fn avoid_obstacles(
    mut pts: Vec<Point>,
    nodes: &[LayoutNode],
    from_id: &str,
    to_id: &str,
    edge_ord: usize,
) -> Vec<Point> {
    let margin = 6.0;
    let obstacles: Vec<Rect> = nodes
        .iter()
        .filter(|n| n.id != from_id && n.id != to_id)
        .map(|n| n.rect)
        .collect();

    if obstacles.is_empty() {
        return pts;
    }

    let lane_jitter = alternating_offset(edge_ord % 5) * 4.5;

    for _pass in 0..2 {
        let mut modified = false;
        let mut next = Vec::with_capacity(pts.len() + 4);
        next.push(pts[0]);

        for i in 0..pts.len().saturating_sub(1) {
            let a = pts[i];
            let b = pts[i + 1];
            let is_vert = (a.x - b.x).abs() < 0.5;
            let is_horiz = (a.y - b.y).abs() < 0.5;

            if is_vert && (a.y - b.y).abs() > 8.0 {
                let x = a.x;
                let y_lo = a.y.min(b.y) + 2.0;
                let y_hi = a.y.max(b.y) - 2.0;
                let hitting: Vec<&Rect> = obstacles
                    .iter()
                    .filter(|o| {
                        x > o.x - margin
                            && x < o.right() + margin
                            && y_hi > o.y - margin
                            && y_lo < o.bottom() + margin
                    })
                    .collect();

                if !hitting.is_empty() {
                    let band_obs: Vec<&Rect> = obstacles
                        .iter()
                        .filter(|o| y_hi > o.y - margin && y_lo < o.bottom() + margin)
                        .collect();
                    let blocked = merge_intervals(
                        band_obs
                            .iter()
                            .map(|o| (o.x - margin, o.right() + margin))
                            .collect(),
                    );
                    let detour_x = pick_clear_corridor(x, &blocked, lane_jitter);

                    let block_top = hitting.iter().map(|o| o.y).fold(f64::INFINITY, f64::min);
                    let block_bot = hitting
                        .iter()
                        .map(|o| o.bottom())
                        .fold(f64::NEG_INFINITY, f64::max);

                    let (enter_y, exit_y) = if a.y < b.y {
                        let ey = safe_clamp(
                            safe_clamp(block_top - 14.0 + lane_jitter * 0.6, a.y + 4.0, block_top - 4.0),
                            a.y + 2.0,
                            b.y - 2.0,
                        );
                        let xy = safe_clamp(
                            safe_clamp(block_bot + 14.0 + lane_jitter * 0.6, block_bot + 4.0, b.y - 4.0),
                            ey,
                            b.y - 2.0,
                        );
                        (ey, xy)
                    } else {
                        let ey = safe_clamp(
                            safe_clamp(block_bot + 14.0 + lane_jitter * 0.6, block_bot + 4.0, a.y - 4.0),
                            b.y + 2.0,
                            a.y - 2.0,
                        );
                        let xy = safe_clamp(
                            safe_clamp(block_top - 14.0 + lane_jitter * 0.6, b.y + 4.0, block_top - 4.0),
                            b.y + 2.0,
                            ey,
                        );
                        (ey, xy)
                    };

                    if (enter_y - a.y).abs() > 1.0 && (b.y - exit_y).abs() > 1.0 && (exit_y - enter_y).abs() > 1.0 {
                        next.push(Point::new(x, enter_y));
                        next.push(Point::new(detour_x, enter_y));
                        next.push(Point::new(detour_x, exit_y));
                        next.push(Point::new(x, exit_y));
                        modified = true;
                    }
                }
            } else if is_horiz && (a.x - b.x).abs() > 8.0 {
                let y = a.y;
                let x_lo = a.x.min(b.x) + 2.0;
                let x_hi = a.x.max(b.x) - 2.0;
                let hitting: Vec<&Rect> = obstacles
                    .iter()
                    .filter(|o| {
                        y > o.y - margin
                            && y < o.bottom() + margin
                            && x_hi > o.x - margin
                            && x_lo < o.right() + margin
                    })
                    .collect();

                if !hitting.is_empty() {
                    let band_obs: Vec<&Rect> = obstacles
                        .iter()
                        .filter(|o| x_hi > o.x - margin && x_lo < o.right() + margin)
                        .collect();
                    let blocked = merge_intervals(
                        band_obs
                            .iter()
                            .map(|o| (o.y - margin, o.bottom() + margin))
                            .collect(),
                    );
                    let detour_y = pick_clear_corridor(y, &blocked, lane_jitter);

                    let block_left = hitting.iter().map(|o| o.x).fold(f64::INFINITY, f64::min);
                    let block_right = hitting
                        .iter()
                        .map(|o| o.right())
                        .fold(f64::NEG_INFINITY, f64::max);

                    let (enter_x, exit_x) = if a.x < b.x {
                        let ex = safe_clamp(
                            safe_clamp(block_left - 14.0 + lane_jitter * 0.6, a.x + 4.0, block_left - 4.0),
                            a.x + 2.0,
                            b.x - 2.0,
                        );
                        let xx = safe_clamp(
                            safe_clamp(block_right + 14.0 + lane_jitter * 0.6, block_right + 4.0, b.x - 4.0),
                            ex,
                            b.x - 2.0,
                        );
                        (ex, xx)
                    } else {
                        let ex = safe_clamp(
                            safe_clamp(block_right + 14.0 + lane_jitter * 0.6, block_right + 4.0, a.x - 4.0),
                            b.x + 2.0,
                            a.x - 2.0,
                        );
                        let xx = safe_clamp(
                            safe_clamp(block_left - 14.0 + lane_jitter * 0.6, b.x + 4.0, block_left - 4.0),
                            b.x + 2.0,
                            ex,
                        );
                        (ex, xx)
                    };

                    if (enter_x - a.x).abs() > 1.0 && (b.x - exit_x).abs() > 1.0 && (exit_x - enter_x).abs() > 1.0 {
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

fn polyline_is_clear(pts: &[Point], obstacles: &[&Rect], margin: f64) -> bool {
    for w in pts.windows(2) {
        let a = w[0];
        let b = w[1];
        let is_vert = (a.x - b.x).abs() < 0.5;
        let is_horiz = (a.y - b.y).abs() < 0.5;
        for o in obstacles {
            if is_vert {
                let x = a.x;
                let y_lo = a.y.min(b.y) + 1.0;
                let y_hi = a.y.max(b.y) - 1.0;
                if x > o.x - margin && x < o.right() + margin && y_hi > o.y - margin && y_lo < o.bottom() + margin {
                    return false;
                }
            } else if is_horiz {
                let y = a.y;
                let x_lo = a.x.min(b.x) + 1.0;
                let x_hi = a.x.max(b.x) - 1.0;
                if y > o.y - margin && y < o.bottom() + margin && x_hi > o.x - margin && x_lo < o.right() + margin {
                    return false;
                }
            }
        }
    }
    true
}

fn safe_clamp(val: f64, lo: f64, hi: f64) -> f64 {
    if lo <= hi {
        val.clamp(lo, hi)
    } else {
        0.5 * (lo + hi)
    }
}

fn merge_intervals(mut ivs: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    if ivs.is_empty() {
        return ivs;
    }
    ivs.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out = vec![ivs[0]];
    for (s, e) in ivs.into_iter().skip(1) {
        let last = out.last_mut().unwrap();
        if s <= last.1 + 4.0 {
            last.1 = last.1.max(e);
        } else {
            out.push((s, e));
        }
    }
    out
}

fn pick_clear_corridor(orig: f64, blocked: &[(f64, f64)], jitter: f64) -> f64 {
    let mut cands = Vec::new();
    if let Some(&(lo, _)) = blocked.first() {
        cands.push(lo - 12.0 - jitter.abs());
    }
    if let Some(&(_, hi)) = blocked.last() {
        cands.push(hi + 12.0 + jitter.abs());
    }
    for w in blocked.windows(2) {
        let gap_lo = w[0].1;
        let gap_hi = w[1].0;
        let gap_w = gap_hi - gap_lo;
        if gap_w >= 8.0 {
            let mid = 0.5 * (gap_lo + gap_hi);
            let max_jit = (gap_w * 0.5 - 3.0).max(0.0);
            cands.push(mid + jitter.clamp(-max_jit, max_jit));
        }
    }
    cands
        .into_iter()
        .min_by(|a, b| {
            (a - orig)
                .abs()
                .partial_cmp(&(b - orig).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(orig + 24.0)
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
    let mut header_boxes: Vec<Rect> = groups.iter().map(|g| g.header_rect.expand(5.0)).collect();
    // Also protect container top-right badge pills from edge label collisions!
    for g in groups {
        if let Some(ref badge) = g.badge {
            let bw = (badge.chars().count() as f64 * 6.5 + 16.0).max(40.0);
            let bx = g.rect.right() - bw - 14.0;
            let by = g.rect.y + 10.0;
            header_boxes.push(Rect::new(bx - 4.0, by - 4.0, bw + 8.0, 27.0));
        }
    }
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
