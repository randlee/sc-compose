//! Variable collection with explicit, file, and environment precedence.

use std::collections::BTreeMap;
use std::ffi::OsString;

use crate::{
    BUILTIN_VARIABLE_NAMES, ConfigError, DiagnosticCode, InputValue, RecoveryHint,
    RecoveryHintKind, VariableName,
};

/// Parse one `key=value` variable entry, splitting only at the first `=`.
///
/// # Errors
/// Returns `ERR_CONFIG_PARSE` when `entry` does not contain `=`.
pub fn parse_variable_entry(entry: &str) -> Result<(String, String), ConfigError> {
    let (key, value) = entry
        .split_once('=')
        .ok_or_else(|| ConfigError::new(DiagnosticCode::ErrConfigParse, "expected key=value"))?;
    Ok((key.to_owned(), value.to_owned()))
}

/// Convert a supplied process-environment snapshot to Unicode strings.
///
/// This is separate from reading process state so callers can pass a stable
/// snapshot and tests can cover non-Unicode entries deterministically.
///
/// # Errors
/// Returns `ERR_CONFIG_PARSE` when an environment name or value is not Unicode.
pub fn environment_entries(
    entries: impl IntoIterator<Item = (OsString, OsString)>,
) -> Result<Vec<(String, String)>, ConfigError> {
    entries
        .into_iter()
        .map(|(name, value)| {
            let name = name.into_string().map_err(|invalid| {
                ConfigError::new(
                    DiagnosticCode::ErrConfigParse,
                    format!(
                        "environment variable name is not valid Unicode: `{}`",
                        invalid.to_string_lossy()
                    ),
                )
            })?;
            let value = value.into_string().map_err(|invalid| {
                ConfigError::new(
                    DiagnosticCode::ErrConfigParse,
                    format!(
                        "environment variable `{name}` is not valid Unicode: `{}`",
                        invalid.to_string_lossy()
                    ),
                )
            })?;
            Ok((name, value))
        })
        .collect()
}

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

#[cfg(test)]
mod tests {
    use super::parse_variable_entry;
    use crate::DiagnosticCode;

    #[test]
    fn parse_variable_entry_splits_only_at_the_first_separator() {
        assert_eq!(
            parse_variable_entry("key=value=with=separators").unwrap(),
            ("key".to_owned(), "value=with=separators".to_owned())
        );
        assert_eq!(
            parse_variable_entry("missing-separator")
                .unwrap_err()
                .code(),
            DiagnosticCode::ErrConfigParse
        );
    }

    #[cfg(unix)]
    #[test]
    fn environment_entries_reject_non_unicode_values_in_a_controlled_snapshot() {
        use super::environment_entries;
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let entries = [(OsString::from("SC_VALUE"), OsString::from_vec(vec![0xff]))];

        let error = environment_entries(entries).unwrap_err();

        assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
        assert!(error.message().contains("SC_VALUE"));
        assert!(error.message().contains("not valid Unicode"));
    }
}
