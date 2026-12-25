//! Thin Python adapter for the published `sc-sha` operations.

use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBytes, PyDict, PyList, PySequence, PyType};
use sc_sha::{
    CanonicalSource, CanonicalSourceUrl, CanonicalTemplatePath, CompositionError, HashInput,
    ItemSha256, ManifestSchemaError, ManifestSchemaVersion, ResolvedIncludeEdge,
    ResolvedTemplateManifest, ResolvedTemplateNode, SetTotal, ShaError, TemplateSha256,
    calculate_composition_hash, calculate_hash, calculate_item_hash, calculate_set_hash,
};

const SC_SHA_ERROR_HELPERS: &str = r"def _sc_sha_error_init(self, *args, **kwargs):
    if kwargs:
        raise TypeError('builtins.ScShaError() takes no keyword arguments')
    if len(args) != 2:
        raise TypeError(f'ScShaError() takes exactly 2 positional arguments ({len(args)} given)')
    code, message = args
    if not isinstance(code, str) or not isinstance(message, str):
        raise TypeError('code and message must be strings')
    Exception.__init__(self, *args)
    self.code = code
    self.message = message

def _sc_sha_error_str(self):
    return self.message

import inspect as _inspect
_sc_sha_error_init.__signature__ = _inspect.Signature([
    _inspect.Parameter('self', _inspect.Parameter.POSITIONAL_OR_KEYWORD),
    _inspect.Parameter('code', _inspect.Parameter.POSITIONAL_OR_KEYWORD),
    _inspect.Parameter('message', _inspect.Parameter.POSITIONAL_OR_KEYWORD),
])
ScShaError = type(
    'ScShaError',
    (Exception,),
    {
        '__module__': 'builtins',
        '__init__': _sc_sha_error_init,
        '__str__': _sc_sha_error_str,
    },
)
";

static SC_SHA_ERROR_TYPE: PyOnceLock<Py<PyType>> = PyOnceLock::new();

fn sc_sha_error_type(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    if let Some(error_type) = SC_SHA_ERROR_TYPE.get(py) {
        return Ok(error_type.bind(py).clone());
    }

    let source = std::ffi::CString::new(SC_SHA_ERROR_HELPERS)
        .expect("static sc-sha exception helper source contains no null bytes");
    let helpers = PyModule::from_code(
        py,
        source.as_c_str(),
        c"<sc-sha-exceptions>",
        c"sc_sha._native_exception_helpers",
    )?;
    let error_type = helpers.getattr("ScShaError")?.cast_into::<PyType>()?;
    let _ = SC_SHA_ERROR_TYPE.set(py, error_type.clone().unbind());
    Ok(SC_SHA_ERROR_TYPE
        .get(py)
        .expect("ScShaError initialized")
        .bind(py)
        .clone())
}

fn register_error_type(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("ScShaError", sc_sha_error_type(py)?)
}

fn error(py: Python<'_>, code: impl Into<String>, message: impl Into<String>) -> PyErr {
    let code = code.into();
    let message = message.into();
    match sc_sha_error_type(py) {
        Ok(error_type) => PyErr::from_type(error_type, (code, message)),
        Err(construction_error) => fallback_error(py, &code, &message, &construction_error),
    }
}

/// The fallback when `ScShaError` cannot be loaded: a plain `Exception` that
/// still carries the stable `code` and `message` as attributes and in its
/// text, with the construction failure.
fn fallback_error(py: Python<'_>, code: &str, message: &str, construction_error: &PyErr) -> PyErr {
    let error = PyException::new_err(format!(
        "{message} [{code}] (typed exception construction failed: {construction_error})"
    ));
    let value = error.value(py);
    match value
        .setattr("code", code)
        .and_then(|()| value.setattr("message", message))
    {
        Ok(()) => error,
        Err(attribute_error) => attribute_error,
    }
}

fn input_dict<'py>(py: Python<'py>, input: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyDict>> {
    input
        .cast::<PyDict>()
        .map_err(|_error| error(py, "SC_SHA_INVALID_INPUT", "hash input must be a mapping"))
        .cloned()
}

