#![cfg(test)]

use serde_json::json;
use std::error::Error as _;

use crate::error::RecoveryHintKind;

use super::*;

fn variable(name: &str) -> VariableName {
    VariableName::new(name).unwrap()
}

fn occurrence(name: &str, rendered_text: &str) -> ExtractionOccurrence {
    ExtractionOccurrence {
        variable: variable(name),
        path: vec![OccurrencePathSegment::Node {
            label: "root".to_owned(),
            ordinal: 0,
        }],
        source: OccurrenceSource::Named {
            kind: "text".to_owned(),
            label: None,
        },
        rendered_text: Some(rendered_text.to_owned()),
    }
}

#[test]
fn request_validation_accepts_empty_filters_and_rejects_conflicts() {
    let name = variable("name");
    let request = ExtractRequest::new(
        "<x>{{ name }}</x>",
        "<x>Ada</x>",
        ExtractFormat::Xml,
        &[],
        &[],
    );
    request.validate().unwrap();

    let conflicting = ExtractRequest::new(
        "<x>{{ name }}</x>",
        "<x>Ada</x>",
        ExtractFormat::Xml,
        std::slice::from_ref(&name),
        std::slice::from_ref(&name),
    );
    let error = conflicting.validate().unwrap_err();
    assert_eq!(
        error.code(),
        Some(crate::codes::ERR_EXTRACT_INVALID_REQUEST)
    );
    assert_eq!(error.class(), crate::codes::CONFIG);
}

#[test]
fn request_validation_rejects_empty_sources_and_duplicate_filters() {
    let name = variable("name");
    let duplicate = [name.clone(), name.clone()];
    let request = ExtractRequest::new("<x/>", "<x/>", ExtractFormat::Xml, &duplicate, &[]);
    assert_eq!(
        request.validate().unwrap_err().code(),
        Some(crate::codes::ERR_EXTRACT_INVALID_REQUEST)
    );

    let empty = ExtractRequest::new("", "<x/>", ExtractFormat::Xml, &[], &[]);
    assert_eq!(
        empty.validate().unwrap_err().code(),
        Some(crate::codes::ERR_EXTRACT_INVALID_REQUEST)
    );
}

#[test]
fn valid_request_extracts_with_g2_engine() {
    let request = ExtractRequest::new(
        "<x>{{ name }}</x>",
        "<x>Ada</x>",
        ExtractFormat::Xml,
        &[],
        &[],
    );
    let report = extract(&request).unwrap();
    assert_eq!(report.values[&variable("name")], "Ada");
}

#[test]
fn raw_request_extracts_markdown_with_flat_text_evidence() {
    let report = extract(&ExtractRequest::new(
        "# {{ title }}\n\nOwner: {{ owner }}",
        "# Launch Plan\n\nOwner: Ada",
        ExtractFormat::Raw,
        &[],
        &[],
    ))
    .unwrap();

    assert_eq!(report.values[&variable("title")], "Launch Plan");
    assert_eq!(report.values[&variable("owner")], "Ada");
    assert_eq!(
        report.occurrences[0].source,
        ExtractionSource::Raw(RawExtractionSource::TextSpan)
    );
    assert_eq!(
        report.occurrences[0].path,
        vec![ExtractionPathSegment::Raw(RawPathSegment {
            byte_start: 2,
            byte_end: 13,
            line: 1,
            column: 3,
        })]
    );
    assert_eq!(
        report.occurrences[1].path[0],
        ExtractionPathSegment::Raw(RawPathSegment {
            byte_start: 22,
            byte_end: 25,
            line: 3,
            column: 8,
        })
    );
}

#[test]
fn weakly_anchored_variable_has_subunit_confidence() {
    let report = extract(&xml_request("<x>{{ value }}</x>", "<x>Ada</x>")).unwrap();

    assert_eq!(report.values[&variable("value")], "Ada");
    assert!(report.confidence > 0.0);
    assert!(report.confidence < 1.0);
}

