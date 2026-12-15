//! Shared structural extraction sequencing; format adapters retain their parsers and guards.

use super::{ExtractError, ExtractRequest, ExtractionReport, confidence, input_limits, structural};
use crate::messages::TEMPLATE_FRONTMATTER_IS;

pub(super) const MAXIMUM_NESTING_DEPTH: usize = 64;

pub(super) const MAXIMUM_INPUT_BYTES: usize = 1_048_576;
pub(super) const MAXIMUM_OCCURRENCES: usize = 10_000;

pub(super) type ValidateValues<T> = fn(&T, &T) -> Result<(), ExtractError>;

pub(super) struct FormatSpec<T> {
    pub(super) format: structural::Format,
    pub(super) validate_values: Option<ValidateValues<T>>,
}

pub(super) fn extract<T, P, S: Clone>(
    request: &ExtractRequest<'_>,
    spec: &FormatSpec<T>,
    parse: fn(&str, bool) -> Result<T, ExtractError>,
    node: for<'a> fn(&'a T) -> structural::Node<'a>,
    map_path: fn(structural::Segment) -> P,
    source: S,
) -> Result<ExtractionReport<P, S>, ExtractError> {
    let label = spec.format.errors().name;
    let errors = spec.format.errors();
    input_limits::validate_input_size(
        request.template,
        "template",
        label,
        MAXIMUM_INPUT_BYTES,
        &errors.input_limit,
    )?;
    input_limits::validate_input_size(
        request.rendered,
        &format!("rendered {label}"),
        label,
        MAXIMUM_INPUT_BYTES,
        &errors.input_limit,
    )?;
    let parsed =
        crate::frontmatter::parse_template_document(request.template).map_err(|error| {
            errors
                .template
                .error(crate::fill(TEMPLATE_FRONTMATTER_IS, &[&label, &error]))
        })?;
    let template = parse(parsed.body(), true)?;
    let rendered = parse(request.rendered, false)?;
    if let Some(validate) = spec.validate_values {
        validate(&template, &rendered)?;
    }
    let matched = structural::match_document(
        &node(&template),
        &node(&rendered),
        spec.format,
        MAXIMUM_OCCURRENCES,
    )?;
    let confidence =
        confidence::evidence_confidence(matched.compared_values, matched.compared_values);
    let (values, occurrences) = super::collect_captures(
        request,
        matched.captures.into_iter().map(|capture| {
            (
                capture.variable,
                capture.path.into_iter().map(map_path).collect(),
                source.clone(),
                capture.rendered_text,
            )
        }),
    );
    ExtractionReport::new_with_ambiguity_code(
        values,
        occurrences,
        confidence,
        Vec::new(),
        errors.ambiguity.code,
    )
}
