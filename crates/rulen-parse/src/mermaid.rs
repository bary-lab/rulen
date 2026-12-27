//! Mermaid compatibility parser (`flowchart`/`graph`, `sequenceDiagram`, `stateDiagram-v2`, `erDiagram`).

use std::collections::BTreeMap;

use rulen_ast::{
    ArrowKind, Cardinality, Diagram, DiagramKind, Direction, Edge, EdgeStyle, Group, NodeShape,
    NoteSide, SeqBlockKind, SeqEvent, SeqParticipant, TableField, Tone,
};

use crate::native::unquote;
use crate::ParseError;

/// Detect whether the source begins with a Mermaid diagram header.
pub fn is_mermaid(input: &str) -> bool {
    for raw in input.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let low = line.to_ascii_lowercase();
        return low.starts_with("flowchart ")
            || low == "flowchart"
            || low.starts_with("graph ")
            || low == "graph"
            || low.starts_with("sequencediagram")
            || low.starts_with("statediagram")
            || low.starts_with("erdiagram")
            || low.starts_with("classdiagram");
    }
    false
}

pub fn parse_mermaid(input: &str) -> Result<Diagram, ParseError> {
    let mut header_idx = 0usize;
    let mut header_line = "";
    for (idx, raw) in input.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        header_idx = idx;
        header_line = trimmed;
        break;
    }

    let low = header_line.to_ascii_lowercase();
    let rest: Vec<(usize, &str)> = input
        .lines()
        .enumerate()
        .skip(header_idx + 1)
        .collect();

    if low.starts_with("flowchart") || low.starts_with("graph") {
        let dir = header_line
            .split_whitespace()
            .nth(1)
            .and_then(Direction::from_str_loose)
            .unwrap_or(Direction::Tb);
        parse_mermaid_flowchart(dir, &rest)
    } else if low.starts_with("sequencediagram") {
        parse_mermaid_sequence(&rest)
    } else if low.starts_with("statediagram") {
        parse_mermaid_state(&rest)
    } else if low.starts_with("erdiagram") {
        parse_mermaid_er(&rest)
    } else if low.starts_with("classdiagram") {
        parse_mermaid_class(&rest)
    } else {
        Err(ParseError::new(
            header_idx + 1,
            format!("unrecognized Mermaid header: {header_line}"),
        ))
    }
}

fn strip_mmd_comment(line: &str) -> &str {
    if let Some(pos) = line.find("%%") {
        &line[..pos]
    } else {
        line
    }
}

fn parse_mermaid_flowchart(
    direction: Direction,
    lines: &[(usize, &str)],
) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Flow,
        direction,
        ..Diagram::default()
    };
    let mut group_stack: Vec<String> = Vec::new();
    let mut class_tones: BTreeMap<String, Tone> = BTreeMap::new();
    let mut pending_classes: Vec<(String, String)> = Vec::new();

    for &(idx, raw) in lines {
        let line_no = idx + 1;
        let cleaned = strip_mmd_comment(raw).trim();
        if cleaned.is_empty() {
            continue;
        }
        for stmt in split_semicolons(cleaned) {
            let stmt = stmt.trim();
            if stmt.is_empty() {
                continue;
            }
            let low = stmt.to_ascii_lowercase();
            if low == "end" {
                group_stack.pop();
                continue;
            }
            if low.starts_with("direction ") {
                if let Some(d) = stmt
                    .split_whitespace()
                    .nth(1)
                    .and_then(Direction::from_str_loose)
                {
                    if let Some(gid) = group_stack.last() {
                        if let Some(g) = diag.find_group_mut(gid) {
                            g.direction = Some(d);
                        }
                    } else {
                        diag.direction = d;
                    }
                }
                continue;
            }
            if low.starts_with("subgraph ") {
                let rest = stmt[9..].trim();
                let (raw_gid, label) = parse_subgraph_title(rest, diag.groups.len());
                let gid = unique_group_id(&diag, &raw_gid);
                let mut grp = Group::new(gid.clone(), label, diag.groups.len());
                grp.parent = group_stack.last().cloned();
                diag.groups.push(grp);
                group_stack.push(gid);
                continue;
            }
            if low.starts_with("classdef ") {
                let mut parts = stmt.split_whitespace();
                let _ = parts.next();
                if let Some(cls) = parts.next() {
                    let style_str: String = parts.collect::<Vec<_>>().join(" ");
                    let tone = infer_tone_from_css(&style_str);
                    class_tones.insert(cls.to_string(), tone);
                }
                continue;
            }
            if low.starts_with("class ") {
                let mut parts = stmt.split_whitespace();
                let _ = parts.next();
                if let (Some(nodes_csv), Some(cls)) = (parts.next(), parts.next()) {
                    for nid in nodes_csv.split(',') {
                        let nid = nid.trim();
                        if !nid.is_empty() {
                            pending_classes.push((nid.to_string(), cls.to_string()));
                        }
                    }
                }
                continue;
            }
            if low.starts_with("style ") {
                let mut parts = stmt.split_whitespace();
                let _ = parts.next();
                if let Some(nid) = parts.next() {
                    let css: String = parts.collect::<Vec<_>>().join(" ");
                    let (fill_hex, stroke_hex) = extract_css_colors(&css);
                    let tone = infer_tone_from_css(&css);
                    let idx = diag.ensure_node(nid, group_stack.last().map(String::as_str));
                    if let Some(f) = fill_hex {
                        diag.nodes[idx].custom_fill = Some(f);
                    }
                    if let Some(s) = stroke_hex {
                        diag.nodes[idx].custom_stroke = Some(s);
                    }
                    if diag.nodes[idx].tone == Tone::Neutral {
                        diag.nodes[idx].tone = tone;
                    }
                }
                continue;
            }
            if low.starts_with("linkstyle ") || low.starts_with("click ") {
                continue;
            }

            let cur_parent = group_stack.last().map(String::as_str);
            parse_mmd_flow_stmt(&mut diag, stmt, cur_parent, &mut pending_classes, line_no)?;
        }
    }

    for (nid, cls) in pending_classes {
        if let Some(&tone) = class_tones.get(&cls)
            && let Some(n) = diag.find_node_mut(&nid)
        {
            n.tone = tone;
        }
    }

    Ok(diag)
}

