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

fn load_pass_input_vars(
    pass: &PassInputArgs,
    stdin: &mut StdinSource,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_input_vars(&pass.var_files, &pass.vars, stdin)
}

pub(super) fn build_pass_configs(
    pass_inputs: &[PassInputArgs],
    stdin: &mut StdinSource,
) -> Result<Vec<PassConfig>, CommandError> {
    pass_inputs
        .iter()
        .map(|pass| {
            Ok(PassConfig {
                pass_number: if pass.pass_number == 0 {
                    sc_composer::types::default_pass_number()
                } else {
                    pass.pass_number
                },
                defaults: load_pass_input_vars(pass, stdin)?,
                ..PassConfig::default()
            })
        })
        .collect()
}

pub(super) fn collect_pass_union(
    passes: &[PassConfig],
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    sc_composer::collect_variables(
        passes.iter().map(|pass| pass.defaults.clone()),
        &[],
        None,
        std::iter::empty(),
    )
    .map_err(|error| CommandError::compose(error.into()))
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
