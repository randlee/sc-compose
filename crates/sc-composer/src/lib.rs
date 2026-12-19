#![deny(missing_docs)]
//! Core rendering and composition primitives for the `sc-compose` workspace.
//!
//! Sprint 2 establishes the foundational public types, canonical error
//! families, diagnostics envelope, and typed frontmatter parsing surface used
//! by later sprints.

/// Fill a caller-owned named message template with `Display` arguments.
#[macro_export]
macro_rules! msg {
    ($name:path $(, $arg:expr)*) => {
        $crate::fill($name, &[$(&$arg),*])
    };
}

mod checked_validate;
pub mod codes;
#[cfg(test)]
mod codes_tests;
/// End-to-end composition orchestration.
pub mod composer;
mod custom_render;
mod details;
/// Structured diagnostics and the stable `ERR_*` code registry.
pub mod diagnostics;
/// Parser-backed inspection of Jinja template-loading directives.
pub mod directive_inspection;
mod discovery;
/// Canonical crate-owned error types.
pub mod error;
/// Known-template extraction contract and report types.
pub mod extract;
/// Typed frontmatter parsing and normalization.
pub mod frontmatter;
/// Frontmatter initialization helper.
pub mod frontmatter_init;
#[cfg(test)]
#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
/// Recursive include expansion and confinement enforcement.
pub mod include;
/// Workspace bootstrap helper.
pub mod init_workspace;
mod messages;
mod messages_tests;
mod multi_pass;
mod nesting;
/// Observer traits and event payloads.
pub mod observer;
mod path_containment;
mod path_utils;
mod preflight;
/// Format-aware output validation before emission.
pub mod render_check;
mod render_error;
/// Template renderer wrapper.
pub mod renderer;
/// Runtime-aware profile resolution and search tracing.
pub mod resolver;
/// Template filename extension helpers.
pub mod template_ext;
#[cfg(test)]
mod test_helpers;
mod wire_enum;
pub use template_ext::is_j2_template;
mod template_edit;
mod template_init;
mod template_lint;
/// Shared lexical scanning for Jinja variable expressions.
pub mod template_scanner;
/// Foundational request, result, and value-model types.
pub mod types;
/// Public validation entrypoint.
pub mod validate;
/// Variable discovery and validation semantics.
pub mod validation;
/// Content-detected JSON/YAML variable files.
pub mod var_file;
/// Collection and precedence of supplied variable sources.
pub mod variables;
/// Drift-verification entrypoints.
pub mod verify;
/// File output for completed compositions.
pub mod write_output;