#[test]
fn strong_match_confidence_exceeds_weak_match_confidence() {
    let weak = extract(&xml_request("<x>{{ value }}</x>", "<x>Ada</x>")).unwrap();
    let strong = extract(&xml_request(
        "<root><name>Hello {{ name }}!</name></root>",
        "<root><name>Hello Ada!</name></root>",
    ))
    .unwrap();

    assert!(strong.confidence > weak.confidence);
    assert!(strong.confidence > 0.99);
}

#[test]
fn errors_expose_canonical_codes_and_recovery_hints() {
    let invalid = ExtractRequest::new("", "<x/>", ExtractFormat::Xml, &[], &[])
        .validate()
        .unwrap_err();
    assert_eq!(
        invalid.code(),
        Some(crate::codes::ERR_EXTRACT_INVALID_REQUEST)
    );
    assert!(!crate::recovery_hints(&invalid).is_empty());

    let request = ExtractRequest::new(
        "<x>{{ name | upper }}</x>",
        "<x>Ada</x>",
        ExtractFormat::Xml,
        &[],
        &[],
    );
    let unsupported = extract(&request).unwrap_err();
    assert_eq!(
        unsupported.code(),
        Some(crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED)
    );
    assert!(matches!(
        &crate::recovery_hints(&unsupported)[0].kind,
        RecoveryHintKind::UnsupportedConstruct { .. }
    ));

    let malformed = extract(&xml_request("<x>{{ value }}</x>", "<x")).unwrap_err();
    assert!(matches!(
        &crate::recovery_hints(&malformed)[0].kind,
        RecoveryHintKind::InspectInput { .. }
    ));

    let ambiguous =
        extract(&xml_request("<x>{{ first }}{{ second }}</x>", "<x>AB</x>")).unwrap_err();
    assert!(matches!(
        &crate::recovery_hints(&ambiguous)[0].kind,
        RecoveryHintKind::DisambiguateOccurrences { .. }
    ));

    let duplicate = crate::extract::error::ambiguous(
        "variable has multiple structural occurrences: name",
        Some(OccurrenceIndex(1)),
        RecoveryHintKind::DisambiguateOccurrences {
            description: "select one XML occurrence path or rename the repeated variable"
                .to_owned(),
        },
    );
    assert!(matches!(
        &crate::recovery_hints(&duplicate)[0].kind,
        RecoveryHintKind::DisambiguateOccurrences { .. }
    ));
}

#[test]
fn report_and_diagnostic_serialization_is_stable() {
    let diagnostic = ExtractionDiagnostic::new(
        crate::codes::ERR_EXTRACT_UNSUPPORTED,
        ExtractionDiagnosticKind::Unsupported,
        "filter is outside the reversible subset",
        Some(OccurrenceIndex(2)),
    );
    let report = ExtractionReport::new(
        BTreeMap::from([(variable("answer"), "42".to_owned())]),
        vec![occurrence("answer", "42")],
        0.75,
        vec![diagnostic.clone()],
    )
    .unwrap();

    let serialized = serde_json::to_value(&report).unwrap();
    assert_eq!(serialized["values"]["answer"], json!("42"));
    assert_eq!(serialized["confidence"], json!(0.75));
    assert_eq!(
        serialized["diagnostics"][0]["code"],
        json!("ERR_EXTRACT_UNSUPPORTED")
    );
    assert_eq!(serialized["diagnostics"][0]["kind"], json!("unsupported"));
    assert_eq!(serialized["diagnostics"][0]["occurrence"], json!(2));
}

#[test]
fn confidence_rejects_non_finite_and_out_of_range_values() {
    for confidence in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.01, 1.01] {
        let result = ExtractionReport::<OccurrencePathSegment, OccurrenceSource>::new(
            BTreeMap::new(),
            Vec::new(),
            confidence,
            Vec::new(),
        );
        assert_eq!(
            result.unwrap_err().code(),
            Some(crate::codes::ERR_EXTRACT_INVALID_REQUEST)
        );
    }
}

