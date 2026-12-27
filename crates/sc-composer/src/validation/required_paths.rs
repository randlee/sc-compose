use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::codes;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::discovery::has_bare_for_loop_over;
use crate::types::{InputValue, VariableName};

use super::ValidationState;

#[derive(Debug, PartialEq, Eq)]
enum RequiredPathStatus {
    Satisfied,
    MissingTopLevel,
    MissingNested { missing_path: String },
    ShapeMismatch { at_path: String },
}

pub(super) fn required_path_diagnostics(state: &ValidationState) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    for (variable, origin) in &state.required_origins {
        let source = state.source_texts.get(origin).map(String::as_str);
        let include_chain = state
            .required_include_chains
            .get(variable)
            .cloned()
            .unwrap_or_default();
        let status = validate_required_path(&state.context, variable);
        let array_mismatch = (matches!(&status, RequiredPathStatus::Satisfied)
            && !variable.as_str().contains('.')
            && !has_dotted_required_sibling(state, variable))
        .then_some(state.context.get(variable))
        .flatten()
        .filter(|value| {
            !value.is_array()
                && source.is_some_and(|source| has_bare_for_loop_over(source, variable.as_str()))
        });

        let diagnostic = match status {
            RequiredPathStatus::Satisfied => None,
            RequiredPathStatus::MissingTopLevel => Some((
                codes::ERR_VAL_MISSING_REQUIRED,
                codes::err_val_missing_required(variable)
                    .message()
                    .into_owned(),
            )),
            RequiredPathStatus::MissingNested { missing_path } => Some((
                codes::ERR_VAL_MISSING_NESTED_FIELD,
                codes::err_val_missing_nested_field(&missing_path)
                    .message()
                    .into_owned(),
            )),
            RequiredPathStatus::ShapeMismatch { at_path } => Some((
                codes::ERR_VAL_SHAPE_MISMATCH,
                codes::err_val_shape_mismatch(variable, &at_path)
                    .message()
                    .into_owned(),
            )),
        };
        if let Some((code, message)) = diagnostic {
            diagnostics.push(required_path_diagnostic(
                code,
                origin,
                variable,
                message,
                include_chain.clone(),
                source,
            ));
        }

        if let Some(value) = array_mismatch {
            diagnostics.push(required_path_diagnostic(
                codes::ERR_VAL_ARRAY_SHAPE_MISMATCH,
                origin,
                variable,
                codes::err_val_array_shape_mismatch(variable, json_type_name(value))
                    .message()
                    .into_owned(),
                include_chain,
                source,
            ));
        }
    }

    diagnostics
}

fn has_dotted_required_sibling(state: &ValidationState, variable: &VariableName) -> bool {
    let prefix = format!("{}.", variable.as_str());
    state
        .required_origins
        .keys()
        .any(|candidate| candidate.as_str().starts_with(&prefix))
}

fn json_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

fn required_path_diagnostic(
    code: sc_error::Code,
    origin: &Path,
    variable: &VariableName,
    message: String,
    include_chain: Vec<PathBuf>,
    source: Option<&str>,
) -> Diagnostic {
    let diagnostic = Diagnostic::new(DiagnosticSeverity::Error, code, message)
        .with_path(origin.to_path_buf())
        .with_include_chain(include_chain);
    match source.and_then(|source| crate::frontmatter::required_variable_location(source, variable))
    {
        Some((line, column)) => diagnostic.with_location(line, column),
        None => diagnostic,
    }
}

fn validate_required_path(
    context: &BTreeMap<VariableName, InputValue>,
    variable: &VariableName,
) -> RequiredPathStatus {
    let path = variable.as_str();
    let mut segments = path.split('.');
    let first = segments.next().unwrap_or(path);
    let Ok(top_level) = VariableName::new(first) else {
        return RequiredPathStatus::MissingTopLevel;
    };
    let Some(current) = context.get(&top_level) else {
        return RequiredPathStatus::MissingTopLevel;
    };
    let remaining_segments = segments.collect::<Vec<_>>();
    validate_required_value(current, &remaining_segments, first)
}

pub(super) fn is_bound_path(
    context: &BTreeMap<VariableName, InputValue>,
    variable: &VariableName,
) -> bool {
    matches!(
        validate_required_path(context, variable),
        RequiredPathStatus::Satisfied
    )
}