fn parse_subgraph_title(rest: &str, idx: usize) -> (String, String) {
    let rest = rest.trim();
    if let (Some(lb), Some(rb)) = (rest.find('['), rest.rfind(']'))
        && rb > lb
    {
        let id = rest[..lb].trim();
        let lbl = unquote(rest[lb + 1..rb].trim());
        let id = if id.is_empty() {
            format!("subgraph_{idx}")
        } else {
            id.to_string()
        };
        return (id, lbl);
    }
    if rest.starts_with('"') {
        let lbl = unquote(rest);
        return (format!("subgraph_{idx}"), lbl);
    }
    let id = rest.split_whitespace().next().unwrap_or("subgraph");
    let label = rest.trim().to_string();
    (id.to_string(), label)
}

#[derive(Clone, Copy)]
struct MmdEdgeMatch {
    start: usize,
    end: usize,
    style: EdgeStyle,
    start_arrow: ArrowKind,
    end_arrow: ArrowKind,
}

fn find_mmd_edge(s: &str) -> Option<(MmdEdgeMatch, Option<String>)> {
    // Handle inline label forms first: `-- label -->`, `-. label .->`, `== label ==>`
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut bracket_depth: i32 = 0;

    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b >= 0x80 {
            let step = s[i..].chars().next().map_or(1, char::len_utf8);
            i += step;
            continue;
        }
        if b == b'"' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if in_quote {
            i += 1;
            continue;
        }
        match b {
            b'[' | b'(' | b'{' => bracket_depth += 1,
            b']' | b')' | b'}' => bracket_depth = (bracket_depth - 1).max(0),
            _ => {}
        }
        if bracket_depth > 0 {
            i += 1;
            continue;
        }

        let tail = &s[i..];

        // Check `-. label .->`
        if tail.starts_with("-. ")
            && let Some(end_rel) = tail[3..].find(".->")
        {
            let lbl = tail[3..3 + end_rel].trim().to_string();
            return Some((
                MmdEdgeMatch {
                    start: i,
                    end: i + 3 + end_rel + 3,
                    style: EdgeStyle::Dashed,
                    start_arrow: ArrowKind::None,
                    end_arrow: ArrowKind::Filled,
                },
                Some(unquote(&lbl)),
            ));
        }

        // Check `== label ==>`
        if tail.starts_with("== ")
            && let Some(end_rel) = tail[3..].find("==>")
        {
            let lbl = tail[3..3 + end_rel].trim().to_string();
            return Some((
                MmdEdgeMatch {
                    start: i,
                    end: i + 3 + end_rel + 3,
                    style: EdgeStyle::Thick,
                    start_arrow: ArrowKind::None,
                    end_arrow: ArrowKind::Filled,
                },
                Some(unquote(&lbl)),
            ));
        }

        // Check `-- label -->` or `-- label ---`
        if let Some(after_dash) = tail.strip_prefix("-- ") {
            if let Some(end_rel) = after_dash.find("-->") {
                let lbl = after_dash[..end_rel].trim().to_string();
                return Some((
                    MmdEdgeMatch {
                        start: i,
                        end: i + 3 + end_rel + 3,
                        style: EdgeStyle::Solid,
                        start_arrow: ArrowKind::None,
                        end_arrow: ArrowKind::Filled,
                    },
                    Some(unquote(&lbl)),
                ));
            }
            if let Some(end_rel) = after_dash.find("---") {
                let lbl = after_dash[..end_rel].trim().to_string();
                return Some((
                    MmdEdgeMatch {
                        start: i,
                        end: i + 3 + end_rel + 3,
                        style: EdgeStyle::Solid,
                        start_arrow: ArrowKind::None,
                        end_arrow: ArrowKind::None,
                    },
                    Some(unquote(&lbl)),
                ));
            }
        }

        // Standard Mermaid arrows (longest first)
        const OPS: &[(&str, EdgeStyle, ArrowKind, ArrowKind)] = &[
            ("<-->", EdgeStyle::Solid, ArrowKind::Filled, ArrowKind::Filled),
            ("-.->", EdgeStyle::Dashed, ArrowKind::None, ArrowKind::Filled),
            ("===>", EdgeStyle::Thick, ArrowKind::None, ArrowKind::Filled),
            ("==>", EdgeStyle::Thick, ArrowKind::None, ArrowKind::Filled),
            ("--->", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Filled),
            ("-->", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Filled),
            ("--x", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Cross),
            ("--o", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Circle),
            ("---", EdgeStyle::Solid, ArrowKind::None, ArrowKind::None),
            ("-.-", EdgeStyle::Dashed, ArrowKind::None, ArrowKind::None),
            ("===", EdgeStyle::Thick, ArrowKind::None, ArrowKind::None),
        ];

        for &(tok, style, sa, ea) in OPS {
            if tail.starts_with(tok) {
                let mut end = i + tok.len();
                let mut label = None;
                let after = s[end..].trim_start();
                let ws_skip = s[end..].len() - after.len();
                if let Some(after_pipe) = after.strip_prefix('|')
                    && let Some(close_pipe) = after_pipe.find('|')
                {
                    label = Some(unquote(after_pipe[..close_pipe].trim()));
                    end = end + ws_skip + 1 + close_pipe + 1;
                }
                return Some((
                    MmdEdgeMatch {
                        start: i,
                        end,
                        style,
                        start_arrow: sa,
                        end_arrow: ea,
                    },
                    label,
                ));
            }
        }

        i += 1;
    }

    None
}

