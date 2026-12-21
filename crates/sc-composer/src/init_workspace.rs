//! Workspace bootstrap helper.

use crate::details::ErrorExt;
use crate::messages::{
    FAILED_TO_CANONICALIZE, FAILED_TO_CREATE, FAILED_TO_READ, FAILED_TO_SCAN, FAILED_TO_UPDATE,
};
use std::path::{Path, PathBuf};

use crate::types::{ComposePolicy, ComposeRequest, ConfiningRoot};
use crate::{ComposeError, Diagnostic, InitResult, codes};

/// Bootstrap the repository workspace for composed outputs.
///
/// # Errors
///
/// Returns [`ComposeError`] when filesystem updates fail.
pub fn init_workspace(root: impl AsRef<Path>, dry_run: bool) -> Result<InitResult, ComposeError> {
    let canonical_root = canonical_root(root.as_ref())?;
    let prompts_dir = canonical_root.join(".prompts");
    let gitignore = canonical_root.join(".gitignore");
    let templates = scan_templates(&canonical_root)?;

    let state = read_init_state(&canonical_root)?;
    let prompts_dir_missing = state.prompts_missing;
    let gitignore_updated = state.gitignore_updated();
    let mut current_gitignore = state.gitignore;

    if !dry_run && !prompts_dir_missing && !gitignore_updated {
        return Err(codes::err_config_readonly(
            "workspace already initialized; rerun with --dry-run to inspect planned changes",
        ));
    }

    if !dry_run && prompts_dir_missing {
        std::fs::create_dir_all(&prompts_dir).map_err(|error| {
            codes::err_config_readonly(sc_error::fill(FAILED_TO_CREATE, &[&prompts_dir.display()]))
                .with_source(error)
        })?;
    }

    if !dry_run && gitignore_updated {
        if !current_gitignore.is_empty() && !current_gitignore.ends_with('\n') {
            current_gitignore.push('\n');
        }
        current_gitignore.push_str(".prompts/\n");
        std::fs::write(&gitignore, current_gitignore).map_err(|error| {
            codes::err_config_readonly(sc_error::fill(FAILED_TO_UPDATE, &[&gitignore.display()]))
                .with_source(error)
        })?;
    }

    let (recommendations, validation_passed) = validate_templates(&templates, &canonical_root);

    let mut created = Vec::new();
    if !dry_run && prompts_dir_missing {
        created.push(".prompts/".to_owned());
    }
    if !dry_run && gitignore_updated {
        created.push(".gitignore".to_owned());
    }

    Ok(InitResult {
        created,
        prompts_dir,
        gitignore_updated,
        scanned_templates: templates,
        recommendations,
        validation_passed,
    })
}

fn validate_templates(templates: &[PathBuf], canonical_root: &Path) -> (Vec<Diagnostic>, bool) {
    let mut recommendations = Vec::new();
    let mut validation_passed = true;
    for template in templates {
        let request = ComposeRequest::file(
            template
                .strip_prefix(canonical_root)
                .unwrap_or(template)
                .to_path_buf(),
            ConfiningRoot::from_path_buf(canonical_root.to_path_buf()),
            ComposePolicy::default(),
        );
        match crate::validate(&request) {
            Ok(report) => {
                validation_passed &= report.ok;
                recommendations.extend(report.warnings);
            }
            Err(error) => {
                validation_passed = false;
                recommendations.extend(crate::diagnostics(&error));
            }
        }
    }

    (recommendations, validation_passed)
}

/// Read an optional text file, treating `NotFound` as an empty string.
///
/// # Errors
///
/// Returns [`ComposeError`] when the file exists but cannot be read as text.
pub fn read_optional_text_file(path: &Path) -> Result<String, ComposeError> {
    match std::fs::read_to_string(path) {
        Ok(contents) => Ok(contents),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(codes::err_config_read(sc_error::fill(
            FAILED_TO_READ,
            &[&path.display()],
        ))
        .with_source(error)),
    }
}

fn scan_templates(root: &Path) -> Result<Vec<PathBuf>, ComposeError> {
    crate::template_walk::discover(
        root,
        &crate::is_j2_template,
        crate::template_walk::Scope::Init,
    )
    .map_err(|error| {
        codes::err_config_read(sc_error::fill(FAILED_TO_SCAN, &[&error.path.display()]))
            .with_source(error.source)
    })
}

