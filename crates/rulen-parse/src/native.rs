//! Native `rulen` DSL parser supporting Flow/Arch, Sequence, State, ER, and Grid diagrams.

use std::collections::BTreeMap;

use rulen_ast::{
    ArrowKind, Cardinality, Diagram, DiagramKind, Direction, Edge, EdgeStyle, Group, NodeShape,
    NoteSide, RoutingMode, SeqBlockKind, SeqEvent, SeqParticipant, TableField, Tone,
};

use crate::ParseError;

#[derive(Debug, Clone)]
enum ScopeFrame {
    Group(String),
    Entity(String),
    SeqBlock,
}

pub fn parse_native(input: &str) -> Result<Diagram, ParseError> {
    let mut diag = Diagram::default();
    let mut scopes: Vec<ScopeFrame> = Vec::new();
    let mut initial_counter: usize = 0;
    let mut final_counter: usize = 0;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        // Handle closing braces, including `} else "label" {` and `} and "label" {`
        if let Some(rest) = line.strip_prefix('}') {
            let rest = rest.trim();
            if let Some(after_else) = strip_keyword(rest, "else")
                && let Some(ScopeFrame::SeqBlock) = scopes.last()
            {
                let (lbl, opens) = extract_header_label_and_brace(after_else);
                if !opens {
                    return Err(ParseError::new(
                        line_no,
                        "expected '{' after sequence 'else' branch",
                    ));
                }
                diag.seq_events.push(SeqEvent::BlockDivider { label: lbl });
                continue;
            }
            if let Some(after_and) = strip_keyword(rest, "and")
                && let Some(ScopeFrame::SeqBlock) = scopes.last()
            {
                let (lbl, opens) = extract_header_label_and_brace(after_and);
                if !opens {
                    return Err(ParseError::new(
                        line_no,
                        "expected '{' after sequence 'and' branch",
                    ));
                }
                diag.seq_events.push(SeqEvent::BlockDivider { label: lbl });
                continue;
            }

            let Some(frame) = scopes.pop() else {
                return Err(ParseError::new(line_no, "unexpected '}'"));
            };
            if matches!(frame, ScopeFrame::SeqBlock) {
                diag.seq_events.push(SeqEvent::BlockEnd);
            }
            continue;
        }

        // Inside an ER entity block: parse column fields
        if let Some(ScopeFrame::Entity(entity_id)) = scopes.last().cloned() {
            parse_entity_field(&mut diag, &entity_id, line, line_no)?;
            continue;
        }

        // Top-level directives (only when outside blocks)
        if scopes.is_empty() && try_parse_directive(&mut diag, line)? {
            continue;
        }

        let current_group = scopes.iter().rev().find_map(|f| match f {
            ScopeFrame::Group(id) => Some(id.clone()),
            _ => None,
        });

        // Sequence-specific constructs
        if diag.kind == DiagramKind::Sequence
            || starts_with_keyword(line, "participant")
            || starts_with_keyword(line, "actor")
        {
            if let Some(after) = strip_keyword(line, "participant") {
                diag.kind = DiagramKind::Sequence;
                parse_participant(&mut diag, after, false, current_group.as_deref(), line_no)?;
                continue;
            }
            if let Some(after) = strip_keyword(line, "actor") {
                diag.kind = DiagramKind::Sequence;
                parse_participant(&mut diag, after, true, current_group.as_deref(), line_no)?;
                continue;
            }
        }

        if diag.kind == DiagramKind::Sequence {
            if line.eq_ignore_ascii_case("autonumber") {
                diag.autonumber = true;
                continue;
            }
            if line.starts_with("==") && line.ends_with("==") && line.len() > 4 {
                let lbl = line.trim_matches('=').trim().to_string();
                if !lbl.is_empty() {
                    diag.seq_events.push(SeqEvent::Divider(lbl));
                    continue;
                }
            }
            if let Some(after) = strip_keyword(line, "activate") {
                diag.seq_events
                    .push(SeqEvent::Activate(after.trim().to_string()));
                continue;
            }
            if let Some(after) = strip_keyword(line, "deactivate") {
                diag.seq_events
                    .push(SeqEvent::Deactivate(after.trim().to_string()));
                continue;
            }
            if let Some(after) = strip_keyword(line, "note") {
                parse_seq_note(&mut diag, after, line_no)?;
                continue;
            }
            if let Some((kind, after)) = strip_seq_block_keyword(line) {
                let (lbl, opens) = extract_header_label_and_brace(after);
                if !opens {
                    return Err(ParseError::new(
                        line_no,
                        "expected '{' to open sequence fragment block",
                    ));
                }
                diag.seq_events.push(SeqEvent::BlockStart {
                    kind,
                    label: lbl,
                });
                scopes.push(ScopeFrame::SeqBlock);
                continue;
            }
            if try_parse_seq_message(&mut diag, line, line_no)? {
                continue;
            }
        }

        // Container / Group / Tier / Subgraph / Composite State
        if let Some(after) = strip_keyword(line, "group")
            .or_else(|| strip_keyword(line, "subgraph"))
            .or_else(|| strip_keyword(line, "cluster"))
            .or_else(|| strip_keyword(line, "tier"))
        {
            let is_tier = starts_with_keyword(line, "tier");
            if is_tier && diag.kind == DiagramKind::Flow {
                diag.kind = DiagramKind::Grid;
            }
            let gid = parse_group_header(&mut diag, after, current_group.as_deref(), line_no)?;
            scopes.push(ScopeFrame::Group(gid));
            continue;
        }

        // ER Entity block
        if let Some(after) = strip_keyword(line, "entity").or_else(|| strip_keyword(line, "table"))
        {
            if diag.kind == DiagramKind::Flow {
                diag.kind = DiagramKind::Er;
            }
            let (eid, opens) =
                parse_entity_header(&mut diag, after, current_group.as_deref(), line_no)?;
            if opens {
                scopes.push(ScopeFrame::Entity(eid));
            }
            continue;
        }

        // State keyword (`state Idle "Idle" [tone=info]` or composite `state Active "Active" {`)
        if let Some(after) = strip_keyword(line, "state") {
            if diag.kind == DiagramKind::Flow {
                diag.kind = DiagramKind::State;
            }
            if let Some(gid) =
                try_parse_state_decl(&mut diag, after, current_group.as_deref(), line_no)?
            {
                scopes.push(ScopeFrame::Group(gid));
            }
            continue;
        }

        // Try ER relationship edge (crow's foot)
        if try_parse_er_edge(&mut diag, line, current_group.as_deref(), line_no)? {
            continue;
        }

        // Try general edge / chained edge (`a -> b -> c: "lbl" [attrs]`)
        if try_parse_edge_line(
            &mut diag,
            line,
            current_group.as_deref(),
            &mut initial_counter,
            &mut final_counter,
            line_no,
        )? {
            continue;
        }

        // Otherwise parse node declaration (`id: "Label" [attrs]` or `id "Label" [attrs]` or `id [attrs]`)
        parse_node_decl(&mut diag, line, current_group.as_deref(), line_no)?;
    }

    if !scopes.is_empty() {
        return Err(ParseError::new(
            input.lines().count().max(1),
            format!("unclosed block(s): {} missing '}}'", scopes.len()),
        ));
    }

    Ok(diag)
}

