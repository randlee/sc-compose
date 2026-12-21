//! Content-detected JSON/YAML variable files and their shared validation boundary.

use crate::details::ErrorExt;
use crate::messages::{FAILED_TO_READ_5, JSON_INTEGER_IS, UNSUPPORTED_YAML_MERGE};
use std::collections::BTreeMap;
use std::path::Path;

use crate::{ComposeError, InputValue, RecoveryHint, RecoveryHintKind, VariableName};

mod decode;
mod json;
mod validate;
mod yaml;

#[cfg(test)]
use decode::out_of_range_integer;
#[cfg(test)]
use yaml::scan_yaml_line;

/// Read a variable file, detecting JSON or YAML from its contents.
///
/// # Errors
/// Returns a coded configuration error for unreadable files, invalid documents,
/// unsupported YAML merge keys, or invalid variable names and values.
pub fn load_var_file(path: &Path) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let contents = std::fs::read_to_string(path).map_err(|error| {
        crate::codes::err_config_read(sc_error::fill(FAILED_TO_READ_5, &[&path.display()]))
            .with_source(error)
            .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath {
                path: path.to_owned(),
            }))
    })?;
    parse_var_file_contents(&contents)
}

/// Decode a variable-file document without reading a file or process state.
///
/// # Errors
/// Returns a coded configuration error for invalid documents, unsupported YAML
/// merge keys, or invalid variable names and values.
pub fn parse_var_file_contents(
    contents: &str,
) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let object =
        decode::decode_var_file(contents).map_err(VarFileDecodeError::into_config_error)?;
    validate::validate_var_object(object)
}

/// Decode an input value through the variable-file parsing and value checks.
///
/// Unlike a variable file, the input may be a scalar or sequence as well as an object.
/// # Errors
/// Returns a typed parse, merge-key, integer-range, or input-value failure.
pub fn parse_input_value_contents(contents: &str) -> Result<InputValue, crate::ComposeError> {
    let value =
        match decode::decode_input(contents).map_err(VarFileDecodeError::into_config_error)? {
            decode::DecodedInput::Json(value) => value,
            decode::DecodedInput::Yaml(value) => {
                crate::input_value_from_yaml(value).map_err(|error| {
                    sc_error::Error::from_code(error.code(), error.to_string())
                        .with_class(crate::codes::VALIDATION)
                        .with_source(error)
                })?
            }
        };
    Ok(value)
}

#[derive(Debug)]
enum VarFileDecodeError {
    InvalidFormat(serde_yaml::Error),
    OutOfRangeInteger { value: String },
    UnsupportedYamlMergeKey { line: usize, column: usize },
    NotAnObject,
}

