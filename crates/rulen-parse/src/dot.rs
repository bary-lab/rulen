//! Zero-dependency Graphviz DOT (`digraph` / `graph`) compatibility parser.
//! Upgrades legacy `.dot` files directly into modern styled `rulen` diagrams with
//! nested `subgraph cluster_*`, `rankdir`, shapes, styles, and smart title/subtitle splitting.

use std::collections::BTreeMap;

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, Direction, Edge, EdgeStyle, Group, NodeShape, Tone,
};

use crate::ParseError;

pub fn is_dot(input: &str) -> bool {
    for raw in input.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') || line.starts_with("/*") {
            continue;
        }
        let low = line.to_ascii_lowercase();
        return low.starts_with("digraph ")
            || low.starts_with("digraph{")
            || low.starts_with("strict digraph")
            || low.starts_with("graph ")
            || low.starts_with("graph{")
            || low.starts_with("strict graph");
    }
    false
}

pub fn parse_dot(input: &str) -> Result<Diagram, ParseError> {
    let cleaned = strip_dot_comments(input);
    let tokens = tokenize_dot(&cleaned);
    let mut p = DotParser {
        toks: &tokens,
        pos: 0,
        diag: Diagram {
            kind: DiagramKind::Flow,
            direction: Direction::Tb,
            ..Diagram::default()
        },
        directed: true,
        group_stack: Vec::new(),
    };
    p.parse_root()?;
    Ok(p.diag)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Ident(String),
    Str(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Eq,
    Semi,
    Comma,
    Arrow, // ->
    Dash,  // --
}

fn strip_dot_comments(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_str = false;
    while i < bytes.len() {
        if in_str {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                out.push('\\');
                let next_ch = input[i + 1..].chars().next().unwrap();
                out.push(next_ch);
                i += 1 + next_ch.len_utf8();
                continue;
            }
            if bytes[i] == b'"' {
                in_str = false;
            }
            let s = &input[i..];
            let ch = s.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
            continue;
        }
        if bytes[i] == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
        } else if bytes[i..].starts_with(b"//") {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            while i + 1 < bytes.len() && !bytes[i..].starts_with(b"*/") {
                if bytes[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let s = &input[i..];
            let ch = s.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn tokenize_dot(s: &str) -> Vec<Tok> {
    let bytes = s.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        match b {
            b'{' => {
                toks.push(Tok::LBrace);
                i += 1;
            }
            b'}' => {
                toks.push(Tok::RBrace);
                i += 1;
            }
            b'[' => {
                toks.push(Tok::LBracket);
                i += 1;
            }
            b']' => {
                toks.push(Tok::RBracket);
                i += 1;
            }
            b'=' => {
                toks.push(Tok::Eq);
                i += 1;
            }
            b';' => {
                toks.push(Tok::Semi);
                i += 1;
            }
            b',' => {
                toks.push(Tok::Comma);
                i += 1;
            }
            b'-' if i + 1 < bytes.len() && bytes[i + 1] == b'>' => {
                toks.push(Tok::Arrow);
                i += 2;
            }
            b'-' if i + 1 < bytes.len() && bytes[i + 1] == b'-' => {
                toks.push(Tok::Dash);
                i += 2;
            }
            b'"' => {
                i += 1;
                let mut buf = String::new();
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        let next_ch = s[i + 1..].chars().next().unwrap();
                        match next_ch {
                            'n' | 'l' | 'r' => buf.push('\n'),
                            '"' => buf.push('"'),
                            '\\' => buf.push('\\'),
                            other => buf.push(other),
                        }
                        i += 1 + next_ch.len_utf8();
                    } else if bytes[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        let ch = s[i..].chars().next().unwrap();
                        buf.push(ch);
                        i += ch.len_utf8();
                    }
                }
                toks.push(Tok::Str(buf));
            }
            b'<' => {
                // Skip simple DOT HTML-like label `<...>` by extracting inner text
                let mut depth = 1usize;
                i += 1;
                let mut buf = String::new();
                while i < bytes.len() && depth > 0 {
                    if bytes[i] == b'<' {
                        depth += 1;
                    } else if bytes[i] == b'>' {
                        depth -= 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    } else {
                        let ch = s[i..].chars().next().unwrap();
                        buf.push(ch);
                        i += ch.len_utf8();
                        continue;
                    }
                    i += 1;
                }
                toks.push(Tok::Str(buf.trim().to_string()));
            }
            _ => {
                let start = i;
                while i < bytes.len()
                    && !bytes[i].is_ascii_whitespace()
                    && !matches!(
                        bytes[i],
                        b'{' | b'}' | b'[' | b']' | b'=' | b';' | b',' | b'"'
                    )
                    && !bytes[i..].starts_with(b"->")
                    && !bytes[i..].starts_with(b"--")
                {
                    i += 1;
                }
                if i > start {
                    toks.push(Tok::Ident(s[start..i].to_string()));
                } else {
                    i += s[i..].chars().next().map_or(1, char::len_utf8);
                }
            }
        }
    }
    toks
}

struct DotParser<'a> {
    toks: &'a [Tok],
    pos: usize,
    diag: Diagram,
    directed: bool,
    group_stack: Vec<String>,
}