fn try_parse_directive(diag: &mut Diagram, line: &str) -> Result<bool, ParseError> {
    let Some(colon) = find_unquoted_char(line, ':') else {
        return Ok(false);
    };
    let key = line[..colon].trim();
    // Only known top-level directive keys (so node `id: "Label"` isn't confused!)
    let key_lower = key.to_ascii_lowercase();
    if !matches!(
        key_lower.as_str(),
        "diagram"
            | "kind"
            | "type"
            | "direction"
            | "dir"
            | "theme"
            | "title"
            | "subtitle"
            | "routing"
            | "grid"
            | "cols"
            | "autonumber"
            | "sketch"
            | "legend"
    ) {
        return Ok(false);
    }
    let val = unquote(line[colon + 1..].trim());
    match key_lower.as_str() {
        "diagram" | "kind" | "type" => {
            if let Some(k) = DiagramKind::from_str_loose(&val) {
                diag.kind = k;
            }
        }
        "direction" | "dir" => {
            if let Some(d) = Direction::from_str_loose(&val) {
                diag.direction = d;
            }
        }
        "theme" => {
            diag.theme = Some(val);
        }
        "title" => {
            diag.title = Some(val);
        }
        "subtitle" => {
            diag.subtitle = Some(val);
        }
        "routing" => match val.to_ascii_lowercase().as_str() {
            "ortho" | "orthogonal" => diag.routing = RoutingMode::Ortho,
            "spline" | "curved" | "bezier" => diag.routing = RoutingMode::Spline,
            "straight" | "line" => diag.routing = RoutingMode::Straight,
            _ => {}
        },
        "grid" | "cols" => {
            if let Ok(n) = val.parse::<usize>()
                && n > 0
            {
                diag.grid_cols = Some(n);
            }
        }
        "autonumber" => {
            diag.autonumber = matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on");
        }
        "sketch" => {
            diag.sketch = matches!(val.to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on");
        }
        "legend" => {
            diag.legend = matches!(
                val.to_ascii_lowercase().as_str(),
                "true" | "auto" | "1" | "yes" | "on"
            );
        }
        _ => {}
    }
    Ok(true)
}

fn parse_group_header(
    diag: &mut Diagram,
    rest: &str,
    parent: Option<&str>,
    line_no: usize,
) -> Result<String, ParseError> {
    let rest = rest.trim();
    let Some(before_brace) = rest.strip_suffix('{') else {
        return Err(ParseError::new(
            line_no,
            "expected '{' at end of group/tier header",
        ));
    };
    let (head, attrs) = split_trailing_attrs(before_brace.trim())?;
    let (raw_id, label) = parse_id_and_opt_label(head, line_no)?;
    let id = if parent == Some(raw_id.as_str()) || diag.find_group(&raw_id).is_some() {
        let mut k = 2usize;
        while diag.find_group(&format!("{raw_id}_{k}")).is_some() {
            k += 1;
        }
        format!("{raw_id}_{k}")
    } else {
        raw_id.clone()
    };
    let order = diag.groups.len();
    let mut group = Group::new(id.clone(), label.unwrap_or(raw_id), order);
    group.parent = parent.map(str::to_string);
    apply_group_attrs(&mut group, &attrs);
    diag.groups.push(group);
    Ok(id)
}

fn parse_entity_header(
    diag: &mut Diagram,
    rest: &str,
    parent: Option<&str>,
    line_no: usize,
) -> Result<(String, bool), ParseError> {
    let rest = rest.trim();
    let (body, opens) = if let Some(b) = rest.strip_suffix('{') {
        (b.trim(), true)
    } else {
        (rest, false)
    };
    let (head, attrs) = split_trailing_attrs(body)?;
    let (id, label) = parse_id_and_opt_label(head, line_no)?;
    let idx = diag.ensure_node(&id, parent);
    let node = &mut diag.nodes[idx];
    node.shape = NodeShape::Table;
    node.label = label.unwrap_or_else(|| id.clone());
    if node.icon.is_none() {
        node.icon = Some("db".to_string());
    }
    apply_node_attrs(node, &attrs);
    Ok((id, opens))
}

fn parse_entity_field(
    diag: &mut Diagram,
    entity_id: &str,
    line: &str,
    line_no: usize,
) -> Result<(), ParseError> {
    let (head, attrs) = split_trailing_attrs(line)?;
    let (name, ty) = if let Some(colon) = find_unquoted_char(head, ':') {
        (head[..colon].trim().to_string(), head[colon + 1..].trim().to_string())
    } else {
        let mut parts = head.split_whitespace();
        let a = parts
            .next()
            .ok_or_else(|| ParseError::new(line_no, "empty entity field"))?;
        let b = parts.next().unwrap_or("text");
        (a.to_string(), b.to_string())
    };
    let field = TableField {
        name,
        ty: unquote(&ty),
        pk: attrs.contains_key("pk"),
        fk: attrs.contains_key("fk"),
        uk: attrs.contains_key("uk") || attrs.contains_key("unique"),
        nullable: attrs.contains_key("null") || attrs.contains_key("nullable"),
        comment: attrs.get("comment").or_else(|| attrs.get("desc")).cloned(),
    };
    if let Some(node) = diag.find_node_mut(entity_id) {
        node.fields.push(field);
    }
    Ok(())
}

fn try_parse_state_decl(
    diag: &mut Diagram,
    rest: &str,
    parent: Option<&str>,
    line_no: usize,
) -> Result<Option<String>, ParseError> {
    let rest = rest.trim();
    if let Some(before_brace) = rest.strip_suffix('{') {
        let (head, attrs) = split_trailing_attrs(before_brace.trim())?;
        let (raw_id, label) = parse_id_and_opt_label(head, line_no)?;
        let id = if parent == Some(raw_id.as_str()) || diag.find_group(&raw_id).is_some() {
            let mut k = 2usize;
            while diag.find_group(&format!("{raw_id}_{k}")).is_some() {
                k += 1;
            }
            format!("{raw_id}_{k}")
        } else {
            raw_id.clone()
        };
        let order = diag.groups.len();
        let mut grp = Group::new(id.clone(), label.unwrap_or(raw_id), order);
        grp.parent = parent.map(str::to_string);
        apply_group_attrs(&mut grp, &attrs);
        diag.groups.push(grp);
        return Ok(Some(id));
    }

    let (head, attrs) = split_trailing_attrs(rest)?;
    let (id, label) = parse_id_and_opt_label(head, line_no)?;
    let idx = diag.ensure_node(&id, parent);
    let node = &mut diag.nodes[idx];
    node.shape = NodeShape::Rounded;
    if let Some(l) = label {
        node.label = l;
    }
    apply_node_attrs(node, &attrs);
    Ok(None)
}

fn parse_participant(
    diag: &mut Diagram,
    rest: &str,
    is_actor: bool,
    group: Option<&str>,
    line_no: usize,
) -> Result<(), ParseError> {
    let (head, attrs) = split_trailing_attrs(rest.trim())?;
    let (id, label) = parse_id_and_opt_label(head, line_no)?;
    if let Some(p) = diag.participants.iter_mut().find(|p| p.id == id) {
        if let Some(l) = label {
            p.label = l;
        }
        p.is_actor = p.is_actor || is_actor;
        if let Some(sub) = attrs.get("sub").or_else(|| attrs.get("subtitle")) {
            p.subtitle = Some(sub.clone());
        }
        if let Some(ic) = attrs.get("icon") {
            p.icon = Some(ic.clone());
        }
        if let Some(t) = attrs.get("tone").and_then(|v| Tone::from_str_loose(v)) {
            p.tone = t;
        }
        return Ok(());
    }
    diag.participants.push(SeqParticipant {
        id: id.clone(),
        label: label.unwrap_or(id),
        subtitle: attrs
            .get("sub")
            .or_else(|| attrs.get("subtitle"))
            .cloned(),
        icon: attrs
            .get("icon")
            .cloned()
            .or_else(|| is_actor.then(|| "user".to_string())),
        tone: attrs
            .get("tone")
            .and_then(|v| Tone::from_str_loose(v))
            .unwrap_or(Tone::Neutral),
        is_actor,
        group: group.map(str::to_string),
    });
    Ok(())
}

fn parse_seq_note(diag: &mut Diagram, rest: &str, line_no: usize) -> Result<(), ParseError> {
    let (head, attrs) = split_trailing_attrs(rest.trim())?;
    let Some(colon) = find_unquoted_char(head, ':') else {
        return Err(ParseError::new(line_no, "expected ':' in sequence note"));
    };
    let lhs = head[..colon].trim();
    let text = unquote(head[colon + 1..].trim());
    let (side, who) = if let Some(r) = strip_keyword(lhs, "over") {
        (NoteSide::Over, r)
    } else if let Some(r) = strip_keyword(lhs, "right of") {
        (NoteSide::Right, r)
    } else if let Some(r) = strip_keyword(lhs, "left of") {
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
        ensure_participant(diag, p);
    }
    diag.seq_events.push(SeqEvent::Note {
        side,
        participants,
        text,
        tone: attrs
            .get("tone")
            .and_then(|v| Tone::from_str_loose(v))
            .unwrap_or(Tone::Warning),
    });
    Ok(())
}

fn try_parse_seq_message(
    diag: &mut Diagram,
    line: &str,
    _line_no: usize,
) -> Result<bool, ParseError> {
    let (head, attrs) = split_trailing_attrs(line)?;
    let (expr, label) = if let Some(colon) = find_unquoted_char(head, ':') {
        (head[..colon].trim(), unquote(head[colon + 1..].trim()))
    } else {
        (head.trim(), String::new())
    };

    const SEQ_OPS: &[(&str, EdgeStyle, ArrowKind)] = &[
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
        ("-->+", EdgeStyle::Dashed, ArrowKind::Open),
        ("-->-", EdgeStyle::Dashed, ArrowKind::Open),
        ("-->", EdgeStyle::Dashed, ArrowKind::Open),
        ("->+", EdgeStyle::Solid, ArrowKind::Filled),
        ("->-", EdgeStyle::Solid, ArrowKind::Filled),
        ("->", EdgeStyle::Solid, ArrowKind::Filled),
    ];

    for &(op, style, arrow) in SEQ_OPS {
        if let Some(pos) = expr.find(op) {
            let from = expr[..pos].trim();
            let to = expr[pos + op.len()..].trim();
            if from.is_empty() || to.is_empty() {
                continue;
            }
            ensure_participant(diag, from);
            ensure_participant(diag, to);
            let activate_target = op.ends_with('+') || attrs.contains_key("activate");
            let deactivate_source = op.ends_with('-') || attrs.contains_key("deactivate");
            let style = attrs
                .get("style")
                .and_then(|v| EdgeStyle::from_str_loose(v))
                .unwrap_or(style);
            let tone = attrs
                .get("tone")
                .and_then(|v| Tone::from_str_loose(v))
                .unwrap_or(Tone::Neutral);
            diag.seq_events.push(SeqEvent::Message {
                from: from.to_string(),
                to: to.to_string(),
                label,
                style,
                arrow,
                tone,
                activate_target,
                deactivate_source,
            });
            return Ok(true);
        }
    }
    Ok(false)
}

fn ensure_participant(diag: &mut Diagram, id: &str) {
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

fn try_parse_er_edge(
    diag: &mut Diagram,
    line: &str,
    parent: Option<&str>,
    _line_no: usize,
) -> Result<bool, ParseError> {
    let (head, attrs) = split_trailing_attrs(line)?;
    let (expr, label) = if let Some(colon) = find_unquoted_char(head, ':') {
        (head[..colon].trim(), Some(unquote(head[colon + 1..].trim())))
    } else {
        (head.trim(), None)
    };

    // Match left cardinality + `--` or `..` + right cardinality
    let left_tokens: &[(&str, Cardinality)] = &[
        ("||", Cardinality::One),
        ("|o", Cardinality::ZeroOrOne),
        ("o|", Cardinality::ZeroOrOne),
        ("}|", Cardinality::OneOrMore),
        ("|{", Cardinality::OneOrMore),
        ("}o", Cardinality::ZeroOrMore),
        ("o{", Cardinality::ZeroOrMore),
    ];
    let right_tokens: &[(&str, Cardinality)] = &[
        ("||", Cardinality::One),
        ("o|", Cardinality::ZeroOrOne),
        ("|o", Cardinality::ZeroOrOne),
        ("|{", Cardinality::OneOrMore),
        ("}|", Cardinality::OneOrMore),
        ("o{", Cardinality::ZeroOrMore),
        ("}o", Cardinality::ZeroOrMore),
    ];

    for &(ltok, lcard) in left_tokens {
        for &(sep, style) in &[("--", EdgeStyle::Solid), ("..", EdgeStyle::Dashed)] {
            for &(rtok, rcard) in right_tokens {
                let pat = format!("{ltok}{sep}{rtok}");
                if let Some(pos) = find_unquoted_str(expr, &pat) {
                    let from = expr[..pos].trim();
                    let to = expr[pos + pat.len()..].trim();
                    if from.is_empty() || to.is_empty() || from.contains(' ') || to.contains(' ') {
                        continue;
                    }
                    if diag.kind == DiagramKind::Flow {
                        diag.kind = DiagramKind::Er;
                    }
                    let f_idx = diag.ensure_node(from, parent);
                    diag.nodes[f_idx].shape = NodeShape::Table;
                    let t_idx = diag.ensure_node(to, parent);
                    diag.nodes[t_idx].shape = NodeShape::Table;

                    let eid = diag.edges.len();
                    let mut edge = Edge::new(eid, from, to);
                    edge.label = label.filter(|s| !s.is_empty());
                    edge.style = attrs
                        .get("style")
                        .and_then(|v| EdgeStyle::from_str_loose(v))
                        .unwrap_or(style);
                    edge.start_arrow = lcard.to_arrow();
                    edge.end_arrow = rcard.to_arrow();
                    if let Some(t) = attrs.get("tone").and_then(|v| Tone::from_str_loose(v)) {
                        edge.tone = t;
                    }
                    diag.edges.push(edge);
                    return Ok(true);
                }
            }
        }
    }

    Ok(false)
}

#[derive(Clone, Copy)]
struct EdgeOp {
    token: &'static str,
    style: EdgeStyle,
    start_arrow: ArrowKind,
    end_arrow: ArrowKind,
}

const EDGE_OPS: &[EdgeOp] = &[
    EdgeOp {
        token: "<==>",
        style: EdgeStyle::Thick,
        start_arrow: ArrowKind::Filled,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "<-->",
        style: EdgeStyle::Dashed,
        start_arrow: ArrowKind::Filled,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "<->",
        style: EdgeStyle::Solid,
        start_arrow: ArrowKind::Filled,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "-.->",
        style: EdgeStyle::Dashed,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "==>",
        style: EdgeStyle::Thick,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "-->",
        style: EdgeStyle::Dashed,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "..>",
        style: EdgeStyle::Dotted,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "->",
        style: EdgeStyle::Solid,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::Filled,
    },
    EdgeOp {
        token: "===",
        style: EdgeStyle::Thick,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::None,
    },
    EdgeOp {
        token: "---",
        style: EdgeStyle::Solid,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::None,
    },
    EdgeOp {
        token: "--",
        style: EdgeStyle::Solid,
        start_arrow: ArrowKind::None,
        end_arrow: ArrowKind::None,
    },
];

fn try_parse_edge_line(
    diag: &mut Diagram,
    line: &str,
    parent: Option<&str>,
    initial_counter: &mut usize,
    final_counter: &mut usize,
    _line_no: usize,
) -> Result<bool, ParseError> {
    let (head, attrs) = split_trailing_attrs(line)?;
    let (expr, label) = if let Some(colon) = find_unquoted_char(head, ':') {
        let lhs = head[..colon].trim();
        let rhs = head[colon + 1..].trim();
        // Check if lhs actually contains an edge operator
        if find_first_edge_op(lhs).is_some() {
            (lhs, Some(unquote(rhs)))
        } else {
            return Ok(false);
        }
    } else {
        if find_first_edge_op(head).is_none() {
            return Ok(false);
        }
        (head.trim(), None)
    };

    // Parse chains: `a -> b -> c`
    let mut parts: Vec<(String, Option<EdgeOp>)> = Vec::new();
    let mut cursor = expr;
    while let Some((pos, op)) = find_first_edge_op(cursor) {
        let left = cursor[..pos].trim();
        if left.is_empty() {
            return Ok(false);
        }
        parts.push((left.to_string(), Some(op)));
        cursor = cursor[pos + op.token.len()..].trim();
    }
    if cursor.is_empty() || parts.is_empty() {
        return Ok(false);
    }
    parts.push((cursor.to_string(), None));

    for i in 0..parts.len() - 1 {
        let raw_from = parts[i].0.as_str();
        let op = parts[i].1.unwrap();
        let raw_to = parts[i + 1].0.as_str();

        let from_id = resolve_state_or_node(
            diag,
            raw_from,
            true,
            parent,
            initial_counter,
            final_counter,
        );
        let to_id = resolve_state_or_node(
            diag,
            raw_to,
            false,
            parent,
            initial_counter,
            final_counter,
        );

        let eid = diag.edges.len();
        let mut edge = Edge::new(eid, from_id, to_id);
        edge.style = attrs
            .get("style")
            .and_then(|v| EdgeStyle::from_str_loose(v))
            .unwrap_or(op.style);
        edge.start_arrow = op.start_arrow;
        edge.end_arrow = op.end_arrow;
        if let Some(t) = attrs.get("tone").and_then(|v| Tone::from_str_loose(v)) {
            edge.tone = t;
        }
        if let Some(w) = attrs.get("weight").and_then(|v| v.parse::<u32>().ok()) {
            edge.weight = w.max(1);
        }
        // Apply label to the last hop (or single edge)
        if i + 1 == parts.len() - 1 {
            edge.label = label.clone().filter(|s| !s.is_empty());
        }
        diag.edges.push(edge);
    }

    Ok(true)
}

fn resolve_state_or_node(
    diag: &mut Diagram,
    raw: &str,
    is_source: bool,
    parent: Option<&str>,
    initial_counter: &mut usize,
    final_counter: &mut usize,
) -> String {
    let raw = raw.trim();
    if raw == "[*]" {
        if diag.kind == DiagramKind::Flow {
            diag.kind = DiagramKind::State;
        }
        if is_source {
            *initial_counter += 1;
            let id = format!("__init_{}", *initial_counter);
            let idx = diag.ensure_node(&id, parent);
            diag.nodes[idx].shape = NodeShape::Initial;
            diag.nodes[idx].label.clear();
            return id;
        } else {
            *final_counter += 1;
            let id = format!("__final_{}", *final_counter);
            let idx = diag.ensure_node(&id, parent);
            diag.nodes[idx].shape = NodeShape::Final;
            diag.nodes[idx].label.clear();
            return id;
        }
    }

    let id = unquote(raw);
    if diag.find_group(&id).is_none() {
        diag.ensure_node(&id, parent);
    }
    id
}

fn parse_node_decl(
    diag: &mut Diagram,
    line: &str,
    parent: Option<&str>,
    line_no: usize,
) -> Result<(), ParseError> {
    let (head, attrs) = split_trailing_attrs(line)?;
    let (id, label) = if let Some(colon) = find_unquoted_char(head, ':') {
        let id = head[..colon].trim().to_string();
        let lbl = unquote(head[colon + 1..].trim());
        (id, if lbl.is_empty() { None } else { Some(lbl) })
    } else {
        parse_id_and_opt_label(head, line_no)?
    };
    if id.is_empty() {
        return Err(ParseError::new(line_no, "expected node identifier"));
    }

    let idx = diag.ensure_node(&id, parent);
    let node = &mut diag.nodes[idx];
    if let Some(l) = label {
        node.label = l;
    }
    if diag.kind == DiagramKind::State && node.shape == NodeShape::Card {
        node.shape = NodeShape::Rounded;
    }
    apply_node_attrs(node, &attrs);
    Ok(())
}

fn apply_node_attrs(node: &mut rulen_ast::Node, attrs: &BTreeMap<String, String>) {
    if let Some(s) = attrs.get("shape").and_then(|v| NodeShape::from_str_loose(v)) {
        node.shape = s;
    }
    if let Some(ic) = attrs.get("icon") {
        node.icon = Some(ic.clone());
    }
    if let Some(sub) = attrs.get("sub").or_else(|| attrs.get("subtitle")) {
        node.subtitle = Some(sub.clone());
    }
    if let Some(b) = attrs.get("badge").or_else(|| attrs.get("tag")) {
        node.badge = Some(b.clone());
    }
    if let Some(t) = attrs.get("tone").and_then(|v| Tone::from_str_loose(v)) {
        node.tone = t;
    }
    if let Some(f) = attrs.get("fill") {
        node.custom_fill = Some(f.clone());
    }
    if let Some(s) = attrs.get("stroke").or_else(|| attrs.get("color")) {
        node.custom_stroke = Some(s.clone());
    }
    if let Some(c) = attrs.get("col").and_then(|v| v.parse::<usize>().ok()) {
        node.grid_col = Some(c);
    }
    if let Some(r) = attrs.get("row").and_then(|v| v.parse::<usize>().ok()) {
        node.grid_row = Some(r);
    }
    if let Some(sp) = attrs.get("span").and_then(|v| v.parse::<usize>().ok()) {
        node.grid_span = sp.max(1);
    }
}

fn apply_group_attrs(group: &mut Group, attrs: &BTreeMap<String, String>) {
    if let Some(sub) = attrs.get("sub").or_else(|| attrs.get("subtitle")) {
        group.subtitle = Some(sub.clone());
    }
    if let Some(b) = attrs.get("badge").or_else(|| attrs.get("tag")) {
        group.badge = Some(b.clone());
    }
    if let Some(ic) = attrs.get("icon") {
        group.icon = Some(ic.clone());
    }
    if let Some(t) = attrs.get("tone").and_then(|v| Tone::from_str_loose(v)) {
        group.tone = t;
    }
    if let Some(d) = attrs
        .get("direction")
        .or_else(|| attrs.get("dir"))
        .and_then(|v| Direction::from_str_loose(v))
    {
        group.direction = Some(d);
    }
    if let Some(c) = attrs.get("cols").and_then(|v| v.parse::<usize>().ok()) {
        group.cols = Some(c.max(1));
    }
    if let Some(d) = attrs.get("dashed") {
        group.dashed = d.is_empty() || d == "true" || d == "1";
    } else if attrs.get("style").map(String::as_str) == Some("dashed") {
        group.dashed = true;
    }
}

fn parse_id_and_opt_label(head: &str, line_no: usize) -> Result<(String, Option<String>), ParseError> {
    let head = head.trim();
    if head.is_empty() {
        return Err(ParseError::new(line_no, "expected identifier"));
    }
    if head.starts_with('"') {
        let lbl = unquote(head);
        return Ok((lbl.clone(), Some(lbl)));
    }
    let mut split_at = head.len();
    for (i, ch) in head.char_indices() {
        if ch.is_whitespace() || ch == '"' {
            split_at = i;
            break;
        }
    }
    let id = head[..split_at].trim().to_string();
    let rest = head[split_at..].trim();
    let label = if rest.is_empty() {
        None
    } else {
        Some(unquote(rest))
    };
    Ok((id, label))
}

fn split_trailing_attrs(s: &str) -> Result<(&str, BTreeMap<String, String>), ParseError> {
    let s = s.trim();
    if !s.ends_with(']') {
        return Ok((s, BTreeMap::new()));
    }
    // Find matching unquoted '[' from right
    let bytes = s.as_bytes();
    let mut in_quote = false;
    let mut depth = 0usize;
    let mut open_idx = None;
    for i in (0..bytes.len()).rev() {
        let b = bytes[i];
        if b == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        if b == b']' {
            depth += 1;
        } else if b == b'[' {
            depth -= 1;
            if depth == 0 {
                open_idx = Some(i);
                break;
            }
        }
    }
    let Some(idx) = open_idx else {
        return Ok((s, BTreeMap::new()));
    };
    // Protect state token `[*]`!
    if &s[idx..] == "[*]" {
        return Ok((s, BTreeMap::new()));
    }
    let inner = &s[idx + 1..s.len() - 1];
    let head = s[..idx].trim();
    Ok((head, parse_attr_list(inner)))
}

fn parse_attr_list(inner: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for part in split_unquoted(inner, ',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some(eq) = find_unquoted_char(part, '=') {
            let k = part[..eq].trim().to_ascii_lowercase();
            let v = unquote(part[eq + 1..].trim());
            map.insert(k, v);
        } else {
            map.insert(part.to_ascii_lowercase(), String::new());
        }
    }
    map
}

fn split_unquoted(s: &str, delim: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut in_quote = false;
    let mut prev_escape = false;
    let mut start = 0;
    for (i, ch) in s.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' && in_quote {
            prev_escape = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote && ch == delim {
            out.push(&s[start..i]);
            start = i + ch.len_utf8();
        }
    }
    out.push(&s[start..]);
    out
}

