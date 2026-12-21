use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::ExpandedTemplate;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::discovery::{ScanMode, discover_tokens_for};
use crate::frontmatter::parse_template_document;
use crate::is_json_template_path;
use crate::types::{ComposeRequest, UnknownVariablePolicy, VariableName, VariableSource};

use super::ValidationState;

fn at(
    severity: DiagnosticSeverity,
    code: sc_error::Code,
    message: impl Into<String>,
    path: &Path,
) -> Diagnostic {
    Diagnostic::new(severity, code, message).with_path(path.to_path_buf())
}

pub(super) fn collect_policy_diagnostics(
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    resolved_path: &Path,
    state: &ValidationState,
    origins: &crate::include::SourceOrigins,
) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();

    if expanded.text.trim().is_empty() {
        errors.push(at(
            DiagnosticSeverity::Error,
            crate::codes::ERR_VAL_EMPTY,
            crate::codes::ERR_VAL_EMPTY.message(),
            resolved_path,
        ));
    }

    warnings.extend(missing_frontmatter_warnings_for_path(
        resolved_path,
        expanded,
    ));
    warnings.extend(frontmatter_diagnostics(expanded));
    let (json_mode_warnings, json_mode_errors) =
        json_mode_diagnostics(request, expanded, resolved_path, state);
    warnings.extend(json_mode_warnings);
    errors.extend(json_mode_errors);
    warnings.extend(default_usage_diagnostics(state));
    errors.extend(super::required_paths::required_path_diagnostics(state));

    let locator = Locator::new(state, expanded, origins);
    for variable in undeclared_referenced_variables(state) {
        let diagnostic = at(
            if request.policy.strict_undeclared_variables {
                DiagnosticSeverity::Error
            } else {
                DiagnosticSeverity::Warning
            },
            crate::codes::ERR_VAL_UNDECLARED_TOKEN,
            crate::codes::err_val_undeclared_token(&variable).message(),
            resolved_path,
        );
        let diagnostic = locator.place(diagnostic, &variable);

        if request.policy.strict_undeclared_variables {
            errors.push(diagnostic);
        } else {
            warnings.push(diagnostic);
        }
    }

    push_extra_input_diagnostics(request, state, resolved_path, &mut warnings, &mut errors);
    push_unbound_variable_diagnostics(
        request,
        state,
        resolved_path,
        &locator,
        &mut warnings,
        &mut errors,
    );

    (warnings, errors)
}

fn json_mode_diagnostics(
    request: &ComposeRequest,
    expanded: &ExpandedTemplate,
    resolved_path: &Path,
    state: &ValidationState,
) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    let mut warnings = Vec::new();
    let mut errors = Vec::new();
    let root_frontmatter = expanded.root_passes(&[resolved_path]).first();
    let declared_mode =
        root_frontmatter.and_then(crate::frontmatter::Frontmatter::json_escape_mode);
    let mode_is_declared = request.policy.json_escape_mode.is_some() || declared_mode.is_some();

    if !is_json_template_path(resolved_path) {
        if mode_is_declared {
            errors.push(at(
                DiagnosticSeverity::Error,
                crate::codes::ERR_JSON_ESCAPE_MODE_NON_JSON,
                crate::codes::ERR_JSON_ESCAPE_MODE_NON_JSON.message(),
                resolved_path,
            ));
        }
        return (warnings, errors);
    }

    let effective_mode =
        expanded.effective_json_escape_mode(request.policy.json_escape_mode, &[resolved_path]);
    errors.extend(json_mode_include_conflict_diagnostics(
        expanded,
        resolved_path,
        effective_mode,
    ));

    let legacy_mode = matches!(effective_mode, crate::JsonEscapeMode::Legacy);
    if legacy_mode {
        warnings.push(at(
            DiagnosticSeverity::Warning,
            crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE,
            crate::codes::WARN_JSON_LEGACY_ESCAPE_MODE.message(),
            resolved_path,
        ));
        for placeholder in crate::template_scanner::quoted_placeholders(&expanded.text) {
            let Ok(name) = VariableName::new(placeholder.expression) else {
                continue;
            };
            if state
                .context
                .get(&name)
                .is_some_and(|value| !value.is_string())
            {
                errors.push(at(
                    DiagnosticSeverity::Error,
                    crate::codes::ERR_JSON_LEGACY_NON_STRING,
                    crate::codes::err_json_legacy_non_string(&name).message(),
                    resolved_path,
                ));
            }
        }
    }

    (warnings, errors)
}

