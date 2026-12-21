use pyo3::prelude::*;
use sc_composer::{
    DiagnosticSeverity, ExtractFormat, JsonEscapeMode, ProfileKind, RuntimeKind,
    UnknownVariablePolicy, VariableSource,
};

use crate::errors::compose_error_to_pyerr;

macro_rules! enum_classes {
    ($($wrapper:ident = $name:literal: $core:ident),+ $(,)?) => {
        $(
            #[pyclass(name = $name)]
            pub(crate) struct $wrapper;
        )+
        pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
            $(module.add_class::<$wrapper>()?;)+
            $(add_values(module, $name, $core::ALL.iter().map(crate::wire::enum_string))?;)+
            module.add_class::<PyDiagnosticCode>()?;
            add_values(module, "DiagnosticCode", sc_composer::codes::ALL.iter()
                .chain(sc_compose_config::codes::ALL).chain(sc_error::standard::ALL).map(|code| code.wire().to_owned()))?;
            Ok(())
        }
    };
}

enum_classes! {
    PyRuntimeKind = "RuntimeKind": RuntimeKind,
    PyProfileKind = "ProfileKind": ProfileKind,
    PyUnknownVariablePolicy = "UnknownVariablePolicy": UnknownVariablePolicy,
    PyJsonEscapeMode = "JsonEscapeMode": JsonEscapeMode,
    PyVariableSource = "VariableSource": VariableSource,
    PyDiagnosticSeverity = "DiagnosticSeverity": DiagnosticSeverity,
}

#[pyclass(name = "DiagnosticCode")]
pub(crate) struct PyDiagnosticCode;

fn add_values(
    module: &Bound<'_, PyModule>,
    name: &str,
    values: impl IntoIterator<Item = String>,
) -> PyResult<()> {
    let class = module.getattr(name)?;
    for value in values {
        class.setattr(value.to_ascii_uppercase(), value)?;
    }
    Ok(())
}

pub(crate) fn parse_runtime_kind(value: &Bound<'_, PyAny>) -> PyResult<RuntimeKind> {
    let value: String = crate::convert::arg("enum.runtime", value)?;
    sc_composer::parse_enum("runtime kind", &value, RuntimeKind::ALL)
        .map_err(compose_error_to_pyerr)
}

pub(crate) fn parse_profile_kind(value: &Bound<'_, PyAny>) -> PyResult<ProfileKind> {
    let value: String = crate::convert::arg("enum.profile", value)?;
    sc_composer::parse_enum("profile kind", &value, ProfileKind::ALL)
        .map_err(compose_error_to_pyerr)
}

pub(crate) fn parse_unknown_variable_policy(value: &str) -> PyResult<UnknownVariablePolicy> {
    sc_composer::parse_enum("unknown-variable policy", value, UnknownVariablePolicy::ALL)
        .map_err(compose_error_to_pyerr)
}

pub(crate) fn parse_json_escape_mode(value: &str) -> PyResult<JsonEscapeMode> {
    sc_composer::parse_enum("JSON escape mode", value, JsonEscapeMode::ALL)
        .map_err(compose_error_to_pyerr)
}

pub(crate) fn parse_extract_format(value: &str) -> Result<ExtractFormat, crate::convert::Fail> {
    sc_composer::parse_enum("extraction format", value, ExtractFormat::ALL)
        .map_err(crate::convert::Fail::from)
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
        let mut canonical_codes = sc_composer::codes::ALL
            .iter()
            .chain(sc_compose_config::codes::ALL)
            .chain(sc_error::standard::ALL)
            .map(|code| code.wire())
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
    fn invalid_unknown_variable_policy_returns_the_library_argument_error() {
        Python::initialize();
        Python::attach(|py| {
            let err = parse_unknown_variable_policy("bogus").unwrap_err();
            let exc = err.value(py);

            assert_eq!(exc.get_type().name().unwrap(), "ScComposeError");
        });
    }
}
