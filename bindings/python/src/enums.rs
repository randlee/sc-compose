use pyo3::prelude::*;
use sc_composer::{
    DiagnosticCode, DiagnosticSeverity, ExtractFormat, JsonEscapeMode, ProfileKind, RuntimeKind,
    UnknownVariablePolicy, VariableSource,
};

use crate::errors::coded_error;

#[pyclass(name = "RuntimeKind")]
pub(crate) struct PyRuntimeKind;

#[pyclass(name = "ProfileKind")]
pub(crate) struct PyProfileKind;

#[pyclass(name = "UnknownVariablePolicy")]
pub(crate) struct PyUnknownVariablePolicy;

#[pyclass(name = "JsonEscapeMode")]
pub(crate) struct PyJsonEscapeMode;

#[pyclass(name = "VariableSource")]
pub(crate) struct PyVariableSource;

#[pyclass(name = "DiagnosticSeverity")]
pub(crate) struct PyDiagnosticSeverity;

#[pyclass(name = "DiagnosticCode")]
pub(crate) struct PyDiagnosticCode;

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyRuntimeKind>()?;
    module.add_class::<PyProfileKind>()?;
    module.add_class::<PyUnknownVariablePolicy>()?;
    module.add_class::<PyJsonEscapeMode>()?;
    module.add_class::<PyVariableSource>()?;
    module.add_class::<PyDiagnosticSeverity>()?;
    module.add_class::<PyDiagnosticCode>()?;
    add_values(module, "RuntimeKind", RuntimeKind::ALL)?;
    add_values(module, "ProfileKind", ProfileKind::ALL)?;
    add_values(module, "UnknownVariablePolicy", UnknownVariablePolicy::ALL)?;
    add_values(module, "JsonEscapeMode", JsonEscapeMode::ALL)?;
    add_values(module, "VariableSource", VariableSource::ALL)?;
    add_values(module, "DiagnosticSeverity", DiagnosticSeverity::ALL)?;
    add_values(module, "DiagnosticCode", DiagnosticCode::ALL)?;
    Ok(())
}

fn add_values<T: serde::Serialize>(
    module: &Bound<'_, PyModule>,
    name: &str,
    values: &[T],
) -> PyResult<()> {
    let class = module.getattr(name)?;
    for value in values {
        let value = crate::wire::enum_string(value);
        class.setattr(value.to_ascii_uppercase(), value)?;
    }
    Ok(())
}

fn parse_enum<T: serde::de::DeserializeOwned>(
    value: &str,
    error: impl FnOnce() -> PyErr,
) -> PyResult<T> {
    T::deserialize(serde::de::value::StrDeserializer::<serde::de::value::Error>::new(value))
        .map_err(|_error| error())
}

fn parse_mode<T: serde::de::DeserializeOwned>(value: &str, noun: &str) -> PyResult<T> {
    parse_enum(value, || {
        coded_error(
            format!("unknown {noun}: {value}"),
            sc_composer::DiagnosticCode::ErrConfigMode,
        )
    })
}

pub(crate) fn parse_runtime_kind(value: &Bound<'_, PyAny>) -> PyResult<RuntimeKind> {
    parse_mode(&value.extract::<String>()?, "runtime kind")
}

pub(crate) fn parse_profile_kind(value: &Bound<'_, PyAny>) -> PyResult<ProfileKind> {
    parse_mode(&value.extract::<String>()?, "profile kind")
}

pub(crate) fn parse_unknown_variable_policy(value: &str) -> PyResult<UnknownVariablePolicy> {
    parse_mode(value, "unknown-variable policy")
}

pub(crate) fn parse_json_escape_mode(value: &str) -> PyResult<JsonEscapeMode> {
    parse_mode(value, "JSON escape mode")
}