fn json_mode_include_conflict_diagnostics(
    expanded: &ExpandedTemplate,
    resolved_path: &Path,
    root_mode: crate::JsonEscapeMode,
) -> Vec<Diagnostic> {
    expanded
        .frontmatters
        .iter()
        .filter_map(|(path, frontmatters)| {
            if path == resolved_path {
                return None;
            }
            let included_mode = frontmatters
                .iter()
                .find_map(crate::frontmatter::Frontmatter::json_escape_mode)?;
            if included_mode == root_mode {
                return None;
            }

            let include_chain = expanded
                .include_chains
                .get(path)
                .cloned()
                .unwrap_or_default();
            Some(
                Diagnostic::new(
                    DiagnosticSeverity::Error,
                    crate::codes::ERR_JSON_MODE_INCLUDE_CONFLICT,
                    crate::codes::err_json_mode_include_conflict(
                        resolved_path.display(),
                        serde_json::json!(root_mode),
                        path.display(),
                        serde_json::json!(included_mode),
                    )
                    .message(),
                )
                .with_path(resolved_path.to_path_buf())
                .with_include_chain(include_chain),
            )
        })
        .collect()
}

fn policy_target<'a>(
    policy: UnknownVariablePolicy,
    warnings: &'a mut Vec<Diagnostic>,
    errors: &'a mut Vec<Diagnostic>,
) -> Option<(DiagnosticSeverity, &'a mut Vec<Diagnostic>)> {
    match policy {
        UnknownVariablePolicy::Error => Some((DiagnosticSeverity::Error, errors)),
        UnknownVariablePolicy::Warn => Some((DiagnosticSeverity::Warning, warnings)),
        UnknownVariablePolicy::Ignore => None,
    }
}

fn push_unbound_variable_diagnostics(
    request: &ComposeRequest,
    state: &ValidationState,
    resolved_path: &Path,
    locator: &Locator<'_>,
    warnings: &mut Vec<Diagnostic>,
    errors: &mut Vec<Diagnostic>,
) {
    let policy = request
        .policy
        .unbound_variable_policy
        .unwrap_or(request.policy.unknown_variable_policy);
    let Some((severity, target)) = policy_target(policy, warnings, errors) else {
        return;
    };

    for variable in &state.referenced_variables {
        if super::BUILTIN_VARIABLE_NAMES.contains(&variable.as_str())
            || super::required_paths::is_bound_path(&state.context, variable)
        {
            continue;
        }

        let diagnostic = at(
            severity,
            crate::codes::ERR_VAL_UNBOUND_VARIABLE,
            format!("unbound variable: {variable}"),
            resolved_path,
        );

        target.push(locator.place(diagnostic, variable));
    }
}

fn push_extra_input_diagnostics(
    request: &ComposeRequest,
    state: &ValidationState,
    resolved_path: &Path,
    warnings: &mut Vec<Diagnostic>,
    errors: &mut Vec<Diagnostic>,
) {
    let Some((severity, target)) =
        policy_target(request.policy.unknown_variable_policy, warnings, errors)
    else {
        return;
    };
    let declared_or_referenced = top_level_boundary_names(
        state
            .declared_variables
            .union(&state.referenced_variables)
            .cloned()
            .collect::<BTreeSet<_>>(),
    );
    let provided_variables = top_level_boundary_names(
        request
            .vars_input
            .keys()
            .chain(request.vars_env.keys())
            .cloned()
            .collect::<BTreeSet<_>>(),
    );

    for variable in provided_variables.difference(&declared_or_referenced) {
        let diagnostic = at(
            severity,
            crate::codes::ERR_VAL_EXTRA_INPUT,
            crate::codes::err_val_extra_input(variable).message(),
            resolved_path,
        );

        target.push(diagnostic);
    }
}

