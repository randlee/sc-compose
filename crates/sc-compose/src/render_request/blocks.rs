use std::io::Read;

use anyhow::anyhow;

use crate::CommandError;
use crate::cli::RenderBehaviorArgs;

#[derive(Debug, Default)]
pub(crate) struct RequestBlocks {
    pub(super) guidance: Option<String>,
    pub(super) prompt: Option<String>,
    pub(super) stdin: StdinSource,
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
            return Err(CommandError::coded(
                anyhow!("guidance and prompt cannot both read from stdin"),
                sc_composer::codes::ERR_RENDER_STDIN_DOUBLE_READ,
            ));
        }
        read()
    }
}

pub(crate) fn read_block_pair(render: &RenderBehaviorArgs) -> Result<RequestBlocks, CommandError> {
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
            CommandError::coded(anyhow!(error), sc_composer::codes::ERR_CONFIG_PARSE)
        })?;
    Ok(input)
}

fn read_file_to_string(path: &str) -> Result<String, CommandError> {
    std::fs::read_to_string(path)
        .map_err(|error| CommandError::coded(anyhow!(error), sc_composer::codes::ERR_CONFIG_PARSE))
}