fn find_first_edge_op(s: &str) -> Option<(usize, EdgeOp)> {
    let mut best: Option<(usize, EdgeOp)> = None;
    for &op in EDGE_OPS {
        if let Some(pos) = find_unquoted_str(s, op.token) {
            match best {
                None => best = Some((pos, op)),
                Some((bp, bop)) => {
                    if pos < bp || (pos == bp && op.token.len() > bop.token.len()) {
                        best = Some((pos, op));
                    }
                }
            }
        }
    }
    best
}

fn strip_comment(line: &str) -> &str {
    let mut in_quote = false;
    let mut prev_escape = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if prev_escape {
            prev_escape = false;
            i += 1;
            continue;
        }
        if b == b'\\' && in_quote {
            prev_escape = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_quote = !in_quote;
            i += 1;
            continue;
        }
        if !in_quote {
            if b == b'#' {
                // Allow hex color `#RRGGBB` inside attribute values; strip `#` comment at start or after whitespace
                if i == 0 || bytes[i - 1].is_ascii_whitespace() {
                    return &line[..i];
                }
            } else if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn find_unquoted_char(s: &str, target: char) -> Option<usize> {
    let mut in_quote = false;
    let mut prev_escape = false;
    for (i, ch) in s.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' && in_quote {
            prev_escape = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote && ch == target {
            return Some(i);
        }
    }
    None
}

fn find_unquoted_str(s: &str, pat: &str) -> Option<usize> {
    let mut in_quote = false;
    let mut prev_escape = false;
    let bytes = s.as_bytes();
    for (i, ch) in s.char_indices() {
        if prev_escape {
            prev_escape = false;
            continue;
        }
        if ch == '\\' && in_quote {
            prev_escape = true;
            continue;
        }
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if !in_quote && s[i..].starts_with(pat) {
            // Avoid matching `--` inside `-->` or `-` inside an identifier like `api-gw`
            let _ = bytes;
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_idx = i + pat.len();
            let after_ok = after_idx >= bytes.len() || !bytes[after_idx].is_ascii_alphanumeric();
            if pat == "--" && !(before_ok && after_ok) {
                continue;
            }
            return Some(i);
        }
    }
    None
}

fn starts_with_keyword(line: &str, kw: &str) -> bool {
    strip_keyword(line, kw).is_some()
}

fn strip_keyword<'a>(line: &'a str, kw: &str) -> Option<&'a str> {
    let trimmed = line.trim_start();
    if trimmed.len() < kw.len() || !trimmed.is_char_boundary(kw.len()) {
        return None;
    }
    if !trimmed[..kw.len()].eq_ignore_ascii_case(kw) {
        return None;
    }
    let rest = &trimmed[kw.len()..];
    if rest.is_empty() || rest.starts_with(|c: char| c.is_whitespace() || c == '{' || c == '"') {
        Some(rest.trim_start())
    } else {
        None
    }
}

