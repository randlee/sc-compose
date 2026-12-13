use std::path::Path;

use sc_compose_config::{EffectiveRoots, Environment, Settings};
use sc_composer::ComposePolicy;

use crate::cli::{Cli, Command};
use crate::commands::reports::ReportsSubcommand;

pub(crate) fn environment_with(
    current_dir: impl FnOnce() -> std::io::Result<std::path::PathBuf>,
) -> Result<Environment, crate::CommandError> {
    let mut env = Environment::from_process().map_err(|error| {
        crate::CommandError::usage(
            anyhow::anyhow!(error).context("failed to determine current directory"),
        )
    })?;
    let current_dir = current_dir().map_err(|error| {
        crate::CommandError::usage(
            anyhow::anyhow!(error).context("failed to determine current directory"),
        )
    })?;
    env.current_dir = current_dir;
    Ok(env)
}

pub(crate) fn load(cli: &Cli) -> Result<Settings, crate::CommandError> {
    let env = environment_with(std::env::current_dir)?;
    let root = match &cli.command {
        Command::Render(args) => &args.common.root,
        Command::Resolve(args) => &args.common.root,
        Command::Validate(args) => &args.common.root,
        Command::Verify(args) => &args.common.root,
        Command::Init(args) => &args.root,
        Command::Lint(args) => &args.root,
        Command::ReportRenderMany(args) => &args.root,
        Command::ReportCatalog(args) => &args.root,
        Command::Reports(args) => match &args.command {
            ReportsSubcommand::Init(args) => &args.root,
            ReportsSubcommand::Smoke(args) => &args.root,
            ReportsSubcommand::Finalize(args) => &args.root,
            ReportsSubcommand::RenderSpec(args) => &args.root,
            ReportsSubcommand::Index(args) => &args.root,
            ReportsSubcommand::Verify(args) => &args.root,
            ReportsSubcommand::PublishManifest(args) => &args.root,
        },
        _ => &env.current_dir,
    };
    Ok(sc_compose_config::load(Path::new(root), &env))
}

pub(crate) fn confined_policy(mut policy: ComposePolicy, roots: &EffectiveRoots) -> ComposePolicy {
    policy.allowed_roots.extend(
        roots
            .paths()
            .into_iter()
            .map(sc_composer::ConfiningRoot::from_path_buf),
    );
    policy
}

pub(crate) fn confined_request(
    mut request: sc_composer::ComposeRequest,
    roots: &EffectiveRoots,
) -> sc_composer::ComposeRequest {
    request.policy = confined_policy(request.policy, roots);
    request
}

pub(crate) fn decorate(
    diagnostics: &mut [sc_composer::Diagnostic],
    roots: &EffectiveRoots,
) -> bool {
    let description = roots.describe();
    let mut changed = false;
    if !description.is_empty() {
        for diagnostic in diagnostics {
            if matches!(
                diagnostic.code,
                sc_composer::DiagnosticCode::ErrResolveEscape
                    | sc_composer::DiagnosticCode::ErrIncludeEscape
            ) {
                diagnostic.message.push_str(&description);
                changed = true;
            }
        }
    }
    changed
}
