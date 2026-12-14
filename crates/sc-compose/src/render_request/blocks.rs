use std::io::Read;

use anyhow::anyhow;
use sc_composer::DiagnosticCode;

use crate::CommandError;
use crate::cli::RenderBehaviorArgs;

#[derive(Debug, Default)]
pub(crate) struct RequestBlocks {
    pub(super) guidance: Option<String>,
    pub(super) prompt: Option<String>,
    pub(super) stdin: StdinSource,
}

impl From<(Option<String>, Option<String>)> for RequestBlocks {
    fn from((guidance, prompt): (Option<String>, Option<String>)) -> Self {
        Self {
            guidance,
            prompt,
            stdin: StdinSource::default(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct StdinSource {
    consumed: bool,
}

impl StdinSource {
    pub(super) fn read(&mut self) -> Result<String, CommandError> {
        self.read_with(read_stdin_to_string)
    }

    pub(super) fn read_with(
        &mut self,
        read: impl FnOnce() -> Result<String, CommandError>,
    ) -> Result<String, CommandError> {
        if std::mem::replace(&mut self.consumed, true) {
            return Err(CommandError::stdin_double_read());
        }
        read()
    }
}

pub(crate) fn read_block_pair(render: &RenderBehaviorArgs) -> Result<RequestBlocks, CommandError> {
    validate_block_sources(render)?;
    let mut blocks = RequestBlocks::default();
    blocks.guidance = read_optional_block(
        render.guidance.clone(),
        render.guidance_file.as_deref(),
        &mut blocks.stdin,
    )?;
    blocks.prompt = read_optional_block(
        render.prompt.clone(),
        render.prompt_file.as_deref(),
        &mut blocks.stdin,
    )?;
    Ok(blocks)
}

fn validate_block_sources(render: &RenderBehaviorArgs) -> Result<(), CommandError> {
    if render.guidance.is_some() && render.guidance_file.is_some() {
        return Err(CommandError::usage_with_code(
            anyhow!("--guidance and --guidance-file are mutually exclusive"),
            DiagnosticCode::ErrConfigParse,
        ));
    }
    if render.prompt.is_some() && render.prompt_file.is_some() {
        return Err(CommandError::usage_with_code(
            anyhow!("--prompt and --prompt-file are mutually exclusive"),
            DiagnosticCode::ErrConfigParse,
        ));
    }
    Ok(())
}

fn read_optional_block(
    inline: Option<String>,
    file: Option<&str>,
    stdin: &mut StdinSource,
) -> Result<Option<String>, CommandError> {
    read_optional_block_with(inline, file, || stdin.read(), read_file_to_string)
}

pub(super) fn read_optional_block_with(
    inline: Option<String>,
    file: Option<&str>,
    read_stdin: impl FnOnce() -> Result<String, CommandError>,
    read_file: impl FnOnce(&str) -> Result<String, CommandError>,
) -> Result<Option<String>, CommandError> {
    if let Some(inline) = inline {
        return Ok(Some(inline));
    }
    match file {
        Some("-") => read_stdin().map(Some),
        Some(path) => read_file(path).map(Some),
        None => Ok(None),
    }
}

pub(super) fn read_stdin_to_string() -> Result<String, CommandError> {
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .map_err(|error| {
            CommandError::usage_with_code(anyhow!(error), DiagnosticCode::ErrConfigParse)
        })?;
    Ok(input)
}

fn read_file_to_string(path: &str) -> Result<String, CommandError> {
    std::fs::read_to_string(path).map_err(|error| {
        CommandError::usage_with_code(anyhow!(error), DiagnosticCode::ErrConfigParse)
    })
}
