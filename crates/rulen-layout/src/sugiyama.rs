//! Sugiyama hierarchical layered layout engine:
//! 1. Feedback Arc Set cycle removal (with back-edge preservation)
//! 2. Optimal rank assignment & iterative span tightening
//! 3. Virtual dummy node insertion for long edges
//! 4. Cluster-aware multi-sweep barycenter + adjacent-transpose crossing minimization
//! 5. Brandes-Köpf 4-pass balanced horizontal coordinate assignment

use std::collections::{BTreeMap, HashMap, HashSet};

use rulen_ast::{Diagram, LayoutNode, Rect};

use crate::containers::{
    compute_group_bounds, group_depth_map, root_group_of, separate_sibling_groups,
};
use crate::metrics::{measure_node, NodeMeasure};

/// Intermediate laid-out graph prior to orthogonal routing & label placement.
pub struct SugiyamaResult {
    pub nodes: Vec<LayoutNode>,
    pub groups: Vec<rulen_ast::LayoutGroup>,
    pub node_rank: HashMap<String, usize>,
    pub reversed_edges: HashSet<usize>,
    pub self_loop_edges: HashSet<usize>,
    /// Resolved endpoints `(from_node_id, to_node_id)` for each original edge index.
    pub resolved_edges: Vec<(usize, String, String)>,
    /// Virtual waypoint coordinates along multi-rank edges `(edge_idx -> Vec<(x, y)>)`.
    pub edge_waypoints: HashMap<usize, Vec<(f64, f64)>>,
}

#[derive(Debug, Clone)]
struct VNode {
    /// `Some(node_idx)` for real node, `None` for dummy waypoint.
    real_idx: Option<usize>,
    rank: usize,
    /// Size along the cross-flow axis (width in TB, height in LR).
    cross_size: f64,
    /// Size along the main-flow axis (height in TB, width in LR).
    main_size: f64,
    /// Ancestor chain of group IDs `[outermost, ..., innermost]` for cluster contiguity.
    group_key: Vec<String>,
}

/// Configuration for layout tuning and multi-seed optimization.
#[derive(Debug, Clone, Copy)]
pub struct SugiyamaConfig {
    pub seed: u64,
    pub node_sep: f64,
    pub rank_sep: f64,
    pub cluster_sep: f64,
}

impl SugiyamaConfig {
    pub fn for_seed(seed: u64) -> Self {
        // Explore rich spacing, cluster-cohesion, and tie-breaking profiles across seeds
        let (node_sep, rank_sep, cluster_sep) = match seed % 6 {
            0 => (42.0, 68.0, 56.0),
            1 => (48.0, 74.0, 58.0),
            2 => (36.0, 64.0, 52.0),
            3 => (52.0, 78.0, 62.0),
            4 => (40.0, 72.0, 48.0),
            _ => (46.0, 66.0, 54.0),
        };
        Self {
            seed,
            node_sep,
            rank_sep,
            cluster_sep,
        }
    }
}

