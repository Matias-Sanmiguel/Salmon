#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
/// Half-open byte range in the original UTF-8 source.
pub struct Span {
    /// First byte of the range.
    pub start: usize,
    /// First byte after the range.
    pub end: usize,
}

impl Span {
    /// Create a span without validating offsets against a source.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
/// Diagnostic severity.
pub enum Severity {
    /// The model cannot be built.
    Error,
}

impl Severity {
    const fn label(self) -> &'static str {
        match self {
            Self::Error => "error",
        }
    }
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
/// A single source-level problem.
pub struct Diagnostic {
    /// Category such as SEM006 for an incomplete DFA.
    pub code: &'static str,
    /// Human-readable explanation.
    pub message: String,
    /// Severity of this diagnostic.
    pub severity: Severity,
    /// Location relative to the original input.
    pub span: Span,
}

impl Diagnostic {
    /// Build an error diagnostic for a source span.
    pub fn error(code: &'static str, message: impl Into<String>, span: Span) -> Self {
        Self {
            code,
            message: message.into(),
            severity: Severity::Error,
            span,
        }
    }
}

/// Render a diagnostic with one-based line and Unicode scalar column numbers.
pub fn render_diagnostic(source_name: &str, source: &str, diagnostic: &Diagnostic) -> String {
    let start = previous_character_boundary(source, diagnostic.span.start);
    let prefix = &source[..start];
    // Editors hide a leading BOM, so it does not count as a column.
    let prefix = prefix.strip_prefix('\u{feff}').unwrap_or(prefix);
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count()
        + 1;

    format!(
        "{source_name}:{line}:{column}: {}[{}]: {}",
        diagnostic.severity.label(),
        diagnostic.code,
        diagnostic.message
    )
}

fn previous_character_boundary(source: &str, offset: usize) -> usize {
    let mut boundary = offset.min(source.len());
    while boundary > 0 && !source.is_char_boundary(boundary) {
        boundary -= 1;
    }
    boundary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_source_position() {
        let diagnostic =
            Diagnostic::error("SEM004", "eps is not allowed in dfa", Span::new(10, 13));
        assert_eq!(
            render_diagnostic("machine.salmon", "dfa x {\n  eps\n}", &diagnostic),
            "machine.salmon:2:3: error[SEM004]: eps is not allowed in dfa"
        );
    }

    #[test]
    fn renders_an_out_of_range_span_at_end_of_source() {
        let diagnostic = Diagnostic::error("SEM004", "bad span", Span::new(99, 100));

        assert_eq!(
            render_diagnostic("machine.salmon", "dfa", &diagnostic),
            "machine.salmon:1:4: error[SEM004]: bad span"
        );
    }

    #[test]
    fn renders_a_non_boundary_span_at_the_previous_character_boundary() {
        let diagnostic = Diagnostic::error("SEM004", "bad span", Span::new(1, 2));

        assert_eq!(
            render_diagnostic("machine.salmon", "éx", &diagnostic),
            "machine.salmon:1:1: error[SEM004]: bad span"
        );
    }
}
