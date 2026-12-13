mod capability;
mod pass_input;
mod schema;

pub(crate) use capability::command_wants_json;
pub(crate) use pass_input::{
    PassGroups, PassInputArgs, parse_cli_from, parse_var, raw_args_want_json,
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
        let parsed = parse_cli_from(os_args(&[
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
        ]))
        .expect("pass groups parse")
        .pass_inputs
        .groups;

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
        for args in [
            vec!["sc-compose", "render", "--pass"],
            vec!["sc-compose", "render", "--pass", "1", "--var"],
        ] {
            assert!(
                parse_cli_from(os_args(&args))
                    .unwrap_err()
                    .to_string()
                    .contains("a value is required")
            );
        }
        let cli = parse_cli_from(os_args(&["sc-compose", "render", "--var=orphan=value"])).unwrap();
        assert_eq!(
            cli.pass_inputs.error.as_deref(),
            Some("--var must appear after --pass")
        );
        assert!(
            parse_cli_from(os_args(&["sc-compose", "render", "--pass=bad"]))
                .unwrap_err()
                .to_string()
                .contains("invalid value 'bad'")
        );
    }

    #[test]
    fn parse_pass_inputs_rejects_misplaced_var_file_arguments() {
        for args in [
            vec!["sc-compose", "render", "--var-file", "orphan.json"],
            vec!["sc-compose", "render", "--var-file=orphan.json"],
        ] {
            let cli = parse_cli_from(os_args(&args)).unwrap();
            assert_eq!(
                cli.pass_inputs.error.as_deref(),
                Some("--var-file must appear after --pass")
            );
        }
    }

    #[test]
    fn clap_indices_preserve_global_vars_after_intervening_options() {
        let cli = parse_cli_from(os_args(&[
            "sc-compose",
            "render",
            "--pass",
            "1",
            "--var",
            "scoped=one",
            "--file",
            "template.j2",
            "--var",
            "global=two",
        ]))
        .unwrap();
        let Command::Render(args) = cli.command else {
            panic!("render command");
        };
        assert_eq!(
            args.common.input.vars,
            vec![("global".into(), "two".into())]
        );
        assert_eq!(cli.pass_inputs.groups[0].vars.len(), 2);
    }

    #[test]
    fn clap_indices_group_passes_across_other_arguments() {
        let cli = parse_cli_from(os_args(&[
            "sc-compose",
            "render",
            "--all",
            "--pass=1",
            "--var=first=one",
            "--file",
            "template.j2",
            "--pass",
            "2",
            "--var",
            "second=two",
            "--json",
        ]))
        .unwrap();
        assert!(cli.pass_inputs.error.is_none());
        assert_eq!(
            cli.pass_inputs.groups,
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
}
