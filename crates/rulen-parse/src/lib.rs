//! Parser for `rulen` native DSL and Mermaid diagram subsets, plus DSL formatter.

pub mod format;
pub mod mermaid;
pub mod native;

use rulen_ast::Diagram;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl ParseError {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Auto-detect Mermaid vs Native `rulen` DSL and parse into a `Diagram` IR.
pub fn parse(input: &str) -> Result<Diagram, ParseError> {
    if mermaid::is_mermaid(input) {
        mermaid::parse_mermaid(input)
    } else {
        native::parse_native(input)
    }
}

/// Format a parsed `Diagram` IR back into clean idiomatic native `rulen` DSL.
pub fn to_rulen_dsl(diagram: &Diagram) -> String {
    format::to_rulen_dsl(diagram)
}
