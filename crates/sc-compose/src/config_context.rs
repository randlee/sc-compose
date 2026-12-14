//! One explicit configuration snapshot for a CLI invocation.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use sc_compose_config::{ConfigWarning, LoadContext, Settings};
use sc_composer::{Diagnostic, DiagnosticCode, DiagnosticSeverity};

use crate::cli::{Cli, Command, ReportsSubcommand};

type PreparedBead =
    Result<sc_composer_beads::RequestParseOutcome, sc_composer_beads::BeadComposeError>;

pub(crate) struct CommandContext {
    pub json: bool,
    pub(crate) passes: std::result::Result<Vec<crate::cli::PassInputArgs>, String>,
    pub settings: Settings,
    pub diagnostics: Vec<Diagnostic>,
    pub(crate) prepared_bead: std::cell::RefCell<Option<PreparedBead>>,
}

impl CommandContext {
    pub(crate) fn load(cli: &Cli) -> Result<Self> {
        let display_cwd = std::env::current_dir()?;
        let cwd = display_cwd
            .canonicalize()
            .context("failed to canonicalize current directory")?;
        let (settings, prepared_bead) = load_command_settings(&cli.command, &cwd, &display_cwd);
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
            prepared_bead: std::cell::RefCell::new(prepared_bead),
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

fn load_command_settings(
    command: &Command,
    cwd: &Path,
    display_cwd: &Path,
) -> (Settings, Option<PreparedBead>) {
    if let Command::Bead(args) = command {
        let (request_args, operation, root, _) = crate::commands::bead::revision_arguments(args);
        if let Some(path) = &request_args.request {
            if root.is_some_and(|value| value.get().is_err()) {
                return (empty_request_settings(cwd), None);
            }
            let parsed = std::fs::read_to_string(path)
                .map_err(
                    |source| sc_composer_beads::BeadComposeError::RequestReadFailed {
                        path: path.clone(),
                        source,
                    },
                )
                .and_then(|text| sc_composer_beads::parse_request_for_operation(&text, operation));
            return request_settings(parsed, cwd, display_cwd);
        }
    }
    let (root, display) = command_root(command)
        .and_then(|path| {
            path.canonicalize()
                .ok()
                .map(|root| (root, absolute_path(display_cwd, path)))
        })
        .unwrap_or_else(|| (cwd.to_path_buf(), display_cwd.to_path_buf()));
    (
        sc_compose_config::load(&LoadContext::from_process_with_display(root, display)),
        None,
    )
}

fn request_settings(
    mut parsed: PreparedBead,
    cwd: &Path,
    display_cwd: &Path,
) -> (Settings, Option<PreparedBead>) {
    let root = if let Ok(sc_composer_beads::RequestParseOutcome::Ready(request)) = &parsed {
        let original = request.working_directory.clone();
        match canonical_directory(&original) {
            Ok(root) => Some((root, absolute_path(display_cwd, &original))),
            Err(source) => {
                parsed = Err(sc_composer_beads::BeadComposeError::TemplatePathInvalid {
                    path: original,
                    source: Some(Box::new(source)),
                });
                None
            }
        }
    } else {
        None
    };
    let settings = root.map_or_else(
        || empty_request_settings(cwd),
        |(root, display)| {
            sc_compose_config::load(&LoadContext::from_process_with_display(root, display))
        },
    );
    (settings, Some(parsed))
}

fn absolute_path(cwd: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        cwd.join(path)
    }
}

fn canonical_directory(path: &Path) -> std::io::Result<PathBuf> {
    let root = path.canonicalize()?;
    if std::fs::metadata(&root)?.is_dir() {
        Ok(root)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "working directory is not a directory",
        ))
    }
}

fn empty_request_settings(cwd: &Path) -> Settings {
    let override_path = std::env::var_os("SC_LOG_ROOT").filter(|value| !value.is_empty());
    let source = if override_path.is_some() {
        sc_compose_config::SettingSource::Env("SC_LOG_ROOT".into())
    } else {
        sc_compose_config::SettingSource::BuiltIn
    };
    Settings {
        allowed_roots: Vec::new(),
        templates_dir: None,
        data_dir: None,
        log_root: sc_compose_config::Resolved {
            value: override_path.map_or_else(|| cwd.join(".sc-compose"), PathBuf::from),
            source,
        },
        bd_executable: None,
        warnings: Vec::new(),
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

#[cfg(test)]
mod bead_workspace_tests {
    #[test]
    fn regular_file_workspace_retains_not_directory_error_kind() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let error = super::canonical_directory(file.path()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotADirectory);
    }
}
