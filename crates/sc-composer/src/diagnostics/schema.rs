crate::wire_enum! {
    /// Severity assigned to a diagnostic record.
    pub enum DiagnosticSeverity {
        /// Fatal condition.
        Error = "error",
        /// Non-fatal condition requiring user attention.
        Warning = "warning",
        /// Informational diagnostic.
        Info = "info",
    }
}

#[cfg(test)]
mod tests {
    use super::DiagnosticSeverity;

    #[test]
    fn severity_display_and_serde_spellings_are_stable() {
        for (severity, spelling) in [
            (DiagnosticSeverity::Error, "error"),
            (DiagnosticSeverity::Warning, "warning"),
            (DiagnosticSeverity::Info, "info"),
        ] {
            assert_eq!(severity.to_string(), spelling);
            assert_eq!(
                serde_json::to_string(&severity).unwrap(),
                format!("\"{spelling}\"")
            );
        }
    }
}
