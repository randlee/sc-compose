use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
use sc_composer::{
    ComposeResult, Diagnostic, ExpandedTemplate, ExtractionDiagnostic, ExtractionDiagnosticKind,
    ExtractionPathSegment, ExtractionReport, ExtractionSource, Frontmatter, FrontmatterInitResult,
    InitResult, JsonExtractionSource, JsonPathSegment, ParsedTemplate, RawExtractionSource,
    RawPathSegment, RenderedArtifact, Renderer, ResolveResult, TomlExtractionSource,
    TomlPathSegment, ValidationReport, VerifyResult, XmlExtractionSource, XmlPathSegment,
    YamlExtractionSource, YamlPathSegment,
};

use crate::convert::{json_to_py, path_strings, validated_input_value, wrap_all};
use crate::enums::enum_string;
use crate::errors::{config_error, render_error_to_pyerr};
use crate::types::PyVariableName;
use crate::types::policy::python_bool_repr;

fn extraction_diagnostic_kind_str(kind: ExtractionDiagnosticKind) -> &'static str {
    match kind {
        ExtractionDiagnosticKind::Unsupported => "unsupported",
        ExtractionDiagnosticKind::Ambiguous => "ambiguous",
        ExtractionDiagnosticKind::NotObserved => "not_observed",
        ExtractionDiagnosticKind::Malformed => "malformed",
    }
}

fn extraction_source_kind_str(source: &ExtractionSource) -> &'static str {
    match source {
        ExtractionSource::Xml(XmlExtractionSource::Attribute { .. }) => "attribute",
        ExtractionSource::Xml(XmlExtractionSource::TextNode) => "text_node",
        ExtractionSource::Xml(XmlExtractionSource::ElementContent) => "element_content",
        ExtractionSource::Json(JsonExtractionSource::StringValue)
        | ExtractionSource::Toml(TomlExtractionSource::StringValue) => "string_value",
        ExtractionSource::Yaml(YamlExtractionSource::StringScalar) => "string_scalar",
        ExtractionSource::Raw(RawExtractionSource::TextSpan) => "text_span",
    }
}

fn xml_path_segment_kind_str(segment: &ExtractionPathSegment) -> &'static str {
    match segment {
        ExtractionPathSegment::Xml(XmlPathSegment::Element { .. }) => "element",
        ExtractionPathSegment::Xml(XmlPathSegment::Attribute { .. }) => "attribute",
        ExtractionPathSegment::Json(JsonPathSegment::ObjectKey { .. }) => "object_key",
        ExtractionPathSegment::Json(JsonPathSegment::ArrayIndex { .. })
        | ExtractionPathSegment::Toml(TomlPathSegment::ArrayIndex { .. }) => "array_index",
        ExtractionPathSegment::Yaml(YamlPathSegment::MappingKey { .. }) => "mapping_key",
        ExtractionPathSegment::Yaml(YamlPathSegment::SequenceIndex { .. }) => "sequence_index",
        ExtractionPathSegment::Toml(TomlPathSegment::TableKey { .. }) => "table_key",
        ExtractionPathSegment::Raw(RawPathSegment { .. }) => "text_span",
    }
}

#[pyclass(name = "Diagnostic")]
#[derive(Clone, Debug)]
pub(crate) struct PyDiagnostic {
    pub(crate) inner: Diagnostic,
}

#[pymethods]
impl PyDiagnostic {
    #[getter]
    fn severity(&self) -> String {
        enum_string(self.inner.severity)
    }

    #[getter]
    fn code(&self) -> String {
        self.inner.code.as_str().to_owned()
    }

    #[getter]
    fn message(&self) -> String {
        self.inner.message.clone()
    }

    #[getter]
    fn path(&self) -> Option<String> {
        self.inner
            .path
            .as_ref()
            .map(|path| path.display().to_string())
    }

    #[getter]
    fn line(&self) -> Option<usize> {
        self.inner.line
    }

    #[getter]
    fn column(&self) -> Option<usize> {
        self.inner.column
    }

    #[getter]
    fn include_chain(&self) -> Vec<String> {
        path_strings(&self.inner.include_chain)
    }
}

#[pyclass(name = "ExtractionDiagnostic")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionDiagnostic {
    pub(crate) inner: ExtractionDiagnostic,
}