fn parse_mmd_flow_stmt(
    diag: &mut Diagram,
    stmt: &str,
    parent: Option<&str>,
    pending_classes: &mut Vec<(String, String)>,
    _line_no: usize,
) -> Result<(), ParseError> {
    // Split chained edges: `A & B -->|ok| C --> D`
    let mut node_groups: Vec<Vec<String>> = Vec::new();
    let mut hops: Vec<(MmdEdgeMatch, Option<String>)> = Vec::new();
    let mut cursor = stmt;

    while let Some((m, lbl)) = find_mmd_edge(cursor) {
        let lhs = cursor[..m.start].trim();
        node_groups.push(parse_mmd_node_group(diag, lhs, parent, pending_classes));
        hops.push((m, lbl));
        cursor = cursor[m.end..].trim();
    }

    if hops.is_empty() {
        let _ = parse_mmd_node_group(diag, stmt, parent, pending_classes);
        return Ok(());
    }

    node_groups.push(parse_mmd_node_group(diag, cursor, parent, pending_classes));

    for (i, (m, lbl)) in hops.into_iter().enumerate() {
        for from in &node_groups[i] {
            for to in &node_groups[i + 1] {
                let eid = diag.edges.len();
                let mut e = Edge::new(eid, from.clone(), to.clone());
                e.style = m.style;
                e.start_arrow = m.start_arrow;
                e.end_arrow = m.end_arrow;
                e.label = lbl.clone().filter(|s| !s.is_empty());
                diag.edges.push(e);
            }
        }
    }

    Ok(())
}

fn parse_mmd_node_group(
    diag: &mut Diagram,
    expr: &str,
    parent: Option<&str>,
    pending_classes: &mut Vec<(String, String)>,
) -> Vec<String> {
    let mut ids = Vec::new();
    for item in split_unbracketed(expr, '&') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if let Some(id) = parse_mmd_node_atom(diag, item, parent, pending_classes) {
            ids.push(id);
        }
    }
    ids
}

fn parse_mmd_node_atom(
    diag: &mut Diagram,
    atom: &str,
    parent: Option<&str>,
    pending_classes: &mut Vec<(String, String)>,
) -> Option<String> {
    // Strip optional `:::className`
    let (core, cls) = if let Some(pos) = atom.find(":::") {
        (atom[..pos].trim(), Some(atom[pos + 3..].trim().to_string()))
    } else {
        (atom.trim(), None)
    };
    if core.is_empty() {
        return None;
    }

    let first_delim = core.find(['[', '(', '{']);
    let (id, shape, label) = if let Some(pos) = first_delim {
        let id = core[..pos].trim();
        let rest = core[pos..].trim();
        let (shape, raw_lbl) = parse_mmd_shape_brackets(rest);
        (id.to_string(), Some(shape), Some(unquote(raw_lbl)))
    } else {
        (core.to_string(), None, None)
    };

    if id.is_empty() {
        return None;
    }

    if let Some(c) = cls {
        pending_classes.push((id.clone(), c));
    }

    if diag.find_group(&id).is_some() && shape.is_none() {
        return Some(id);
    }

    let idx = diag.ensure_node(&id, parent);
    let node = &mut diag.nodes[idx];
    if let Some(s) = shape {
        node.shape = s;
        if s == NodeShape::Cylinder && node.icon.is_none() {
            node.icon = Some("db".to_string());
        }
    }
    if let Some(l) = label
        && !l.is_empty()
    {
        node.label = l.replace("<br/>", "\n").replace("<br>", "\n");
    }
    Some(id)
}

fn parse_mmd_shape_brackets(rest: &str) -> (NodeShape, &str) {
    let pairs: &[(&str, &str, NodeShape)] = &[
        ("(((", ")))", NodeShape::DoubleCircle),
        ("([", "])", NodeShape::Pill),
        ("[(", ")]", NodeShape::Cylinder),
        ("((", "))", NodeShape::Circle),
        ("{{", "}}", NodeShape::Hexagon),
        ("[[", "]]", NodeShape::Card),
        ("[/", "/]", NodeShape::Queue),
        ("[\\", "\\]", NodeShape::Queue),
        ("[", "]", NodeShape::Card),
        ("(", ")", NodeShape::Rounded),
        ("{", "}", NodeShape::Diamond),
    ];
    for &(open, close, shape) in pairs {
        if rest.starts_with(open) && rest.ends_with(close) && rest.len() >= open.len() + close.len()
        {
            return (shape, &rest[open.len()..rest.len() - close.len()]);
        }
    }
    (NodeShape::Card, rest)
}

