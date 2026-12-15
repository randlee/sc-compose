//! Variable collection with explicit, file, and environment precedence.

use crate::messages::{
    ENVIRONMENT_VARIABLE, INVALID_ENVIRONMENT_DERIVED, INVALID_VAR_NAME, IS_NOT_VALID,
};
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

/// Convert a supplied environment snapshot to Unicode strings.
///
/// # Errors
/// Returns `ERR_CONFIG_PARSE` when an environment name or value is not Unicode.
pub fn environment_entries(
    entries: impl IntoIterator<Item = (OsString, OsString)>,
    prefix: &str,
) -> Result<Vec<(String, String)>, ConfigError> {
    entries
        .into_iter()
        .filter(|(name, _)| name.as_encoded_bytes().starts_with(prefix.as_bytes()))
        .map(|(name, value)| {
            let name = decode_environment_value(name, "environment variable name")?;
            let value =
                decode_environment_value(value, &crate::fill(ENVIRONMENT_VARIABLE, &[&name]))?;
            Ok((name, value))
        })
        .collect()
}

fn decode_environment_value(value: OsString, label: &str) -> Result<String, ConfigError> {
    value.into_string().map_err(|invalid| {
        ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            crate::fill(IS_NOT_VALID, &[&label, &invalid.to_string_lossy()]),
        )
    })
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
    environment: impl IntoIterator<Item = (OsString, OsString)>,
) -> Result<BTreeMap<VariableName, InputValue>, ConfigError> {
    let mut values = BTreeMap::new();
    if let Some(prefix) = env_prefix {
        for (key, value) in environment_entries(environment, prefix)? {
            if let Some(suffix) = key.strip_prefix(prefix) {
                let name = if BUILTIN_VARIABLE_NAMES.contains(&suffix) {
                    suffix.to_owned()
                } else {
                    suffix.to_ascii_lowercase()
                };
                let name = VariableName::new(name).map_err(|error| {
                    ConfigError::new(
                        DiagnosticCode::ErrConfigParse,
                        crate::fill(INVALID_ENVIRONMENT_DERIVED, &[&suffix, &error]),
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
                crate::fill(INVALID_VAR_NAME, &[&key, &error]),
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
    use super::{collect_variables, parse_variable_entry};
    use crate::DiagnosticCode;
    use std::collections::BTreeMap;

    #[cfg(any(unix, windows))]
    #[test]
    fn environment_entries_skip_non_matching_non_unicode_entries() {
        use std::ffi::OsString;
        #[cfg(unix)]
        let invalid = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(vec![0xff])
        };
        #[cfg(windows)]
        let invalid = {
            use std::os::windows::ffi::OsStringExt;
            OsString::from_wide(&[0xd800])
        };
        let entries = [
            (OsString::from("OTHER"), invalid),
            (OsString::from("SC_OK"), OsString::from("1")),
        ];
        assert_eq!(
            super::environment_entries(entries.clone(), "SC_").unwrap(),
            [(String::from("SC_OK"), String::from("1"))]
        );
        let values = collect_variables(
            std::iter::empty::<BTreeMap<crate::VariableName, crate::InputValue>>(),
            &[],
            Some("SC_"),
            entries,
        )
        .unwrap();
        assert_eq!(
            values[&crate::VariableName::new("ok").unwrap()],
            crate::InputValue::String("1".into())
        );
    }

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

        let error = environment_entries(entries, "SC_").unwrap_err();

        assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
        assert!(error.message().contains("SC_VALUE"));
        assert!(error.message().contains("not valid Unicode"));
    }

    #[cfg(unix)]
    #[test]
    fn collect_variables_decodes_environment_only_when_a_prefix_is_set() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let without_prefix = collect_variables(
            std::iter::empty::<BTreeMap<crate::VariableName, crate::InputValue>>(),
            &[],
            None,
            [(OsString::from("SC_VALUE"), OsString::from_vec(vec![0xff]))],
        )
        .unwrap();
        assert!(without_prefix.is_empty());

        let error = collect_variables(
            std::iter::empty::<BTreeMap<crate::VariableName, crate::InputValue>>(),
            &[],
            Some("SC_"),
            [(OsString::from("SC_VALUE"), OsString::from_vec(vec![0xff]))],
        )
        .unwrap_err();

        assert_eq!(error.code(), DiagnosticCode::ErrConfigParse);
        assert!(error.message().contains("SC_VALUE"));
    }
}
