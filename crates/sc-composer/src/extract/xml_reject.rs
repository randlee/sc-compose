//! XML template and document rejection rules.

use super::{ExtractError, XmlDocument, XmlElement, XmlNode};

pub(super) fn reject_unsupported_template_syntax(template: &str) -> Result<(), ExtractError> {
    if template.contains("{%") || template.contains("{#") {
        return Err(unsupported(
            super::DiagnosticCode::ErrExtractXmlControlFlowUnsupported,
            "XML block extraction does not support Jinja statements or comments",
            "use a known XML template with scalar placeholders",
        ));
    }
    if template.contains("{{{") || template.contains("}}}") {
        return Err(unsupported(
            super::DiagnosticCode::ErrExtractTemplateUnsupported,
            "XML extraction supports only double-brace scalar expressions",
            "use double-brace scalar placeholders",
        ));
    }
    Ok(())
}

pub(super) fn reject_dynamic_element_syntax(template: &str) -> Result<(), ExtractError> {
    if template.contains("<{{") || template.contains("</{{") {
        return Err(unsupported(
            super::DiagnosticCode::ErrExtractXmlDynamicElementName,
            "dynamic XML element names are outside the reversible extraction subset",
            "use static XML element names",
        ));
    }
    Ok(())
}

pub(super) fn reject_dynamic_element_names(document: &XmlDocument) -> Result<(), ExtractError> {
    if any_element(document, |element| {
        element.name.contains('{') || element.name.contains('}')
    }) {
        Err(unsupported(
            super::DiagnosticCode::ErrExtractXmlDynamicElementName,
            "dynamic XML element names are outside the reversible extraction subset",
            "use static XML element names",
        ))
    } else {
        Ok(())
    }
}

pub(super) fn reject_namespaces(document: &XmlDocument) -> Result<(), ExtractError> {
    if any_element(document, |element| {
        element.name.contains(':')
            || element
                .attributes
                .keys()
                .any(|name| name == "xmlns" || name.starts_with("xmlns:"))
    }) {
        Err(unsupported(
            super::DiagnosticCode::ErrExtractXmlNamespaceUnsupported,
            "XML namespaces are outside the unambiguous extraction subset",
            "use unqualified XML element and attribute names",
        ))
    } else {
        Ok(())
    }
}

fn unsupported(code: super::DiagnosticCode, message: &str, description: &str) -> ExtractError {
    ExtractError::format_error(
        code,
        super::ExtractionDiagnosticKind::Unsupported,
        message,
        super::RecoveryHintKind::UnsupportedConstruct {
            description: description.to_owned(),
        },
    )
}

fn any_element(document: &XmlDocument, predicate: impl Fn(&XmlElement) -> bool) -> bool {
    let mut pending = vec![document.root];
    while let Some(id) = pending.pop() {
        let element = document.element(id);
        if predicate(element) {
            return true;
        }
        pending.extend(element.children.iter().filter_map(|child| match child {
            XmlNode::Element(id) => Some(*id),
            XmlNode::Text(_) => None,
        }));
    }
    false
}
