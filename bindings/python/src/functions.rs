use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pyo3::prelude::*;
use serde_json::{Value, json};

use crate::convert::{coerce_path_like, extract_pass_contexts, json_to_py, py_to_json_value};
use crate::enums::parse_extract_format;
use crate::errors::{
    compose_error_to_pyerr, compose_error_with_roots, config_error, config_error_to_pyerr,
    config_error_with_recovery_hints, extract_error_to_pyerr, output_check_error_to_pyerr,
    render_error_to_pyerr, validation_error, write_error_to_pyerr,
};
use crate::types::{
    PyComposePolicy, PyComposeRequest, PyComposeResult, PyEffectiveRoots, PyExpandedTemplate,
    PyExtractionReport, PyFrontmatterInitResult, PyInitResult, PyLoadedTemplateRequest,
    PyParsedTemplate, PyRenderedArtifact, PyResolveResult, PyValidationReport, PyVariableName,
    PyVerifyResult, PyWriteResult,
};

#[pyclass(name = "LintReport")]
#[derive(Clone, Debug)]
struct PyLintReport {
    inner: Value,
}

#[pymethods]
impl PyLintReport {
    #[getter]
    fn schema_version(&self) -> String {
        self.inner["schema_version"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    #[getter]
    fn payload(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner["payload"])
    }

    #[getter]
    fn diagnostics(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner["diagnostics"])
    }
}

fn lint_report(payload: &Value, diagnostics: &Value) -> PyLintReport {
    PyLintReport {
        inner: json!({
            "schema_version": sc_composer::DIAGNOSTIC_SCHEMA_VERSION,
            "payload": payload,
            "diagnostics": diagnostics,
        }),
    }
}

/// Run template lint for the named templates, or the repository sweep when
/// no templates are supplied.
#[pyfunction]
#[pyo3(signature = (templates=None, *, root=None))]
fn lint_templates(
    py: Python<'_>,
    templates: Option<&Bound<'_, PyAny>>,
    root: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyLintReport> {
    let templates = extract_lint_templates(templates)?;
    let root_path = root
        .map(coerce_path_like)
        .transpose()?
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
        .canonicalize()
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let confining_root = sc_composer::ConfiningRoot::from_path_buf(root_path.clone());
    let mut policy = sc_composer::ComposePolicy::default();
    crate::config::apply_config(py, &confining_root, &mut policy)?;
    if templates.is_empty() {
        repository_lint_report(&root_path, &policy.allowed_roots)
    } else {
        named_lint_report(&templates, &confining_root, &policy)
    }
}

fn extract_lint_templates(templates: Option<&Bound<'_, PyAny>>) -> PyResult<Vec<String>> {
    templates.map_or_else(
        || Ok(Vec::new()),
        |templates| {
            templates
                .try_iter()?
                .map(|item| item.and_then(|item| coerce_path_like(&item)))
                .collect()
        },
    )
}

fn repository_lint_report(
    root: &Path,
    allowed_roots: &[sc_composer::ConfiningRoot],
) -> PyResult<PyLintReport> {
    let report =
        sc_composer::lint_repository_report(root, allowed_roots).map_err(compose_error_to_pyerr)?;
    let payload = serde_json::to_value(report)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    Ok(lint_report(&payload, &Value::Array(Vec::new())))
}

fn named_lint_report(
    templates: &[String],
    root: &sc_composer::ConfiningRoot,
    policy: &sc_composer::ComposePolicy,
) -> PyResult<PyLintReport> {
    let paths = templates.iter().map(PathBuf::from).collect::<Vec<_>>();
    let report =
        sc_composer::lint_templates(&paths, root, policy).map_err(compose_error_to_pyerr)?;
    let payload = serde_json::to_value(&report)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let diagnostics = serde_json::to_value(&report.diagnostics)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    Ok(lint_report(&payload, &diagnostics))
}

/// Render a parsed multi-pass template from fully resolved per-pass contexts.
///
/// This low-level helper still applies each pass header's frontmatter defaults
/// beneath the caller-supplied per-pass context, matching the native
/// `sc_composer::render_all()` behavior. Callers that want request/policy
/// resolution, validation, and variable-source tracking should use
/// `compose()` instead.
#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn compose(request: PyRef<'_, PyComposeRequest>) -> PyResult<PyComposeResult> {
    let inner = sc_composer::compose(&request.inner)
        .map_err(|error| compose_error_with_roots(error, &request.root_report))?;
    // Same checked-render contract as `sc-compose render`: a JSON output that
    // is not one complete JSON document is an error, never a returned body.
    sc_composer::check_composed_output(&request.inner, &inner, true)
        .map_err(output_check_error_to_pyerr)?;
    Ok(PyComposeResult { inner })
}

