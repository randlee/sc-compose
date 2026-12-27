//! Fixed-delimiter formula rendering.

use serde_json::Map;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::{
    BeadComposeError, messages, output_path_invalid, output_path_symlink, render_failed,
    template_path_invalid,
};
use crate::paths::public_path_buf;

const OPEN_DELIMITER: &str = "{{{";
const CLOSE_DELIMITER: &str = "}}}";

pub(crate) fn render_formula_with_options(
    template: &Path,
    rendered_formula: &Path,
    compose_variables: &Map<String, serde_json::Value>,
    working_directory: &Path,
    allowed_roots: &[std::path::PathBuf],
    advanced: bool,
    strict: bool,
) -> Result<(), BeadComposeError> {
    let mut request = compose_request(
        template,
        compose_variables,
        working_directory,
        allowed_roots,
    )?;
    // Reuse the library validation path so frontmatter `required_variables`
    // and `defaults` have the same meaning here as in `sc-composer` render.
    let (report, mut expanded) = sc_composer::validate_with_observer_and_delimiters_with_expansion(
        &request,
        &mut sc_composer::NoopObserver,
        Some((OPEN_DELIMITER, CLOSE_DELIMITER)),
    )
    .map_err(crate::snapshot::render_error)?;
    if advanced {
        expanded.text = crate::expressions::fold_bead_expressions(&expanded.text);
    }
    request.policy.strict_undeclared_variables = strict
        && expanded.frontmatters.iter().any(|(_, passes)| {
            passes
                .iter()
                .any(sc_composer::Frontmatter::has_variable_schema)
        });
    let (report, context) = if advanced || strict {
        sc_composer::validate_expanded_with_context(
            &request,
            &expanded,
            report.resolve_result,
            (OPEN_DELIMITER, CLOSE_DELIMITER),
        )
    } else {
        let mut context = BTreeMap::new();
        if let Some(frontmatter) = expanded.frontmatters.iter().find_map(|(path, passes)| {
            (path == &report.resolve_result.resolved_path)
                .then(|| passes.first())
                .flatten()
        }) {
            for (name, value) in frontmatter.defaults() {
                context.insert(name.to_string(), value.clone());
            }
        }
        context.extend(
            compose_variables
                .iter()
                .map(|(name, value)| (name.clone(), value.clone())),
        );
        (report, context)
    };
    if !report.ok {
        return Err(validation_failure(&report.errors));
    }
    let rendered = sc_composer::Renderer::with_delimiters(
        OPEN_DELIMITER,
        CLOSE_DELIMITER,
        escape_mode(template, advanced),
    )
    // A composition variable with no caller value and no frontmatter default
    // would otherwise render as `""` or `"null"` and reach bd as a valid
    // formula; bead rendering refuses it (TMPL5-02).
    .map(sc_composer::Renderer::refusing_undefined)
    .and_then(|renderer| {
        renderer.render_named(&template.to_string_lossy(), &expanded.text, context)
    })
    .map_err(crate::snapshot::render_error)?;
    atomic_write(rendered_formula, rendered.as_bytes())
}

fn validation_failure(errors: &[sc_composer::Diagnostic]) -> BeadComposeError {
    render_failed(
        errors
            .iter()
            .map(|diagnostic| crate::BeadDiagnostic::from(diagnostic).coded_message())
            .collect::<Vec<_>>()
            .join("; "),
        None,
    )
}

fn compose_request(
    template: &Path,
    variables: &Map<String, serde_json::Value>,
    working_directory: &Path,
    allowed_roots: &[std::path::PathBuf],
) -> Result<sc_composer::ComposeRequest, BeadComposeError> {
    let root = sc_composer::ConfiningRoot::new(working_directory)?;
    Ok(sc_composer::ComposeRequest {
        runtime: None,
        mode: sc_composer::ComposeMode::File {
            template_path: template.to_path_buf(),
        },
        root,
        vars_input: variables
            .iter()
            .filter_map(|(name, value)| {
                sc_composer::VariableName::new(name.as_str())
                    .ok()
                    .map(|name| (name, value.clone()))
            })
            .collect(),
        vars_env: BTreeMap::new(),
        vars_defaults: BTreeMap::new(),
        guidance_block: None,
        user_prompt: None,
        policy: sc_composer::ComposePolicy {
            allowed_roots: allowed_roots
                .iter()
                .cloned()
                .map(sc_composer::ConfiningRoot::from_path_buf)
                .collect(),
            ..sc_composer::ComposePolicy::default()
        },
    })
}