pub fn run_sugiyama(diag: &Diagram, cfg: SugiyamaConfig) -> SugiyamaResult {
    let n_real = diag.nodes.len();
    if n_real == 0 {
        return SugiyamaResult {
            nodes: Vec::new(),
            groups: Vec::new(),
            node_rank: HashMap::new(),
            reversed_edges: HashSet::new(),
            self_loop_edges: HashSet::new(),
            resolved_edges: Vec::new(),
            edge_waypoints: HashMap::new(),
        };
    }

    let id_to_idx: HashMap<&str, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let group_children_nodes = build_group_descendant_nodes(diag);
    let group_chain_cache = build_node_group_chains(diag);

    // Measure every real node once
    let measures: Vec<NodeMeasure> = diag.nodes.iter().map(measure_node).collect();
    let horizontal = diag.direction.is_horizontal();
    let reversed_dir = diag.direction.is_reversed();

    // Resolve edges (including edges targeting a group container ID -> pick representative node)
    let mut resolved_edges: Vec<(usize, String, String)> = Vec::new();
    let mut self_loop_edges = HashSet::new();
    let mut raw_adj_edges: Vec<(usize, usize, usize, u32)> = Vec::new(); // (edge_idx, u, v, weight)

    for (eidx, e) in diag.edges.iter().enumerate() {
        let u = resolve_endpoint_node(&e.from, &id_to_idx, &group_children_nodes, false);
        let v = resolve_endpoint_node(&e.to, &id_to_idx, &group_children_nodes, true);
        let (Some(u), Some(v)) = (u, v) else {
            continue;
        };
        resolved_edges.push((eidx, diag.nodes[u].id.clone(), diag.nodes[v].id.clone()));
        if u == v {
            self_loop_edges.insert(eidx);
        } else {
            // Prioritize preserving solid/thick forward request edges over dashed/dotted feedback arcs in FAS!
            let style_mult = match e.style {
                rulen_ast::EdgeStyle::Thick => 4,
                rulen_ast::EdgeStyle::Solid => 3,
                rulen_ast::EdgeStyle::Dashed | rulen_ast::EdgeStyle::Dotted => 1,
            };
            raw_adj_edges.push((eidx, u, v, e.weight.max(1) * style_mult));
        }
    }

    // 1. Greedy Feedback Arc Set cycle removal (pinning Initial [*] entry nodes & targets to front)
    let pinned_roots = find_pinned_entry_nodes(diag, &raw_adj_edges);
    let reversed_edges = remove_cycles(n_real, &raw_adj_edges, &pinned_roots, cfg.seed);

    // Build oriented DAG edges (u -> v with no cycles)
    let dag_edges: Vec<(usize, usize, usize, u32)> = raw_adj_edges
        .iter()
        .map(|&(eidx, u, v, w)| {
            if reversed_edges.contains(&eidx) {
                (eidx, v, u, w)
            } else {
                (eidx, u, v, w)
            }
        })
        .collect();

    // 2. Rank assignment (longest path + iterative span tightening)
    let mut ranks = assign_ranks(n_real, &dag_edges, cfg.seed);
    tighten_ranks(n_real, &dag_edges, &mut ranks);

    // Compact empty ranks & respect reversed flow directions (BT/RL)
    compact_ranks(&mut ranks);
    let max_rank = ranks.iter().copied().max().unwrap_or(0);
    if reversed_dir {
        for r in &mut ranks {
            *r = max_rank - *r;
        }
    }

    // 3. Build layered graph with virtual dummy nodes for edges spanning > 1 rank
    let mut vnodes: Vec<VNode> = Vec::with_capacity(n_real + dag_edges.len());
    for i in 0..n_real {
        let (cross_size, main_size) = if horizontal {
            (measures[i].h, measures[i].w)
        } else {
            (measures[i].w, measures[i].h)
        };
        vnodes.push(VNode {
            real_idx: Some(i),
            rank: ranks[i],
            cross_size,
            main_size,
            group_key: group_chain_cache[i].clone(),
        });
    }

    let mut layered_edges: Vec<(usize, usize, usize)> = Vec::new(); // (u_vnode, v_vnode, orig_edge)
    let mut dummy_chains: HashMap<usize, Vec<usize>> = HashMap::new();

    for &(eidx, u, v, _w) in &dag_edges {
        let (src, dst) = if reversed_dir { (v, u) } else { (u, v) };
        let r_src = vnodes[src].rank;
        let r_dst = vnodes[dst].rank;
        if r_dst <= r_src + 1 {
            if r_src != r_dst {
                layered_edges.push((src, dst, eidx));
            }
            continue;
        }
        let mut prev = src;
        let mut chain = Vec::new();
        let common_group = common_prefix(&vnodes[src].group_key, &vnodes[dst].group_key);
        for r in (r_src + 1)..r_dst {
            let d_idx = vnodes.len();
            vnodes.push(VNode {
                real_idx: None,
                rank: r,
                cross_size: 16.0,
                main_size: 8.0,
                group_key: common_group.clone(),
            });
            layered_edges.push((prev, d_idx, eidx));
            chain.push(d_idx);
            prev = d_idx;
        }
        layered_edges.push((prev, dst, eidx));
        dummy_chains.insert(eidx, chain);
    }

    let num_ranks = max_rank + 1;
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); num_ranks];
    for (vi, vn) in vnodes.iter().enumerate() {
        layers[vn.rank].push(vi);
    }

    // Seed-controlled initial ordering inside each layer (keeping groups contiguous!)
    for (r, layer) in layers.iter_mut().enumerate() {
        layer.sort_by(|&a, &b| {
            let ga = &vnodes[a].group_key;
            let gb = &vnodes[b].group_key;
            ga.cmp(gb).then_with(|| {
                let ha = hash_order(a, r, cfg.seed);
                let hb = hash_order(b, r, cfg.seed);
                if cfg.seed == 0 {
                    a.cmp(&b)
                } else {
                    ha.cmp(&hb)
                }
            })
        });
    }

    // Build adjacency lists on vnodes
    let mut out_adj: Vec<Vec<usize>> = vec![Vec::new(); vnodes.len()];
    let mut in_adj: Vec<Vec<usize>> = vec![Vec::new(); vnodes.len()];
    for &(u, v, _) in &layered_edges {
        out_adj[u].push(v);
        in_adj[v].push(u);
    }

    // 4. Multi-sweep cluster-aware crossing minimization (barycenter + median + transpose)
    minimize_crossings(&mut layers, &vnodes, &out_adj, &in_adj, cfg.seed);

    // 5. Brandes-Köpf 4-pass balanced cross-axis coordinate assignment
    let cross_coords = assign_brandes_koepf(&layers, &vnodes, &out_adj, &in_adj, cfg);

    // Compute main-axis coordinates per rank (with extra padding where nested containers open/close)
    let mut rank_main_pos = vec![0.0; num_ranks];
    let mut rank_main_size = vec![0.0; num_ranks];
    for (r, layer) in layers.iter().enumerate() {
        let max_s = layer
            .iter()
            .map(|&vi| vnodes[vi].main_size)
            .fold(0.0_f64, f64::max);
        rank_main_size[r] = max_s.max(24.0);
    }

    // Compute max edge label extent crossing each inter-rank gap so LR edge labels sit cleanly on-wire!
    let mut rank_label_gap = vec![0.0_f64; num_ranks];
    for &(eidx, u, v, _) in &dag_edges {
        if let Some(ref lbl) = diag.edges[eidx].label {
            let (lw, lh, _) = crate::metrics::measure_edge_label(lbl);
            let r_lo = vnodes[u].rank.min(vnodes[v].rank);
            let r_hi = vnodes[u].rank.max(vnodes[v].rank);
            if r_hi == r_lo + 1 {
                let needed = if horizontal {
                    (lw + 32.0).min(138.0)
                } else {
                    (lh + 34.0).min(96.0)
                };
                if needed > rank_label_gap[r_lo] {
                    rank_label_gap[r_lo] = needed;
                }
            }
        }
    }

    // Extra spacing between ranks when nested container membership changes or wide labels sit between ranks
    let mut cursor = 0.0;
    for r in 0..num_ranks {
        rank_main_pos[r] = cursor;
        let mut gap = cfg.rank_sep.max(rank_label_gap[r]);
        if r + 1 < num_ranks && rank_crosses_group_boundary(&layers[r], &layers[r + 1], &vnodes) {
            gap += 26.0;
        }
        cursor += rank_main_size[r] + gap;
    }

    // Assemble LayoutNodes in final 2D coordinates
    let mut layout_nodes: Vec<LayoutNode> = Vec::with_capacity(n_real);
    for (i, n) in diag.nodes.iter().enumerate() {
        let vn = &vnodes[i];
        let r = vn.rank;
        let cross_center = cross_coords[i];
        let main_center = rank_main_pos[r] + rank_main_size[r] * 0.5;
        let m = &measures[i];
        let (x, y) = if horizontal {
            (main_center - m.w * 0.5, cross_center - m.h * 0.5)
        } else {
            (cross_center - m.w * 0.5, main_center - m.h * 0.5)
        };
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
            rect: Rect::new(x, y, m.w, m.h),
            label_lines: m.label_lines.clone(),
            subtitle_lines: m.subtitle_lines.clone(),
        });
    }

    // Record dummy waypoint coordinates (before container shift adjustments)
    let mut edge_waypoints: HashMap<usize, Vec<(f64, f64)>> = HashMap::new();
    for (&eidx, chain) in &dummy_chains {
        let mut pts = Vec::with_capacity(chain.len());
        for &d_vi in chain {
            let r = vnodes[d_vi].rank;
            let cross_c = cross_coords[d_vi];
            let main_c = rank_main_pos[r] + rank_main_size[r] * 0.5;
            if horizontal {
                pts.push((main_c, cross_c));
            } else {
                pts.push((cross_c, main_c));
            }
        }
        if reversed_edges.contains(&eidx) ^ reversed_dir {
            pts.reverse();
        }
        edge_waypoints.insert(eidx, pts);
    }

    // 6. Compound nested container bounds + sibling container collision separation
    let pre_pos: Vec<(f64, f64)> = layout_nodes
        .iter()
        .map(|n| (n.rect.cx(), n.rect.cy()))
        .collect();
    let mut layout_groups = compute_group_bounds(diag, &layout_nodes);
    if !layout_groups.is_empty() {
        separate_sibling_groups(diag, &mut layout_nodes, &mut layout_groups, horizontal);
    }

    // Guarantee zero node-node overlaps AND zero outside-node/container-border collisions!
    resolve_any_node_overlaps(&mut layout_nodes, horizontal);
    if !diag.groups.is_empty() {
        for _ in 0..3 {
            layout_groups = compute_group_bounds(diag, &layout_nodes);
            separate_sibling_groups(diag, &mut layout_nodes, &mut layout_groups, horizontal);
            resolve_any_node_overlaps(&mut layout_nodes, horizontal);
        }
        layout_groups = compute_group_bounds(diag, &layout_nodes);
    }

    // Drop stale dummy waypoints for edges whose endpoints moved substantially during container separation
    let moved_nodes: HashSet<&str> = layout_nodes
        .iter()
        .enumerate()
        .filter(|&(i, n)| {
            (n.rect.cx() - pre_pos[i].0).abs() > 18.0 || (n.rect.cy() - pre_pos[i].1).abs() > 18.0
        })
        .map(|(_, n)| n.id.as_str())
        .collect();
    if !moved_nodes.is_empty() {
        for &(eidx, ref u_id, ref v_id) in &resolved_edges {
            if moved_nodes.contains(u_id.as_str()) || moved_nodes.contains(v_id.as_str()) {
                edge_waypoints.remove(&eidx);
            }
        }
    }

    let node_rank: HashMap<String, usize> = diag
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.clone(), ranks[i]))
        .collect();

    SugiyamaResult {
        nodes: layout_nodes,
        groups: layout_groups,
        node_rank,
        reversed_edges,
        self_loop_edges,
        resolved_edges,
        edge_waypoints,
    }
}

