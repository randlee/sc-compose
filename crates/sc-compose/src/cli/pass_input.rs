use std::ffi::OsString;

use super::Cli;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PassInputArgs {
    pub(crate) pass_number: u8,
    pub(crate) vars: Vec<(String, String)>,
    pub(crate) var_files: Vec<String>,
}

pub(crate) fn parse_var(input: &str) -> Result<(String, String), String> {
    let (key, value) = input
        .split_once('=')
        .ok_or_else(|| "expected key=value".to_owned())?;
    Ok((key.to_owned(), value.to_owned()))
}

#[derive(Debug, Default)]
pub(crate) struct PassGroups {
    pub(crate) groups: Vec<PassInputArgs>,
    pub(crate) error: Option<String>,
}

pub(crate) fn parse_cli_from<I>(args: I) -> Result<Cli, clap::Error>
where
    I: IntoIterator<Item = OsString>,
{
    use clap::{CommandFactory, FromArgMatches};
    let matches = Cli::command().try_get_matches_from(args)?;
    let mut cli = Cli::from_arg_matches(&matches)?;
    if let Some((name, submatches)) = matches.subcommand()
        && matches!(name, "render" | "validate" | "verify" | "template-init")
    {
        cli.pass_inputs = group_pass_inputs(submatches);
        let first_pass = submatches.indices_of("pass").and_then(|mut i| i.next());
        match &mut cli.command {
            super::Command::Render(args) => {
                remove_scoped(&mut args.common.input, submatches, first_pass);
            }
            super::Command::Validate(args) => {
                remove_scoped(&mut args.common.input, submatches, first_pass);
            }
            super::Command::Verify(args) => {
                remove_scoped(&mut args.common.input, submatches, first_pass);
            }
            _ => {}
        }
    }
    Ok(cli)
}

fn remove_scoped(
    input: &mut super::InputArgs,
    matches: &clap::ArgMatches,
    first_pass: Option<usize>,
) {
    if first_pass.is_none() {
        return;
    }
    let pass_indices: Vec<_> = matches.indices_of("pass").into_iter().flatten().collect();
    let mut boundaries = Vec::new();
    for id in matches.ids() {
        let name = id.as_str();
        if matches!(name, "pass" | "vars" | "var_file")
            || matches.value_source(name) != Some(clap::parser::ValueSource::CommandLine)
        {
            continue;
        }
        boundaries.extend(matches.indices_of(name).into_iter().flatten());
    }
    let is_global = |index: usize| {
        let pass = pass_indices.iter().copied().filter(|p| *p < index).max();
        let boundary = boundaries.iter().copied().filter(|p| *p < index).max();
        pass.is_none() || boundary.is_some_and(|boundary| pass.is_some_and(|pass| boundary > pass))
    };
    let var_indices: Vec<_> = matches.indices_of("vars").into_iter().flatten().collect();
    let file_indices: Vec<_> = matches
        .indices_of("var_file")
        .into_iter()
        .flatten()
        .collect();
    let mut i = 0;
    input.vars.retain(|_| {
        let keep = is_global(var_indices[i]);
        i += 1;
        keep
    });
    let mut i = 0;
    input.var_file.retain(|_| {
        let keep = is_global(file_indices[i]);
        i += 1;
        keep
    });
}

fn group_pass_inputs(matches: &clap::ArgMatches) -> PassGroups {
    enum Item {
        Pass(u8),
        Var((String, String)),
        File(String),
    }
    let mut items = Vec::new();
    if let (Some(indices), Some(values)) =
        (matches.indices_of("pass"), matches.get_many::<u8>("pass"))
    {
        items.extend(indices.zip(values).map(|(i, v)| (i, Item::Pass(*v))));
    }
    if let (Some(indices), Some(values)) = (
        matches.indices_of("vars"),
        matches.get_many::<(String, String)>("vars"),
    ) {
        items.extend(indices.zip(values).map(|(i, v)| (i, Item::Var(v.clone()))));
    }
    if let (Some(indices), Some(values)) = (
        matches.indices_of("var_file"),
        matches.get_many::<String>("var_file"),
    ) {
        items.extend(indices.zip(values).map(|(i, v)| (i, Item::File(v.clone()))));
    }
    items.sort_by_key(|(index, _)| *index);
    let mut result = PassGroups::default();
    for (_, item) in items {
        match item {
            Item::Pass(pass_number) => result.groups.push(PassInputArgs {
                pass_number,
                vars: Vec::new(),
                var_files: Vec::new(),
            }),
            Item::Var(value) => {
                if let Some(pass) = result.groups.last_mut() {
                    pass.vars.push(value);
                } else {
                    result
                        .error
                        .get_or_insert_with(|| "--var must appear after --pass".to_owned());
                }
            }
            Item::File(value) => {
                if let Some(pass) = result.groups.last_mut() {
                    pass.var_files.push(value);
                } else {
                    result
                        .error
                        .get_or_insert_with(|| "--var-file must appear after --pass".to_owned());
                }
            }
        }
    }
    result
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
