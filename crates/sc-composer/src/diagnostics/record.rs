use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::schema::DiagnosticSeverity;

/// Concrete diagnostic record emitted by the library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// Stable severity assigned to the record.
    pub severity: DiagnosticSeverity,
    /// Stable machine-readable code.
    #[serde(with = "crate::details::code_serde")]
    pub code: sc_error::Code,
    /// Human-readable message.
    pub message: String,
    /// Source path when known.
    pub path: Option<PathBuf>,
    /// One-based line number when known.
    pub line: Option<usize>,
    /// One-based column number when known.
    pub column: Option<usize>,
    /// Include chain involved in producing the diagnostic.
    pub include_chain: Vec<PathBuf>,
    /// Underlying causes, present only when supplied by an adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<Vec<String>>,
    /// Recovery hints, present only when supplied by an adapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hints: Option<Vec<String>>,
}

impl Diagnostic {
    /// Create a new diagnostic with the required stable fields.
    #[must_use]
    pub fn new(
        severity: DiagnosticSeverity,
        code: sc_error::Code,
        message: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            message: message.into(),
            path: None,
            line: None,
            column: None,
            include_chain: Vec::new(),
            cause: None,
            hints: (!code.hint().is_empty()).then(|| vec![code.hint().to_owned()]),
        }
    }

    /// Attach a source path.
    #[must_use]
    pub fn with_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Attach a line and column location.
    #[must_use]
    pub fn with_location(mut self, line: usize, column: usize) -> Self {
        self.line = Some(line);
        self.column = Some(column);
        self
    }

    /// Attach an include chain.
    #[must_use]
    pub fn with_include_chain(mut self, include_chain: Vec<PathBuf>) -> Self {
        self.include_chain = include_chain;
        self
    }
}

/// Format an include chain in its original traversal order.
#[must_use]
pub fn include_chain_text(chain: &[PathBuf]) -> String {
    chain
        .iter()
        .map(|path| path.display().to_string())
        .collect::<Vec<_>>()
        .join(" -> ")
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.wire(), self.message)?;
        if let Some(path) = &self.path {
            write!(f, " | location={}", path.display())?;
            if let (Some(line), Some(column)) = (self.line, self.column) {
                write!(f, ":{line}:{column}")?;
            }
        }
        if !self.include_chain.is_empty() {
            write!(
                f,
                " | include_chain={}",
                include_chain_text(&self.include_chain)
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{Diagnostic, DiagnosticSeverity};

    #[test]
    fn display_keeps_code_location_and_include_chain() {
        let diagnostic = Diagnostic::new(
            DiagnosticSeverity::Error,
            crate::codes::ERR_INCLUDE_NOT_FOUND,
            "missing include",
        )
        .with_path("child.j2")
        .with_location(3, 7)
        .with_include_chain(vec!["root.j2".into(), "child.j2".into()]);
        assert_eq!(
            diagnostic.to_string(),
            "ERR_INCLUDE_NOT_FOUND: missing include | location=child.j2:3:7 | include_chain=root.j2 -> child.j2"
        );
    }

    #[test]
    fn constructors_preserve_defaults_and_chain_order() {
        let diagnostic = Diagnostic::new(
            DiagnosticSeverity::Warning,
            crate::codes::WARN_EXTRACT_NOT_OBSERVED,
            "not observed",
        );
        assert_eq!(diagnostic.path, None);
        assert_eq!(diagnostic.line, None);
        assert_eq!(diagnostic.column, None);
        assert!(diagnostic.include_chain.is_empty());

        let diagnostic = diagnostic
            .with_path("root.md")
            .with_location(4, 9)
            .with_include_chain(vec![PathBuf::from("root.md"), PathBuf::from("child.md")]);
        assert_eq!(diagnostic.path, Some(PathBuf::from("root.md")));
        assert_eq!(diagnostic.line, Some(4));
        assert_eq!(diagnostic.column, Some(9));
        assert_eq!(
            diagnostic.include_chain,
            [PathBuf::from("root.md"), PathBuf::from("child.md")]
        );
    }
}
