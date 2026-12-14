//! Contract: every `DiagnosticCode` keeps the error class, CLI exit status and
//! Python exception class it had at the v1.9.0 tag. Values are hand-derived
//! from v1.9.0 (`command_error.rs`, `commands/extract.rs`, `bindings/python/
//! src/errors.rs`) and hard-coded; codes added later carry the base value.
//! Codes some families reuse (for example `ERR_CONFIG_READ` from include
//! expansion) keep their family class through `ComposeError::class`; this table
//! records the home class.

use sc_composer::{DiagnosticCode, ErrorClass, ErrorClass::*};

type Row = (&'static str, ErrorClass, i32, Option<&'static str>);

const V190: &[Row] = &[
    ("ERR_RESOLVE_NOT_FOUND", Resolve, 3, Some("ScResolveError")),
    ("ERR_RESOLVE_ESCAPE", Resolve, 3, Some("ScResolveError")),
    ("ERR_RESOLVE_AMBIGUOUS", Resolve, 3, Some("ScResolveError")),
    ("ERR_INCLUDE_ESCAPE", Include, 2, Some("ScIncludeError")),
    ("ERR_INCLUDE_NOT_FOUND", Include, 2, Some("ScIncludeError")),
    (
        "ERR_INCLUDE_PERMISSION_DENIED",
        Include,
        2,
        Some("ScIncludeError"),
    ),
    (
        "ERR_INCLUDE_IS_A_DIRECTORY",
        Include,
        2,
        Some("ScIncludeError"),
    ),
    (
        "ERR_INCLUDE_FILESYSTEM_LOOP",
        Include,
        2,
        Some("ScIncludeError"),
    ),
    ("ERR_INCLUDE_CYCLE", Include, 2, Some("ScIncludeError")),
    ("ERR_INCLUDE_DEPTH", Include, 2, Some("ScIncludeError")),
    (
        "ERR_INCLUDE_DYNAMIC_UNRESOLVED",
        Include,
        2,
        Some("ScIncludeError"),
    ),
    (
        "ERR_VAL_OBJECT_SHAPE",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_NESTED_ARRAY_UNSUPPORTED",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_DUPLICATE",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    ("WARN_VAL_CONFLICTING_DEFAULT_SECTIONS", Notice, 0, None),
    ("WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY", Notice, 0, None), // added after v1.9.0: base value
    ("WARN_CONFIG_SINGLE_PASS_ALL_FALLBACK", Notice, 0, None),
    ("WARN_BEADS_STAGING_CLEANUP", Notice, 0, None), // added after v1.9.0: base value
    ("WARN_CONFIG_FILE_UNPARSABLE", Notice, 0, None), // added after v1.9.0: base value
    ("WARN_CONFIG_FILE_UNREADABLE", Notice, 0, None), // added after v1.9.0: base value
    ("WARN_CONFIG_UNKNOWN_KEY", Notice, 0, None),    // added after v1.9.0: base value
    ("WARN_CONFIG_ROOT_MISSING", Notice, 0, None),   // added after v1.9.0: base value
    ("WARN_CONFIG_ROOT_NOT_FOLDER", Notice, 0, None), // added after v1.9.0: base value
    ("WARN_CONFIG_INVALID_VALUE", Notice, 0, None),  // added after v1.9.0: base value
    ("WARN_LINT_REDUNDANT_FILTER_CHAIN", Notice, 0, None),
    ("WARN_JSON_LEGACY_ESCAPE_MODE", Notice, 0, None),
    ("WARN_JSON_QUOTED_PLACEHOLDER", Notice, 0, None),
    (
        "ERR_JSON_MODE_CONTRACT",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_JSON_MODE_INCLUDE_CONFLICT",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    ("ERR_VAL_EMPTY", Validation, 2, Some("ScValidationError")),
    (
        "ERR_VAL_MISSING_FRONTMATTER",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_MISSING_REQUIRED",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_MISSING_NESTED_FIELD",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_SHAPE_MISMATCH",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_ARRAY_SHAPE_MISMATCH",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_UNDECLARED_TOKEN",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_EXTRA_INPUT",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_VAL_UNBOUND_VARIABLE",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    ("INFO_VAL_DEFAULT_USED", Notice, 0, None),
    (
        "ERR_RENDER_STDIN_DOUBLE_READ",
        Render,
        2,
        Some("ScRenderError"),
    ),
    ("ERR_RENDER_TEMPLATE", Render, 2, Some("ScRenderError")),
    ("ERR_RENDER_RAISED", Render, 2, Some("ScRenderError")), // added after v1.9.0: base value
    ("ERR_RENDER_WRITE", Render, 2, Some("ScRenderError")),
    (
        "ERR_RENDER_APPEND_NOT_OBJECT",
        Render,
        2,
        Some("ScRenderError"),
    ),
    (
        "ERR_RENDER_APPEND_NO_FINAL_NEWLINE",
        Render,
        2,
        Some("ScRenderError"),
    ),
    ("ERR_CONFIG_READONLY", Config, 3, Some("ScConfigError")),
    ("ERR_CONFIG_MODE", Config, 3, Some("ScConfigError")),
    (
        "ERR_JSON_ESCAPE_MODE_NON_JSON",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_JSON_LEGACY_NON_STRING",
        Validation,
        2,
        Some("ScValidationError"),
    ),
    (
        "ERR_RENDER_JSON_MALFORMED",
        Render,
        2,
        Some("ScRenderError"),
    ),
    (
        "ERR_RENDER_JSON_DEPTH_LIMIT",
        Render,
        2,
        Some("ScRenderError"),
    ),
    ("ERR_CONFIG_READ", Config, 3, Some("ScConfigError")),
    ("ERR_CONFIG_PARSE", Config, 3, Some("ScConfigError")),
    ("ERR_CONFIG_VARFILE", Config, 3, Some("ScConfigError")),
    (
        "ERR_CONFIG_PACK_NOT_FOUND",
        Config,
        3,
        Some("ScConfigError"),
    ),
    (
        "ERR_CONFIG_HELP_TOPIC_NOT_FOUND",
        Config,
        3,
        Some("ScConfigError"),
    ),
    (
        "ERR_CONFIG_PACK_NOT_RENDERABLE",
        Config,
        3,
        Some("ScConfigError"),
    ),
    (
        "ERR_CONFIG_TEMPLATE_EXISTS",
        Config,
        3,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_INVALID_REQUEST",
        Config,
        3,
        Some("ScConfigError"),
    ),
    ("ERR_EXTRACT_MALFORMED", Extract, 2, Some("ScConfigError")),
    ("ERR_EXTRACT_UNSUPPORTED", Extract, 2, Some("ScConfigError")),
    ("ERR_EXTRACT_AMBIGUOUS", Extract, 2, Some("ScConfigError")),
    ("WARN_EXTRACT_NOT_OBSERVED", Notice, 0, None),
    ("WARN_EXTRACT_LOW_CONFIDENCE", Notice, 0, None),
    ("WARN_EXTRACT_DIRTY_PREFIX_STRIPPED", Notice, 0, None),
    (
        "ERR_EXTRACT_JSON_MALFORMED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_JSON_DUPLICATE_KEY",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_JSON_PATH_MISSING",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_JSON_SHAPE_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_JSON_VALUE_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_JSON_AMBIGUOUS",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TEMPLATE_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_RAW_STATIC_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ), // added after v1.9.0: base value
    (
        "ERR_EXTRACT_XML_ELEMENT_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_STATIC_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_FORMAT_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_MALFORMED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_DUPLICATE_KEY",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_DOCUMENT_STREAM",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_PATH_MISSING",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_SHAPE_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_VALUE_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_YAML_AMBIGUOUS",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TOML_MALFORMED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    ("ERR_EXTRACT_INPUT_LIMIT", Extract, 2, Some("ScConfigError")),
    (
        "ERR_EXTRACT_TOML_DUPLICATE_KEY",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TOML_PATH_MISSING",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TOML_SHAPE_MISMATCH",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TOML_VALUE_UNSUPPORTED",
        Extract,
        2,
        Some("ScConfigError"),
    ),
    (
        "ERR_EXTRACT_TOML_AMBIGUOUS",
        Extract,
        2,
        Some("ScConfigError"),
    ),
];

#[test]
fn every_code_keeps_its_v190_class_exit_status_and_python_exception() {
    assert_eq!(V190.len(), DiagnosticCode::ALL.len());
    for (code, (wire, class, exit, python)) in DiagnosticCode::ALL.iter().zip(V190) {
        assert_eq!(code.as_str(), *wire);
        assert_eq!(code.class(), *class, "{wire}");
        assert_eq!(code.class().exit_status(), *exit, "{wire}");
        assert_eq!(code.class().python_exception(), *python, "{wire}");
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
