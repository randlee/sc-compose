//! Private XML parser and tree-model ownership.

use crate::messages::{
    INVALID_XML_ATTRIBUTE, INVALID_XML_ATTRIBUTE_2, INVALID_XML_CDATA, INVALID_XML_ENTITY,
    INVALID_XML_TEXT, INVALID_XML_TEXT_2, XML_NAME_IS, XML_NESTING_DEPTH, XML_PARSER_REJECTED,
};
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use std::collections::BTreeMap;

use super::{ComposeError, ERRORS};

use super::super::pipeline::MAXIMUM_NESTING_DEPTH;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct XmlElement {
    pub(super) name: String,
    pub(super) attributes: BTreeMap<String, String>,
    pub(super) children: Vec<XmlNode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct XmlElementId(usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum XmlNode {
    Element(XmlElementId),
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct XmlDocument {
    pub(super) root: XmlElementId,
    elements: Vec<XmlElement>,
}

impl XmlDocument {
    pub(super) fn element(&self, id: XmlElementId) -> &XmlElement {
        &self.elements[id.0]
    }
}

pub(super) fn parse_xml(source: &str) -> Result<XmlDocument, ComposeError> {
    let mut reader = configured_reader(source);
    let mut stack: Vec<XmlElement> = Vec::new();
    let mut root = None;
    let mut elements = Vec::new();
    loop {
        let event = reader.read_event().map_err(|error| {
            super::malformed_with_source(XML_PARSER_REJECTED.to_owned(), inner_error(error))
        })?;
        match event {
            Event::Start(element) => {
                validate_parse_depth(stack.len())?;
                let name = decode_name(element.name().as_ref())?;
                let attributes = decode_attributes(&reader, &element)?;
                stack.push(XmlElement {
                    name,
                    attributes,
                    children: Vec::new(),
                });
            }
            Event::Empty(element) => {
                validate_parse_depth(stack.len())?;
                let name = decode_name(element.name().as_ref())?;
                let attributes = decode_attributes(&reader, &element)?;
                attach_element(
                    &mut stack,
                    &mut root,
                    &mut elements,
                    XmlElement {
                        name,
                        attributes,
                        children: Vec::new(),
                    },
                )?;
            }
            Event::End(_) => {
                let element = stack
                    .pop()
                    .ok_or_else(|| super::malformed("unexpected XML closing tag".to_owned()))?;
                attach_element(&mut stack, &mut root, &mut elements, element)?;
            }
            Event::Text(text) => {
                attach_text(&mut stack, decode_xml_text(text.as_ref())?)?;
            }
            Event::CData(text) => {
                attach_text(&mut stack, decode_xml_cdata(text.as_ref())?)?;
            }
            Event::GeneralRef(reference) => {
                attach_text(&mut stack, decode_reference(&reference)?)?;
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {
                reject_post_root_content(root, &stack)?;
            }
            Event::DocType(_) => {
                return Err(crate::extract::error::unsupported(
                    "XML DTD declarations are outside the reversible extraction subset",
                ));
            }
            Event::Eof => break,
        }
    }

    finish_document(!stack.is_empty(), root, elements)
}

fn finish_document(
    has_open_elements: bool,
    root: Option<XmlElementId>,
    elements: Vec<XmlElement>,
) -> Result<XmlDocument, ComposeError> {
    if has_open_elements {
        return Err(super::malformed(
            "XML input ended before all elements closed".to_owned(),
        ));
    }
    let root = root.ok_or_else(|| super::malformed("XML input has no root element".to_owned()))?;
    Ok(XmlDocument { root, elements })
}

/// quick-xml's own error only wraps one of these; the wrapped error is the cause.
fn inner_error(error: quick_xml::Error) -> Box<dyn std::error::Error + Send + Sync> {
    use quick_xml::Error;
    match error {
        Error::Io(error) => Box::new(
            std::sync::Arc::try_unwrap(error)
                .unwrap_or_else(|shared| std::io::Error::new(shared.kind(), shared.to_string())),
        ),
        Error::Syntax(error) => Box::new(error),
        Error::IllFormed(error) => Box::new(error),
        Error::InvalidAttr(error) => Box::new(error),
        Error::Encoding(error) => Box::new(error),
        Error::Escape(error) => Box::new(error),
        Error::Namespace(error) => Box::new(error),
    }
}

fn configured_reader(source: &str) -> Reader<&[u8]> {
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = true;
    reader
}

fn decode_reference(reference: &quick_xml::events::BytesRef<'_>) -> Result<String, ComposeError> {
    let name = reference
        .decode()
        .map_err(|error| super::malformed_with_source(INVALID_XML_ENTITY.to_owned(), error))?
        .into_owned();
    let value = unescape(&format!("&{name};"))
        .map_err(|error| super::malformed_with_source(INVALID_XML_ENTITY.to_owned(), error))?
        .into_owned();
    Ok(value)
}

fn decode_xml_text(bytes: &[u8]) -> Result<String, ComposeError> {
    let raw = std::str::from_utf8(bytes)
        .map_err(|error| super::malformed_with_source(INVALID_XML_TEXT.to_owned(), error))?;
    unescape(raw)
        .map(std::borrow::Cow::into_owned)
        .map_err(|error| super::malformed_with_source(INVALID_XML_TEXT_2.to_owned(), error))
}

fn decode_xml_cdata(bytes: &[u8]) -> Result<String, ComposeError> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|error| super::malformed_with_source(INVALID_XML_CDATA.to_owned(), error))
}

fn reject_post_root_content(
    root: Option<XmlElementId>,
    stack: &[XmlElement],
) -> Result<(), ComposeError> {
    if root.is_some() && stack.is_empty() {
        return Err(super::malformed(
            "XML content appeared after the root element".to_owned(),
        ));
    }
    Ok(())
}

fn decode_name(bytes: &[u8]) -> Result<String, ComposeError> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|error| super::malformed_with_source(XML_NAME_IS.to_owned(), error))
}

