use anyhow::anyhow;
use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

use crate::CommandError;
use crate::cli::{CommonArgs, VerifyArgs};
use crate::commands::emit;
use crate::observer_impl::CliObserver;
use crate::render_request::{RequestBlocks, build_request};
use sc_composer::to_forward_slash;

pub(crate) fn run_verify(
    args: &VerifyArgs,
    observer: &mut CliObserver,
    context: &crate::config_context::CommandContext,
) -> Result<i32, CommandError> {
    let common = effective_common_args(args)?;
    let passes = args.all.then(|| context.pass_inputs()).transpose()?;
    let (mut request, policy) = build_request(&common, RequestBlocks::default(), passes)?;
    if args.all {
        request = policy
            .bind_resolved(&request, observer)
            .map_err(CommandError::compose)?;
    }
    context.apply_roots(&mut request);
    sc_composer::apply_builtin_overrides(&mut request, &args.builtin_vars)
        .map_err(|error| CommandError::compose(error.into()))?;
    let result = sc_composer::verify_with_observer(&request, &args.deployed, observer)
        .map_err(CommandError::compose)?;

    let exit = if result.clean {
        crate::exit_codes::SUCCESS
    } else {
        crate::exit_codes::DRIFT
    };
    let payload = serde_json::json!({
        "clean": result.clean,
        "deployed_path": to_forward_slash(&result.deployed_path),
        "resolved_template_path": to_forward_slash(&result.resolved_template_path),
        "diff": result.diff,
    });
    emit(context, &payload, &result.warnings, exit, || {
        if result.clean {
            crate::checked_println!(
                "OK  {} -> {}",
                result.resolved_template_path.display(),
                result.deployed_path.display()
            );
        } else {
            eprintln!(
                "DRIFT detected: {} != {}",
                result.resolved_template_path.display(),
                result.deployed_path.display()
            );
            if let Some(diff) = result.diff.as_deref().filter(|_| !args.quiet) {
                eprintln!("{diff}");
            }
        }
        Ok(())
    })
}

fn effective_common_args(args: &VerifyArgs) -> Result<CommonArgs, CommandError> {
    if args.common.file.is_some() && args.against.is_some() {
        return Err(CommandError::usage_with_code(
            anyhow!("pass only one of --file or --against for verify"),
            DiagnosticCode::ErrConfigParse,
        ));
    }
    if matches!(args.common.mode, crate::cli::Mode::File)
        && args.common.file.is_none()
        && args.against.is_none()
    {
        return Err(CommandError::usage_with_code_and_hints(
            anyhow!("--against is required in file mode"),
            DiagnosticCode::ErrConfigMode,
            vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                key: "pass --against <template> when verify runs in file mode".to_owned(),
            })],
        ));
    }

    let mut common = args.common.clone();
    if common.file.is_none() {
        common.file.clone_from(&args.against);
    }
    Ok(common)
}