fn parse_mermaid_sequence(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Sequence,
        ..Diagram::default()
    };

    for &(idx, raw) in lines {
        let line_no = idx + 1;
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        let low = line.to_ascii_lowercase();

        if low == "autonumber" {
            diag.autonumber = true;
            continue;
        }
        if low == "end" {
            diag.seq_events.push(SeqEvent::BlockEnd);
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "participant ") {
            add_mmd_participant(&mut diag, rest, false);
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "actor ") {
            add_mmd_participant(&mut diag, rest, true);
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "activate ") {
            diag.seq_events
                .push(SeqEvent::Activate(rest.trim().to_string()));
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "deactivate ") {
            diag.seq_events
                .push(SeqEvent::Deactivate(rest.trim().to_string()));
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "note ") {
            if let Some(colon) = rest.find(':') {
                let lhs = rest[..colon].trim();
                let text = unquote(rest[colon + 1..].trim())
                    .replace("<br/>", "\n")
                    .replace("<br>", "\n");
                let (side, who) = if let Some(r) = strip_prefix_ci(lhs, "over ") {
                    (NoteSide::Over, r)
                } else if let Some(r) = strip_prefix_ci(lhs, "right of ") {
                    (NoteSide::Right, r)
                } else if let Some(r) = strip_prefix_ci(lhs, "left of ") {
                    (NoteSide::Left, r)
                } else {
                    (NoteSide::Over, lhs)
                };
                let participants: Vec<String> = who
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                for p in &participants {
                    ensure_mmd_participant(&mut diag, p);
                }
                diag.seq_events.push(SeqEvent::Note {
                    side,
                    participants,
                    text,
                    tone: Tone::Warning,
                });
            }
            continue;
        }

        if let Some(rest) = strip_prefix_ci(line, "else") {
            diag.seq_events.push(SeqEvent::BlockDivider {
                label: rest.trim().to_string(),
            });
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "and") {
            diag.seq_events.push(SeqEvent::BlockDivider {
                label: rest.trim().to_string(),
            });
            continue;
        }

        let mut matched_block = false;
        for &(kw, kind) in &[
            ("alt ", SeqBlockKind::Alt),
            ("opt ", SeqBlockKind::Opt),
            ("loop ", SeqBlockKind::Loop),
            ("par ", SeqBlockKind::Par),
            ("critical ", SeqBlockKind::Critical),
            ("break ", SeqBlockKind::Break),
        ] {
            if let Some(rest) = strip_prefix_ci(line, kw) {
                diag.seq_events.push(SeqEvent::BlockStart {
                    kind,
                    label: rest.trim().to_string(),
                });
                matched_block = true;
                break;
            }
        }
        if matched_block {
            continue;
        }

        // Sequence message
        let (expr, label) = if let Some(colon) = line.find(':') {
            (
                line[..colon].trim(),
                unquote(line[colon + 1..].trim())
                    .replace("<br/>", "\n")
                    .replace("<br>", "\n"),
            )
        } else {
            (line, String::new())
        };

        const OPS: &[(&str, EdgeStyle, ArrowKind)] = &[
            ("-->>+", EdgeStyle::Dashed, ArrowKind::Filled),
            ("-->>-", EdgeStyle::Dashed, ArrowKind::Filled),
            ("-->>", EdgeStyle::Dashed, ArrowKind::Filled),
            ("->>+", EdgeStyle::Solid, ArrowKind::Filled),
            ("->>-", EdgeStyle::Solid, ArrowKind::Filled),
            ("->>", EdgeStyle::Solid, ArrowKind::Filled),
            ("--x", EdgeStyle::Dashed, ArrowKind::Cross),
            ("-x", EdgeStyle::Solid, ArrowKind::Cross),
            ("--)", EdgeStyle::Dashed, ArrowKind::Open),
            ("-)", EdgeStyle::Solid, ArrowKind::Open),
            ("-->", EdgeStyle::Dashed, ArrowKind::Open),
            ("->", EdgeStyle::Solid, ArrowKind::Filled),
        ];

        let mut parsed_msg = false;
        for &(op, style, arrow) in OPS {
            if let Some(pos) = expr.find(op) {
                let from = expr[..pos].trim();
                let to = expr[pos + op.len()..].trim();
                if !from.is_empty() && !to.is_empty() {
                    ensure_mmd_participant(&mut diag, from);
                    ensure_mmd_participant(&mut diag, to);
                    diag.seq_events.push(SeqEvent::Message {
                        from: from.to_string(),
                        to: to.to_string(),
                        label,
                        style,
                        arrow,
                        tone: Tone::Neutral,
                        activate_target: op.ends_with('+'),
                        deactivate_source: op.ends_with('-'),
                    });
                    parsed_msg = true;
                    break;
                }
            }
        }
        let _ = (parsed_msg, line_no);
    }

    Ok(diag)
}

