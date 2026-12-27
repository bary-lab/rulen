//! Zero-dependency Structured JSON Graph IR parser for AI-native first-shot generation.
//! Accepts clean JSON objects describing `arch`/`flow`/`grid`/`er`/`state`/`sequence` diagrams.

use std::collections::{BTreeMap, HashMap, HashSet};

use rulen_ast::{
    ArrowKind, Diagram, DiagramKind, Direction, Edge, EdgeStyle, Group, Node, NodeShape, NoteSide,
    RoutingMode, SeqEvent, SeqParticipant, TableField, Tone,
};

use crate::ParseError;

const MAX_JSON_DEPTH: usize = 128;

pub fn is_json_graph(input: &str) -> bool {
    input.trim_start().starts_with('{')
}

pub fn parse_json_graph(input: &str) -> Result<Diagram, ParseError> {
    let root = parse_val(input)?;
    let obj = root
        .as_obj()
        .ok_or_else(|| ParseError::new(1, "JSON diagram root must be an object `{...}`"))?;

    let mut diag = Diagram::default();
    if let Some(k) = obj
        .get("kind")
        .or_else(|| obj.get("diagram"))
        .or_else(|| obj.get("type"))
        .and_then(Val::as_str)
        && let Some(dk) = DiagramKind::from_str_loose(k)
    {
        diag.kind = dk;
    }
    if let Some(d) = obj
        .get("direction")
        .or_else(|| obj.get("dir"))
        .and_then(Val::as_str)
        && let Some(dir) = Direction::from_str_loose(d)
    {
        diag.direction = dir;
    }
    if let Some(t) = obj.get("theme").and_then(Val::as_str) {
        diag.theme = Some(t.to_string());
    }
    if let Some(t) = obj.get("title").and_then(Val::as_str) {
        diag.title = Some(t.to_string());
    }
    if let Some(s) = obj.get("subtitle").and_then(Val::as_str) {
        diag.subtitle = Some(s.to_string());
    }
    if let Some(r) = obj.get("routing").and_then(Val::as_str) {
        match r.to_ascii_lowercase().as_str() {
            "ortho" | "orthogonal" => diag.routing = RoutingMode::Ortho,
            "spline" | "curved" => diag.routing = RoutingMode::Spline,
            "straight" => diag.routing = RoutingMode::Straight,
            _ => {}
        }
    }
    if let Some(c) = obj
        .get("cols")
        .or_else(|| obj.get("grid_cols"))
        .and_then(Val::as_usize)
        && c > 0
    {
        diag.grid_cols = Some(c);
    }
    if let Some(b) = obj.get("sketch").and_then(Val::as_bool) {
        diag.sketch = b;
    }
    if let Some(b) = obj.get("autonumber").and_then(Val::as_bool) {
        diag.autonumber = b;
    }
    if let Some(b) = obj.get("legend").and_then(Val::as_bool) {
        diag.legend = b;
    } else if obj.get("legend").and_then(Val::as_str).is_some_and(|s| s.eq_ignore_ascii_case("auto")) {
        diag.legend = true;
    }

    // Parse groups / containers (deduplicate IDs and break any cyclic or dangling parent references)
    if let Some(groups) = obj.get("groups").and_then(Val::as_arr) {
        let mut seen_groups: HashSet<String> = HashSet::new();
        for g_val in groups {
            let Some(g) = g_val.as_obj() else { continue };
            let Some(id) = g.get("id").and_then(Val::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            if !seen_groups.insert(id.to_string()) {
                continue;
            }
            let label = g.get("label").and_then(Val::as_str).unwrap_or(id);
            let mut grp = Group::new(id, label, diag.groups.len());
            grp.subtitle = g
                .get("subtitle")
                .or_else(|| g.get("sub"))
                .and_then(Val::as_str)
                .map(str::to_string);
            grp.badge = g.get("badge").and_then(Val::as_str).map(str::to_string);
            grp.icon = g.get("icon").and_then(Val::as_str).map(str::to_string);
            if let Some(t) = g.get("tone").and_then(Val::as_str).and_then(Tone::from_str_loose) {
                grp.tone = t;
            }
            grp.parent = g
                .get("parent")
                .and_then(Val::as_str)
                .filter(|p| !p.is_empty() && *p != id)
                .map(str::to_string);
            grp.dashed = g.get("dashed").and_then(Val::as_bool).unwrap_or(false);
            grp.cols = g.get("cols").and_then(Val::as_usize).map(|c| c.clamp(1, 32));
            diag.groups.push(grp);
        }
        sanitize_group_hierarchy(&mut diag.groups);
    }

    // Parse nodes / ER entities
    if let Some(nodes) = obj.get("nodes").and_then(Val::as_arr) {
        for n_val in nodes {
            let Some(n) = n_val.as_obj() else { continue };
            let Some(id) = n.get("id").and_then(Val::as_str) else { continue };
            let label = n.get("label").and_then(Val::as_str).unwrap_or(id);
            let mut node = Node::new(id, label, diag.nodes.len());
            node.subtitle = n
                .get("subtitle")
                .or_else(|| n.get("sub"))
                .and_then(Val::as_str)
                .map(str::to_string);
            node.badge = n.get("badge").and_then(Val::as_str).map(str::to_string);
            node.icon = n.get("icon").and_then(Val::as_str).map(str::to_string);
            node.parent = n
                .get("parent")
                .or_else(|| n.get("group"))
                .and_then(Val::as_str)
                .filter(|p| diag.find_group(p).is_some())
                .map(str::to_string);
            if let Some(sh) = n.get("shape").and_then(Val::as_str).and_then(NodeShape::from_str_loose) {
                node.shape = sh;
            }
            if let Some(t) = n.get("tone").and_then(Val::as_str).and_then(Tone::from_str_loose) {
                node.tone = t;
            }
            node.custom_fill = n.get("fill").and_then(Val::as_str).map(str::to_string);
            node.custom_stroke = n.get("stroke").and_then(Val::as_str).map(str::to_string);
            if let Some(span) = n.get("span").and_then(Val::as_usize) {
                node.grid_span = span.max(1);
            }
            if let Some(fields) = n.get("fields").and_then(Val::as_arr) {
                for f_val in fields {
                    let Some(f) = f_val.as_obj() else { continue };
                    let Some(fname) = f.get("name").and_then(Val::as_str) else { continue };
                    let fty = f
                        .get("type")
                        .or_else(|| f.get("ty"))
                        .and_then(Val::as_str)
                        .unwrap_or("text");
                    node.fields.push(TableField {
                        name: fname.to_string(),
                        ty: fty.to_string(),
                        pk: f.get("pk").and_then(Val::as_bool).unwrap_or(false),
                        fk: f.get("fk").and_then(Val::as_bool).unwrap_or(false),
                        uk: f.get("uk").and_then(Val::as_bool).unwrap_or(false),
                        nullable: f
                            .get("nullable")
                            .or_else(|| f.get("null"))
                            .and_then(Val::as_bool)
                            .unwrap_or(false),
                        comment: None,
                    });
                }
                if !node.fields.is_empty() {
                    node.shape = NodeShape::Table;
                }
            }
            diag.nodes.push(node);
        }
    }

    // Parse edges
    if let Some(edges) = obj.get("edges").and_then(Val::as_arr) {
        for e_val in edges {
            let Some(e) = e_val.as_obj() else { continue };
            let (Some(from), Some(to)) = (
                e.get("from").or_else(|| e.get("source")).and_then(Val::as_str),
                e.get("to").or_else(|| e.get("target")).and_then(Val::as_str),
            ) else {
                continue;
            };
            diag.ensure_node(from, None);
            diag.ensure_node(to, None);
            let mut edge = Edge::new(diag.edges.len(), from, to);
            edge.label = e.get("label").and_then(Val::as_str).map(str::to_string);
            if let Some(st) = e.get("style").and_then(Val::as_str).and_then(EdgeStyle::from_str_loose) {
                edge.style = st;
            }
            if let Some(t) = e.get("tone").and_then(Val::as_str).and_then(Tone::from_str_loose) {
                edge.tone = t;
            }
            if let Some(w) = e.get("weight").and_then(Val::as_usize) {
                edge.weight = (w as u32).max(1);
            }
            if e.get("bidirectional").and_then(Val::as_bool).unwrap_or(false) {
                edge.start_arrow = ArrowKind::Filled;
            }
            diag.edges.push(edge);
        }
    }

    // Optional sequence diagram JSON fields (`participants`, `messages`)
    if let Some(parts) = obj.get("participants").and_then(Val::as_arr) {
        diag.kind = DiagramKind::Sequence;
        for p_val in parts {
            let Some(p) = p_val.as_obj() else { continue };
            let Some(id) = p.get("id").and_then(Val::as_str) else { continue };
            let label = p.get("label").and_then(Val::as_str).unwrap_or(id);
            diag.participants.push(SeqParticipant {
                id: id.to_string(),
                label: label.to_string(),
                subtitle: p.get("sub").or_else(|| p.get("subtitle")).and_then(Val::as_str).map(str::to_string),
                icon: p.get("icon").and_then(Val::as_str).map(str::to_string),
                tone: p.get("tone").and_then(Val::as_str).and_then(Tone::from_str_loose).unwrap_or(Tone::Neutral),
                is_actor: p.get("actor").and_then(Val::as_bool).unwrap_or(false),
                group: None,
            });
        }
    }
    if let Some(msgs) = obj.get("messages").and_then(Val::as_arr) {
        diag.kind = DiagramKind::Sequence;
        for m_val in msgs {
            let Some(m) = m_val.as_obj() else { continue };
            if let Some(div) = m.get("divider").and_then(Val::as_str) {
                diag.seq_events.push(SeqEvent::Divider(div.to_string()));
                continue;
            }
            if let Some(note) = m.get("note").and_then(Val::as_str) {
                let over = m
                    .get("over")
                    .and_then(Val::as_arr)
                    .map(|a| a.iter().filter_map(Val::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                diag.seq_events.push(SeqEvent::Note {
                    side: NoteSide::Over,
                    participants: over,
                    text: note.to_string(),
                    tone: Tone::Warning,
                });
                continue;
            }
            if let (Some(from), Some(to)) = (
                m.get("from").and_then(Val::as_str),
                m.get("to").and_then(Val::as_str),
            ) {
                diag.seq_events.push(SeqEvent::Message {
                    from: from.to_string(),
                    to: to.to_string(),
                    label: m.get("label").and_then(Val::as_str).unwrap_or("").to_string(),
                    style: m
                        .get("style")
                        .and_then(Val::as_str)
                        .and_then(EdgeStyle::from_str_loose)
                        .unwrap_or(EdgeStyle::Solid),
                    arrow: ArrowKind::Filled,
                    tone: m
                        .get("tone")
                        .and_then(Val::as_str)
                        .and_then(Tone::from_str_loose)
                        .unwrap_or(Tone::Neutral),
                    activate_target: m.get("activate").and_then(Val::as_bool).unwrap_or(false),
                    deactivate_source: m.get("deactivate").and_then(Val::as_bool).unwrap_or(false),
                });
            }
        }
    }

    Ok(diag)
}

/// Remove dangling group parent references and break any cyclic parent chains (e.g. `a -> b -> a`).
fn sanitize_group_hierarchy(groups: &mut [Group]) {
    let valid_ids: HashSet<String> = groups.iter().map(|g| g.id.clone()).collect();
    for g in groups.iter_mut() {
        if let Some(ref p) = g.parent
            && (!valid_ids.contains(p) || p == &g.id)
        {
            g.parent = None;
        }
    }
    let id_to_idx: HashMap<String, usize> = groups
        .iter()
        .enumerate()
        .map(|(i, g)| (g.id.clone(), i))
        .collect();
    for i in 0..groups.len() {
        let mut visited: HashSet<usize> = HashSet::new();
        visited.insert(i);
        let mut cur = i;
        while let Some(p_id) = groups[cur].parent.clone() {
            let Some(&p_idx) = id_to_idx.get(&p_id) else {
                groups[cur].parent = None;
                break;
            };
            if !visited.insert(p_idx) {
                // Break the cycle cleanly on the back-edge!
                groups[cur].parent = None;
                break;
            }
            cur = p_idx;
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal zero-dependency recursive-descent JSON parser (~115 lines)
// ---------------------------------------------------------------------------

enum Val {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Val>),
    Obj(BTreeMap<String, Val>),
}

impl Val {
    fn as_str(&self) -> Option<&str> {
        match self {
            Val::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Val::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_usize(&self) -> Option<usize> {
        match self {
            Val::Num(n) if n.is_finite() && *n >= 0.0 && *n <= 10_000.0 => Some(*n as usize),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Val]> {
        match self {
            Val::Arr(v) => Some(v),
            _ => None,
        }
    }
    fn as_obj(&self) -> Option<&BTreeMap<String, Val>> {
        match self {
            Val::Obj(m) => Some(m),
            _ => None,
        }
    }
}

struct JParser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

fn parse_val(input: &str) -> Result<Val, ParseError> {
    let mut p = JParser {
        bytes: input.as_bytes(),
        pos: 0,
        depth: 0,
    };
    p.skip_ws();
    let v = p.next_val()?;
    p.skip_ws();
    if p.pos < p.bytes.len() {
        return Err(ParseError::new(p.cur_line(), "unexpected trailing characters after JSON object")
            .with_hint("ensure valid JSON without trailing garbage or unmatched braces"));
    }
    Ok(v)
}

impl<'a> JParser<'a> {
    fn cur_line(&self) -> usize {
        self.bytes[..self.pos.min(self.bytes.len())]
            .iter()
            .filter(|&&b| b == b'\n')
            .count()
            + 1
    }
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }
    fn next_val(&mut self) -> Result<Val, ParseError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_obj(),
            Some(b'[') => self.parse_arr(),
            Some(b'"') => self.parse_str().map(Val::Str),
            Some(b't') if self.bytes[self.pos..].starts_with(b"true") => {
                self.pos += 4;
                Ok(Val::Bool(true))
            }
            Some(b'f') if self.bytes[self.pos..].starts_with(b"false") => {
                self.pos += 5;
                Ok(Val::Bool(false))
            }
            Some(b'n') if self.bytes[self.pos..].starts_with(b"null") => {
                self.pos += 4;
                Ok(Val::Null)
            }
            Some(b) if b == b'-' || b.is_ascii_digit() => self.parse_num(),
            _ => Err(ParseError::new(self.cur_line(), "invalid JSON token in graph input")
                .with_hint("ensure valid JSON keys/strings use double quotes and no trailing commas")),
        }
    }
    fn parse_obj(&mut self) -> Result<Val, ParseError> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(ParseError::new(self.cur_line(), "JSON nesting exceeds maximum depth (128)"));
        }
        self.depth += 1;
        self.pos += 1; // '{'
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Val::Obj(map));
        }
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                break;
            }
            let key = self.parse_str()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(ParseError::new(self.cur_line(), "expected ':' after JSON object key"));
            }
            self.pos += 1;
            let val = self.next_val()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(ParseError::new(self.cur_line(), "expected ',' or '}' in JSON object")),
            }
        }
        self.depth -= 1;
        Ok(Val::Obj(map))
    }
    fn parse_arr(&mut self) -> Result<Val, ParseError> {
        if self.depth >= MAX_JSON_DEPTH {
            return Err(ParseError::new(self.cur_line(), "JSON nesting exceeds maximum depth (128)"));
        }
        self.depth += 1;
        self.pos += 1; // '['
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(Val::Arr(out));
        }
        loop {
            self.skip_ws();
            if self.peek() == Some(b']') {
                self.pos += 1;
                break;
            }
            out.push(self.next_val()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(ParseError::new(self.cur_line(), "expected ',' or ']' in JSON array")),
            }
        }
        self.depth -= 1;
        Ok(Val::Arr(out))
    }
    fn parse_str(&mut self) -> Result<String, ParseError> {
        if self.peek() != Some(b'"') {
            return Err(ParseError::new(self.cur_line(), "expected JSON string starting with '\"'"));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                if self.pos >= self.bytes.len() {
                    break;
                }
                match self.bytes[self.pos] {
                    b'"' => {
                        out.push('"');
                        self.pos += 1;
                    }
                    b'\\' => {
                        out.push('\\');
                        self.pos += 1;
                    }
                    b'/' => {
                        out.push('/');
                        self.pos += 1;
                    }
                    b'n' => {
                        out.push('\n');
                        self.pos += 1;
                    }
                    b'r' => {
                        out.push('\r');
                        self.pos += 1;
                    }
                    b't' => {
                        out.push('\t');
                        self.pos += 1;
                    }
                    b'u' if self.pos + 5 <= self.bytes.len() => {
                        if let Ok(hex) = std::str::from_utf8(&self.bytes[self.pos + 1..self.pos + 5])
                            && let Ok(code) = u32::from_str_radix(hex, 16)
                            && let Some(ch) = char::from_u32(code)
                        {
                            out.push(ch);
                        }
                        self.pos += 5;
                    }
                    _ => {
                        let s = std::str::from_utf8(&self.bytes[self.pos..])
                            .map_err(|_| ParseError::new(self.cur_line(), "invalid UTF-8 in JSON escape"))?;
                        let ch = s.chars().next().unwrap();
                        out.push(ch);
                        self.pos += ch.len_utf8();
                    }
                }
            } else {
                // Safe UTF-8 multi-byte decoding
                let s = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| ParseError::new(self.cur_line(), "invalid UTF-8 in JSON string"))?;
                let ch = s.chars().next().unwrap();
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(ParseError::new(self.cur_line(), "unterminated JSON string"))
    }
    fn parse_num(&mut self) -> Result<Val, ParseError> {
        let start = self.pos;
        while self.pos < self.bytes.len()
            && matches!(
                self.bytes[self.pos],
                b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9'
            )
        {
            self.pos += 1;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).unwrap_or("0");
        let n = s
            .parse::<f64>()
            .map_err(|_| ParseError::new(self.cur_line(), format!("invalid JSON number '{s}'")))?;
        if !n.is_finite() {
            return Err(ParseError::new(
                self.cur_line(),
                format!("non-finite JSON number '{s}'"),
            ));
        }
        Ok(Val::Num(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_structured_json_graph_ir() {
        let j = r#"{
            "kind": "arch",
            "direction": "LR",
            "theme": "vercel-mono",
            "title": "AI Agent JSON Graph",
            "groups": [{"id": "core", "label": "Core Engine", "icon": "layers", "tone": "primary"}],
            "nodes": [
                {"id": "a", "label": "Prompt", "icon": "terminal", "tone": "info"},
                {"id": "b", "label": "Planner", "sub": "LLM Router", "icon": "llm", "parent": "core", "tone": "accent"}
            ],
            "edges": [{"from": "a", "to": "b", "label": "JSON IR", "style": "dashed"}]
        }"#;
        assert!(is_json_graph(j));
        let d = parse_json_graph(j).expect("parse json");
        assert_eq!(d.nodes.len(), 2);
        assert_eq!(d.groups.len(), 1);
        assert_eq!(d.edges.len(), 1);
        assert_eq!(d.edges[0].style, EdgeStyle::Dashed);
    }
}
