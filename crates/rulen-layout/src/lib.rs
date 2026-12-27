//! Layout engines, orthogonal router, and quantitative quality evaluator for `rulen`.

pub mod charts;
pub mod containers;
pub mod diff;
pub mod eval;
pub mod grid;
pub mod metrics;
pub mod mindmap;
pub mod roadmap;
pub mod routing;
pub mod sequence;
pub mod sugiyama;

pub use diff::{diff_diagrams, DiffSummary, EdgeDiffEntry, ModifiedNodeDiff};
pub use eval::{evaluate_scene, layout_autofix};

use rulen_ast::{
    Diagram, DiagramKind, EdgeStyle, LayoutEdge, LayoutGroup, LayoutNode, LayoutScene, LegendItem,
    Point, Tone,
};

use crate::charts::{layout_pie, layout_quadrant};
use crate::grid::layout_grid;
use crate::mindmap::layout_mindmap;
use crate::roadmap::{layout_gantt, layout_timeline};
use crate::routing::route_edges;
use crate::sequence::layout_sequence;
use crate::sugiyama::{run_sugiyama, SugiyamaConfig};

pub fn layout(diagram: &Diagram, seed: u64) -> LayoutScene {
    match diagram.kind {
        DiagramKind::Sequence => return layout_sequence(diagram, seed),
        DiagramKind::Grid => return layout_grid(diagram, seed),
        DiagramKind::Timeline => return layout_timeline(diagram, seed),
        DiagramKind::Gantt => return layout_gantt(diagram, seed),
        DiagramKind::Mindmap => return layout_mindmap(diagram, seed),
        DiagramKind::Pie => return layout_pie(diagram, seed),
        DiagramKind::Quadrant => return layout_quadrant(diagram, seed),
        _ => {}
    }

    let mut cfg = SugiyamaConfig::for_seed(seed);
    match diagram.kind {
        DiagramKind::Er => {
            cfg.node_sep += 26.0;
            cfg.rank_sep += 26.0;
        }
        DiagramKind::State => {
            cfg.node_sep += 14.0;
            cfg.rank_sep += 14.0;
        }
        _ => {}
    }

    let res = run_sugiyama(diagram, cfg);
    let edges = route_edges(
        diagram,
        &res.nodes,
        &res.groups,
        &res.resolved_edges,
        &res.reversed_edges,
        &res.self_loop_edges,
        &res.edge_waypoints,
    );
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

    let legend_items = if diagram.legend {
        if diagram.metadata.get("rulen_mode").map(String::as_str) == Some("diff") {
            vec![
                LegendItem {
                    label: "+ Added".into(),
                    tone: Tone::Success,
                    edge_style: Some(EdgeStyle::Solid),
                },
                LegendItem {
                    label: "- Removed".into(),
                    tone: Tone::Danger,
                    edge_style: Some(EdgeStyle::Dashed),
                },
                LegendItem {
                    label: "~ Modified".into(),
                    tone: Tone::Warning,
                    edge_style: Some(EdgeStyle::Solid),
                },
                LegendItem {
                    label: "Unchanged".into(),
                    tone: Tone::Muted,
                    edge_style: None,
                },
            ]
        } else {
            collect_auto_legend(&nodes, &edges)
        }
    } else {
        Vec::new()
    };
    let legend_extra_h = if legend_items.is_empty() { 0.0 } else { 52.0 };
    let min_legend_w = if legend_items.is_empty() {
        0.0
    } else {
        (legend_items.len() as f64) * 124.0 + 72.0
    };

    let width = ((max_x - min_x) + margin_x * 2.0)
        .max(min_title_w)
        .max(min_legend_w)
        .ceil();
    let height = ((max_y - min_y) + margin_top + margin_bottom + legend_extra_h).ceil();

    LayoutScene {
        kind: diagram.kind,
        title: diagram.title.clone(),
        subtitle: diagram.subtitle.clone(),
        width,
        height,
        header_height,
        sketch: diagram.sketch,
        legend_items,
        groups,
        nodes,
        edges,
        lifelines: Vec::new(),
        activations: Vec::new(),
        seq_blocks: Vec::new(),
        dividers: Vec::new(),
        notes: Vec::new(),
        timeline_sections: Vec::new(),
        timeline_cols: Vec::new(),
        gantt: None,
        pie: None,
        quadrant: None,
        seed_used: seed,
    }
}

