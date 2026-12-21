mod pass_input;
mod schema;

pub(crate) use pass_input::{CliError, PassInputArgs, parse_cli_from, parse_var, wants_json};
pub(crate) use schema::*;

#[cfg(test)]
mod tests {
    use super::*;
    use clap::{CommandFactory, FromArgMatches};
    use std::ffi::OsString;

    fn os_args(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    fn groups_from_clap(args: &[&str]) -> Result<Vec<PassInputArgs>, clap::Error> {
        let matches = Cli::command().try_get_matches_from(args)?;
        pass_input::pass_groups(matches.subcommand().unwrap().1).map_err(CliError::into_clap)
    }

    #[test]
    fn parse_var_preserves_first_separator_and_rejects_missing_separator() {
        assert_eq!(
            parse_var("key=value=with=separators").unwrap(),
            ("key".to_owned(), "value=with=separators".to_owned())
        );
        let error = parse_var("missing-separator").unwrap_err();
        assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        assert_eq!(document["details"]["argument"]["name"], "var");
        assert_eq!(document["details"]["argument"]["expected"], "NAME=VALUE");
        assert_eq!(
            document["details"]["argument"]["given"],
            "missing-separator"
        );
    }

    #[test]
    fn clap_groups_accept_mixed_syntax_and_preserve_order() {
        let parsed = groups_from_clap(&[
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
        ])
        .expect("pass groups parse");
        assert_eq!(
            parsed,
            vec![
                PassInputArgs {
                    pass_number: 1,
                    vars: vec![("first".to_owned(), "one".to_owned())],
                    var_files: vec!["one.json".to_owned()]
                },
                PassInputArgs {
                    pass_number: 2,
                    vars: vec![("second".to_owned(), "two".to_owned())],
                    var_files: vec!["two.yaml".to_owned()]
                },
            ]
        );
    }

    #[test]
    fn clap_groups_reject_malformed_and_misplaced_arguments() {
        use clap::error::ErrorKind::{InvalidValue, ValueValidation};
        for (args, flag, kind, reason) in [
            (
                vec!["sc-compose", "render", "--pass"],
                "--pass",
                InvalidValue,
                "a value is required",
            ),
            (
                vec!["sc-compose", "render", "--pass", "1", "--var"],
                "--var",
                InvalidValue,
                "a value is required",
            ),
            (
                vec!["sc-compose", "render", "--var=orphan=value"],
                "--var",
                ValueValidation,
                "--var must appear after --pass",
            ),
            (
                vec!["sc-compose", "render", "--pass=bad"],
                "--pass",
                ValueValidation,
                "invalid digit found in string",
            ),
        ] {
            let error = groups_from_clap(&args).expect_err("invalid grouped input");
            assert_eq!(error.kind(), kind, "{args:?}: {error}");
            assert_eq!(error.exit_code(), 2, "{args:?}");
            assert!(error.to_string().contains(flag), "{error}");
            assert!(error.to_string().contains(reason), "{error}");
        }
    }

    #[test]
    fn clap_groups_reject_misplaced_var_file_arguments() {
        for args in [
            vec!["sc-compose", "render", "--var-file", "orphan.json"],
            vec!["sc-compose", "render", "--var-file=orphan.json"],
        ] {
            let error = groups_from_clap(&args).unwrap_err();
            assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
            assert_eq!(error.exit_code(), 2);
            assert!(
                error
                    .to_string()
                    .contains("--var-file must appear after --pass"),
                "{error}"
            );
        }
    }

    #[test]
    fn clap_preserves_non_group_arguments() {
        let matches = Cli::command()
            .try_get_matches_from([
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
            ])
            .unwrap();
        let cli = Cli::from_arg_matches(&matches).unwrap();
        assert!(cli.json);
        let Command::Render(render) = cli.command else {
            panic!("render command")
        };
        assert_eq!(render.common.file, Some("template.j2".into()));
        assert_eq!(
            pass_input::pass_groups(matches.subcommand().unwrap().1).unwrap(),
            vec![
                PassInputArgs {
                    pass_number: 1,
                    vars: vec![("first".into(), "one".into())],
                    var_files: vec![]
                },
                PassInputArgs {
                    pass_number: 2,
                    vars: vec![("second".into(), "two".into())],
                    var_files: vec![]
                },
            ]
        );
    }

    #[test]
    fn clap_does_not_treat_nested_bead_validate_as_top_level() {
        let error = parse_cli_from(os_args(&[
            "sc-compose",
            "bead",
            "validate",
            "--pass",
            "1",
            "--var",
            "name=Ada",
        ]))
        .unwrap_err()
        .into_clap();
        assert_eq!(error.kind(), clap::error::ErrorKind::UnknownArgument);
        assert_eq!(error.exit_code(), 2);
        assert!(error.to_string().contains("--pass"), "{error}");
    }

    #[test]
    fn template_init_keeps_its_required_pass_inputs_without_all() {
        let cli = parse_cli_from(os_args(&[
            "sc-compose",
            "template-init",
            "prompt.md",
            "--pass",
            "1",
            "--var",
            "name=Ada",
        ]))
        .expect("template-init accepts its required pass args");
        let Command::TemplateInit(init) = cli.command else {
            panic!("template-init command")
        };
        assert_eq!(init.file, std::path::PathBuf::from("prompt.md"));
        assert_eq!(
            cli.pass_inputs,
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
            .expect_err("clap should display help before pass-input validation")
            .into_clap();
        assert_eq!(error.kind(), clap::error::ErrorKind::DisplayHelp);
    }
}

#[cfg(test)]
mod global_json_position_tests {
    use super::Cli;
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
            assert!(parsed.json, "{args:?}");
        }
    }
}

#[cfg(test)]
mod json_tests;