#[test]
fn same_variable_occurrences_are_reported_without_map_overwrite() {
    let report = ExtractionReport::new(
        BTreeMap::new(),
        vec![occurrence("name", "Ada"), occurrence("name", "Grace")],
        1.0,
        Vec::new(),
    )
    .unwrap();
    assert!(!report.values.contains_key(&variable("name")));
    assert_eq!(
        report.diagnostics[0].kind,
        ExtractionDiagnosticKind::Ambiguous
    );
    assert_eq!(report.diagnostics[0].occurrence, Some(OccurrenceIndex(1)));
}

#[test]
fn string_value_semantics_do_not_infer_a_number() {
    let report = ExtractionReport::new(
        BTreeMap::from([(variable("count"), "42".to_owned())]),
        vec![occurrence("count", "42")],
        1.0,
        Vec::new(),
    )
    .unwrap();
    assert_eq!(report.values[&variable("count")], "42");
}

fn xml_request<'a>(template: &'a str, rendered: &'a str) -> ExtractRequest<'a> {
    ExtractRequest::new(template, rendered, ExtractFormat::Xml, &[], &[])
}

fn json_request<'a>(template: &'a str, rendered: &'a str) -> ExtractRequest<'a> {
    ExtractRequest::new(template, rendered, ExtractFormat::Json, &[], &[])
}

#[test]
fn json_unit_extracts_format_specific_paths_and_source() {
    let report = extract(&json_request(
        r#"{"profile":{"name":"{{ name }}"}}"#,
        r#"{"profile":{"name":"Ada"}}"#,
    ))
    .unwrap();

    assert_eq!(report.values[&variable("name")], "Ada");
    assert_eq!(
        report.occurrences[0].path,
        vec![
            ExtractionPathSegment::Json(JsonPathSegment::ObjectKey {
                key: "profile".to_owned(),
            }),
            ExtractionPathSegment::Json(JsonPathSegment::ObjectKey {
                key: "name".to_owned(),
            }),
        ]
    );
    assert_eq!(
        report.occurrences[0].source,
        ExtractionSource::Json(JsonExtractionSource::StringValue)
    );
}

#[test]
fn json_unit_parser_errors_retain_the_parser_source() {
    let error = extract(&json_request(
        r#"{"name":"{{ name }}"}"#,
        r#"{"name":"Ada""#,
    ))
    .unwrap_err();

    assert_eq!(error.code(), Some(crate::codes::ERR_EXTRACT_JSON_MALFORMED));
    assert!(error.source().is_some());
}

#[test]
fn xml_extracts_attributes_text_and_static_prefix_suffix() {
    let report = extract(&xml_request(
        r#"<doc id="{{ id }}"><name>Hello {{ name }}!</name></doc>"#,
        r#"<doc id="42"><name>Hello Ada!</name></doc>"#,
    ))
    .unwrap();

    assert_eq!(report.values[&variable("id")], "42");
    assert_eq!(report.values[&variable("name")], "Ada");
    assert!(report.occurrences.iter().any(|occurrence| {
        occurrence.variable == variable("id")
            && occurrence.source
                == ExtractionSource::Xml(XmlExtractionSource::Attribute {
                    name: "id".to_owned(),
                })
    }));
}

#[test]
fn xml_repeated_siblings_use_distinct_structural_ordinals() {
    let report = extract(&xml_request(
        "<root><item>{{ first }}</item><item>{{ second }}</item></root>",
        "<root><item>A</item><item>B</item></root>",
    ))
    .unwrap();

    assert_eq!(report.values[&variable("first")], "A");
    assert_eq!(report.values[&variable("second")], "B");
    let item_ordinals = report
        .occurrences
        .iter()
        .map(|occurrence| occurrence.path[1].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        item_ordinals,
        vec![
            ExtractionPathSegment::Xml(XmlPathSegment::Element {
                name: "item".to_owned(),
                ordinal: 0,
            }),
            ExtractionPathSegment::Xml(XmlPathSegment::Element {
                name: "item".to_owned(),
                ordinal: 1,
            }),
        ]
    );
}

#[test]
fn xml_decodes_entities_preserves_whitespace_and_supports_empty_values() {
    let report = extract(&xml_request(
        "<root><value>  {{ value }}  </value><empty>{{ empty }}</empty></root>",
        "<root><value>  A &amp; B  </value><empty/></root>",
    ))
    .unwrap();

    assert_eq!(report.values[&variable("value")], "A & B");
    assert_eq!(report.values[&variable("empty")], "");
}

