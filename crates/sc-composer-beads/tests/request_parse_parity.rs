use sc_composer_beads::{BEADS_SCHEMA_V1, parse_request};

#[test]
fn invalid_variable_values_outrank_duplicates_and_authorization() {
    for variables in [
        r#"{"x":1,"x":"ok"}"#,
        r#"{"x":"ok","x":1}"#,
        r#"{"x":"ok","x":"other","y":1}"#,
        r#"{"x":"ok","y":1,"x":"other"}"#,
    ] {
        let input = format!(
            r#"{{"schema":"{BEADS_SCHEMA_V1}","operation":"render","working_directory":"/work","template":"f.formula.toml.j2","rendered_formula":"f.formula.toml","compose_variables":{{}},"bead_variables":{variables},"pour_authorization":"invalid"}}"#
        );
        let error = parse_request(&input).unwrap_err();
        assert_eq!(error.code(), "BEADS_REQUEST_DESERIALIZATION_FAILED");
        assert!(
            error.to_string().contains("invalid type: integer"),
            "{error}"
        );
    }
}