pub(crate) fn collect_auto_legend(nodes: &[LayoutNode], edges: &[LayoutEdge]) -> Vec<LegendItem> {
    let mut items = Vec::new();
    let has_style = |st: EdgeStyle| edges.iter().any(|e| e.style == st);
    if has_style(EdgeStyle::Solid) {
        items.push(LegendItem {
            label: "Sync / Request".into(),
            tone: Tone::Neutral,
            edge_style: Some(EdgeStyle::Solid),
        });
    }
    if has_style(EdgeStyle::Dashed) {
        items.push(LegendItem {
            label: "Async / Event".into(),
            tone: Tone::Warning,
            edge_style: Some(EdgeStyle::Dashed),
        });
    }
    if has_style(EdgeStyle::Dotted) {
        items.push(LegendItem {
            label: "Telemetry / Trace".into(),
            tone: Tone::Muted,
            edge_style: Some(EdgeStyle::Dotted),
        });
    }
    if has_style(EdgeStyle::Thick) {
        items.push(LegendItem {
            label: "Critical Path".into(),
            tone: Tone::Primary,
            edge_style: Some(EdgeStyle::Thick),
        });
    }
    for (tone, lbl) in [
        (Tone::Primary, "Core / Control"),
        (Tone::Accent, "Compute / Mesh"),
        (Tone::Success, "Data / Verified"),
        (Tone::Warning, "Guard / Queue"),
        (Tone::Danger, "Cache / Alert"),
    ] {
        if items.len() >= 6 {
            break;
        }
        if nodes.iter().any(|n| n.tone == tone) {
            items.push(LegendItem {
                label: lbl.into(),
                tone,
                edge_style: None,
            });
        }
    }
    items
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

    #[test]
    fn er_orthogonal_routing_clears_non_endpoint_tables_with_margin() {
        use rulen_ast::{ArrowKind, NodeShape, TableField};

        let make_tbl = |id: &str, cols: &[(&str, &str, bool, bool)], ord: usize| {
            let mut n = Node::new(id, id, ord);
            n.shape = NodeShape::Table;
            n.subtitle = Some(format!("core.{id}"));
            n.fields = cols
                .iter()
                .map(|&(name, ty, pk, fk)| TableField {
                    name: name.to_string(),
                    ty: ty.to_string(),
                    pk,
                    fk,
                    uk: false,
                    nullable: false,
                    comment: None,
                })
                .collect();
            n
        };

        // Wider intermediate `addresses` table sitting between `orders` and `shipments`
        let mut d = Diagram {
            kind: DiagramKind::Er,
            direction: Direction::Lr,
            ..Diagram::default()
        };
        d.nodes.push(make_tbl(
            "orders",
            &[("id", "uuid", true, false), ("total_cents", "bigint", false, false)],
            0,
        ));
        d.nodes.push(make_tbl(
            "addresses",
            &[
                ("id", "uuid", true, false),
                ("order_id", "uuid", false, true),
                ("full_international_shipping_street_address", "varchar(255)", false, false),
            ],
            1,
        ));
        d.nodes.push(make_tbl(
            "shipments",
            &[
                ("id", "uuid", true, false),
                ("order_id", "uuid", false, true),
                ("address_id", "uuid", false, true),
            ],
            2,
        ));
        let mut e1 = Edge::new(0, "orders", "addresses");
        e1.start_arrow = ArrowKind::CrowOne;
        e1.end_arrow = ArrowKind::CrowZeroMany;
        let mut e2 = Edge::new(1, "addresses", "shipments");
        e2.start_arrow = ArrowKind::CrowOne;
        e2.end_arrow = ArrowKind::CrowZeroMany;
        let mut e3 = Edge::new(2, "orders", "shipments");
        e3.start_arrow = ArrowKind::CrowOne;
        e3.end_arrow = ArrowKind::CrowZeroOne;
        d.edges.extend([e1, e2, e3]);

        let scene = layout(&d, 0);
        let ev = evaluate_scene(&scene);
        assert_eq!(ev.node_overlaps, 0);
        assert_eq!(ev.edge_node_crossings, 0, "ER connector clipped a non-endpoint table!");

        // Also assert every ER connector maintains >= 4px clearance from non-endpoint table borders
        // and never attaches inside a table header band
        for e in &scene.edges {
            for w in e.points.windows(2) {
                let (a, b) = (w[0], w[1]);
                for n in &scene.nodes {
                    if n.id == e.from || n.id == e.to {
                        continue;
                    }
                    let expanded = n.rect.expand(4.0);
                    let hits_x = a.x.max(b.x) > expanded.x && a.x.min(b.x) < expanded.right();
                    let hits_y = a.y.max(b.y) > expanded.y && a.y.min(b.y) < expanded.bottom();
                    assert!(
                        !(hits_x && hits_y),
                        "edge {}->{} grazed non-endpoint table {}",
                        e.from,
                        e.to,
                        n.id
                    );
                }
            }
            for (ep_id, pt) in [(&e.from, e.points.first()), (&e.to, e.points.last())] {
                if let (Some(n), Some(p)) = (scene.nodes.iter().find(|x| &x.id == ep_id), pt) {
                    let hdr_h = if n.subtitle.is_some() { 50.0 } else { 38.0 };
                    assert!(
                        p.y >= n.rect.y + hdr_h,
                        "ER connector on {} landed inside table header (y={:.1} < {:.1})",
                        n.id,
                        p.y,
                        n.rect.y + hdr_h
                    );
                }
            }
        }
    }

    #[test]
    fn mindmap_bilateral_layout_has_zero_overlaps_and_smooth_beziers() {
        let mut d = Diagram {
            kind: DiagramKind::Mindmap,
            title: Some("Bilateral Mindmap".into()),
            ..Diagram::default()
        };
        let mut root = Node::new("root", "AI Core", 0);
        root.shape = rulen_ast::NodeShape::Circle;
        root.tone = Tone::Primary;
        d.nodes.push(root);

        for (bi, tone) in [Tone::Accent, Tone::Success, Tone::Warning, Tone::Info]
            .into_iter()
            .enumerate()
        {
            let bid = format!("b{bi}");
            let mut b = Node::new(&bid, format!("Branch {bi}"), d.nodes.len());
            b.shape = rulen_ast::NodeShape::Rounded;
            b.tone = tone;
            d.nodes.push(b);
            let mut e = Edge::new(d.edges.len(), "root", &bid);
            e.end_arrow = rulen_ast::ArrowKind::None;
            e.tone = tone;
            d.edges.push(e);

            for li in 0..2 {
                let lid = format!("b{bi}_l{li}");
                let mut l = Node::new(&lid, format!("Leaf {bi}.{li}"), d.nodes.len());
                l.shape = if li == 0 {
                    rulen_ast::NodeShape::Bang
                } else {
                    rulen_ast::NodeShape::Cloud
                };
                l.tone = tone;
                d.nodes.push(l);
                let mut le = Edge::new(d.edges.len(), &bid, &lid);
                le.end_arrow = rulen_ast::ArrowKind::None;
                le.tone = tone;
                d.edges.push(le);
            }
        }

        let scene = layout(&d, 0);
        let ev = evaluate_scene(&scene);
        assert_eq!(ev.node_overlaps, 0);
        assert_eq!(ev.edge_crossings, 0);
        assert_eq!(ev.edge_node_crossings, 0);
        assert!(ev.score >= 95.0, "mindmap score too low: {}", ev.score);

        // Verify bilateral split: limbs appear on BOTH right and left of root
        let root_cx = scene.nodes[0].rect.cx();
        assert!(scene.nodes.iter().any(|n| n.rect.cx() > root_cx + 40.0));
        assert!(scene.nodes.iter().any(|n| n.rect.cx() < root_cx - 40.0));

        // Verify smooth 4-point cubic Bezier links
        assert_eq!(scene.edges.len(), 12);
        assert!(scene.edges.iter().all(|e| e.is_bezier && e.points.len() == 4));
    }

    #[test]
    fn semantic_diff_classifies_added_removed_modified_and_unchanged_cleanly() {
        let mut old = Diagram::default();
        old.nodes.push(Node::new("a", "Client", 0));
        old.nodes.push(Node::new("b", "API v1", 1));
        old.nodes.push(Node::new("c", "Old Cache", 2));
        old.edges.push(Edge::new(0, "a", "b"));
        old.edges.push(Edge::new(1, "b", "c"));

        let mut new = Diagram::default();
        new.nodes.push(Node::new("a", "Client", 0));
        let mut b2 = Node::new("b", "API v2", 1);
        b2.shape = rulen_ast::NodeShape::Hexagon;
        new.nodes.push(b2);
        new.nodes.push(Node::new("d", "Redis HA", 2));
        let mut e0 = Edge::new(0, "a", "b");
        e0.label = Some("mTLS".into());
        new.edges.push(e0);
        new.edges.push(Edge::new(1, "b", "d"));

        let (merged, summary) = diff_diagrams(&old, &new);
        assert_eq!(summary.nodes_added, vec!["d"]);
        assert_eq!(summary.nodes_removed, vec!["c"]);
        assert_eq!(summary.nodes_unchanged, vec!["a"]);
        assert_eq!(summary.nodes_modified.len(), 1);
        assert_eq!(summary.nodes_modified[0].id, "b");
        assert_eq!(summary.edges_added.len(), 1);
        assert_eq!(summary.edges_removed.len(), 1);
        assert_eq!(summary.edges_modified.len(), 1);
        assert!(merged.legend);
        assert!(merged.find_node("c").unwrap().custom_dashed);
        assert_eq!(merged.find_node("d").unwrap().tone, Tone::Success);
        assert_eq!(merged.find_node("b").unwrap().tone, Tone::Warning);
        assert_eq!(merged.find_node("a").unwrap().tone, Tone::Muted);

        let scene = layout(&merged, 0);
        assert_eq!(scene.legend_items.len(), 4);
        let ev = evaluate_scene(&scene);
        assert_eq!(ev.node_overlaps, 0);
        assert!(ev.score >= 95.0, "diff score too low: {}", ev.score);
    }

    #[test]
    fn quadrant_anti_overlap_places_clustered_points_without_label_overlap() {
        let spec = rulen_ast::QuadrantSpec {
            x_low: "Low".into(),
            x_high: "High".into(),
            y_low: "Simple".into(),
            y_high: "Advanced".into(),
            q1: "Leaders".into(),
            q2: "Challengers".into(),
            q3: "Niche".into(),
            q4: "Visionaries".into(),
            points: vec![
                rulen_ast::QuadrantPoint { label: "Alpha".into(), x: 0.56, y: 0.56, radius: None, custom_color: None },
                rulen_ast::QuadrantPoint { label: "Beta".into(), x: 0.58, y: 0.57, radius: None, custom_color: None },
                rulen_ast::QuadrantPoint { label: "Gamma".into(), x: 0.55, y: 0.60, radius: None, custom_color: None },
                rulen_ast::QuadrantPoint { label: "Delta".into(), x: 0.60, y: 0.54, radius: None, custom_color: None },
            ],
        };
        let d = Diagram {
            kind: DiagramKind::Quadrant,
            title: Some("Clustered Quadrant".into()),
            quadrant: Some(spec),
            ..Diagram::default()
        };
        let scene = layout(&d, 0);
        let ev = evaluate_scene(&scene);
        assert_eq!(ev.label_overlaps, 0, "clustered quadrant labels overlapped!");
        assert_eq!(ev.score, 100.0);
    }
}