#[pymethods]
impl PyExtractionDiagnostic {
    #[getter]
    fn code(&self) -> String {
        self.inner.code.as_str().to_owned()
    }

    #[getter]
    fn kind(&self) -> &'static str {
        extraction_diagnostic_kind_str(self.inner.kind)
    }

    #[getter]
    fn message(&self) -> String {
        self.inner.message.clone()
    }

    #[getter]
    fn occurrence(&self) -> Option<usize> {
        self.inner.occurrence.map(|index| index.0)
    }

    fn __repr__(&self) -> String {
        format!(
            "ExtractionDiagnostic(code={:?}, kind={:?}, message={:?}, occurrence={:?})",
            self.inner.code.as_str(),
            extraction_diagnostic_kind_str(self.inner.kind),
            self.inner.message,
            self.inner.occurrence.map(|index| index.0),
        )
    }
}

#[pyclass(name = "ExtractionSource")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionSource {
    pub(crate) inner: ExtractionSource,
}

#[pymethods]
impl PyExtractionSource {
    #[getter]
    fn kind(&self) -> &'static str {
        extraction_source_kind_str(&self.inner)
    }

    #[getter]
    fn name(&self) -> Option<String> {
        match &self.inner {
            ExtractionSource::Xml(XmlExtractionSource::Attribute { name }) => Some(name.clone()),
            ExtractionSource::Xml(
                XmlExtractionSource::TextNode | XmlExtractionSource::ElementContent,
            )
            | ExtractionSource::Json(JsonExtractionSource::StringValue)
            | ExtractionSource::Yaml(YamlExtractionSource::StringScalar)
            | ExtractionSource::Toml(TomlExtractionSource::StringValue)
            | ExtractionSource::Raw(RawExtractionSource::TextSpan) => None,
        }
    }

    fn __repr__(&self) -> String {
        let name = self
            .name()
            .map_or_else(String::new, |name| format!(", name={name:?}"));
        format!("ExtractionSource(kind='{}'{name})", self.kind())
    }
}

#[pyclass(name = "ExtractionPathSegment")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionPathSegment {
    pub(crate) inner: ExtractionPathSegment,
}

#[pymethods]
impl PyExtractionPathSegment {
    #[getter]
    fn kind(&self) -> &'static str {
        xml_path_segment_kind_str(&self.inner)
    }

    #[getter]
    fn name(&self) -> String {
        match &self.inner {
            ExtractionPathSegment::Xml(
                XmlPathSegment::Element { name, .. } | XmlPathSegment::Attribute { name },
            ) => name.clone(),
            ExtractionPathSegment::Json(JsonPathSegment::ObjectKey { key })
            | ExtractionPathSegment::Yaml(YamlPathSegment::MappingKey { key })
            | ExtractionPathSegment::Toml(TomlPathSegment::TableKey { key }) => key.clone(),
            ExtractionPathSegment::Json(JsonPathSegment::ArrayIndex { index })
            | ExtractionPathSegment::Yaml(YamlPathSegment::SequenceIndex { index })
            | ExtractionPathSegment::Toml(TomlPathSegment::ArrayIndex { index }) => {
                index.to_string()
            }
            ExtractionPathSegment::Raw(RawPathSegment { .. }) => "text_span".to_owned(),
        }
    }

    #[getter]
    fn ordinal(&self) -> Option<usize> {
        match &self.inner {
            ExtractionPathSegment::Xml(XmlPathSegment::Element { ordinal, .. }) => Some(*ordinal),
            ExtractionPathSegment::Xml(XmlPathSegment::Attribute { .. })
            | ExtractionPathSegment::Json(JsonPathSegment::ObjectKey { .. })
            | ExtractionPathSegment::Yaml(YamlPathSegment::MappingKey { .. })
            | ExtractionPathSegment::Toml(TomlPathSegment::TableKey { .. })
            | ExtractionPathSegment::Raw(RawPathSegment { .. }) => None,
            ExtractionPathSegment::Json(JsonPathSegment::ArrayIndex { index })
            | ExtractionPathSegment::Yaml(YamlPathSegment::SequenceIndex { index })
            | ExtractionPathSegment::Toml(TomlPathSegment::ArrayIndex { index }) => Some(*index),
        }
    }

    #[getter]
    fn byte_start(&self) -> Option<usize> {
        match &self.inner {
            ExtractionPathSegment::Raw(RawPathSegment { byte_start, .. }) => Some(*byte_start),
            _ => None,
        }
    }

    #[getter]
    fn byte_end(&self) -> Option<usize> {
        match &self.inner {
            ExtractionPathSegment::Raw(RawPathSegment { byte_end, .. }) => Some(*byte_end),
            _ => None,
        }
    }

    #[getter]
    fn line(&self) -> Option<usize> {
        match &self.inner {
            ExtractionPathSegment::Raw(RawPathSegment { line, .. }) => Some(*line),
            _ => None,
        }
    }

    #[getter]
    fn column(&self) -> Option<usize> {
        match &self.inner {
            ExtractionPathSegment::Raw(RawPathSegment { column, .. }) => Some(*column),
            _ => None,
        }
    }

    fn __repr__(&self) -> String {
        let kind = self.kind();
        let mut fields = Vec::new();
        if let Some(start) = self.byte_start() {
            fields.push(format!("byte_start={start}"));
            fields.push(format!("byte_end={}", self.byte_end().unwrap()));
            fields.push(format!("line={}", self.line().unwrap()));
            fields.push(format!("column={}", self.column().unwrap()));
        } else {
            if kind == "element" || self.ordinal().is_none() {
                fields.push(format!("name={:?}", self.name()));
            }
            if let Some(ordinal) = self.ordinal() {
                fields.push(format!("ordinal={ordinal}"));
            }
        }
        format!(
            "ExtractionPathSegment(kind='{kind}', {})",
            fields.join(", ")
        )
    }
}

