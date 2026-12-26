//! Parser for `rulen` native DSL and Mermaid diagram subsets.

use rulen_ast::Diagram;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

pub fn parse(_input: &str) -> Result<Diagram, ParseError> {
    Ok(Diagram::default())
}
