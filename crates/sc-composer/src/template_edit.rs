//! Shared confined template editing transaction.
use crate::{
    ComposeError, ConfigError, DiagnosticCode, ParsedTemplate, RecoveryHint, RecoveryHintKind,
    parse_template_document,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug)]
pub(crate) enum EditKind {
    Frontmatter,
    Literal,
}

#[derive(Debug)]
pub(crate) struct TemplateEdit {
    pub(crate) path: PathBuf,
    pub(crate) contents: String,
    pub(crate) parsed: ParsedTemplate,
    kind: EditKind,
}
impl TemplateEdit {
    pub(crate) fn load(path: &Path, force: bool, kind: EditKind) -> Result<Self, ComposeError> {
        // Literal initialization retains its established canonicalization error contract.
        if matches!(kind, EditKind::Literal) {
            std::fs::canonicalize(path).map_err(|error| {
                io_error(
                    error,
                    DiagnosticCode::ErrConfigParse,
                    "failed to canonicalize template-init target",
                    path,
                    kind,
                )
            })?;
        }
        let root = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let path = crate::resolver::canonicalize_with_roots(path, root, &[])?;
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            io_error(
                error,
                DiagnosticCode::ErrConfigParse,
                "failed to read template",
                &path,
                kind,
            )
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
            kind,
        })
    }
    pub(crate) fn write(&self, text: &str, dry_run: bool) -> Result<bool, ComposeError> {
        let would_change = text != self.contents;
        if !dry_run && would_change {
            std::fs::write(&self.path, text).map_err(|error| {
                io_error(
                    error,
                    DiagnosticCode::ErrConfigReadonly,
                    "failed to write template",
                    &self.path,
                    self.kind,
                )
            })?;
        }
        Ok(would_change)
    }
}
fn io_error(
    error: std::io::Error,
    code: DiagnosticCode,
    action: &str,
    path: &Path,
    kind: EditKind,
) -> ConfigError {
    let error = ConfigError::new(code, format!("{action}: {}", path.display())).with_source(error);
    match kind {
        EditKind::Frontmatter => error,
        EditKind::Literal => {
            error.with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath {
                path: path.to_path_buf(),
            }))
        }
    }
}