impl<'a> DotParser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next_str_or_ident(&mut self) -> Option<String> {
        match self.toks.get(self.pos) {
            Some(Tok::Ident(s)) | Some(Tok::Str(s)) => {
                self.pos += 1;
                Some(s.clone())
            }
            _ => None,
        }
    }

    fn parse_root(&mut self) -> Result<(), ParseError> {
        if let Some(Tok::Ident(s)) = self.peek()
            && s.eq_ignore_ascii_case("strict")
        {
            self.pos += 1;
        }
        if let Some(Tok::Ident(kw)) = self.peek() {
            if kw.eq_ignore_ascii_case("digraph") {
                self.directed = true;
                self.pos += 1;
            } else if kw.eq_ignore_ascii_case("graph") {
                self.directed = false;
                self.pos += 1;
            } else {
                return Err(ParseError::new(1, format!("expected 'digraph' or 'graph', found '{kw}'")));
            }
        }
        // Optional graph name
        if matches!(self.peek(), Some(Tok::Ident(_)) | Some(Tok::Str(_)))
            && let Some(name) = self.next_str_or_ident()
            && !name.is_empty()
        {
            self.diag.title = Some(humanize_graph_name(&name));
        }
        if self.peek() == Some(&Tok::LBrace) {
            self.pos += 1;
            self.parse_block(None, 0)?;
        }
        Ok(())
    }

    fn parse_block(&mut self, current_cluster: Option<&str>, depth: usize) -> Result<(), ParseError> {
        if depth > 64 {
            return Err(ParseError::new(1, "DOT subgraph nesting exceeds maximum depth (64)"));
        }
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Tok::RBrace => {
                    self.pos += 1;
                    break;
                }
                Tok::Semi | Tok::Comma => {
                    self.pos += 1;
                }
                Tok::Ident(ref kw) if kw.eq_ignore_ascii_case("subgraph") => {
                    self.pos += 1;
                    let raw_id = if matches!(self.peek(), Some(Tok::Ident(_)) | Some(Tok::Str(_))) {
                        self.next_str_or_ident().unwrap_or_default()
                    } else {
                        format!("cluster_{}", self.diag.groups.len())
                    };
                    let is_cluster = raw_id.starts_with("cluster") || !raw_id.is_empty();
                    let base_gid = raw_id
                        .strip_prefix("cluster_")
                        .or_else(|| raw_id.strip_prefix("cluster"))
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&raw_id)
                        .to_string();
                    let mut gid = if base_gid.is_empty() {
                        format!("cluster_{}", self.diag.groups.len())
                    } else {
                        base_gid.clone()
                    };
                    if self.diag.find_group(&gid).is_some() {
                        let mut k = 2usize;
                        while self.diag.find_group(&format!("{gid}_{k}")).is_some() {
                            k += 1;
                        }
                        gid = format!("{gid}_{k}");
                    }
                    if self.peek() == Some(&Tok::LBrace) {
                        self.pos += 1;
                        if is_cluster {
                            let label = if base_gid.is_empty() { gid.clone() } else { base_gid };
                            let mut grp = Group::new(gid.clone(), label, self.diag.groups.len());
                            grp.parent = self.group_stack.last().cloned();
                            let (ic, tn) = infer_dot_icon_tone(&gid, &grp.label);
                            grp.icon = ic;
                            grp.tone = tn;
                            self.diag.groups.push(grp);
                            self.group_stack.push(gid.clone());
                            self.parse_block(Some(&gid), depth + 1)?;
                            self.group_stack.pop();
                        } else {
                            self.parse_block(current_cluster, depth + 1)?;
                        }
                    }
                }
                Tok::Ident(ref kw)
                    if kw.eq_ignore_ascii_case("node")
                        || kw.eq_ignore_ascii_case("edge")
                        || kw.eq_ignore_ascii_case("graph") =>
                {
                    let is_graph = kw.eq_ignore_ascii_case("graph");
                    self.pos += 1;
                    if self.peek() == Some(&Tok::LBracket) {
                        let attrs = self.parse_attrs();
                        if is_graph {
                            self.apply_graph_attrs(&attrs, current_cluster);
                        }
                    }
                }
                Tok::Ident(_) | Tok::Str(_) => {
                    let first = self.next_str_or_ident().unwrap();
                    // Check `key = value` statement (`rankdir=LR`, `label="..."`)
                    if self.peek() == Some(&Tok::Eq) {
                        self.pos += 1;
                        if let Some(val) = self.next_str_or_ident() {
                            let mut map = BTreeMap::new();
                            map.insert(first.to_ascii_lowercase(), val);
                            self.apply_graph_attrs(&map, current_cluster);
                        }
                        continue;
                    }
                    // Check chained edge (`a -> b -> c [attrs]`)
                    if matches!(self.peek(), Some(Tok::Arrow) | Some(Tok::Dash)) {
                        let mut chain = vec![strip_dot_port(&first)];
                        let mut is_dir = self.directed;
                        while matches!(self.peek(), Some(Tok::Arrow) | Some(Tok::Dash)) {
                            is_dir = self.peek() == Some(&Tok::Arrow);
                            self.pos += 1;
                            if let Some(next_id) = self.next_str_or_ident() {
                                chain.push(strip_dot_port(&next_id));
                            } else {
                                break;
                            }
                        }
                        let attrs = if self.peek() == Some(&Tok::LBracket) {
                            self.parse_attrs()
                        } else {
                            BTreeMap::new()
                        };
                        let parent = self.group_stack.last().map(String::as_str);
                        for w in chain.windows(2) {
                            self.diag.ensure_node(&w[0], parent);
                            self.diag.ensure_node(&w[1], parent);
                            let mut edge = Edge::new(self.diag.edges.len(), &w[0], &w[1]);
                            if !is_dir {
                                edge.end_arrow = ArrowKind::None;
                            }
                            apply_dot_edge_attrs(&mut edge, &attrs);
                            self.diag.edges.push(edge);
                        }
                        continue;
                    }
                    // Node declaration (`id [attrs]`)
                    let nid = strip_dot_port(&first);
                    let attrs = if self.peek() == Some(&Tok::LBracket) {
                        self.parse_attrs()
                    } else {
                        BTreeMap::new()
                    };
                    let parent = self.group_stack.last().map(String::as_str);
                    let idx = self.diag.ensure_node(&nid, parent);
                    apply_dot_node_attrs(&mut self.diag.nodes[idx], &attrs);
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        Ok(())
    }

    fn parse_attrs(&mut self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        if self.peek() != Some(&Tok::LBracket) {
            return map;
        }
        self.pos += 1;
        while let Some(tok) = self.peek().cloned() {
            match tok {
                Tok::RBracket => {
                    self.pos += 1;
                    break;
                }
                Tok::Comma | Tok::Semi => {
                    self.pos += 1;
                }
                Tok::Ident(k) | Tok::Str(k) => {
                    self.pos += 1;
                    if self.peek() == Some(&Tok::Eq) {
                        self.pos += 1;
                        if let Some(v) = self.next_str_or_ident() {
                            map.insert(k.to_ascii_lowercase(), v);
                        }
                    }
                }
                _ => {
                    self.pos += 1;
                }
            }
        }
        map
    }

    fn apply_graph_attrs(&mut self, attrs: &BTreeMap<String, String>, cluster: Option<&str>) {
        if let Some(rd) = attrs.get("rankdir")
            && let Some(d) = Direction::from_str_loose(rd)
        {
            if let Some(gid) = cluster {
                if let Some(g) = self.diag.find_group_mut(gid) {
                    g.direction = Some(d);
                }
            } else {
                self.diag.direction = d;
            }
        }
        if let Some(lbl) = attrs.get("label") {
            if let Some(gid) = cluster {
                if let Some(g) = self.diag.find_group_mut(gid) {
                    g.label = lbl.replace('\n', " · ");
                    let (ic, tn) = infer_dot_icon_tone(&g.id, &g.label);
                    if ic.is_some() {
                        g.icon = ic;
                    }
                    if tn != Tone::Neutral {
                        g.tone = tn;
                    }
                }
            } else {
                self.diag.title = Some(lbl.replace('\n', " · "));
            }
        }
    }
}