fn input_bytes<'py>(py: Python<'py>, input: &Bound<'py, PyAny>) -> PyResult<Vec<u8>> {
    let dict = input_dict(py, input)?;
    let Some(value) = dict.get_item("utf8_file_bytes")? else {
        return Err(error(
            py,
            "SC_SHA_INVALID_INPUT",
            "hash input requires utf8_file_bytes",
        ));
    };
    let bytes = value.cast::<PyBytes>().map_err(|_error| {
        error(
            py,
            "SC_SHA_INVALID_INPUT",
            "utf8_file_bytes must be bytes; encode text as UTF-8 explicitly",
        )
    })?;
    Ok(bytes.as_bytes().to_vec())
}

fn input_byte_sequence<'py>(
    py: Python<'py>,
    input: &Bound<'py, PyAny>,
    name: &str,
) -> PyResult<Vec<Bound<'py, PyBytes>>> {
    let sequence = input.cast::<PySequence>().map_err(|_error| {
        error(
            py,
            "SC_SHA_INVALID_INPUT",
            format!("{name} must be a sequence of bytes"),
        )
    })?;
    let len = sequence.len()?;
    let mut fields = Vec::with_capacity(len);
    for index in 0..len {
        let value = sequence.get_item(index)?;
        let bytes = value.cast_into::<PyBytes>().map_err(|_error| {
            error(
                py,
                "SC_SHA_INVALID_INPUT",
                format!("{name}[{index}] must be bytes"),
            )
        })?;
        fields.push(bytes);
    }
    Ok(fields)
}

fn set_total_from_bytes(py: Python<'_>, input: &Bound<'_, PyAny>) -> PyResult<SetTotal> {
    let bytes = input
        .cast::<PyBytes>()
        .map_err(|_error| error(py, "SC_SHA_INVALID_INPUT", "total must be bytes"))?;
    let total: [u8; 32] = bytes.as_bytes().try_into().map_err(|_error| {
        let error_kind = ShaError::InvalidDigestHex;
        error(py, error_kind.code(), error_kind.to_string())
    })?;
    Ok(SetTotal::from_bytes(total))
}

fn item_sha256(py: Python<'_>, input: &Bound<'_, PyAny>) -> PyResult<ItemSha256> {
    let value = input
        .extract::<String>()
        .map_err(|_error| error(py, "SC_SHA_INVALID_INPUT", "item_sha256 must be a string"))?;
    ItemSha256::from_hex(&value)
        .map_err(|error_kind| error(py, error_kind.code(), error_kind.to_string()))
}

fn hash_result<'py>(py: Python<'py>, kind: &str, sha256: String) -> PyResult<Bound<'py, PyDict>> {
    let output = PyDict::new(py);
    output.set_item("kind", kind)?;
    output.set_item("sha256", sha256)?;
    Ok(output)
}

fn string_field<'py>(py: Python<'py>, dict: &Bound<'py, PyDict>, name: &str) -> PyResult<String> {
    let Some(value) = dict.get_item(name)? else {
        return Err(error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            format!("manifest object requires {name}"),
        ));
    };
    value.extract::<String>().map_err(|_error| {
        error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            format!("manifest field {name} must be a string"),
        )
    })
}

fn parse_source<'py>(py: Python<'py>, value: &Bound<'py, PyAny>) -> PyResult<CanonicalSource> {
    let dict = value
        .cast::<PyDict>()
        .map_err(|_error| error(py, "SC_SHA_INVALID_MANIFEST", "source must be a mapping"))?;
    let kind = string_field(py, dict, "kind")?;
    let value = string_field(py, dict, "value")?;
    match kind.as_str() {
        "local_path" => CanonicalTemplatePath::try_from(value)
            .map(CanonicalSource::LocalPath)
            .map_err(|e| error(py, e.code(), e.to_string())),
        "url" => CanonicalSourceUrl::try_from(value)
            .map(CanonicalSource::Url)
            .map_err(|e| error(py, e.code(), e.to_string())),
        _ => Err(error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            "source kind must be local_path or url",
        )),
    }
}

fn parse_digest(value: &str) -> Result<TemplateSha256, sc_sha::ShaError> {
    TemplateSha256::from_hex(value)
}

fn parse_nodes(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Vec<ResolvedTemplateNode>> {
    let nodes = value.cast::<PyList>().map_err(|_error| {
        error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            "manifest nodes must be a list",
        )
    })?;
    let mut parsed_nodes = Vec::with_capacity(nodes.len());
    for value in nodes.iter() {
        let node = value.cast::<PyDict>().map_err(|_error| {
            error(
                py,
                "SC_SHA_INVALID_MANIFEST",
                "manifest node must be a mapping",
            )
        })?;
        let source_value = node.get_item("source")?.ok_or_else(|| {
            error(
                py,
                "SC_SHA_INVALID_MANIFEST",
                "manifest node requires source",
            )
        })?;
        let source = parse_source(py, &source_value)?;
        let digest = parse_digest(&string_field(py, node, "sha256")?)
            .map_err(|parse_error| error(py, parse_error.code(), parse_error.to_string()))?;
        parsed_nodes.push(ResolvedTemplateNode {
            source,
            content_hash: digest,
        });
    }
    Ok(parsed_nodes)
}

