use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use pyo3::prelude::*;
use serde_json::Value;

use crate::convert::{
    Fail, arg, arg_opt, arg_or, collect_optional, extract_pass_contexts, json_to_py,
    py_to_json_value_for,
};
use crate::enums::parse_extract_format;
use crate::errors::{outcome_fns, serde_failure};
use crate::types::{
    PyComposePolicy, PyComposeRequest, PyComposeResult, PyEffectiveRoots, PyExpandedTemplate,
    PyExtractionReport, PyFrontmatterInitResult, PyInitResult, PyLoadedTemplateRequest,
    PyParsedTemplate, PyRenderedArtifact, PyResolveResult, PyValidationReport, PyVariableName,
    PyVerifyResult, PyWriteResult,
};

#[pyclass(name = "LintReport")]
#[derive(Clone, Debug)]
struct PyLintReport {
    inner: sc_composer::DiagnosticEnvelope<Value>,
}

#[pymethods]
impl PyLintReport {
    #[getter]
    fn schema_version(&self) -> String {
        self.inner.schema_version.clone()
    }

    #[getter]
    fn payload(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        json_to_py(py, &self.inner.payload)
    }

    #[getter]
    fn diagnostics(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let diagnostics = serde_json::to_value(&self.inner.diagnostics)
            .map_err(serde_failure("failed to serialize lint diagnostics"))?;
        json_to_py(py, &diagnostics)
    }
}

