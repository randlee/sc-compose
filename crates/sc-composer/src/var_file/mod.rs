//! Content-detected JSON/YAML variable files and their shared validation boundary.

use crate::details::ErrorExt;
use crate::messages::FAILED_TO_READ_5;
use std::collections::BTreeMap;
use std::path::Path;

use crate::{ComposeError, InputValue, VariableName};

pub(crate) mod decode;
mod validate;

/// Read a variable file, detecting JSON or YAML from its contents.
///
/// # Errors
/// Returns a coded configuration error for unreadable files, invalid documents,
/// unsupported YAML merge keys, or invalid variable names and values.
pub fn load_var_file(path: &Path) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let contents = std::fs::read_to_string(path).map_err(|source| {
        let message = sc_error::fill(FAILED_TO_READ_5, &[&path.display()]);
        let error = if source.kind() == std::io::ErrorKind::InvalidData {
            crate::codes::err_config_read(message)
                .with_source(source)
                .with_field("path", path)
        } else {
            sc_error::Error::io(path, source)
        };
        error.with_inspect_path(path)
    })?;
    parse_var_file_contents(&contents).map_err(|error| error.with_field("path", path))
}

/// Decode a variable-file document without reading a file or process state.
///
/// # Errors
/// Returns a coded configuration error for invalid documents, unsupported YAML
/// merge keys, or invalid variable names and values.
pub fn parse_var_file_contents(
    contents: &str,
) -> Result<BTreeMap<VariableName, InputValue>, ComposeError> {
    let object = decode::decode_var_file(contents)
        .map_err(|error| error.with_class(crate::codes::CONFIG))?;
    validate::validate_var_object(object)
}

/// Decode an input value through the variable-file parsing and value checks.
///
/// Unlike a variable file, the input may be a scalar or sequence as well as an object.
/// # Errors
/// Returns a typed parse, merge-key, integer-range, or input-value failure.
pub fn parse_input_value_contents(contents: &str) -> Result<InputValue, crate::ComposeError> {
    match decode::decode_input(contents)? {
        decode::DecodedInput::Json(value) => Ok(value),
        decode::DecodedInput::Yaml(None) => Ok(serde_json::Value::Null),
        decode::DecodedInput::Yaml(Some(value)) => decode::into_input(value, ""),
    }
}

#[cfg(test)]
mod tests {
    use crate::fs_fixture::temp_root;

    use super::decode::decode_var_file;
    use super::validate::validate_var_object;
    use super::*;