/// Apply the library all-pass contract to ordered input mappings.
#[pyfunction]
#[pyo3(signature = (request, *, passes=Vec::new()), text_signature = "(request, *, passes=())")]
fn compose_multi_pass(
    request: &Bound<'_, PyComposeRequest>,
    passes: Vec<Bound<'_, PyAny>>,
) -> PyResult<PyComposeResult> {
    let request = request.borrow();
    let groups = passes
        .into_iter()
        .map(|pass| multi_pass_input(&pass))
        .collect::<PyResult<Vec<_>>>()?;
    let policy = sc_composer::MultiPassPolicy::Inputs(groups);
    let inner =
        sc_composer::compose_multi_pass(&request.inner, &policy, &mut sc_composer::NoopObserver)
            .map_err(|error| compose_error_with_roots(error, &request.root_report))?;
    sc_composer::check_composed_output(&request.inner, &inner, true)
        .map_err(output_check_error_to_pyerr)?;
    Ok(PyComposeResult { inner })
}

fn multi_pass_input(
    value: &Bound<'_, PyAny>,
) -> PyResult<BTreeMap<sc_composer::VariableName, Value>> {
    let Value::Object(values) = py_to_json_value(value)? else {
        return Err(validation_error(
            "passes entries must be mappings".to_owned(),
            None,
        ));
    };
    values
        .into_iter()
        .map(|(name, value)| {
            sc_composer::VariableName::new(name)
                .map(|name| (name, value))
                .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))
        })
        .collect()
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn compose_file(request: PyRef<'_, PyComposeRequest>) -> PyResult<PyComposeResult> {
    compose(request)
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn validate(request: PyRef<'_, PyComposeRequest>) -> PyResult<PyValidationReport> {
    sc_composer::validate(&request.inner)
        .map(|inner| PyValidationReport { inner })
        .map_err(|error| compose_error_with_roots(error, &request.root_report))
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn resolve_template_path(request: PyRef<'_, PyComposeRequest>) -> PyResult<PyResolveResult> {
    sc_composer::resolve_template_path(&request.inner)
        .map(|inner| PyResolveResult { inner })
        .map_err(|error| compose_error_with_roots(error, &request.root_report))
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn resolve_profile(request: PyRef<'_, PyComposeRequest>) -> PyResult<PyResolveResult> {
    sc_composer::resolve_profile(&request.inner)
        .map(|inner| PyResolveResult { inner })
        .map_err(|error| compose_error_with_roots(error, &request.root_report))
}

#[pyfunction]
fn render_template(template: &str, context: &Bound<'_, PyAny>) -> PyResult<String> {
    sc_composer::render_template(template, py_to_json_value(context)?)
        .map_err(render_error_to_pyerr)
}

/// Recover string values and format-specific provenance from a known template
/// and render.
#[pyfunction]
#[pyo3(signature = (template, rendered, *, format="xml", include=None, exclude=None))]
fn extract_variables(
    template: &str,
    rendered: &str,
    format: &str,
    include: Option<&Bound<'_, PyAny>>,
    exclude: Option<&Bound<'_, PyAny>>,
) -> PyResult<PyExtractionReport> {
    let format = parse_extract_format(format)?;
    let include = crate::convert::extract_variable_names(include, "include").map_err(|error| {
        config_error_with_recovery_hints(
            format!("invalid extraction include filter: {error}"),
            Some("ERR_EXTRACT_INVALID_REQUEST"),
            vec!["use valid variable names in the include filter".to_owned()],
        )
    })?;
    let exclude = crate::convert::extract_variable_names(exclude, "exclude").map_err(|error| {
        config_error_with_recovery_hints(
            format!("invalid extraction exclude filter: {error}"),
            Some("ERR_EXTRACT_INVALID_REQUEST"),
            vec!["use valid variable names in the exclude filter".to_owned()],
        )
    })?;
    let request = sc_composer::ExtractRequest::new(template, rendered, format, &include, &exclude);
    sc_composer::extract(&request)
        .map(|inner| PyExtractionReport { inner })
        .map_err(extract_error_to_pyerr)
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn render_loaded_template(
    request: PyRef<'_, PyLoadedTemplateRequest>,
) -> PyResult<PyRenderedArtifact> {
    let inner = sc_composer::render_loaded_template(request.inner.clone())
        .map_err(render_error_to_pyerr)?;
    let format = sc_composer::OutputFormat::from_template_path(Path::new(&inner.template_name));
    sc_composer::check_rendered_output(format, Path::new(&inner.template_name), &inner.rendered)
        .map_err(output_check_error_to_pyerr)?;
    Ok(PyRenderedArtifact { inner })
}

#[pyfunction]
fn parse_template_document(input: &str) -> PyResult<PyParsedTemplate> {
    sc_composer::parse_template_document(input)
        .map(|inner| PyParsedTemplate { inner })
        .map_err(compose_error_to_pyerr)
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn render_all(
    parsed: PyRef<'_, PyParsedTemplate>,
    contexts: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let contexts = extract_pass_contexts(contexts)?;
    sc_composer::render_all(&parsed.inner, &contexts).map_err(compose_error_to_pyerr)
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn verify(
    request: PyRef<'_, PyComposeRequest>,
    deployed_path: &Bound<'_, PyAny>,
) -> PyResult<PyVerifyResult> {
    let deployed_path = coerce_path_like(deployed_path)?;
    sc_composer::verify(&request.inner, deployed_path)
        .map(|inner| PyVerifyResult { inner })
        .map_err(|error| compose_error_with_roots(error, &request.root_report))
}

#[pyfunction]
#[pyo3(signature = (template_path, root, policy=None))]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn expand_includes(
    template_path: &Bound<'_, PyAny>,
    root: &Bound<'_, PyAny>,
    policy: Option<PyRef<'_, PyComposePolicy>>,
) -> PyResult<PyExpandedTemplate> {
    let py = template_path.py();
    let template_path = coerce_path_like(template_path)?;
    let root = sc_composer::ConfiningRoot::new(coerce_path_like(root)?)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let mut policy = policy
        .as_ref()
        .map_or_else(sc_composer::ComposePolicy::default, |policy| {
            policy.inner.clone()
        });
    let root_report = crate::config::apply_config(py, &root, &mut policy)?;
    sc_composer::expand_includes(Path::new(&template_path), &root, &policy)
        .map(|inner| PyExpandedTemplate { inner })
        .map_err(|error| compose_error_with_roots(error, &root_report))
}

/// Load configured allowed roots and their non-fatal warnings for a workspace.
#[pyfunction]
fn load_allowed_roots(start: &Bound<'_, PyAny>) -> PyResult<PyEffectiveRoots> {
    let start = Path::new(&coerce_path_like(start)?).to_path_buf();
    let settings = sc_compose_config::load_from(&start).map_err(|error| {
        config_error(
            format!("failed to resolve configuration workspace root: {error}"),
            Some("ERR_CONFIG_PARSE"),
        )
    })?;
    Ok(PyEffectiveRoots {
        roots: settings.allowed_roots,
        warnings: settings.warnings,
    })
}

/// Collect inline and environment variables using the CLI's precedence rules.
#[pyfunction]
#[pyo3(signature = (*, var=Vec::new(), env_prefix=None, env=None))]
fn collect_variables(
    py: Python<'_>,
    var: Vec<String>,
    env_prefix: Option<&str>,
    env: Option<BTreeMap<String, String>>,
) -> PyResult<Py<PyAny>> {
    let entries = var
        .into_iter()
        .map(|entry| {
            let (key, value) = entry.split_once('=').ok_or_else(|| {
                config_error(
                    format!("invalid `--var` value `{entry}`: expected key=value"),
                    Some("ERR_CONFIG_PARSE"),
                )
            })?;
            Ok((key.to_owned(), value.to_owned()))
        })
        .collect::<PyResult<Vec<_>>>()?;
    let environment =
        environment_for_prefix(env_prefix, env, || environment_entries(std::env::vars_os()))?;
    let variables =
        sc_composer::collect_variables(std::iter::empty(), &entries, env_prefix, environment)
            .map_err(config_error_to_pyerr)?;
    json_to_py(py, &variables)
}

fn environment_entries(
    entries: impl IntoIterator<Item = (OsString, OsString)>,
) -> PyResult<Vec<(String, String)>> {
    entries
        .into_iter()
        .map(|(name, value)| {
            let name = name.into_string().map_err(|invalid| {
                config_error(
                    format!(
                        "environment variable name is not valid Unicode: `{}`",
                        invalid.to_string_lossy()
                    ),
                    Some("ERR_CONFIG_PARSE"),
                )
            })?;
            let value = value.into_string().map_err(|invalid| {
                config_error(
                    format!(
                        "environment variable `{name}` is not valid Unicode: `{}`",
                        invalid.to_string_lossy()
                    ),
                    Some("ERR_CONFIG_PARSE"),
                )
            })?;
            Ok((name, value))
        })
        .collect()
}

fn environment_for_prefix(
    env_prefix: Option<&str>,
    supplied: Option<BTreeMap<String, String>>,
    load_process_environment: impl FnOnce() -> PyResult<Vec<(String, String)>>,
) -> PyResult<Vec<(String, String)>> {
    match env_prefix {
        None => Ok(Vec::new()),
        Some(_) => supplied.map_or_else(load_process_environment, |values| {
            Ok(values.into_iter().collect())
        }),
    }
}

/// Load and validate a variable file through the composer library.
#[pyfunction]
fn load_var_file(path: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let py = path.py();
    let path = coerce_path_like(path)?;
    let variables = sc_composer::load_var_file(Path::new(&path)).map_err(config_error_to_pyerr)?;
    json_to_py(py, &variables)
}

/// Initialize template literals from grouped pass-specific variables.
#[pyfunction]
#[pyo3(signature = (path, passes, *, force=false, dry_run=false))]
fn template_init(
    path: &Bound<'_, PyAny>,
    passes: &Bound<'_, PyAny>,
    force: bool,
    dry_run: bool,
) -> PyResult<PyFrontmatterInitResult> {
    let path = coerce_path_like(path)?;
    let passes = extract_template_init_passes(passes)?;
    sc_composer::template_init(
        &path,
        &passes,
        sc_composer::TemplateInitOptions { force, dry_run },
    )
    .map(|inner| PyFrontmatterInitResult { inner })
    .map_err(compose_error_to_pyerr)
}

fn extract_template_init_passes(
    value: &Bound<'_, PyAny>,
) -> PyResult<Vec<sc_composer::TemplateInitPass>> {
    let groups = value
        .extract::<Vec<(u8, BTreeMap<String, String>)>>()
        .map_err(|error| {
            config_error(
                format!("invalid template-init pass groups: {error}"),
                Some("ERR_CONFIG_PARSE"),
            )
        })?;
    groups
        .into_iter()
        .map(|(pass_number, variables)| {
            sc_composer::TemplateInitPass::try_new(pass_number, variables)
                .map_err(config_error_to_pyerr)
        })
        .collect()
}

/// Write, append, or preview the output of a completed composition.
#[pyfunction]
#[pyo3(signature = (result, *, output=None, dry_run=false, append=false))]
fn write_composed(
    result: &Bound<'_, PyAny>,
    output: Option<&Bound<'_, PyAny>>,
    dry_run: bool,
    append: bool,
) -> PyResult<PyWriteResult> {
    let result: PyRef<'_, PyComposeResult> = result.extract()?;
    let output = output.map(coerce_path_like).transpose()?;
    sc_composer::write_composed(
        &result.inner,
        output.as_deref().map(Path::new),
        sc_composer::WriteOptions { dry_run, append },
    )
    .map(|inner| PyWriteResult { inner })
    .map_err(|error| write_error_to_pyerr(&error))
}

#[pyfunction]
#[pyo3(signature = (path, force=false, dry_run=false))]
fn frontmatter_init(
    path: &Bound<'_, PyAny>,
    force: bool,
    dry_run: bool,
) -> PyResult<PyFrontmatterInitResult> {
    let path = coerce_path_like(path)?;
    sc_composer::frontmatter_init(path, force, dry_run)
        .map(|inner| PyFrontmatterInitResult { inner })
        .map_err(compose_error_to_pyerr)
}

#[pyfunction]
#[pyo3(signature = (root, dry_run=false))]
fn init_workspace(root: &Bound<'_, PyAny>, dry_run: bool) -> PyResult<PyInitResult> {
    let root = coerce_path_like(root)?;
    sc_composer::init_workspace(root, dry_run)
        .map(|inner| PyInitResult { inner })
        .map_err(compose_error_to_pyerr)
}

#[pyfunction]
fn validate_input_value(value: &Bound<'_, PyAny>) -> PyResult<()> {
    let value = py_to_json_value(value)?;
    sc_composer::validate_input_value(&value)
        .map_err(|error| validation_error(error.message().to_owned(), Some(error.code().as_str())))
}

#[pyfunction]
fn input_value_from_yaml(input: &str, py: Python<'_>) -> PyResult<Py<PyAny>> {
    let yaml = serde_yaml::from_str::<serde_yaml::Value>(input)
        .map_err(|error| config_error(error.to_string(), Some("ERR_CONFIG_PARSE")))?;
    let value = sc_composer::input_value_from_yaml(yaml).map_err(|error| {
        validation_error(error.message().to_owned(), Some(error.code().as_str()))
    })?;
    json_to_py(py, &value)
}

#[pyfunction]
fn to_forward_slash(path: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(sc_composer::to_forward_slash(Path::new(&coerce_path_like(
        path,
    )?)))
}

#[pyfunction]
fn discover_tokens(text: &str) -> Vec<PyVariableName> {
    sc_composer::discover_tokens(text)
        .into_iter()
        .map(|inner| PyVariableName { inner })
        .collect()
}

#[pyfunction]
fn discover_tokens_with_brace_count(text: &str, brace_count: usize) -> Vec<PyVariableName> {
    sc_composer::discover_tokens_with_brace_count(text, brace_count)
        .into_iter()
        .map(|inner| PyVariableName { inner })
        .collect()
}

#[pyfunction]
#[allow(
    clippy::needless_pass_by_value,
    reason = "PyO3 extracted arguments use owned PyRef values."
)]
fn discover_all_pass_tokens(
    parsed: PyRef<'_, PyParsedTemplate>,
) -> BTreeMap<usize, Vec<PyVariableName>> {
    sc_composer::discover_all_pass_tokens(&parsed.inner)
        .into_iter()
        .map(|(pass, tokens)| {
            (
                pass,
                tokens
                    .into_iter()
                    .map(|inner| PyVariableName { inner })
                    .collect(),
            )
        })
        .collect()
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLintReport>()?;
    module.add_function(wrap_pyfunction!(lint_templates, module)?)?;
    module.add_function(wrap_pyfunction!(compose, module)?)?;
    module.add_function(wrap_pyfunction!(compose_multi_pass, module)?)?;
    module.add_function(wrap_pyfunction!(compose_file, module)?)?;
    module.add_function(wrap_pyfunction!(validate, module)?)?;
    module.add_function(wrap_pyfunction!(resolve_template_path, module)?)?;
    module.add_function(wrap_pyfunction!(resolve_profile, module)?)?;
    module.add_function(wrap_pyfunction!(render_template, module)?)?;
    module.add_function(wrap_pyfunction!(extract_variables, module)?)?;
    module.add_function(wrap_pyfunction!(render_loaded_template, module)?)?;
    module.add_function(wrap_pyfunction!(parse_template_document, module)?)?;
    module.add_function(wrap_pyfunction!(render_all, module)?)?;
    module.add_function(wrap_pyfunction!(verify, module)?)?;
    module.add_function(wrap_pyfunction!(expand_includes, module)?)?;
    module.add_function(wrap_pyfunction!(load_allowed_roots, module)?)?;
    module.add_function(wrap_pyfunction!(collect_variables, module)?)?;
    module.add_function(wrap_pyfunction!(load_var_file, module)?)?;
    module.add_function(wrap_pyfunction!(template_init, module)?)?;
    module.add_function(wrap_pyfunction!(write_composed, module)?)?;
    module.add_function(wrap_pyfunction!(frontmatter_init, module)?)?;
    module.add_function(wrap_pyfunction!(init_workspace, module)?)?;
    module.add_function(wrap_pyfunction!(validate_input_value, module)?)?;
    module.add_function(wrap_pyfunction!(input_value_from_yaml, module)?)?;
    module.add_function(wrap_pyfunction!(to_forward_slash, module)?)?;
    module.add_function(wrap_pyfunction!(discover_tokens, module)?)?;
    module.add_function(wrap_pyfunction!(discover_tokens_with_brace_count, module)?)?;
    module.add_function(wrap_pyfunction!(discover_all_pass_tokens, module)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collect_variables_does_not_load_environment_without_a_prefix() {
        let mut loaded = false;
        let environment = environment_for_prefix(None, None, || {
            loaded = true;
            Ok(Vec::new())
        })
        .unwrap();

        assert!(environment.is_empty());
        assert!(!loaded);
    }

    #[cfg(unix)]
    #[test]
    fn environment_entries_reject_non_unicode_values_with_typed_config_error() {
        use std::os::unix::ffi::OsStringExt;

        Python::initialize();
        Python::attach(|py| {
            let entries = [(OsString::from("SC_VALUE"), OsString::from_vec(vec![0xff]))];
            let error = environment_entries(entries).unwrap_err();
            let value = error.value(py);

            assert_eq!(value.get_type().name().unwrap(), "ScConfigError");
            assert_eq!(
                value
                    .getattr("code")
                    .unwrap()
                    .extract::<Option<String>>()
                    .unwrap(),
                Some("ERR_CONFIG_PARSE".to_owned())
            );
        });
    }

    #[test]
    fn discover_tokens_wrapper_returns_python_variable_names() {
        let tokens = discover_tokens("{{ name }} {{ report.title }}");
        let values = tokens
            .into_iter()
            .map(|token| token.inner.to_string())
            .collect::<Vec<_>>();

        assert_eq!(values, vec!["name", "report.title"]);
    }

    #[test]
    fn discover_tokens_with_brace_count_wrapper_uses_requested_delimiter_width() {
        let tokens = discover_tokens_with_brace_count("{{{ outer }}} {{ inner }}", 3);
        let values = tokens
            .into_iter()
            .map(|token| token.inner.to_string())
            .collect::<Vec<_>>();

        assert_eq!(values, vec!["outer"]);
    }

    #[test]
    fn discover_all_pass_tokens_wrapper_returns_per_pass_map() {
        let parsed = sc_composer::parse_template_document(
            "---\npass: 1\n---\n---\npass: 2\n---\n{{ name }} {{{ role }}}\n",
        )
        .unwrap();
        let wrapper = PyParsedTemplate { inner: parsed };

        Python::initialize();
        Python::attach(|py| {
            let parsed_ref = Py::new(py, wrapper.clone()).unwrap();
            let values = discover_all_pass_tokens(parsed_ref.bind(py).borrow());

            assert_eq!(
                values[&1]
                    .iter()
                    .map(|token| token.inner.to_string())
                    .collect::<Vec<_>>(),
                vec!["name"]
            );
            assert_eq!(
                values[&2]
                    .iter()
                    .map(|token| token.inner.to_string())
                    .collect::<Vec<_>>(),
                vec!["role"]
            );
        });
    }

    #[test]
    fn render_all_wrapper_renders_multi_pass_template() {
        let parsed = sc_composer::parse_template_document(
            "---\npass: 2\n---\n---\npass: 1\n---\n{{{ team }}} {{ task }}\n",
        )
        .unwrap();
        let wrapper = PyParsedTemplate { inner: parsed };

        Python::initialize();
        Python::attach(|py| {
            let contexts = pyo3::types::PyList::empty(py);
            let outer = pyo3::types::PyDict::new(py);
            outer.set_item("team", "wyvern").unwrap();
            let inner = pyo3::types::PyDict::new(py);
            inner.set_item("task", "test").unwrap();
            contexts.append((2_u8, outer)).unwrap();
            contexts.append((1_u8, inner)).unwrap();

            let parsed_ref = Py::new(py, wrapper.clone()).unwrap();
            let rendered = render_all(parsed_ref.bind(py).borrow(), contexts.as_any()).unwrap();

            assert_eq!(rendered, "wyvern test");
        });
    }
}