fn add_mmd_participant(diag: &mut Diagram, rest: &str, is_actor: bool) {
    let rest = rest.trim();
    let (id, label) = if let Some(pos) = rest.to_ascii_lowercase().find(" as ") {
        (
            rest[..pos].trim().to_string(),
            unquote(rest[pos + 4..].trim()),
        )
    } else {
        (rest.to_string(), rest.to_string())
    };
    if let Some(p) = diag.participants.iter_mut().find(|p| p.id == id) {
        p.label = label;
        p.is_actor = p.is_actor || is_actor;
        return;
    }
    diag.participants.push(SeqParticipant {
        id,
        label,
        subtitle: None,
        icon: is_actor.then(|| "user".to_string()),
        tone: Tone::Neutral,
        is_actor,
        group: None,
    });
}

fn ensure_mmd_participant(diag: &mut Diagram, id: &str) {
    if !diag.participants.iter().any(|p| p.id == id) {
        diag.participants.push(SeqParticipant {
            id: id.to_string(),
            label: id.to_string(),
            subtitle: None,
            icon: None,
            tone: Tone::Neutral,
            is_actor: false,
            group: None,
        });
    }
}

fn parse_mermaid_state(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::State,
        ..Diagram::default()
    };
    let mut group_stack: Vec<String> = Vec::new();
    let mut init_c = 0usize;
    let mut final_c = 0usize;

    for &(_idx, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            group_stack.pop();
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "direction ") {
            if let Some(d) = Direction::from_str_loose(rest) {
                diag.direction = d;
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "state ") {
            let rest = rest.trim();
            if let Some(before) = rest.strip_suffix('{') {
                let raw_id = before.trim().trim_matches('"');
                let label = if raw_id.is_empty() {
                    format!("state_{}", diag.groups.len())
                } else {
                    raw_id.to_string()
                };
                let id = unique_group_id(&diag, &label);
                let mut grp = Group::new(id.clone(), label, diag.groups.len());
                grp.parent = group_stack.last().cloned();
                diag.groups.push(grp);
                group_stack.push(id);
                continue;
            }
            if let Some(pos) = rest.to_ascii_lowercase().find(" as ") {
                let lbl = unquote(rest[..pos].trim());
                let id = rest[pos + 4..].trim();
                let idx = diag.ensure_node(id, group_stack.last().map(String::as_str));
                diag.nodes[idx].label = lbl;
                diag.nodes[idx].shape = NodeShape::Rounded;
                continue;
            }
        }
        if let Some(arrow_pos) = line.find("-->") {
            let lhs = line[..arrow_pos].trim();
            let rhs_full = line[arrow_pos + 3..].trim();
            let (rhs, lbl) = if let Some(c) = rhs_full.find(':') {
                (
                    rhs_full[..c].trim(),
                    Some(unquote(rhs_full[c + 1..].trim())),
                )
            } else {
                (rhs_full, None)
            };
            let parent = group_stack.last().map(String::as_str);
            let from = if lhs == "[*]" {
                init_c += 1;
                let id = format!("__init_{init_c}");
                let i = diag.ensure_node(&id, parent);
                diag.nodes[i].shape = NodeShape::Initial;
                diag.nodes[i].label.clear();
                id
            } else {
                let i = diag.ensure_node(lhs, parent);
                diag.nodes[i].shape = NodeShape::Rounded;
                lhs.to_string()
            };
            let to = if rhs == "[*]" {
                final_c += 1;
                let id = format!("__final_{final_c}");
                let i = diag.ensure_node(&id, parent);
                diag.nodes[i].shape = NodeShape::Final;
                diag.nodes[i].label.clear();
                id
            } else {
                let i = diag.ensure_node(rhs, parent);
                diag.nodes[i].shape = NodeShape::Rounded;
                rhs.to_string()
            };
            let eid = diag.edges.len();
            let mut e = Edge::new(eid, from, to);
            e.label = lbl.filter(|s| !s.is_empty());
            diag.edges.push(e);
            continue;
        }
        if let Some(c) = line.find(':') {
            let id = line[..c].trim();
            let sub = unquote(line[c + 1..].trim());
            let i = diag.ensure_node(id, group_stack.last().map(String::as_str));
            diag.nodes[i].shape = NodeShape::Rounded;
            diag.nodes[i].subtitle = Some(sub);
        }
    }

    Ok(diag)
}

fn parse_mermaid_er(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Er,
        ..Diagram::default()
    };
    let mut active_entity: Option<String> = None;

    for &(_idx, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            active_entity = None;
            continue;
        }
        if let Some(ref eid) = active_entity {
            let mut parts = line.split_whitespace();
            if let (Some(ty), Some(name)) = (parts.next(), parts.next()) {
                let rest: Vec<&str> = parts.collect();
                let mut pk = false;
                let mut fk = false;
                let mut uk = false;
                for tok in &rest {
                    for sub in tok.split(',') {
                        match sub.trim().to_ascii_uppercase().as_str() {
                            "PK" => pk = true,
                            "FK" => fk = true,
                            "UK" => uk = true,
                            _ => {}
                        }
                    }
                }
                if let Some(n) = diag.find_node_mut(eid) {
                    n.fields.push(TableField {
                        name: name.to_string(),
                        ty: ty.to_string(),
                        pk,
                        fk,
                        uk,
                        nullable: false,
                        comment: None,
                    });
                }
            }
            continue;
        }
        if let Some(before) = line.strip_suffix('{') {
            let id = before.trim().to_string();
            let i = diag.ensure_node(&id, None);
            diag.nodes[i].shape = NodeShape::Table;
            diag.nodes[i].icon = Some("db".to_string());
            active_entity = Some(id);
            continue;
        }
        // Relationship line `A ||--o{ B : "places"`
        let (expr, lbl) = if let Some(c) = line.find(':') {
            (line[..c].trim(), Some(unquote(line[c + 1..].trim())))
        } else {
            (line, None)
        };
        let tokens: Vec<&str> = expr.split_whitespace().collect();
        if tokens.len() == 3 {
            let from = tokens[0];
            let op = tokens[1];
            let to = tokens[2];
            if let Some((lc, style, rc)) = parse_er_op(op) {
                let fi = diag.ensure_node(from, None);
                diag.nodes[fi].shape = NodeShape::Table;
                let ti = diag.ensure_node(to, None);
                diag.nodes[ti].shape = NodeShape::Table;
                let eid = diag.edges.len();
                let mut e = Edge::new(eid, from, to);
                e.label = lbl.filter(|s| !s.is_empty());
                e.style = style;
                e.start_arrow = lc.to_arrow();
                e.end_arrow = rc.to_arrow();
                diag.edges.push(e);
            }
        }
    }

    Ok(diag)
}

