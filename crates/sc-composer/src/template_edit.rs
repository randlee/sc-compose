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
    pub(crate) fn load(
        path: &Path,
        force: bool,
        not_found_code: sc_error::Code,
    ) -> Result<Self, ComposeError> {
        // Literal initialization retains its established canonicalization error contract.
        if not_found_code == codes::ERR_CONFIG_PARSE {
            std::fs::canonicalize(path).map_err(|error| io_error(error, not_found_code, path))?;
        }
        let absolute =
            std::path::absolute(path).map_err(|error| io_error(error, not_found_code, path))?;
        let root = absolute.parent().unwrap_or(&absolute);
        if not_found_code != codes::ERR_CONFIG_PARSE
            && let Err(source) = std::fs::canonicalize(root)
            && source.kind() == std::io::ErrorKind::NotFound
        {
            // A missing parent is the same not-found failure render reports for a missing file.
            let (code, message) = crate::diagnostics::filesystem_failure(
                &absolute,
                &source,
                crate::diagnostics::FilesystemOperation::ResolvePath,
            );
            return Err(crate::resolver::resolver_io_error(
                code, message, absolute, source,
            ));
        }
        let path = crate::resolver::canonicalize_with_roots(&absolute, root, &[])?;
        let contents = std::fs::read_to_string(&path).map_err(|error| {
            let code = if error.kind() == std::io::ErrorKind::InvalidData {
                codes::ERR_CONFIG_PARSE
            } else {
                codes::ERR_CONFIG_READ
            };
            io_error(error, code, &path)
        })?;
        let parsed = parse_template_document(&contents)?;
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
            std::fs::write(&self.path, text)
                .map_err(|error| io_error(error, codes::ERR_CONFIG_READONLY, &self.path))?;
        }
        Ok(would_change)
    }
}
fn io_error(error: std::io::Error, code: sc_error::Code, path: &Path) -> ComposeError {
    let message = sc_error::fill(FAILED_TO_EDIT, &[&path.display()]);
    sc_error::Error::from_code(code, &message)
        .with_message(&message)
        .with_class(codes::CONFIG)
        .with_source(error)
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath {
            path: path.to_path_buf(),
        }))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn template_edit_errors_are_config_class() {
        for code in [
            crate::codes::ERR_RESOLVE_NOT_FOUND,
            crate::codes::ERR_CONFIG_PARSE,
        ] {
            let error = super::io_error(
                std::io::Error::other("controlled"),
                code,
                Path::new("file.j2"),
            );
            assert_eq!(error.code(), Some(code));
            assert_eq!(error.class(), crate::codes::CONFIG);
            assert_eq!(error.message(), "failed to edit template: file.j2");
            assert_eq!(crate::recovery_hints(&error).len(), 1);
        }
    }
}