pub(super) fn missing_frontmatter_warnings_for_path(
    resolved_path: &Path,
    expanded: &ExpandedTemplate,
) -> Vec<Diagnostic> {
    // Match the frontmatter root's discovery syntax. For schema-less roots,
    // preserve the legacy warning heuristic even when strict mode is enabled.
    let mode = super::state::discovery_scan_mode(expanded, false);
    expanded
        .frontmatters
        .iter()
        .filter_map(|(path, frontmatters)| {
            if !frontmatters.is_empty() || !file_references_variables(path, expanded, mode) {
                return None;
            }
            let subject = if path == resolved_path {
                "root template"
            } else {
                "included file"
            };
            let message = crate::codes::err_val_missing_frontmatter(
                subject,
                crate::path_utils::shell_arg(path),
            )
            .message()
            .to_owned();
            Some(at(
                DiagnosticSeverity::Warning,
                crate::codes::ERR_VAL_MISSING_FRONTMATTER,
                message,
                path,
            ))
        })
        .collect()
}

/// Where a variable's token sits in the expanded text, resolved to its file, line and column.
struct Locator<'a> {
    state: &'a ValidationState,
    expanded: &'a ExpandedTemplate,
    origins: &'a crate::include::SourceOrigins,
    /// Byte offset of each line start in the expanded text, computed once.
    line_starts: Vec<usize>,
}