fn parse_er_op(op: &str) -> Option<(Cardinality, EdgeStyle, Cardinality)> {
    let (sep_pos, style) = if let Some(p) = op.find("--") {
        (p, EdgeStyle::Solid)
    } else {
        let p = op.find("..")?;
        (p, EdgeStyle::Dashed)
    };
    let l = &op[..sep_pos];
    let r = &op[sep_pos + 2..];
    let lc = match l {
        "||" => Cardinality::One,
        "|o" | "o|" => Cardinality::ZeroOrOne,
        "}|" | "|{" => Cardinality::OneOrMore,
        "}o" | "o{" => Cardinality::ZeroOrMore,
        _ => return None,
    };
    let rc = match r {
        "||" => Cardinality::One,
        "o|" | "|o" => Cardinality::ZeroOrOne,
        "|{" | "}|" => Cardinality::OneOrMore,
        "o{" | "}o" => Cardinality::ZeroOrMore,
        _ => return None,
    };
    Some((lc, style, rc))
}

/// Parse Mermaid `classDiagram` into crisp UML class table cards (`NodeShape::Table`)
/// supporting namespaces, stereotypes (`<<interface>>`, `<<abstract>>`, `<<service>>`),
/// fields/methods, and full UML relationship arrows (`<|--`, `..|>`, `*--`, `o--`, `-->`, `..>`).
fn parse_mermaid_class(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Er,
        direction: Direction::Tb,
        ..Diagram::default()
    };
    let mut group_stack: Vec<String> = Vec::new();
    let mut active_class: Option<String> = None;

    for &(_idx, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            if active_class.is_some() {
                active_class = None;
            } else {
                group_stack.pop();
            }
            continue;
        }
        let low = line.to_ascii_lowercase();
        if low.starts_with("direction ") {
            if let Some(d) = line
                .split_whitespace()
                .nth(1)
                .and_then(Direction::from_str_loose)
            {
                diag.direction = d;
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "namespace ")
            && let Some(before) = rest.strip_suffix('{')
        {
            let label = unquote(before.trim());
            let base = if label.is_empty() {
                format!("namespace_{}", diag.groups.len())
            } else {
                label.clone()
            };
            let gid = unique_group_id(&diag, &base);
            let mut grp = Group::new(gid.clone(), if label.is_empty() { gid.clone() } else { label }, diag.groups.len());
            grp.parent = group_stack.last().cloned();
            grp.icon = Some("layers".to_string());
            grp.tone = Tone::Primary;
            diag.groups.push(grp);
            group_stack.push(gid);
            continue;
        }

        // Inside `class Foo { ... }` body
        if let Some(ref cid) = active_class {
            if line.starts_with("<<") && line.ends_with(">>") {
                apply_uml_stereotype(&mut diag, cid, line);
            } else {
                push_uml_member(&mut diag, cid, line);
            }
            continue;
        }

        // Standalone stereotype `<<interface>> Foo`
        if line.starts_with("<<")
            && let Some(end) = line.find(">>")
        {
            let stereo = &line[..end + 2];
            let target = line[end + 2..].trim();
            if !target.is_empty() {
                let idx = ensure_uml_class(&mut diag, target, group_stack.last().map(String::as_str));
                let cid = diag.nodes[idx].id.clone();
                apply_uml_stereotype(&mut diag, &cid, stereo);
            }
            continue;
        }

        // `class Foo {` or `class Foo`
        if let Some(rest) = strip_prefix_ci(line, "class ") {
            let opens = rest.trim_end().ends_with('{');
            let head = rest.trim_end().trim_end_matches('{').trim();
            let mut parts = head.split_whitespace();
            if let Some(id) = parts.next() {
                let idx = ensure_uml_class(&mut diag, id, group_stack.last().map(String::as_str));
                let cid = diag.nodes[idx].id.clone();
                // Optional inline label or stereotype
                let tail: String = parts.collect::<Vec<_>>().join(" ");
                if tail.starts_with("<<") && tail.ends_with(">>") {
                    apply_uml_stereotype(&mut diag, &cid, &tail);
                } else if !tail.is_empty() {
                    diag.nodes[idx].label = unquote(&tail);
                }
                if opens {
                    active_class = Some(cid);
                }
            }
            continue;
        }

        // Try UML class relation arrow (`A <|-- B : extends`, `A *-- B : owns`, etc.)
        if try_parse_uml_relation(&mut diag, line, group_stack.last().map(String::as_str)) {
            continue;
        }

        // Inline member `ClassName : +method() ReturnType`
        if let Some((lhs, rhs)) = line.split_once(':') {
            let cid = lhs.trim();
            let member = rhs.trim();
            if !cid.is_empty() && !cid.contains(' ') && !member.is_empty() {
                let idx = ensure_uml_class(&mut diag, cid, group_stack.last().map(String::as_str));
                let id_owned = diag.nodes[idx].id.clone();
                push_uml_member(&mut diag, &id_owned, member);
            }
        }
    }

    Ok(diag)
}

