//! Clean formatter converting any parsed `Diagram` IR into idiomatic native `rulen` DSL.

use std::collections::HashSet;
use std::fmt::Write;

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, Direction, EdgeStyle, Node, NodeShape, NoteSide, SeqEvent,
    Tone,
};

pub fn to_rulen_dsl(diag: &Diagram) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "diagram: {}", diag.kind.as_str());
    let dir_str = match diag.direction {
        Direction::Tb => "TB",
        Direction::Lr => "LR",
        Direction::Bt => "BT",
        Direction::Rl => "RL",
    };
    if diag.kind != DiagramKind::Sequence {
        let _ = writeln!(out, "direction: {dir_str}");
    }
    if let Some(ref t) = diag.theme {
        let _ = writeln!(out, "theme: {t}");
    }
    if let Some(ref t) = diag.title {
        let _ = writeln!(out, "title: {}", quote(t));
    }
    if let Some(ref s) = diag.subtitle {
        let _ = writeln!(out, "subtitle: {}", quote(s));
    }
    if diag.autonumber {
        let _ = writeln!(out, "autonumber: true");
    }
    if diag.sketch {
        let _ = writeln!(out, "sketch: true");
    }
    if diag.legend {
        let _ = writeln!(out, "legend: auto");
    }
    out.push('\n');

    if diag.kind == DiagramKind::Timeline {
        let mut last_sec: Option<&str> = None;
        for p in &diag.timeline_periods {
            if p.section.as_deref() != last_sec {
                if let Some(ref sec) = p.section {
                    let _ = writeln!(out, "section {sec}");
                }
                last_sec = p.section.as_deref();
            }
            if p.events.is_empty() {
                let _ = writeln!(out, "  {}", p.label);
            } else {
                let _ = writeln!(out, "  {} : {}", p.label, p.events.join(" : "));
            }
        }
        return out;
    }

    if diag.kind == DiagramKind::Gantt {
        let mut last_sec = "";
        for t in &diag.gantt_tasks {
            if t.section != last_sec {
                let _ = writeln!(out, "section {}", t.section);
                last_sec = &t.section;
            }
            let _ = writeln!(
                out,
                "  {} : {}, {}, {:.0}d",
                t.label, t.id, t.start_label, t.duration_days
            );
        }
        return out;
    }

    if diag.kind == DiagramKind::Pie {
        for s in &diag.pie_slices {
            let _ = writeln!(out, "  {} : {}", quote(&s.label), s.value);
        }
        return out;
    }

    if diag.kind == DiagramKind::Quadrant {
        if let Some(ref q) = diag.quadrant {
            if !q.x_low.is_empty() || !q.x_high.is_empty() {
                let _ = writeln!(out, "x-axis {} --> {}", q.x_low, q.x_high);
            }
            if !q.y_low.is_empty() || !q.y_high.is_empty() {
                let _ = writeln!(out, "y-axis {} --> {}", q.y_low, q.y_high);
            }
            for p in &q.points {
                let _ = writeln!(out, "  {}: [{:.2}, {:.2}]", p.label, p.x, p.y);
            }
        }
        return out;
    }

    if diag.kind == DiagramKind::Sequence {
        for p in &diag.participants {
            let kw = if p.is_actor { "actor" } else { "participant" };
            let mut attrs = Vec::new();
            if let Some(ref ic) = p.icon {
                attrs.push(format!("icon={ic}"));
            }
            if let Some(ref sub) = p.subtitle {
                attrs.push(format!("sub={}", quote(sub)));
            }
            if p.tone != Tone::Neutral {
                attrs.push(format!("tone={}", tone_str(p.tone)));
            }
            let attr_s = fmt_attrs(&attrs);
            let _ = writeln!(out, "{kw} {} {}{attr_s}", p.id, quote(&p.label));
        }
        out.push('\n');
        let mut indent = 0usize;
        for ev in &diag.seq_events {
            match ev {
                SeqEvent::BlockStart { kind, label } => {
                    let kw = match kind {
                        rulen_ast::SeqBlockKind::Alt => "alt",
                        rulen_ast::SeqBlockKind::Opt => "opt",
                        rulen_ast::SeqBlockKind::Loop => "loop",
                        rulen_ast::SeqBlockKind::Par => "par",
                        rulen_ast::SeqBlockKind::Critical => "critical",
                        rulen_ast::SeqBlockKind::Break => "break",
                    };
                    let _ = writeln!(out, "{}{kw} {} {{", "  ".repeat(indent), quote(label));
                    indent += 1;
                }
                SeqEvent::BlockDivider { label } => {
                    indent = indent.saturating_sub(1);
                    let _ = writeln!(out, "{}}} else {} {{", "  ".repeat(indent), quote(label));
                    indent += 1;
                }
                SeqEvent::BlockEnd => {
                    indent = indent.saturating_sub(1);
                    let _ = writeln!(out, "{}}}", "  ".repeat(indent));
                }
                SeqEvent::Divider(lbl) => {
                    let _ = writeln!(out, "{}== {lbl} ==", "  ".repeat(indent));
                }
                SeqEvent::Activate(who) => {
                    let _ = writeln!(out, "{}activate {who}", "  ".repeat(indent));
                }
                SeqEvent::Deactivate(who) => {
                    let _ = writeln!(out, "{}deactivate {who}", "  ".repeat(indent));
                }
                SeqEvent::Note {
                    side,
                    participants,
                    text,
                    ..
                } => {
                    let side_s = match side {
                        NoteSide::Left => "left of",
                        NoteSide::Right => "right of",
                        NoteSide::Over => "over",
                    };
                    let _ = writeln!(
                        out,
                        "{}note {side_s} {}: {}",
                        "  ".repeat(indent),
                        participants.join(", "),
                        quote(text)
                    );
                }
                SeqEvent::Message {
                    from,
                    to,
                    label,
                    style,
                    arrow,
                    activate_target,
                    deactivate_source,
                    ..
                } => {
                    let base = match (style, arrow) {
                        (EdgeStyle::Dashed, ArrowKind::Cross) => "--x",
                        (_, ArrowKind::Cross) => "-x",
                        (EdgeStyle::Dashed, _) => "-->>",
                        _ => "->>",
                    };
                    let suffix = if *activate_target {
                        "+"
                    } else if *deactivate_source {
                        "-"
                    } else {
                        ""
                    };
                    let _ = writeln!(
                        out,
                        "{}{from} {base}{suffix} {to}: {}",
                        "  ".repeat(indent),
                        quote(label)
                    );
                }
            }
        }
        return out;
    }

    // Emit top-level nodes and nested groups recursively (cycle-safe)
    let mut visited_groups = HashSet::new();
    emit_scope(diag, None, 0, &mut visited_groups, &mut out);

    if !diag.edges.is_empty() {
        out.push('\n');
    }
    for e in &diag.edges {
        let from = format_endpoint(diag, &e.from);
        let to = format_endpoint(diag, &e.to);
        if diag.kind == DiagramKind::Er {
            let l = arrow_to_er_left(e.start_arrow);
            let r = arrow_to_er_right(e.end_arrow);
            let mid = if e.style == EdgeStyle::Dashed { ".." } else { "--" };
            if let Some(ref lbl) = e.label {
                let _ = writeln!(out, "{from} {l}{mid}{r} {to}: {}", quote(lbl));
            } else {
                let _ = writeln!(out, "{from} {l}{mid}{r} {to}");
            }
            continue;
        }
        let op = match (e.start_arrow, e.end_arrow, e.style) {
            (ArrowKind::Filled, ArrowKind::Filled, EdgeStyle::Thick) => "<==>",
            (ArrowKind::Filled, ArrowKind::Filled, EdgeStyle::Dashed) => "<-->",
            (ArrowKind::Filled, ArrowKind::Filled, _) => "<->",
            (_, ArrowKind::None, EdgeStyle::Thick) => "===",
            (_, ArrowKind::None, _) => "--",
            (_, _, EdgeStyle::Thick) => "==>",
            (_, _, EdgeStyle::Dashed) => "-->",
            (_, _, EdgeStyle::Dotted) => "..>",
            _ => "->",
        };
        let mut attrs = Vec::new();
        if e.tone != Tone::Neutral {
            attrs.push(format!("tone={}", tone_str(e.tone)));
        }
        let attr_s = fmt_attrs(&attrs);
        if let Some(ref lbl) = e.label {
            let _ = writeln!(out, "{from} {op} {to}: {}{attr_s}", quote(lbl));
        } else {
            let _ = writeln!(out, "{from} {op} {to}{attr_s}");
        }
    }

    out
}

