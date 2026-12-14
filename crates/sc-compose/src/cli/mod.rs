mod capability;
mod pass_input;
mod schema;

pub(crate) use capability::command_wants_json;
pub(crate) use pass_input::{
    PassInputArgs, filtered_args_for_clap, parse_cli_from, parse_pass_inputs, parse_var,
    raw_args_want_json,
};
pub(crate) use schema::*;

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    fn os_args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn parse_var_preserves_first_separator_and_rejects_missing_separator() {
        assert_eq!(
            parse_var("key=value=with=separators"),
            Ok(("key".to_owned(), "value=with=separators".to_owned()))
        );
        assert_eq!(
            parse_var("missing-separator"),
            Err("expected key=value".to_owned())
        );
    }

    #[test]
    fn parse_pass_inputs_accepts_mixed_syntax_and_preserves_order() {
        let parsed = parse_pass_inputs(
            os_args(&[
                "sc-compose",
                "render",
                "--pass",
                "1",
                "--var",
                "first=one",
                "--var-file=one.json",
                "--pass=2",
                "--var=second=two",
                "--var-file",
                "two.yaml",
            ]),
            "render",
        )
        .expect("pass groups parse");

        assert_eq!(
            parsed,
            vec![
                PassInputArgs {
                    pass_number: 1,
                    vars: vec![("first".to_owned(), "one".to_owned())],
                    var_files: vec!["one.json".to_owned()],
                },
                PassInputArgs {
                    pass_number: 2,
                    vars: vec![("second".to_owned(), "two".to_owned())],
                    var_files: vec!["two.yaml".to_owned()],
                },
            ]
        );
    }

    #[test]
    fn parse_pass_inputs_rejects_malformed_and_misplaced_arguments() {
        assert_eq!(
            parse_pass_inputs(os_args(&["sc-compose", "render", "--pass"]), "render"),
            Err("--pass requires a numeric pass number".to_owned())
        );
        assert_eq!(
            parse_pass_inputs(
                os_args(&["sc-compose", "render", "--pass", "1", "--var"]),
                "render"
            ),
            Err("--var requires key=value".to_owned())
        );
        assert_eq!(
            parse_pass_inputs(
                os_args(&["sc-compose", "render", "--var=orphan=value"]),
                "render"
            ),
            Err("--var must appear after --pass".to_owned())
        );
        parse_pass_inputs(os_args(&["sc-compose", "render", "--pass=bad"]), "render")
            .expect_err("invalid pass number must fail");
    }

    #[test]
    fn parse_pass_inputs_rejects_misplaced_var_file_arguments() {
        assert_eq!(
            parse_pass_inputs(
                os_args(&["sc-compose", "render", "--var-file", "orphan.json"]),
                "render"
            ),
            Err("--var-file must appear after --pass".to_owned())
        );
        assert_eq!(
            parse_pass_inputs(
                os_args(&["sc-compose", "render", "--var-file=orphan.json"]),
                "render"
            ),
            Err("--var-file must appear after --pass".to_owned())
        );
    }

    #[test]
    fn filtered_args_for_clap_removes_only_pass_scoped_arguments() {
        let filtered = filtered_args_for_clap(os_args(&[
            "sc-compose",
            "render",
            "--pass=1",
            "--var=first=one",
            "--file",
            "template.j2",
            "--pass",
            "2",
            "--var",
            "second=two",
            "--json",
        ]));

        assert_eq!(
            filtered,
            os_args(&["sc-compose", "render", "--file", "template.j2", "--json",])
        );
    }

    #[test]
    fn filtered_args_for_clap_does_not_treat_nested_bead_validate_as_top_level() {
        let args = os_args(&[
            "sc-compose",
            "bead",
            "validate",
            "--pass",
            "1",
            "--var",
            "name=Ada",
        ]);

        assert_eq!(filtered_args_for_clap(args.clone()), args);
    }

    #[test]
    fn template_init_keeps_its_required_pass_inputs_without_all() {
        let args = os_args(&[
            "sc-compose",
            "template-init",
            "prompt.md",
            "--pass",
            "1",
            "--var",
            "name=Ada",
        ]);

        assert_eq!(
            filtered_args_for_clap(args.clone()),
            os_args(&["sc-compose", "template-init", "prompt.md"])
        );
        assert!(matches!(
            parse_cli_from(args.clone())
                .expect("template-init accepts its required pass args")
                .command,
            Command::TemplateInit(_)
        ));
        assert_eq!(
            parse_pass_inputs(args, "template-init").unwrap(),
            vec![PassInputArgs {
                pass_number: 1,
                vars: vec![("name".to_owned(), "Ada".to_owned())],
                var_files: Vec::new(),
            }]
        );
    }

    #[test]
    fn pass_input_validation_preserves_command_help() {
        let error = parse_cli_from(os_args(&["sc-compose", "render", "--help", "--pass", "1"]))
            .expect_err("clap should display help before pass-input validation");

        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
    }
}

#[cfg(test)]
mod global_json_position_tests {
    use super::{Cli, command_wants_json};
    use clap::Parser;

    #[test]
    fn json_flag_works_before_and_between_command_levels() {
        for args in [
            vec!["sc-compose", "--json", "help"],
            vec!["sc-compose", "--json", "reports", "verify"],
            vec!["sc-compose", "reports", "--json", "verify"],
            vec!["sc-compose", "examples", "--json", "list"],
            vec!["sc-compose", "templates", "--json", "list"],
            vec!["sc-compose", "reports", "verify", "--json"],
            vec![
                "sc-compose",
                "bead",
                "--json",
                "render",
                "--request",
                "in.json",
            ],
        ] {
            let parsed = Cli::try_parse_from(args.clone()).expect("valid global JSON flag");
            assert!(command_wants_json(&parsed.command), "{args:?}");
        }
    }
}
