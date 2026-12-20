//! XML structural and block-content matching.

use crate::messages::XML_EXTRACTION_EXCEEDED;
use std::collections::BTreeMap;

use super::{
    Capture, ComposeError, ERRORS, Evidence, MAX_XML_OCCURRENCES, XmlDocument, XmlElementId,
    XmlExtractionSource, XmlNode, XmlPathSegment, is_single_variable, map_raw_text_error,
    parse_value_segments,
};
use super::{raw_text, xml_serialize};

struct MatchDocuments<'a> {
    template: &'a XmlDocument,
    rendered: &'a XmlDocument,
}

pub(super) fn match_element(
    template_document: &XmlDocument,
    template_id: XmlElementId,
    rendered_document: &XmlDocument,
    rendered_id: XmlElementId,
    path: &mut Vec<XmlPathSegment>,
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ComposeError> {
    let template = template_document.element(template_id);
    let rendered = rendered_document.element(rendered_id);
    if template.name != rendered.name {
        return Err(ERRORS.element.error(sc_error::fill(
            crate::codes::ERR_EXTRACT_XML_ELEMENT_MISMATCH.message(),
            &[&template.name, &rendered.name],
        )));
    }
    evidence.structural_matches += 1;
    let documents = MatchDocuments {
        template: template_document,
        rendered: rendered_document,
    };
    match_attributes(template, rendered, path, captures, evidence)?;
    match_children(&documents, template, rendered, path, captures, evidence)
}

fn match_attributes(
    template: &super::XmlElement,
    rendered: &super::XmlElement,
    path: &[XmlPathSegment],
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ComposeError> {
    if template.attributes.len() != rendered.attributes.len()
        || template
            .attributes
            .keys()
            .any(|name| !rendered.attributes.contains_key(name))
    {
        return Err(ERRORS.attribute.error(sc_error::fill(
            crate::codes::ERR_EXTRACT_XML_ATTRIBUTE_MISMATCH.message(),
            &[&template.name],
        )));
    }
    for (name, template_value) in &template.attributes {
        let rendered_value = rendered
            .attributes
            .get(name)
            .expect("attribute presence checked above");
        let mut attribute_path = path.to_owned();
        attribute_path.push(XmlPathSegment::Attribute { name: name.clone() });
        match_value(
            template_value,
            rendered_value,
            &attribute_path,
            &XmlExtractionSource::Attribute { name: name.clone() },
            captures,
            evidence,
        )?;
    }
    Ok(())
}

fn match_children(
    documents: &MatchDocuments<'_>,
    template: &super::XmlElement,
    rendered: &super::XmlElement,
    path: &mut Vec<XmlPathSegment>,
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ComposeError> {
    let template_children = &template.children;
    let rendered_children = &rendered.children;

    // A full-content placeholder is the one approved shape whose rendered
    // child list is intentionally allowed to differ from the template. The
    // candidate is still matched through the shared raw-text matcher; XML's
    // format-specific responsibility here is only to provide a deterministic
    // representation of the parsed child nodes.
    if rendered_children
        .iter()
        .any(|child| matches!(child, XmlNode::Element(_)))
        && match_full_content(
            documents.rendered,
            template_children,
            rendered_children,
            path,
            captures,
            evidence,
        )?
    {
        return Ok(());
    }

    if let ([XmlNode::Text(value)], true) =
        (template_children.as_slice(), rendered_children.is_empty())
        && is_single_variable(value)
    {
        let segments = parse_value_segments(value.trim(), path)?;
        if let [raw_text::RawTextSegment::Variable(variable)] = segments.as_slice() {
            check_capture_limit(captures)?;
            captures.push(Capture {
                variable: variable.clone(),
                path: path.to_owned(),
                source: XmlExtractionSource::TextNode,
                rendered_text: String::new(),
            });
        }
        return Ok(());
    }

    if template_children.len() != rendered_children.len() {
        return Err(ERRORS.child.error(sc_error::fill(
            crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH.message(),
            &[&"child", &template.name],
        )));
    }

    match_child_sequence(
        documents,
        template,
        template_children,
        rendered_children,
        path,
        captures,
        evidence,
    )
}

fn match_child_sequence(
    documents: &MatchDocuments<'_>,
    template: &super::XmlElement,
    template_children: &[XmlNode],
    rendered_children: &[XmlNode],
    path: &mut Vec<XmlPathSegment>,
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ComposeError> {
    let mut element_ordinals = BTreeMap::<String, usize>::new();
    for (template_child, rendered_child) in template_children.iter().zip(rendered_children) {
        match (template_child, rendered_child) {
            (XmlNode::Text(template_text), XmlNode::Text(rendered_text)) => {
                match_value(
                    template_text,
                    rendered_text,
                    path,
                    &XmlExtractionSource::TextNode,
                    captures,
                    evidence,
                )?;
            }
            (XmlNode::Element(template_id), XmlNode::Element(rendered_id)) => {
                let template_element = documents.template.element(*template_id);
                let ordinal = element_ordinals
                    .entry(template_element.name.clone())
                    .or_default();
                path.push(XmlPathSegment::Element {
                    name: template_element.name.clone(),
                    ordinal: *ordinal,
                });
                *ordinal += 1;
                match_element(
                    documents.template,
                    *template_id,
                    documents.rendered,
                    *rendered_id,
                    path,
                    captures,
                    evidence,
                )?;
                path.pop();
            }
            _ => {
                return Err(ERRORS.child.error(sc_error::fill(
                    crate::codes::ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH.message(),
                    &[&"node", &template.name],
                )));
            }
        }
    }
    Ok(())
}

fn match_full_content(
    rendered_document: &XmlDocument,
    template_children: &[XmlNode],
    rendered_children: &[XmlNode],
    path: &[XmlPathSegment],
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<bool, ComposeError> {
    let [XmlNode::Text(value)] = template_children else {
        return Ok(false);
    };
    let segments = parse_value_segments(value.trim(), path)?;
    let [raw_text::RawTextSegment::Variable(variable)] = segments.as_slice() else {
        return Ok(false);
    };
    let rendered_content =
        xml_serialize::canonical_inner_content(rendered_document, rendered_children);
    let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
        segments: &[raw_text::RawTextSegment::Variable(variable.clone())],
        rendered_candidate: &rendered_content,
    })
    .map_err(|error| map_raw_text_error(error, path))?;
    evidence.structural_matches += 1;
    for capture in matched.captures {
        check_capture_limit(captures)?;
        captures.push(Capture {
            variable: capture.variable,
            path: path.to_owned(),
            source: XmlExtractionSource::ElementContent,
            rendered_text: capture.rendered_text,
        });
    }
    Ok(true)
}

fn match_value(
    template: &str,
    rendered: &str,
    path: &[XmlPathSegment],
    source: &XmlExtractionSource,
    captures: &mut Vec<Capture>,
    evidence: &mut Evidence,
) -> Result<(), ComposeError> {
    let segments = parse_value_segments(template, path)?;
    let variables = segments
        .iter()
        .filter_map(|segment| match segment {
            raw_text::RawTextSegment::Variable(variable) => Some(variable),
            raw_text::RawTextSegment::Static(_) => None,
        })
        .cloned()
        .collect::<Vec<_>>();
    let structurally_anchored = matches!(source, XmlExtractionSource::Attribute { .. })
        || segments.iter().any(|segment| {
            matches!(segment, raw_text::RawTextSegment::Static(static_text) if !static_text.is_empty())
        });
    if structurally_anchored && !variables.is_empty() {
        evidence.structural_matches += variables.len();
    }
    let matched = raw_text::match_raw_text(&raw_text::RawTextMatchInput {
        segments: &segments,
        rendered_candidate: rendered,
    })
    .map_err(|error| map_raw_text_error(error, path))?;
    evidence.static_matches += matched.static_matches;
    for capture in matched.captures {
        check_capture_limit(captures)?;
        debug_assert_eq!(&rendered[capture.span.clone()], capture.rendered_text);
        captures.push(Capture {
            variable: capture.variable,
            path: path.to_owned(),
            source: source.clone(),
            rendered_text: capture.rendered_text,
        });
    }
    Ok(())
}

fn check_capture_limit(captures: &[Capture]) -> Result<(), ComposeError> {
    if captures.len() >= MAX_XML_OCCURRENCES {
        return Err(ERRORS.input_limit.error(sc_error::fill(
            XML_EXTRACTION_EXCEEDED,
            &[&MAX_XML_OCCURRENCES],
        )));
    }
    Ok(())
}
