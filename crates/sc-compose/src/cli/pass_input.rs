use std::ffi::OsString;

use clap::error::ErrorKind;
use clap::{CommandFactory, FromArgMatches};

use super::Cli;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PassInputArgs {
    pub(crate) pass_number: u8,
    pub(crate) vars: Vec<(String, String)>,
    pub(crate) var_files: Vec<String>,
}

pub(crate) fn parse_var(input: &str) -> Result<(String, String), sc_composer::ComposeError> {
    sc_composer::parse_variable_entry(input)
}

/// A command-line failure, retaining a typed library error for variable inputs.
#[derive(Debug)]
pub(crate) enum CliError {
    Clap(clap::Error),
    Var(sc_composer::ComposeError),
}

impl From<clap::Error> for CliError {
    fn from(error: clap::Error) -> Self {
        Self::Clap(error)
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Clap(error) => std::fmt::Display::fmt(error, f),
            Self::Var(error) => std::fmt::Display::fmt(error, f),
        }
    }
}

#[cfg(test)]
impl CliError {
    pub(crate) fn into_clap(self) -> clap::Error {
        match self {
            Self::Clap(error) => error,
            Self::Var(error) => panic!("not a clap error: {error}"),
        }
    }
}

pub(crate) fn parse_cli_from<I, S>(args: I) -> Result<Cli, CliError>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let matches = Cli::command().try_get_matches_from(args.into_iter().map(Into::into))?;
    let mut cli = Cli::from_arg_matches(&matches)?;
    cli.command_name = command_name(&matches)?;
    let (_, inputs) = matches
        .subcommand()
        .ok_or_else(|| usage_error("CLI requires a subcommand"))?;
    let grouped = match &cli.command {
        super::Command::Render(input) => input.all,
        super::Command::Validate(input) => input.all,
        super::Command::Verify(input) => input.all,
        super::Command::TemplateInit(_) => true,
        _ => false,
    };
    if grouped {
        cli.pass_inputs = pass_groups(inputs)?;
    } else {
        if matches!(
            cli.command,
            super::Command::Render(_) | super::Command::Validate(_) | super::Command::Verify(_)
        ) && inputs.contains_id("pass")
        {
            return Err(usage_error("pass groups require --all for this command"));
        }
        reject_non_unicode_global_values(&matches)?;
        if let Some(input) = global_input_args(&mut cli.command) {
            input.vars = indexed::<OsString>(inputs, "vars")
                .map(|(_, value)| parse_var(&value.to_string_lossy()).map_err(CliError::Var))
                .collect::<Result<_, _>>()?;
            input.var_file = indexed::<OsString>(inputs, "var_file")
                .map(|(_, value)| value.to_string_lossy().into_owned())
                .collect();
        }
    }
    Ok(cli)
}

fn global_input_args(command: &mut super::Command) -> Option<&mut super::InputArgs> {
    match command {
        super::Command::Render(args) => Some(&mut args.common.input),
        super::Command::Validate(args) => Some(&mut args.common.input),
        super::Command::Verify(args) => Some(&mut args.common.input),
        super::Command::Resolve(args) => Some(&mut args.common.input),
        super::Command::Examples(args) => Some(&mut args.input),
        super::Command::Templates(args) => Some(&mut args.input),
        _ => None,
    }
}

fn reject_non_unicode_global_values(mut matches: &clap::ArgMatches) -> Result<(), clap::Error> {
    while let Some((_, nested)) = matches.subcommand() {
        matches = nested;
    }
    if ["vars", "var_file"]
        .into_iter()
        .flat_map(|id| matches.try_get_raw(id).ok().flatten().into_iter().flatten())
        .any(|value| value.to_str().is_none())
    {
        return Err(clap::Error::raw(
            ErrorKind::InvalidUtf8,
            "invalid UTF-8 in global input",
        ));
    }
    Ok(())
}