#[pyclass(name = "ExtractionOccurrence")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionOccurrence {
    pub(crate) inner: sc_composer::ExtractionOccurrence<ExtractionPathSegment, ExtractionSource>,
}

#[pymethods]
impl PyExtractionOccurrence {
    #[getter]
    fn variable(&self) -> String {
        self.inner.variable.to_string()
    }

    #[getter]
    fn path(&self) -> Vec<PyExtractionPathSegment> {
        wrap_all(&self.inner.path)
    }

    #[getter]
    fn source(&self) -> PyExtractionSource {
        PyExtractionSource {
            inner: self.inner.source.clone(),
        }
    }

    #[getter]
    fn rendered_text(&self) -> Option<String> {
        self.inner.rendered_text.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "ExtractionOccurrence(variable={:?}, path_len={}, source={}, rendered_text={:?})",
            self.inner.variable.as_str(),
            self.inner.path.len(),
            extraction_source_kind_str(&self.inner.source),
            self.inner.rendered_text,
        )
    }
}

#[pyclass(name = "ExtractionReport")]
#[derive(Clone, Debug)]
pub(crate) struct PyExtractionReport {
    pub(crate) inner: ExtractionReport<ExtractionPathSegment, ExtractionSource>,
}

#[pymethods]
impl PyExtractionReport {
    #[getter]
    fn values(&self) -> BTreeMap<String, String> {
        self.inner
            .values
            .iter()
            .map(|(variable, value)| (variable.to_string(), value.clone()))
            .collect()
    }

    #[getter]
    fn occurrences(&self) -> Vec<PyExtractionOccurrence> {
        wrap_all(&self.inner.occurrences)
    }

    #[getter]
    fn confidence(&self) -> f64 {
        self.inner.confidence
    }

    #[getter]
    fn diagnostics(&self) -> Vec<PyExtractionDiagnostic> {
        wrap_all(&self.inner.diagnostics)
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

#[pyclass(name = "ResolveResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyResolveResult {
    pub(crate) inner: ResolveResult,
}

#[pymethods]
impl PyResolveResult {
    #[getter]
    fn resolved_path(&self) -> String {
        self.inner.resolved_path.display().to_string()
    }

    #[getter]
    fn attempted_paths(&self) -> Vec<String> {
        path_strings(&self.inner.attempted_paths)
    }

    #[getter]
    fn ambiguity_candidates(&self) -> Vec<String> {
        path_strings(&self.inner.ambiguity_candidates)
    }
}

#[pyclass(name = "ComposeResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyComposeResult {
    pub(crate) inner: ComposeResult,
}