fn validate_required_value(
    current: &serde_json::Value,
    segments: &[&str],
    traversed: &str,
) -> RequiredPathStatus {
    let Some((segment, rest)) = segments.split_first() else {
        return RequiredPathStatus::Satisfied;
    };

    match current {
        serde_json::Value::Object(map) => {
            let Some(next) = map.get(*segment) else {
                return RequiredPathStatus::MissingNested {
                    missing_path: format!("{traversed}.{segment}"),
                };
            };
            let next_path = format!("{traversed}.{segment}");
            validate_required_value(next, rest, &next_path)
        }
        serde_json::Value::Array(values) => {
            for value in values {
                let status = validate_required_value(value, segments, traversed);
                if !matches!(status, RequiredPathStatus::Satisfied) {
                    return status;
                }
            }
            RequiredPathStatus::Satisfied
        }
        _ => RequiredPathStatus::ShapeMismatch {
            at_path: traversed.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::fs_fixture::{temp_root, write_file};
    use crate::test_helpers::{assert_has_code, assert_lacks_code, file_request};
    use crate::{DiagnosticSeverity, validate};

    #[test]
    fn required_path_codes_run_time() {
        let root = temp_root("required-runtime-codes");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables: [name, user.name, other.id]\n---\nhello\n",
        );
        let mut request = file_request(&root, "template.md.j2");
        request
            .vars_input
            .insert(crate::VariableName::new("user").unwrap(), json!({}));
        request.vars_input.insert(
            crate::VariableName::new("other").unwrap(),
            json!("not an object"),
        );
        let report = validate(&request).unwrap();
        assert_has_code(&report.errors, crate::codes::ERR_VAL_MISSING_REQUIRED);
        assert_has_code(&report.errors, crate::codes::ERR_VAL_MISSING_NESTED_FIELD);
        assert_has_code(&report.errors, crate::codes::ERR_VAL_SHAPE_MISMATCH);
    }

    #[test]
    fn required_variable_is_satisfied_by_input_defaults_alias() {
        let root = temp_root("required_input_defaults");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - name\ninput_defaults:\n  name: world\n---\nhello {{ name }}\n",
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
    fn required_variable_path_pr_number_is_satisfied_by_object_input() {
        let root = temp_root("required_object_path");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - pr.number\n---\nhello {{ pr.number }}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("pr").unwrap(),
            json!({"number": 43, "url": "https://example.test/pr/43"}),
        );

        let report = validate(&request).unwrap();
        assert!(report.ok, "{report:?}");
        assert!(report.errors.is_empty());
    }

    #[test]
    fn missing_nested_field_reports_err_val_missing_nested_field() {
        let root = temp_root("missing_nested_field");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - pr.number\n---\nhello {{ pr.number }}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("pr").unwrap(),
            json!({"url": "https://example.test/pr/43"}),
        );

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert_has_code(&report.errors, crate::codes::ERR_VAL_MISSING_NESTED_FIELD);
    }

    #[test]
    fn shape_mismatch_reports_err_val_shape_mismatch() {
        let root = temp_root("shape_mismatch");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - pr.number\n---\nhello {{ pr.number }}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("pr").unwrap(),
            json!("not-an-object"),
        );

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_VAL_SHAPE_MISMATCH })
        );
    }

    #[test]
    fn bare_for_loop_rejects_non_array_required_values() {
        for (label, value) in [
            ("bare_loop_string", json!("ab")),
            ("bare_loop_object", json!({"key": "value"})),
        ] {
            let report = validate_bare_loop_value(label, value);

            assert!(!report.ok, "{label}: {report:?}");
            assert!(
                report.errors.iter().any(|diagnostic| {
                    diagnostic.code == crate::codes::ERR_VAL_ARRAY_SHAPE_MISMATCH
                }),
                "{label}: {report:?}"
            );
        }
    }

    #[test]
    fn bare_for_loop_accepts_array_required_value() {
        let report = validate_bare_loop_value("bare_loop_array", json!(["a", "b"]));

        assert!(report.ok, "{report:?}");
        assert!(report.errors.is_empty());
    }

    #[test]
    fn non_iterated_required_value_does_not_trigger_array_shape_check() {
        let root = temp_root("non_iterated_required_value");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - items\n---\nvalue={{ items }}\n",
        );
        let mut request = file_request(&root, "template.md.j2");
        request
            .vars_input
            .insert(crate::VariableName::new("items").unwrap(), json!("ab"));

        let report = validate(&request).unwrap();

        assert!(report.ok, "{report:?}");
        assert!(report.errors.is_empty());
    }

    #[test]
    fn dotted_required_sibling_keeps_nested_field_diagnostic() {
        let root = temp_root("bare_loop_dotted_sibling");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - items\n  - items.id\n---\n{% for item in items %}{{ item.id }}{% endfor %}\n",
        );
        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("items").unwrap(),
            json!([{"name": "missing-id"}]),
        );

        let report = validate(&request).unwrap();

        assert!(!report.ok);
        assert!(
            report.errors.iter().any(|diagnostic| {
                diagnostic.code == crate::codes::ERR_VAL_MISSING_NESTED_FIELD
            })
        );
        assert_lacks_code(&report.errors, crate::codes::ERR_VAL_ARRAY_SHAPE_MISMATCH);
    }

    #[test]
    fn non_bare_for_iterables_do_not_trigger_array_shape_check() {
        for (label, iterable) in [("filtered", "items | sort"), ("qualified", "items.values")] {
            let root = temp_root(&format!("non_bare_loop_{label}"));
            write_file(
                &root.join("template.md.j2"),
                &format!(
                    "---\nrequired_variables:\n  - items\n---\n{{% for item in {iterable} %}}{{{{ item }}}}{{% endfor %}}\n"
                ),
            );
            let mut request = file_request(&root, "template.md.j2");
            request
                .vars_input
                .insert(crate::VariableName::new("items").unwrap(), json!("ab"));

            let report = validate(&request).unwrap();

            assert!(
                !report
                    .errors
                    .iter()
                    .any(|diagnostic| diagnostic.code == crate::codes::ERR_VAL_ARRAY_SHAPE_MISMATCH),
                "unexpected array-shape diagnostic for {label}: {report:?}"
            );
        }
    }

    #[test]
    fn required_variable_path_array_member_id_is_satisfied_by_array_of_objects() {
        let root = temp_root("required_array_member_path");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - sprints.id\n---\n{% for sprint in sprints %}{{ sprint.id }}{% endfor %}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("sprints").unwrap(),
            json!([{"id": "S1", "stage": "qa"}, {"id": "S2", "stage": "merged"}]),
        );

        let report = validate(&request).unwrap();
        assert!(report.ok, "{report:?}");
        assert!(report.errors.is_empty());
    }

    #[test]
    fn missing_nested_field_in_array_member_reports_err_val_missing_nested_field() {
        let root = temp_root("missing_array_member_field");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - sprints.id\n---\n{% for sprint in sprints %}{{ sprint.id }}{% endfor %}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("sprints").unwrap(),
            json!([{"id": "S1", "stage": "qa"}, {"stage": "merged"}]),
        );

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert!(
            report.errors.iter().any(|diagnostic| {
                diagnostic.code == crate::codes::ERR_VAL_MISSING_NESTED_FIELD
            })
        );
    }

    #[test]
    fn shape_mismatch_in_array_member_reports_err_val_shape_mismatch() {
        let root = temp_root("array_member_shape_mismatch");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - sprints.id\n---\n{% for sprint in sprints %}{{ sprint.id }}{% endfor %}\n",
        );

        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("sprints").unwrap(),
            json!([{"id": "S1", "stage": "qa"}, "bad-member"]),
        );

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert!(
            report
                .errors
                .iter()
                .any(|diagnostic| { diagnostic.code == crate::codes::ERR_VAL_SHAPE_MISMATCH })
        );
    }

    #[test]
    fn public_validate_preserves_nested_array_required_path_diagnostics() {
        let root = temp_root("required_nested_array_regression");
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - groups.members.id\n---\n{{ groups }}\n",
        );
        let mut request = file_request(&root, "template.md.j2");
        request.vars_input.insert(
            crate::VariableName::new("groups").unwrap(),
            json!([{"members": [{"id": "ok"}]}, {"members": [{}]}]),
        );

        let report = validate(&request).unwrap();
        assert!(!report.ok);
        assert_eq!(
            report.errors[0].code,
            crate::codes::ERR_VAL_MISSING_NESTED_FIELD
        );
    }

    fn validate_bare_loop_value(label: &str, value: serde_json::Value) -> crate::ValidationReport {
        let root = temp_root(label);
        write_file(
            &root.join("template.md.j2"),
            "---\nrequired_variables:\n  - items\n---\n{% for item in items %}{{ item }}{% endfor %}\n",
        );
        let mut request = file_request(&root, "template.md.j2");
        request
            .vars_input
            .insert(crate::VariableName::new("items").unwrap(), value);

        validate(&request).unwrap()
    }
}