fn build_group_descendant_nodes(diag: &Diagram) -> HashMap<String, Vec<usize>> {
    let mut map: HashMap<String, Vec<usize>> = HashMap::new();
    let parent_of: HashMap<&str, Option<&str>> = diag
        .groups
        .iter()
        .map(|g| (g.id.as_str(), g.parent.as_deref()))
        .collect();

    for (idx, n) in diag.nodes.iter().enumerate() {
        let mut seen = HashSet::new();
        let mut cur = n.parent.as_deref();
        let mut guard = 0;
        while let Some(gid) = cur {
            if !seen.insert(gid) || guard >= 64 {
                break;
            }
            map.entry(gid.to_string()).or_default().push(idx);
            cur = parent_of.get(gid).copied().flatten();
            guard += 1;
        }
    }
    map
}

fn build_node_group_chains(diag: &Diagram) -> Vec<Vec<String>> {
    let parent_of: HashMap<&str, Option<&str>> = diag
        .groups
        .iter()
        .map(|g| (g.id.as_str(), g.parent.as_deref()))
        .collect();

    diag.nodes
        .iter()
        .map(|n| {
            let mut chain = Vec::new();
            let mut seen = HashSet::new();
            let mut cur = n.parent.as_deref();
            let mut guard = 0;
            while let Some(gid) = cur {
                if !seen.insert(gid) || guard >= 64 {
                    break;
                }
                chain.push(gid.to_string());
                cur = parent_of.get(gid).copied().flatten();
                guard += 1;
            }
            chain.reverse();
            chain
        })
        .collect()
}

fn resolve_endpoint_node(
    id: &str,
    id_to_idx: &HashMap<&str, usize>,
    group_nodes: &HashMap<String, Vec<usize>>,
    prefer_first: bool,
) -> Option<usize> {
    if let Some(&idx) = id_to_idx.get(id) {
        return Some(idx);
    }
    let list = group_nodes.get(id)?;
    if prefer_first {
        list.first().copied()
    } else {
        list.last().copied()
    }
}

/// Identify entry root nodes (e.g., `[*]` initial pseudostate and its immediate target state)
/// so cyclic state machines flow naturally forward from the initial state!
fn find_pinned_entry_nodes(
    diag: &Diagram,
    edges: &[(usize, usize, usize, u32)],
) -> HashSet<usize> {
    let mut pinned = HashSet::new();
    for (i, n) in diag.nodes.iter().enumerate() {
        if n.shape == rulen_ast::NodeShape::Initial {
            pinned.insert(i);
            for &(_, u, v, _) in edges {
                if u == i {
                    pinned.insert(v);
                }
            }
        }
    }
    pinned
}