fn parse_edges(py: Python<'_>, value: &Bound<'_, PyAny>) -> PyResult<Vec<ResolvedIncludeEdge>> {
    let edges = value.cast::<PyList>().map_err(|_error| {
        error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            "manifest edges must be a list",
        )
    })?;
    let mut parsed_edges = Vec::with_capacity(edges.len());
    for value in edges.iter() {
        let edge = value.cast::<PyDict>().map_err(|_error| {
            error(
                py,
                "SC_SHA_INVALID_MANIFEST",
                "manifest edge must be a mapping",
            )
        })?;
        let parent = edge.get_item("parent")?.ok_or_else(|| {
            error(
                py,
                "SC_SHA_INVALID_MANIFEST",
                "manifest edge requires parent",
            )
        })?;
        let child = edge.get_item("child")?.ok_or_else(|| {
            error(
                py,
                "SC_SHA_INVALID_MANIFEST",
                "manifest edge requires child",
            )
        })?;
        let occurrence = edge
            .get_item("occurrence")?
            .ok_or_else(|| {
                error(
                    py,
                    "SC_SHA_INVALID_MANIFEST",
                    "manifest edge requires occurrence",
                )
            })?
            .extract::<u32>()
            .map_err(|_error| {
                error(
                    py,
                    "SC_SHA_INVALID_MANIFEST",
                    "occurrence must be a non-negative integer",
                )
            })?;
        parsed_edges.push(ResolvedIncludeEdge {
            parent: parse_source(py, &parent)?,
            child: parse_source(py, &child)?,
            occurrence,
        });
    }
    Ok(parsed_edges)
}

fn parse_manifest(py: Python<'_>, dict: &Bound<'_, PyDict>) -> PyResult<ResolvedTemplateManifest> {
    let schema_name = string_field(py, dict, "schema")?;
    let schema =
        ManifestSchemaVersion::try_from(schema_name.as_str()).map_err(
            |error_kind| match error_kind {
                ManifestSchemaError::Empty => error(
                    py,
                    "SC_SHA_INVALID_MANIFEST",
                    "manifest schema must not be empty",
                ),
                ManifestSchemaError::Unsupported => error(
                    py,
                    "SC_SHA_UNSUPPORTED_MANIFEST_SCHEMA",
                    "unsupported manifest schema; use sc-sha/manifest/v1",
                ),
            },
        )?;
    let nodes_value = dict.get_item("nodes")?.ok_or_else(|| {
        error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            "manifest object requires nodes",
        )
    })?;
    let edges_value = dict.get_item("edges")?.ok_or_else(|| {
        error(
            py,
            "SC_SHA_INVALID_MANIFEST",
            "manifest object requires edges",
        )
    })?;
    Ok(ResolvedTemplateManifest {
        schema,
        nodes: parse_nodes(py, &nodes_value)?,
        edges: parse_edges(py, &edges_value)?,
    })
}

#[pyfunction]
#[pyo3(name = "calculate_hash")]
fn calculate_hash_py<'py>(
    py: Python<'py>,
    input: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let bytes = input_bytes(py, input)?;
    let result = calculate_hash(HashInput::TextFileBytes {
        utf8_file_bytes: &bytes,
    })
    .map_err(|e| error(py, e.code(), e.to_string()))?;
    hash_result(py, "template", result.template().to_hex())
}

#[pyfunction]
#[pyo3(name = "calculate_composition_hash")]
fn calculate_composition_hash_py<'py>(
    py: Python<'py>,
    input: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let dict = input_dict(py, input)?;
    let manifest = parse_manifest(py, &dict)?;
    let result = calculate_composition_hash(&manifest)
        .map_err(|e: CompositionError| error(py, e.code(), e.to_string()))?;
    hash_result(py, "composition", result.to_hex())
}

