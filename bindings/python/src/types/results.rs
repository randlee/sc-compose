use crate::wire::display_paths;
use crate::wire::py_getters;
use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::PyType;
use sc_compose_config::{AllowedRoot, ConfigWarning};
use sc_composer::{
    ComposeResult, Diagnostic, ExpandedTemplate, ExtractionDiagnostic, ExtractionPathSegment,
    ExtractionReport, ExtractionSource, Frontmatter, FrontmatterInitResult, InitResult,
    ParsedTemplate, RawPathSegment, RenderedArtifact, Renderer, ResolveResult, ValidationReport,
    VerifyResult, display_path,
};

use crate::convert::{arg, json_to_py, py_to_json_value_for};
use crate::errors::guard;
use crate::types::PyVariableName;
use crate::types::policy::python_bool_repr;

/// Effective configuration roots and non-fatal configuration warnings.
#[pyclass(name = "EffectiveRoots")]
#[derive(Clone, Debug)]
pub(crate) struct PyEffectiveRoots {
    pub(crate) roots: Vec<AllowedRoot>,
    pub(crate) warnings: Vec<ConfigWarning>,
}

#[pymethods]
impl PyEffectiveRoots {
    #[getter]
    fn roots(&self) -> Vec<BTreeMap<String, String>> {
        self.roots.iter().map(AllowedRoot::fields).collect()
    }

    #[getter]
    fn warnings(&self) -> Vec<BTreeMap<String, String>> {
        self.warnings.iter().map(ConfigWarning::fields).collect()
    }
}

#[pyclass(name = "Diagnostic")]
#[derive(Clone, Debug)]
pub(crate) struct PyDiagnostic {
    pub(crate) inner: Diagnostic,
}

py_getters! {
    PyDiagnostic {
        severity => enum,
        code => wire,
        message: String => clone,
        path => opt_path,
        line: Option<usize> => copy,
        column: Option<usize> => copy,
        include_chain => paths,
    }
}

#[pyclass(name = "ExtractionDiagnostic")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionDiagnostic {
    pub(crate) inner: ExtractionDiagnostic,
}

py_getters! {
    PyExtractionDiagnostic {
        code => wire,
        kind => enum,
        message: String => clone,
    }
    extra {
        #[getter]
        fn occurrence(&self) -> Option<usize> {
            self.inner.occurrence.map(|index| index.0)
        }

        fn __repr__(&self) -> String {
            format!(
                "ExtractionDiagnostic(code={:?}, kind={:?}, message={:?}, occurrence={:?})",
                self.inner.code.wire(),
                crate::wire::enum_string(self.inner.kind),
                self.inner.message,
                self.inner.occurrence.map(|index| index.0),
            )
        }
    }
}

#[pyclass(name = "ExtractionSource")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionSource {
    pub(crate) inner: ExtractionSource,
}

py_getters! {
    PyExtractionSource {
        kind: &'static str => method(kind),
    }
    extra {
        #[getter]
        fn name(&self) -> Option<String> {
            self.inner.name().map(str::to_owned)
        }

        fn __repr__(&self) -> String {
            let kind = self.kind();
            match self.name() {
                Some(name) => format!("ExtractionSource(kind='{kind}', name={name:?})"),
                None => format!("ExtractionSource(kind='{kind}')"),
            }
        }
    }
}

#[pyclass(name = "ExtractionPathSegment")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionPathSegment {
    pub(crate) inner: ExtractionPathSegment,
}

impl PyExtractionPathSegment {
    fn raw(&self) -> Option<&RawPathSegment> {
        match &self.inner {
            ExtractionPathSegment::Raw(raw) => Some(raw),
            _ => None,
        }
    }
}

