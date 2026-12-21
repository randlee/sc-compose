use sc_composer::{ComposeMode, ConfiningRoot, ProfileKind, RuntimeKind};

use crate::CommandError;
use crate::cli::{Ai, CommonArgs, Kind, Mode};

pub(super) fn build_mode(args: &CommonArgs) -> Result<ComposeMode, CommandError> {
    match args.mode {
        Mode::File => Ok(ComposeMode::File {
            template_path: required_file_path(args)?,
        }),
        Mode::Profile => Ok(ComposeMode::Profile {
            kind: profile_kind(args.kind),
            name: required_profile_name(args)?,
        }),
    }
}

pub(crate) fn build_root(root: &std::path::Path) -> Result<ConfiningRoot, CommandError> {
    ConfiningRoot::new(root).map_err(|source| CommandError::new(sc_error::Error::io(root, source)))
}

pub(super) fn required_file_path(args: &CommonArgs) -> Result<std::path::PathBuf, CommandError> {
    args.file.clone().ok_or_else(|| {
        CommandError::new(
            sc_error::Error::usage("--file is required in file mode")
                .with_hint("review configuration: pass --file when --mode file is selected"),
        )
    })
}

pub(super) fn required_profile_name(
    args: &CommonArgs,
) -> Result<sc_composer::ProfileName, CommandError> {
    let name = args
        .agent
        .clone()
        .or_else(|| args.agent_type.clone())
        .ok_or_else(|| {
            CommandError::new(sc_error::Error::usage("--agent/--agent-type is required in profile mode")
                .with_hint("review configuration: pass --agent or --agent-type when --mode profile is selected"))
        })?;
    sc_composer::ProfileName::new(name.clone()).map_err(|_error| {
        CommandError::new(
            sc_error::Error::argument(
                "agent",
                "an alphanumeric profile name with . _ or - only",
                name,
            )
            .with_hint("review configuration: use an alphanumeric profile name with . _ or - only"),
        )
    })
}

pub(super) const fn profile_kind(kind: Kind) -> ProfileKind {
    match kind {
        Kind::Agent => ProfileKind::Agent,
        Kind::Command => ProfileKind::Command,
        Kind::Skill => ProfileKind::Skill,
    }
}

pub(super) fn runtime_kind(runtime: Ai) -> RuntimeKind {
    match runtime {
        Ai::Claude => RuntimeKind::Claude,
        Ai::Hermes => RuntimeKind::Hermes,
        Ai::Codex => RuntimeKind::Codex,
        Ai::Gemini => RuntimeKind::Gemini,
        Ai::Opencode => RuntimeKind::Opencode,
    }
}