impl<'a> Locator<'a> {
    fn new(
        state: &'a ValidationState,
        expanded: &'a ExpandedTemplate,
        origins: &'a crate::include::SourceOrigins,
    ) -> Self {
        let line_starts = std::iter::once(0)
            .chain(expanded.text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        Self {
            state,
            expanded,
            origins,
            line_starts,
        }
    }

    /// Puts the diagnostic where the token is: its file, line, column and include chain.
    fn place(&self, diagnostic: Diagnostic, variable: &crate::VariableName) -> Diagnostic {
        let located = self
            .state
            .reference_offsets
            .get(variable)
            .and_then(|offset| {
                let line = self.line_starts.partition_point(|start| start <= offset);
                let start = self.line_starts[line - 1];
                let column = self.expanded.text[start..*offset].chars().count() + 1;
                self.origins.location(line, Some(column))
            });
        match located {
            Some((source, column)) => diagnostic
                .with_path(source.path)
                .with_location(source.line, column.unwrap_or(1))
                .with_include_chain(source.include_chain),
            None => diagnostic,
        }
    }
}

fn file_references_variables(path: &Path, expanded: &ExpandedTemplate, mode: ScanMode) -> bool {
    let Some(raw) = expanded.source_texts.get(path) else {
        return false;
    };
    let Ok(parsed) = parse_template_document(raw) else {
        return false;
    };
    !discover_tokens_for(parsed.body(), 2, mode).is_empty()
}

fn frontmatter_diagnostics(expanded: &ExpandedTemplate) -> Vec<Diagnostic> {
    expanded
        .frontmatters
        .iter()
        .flat_map(|(path, frontmatters)| {
            frontmatters
                .iter()
                .flat_map(|frontmatter| frontmatter.diagnostics().iter())
                .cloned()
                .map(|diagnostic| {
                    if diagnostic.path.is_some() {
                        diagnostic
                    } else {
                        diagnostic.with_path(path.clone())
                    }
                })
        })
        .collect()
}

fn default_usage_diagnostics(state: &ValidationState) -> Vec<Diagnostic> {
    state
        .variable_sources
        .iter()
        .filter_map(|(variable, source)| {
            let carries_origin = match source {
                VariableSource::FrontmatterDefault | VariableSource::IncludedDefault => true,
                VariableSource::TemplateInputDefault => false,
                _ => return None,
            };
            let used_by_reference = default_used_by_reference(state, variable);
            let used_by_required = state
                .required_origins
                .keys()
                .any(|required| default_satisfies_path(variable, required));
            if !used_by_reference && !used_by_required {
                return None;
            }

            let value = state.context.get(variable)?;
            let value_json =
                serde_json::to_string(value).unwrap_or_else(|_| "<unprintable>".to_owned());
            let diagnostic = Diagnostic::new(
                DiagnosticSeverity::Info,
                crate::codes::INFO_VAL_DEFAULT_USED,
                crate::codes::info_val_default_used(variable, &value_json).message(),
            );

            Some(if carries_origin {
                if let Some(path) = state.default_origins.get(variable).and_then(Clone::clone) {
                    diagnostic.with_path(path)
                } else {
                    diagnostic
                }
            } else {
                diagnostic
            })
        })
        .collect()
}

fn undeclared_referenced_variables(state: &ValidationState) -> Vec<VariableName> {
    let Some(referenced_variables_by_pass) = per_pass_referenced_variables(state) else {
        return state
            .referenced_variables
            .difference(&state.declared_variables)
            .cloned()
            .collect();
    };

    referenced_variables_by_pass
        .iter()
        .flat_map(|(pass_number, variables)| {
            let declared = state
                .declared_variables_by_pass
                .get(pass_number)
                .unwrap_or(&state.declared_variables);
            variables.difference(declared).cloned()
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn default_used_by_reference(state: &ValidationState, variable: &VariableName) -> bool {
    let Some(referenced_variables_by_pass) = per_pass_referenced_variables(state) else {
        return state
            .referenced_variables
            .iter()
            .any(|referenced| default_satisfies_path(variable, referenced));
    };

    if let Some(pass_numbers) = state.default_pass_numbers.get(variable) {
        return pass_numbers.iter().any(|pass_number| {
            referenced_variables_by_pass
                .get(pass_number)
                .into_iter()
                .flatten()
                .any(|referenced| default_satisfies_path(variable, referenced))
        });
    }

    referenced_variables_by_pass
        .values()
        .flatten()
        .any(|referenced| default_satisfies_path(variable, referenced))
}

fn default_satisfies_path(default_variable: &VariableName, referenced: &VariableName) -> bool {
    referenced == default_variable
        || referenced
            .as_str()
            .strip_prefix(default_variable.as_str())
            .is_some_and(|suffix| suffix.starts_with('.'))
}

fn per_pass_referenced_variables(
    state: &ValidationState,
) -> Option<&BTreeMap<usize, BTreeSet<VariableName>>> {
    (!state.referenced_variables_by_pass.is_empty()).then_some(&state.referenced_variables_by_pass)
}

fn top_level_variable_name(variable: &VariableName) -> VariableName {
    let top_level = variable
        .as_str()
        .split_once('.')
        .map_or(variable.as_str(), |(first, _)| first);
    VariableName::new(top_level).unwrap_or_else(|_| variable.clone())
}

fn top_level_boundary_names(variables: BTreeSet<VariableName>) -> BTreeSet<VariableName> {
    variables
        .into_iter()
        .map(|variable| top_level_variable_name(&variable))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use serde_json::json;

    use crate::fs_fixture::{temp_root, write_file};
    use crate::test_helpers::{
        assert_has_code, file_request, file_request_with_policy, validate_template,
    };
    use crate::types::{ComposePolicy, UnknownVariablePolicy};
    use crate::{DiagnosticSeverity, ExpandedTemplate, OutputFormat, validate};

    use super::missing_frontmatter_warnings_for_path;

    #[test]
    fn quoted_json_scanner_skips_comments_raw_blocks_and_literals() {
        assert_eq!(
            crate::template_scanner::quoted_placeholders(include_str!(
                "../../../../tests/fixtures/json-scanner-parity.j2"
            ))
            .map(|placeholder| placeholder.expression)
            .collect::<Vec<_>>(),
            vec!["value"]
        );
    }

    #[test]
    fn fuzz_001_validation_matches_checked_format_detection_for_json_path_variants() {
        let root = temp_root("diagnostics_json_path_variants");
        for (fixture, file) in [
            ("uppercase-content", "payload.JSON.j2"),
            ("uppercase-template", "payload.json.J2"),
            ("stacked-suffix", "payload.json.j2.j2"),
        ] {
            let fixture_root = root.join(fixture);
            let path = fixture_root.join(file);
            write_file(
                &path,
                "---\njson_escape_mode: auto\nrequired_variables: []\n---\n{\"value\": {{ value }}}\n",
            );
            assert_eq!(
                OutputFormat::from_template_path(&path),
                OutputFormat::Json,
                "checked-render format for {file}"
            );

            let report = validate(&file_request(&fixture_root, file))
                .unwrap_or_else(|error| panic!("validation failed for {file}: {error}"));
            assert!(
                !report.errors.iter().any(|diagnostic| {
                    diagnostic.code == crate::codes::ERR_JSON_ESCAPE_MODE_NON_JSON
                }),
                "JSON path misclassified by validation for {file}: {report:?}"
            );
        }
    }

    #[test]
    fn default_mode_preserves_undeclared_tokens_as_warnings() {
        let root = temp_root("diagnostics_default_undeclared");
        write_file(&root.join("template.md.j2"), "hello {{ name }}\n");

        let report = validate(&file_request(&root, "template.md.j2")).unwrap();

        assert!(report.ok);
        assert!(report.errors.is_empty());
        assert!(
            report
                .warnings
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_VAL_UNDECLARED_TOKEN })
        );
    }

    #[test]
    fn unknown_variable_policy_error_and_warn_pairs_preserve_outcomes() {
        for (label, template, policy, expect_ok) in [
            (
                "error",
                "Task: {{ bound }}\nMissing: {{ missing }}\n",
                UnknownVariablePolicy::Error,
                false,
            ),
            (
                "warn",
                "Missing: {{ missing }}\n",
                UnknownVariablePolicy::Warn,
                true,
            ),
        ] {
            let root = temp_root(&format!("diagnostics_unbound_{label}"));
            write_file(&root.join("template.md.j2"), template);
            let mut request = file_request_with_policy(
                &root,
                "template.md.j2",
                ComposePolicy {
                    unknown_variable_policy: policy,
                    ..ComposePolicy::default()
                },
            );
            if label == "error" {
                request
                    .vars_input
                    .insert(crate::VariableName::new("bound").unwrap(), json!("hello"));
            }

            let report = validate(&request).unwrap();
            assert_eq!(report.ok, expect_ok, "{label}: {report:?}");
            if expect_ok {
                assert!(
                    report
                        .warnings
                        .iter()
                        .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_UNBOUND_VARIABLE),
                    "{label}: {report:?}"
                );
            } else {
                assert_eq!(
                    report
                        .errors
                        .iter()
                        .filter(
                            |diagnostic| diagnostic.code == crate::codes::ERR_VAL_UNBOUND_VARIABLE
                        )
                        .count(),
                    1,
                    "{label}: {report:?}"
                );
            }
        }
    }

    #[test]
    fn explicit_unbound_policy_is_independent_of_extra_input_policy() {
        let root = temp_root("diagnostics_unbound_policy_independent");
        write_file(&root.join("template.md.j2"), "Missing: {{ missing }}\n");
        let cases = [
            (
                "error ignores extra-input policy",
                ComposePolicy {
                    unknown_variable_policy: UnknownVariablePolicy::Ignore,
                    unbound_variable_policy: Some(UnknownVariablePolicy::Error),
                    ..ComposePolicy::default()
                },
                true,
                true,
            ),
            (
                "ignore overrides unknown-variable error policy",
                ComposePolicy {
                    unknown_variable_policy: UnknownVariablePolicy::Error,
                    unbound_variable_policy: Some(UnknownVariablePolicy::Ignore),
                    ..ComposePolicy::default()
                },
                false,
                false,
            ),
        ];

        for (label, policy, expect_unbound_error, expect_extra_input_error) in cases {
            let mut request = file_request_with_policy(&root, "template.md.j2", policy);
            if expect_extra_input_error {
                request
                    .vars_input
                    .insert(crate::VariableName::new("extra").unwrap(), json!("value"));
            }
            let report = validate(&request).unwrap();
            let has_unbound_error = report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_UNBOUND_VARIABLE);
            let has_extra_input_error = report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_EXTRA_INPUT);
            assert_eq!(
                has_unbound_error, expect_unbound_error,
                "{label}: {report:?}"
            );
            assert!(
                !has_extra_input_error,
                "extra-input policy changed unbound diagnostics in {label}: {report:?}"
            );
        }
    }

    #[test]
    fn bound_defaults_and_locals_are_not_reported_as_unbound() {
        let root = temp_root("diagnostics_bound_scopes");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  fallback: default\nrequired_variables:\n  - items\n---\n{% for item in items %}{{ item.name }}{% endfor %}{% set local = fallback %}{{ local }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unbound_variable_policy: Some(UnknownVariablePolicy::Error),
                ..ComposePolicy::default()
            },
        );
        request.vars_input.insert(
            crate::VariableName::new("items").unwrap(),
            json!([{ "name": "one" }]),
        );

        let report = validate(&request).unwrap();

        assert!(report.ok, "bound values were reported missing: {report:?}");
        assert!(
            !report
                .warnings
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_UNBOUND_VARIABLE)
        );
    }

    #[test]
    fn unbound_and_undeclared_axes_are_reported_independently() {
        let root = temp_root("diagnostics_unbound_vs_undeclared");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - declared_missing\n---\n{{ declared_missing }} {{ supplied_undeclared }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                strict_undeclared_variables: true,
                unbound_variable_policy: Some(UnknownVariablePolicy::Error),
                ..ComposePolicy::default()
            },
        );
        request.vars_input.insert(
            crate::VariableName::new("supplied_undeclared").unwrap(),
            json!("present"),
        );

        let report = validate(&request).unwrap();

        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_VAL_UNBOUND_VARIABLE })
        );
        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_VAL_UNDECLARED_TOKEN })
        );
    }

    #[test]
    fn strict_mode_fails_on_undeclared_tokens() {
        let root = temp_root("diagnostics_strict_undeclared");
        write_file(&root.join("template.md.j2"), "hello {{ name }}\n");

        let report = validate(&file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                strict_undeclared_variables: true,
                ..ComposePolicy::default()
            },
        ))
        .unwrap();

        assert!(!report.ok);
        assert_eq!(
            report.errors[0].code,
            crate::codes::ERR_VAL_UNDECLARED_TOKEN
        );
    }

    #[test]
    fn missing_root_frontmatter_emits_fixup_warning() {
        let report = validate_template(
            "hello {{ name }}\n",
            ComposePolicy::default(),
            BTreeMap::new(),
        );

        assert_has_code(&report.warnings, crate::codes::ERR_VAL_MISSING_FRONTMATTER);
    }

    #[test]
    fn missing_frontmatter_in_diamond_include_is_reported_once_per_file() {
        let root = temp_root("diagnostics_missing_frontmatter_diamond");
        let leaf_path = root.join("leaf.md.j2");
        write_file(
            &root.join("template.md.j2"),
            "---\n---\n@<parent-a.md.j2>\n@<parent-b.md.j2>\n",
        );
        write_file(&root.join("parent-a.md.j2"), "---\n---\n@<leaf.md.j2>\n");
        write_file(&root.join("parent-b.md.j2"), "---\n---\n@<leaf.md.j2>\n");
        write_file(&leaf_path, "hello {{ name }}\n");
        let leaf = leaf_path.canonicalize().unwrap();

        let request = file_request(&root, "template.md.j2");
        let resolved = crate::resolve_template_path(&request).unwrap();
        let expanded =
            crate::expand_includes(&resolved.resolved_path, &request.root, &request.policy)
                .unwrap();

        assert_eq!(
            expanded
                .resolved_files
                .iter()
                .filter(|path| *path == &leaf)
                .count(),
            1
        );
        assert!(expanded.source_texts.contains_key(&leaf));

        let report = validate(&request).unwrap();
        assert_eq!(
            report
                .warnings
                .iter()
                .filter(|diagnostic| {
                    diagnostic.code == crate::codes::ERR_VAL_MISSING_FRONTMATTER
                        && diagnostic
                            .path
                            .as_ref()
                            .is_some_and(|path| path.ends_with("leaf.md.j2"))
                })
                .count(),
            1,
            "diamond include emitted duplicate missing-frontmatter diagnostics: {report:?}"
        );
    }

    #[test]
    fn missing_frontmatter_in_single_include_is_reported_once() {
        let root = temp_root("diagnostics_missing_frontmatter_single");
        write_file(&root.join("template.md.j2"), "---\n---\n@<leaf.md.j2>\n");
        write_file(&root.join("leaf.md.j2"), "hello {{ name }}\n");

        let report = validate(&file_request(&root, "template.md.j2")).unwrap();

        assert_eq!(
            report
                .warnings
                .iter()
                .filter(|diagnostic| {
                    diagnostic.code == crate::codes::ERR_VAL_MISSING_FRONTMATTER
                        && diagnostic
                            .path
                            .as_ref()
                            .is_some_and(|path| path.ends_with("leaf.md.j2"))
                })
                .count(),
            1,
            "single include emitted an unexpected missing-frontmatter count: {report:?}"
        );
    }

    #[test]
    fn missing_included_frontmatter_emits_fixup_warning_for_include() {
        let root = temp_root("diagnostics_missing_included_frontmatter");
        let root_template = root.join("template.md.j2");
        write_file(&root_template, "---\nrequired_variables:\n  - name\n---\n");
        write_file(
            &root.join("partials").join("body.md.j2"),
            "hello {{ name }}\n",
        );

        let warnings = missing_frontmatter_warnings_for_path(
            &root_template,
            &ExpandedTemplate {
                text: "hello {{ name }}\n".to_owned(),
                resolved_files: vec![
                    root.join("template.md.j2"),
                    root.join("partials").join("body.md.j2"),
                ],
                frontmatters: vec![
                    (
                        root.join("template.md.j2"),
                        vec![crate::Frontmatter::empty()],
                    ),
                    (root.join("partials").join("body.md.j2"), Vec::new()),
                ],
                include_chains: BTreeMap::default(),
                source_texts: [(
                    root.join("partials").join("body.md.j2"),
                    "hello {{ name }}\n".to_owned(),
                )]
                .into_iter()
                .collect(),
                composition_fingerprint: None,
            },
        );

        assert!(warnings.iter().any(|diagnostic| {
            diagnostic.code == crate::codes::ERR_VAL_MISSING_FRONTMATTER
                && diagnostic
                    .path
                    .as_ref()
                    .is_some_and(|path| path.ends_with(Path::new("partials").join("body.md.j2")))
        }));
    }

    #[test]
    fn missing_included_frontmatter_uses_cached_source_after_disk_mutation() {
        let root = temp_root("diagnostics_cached_source_text");
        let root_template = root.join("template.md.j2");
        let included = root.join("partials/body.md.j2");
        write_file(
            &root_template,
            "---\nname: template\n---\n@<partials/body.md.j2>\n",
        );
        write_file(&included, "hello {{ name }}\n");

        let request = file_request(&root, "template.md.j2");
        let resolved = crate::resolve_template_path(&request).unwrap();
        let expanded =
            crate::expand_includes(&resolved.resolved_path, &request.root, &request.policy)
                .unwrap();

        write_file(&included, "plain text after expansion\n");

        let warnings = missing_frontmatter_warnings_for_path(&resolved.resolved_path, &expanded);

        assert!(warnings.iter().any(|diagnostic| {
            diagnostic.code == crate::codes::ERR_VAL_MISSING_FRONTMATTER
                && diagnostic
                    .path
                    .as_ref()
                    .is_some_and(|path| path.ends_with(Path::new("partials").join("body.md.j2")))
        }));
    }

    #[test]
    fn extra_input_policy_can_error() {
        let root = temp_root("diagnostics_extra_input");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - name\n---\nhello {{ name }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unknown_variable_policy: UnknownVariablePolicy::Error,
                ..ComposePolicy::default()
            },
        );
        request
            .vars_input
            .insert(crate::VariableName::new("name").unwrap(), json!("world"));
        request
            .vars_input
            .insert(crate::VariableName::new("extra").unwrap(), json!("value"));

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_EXTRA_INPUT)
        );
    }

    #[test]
    fn extra_input_policy_can_warn() {
        let root = temp_root("diagnostics_extra_input_warn");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - name\n---\nhello {{ name }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unknown_variable_policy: UnknownVariablePolicy::Warn,
                ..ComposePolicy::default()
            },
        );
        request
            .vars_input
            .insert(crate::VariableName::new("name").unwrap(), json!("world"));
        request
            .vars_input
            .insert(crate::VariableName::new("extra").unwrap(), json!("value"));

        let report = validate(&request).unwrap();
        assert!(report.ok);
        assert!(report.warnings.iter().any(|diagnostic| {
            diagnostic.code == crate::codes::ERR_VAL_EXTRA_INPUT
                && diagnostic.severity == DiagnosticSeverity::Warning
        }));
        assert!(report.errors.is_empty());
    }

    #[test]
    fn input_defaults_alias_marks_optional_variable_as_known() {
        let root = temp_root("diagnostics_input_defaults_known");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - task_id\ninput_defaults:\n  assignee: teammate\n---\nhello {{ task_id }} {{ assignee }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unknown_variable_policy: UnknownVariablePolicy::Error,
                ..ComposePolicy::default()
            },
        );
        request
            .vars_input
            .insert(crate::VariableName::new("task_id").unwrap(), json!("SC-1"));
        request.vars_input.insert(
            crate::VariableName::new("assignee").unwrap(),
            json!("architect"),
        );

        let report = validate(&request).unwrap();
        assert!(report.ok, "{report:?}");
        assert!(
            !report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_EXTRA_INPUT)
        );
    }

    #[test]
    fn input_defaults_only_var_uses_default_when_absent_emits_info_diagnostic() {
        let root = temp_root("diagnostics_input_defaults_only_default");
        write_file(
            &root.join("template.md.j2"),
            "---\ninput_defaults:\n  assignee: teammate\n---\nhello {{ assignee }}\n",
        );

        let report = validate(&file_request(&root, "template.md.j2")).unwrap();

        assert!(report.ok, "{report:?}");
        assert!(report.errors.is_empty());
        assert!(
            report
                .warnings
                .iter()
                .any(|diagnostic| diagnostic.severity == DiagnosticSeverity::Info
                    && diagnostic.code == crate::codes::INFO_VAL_DEFAULT_USED)
        );
    }

    #[test]
    fn extra_nested_fields_are_ignored_by_top_level_extra_input_policy() {
        let root = temp_root("diagnostics_extra_nested_fields");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - pr.number\n---\nhello {{ pr.number }}\n",
        );

        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unknown_variable_policy: UnknownVariablePolicy::Error,
                ..ComposePolicy::default()
            },
        );
        request.vars_input.insert(
            crate::VariableName::new("pr").unwrap(),
            json!({"number": 43, "url": "https://example.test/pr/43", "status": "open"}),
        );

        let report = validate(&request).unwrap();
        assert!(report.ok, "{report:?}");
        assert!(
            !report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_EXTRA_INPUT)
        );
    }

    #[test]
    fn empty_template_body_emits_empty_code() {
        let root = temp_root("diagnostics_empty_body");
        write_file(&root.join("template.md.j2"), "   \n");

        let report = validate(&file_request(&root, "template.md.j2")).unwrap();

        assert!(!report.ok);
        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_EMPTY)
        );
    }

    #[test]
    fn public_validate_preserves_default_before_undeclared_diagnostics() {
        let root = temp_root("diagnostics_default_order");
        write_file(
            &root.join("template.md.j2"),
            "---\ndefaults:\n  known: fallback\n---\n{{ known }} {{ missing }}\n",
        );

        let report = validate(&file_request(&root, "template.md.j2")).unwrap();

        assert_eq!(report.warnings[0].code, crate::codes::INFO_VAL_DEFAULT_USED);
        assert_eq!(
            report.warnings[1].code,
            crate::codes::ERR_VAL_UNDECLARED_TOKEN
        );
    }

    #[test]
    fn public_validate_preserves_extra_input_policy_after_undeclared_diagnostics() {
        let root = temp_root("diagnostics_extra_order");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables: []\n---\nhello {{ missing }}\n",
        );
        let mut request = file_request_with_policy(
            &root,
            "template.md.j2",
            ComposePolicy {
                unknown_variable_policy: UnknownVariablePolicy::Warn,
                ..ComposePolicy::default()
            },
        );
        request
            .vars_input
            .insert(crate::VariableName::new("extra").unwrap(), json!("value"));

        let report = validate(&request).unwrap();
        assert_eq!(
            report.warnings[0].code,
            crate::codes::ERR_VAL_UNDECLARED_TOKEN
        );
        assert_eq!(report.warnings[1].code, crate::codes::ERR_VAL_EXTRA_INPUT);
    }
}