py_getters! {
    PyExtractionPathSegment {
        kind: &'static str => method(kind),
        ordinal: Option<usize> => method(ordinal),
    }
    extra {
        #[getter]
        fn name(&self) -> String {
            self.inner.name().map_or_else(
                || {
                    self.inner
                        .ordinal()
                        .map_or_else(|| "text_span".to_owned(), |index| index.to_string())
                },
                str::to_owned,
            )
        }

        #[getter]
        fn byte_start(&self) -> Option<usize> {
            self.raw().map(|raw| raw.byte_start)
        }

        #[getter]
        fn byte_end(&self) -> Option<usize> {
            self.raw().map(|raw| raw.byte_end)
        }

        #[getter]
        fn line(&self) -> Option<usize> {
            self.raw().map(|raw| raw.line)
        }

        #[getter]
        fn column(&self) -> Option<usize> {
            self.raw().map(|raw| raw.column)
        }

        fn __repr__(&self) -> String {
            let kind = self.kind();
            if let Some(RawPathSegment {
                byte_start,
                byte_end,
                line,
                column,
            }) = self.raw()
            {
                return format!(
                    "ExtractionPathSegment(kind='{kind}', byte_start={byte_start}, byte_end={byte_end}, line={line}, column={column})"
                );
            }
            match (kind, self.ordinal()) {
                ("element", Some(ordinal)) => format!(
                    "ExtractionPathSegment(kind='{kind}', name={:?}, ordinal={ordinal})",
                    self.name()
                ),
                (_, Some(ordinal)) => {
                    format!("ExtractionPathSegment(kind='{kind}', ordinal={ordinal})")
                }
                (_, None) => format!(
                    "ExtractionPathSegment(kind='{kind}', name={:?})",
                    self.name()
                ),
            }
        }
    }
}

#[pyclass(name = "ExtractionOccurrence")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionOccurrence {
    pub(crate) inner: sc_composer::ExtractionOccurrence<ExtractionPathSegment, ExtractionSource>,
}

py_getters! {
    PyExtractionOccurrence {
        path => wrap(PyExtractionPathSegment),
        source => wrap_one(PyExtractionSource),
        rendered_text: Option<String> => clone,
    }
    extra {
        #[getter]
        fn variable(&self) -> String {
            self.inner.variable.to_string()
        }

        fn __repr__(&self) -> String {
            format!(
                "ExtractionOccurrence(variable={:?}, path_len={}, source={}, rendered_text={:?})",
                self.inner.variable.as_str(),
                self.inner.path.len(),
                self.inner.source.kind(),
                self.inner.rendered_text,
            )
        }
    }
}

#[pyclass(name = "ExtractionReport")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionReport {
    pub(crate) inner: ExtractionReport<ExtractionPathSegment, ExtractionSource>,
}

py_getters! {
    PyExtractionReport {
        occurrences => wrap(PyExtractionOccurrence),
        confidence: f64 => copy,
        diagnostics => wrap(PyExtractionDiagnostic),
    }
    extra {
        #[getter]
        fn values(&self) -> BTreeMap<String, String> {
            self.inner
                .values
                .iter()
                .map(|(variable, value)| (variable.to_string(), value.clone()))
                .collect()
        }

        fn __repr__(&self) -> String {
            format!(
                "ExtractionReport(values={}, occurrences={}, confidence={}, diagnostics={})",
                self.inner.values.len(),
                self.inner.occurrences.len(),
                self.inner.confidence,
                self.inner.diagnostics.len(),
            )
        }
    }
}

#[pyclass(name = "ResolveResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyResolveResult {
    pub(crate) inner: ResolveResult,
}

py_getters! {
    PyResolveResult {
        resolved_path => path,
        attempted_paths => paths,
        ambiguity_candidates => paths,
    }
}

#[pyclass(name = "ComposeResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposeResult {
    pub(crate) inner: ComposeResult,
}

py_getters! {
    PyComposeResult {
        rendered_text: String => clone,
        resolved_files => paths,
        resolve_result => wrap_one(PyResolveResult),
        warnings => wrap(PyDiagnostic),
        composition_sha256 => composition_sha,
    }
    extra {
        #[getter]
        fn variable_sources(&self) -> BTreeMap<String, String> {
            self.inner
                .variable_sources
                .iter()
                .map(|(key, value)| (key.to_string(), crate::wire::enum_string(value)))
                .collect()
        }
    }
}

#[pyclass(name = "ValidationReport")]
#[derive(Clone, Debug)]
pub(crate) struct PyValidationReport {
    pub(crate) inner: ValidationReport,
    pub(crate) check_state: Option<String>,
}

py_getters! {
    PyValidationReport {
        ok: bool => copy,
        warnings => wrap(PyDiagnostic),
        errors => wrap(PyDiagnostic),
        resolve_result => wrap_one(PyResolveResult),
    }
    extra {
        #[getter]
        fn check_state(&self) -> Option<String> {
            self.check_state.clone()
        }
    }
}

