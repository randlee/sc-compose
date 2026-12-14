use std::collections::BTreeMap;
use std::ffi::OsString;

use sc_composer::{InputValue, PassConfig, UnknownVariablePolicy, VariableName};

use super::blocks::StdinSource;
use crate::CommandError;
use crate::cli::{InputArgs, PassInputArgs, UnknownVarMode};
use sc_composer::{load_var_file, parse_var_file_contents};

pub(super) fn compose_policy(input: &InputArgs) -> sc_composer::ComposePolicy {
    let unknown = match input.unknown_var_mode {
        UnknownVarMode::Error => UnknownVariablePolicy::Error,
        UnknownVarMode::Warn => UnknownVariablePolicy::Warn,
        UnknownVarMode::Ignore => UnknownVariablePolicy::Ignore,
    };
    sc_composer::ComposePolicy {
        strict_undeclared_variables: input.strict,
        unknown_variable_policy: unknown,
        unbound_variable_policy: Some(unknown),
        ..sc_composer::ComposePolicy::default()
    }
}

pub(super) fn load_cli_and_file_vars(
    args: &InputArgs,
    stdin: &mut StdinSource,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_input_vars(&args.var_file, &args.vars, stdin)
}

pub(super) fn load_prefixed_env_vars(
    args: &InputArgs,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_prefixed_env_vars_from(args, std::env::vars_os())
}

pub(super) fn load_prefixed_env_vars_from(
    args: &InputArgs,
    environment: impl IntoIterator<Item = (OsString, OsString)>,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    let environment = if args.env_prefix.is_some() {
        sc_composer::environment_entries(environment)
            .map_err(|error| CommandError::compose(error.into()))?
    } else {
        Vec::new()
    };
    sc_composer::collect_variables(
        std::iter::empty(),
        &[],
        args.env_prefix.as_deref(),
        environment,
    )
    .map_err(|error| CommandError::compose(error.into()))
}

pub(super) fn load_pass_inputs(
    pass_inputs: &[PassInputArgs],
    stdin: &mut StdinSource,
) -> Result<sc_composer::MultiPassPolicy, CommandError> {
    pass_inputs
        .iter()
        .map(|pass| {
            let defaults = load_input_vars(&pass.var_files, &pass.vars, stdin)?;
            let number = pass
                .pass_number
                .max(sc_composer::types::default_pass_number());
            Ok((
                Some(u32::from(number)),
                PassConfig {
                    defaults,
                    ..PassConfig::default()
                },
            ))
        })
        .collect::<Result<_, CommandError>>()
        .map(sc_composer::MultiPassPolicy)
}

fn load_var_source(
    path: &str,
    stdin: &mut StdinSource,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    if path == "-" {
        parse_var_file_contents(&stdin.read()?).map_err(CommandError::from)
    } else {
        load_var_file(std::path::Path::new(path)).map_err(CommandError::from)
    }
}

fn load_input_vars(
    paths: &[String],
    entries: &[(String, String)],
    stdin: &mut StdinSource,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    let files = paths
        .iter()
        .map(|path| load_var_source(path, stdin))
        .collect::<Result<Vec<_>, _>>()?;
    sc_composer::collect_variables(files, entries, None, std::iter::empty())
        .map_err(|error| CommandError::compose(error.into()))
}
