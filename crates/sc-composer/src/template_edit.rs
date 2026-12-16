//! Shared confined template editing transaction.
use crate::messages::FAILED_TO_EDIT;
use crate::{
    ComposeError, ConfigError, DiagnosticCode, ParsedTemplate, RecoveryHint, RecoveryHintKind,
    parse_template_document,
};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct TemplateEdit {
    pub(crate) path: PathBuf,
    pub(crate) contents: String,
    pub(crate) parsed: ParsedTemplate,
}
impl TemplateEdit {
    pub(crate) fn load(
        path: &Path,
        force: bool,
        not_found_code: DiagnosticCode,
    ) -> Result<Self, ComposeError> {
        // Literal initialization retains its established canonicalization error contract.
        if not_found_code == DiagnosticCode::ErrConfigParse {
            std::fs::canonicalize(path).map_err(|error| io_error(error, not_found_code, path))?;
        }
        let absolute =
            std::path::absolute(path).map_err(|error| io_error(error, not_found_code, path))?;
        let root = absolute.parent().unwrap_or(&absolute);
        let path = crate::resolver::canonicalize_with_roots(&absolute, root, &[])?;
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            let code = if error.kind() == std::io::ErrorKind::InvalidData {
                DiagnosticCode::ErrConfigParse
            } else {
                DiagnosticCode::ErrConfigRead
            };
            io_error(error, code, &path)
        })?;
        let parsed = parse_template_document(&contents)?;
        if parsed.frontmatter().is_some() && !force {
            return Err(ConfigError::new(
                DiagnosticCode::ErrConfigReadonly,
                "frontmatter already exists; rerun with --force to rewrite it",
            )
            .into());
        }
        Ok(Self {
            path,
            contents,
            parsed,
        })
    }
    pub(crate) fn write(&self, text: &str, dry_run: bool) -> Result<bool, ComposeError> {
        let would_change = text != self.contents;
        if !dry_run && would_change {
            std::fs::write(&self.path, text)
                .map_err(|error| io_error(error, DiagnosticCode::ErrConfigReadonly, &self.path))?;
        }
        Ok(would_change)
    }
}
fn io_error(error: std::io::Error, code: DiagnosticCode, path: &Path) -> ConfigError {
    ConfigError::new(code, crate::fill(FAILED_TO_EDIT, &[&path.display()]))
        .with_source(error)
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath {
            path: path.to_path_buf(),
        }))
}
