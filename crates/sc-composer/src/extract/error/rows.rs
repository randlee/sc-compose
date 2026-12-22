//! Data-only constants: extraction error codes, diagnostic kinds, recovery
//! kinds and recovery-hint text per format.

use super::super::ExtractionDiagnosticKind::{Ambiguous, Malformed, NotObserved, Unsupported};
use super::{ErrorSpec, FormatErrors, XmlErrors};

#[rustfmt::skip]
pub(in crate::extract) const JSON: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_MALFORMED, kind: Malformed, },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_DUPLICATE_KEY, kind: Malformed, },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_VALUE_UNSUPPORTED, kind: Unsupported, },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_SHAPE_MISMATCH, kind: Unsupported, },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_PATH_MISSING, kind: NotObserved, },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_AMBIGUOUS, kind: Ambiguous, },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, },
    name: "JSON",
    missing_key_kind: "object",
};

#[rustfmt::skip]
pub(in crate::extract) const YAML: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_MALFORMED, kind: Malformed, },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY, kind: Malformed, },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_VALUE_UNSUPPORTED, kind: Unsupported, },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_SHAPE_MISMATCH, kind: Unsupported, },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_PATH_MISSING, kind: NotObserved, },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_AMBIGUOUS, kind: Ambiguous, },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, },
    name: "YAML",
    missing_key_kind: "mapping",
};

#[rustfmt::skip]
pub(in crate::extract) const TOML: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_MALFORMED, kind: Malformed, },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_DUPLICATE_KEY, kind: Malformed, },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_VALUE_UNSUPPORTED, kind: Unsupported, },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_SHAPE_MISMATCH, kind: Unsupported, },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_PATH_MISSING, kind: NotObserved, },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_AMBIGUOUS, kind: Ambiguous, },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, },
    name: "TOML",
    missing_key_kind: "table",
};

#[rustfmt::skip]
pub(in crate::extract) const XML: XmlErrors = XmlErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_STATIC_MISMATCH, kind: Unsupported, },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, },
    element: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_ELEMENT_MISMATCH, kind: Unsupported, },
    attribute: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH, kind: Unsupported, },
    child: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH, kind: Unsupported, },
};

pub(in crate::extract) const YAML_ALIAS: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED,
    kind: Unsupported,
};
pub(in crate::extract) const YAML_STREAM: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_YAML_DOCUMENT_STREAM,
    kind: Unsupported,
};

pub(in crate::extract) const RAW_TEMPLATE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
    kind: Unsupported,
};
pub(in crate::extract) const RAW_SHAPE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_RAW_STATIC_MISMATCH,
    kind: Unsupported,
};

pub(in crate::extract) const RAW_PARSE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
    kind: Unsupported,
};
pub(in crate::extract) const XML_CONTROL: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED,
        kind: Unsupported,
    },
    "XML block extraction does not support Jinja statements or comments",
);
pub(in crate::extract) const XML_DELIMITERS: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
        kind: Unsupported,
    },
    "XML extraction supports only double-brace scalar expressions",
);
pub(in crate::extract) const XML_DYNAMIC: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME,
        kind: Unsupported,
    },
    "dynamic XML element names are outside the reversible extraction subset",
);
pub(in crate::extract) const XML_NAMESPACES: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED,
        kind: Unsupported,
    },
    "XML namespaces are outside the unambiguous extraction subset",
);
