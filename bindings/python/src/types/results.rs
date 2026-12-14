use std::collections::BTreeMap;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyType};
use sc_compose_config::{AllowedRoot, ConfigWarning, SettingSource};
use sc_composer::{
    ComposeResult, Diagnostic, ExpandedTemplate, ExtractionDiagnostic, ExtractionDiagnosticKind,
    ExtractionPathSegment, ExtractionReport, ExtractionSource, Frontmatter, FrontmatterInitResult,
    InitResult, JsonExtractionSource, JsonPathSegment, ParsedTemplate, RawExtractionSource,
    RawPathSegment, RenderedArtifact, Renderer, ResolveResult, TomlExtractionSource,
    TomlPathSegment, ValidationReport, VerifyResult, XmlExtractionSource, XmlPathSegment,
    YamlExtractionSource, YamlPathSegment,
};

use crate::convert::{extract_json_context, json_to_py};
use crate::enums::{diagnostic_severity_str, variable_source_str};
use crate::errors::{config_error, render_error_to_pyerr};
use crate::types::PyVariableName;
use crate::types::policy::python_bool_repr;

/// Effective configuration roots and non-fatal configuration warnings.
#[pyclass(name = "EffectiveRoots")]
#[derive(Clone, Debug)]
pub(crate) struct PyEffectiveRoots {
    pub(crate) roots: Vec<AllowedRoot>,
    pub(crate) warnings: Vec<ConfigWarning>,
}

fn setting_source_name(source: &SettingSource) -> String {
    match source {
        SettingSource::BuiltIn => "built_in".to_owned(),
        SettingSource::DropIn(path) => format!("drop_in:{}", path.display()),
        SettingSource::User(path) => format!("user:{}", path.display()),
        SettingSource::Project(path) => format!("project:{}", path.display()),
        SettingSource::Local(path) => format!("local:{}", path.display()),
        SettingSource::Env(name) => format!("env:{name}"),
    }
}

#[pymethods]
impl PyEffectiveRoots {
    #[getter]
    fn roots(&self) -> Vec<BTreeMap<String, String>> {
        self.roots
            .iter()
            .map(|root| {
                BTreeMap::from([
                    ("name".to_owned(), root.name.clone()),
                    ("path".to_owned(), root.path.display().to_string()),
                    ("source".to_owned(), setting_source_name(&root.source)),
                ])
            })
            .collect()
    }

