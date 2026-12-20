//! Frontmatter section normalization, diagnostics, and pass validation.

use crate::messages::{
    DUPLICATE_EXPLICIT_PASS, INVALID_FRONTMATTER_VARIABLE, INVALID_FRONTMATTER_VARIABLE_2,
};
use std::collections::{BTreeMap, BTreeSet};

use crate::details::ErrorExt;
use crate::diagnostics::{Diagnostic, DiagnosticSeverity};
use crate::error::{ComposeError, RecoveryHint, RecoveryHintKind};
use crate::types::{InputValue, MetadataValue, VariableName, input_value_from_yaml};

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
    let declared_variables = raw_variables
        .keys()
        .filter_map(|name| VariableName::new(name).ok())
        .collect();

    let mut required_variables =
        Vec::with_capacity(raw_required_variables.len() + raw_variables.len());
    let mut seen = BTreeSet::new();
    let mut add_required_variable = |variable: String, section_name: &str| {
        let variable = parse_variable_name(&variable, section_name)?;
        if !seen.insert(variable.clone()) {
            return Err(
                crate::codes::err_val_duplicate(&variable).with_recovery_hint(RecoveryHint::new(
                    RecoveryHintKind::ReviewConfiguration {
                        key: "required_variables".to_owned(),
                    },
                )),
            );
        }
        required_variables.push(variable);
        Ok::<(), ComposeError>(())
    };

    for variable in raw_required_variables {
        add_required_variable(variable, "required_variables")?;
    }
    for (variable, declaration) in raw_variables {
        if declaration.required {
            add_required_variable(variable, "variables")?;
        }
    }

    let (defaults, diagnostics) = normalize_defaults(raw_defaults, raw_input_defaults)?;

    let metadata = raw_metadata
        .into_iter()
        .map(|(key, value)| (key, MetadataValue::new(value)))
        .collect();

    Ok(Frontmatter {
        pass_number: crate::types::normalize_pass_number(pass.unwrap_or_default()),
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

fn parse_variable_name(name: &str, section: &str) -> Result<VariableName, ComposeError> {
    VariableName::new(name).map_err(|error| {
        crate::codes::err_config_parse(sc_error::fill(INVALID_FRONTMATTER_VARIABLE, &[&error]))
            .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                key: section.to_owned(),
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
            crate::codes::WARN_VAL_CONFLICTING_DEFAULT_SECTIONS,
            crate::codes::warn_val_conflicting_default_sections().message(),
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
    let variable = VariableName::new(name).map_err(|error| {
        crate::codes::err_config_parse(sc_error::fill(
            INVALID_FRONTMATTER_VARIABLE_2,
            &[&section_name, &error],
        ))
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: section_name.to_owned(),
        }))
    })?;
    let input_value = input_value_from_yaml(value).map_err(|error| {
        let message = error.to_string();
        sc_error::Error::from_code(error.code(), &message).with_message(&message)
    })?;
    Ok((variable, input_value))
}

pub(super) fn validate_explicit_pass_numbers(passes: &[Frontmatter]) -> Result<(), ComposeError> {
    let mut seen_explicit_pass_numbers = BTreeSet::new();
    for frontmatter in passes {
        if frontmatter.has_explicit_pass_number()
            && !seen_explicit_pass_numbers.insert(frontmatter.pass_number())
        {
            return Err(crate::codes::err_config_parse(sc_error::fill(
                DUPLICATE_EXPLICIT_PASS,
                &[&frontmatter.pass_number()],
            ))
            .with_class(crate::codes::VALIDATION));
        }
    }
    Ok(())
}