#[pyfunction]
#[pyo3(name = "calculate_item_hash")]
fn calculate_item_hash_py<'py>(
    py: Python<'py>,
    fields: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let fields = input_byte_sequence(py, fields, "fields")?;
    let fields = fields
        .iter()
        .map(pyo3::types::PyBytesMethods::as_bytes)
        .collect::<Vec<_>>();
    hash_result(py, "item", calculate_item_hash(&fields).to_hex())
}

#[pyfunction]
#[pyo3(name = "empty_set_total")]
fn empty_set_total_py(py: Python<'_>) -> Bound<'_, PyBytes> {
    PyBytes::new(py, SetTotal::empty().as_bytes())
}

#[pyfunction]
#[pyo3(name = "add_to_set_total")]
fn add_to_set_total_py<'py>(
    py: Python<'py>,
    total: &Bound<'py, PyAny>,
    item: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyBytes>> {
    let mut total = set_total_from_bytes(py, total)?;
    let item = item_sha256(py, item)?;
    total.add(&item);
    Ok(PyBytes::new(py, total.as_bytes()))
}

#[pyfunction]
#[pyo3(name = "remove_from_set_total")]
fn remove_from_set_total_py<'py>(
    py: Python<'py>,
    total: &Bound<'py, PyAny>,
    item: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyBytes>> {
    let mut total = set_total_from_bytes(py, total)?;
    let item = item_sha256(py, item)?;
    total.remove(&item);
    Ok(PyBytes::new(py, total.as_bytes()))
}

/// Hash a set header and total into an order-independent set identity.
///
/// This identity is for honest data such as cache and storage keys; do not use it for security or
/// where an untrusted party chooses the items.
#[pyfunction]
#[pyo3(name = "calculate_set_hash")]
fn calculate_set_hash_py<'py>(
    py: Python<'py>,
    header: &Bound<'py, PyAny>,
    total: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyDict>> {
    let header = input_byte_sequence(py, header, "header")?;
    let header = header
        .iter()
        .map(pyo3::types::PyBytesMethods::as_bytes)
        .collect::<Vec<_>>();
    let total = set_total_from_bytes(py, total)?;
    hash_result(py, "set", calculate_set_hash(&header, &total).to_hex())
}

#[pymodule]
#[pyo3(name = "_native")]
fn native(py: Python<'_>, module: &Bound<'_, PyModule>) -> PyResult<()> {
    register_error_type(py, module)?;
    module.add_function(wrap_pyfunction!(calculate_hash_py, module)?)?;
    module.add_function(wrap_pyfunction!(calculate_composition_hash_py, module)?)?;
    module.add_function(wrap_pyfunction!(calculate_item_hash_py, module)?)?;
    module.add_function(wrap_pyfunction!(empty_set_total_py, module)?)?;
    module.add_function(wrap_pyfunction!(add_to_set_total_py, module)?)?;
    module.add_function(wrap_pyfunction!(remove_from_set_total_py, module)?)?;
    module.add_function(wrap_pyfunction!(calculate_set_hash_py, module)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A class that cannot be loaded is simulated with a controlled
    /// construction error; the fallback keeps code and message.
    #[test]
    fn fallback_error_keeps_code_and_message() {
        Python::initialize();
        Python::attach(|py| {
            let cause = pyo3::exceptions::PyImportError::new_err("helper import failed");
            let error = fallback_error(py, "SC_SHA_INVALID_INPUT", "bad input", &cause);
            let value = error.value(py);
            assert_eq!(value.get_type().name().unwrap(), "Exception");
            assert_eq!(
                value.getattr("code").unwrap().extract::<String>().unwrap(),
                "SC_SHA_INVALID_INPUT"
            );
            assert_eq!(
                value
                    .getattr("message")
                    .unwrap()
                    .extract::<String>()
                    .unwrap(),
                "bad input"
            );
            let text = value.str().unwrap().to_string();
            assert!(
                text.starts_with("bad input [SC_SHA_INVALID_INPUT]"),
                "{text}"
            );
            assert!(text.contains("helper import failed"), "{text}");
        });
    }

    #[test]
    fn typed_error_keeps_code_and_message() {
        Python::initialize();
        Python::attach(|py| {
            let value = error(py, "SC_SHA_INVALID_INPUT", "bad input")
                .into_value(py)
                .into_bound(py);
            assert_eq!(value.get_type().name().unwrap(), "ScShaError");
            assert_eq!(
                value.getattr("code").unwrap().extract::<String>().unwrap(),
                "SC_SHA_INVALID_INPUT"
            );
        });
    }
}