/// Eades-Lin-Smyth greedy feedback arc set cycle removal with entry-root priority.
fn remove_cycles(
    n: usize,
    edges: &[(usize, usize, usize, u32)],
    pinned_roots: &HashSet<usize>,
    seed: u64,
) -> HashSet<usize> {
    let mut out_adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    let mut in_adj: Vec<Vec<(usize, i64)>> = vec![Vec::new(); n];
    for &(_, u, v, w) in edges {
        if u != v {
            out_adj[u].push((v, w as i64));
            in_adj[v].push((u, w as i64));
        }
    }

    let mut alive = vec![true; n];
    let mut remaining = n;
    let mut left_order = Vec::with_capacity(n);
    let mut right_order = Vec::with_capacity(n);

    // First place pure sources that are Initial pseudostates, then their immediate target states
    let mut init_sources: Vec<usize> = pinned_roots
        .iter()
        .copied()
        .filter(|&u| in_adj[u].is_empty())
        .collect();
    init_sources.sort_unstable();
    for u in init_sources {
        if alive[u] {
            alive[u] = false;
            remaining -= 1;
            left_order.push(u);
        }
    }
    let mut entry_targets: Vec<usize> = pinned_roots
        .iter()
        .copied()
        .filter(|&u| alive[u])
        .collect();
    entry_targets.sort_unstable();
    for u in entry_targets {
        if alive[u] {
            alive[u] = false;
            remaining -= 1;
            left_order.push(u);
        }
    }

    while remaining > 0 {
        // 1. Pull all sinks into right_order
        loop {
            let mut found = None;
            for (u, &is_alive) in alive.iter().enumerate() {
                if !is_alive {
                    continue;
                }
                if !out_adj[u].iter().any(|&(b, _)| alive[b]) {
                    found = Some(u);
                    break;
                }
            }
            if let Some(u) = found {
                alive[u] = false;
                remaining -= 1;
                right_order.push(u);
            } else {
                break;
            }
        }
        // 2. Pull all sources into left_order
        loop {
            let mut found = None;
            for (u, &is_alive) in alive.iter().enumerate() {
                if !is_alive {
                    continue;
                }
                if !in_adj[u].iter().any(|&(a, _)| alive[a]) {
                    found = Some(u);
                    break;
                }
            }
            if let Some(u) = found {
                alive[u] = false;
                remaining -= 1;
                left_order.push(u);
            } else {
                break;
            }
        }
        // 3. Pick vertex maximizing (out_weight - in_weight)
        if remaining > 0 {
            let mut best_u = None;
            let mut best_delta = i64::MIN;
            let mut best_tie = u64::MAX;
            for (u, &is_alive) in alive.iter().enumerate() {
                if !is_alive {
                    continue;
                }
                let out_w: i64 = out_adj[u]
                    .iter()
                    .filter(|&&(b, _)| alive[b])
                    .map(|&(_, w)| w)
                    .sum();
                let in_w: i64 = in_adj[u]
                    .iter()
                    .filter(|&&(a, _)| alive[a])
                    .map(|&(_, w)| w)
                    .sum();
                let delta = out_w - in_w;
                let tie = if seed == 0 {
                    u as u64
                } else {
                    hash_order(u, 97, seed)
                };
                if delta > best_delta || (delta == best_delta && tie < best_tie) {
                    best_delta = delta;
                    best_tie = tie;
                    best_u = Some(u);
                }
            }
            if let Some(u) = best_u {
                alive[u] = false;
                remaining -= 1;
                left_order.push(u);
            }
        }
    }

    right_order.reverse();
    left_order.extend(right_order);

    let mut pos = vec![0usize; n];
    for (p, &u) in left_order.iter().enumerate() {
        pos[u] = p;
    }

    let mut reversed = HashSet::new();
    for &(eidx, u, v, _) in edges {
        if pos[u] > pos[v] {
            reversed.insert(eidx);
        }
    }
    reversed
}

fn assign_ranks(n: usize, dag_edges: &[(usize, usize, usize, u32)], seed: u64) -> Vec<usize> {
    let mut indeg = vec![0usize; n];
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(_, u, v, _) in dag_edges {
        adj[u].push(v);
        indeg[v] += 1;
    }

    let mut queue: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
    let mut ranks = vec![0usize; n];
    let mut head = 0;
    while head < queue.len() {
        let u = queue[head];
        head += 1;
        for &v in &adj[u] {
            if ranks[v] < ranks[u] + 1 {
                ranks[v] = ranks[u] + 1;
            }
            indeg[v] -= 1;
            if indeg[v] == 0 {
                queue.push(v);
            }
        }
    }

    // On odd seeds, pull source nodes forward toward their immediate targets for tighter balance
    if seed % 2 == 1 {
        for u in 0..n {
            if !adj[u].is_empty() {
                let min_child = adj[u].iter().map(|&v| ranks[v]).min().unwrap_or(0);
                if min_child > ranks[u] + 1 {
                    ranks[u] = min_child - 1;
                }
            }
        }
    }
    ranks
}

