//! One explicit configuration snapshot for a CLI invocation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sc_compose_config::{ConfigWarning, LoadContext, Settings};
use sc_composer::{Diagnostic, DiagnosticCode, DiagnosticSeverity};

use crate::cli::{Cli, Command, ReportsSubcommand};

pub(crate) struct CommandContext {
    pub json: bool,
    pub(crate) passes: std::result::Result<Vec<crate::cli::PassInputArgs>, String>,
    pub settings: Settings,
    pub diagnostics: Vec<Diagnostic>,
}

impl CommandContext {
    pub(crate) fn load(cli: &Cli) -> Result<Self> {
        let cwd = std::env::current_dir()?
            .canonicalize()
            .context("failed to canonicalize current directory")?;
        let root = command_root(&cli.command)
            .and_then(|path| path.canonicalize().ok())
            .unwrap_or(cwd);
        let settings = sc_compose_config::load(&LoadContext::from_process(root));
        let diagnostics = settings
            .warnings
            .iter()
            .map(|warning| {
                let code = match warning {
                    ConfigWarning::FileUnparsable { .. } => {
                        DiagnosticCode::WarnConfigFileUnparsable
                    }
                    ConfigWarning::FileUnreadable { .. } => {
                        DiagnosticCode::WarnConfigFileUnreadable
                    }
                    ConfigWarning::UnknownKey { .. } => DiagnosticCode::WarnConfigUnknownKey,
                    ConfigWarning::RootMissing { .. } => DiagnosticCode::WarnConfigRootMissing,
                    ConfigWarning::RootNotFolder { .. } => DiagnosticCode::WarnConfigRootNotFolder,
                    ConfigWarning::InvalidValue { .. } => DiagnosticCode::WarnConfigInvalidValue,
                };
                Diagnostic::new(DiagnosticSeverity::Warning, code, warning.to_string())
            })
            .collect();
        Ok(Self {
            json: cli.json,
            passes: cli.pass_inputs.clone(),
            settings,
            diagnostics,
        })
    }

    pub(crate) fn pass_inputs(&self) -> Result<&[crate::cli::PassInputArgs], crate::CommandError> {
        self.passes.as_deref().map_err(|error| {
            crate::CommandError::usage_with_code_and_hints(
                anyhow::anyhow!(error.clone()),
                DiagnosticCode::ErrConfigParse,
                vec![sc_composer::RecoveryHint::new(
                    sc_composer::RecoveryHintKind::ReviewConfiguration {
                        key: "declare each --pass N group before its --var/--var-file arguments"
                            .to_owned(),
                    },
                )],
            )
        })
    }

    pub(crate) fn apply_roots(&self, request: &mut sc_composer::ComposeRequest) {
        request.policy.allowed_roots.extend(
            self.settings
                .allowed_roots
                .iter()
                .map(|root| sc_composer::ConfiningRoot::from_path_buf(root.path.clone())),
        );
    }
}

fn command_root(command: &Command) -> Option<&Path> {
    match command {
        Command::Lint(args) => Some(&args.root),
        Command::Render(args) => Some(&args.common.root),
        Command::Resolve(args) => Some(&args.common.root),
        Command::Validate(args) => Some(&args.common.root),
        Command::Verify(args) => Some(&args.common.root),
        Command::Reports(args) => Some(match &args.command {
            ReportsSubcommand::Init(args) => &args.root,
            ReportsSubcommand::Smoke(args) => &args.root,
            ReportsSubcommand::Finalize(args) => &args.root,
            ReportsSubcommand::RenderSpec(args) => &args.root,
            ReportsSubcommand::Index(args) => &args.root,
            ReportsSubcommand::Verify(args) => &args.root,
            ReportsSubcommand::PublishManifest(args) => &args.root,
        }),
        Command::ReportRenderMany(args) => Some(&args.root),
        Command::ReportCatalog(args) => Some(&args.root),
        _ => None,
    }
}

pub(crate) fn format_config_warning(warning: &ConfigWarning) -> String {
    format!("{}: {warning}", warning.code())
}

pub(crate) fn setting_path(
    value: Option<&sc_compose_config::Resolved<PathBuf>>,
    name: &str,
) -> Result<PathBuf> {
    value
        .map(|path| path.value.clone())
        .with_context(|| format!("failed to determine {name}"))
}
