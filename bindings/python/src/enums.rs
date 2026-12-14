use pyo3::prelude::*;
use sc_composer::{
    DiagnosticCode, DiagnosticSeverity, ExtractFormat, JsonEscapeMode, ProfileKind, RuntimeKind,
    UnknownVariablePolicy, VariableSource,
};

use crate::errors::config_error;

#[pyclass(name = "RuntimeKind")]
pub(crate) struct PyRuntimeKind;

#[pymethods]
impl PyRuntimeKind {
    #[classattr]
    const CLAUDE: &'static str = "claude";
    #[classattr]
    const HERMES: &'static str = "hermes";
    #[classattr]
    const CODEX: &'static str = "codex";
    #[classattr]
    const GEMINI: &'static str = "gemini";
    #[classattr]
    const OPENCODE: &'static str = "opencode";
}

#[pyclass(name = "ProfileKind")]
pub(crate) struct PyProfileKind;

#[pymethods]
impl PyProfileKind {
    #[classattr]
    const AGENT: &'static str = "agent";
    #[classattr]
    const COMMAND: &'static str = "command";
    #[classattr]
    const SKILL: &'static str = "skill";
}

#[pyclass(name = "UnknownVariablePolicy")]
pub(crate) struct PyUnknownVariablePolicy;

#[pymethods]
impl PyUnknownVariablePolicy {
    #[classattr]
    const ERROR: &'static str = "error";
    #[classattr]
    const WARN: &'static str = "warn";
    #[classattr]
    const IGNORE: &'static str = "ignore";
}

#[pyclass(name = "JsonEscapeMode")]
pub(crate) struct PyJsonEscapeMode;

#[pymethods]
impl PyJsonEscapeMode {
    #[classattr]
    const AUTO: &'static str = "auto";
    #[classattr]
    const LEGACY: &'static str = "legacy";
}

#[pyclass(name = "VariableSource")]
pub(crate) struct PyVariableSource;

#[pymethods]
impl PyVariableSource {
    #[classattr]
    const EXPLICIT_INPUT: &'static str = "explicit_input";
    #[classattr]
    const ENVIRONMENT: &'static str = "environment";
    #[classattr]
    const BUILTIN: &'static str = "builtin";
    #[classattr]
    const TEMPLATE_INPUT_DEFAULT: &'static str = "template_input_default";
    #[classattr]
    const FRONTMATTER_DEFAULT: &'static str = "frontmatter_default";
    #[classattr]
    const INCLUDED_DEFAULT: &'static str = "included_default";
}

#[pyclass(name = "DiagnosticSeverity")]
pub(crate) struct PyDiagnosticSeverity;

#[pymethods]
impl PyDiagnosticSeverity {
    #[classattr]
    const ERROR: &'static str = "error";
    #[classattr]
    const WARNING: &'static str = "warning";
    #[classattr]
    const INFO: &'static str = "info";
}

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
    let diagnostic_code = module.getattr("DiagnosticCode")?;
    for code in DiagnosticCode::ALL {
        diagnostic_code.setattr(code.as_str(), code.as_str())?;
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

pub(crate) fn parse_runtime_kind(value: &Bound<'_, PyAny>) -> PyResult<RuntimeKind> {
    let value = value.extract::<String>()?;
    parse_enum(&value, || {
        config_error(
            format!("unknown runtime kind: {value}"),
            Some("ERR_CONFIG_MODE"),
        )
    })
}

pub(crate) fn parse_profile_kind(value: &Bound<'_, PyAny>) -> PyResult<ProfileKind> {
    let value = value.extract::<String>()?;
    parse_enum(&value, || {
        config_error(
            format!("unknown profile kind: {value}"),
            Some("ERR_CONFIG_MODE"),
        )
    })
}

pub(crate) fn parse_unknown_variable_policy(value: &str) -> PyResult<UnknownVariablePolicy> {
    parse_enum(value, || {
        config_error(
            format!("unknown unknown-variable policy: {value}"),
            Some("ERR_CONFIG_MODE"),
        )
    })
}

pub(crate) fn parse_json_escape_mode(value: &str) -> PyResult<JsonEscapeMode> {
    parse_enum(value, || {
        config_error(
            format!("unknown JSON escape mode: {value}"),
            Some("ERR_CONFIG_MODE"),
        )
    })
}

pub(crate) fn parse_extract_format(value: &str) -> PyResult<ExtractFormat> {
    parse_enum(value, || {
        crate::errors::config_error_with_recovery_hints(
            format!(
                "unsupported extraction format `{value}`; use `xml`, `json`, `yaml`, `toml`, or `raw`"
            ),
            Some("ERR_EXTRACT_FORMAT_UNSUPPORTED"),
            vec!["set format to `xml`, `json`, `yaml`, `toml`, or `raw`".to_owned()],
        )
    })
}

pub(crate) const fn runtime_kind_str(value: RuntimeKind) -> &'static str {
    match value {
        RuntimeKind::Claude => "claude",
        RuntimeKind::Hermes => "hermes",
        RuntimeKind::Codex => "codex",
        RuntimeKind::Gemini => "gemini",
        RuntimeKind::Opencode => "opencode",
    }
}

pub(crate) const fn profile_kind_str(value: ProfileKind) -> &'static str {
    match value {
        ProfileKind::Agent => "agent",
        ProfileKind::Command => "command",
        ProfileKind::Skill => "skill",
    }
}

pub(crate) const fn unknown_variable_policy_str(value: UnknownVariablePolicy) -> &'static str {
    match value {
        UnknownVariablePolicy::Error => "error",
        UnknownVariablePolicy::Warn => "warn",
        UnknownVariablePolicy::Ignore => "ignore",
    }
}

pub(crate) const fn variable_source_str(value: &VariableSource) -> &'static str {
    match value {
        VariableSource::ExplicitInput => "explicit_input",
        VariableSource::Environment => "environment",
        VariableSource::Builtin => "builtin",
        VariableSource::TemplateInputDefault => "template_input_default",
        VariableSource::FrontmatterDefault => "frontmatter_default",
        VariableSource::IncludedDefault => "included_default",
    }
}

pub(crate) const fn diagnostic_severity_str(value: DiagnosticSeverity) -> &'static str {
    match value {
        DiagnosticSeverity::Error => "error",
        DiagnosticSeverity::Warning => "warning",
        DiagnosticSeverity::Info => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        assert_eq!(runtime_kind_str(RuntimeKind::Hermes), "hermes");
        assert_eq!(profile_kind_str(ProfileKind::Skill), "skill");
        assert_eq!(
            unknown_variable_policy_str(UnknownVariablePolicy::Warn),
            "warn"
        );
        assert_eq!(diagnostic_severity_str(DiagnosticSeverity::Info), "info");
        assert_eq!(
            variable_source_str(&VariableSource::TemplateInputDefault),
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