pub(crate) fn parse_extract_format(value: &str) -> PyResult<ExtractFormat> {
    parse_enum(value, || {
        crate::errors::coded_error_with_hints(
            format!(
                "unsupported extraction format `{value}`; use `xml`, `json`, `yaml`, `toml`, or `raw`"
            ),
            sc_composer::DiagnosticCode::ErrExtractFormatUnsupported,
            vec!["set format to `xml`, `json`, `yaml`, `toml`, or `raw`".to_owned()],
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_stubs_match_core_registries() {
        fn check<T: serde::Serialize>(name: &str, values: &[T]) {
            let stub = include_str!("../python/sc_compose/_native.pyi");
            let header = format!("class {name}:\n");
            let mut actual = stub
                .split_once(&header)
                .expect("enum stub exists")
                .1
                .split("\nclass ")
                .next()
                .unwrap()
                .lines()
                .filter_map(|line| line.trim().strip_suffix(": str"))
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let mut expected = values
                .iter()
                .map(|value| crate::wire::enum_string(value).to_ascii_uppercase())
                .collect::<Vec<_>>();
            actual.sort_unstable();
            expected.sort_unstable();
            assert_eq!(actual, expected, "{name}");
        }
        check("RuntimeKind", RuntimeKind::ALL);
        check("ProfileKind", ProfileKind::ALL);
        check("UnknownVariablePolicy", UnknownVariablePolicy::ALL);
        check("JsonEscapeMode", JsonEscapeMode::ALL);
        check("VariableSource", VariableSource::ALL);
        check("DiagnosticSeverity", DiagnosticSeverity::ALL);
    }

    #[test]
    fn diagnostic_code_stub_matches_the_core_registry() {
        let stub = include_str!("../python/sc_compose/_native.pyi");
        let stub_codes = stub
            .split_once("class DiagnosticCode:\n")
            .expect("stub declares DiagnosticCode")
            .1
            .split("\nclass ")
            .next()
            .expect("DiagnosticCode class body is present")
            .lines()
            .filter_map(|line| line.trim().strip_suffix(": str"))
            .collect::<Vec<_>>();
        let mut canonical_codes = DiagnosticCode::ALL
            .iter()
            .map(|code| code.as_str())
            .collect::<Vec<_>>();
        let mut stub_codes = stub_codes;
        canonical_codes.sort_unstable();
        stub_codes.sort_unstable();

        assert_eq!(stub_codes, canonical_codes);
    }

    #[test]
    fn runtime_and_profile_kinds_round_trip() {
        Python::initialize();
        Python::attach(|py| {
            let runtime = "claude".into_pyobject(py).unwrap();
            let hermes = "hermes".into_pyobject(py).unwrap();
            let profile = "agent".into_pyobject(py).unwrap();

            assert_eq!(
                parse_runtime_kind(runtime.as_any()).unwrap(),
                RuntimeKind::Claude
            );
            assert_eq!(
                parse_runtime_kind(hermes.as_any()).unwrap(),
                RuntimeKind::Hermes
            );
            assert_eq!(
                parse_profile_kind(profile.as_any()).unwrap(),
                ProfileKind::Agent
            );
        });

        assert_eq!(crate::wire::enum_string(RuntimeKind::Hermes), "hermes");
        assert_eq!(crate::wire::enum_string(ProfileKind::Skill), "skill");
        assert_eq!(
            crate::wire::enum_string(UnknownVariablePolicy::Warn),
            "warn"
        );
        assert_eq!(crate::wire::enum_string(DiagnosticSeverity::Info), "info");
        assert_eq!(
            crate::wire::enum_string(&VariableSource::TemplateInputDefault),
            "template_input_default"
        );
    }

    #[test]
    fn invalid_unknown_variable_policy_maps_to_config_error() {
        Python::initialize();
        Python::attach(|py| {
            let err = parse_unknown_variable_policy("bogus").unwrap_err();
            let exc = err.value(py);

            assert_eq!(exc.get_type().name().unwrap(), "ScConfigError");
        });
    }
}