#[doc(inline)]
pub use composer::{
    assemble_output, compose, compose_multi_pass, compose_with_observer,
    compose_with_observer_and_expanded, protect_higher_braces, render_all,
};
#[doc(inline)]
pub use custom_render::compose_with_delimiters;
#[doc(inline)]
pub use details::{
    AttemptedPaths, IncludeChain, RecoveryHints, RenderLocation, ValidationDiagnostics,
    diagnostics, error_column, error_location, include_chain, recovery_hints,
};
#[doc(inline)]
pub use diagnostics::{
    DIAGNOSTIC_SCHEMA_VERSION, Diagnostic, DiagnosticCode, DiagnosticEnvelope, DiagnosticSeverity,
    ErrorClass, include_chain_text,
};
#[doc(inline)]
pub use directive_inspection::{
    SourceSpan, TemplateDirective, TemplateDirectiveKind, inspect_template_directives,
};
pub use discovery::{
    Delimiters, discover_all_pass_tokens, discover_tokens, discover_tokens_with,
    discover_tokens_with_brace_count,
};
#[doc(inline)]
#[doc(hidden)]
pub use error::fill;
#[doc(inline)]
pub use error::{ComposeError, RecoveryHint, RecoveryHintKind};
#[doc(inline)]
pub use extract::{
    ExtractFormat, ExtractRequest, ExtractionDiagnostic, ExtractionDiagnosticKind,
    ExtractionOccurrence, ExtractionPathSegment, ExtractionReport, ExtractionSource,
    JsonExtractionReport, JsonExtractionSource, JsonPathSegment, OccurrenceIndex,
    OccurrencePathSegment, OccurrenceSource, RawExtractionReport, RawExtractionSource,
    RawPathSegment, TomlExtractionReport, TomlExtractionSource, TomlPathSegment,
    XmlExtractionOccurrence, XmlExtractionReport, XmlExtractionSource, XmlPathSegment,
    YamlExtractionReport, YamlExtractionSource, YamlPathSegment, extract,
};
#[doc(inline)]
pub use frontmatter::{Frontmatter, ParsedTemplate, parse_template_document};
#[doc(inline)]
pub use frontmatter_init::frontmatter_init;
#[doc(inline)]
pub use include::{CompositionFingerprint, ExpandedTemplate, SourceLocation, expand_includes};
#[doc(inline)]
pub use init_workspace::{init_workspace, read_optional_text_file};
#[doc(inline)]
pub use observer::{
    CompositionObserver, IncludeOutcomeEvent, NoopObserver, ObservationEvent, ObservationSink,
    PassEndEvent, PassStartEvent, RenderOutcomeEvent, ResolveAttemptEvent, ResolveOutcomeEvent,
    ValidationOutcomeEvent, VerifyEndEvent, VerifyStartEvent,
};
pub use path_utils::public_path_display;
#[doc(inline)]
pub use path_utils::{display_path, to_forward_slash, to_forward_slash_all};
#[doc(inline)]
pub use render_check::{
    CheckedOutput, ContextSummary, OutputCheckError, OutputCheckReason, OutputFormat,
    RenderCheckMeta, RenderCheckReport, check_composed_output, check_rendered_output,
    check_rendered_output_with_meta,
};
#[doc(inline)]
pub use renderer::{
    JSON_LEGACY_WARNING, JsonEscapeMode, LoadedTemplateRequest, NamedTemplateAsset,
    RenderedArtifact, Renderer, TemplateEscapeMode, render_loaded_template,
    render_loaded_template_with_json_escape_mode, render_template, resolve_json_escape_mode,
};
#[doc(inline)]
pub use resolver::{resolve_profile, resolve_profile_with_observer, resolve_template_path};
#[doc(inline)]
pub use sc_sha::{
    CanonicalSource, CanonicalSourceError, CanonicalSourceUrl, CanonicalTemplatePath,
    CompositionError, CompositionSha256, HashInput, HashResult, ManifestSchemaVersion,
    ResolvedIncludeEdge, ResolvedTemplateManifest, ResolvedTemplateNode, ShaError, TemplateSha256,
    calculate_composition_hash, calculate_hash,
};
#[doc(inline)]
pub use template_ext::{
    is_json_template_path, strip_all_template_suffixes, template_content_extension,
};
#[doc(inline)]
pub use template_init::{TemplateInitOptions, TemplateInitPass, template_init};
#[doc(inline)]
pub use types::{
    ComposeMode, ComposePolicy, ComposeRequest, ComposeResult, ConfiningRoot,
    FrontmatterInitResult, IncludeDepth, InitResult, InputValue, InvalidInputValueError,
    InvalidProfileNameError, InvalidVariableNameError, MetadataValue, MultiPassPolicy, PassConfig,
    ProfileKind, ProfileName, ResolveResult, ResolverPolicy, RuntimeKind, UnknownVariablePolicy,
    ValidationReport, VariableName, VariableSource, VerifyResult, input_value_from_yaml,
    normalize_pass_number, validate_input_value,
};
#[doc(inline)]
pub use validate::{
    validate, validate_expanded_with_context, validate_multi_pass, validate_with_observer,
    validate_with_observer_and_delimiters, validate_with_observer_and_delimiters_with_expansion,
};
pub use validation::BUILTIN_VARIABLE_NAMES;
#[doc(inline)]
pub use var_file::{load_var_file, parse_var_file_contents};
#[doc(inline)]
pub use variables::{collect_variables, environment_entries, parse_variable_entry};
#[doc(inline)]
pub use verify::{verify, verify_with_observer};

#[doc(inline)]
pub use write_output::{WriteError, WriteOptions, WriteResult, write_composed};

