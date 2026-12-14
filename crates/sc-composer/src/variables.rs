//! Variable collection with explicit, file, and environment precedence.

use std::collections::BTreeMap;

use crate::{
    BUILTIN_VARIABLE_NAMES, ConfigError, DiagnosticCode, InputValue, RecoveryHint,
    RecoveryHintKind, VariableName,
};

/// Collect variables from supplied inputs without reading process state.
///
/// Inline variables override every file; later files and repeated inline
/// variables override earlier ones. Files override the supplied environment.
/// Environment suffixes are ASCII-lowercased except reserved built-in names.
/// Inline and environment values remain strings.
///
/// # Errors
/// Returns `ERR_CONFIG_PARSE` when an inline or environment-derived variable
/// name is invalid. Variable-file maps must already be decoded and validated.
pub fn collect_variables(
    var_files: impl IntoIterator<Item = BTreeMap<VariableName, InputValue>>,
    variables: &[(String, String)],
    env_prefix: Option<&str>,
    environment: impl IntoIterator<Item = (String, String)>,
) -> Result<BTreeMap<VariableName, InputValue>, ConfigError> {
    let mut values = BTreeMap::new();
    if let Some(prefix) = env_prefix {
        for (key, value) in environment {
            if let Some(suffix) = key.strip_prefix(prefix) {
                let name = if BUILTIN_VARIABLE_NAMES.contains(&suffix) {
                    suffix.to_owned()
                } else {
                    suffix.to_ascii_lowercase()
                };
                let name = VariableName::new(name).map_err(|error| {
                    ConfigError::new(
                        DiagnosticCode::ErrConfigParse,
                        format!("invalid environment-derived variable `{suffix}`: {error}"),
                    )
                })?;
                values.insert(name, InputValue::String(value));
            }
        }
    }
    for file in var_files {
        values.extend(file);
    }
    for (key, value) in variables {
        let name = VariableName::new(key.clone()).map_err(|error| {
            ConfigError::new(
                DiagnosticCode::ErrConfigParse,
                format!("invalid `--var` name `{key}`: {error}"),
            )
            .with_recovery_hint(RecoveryHint::new(
                RecoveryHintKind::ReviewConfiguration {
                    key: "use variable names containing only ASCII letters, digits, ., _, or -"
                        .to_owned(),
                },
            ))
        })?;
        values.insert(name, InputValue::String(value.clone()));
    }
    Ok(values)
}
