//! Data-only constants: extraction error codes, diagnostic kinds, recovery
//! kinds and recovery-hint text per format.

use super::super::ExtractionDiagnosticKind::{Ambiguous, Malformed, NotObserved, Unsupported};
use super::Recovery::{DisambiguateOccurrences, InspectInput, UnsupportedConstruct};
use super::{ErrorSpec, FormatErrors, XmlErrors};

#[rustfmt::skip]
pub(in crate::extract) const JSON: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "use known-template JSON string values with scalar placeholders" },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_MALFORMED, kind: Malformed, recovery: InspectInput, description: "inspect the rendered JSON for one well-formed value" },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_DUPLICATE_KEY, kind: Malformed, recovery: InspectInput, description: "remove duplicate JSON object keys" },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_VALUE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "put placeholders in JSON string values rather than keys or typed values" },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_SHAPE_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "restore the rendered JSON object, array, and static-value shape" },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_PATH_MISSING, kind: NotObserved, recovery: InspectInput, description: "render the object key required by the known JSON template" },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_JSON_AMBIGUOUS, kind: Ambiguous, recovery: DisambiguateOccurrences, description: "add static delimiters or use distinct JSON occurrence paths" },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, recovery: InspectInput, description: "reduce JSON input size, nesting depth, or occurrence count" },
    name: "JSON",
    missing_key_kind: "object",
};

#[rustfmt::skip]
pub(in crate::extract) const YAML: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "use known-template YAML string scalars with scalar placeholders" },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_MALFORMED, kind: Malformed, recovery: InspectInput, description: "inspect the rendered YAML for one well-formed document" },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_DUPLICATE_KEY, kind: Malformed, recovery: InspectInput, description: "remove duplicate YAML mapping keys" },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_VALUE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "put placeholders in YAML string scalar values rather than keys or typed values" },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_SHAPE_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "restore the rendered YAML mapping, sequence, and static-value shape" },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_PATH_MISSING, kind: NotObserved, recovery: InspectInput, description: "render the mapping key required by the known YAML template" },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_YAML_AMBIGUOUS, kind: Ambiguous, recovery: DisambiguateOccurrences, description: "add static delimiters or use distinct YAML occurrence paths" },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, recovery: InspectInput, description: "reduce YAML input size, nesting depth, or occurrence count" },
    name: "YAML",
    missing_key_kind: "mapping",
};

#[rustfmt::skip]
pub(in crate::extract) const TOML: FormatErrors = FormatErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "use known-template TOML string values with scalar placeholders" },
    malformed: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_MALFORMED, kind: Malformed, recovery: InspectInput, description: "inspect the rendered TOML for one well-formed document" },
    duplicate: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_DUPLICATE_KEY, kind: Malformed, recovery: InspectInput, description: "remove duplicate TOML keys or table declarations" },
    value: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_VALUE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "put placeholders in TOML basic or literal string values rather than keys or typed values" },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_SHAPE_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "restore the rendered TOML table, array, and static-value shape" },
    missing_path: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_PATH_MISSING, kind: NotObserved, recovery: InspectInput, description: "render the table or value key required by the known TOML template" },
    ambiguity: ErrorSpec { code: crate::codes::ERR_EXTRACT_TOML_AMBIGUOUS, kind: Ambiguous, recovery: DisambiguateOccurrences, description: "add static delimiters or use distinct TOML occurrence paths" },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, recovery: InspectInput, description: "reduce TOML input size, nesting depth, or occurrence count" },
    name: "TOML",
    missing_key_kind: "table",
};

#[rustfmt::skip]
pub(in crate::extract) const XML: XmlErrors = XmlErrors {
    template: ErrorSpec { code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED, kind: Unsupported, recovery: UnsupportedConstruct, description: "use supported scalar XML placeholders" },
    shape: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_STATIC_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "align rendered XML static content with the known template" },
    input_limit: ErrorSpec { code: crate::codes::ERR_EXTRACT_INPUT_LIMIT, kind: Malformed, recovery: InspectInput, description: "reduce XML input size, nesting depth, or occurrence count" },
    element: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_ELEMENT_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "align rendered element names with the known XML template" },
    attribute: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "align rendered XML attributes with the known template" },
    child: ErrorSpec { code: crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH, kind: Unsupported, recovery: InspectInput, description: "align rendered XML child structure with the known template" },
};

pub(in crate::extract) const YAML_ALIAS: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_YAML_ALIAS_UNSUPPORTED,
    kind: Unsupported,
    recovery: UnsupportedConstruct,
    description: "expand YAML anchors and aliases into explicit content",
};
pub(in crate::extract) const YAML_STREAM: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_YAML_DOCUMENT_STREAM,
    kind: Unsupported,
    recovery: InspectInput,
    description: "remove additional YAML documents from the rendered input",
};

pub(in crate::extract) const RAW_TEMPLATE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
    kind: Unsupported,
    recovery: UnsupportedConstruct,
    description: "use static text and double-brace scalar placeholders in the known template",
};
pub(in crate::extract) const RAW_SHAPE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_RAW_STATIC_MISMATCH,
    kind: Unsupported,
    recovery: InspectInput,
    description: "align rendered static text with the known template",
};

pub(in crate::extract) const RAW_PARSE: ErrorSpec = ErrorSpec {
    code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
    kind: Unsupported,
    recovery: UnsupportedConstruct,
    description: "use static text and double-brace scalar placeholders",
};
pub(in crate::extract) const XML_CONTROL: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED,
        kind: Unsupported,
        recovery: UnsupportedConstruct,
        description: "use a known XML template with scalar placeholders",
    },
    "XML block extraction does not support Jinja statements or comments",
);
pub(in crate::extract) const XML_DELIMITERS: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED,
        kind: Unsupported,
        recovery: UnsupportedConstruct,
        description: "use double-brace scalar placeholders",
    },
    "XML extraction supports only double-brace scalar expressions",
);
pub(in crate::extract) const XML_DYNAMIC: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_DYNAMIC_ELEMENT_NAME,
        kind: Unsupported,
        recovery: UnsupportedConstruct,
        description: "use static XML element names",
    },
    "dynamic XML element names are outside the reversible extraction subset",
);
pub(in crate::extract) const XML_NAMESPACES: (ErrorSpec, &str) = (
    ErrorSpec {
        code: crate::codes::ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED,
        kind: Unsupported,
        recovery: UnsupportedConstruct,
        description: "use unqualified XML element and attribute names",
    },
    "XML namespaces are outside the unambiguous extraction subset",
);