#[test]
fn xml_attribute_values_apply_xml_whitespace_normalization() {
    let report = extract(&xml_request(
        r#"<doc data="{{ value }}"/>"#,
        "<doc data=\"a\tb\rc\nd &amp; e\"/>",
    ))
    .unwrap();

    assert_eq!(report.values[&variable("value")], "a b c d & e");
}

#[test]
fn xml_conflicting_same_variable_occurrences_are_ambiguous() {
    let report = extract(&xml_request(
        "<root><item>{{ name }}</item><item>{{ name }}</item></root>",
        "<root><item>Ada</item><item>Grace</item></root>",
    ))
    .unwrap();

    assert!(!report.values.contains_key(&variable("name")));
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == crate::codes::ERR_EXTRACT_AMBIGUOUS
            && diagnostic.kind == ExtractionDiagnosticKind::Ambiguous
    }));
    assert_eq!(report.occurrences.len(), 2);
    assert!(report.confidence < 0.75);
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| { diagnostic.code == crate::codes::WARN_EXTRACT_LOW_CONFIDENCE })
    );
}

#[test]
fn xml_rejects_malformed_and_unsupported_inputs_without_values() {
    let malformed = extract(&xml_request("<root>{{ value }}</root>", "<root")).unwrap_err();
    assert_eq!(malformed.code(), Some(crate::codes::ERR_EXTRACT_MALFORMED));
    assert!(std::error::Error::source(&malformed).is_some());

    let unsupported = extract(&xml_request(
        "<root>{% if enabled %}{{ value }}{% endif %}</root>",
        "<root>value</root>",
    ))
    .unwrap_err();
    assert_eq!(
        unsupported.code(),
        Some(crate::codes::ERR_EXTRACT_XML_CONTROL_FLOW_UNSUPPORTED)
    );
}

#[test]
fn xml_rejects_dotted_expressions_as_unsupported() {
    let error = extract(&xml_request(
        "<root><name>{{ user.name }}</name></root>",
        "<root><name>Ada</name></root>",
    ))
    .unwrap_err();

    assert!(error.detail::<crate::ExtractionDiagnostic>().is_some());
    assert_eq!(
        error.code(),
        Some(crate::codes::ERR_EXTRACT_TEMPLATE_UNSUPPORTED)
    );
}

#[test]
fn xml_extracts_underscore_and_hyphen_scalar_names() {
    let report = extract(&xml_request(
        "<root><value>{{ under_score }} {{ hy-phen }}</value></root>",
        "<root><value>Ada Grace</value></root>",
    ))
    .unwrap();

    assert_eq!(report.values[&variable("under_score")], "Ada");
    assert_eq!(report.values[&variable("hy-phen")], "Grace");
}

#[test]
fn xml_reports_missing_occurrences_without_fabricating_values() {
    let report = extract(&xml_request(
        "<root><name>{{ name }}</name></root>",
        "<root></root>",
    ))
    .unwrap();

    assert!(report.values.is_empty());
    assert!(report.confidence.abs() < f64::EPSILON);
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == crate::codes::WARN_EXTRACT_NOT_OBSERVED
            && diagnostic.kind == ExtractionDiagnosticKind::NotObserved
    }));
}

#[test]
fn xml_extracts_whitespace_padded_bare_variable_from_empty_element() {
    let report = extract(&xml_request(
        "<root><value> {{ value }} </value></root>",
        "<root><value/></root>",
    ))
    .unwrap();

    assert_eq!(report.values[&variable("value")], "");
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == crate::codes::WARN_EXTRACT_NOT_OBSERVED)
    );
}

#[test]
fn xml_rejects_ambiguous_namespace_policy() {
    let error = extract(&xml_request(
        "<root xmlns:p=\"urn:test\"><p:item>{{ value }}</p:item></root>",
        "<root xmlns:p=\"urn:test\"><p:item>Ada</p:item></root>",
    ))
    .unwrap_err();

    assert_eq!(
        error.code(),
        Some(crate::codes::ERR_EXTRACT_XML_NAMESPACE_UNSUPPORTED)
    );
}