fn emit_scope(
    diag: &Diagram,
    parent: Option<&str>,
    indent: usize,
    visited: &mut HashSet<String>,
    out: &mut String,
) {
    if indent > 64 {
        return;
    }
    let pad = "  ".repeat(indent);
    for n in &diag.nodes {
        if n.parent.as_deref() != parent {
            continue;
        }
        if matches!(n.shape, NodeShape::Initial | NodeShape::Final) {
            continue;
        }
        if n.shape == NodeShape::Table {
            emit_entity(n, &pad, out);
            continue;
        }
        let mut attrs = Vec::new();
        if n.shape != NodeShape::Card {
            attrs.push(format!("shape={}", shape_str(n.shape)));
        }
        if let Some(ref ic) = n.icon {
            attrs.push(format!("icon={ic}"));
        }
        if let Some(ref sub) = n.subtitle {
            attrs.push(format!("sub={}", quote(sub)));
        }
        if let Some(ref b) = n.badge {
            attrs.push(format!("badge={}", quote(b)));
        }
        if n.tone != Tone::Neutral {
            attrs.push(format!("tone={}", tone_str(n.tone)));
        }
        let attr_s = fmt_attrs(&attrs);
        let _ = writeln!(out, "{pad}{}: {}{attr_s}", n.id, quote(&n.label));
    }

    for g in &diag.groups {
        if g.parent.as_deref() != parent || !visited.insert(g.id.clone()) {
            continue;
        }
        let mut attrs = Vec::new();
        if let Some(ref ic) = g.icon {
            attrs.push(format!("icon={ic}"));
        }
        if g.tone != Tone::Neutral {
            attrs.push(format!("tone={}", tone_str(g.tone)));
        }
        if g.dashed {
            attrs.push("dashed=true".to_string());
        }
        let attr_s = fmt_attrs(&attrs);
        let _ = writeln!(out, "{pad}group {} {}{attr_s} {{", g.id, quote(&g.label));
        emit_scope(diag, Some(&g.id), indent + 1, visited, out);
        let _ = writeln!(out, "{pad}}}");
    }
}