enum Input<'a> {
    Pass(u8),
    Var(&'a OsString),
    File(&'a OsString),
    Boundary,
}

pub(super) fn pass_groups(matches: &clap::ArgMatches) -> Result<Vec<PassInputArgs>, CliError> {
    let mut ordered = Vec::new();
    ordered
        .extend(indexed::<u8>(matches, "pass").map(|(index, value)| (index, Input::Pass(*value))));
    ordered.extend(
        indexed::<OsString>(matches, "vars").map(|(index, value)| (index, Input::Var(value))),
    );
    ordered.extend(
        indexed::<OsString>(matches, "var_file").map(|(index, value)| (index, Input::File(value))),
    );
    for id in matches
        .ids()
        .filter(|id| !matches!(id.as_str(), "pass" | "vars" | "var_file"))
    {
        if matches.value_source(id.as_str()) == Some(clap::parser::ValueSource::CommandLine) {
            ordered.extend(
                matches
                    .indices_of(id.as_str())
                    .into_iter()
                    .flatten()
                    .map(|index| (index, Input::Boundary)),
            );
        }
    }
    ordered.sort_by_key(|(index, _)| *index);
    let mut groups: Vec<PassInputArgs> = Vec::new();
    let mut current = None;
    for (_, value) in ordered {
        match value {
            Input::Pass(pass_number) => {
                current = Some(groups.len());
                groups.push(PassInputArgs {
                    pass_number,
                    vars: Vec::new(),
                    var_files: Vec::new(),
                });
            }
            Input::Boundary => current = None,
            Input::Var(value) => groups[current.ok_or_else(|| {
                usage_error("--var must appear after --pass without intervening options")
            })?]
            .vars
            .push(parse_var(&value.to_string_lossy()).map_err(CliError::Var)?),
            Input::File(value) => groups[current.ok_or_else(|| {
                usage_error("--var-file must appear after --pass without intervening options")
            })?]
            .var_files
            .push(value.to_string_lossy().into_owned()),
        }
    }
    Ok(groups)
}

fn indexed<'a, T: Clone + Send + Sync + 'static>(
    matches: &'a clap::ArgMatches,
    id: &str,
) -> impl Iterator<Item = (usize, &'a T)> + 'a {
    matches
        .indices_of(id)
        .into_iter()
        .flatten()
        .zip(matches.get_many::<T>(id).into_iter().flatten())
}

fn usage_error(message: &str) -> CliError {
    CliError::Clap(clap::Error::raw(ErrorKind::ValueValidation, message))
}

fn command_name(matches: &clap::ArgMatches) -> Result<String, clap::Error> {
    let (name, args) = matches.subcommand().ok_or_else(|| {
        clap::Error::raw(ErrorKind::MissingSubcommand, "CLI requires a subcommand")
    })?;
    if name == "reports" {
        let subcommand = args.subcommand_name().ok_or_else(|| {
            clap::Error::raw(
                ErrorKind::MissingSubcommand,
                "reports requires a subcommand",
            )
        })?;
        Ok(format!("{name}-{subcommand}"))
    } else {
        Ok(name.to_owned())
    }
}

/// True when clap's lexer finds the JSON option before an option terminator.
pub(crate) fn wants_json(args: &[OsString]) -> bool {
    let raw = clap_lex::RawArgs::new(args.iter().skip(1));
    let mut cursor = raw.cursor();
    while let Some(arg) = raw.next(&mut cursor) {
        if arg.is_escape() {
            return false;
        }
        if matches!(arg.to_long(), Some((Ok("json"), _))) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod command_name_tests {
    #[test]
    fn clap_pass_groups_preserve_indices_and_input_boundaries() {
        let cli = super::parse_cli_from([
            "sc-compose",
            "--json",
            "render",
            "--all",
            "--pass=2",
            "--var=second=two=parts",
            "--var-file=two.yaml",
            "--pass",
            "1",
            "--var",
            "first=one",
            "--var-file",
            "one.json",
        ])
        .unwrap();
        assert!(cli.json);
        assert_eq!(
            cli.pass_inputs,
            vec![
                super::PassInputArgs {
                    pass_number: 2,
                    vars: vec![("second".into(), "two=parts".into())],
                    var_files: vec!["two.yaml".into()]
                },
                super::PassInputArgs {
                    pass_number: 1,
                    vars: vec![("first".into(), "one".into())],
                    var_files: vec!["one.json".into()]
                },
            ]
        );
        let super::super::Command::Render(render) = cli.command else {
            panic!("render")
        };
        assert!(render.common.input.vars.is_empty());
        assert!(render.common.input.var_file.is_empty());
        let error = super::parse_cli_from([
            "sc-compose",
            "render",
            "--all",
            "--pass",
            "1",
            "--var",
            "name=pass",
            "--strict",
            "--var",
            "name=global",
        ])
        .unwrap_err()
        .into_clap();
        assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
        assert_eq!(error.exit_code(), 2);
    }

    #[test]
    fn parsed_command_names_preserve_observability_names() {
        let cases: &[(&[&str], &str)] = &[
            (&["reference"], "reference"),
            (&["lint"], "lint"),
            (&["help"], "help"),
            (&["render"], "render"),
            (&["resolve"], "resolve"),
            (&["validate"], "validate"),
            (&["verify", "deployed"], "verify"),
            (&["extract", "template", "output"], "extract"),
            (&["template-init", "input"], "template-init"),
            (&["frontmatter-init", "--file", "input"], "frontmatter-init"),
            (&["init"], "init"),
            (&["observability-health"], "observability-health"),
            (&["examples"], "examples"),
            (&["templates", "list"], "templates"),
            (&["bead", "render", "--request", "request.json"], "bead"),
            (&["report-catalog"], "report-catalog"),
            (
                &[
                    "report-render-many",
                    "--id",
                    "id",
                    "--glob",
                    "*",
                    "--output-dir",
                    "out",
                ],
                "report-render-many",
            ),
            (&["reports", "init"], "reports-init"),
            (&["reports", "index"], "reports-index"),
            (&["reports", "verify"], "reports-verify"),
            (&["reports", "publish-manifest"], "reports-publish-manifest"),
            (
                &["reports", "render-spec", "--spec", "spec.json"],
                "reports-render-spec",
            ),
            (
                &["reports", "smoke", "--fixture", "fixture", "--vars", "vars"],
                "reports-smoke",
            ),
            (
                &[
                    "reports",
                    "finalize",
                    "--report-id",
                    "id",
                    "--kind",
                    "kind",
                    "--entrypoint",
                    "entry",
                ],
                "reports-finalize",
            ),
        ];
        for (args, expected) in cases {
            let cli =
                super::parse_cli_from(std::iter::once("sc-compose").chain(args.iter().copied()))
                    .unwrap_or_else(|error| panic!("{args:?}: {error}"));
            assert_eq!(&cli.command_name, expected, "{args:?}");
        }
    }
}

#[cfg(test)]
mod non_unicode_pass_tests {
    #[cfg(unix)]
    #[test]
    fn scoped_non_unicode_values_keep_lossy_conversion() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let mut args: Vec<OsString> = ["sc-compose", "render", "--all", "--pass", "1", "--var"]
            .into_iter()
            .map(Into::into)
            .collect();
        args.push(OsString::from_vec(b"name=\xff".to_vec()));
        args.push("--var-file".into());
        args.push(OsString::from_vec(b"\xff.json".to_vec()));
        let cli = super::parse_cli_from(args).unwrap();
        assert_eq!(
            cli.pass_inputs,
            vec![super::PassInputArgs {
                pass_number: 1,
                vars: vec![("name".into(), "�".into())],
                var_files: vec!["�.json".into()]
            }]
        );
        for (flag, value) in [
            ("--var", b"name=\xff".as_slice()),
            ("--var-file", b"\xff.json".as_slice()),
        ] {
            let mut args: Vec<OsString> = ["sc-compose", "render", flag]
                .into_iter()
                .map(Into::into)
                .collect();
            args.push(OsString::from_vec(value.to_vec()));
            let error = super::parse_cli_from(args).unwrap_err().into_clap();
            assert_eq!(error.kind(), clap::error::ErrorKind::InvalidUtf8);
        }
    }
}

#[cfg(test)]
mod malformed_global_non_unicode_tests {
    #[cfg(unix)]
    #[test]
    fn malformed_global_non_unicode_is_invalid_utf8() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        for value in [b"\xff".as_slice(), b"name=\xff".as_slice()] {
            let mut args: Vec<OsString> = ["sc-compose", "render", "--var"]
                .into_iter()
                .map(Into::into)
                .collect();
            args.push(OsString::from_vec(value.to_vec()));
            let error = super::parse_cli_from(args).unwrap_err().into_clap();
            assert_eq!(error.kind(), clap::error::ErrorKind::InvalidUtf8);
            assert_eq!(error.exit_code(), 2);
        }
    }
}

#[cfg(test)]
mod wants_json_tests {
    fn wants(args: &[&str]) -> bool {
        super::wants_json(
            &args
                .iter()
                .map(std::ffi::OsString::from)
                .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn json_after_a_failing_argument_is_seen() {
        assert!(wants(&["sc-compose", "render", "--var", "bad", "--json"]));
    }
    #[test]
    fn json_before_the_subcommand_is_seen() {
        assert!(wants(&["sc-compose", "--json", "render"]));
    }
    #[test]
    fn json_equals_form_is_seen() {
        assert!(wants(&["sc-compose", "render", "--json=true"]));
    }
    #[test]
    fn json_after_double_dash_is_a_value() {
        assert!(!wants(&["sc-compose", "render", "--bogus", "--", "--json"]));
    }
    #[test]
    fn no_json_flag() {
        assert!(!wants(&["sc-compose", "render"]));
    }
}