#[pymethods]
impl PyComposeResult {
    #[getter]
    fn rendered_text(&self) -> String {
        self.inner.rendered_text.clone()
    }

    #[getter]
    fn resolved_files(&self) -> Vec<String> {
        path_strings(&self.inner.resolved_files)
    }

    #[getter]
    fn resolve_result(&self) -> PyResolveResult {
        PyResolveResult {
            inner: self.inner.resolve_result.clone(),
        }
    }

    #[getter]
    fn warnings(&self) -> Vec<PyDiagnostic> {
        wrap_all(&self.inner.warnings)
    }

    #[getter]
    fn variable_sources(&self) -> BTreeMap<String, String> {
        self.inner
            .variable_sources
            .iter()
            .map(|(key, value)| (key.to_string(), enum_string(value)))
            .collect()
    }

    #[getter]
    fn composition_sha256(&self) -> Option<String> {
        self.inner
            .composition_fingerprint
            .as_ref()
            .map(|fingerprint| fingerprint.source_sha.to_hex())
    }
}

#[pyclass(name = "ValidationReport")]
#[derive(Clone, Debug)]
pub(crate) struct PyValidationReport {
    pub(crate) inner: ValidationReport,
}

#[pymethods]
impl PyValidationReport {
    #[getter]
    fn ok(&self) -> bool {
        self.inner.ok
    }

    #[getter]
    fn warnings(&self) -> Vec<PyDiagnostic> {
        wrap_all(&self.inner.warnings)
    }

    #[getter]
    fn errors(&self) -> Vec<PyDiagnostic> {
        wrap_all(&self.inner.errors)
    }

    #[getter]
    fn resolve_result(&self) -> PyResolveResult {
        PyResolveResult {
            inner: self.inner.resolve_result.clone(),
        }
    }
}

#[pyclass(name = "RenderedArtifact")]
#[derive(Clone, Debug)]
pub(crate) struct PyRenderedArtifact {
    pub(crate) inner: RenderedArtifact,
}

#[pymethods]
impl PyRenderedArtifact {
    #[getter]
    fn rendered(&self) -> String {
        self.inner.rendered.clone()
    }

    #[getter]
    fn template_name(&self) -> String {
        self.inner.template_name.clone()
    }
}

#[pyclass(name = "Frontmatter")]
#[derive(Clone, Debug)]
pub(crate) struct PyFrontmatter {
    pub(crate) inner: Frontmatter,
}

#[pymethods]
impl PyFrontmatter {
    #[getter]
    fn pass_number(&self) -> u8 {
        self.inner.pass_number()
    }

    #[getter]
    fn required_variables(&self) -> Vec<PyVariableName> {
        wrap_all(self.inner.required_variables())
    }

    #[getter]
    fn defaults(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let dict = PyDict::new(py);
        for (key, value) in self.inner.defaults() {
            dict.set_item(key.as_str(), json_to_py(py, value)?)?;
        }
        Ok(dict.into_any().unbind())
    }

    #[getter]
    fn metadata(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        let dict = PyDict::new(py);
        for (key, value) in self.inner.metadata() {
            dict.set_item(
                key,
                json_to_py(
                    py,
                    &value.to_json_value().map_err(|error| {
                        config_error(error.to_string(), Some("ERR_CONFIG_PARSE"))
                    })?,
                )?,
            )?;
        }
        Ok(dict.into_any().unbind())
    }

    #[getter]
    fn diagnostics(&self) -> Vec<PyDiagnostic> {
        wrap_all(self.inner.diagnostics())
    }
}

#[pyclass(name = "ParsedTemplate")]
#[derive(Clone, Debug)]
pub(crate) struct PyParsedTemplate {
    pub(crate) inner: ParsedTemplate,
}

#[pymethods]
impl PyParsedTemplate {
    #[getter]
    fn frontmatter(&self) -> Option<PyFrontmatter> {
        self.inner
            .frontmatter()
            .cloned()
            .map(|inner| PyFrontmatter { inner })
    }

    #[getter]
    fn passes(&self) -> Vec<PyFrontmatter> {
        wrap_all(self.inner.passes())
    }

    #[getter]
    fn body(&self) -> String {
        self.inner.body().to_owned()
    }
}