    #[getter]
    fn warnings(&self) -> Vec<BTreeMap<String, String>> {
        self.warnings
            .iter()
            .map(|warning| {
                BTreeMap::from([
                    ("code".to_owned(), warning.code().to_owned()),
                    ("message".to_owned(), format!("{warning:?}")),
                ])
            })
            .collect()
    }
}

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
        diagnostic_severity_str(self.inner.severity).to_owned()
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
        self.inner
            .include_chain
            .iter()
            .map(|path| path.display().to_string())
            .collect()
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
        match &self.inner {
            ExtractionSource::Xml(XmlExtractionSource::Attribute { name }) => {
                format!("ExtractionSource(kind='attribute', name={name:?})")
            }
            ExtractionSource::Xml(XmlExtractionSource::TextNode) => {
                "ExtractionSource(kind='text_node')".to_owned()
            }
            ExtractionSource::Xml(XmlExtractionSource::ElementContent) => {
                "ExtractionSource(kind='element_content')".to_owned()
            }
            ExtractionSource::Json(JsonExtractionSource::StringValue)
            | ExtractionSource::Toml(TomlExtractionSource::StringValue) => {
                "ExtractionSource(kind='string_value')".to_owned()
            }
            ExtractionSource::Yaml(YamlExtractionSource::StringScalar) => {
                "ExtractionSource(kind='string_scalar')".to_owned()
            }
            ExtractionSource::Raw(RawExtractionSource::TextSpan) => {
                "ExtractionSource(kind='text_span')".to_owned()
            }
        }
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
        match &self.inner {
            ExtractionPathSegment::Xml(XmlPathSegment::Element { name, ordinal }) => {
                format!("ExtractionPathSegment(kind='element', name={name:?}, ordinal={ordinal})")
            }
            ExtractionPathSegment::Xml(XmlPathSegment::Attribute { name }) => {
                format!("ExtractionPathSegment(kind='attribute', name={name:?})")
            }
            ExtractionPathSegment::Json(JsonPathSegment::ObjectKey { key }) => {
                format!("ExtractionPathSegment(kind='object_key', name={key:?})")
            }
            ExtractionPathSegment::Json(JsonPathSegment::ArrayIndex { index })
            | ExtractionPathSegment::Toml(TomlPathSegment::ArrayIndex { index }) => {
                format!("ExtractionPathSegment(kind='array_index', ordinal={index})")
            }
            ExtractionPathSegment::Yaml(YamlPathSegment::MappingKey { key }) => {
                format!("ExtractionPathSegment(kind='mapping_key', name={key:?})")
            }
            ExtractionPathSegment::Yaml(YamlPathSegment::SequenceIndex { index }) => {
                format!("ExtractionPathSegment(kind='sequence_index', ordinal={index})")
            }
            ExtractionPathSegment::Toml(TomlPathSegment::TableKey { key }) => {
                format!("ExtractionPathSegment(kind='table_key', name={key:?})")
            }
            ExtractionPathSegment::Raw(RawPathSegment {
                byte_start,
                byte_end,
                line,
                column,
            }) => format!(
                "ExtractionPathSegment(kind='text_span', byte_start={byte_start}, byte_end={byte_end}, line={line}, column={column})"
            ),
        }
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
        self.inner
            .path
            .iter()
            .cloned()
            .map(|inner| PyExtractionPathSegment { inner })
            .collect()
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
        self.inner
            .occurrences
            .iter()
            .cloned()
            .map(|inner| PyExtractionOccurrence { inner })
            .collect()
    }

    #[getter]
    fn confidence(&self) -> f64 {
        self.inner.confidence
    }

    #[getter]
    fn diagnostics(&self) -> Vec<PyExtractionDiagnostic> {
        self.inner
            .diagnostics
            .iter()
            .cloned()
            .map(|inner| PyExtractionDiagnostic { inner })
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
        self.inner
            .attempted_paths
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    #[getter]
    fn ambiguity_candidates(&self) -> Vec<String> {
        self.inner
            .ambiguity_candidates
            .iter()
            .map(|path| path.display().to_string())
            .collect()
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
        self.inner
            .resolved_files
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    #[getter]
    fn resolve_result(&self) -> PyResolveResult {
        PyResolveResult {
            inner: self.inner.resolve_result.clone(),
        }
    }

    #[getter]
    fn warnings(&self) -> Vec<PyDiagnostic> {
        self.inner
            .warnings
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
    }

    #[getter]
    fn variable_sources(&self) -> BTreeMap<String, String> {
        self.inner
            .variable_sources
            .iter()
            .map(|(key, value)| (key.to_string(), variable_source_str(value).to_owned()))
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
        self.inner
            .warnings
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
    }

    #[getter]
    fn errors(&self) -> Vec<PyDiagnostic> {
        self.inner
            .errors
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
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
        self.inner
            .required_variables()
            .iter()
            .cloned()
            .map(|inner| PyVariableName { inner })
            .collect()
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
        self.inner
            .diagnostics()
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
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
        self.inner
            .passes()
            .iter()
            .cloned()
            .map(|inner| PyFrontmatter { inner })
            .collect()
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
        self.inner
            .resolved_files
            .iter()
            .map(|path| path.display().to_string())
            .collect()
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
            .map(|(path, frontmatters)| {
                (
                    path.display().to_string(),
                    frontmatters
                        .iter()
                        .cloned()
                        .map(|inner| PyFrontmatter { inner })
                        .collect(),
                )
            })
            .collect()
    }

    #[getter]
    fn include_chains(&self) -> BTreeMap<String, Vec<String>> {
        self.inner
            .include_chains
            .iter()
            .map(|(path, chain)| {
                (
                    path.display().to_string(),
                    chain
                        .iter()
                        .map(|entry| entry.display().to_string())
                        .collect(),
                )
            })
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

#[pyclass(name = "WriteResult")]
#[derive(Clone, Debug)]
pub(crate) struct PyWriteResult {
    pub(crate) inner: sc_composer::WriteResult,
}

#[pymethods]
impl PyWriteResult {
    #[getter]
    fn output_path(&self) -> Option<String> {
        self.inner
            .output_path
            .as_ref()
            .map(|path| path.display().to_string())
    }

    #[getter]
    fn bytes_written(&self) -> Option<usize> {
        self.inner.bytes_written
    }

    #[getter]
    fn would_change(&self) -> Option<bool> {
        self.inner.would_change
    }

    #[getter]
    fn appended(&self) -> bool {
        self.inner.appended
    }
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
        self.inner
            .discovered_variables
            .iter()
            .cloned()
            .map(|inner| PyVariableName { inner })
            .collect()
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
        self.inner
            .scanned_templates
            .iter()
            .map(|path| path.display().to_string())
            .collect()
    }

    #[getter]
    fn recommendations(&self) -> Vec<PyDiagnostic> {
        self.inner
            .recommendations
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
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
        self.inner
            .warnings
            .iter()
            .cloned()
            .map(|inner| PyDiagnostic { inner })
            .collect()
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
            .render(template, extract_json_context(context)?)
            .map_err(render_error_to_pyerr)
    }

    fn render_named(
        &self,
        name: &str,
        template: &str,
        context: &Bound<'_, PyAny>,
    ) -> PyResult<String> {
        self.inner
            .render_named(name, template, extract_json_context(context)?)
            .map_err(render_error_to_pyerr)
    }
}