#[pyclass(name = "RenderedArtifact")]
#[derive(Clone, Debug)]
pub(crate) struct PyRenderedArtifact {
    pub(crate) inner: RenderedArtifact,
}

py_getters! {
    PyRenderedArtifact {
        rendered: String => clone,
        template_name: String => clone,
    }
}

#[pyclass(name = "Frontmatter")]
#[derive(Clone, Debug)]
pub(crate) struct PyFrontmatter {
    pub(crate) inner: Frontmatter,
}

py_getters! {
    PyFrontmatter {
        pass_number: u8 => method(pass_number),
        required_variables => method(wrap(PyVariableName)),
        diagnostics => method(wrap(PyDiagnostic)),
    }
    extra {
        #[getter]
        fn defaults(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
            json_to_py(py, self.inner.defaults())
        }

        #[getter]
        fn metadata(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
            json_to_py(py, self.inner.metadata())
        }
    }
}

#[pyclass(name = "ParsedTemplate")]
#[derive(Clone, Debug)]
pub(crate) struct PyParsedTemplate {
    pub(crate) inner: ParsedTemplate,
}

py_getters! {
    PyParsedTemplate {
        frontmatter => method(opt_wrap(PyFrontmatter)),
        passes => method(wrap(PyFrontmatter)),
        body: String => method(body, owned),
    }
}

#[pyclass(name = "ExpandedTemplate")]
#[derive(Clone, Debug)]
pub(crate) struct PyExpandedTemplate {
    pub(crate) inner: ExpandedTemplate,
}

py_getters! {
    PyExpandedTemplate {
        text: String => clone,
        resolved_files => paths,
        composition_sha256 => composition_sha,
    }
    extra {
        /// Return the legacy single-frontmatter view for each expanded file.
        ///
        /// This preserves the pre-multi-pass Python shape by returning only the
        /// outermost frontmatter block for each file. Use `frontmatter_passes`
        /// when callers need the full stacked-header data.
        #[getter]
        fn frontmatters(&self) -> Vec<(String, Option<PyFrontmatter>)> {
            self.inner
                .frontmatters
                .iter()
                .map(|(path, frontmatter)| {
                    (
                        path.display().to_string(),
                        frontmatter
                            .first()
                            .cloned()
                            .map(|inner| PyFrontmatter { inner }),
                    )
                })
                .collect()
        }

        /// Return every parsed frontmatter block for each expanded file.
        #[getter]
        fn frontmatter_passes(&self) -> Vec<(String, Vec<PyFrontmatter>)> {
            self.inner
                .frontmatters
                .iter()
                .map(|(path, frontmatters)| {
                    (
                        path.display().to_string(),
                        crate::wire::wrap(frontmatters, |inner| PyFrontmatter { inner }),
                    )
                })
                .collect()
        }

        #[getter]
        fn include_chains(&self) -> BTreeMap<String, Vec<String>> {
            self.inner
                .include_chains
                .iter()
                .map(|(path, chain)| (path.display().to_string(), display_paths(chain)))
                .collect()
        }
    }
}

#[pyclass(name = "FrontmatterInitResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyFrontmatterInitResult {
    pub(crate) inner: FrontmatterInitResult,
}

#[pyclass(name = "WriteResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyWriteResult {
    pub(crate) inner: sc_composer::WriteResult,
}

py_getters! {
    PyWriteResult {
        output_path => opt_path,
        bytes_written: Option<usize> => copy,
        would_change: Option<bool> => copy,
        appended: bool => copy,
    }
}

py_getters! {
    PyFrontmatterInitResult {
        frontmatter_text: String => clone,
        discovered_variables => wrap(PyVariableName),
        changed: bool => copy,
        would_change: bool => copy,
    }
    extra {
        #[getter]
        fn target_path(&self) -> String {
            display_path(&self.inner.target_path).display().to_string()
        }
    }
}

#[pyclass(name = "InitResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyInitResult {
    pub(crate) inner: InitResult,
}

py_getters! {
    PyInitResult {
        prompts_dir => path,
        gitignore_updated: bool => copy,
        scanned_templates => paths,
        recommendations => wrap(PyDiagnostic),
        validation_passed: bool => copy,
    }
}

#[pyclass(name = "VerifyResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyVerifyResult {
    pub(crate) inner: VerifyResult,
}

