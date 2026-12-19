//! Contract: every `DiagnosticCode` keeps the error class it had at the v1.9.0
//! tag (rows in `data/error_class_v190.in`; the CLI and wheel check exit status and
//! exception class against the same rows).
//! Codes some families reuse (for example `ERR_CONFIG_READ` from include
//! expansion) keep their family class through `ComposeError::class`; this table
//! records the home class.

use sc_composer::{DiagnosticCode, ErrorClass, ErrorClass::*};

const V190: &[(&str, ErrorClass, i32, Option<&str>)] = include!("data/error_class_v190.in");

#[test]
fn every_code_keeps_its_v190_class() {
    assert_eq!(V190.len(), DiagnosticCode::ALL.len());
    for (code, (wire, class, _, _)) in DiagnosticCode::ALL.iter().zip(V190) {
        assert_eq!(code.as_str(), *wire);
        assert_eq!(serde_json::to_string(code).unwrap(), format!("\"{wire}\""));
        assert_eq!(code.class(), *class, "{wire}");
    }
}
/// docs/error-code-registry.md lists each code with its Rust error family.
/// `WARN_*`/`INFO_*` are `Notice`; `ERR_VAL_MISSING_FRONTMATTER` is emitted as
/// a warning but keeps its family class. The one family exception is
/// `ERR_EXTRACT_INVALID_REQUEST`, an `ExtractError` that is a usage failure.
#[test]
fn error_code_registry_agrees_with_the_class_table() {
    let registry = include_str!("../../../docs/error-code-registry.md");
    for code in DiagnosticCode::ALL {
        let prefix = format!("| `{}` |", code.as_str());
        let row = registry
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("{} missing from the registry", code.as_str()));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let family = cells[2];
        if !code.as_str().starts_with("ERR_") {
            assert_eq!(code.class(), Notice, "{row}");
            continue;
        }
        let expected = match family {
            "`ResolveError`" => Resolve,
            "`IncludeError`" => Include,
            "`ValidationError`" | "`TemplateLint`" => Validation,
            "`RenderError`" | "`OutputCheckError`" => Render,
            "`ConfigError`" => Config,
            "`ExtractError`" if *code == DiagnosticCode::ErrExtractInvalidRequest => Config,
            "`ExtractError`" => Extract,
            other => panic!("unmapped registry family {other} in {row}"),
        };
        assert_eq!(code.class(), expected, "{row}");
    }
}
