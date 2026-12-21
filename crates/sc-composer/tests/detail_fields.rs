//! Every typed detail contributes its full structured error representation.

use std::path::{Path, PathBuf};

use sc_composer::{
    AttemptedPaths, ComposePolicy, ComposeRequest, ConfiningRoot, Diagnostic, DiagnosticSeverity,
    ExtractionDiagnostic, ExtractionDiagnosticKind, IncludeChain, OccurrenceIndex,
    OutputCheckError, OutputFormat, RecoveryHint, RecoveryHintKind, RecoveryHints, RenderLocation,
    SourceLocation, ValidationDiagnostics, check_rendered_output, codes, compose,
};
use sc_error::Detail;
use serde_json::{Value, json};

fn field<T: Detail>(detail: &T, expected_key: &str) -> Value {
    let (key, value) = <T as Detail>::field(detail);
    assert_eq!(key, expected_key);
    serde_json::from_str(&value.to_json()).unwrap()
}

fn location() -> RenderLocation {
    RenderLocation {
        template_name: Some("child.j2".into()),
        line: Some(99),
        column: Some(7),
        line_text: Some("{{ missing }}".into()),
        source: Some(SourceLocation {
            path: "child.j2".into(),
            line: 3,
            include_chain: vec!["root.j2".into(), "child.j2".into()],
        }),
        pass_input_path: Some("pass-input.j2".into()),
        pass: Some(2),
    }
}

#[test]
fn render_location_detail_emits_every_field() {
    let location = location();
    assert_eq!(
        field(&location, "location"),
        json!({
            "template": "child.j2", "line": 3, "column": 7,
            "line_text": "{{ missing }}", "path": "child.j2",
            "pass_input_path": "pass-input.j2", "pass": 2,
            "site": "child.j2:99 of the pass 2 input",
        })
    );
    let unlocated = RenderLocation {
        source: None,
        ..location
    };
    let value = field(&unlocated, "location");
    assert_eq!(value["line"], Value::Null);
    assert_eq!(value["column"], Value::Null);
    assert_eq!(value["path"], "pass-input.j2");
    assert_eq!(value["site"], "child.j2:99 of the pass 2 input");
    assert!(value.get("line").is_some());
    assert!(value.get("column").is_some());
}

#[test]
fn include_chain_detail_emits_the_chain_once() {
    let chain = IncludeChain(vec!["root.j2".into(), "child.j2".into()]);
    assert_eq!(
        field(&chain, "include_chain"),
        json!(["root.j2", "child.j2"])
    );
    let error = codes::err_render_template("bad")
        .with_detail(location())
        .with_detail(chain);
    let document: Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(
        document["details"]["include_chain"],
        json!(["root.j2", "child.j2"])
    );
    assert!(
        document["details"]["location"]
            .get("include_chain")
            .is_none()
    );
}

#[test]
fn attempted_paths_detail_emits_every_path() {
    let paths = AttemptedPaths(vec!["first.j2".into(), "second.j2".into()]);
    assert_eq!(
        field(&paths, "attempted_paths"),
        json!(["first.j2", "second.j2"])
    );
}

fn diagnostic() -> Diagnostic {
    let mut diagnostic = Diagnostic::new(
        DiagnosticSeverity::Warning,
        codes::ERR_VAL_EMPTY,
        "diagnostic message",
    )
    .with_path("input.j2")
    .with_location(4, 8)
    .with_include_chain(vec!["root.j2".into(), "input.j2".into()]);
    diagnostic.cause = Some(vec!["first cause".into(), "second cause".into()]);
    diagnostic.hints = Some(vec!["first hint".into(), "second hint".into()]);
    diagnostic
}

#[test]
fn validation_diagnostics_detail_emits_every_field() {
    let diagnostic = diagnostic();
    let expected = serde_json::to_value(&diagnostic).unwrap();
    let value = field(&ValidationDiagnostics(vec![diagnostic]), "diagnostics");
    assert_eq!(value, json!([expected]));
    let absent = Diagnostic::new(DiagnosticSeverity::Error, codes::ERR_VAL_EMPTY, "absent");
    let value = field(&ValidationDiagnostics(vec![absent]), "diagnostics");
    for key in ["path", "line", "column", "cause"] {
        assert_eq!(value[0].get(key), Some(&Value::Null), "{key}");
    }
}