    #[test]
    fn json_emoji_escape_errors_keep_key_and_original_column() {
        let error = parse_var_file_contents(r#"{"s": "\uD83D\uDE00", "v": 18446744073709551616}"#)
            .unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert!(
            error.message().contains("line 1, column 28"),
            "{}",
            error.message()
        );
        let error = parse_var_file_contents(r#"{"s":"\uD83D\uDE00","v":18446744073709551616}"#)
            .unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert!(error.message().contains("`v`"), "{}", error.message());
        assert!(
            error.message().contains("line 1, column 25"),
            "{}",
            error.message()
        );
        let error = parse_var_file_contents(r#"{"s":"\uD83D\uDE00","v":1,"v":2}"#).unwrap_err();
        assert!(error.message().contains("`v`"), "{}", error.message());
        assert!(error.message().contains("column 27"), "{}", error.message());
        let error =
            parse_var_file_contents(r#"{"\\ud83d":1,"v":18446744073709551616}"#).unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        let error =
            parse_var_file_contents(r#"{"\uD83D\uDE00":18446744073709551616}"#).unwrap_err();
        assert!(error.message().contains("😀"), "{}", error.message());
        assert!(error.message().contains("column 17"), "{}", error.message());
        let error =
            parse_var_file_contents(r#"{"a":["\uD83D\uDE00\uD83D\uDE00",18446744073709551616]}"#)
                .unwrap_err();
        assert!(error.message().contains("`a[1]`"), "{}", error.message());
        assert!(error.message().contains("column 34"), "{}", error.message());
    }

    #[test]
    fn var_file_parser_causes_preserve_the_reason() {
        use std::error::Error as _;
        for (source, expected) in [
            ("a: 1\n---\nb: 2\n", "multiple YAML documents"),
            ("a: *missing\n", "unknown anchor"),
            ("a: [\n", "expected node content"),
            ("a: !!int abc\n", "`abc` is not a valid !!int value"),
        ] {
            let error = parse_var_file_contents(source).unwrap_err();
            let cause = error.source().unwrap().to_string();
            assert!(cause.contains(expected), "{source}: {cause}");
        }
    }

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
    fn missing_var_file_reports_io_with_path() {
        let root = temp_root("missing-var-file");
        let path = root.join("missing.json");

        let error = load_var_file(&path).unwrap_err();

        assert_eq!(error.code(), sc_error::standard::ERR_IO);
    }

    #[test]
    fn directory_var_file_reports_io_with_inspect_hint() {
        let root = temp_root("directory-var-file");
        let path = root.join("directory");
        std::fs::create_dir(&path).unwrap();

        let error = load_var_file(&path).unwrap_err();

        assert_eq!(error.code(), sc_error::standard::ERR_IO);
        assert_eq!(
            crate::recovery_hints(&error).to_vec(),
            vec![crate::RecoveryHint::new(
                crate::RecoveryHintKind::InspectPath { path }
            )]
        );
    }

    /// The out-of-range literal the single parse reported, if any.
    fn out_of_range(contents: &str) -> Option<String> {
        let error = decode::decode_input(contents).err()?;
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        let message = error.message();
        let (_, rest) = message.split_once("JSON integer ")?;
        let (value, _) = rest.split_once(" is outside the representable range")?;
        Some(value.to_owned())
    }

    #[test]
    fn json_integer_literals_never_become_floats() {
        for digits in [
            "170141183460469231731687303715884105727",
            "170141183460469231731687303715884105728",
            "340282366920938463463374607431768211456",
            "1234567890123456789012345678901234567890",
        ] {
            let contents = format!(r#"{{"n": {digits}}}"#);
            let error = parse_var_file_contents(&contents).unwrap_err();
            assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE, "{digits}");
        }
        let floats =
            parse_var_file_contents(r#"{"a": 1e300, "b": 1.5e30, "c": 18446744073709551616.0}"#)
                .unwrap();
        assert_eq!(
            floats[&VariableName::new("a").unwrap()],
            serde_json::json!(1e300)
        );
    }

    #[test]
    fn yaml_integer_literals_outside_i64_u64_never_become_floats() {
        for digits in [
            "-9223372036854775809",
            "18446744073709551616",
            "170141183460469231731687303715884105727",
            "170141183460469231731687303715884105728",
            "340282366920938463463374607431768211456",
            "1234567890123456789012345678901234567890",
            "0x10000000000000000",
        ] {
            for contents in [
                format!("n: {digits}\n"),
                format!("n: [1, {digits}]\n"),
                format!("n: !!int {digits}\n"),
                format!("n: &a {digits}\nm: *a\n"),
            ] {
                let error = parse_var_file_contents(&contents).unwrap_err();
                assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE, "{contents}");
            }
        }
        let vars = parse_var_file_contents(
            "a: 18446744073709551615\nb: -9223372036854775808\nc: 1e30\nd: 1.5\ne: 0xFF\n",
        )
        .unwrap();
        assert_eq!(
            vars[&VariableName::new("a").unwrap()],
            serde_json::json!(u64::MAX)
        );
        assert_eq!(
            vars[&VariableName::new("b").unwrap()],
            serde_json::json!(i64::MIN)
        );
        assert_eq!(
            vars[&VariableName::new("e").unwrap()],
            serde_json::json!(255)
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
                crate::codes::ERR_CONFIG_VARFILE,
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn out_of_range_integer_ignores_quoted_digit_runs() {
        assert_eq!(
            out_of_range(r#"{"text":"-9223372036854775809 and 18446744073709551616"}"#),
            None
        );
        assert_eq!(
            out_of_range(r#"{"n":18446744073709551616}"#),
            Some("18446744073709551616".to_owned())
        );
    }

    #[test]
    fn json_integer_enforces_exact_boundaries() {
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
                out_of_range(contents).as_deref(),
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
                crate::codes::ERR_CONFIG_VARFILE,
                "contents: {contents}"
            );
        }
        for contents in [
            "x: 18446744073709551615\n",
            "x: -9223372036854775808\n",
            "x: 0xFFFFFFFFFFFFFFFF\n",
        ] {
            assert!(
                parse_var_file_contents(contents).is_ok(),
                "contents: {contents}"
            );
        }
        let binary = format!("x: 0b{}\n", "1".repeat(64));
        let vars = parse_var_file_contents(&binary).unwrap();
        assert_eq!(
            vars[&VariableName::new("x").unwrap()],
            serde_json::json!(u64::MAX)
        );
    }

    #[test]
    fn an_input_value_shape_error_names_its_key_path() {
        let error =
            parse_input_value_contents("a:\n  b:\n    - 1\n    - !!float .inf\n").unwrap_err();
        assert!(error.message().contains("`a.b[1]`"), "{}", error.message());
    }

    #[test]
    fn an_out_of_range_integer_names_its_path_and_line() {
        let error =
            parse_var_file_contents("v:\n  a:\n    b: 99999999999999999999999\n").unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert_eq!(
            error.message(),
            "invalid var-file value for `v.a.b`: JSON integer 99999999999999999999999 is outside the representable range (line 3, column 8)"
        );
    }

    #[test]
    fn a_json_out_of_range_integer_names_its_path_and_line_too() {
        let error =
            parse_var_file_contents("{\n  \"v\": {\n    \"b\": 99999999999999999999999\n  }\n}\n")
                .unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert_eq!(
            error.message(),
            "invalid var-file value for `v.b`: JSON integer 99999999999999999999999 is outside the representable range (line 3, column 10)"
        );
    }

    #[test]
    fn a_duplicate_key_is_named_with_its_path_line_and_column() {
        // Located at the repeated key, not at its value.
        for (contents, message) in [
            (
                "{\"b\":{\"c\":1,\"c\":2}}",
                "invalid var-file value for `b.c`: var-file must be valid JSON or YAML (line 1, column 13)",
            ),
            (
                "b:\n  c: 1\n  c: 2\n",
                "invalid var-file value for `b.c`: var-file must be valid JSON or YAML (line 3, column 3)",
            ),
            (
                "{\"c\":1,\"c\":2}",
                "invalid var-file value for `c`: var-file must be valid JSON or YAML (line 1, column 8)",
            ),
        ] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(error.message(), message, "{contents}");
            let source = std::error::Error::source(&error).unwrap().to_string();
            assert_eq!(source, "duplicate mapping key `c`", "{contents}");
        }
    }

    #[test]
    fn keys_that_read_as_nesting_are_quoted_in_the_path() {
        let dotted = parse_var_file_contents("v:\n  \"a.b\":\n    c: 99999999999999999999999\n")
            .unwrap_err();
        assert!(
            dotted.message().contains("`v[\"a.b\"].c`"),
            "{}",
            dotted.message()
        );
        let empty =
            parse_var_file_contents("v:\n  \"\":\n    c: 99999999999999999999999\n").unwrap_err();
        assert!(
            empty.message().contains("`v[\"\"].c`"),
            "{}",
            empty.message()
        );
    }

    #[test]
    fn a_nested_bad_shape_names_its_key_path() {
        let error = parse_var_file_contents("a:\n  b:\n    - 1\n    - .inf\n").unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_VAL_OBJECT_SHAPE);
        assert!(
            error
                .message()
                .starts_with("invalid var-file value for `a.b[1]`:"),
            "{}",
            error.message()
        );
        assert!(
            error.message().contains("line 4, column 7"),
            "{}",
            error.message()
        );
        let error = parse_var_file_contents("a:\n  ? [1]\n  : x\n").unwrap_err();
        assert!(
            error
                .message()
                .starts_with("invalid var-file value for `a`:"),
            "{}",
            error.message()
        );
        let error = parse_var_file_contents("- 1\n").unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
    }

    #[test]
    fn yaml_too_many_nodes_maps_to_invalid_format_not_recursion_limit() {
        let error = decode::map_yaml_error(crate::yaml_events::YamlError::new(
            crate::yaml_events::YamlErrorKind::TooManyNodes,
            1,
            1,
            String::new(),
        ));

        assert_eq!(error.code(), crate::codes::ERR_CONFIG_PARSE);
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "YAML node limit exceeded"
        );
    }

    #[test]
    fn an_alias_chain_counts_the_depth_it_pastes() {
        // `a` is 127 deep inside one sequence (128); each later link nests it once more.
        let anchor = format!("{}1{}", "[".repeat(127), "]".repeat(127));
        let chain = |links: usize| {
            let links = (1..=links).map(|link| format!("- &a{link} [*a{}]\n", link - 1));
            std::iter::once(format!("- &a0 {anchor}\n"))
                .chain(links)
                .collect::<String>()
        };
        // The 127-deep anchor, defined and then pasted by alias inside the top-level sequence,
        // is 1 + 127 = 128 deep: accepted. One more link makes 129: rejected.
        parse_input_value_contents(&chain(0)).unwrap();
        parse_input_value_contents(&format!("- &a0 {anchor}\n- *a0\n")).unwrap();
        for links in [1, 2, 500] {
            let error = parse_input_value_contents(&chain(links)).unwrap_err();
            assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE, "{links}");
            assert!(error.message().contains("recursion limit"), "{links}");
        }
    }

    #[test]
    fn block_nesting_is_bounded_without_overflowing_the_stack() {
        let nested = |depth: usize| format!("{}1\n", "- ".repeat(depth));
        parse_input_value_contents(&nested(128)).unwrap();
        let error = parse_input_value_contents(&nested(129)).unwrap_err();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert!(error.message().contains("recursion limit"));
        parse_input_value_contents(&nested(100_000)).unwrap_err();
    }

    #[test]
    fn json_array_and_object_nesting_is_bounded_without_overflowing_the_stack() {
        fn arrays(depth: usize) -> String {
            format!("{{\"v\":{}0{}}}", "[".repeat(depth), "]".repeat(depth))
        }
        fn objects(depth: usize) -> String {
            format!(
                "{{\"v\":{}0{}}}",
                "{\"k\":".repeat(depth),
                "}".repeat(depth)
            )
        }

        for (shape, make, deep_column) in [
            ("bracketed arrays", arrays as fn(usize) -> String, 260),
            ("braced objects", objects, 1276),
        ] {
            assert!(
                parse_var_file_contents(&make(4)).is_ok(),
                "small {shape} nesting should parse"
            );
            assert!(
                parse_var_file_contents(&make(127)).is_ok(),
                "last accepted {shape} depth"
            );
            let first_refused = parse_var_file_contents(&make(128)).unwrap_err();
            assert_eq!(
                first_refused.code(),
                crate::codes::ERR_CONFIG_VARFILE,
                "first refused {shape} depth"
            );
            assert!(
                first_refused.message().contains("recursion limit"),
                "first refused {shape} depth: {}",
                first_refused.message()
            );
            let very_deep = parse_var_file_contents(&make(100_000)).unwrap_err();
            assert_eq!(
                very_deep.code(),
                crate::codes::ERR_CONFIG_PARSE,
                "100000-deep {shape}"
            );
            assert_eq!(
                very_deep.message(),
                format!("var-file must be valid JSON or YAML (line 1, column {deep_column})"),
                "100000-deep {shape}"
            );
        }
    }

    #[test]
    fn yaml_out_of_range_integer_has_the_json_varfile_code() {
        for contents in ["n: -9223372036854775809\n", "n: 18446744073709551616\n"] {
            let error = parse_var_file_contents(contents).unwrap_err();
            assert_eq!(
                error.code(),
                crate::codes::ERR_CONFIG_VARFILE,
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

        assert_eq!(json.code(), crate::codes::ERR_CONFIG_VARFILE);
        assert_eq!(yaml.code(), crate::codes::ERR_CONFIG_VARFILE);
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
                .all(|code| *code == crate::codes::ERR_CONFIG_VARFILE)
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
        assert_eq!(merge_error.code(), crate::codes::ERR_CONFIG_VARFILE);

        let invalid_error = parse_var_file_contents("{\n").unwrap_err();
        assert_eq!(invalid_error.code(), crate::codes::ERR_CONFIG_PARSE);
    }

    #[test]
    fn decode_and_validation_preserve_source_specific_boundaries() {
        assert_eq!(
            parse_var_file_contents("[1, 2, 3]").unwrap_err().code(),
            crate::codes::ERR_CONFIG_VARFILE
        );
        assert_eq!(
            parse_var_file_contents("- one\n- two\n")
                .unwrap_err()
                .code(),
            crate::codes::ERR_CONFIG_VARFILE
        );
        assert_eq!(
            parse_var_file_contents("value:\n  1: invalid-key\n")
                .unwrap_err()
                .code(),
            crate::codes::ERR_VAL_OBJECT_SHAPE
        );
        assert_eq!(
            parse_var_file_contents("{\n").unwrap_err().code(),
            crate::codes::ERR_CONFIG_PARSE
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
                crate::codes::ERR_CONFIG_PARSE,
                "contents: {contents}"
            );
        }
    }

    #[test]
    fn invalid_variable_name_remains_a_var_file_error() {
        let error = parse_var_file_contents("bad key: value").unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
    }

    #[test]
    fn exact_issue_166_reproduction_fails_before_tagged_value_unwrapping() {
        let contents = "defaults: &defaults\n  base: /tmp\n  name: base\nitem:\n  <<: *defaults\n  name: override\n";

        let error = parse_var_file_contents(contents).unwrap_err();

        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
        let message = error.to_string();
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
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
                crate::codes::ERR_CONFIG_VARFILE,
                "contents: {contents}"
            );
            assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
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
    fn merge_key_is_found_in_flow_and_block_position_with_its_line_and_column() {
        let flow =
            parse_var_file_contents("d: &d {a: 1}\nmap: {item: 'it''s', <<: *d}").unwrap_err();
        assert!(flow.to_string().contains("line 2, column 22"), "{flow}");
        let block = parse_var_file_contents("a: 1\nb:\n  <<: x\n").unwrap_err();
        assert!(block.to_string().contains("line 3, column 3"), "{block}");
        let quoted = parse_var_file_contents("map: {'it''s <<: *d': 1}").unwrap();
        assert_eq!(quoted.len(), 1);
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

        assert_eq!(error.code(), crate::codes::ERR_CONFIG_PARSE);
    }

    #[test]
    fn cyclic_and_deep_merge_inputs_never_succeed() {
        let cyclic = "defaults: &defaults\n  <<: *defaults\n";
        let error = parse_var_file_contents(cyclic).unwrap_err();
        assert!(
            [
                crate::codes::ERR_CONFIG_PARSE,
                crate::codes::ERR_CONFIG_VARFILE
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
        assert_eq!(error.code(), crate::codes::ERR_CONFIG_VARFILE);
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
