//! Shared confined template editing transaction.
use crate::codes;
use crate::details::ErrorExt;
use crate::messages::FAILED_TO_EDIT;
use crate::{
    ComposeError, ParsedTemplate, RecoveryHint, RecoveryHintKind, parse_template_document,
};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct TemplateEdit {
    pub(crate) path: PathBuf,
    pub(crate) contents: String,
    pub(crate) parsed: ParsedTemplate,
}
impl TemplateEdit {
    pub(crate) fn load(path: &Path, force: bool) -> Result<Self, ComposeError> {
        let absolute = std::path::absolute(path).map_err(|error| io_error(error, path))?;
        let root = crate::ConfiningRoot::new(absolute.parent().unwrap_or(&absolute))?;
        let path = crate::resolver::canonicalize_with_roots(
            &absolute,
            &root,
            &[],
            &crate::ResolverPolicy::default(),
        )?;
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::InvalidData {
                codes::err_config_read(sc_error::fill(FAILED_TO_EDIT, &[&path.display()]))
                    .with_field("path", path.as_path())
                    .with_source(error)
            } else {
                io_error(error, &path)
            }
        })?;
        let parsed = parse_template_document(&contents)
            .map_err(|error| error.with_field("path", path.as_path()))?;
        if parsed.frontmatter().is_some() && !force {
            return Err(codes::err_config_readonly(
                "frontmatter already exists; rerun with --force to rewrite it",
            ));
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
            std::fs::write(&self.path, text).map_err(|error| io_error(error, &self.path))?;
        }
        Ok(would_change)
    }
}
fn io_error(error: std::io::Error, path: &Path) -> ComposeError {
    sc_error::Error::io(path, error).with_recovery_hint(RecoveryHint::new(
        RecoveryHintKind::InspectPath {
            path: path.to_path_buf(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn template_edit_io_preserves_message_and_hint() {
        let error = super::io_error(std::io::Error::other("controlled"), Path::new("file.j2"));
        assert_eq!(error.code(), sc_error::standard::ERR_IO);
        assert_eq!(error.class(), sc_error::standard::IO);
        assert_eq!(
            std::error::Error::source(&error).unwrap().to_string(),
            "controlled"
        );
        assert_eq!(error.message(), "I/O failed: failed to access file.j2");
        assert_eq!(crate::recovery_hints(&error).len(), 1);
    }
}