fn multi_pass_policy(passes: Vec<Bound<'_, PyAny>>) -> Result<sc_composer::MultiPassPolicy, Fail> {
    let groups = passes
        .into_iter()
        .map(|pass| {
            let defaults = crate::convert::extract_var_map("convert.variables", Some(&pass))?;
            Ok((
                None,
                sc_composer::PassConfig {
                    defaults,
                    ..sc_composer::PassConfig::default()
                },
            ))
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    Ok(sc_composer::MultiPassPolicy(groups))
}

fn extract_template_init_passes(
    value: &Bound<'_, PyAny>,
) -> Result<Vec<sc_composer::TemplateInitPass>, Fail> {
    let groups: Vec<(u8, BTreeMap<String, String>)> = arg("template_init.passes", value)?;
    groups
        .into_iter()
        .map(|(pass_number, variables)| {
            sc_composer::TemplateInitPass::try_new(pass_number, variables).map_err(Fail::from)
        })
        .collect()
}

outcome_fns! {
    /// Run template lint for the named templates, or the repository sweep when
    /// no templates are supplied.
    #[pyfunction]
    #[pyo3(signature = (templates=None, *, root=None), text_signature = "(templates=(), *, root='.')")]
    fn lint_templates(
        py: Python<'_>,
        templates: Option<&Bound<'_, PyAny>>,
        root: Option<&Bound<'_, PyAny>>,
    ) -> PyLintReport {
        let templates: Vec<PathBuf> =
            collect_optional("lint_templates.templates", templates, |value| {
                arg::<PathBuf>("lint_templates.templates", value)
            })?;
        let root: PathBuf = arg_or("lint_templates.root", root, PathBuf::from("."))?;
        let root = sc_composer::ConfiningRoot::new(root)?;
        let mut policy = sc_composer::ComposePolicy::default();
        crate::config::apply_config(py, &root, &mut policy)?;
        let report = sc_composer::lint(&templates, &root, &policy)?;
        let payload =
            serde_json::to_value(&report).map_err(serde_failure("failed to serialize lint report"))?;
        Ok(PyLintReport {
            inner: sc_composer::DiagnosticEnvelope::new(payload, report.diagnostics().to_vec()),
        })
    }

    #[pyfunction]
    fn compose(request: &Bound<'_, PyAny>) -> PyComposeResult {
        let request: PyRef<'_, PyComposeRequest> = arg("compose.request", request)?;
        let inner = sc_composer::compose(&request.inner)?;
        sc_composer::check_composed_output(&request.inner, &inner, true)?;
        Ok(PyComposeResult { inner })
    }

    /// Apply the library all-pass contract to ordered input mappings.
    #[pyfunction]
    #[pyo3(signature = (request, *, passes=None), text_signature = "(request, *, passes=())")]
    fn compose_multi_pass(
        request: &Bound<'_, PyAny>,
        passes: Option<&Bound<'_, PyAny>>,
    ) -> PyComposeResult {
        let request: PyRef<'_, PyComposeRequest> = arg("compose_multi_pass.request", request)?;
        let passes: Vec<Bound<'_, PyAny>> = arg_or("compose_multi_pass.passes", passes, Vec::new())?;
        let policy = multi_pass_policy(passes)?;
        let inner =
            sc_composer::compose_multi_pass(&request.inner, &policy, &mut sc_composer::NoopObserver)?;
        sc_composer::check_composed_output(&request.inner, &inner, true)?;
        Ok(PyComposeResult { inner })
    }

    #[pyfunction]
    #[pyo3(signature = (request, *, check_render=None, passes=None), text_signature = "(request, *, check_render=False, passes=None)")]
    fn validate(
        request: &Bound<'_, PyAny>,
        check_render: Option<&Bound<'_, PyAny>>,
        passes: Option<&Bound<'_, PyAny>>,
    ) -> PyValidationReport {
        let request: PyRef<'_, PyComposeRequest> = arg("validate.request", request)?;
        let check_render: bool = arg_or("validate.check_render", check_render, false)?;
        let passes: Option<Vec<Bound<'_, PyAny>>> = arg_opt("validate.passes", passes)?;
        let mut observer = sc_composer::NoopObserver;
        let policy = passes.map(multi_pass_policy).transpose()?;
        let mut inner = if let Some(policy) = &policy {
            sc_composer::validate_multi_pass(&request.inner, policy, &mut observer)
        } else {
            sc_composer::validate_with_observer(&request.inner, &mut observer)
        }?;
        if !check_render {
            return Ok(PyValidationReport {
                inner,
                check_state: None,
            });
        }
        let bound = policy
            .as_ref()
            .map(|policy| {
                policy
                    .bind_resolved(&request.inner, &mut sc_composer::NoopObserver)
                    .map_err(Fail::from)
            })
            .transpose()?;
        let check_state = sc_composer::checked_validate_report(
            bound.as_ref().unwrap_or(&request.inner),
            &inner,
            &mut observer,
            Vec::new(),
        )?;
        inner.ok = check_state.permits_emission();
        inner.warnings = check_state
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.severity == sc_composer::DiagnosticSeverity::Warning)
            .cloned()
            .collect();
        inner.errors = check_state
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.severity == sc_composer::DiagnosticSeverity::Error)
            .cloned()
            .collect();
        Ok(PyValidationReport {
            inner,
            check_state: Some(check_state.state().to_owned()),
        })
    }

    #[pyfunction]
    fn resolve_template_path(request: &Bound<'_, PyAny>) -> PyResolveResult {
        let request: PyRef<'_, PyComposeRequest> = arg("resolve_template_path.request", request)?;
        sc_composer::resolve_template_path(&request.inner)
            .map(|inner| PyResolveResult { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    fn resolve_profile(request: &Bound<'_, PyAny>) -> PyResolveResult {
        let request: PyRef<'_, PyComposeRequest> = arg("resolve_profile.request", request)?;
        sc_composer::resolve_profile(&request.inner)
            .map(|inner| PyResolveResult { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    fn render_template(template: &Bound<'_, PyAny>, context: &Bound<'_, PyAny>) -> String {
        let template: String = arg("render_template.template", template)?;
        sc_composer::render_template(
            &template,
            py_to_json_value_for("render_template.context", context)?,
        )
        .map_err(Fail::from)
    }

    /// Recover string values and format-specific provenance from a known template
    /// and render.
    #[pyfunction]
    #[pyo3(signature = (template, rendered, *, format=None, include=None, exclude=None), text_signature = "(template, rendered, *, format='xml', include=None, exclude=None)")]
    fn extract_variables(
        template: &Bound<'_, PyAny>,
        rendered: &Bound<'_, PyAny>,
        format: Option<&Bound<'_, PyAny>>,
        include: Option<&Bound<'_, PyAny>>,
        exclude: Option<&Bound<'_, PyAny>>,
    ) -> PyExtractionReport {
        let template: String = arg("extract_variables.template", template)?;
        let rendered: String = arg("extract_variables.rendered", rendered)?;
        let format: String = arg_or("extract_variables.format", format, "xml".to_owned())?;
        let format = parse_extract_format(&format)?;
        let include = crate::convert::extract_variable_names(
            "extract_variables.include",
            "extract_variables.include.item",
            include,
        )?;
        let exclude = crate::convert::extract_variable_names(
            "extract_variables.exclude",
            "extract_variables.exclude.item",
            exclude,
        )?;
        let request =
            sc_composer::ExtractRequest::new(&template, &rendered, format, &include, &exclude);
        sc_composer::extract(&request)
            .map(|inner| PyExtractionReport { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    fn render_loaded_template(request: &Bound<'_, PyAny>) -> PyRenderedArtifact {
        let request: PyRef<'_, PyLoadedTemplateRequest> =
            arg("render_loaded_template.request", request)?;
        let inner = sc_composer::render_loaded_template(request.inner.clone())?;
        let format = sc_composer::OutputFormat::from_template_path(Path::new(&inner.template_name));
        sc_composer::check_rendered_output(format, Path::new(&inner.template_name), &inner.rendered)
            .map_err(sc_composer::OutputCheckError::into_error)?;
        Ok(PyRenderedArtifact { inner })
    }

    #[pyfunction]
    fn parse_template_document(input: &Bound<'_, PyAny>) -> PyParsedTemplate {
        let input: String = arg("parse_template_document.input", input)?;
        sc_composer::parse_template_document(&input)
            .map(|inner| PyParsedTemplate { inner })
            .map_err(Fail::from)
    }

    /// Render a parsed multi-pass template from fully resolved per-pass contexts.
    ///
    /// This low-level helper still applies each pass header's frontmatter defaults
    /// beneath the caller-supplied per-pass context, matching the native
    /// `sc_composer::render_all()` behavior. Callers that want request/policy
    /// resolution, validation, and variable-source tracking should use
    /// `compose()` instead.
    #[pyfunction]
    fn render_all(parsed: &Bound<'_, PyAny>, contexts: &Bound<'_, PyAny>) -> String {
        let parsed: PyRef<'_, PyParsedTemplate> = arg("render_all.parsed", parsed)?;
        let contexts = extract_pass_contexts("render_all.contexts", contexts)?;
        sc_composer::render_all(&parsed.inner, &contexts).map_err(Fail::from)
    }

    #[pyfunction]
    #[pyo3(signature = (request, deployed_path, *, passes=None, builtin_vars=None), text_signature = "(request, deployed_path, *, passes=None, builtin_vars=())")]
    fn verify(
        request: &Bound<'_, PyAny>,
        deployed_path: &Bound<'_, PyAny>,
        passes: Option<&Bound<'_, PyAny>>,
        builtin_vars: Option<&Bound<'_, PyAny>>,
    ) -> PyVerifyResult {
        let request: PyRef<'_, PyComposeRequest> = arg("verify.request", request)?;
        let deployed_path: PathBuf = arg("verify.deployed_path", deployed_path)?;
        let passes: Option<Vec<Bound<'_, PyAny>>> = arg_opt("verify.passes", passes)?;
        let builtin_vars: Vec<(String, String)> =
            arg_or("verify.builtin_vars", builtin_vars, Vec::new())?;
        let mut inner = request.inner.clone();
        if let Some(passes) = passes {
            inner = multi_pass_policy(passes)?.bind_resolved(&inner, &mut sc_composer::NoopObserver)?;
        }
        sc_composer::apply_builtin_overrides(&mut inner, &builtin_vars)?;
        sc_composer::verify(&inner, deployed_path)
            .map(|inner| PyVerifyResult { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    #[pyo3(signature = (template_path, root, policy=None))]
    fn expand_includes(
        template_path: &Bound<'_, PyAny>,
        root: &Bound<'_, PyAny>,
        policy: Option<&Bound<'_, PyAny>>,
    ) -> PyExpandedTemplate {
        let py = template_path.py();
        let template_path: PathBuf = arg("expand_includes.template_path", template_path)?;
        let root: PathBuf = arg("expand_includes.root", root)?;
        let root = sc_composer::ConfiningRoot::new(root)?;
        let policy: Option<PyRef<'_, PyComposePolicy>> = arg_opt("expand_includes.policy", policy)?;
        let mut policy = policy
            .as_ref()
            .map_or_else(sc_composer::ComposePolicy::default, |policy| {
                policy.inner.clone()
            });
        crate::config::apply_config(py, &root, &mut policy)?;
        sc_composer::expand_includes(&template_path, &root, &policy)
            .map(|inner| PyExpandedTemplate { inner })
            .map_err(Fail::from)
    }

    /// Load configured allowed roots and their non-fatal warnings for a workspace.
    #[pyfunction]
    fn load_allowed_roots(start: &Bound<'_, PyAny>) -> PyEffectiveRoots {
        let start: PathBuf = arg("load_allowed_roots.start", start)?;
        let settings = sc_compose_config::load_from(&start)?;
        Ok(PyEffectiveRoots {
            roots: settings.allowed_roots,
            warnings: settings.warnings,
        })
    }

    /// Collect inline and environment variables using the CLI's precedence rules.
    #[pyfunction]
    #[pyo3(signature = (*, var=None, env_prefix=None, env=None), text_signature = "(*, var=(), env_prefix=None, env=None)")]
    fn collect_variables(
        py: Python<'_>,
        var: Option<&Bound<'_, PyAny>>,
        env_prefix: Option<&Bound<'_, PyAny>>,
        env: Option<&Bound<'_, PyAny>>,
    ) -> Py<PyAny> {
        let var: Vec<String> = arg_or("collect_variables.var", var, Vec::new())?;
        let env_prefix: Option<String> = arg_opt("collect_variables.env_prefix", env_prefix)?;
        let env: Option<BTreeMap<String, String>> = arg_opt("collect_variables.env", env)?;
        let entries = var
            .into_iter()
            .map(|entry| sc_composer::parse_variable_entry(&entry))
            .collect::<Result<Vec<_>, _>>()?;
        let environment = env.map_or_else(
            || std::env::vars_os().collect::<Vec<_>>(),
            |values| {
                values
                    .into_iter()
                    .map(|(key, value)| (OsString::from(key), OsString::from(value)))
                    .collect()
            },
        );
        let variables = sc_composer::collect_variables(
            std::iter::empty(),
            &entries,
            env_prefix.as_deref(),
            environment,
        )?;
        Ok(json_to_py(py, &variables)?)
    }

    /// Load and validate a variable file through the composer library.
    #[pyfunction]
    fn load_var_file(path: &Bound<'_, PyAny>) -> Py<PyAny> {
        let py = path.py();
        let path: PathBuf = arg("load_var_file.path", path)?;
        let variables = sc_composer::load_var_file(&path)?;
        Ok(json_to_py(py, &variables)?)
    }

    /// Initialize template literals from grouped pass-specific variables.
    #[pyfunction]
    #[pyo3(signature = (path, passes, *, force=None, dry_run=None), text_signature = "(path, passes, *, force=False, dry_run=False)")]
    fn template_init(
        path: &Bound<'_, PyAny>,
        passes: &Bound<'_, PyAny>,
        force: Option<&Bound<'_, PyAny>>,
        dry_run: Option<&Bound<'_, PyAny>>,
    ) -> PyFrontmatterInitResult {
        let path: PathBuf = arg("template_init.path", path)?;
        let force: bool = arg_or("template_init.force", force, false)?;
        let dry_run: bool = arg_or("template_init.dry_run", dry_run, false)?;
        let passes = extract_template_init_passes(passes)?;
        sc_composer::template_init(
            &path,
            &passes,
            sc_composer::TemplateInitOptions { force, dry_run },
        )
        .map(|inner| PyFrontmatterInitResult { inner })
        .map_err(Fail::from)
    }

    /// Write, append, or preview the output of a completed composition.
    #[pyfunction]
    #[pyo3(signature = (result, *, output=None, dry_run=None, append=None), text_signature = "(result, *, output=None, dry_run=False, append=False)")]
    fn write_composed(
        result: &Bound<'_, PyAny>,
        output: Option<&Bound<'_, PyAny>>,
        dry_run: Option<&Bound<'_, PyAny>>,
        append: Option<&Bound<'_, PyAny>>,
    ) -> PyWriteResult {
        let result: PyRef<'_, PyComposeResult> = arg("write_composed.result", result)?;
        let output: Option<PathBuf> = arg_opt("write_composed.output", output)?;
        let dry_run: bool = arg_or("write_composed.dry_run", dry_run, false)?;
        let append: bool = arg_or("write_composed.append", append, false)?;
        sc_composer::write_composed(
            &result.inner,
            output.as_deref(),
            sc_composer::WriteOptions { dry_run, append },
        )
        .map(|inner| PyWriteResult { inner })
        .map_err(Fail::from)
    }

    #[pyfunction]
    #[pyo3(signature = (path, force=None, dry_run=None), text_signature = "(path, force=False, dry_run=False)")]
    fn frontmatter_init(
        path: &Bound<'_, PyAny>,
        force: Option<&Bound<'_, PyAny>>,
        dry_run: Option<&Bound<'_, PyAny>>,
    ) -> PyFrontmatterInitResult {
        let path: PathBuf = arg("frontmatter_init.path", path)?;
        let force: bool = arg_or("frontmatter_init.force", force, false)?;
        let dry_run: bool = arg_or("frontmatter_init.dry_run", dry_run, false)?;
        sc_composer::frontmatter_init(path, force, dry_run)
            .map(|inner| PyFrontmatterInitResult { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    #[pyo3(signature = (root, dry_run=None), text_signature = "(root, dry_run=False)")]
    fn init_workspace(root: &Bound<'_, PyAny>, dry_run: Option<&Bound<'_, PyAny>>) -> PyInitResult {
        let root: PathBuf = arg("init_workspace.root", root)?;
        let dry_run: bool = arg_or("init_workspace.dry_run", dry_run, false)?;
        sc_composer::init_workspace(root, dry_run)
            .map(|inner| PyInitResult { inner })
            .map_err(Fail::from)
    }

    #[pyfunction]
    fn validate_input_value(value: &Bound<'_, PyAny>) -> Py<PyAny> {
        py_to_json_value_for("validate_input_value.value", value)?;
        Ok(value.py().None())
    }

    #[pyfunction]
    fn input_value_from_yaml(input: &Bound<'_, PyAny>, py: Python<'_>) -> Py<PyAny> {
        let input: String = arg("input_value_from_yaml.input", input)?;
        let value = sc_composer::var_file::parse_input_value_contents(&input)?;
        Ok(json_to_py(py, &value)?)
    }

    #[pyfunction]
    fn to_forward_slash(path: &Bound<'_, PyAny>) -> String {
        let path: PathBuf = arg("to_forward_slash.path", path)?;
        Ok(sc_composer::to_forward_slash(&path))
    }

    #[pyfunction]
    fn discover_tokens(text: &Bound<'_, PyAny>) -> Vec<PyVariableName> {
        let text: String = arg("discover_tokens.text", text)?;
        Ok(crate::wire::wrap(
            &sc_composer::discover_tokens(&text),
            |inner| PyVariableName { inner },
        ))
    }

    #[pyfunction]
    fn discover_tokens_with_brace_count(
        text: &Bound<'_, PyAny>,
        brace_count: &Bound<'_, PyAny>,
    ) -> Vec<PyVariableName> {
        let text: String = arg("discover_tokens_with_brace_count.text", text)?;
        let brace_count: usize = arg("discover_tokens_with_brace_count.brace_count", brace_count)?;
        Ok(crate::wire::wrap(
            &sc_composer::discover_tokens_with_brace_count(&text, brace_count),
            |inner| PyVariableName { inner },
        ))
    }

    #[pyfunction]
    fn discover_all_pass_tokens(parsed: &Bound<'_, PyAny>) -> BTreeMap<usize, Vec<PyVariableName>> {
        let parsed: PyRef<'_, PyParsedTemplate> = arg("discover_all_pass_tokens.parsed", parsed)?;
        Ok(sc_composer::discover_all_pass_tokens(&parsed.inner)
            .into_iter()
            .map(|(pass, tokens)| {
                (
                    pass,
                    crate::wire::wrap(&tokens, |inner| PyVariableName { inner }),
                )
            })
            .collect())
    }

}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<PyLintReport>()?;
    module.add_function(wrap_pyfunction!(lint_templates, module)?)?;
    module.add_function(wrap_pyfunction!(compose, module)?)?;
    module.add("compose_file", module.getattr("compose")?)?;
    module.add_function(wrap_pyfunction!(compose_multi_pass, module)?)?;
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