#[test]
fn extraction_detail_emits_every_field() {
    for (kind, expected) in [
        (ExtractionDiagnosticKind::Unsupported, "unsupported"),
        (ExtractionDiagnosticKind::Ambiguous, "ambiguous"),
        (ExtractionDiagnosticKind::NotObserved, "not_observed"),
        (ExtractionDiagnosticKind::Malformed, "malformed"),
    ] {
        let diagnostic = ExtractionDiagnostic::new(
            codes::ERR_EXTRACT_MALFORMED,
            kind,
            "extract text",
            Some(OccurrenceIndex(4)),
        );
        assert_eq!(
            field(&diagnostic, "extraction"),
            json!({
                "code": "ERR_EXTRACT_MALFORMED", "kind": expected,
                "message": "extract text", "occurrence": 4,
            })
        );
    }
    let absent = ExtractionDiagnostic::new(
        codes::ERR_EXTRACT_MALFORMED,
        ExtractionDiagnosticKind::Malformed,
        "absent",
        None,
    );
    assert_eq!(
        field(&absent, "extraction").get("occurrence"),
        Some(&Value::Null)
    );
}

#[test]
fn output_check_detail_emits_diagnostics() {
    let error: OutputCheckError =
        check_rendered_output(OutputFormat::Json, Path::new("output.json.j2"), "{]").unwrap_err();
    let value = field(&error, "output_check");
    assert_eq!(value.as_object().unwrap().len(), 1);
    assert_eq!(
        value["diagnostics"].as_array().unwrap().len(),
        error.diagnostics.len()
    );
    for (actual, diagnostic) in value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .zip(&error.diagnostics)
    {
        assert_eq!(actual["code"], diagnostic.code.wire());
        assert_eq!(actual["message"], diagnostic.message);
        for key in [
            "severity",
            "path",
            "line",
            "column",
            "include_chain",
            "cause",
            "hints",
        ] {
            assert!(actual.get(key).is_some(), "{key}");
        }
    }
}

#[test]
fn recovery_hints_detail_keeps_the_kind() {
    let cases = [
        (
            RecoveryHintKind::RunCommand {
                command: "tool fix".into(),
            },
            json!({"kind": "run_command", "command": "tool fix"}),
        ),
        (
            RecoveryHintKind::InspectPath {
                path: "input.j2".into(),
            },
            json!({"kind": "inspect_path", "path": "input.j2"}),
        ),
        (
            RecoveryHintKind::ReviewConfiguration {
                key: "render.mode".into(),
            },
            json!({"kind": "review_configuration", "key": "render.mode"}),
        ),
        (
            RecoveryHintKind::InspectInput {
                description: "input text".into(),
            },
            json!({"kind": "inspect_input", "description": "input text"}),
        ),
        (
            RecoveryHintKind::DisambiguateOccurrences {
                description: "pick one".into(),
            },
            json!({"kind": "disambiguate_occurrences", "description": "pick one"}),
        ),
        (
            RecoveryHintKind::Text {
                text: "try again".into(),
            },
            json!({"kind": "text", "text": "try again"}),
        ),
        (
            RecoveryHintKind::UnsupportedConstruct {
                description: "replace it".into(),
            },
            json!({"kind": "unsupported_construct", "description": "replace it"}),
        ),
    ];
    for (kind, expected) in cases {
        let hint = RecoveryHints(vec![RecoveryHint::new(kind)]);
        assert_eq!(field(&hint, "hint_kinds"), json!([expected]));
    }
}

#[test]
fn located_render_error_carries_include_chain_and_original_line() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap();
    std::fs::write(
        path.join("main.md"),
        "---\nrequired_variables: []\n---\nparent line\n@<child.md>\n",
    )
    .unwrap();
    std::fs::write(
        path.join("child.md"),
        "first child line\n{{ bad syntax }}\n",
    )
    .unwrap();
    let request = ComposeRequest::file(
        PathBuf::from("main.md"),
        ConfiningRoot::new(&path).unwrap(),
        ComposePolicy::default(),
    );
    let error = compose(&request).unwrap_err();
    let location = error.detail::<RenderLocation>().expect("render location");
    let source = location.source.as_ref().expect("original include source");
    assert_eq!(source.path, path.join("child.md"));
    assert_eq!(source.line, 2);
    assert_eq!(
        source.include_chain,
        vec![path.join("main.md"), path.join("child.md")]
    );
    let document: Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["location"]["line"], source.line);
    assert_eq!(
        document["details"]["location"]["column"],
        json!(location.column)
    );
    assert_eq!(
        document["details"]["location"]["path"],
        source.path.to_string_lossy().as_ref()
    );
    assert_eq!(
        document["details"]["include_chain"],
        serde_json::to_value(&source.include_chain).unwrap()
    );
    assert_eq!(
        error.detail::<IncludeChain>().unwrap().0,
        source.include_chain
    );
}