/// Reject a final output component that would redirect a renderer write.
///
/// The caller must invoke this after normalizing the output parent directory.
/// The subsequent write uses a fresh sibling temporary file and rename, so it
/// never follows the final path component.
pub(crate) fn validate_output_destination(path: &Path) -> Result<(), BeadComposeError> {
    match retry_delete_pending(|| fs::symlink_metadata(path)) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(output_path_symlink(&public_path_buf(path)))
        }
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(output_path_invalid(
            &public_path_buf(path),
            messages::DESTINATION_NOT_FILE,
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(output_path_invalid(
            &public_path_buf(path),
            sc_error::fill(messages::INSPECT_DESTINATION, &[&error]),
        )),
    }
}

pub(crate) fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), BeadComposeError> {
    validate_output_destination(path)?;
    let name = path
        .file_name()
        .ok_or_else(|| template_path_invalid(&public_path_buf(path), None))?;
    let temporary = crate::snapshot::sibling_unique(
        path,
        &format!(".{}.sc-compose-", name.to_string_lossy()),
        ".tmp",
    )?;
    let result = (|| {
        crate::snapshot::write_new_synced(&temporary, contents)
            .map_err(crate::snapshot::render_error)?;
        replace_output(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(unix)]
pub(crate) fn replace_output(temporary: &Path, path: &Path) -> Result<(), BeadComposeError> {
    fs::rename(temporary, path).map_err(crate::snapshot::render_error)
}

#[cfg(windows)]
pub(crate) fn replace_output(temporary: &Path, path: &Path) -> Result<(), BeadComposeError> {
    // `std::fs::rename` replaces an existing destination on Windows
    // (`MOVEFILE_REPLACE_EXISTING`), so the old output is never unlinked
    // first: a failed or interrupted replace leaves the previous bytes intact.
    // Rechecking the final component still prevents following a symbolic
    // link; a racing replacement causes rename to fail instead of redirecting
    // the temporary file write.
    validate_output_destination(path)?;
    retry_delete_pending(|| fs::rename(temporary, path)).map_err(crate::snapshot::render_error)
}

/// `ERROR_ACCESS_DENIED`: the path's delete is pending until the last handle
/// closes.
#[cfg(any(windows, test))]
const WINDOWS_ACCESS_DENIED: i32 = 5;
/// `ERROR_SHARING_VIOLATION`: another handle holds the file without sharing.
#[cfg(any(windows, test))]
const WINDOWS_SHARING_VIOLATION: i32 = 32;

/// Whether `error` is a transient Windows refusal worth retrying.
///
/// Only the delete-pending and sharing OS errors qualify; every other
/// `PermissionDenied` (a read-only destination, a real ACL denial) is final.
#[cfg(any(windows, test))]
fn is_transient_replace_error(error: &std::io::Error) -> bool {
    matches!(
        error.raw_os_error(),
        Some(WINDOWS_ACCESS_DENIED | WINDOWS_SHARING_VIOLATION)
    )
}

/// Run `operation`, retrying up to `attempts` times with `delay` between
/// tries while the failure is [`is_transient_replace_error`].
#[cfg(any(windows, test))]
fn retry_transient<T>(
    attempts: u32,
    mut delay: impl FnMut(),
    mut operation: impl FnMut() -> std::io::Result<T>,
) -> std::io::Result<T> {
    let mut attempt = 1;
    loop {
        match operation() {
            Err(error) if is_transient_replace_error(&error) && attempt < attempts => {
                attempt += 1;
                delay();
            }
            result => return result,
        }
    }
}

/// Retry a file operation that Windows refuses while a concurrent writer's
/// replacement of the same path is still settling.
///
/// The window is short, so a bounded retry resolves it; any other error, or a
/// refusal that persists, is returned unchanged.
#[cfg(windows)]
fn retry_delete_pending<T>(operation: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    retry_transient(
        50,
        || std::thread::sleep(std::time::Duration::from_millis(10)),
        operation,
    )
}

#[cfg(not(windows))]
fn retry_delete_pending<T>(operation: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    operation()
}

fn escape_mode(template: &Path, advanced: bool) -> sc_composer::TemplateEscapeMode {
    match crate::formula::source_suffix(template, advanced).map(|suffix| suffix.format) {
        Some(crate::formula::FormulaFormat::Json) => {
            sc_composer::TemplateEscapeMode::Json(sc_composer::JsonEscapeMode::Legacy)
        }
        Some(crate::formula::FormulaFormat::Toml) => sc_composer::TemplateEscapeMode::Toml,
        None => sc_composer::TemplateEscapeMode::Json(sc_composer::JsonEscapeMode::Auto),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::{Map, json};

    use crate::fs_fixture::{TempRoot, temp_root};

    use super::render_formula_with_options;

    #[test]
    fn advanced_render_resolves_source_once_and_keeps_literal_values() {
        let root = temporary_directory();
        let template = root.join("advanced.formula.toml.j2");
        let output = root.join("advanced.formula.toml");
        fs::write(&template, "title = \"{{ value }}\"\n{% for item in items %}[[steps]]\ntitle = \"{{ item }}\"\n{% endfor %}").unwrap();
        let vars = Map::from_iter([
            ("value".into(), json!("{{ literal }} {% raw %}")),
            ("items".into(), json!(["first", "second"])),
        ]);
        render_formula_with_options(&template, &output, &vars, &root, &[], true, false).unwrap();
        let rendered = fs::read_to_string(&output).unwrap();
        assert!(rendered.contains("{{ literal }} {% raw %}"));
        assert!(rendered.contains("title = \"first\""));
        assert!(rendered.contains("title = \"second\""));
        assert!(!rendered.contains("{% for"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn strict_checks_require_explicit_policy_and_schema() {
        let root = temporary_directory();
        let template = root.join("strict.formula.toml.j2");
        let output = root.join("strict.formula.toml");
        let vars = Map::from_iter([
            ("declared".into(), json!("ok")),
            ("extra".into(), json!("value")),
        ]);
        fs::write(&template, "title = \"{{ extra }}\"\n").unwrap();
        render_formula_with_options(&template, &output, &vars, &root, &[], true, true).unwrap();
        fs::write(
            &template,
            "---\nrequired_variables:\n  - declared\n---\ntitle = \"{{ extra }}\"\n",
        )
        .unwrap();
        render_formula_with_options(&template, &output, &vars, &root, &[], true, false).unwrap();
        render_formula_with_options(&template, &output, &vars, &root, &[], true, true).unwrap_err();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn advanced_filters_and_included_defaults_are_literal_safe() {
        let root = temporary_directory();
        let template = root.join("filters.formula.toml.j2");
        let include = root.join("part.j2");
        let output = root.join("filters.formula.toml");
        fs::write(&include, "---\ndefaults:\n  fallback: '{{ not_a_template }}'\n---\ndefault = \"{{ fallback }}\"\n").unwrap();
        fs::write(&template, "@<part.j2>\nlower = \"{{ value | lower }}\"\nlength = {{ value | length }}\nslice = \"{{ value[:3] }}\"\n").unwrap();
        let vars = Map::from_iter([("value".into(), json!("A{BC"))]);
        render_formula_with_options(&template, &output, &vars, &root, &[], true, false).unwrap();
        let rendered = fs::read_to_string(output).unwrap();
        assert!(
            rendered.contains("default = \"{{ not_a_template }}\""),
            "{rendered}"
        );
        assert!(rendered.contains("lower = \"a{bc\""));
        assert!(rendered.contains("length = 4"));
        assert!(rendered.contains("slice = \"A{B\""));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn advanced_locals_shadow_inputs_and_values_are_not_reparsed() {
        let root = temporary_directory();
        let template = root.join("locals.formula.toml.j2");
        let output = root.join("locals.formula.toml");
        fs::write(
            &template,
            "{% set name = 'local' %}title = \"{{ name }} {{ value }}\"\n",
        )
        .unwrap();
        let vars = Map::from_iter([
            ("name".into(), json!("caller")),
            ("value".into(), json!("{{{ nested }}}")),
        ]);
        render_formula_with_options(&template, &output, &vars, &root, &[], true, false).unwrap();
        assert!(
            fs::read_to_string(output)
                .unwrap()
                .contains("local {{{ nested }}}")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn string_condition_flags_require_explicit_comparison() {
        let root = temporary_directory();
        let template = root.join("condition.formula.toml.j2");
        let output = root.join("condition.formula.toml");
        fs::write(
            &template,
            "{% if enabled == 'true' %}selected = true\n{% else %}selected = false\n{% endif %}",
        )
        .unwrap();
        for (value, expected) in [("true", "selected = true"), ("false", "selected = false")] {
            let vars = Map::from_iter([("enabled".into(), json!(value))]);
            render_formula_with_options(&template, &output, &vars, &root, &[], true, false)
                .unwrap();
            assert_eq!(fs::read_to_string(&output).unwrap().trim(), expected);
        }
        fs::remove_dir_all(root).unwrap();
    }

    // TMPL5-02: a template that declares a required input must refuse when the
    // input is absent instead of rendering a successful but incorrect formula.
    #[test]
    fn missing_frontmatter_required_variable_is_refused() {
        let root = temporary_directory();
        let template = root.join("needs.formula.json.j2");
        let output = root.join("needs.formula.json");
        fs::write(
            &template,
            "---\nrequired_variables:\n  - title\n---\n{ \"title\": \"{{{ title }}}\" }",
        )
        .expect("write template");
        let error = render_formula_with_options(
            &template,
            &output,
            &Map::new(),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect_err("missing required input must be refused");
        assert!(
            error.code() == crate::codes::BEADS_RENDER_FAILED,
            "{error:?}"
        );
        assert_eq!(
            error.to_string(),
            "formula rendering failed: ERR_VAL_MISSING_REQUIRED: missing required variable: title"
        );
        assert!(!output.exists(), "nothing is written on refusal");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn validation_failure_joins_every_diagnostic_with_its_code() {
        let root = temporary_directory();
        let template = root.join("needs.formula.json.j2");
        let output = root.join("needs.formula.json");
        fs::write(&template, "---\nrequired_variables:\n  - alpha\n  - beta\n---\n{ \"a\": \"{{{ alpha }}}\", \"b\": \"{{{ beta }}}\" }").unwrap();
        let error =
            render_formula_with_options(&template, &output, &Map::new(), &root, &[], false, false)
                .unwrap_err();
        assert_eq!(
            error.to_string(),
            "formula rendering failed: ERR_VAL_MISSING_REQUIRED: missing required variable: alpha; ERR_VAL_MISSING_REQUIRED: missing required variable: beta"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn compose_failure_keeps_the_composer_error_as_source() {
        let root = temporary_directory();
        let template = root.join("bad.formula.toml.j2");
        let output = root.join("bad.formula.toml");
        fs::write(&template, "---\nbad: [\n---\nx = 1\n").unwrap();
        let error =
            render_formula_with_options(&template, &output, &Map::new(), &root, &[], false, false)
                .unwrap_err();
        assert_eq!(error.code(), crate::codes::BEADS_RENDER_FAILED);
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "failed to parse YAML frontmatter"
        );
        fs::remove_dir_all(root).unwrap();
    }

    // TMPL5-02: without frontmatter an undefined composition variable must be
    // refused too, not rendered as `""` (TOML) or `"null"` (JSON).
    #[test]
    fn undefined_variable_without_frontmatter_is_refused() {
        let root = temporary_directory();
        for (name, body) in [
            ("undefined.formula.toml.j2", "title = \"{{{ title }}}\"\n"),
            (
                "undefined.formula.json.j2",
                "{ \"title\": \"{{{ title }}}\" }",
            ),
        ] {
            let template = root.join(name);
            let output = root.join(name.trim_end_matches(".j2"));
            fs::write(&template, body).expect("write template");
            let error = render_formula_with_options(
                &template,
                &output,
                &Map::new(),
                template
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new(".")),
                &[],
                false,
                false,
            )
            .expect_err("undefined variable must be refused");
            assert!(
                error.code() == crate::codes::BEADS_RENDER_FAILED,
                "{name}: {error:?}"
            );
            assert!(!output.exists(), "{name}: nothing is written on refusal");

            render_formula_with_options(
                &template,
                &output,
                &Map::from_iter([(String::from("title"), json!("set"))]),
                template
                    .parent()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new(".")),
                &[],
                false,
                false,
            )
            .expect("a defined variable still renders");
            assert!(
                fs::read_to_string(&output)
                    .expect("read output")
                    .contains("set")
            );
        }
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn loop_locals_and_builtins_are_not_undefined() {
        let root = temporary_directory();
        let template = root.join("loop.formula.toml.j2");
        let output = root.join("loop.formula.toml");
        fs::write(
            &template,
            "formula = \"batch\"\n{% for i in range(1, 4) %}\n[[steps]]\nid = \"item_{{{ i }}}\"\n{% if i > 1 %}needs = [\"item_{{{ i - 1 }}}\"]\n{% endif %}{% endfor %}{% set local = 3 %}n = \"{{{ local }}}\"\n",
        )
        .expect("write template");
        render_formula_with_options(
            &template,
            &output,
            &Map::new(),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect("loop locals are bound");
        let rendered = fs::read_to_string(&output).expect("read output");
        assert!(rendered.contains("id = \"item_3\""), "{rendered}");
        assert!(rendered.contains("needs = [\"item_2\"]"), "{rendered}");
        assert!(rendered.contains("n = \"3\""), "{rendered}");
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn frontmatter_default_satisfies_an_otherwise_undefined_variable() {
        let root = temporary_directory();
        let template = root.join("defaulted.formula.toml.j2");
        let output = root.join("defaulted.formula.toml");
        fs::write(
            &template,
            "---\ndefaults:\n  title: fallback\n---\ntitle = \"{{{ title }}}\"\nrun = \"{{ bead_var }}\"\n",
        )
        .expect("write template");
        render_formula_with_options(
            &template,
            &output,
            &Map::new(),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect("default satisfies the variable");
        let rendered = fs::read_to_string(&output).expect("read output");
        assert!(rendered.contains("title = \"fallback\""), "{rendered}");
        assert!(
            rendered.contains("{{ bead_var }}"),
            "Beads runtime vars stay literal: {rendered}"
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn frontmatter_defaults_apply_and_caller_values_win() {
        let root = temporary_directory();
        let template = root.join("defaults.formula.json.j2");
        let output = root.join("defaults.formula.json");
        fs::write(
            &template,
            "---\ndefaults:\n  title: fallback\n  owner: team\n---\n{ \"title\": \"{{{ title }}}\", \"owner\": \"{{{ owner }}}\" }",
        )
        .expect("write template");
        render_formula_with_options(
            &template,
            &output,
            &Map::from_iter([(String::from("owner"), json!("ada"))]),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect("render with defaults");
        let rendered = fs::read_to_string(&output).expect("read output");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&rendered).expect("valid JSON"),
            json!({ "title": "fallback", "owner": "ada" })
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn only_delete_pending_and_sharing_errors_are_retried() {
        use std::io::{Error, ErrorKind};
        assert!(super::is_transient_replace_error(
            &Error::from_raw_os_error(5)
        ));
        assert!(super::is_transient_replace_error(
            &Error::from_raw_os_error(32)
        ));
        assert!(!super::is_transient_replace_error(
            &Error::from_raw_os_error(2)
        ));
        assert!(!super::is_transient_replace_error(&Error::from(
            ErrorKind::PermissionDenied
        )));
    }

    #[test]
    fn retry_transient_stops_after_attempts_without_sleeping() {
        use std::io::Error;
        let mut calls = 0;
        let mut delays = 0;
        let result: std::io::Result<()> = super::retry_transient(
            3,
            || delays += 1,
            || {
                calls += 1;
                Err(Error::from_raw_os_error(32))
            },
        );
        assert_eq!(result.unwrap_err().raw_os_error(), Some(32));
        assert_eq!(calls, 3, "a persistent transient error stops at the bound");
        assert_eq!(delays, 2);

        let mut calls = 0;
        let mut delays = 0;
        let result: std::io::Result<()> = super::retry_transient(
            3,
            || delays += 1,
            || {
                calls += 1;
                Err(Error::from_raw_os_error(2))
            },
        );
        assert_eq!(result.unwrap_err().raw_os_error(), Some(2));
        assert_eq!(calls, 1, "other errors are not retried");
        assert_eq!(delays, 0);

        let mut calls = 0;
        let mut delays = 0;
        let result = super::retry_transient(
            3,
            || delays += 1,
            || {
                calls += 1;
                if calls < 2 {
                    Err(Error::from_raw_os_error(5))
                } else {
                    Ok(calls)
                }
            },
        );
        assert_eq!(result.expect("second attempt succeeds"), 2);
        assert_eq!(delays, 1);
    }

    #[test]
    fn failed_replace_preserves_the_previous_output() {
        let root = temporary_directory();
        let output = root.join("kept.formula.json");
        fs::write(&output, "previous bytes").expect("write previous output");
        let missing_temporary = root.join("missing.tmp");
        super::replace_output(&missing_temporary, &output)
            .expect_err("replacing from a missing temporary must fail");
        assert_eq!(
            fs::read_to_string(&output).expect("read output"),
            "previous bytes"
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn json_formula_templates_escape_literal_quoted_values_once() {
        let root = temporary_directory();
        let template = root.join("example.formula.json.j2");
        let output = root.join("example.formula.json");
        fs::write(
            &template,
            r#"{ "title": "{{{ title }}}", "runtime": "{{ bead_var }}" }"#,
        )
        .expect("write template");
        render_formula_with_options(
            &template,
            &output,
            &Map::from_iter([(String::from("title"), json!("café\nnext"))]),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect("render JSON formula");

        let rendered = fs::read_to_string(&output).expect("read output");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&rendered).expect("valid JSON"),
            json!({ "title": "café\nnext", "runtime": "{{ bead_var }}" })
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    // FUZZ-TEMPLATE-001 (adversarial fuzz campaign 20260817-1,
    // template-probe): TOML formula interpolation uses TOML basic-string
    // escaping, so quotes and backslashes remain data in both single-line and
    // triple-quoted multiline rendered values.
    #[test]
    fn toml_formula_templates_embed_unescaped_quotes_and_backslashes() {
        let root = temporary_directory();
        let template = root.join("example.formula.toml.j2");
        let output = root.join("example.formula.toml");
        fs::write(
            &template,
            "single = \"{{{ x }}}\"\nmultiline = \"\"\"{{{ x }}}\"\"\"",
        )
        .expect("write template");
        let hostile = "has \"quotes\" and \\backslash\nwith a second line";
        render_formula_with_options(
            &template,
            &output,
            &Map::from_iter([(String::from("x"), json!(hostile))]),
            template
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect("render TOML formula");

        let rendered = fs::read_to_string(&output).expect("read output");
        let parsed: toml::Value = toml::from_str(&rendered).expect("valid TOML");
        assert_eq!(
            parsed.get("single").and_then(toml::Value::as_str),
            Some(hostile)
        );
        assert_eq!(
            parsed.get("multiline").and_then(toml::Value::as_str),
            Some(hostile)
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    fn assert_toml_formula_round_trips(source: &str, value: &str) {
        let root = temporary_directory();
        let template = root.join("example.formula.toml.j2");
        let output = root.join("example.formula.toml");
        fs::write(&template, source).expect("write template");
        render_formula_with_options(
            &template,
            &output,
            &Map::from_iter([(String::from("x"), json!(value))]),
            &root,
            &[],
            false,
            false,
        )
        .expect("render TOML formula");
        let rendered = fs::read_to_string(&output).expect("read output");
        let parsed: toml::Value = toml::from_str(&rendered)
            .unwrap_or_else(|error| panic!("invalid TOML: {error}: {rendered}"));
        assert_eq!(parsed["meta"]["name"].as_str(), Some(value));
        assert_eq!(parsed["meta"]["kind"].as_str(), Some("plan"));
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn toml_block_capture_writes_a_table_once() {
        assert_toml_formula_round_trips(
            "{% set block %}[meta]\nname = \"{{{ x }}}\"\nkind = \"plan\"\n{% endset %}{{{ block }}}",
            "plain value",
        );
    }

    #[test]
    fn toml_block_capture_escapes_hostile_values_once() {
        assert_toml_formula_round_trips(
            "{% set block %}[meta]\nname = \"{{{ x }}}\"\nkind = \"plan\"\n{% endset %}{{{ block }}}",
            "has \"quotes\" and \\backslash\nwith a second line",
        );
    }

    #[test]
    fn toml_macro_result_writes_a_table_once() {
        assert_toml_formula_round_trips(
            "{% macro meta(x) %}[meta]\nname = \"{{{ x }}}\"\nkind = \"plan\"\n{% endmacro %}{{{ meta(x) }}}",
            "has \"quotes\" and \\backslash\nwith a second line",
        );
    }

    #[test]
    fn toml_tojson_value_is_not_escaped_again() {
        assert_toml_formula_round_trips(
            "[meta]\nname = {{{ x | tojson }}}\nkind = \"plan\"\n",
            "has \"quotes\" and \\backslash\nwith a second line",
        );
    }

    #[test]
    fn toml_safe_filter_preserves_a_complete_table() {
        assert_toml_formula_round_trips(
            "{{{ '[meta]\\nname = \"plain value\"\\nkind = \"plan\"\\n' | safe }}}",
            "plain value",
        );
    }

    // FUZZ-4177-BOUNDARY-01 (adversarial fuzz campaign 20260817-1,
    // boundary-probe): regression coverage for preserving the distinct
    // cause-specific messages exposed by `RenderError::message()` instead of
    // its intentionally opaque `Display` implementation.
    #[test]
    fn render_failed_message_is_specific_for_distinct_failure_causes() {
        let root = temporary_directory();
        let vars: Map<String, serde_json::Value> =
            Map::from_iter([(String::from("x"), json!("v"))]);

        let unterminated = root.join("unterminated.formula.toml.j2");
        fs::write(&unterminated, "hello {{{ unterminated").expect("write template");
        let out1 = root.join("unterminated.formula.toml");
        let err1 = render_formula_with_options(
            &unterminated,
            &out1,
            &vars,
            unterminated
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect_err("unterminated expression must fail");

        let unknown_filter = root.join("unknown_filter.formula.toml.j2");
        fs::write(
            &unknown_filter,
            "{{{ x | this_filter_does_not_exist_anywhere }}}",
        )
        .expect("write template");
        let out2 = root.join("unknown_filter.formula.toml");
        let err2 = render_formula_with_options(
            &unknown_filter,
            &out2,
            &vars,
            unknown_filter
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new(".")),
            &[],
            false,
            false,
        )
        .expect_err("unknown filter must fail");

        assert_eq!(crate::error_code(&err1), "BEADS_RENDER_FAILED");
        assert_eq!(crate::error_code(&err2), "BEADS_RENDER_FAILED");

        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn includes_use_working_root_and_recursive_relative_lookup_before_rendering() {
        let root = temporary_directory();
        fs::create_dir_all(root.join("templates/parts")).expect("parts directory");
        fs::create_dir_all(root.join("shared")).expect("shared directory");
        let template = root.join("templates/main.formula.toml.j2");
        fs::write(&template, "@<parts/one.toml.j2>\n").expect("main template");
        fs::write(
            root.join("templates/parts/one.toml.j2"),
            "@<two.toml.j2>\n@<shared/root.toml.j2>\n",
        )
        .expect("first include");
        fs::write(
            root.join("templates/parts/two.toml.j2"),
            "title = \"{{{ title }}}\"\nruntime = \"{{ bead_var }}\"\n",
        )
        .expect("relative include");
        fs::write(root.join("shared/root.toml.j2"), "root = true\n")
            .expect("root fallback include");
        let output = root.join("out.formula.toml");
        render_formula_with_options(
            &template,
            &output,
            &Map::from_iter([(String::from("title"), json!("Included"))]),
            &root,
            &[],
            false,
            false,
        )
        .expect("expand and render");
        assert_eq!(
            fs::read_to_string(output).expect("output"),
            "title = \"Included\"\nruntime = \"{{ bead_var }}\"\nroot = true"
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[test]
    fn failed_include_expansion_preserves_existing_output() {
        let root = temporary_directory();
        let template = root.join("main.formula.toml.j2");
        let output = root.join("out.formula.toml");
        fs::write(&output, "previous formula").expect("existing output");
        for (text, _) in [
            ("@<main.formula.toml.j2>\n", "include cycle"),
            (
                "@<../outside-missing.toml.j2>\n",
                "escapes confinement root",
            ),
            ("@<missing.toml.j2>\n", "include file not found"),
        ] {
            fs::write(&template, text).expect("template");
            render_formula_with_options(&template, &output, &Map::new(), &root, &[], false, false)
                .expect_err("invalid include");
            assert_eq!(
                fs::read_to_string(&output).expect("output"),
                "previous formula"
            );
        }
        fs::remove_dir_all(root).expect("cleanup");
    }

    fn temporary_directory() -> TempRoot {
        temp_root("beads-render")
    }
}