fn ensure_uml_class(diag: &mut Diagram, id: &str, parent: Option<&str>) -> usize {
    let idx = diag.ensure_node(id, parent);
    let n = &mut diag.nodes[idx];
    if n.shape != NodeShape::Table {
        n.shape = NodeShape::Table;
        n.icon = Some("code".to_string());
        n.tone = Tone::Info;
    }
    idx
}

fn apply_uml_stereotype(diag: &mut Diagram, cid: &str, stereo: &str) {
    if let Some(n) = diag.find_node_mut(cid) {
        n.subtitle = Some(stereo.to_string());
        let low = stereo.to_ascii_lowercase();
        if low.contains("interface") || low.contains("trait") {
            n.tone = Tone::Accent;
            n.icon = Some("api".to_string());
        } else if low.contains("abstract") {
            n.tone = Tone::Primary;
            n.icon = Some("layers".to_string());
        } else if low.contains("service") || low.contains("engine") {
            n.tone = Tone::Success;
            n.icon = Some("server".to_string());
        } else if low.contains("enum") {
            n.tone = Tone::Warning;
            n.icon = Some("branch".to_string());
        }
    }
}

fn push_uml_member(diag: &mut Diagram, cid: &str, raw: &str) {
    let s = raw.trim();
    if s.is_empty() {
        return;
    }
    let Some(n) = diag.find_node_mut(cid) else {
        return;
    };
    let is_method = s.contains('(');
    let (name, ty) = if is_method {
        if let Some(rp) = s.rfind(')') {
            let ret = s[rp + 1..].trim().trim_start_matches(':').trim();
            (
                s[..=rp].trim().to_string(),
                if ret.is_empty() {
                    "void".to_string()
                } else {
                    ret.to_string()
                },
            )
        } else {
            (s.to_string(), "fn".to_string())
        }
    } else if let Some((left, right)) = s.split_once(':') {
        (left.trim().to_string(), right.trim().to_string())
    } else {
        let mut parts = s.split_whitespace();
        let first = parts.next().unwrap_or(s);
        let rest: Vec<&str> = parts.collect();
        if rest.is_empty() {
            (first.to_string(), String::new())
        } else {
            // Standard Mermaid `classDiagram`: `+String id` -> name `+id`, type `String`
            let vis = if first.starts_with(['+', '-', '#', '~']) {
                &first[..1]
            } else {
                ""
            };
            let ty_clean = &first[vis.len()..];
            (format!("{vis}{}", rest.join(" ")), ty_clean.to_string())
        }
    };
    n.fields.push(TableField {
        name,
        ty,
        pk: false,
        fk: false,
        uk: false,
        nullable: false,
        comment: None,
    });
}

fn try_parse_uml_relation(diag: &mut Diagram, line: &str, parent: Option<&str>) -> bool {
    let (expr, lbl) = if let Some((l, r)) = line.split_once(':') {
        (l.trim(), Some(unquote(r.trim())))
    } else {
        (line, None)
    };

    // Ordered longest-first so `<|..` matches before `..`
    const UML_OPS: &[(&str, EdgeStyle, ArrowKind, ArrowKind, Tone)] = &[
        ("<|--", EdgeStyle::Solid, ArrowKind::Open, ArrowKind::None, Tone::Primary),
        ("--|>", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Open, Tone::Primary),
        ("<|..", EdgeStyle::Dashed, ArrowKind::Open, ArrowKind::None, Tone::Accent),
        ("..|>", EdgeStyle::Dashed, ArrowKind::None, ArrowKind::Open, Tone::Accent),
        ("*--", EdgeStyle::Thick, ArrowKind::Filled, ArrowKind::None, Tone::Success),
        ("--*", EdgeStyle::Thick, ArrowKind::None, ArrowKind::Filled, Tone::Success),
        ("o--", EdgeStyle::Solid, ArrowKind::Circle, ArrowKind::None, Tone::Info),
        ("--o", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Circle, Tone::Info),
        ("<-->", EdgeStyle::Solid, ArrowKind::Filled, ArrowKind::Filled, Tone::Neutral),
        ("-->", EdgeStyle::Solid, ArrowKind::None, ArrowKind::Filled, Tone::Neutral),
        ("<--", EdgeStyle::Solid, ArrowKind::Filled, ArrowKind::None, Tone::Neutral),
        ("..>", EdgeStyle::Dashed, ArrowKind::None, ArrowKind::Open, Tone::Muted),
        ("<..", EdgeStyle::Dashed, ArrowKind::Open, ArrowKind::None, Tone::Muted),
        ("--", EdgeStyle::Solid, ArrowKind::None, ArrowKind::None, Tone::Neutral),
        ("..", EdgeStyle::Dashed, ArrowKind::None, ArrowKind::None, Tone::Muted),
    ];

    for &(op, style, sa, ea, tone) in UML_OPS {
        if let Some(pos) = expr.find(op) {
            let lhs_raw = expr[..pos].trim();
            let rhs_raw = expr[pos + op.len()..].trim();
            // Strip optional cardinality quotes like `A "1" --> "*" B`
            let from = lhs_raw.split_whitespace().next().unwrap_or("");
            let to = rhs_raw.split_whitespace().last().unwrap_or("");
            if !from.is_empty() && !to.is_empty() {
                ensure_uml_class(diag, from, parent);
                ensure_uml_class(diag, to, parent);
                let mut e = Edge::new(diag.edges.len(), from, to);
                e.label = lbl.filter(|s| !s.is_empty());
                e.style = style;
                e.start_arrow = sa;
                e.end_arrow = ea;
                e.tone = tone;
                diag.edges.push(e);
                return true;
            }
        }
    }
    false
}