py_getters! {
    PyVerifyResult {
        clean: bool => copy,
        resolved_template_path => path,
        deployed_path => path,
        rendered_text: String => clone,
        deployed_text: String => clone,
        diff: Option<String> => clone,
        warnings => wrap(PyDiagnostic),
    }
    extra {
        fn __repr__(&self) -> String {
            format!(
                "VerifyResult(clean={}, resolved_template_path={:?}, deployed_path={:?}, diff={})",
                python_bool_repr(self.inner.clean),
                self.inner.resolved_template_path.display().to_string(),
                self.inner.deployed_path.display().to_string(),
                python_bool_repr(self.inner.diff.is_some()),
            )
        }
    }
}

#[pyclass(name = "Renderer")]
#[derive(Debug)]
pub(crate) struct PyRenderer {
    pub(crate) inner: Renderer,
}

#[pymethods]
impl PyRenderer {
    #[new]
    fn new() -> Self {
        Self {
            inner: Renderer::new(),
        }
    }

    #[classmethod]
    fn with_delimiters(
        _cls: &Bound<'_, PyType>,
        open: &Bound<'_, PyAny>,
        close: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let open: String = arg("Renderer.with_delimiters.open", open)?;
            let close: String = arg("Renderer.with_delimiters.close", close)?;
            let inner = Renderer::with_delimiters(
                &open,
                &close,
                sc_composer::TemplateEscapeMode::Json(sc_composer::JsonEscapeMode::Auto),
            )?;
            Ok(Self { inner })
        })
    }

    fn render(
        &self,
        template: &Bound<'_, PyAny>,
        context: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let template: String = arg("Renderer.render.template", template)?;
            let context = py_to_json_value_for("Renderer.render.context", context)?;
            Ok(self.inner.render(&template, context)?)
        })
    }

    fn render_named(
        &self,
        name: &Bound<'_, PyAny>,
        template: &Bound<'_, PyAny>,
        context: &Bound<'_, PyAny>,
    ) -> PyResult<Py<PyAny>> {
        guard(|| {
            let name: String = arg("Renderer.render_named.name", name)?;
            let template: String = arg("Renderer.render_named.template", template)?;
            let context = py_to_json_value_for("Renderer.render_named.context", context)?;
            Ok(self.inner.render_named(&name, &template, context)?)
        })
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::*;
    use pyo3::types::{PyDict, PyString};

    #[test]
    fn renderer_returns_library_document_and_success_value() {
        Python::initialize();
        Python::attach(|py| {
            let renderer = PyRenderer::new();
            let invalid = PyString::new(py, "{% if %}");
            let context = PyDict::new(py);
            let result = renderer.render(invalid.as_any(), context.as_any()).unwrap();
            let expected: serde_json::Value = serde_json::from_str(
                &Renderer::new()
                    .render("{% if %}", serde_json::json!({}))
                    .unwrap_err()
                    .to_json(),
            )
            .unwrap();
            assert_eq!(crate::wire::error_document(py, &result).unwrap(), expected);
            let valid = PyString::new(py, "hello");
            let result = renderer.render(valid.as_any(), context.as_any()).unwrap();
            assert_eq!(result.bind(py).extract::<String>().unwrap(), "hello");
        });
    }

    #[test]
    fn renderer_named_and_delimiters_return_expected_outcomes() {
        Python::initialize();
        Python::attach(|py| {
            let bad = 1_i32.into_pyobject(py).unwrap().into_any();
            let open = PyString::new(py, "{{");
            let close = PyString::new(py, "}}");
            let cls = py.get_type::<PyRenderer>();
            let actual = PyRenderer::with_delimiters(&cls, &bad, close.as_any()).unwrap();
            assert_eq!(
                crate::wire::error_document(py, &actual).unwrap()["code"],
                "ERR_ARGUMENT"
            );
            let actual = PyRenderer::with_delimiters(&cls, open.as_any(), close.as_any()).unwrap();
            assert!(actual.bind(py).is_instance_of::<PyRenderer>());
            let renderer = PyRenderer::new();
            let ctx = PyDict::new(py);
            let actual = renderer
                .render_named(&bad, open.as_any(), ctx.as_any())
                .unwrap();
            assert_eq!(
                crate::wire::error_document(py, &actual).unwrap()["code"],
                "ERR_ARGUMENT"
            );
        });
    }
}