fn strip_dot_port(s: &str) -> String {
    s.split(':').next().unwrap_or(s).trim().to_string()
}

fn apply_dot_node_attrs(node: &mut rulen_ast::Node, attrs: &BTreeMap<String, String>) {
    if let Some(lbl) = attrs.get("label") {
        let mut lines = lbl.lines().map(str::trim).filter(|l| !l.is_empty());
        if let Some(first) = lines.next() {
            node.label = first.to_string();
            let rest: Vec<&str> = lines.collect();
            if !rest.is_empty() {
                node.subtitle = Some(rest.join(" · "));
            }
        }
    }
    if let Some(sh) = attrs.get("shape") {
        node.shape = match sh.to_ascii_lowercase().as_str() {
            "cylinder" | "database" => NodeShape::Cylinder,
            "diamond" => NodeShape::Diamond,
            "ellipse" | "oval" => NodeShape::Pill,
            "circle" | "point" => NodeShape::Circle,
            "doublecircle" => NodeShape::DoubleCircle,
            "hexagon" => NodeShape::Hexagon,
            "parallelogram" | "cds" => NodeShape::Queue,
            "note" | "folder" => NodeShape::Note,
            "box" | "rect" | "rectangle" => NodeShape::Card,
            _ => NodeShape::Card,
        };
    }
    if let Some(fill) = attrs.get("fillcolor")
        && fill.starts_with('#')
    {
        node.custom_fill = Some(fill.clone());
    }
    if let Some(col) = attrs.get("color")
        && col.starts_with('#')
    {
        node.custom_stroke = Some(col.clone());
    }
    let (ic, tn) = infer_dot_icon_tone(&node.id, &node.label);
    if node.icon.is_none() {
        node.icon = ic;
    }
    if node.tone == Tone::Neutral {
        node.tone = tn;
    }
}

