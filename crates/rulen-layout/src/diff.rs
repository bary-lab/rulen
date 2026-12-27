//! Semantic architecture diff engine (`rulen diff <old> <new>`).
//! Compares two parsed diagrams across nodes (ID/label/shape/group/style) and edges
//! (from/to/label/style/arrows), producing a unified diff `Diagram` with visual diff
//! semantics (`+` emerald added, `-` coral dashed removed, `~` amber modified, muted unchanged)
//! plus a structured `DiffSummary` for JSON reporting.

use std::collections::{HashMap, HashSet};

use rulen_ast::{Diagram, DiagramKind, Edge, EdgeStyle, Group, Node, Tone};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifiedNodeDiff {
    pub id: String,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeDiffEntry {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub changes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiffSummary {
    pub nodes_added: Vec<String>,
    pub nodes_removed: Vec<String>,
    pub nodes_modified: Vec<ModifiedNodeDiff>,
    pub nodes_unchanged: Vec<String>,
    pub edges_added: Vec<EdgeDiffEntry>,
    pub edges_removed: Vec<EdgeDiffEntry>,
    pub edges_modified: Vec<EdgeDiffEntry>,
    pub edges_unchanged: Vec<EdgeDiffEntry>,
}

/// Compute a semantic structural diff between `old` and `new` diagrams and synthesize
/// a unified visual diff `Diagram` ready for layout and rendering.
pub fn diff_diagrams(old: &Diagram, new: &Diagram) -> (Diagram, DiffSummary) {
    let mut summary = DiffSummary::default();

    let old_nodes: HashMap<&str, &Node> = old.nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    let new_nodes: HashMap<&str, &Node> = new.nodes.iter().map(|n| (n.id.as_str(), n)).collect();

    let mut merged = Diagram {
        kind: match new.kind {
            DiagramKind::Sequence | DiagramKind::Timeline | DiagramKind::Gantt | DiagramKind::Pie | DiagramKind::Quadrant => {
                DiagramKind::Flow
            }
            k => k,
        },
        direction: new.direction,
        routing: new.routing,
        theme: new.theme.clone().or_else(|| old.theme.clone()),
        sketch: new.sketch,
        legend: true,
        ..Diagram::default()
    };
    merged
        .metadata
        .insert("rulen_mode".to_string(), "diff".to_string());

    // 1. Reconcile groups (new groups + removed old groups that still hold removed nodes)
    let old_groups: HashMap<&str, &Group> = old.groups.iter().map(|g| (g.id.as_str(), g)).collect();
    let new_groups: HashMap<&str, &Group> = new.groups.iter().map(|g| (g.id.as_str(), g)).collect();
    let mut seen_groups: HashSet<String> = HashSet::new();

    for g in &new.groups {
        let mut ng = g.clone();
        ng.order = merged.groups.len();
        if !old_groups.contains_key(g.id.as_str()) {
            ng.tone = Tone::Success;
            ng.badge = Some(match ng.badge {
                Some(b) => format!("+ {b}"),
                None => "+ NEW".to_string(),
            });
        } else {
            ng.tone = Tone::Muted;
        }
        seen_groups.insert(ng.id.clone());
        merged.groups.push(ng);
    }

    // Keep removed groups if any removed node belongs to them
    let removed_node_parents: HashSet<&str> = old
        .nodes
        .iter()
        .filter(|n| !new_nodes.contains_key(n.id.as_str()))
        .filter_map(|n| n.parent.as_deref())
        .collect();
    for g in &old.groups {
        if !new_groups.contains_key(g.id.as_str())
            && !seen_groups.contains(&g.id)
            && removed_node_parents.contains(g.id.as_str())
        {
            let mut rg = g.clone();
            rg.order = merged.groups.len();
            rg.tone = Tone::Danger;
            rg.dashed = true;
            rg.badge = Some(match rg.badge {
                Some(b) => format!("- {b}"),
                None => "- REMOVED".to_string(),
            });
            if rg
                .parent
                .as_deref()
                .is_some_and(|p| !seen_groups.contains(p) && !new_groups.contains_key(p))
            {
                rg.parent = None;
            }
            seen_groups.insert(rg.id.clone());
            merged.groups.push(rg);
        }
    }

    // 2. Reconcile nodes (iterate `new` first to preserve modern topology order, then removed `old`)
    for n in &new.nodes {
        let mut mn = n.clone();
        mn.order = merged.nodes.len();
        if let Some(old_n) = old_nodes.get(n.id.as_str()) {
            let changes = detect_node_changes(old_n, n);
            if changes.is_empty() {
                // Unchanged: subtly dimmed so deltas pop immediately
                mn.tone = Tone::Muted;
                mn.custom_fill = None;
                mn.custom_stroke = None;
                mn.custom_text = None;
                mn.custom_stroke_width = None;
                mn.custom_dashed = false;
                summary.nodes_unchanged.push(n.id.clone());
            } else {
                // Modified: amber highlight + `~` badge
                mn.tone = Tone::Warning;
                mn.custom_fill = None;
                mn.custom_stroke = Some("#F59E0B".to_string());
                mn.custom_text = None;
                mn.custom_stroke_width = Some(2.3);
                mn.custom_dashed = false;
                mn.badge = Some(match mn.badge {
                    Some(b) => format!("~ {b}"),
                    None => "~".to_string(),
                });
                if old_n.label != n.label && mn.subtitle.is_none() {
                    mn.subtitle = Some(format!("was: {}", old_n.label));
                }
                summary.nodes_modified.push(ModifiedNodeDiff {
                    id: n.id.clone(),
                    changes,
                });
            }
        } else {
            // Added: emerald highlight + `+` badge
            mn.tone = Tone::Success;
            mn.custom_fill = None;
            mn.custom_stroke = Some("#10B981".to_string());
            mn.custom_text = None;
            mn.custom_stroke_width = Some(2.4);
            mn.custom_dashed = false;
            mn.badge = Some(match mn.badge {
                Some(b) => format!("+ {b}"),
                None => "+".to_string(),
            });
            summary.nodes_added.push(n.id.clone());
        }
        if mn
            .parent
            .as_deref()
            .is_some_and(|p| !seen_groups.contains(p))
        {
            mn.parent = None;
        }
        merged.nodes.push(mn);
    }

    for n in &old.nodes {
        if !new_nodes.contains_key(n.id.as_str()) {
            // Removed: coral red dashed highlight + `-` badge
            let mut rn = n.clone();
            rn.order = merged.nodes.len();
            rn.tone = Tone::Danger;
            rn.custom_fill = None;
            rn.custom_stroke = Some("#F43F5E".to_string());
            rn.custom_text = None;
            rn.custom_stroke_width = Some(2.1);
            rn.custom_dashed = true;
            rn.badge = Some(match rn.badge {
                Some(b) => format!("- {b}"),
                None => "-".to_string(),
            });
            if rn
                .parent
                .as_deref()
                .is_some_and(|p| !seen_groups.contains(p))
            {
                rn.parent = None;
            }
            summary.nodes_removed.push(n.id.clone());
            merged.nodes.push(rn);
        }
    }

    // 3. Reconcile edges keyed by `(from, to, occurrence_index)`
    let old_edge_map = index_edges(&old.edges);
    let new_edge_map = index_edges(&new.edges);

    let mut new_occ: HashMap<(&str, &str), usize> = HashMap::new();
    for e in &new.edges {
        let occ = *new_occ
            .entry((e.from.as_str(), e.to.as_str()))
            .and_modify(|c| *c += 1)
            .or_insert(0);
        let key = (e.from.as_str(), e.to.as_str(), occ);
        let mut me = e.clone();
        me.id = merged.edges.len();

        if let Some(old_e) = old_edge_map.get(&key) {
            let changes = detect_edge_changes(old_e, e);
            if changes.is_empty() {
                me.tone = Tone::Muted;
                me.custom_stroke = None;
                me.custom_stroke_width = Some(1.3);
                summary.edges_unchanged.push(EdgeDiffEntry {
                    from: e.from.clone(),
                    to: e.to.clone(),
                    label: e.label.clone(),
                    changes: Vec::new(),
                });
            } else {
                me.tone = Tone::Warning;
                me.custom_stroke = Some("#F59E0B".to_string());
                me.custom_stroke_width = Some(2.2);
                me.label = Some(match (&old_e.label, &e.label) {
                    (Some(ol), Some(nl)) if ol != nl => format!("~ {ol} → {nl}"),
                    (_, Some(nl)) => format!("~ {nl}"),
                    _ => "~".to_string(),
                });
                summary.edges_modified.push(EdgeDiffEntry {
                    from: e.from.clone(),
                    to: e.to.clone(),
                    label: e.label.clone(),
                    changes,
                });
            }
        } else {
            me.tone = Tone::Success;
            me.custom_stroke = Some("#10B981".to_string());
            me.custom_stroke_width = Some(2.4);
            me.label = Some(match &e.label {
                Some(lbl) if !lbl.is_empty() => format!("+ {lbl}"),
                _ => "+".to_string(),
            });
            summary.edges_added.push(EdgeDiffEntry {
                from: e.from.clone(),
                to: e.to.clone(),
                label: e.label.clone(),
                changes: Vec::new(),
            });
        }
        merged.edges.push(me);
    }

    let mut old_occ: HashMap<(&str, &str), usize> = HashMap::new();
    for e in &old.edges {
        let occ = *old_occ
            .entry((e.from.as_str(), e.to.as_str()))
            .and_modify(|c| *c += 1)
            .or_insert(0);
        let key = (e.from.as_str(), e.to.as_str(), occ);
        if !new_edge_map.contains_key(&key) {
            let mut re = e.clone();
            re.id = merged.edges.len();
            re.tone = Tone::Danger;
            re.style = EdgeStyle::Dashed;
            re.custom_stroke = Some("#F43F5E".to_string());
            re.custom_stroke_width = Some(2.0);
            re.label = Some(match &e.label {
                Some(lbl) if !lbl.is_empty() => format!("- {lbl}"),
                _ => "-".to_string(),
            });
            summary.edges_removed.push(EdgeDiffEntry {
                from: e.from.clone(),
                to: e.to.clone(),
                label: e.label.clone(),
                changes: Vec::new(),
            });
            merged.edges.push(re);
        }
    }

    // Title & summary subtitle
    let base_title = new
        .title
        .as_deref()
        .or(old.title.as_deref())
        .unwrap_or("Architecture");
    merged.title = Some(format!("{base_title} · Semantic Diff"));
    merged.subtitle = Some(format!(
        "Nodes: +{} added, -{} removed, ~{} modified, {} unchanged  ·  Edges: +{} / -{} / ~{}",
        summary.nodes_added.len(),
        summary.nodes_removed.len(),
        summary.nodes_modified.len(),
        summary.nodes_unchanged.len(),
        summary.edges_added.len(),
        summary.edges_removed.len(),
        summary.edges_modified.len(),
    ));

    (merged, summary)
}

fn index_edges(edges: &[Edge]) -> HashMap<(&str, &str, usize), &Edge> {
    let mut occ_map: HashMap<(&str, &str), usize> = HashMap::new();
    let mut out = HashMap::with_capacity(edges.len());
    for e in edges {
        let occ = *occ_map
            .entry((e.from.as_str(), e.to.as_str()))
            .and_modify(|c| *c += 1)
            .or_insert(0);
        out.insert((e.from.as_str(), e.to.as_str(), occ), e);
    }
    out
}

fn detect_node_changes(old: &Node, new: &Node) -> Vec<String> {
    let mut changes = Vec::new();
    if old.label != new.label {
        changes.push("label".to_string());
    }
    if old.subtitle != new.subtitle {
        changes.push("subtitle".to_string());
    }
    if old.shape != new.shape {
        changes.push("shape".to_string());
    }
    if old.parent != new.parent {
        changes.push("group".to_string());
    }
    if old.icon != new.icon
        || old.tone != new.tone
        || old.custom_fill != new.custom_fill
        || old.custom_stroke != new.custom_stroke
        || old.custom_dashed != new.custom_dashed
    {
        changes.push("style".to_string());
    }
    if old.fields != new.fields {
        changes.push("fields".to_string());
    }
    changes
}

fn detect_edge_changes(old: &Edge, new: &Edge) -> Vec<String> {
    let mut changes = Vec::new();
    if old.label != new.label {
        changes.push("label".to_string());
    }
    if old.style != new.style
        || old.start_arrow != new.start_arrow
        || old.end_arrow != new.end_arrow
    {
        changes.push("kind".to_string());
    }
    if old.tone != new.tone || old.custom_stroke != new.custom_stroke {
        changes.push("style".to_string());
    }
    changes
}
