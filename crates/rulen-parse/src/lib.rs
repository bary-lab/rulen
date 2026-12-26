//! Parser for `rulen` native DSL and Mermaid diagram subsets.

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

/// Parse either native `rulen` DSL or supported Mermaid syntax (auto-detected).
pub fn parse(input: &str) -> Result<Diagram, ParseError> {
    native::parse_native(input)
}
