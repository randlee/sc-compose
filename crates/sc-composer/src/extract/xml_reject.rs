//! XML template and document rejection rules.

use super::{ComposeError, XmlDocument, XmlElement, XmlNode};

pub(super) fn reject_unsupported_template_syntax(template: &str) -> Result<(), ComposeError> {
    if template.contains("{%") || template.contains("{#") {
        return Err(error(super::super::error::XML_CONTROL));
    }
    if template.contains("{{{") || template.contains("}}}") {
        return Err(error(super::super::error::XML_DELIMITERS));
    }
    Ok(())
}

pub(super) fn reject_dynamic_element_syntax(template: &str) -> Result<(), ComposeError> {
    if template.contains("<{{") || template.contains("</{{") {
        return Err(error(super::super::error::XML_DYNAMIC));
    }
    Ok(())
}

pub(super) fn reject_dynamic_element_names(document: &XmlDocument) -> Result<(), ComposeError> {
    if any_element(document, |element| {
        element.name.contains('{') || element.name.contains('}')
    }) {
        Err(error(super::super::error::XML_DYNAMIC))
    } else {
        Ok(())
    }
}

pub(super) fn reject_namespaces(document: &XmlDocument) -> Result<(), ComposeError> {
    if any_element(document, |element| {
        element.name.contains(':')
            || element
                .attributes
                .keys()
                .any(|name| name == "xmlns" || name.starts_with("xmlns:"))
    }) {
        Err(error(super::super::error::XML_NAMESPACES))
    } else {
        Ok(())
    }
}

fn error((spec, message): (super::super::error::ErrorSpec, &str)) -> ComposeError {
    spec.error(message)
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
