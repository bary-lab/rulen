//! Mermaid compatibility parser (`flowchart`/`graph`, `sequenceDiagram`, `stateDiagram-v2`,
//! `erDiagram`, `classDiagram`, `timeline`, `gantt`, `mindmap`, `pie`, `quadrantChart`) with full
//! GitHub Mermaid CSS styling (`classDef`, `class`, `:::cls`, `style`, `linkStyle`) and `%%{init:...}%%`.

use std::collections::{BTreeMap, HashMap};

use rulen_ast::{
    ArrowKind, Cardinality, Diagram, DiagramKind, Direction, Edge, EdgeStyle, GanttStatus,
    GanttTask, Group, NodeShape, NoteSide, PieSlice, QuadrantPoint, QuadrantSpec, SeqBlockKind,
    SeqEvent, SeqParticipant, TableField, TimelinePeriod, Tone,
};

use crate::native::unquote;
use crate::ParseError;

#[derive(Debug, Clone, Default)]
struct MmdInitConfig {
    theme: Option<String>,
    sketch: bool,
}

#[derive(Debug, Clone, Default)]
struct MmdCssStyle {
    fill: Option<String>,
    stroke: Option<String>,
    color: Option<String>,
    stroke_width: Option<f64>,
    edge_dash: Option<EdgeStyle>,
    node_dashed: bool,
    tone: Option<Tone>,
}

/// Extract and strip `%%{init: ...}%%` directives (single-line or multi-line) while preserving line count.
fn extract_init_directives(input: &str) -> (String, MmdInitConfig) {
    let mut cfg = MmdInitConfig::default();
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("%%{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        if let Some(end) = after.find("}%%") {
            let body = &after[..end];
            parse_init_body(body, &mut cfg);
            // Preserve newline count for accurate diagnostic line numbers
            for ch in body.chars() {
                if ch == '\n' {
                    out.push('\n');
                }
            }
            rest = &after[end + 3..];
        } else {
            // Unclosed directive: skip to end without panicking
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    (out, cfg)
}

fn parse_init_body(body: &str, cfg: &mut MmdInitConfig) {
    if let Some(raw_theme) = extract_init_string_field(body, "theme") {
        let mapped = match raw_theme.trim().to_ascii_lowercase().as_str() {
            "dark" => "linear-dark",
            "default" | "base" | "neutral" | "light" => "stripe-light",
            "forest" => "notion",
            "linear-dark" => "linear-dark",
            "stripe-light" => "stripe-light",
            "blueprint" => "blueprint",
            "notion" => "notion",
            "nord" => "nord",
            "vercel-mono" | "vercel" | "mono" => "vercel-mono",
            _ => raw_theme.trim(),
        };
        if !mapped.is_empty() {
            cfg.theme = Some(mapped.to_string());
        }
    }
    if let Some(look) = extract_init_string_field(body, "look") {
        let low = look.trim().to_ascii_lowercase();
        if low == "handdrawn" || low == "hand-drawn" || low == "sketch" {
            cfg.sketch = true;
        }
    }
}

/// Extract a string value for key `field` inside single- or double-quoted JS/JSON object text.
fn extract_init_string_field(body: &str, field: &str) -> Option<String> {
    let low = body.to_ascii_lowercase();
    let mut search_from = 0usize;
    while let Some(rel) = low[search_from..].find(field) {
        let pos = search_from + rel;
        let before_ok = pos == 0
            || matches!(
                body.as_bytes()[pos - 1],
                b'{' | b',' | b' ' | b'\t' | b'\n' | b'\r' | b'\'' | b'"'
            );
        let mut cur = pos + field.len();
        search_from = cur;
        if !before_ok {
            continue;
        }
        // Skip optional closing quote around key
        if cur < body.len() && matches!(body.as_bytes()[cur], b'\'' | b'"') {
            cur += 1;
        }
        while cur < body.len() && body.as_bytes()[cur].is_ascii_whitespace() {
            cur += 1;
        }
        if cur >= body.len() || body.as_bytes()[cur] != b':' {
            continue;
        }
        cur += 1;
        while cur < body.len() && body.as_bytes()[cur].is_ascii_whitespace() {
            cur += 1;
        }
        if cur >= body.len() {
            return None;
        }
        let q = body.as_bytes()[cur];
        if q == b'\'' || q == b'"' {
            cur += 1;
            let start = cur;
            while cur < body.len() && body.as_bytes()[cur] != q {
                let step = body[cur..].chars().next().map_or(1, char::len_utf8);
                cur += step;
            }
            return Some(body[start..cur].to_string());
        }
    }
    None
}

/// Detect whether the source begins with a Mermaid diagram header.
pub fn is_mermaid(input: &str) -> bool {
    let (cleaned, _) = extract_init_directives(input);
    for raw in cleaned.lines() {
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
            || low.starts_with("classdiagram")
            || low == "timeline"
            || low.starts_with("timeline ")
            || low == "gantt"
            || low.starts_with("gantt ")
            || low == "mindmap"
            || low.starts_with("mindmap ")
            || low == "pie"
            || low.starts_with("pie ")
            || low == "quadrantchart"
            || low.starts_with("quadrantchart ");
    }
    false
}

