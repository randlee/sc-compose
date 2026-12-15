use crate::messages::INVALID_PASS_NUMBER;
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

pub(crate) fn parse_var(input: &str) -> Result<(String, String), String> {
    sc_composer::parse_variable_entry(input).map_err(|error| error.message().to_owned())
}

pub(crate) fn parse_pass_inputs<I>(
    args: I,
    command_name: &str,
) -> Result<Vec<PassInputArgs>, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter();
    let mut found_command = false;
    let mut current: Option<PassInputArgs> = None;
    let mut parsed = Vec::new();

    while let Some(arg) = args.next() {
        let arg = arg.to_string_lossy();
        if !found_command {
            if arg == command_name {
                found_command = true;
            }
            continue;
        }

        match arg.as_ref() {
            "--pass" => {
                let Some(value) = args.next() else {
                    return Err("--pass requires a numeric pass number".to_owned());
                };
                begin_pass(&mut current, &mut parsed, &value.to_string_lossy())?;
            }
            _ if arg.starts_with("--pass=") => {
                begin_pass(
                    &mut current,
                    &mut parsed,
                    arg.strip_prefix("--pass=").unwrap_or(arg.as_ref()),
                )?;
            }
            "--var" => {
                let Some(value) = args.next() else {
                    return Err("--var requires key=value".to_owned());
                };
                let value = value.to_string_lossy();
                let current = current
                    .as_mut()
                    .ok_or_else(|| "--var must appear after --pass".to_owned())?;
                current.vars.push(parse_var(&value)?);
            }
            _ if arg.starts_with("--var=") => {
                let current = current
                    .as_mut()
                    .ok_or_else(|| "--var must appear after --pass".to_owned())?;
                current.vars.push(parse_var(
                    arg.strip_prefix("--var=").unwrap_or(arg.as_ref()),
                )?);
            }
            "--var-file" => {
                let Some(value) = args.next() else {
                    return Err("--var-file requires a path".to_owned());
                };
                let current = current
                    .as_mut()
                    .ok_or_else(|| "--var-file must appear after --pass".to_owned())?;
                current.var_files.push(value.to_string_lossy().into_owned());
            }
            _ if arg.starts_with("--var-file=") => {
                let current = current
                    .as_mut()
                    .ok_or_else(|| "--var-file must appear after --pass".to_owned())?;
                current.var_files.push(
                    arg.strip_prefix("--var-file=")
                        .unwrap_or(arg.as_ref())
                        .to_owned(),
                );
            }
            _ => {}
        }
    }

    if let Some(group) = current {
        parsed.push(group);
    }

    Ok(parsed)
}

fn begin_pass(
    current: &mut Option<PassInputArgs>,
    parsed: &mut Vec<PassInputArgs>,
    value: &str,
) -> Result<(), String> {
    if let Some(group) = current.take() {
        parsed.push(group);
    }
    let pass_number = value
        .parse::<u8>()
        .map_err(|error| sc_composer::fill(INVALID_PASS_NUMBER, &[&value, &error]))?;
    *current = Some(PassInputArgs {
        pass_number,
        vars: Vec::new(),
        var_files: Vec::new(),
    });
    Ok(())
}