#[pyclass(name = "ExpandedTemplate")]
#[derive(Clone, Debug)]
pub(crate) struct PyExpandedTemplate {
    pub(crate) inner: ExpandedTemplate,
}

#[pymethods]
impl PyExpandedTemplate {
    #[getter]
    fn text(&self) -> String {
        self.inner.text.clone()
    }

    #[getter]
    fn resolved_files(&self) -> Vec<String> {
        path_strings(&self.inner.resolved_files)
    }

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
            .map(|(path, frontmatters)| (path.display().to_string(), wrap_all(frontmatters)))
            .collect()
    }

    #[getter]
    fn include_chains(&self) -> BTreeMap<String, Vec<String>> {
        self.inner
            .include_chains
            .iter()
            .map(|(path, chain)| (path.display().to_string(), path_strings(chain)))
            .collect()
    }

    #[getter]
    fn composition_sha256(&self) -> Option<String> {
        self.inner
            .composition_fingerprint
            .as_ref()
            .map(|fingerprint| fingerprint.source_sha.to_hex())
    }
}

#[pyclass(name = "FrontmatterInitResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyFrontmatterInitResult {
    pub(crate) inner: FrontmatterInitResult,
}

#[pymethods]
impl PyFrontmatterInitResult {
    #[getter]
    fn target_path(&self) -> String {
        self.inner.target_path.display().to_string()
    }

    #[getter]
    fn frontmatter_text(&self) -> String {
        self.inner.frontmatter_text.clone()
    }

    #[getter]
    fn discovered_variables(&self) -> Vec<PyVariableName> {
        wrap_all(&self.inner.discovered_variables)
    }

    #[getter]
    fn changed(&self) -> bool {
        self.inner.changed
    }

    #[getter]
    fn would_change(&self) -> bool {
        self.inner.would_change
    }
}

#[pyclass(name = "InitResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyInitResult {
    pub(crate) inner: InitResult,
}

#[pymethods]
impl PyInitResult {
    #[getter]
    fn prompts_dir(&self) -> String {
        self.inner.prompts_dir.display().to_string()
    }

    #[getter]
    fn gitignore_updated(&self) -> bool {
        self.inner.gitignore_updated
    }

    #[getter]
    fn scanned_templates(&self) -> Vec<String> {
        path_strings(&self.inner.scanned_templates)
    }

    #[getter]
    fn recommendations(&self) -> Vec<PyDiagnostic> {
        wrap_all(&self.inner.recommendations)
    }

    #[getter]
    fn validation_passed(&self) -> bool {
        self.inner.validation_passed
    }
}

#[pyclass(name = "VerifyResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyVerifyResult {
    pub(crate) inner: VerifyResult,
}

#[pymethods]
impl PyVerifyResult {
    #[getter]
    fn clean(&self) -> bool {
        self.inner.clean
    }

    #[getter]
    fn resolved_template_path(&self) -> String {
        self.inner.resolved_template_path.display().to_string()
    }

    #[getter]
    fn deployed_path(&self) -> String {
        self.inner.deployed_path.display().to_string()
    }

    #[getter]
    fn rendered_text(&self) -> String {
        self.inner.rendered_text.clone()
    }

    #[getter]
    fn deployed_text(&self) -> String {
        self.inner.deployed_text.clone()
    }

    #[getter]
    fn diff(&self) -> Option<String> {
        self.inner.diff.clone()
    }

    #[getter]
    fn warnings(&self) -> Vec<PyDiagnostic> {
        wrap_all(&self.inner.warnings)
    }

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
    fn with_delimiters(_cls: &Bound<'_, PyType>, open: &str, close: &str) -> PyResult<Self> {
        Renderer::with_delimiters(open, close)
            .map(|inner| Self { inner })
            .map_err(render_error_to_pyerr)
    }

    fn render(&self, template: &str, context: &Bound<'_, PyAny>) -> PyResult<String> {
        self.inner
            .render(template, validated_input_value(context)?)
            .map_err(render_error_to_pyerr)
    }

    fn render_named(
        &self,
        name: &str,
        template: &str,
        context: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        self.inner
            .render_named(name, template, validated_input_value(context)?)
            .map_err(render_error_to_pyerr)
    }
}