fn apply_dot_edge_attrs(edge: &mut Edge, attrs: &BTreeMap<String, String>) {
    if let Some(lbl) = attrs.get("label")
        && !lbl.trim().is_empty()
    {
        edge.label = Some(lbl.trim().to_string());
    }
    if let Some(st) = attrs.get("style") {
        let low = st.to_ascii_lowercase();
        if low.contains("dashed") {
            edge.style = EdgeStyle::Dashed;
        } else if low.contains("dotted") {
            edge.style = EdgeStyle::Dotted;
        } else if low.contains("bold") {
            edge.style = EdgeStyle::Thick;
        }
    }
    if let Some(dir) = attrs.get("dir") {
        match dir.to_ascii_lowercase().as_str() {
            "both" => edge.start_arrow = ArrowKind::Filled,
            "none" => edge.end_arrow = ArrowKind::None,
            _ => {}
        }
    }
}

fn infer_dot_icon_tone(id: &str, label: &str) -> (Option<String>, Tone) {
    let hay = format!("{} {}", id, label).to_ascii_lowercase();
    if hay.contains("cdn") || hay.contains("edge") || hay.contains("dns") {
        (Some("globe".into()), Tone::Info)
    } else if hay.contains("waf") || hay.contains("shield") || hay.contains("payment") {
        (Some("shield".into()), Tone::Warning)
    } else if hay.contains("vpc") || hay.contains("aws") || hay.contains("cloud") {
        (Some("cloud".into()), Tone::Primary)
    } else if hay.contains("eks") || hay.contains("k8s") || hay.contains("mesh") {
        (Some("k8s".into()), Tone::Info)
    } else if hay.contains("gateway") || hay.contains("envoy") || hay.contains("router") || hay.contains("nginx") {
        (Some("router".into()), Tone::Primary)
    } else if hay.contains("auth") || hay.contains("jwt") || hay.contains("lock") {
        (Some("lock".into()), Tone::Primary)
    } else if hay.contains("kafka") || hay.contains("queue") || hay.contains("bus") || hay.contains("mq") {
        (Some("queue".into()), Tone::Warning)
    } else if hay.contains("redis") || hay.contains("cache") {
        (Some("cache".into()), Tone::Danger)
    } else if hay.contains("postgres") || hay.contains("mysql") || hay.contains("sql") || hay.contains("data") || hay.contains("db") {
        (Some("db".into()), Tone::Success)
    } else if hay.contains("grafana") || hay.contains("clickhouse") || hay.contains("otel") || hay.contains("metric") {
        (Some("metrics".into()), Tone::Accent)
    } else if hay.contains("gpu") || hay.contains("llm") || hay.contains("ai") {
        (Some("llm".into()), Tone::Accent)
    } else if hay.contains("service") || hay.contains("server") || hay.contains("api") || hay.contains("worker") {
        (Some("server".into()), Tone::Accent)
    } else {
        (None, Tone::Neutral)
    }
}

