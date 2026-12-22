//! Standard error constructors at library boundaries.
use sc_composer::{ComposePolicy, ConfiningRoot, expand_includes, frontmatter_init};

fn path_detail(error: &sc_error::Error) -> serde_json::Value {
    serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["details"]["path"].clone()
}

#[test]
fn missing_include_carries_its_candidate_path() {
    let directory = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(directory.path()).unwrap();
    let template = root.join("main.j2");
    std::fs::write(&template, "@<missing.j2>").unwrap();
    let error = expand_includes(
        &template,
        &ConfiningRoot::new(&root).unwrap(),
        &ComposePolicy::default(),
    )
    .unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_INCLUDE_NOT_FOUND);
    assert_eq!(
        path_detail(&error),
        root.join("missing.j2").to_string_lossy().as_ref()
    );
}

#[test]
fn config_parse_from_a_file_carries_a_path() {
    let directory = tempfile::tempdir().unwrap();
    let template = directory.path().join("invalid.j2");
    std::fs::write(&template, "---\ndefaults: [\n---\nbody").unwrap();
    let error = frontmatter_init(&template, true, true).unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_CONFIG_PARSE);
    assert_eq!(
        path_detail(&error),
        std::fs::canonicalize(template)
            .unwrap()
            .to_string_lossy()
            .as_ref()
    );
}

#[test]
fn custom_delimiters_keep_the_argument_contract() {
    let Err(error) = sc_composer::Renderer::with_delimiters(
        "",
        "",
        sc_composer::TemplateEscapeMode::Json(sc_composer::JsonEscapeMode::Auto),
    ) else {
        panic!("empty delimiters must be rejected");
    };
    assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["argument"]["name"], "delimiters");
}

#[test]
fn missing_edit_target_keeps_resolve_path_detail() {
    let directory = tempfile::tempdir().unwrap();
    let candidate = directory.path().join("missing.j2");
    let error = frontmatter_init(&candidate, true, true).unwrap_err();
    assert_eq!(error.code(), sc_composer::codes::ERR_RESOLVE_NOT_FOUND);
    assert_eq!(path_detail(&error), candidate.to_string_lossy().as_ref());
}
