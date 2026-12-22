use std::collections::BTreeMap;

use sc_composer::ComposeRequest;

use super::blocks::RequestBlocks;
use crate::CommandError;
use crate::cli::{CommonArgs, InputArgs, PassInputArgs};
use crate::render_request::mode::{build_mode, build_root, runtime_kind};
use crate::render_request::vars::{
    compose_policy, load_input_vars, load_pass_inputs, load_prefixed_env_vars,
};
use sc_compose_packs::TemplatePack;

pub(crate) fn build_request(
    args: &CommonArgs,
    mut blocks: RequestBlocks,
    pass_inputs: Option<&[PassInputArgs]>,
) -> Result<(ComposeRequest, sc_composer::MultiPassPolicy), CommandError> {
    let root = build_root(&args.root)?;
    let mode = build_mode(args)?;
    let mut policy = compose_policy(&args.input);
    let (vars_input, passes) = match pass_inputs {
        Some(passes) => (
            BTreeMap::new(),
            load_pass_inputs(passes, &mut blocks.stdin)?,
        ),
        None => (
            load_input_vars(&args.input.var_file, &args.input.vars, &mut blocks.stdin)?,
            sc_composer::MultiPassPolicy::default(),
        ),
    };
    let vars_env = load_prefixed_env_vars(&args.input)?;
    policy.json_escape_mode = args.json_escape_mode.map(Into::into);
    Ok((
        ComposeRequest {
            runtime: args.runtime.map(runtime_kind),
            mode,
            root,
            vars_input,
            vars_env,
            vars_defaults: BTreeMap::new(),
            guidance_block: blocks.guidance,
            user_prompt: blocks.prompt,
            policy,
        },
        passes,
    ))
}

pub(crate) fn build_named_request(
    pack: &TemplatePack,
    input: &InputArgs,
    blocks: impl Into<RequestBlocks>,
) -> Result<ComposeRequest, CommandError> {
    let mut blocks = blocks.into();
    let root = build_root(&pack.root)?;

    Ok(ComposeRequest {
        runtime: None,
        mode: sc_composer::ComposeMode::File {
            template_path: pack.template_path.clone(),
        },
        root,
        vars_input: load_input_vars(&input.var_file, &input.vars, &mut blocks.stdin)?,
        vars_env: load_prefixed_env_vars(input)?,
        vars_defaults: pack.input_defaults.clone(),
        guidance_block: blocks.guidance,
        user_prompt: blocks.prompt,
        policy: compose_policy(input),
    })
}
