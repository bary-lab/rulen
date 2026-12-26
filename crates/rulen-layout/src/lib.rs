//! Layout engines, orthogonal router, and quantitative quality evaluator for `rulen`.

pub mod containers;
pub mod metrics;
pub mod sugiyama;

use std::collections::HashMap;

use rulen_ast::{Diagram, LayoutEdge, LayoutGroup, LayoutNode, LayoutScene, Point};

use crate::sugiyama::{run_sugiyama, SugiyamaConfig};

pub fn layout(diagram: &Diagram, seed: u64) -> LayoutScene {
    let cfg = SugiyamaConfig::for_seed(seed);
    let res = run_sugiyama(diagram, cfg);
    let node_map: HashMap<&str, &LayoutNode> = res
        .nodes
        .iter()
        .map(|n| (n.id.as_str(), n))
        .collect();

    let mut edges = Vec::new();
    for &(eidx, ref from_id, ref to_id) in &res.resolved_edges {
        let e = &diagram.edges[eidx];
        let (Some(u), Some(v)) = (node_map.get(from_id.as_str()), node_map.get(to_id.as_str()))
        else {
            continue;
        };
        edges.push(LayoutEdge {
            id: e.id,
            from: from_id.clone(),
            to: to_id.clone(),
            label: e.label.clone(),
            label_lines: e.label.clone().into_iter().collect(),
            label_rect: None,
            style: e.style,
            start_arrow: e.start_arrow,
            end_arrow: e.end_arrow,
            tone: e.tone,
            points: vec![u.rect.center(), v.rect.center()],
            corner_radius: 10.0,
            is_self_loop: res.self_loop_edges.contains(&eidx),
            is_back_edge: res.reversed_edges.contains(&eidx),
        });
    }

    finalize_scene(diagram, res.nodes, res.groups, edges, seed)
}

pub(crate) fn finalize_scene(
    diagram: &Diagram,
    mut nodes: Vec<LayoutNode>,
    mut groups: Vec<LayoutGroup>,
    mut edges: Vec<LayoutEdge>,
    seed: u64,
) -> LayoutScene {
    let header_height = match (&diagram.title, &diagram.subtitle) {
        (Some(_), Some(_)) => 68.0,
        (Some(_), None) => 46.0,
        _ => 0.0,
    };

    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;

    for n in &nodes {
        min_x = min_x.min(n.rect.x);
        min_y = min_y.min(n.rect.y);
        max_x = max_x.max(n.rect.right());
        max_y = max_y.max(n.rect.bottom());
    }
    for g in &groups {
        min_x = min_x.min(g.rect.x);
        min_y = min_y.min(g.rect.y);
        max_x = max_x.max(g.rect.right());
        max_y = max_y.max(g.rect.bottom());
    }
    for e in &edges {
        for p in &e.points {
            min_x = min_x.min(p.x - 10.0);
            min_y = min_y.min(p.y - 10.0);
            max_x = max_x.max(p.x + 10.0);
            max_y = max_y.max(p.y + 10.0);
        }
        if let Some(lr) = e.label_rect {
            min_x = min_x.min(lr.x);
            min_y = min_y.min(lr.y);
            max_x = max_x.max(lr.right());
            max_y = max_y.max(lr.bottom());
        }
    }

    if !min_x.is_finite() {
        min_x = 0.0;
        min_y = 0.0;
        max_x = 320.0;
        max_y = 180.0;
    }

    let margin_x = 44.0;
    let margin_top = 36.0 + header_height;
    let margin_bottom = 42.0;

    let dx = margin_x - min_x;
    let dy = margin_top - min_y;

    for n in &mut nodes {
        n.rect.x += dx;
        n.rect.y += dy;
    }
    for g in &mut groups {
        g.rect.x += dx;
        g.rect.y += dy;
        g.header_rect.x += dx;
        g.header_rect.y += dy;
    }
    for e in &mut edges {
        for p in &mut e.points {
            *p = Point::new(p.x + dx, p.y + dy);
        }
        if let Some(ref mut lr) = e.label_rect {
            lr.x += dx;
            lr.y += dy;
        }
    }

    let min_title_w = diagram
        .title
        .as_deref()
        .map(|t| metrics::measure_line(t, 20.0, true, false) + 96.0)
        .unwrap_or(0.0);

    let width = ((max_x - min_x) + margin_x * 2.0).max(min_title_w).ceil();
    let height = ((max_y - min_y) + margin_top + margin_bottom).ceil();

    LayoutScene {
        kind: diagram.kind,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        width,
        height,
        header_height,
        groups,
        nodes,
        edges,
        lifelines: Vec::new(),
        activations: Vec::new(),
        seq_blocks: Vec::new(),
        notes: Vec::new(),
        seed_used: seed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rulen_ast::{Direction, Edge, Group, Node};

    #[test]
    fn sugiyama_lays_out_cyclic_nested_graph_without_overlap() {
        let mut d = Diagram {
            direction: Direction::Tb,
            ..Diagram::default()
        };
        d.groups.push(Group::new("vpc", "AWS VPC", 0));
        let mut inner = Group::new("k8s", "EKS Cluster", 1);
        inner.parent = Some("vpc".to_string());
        d.groups.push(inner);

        d.nodes.push(Node::new("cdn", "Edge CDN", 0));
        let mut n1 = Node::new("api", "Order API", 1);
        n1.parent = Some("k8s".to_string());
        let mut n2 = Node::new("pay", "Payment Service", 2);
        n2.parent = Some("k8s".to_string());
        let mut n3 = Node::new("db", "Postgres", 3);
        n3.parent = Some("vpc".to_string());
        d.nodes.extend([n1, n2, n3]);

        d.edges.push(Edge::new(0, "cdn", "api"));
        d.edges.push(Edge::new(1, "api", "pay"));
        d.edges.push(Edge::new(2, "pay", "api")); // cycle!
        d.edges.push(Edge::new(3, "pay", "db"));
        d.edges.push(Edge::new(4, "api", "api")); // self-loop!

        let scene = layout(&d, 0);
        assert_eq!(scene.nodes.len(), 4);
        assert_eq!(scene.groups.len(), 2);
        // Zero node-node overlaps
        for i in 0..scene.nodes.len() {
            for j in (i + 1)..scene.nodes.len() {
                assert!(
                    !scene.nodes[i].rect.intersects(scene.nodes[j].rect),
                    "nodes {} and {} overlap",
                    scene.nodes[i].id,
                    scene.nodes[j].id
                );
            }
        }
        // Outer group strictly encloses inner group
        let vpc = scene.groups.iter().find(|g| g.id == "vpc").unwrap();
        let k8s = scene.groups.iter().find(|g| g.id == "k8s").unwrap();
        assert!(vpc.rect.x <= k8s.rect.x);
        assert!(vpc.rect.y <= k8s.rect.y);
        assert!(vpc.rect.right() >= k8s.rect.right());
        assert!(vpc.rect.bottom() >= k8s.rect.bottom());
    }
}