fn decode_attributes(
    reader: &Reader<&[u8]>,
    element: &quick_xml::events::BytesStart<'_>,
) -> Result<BTreeMap<String, String>, ComposeError> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes() {
        let attribute = attribute.map_err(|error| {
            super::malformed_with_source(INVALID_XML_ATTRIBUTE.to_owned(), error)
        })?;
        let name = decode_name(attribute.key.as_ref())?;
        let value = attribute
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map_err(|error| {
                super::malformed_with_source(INVALID_XML_ATTRIBUTE_2.to_owned(), error)
            })?
            .into_owned();
        attributes.insert(name, value);
    }
    Ok(attributes)
}

fn attach_element(
    stack: &mut [XmlElement],
    root: &mut Option<XmlElementId>,
    elements: &mut Vec<XmlElement>,
    element: XmlElement,
) -> Result<(), ComposeError> {
    let id = XmlElementId(elements.len());
    elements.push(element);
    if let Some(parent) = stack.last_mut() {
        parent.children.push(XmlNode::Element(id));
    } else if root.is_some() {
        return Err(super::malformed(
            "XML input contains more than one root element".to_owned(),
        ));
    } else {
        *root = Some(id);
    }
    Ok(())
}

fn attach_text(stack: &mut [XmlElement], value: String) -> Result<(), ComposeError> {
    if stack.is_empty() {
        if value.trim().is_empty() {
            return Ok(());
        }
        return Err(super::malformed(
            "XML text appeared outside the root element".to_owned(),
        ));
    }
    if value.is_empty() {
        return Ok(());
    }
    if let Some(XmlNode::Text(previous)) =
        stack.last_mut().and_then(|entry| entry.children.last_mut())
    {
        previous.push_str(&value);
    } else if let Some(parent) = stack.last_mut() {
        parent.children.push(XmlNode::Text(value));
    }
    Ok(())
}

fn validate_parse_depth(depth: usize) -> Result<(), ComposeError> {
    if depth > MAXIMUM_NESTING_DEPTH {
        return Err(ERRORS
            .input_limit
            .error(sc_error::fill(XML_NESTING_DEPTH, &[&MAXIMUM_NESTING_DEPTH])));
    }
    Ok(())
}