struct InitState {
    prompts_missing: bool,
    gitignore: String,
}
impl InitState {
    fn gitignore_updated(&self) -> bool {
        !self
            .gitignore
            .lines()
            .any(|line| line.trim() == ".prompts/")
    }
    fn planned_changes(&self, root: &Path) -> Vec<PathBuf> {
        let mut changes = Vec::new();
        if self.prompts_missing {
            changes.push(root.join(".prompts"));
        }
        if self.gitignore_updated() {
            changes.push(root.join(".gitignore"));
        }
        changes
    }
}
fn read_init_state(root: &Path) -> Result<InitState, ComposeError> {
    // The root is checked before the `.gitignore` read, so a root that is not a directory is
    // named as the root, as the template scan names it.
    std::fs::read_dir(root).map_err(|error| {
        codes::err_config_read(sc_error::fill(FAILED_TO_SCAN, &[&root.display()]))
            .with_source(error)
    })?;
    let prompts_missing = !root.join(".prompts").exists();
    let gitignore = read_optional_text_file(&root.join(".gitignore"))?;
    Ok(InitState {
        prompts_missing,
        gitignore,
    })
}
/// List workspace initialization changes without performing writes.
///
/// # Errors
/// Returns [`ComposeError`] if the root cannot be canonicalized or listed, or the existing
/// ignore file cannot be read.
pub fn planned_init_changes(root: &Path) -> Result<Vec<PathBuf>, ComposeError> {
    let root = canonical_root(root)?;
    Ok(read_init_state(&root)?.planned_changes(&root))
}

fn canonical_root(root: &Path) -> Result<PathBuf, ComposeError> {
    std::fs::canonicalize(root).map_err(|error| {
        codes::err_config_parse(sc_error::fill(FAILED_TO_CANONICALIZE, &[&root.display()]))
            .with_source(error)
            .with_inspect_path(root)
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::fs_fixture::{temp_root, write_file};
    use crate::init_workspace;

    #[test]
    fn directory_scan_io_failure_uses_read_code_json() {
        let root = temp_root("init_workspace_scan_read_error");
        let file_root = root.join("not-a-directory");
        write_file(&file_root, "file contents");

        let error = init_workspace(&file_root, true).unwrap_err();
        assert!(error.message().contains("failed to scan"), "{error}");
        let json = serde_json::to_value(crate::DiagnosticEnvelope::new(
            (),
            crate::diagnostics(&error),
        ))
        .unwrap();
        assert_eq!(json["diagnostics"][0]["code"], "ERR_CONFIG_READ");
        assert!(!root.join(".prompts").exists());
    }

    #[test]
    fn dry_run_scans_templates_without_modifying_workspace() {
        let root = temp_root("init_workspace_dry_run");
        write_file(&root.join("templates/example.md.j2"), "hello {{ name }}\n");

        let result = init_workspace(&root, true).unwrap();

        assert!(result.created.is_empty());
        assert_eq!(result.scanned_templates.len(), 1);
        assert!(!root.join(".prompts").exists());
        assert!(!root.join(".gitignore").exists());
    }

    #[test]
    fn init_creates_prompts_dir_and_updates_gitignore() {
        let root = temp_root("init_workspace_write");
        write_file(&root.join("templates/example.md.j2"), "hello {{ name }}\n");

        let result = init_workspace(&root, false).unwrap();

        assert_eq!(result.created, [".prompts/", ".gitignore"]);
        assert!(result.prompts_dir.exists());
        assert!(result.gitignore_updated);
        assert!(
            fs::read_to_string(root.join(".gitignore"))
                .unwrap()
                .contains(".prompts/")
        );
    }

    #[test]
    fn created_reports_only_changed_workspace_paths() {
        let root = temp_root("init_workspace_partial");
        fs::create_dir(root.join(".prompts")).unwrap();
        assert_eq!(
            init_workspace(&root, false).unwrap().created,
            [".gitignore"]
        );
        let root = temp_root("init_workspace_existing_ignore");
        write_file(&root.join(".gitignore"), ".prompts/\n");
        assert_eq!(init_workspace(&root, false).unwrap().created, [".prompts/"]);
    }

    #[test]
    fn reinit_without_changes_reports_readonly_error() {
        let root = temp_root("init_workspace_reinit");
        fs::create_dir_all(root.join(".prompts")).unwrap();
        write_file(&root.join(".gitignore"), ".prompts/\n");

        let error = init_workspace(&root, false).unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::CONFIG);
            assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_READONLY));
        }
    }

    #[test]
    fn init_workspace_surfaces_gitignore_read_errors() {
        let root = temp_root("init_workspace_gitignore_read_error");
        write_file(&root.join("templates/example.md.j2"), "hello {{ name }}\n");
        fs::create_dir_all(root.join(".gitignore")).unwrap();

        let error = init_workspace(&root, true).unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::CONFIG);
            assert_eq!(error.code(), Some(crate::codes::ERR_CONFIG_READ));
        }
    }
}