impl VarFileDecodeError {
    fn into_config_error(self) -> ComposeError {
        match self {
            Self::InvalidFormat(error) => {
                crate::codes::err_config_parse("var-file must be valid JSON or YAML")
                    .with_source(error)
            }
            Self::OutOfRangeInteger { value } => {
                crate::codes::err_config_varfile(sc_error::fill(JSON_INTEGER_IS, &[&value]))
            }
            Self::UnsupportedYamlMergeKey { line, column } => crate::codes::err_config_varfile(
                sc_error::fill(UNSUPPORTED_YAML_MERGE, &[&line, &column]),
            ),
            Self::NotAnObject => crate::codes::err_config_varfile(
                "var-file top-level value must be an object (JSON) or mapping (YAML)",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::fs_fixture::temp_root;

    use super::decode::decode_var_file;
    use super::validate::validate_var_object;
    use super::*;

    #[test]
    fn json_checked_values_preserve_types_without_yaml_scalar_coercion() {
        let source = r#"{"strings":["012","true","null","1e400"],"numbers":[-9223372036854775808,18446744073709551615,-0.0,1.25e100],"nested":{"true":false,"123":[null,{"kept":"value"}]}}"#;
        let values = parse_var_file_contents(source).unwrap();
        assert_eq!(
            serde_json::to_value(values).unwrap(),
            serde_json::from_str::<serde_json::Value>(source).unwrap()
        );
    }

    #[test]
    fn missing_var_file_reports_config_read() {
        let root = temp_root("missing-var-file");
        let path = root.join("missing.json");

        let error = load_var_file(&path).unwrap_err();

        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_READ));
    }

    #[test]
    fn directory_var_file_reports_config_read_with_inspect_hint() {
        let root = temp_root("directory-var-file");
        let path = root.join("directory");
        std::fs::create_dir(&path).unwrap();

        let error = load_var_file(&path).unwrap_err();

        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_READ));
        assert_eq!(
            crate::recovery_hints(&error).to_vec(),
            vec![RecoveryHint::new(RecoveryHintKind::InspectPath { path })]
        );
    }

    #[test]
    fn out_of_range_json_integers_fail_closed() {
        for contents in [
            r#"{"n": -9223372036854775809}"#,
            r#"{"n": 18446744073709551616}"#,
        ] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(
                error.code(),
                Some(crate::codes::ERR_CONFIG_VARFILE),
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn out_of_range_json_integer_scanner_ignores_quoted_digit_runs() {
        assert_eq!(
            out_of_range_integer(r#"{"text":"-9223372036854775809 and 18446744073709551616"}"#),
            None
        );
        assert_eq!(
            out_of_range_integer(r#"{"n":18446744073709551616}"#),
            Some("18446744073709551616".to_owned())
        );
    }

    #[test]
    fn json_integer_scanner_enforces_exact_boundaries() {
        let cases = [
            (
                r#"{"n":-9223372036854775809}"#,
                Some("-9223372036854775809"),
            ),
            (r#"{"n":-9223372036854775808}"#, None),
            (r#"{"n":-42}"#, None),
            (r#"{"n":0}"#, None),
            (r#"{"n":9223372036854775807}"#, None),
            (r#"{"n":9223372036854775808}"#, None),
            (r#"{"n":18446744073709551615}"#, None),
            (
                r#"{"n":18446744073709551616}"#,
                Some("18446744073709551616"),
            ),
        ];

        for (contents, expected) in cases {
            assert_eq!(
                out_of_range_integer(contents).as_deref(),
                expected,
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn in_range_json_integer_boundaries_remain_exact() {
        let cases = [
            (
                r#"{"n": -9223372036854775808}"#,
                serde_json::json!(i64::MIN),
            ),
            (r#"{"n": -42}"#, serde_json::json!(-42)),
            (r#"{"n": 0}"#, serde_json::json!(0)),
            (r#"{"n": 9223372036854775807}"#, serde_json::json!(i64::MAX)),
            (
                r#"{"n": 18446744073709551615}"#,
                serde_json::json!(u64::MAX),
            ),
        ];

        for (contents, expected) in cases {
            let vars = parse_var_file_contents(contents).unwrap();
            assert_eq!(vars[&VariableName::new("n").unwrap()], expected);
        }
    }

    #[test]
    fn yaml_integers_follow_the_i64_u64_range_in_every_resolved_form() {
        for contents in [
            "x: 18446744073709551616\n",
            "x: -9223372036854775809\n",
            "a: &x 18446744073709551616\nb: *x\n",
            "18446744073709551616: x\n",
            "x: [1, {y: 18446744073709551616}]\n",
            "x: 0x10000000000000000\n",
            "x: 0o3777777777777777777777\n",
            "x: !!int 18446744073709551616\n",
            "x: -0x8000000000000001\n",
        ] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(
                error.code(),
                Some(crate::codes::ERR_CONFIG_VARFILE),
                "contents: {contents}"
            );
        }
        for contents in [
            "x: 18446744073709551615\n",
            "x: -9223372036854775808\n",
            "x: 0xFFFFFFFFFFFFFFFF\n",
            "x: 0b1_0000000000000000000000000000000000000000000000000000000000000000\n",
        ] {
            assert!(
                parse_var_file_contents(contents).is_ok(),
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn yaml_out_of_range_integer_has_the_json_varfile_code() {
        for contents in ["n: -9223372036854775809\n", "n: 18446744073709551616\n"] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(
                error.code(),
                Some(crate::codes::ERR_CONFIG_VARFILE),
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn decoded_json_and_yaml_objects_share_validated_conversion() {
        let json = decode_var_file(r#"{"name":"world","items":[{"id":1}],"enabled":true}"#)
            .expect("JSON object");
        let yaml = decode_var_file("name: world\nitems:\n  - id: 1\nenabled: true\n")
            .expect("YAML object");

        assert_eq!(
            validate_var_object(json).unwrap(),
            validate_var_object(yaml).unwrap()
        );
    }

    #[test]
    fn top_level_non_object_codes_are_format_neutral() {
        let json = parse_var_file_contents("42").unwrap_err();
        let yaml = parse_var_file_contents("hello").unwrap_err();

        assert_eq!(json.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
        assert_eq!(yaml.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
    }

    #[test]
    fn all_top_level_non_object_shapes_share_the_same_code() {
        let codes = ["42", "[1, 2, 3]", "hello", "- one\n- two\n"]
            .into_iter()
            .map(|contents| parse_var_file_contents(contents).unwrap_err().code())
            .collect::<Vec<_>>();

        assert!(
            codes
                .iter()
                .all(|code| *code == Some(crate::codes::ERR_CONFIG_VARFILE))
        );
    }

    #[test]
    fn valid_object_shapes_remain_supported() {
        parse_var_file_contents(r#"{"name":"world"}"#).unwrap();
        parse_var_file_contents("name: world\n").unwrap();
    }

    #[test]
    fn unrelated_varfile_messages_remain_unchanged() {
        let merge_error =
            parse_var_file_contents("defaults: &defaults\n  name: base\nitem:\n  <<: *defaults\n")
                .unwrap_err();
        assert_eq!(merge_error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));

        let invalid_error = parse_var_file_contents("{\n").unwrap_err();
        assert_eq!(invalid_error.code(), Some(crate::codes::ERR_CONFIG_PARSE));
    }

    #[test]
    fn decode_and_validation_preserve_source_specific_boundaries() {
        assert_eq!(
            parse_var_file_contents("[1, 2, 3]").unwrap_err().code(),
            Some(crate::codes::ERR_CONFIG_VARFILE)
        );
        assert_eq!(
            parse_var_file_contents("- one\n- two\n")
                .unwrap_err()
                .code(),
            Some(crate::codes::ERR_CONFIG_VARFILE)
        );
        assert_eq!(
            parse_var_file_contents("value:\n  1: invalid-key\n")
                .unwrap_err()
                .code(),
            Some(crate::codes::ERR_VAL_OBJECT_SHAPE)
        );
        assert_eq!(
            parse_var_file_contents("{\n").unwrap_err().code(),
            Some(crate::codes::ERR_CONFIG_PARSE)
        );
    }

    #[test]
    fn duplicate_keys_remain_rejected_at_decode_boundary() {
        for contents in [
            r#"{"outer":{"name":"one","name":"two"}}"#,
            "outer:\n  name: one\n  name: two\n",
        ] {
            assert_eq!(
                parse_var_file_contents(contents).unwrap_err().code(),
                Some(crate::codes::ERR_CONFIG_PARSE),
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn invalid_variable_name_remains_a_var_file_error() {
        let error = parse_var_file_contents("bad key: value").unwrap_err();

        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
    }

    #[test]
    fn exact_issue_166_reproduction_fails_before_tagged_value_unwrapping() {
        let contents = "defaults: &defaults\n  base: /tmp\n  name: base\nitem:\n  <<: *defaults\n  name: override\n";

        let error = parse_var_file_contents(contents).unwrap_err();

        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
        let message = error.to_string();
        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
        assert!(message.contains("expand the mapping explicitly"));
    }

    #[test]
    fn nested_multiple_and_precedence_merges_are_all_rejected() {
        for contents in [
            "defaults: &defaults\n  name: inherited\nouter:\n  inner:\n    <<: *defaults\n",
            "first: &first\n  a: one\nsecond: &second\n  b: two\nmerged:\n  <<: [*first, *second]\n",
            "defaults: &defaults\n  name: inherited\nitem:\n  name: explicit\n  <<: *defaults\n",
        ] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(
                error.code(),
                Some(crate::codes::ERR_CONFIG_VARFILE),
                "contents: {contents}"
            );
            assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
        }
    }

    #[test]
    fn aliases_without_merge_keys_remain_supported() {
        let vars = parse_var_file_contents(
            "defaults: &defaults\n  base: /tmp\n  name: base\nitem: *defaults\n",
        )
        .expect("plain aliases are not merge keys");

        assert_eq!(
            vars[&VariableName::new("item").unwrap()],
            serde_json::json!({"base": "/tmp", "name": "base"})
        );
    }

    #[test]
    fn quoted_merge_key_is_an_ordinary_yaml_key() {
        let vars = parse_var_file_contents("config:\n  '<<': literal\n").expect("quoted key");

        assert_eq!(
            vars[&VariableName::new("config").unwrap()],
            serde_json::json!({"<<": "literal"})
        );
    }

    #[test]
    fn comments_and_block_scalar_text_are_not_merge_keys() {
        let contents = "comment: value # <<: *defaults\nitem: |\n  <<: *defaults\n";
        let vars = parse_var_file_contents(contents).expect("comment and block text");

        assert_eq!(
            vars[&VariableName::new("item").unwrap()],
            serde_json::json!("<<: *defaults\n")
        );
    }

    #[test]
    fn doubled_single_quote_preserves_option_b_scanner_behavior() {
        let merge_line = "map: {item: 'it''s', <<: *defaults}";
        let merge_index = scan_yaml_line(merge_line)
            .merge_key
            .expect("merge key after doubled quote should remain visible");
        assert_eq!(&merge_line[merge_index..merge_index + 2], "<<");

        let block_line = "item: 'it''s' |";
        assert!(scan_yaml_line(block_line).block_scalar);

        let quoted_merge_line = "map: {'it''s <<: *defaults'}";
        assert_eq!(scan_yaml_line(quoted_merge_line).merge_key, None);
        assert!(!scan_yaml_line("item: 'it''s |'").block_scalar);
    }

    #[test]
    fn json_merge_shaped_keys_are_unaffected() {
        let vars = parse_var_file_contents(r#"{"config":{"<<":"literal"}}"#)
            .expect("JSON keys are not YAML merge syntax");

        assert_eq!(
            vars[&VariableName::new("config").unwrap()],
            serde_json::json!({"<<": "literal"})
        );
    }

    #[test]
    fn malformed_yaml_still_reports_a_parse_error() {
        let error = parse_var_file_contents("item:\n  <<: [unterminated\n").unwrap_err();

        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_PARSE));
    }

    #[test]
    fn cyclic_and_deep_merge_inputs_never_succeed() {
        let cyclic = "defaults: &defaults\n  <<: *defaults\n";
        let error = parse_var_file_contents(cyclic).unwrap_err();
        assert!(
            [
                Some(crate::codes::ERR_CONFIG_PARSE),
                Some(crate::codes::ERR_CONFIG_VARFILE)
            ]
            .contains(&error.code())
        );

        let mut deep = String::from("defaults: &defaults\n  leaf: value\nroot:\n");
        for depth in 0..32 {
            deep.push_str(&" ".repeat(2 + depth * 2));
            deep.push_str("level:\n");
        }
        deep.push_str(&" ".repeat(66));
        deep.push_str("<<: *defaults\n");

        let error = parse_var_file_contents(&deep).unwrap_err();
        assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_VARFILE));
    }

    #[test]
    fn merge_syntax_inside_a_block_scalar_is_not_a_merge_key() {
        let vars = parse_var_file_contents("text: |\n  <<: literal\n").expect("literal text");

        assert_eq!(
            vars[&VariableName::new("text").unwrap()],
            serde_json::json!("<<: literal\n")
        );
    }
}