fn emit_entity(n: &Node, pad: &str, out: &mut String) {
    let _ = writeln!(out, "{pad}entity {} {} {{", n.id, quote(&n.label));
    for f in &n.fields {
        let mut flags = Vec::new();
        if f.pk {
            flags.push("pk".to_string());
        }
        if f.fk {
            flags.push("fk".to_string());
        }
        if f.uk {
            flags.push("uk".to_string());
        }
        if f.nullable {
            flags.push("null".to_string());
        }
        let flag_s = fmt_attrs(&flags);
        let _ = writeln!(out, "{pad}  {}: {}{flag_s}", f.name, f.ty);
    }
    let _ = writeln!(out, "{pad}}}");
}

fn format_endpoint<'a>(diag: &'a Diagram, id: &'a str) -> &'a str {
    if let Some(n) = diag.find_node(id)
        && matches!(n.shape, NodeShape::Initial | NodeShape::Final)
    {
        return "[*]";
    }
    id
}

fn fmt_attrs(attrs: &[String]) -> String {
    if attrs.is_empty() {
        String::new()
    } else {
        format!(" [{}]", attrs.join(", "))
    }
}

fn quote(s: &str) -> String {
    let escaped = s
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n");
    format!("\"{escaped}\"")
}

fn tone_str(t: Tone) -> &'static str {
    match t {
        Tone::Neutral => "neutral",
        Tone::Primary => "primary",
        Tone::Accent => "accent",
        Tone::Success => "success",
        Tone::Warning => "warning",
        Tone::Danger => "danger",
        Tone::Info => "info",
        Tone::Muted => "muted",
    }
}

fn shape_str(s: NodeShape) -> &'static str {
    match s {
        NodeShape::Card => "card",
        NodeShape::Rect => "rect",
        NodeShape::Rounded => "rounded",
        NodeShape::Pill => "pill",
        NodeShape::Diamond => "diamond",
        NodeShape::Cylinder => "cylinder",
        NodeShape::Hexagon => "hexagon",
        NodeShape::Cloud => "cloud",
        NodeShape::Bang => "bang",
        NodeShape::Queue => "queue",
        NodeShape::Circle => "circle",
        NodeShape::DoubleCircle => "doublecircle",
        NodeShape::Document => "document",
        NodeShape::Note => "note",
        NodeShape::Table => "table",
        NodeShape::Actor => "actor",
        NodeShape::Initial => "initial",
        NodeShape::Final => "final",
    }
}

fn arrow_to_er_left(a: ArrowKind) -> &'static str {
    match a {
        ArrowKind::CrowOne => "||",
        ArrowKind::CrowZeroOne => "|o",
        ArrowKind::CrowMany => "}|",
        ArrowKind::CrowZeroMany => "}o",
        _ => "||",
    }
}

fn arrow_to_er_right(a: ArrowKind) -> &'static str {
    match a {
        ArrowKind::CrowOne => "||",
        ArrowKind::CrowZeroOne => "o|",
        ArrowKind::CrowMany => "|{",
        ArrowKind::CrowZeroMany => "o{",
        _ => "o{",
    }
}
