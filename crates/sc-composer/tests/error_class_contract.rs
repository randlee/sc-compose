//! Contract: every composer code keeps its v1.9.0 wire and error class.

use sc_composer::{Diagnostic, DiagnosticSeverity, codes};

#[derive(Debug, Clone, Copy)]
enum V190Class {
    Resolve,
    Include,
    Validation,
    Render,
    Config,
    Extract,
    Notice,
}
use V190Class::*;
const V190: &[(&str, V190Class, i32, Option<&str>)] = include!("data/error_class_v190.in");
const MOVED: &[&str] = &[
    "WARN_CONFIG_FILE_UNPARSABLE",
    "WARN_CONFIG_FILE_UNREADABLE",
    "WARN_CONFIG_UNKNOWN_KEY",
    "WARN_CONFIG_ROOT_MISSING",
    "WARN_CONFIG_ROOT_NOT_FOLDER",
    "WARN_CONFIG_INVALID_VALUE",
];

#[test]
fn every_code_keeps_its_v190_class() {
    let rows: Vec<_> = V190
        .iter()
        .filter(|(wire, _, _, _)| !MOVED.contains(wire))
        .collect();
    assert_eq!(rows.len(), codes::ALL.len());
    for (code, (wire, class, _, _)) in codes::ALL.iter().zip(rows) {
        assert_eq!(code.wire(), *wire);
        let diagnostic = Diagnostic::new(DiagnosticSeverity::Error, *code, "message");
        assert_eq!(serde_json::to_value(diagnostic).unwrap()["code"], *wire);
        assert_eq!(
            code.class().name(),
            format!("{class:?}").to_uppercase(),
            "{wire}"
        );
    }
}

/// Registry entries retain their declared v1.9.0 class.
#[test]
fn error_code_registry_agrees_with_the_class_table() {
    let registry = include_str!("../../../docs/error-code-registry.md");
    for code in codes::ALL {
        let prefix = format!("| `{}` |", code.wire());
        let row = registry
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("{} missing from the registry", code.wire()));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let family = cells[2];
        if !code.wire().starts_with("ERR_") {
            assert_eq!(code.class(), codes::NOTICE, "{row}");
            continue;
        }
        let expected = match family {
            "`ResolveError`" => codes::RESOLVE,
            "`IncludeError`" => codes::INCLUDE,
            "`ValidationError`" | "`TemplateLint`" => codes::VALIDATION,
            "`RenderError`" | "`OutputCheckError`" => codes::RENDER,
            "`ConfigError`" => codes::CONFIG,
            "`ExtractError`" if *code == codes::ERR_EXTRACT_INVALID_REQUEST => codes::CONFIG,
            "`ExtractError`" => codes::EXTRACT,
            other => panic!("unmapped registry family {other} in {row}"),
        };
        assert_eq!(code.class(), expected, "{row}");
    }
}
