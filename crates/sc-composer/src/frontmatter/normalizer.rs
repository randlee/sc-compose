//! Frontmatter section normalization, diagnostics, and pass validation.

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::{Diagnostic, DiagnosticCode, DiagnosticSeverity};
use crate::error::{ComposeError, ConfigError, RecoveryHint, RecoveryHintKind, ValidationError};
use crate::types::{
    InputValue, MetadataValue, VariableName, default_pass_number, input_value_from_yaml,
};

use super::model::{Frontmatter, RawFrontmatter};

pub(super) fn normalize_frontmatter(raw: RawFrontmatter) -> Result<Frontmatter, ComposeError> {
    let RawFrontmatter {
        pass,
        required_variables: raw_required_variables,
        variables: raw_variables,
        defaults: raw_defaults,
        input_defaults: raw_input_defaults,
        metadata: raw_metadata,
        json_escape_mode,
    } = raw;

    let has_variable_schema = raw_required_variables.present
        || raw_variables.present
        || raw_defaults.present
        || raw_input_defaults.present;
    let raw_required_variables = raw_required_variables.value;
    let raw_variables = raw_variables.value;
    let raw_defaults = raw_defaults.value;
    let raw_input_defaults = raw_input_defaults.value;
    let mut declared_variables = BTreeSet::new();

    let mut required_variables =
        Vec::with_capacity(raw_required_variables.len() + raw_variables.len());
    let mut seen = BTreeSet::new();
    let mut add_required_variable = |variable: VariableName| {
        if !seen.insert(variable.clone()) {
            return Err(ValidationError::duplicate_variable(&variable).into());
        }
        required_variables.push(variable);
        Ok::<(), ComposeError>(())
    };

    for variable in raw_required_variables {
        add_required_variable(parse_variable_name(variable, "required_variables")?)?;
    }
    for (name, declaration) in raw_variables {
        let variable = parse_variable_name(name, "variables")?;
        declared_variables.insert(variable.clone());
        if declaration.required {
            add_required_variable(variable)?;
        }
    }

    let (defaults, diagnostics) = normalize_defaults(raw_defaults, raw_input_defaults)?;

    let metadata = raw_metadata
        .into_iter()
        .map(|(key, value)| (key, MetadataValue::new(value)))
        .collect();

    Ok(Frontmatter {
        pass_number: match pass {
            Some(0) | None => default_pass_number(),
            Some(pass_number) => pass_number,
        },
        has_explicit_pass_number: pass.is_some(),
        has_variable_schema,
        declared_variables,
        required_variables,
        defaults,
        metadata,
        json_escape_mode,
        diagnostics,
    })
}

fn parse_variable_name(
    name: impl Into<String>,
    section_name: &str,
) -> Result<VariableName, ConfigError> {
    VariableName::new(name).map_err(|error| {
        let qualifier = match section_name {
            "variables" | "required_variables" => String::new(),
            _ => format!("{section_name} "),
        };
        ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            format!("invalid frontmatter {qualifier}variable name: {error}"),
        )
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: section_name.to_owned(),
        }))
    })
}

fn normalize_defaults(
    raw_defaults: BTreeMap<String, serde_yaml::Value>,
    raw_input_defaults: BTreeMap<String, serde_yaml::Value>,
) -> Result<(BTreeMap<VariableName, InputValue>, Vec<Diagnostic>), ComposeError> {
    let mut diagnostics = Vec::new();
    let mut defaults = BTreeMap::new();
    for (name, value) in raw_defaults {
        let (variable, input_value) = parse_default_entry("default", name, value)?;
        defaults.insert(variable, input_value);
    }
    if !defaults.is_empty() && !raw_input_defaults.is_empty() {
        diagnostics.push(Diagnostic::new(
            DiagnosticSeverity::Warning,
            DiagnosticCode::WarnValConflictingDefaultSections,
            "frontmatter contains both `defaults` and `input_defaults`; `input_defaults` overrides overlapping keys",
        ));
    }
    for (name, value) in raw_input_defaults {
        let (variable, input_value) = parse_default_entry("input_defaults", name, value)?;
        defaults.insert(variable, input_value);
    }
    Ok((defaults, diagnostics))
}

fn parse_default_entry(
    section_name: &str,
    name: String,
    value: serde_yaml::Value,
) -> Result<(VariableName, InputValue), ComposeError> {
    let variable = parse_variable_name(name, section_name)?;
    let input_value = input_value_from_yaml(value)
        .map_err(|error| ValidationError::invalid_input_value(error.code(), error.to_string()))?;
    Ok((variable, input_value))
}

pub(super) fn validate_explicit_pass_numbers(passes: &[Frontmatter]) -> Result<(), ComposeError> {
    let mut seen_explicit_pass_numbers = BTreeSet::new();
    for frontmatter in passes {
        if frontmatter.has_explicit_pass_number()
            && !seen_explicit_pass_numbers.insert(frontmatter.pass_number())
        {
            return Err(ValidationError::invalid_input_value(
                DiagnosticCode::ErrConfigParse,
                format!(
                    "duplicate explicit pass number in stacked frontmatter: {}",
                    frontmatter.pass_number()
                ),
            )
            .into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod name_validation_tests {
    use crate::{ComposeError, DiagnosticCode, RecoveryHintKind, parse_template_document};

    #[test]
    fn invalid_names_are_rejected_with_section_hints_even_when_optional() {
        for (header, section, message) in [
            (
                "variables: {'bad name': {required: false}}",
                "variables",
                "invalid frontmatter variable name:",
            ),
            (
                "variables: {'bad name': {required: true}}",
                "variables",
                "invalid frontmatter variable name:",
            ),
            (
                "required_variables: ['bad name']",
                "required_variables",
                "invalid frontmatter variable name:",
            ),
            (
                "defaults: {'bad name': value}",
                "default",
                "invalid frontmatter default variable name:",
            ),
            (
                "input_defaults: {'bad name': value}",
                "input_defaults",
                "invalid frontmatter input_defaults variable name:",
            ),
        ] {
            let source = format!("---\n{header}\n---\nbody");
            let error = parse_template_document(&source).unwrap_err();
            let ComposeError::Config(error) = error else {
                panic!("expected typed config error: {error}");
            };
            assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
            assert!(error.message().starts_with(message), "{error}");
            assert_eq!(
                error.recovery_hints()[0].kind,
                RecoveryHintKind::ReviewConfiguration {
                    key: section.to_owned()
                }
            );
        }
    }
}