#[test]
fn adapter_source_projections_preserve_format_specific_evidence() {
    let sources = [
        (
            ExtractionSource::Xml(XmlExtractionSource::Attribute { name: "id".into() }),
            "attribute",
            Some("id"),
        ),
        (
            ExtractionSource::Xml(XmlExtractionSource::TextNode),
            "text_node",
            None,
        ),
        (
            ExtractionSource::Xml(XmlExtractionSource::ElementContent),
            "element_content",
            None,
        ),
        (
            ExtractionSource::Json(JsonExtractionSource::StringValue),
            "string_value",
            None,
        ),
        (
            ExtractionSource::Yaml(YamlExtractionSource::StringScalar),
            "string_scalar",
            None,
        ),
        (
            ExtractionSource::Toml(TomlExtractionSource::StringValue),
            "string_value",
            None,
        ),
        (
            ExtractionSource::Raw(RawExtractionSource::TextSpan),
            "text_span",
            None,
        ),
    ];
    for (source, kind, name) in sources {
        assert_eq!((source.kind(), source.name()), (kind, name));
    }
}

#[test]
fn adapter_path_projections_preserve_format_specific_evidence() {
    let segments = [
        (
            ExtractionPathSegment::Xml(XmlPathSegment::Element {
                name: "root".into(),
                ordinal: 2,
            }),
            "element",
            Some("root"),
            Some(2),
        ),
        (
            ExtractionPathSegment::Xml(XmlPathSegment::Attribute { name: "id".into() }),
            "attribute",
            Some("id"),
            None,
        ),
        (
            ExtractionPathSegment::Json(JsonPathSegment::ObjectKey { key: "x".into() }),
            "object_key",
            Some("x"),
            None,
        ),
        (
            ExtractionPathSegment::Json(JsonPathSegment::ArrayIndex { index: 3 }),
            "array_index",
            None,
            Some(3),
        ),
        (
            ExtractionPathSegment::Yaml(YamlPathSegment::MappingKey { key: "y".into() }),
            "mapping_key",
            Some("y"),
            None,
        ),
        (
            ExtractionPathSegment::Yaml(YamlPathSegment::SequenceIndex { index: 4 }),
            "sequence_index",
            None,
            Some(4),
        ),
        (
            ExtractionPathSegment::Toml(TomlPathSegment::TableKey { key: "z".into() }),
            "table_key",
            Some("z"),
            None,
        ),
        (
            ExtractionPathSegment::Toml(TomlPathSegment::ArrayIndex { index: 5 }),
            "array_index",
            None,
            Some(5),
        ),
        (
            ExtractionPathSegment::Raw(RawPathSegment {
                byte_start: 0,
                byte_end: 2,
                line: 1,
                column: 1,
            }),
            "text_span",
            None,
            None,
        ),
    ];
    for (segment, kind, name, ordinal) in segments {
        assert_eq!(
            (segment.kind(), segment.name(), segment.ordinal()),
            (kind, name, ordinal)
        );
    }
}

#[test]
fn extract_error_carries_hint_kinds_per_format() {
    for (format, template, rendered) in [
        (ExtractFormat::Json, r#"{"value":"{{ value }}"}"#, "{"),
        (ExtractFormat::Yaml, "value: '{{ value }}'", "value: ["),
        (ExtractFormat::Toml, "value = '{{ value }}'", "value = ["),
        (ExtractFormat::Xml, "<value>{{ value }}</value>", "<value"),
    ] {
        let error =
            extract(&ExtractRequest::new(template, rendered, format, &[], &[])).unwrap_err();
        assert!(
            matches!(
                crate::recovery_hints(&error).first().map(|hint| &hint.kind),
                Some(RecoveryHintKind::InspectInput { .. })
            ),
            "{format:?}: {error}"
        );
        assert!(
            error.detail::<ExtractionDiagnostic>().is_some(),
            "{format:?}"
        );
    }
}
