//! Parser for `rulen` native DSL, Mermaid subsets, Graphviz DOT, and structured JSON Graph IR,
//! plus canonical DSL formatter and AI-friendly self-healing diagnostics.

pub mod compose;
pub mod dot;
pub mod format;
pub mod json_input;
pub mod mermaid;
pub mod native;
pub mod sql;

use rulen_ast::Diagram;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
    pub snippet: Option<String>,
    pub hint: Option<String>,
}

impl ParseError {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
            snippet: None,
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Attach the offending source line and an actionable self-repair hint for AI agents & humans.
    pub fn attach_context(mut self, src: &str) -> Self {
        if self.snippet.is_none()
            && self.line >= 1
            && let Some(raw) = src.lines().nth(self.line - 1)
        {
            self.snippet = Some(raw.trim().to_string());
        }
        if self.hint.is_none() {
            let msg = self.message.to_ascii_lowercase();
            let auto_hint = if msg.contains("unexpected '}'") {
                Some("remove the extra '}' or add an opening 'group id \"Title\" {' / 'entity id {' above it")
            } else if msg.contains("unclosed block") {
                Some("close every opened 'group', 'tier', 'entity', 'loop', 'par', 'alt' block with a matching '}'")
            } else if msg.contains("expected '{'") {
                Some("append '{' at the end of the header line, e.g. `group vpc \"AWS VPC\" {`")
            } else if msg.contains("unrecognized mermaid") {
                Some("start Mermaid input with `flowchart LR`, `sequenceDiagram`, `stateDiagram-v2`, `erDiagram`, `classDiagram`, `timeline`, `gantt`, `mindmap`, `pie`, or `quadrantChart`")
            } else {
                Some("check node syntax `id: \"Label\" [icon=server, tone=primary]` or edge syntax `a -> b: \"label\"`")
            };
            self.hint = auto_hint.map(str::to_string);
        }
        self
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)?;
        if let Some(ref snip) = self.snippet
            && !snip.is_empty()
        {
            write!(f, " | source: `{snip}`")?;
        }
        if let Some(ref hint) = self.hint {
            write!(f, " | hint: {hint}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ParseError {}

/// Strip UTF-8 BOM, normalize CRLF line endings, and strip accidental outer Markdown code fences
/// (` ```rulen `, ` ```mermaid `, etc.) that LLMs frequently include in tool calls.
pub fn preprocess_input(input: &str) -> String {
    let normalized = if input.contains('\r') {
        input.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        input.to_string()
    };
    let no_bom = normalized.trim_start_matches('\u{FEFF}');
    let s = no_bom.trim();
    if let Some(after_open) = s.strip_prefix("```") {
        // Strip language tag line (`mermaid`, `rulen`, `dot`, `json`, etc.)
        if let Some(nl) = after_open.find('\n') {
            let body = &after_open[nl + 1..];
            let trimmed_end = body.trim_end();
            if let Some(stripped) = trimmed_end.strip_suffix("```") {
                return stripped.trim().to_string();
            }
            return body.to_string();
        }
    }
    no_bom.to_string()
}

/// Detect the input diagram dialect (`"json"`, `"dot"`, `"mermaid"`, or `"rulen"`).
pub fn detect_dialect(input: &str) -> &'static str {
    let cleaned = preprocess_input(input);
    if json_input::is_json_graph(&cleaned) {
        "json"
    } else if dot::is_dot(&cleaned) {
        "dot"
    } else if mermaid::is_mermaid(&cleaned) {
        "mermaid"
    } else {
        "rulen"
    }
}

/// Auto-detect Structured JSON, Graphviz DOT, Mermaid, or Native `rulen` DSL and parse into a `Diagram` IR.
pub fn parse(input: &str) -> Result<Diagram, ParseError> {
    let cleaned = preprocess_input(input);
    let res = if json_input::is_json_graph(&cleaned) {
        json_input::parse_json_graph(&cleaned)
    } else if dot::is_dot(&cleaned) {
        dot::parse_dot(&cleaned)
    } else if mermaid::is_mermaid(&cleaned) {
        mermaid::parse_mermaid(&cleaned)
    } else {
        native::parse_native(&cleaned)
    };
    res.map_err(|e| e.attach_context(&cleaned))
}

/// Format a parsed `Diagram` IR back into clean idiomatic native `rulen` DSL.
pub fn to_rulen_dsl(diagram: &Diagram) -> String {
    format::to_rulen_dsl(diagram)
}

/// Parse PostgreSQL, MySQL, or SQLite DDL into a `DiagramKind::Er` IR.
pub fn parse_sql(input: &str) -> Result<Diagram, ParseError> {
    let cleaned = preprocess_input(input);
    sql::parse_sql(&cleaned)
}

/// Parse a Docker Compose YAML file into a `DiagramKind::Flow` architecture IR.
pub fn parse_compose(input: &str) -> Result<Diagram, ParseError> {
    let cleaned = preprocess_input(input);
    compose::parse_compose(&cleaned)
}