fn humanize_graph_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 8);
    let mut prev_lower = false;
    for ch in name.chars() {
        if ch == '_' || ch == '-' {
            out.push(' ');
            prev_lower = false;
        } else if ch.is_uppercase() && prev_lower {
            out.push(' ');
            out.push(ch);
            prev_lower = false;
        } else {
            out.push(ch);
            prev_lower = ch.is_lowercase();
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_graphviz_dot_with_nested_clusters() {
        let dot = r#"
            digraph DemoArch {
              rankdir=LR;
              subgraph cluster_vpc {
                label="Prod VPC";
                gw [label="API Gateway\nmTLS · HTTP/3"];
                db [shape=cylinder, label="PostgreSQL\nPrimary"];
              }
              gw -> db [label="SQL", style=dashed];
            }
        "#;
        assert!(is_dot(dot));
        let d = parse_dot(dot).expect("parse dot");
        assert_eq!(d.direction, Direction::Lr);
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.groups[0].label, "Prod VPC");
        assert_eq!(d.nodes.len(), 2);
        assert_eq!(d.find_node("gw").unwrap().subtitle.as_deref(), Some("mTLS · HTTP/3"));
        assert_eq!(d.find_node("db").unwrap().shape, NodeShape::Cylinder);
        assert_eq!(d.edges.len(), 1);
        assert_eq!(d.edges[0].style, EdgeStyle::Dashed);
    }
}