fn strip_seq_block_keyword(line: &str) -> Option<(SeqBlockKind, &str)> {
    for &(kw, kind) in &[
        ("alt", SeqBlockKind::Alt),
        ("opt", SeqBlockKind::Opt),
        ("loop", SeqBlockKind::Loop),
        ("par", SeqBlockKind::Par),
        ("critical", SeqBlockKind::Critical),
        ("break", SeqBlockKind::Break),
    ] {
        if let Some(rest) = strip_keyword(line, kw) {
            return Some((kind, rest));
        }
    }
    None
}

fn extract_header_label_and_brace(s: &str) -> (String, bool) {
    let s = s.trim();
    if let Some(before) = s.strip_suffix('{') {
        (unquote(before.trim()), true)
    } else {
        (unquote(s), false)
    }
}

pub(crate) fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    } else {
        s.replace("\\n", "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nested_architecture_diagram() {
        let src = r#"
            diagram: arch
            direction: LR
            theme: linear-dark
            title: "Cloud Platform"

            cdn: "Cloudflare Edge" [icon=globe, tone=info]
            group vpc "AWS VPC" [icon=cloud, tone=primary] {
              group k8s "EKS Cluster" [icon=k8s] {
                api: "Order API" [icon=server, sub="Rust · 12 pods", badge="gRPC"]
                db: "Orders DB" [shape=cylinder, icon=db, tone=success]
              }
            }
            cdn -> api: "TLS 1.3"
            api -> db: "SQL" [style=dashed]
        "#;
        let d = parse_native(src).expect("should parse");
        assert_eq!(d.kind, DiagramKind::Flow);
        assert_eq!(d.direction, Direction::Lr);
        assert_eq!(d.title.as_deref(), Some("Cloud Platform"));
        assert_eq!(d.groups.len(), 2);
        assert_eq!(d.groups[1].parent.as_deref(), Some("vpc"));
        assert_eq!(d.nodes.len(), 3);
        assert_eq!(d.find_node("api").unwrap().parent.as_deref(), Some("k8s"));
        assert_eq!(d.edges.len(), 2);
        assert_eq!(d.edges[1].style, EdgeStyle::Dashed);
    }

    #[test]
    fn parses_sequence_diagram_with_fragments() {
        let src = r#"
            diagram: sequence
            participant u "User" [icon=user]
            participant a "Agent" [icon=llm, tone=primary]
            u ->>+ a: "Fix bug"
            loop "Tools (max 4)" {
              a ->> a: "Reason"
            }
            alt "Tests pass" {
              a -->>- u: "Done"
            } else "Fail" {
              note over a: "Retry patch"
            }
        "#;
        let d = parse_native(src).expect("seq parse");
        assert_eq!(d.kind, DiagramKind::Sequence);
        assert_eq!(d.participants.len(), 2);
        assert!(d.seq_events.len() >= 8);
    }

    #[test]
    fn parses_er_diagram() {
        let src = r#"
            diagram: er
            entity users "Users" {
              id: uuid [pk]
              email: varchar(255) [uk]
            }
            entity orders "Orders" {
              id: uuid [pk]
              user_id: uuid [fk]
            }
            users ||--o{ orders: "places"
        "#;
        let d = parse_native(src).expect("er parse");
        assert_eq!(d.kind, DiagramKind::Er);
        assert_eq!(d.nodes.len(), 2);
        assert_eq!(d.nodes[0].fields.len(), 2);
        assert!(d.nodes[0].fields[0].pk);
        assert_eq!(d.edges.len(), 1);
        assert_eq!(d.edges[0].start_arrow, ArrowKind::CrowOne);
        assert_eq!(d.edges[0].end_arrow, ArrowKind::CrowZeroMany);
    }
}
