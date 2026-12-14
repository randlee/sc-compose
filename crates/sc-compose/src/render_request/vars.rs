use std::collections::BTreeMap;

use sc_composer::{InputValue, PassConfig, UnknownVariablePolicy, VariableName};

use crate::CommandError;
use crate::cli::{InputArgs, PassInputArgs, UnknownVarMode};
use crate::var_file::{load_var_file, parse_var_file_contents};

pub(super) fn compose_policy(input: &InputArgs) -> sc_composer::ComposePolicy {
    sc_composer::ComposePolicy {
        strict_undeclared_variables: input.strict,
        unknown_variable_policy: match input.unknown_var_mode {
            UnknownVarMode::Error => UnknownVariablePolicy::Error,
            UnknownVarMode::Warn => UnknownVariablePolicy::Warn,
            UnknownVarMode::Ignore => UnknownVariablePolicy::Ignore,
        },
        unbound_variable_policy: Some(match input.unknown_var_mode {
            UnknownVarMode::Error => UnknownVariablePolicy::Error,
            UnknownVarMode::Warn => UnknownVariablePolicy::Warn,
            UnknownVarMode::Ignore => UnknownVariablePolicy::Ignore,
        }),
        ..sc_composer::ComposePolicy::default()
    }
}

pub(super) fn load_cli_and_file_vars(
    args: &InputArgs,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_input_vars(&args.var_file, &args.vars)
}

pub(super) fn load_prefixed_env_vars(
    args: &InputArgs,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_prefixed_env_vars_from(args, std::env::vars())
}

pub(super) fn load_prefixed_env_vars_from(
    args: &InputArgs,
    environment: impl IntoIterator<Item = (String, String)>,
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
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
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    load_input_vars(&pass.var_files, &pass.vars)
}

pub(super) fn build_pass_configs(
    pass_inputs: &[PassInputArgs],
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
                defaults: load_pass_input_vars(pass)?,
                ..PassConfig::default()
            })
        })
        .collect()
}

pub(super) fn collect_pass_union(
    pass_inputs: &[PassInputArgs],
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    let inputs = pass_inputs
        .iter()
        .map(load_pass_input_vars)
        .collect::<Result<Vec<_>, _>>()?;
    sc_composer::collect_variables(inputs, &[], None, std::iter::empty())
        .map_err(|error| CommandError::compose(error.into()))
}

fn load_var_source(path: &str) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    if path == "-" {
        parse_var_file_contents(&super::blocks::read_stdin_to_string()?)
    } else {
        load_var_file(std::path::Path::new(path))
    }
}

fn load_input_vars(
    paths: &[String],
    entries: &[(String, String)],
) -> Result<BTreeMap<VariableName, InputValue>, CommandError> {
    let files = paths
        .iter()
        .map(|path| load_var_source(path))
        .collect::<Result<Vec<_>, _>>()?;
    sc_composer::collect_variables(files, entries, None, std::iter::empty())
        .map_err(|error| CommandError::compose(error.into()))
}