pub fn parse_mermaid(input: &str) -> Result<Diagram, ParseError> {
    let (cleaned, init_cfg) = extract_init_directives(input);
    let mut header_idx = 0usize;
    let mut header_line = "";
    for (idx, raw) in cleaned.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with("%%") {
            continue;
        }
        header_idx = idx;
        header_line = trimmed;
        break;
    }

    let low = header_line.to_ascii_lowercase();
    let rest: Vec<(usize, &str)> = cleaned
        .lines()
        .enumerate()
        .skip(header_idx + 1)
        .collect();

    let mut diag = if low.starts_with("flowchart") || low.starts_with("graph") {
        let dir = header_line
            .split_whitespace()
            .nth(1)
            .and_then(Direction::from_str_loose)
            .unwrap_or(Direction::Tb);
        parse_mermaid_flowchart(dir, &rest)?
    } else if low.starts_with("sequencediagram") {
        parse_mermaid_sequence(&rest)?
    } else if low.starts_with("statediagram") {
        parse_mermaid_state(&rest)?
    } else if low.starts_with("erdiagram") {
        parse_mermaid_er(&rest)?
    } else if low.starts_with("classdiagram") {
        parse_mermaid_class(&rest)?
    } else if low == "timeline" || low.starts_with("timeline ") {
        parse_mermaid_timeline(&rest)?
    } else if low == "gantt" || low.starts_with("gantt ") {
        parse_mermaid_gantt(&rest)?
    } else if low == "mindmap" || low.starts_with("mindmap ") {
        parse_mermaid_mindmap(&rest)?
    } else if low == "pie" || low.starts_with("pie ") {
        parse_mermaid_pie(header_line, &rest)?
    } else if low == "quadrantchart" || low.starts_with("quadrantchart ") {
        parse_mermaid_quadrant(&rest)?
    } else {
        return Err(ParseError::new(
            header_idx + 1,
            format!("unrecognized Mermaid header: {header_line}"),
        ));
    };

    if diag.theme.is_none()
        && let Some(t) = init_cfg.theme
    {
        diag.theme = Some(t);
    }
    if init_cfg.sketch {
        diag.sketch = true;
    }
    Ok(diag)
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
    let mut class_defs: BTreeMap<String, MmdCssStyle> = BTreeMap::new();
    let mut pending_classes: Vec<(String, String)> = Vec::new();
    let mut pending_node_styles: Vec<(String, MmdCssStyle)> = Vec::new();
    let mut link_default_style: Option<MmdCssStyle> = None;
    let mut link_indexed_styles: Vec<(Vec<usize>, MmdCssStyle)> = Vec::new();

    for &(idx, raw) in lines {
        let line_no = idx + 1;
        let cleaned = strip_mmd_comment(raw).trim();
        if cleaned.is_empty() {
            continue;
        }
        let cleaned_low = cleaned.to_ascii_lowercase();
        let stmts: Vec<&str> = if cleaned_low.starts_with("classdef ")
            || cleaned_low.starts_with("style ")
            || cleaned_low.starts_with("linkstyle ")
        {
            vec![cleaned.trim_end_matches(';').trim()]
        } else {
            split_semicolons(cleaned)
        };

        for stmt in stmts {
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
                if let Some(cls_csv) = parts.next() {
                    let style_str: String = parts.collect::<Vec<_>>().join(" ");
                    let parsed_css = parse_mermaid_css(&style_str);
                    for cls in cls_csv.split(',') {
                        let cls = cls.trim();
                        if !cls.is_empty() {
                            class_defs.insert(cls.to_string(), parsed_css.clone());
                        }
                    }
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
                    let parsed_css = parse_mermaid_css(&css);
                    diag.ensure_node(nid, group_stack.last().map(String::as_str));
                    pending_node_styles.push((nid.to_string(), parsed_css));
                }
                continue;
            }
            if low.starts_with("linkstyle ") {
                let mut parts = stmt.split_whitespace();
                let _ = parts.next();
                if let Some(target) = parts.next() {
                    let css: String = parts.collect::<Vec<_>>().join(" ");
                    let parsed_css = parse_mermaid_css(&css);
                    if target.eq_ignore_ascii_case("default") {
                        link_default_style = Some(parsed_css);
                    } else {
                        let idxs: Vec<usize> = target
                            .split(',')
                            .filter_map(|t| t.trim().parse::<usize>().ok())
                            .collect();
                        if !idxs.is_empty() {
                            link_indexed_styles.push((idxs, parsed_css));
                        }
                    }
                }
                continue;
            }
            if low.starts_with("click ") {
                continue;
            }

            let cur_parent = group_stack.last().map(String::as_str);
            parse_mmd_flow_stmt(&mut diag, stmt, cur_parent, &mut pending_classes, line_no)?;
        }
    }

    // Apply classDef styles first (`class A,B cls` and `A[Label]:::cls`)
    for (nid, cls) in pending_classes {
        if let Some(css) = class_defs.get(&cls)
            && let Some(n) = diag.find_node_mut(&nid)
        {
            apply_css_to_node(n, css);
        }
    }
    // Apply per-node `style A ...` second so inline style overrides classDef cleanly
    for (nid, css) in pending_node_styles {
        if let Some(n) = diag.find_node_mut(&nid) {
            apply_css_to_node(n, &css);
        }
    }
    // Apply `linkStyle default ...` and indexed `linkStyle 0,2 ...` to edges
    if let Some(ref def_css) = link_default_style {
        for e in &mut diag.edges {
            apply_css_to_edge(e, def_css);
        }
    }
    for (idxs, css) in link_indexed_styles {
        for idx in idxs {
            if let Some(e) = diag.edges.get_mut(idx) {
                apply_css_to_edge(e, &css);
            }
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
    // Strip optional `:::className` (or multiple chained `:::c1:::c2`)
    let (core, classes): (&str, Vec<String>) = if let Some(pos) = atom.find(":::") {
        let cls_list = atom[pos + 3..]
            .split(":::")
            .flat_map(|s| s.split(','))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        (atom[..pos].trim(), cls_list)
    } else {
        (atom.trim(), Vec::new())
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

    for c in classes {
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

/// Parse Mermaid `timeline` roadmap diagrams (`title`, `section`, `period : event1 : event2`, `: continuation`).
fn parse_mermaid_timeline(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Timeline,
        ..Diagram::default()
    };
    let mut cur_section: Option<String> = None;

    for &(_idx, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "title ") {
            let t = unquote(rest.trim());
            if !t.is_empty() {
                diag.title = Some(t);
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "section ") {
            let s = unquote(rest.trim());
            if !s.is_empty() {
                cur_section = Some(s);
            }
            continue;
        }
        if let Some(after_colon) = line.strip_prefix(':') {
            // Continuation event(s) for the previous period column
            let events: Vec<String> = after_colon
                .split(':')
                .map(|e| unquote(e.trim()).replace("<br/>", "\n").replace("<br>", "\n"))
                .filter(|e| !e.is_empty())
                .collect();
            if let Some(last) = diag.timeline_periods.last_mut() {
                last.events.extend(events);
            } else if !events.is_empty() {
                diag.timeline_periods.push(TimelinePeriod {
                    section: cur_section.clone(),
                    label: "Milestone".to_string(),
                    events,
                });
            }
            continue;
        }

        if let Some((period_raw, evs_raw)) = line.split_once(':') {
            let period = unquote(period_raw.trim());
            let events: Vec<String> = evs_raw
                .split(':')
                .map(|e| unquote(e.trim()).replace("<br/>", "\n").replace("<br>", "\n"))
                .filter(|e| !e.is_empty())
                .collect();
            if !period.is_empty() {
                diag.timeline_periods.push(TimelinePeriod {
                    section: cur_section.clone(),
                    label: period,
                    events,
                });
            }
        } else {
            // Period header on its own line (events follow on `: ...` lines)
            diag.timeline_periods.push(TimelinePeriod {
                section: cur_section.clone(),
                label: unquote(line),
                events: Vec::new(),
            });
        }
    }

    Ok(diag)
}

/// Parse Mermaid `gantt` schedule/roadmap diagrams (`title`, `dateFormat`, `section`, `task :tags, id, start, dur`).
fn parse_mermaid_gantt(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Gantt,
        ..Diagram::default()
    };
    let mut cur_section = String::from("Schedule");
    let mut task_ends: HashMap<String, f64> = HashMap::new();
    let mut prev_end: Option<f64> = None;
    let mut uses_dates = false;

    for &(_idx, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "title ") {
            let t = unquote(rest.trim());
            if !t.is_empty() {
                diag.title = Some(t);
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "section ") {
            let s = unquote(rest.trim());
            if !s.is_empty() {
                cur_section = s;
            }
            continue;
        }
        if strip_prefix_ci(line, "dateformat ").is_some()
            || strip_prefix_ci(line, "axisformat ").is_some()
            || strip_prefix_ci(line, "excludes ").is_some()
            || strip_prefix_ci(line, "todaymarker ").is_some()
            || strip_prefix_ci(line, "tickinterval ").is_some()
            || strip_prefix_ci(line, "weekday ").is_some()
            || strip_prefix_ci(line, "click ").is_some()
        {
            continue;
        }

        let Some((label_raw, spec_raw)) = line.split_once(':') else {
            continue;
        };
        let label = unquote(label_raw.trim());
        if label.is_empty() {
            continue;
        }

        let mut is_done = false;
        let mut is_active = false;
        let mut is_crit = false;
        let mut is_milestone = false;
        let mut task_id: Option<String> = None;
        let mut after_id: Option<String> = None;
        let mut after_day: Option<f64> = None;
        let mut explicit_start: Option<f64> = None;
        let mut explicit_end: Option<f64> = None;
        let mut duration: Option<f64> = None;

        for raw_tok in spec_raw.split(',') {
            let tok = raw_tok.trim();
            if tok.is_empty() {
                continue;
            }
            let low = tok.to_ascii_lowercase();
            match low.as_str() {
                "done" => {
                    is_done = true;
                    continue;
                }
                "active" => {
                    is_active = true;
                    continue;
                }
                "crit" => {
                    is_crit = true;
                    continue;
                }
                "milestone" => {
                    is_milestone = true;
                    continue;
                }
                _ => {}
            }
            if let Some(rest) = strip_prefix_ci(tok, "after ") {
                let mut max_end: Option<f64> = None;
                for dep in rest.split_whitespace() {
                    if after_id.is_none() {
                        after_id = Some(dep.to_string());
                    }
                    if let Some(&e) = task_ends.get(dep) {
                        max_end = Some(max_end.map_or(e, |cur| cur.max(e)));
                    }
                }
                if max_end.is_some() {
                    after_day = max_end;
                }
                continue;
            }
            if let Some(day) = parse_gantt_date_to_days(tok) {
                uses_dates = true;
                if explicit_start.is_none() && after_day.is_none() {
                    explicit_start = Some(day);
                } else {
                    explicit_end = Some(day);
                }
                continue;
            }
            if let Some(dur) = parse_gantt_duration_days(tok) {
                duration = Some(dur);
                continue;
            }
            if task_id.is_none() {
                task_id = Some(tok.to_string());
            }
        }

        let start_day = explicit_start
            .or(after_day)
            .or(prev_end)
            .unwrap_or(0.0);
        let duration_days = if is_milestone {
            0.0
        } else if let Some(dur) = duration {
            dur.max(0.5)
        } else if let Some(end_d) = explicit_end {
            (end_d - start_day).max(1.0)
        } else {
            7.0
        };
        let end_day = start_day + duration_days;

        let id = task_id.unwrap_or_else(|| format!("task_{}", diag.gantt_tasks.len() + 1));
        task_ends.insert(id.clone(), end_day);
        prev_end = Some(end_day);

        let status = if is_milestone {
            GanttStatus::Milestone
        } else if is_crit {
            GanttStatus::Critical
        } else if is_done {
            GanttStatus::Done
        } else if is_active {
            GanttStatus::Active
        } else {
            GanttStatus::Normal
        };

        let start_label = if uses_dates {
            format_epoch_day_short(start_day.round() as i64)
        } else {
            format!("Day {}", start_day.round() as i64)
        };
        let end_label = if uses_dates {
            format_epoch_day_short(end_day.round() as i64)
        } else {
            format!("Day {}", end_day.round() as i64)
        };

        diag.gantt_tasks.push(GanttTask {
            id,
            label,
            section: cur_section.clone(),
            status,
            is_crit,
            is_milestone,
            start_day,
            duration_days,
            start_label,
            end_label,
            after: after_id,
        });
    }

    diag.gantt_uses_dates = uses_dates;
    Ok(diag)
}

/// Howard Hinnant's exact O(1) civil calendar `(year, month, day)` -> days since 1970-01-01.
pub fn civil_to_days(year: i64, month: u32, day: u32) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + (doe as i64) - 719_468
}

/// Exact inverse: days since 1970-01-01 -> `(year, month, day)`.
pub fn days_to_civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

pub fn format_epoch_day_short(day: i64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (_, m, d) = days_to_civil(day);
    let mon = MONTHS.get(m.saturating_sub(1) as usize).copied().unwrap_or("Jan");
    format!("{mon} {d:02}")
}

fn parse_gantt_date_to_days(tok: &str) -> Option<f64> {
    let sep = if tok.contains('-') {
        '-'
    } else if tok.contains('/') {
        '/'
    } else {
        return None;
    };
    let parts: Vec<&str> = tok.split(sep).collect();
    if parts.len() == 3 {
        let a = parts[0].parse::<i64>().ok()?;
        let b = parts[1].parse::<u32>().ok()?;
        let c = parts[2].parse::<u32>().ok()?;
        let (y, m, d) = if parts[0].len() == 4 {
            (a, b, c)
        } else if parts[2].len() == 4 {
            (c as i64, b, a as u32)
        } else {
            return None;
        };
        if (1..=12).contains(&m) && (1..=31).contains(&d) && (1970..=2200).contains(&y) {
            return Some(civil_to_days(y, m, d) as f64);
        }
    } else if parts.len() == 2 && parts[0].len() == 4 {
        let y = parts[0].parse::<i64>().ok()?;
        let m = parts[1].parse::<u32>().ok()?;
        if (1..=12).contains(&m) && (1970..=2200).contains(&y) {
            return Some(civil_to_days(y, m, 1) as f64);
        }
    }
    None
}

fn parse_gantt_duration_days(tok: &str) -> Option<f64> {
    let t = tok.trim();
    if t.len() < 2 {
        return None;
    }
    let last = t.as_bytes()[t.len() - 1];
    let num_s = &t[..t.len() - 1];
    let v = num_s.parse::<f64>().ok()?;
    if !v.is_finite() || v < 0.0 || v > 3650.0 {
        return None;
    }
    match last {
        b'd' | b'D' => Some(v),
        b'w' | b'W' => Some(v * 7.0),
        b'M' => Some(v * 30.0),
        b'h' | b'H' => Some((v / 24.0).max(0.25)),
        b'm' => Some((v / 1440.0).max(0.1)),
        _ => None,
    }
}

fn parse_mermaid_css(css: &str) -> MmdCssStyle {
    let mut style = MmdCssStyle::default();
    // Split on ',' or ';' outside parentheses (so `rgb(30, 41, 59)` stays intact!)
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut paren = 0i32;
    for (i, ch) in css.char_indices() {
        match ch {
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            ',' | ';' if paren == 0 => {
                parts.push(&css[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&css[start..]);

    for raw in parts {
        let p = raw.trim();
        if let Some((k, v)) = p.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().trim_end_matches("!important").trim();
            if val.is_empty() {
                continue;
            }
            match key.as_str() {
                "fill" if is_css_color_token(val) => {
                    style.fill = Some(val.to_string());
                }
                "stroke" if is_css_color_token(val) => {
                    style.stroke = Some(val.to_string());
                }
                "color" if is_css_color_token(val) => {
                    style.color = Some(val.to_string());
                }
                "stroke-width" => {
                    let num = val
                        .trim_end_matches("px")
                        .trim_end_matches("pt")
                        .trim();
                    if let Ok(w) = num.parse::<f64>()
                        && w.is_finite()
                        && w > 0.0
                    {
                        style.stroke_width = Some(w.clamp(0.5, 8.0));
                    }
                }
                "stroke-dasharray" => {
                    let low = val.to_ascii_lowercase();
                    if low != "none" && low != "0" {
                        let first = val
                            .split(|c: char| c.is_whitespace() || c == ',')
                            .find_map(|n| n.parse::<f64>().ok())
                            .unwrap_or(5.0);
                        style.edge_dash = Some(if first <= 2.5 {
                            EdgeStyle::Dotted
                        } else {
                            EdgeStyle::Dashed
                        });
                        style.node_dashed = true;
                    }
                }
                _ => {}
            }
        }
    }
    style.tone = Some(infer_tone_from_css(css));
    style
}

fn is_css_color_token(val: &str) -> bool {
    let v = val.trim();
    if let Some(hex) = v.strip_prefix('#') {
        return hex.is_ascii()
            && matches!(hex.len(), 3 | 6 | 8)
            && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let low = v.to_ascii_lowercase();
    if (low.starts_with("rgb(") || low.starts_with("rgba(")) && low.ends_with(')') {
        return true;
    }
    v.is_ascii() && v.bytes().all(|b| b.is_ascii_alphabetic()) && v.len() >= 3 && v.len() <= 20
}

fn apply_css_to_node(node: &mut rulen_ast::Node, css: &MmdCssStyle) {
    if let Some(ref f) = css.fill {
        node.custom_fill = Some(f.clone());
    }
    if let Some(ref s) = css.stroke {
        node.custom_stroke = Some(s.clone());
    }
    if let Some(ref c) = css.color {
        node.custom_text = Some(c.clone());
    }
    if let Some(sw) = css.stroke_width {
        node.custom_stroke_width = Some(sw);
    }
    if css.node_dashed {
        node.custom_dashed = true;
    }
    if node.tone == Tone::Neutral
        && let Some(t) = css.tone
    {
        node.tone = t;
    }
}

fn apply_css_to_edge(edge: &mut Edge, css: &MmdCssStyle) {
    if let Some(ref s) = css.stroke {
        edge.custom_stroke = Some(s.clone());
    }
    if let Some(sw) = css.stroke_width {
        edge.custom_stroke_width = Some(sw);
    }
    if let Some(dash_style) = css.edge_dash {
        edge.style = dash_style;
    }
    if edge.tone == Tone::Neutral
        && let Some(t) = css.tone
    {
        edge.tone = t;
    }
}

fn parse_mermaid_mindmap(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Mindmap,
        direction: Direction::Lr,
        ..Diagram::default()
    };

    const LIMB_TONES: [Tone; 6] = [
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Info,
        Tone::Danger,
        Tone::Primary,
    ];

    // Stack of (indent_cols, node_index, limb_tone)
    let mut stack: Vec<(usize, usize, Tone)> = Vec::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();
    let mut limb_count = 0usize;
    let mut last_node_idx: Option<usize> = None;

    for &(_, raw) in lines {
        let cleaned = strip_mmd_comment(raw);
        let trimmed = cleaned.trim();
        if trimmed.is_empty() {
            continue;
        }

        // Metadata / decorator lines attached to previous node or diagram
        if let Some(rest) = strip_prefix_ci(trimmed, "acctitle:") {
            let t = rest.trim();
            if !t.is_empty() {
                diag.title = Some(t.to_string());
            }
            continue;
        }
        if diag.nodes.is_empty()
            && let Some(rest) = strip_prefix_ci(trimmed, "title:")
        {
            let t = unquote(rest.trim());
            if !t.is_empty() {
                diag.title = Some(t);
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(trimmed, "::icon(") {
            if let Some(inner) = rest.strip_suffix(')')
                && let Some(idx) = last_node_idx
                && let Some(icon) = map_mindmap_icon(inner)
            {
                diag.nodes[idx].icon = Some(icon.to_string());
            }
            continue;
        }
        if trimmed.starts_with(":::") {
            if let Some(idx) = last_node_idx {
                let cls_hint = trimmed.trim_start_matches(':').trim();
                let t = infer_tone_from_css(cls_hint);
                if t != Tone::Accent {
                    diag.nodes[idx].tone = t;
                }
            }
            continue;
        }

        // Measure indentation (tab = 4 spaces)
        let indent = cleaned
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum::<usize>();

        // Strip trailing inline `:::cls` if present
        let (node_part, inline_cls) = if let Some(pos) = trimmed.rfind(":::") {
            (trimmed[..pos].trim(), Some(trimmed[pos + 3..].trim()))
        } else {
            (trimmed, None)
        };
        if node_part.is_empty() {
            continue;
        }

        let (raw_id, shape, raw_label) = parse_mindmap_node_token(node_part);
        let label = unquote(raw_label)
            .replace("<br/>", "\n")
            .replace("<br>", "\n")
            .replace("\\n", "\n");
        let label = if label.trim().is_empty() {
            node_part.to_string()
        } else {
            label.trim().to_string()
        };

        while let Some(&(top_ind, _, _)) = stack.last() {
            if top_ind >= indent {
                stack.pop();
            } else {
                break;
            }
        }

        let parent_info = if let Some(&(_, pidx, ptone)) = stack.last() {
            Some((pidx, ptone))
        } else if !diag.nodes.is_empty() {
            // Resilient fallback if a second unindented line appears: attach to root
            Some((0, Tone::Primary))
        } else {
            None
        };

        let depth = if parent_info.is_none() {
            0
        } else if stack.len() <= 1 {
            1
        } else {
            stack.len()
        };

        let tone = if depth == 0 {
            Tone::Primary
        } else if depth == 1 {
            let t = LIMB_TONES[limb_count % LIMB_TONES.len()];
            limb_count += 1;
            t
        } else {
            parent_info.map(|(_, t)| t).unwrap_or(Tone::Accent)
        };

        let base_id = raw_id
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("mm_{}", diag.nodes.len()));
        let count = used_ids.entry(base_id.clone()).or_insert(0);
        let unique_id = if *count == 0 {
            *count = 1;
            base_id
        } else {
            let id = format!("{base_id}_{}", *count);
            *count += 1;
            id
        };

        let resolved_shape = match shape {
            Some(sh) => sh,
            None => match depth {
                0 => NodeShape::Pill,
                1 => NodeShape::Rounded,
                _ => NodeShape::Card,
            },
        };

        let order = diag.nodes.len();
        let mut node = rulen_ast::Node::new(unique_id.clone(), label, order);
        node.shape = resolved_shape;
        node.tone = tone;
        if let Some(cls) = inline_cls {
            let ct = infer_tone_from_css(cls);
            if ct != Tone::Accent {
                node.tone = ct;
            }
        }
        diag.nodes.push(node);

        if let Some((pidx, _)) = parent_info {
            let parent_id = diag.nodes[pidx].id.clone();
            let eid = diag.edges.len();
            let mut edge = Edge::new(eid, parent_id, unique_id);
            edge.end_arrow = ArrowKind::None;
            edge.tone = tone;
            diag.edges.push(edge);
        }

        stack.push((indent, order, tone));
        last_node_idx = Some(order);
    }

    Ok(diag)
}

fn is_ident_prefix(s: &str) -> bool {
    s.is_empty()
        || (s.is_ascii()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn parse_mindmap_node_token(tok: &str) -> (Option<&str>, Option<NodeShape>, &str) {
    let t = tok.trim();
    // Order from longest / most specific delimiters to shortest
    let patterns: &[(&str, &str, NodeShape)] = &[
        ("(((", ")))", NodeShape::DoubleCircle),
        ("((", "))", NodeShape::Circle),
        ("))", "((", NodeShape::Bang),
        (")", "(", NodeShape::Cloud),
        ("{{", "}}", NodeShape::Hexagon),
        ("[", "]", NodeShape::Rect),
        ("(", ")", NodeShape::Rounded),
    ];
    for &(open, close, shape) in patterns {
        if let Some(without_close) = t.strip_suffix(close)
            && let Some(open_pos) = without_close.find(open)
        {
            let prefix = &without_close[..open_pos];
            let inner = without_close[open_pos + open.len()..].trim();
            if is_ident_prefix(prefix) && !inner.is_empty() {
                let id = if prefix.is_empty() {
                    None
                } else {
                    Some(prefix)
                };
                return (id, Some(shape), inner);
            }
        }
    }
    (None, None, t)
}

fn map_mindmap_icon(raw: &str) -> Option<&'static str> {
    let low = raw.to_ascii_lowercase();
    for &(needle, icon) in &[
        ("cloud", "cloud"),
        ("database", "db"),
        ("db", "db"),
        ("shield", "shield"),
        ("lock", "shield"),
        ("security", "shield"),
        ("brain", "llm"),
        ("robot", "llm"),
        ("sparkles", "llm"),
        ("llm", "llm"),
        ("gpu", "gpu"),
        ("bolt", "gpu"),
        ("rocket", "gpu"),
        ("cpu", "server"),
        ("server", "server"),
        ("code", "code"),
        ("terminal", "terminal"),
        ("cube", "k8s"),
        ("cubes", "k8s"),
        ("k8s", "k8s"),
        ("layer", "layers"),
        ("globe", "globe"),
        ("network", "mesh"),
        ("chart", "metrics"),
        ("gauge", "metrics"),
        ("user", "user"),
        ("users", "user"),
        ("search", "search"),
        ("cache", "cache"),
        ("queue", "queue"),
        ("book", "doc"),
        ("file", "doc"),
        ("gear", "cog"),
        ("cog", "cog"),
    ] {
        if low.contains(needle) {
            return Some(icon);
        }
    }
    None
}

fn parse_mermaid_pie(header: &str, lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Pie,
        ..Diagram::default()
    };

    // Header may be: `pie`, `pie showData`, `pie title My Chart`, `pie showData title My Chart`
    let after_pie = header
        .get(3..)
        .unwrap_or("")
        .trim();
    let mut rest_hdr = after_pie;
    if let Some(r) = strip_prefix_ci(rest_hdr, "showdata") {
        diag.pie_show_data = true;
        rest_hdr = r.trim();
    }
    if let Some(r) = strip_prefix_ci(rest_hdr, "title ") {
        let t = unquote(r.trim());
        if !t.is_empty() {
            diag.title = Some(t);
        }
    }

    for &(_, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("showdata") {
            diag.pie_show_data = true;
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "title ") {
            let t = unquote(rest.trim());
            if !t.is_empty() {
                diag.title = Some(t);
            }
            continue;
        }
        if strip_prefix_ci(line, "acctitle:").is_some()
            || strip_prefix_ci(line, "accdescr:").is_some()
        {
            continue;
        }
        if let Some((lbl_raw, val_raw)) = line.rsplit_once(':') {
            let label = unquote(lbl_raw.trim());
            let val_clean = val_raw.trim().trim_end_matches(';').trim();
            if !label.is_empty()
                && let Ok(v) = val_clean.parse::<f64>()
                && v.is_finite()
                && v > 0.0
            {
                diag.pie_slices.push(PieSlice { label, value: v });
            }
        }
    }

    Ok(diag)
}

fn parse_mermaid_quadrant(lines: &[(usize, &str)]) -> Result<Diagram, ParseError> {
    let mut diag = Diagram {
        kind: DiagramKind::Quadrant,
        ..Diagram::default()
    };
    let mut spec = QuadrantSpec::default();

    for &(_, raw) in lines {
        let line = strip_mmd_comment(raw).trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "title ") {
            let t = unquote(rest.trim());
            if !t.is_empty() {
                diag.title = Some(t);
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "x-axis ") {
            if let Some((lo, hi)) = rest.split_once("-->") {
                spec.x_low = unquote(lo.trim());
                spec.x_high = unquote(hi.trim());
            } else {
                spec.x_high = unquote(rest.trim());
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "y-axis ") {
            if let Some((lo, hi)) = rest.split_once("-->") {
                spec.y_low = unquote(lo.trim());
                spec.y_high = unquote(hi.trim());
            } else {
                spec.y_high = unquote(rest.trim());
            }
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "quadrant-1 ") {
            spec.q1 = unquote(rest.trim());
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "quadrant-2 ") {
            spec.q2 = unquote(rest.trim());
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "quadrant-3 ") {
            spec.q3 = unquote(rest.trim());
            continue;
        }
        if let Some(rest) = strip_prefix_ci(line, "quadrant-4 ") {
            spec.q4 = unquote(rest.trim());
            continue;
        }
        if strip_prefix_ci(line, "classdef ").is_some()
            || strip_prefix_ci(line, "acctitle:").is_some()
            || strip_prefix_ci(line, "accdescr:").is_some()
        {
            continue;
        }

        // Plotted point: `Label: [0.85, 0.92]` + optional `radius: 10, color: #10b981`
        if let Some(lb) = line.rfind('[')
            && let Some(rb_rel) = line[lb..].find(']')
        {
            let rb = lb + rb_rel;
            let before = line[..lb].trim();
            let Some(lbl_part) = before.strip_suffix(':') else {
                continue;
            };
            let lbl_no_cls = lbl_part
                .split_once(":::")
                .map(|(l, _)| l)
                .unwrap_or(lbl_part);
            let label = unquote(lbl_no_cls.trim());
            if label.is_empty() {
                continue;
            }
            let coords = &line[lb + 1..rb];
            let mut nums = coords.split(',').map(|s| s.trim().parse::<f64>().ok());
            let (Some(Some(x)), Some(Some(y))) = (nums.next(), nums.next()) else {
                continue;
            };
            if !x.is_finite() || !y.is_finite() {
                continue;
            }

            let mut radius = None;
            let mut custom_color = None;
            let tail = line[rb + 1..].trim();
            if !tail.is_empty() {
                for part in tail.split(',') {
                    if let Some((k, v)) = part.split_once(':') {
                        let key = k.trim().to_ascii_lowercase();
                        let val = v.trim();
                        match key.as_str() {
                            "radius" => {
                                if let Ok(r) = val.trim_end_matches("px").trim().parse::<f64>()
                                    && r.is_finite()
                                    && r > 0.0
                                {
                                    radius = Some(r.clamp(4.0, 18.0));
                                }
                            }
                            "color" | "fill" if is_css_color_token(val) => {
                                custom_color = Some(val.to_string());
                            }
                            _ => {}
                        }
                    }
                }
            }

            spec.points.push(QuadrantPoint {
                label,
                x: x.clamp(0.0, 1.0),
                y: y.clamp(0.0, 1.0),
                radius,
                custom_color,
            });
        }
    }

    diag.quadrant = Some(spec);
    Ok(diag)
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

    #[test]
    fn parses_mermaid_classdef_style_linkstyle_and_init_directives() {
        let src = r#"
            %%{
              init: {
                'theme': 'dark',
                'look': 'handDrawn'
              }
            }%%
            flowchart LR
              classDef api fill:#1e293b,stroke:#38bdf8,color:#f8fafc,stroke-width:2.5px
              classDef warn fill:#451a03,stroke:#fbbf24,color:white,stroke-dasharray:5 4
              A[Gateway]:::api --> B[Worker]
              B --> C{Fallback}:::warn
              class B api
              style B fill:#052e16,stroke:#34d399,color:#dcfce7,stroke-width:3px
              linkStyle default stroke:#64748b,stroke-width:1.5px
              linkStyle 0 stroke:#38bdf8,stroke-width:2.5px
              linkStyle 1 stroke:orange,stroke-dasharray:6 4
        "#;
        assert!(is_mermaid(src));
        let d = parse_mermaid(src).expect("parse styled mermaid");
        assert_eq!(d.theme.as_deref(), Some("linear-dark"));
        assert!(d.sketch);

        let a = d.find_node("A").unwrap();
        assert_eq!(a.custom_fill.as_deref(), Some("#1e293b"));
        assert_eq!(a.custom_stroke.as_deref(), Some("#38bdf8"));
        assert_eq!(a.custom_text.as_deref(), Some("#f8fafc"));
        assert_eq!(a.custom_stroke_width, Some(2.5));

        // Per-node `style B` must override `class B api`
        let b = d.find_node("B").unwrap();
        assert_eq!(b.custom_fill.as_deref(), Some("#052e16"));
        assert_eq!(b.custom_stroke.as_deref(), Some("#34d399"));
        assert_eq!(b.custom_text.as_deref(), Some("#dcfce7"));
        assert_eq!(b.custom_stroke_width, Some(3.0));

        let c = d.find_node("C").unwrap();
        assert!(c.custom_dashed);
        assert_eq!(c.custom_text.as_deref(), Some("white"));

        assert_eq!(d.edges.len(), 2);
        assert_eq!(d.edges[0].custom_stroke.as_deref(), Some("#38bdf8"));
        assert_eq!(d.edges[0].custom_stroke_width, Some(2.5));
        assert_eq!(d.edges[1].custom_stroke.as_deref(), Some("orange"));
        assert_eq!(d.edges[1].style, EdgeStyle::Dashed);
    }

    #[test]
    fn parses_mermaid_timeline_and_gantt_roadmaps() {
        let tl = r#"
            %%{init: {'theme': 'nord'}}%%
            timeline
              title Release History
              section Core
                2025 Q4 : Engine v1 : SVG Backend
                        : Pure-Rust PNG
              section Interop
                2026 Q1 : Mermaid classDef : Timeline & Gantt
        "#;
        assert!(is_mermaid(tl));
        let dt = parse_mermaid(tl).expect("parse timeline");
        assert_eq!(dt.kind, DiagramKind::Timeline);
        assert_eq!(dt.theme.as_deref(), Some("nord"));
        assert_eq!(dt.title.as_deref(), Some("Release History"));
        assert_eq!(dt.timeline_periods.len(), 2);
        assert_eq!(dt.timeline_periods[0].events.len(), 3);
        assert_eq!(dt.timeline_periods[1].section.as_deref(), Some("Interop"));

        let gn = r#"
            gantt
              title Platform Schedule
              dateFormat YYYY-MM-DD
              section Build
              Design API :done, t1, 2026-01-01, 10d
              Implement  :active, crit, t2, after t1, 2w
              Ship v4.2  :milestone, m1, after t2, 0d
        "#;
        assert!(is_mermaid(gn));
        let dg = parse_mermaid(gn).expect("parse gantt");
        assert_eq!(dg.kind, DiagramKind::Gantt);
        assert_eq!(dg.title.as_deref(), Some("Platform Schedule"));
        assert!(dg.gantt_uses_dates);
        assert_eq!(dg.gantt_tasks.len(), 3);
        assert_eq!(dg.gantt_tasks[0].duration_days, 10.0);
        assert_eq!(dg.gantt_tasks[1].duration_days, 14.0);
        assert!(dg.gantt_tasks[1].is_crit);
        assert_eq!(dg.gantt_tasks[1].start_day, dg.gantt_tasks[0].start_day + 10.0);
        assert!(dg.gantt_tasks[2].is_milestone);
        assert_eq!(days_to_civil(civil_to_days(2026, 2, 28)), (2026, 2, 28));
    }

    #[test]
    fn parses_mermaid_mindmap_all_shapes_icons_and_limb_tones() {
        let src = r#"
            %%{init: {'theme': 'linear-dark'}}%%
            mindmap
              title: AI Capabilities
              root((Central Hub))
                (Rounded Limb)
                  ::icon(fa fa-bolt)
                  [Square Node]
                  Serving (vLLM)
                ((Circle Limb))
                  ))Bang Alert((
                  )Cloud Store(
                  {{Hexagon Mesh}}
        "#;
        assert!(is_mermaid(src));
        let d = parse_mermaid(src).expect("parse mindmap");
        assert_eq!(d.kind, DiagramKind::Mindmap);
        assert_eq!(d.title.as_deref(), Some("AI Capabilities"));
        assert_eq!(d.nodes.len(), 8);
        assert_eq!(d.edges.len(), 7);
        assert_eq!(d.nodes[0].id, "root");
        assert_eq!(d.nodes[0].shape, NodeShape::Circle);
        assert_eq!(d.nodes[0].label, "Central Hub");
        assert_eq!(d.nodes[1].shape, NodeShape::Rounded);
        assert_eq!(d.nodes[1].icon.as_deref(), Some("gpu"));
        assert_eq!(d.nodes[2].shape, NodeShape::Rect);
        // Bare text containing parenthetical note must stay intact
        assert_eq!(d.nodes[3].label, "Serving (vLLM)");
        assert_eq!(d.nodes[3].shape, NodeShape::Card);
        assert_eq!(d.nodes[4].shape, NodeShape::Circle);
        assert_eq!(d.nodes[5].shape, NodeShape::Bang);
        assert_eq!(d.nodes[6].shape, NodeShape::Cloud);
        assert_eq!(d.nodes[7].shape, NodeShape::Hexagon);
        // Distinct top-level limb tones, inherited by children
        assert_ne!(d.nodes[1].tone, d.nodes[4].tone);
        assert_eq!(d.nodes[2].tone, d.nodes[1].tone);
        assert_eq!(d.nodes[6].tone, d.nodes[4].tone);
    }

    #[test]
    fn parses_mermaid_pie_and_quadrant_charts() {
        let pie_src = r#"
            %%{init: {'theme': 'nord'}}%%
            pie showData
              title Monthly Spend
              "Inference" : 60.5
              "Storage" : 25
              "Ignored Zero" : 0
              "Ignored Neg" : -4
              "Edge" : 14.5
        "#;
        assert!(is_mermaid(pie_src));
        let dp = parse_mermaid(pie_src).expect("parse pie");
        assert_eq!(dp.kind, DiagramKind::Pie);
        assert!(dp.pie_show_data);
        assert_eq!(dp.theme.as_deref(), Some("nord"));
        assert_eq!(dp.title.as_deref(), Some("Monthly Spend"));
        assert_eq!(dp.pie_slices.len(), 3);
        assert_eq!(dp.pie_slices[0].label, "Inference");
        assert!((dp.pie_slices[0].value - 60.5).abs() < 1e-6);

        let quad_src = r#"
            quadrantChart
              title Engine Matrix
              x-axis Slow --> Fast
              y-axis Basic --> Studio
              quadrant-1 Leaders
              quadrant-2 Heavy
              quadrant-3 Legacy
              quadrant-4 Minimal
              rulen v4.4: [0.95, 0.96] radius: 10, color: #10B981
              Clamped Point: [1.5, -0.2]
        "#;
        assert!(is_mermaid(quad_src));
        let dq = parse_mermaid(quad_src).expect("parse quadrant");
        assert_eq!(dq.kind, DiagramKind::Quadrant);
        assert_eq!(dq.title.as_deref(), Some("Engine Matrix"));
        let q = dq.quadrant.expect("quadrant spec");
        assert_eq!(q.x_low, "Slow");
        assert_eq!(q.x_high, "Fast");
        assert_eq!(q.y_low, "Basic");
        assert_eq!(q.y_high, "Studio");
        assert_eq!(q.q1, "Leaders");
        assert_eq!(q.points.len(), 2);
        assert_eq!(q.points[0].radius, Some(10.0));
        assert_eq!(q.points[0].custom_color.as_deref(), Some("#10B981"));
        assert_eq!(q.points[1].x, 1.0);
        assert_eq!(q.points[1].y, 0.0);
    }
}
