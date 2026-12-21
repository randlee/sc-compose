//! One explicit configuration snapshot for a CLI invocation.

use std::path::Path;

use sc_compose_config::Settings;
use sc_composer::{Diagnostic, DiagnosticSeverity};

use crate::cli::{Cli, Command, ReportsSubcommand};

type PreparedBead =
    Result<sc_composer_beads::RequestParseOutcome, sc_composer_beads::BeadComposeError>;

pub(crate) struct CommandContext {
    pub json: bool,
    pub(crate) passes: Vec<crate::cli::PassInputArgs>,
    pub settings: Settings,
    pub(crate) enforced_root: std::path::PathBuf,
    pub diagnostics: Vec<Diagnostic>,
    pub(crate) prepared_bead: std::cell::RefCell<Option<PreparedBead>>,
}

impl CommandContext {
    pub(crate) fn load(cli: &Cli) -> Result<Self, sc_error::Error> {
        let display_cwd = std::env::current_dir().map_err(|source| {
            sc_error::Error::io(Path::new("."), source)
                .with_message("failed to determine the current directory")
        })?;
        let cwd = display_cwd
            .canonicalize()
            .map_err(|source| sc_error::Error::io(&display_cwd, source))?;
        let (settings, prepared_bead) = load_command_settings(&cli.command, &cwd, &display_cwd);
        let diagnostics = settings
            .warnings
            .iter()
            .map(|warning| {
                let code = warning.code();
                Diagnostic::new(DiagnosticSeverity::Warning, code, warning.to_string())
            })
            .collect();
        Ok(Self {
            json: cli.json,
            passes: cli.pass_inputs.clone(),
            enforced_root: command_root(&cli.command).map_or(display_cwd, Path::to_path_buf),
            settings,
            diagnostics,
            prepared_bead: std::cell::RefCell::new(prepared_bead),
        })
    }

    pub(crate) fn confining_roots(&self) -> Vec<sc_composer::ConfiningRoot> {
        self.settings
            .allowed_roots
            .iter()
            .map(|root| sc_composer::ConfiningRoot::from_path_buf(root.path.clone()))
            .collect()
    }

    pub(crate) fn apply_roots(&self, request: &mut sc_composer::ComposeRequest) {
        request.policy.allowed_roots.extend(self.confining_roots());
    }
}

fn builtin_settings(cwd: &Path) -> Settings {
    Settings::builtin(cwd, &std::env::vars_os().collect::<Vec<_>>())
}

fn load_command_settings(
    command: &Command,
    cwd: &Path,
    display_cwd: &Path,
) -> (Settings, Option<PreparedBead>) {
    if let Command::Bead(args) = command {
        let (request_args, operation, root, _) = crate::commands::bead::revision_arguments(args);
        if let Some(path) = &request_args.request {
            if root.is_some_and(|value| sc_composer_beads::BeadId::new(value).is_err()) {
                return (builtin_settings(cwd), None);
            }
            let parsed = std::fs::read_to_string(path)
                .map_err(|source| sc_composer_beads::error::request_read_failed(path, source))
                .and_then(|text| sc_composer_beads::parse_request_for_operation(&text, operation));
            return request_settings(parsed, cwd);
        }
    }
    let settings = command_root(command)
        .and_then(|path| sc_compose_config::load_from(path).ok())
        .or_else(|| sc_compose_config::load_from(display_cwd).ok())
        .unwrap_or_else(|| builtin_settings(cwd));
    (settings, None)
}

fn request_settings(mut parsed: PreparedBead, cwd: &Path) -> (Settings, Option<PreparedBead>) {
    let settings = if let Ok(sc_composer_beads::RequestParseOutcome::Ready(request)) = &parsed {
        let original = request.working_directory.clone();
        match request_workspace_settings(&original) {
            Ok(settings) => Some(settings),
            Err(source) => {
                parsed = Err(sc_composer_beads::error::template_path_invalid(
                    &original,
                    Some(source),
                ));
                None
            }
        }
    } else {
        None
    };
    let settings = settings.unwrap_or_else(|| builtin_settings(cwd));
    (settings, Some(parsed))
}

fn request_workspace_settings(path: &Path) -> std::io::Result<Settings> {
    if std::fs::metadata(path)?.is_dir() {
        sc_compose_config::load_from(path)
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "working directory is not a directory",
        ))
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
            ReportsSubcommand::Smoke(args) => &args.root,
            ReportsSubcommand::Finalize(args) => &args.root,
            ReportsSubcommand::RenderSpec(args) => &args.root,
            ReportsSubcommand::Init(args)
            | ReportsSubcommand::Index(args)
            | ReportsSubcommand::Verify(args)
            | ReportsSubcommand::PublishManifest(args) => &args.root,
        }),
        Command::ReportRenderMany(args) => Some(&args.root),
        Command::ReportCatalog(args) => Some(&args.root),
        _ => None,
    }
}

#[cfg(test)]
mod bead_workspace_tests {
    #[test]
    fn config_warning_codes_match_the_core_registry() {
        use sc_compose_config::{ConfigWarning, SettingSource};
        let path = std::path::PathBuf::from("config.toml");
        let warnings = [
            (
                ConfigWarning::FileUnparsable {
                    path: path.clone(),
                    line: 1,
                    column: 1,
                    message: "parse".into(),
                },
                sc_compose_config::codes::WARN_CONFIG_FILE_UNPARSABLE,
            ),
            (
                ConfigWarning::FileUnreadable {
                    path: path.clone(),
                    message: "read".into(),
                },
                sc_compose_config::codes::WARN_CONFIG_FILE_UNREADABLE,
            ),
            (
                ConfigWarning::UnknownKey {
                    key: "unknown".into(),
                    source: SettingSource::BuiltIn,
                },
                sc_compose_config::codes::WARN_CONFIG_UNKNOWN_KEY,
            ),
            (
                ConfigWarning::RootMissing {
                    name: "templates".into(),
                    path: path.clone(),
                    source: SettingSource::BuiltIn,
                },
                sc_compose_config::codes::WARN_CONFIG_ROOT_MISSING,
            ),
            (
                ConfigWarning::RootNotFolder {
                    name: "templates".into(),
                    path,
                    source: SettingSource::BuiltIn,
                },
                sc_compose_config::codes::WARN_CONFIG_ROOT_NOT_FOLDER,
            ),
            (
                ConfigWarning::InvalidValue {
                    key: "mode".into(),
                    source: SettingSource::BuiltIn,
                    message: "invalid".into(),
                },
                sc_compose_config::codes::WARN_CONFIG_INVALID_VALUE,
            ),
        ];
        for (warning, expected) in warnings {
            assert_eq!(warning.code(), expected);
        }
    }

    #[test]
    fn regular_file_workspace_retains_not_directory_error_kind() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let error = super::request_workspace_settings(file.path()).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotADirectory);
    }
}