fn unique_group_id(diag: &Diagram, desired: &str) -> String {
    let base = if desired.is_empty() {
        "group"
    } else {
        desired
    };
    if diag.find_group(base).is_none() {
        return base.to_string();
    }
    let mut k = 2usize;
    loop {
        let cand = format!("{base}_{k}");
        if diag.find_group(&cand).is_none() {
            return cand;
        }
        k += 1;
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
    {
        Some(&s[prefix.len()..])
    } else {
        None
    }
}

fn split_semicolons(s: &str) -> Vec<&str> {
    split_unbracketed(s, ';')
}

fn split_unbracketed(s: &str, delim: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_quote = false;
    let mut depth = 0i32;
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote {
            match ch {
                '[' | '(' | '{' => depth += 1,
                ']' | ')' | '}' => depth = (depth - 1).max(0),
                _ => {}
            }
            if depth == 0 && ch == delim {
                out.push(&s[start..i]);
                start = i + ch.len_utf8();
            }
        }
    }
    out.push(&s[start..]);
    out
}

fn extract_css_colors(css: &str) -> (Option<String>, Option<String>) {
    let mut fill = None;
    let mut stroke = None;
    for part in css.split(',') {
        let p = part.trim();
        if let Some((k, v)) = p.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if val.starts_with('#') && (val.len() == 4 || val.len() == 7 || val.len() == 9) {
                if key == "fill" {
                    fill = Some(val.to_string());
                } else if key == "stroke" {
                    stroke = Some(val.to_string());
                }
            }
        }
    }
    (fill, stroke)
}

fn infer_tone_from_css(css: &str) -> Tone {
    let low = css.to_ascii_lowercase();
    if low.contains("green") || low.contains("#10b981") || low.contains("#22c55e") {
        Tone::Success
    } else if low.contains("red") || low.contains("#ef4444") || low.contains("#f43f5e") {
        Tone::Danger
    } else if low.contains("yellow") || low.contains("amber") || low.contains("orange") {
        Tone::Warning
    } else if low.contains("blue") || low.contains("cyan") {
        Tone::Info
    } else if low.contains("purple") || low.contains("indigo") {
        Tone::Primary
    } else {
        Tone::Accent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mermaid_flowchart_with_subgraphs() {
        let src = r#"
            flowchart LR
              A([Client]) -->|HTTPS| B[API Gateway]
              subgraph Backend [Core Services]
                B --> C{Router}
                C -->|Read| D[(Postgres)]
                C -.->|Async| E[/Kafka/]
              end
        "#;
        assert!(is_mermaid(src));
        let d = parse_mermaid(src).expect("mmd flowchart");
        assert_eq!(d.kind, DiagramKind::Flow);
        assert_eq!(d.direction, Direction::Lr);
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.nodes.len(), 5);
        assert_eq!(d.find_node("D").unwrap().shape, NodeShape::Cylinder);
        assert_eq!(d.edges.len(), 4);
        assert_eq!(d.edges[3].style, EdgeStyle::Dashed);
    }

    #[test]
    fn parses_mermaid_sequence() {
        let src = r#"
            sequenceDiagram
              participant U as User
              participant A as Agent
              U->>+A: Run tests
              loop Retry
                A->>A: Fix error
              end
              A-->>-U: All green
        "#;
        let d = parse_mermaid(src).expect("mmd seq");
        assert_eq!(d.kind, DiagramKind::Sequence);
        assert_eq!(d.participants.len(), 2);
        assert_eq!(d.participants[0].label, "User");
    }

    #[test]
    fn parses_mermaid_er_and_state() {
        let er = r#"
            erDiagram
              USER {
                uuid id PK
                string email UK
              }
              USER ||--o{ ORDER : places
        "#;
        let d = parse_mermaid(er).expect("mmd er");
        assert_eq!(d.kind, DiagramKind::Er);
        assert_eq!(d.nodes[0].fields.len(), 2);

        let st = r#"
            stateDiagram-v2
              [*] --> Idle
              Idle --> Running : start
              Running --> [*]
        "#;
        let ds = parse_mermaid(st).expect("mmd state");
        assert_eq!(ds.kind, DiagramKind::State);
        assert_eq!(ds.edges.len(), 3);
    }
}