#[doc(inline)]
pub use checked_validate::{checked_validate, checked_validate_report};
#[doc(inline)]
pub use init_workspace::planned_init_changes;
#[doc(inline)]
pub use path_utils::derived_output_path;
#[doc(inline)]
pub use render_check::context_summary;
#[doc(inline)]
pub use template_lint::{TemplateContractsReport, lint_repository_templates, lint_request};
#[doc(inline)]
pub use verify::apply_builtin_overrides;

#[cfg(test)]
mod tests {
    use std::error::Error as _;

    use serde_json::json;

    use super::{parse_template_document, render_template};

    #[test]
    fn renders_inline_template() {
        let rendered = render_template("hello {{ name }}", json!({ "name": "world" })).unwrap();
        assert_eq!(rendered, "hello world");
    }

    #[test]
    fn render_error_preserves_source_and_backtrace() {
        let error = render_template("{{ broken", json!({})).unwrap_err();
        assert!(error.source().is_some());
        let debug = format!("{error:?}");
        assert!(debug.contains("ERR_RENDER_TEMPLATE") && debug.contains(error.message()));
    }

    #[test]
    fn frontmatter_defaults_to_empty_maps_when_omitted() {
        let parsed =
            parse_template_document("---\nrequired_variables:\n  - name\n---\nhello {{ name }}\n")
                .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(frontmatter.required_variables().len(), 1);
        assert!(frontmatter.defaults().is_empty());
        assert!(frontmatter.metadata().is_empty());
    }

    #[test]
    fn frontmatter_defaults_accept_object_value() {
        let parsed = parse_template_document(
            "---\ndefaults:\n  pr:\n    number: 43\n    url: https://example.test/pr/43\n---\nhello {{ pr.number }}\n",
        )
        .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("pr").unwrap()),
            Some(&json!({
                "number": 43,
                "url": "https://example.test/pr/43"
            }))
        );
    }

    #[test]
    fn frontmatter_accepts_array_defaults() {
        let parsed = parse_template_document(
            "---\ndefaults:\n  test_names:\n    - login\n    - logout\n---\n{{ test_names | length }}\n",
        )
        .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("test_names").unwrap()),
            Some(&json!(["login", "logout"]))
        );
    }

    #[test]
    fn frontmatter_defaults_accept_array_of_objects() {
        let parsed = parse_template_document(
            "---\ndefaults:\n  sprints:\n    - id: H1\n      stage: merged\n    - id: H2\n      stage: in-review\n---\n{{ sprints | length }}\n",
        )
        .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("sprints").unwrap()),
            Some(&json!([
                { "id": "H1", "stage": "merged" },
                { "id": "H2", "stage": "in-review" }
            ]))
        );
    }

    #[test]
    fn frontmatter_accepts_input_defaults_alias() {
        let parsed = parse_template_document(
            "---\ninput_defaults:\n  assignee: teammate\n  branch: \"\"\n---\n{{ assignee }}\n",
        )
        .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("assignee").unwrap()),
            Some(&json!("teammate"))
        );
        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("branch").unwrap()),
            Some(&json!(""))
        );
    }

    #[test]
    fn frontmatter_warns_when_defaults_and_input_defaults_both_exist() {
        let parsed = parse_template_document(
            "---\ndefaults:\n  name: old\ninput_defaults:\n  name: new\n---\n{{ name }}\n",
        )
        .unwrap();
        let frontmatter = parsed.frontmatter().unwrap();

        assert_eq!(
            frontmatter
                .defaults()
                .get(&super::VariableName::new("name").unwrap()),
            Some(&json!("new"))
        );
        assert!(frontmatter.diagnostics().iter().any(|diagnostic| {
            diagnostic.code == crate::codes::WARN_VAL_CONFLICTING_DEFAULT_SECTIONS
        }));
    }

    #[test]
    fn render_error_constructor_is_documented_and_usable() {
        let error = sc_error::Error::uncoded(crate::codes::RENDER, "boom")
            .with_source(std::io::Error::other("boom"));
        assert!(error.source().is_some());
    }
}

mod human_text;
#[doc(inline)]
pub use human_text::{escape_human_text, is_format_character};

mod lint_operations;
#[doc(inline)]
pub use lint_operations::{
    LintReport, NamedLintReport, RepositoryLintOutcome, RepositoryLintReport, lint,
    lint_repository_report, lint_templates,
};

mod template_header;
mod template_walk;
