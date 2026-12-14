use std::collections::BTreeMap;

use anyhow::anyhow;
use sc_composer::{ComposeRequest, ConfiningRoot, DiagnosticCode, InputValue, VariableName};

use super::blocks::RequestBlocks;
use crate::CommandError;
use crate::cli::{CommonArgs, InputArgs, PassInputArgs};
use crate::render_request::mode::{build_mode, build_root, runtime_kind};
use crate::render_request::vars::{
    build_pass_configs, collect_pass_union, compose_policy, load_cli_and_file_vars,
    load_prefixed_env_vars,
};
use sc_compose_packs::TemplatePack;

pub(crate) fn build_request(
    args: &CommonArgs,
    blocks: impl Into<RequestBlocks>,
    vars_defaults: BTreeMap<VariableName, InputValue>,
) -> Result<ComposeRequest, CommandError> {
    build_common_request(args, blocks, vars_defaults, None)
}

pub(crate) fn build_multi_pass_request(
    args: &CommonArgs,
    blocks: impl Into<RequestBlocks>,
    vars_defaults: BTreeMap<VariableName, InputValue>,
    pass_inputs: &[PassInputArgs],
) -> Result<ComposeRequest, CommandError> {
    build_common_request(args, blocks, vars_defaults, Some(pass_inputs))
}

fn build_common_request(
    args: &CommonArgs,
    blocks: impl Into<RequestBlocks>,
    vars_defaults: BTreeMap<VariableName, InputValue>,
    pass_inputs: Option<&[PassInputArgs]>,
) -> Result<ComposeRequest, CommandError> {
    let mut blocks = blocks.into();
    let root = build_root(&args.root)?;
    let mode = build_mode(args)?;
    let mut policy = compose_policy(&args.input);
    let vars_input = match pass_inputs {
        Some(passes) => {
            policy.passes = build_pass_configs(passes, &mut blocks.stdin)?;
            collect_pass_union(&policy.passes)?
        }
        None => load_cli_and_file_vars(&args.input, &mut blocks.stdin)?,
    };
    let vars_env = load_prefixed_env_vars(&args.input)?;
    policy.json_escape_mode = args.json_escape_mode.map(Into::into);
    Ok(ComposeRequest {
        runtime: args.runtime.map(runtime_kind),
        mode,
        root,
        vars_input,
        vars_env,
        vars_defaults,
        guidance_block: blocks.guidance,
        user_prompt: blocks.prompt,
        policy,
    })
}

pub(crate) fn build_named_request(
    pack: &TemplatePack,
    input: &InputArgs,
    blocks: impl Into<RequestBlocks>,
) -> Result<ComposeRequest, CommandError> {
    let mut blocks = blocks.into();
    let root = ConfiningRoot::new(&pack.root).map_err(|error| {
        CommandError::usage_with_code(
            anyhow!(error).context(format!(
                "failed to canonicalize root {}",
                pack.root.display()
            )),
            DiagnosticCode::ErrConfigParse,
        )
    })?;

    Ok(ComposeRequest {
        runtime: None,
        mode: sc_composer::ComposeMode::File {
            template_path: pack.template_path.clone(),
        },
        root,
        vars_input: load_cli_and_file_vars(input, &mut blocks.stdin)?,
        vars_env: load_prefixed_env_vars(input)?,
        vars_defaults: pack.input_defaults.clone(),
        guidance_block: blocks.guidance,
        user_prompt: blocks.prompt,
        policy: compose_policy(input),
    })
}