pub(crate) fn parse_cli_from<I, S>(args: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let args = args.into_iter().map(Into::into).collect::<Vec<_>>();
    if let Some(message) = validate_pass_input_usage(&args) {
        return Err(clap::Error::raw(ErrorKind::ValueValidation, message));
    }
    let matches =
        Cli::command().try_get_matches_from(super::filtered_args_for_clap(args.clone()))?;
    let mut cli = Cli::from_arg_matches(&matches)?;
    cli.command_name = command_name(&matches)?;
    cli.pass_inputs = match &cli.command {
        super::Command::Render(input) if input.all => parse_pass_inputs(args, "render"),
        super::Command::Validate(input) if input.all => parse_pass_inputs(args, "validate"),
        super::Command::Verify(input) if input.all => parse_pass_inputs(args, "verify"),
        super::Command::TemplateInit(_) => parse_pass_inputs(args, "template-init"),
        _ => Ok(Vec::new()),
    };
    Ok(cli)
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

fn validate_pass_input_usage(args: &[OsString]) -> Option<String> {
    // Preserve clap's standard eager help and version handling even when the
    // remaining arguments would otherwise violate the pass-input contract.
    if args
        .iter()
        .skip(1)
        .take_while(|arg| arg.to_string_lossy() != "--")
        .any(|arg| {
            matches!(
                arg.to_string_lossy().as_ref(),
                "-h" | "--help" | "-V" | "--version"
            )
        })
    {
        return None;
    }

    let command_index = args.iter().enumerate().skip(1).find_map(|(index, arg)| {
        let arg = arg.to_string_lossy();
        (!arg.starts_with('-')).then_some(index)
    })?;
    let command = args[command_index].to_string_lossy();
    if !matches!(command.as_ref(), "render" | "validate" | "verify") {
        return None;
    }

    let mut has_all = false;
    let mut has_pass_group = false;
    let mut has_global_vars = false;
    let mut in_pass_group = false;
    let mut index = command_index + 1;

    while index < args.len() {
        let arg = args[index].to_string_lossy();
        match arg.as_ref() {
            "--" => break,
            "--pass" => {
                has_pass_group = true;
                in_pass_group = true;
                index += 2;
                continue;
            }
            "--var" | "--var-file" => {
                has_global_vars |= !in_pass_group;
                index += 2;
                continue;
            }
            "--all" => has_all = true,
            _ if arg.starts_with("--pass=") => {
                has_pass_group = true;
                in_pass_group = true;
                index += 1;
                continue;
            }
            _ if arg.starts_with("--var=") || arg.starts_with("--var-file=") => {
                has_global_vars |= !in_pass_group;
                index += 1;
                continue;
            }
            _ => {}
        }
        in_pass_group = false;
        index += 1;
    }

    if has_all && has_global_vars {
        return Some("global --var and --var-file inputs cannot be combined with --all".to_owned());
    }
    if has_pass_group && !has_all {
        return Some("pass groups require --all for this command".to_owned());
    }
    None
}

pub(crate) fn raw_args_want_json<I>(args: I) -> bool
where
    I: IntoIterator<Item = OsString>,
{
    args.into_iter().skip(1).any(|arg| {
        let arg = arg.to_string_lossy();
        arg == "--json" || arg.starts_with("--json=")
    })
}

pub(crate) fn filtered_args_for_clap<I>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = OsString>,
{
    let mut filtered = Vec::new();
    let mut args = args.into_iter();
    let Some(program) = args.next() else {
        return filtered;
    };
    filtered.push(program);

    let mut command_name: Option<String> = None;
    let mut in_pass_group = false;

    while let Some(arg) = args.next() {
        let arg_text = arg.to_string_lossy();
        if command_name.is_none() {
            if arg_text.starts_with('-') {
                filtered.push(arg);
                continue;
            }
            command_name = Some(arg_text.into_owned());
            in_pass_group = false;
            filtered.push(arg);
            continue;
        }

        if !matches!(
            command_name.as_deref(),
            Some("render" | "validate" | "verify" | "template-init")
        ) {
            filtered.push(arg);
            continue;
        }

        if matches!(arg_text.as_ref(), "--pass") {
            in_pass_group = true;
            let _ = args.next();
            continue;
        }
        if arg_text.starts_with("--pass=") {
            in_pass_group = true;
            continue;
        }
        if in_pass_group && matches!(arg_text.as_ref(), "--var" | "--var-file") {
            let _ = args.next();
            continue;
        }
        if in_pass_group && (arg_text.starts_with("--var=") || arg_text.starts_with("--var-file="))
        {
            continue;
        }

        in_pass_group = false;
        filtered.push(arg);
    }

    filtered
}

#[cfg(test)]
mod command_name_tests {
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