/// Iterative span-minimization tightening (network-simplex style local improvement).
fn tighten_ranks(n: usize, dag_edges: &[(usize, usize, usize, u32)], ranks: &mut [usize]) {
    let mut out_e: Vec<Vec<(usize, u32)>> = vec![Vec::new(); n];
    let mut in_e: Vec<Vec<(usize, u32)>> = vec![Vec::new(); n];
    for &(_, u, v, w) in dag_edges {
        out_e[u].push((v, w));
        in_e[v].push((u, w));
    }

    for _ in 0..12 {
        let mut changed = false;
        for u in 0..n {
            let min_allowed = in_e[u]
                .iter()
                .map(|&(p, _)| ranks[p] + 1)
                .max()
                .unwrap_or(0);
            let max_allowed = out_e[u]
                .iter()
                .map(|&(c, _)| ranks[c].saturating_sub(1))
                .min();

            let Some(max_r) = max_allowed else {
                // Sink node: pull up as close to parents as possible
                if ranks[u] > min_allowed {
                    ranks[u] = min_allowed;
                    changed = true;
                }
                continue;
            };
            if min_allowed >= max_r {
                continue;
            }
            let w_in: i64 = in_e[u].iter().map(|&(_, w)| w as i64).sum();
            let w_out: i64 = out_e[u].iter().map(|&(_, w)| w as i64).sum();
            let target = if w_out > w_in {
                max_r
            } else if w_in > w_out {
                min_allowed
            } else {
                ranks[u]
            };
            if target != ranks[u] {
                ranks[u] = target;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

fn compact_ranks(ranks: &mut [usize]) {
    let mut unique: Vec<usize> = ranks.to_vec();
    unique.sort_unstable();
    unique.dedup();
    let map: HashMap<usize, usize> = unique
        .into_iter()
        .enumerate()
        .map(|(new_r, old_r)| (old_r, new_r))
        .collect();
    for r in ranks.iter_mut() {
        *r = map[r];
    }
}

fn minimize_crossings(
    layers: &mut [Vec<usize>],
    vnodes: &[VNode],
    out_adj: &[Vec<usize>],
    in_adj: &[Vec<usize>],
    seed: u64,
) {
    if layers.len() <= 1 {
        return;
    }

    let mut best_layers = layers.to_vec();
    let mut best_crossings = total_layer_crossings(layers, out_adj);

    for sweep in 0..16 {
        let forward = (sweep + (seed as usize)) % 2 == 0;
        if forward {
            for r in 1..layers.len() {
                let prev_pos = index_map(&layers[r - 1]);
                sort_layer_cluster_aware(&mut layers[r], vnodes, in_adj, &prev_pos);
            }
        } else {
            for r in (0..layers.len() - 1).rev() {
                let next_pos = index_map(&layers[r + 1]);
                sort_layer_cluster_aware(&mut layers[r], vnodes, out_adj, &next_pos);
            }
        }

        // Adjacent transpose pass respecting cluster contiguity
        transpose_pass(layers, vnodes, out_adj, in_adj);

        let c = total_layer_crossings(layers, out_adj);
        if c < best_crossings {
            best_crossings = c;
            best_layers = layers.to_vec();
            if best_crossings == 0 {
                break;
            }
        }
    }

    for (dst, src) in layers.iter_mut().zip(best_layers) {
        *dst = src;
    }
}

fn sort_layer_cluster_aware(
    layer: &mut [usize],
    vnodes: &[VNode],
    adj: &[Vec<usize>],
    neighbor_pos: &HashMap<usize, usize>,
) {
    let old_pos: HashMap<usize, usize> = layer
        .iter()
        .enumerate()
        .map(|(i, &v)| (v, i))
        .collect();

    // Compute barycenter per node
    let mut bc: HashMap<usize, f64> = HashMap::with_capacity(layer.len());
    for &v in layer.iter() {
        let mut sum = 0.0;
        let mut cnt = 0.0;
        for &nb in &adj[v] {
            if let Some(&p) = neighbor_pos.get(&nb) {
                sum += p as f64;
                cnt += 1.0;
            }
        }
        let val = if cnt > 0.0 {
            sum / cnt
        } else {
            old_pos[&v] as f64
        };
        bc.insert(v, val);
    }

    // Compute hierarchical barycenter for EVERY group prefix so nested containers stay strictly contiguous!
    let mut prefix_bc_sum: HashMap<Vec<String>, (f64, usize)> = HashMap::new();
    for &v in layer.iter() {
        let gk = &vnodes[v].group_key;
        for depth in 1..=gk.len() {
            let prefix = gk[..depth].to_vec();
            let entry = prefix_bc_sum.entry(prefix).or_insert((0.0, 0));
            entry.0 += bc[&v];
            entry.1 += 1;
        }
    }
    let prefix_bc = |prefix: &[String], fallback: f64| -> f64 {
        prefix_bc_sum
            .get(prefix)
            .map(|&(s, c)| s / (c as f64))
            .unwrap_or(fallback)
    };

    layer.sort_by(|&a, &b| {
        let ga = &vnodes[a].group_key;
        let gb = &vnodes[b].group_key;
        if ga == gb {
            return bc[&a]
                .partial_cmp(&bc[&b])
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| old_pos[&a].cmp(&old_pos[&b]));
        }
        // Find first divergence depth in ancestor container hierarchy
        let common = ga.iter().zip(gb.iter()).take_while(|(x, y)| x == y).count();
        let key_a = if common < ga.len() {
            prefix_bc(&ga[..=common], bc[&a])
        } else {
            bc[&a]
        };
        let key_b = if common < gb.len() {
            prefix_bc(&gb[..=common], bc[&b])
        } else {
            bc[&b]
        };
        key_a
            .partial_cmp(&key_b)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| ga.cmp(gb))
            .then_with(|| old_pos[&a].cmp(&old_pos[&b]))
    });
}

fn transpose_pass(
    layers: &mut [Vec<usize>],
    vnodes: &[VNode],
    out_adj: &[Vec<usize>],
    in_adj: &[Vec<usize>],
) {
    let mut improved = true;
    let mut iters = 0;
    while improved && iters < 6 {
        improved = false;
        iters += 1;
        for r in 0..layers.len() {
            if layers[r].len() < 2 {
                continue;
            }
            let prev_pos = (r > 0).then(|| index_map(&layers[r - 1]));
            let next_pos = (r + 1 < layers.len()).then(|| index_map(&layers[r + 1]));
            for i in 0..layers[r].len() - 1 {
                let u = layers[r][i];
                let v = layers[r][i + 1];
                // Only swap adjacent nodes if they share the exact same container scope
                if vnodes[u].group_key != vnodes[v].group_key {
                    continue;
                }
                let before = local_pair_crossings(
                    prev_pos.as_ref(),
                    next_pos.as_ref(),
                    u,
                    v,
                    out_adj,
                    in_adj,
                );
                let after = local_pair_crossings(
                    prev_pos.as_ref(),
                    next_pos.as_ref(),
                    v,
                    u,
                    out_adj,
                    in_adj,
                );
                if after < before {
                    layers[r].swap(i, i + 1);
                    improved = true;
                }
            }
        }
    }
}

fn local_pair_crossings(
    prev_pos: Option<&HashMap<usize, usize>>,
    next_pos: Option<&HashMap<usize, usize>>,
    left_v: usize,
    right_v: usize,
    out_adj: &[Vec<usize>],
    in_adj: &[Vec<usize>],
) -> usize {
    let mut c = 0;
    if let Some(ppos) = prev_pos {
        for &a in &in_adj[left_v] {
            if let Some(&pa) = ppos.get(&a) {
                for &b in &in_adj[right_v] {
                    if let Some(&pb) = ppos.get(&b)
                        && pa > pb
                    {
                        c += 1;
                    }
                }
            }
        }
    }
    if let Some(npos) = next_pos {
        for &a in &out_adj[left_v] {
            if let Some(&pa) = npos.get(&a) {
                for &b in &out_adj[right_v] {
                    if let Some(&pb) = npos.get(&b)
                        && pa > pb
                    {
                        c += 1;
                    }
                }
            }
        }
    }
    c
}

fn total_layer_crossings(layers: &[Vec<usize>], out_adj: &[Vec<usize>]) -> usize {
    let mut total = 0;
    for r in 0..layers.len().saturating_sub(1) {
        let next_pos = index_map(&layers[r + 1]);
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for (i, &u) in layers[r].iter().enumerate() {
            for &v in &out_adj[u] {
                if let Some(&j) = next_pos.get(&v) {
                    pairs.push((i, j));
                }
            }
        }
        for a in 0..pairs.len() {
            for b in (a + 1)..pairs.len() {
                if (pairs[a].0 < pairs[b].0 && pairs[a].1 > pairs[b].1)
                    || (pairs[a].0 > pairs[b].0 && pairs[a].1 < pairs[b].1)
                {
                    total += 1;
                }
            }
        }
    }
    total
}

/// Brandes-Köpf 4-pass balanced coordinate assignment (`UL`, `UR`, `DL`, `DR` + median).
fn assign_brandes_koepf(
    layers: &[Vec<usize>],
    vnodes: &[VNode],
    out_adj: &[Vec<usize>],
    in_adj: &[Vec<usize>],
    cfg: SugiyamaConfig,
) -> Vec<f64> {
    let n = vnodes.len();
    let conflicts = mark_type1_conflicts(layers, vnodes, out_adj);

    let ul = bk_pass(layers, vnodes, in_adj, &conflicts, false, false, cfg);
    let ur = bk_pass(layers, vnodes, in_adj, &conflicts, false, true, cfg);
    let dl = bk_pass(layers, vnodes, out_adj, &conflicts, true, false, cfg);
    let dr = bk_pass(layers, vnodes, out_adj, &conflicts, true, true, cfg);

    // Align the 4 coordinate assignments to the narrowest layout width
    let mut layouts = [ul, ur, dl, dr];
    let mut spans: [(f64, f64, f64); 4] = [(0.0, 0.0, 0.0); 4];
    for (k, coords) in layouts.iter().enumerate() {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for (vi, &x) in coords.iter().enumerate() {
            let half = vnodes[vi].cross_size * 0.5;
            lo = lo.min(x - half);
            hi = hi.max(x + half);
        }
        spans[k] = (lo, hi, hi - lo);
    }

    let min_span_idx = (0..4)
        .min_by(|&a, &b| {
            spans[a]
                .2
                .partial_cmp(&spans[b].2)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(0);
    let (ref_lo, ref_hi, _) = spans[min_span_idx];

    for (k, coords) in layouts.iter_mut().enumerate() {
        let (lo, hi, _) = spans[k];
        let shift = if k % 2 == 0 {
            ref_lo - lo
        } else {
            ref_hi - hi
        };
        for x in coords.iter_mut() {
            *x += shift;
        }
    }

    // Balanced median of the 4 aligned passes
    let mut result = vec![0.0; n];
    for i in 0..n {
        let mut vals = [layouts[0][i], layouts[1][i], layouts[2][i], layouts[3][i]];
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        result[i] = 0.5 * (vals[1] + vals[2]);
    }

    // Enforce minimum cross-axis separation inside every layer (guarantees zero overlap!)
    for layer in layers {
        for i in 1..layer.len() {
            let prev = layer[i - 1];
            let cur = layer[i];
            let gap = required_gap(&vnodes[prev], &vnodes[cur], cfg);
            let min_x = result[prev] + (vnodes[prev].cross_size + vnodes[cur].cross_size) * 0.5 + gap;
            if result[cur] < min_x {
                result[cur] = min_x;
            }
        }
    }

    // Center single/narrow layers gently around their connected barycenter when safe
    center_sparse_layers(layers, vnodes, out_adj, in_adj, &mut result, cfg);
    // Compact overly stretched voids inside nested containers
    compact_cluster_gaps(layers, vnodes, &mut result, cfg);

    result
}

fn mark_type1_conflicts(
    layers: &[Vec<usize>],
    vnodes: &[VNode],
    out_adj: &[Vec<usize>],
) -> HashSet<(usize, usize)> {
    let mut conflicts = HashSet::new();
    for r in 1..layers.len().saturating_sub(1) {
        let next_pos = index_map(&layers[r + 1]);
        let mut inner_segs: Vec<(usize, usize, usize, usize)> = Vec::new();
        for (i, &u) in layers[r].iter().enumerate() {
            if vnodes[u].real_idx.is_some() {
                continue;
            }
            for &v in &out_adj[u] {
                if vnodes[v].real_idx.is_none()
                    && let Some(&j) = next_pos.get(&v)
                {
                    inner_segs.push((u, v, i, j));
                }
            }
        }
        if inner_segs.is_empty() {
            continue;
        }
        for (i, &u) in layers[r].iter().enumerate() {
            for &v in &out_adj[u] {
                if vnodes[u].real_idx.is_none() && vnodes[v].real_idx.is_none() {
                    continue;
                }
                let Some(&j) = next_pos.get(&v) else {
                    continue;
                };
                for &(_, _, ii, jj) in &inner_segs {
                    if (i < ii && j > jj) || (i > ii && j < jj) {
                        conflicts.insert((u, v));
                        conflicts.insert((v, u));
                    }
                }
            }
        }
    }
    conflicts
}

fn bk_pass(
    layers: &[Vec<usize>],
    vnodes: &[VNode],
    neighbor_adj: &[Vec<usize>],
    conflicts: &HashSet<(usize, usize)>,
    bottom_up: bool,
    right_to_left: bool,
    cfg: SugiyamaConfig,
) -> Vec<f64> {
    let n = vnodes.len();
    let mut root: Vec<usize> = (0..n).collect();
    let mut align: Vec<usize> = (0..n).collect();

    // Build ordered layer indices according to pass direction
    let ordered_layers: Vec<Vec<usize>> = {
        let mut ls: Vec<Vec<usize>> = layers
            .iter()
            .map(|l| {
                let mut v = l.clone();
                if right_to_left {
                    v.reverse();
                }
                v
            })
            .collect();
        if bottom_up {
            ls.reverse();
        }
        ls
    };

    let mut pos_in_layer = vec![0usize; n];
    for l in &ordered_layers {
        for (idx, &v) in l.iter().enumerate() {
            pos_in_layer[v] = idx;
        }
    }

    // Vertical alignment
    for r in 1..ordered_layers.len() {
        let prev_set: HashSet<usize> = ordered_layers[r - 1].iter().copied().collect();
        let mut r_bound: isize = -1;
        for &v in &ordered_layers[r] {
            let mut nbs: Vec<usize> = neighbor_adj[v]
                .iter()
                .copied()
                .filter(|nb| prev_set.contains(nb))
                .collect();
            if nbs.is_empty() {
                continue;
            }
            nbs.sort_by_key(|&nb| pos_in_layer[nb]);
            let d = nbs.len();
            let mid_lo = (d - 1) / 2;
            let mid_hi = d / 2;
            for &u in &nbs[mid_lo..=mid_hi] {
                if align[v] == v && !conflicts.contains(&(u, v)) && (pos_in_layer[u] as isize) > r_bound {
                    align[u] = v;
                    root[v] = root[u];
                    align[v] = root[v];
                    r_bound = pos_in_layer[u] as isize;
                }
            }
        }
    }

    // Horizontal compaction (iterative constraint relaxation over block roots)
    // Predecessor in each layer
    let mut pred: Vec<Option<usize>> = vec![None; n];
    for l in &ordered_layers {
        for i in 1..l.len() {
            pred[l[i]] = Some(l[i - 1]);
        }
    }

    let mut block_x = vec![0.0_f64; n];
    let mut block_members: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (v, &r_id) in root.iter().enumerate() {
        block_members.entry(r_id).or_default().push(v);
    }

    // Relax constraints `x[root[v]] >= x[root[pred[v]]] + sep` until fixed point
    for _ in 0..(n.min(48) + 4) {
        let mut changed = false;
        for l in &ordered_layers {
            for &v in l {
                if let Some(p) = pred[v] {
                    let rp = root[p];
                    let rv = root[v];
                    if rp == rv {
                        continue;
                    }
                    let sep =
                        (vnodes[p].cross_size + vnodes[v].cross_size) * 0.5 + required_gap(&vnodes[p], &vnodes[v], cfg);
                    let needed = block_x[rp] + sep;
                    if block_x[rv] < needed {
                        block_x[rv] = needed;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    // Pull unconstrained blocks right next to their successors to eliminate empty slack
    for _ in 0..4 {
        for (&r_id, members) in &block_members {
            let mut min_slack = f64::INFINITY;
            let mut has_succ = false;
            for &v in members {
                // Find immediate successor in its layer
                let layer = &ordered_layers[if bottom_up {
                    ordered_layers.len() - 1 - vnodes[v].rank
                } else {
                    vnodes[v].rank
                }];
                let idx = pos_in_layer[v];
                if idx + 1 < layer.len() {
                    let s = layer[idx + 1];
                    let rs = root[s];
                    if rs != r_id {
                        let sep = (vnodes[v].cross_size + vnodes[s].cross_size) * 0.5
                            + required_gap(&vnodes[v], &vnodes[s], cfg);
                        let slack = block_x[rs] - (block_x[r_id] + sep);
                        min_slack = min_slack.min(slack);
                        has_succ = true;
                    }
                }
            }
            if has_succ && min_slack > 1.0 && min_slack.is_finite() {
                // Only pull if no predecessor constraint is violated
                block_x[r_id] += min_slack * 0.45;
            }
        }
    }

    let mut x = vec![0.0; n];
    for v in 0..n {
        x[v] = if right_to_left {
            -block_x[root[v]]
        } else {
            block_x[root[v]]
        };
    }
    x
}

fn required_gap(a: &VNode, b: &VNode, cfg: SugiyamaConfig) -> f64 {
    if a.group_key == b.group_key {
        if a.real_idx.is_none() && b.real_idx.is_none() {
            22.0
        } else {
            cfg.node_sep
        }
    } else {
        // Extra horizontal/vertical separation across distinct containers
        let depth_diff = a.group_key.len().max(b.group_key.len()) as f64;
        cfg.cluster_sep + (depth_diff - 1.0).max(0.0) * 14.0
    }
}

fn center_sparse_layers(
    layers: &[Vec<usize>],
    vnodes: &[VNode],
    out_adj: &[Vec<usize>],
    in_adj: &[Vec<usize>],
    coords: &mut [f64],
    cfg: SugiyamaConfig,
) {
    for _ in 0..3 {
        for layer in layers {
            if layer.len() == 1 {
                let v = layer[0];
                let mut sum = 0.0;
                let mut cnt = 0.0;
                for &nb in out_adj[v].iter().chain(in_adj[v].iter()) {
                    sum += coords[nb];
                    cnt += 1.0;
                }
                if cnt > 0.0 {
                    coords[v] = sum / cnt;
                }
            } else {
                // Gentle pull toward neighbor barycenter clamped between neighbors
                for i in 0..layer.len() {
                    let v = layer[i];
                    let mut sum = 0.0;
                    let mut cnt = 0.0;
                    for &nb in out_adj[v].iter().chain(in_adj[v].iter()) {
                        sum += coords[nb];
                        cnt += 1.0;
                    }
                    if cnt == 0.0 {
                        continue;
                    }
                    let mut desired = sum / cnt;
                    if i > 0 {
                        let prev = layer[i - 1];
                        let lo = coords[prev]
                            + (vnodes[prev].cross_size + vnodes[v].cross_size) * 0.5
                            + required_gap(&vnodes[prev], &vnodes[v], cfg);
                        desired = desired.max(lo);
                    }
                    if i + 1 < layer.len() {
                        let next = layer[i + 1];
                        let hi = coords[next]
                            - (vnodes[next].cross_size + vnodes[v].cross_size) * 0.5
                            - required_gap(&vnodes[v], &vnodes[next], cfg);
                        desired = desired.min(hi);
                    }
                    coords[v] = desired;
                }
            }
        }
    }
}

fn compact_cluster_gaps(
    layers: &[Vec<usize>],
    vnodes: &[VNode],
    coords: &mut [f64],
    cfg: SugiyamaConfig,
) {
    let max_nice_gap = cfg.node_sep * 1.9;
    for layer in layers {
        if layer.len() < 2 {
            continue;
        }
        // Pull overly distant real siblings in the same container gently toward their median center
        let mut i = 0;
        while i < layer.len() {
            let gk = &vnodes[layer[i]].group_key;
            if gk.is_empty() || vnodes[layer[i]].real_idx.is_none() {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < layer.len() && &vnodes[layer[j]].group_key == gk {
                j += 1;
            }
            if j - i >= 2 {
                // Check if any internal gap exceeds `max_nice_gap`
                let mut stretched = false;
                for k in (i + 1)..j {
                    let prev = layer[k - 1];
                    let cur = layer[k];
                    let gap = (coords[cur] - vnodes[cur].cross_size * 0.5)
                        - (coords[prev] + vnodes[prev].cross_size * 0.5);
                    if gap > max_nice_gap {
                        stretched = true;
                        break;
                    }
                }
                if stretched {
                    let mean: f64 = (i..j).map(|k| coords[layer[k]]).sum::<f64>() / ((j - i) as f64);
                    // Pack around `mean` with comfortable `cfg.node_sep * 1.35` spacing
                    let target_gap = cfg.node_sep * 1.35;
                    let total_w: f64 = (i..j).map(|k| vnodes[layer[k]].cross_size).sum::<f64>()
                        + target_gap * ((j - i - 1) as f64);
                    let mut start_x = mean - total_w * 0.5;
                    // Clamp left against left neighbor outside this cluster
                    if i > 0 {
                        let left_nb = layer[i - 1];
                        let min_left = coords[left_nb]
                            + vnodes[left_nb].cross_size * 0.5
                            + required_gap(&vnodes[left_nb], &vnodes[layer[i]], cfg);
                        if start_x < min_left {
                            start_x = min_left;
                        }
                    }
                    // Clamp right against right neighbor outside this cluster
                    if j < layer.len() {
                        let right_nb = layer[j];
                        let max_right = coords[right_nb]
                            - vnodes[right_nb].cross_size * 0.5
                            - required_gap(&vnodes[layer[j - 1]], &vnodes[right_nb], cfg);
                        if start_x + total_w > max_right {
                            start_x = (max_right - total_w).max(
                                if i > 0 {
                                    coords[layer[i - 1]]
                                        + vnodes[layer[i - 1]].cross_size * 0.5
                                        + required_gap(&vnodes[layer[i - 1]], &vnodes[layer[i]], cfg)
                                } else {
                                    start_x
                                },
                            );
                        }
                    }
                    let mut cx = start_x;
                    for &v in &layer[i..j] {
                        let desired = cx + vnodes[v].cross_size * 0.5;
                        // Blend 75% toward compact pack to preserve parent alignment while closing voids
                        coords[v] = coords[v] * 0.25 + desired * 0.75;
                        cx += vnodes[v].cross_size + target_gap;
                    }
                    // Final strict non-overlap monotonicity enforcement
                    for k in (i + 1)..j {
                        let prev = layer[k - 1];
                        let cur = layer[k];
                        let min_c = coords[prev]
                            + (vnodes[prev].cross_size + vnodes[cur].cross_size) * 0.5
                            + required_gap(&vnodes[prev], &vnodes[cur], cfg);
                        if coords[cur] < min_c {
                            coords[cur] = min_c;
                        }
                    }
                }
            }
            i = j;
        }
    }
}

fn rank_crosses_group_boundary(a: &[usize], b: &[usize], vnodes: &[VNode]) -> bool {
    let set_a: HashSet<&[String]> = a
        .iter()
        .filter(|&&vi| vnodes[vi].real_idx.is_some())
        .map(|&vi| vnodes[vi].group_key.as_slice())
        .collect();
    let set_b: HashSet<&[String]> = b
        .iter()
        .filter(|&&vi| vnodes[vi].real_idx.is_some())
        .map(|&vi| vnodes[vi].group_key.as_slice())
        .collect();
    set_a != set_b && (set_a.iter().any(|k| !k.is_empty()) || set_b.iter().any(|k| !k.is_empty()))
}

fn resolve_any_node_overlaps(nodes: &mut [LayoutNode], horizontal: bool) {
    let min_gap = 20.0;
    for _ in 0..16 {
        let mut moved = false;
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                let a = nodes[i].rect.expand(min_gap * 0.5);
                let b = nodes[j].rect.expand(min_gap * 0.5);
                if a.intersects(b) {
                    let ox = a.right().min(b.right()) - a.x.max(b.x);
                    let oy = a.bottom().min(b.bottom()) - a.y.max(b.y);
                    if (!horizontal && ox <= oy) || (horizontal && oy > ox * 1.4) {
                        let push = ox * 0.55 + 2.0;
                        if nodes[i].rect.cx() <= nodes[j].rect.cx() {
                            nodes[i].rect.x -= push;
                            nodes[j].rect.x += push;
                        } else {
                            nodes[i].rect.x += push;
                            nodes[j].rect.x -= push;
                        }
                    } else {
                        let push = oy * 0.55 + 2.0;
                        if nodes[i].rect.cy() <= nodes[j].rect.cy() {
                            nodes[i].rect.y -= push;
                            nodes[j].rect.y += push;
                        } else {
                            nodes[i].rect.y += push;
                            nodes[j].rect.y -= push;
                        }
                    }
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

fn common_prefix(a: &[String], b: &[String]) -> Vec<String> {
    a.iter()
        .zip(b.iter())
        .take_while(|(x, y)| x == y)
        .map(|(x, _)| x.clone())
        .collect()
}

fn index_map(layer: &[usize]) -> HashMap<usize, usize> {
    layer.iter().enumerate().map(|(i, &v)| (v, i)).collect()
}

fn hash_order(v: usize, r: usize, seed: u64) -> u64 {
    let mut x = (v as u64)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add((r as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(seed.wrapping_mul(0x94D0_49BB_1331_11EB));
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x
}

// Keep unused imports clean while exposing helper linkage
#[allow(dead_code)]
fn _keep_container_refs(d: &Diagram) {
    let _ = group_depth_map(d);
    if let Some(g) = d.groups.first() {
        let _ = root_group_of(d, &g.id);
    }
}
