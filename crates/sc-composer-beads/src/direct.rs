//! Direct-form Beads execution, including private staging.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::paths::without_verbatim_prefix;

use crate::{
    BEADS_SCHEMA_V1, BeadComposeError, BeadComposeReceipt, BeadComposeRequest, BeadDiagnostic,
    BeadExecutionOptions, BeadId, BeadOperation, BeadRenderBy, CommandSpec, FormulaName,
    PourAuthorization, ProcessRunner, StdProcessRunner,
};

/// Direct formula and execution options supplied by an adapter.
#[derive(Debug, Clone)]
pub struct DirectPourInput {
    /// Formula path or registry name.
    pub operand: String,
    /// Workspace for staging and confined reads.
    pub working_directory: PathBuf,
    /// Direct-form variables, retaining duplicates for validation.
    pub variables: Vec<(String, String)>,
    /// Requested pour or repour operation.
    pub operation: BeadOperation,
    /// Existing root or parent when supplied.
    pub parent: Option<BeadId>,
    /// Formula renderer.
    pub render_by: BeadRenderBy,
    /// Whether schema-scoped strict validation is enabled.
    pub strict: bool,
    /// Whether revision may operate on uncommitted Beads state.
    pub allow_uncommitted: bool,
    /// Optional selected Beads executable.
    pub bd_executable: Option<PathBuf>,
    /// Additional canonical or workspace-relative read roots.
    pub allowed_roots: Vec<PathBuf>,
}

/// Receipt and diagnostics after direct execution has removed staging.
#[derive(Debug)]
pub struct DirectPourOutcome {
    /// The native execution receipt.
    pub receipt: BeadComposeReceipt,
    /// Structured diagnostics emitted while executing.
    pub diagnostics: Vec<BeadDiagnostic>,
    /// Native refusal diagnostic when applicable.
    pub refusal: Option<BeadDiagnostic>,
    /// Receipt path field names whose temporary files were removed.
    pub ephemeral_paths: Vec<&'static str>,
}

/// Execute a direct formula while keeping the staging directory private.
///
/// # Errors
/// Returns the existing typed preparation, request, or execution error.
pub fn run_direct_pour(input: DirectPourInput) -> Result<DirectPourOutcome, BeadComposeError> {
    run_direct_pour_with_runner(input, &StdProcessRunner)
}

fn run_direct_pour_with_runner(
    input: DirectPourInput,
    runner: &dyn ProcessRunner,
) -> Result<DirectPourOutcome, BeadComposeError> {
    run_direct_pour_with_cleanup(input, runner, remove_staging_dir)
}

fn run_direct_pour_with_cleanup(
    mut input: DirectPourInput,
    runner: &dyn ProcessRunner,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<DirectPourOutcome, BeadComposeError> {
    let (request, staging) = direct_pour_request(&input, runner)?;
    let options = BeadExecutionOptions {
        render_by: input.render_by,
        strict: input.strict,
    };
    let result = crate::execute(crate::ExecuteInput {
        request: &request,
        options: &options,
        root: input.parent.take(),
        allow_uncommitted: input.allow_uncommitted,
        host_roots: &input.allowed_roots,
        bd: input.bd_executable.as_deref(),
        runner,
    });
    let outcome = result.map(
        |crate::ExecuteOutcome {
             receipt,
             diagnostics,
             refusal,
         }| {
            let ephemeral_paths = staging.ephemeral_fields(&receipt);
            DirectPourOutcome {
                receipt,
                diagnostics,
                refusal,
                ephemeral_paths,
            }
        },
    );
    let path = staging.path.clone();
    finish_direct_cleanup(outcome, &path, || staging.cleanup_with(remove))
}

fn remove_staging_dir(path: &Path) -> std::io::Result<()> {
    fs::remove_dir_all(path)
}

pub(crate) fn cleanup_warning(path: &Path, error: &std::io::Error) -> crate::BeadDiagnostic {
    crate::BeadDiagnostic {
        code: "WARN_BEADS_STAGING_CLEANUP".to_owned(),
        message: format!(
            "could not remove staging directory {}: {error}",
            path.display()
        ),
        details: Some(
            serde_json::json!({"path": path.to_string_lossy(), "cause": error.to_string()}),
        ),
        recovery: Some("Remove the private staging directory when it is safe to do so.".to_owned()),
    }
}

fn finish_direct_cleanup(
    result: Result<DirectPourOutcome, BeadComposeError>,
    path: &Path,
    cleanup: impl FnOnce() -> std::io::Result<()>,
) -> Result<DirectPourOutcome, BeadComposeError> {
    match (result, cleanup()) {
        (Ok(mut outcome), Err(error)) => {
            outcome.ephemeral_paths.clear();
            outcome.diagnostics.push(cleanup_warning(path, &error));
            Ok(outcome)
        }
        (Err(error), Err(cleanup)) => Err(BeadComposeError::CleanupFailed {
            error: Box::new(error),
            path: path.to_path_buf(),
            cleanup,
        }),
        (result, Ok(())) => result,
    }
}

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// Receipt fields a direct pour reports inside its private staging directory.
const RENDERED_FORMULA_FIELD: &str = "rendered_formula";
const PLAN_PATH_FIELD: &str = "graph.plan_path";

/// Private staging directory of a direct pour, removed when the command ends.
struct DirectStaging {
    path: PathBuf,
    /// Every spelling a receipt path inside this directory can take: the
    /// requested path and its canonical form, each without a Windows verbatim
    /// prefix. The engine canonicalizes the output parent and prints it through
    /// its public display, so on Windows a receipt names the canonical long path
    /// without `\\?\`, which neither the raw (possibly 8.3) path nor the raw
    /// canonical (`\\?\`-prefixed) path matches.
    spellings: Vec<String>,
    armed: bool,
}

impl DirectStaging {
    /// Takes ownership of an already created staging directory; it is removed
    /// on drop even when resolving its canonical spelling fails.
    fn new(path: PathBuf) -> Result<Self, BeadComposeError> {
        let canonical = match fs::canonicalize(&path) {
            Ok(canonical) => canonical,
            Err(source) => {
                let error = BeadComposeError::DirectStagingFailed {
                    path: path.clone(),
                    source: Box::new(source),
                };
                return Err(match fs::remove_dir_all(&path) {
                    Ok(()) => error,
                    Err(cleanup) if cleanup.kind() == std::io::ErrorKind::NotFound => error,
                    Err(cleanup) => BeadComposeError::CleanupFailed {
                        error: Box::new(error),
                        path,
                        cleanup,
                    },
                });
            }
        };
        let mut staging = Self {
            path,
            spellings: Vec::new(),
            armed: true,
        };
        staging.spellings = [staging.path.as_path(), canonical.as_path()]
            .into_iter()
            .map(|spelling| without_verbatim_prefix(&spelling.to_string_lossy()).into_owned())
            .collect();
        Ok(staging)
    }

    fn cleanup(self) -> std::io::Result<()> {
        self.cleanup_with(remove_staging_dir)
    }

    fn cleanup_with(
        mut self,
        remove: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.armed = false;
        remove(&self.path)
    }

    fn contains(&self, path: &Path) -> bool {
        path.starts_with(&self.path) || staging_contains(&self.spellings, path)
    }

    /// Receipt fields whose paths are removed with this staging directory.
    fn ephemeral_fields(&self, receipt: &BeadComposeReceipt) -> Vec<&'static str> {
        let plan_path = receipt
            .graph
            .as_ref()
            .and_then(|graph| graph.plan_path.as_deref());
        [
            (
                RENDERED_FORMULA_FIELD,
                Some(receipt.rendered_formula.as_path()),
            ),
            (PLAN_PATH_FIELD, plan_path),
        ]
        .into_iter()
        .filter_map(|(field, path)| path.filter(|path| self.contains(path)).map(|_| field))
        .collect()
    }
}

/// Whether `path`, compared without a Windows verbatim prefix, is one of the
/// staging `spellings` or lies beneath one. Pure string comparison so the
/// Windows spellings are exercised identically on every host.
fn staging_contains(spellings: &[String], path: &Path) -> bool {
    let text = path.to_string_lossy();
    let candidate = without_verbatim_prefix(&text);
    spellings.iter().any(|spelling| {
        let dir = spelling.trim_end_matches(['/', '\\']);
        !dir.is_empty()
            && candidate
                .strip_prefix(dir)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '\\']))
    })
}

impl Drop for DirectStaging {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

/// Creates the private staging directory of a direct pour under `root`. The
/// returned value owns the directory and removes it on drop, including when
/// resolving its canonical spelling fails after creation.
fn create_direct_staging(root: &Path) -> Result<DirectStaging, BeadComposeError> {
    let dir = root.join(format!(
        ".sc-compose-pour-{}-{}",
        std::process::id(),
        STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&dir).map_err(|source| BeadComposeError::DirectStagingFailed {
        path: dir.clone(),
        source: Box::new(source),
    })?;
    DirectStaging::new(dir)
}

fn direct_variables(input: &DirectPourInput) -> Result<BTreeMap<String, String>, BeadComposeError> {
    let mut variables = std::collections::BTreeMap::new();
    for (key, value) in &input.variables {
        if variables.insert(key.clone(), value.clone()).is_some() {
            return Err(BeadComposeError::BeadVariableKeyDuplicate { key: key.clone() });
        }
    }
    Ok(variables)
}

/// Resolves the direct formula operand to its source path and canonical spelling.
fn resolve_direct_source(
    root: &Path,
    operand: &str,
    executable: &Path,
    runner: &dyn ProcessRunner,
    active_cache: &mut RegistryCache,
) -> Result<(PathBuf, PathBuf), BeadComposeError> {
    let source = resolve_direct_formula(root, operand, executable, runner, active_cache)?
        .ok_or_else(|| BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "formula source not found",
            )),
        })?;
    let original_source =
        fs::canonicalize(&source).map_err(|error| BeadComposeError::DirectSourceFailed {
            path: source.clone(),
            source: Box::new(error),
        })?;
    Ok((source, original_source))
}

/// A bd-rendered pour writes beside an active registry source; otherwise it stays staged.
fn direct_rendered_formula(
    input: &DirectPourInput,
    root: &Path,
    original_source: &Path,
    registry_file: &str,
    staged_output: PathBuf,
    runner: &dyn ProcessRunner,
    active_cache: &mut RegistryCache,
) -> Result<PathBuf, BeadComposeError> {
    if !matches!(input.render_by, BeadRenderBy::Bd) {
        return Ok(staged_output);
    }
    let executable = input.bd_executable.as_deref().unwrap_or(Path::new("bd"));
    Ok(
        cached_active_formulas(root, executable, runner, active_cache)?
            .filter(|registry| {
                original_source
                    .parent()
                    .and_then(|parent| fs::canonicalize(parent).ok())
                    == fs::canonicalize(registry).ok()
            })
            .map_or(staged_output, |registry| registry.join(registry_file)),
    )
}

fn direct_workspace(input: &DirectPourInput) -> Result<PathBuf, BeadComposeError> {
    let root = if input.working_directory.is_absolute() {
        input.working_directory.clone()
    } else {
        let cwd =
            std::env::current_dir().map_err(|source| BeadComposeError::DirectStagingFailed {
                path: PathBuf::from("."),
                source: Box::new(source),
            })?;
        if input.working_directory == Path::new(".") {
            cwd
        } else {
            cwd.join(&input.working_directory)
        }
    };
    Ok(root)
}

fn direct_pour_request(
    input: &DirectPourInput,
    runner: &dyn ProcessRunner,
) -> Result<(BeadComposeRequest, DirectStaging), BeadComposeError> {
    let parent = direct_parent(input.operation, input.parent.as_ref())?;
    let variables = direct_variables(input)?;
    let root = direct_workspace(input)?;
    let executable = input.bd_executable.as_deref().unwrap_or(Path::new("bd"));
    let operand = input.operand.as_str();
    let mut active_cache = None;
    let (mut source, original_source) =
        resolve_direct_source(&root, operand, executable, runner, &mut active_cache)?;
    let canonical_root =
        fs::canonicalize(&root).map_err(|error| BeadComposeError::DirectStagingFailed {
            path: root.clone(),
            source: Box::new(error),
        })?;
    let external_snapshot = capture_external_source(&original_source, &canonical_root, operand)?;
    let name = direct_formula_name(&source)?;
    let formula_name = FormulaName::new(&name)?;
    let staging = create_direct_staging(&root)?;
    let result = (|| {
        let dir = staging.path.clone();
        if let Some((source_root, files)) = external_snapshot {
            source = write_source_snapshot(&dir, &source_root, &original_source, files)?;
        }
        let suffix = crate::formula::source_suffix(&source, true)
            .unwrap_or(&crate::formula::FORMULA_SUFFIXES[0]);
        let registry_file = format!("{name}{}", suffix.output);
        let rendered_formula = direct_rendered_formula(
            input,
            &root,
            &original_source,
            &registry_file,
            dir.join(&registry_file),
            runner,
            &mut active_cache,
        )?;
        let request = BeadComposeRequest {
            allowed_roots: Vec::new(),
            schema: BEADS_SCHEMA_V1.into(),
            operation: input.operation,
            working_directory: root,
            template: source,
            rendered_formula,
            compose_variables: serde_json::Map::new(),
            formula_name: Some(formula_name),
            bead_variables: variables,
            bd_executable: None,
            pour_authorization: Some(PourAuthorization::CreatePersistentBeads),
            parent,
            ref_: None,
            relations: Vec::new(),
        };
        Ok(request)
    })();
    match result {
        Ok(request) => Ok((request, staging)),
        Err(error) => {
            let path = staging.path.clone();
            match staging.cleanup() {
                Ok(()) => Err(error),
                Err(cleanup) => Err(BeadComposeError::CleanupFailed {
                    error: Box::new(error),
                    path,
                    cleanup,
                }),
            }
        }
    }
}

fn direct_parent(
    operation: BeadOperation,
    root: Option<&BeadId>,
) -> Result<Option<BeadId>, BeadComposeError> {
    let bad = |message: String| BeadComposeError::DirectRequestInvalid { message };
    if !matches!(
        operation,
        BeadOperation::Pour
            | BeadOperation::PreviewPour
            | BeadOperation::Repour
            | BeadOperation::PreviewRepour
    ) {
        return Err(bad(
            "a direct formula is supported only by bead pour and bead repour".into(),
        ));
    }
    if matches!(
        operation,
        BeadOperation::Repour | BeadOperation::PreviewRepour
    ) && root.is_none()
    {
        return Err(bad("repour requires --root".into()));
    }
    Ok(root.cloned())
}

type SourceSnapshot = (PathBuf, std::collections::BTreeMap<PathBuf, String>);

fn capture_external_source(
    source: &Path,
    workspace: &Path,
    operand: &str,
) -> Result<Option<SourceSnapshot>, BeadComposeError> {
    if source.starts_with(workspace) || operand.contains(['/', '\\']) {
        return Ok(None);
    }
    let failure = |path: &Path, error: Box<dyn std::error::Error + Send + Sync>| {
        BeadComposeError::DirectSnapshotFailed {
            path: path.to_path_buf(),
            source: error,
        }
    };
    let root = source
        .parent()
        .ok_or_else(|| {
            failure(
                source,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "formula source has no parent",
                )),
            )
        })?
        .to_path_buf();
    let confined =
        sc_composer::ConfiningRoot::new(&root).map_err(|error| failure(&root, Box::new(error)))?;
    let expanded =
        sc_composer::expand_includes(source, &confined, &sc_composer::ComposePolicy::default())
            .map_err(|error| failure(source, Box::new(error)))?;
    Ok(Some((root, expanded.source_texts)))
}

fn direct_formula_name(source: &Path) -> Result<String, BeadComposeError> {
    source
        .file_name()
        .and_then(|value| value.to_str())
        .and_then(|value| {
            crate::formula::FORMULA_SUFFIXES.iter().find_map(|suffix| {
                value
                    .strip_suffix(suffix.template)
                    .or_else(|| value.strip_suffix(suffix.output))
            })
        })
        .map(str::to_owned)
        .ok_or_else(|| BeadComposeError::FormulaExtensionUnsupported {
            path: source.to_path_buf(),
        })
}

fn write_source_snapshot(
    dir: &Path,
    source_root: &Path,
    source: &Path,
    files: std::collections::BTreeMap<PathBuf, String>,
) -> Result<PathBuf, BeadComposeError> {
    let failure = |path: &Path, error: Box<dyn std::error::Error + Send + Sync>| {
        BeadComposeError::DirectSnapshotFailed {
            path: path.to_path_buf(),
            source: error,
        }
    };
    let snapshot_root = dir.join("source");
    for (path, contents) in files {
        let relative = path
            .strip_prefix(source_root)
            .map_err(|error| failure(&path, Box::new(error)))?;
        let destination = snapshot_root.join(relative);
        let parent = destination.parent().ok_or_else(|| {
            failure(
                &destination,
                Box::new(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "formula snapshot has no parent",
                )),
            )
        })?;
        fs::create_dir_all(parent)
            .and_then(|()| fs::write(&destination, contents))
            .map_err(|error| failure(&destination, Box::new(error)))?;
    }
    let relative = source
        .strip_prefix(source_root)
        .map_err(|error| failure(source, Box::new(error)))?;
    Ok(snapshot_root.join(relative))
}

type RegistryCache = Option<Option<PathBuf>>;

fn cached_active_formulas(
    root: &Path,
    executable: &Path,
    runner: &dyn ProcessRunner,
    cache: &mut RegistryCache,
) -> Result<Option<PathBuf>, BeadComposeError> {
    if cache.is_none() {
        *cache = Some(active_formulas_with_runner(root, executable, runner)?);
    }
    Ok(cache.clone().flatten())
}

fn active_formulas_with_runner(
    root: &Path,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> Result<Option<PathBuf>, BeadComposeError> {
    let output = runner
        .run(&CommandSpec {
            executable: executable.to_path_buf(),
            args: vec!["where".into(), "--json".into()],
            working_directory: root.to_path_buf(),
        })
        .map_err(|source| {
            if let Some(limit_bytes) = crate::runner::output_limit_bytes(&source) {
                BeadComposeError::ProcessOutputLimitExceeded {
                    stage: crate::BeadStage::ResolveActiveRegistry,
                    limit_bytes,
                }
            } else if crate::runner::is_post_spawn_error(&source) {
                BeadComposeError::ProcessCaptureFailed {
                    executable: executable.to_path_buf(),
                    source: Box::new(source),
                }
            } else if source.kind() == std::io::ErrorKind::InvalidInput {
                BeadComposeError::ProcessArgumentInvalid {
                    executable: executable.to_path_buf(),
                    message: source.to_string(),
                }
            } else {
                BeadComposeError::BdUnavailable {
                    executable: executable.to_path_buf(),
                }
            }
        })?;
    if output.exit_status != Some(0) {
        return Err(BeadComposeError::ActiveRegistryResolutionFailed {
            exit_status: output.exit_status,
            source: Some(Box::new(std::io::Error::other(output.stderr))),
        });
    }
    let path = crate::pour::parse_active_beads_dir(&output.stdout).ok_or_else(|| {
        BeadComposeError::ActiveRegistryResolutionFailed {
            exit_status: output.exit_status,
            source: Some(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "bd where returned no usable registry path",
            ))),
        }
    })?;
    Ok(Some(path.join("formulas")))
}

fn resolve_direct_formula(
    root: &Path,
    operand: &str,
    executable: &Path,
    runner: &dyn ProcessRunner,
    active_cache: &mut RegistryCache,
) -> Result<Option<PathBuf>, BeadComposeError> {
    let path = Path::new(operand);
    let explicit = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    if explicit.is_file() {
        return Ok(Some(explicit));
    }
    if operand.contains(['/', '\\']) {
        return Ok(None);
    }
    let active = cached_active_formulas(root, executable, runner, active_cache)?;
    let mut directories = Vec::new();
    if let Some(active) = active {
        directories.push(active);
    }
    directories.push(root.join(".beads/formulas"));
    if let Some(home) = std::env::home_dir() {
        directories.push(home.join(".beads/formulas"));
    }
    if let Some(shared) = std::env::var_os("GT_ROOT") {
        directories.push(PathBuf::from(shared).join(".beads/formulas"));
    }
    let native = native_formula_source_with_runner(root, operand, executable, runner)?;
    for directory in directories {
        for suffix in &crate::formula::FORMULA_SUFFIXES {
            let path = directory.join(format!("{operand}{}", suffix.template));
            if path.is_file() {
                return Ok(Some(path));
            }
        }
        if let Some(path) = &native
            && path
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok())
                == fs::canonicalize(&directory).ok()
        {
            return Ok(Some(path.clone()));
        }
    }
    Ok(native)
}

fn native_formula_source_with_runner(
    root: &Path,
    operand: &str,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> Result<Option<PathBuf>, BeadComposeError> {
    let output = runner
        .run(&CommandSpec {
            executable: executable.to_path_buf(),
            args: vec!["formula".into(), "list".into(), "--json".into()],
            working_directory: root.to_path_buf(),
        })
        .map_err(|source| BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(source),
        })?;
    if output.exit_status != Some(0) {
        return Err(BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(std::io::Error::other(output.stderr)),
        });
    }
    let values: serde_json::Value = serde_json::from_str(&output.stdout).map_err(|source| {
        BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(source),
        }
    })?;
    if values.is_null() {
        return Ok(None);
    }
    let entries = values
        .as_array()
        .ok_or_else(|| BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(std::io::Error::other(
                "bd formula list returned a non-array",
            )),
        })?;
    Ok(entries
        .iter()
        .find(|entry| entry.get("name").and_then(serde_json::Value::as_str) == Some(operand))
        .and_then(|entry| entry.get("source").and_then(serde_json::Value::as_str))
        .map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::{DirectStaging, PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD, staging_contains};
    use crate::BeadComposeReceipt;
    use crate::paths::without_verbatim_prefix;
    use serde_json::json;
    use std::path::{Path, PathBuf};
    #[test]
    fn direct_pour_surfaces_injected_cleanup_failure_after_execution() {
        use crate::{BeadOperation, BeadRenderBy, CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, time::Duration};
        fn failure(_: &Path) -> io::Result<()> {
            Err(io::Error::other("controlled cleanup failure"))
        }
        struct Runner {
            fail_spawn: bool,
        }
        impl ProcessRunner for Runner {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                if self.fail_spawn {
                    return Err(io::Error::new(io::ErrorKind::NotFound, "controlled spawn"));
                }
                Ok(ProcessOutput {
                    exit_status: Some(1),
                    stdout: String::new(),
                    stderr: "controlled cook".into(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let workspace = tempfile::tempdir().unwrap();
        std::fs::write(workspace.path().join("demo.formula.toml.j2"), "formula = \"demo\"\nversion = 1\ntype = \"workflow\"\n[[steps]]\nid = \"build\"\ntitle = \"Build\"\n").unwrap();
        let input = super::DirectPourInput {
            operand: "demo.formula.toml.j2".into(),
            working_directory: workspace.path().into(),
            variables: Vec::new(),
            operation: BeadOperation::Pour,
            parent: None,
            render_by: BeadRenderBy::ScCompose,
            strict: false,
            allow_uncommitted: false,
            bd_executable: Some("missing-bd".into()),
            allowed_roots: Vec::new(),
        };
        let outcome = super::run_direct_pour_with_cleanup(
            input.clone(),
            &Runner { fail_spawn: false },
            failure,
        )
        .unwrap();
        assert!(
            outcome
                .diagnostics
                .iter()
                .any(|warning| warning.code == "WARN_BEADS_STAGING_CLEANUP")
        );
        assert!(outcome.ephemeral_paths.is_empty());
        let error =
            super::run_direct_pour_with_cleanup(input, &Runner { fail_spawn: true }, failure)
                .unwrap_err();
        assert_eq!(error.code(), "BEADS_BD_UNAVAILABLE");
        assert_eq!(
            error.cleanup_warning().unwrap().code,
            "WARN_BEADS_STAGING_CLEANUP"
        );
    }

    #[test]
    fn cleanup_failure_on_success_reports_warning_and_retained_path() {
        let receipt: BeadComposeReceipt = serde_json::from_value(json!({
            "schema": "sc-compose/beads/v1", "operation": "pour",
            "rendered_formula": "/staging/output", "outcome": "succeeded", "stages": []
        }))
        .unwrap();
        let outcome = super::DirectPourOutcome {
            receipt,
            diagnostics: Vec::new(),
            refusal: None,
            ephemeral_paths: vec!["rendered_formula"],
        };
        let result = super::finish_direct_cleanup(Ok(outcome), Path::new("/staging"), || {
            Err(std::io::Error::other("controlled cleanup failure"))
        })
        .unwrap();
        assert!(result.ephemeral_paths.is_empty());
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, "WARN_BEADS_STAGING_CLEANUP");
        assert!(
            result.diagnostics[0]
                .message
                .contains("controlled cleanup failure")
        );
        assert!(matches!(
            result.receipt.outcome,
            crate::BeadOutcome::Succeeded
        ));
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_warning_handles_non_unicode_native_path() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let path = PathBuf::from(OsString::from_vec(vec![b'x', 0xff]));
        let warning = super::cleanup_warning(&path, &std::io::Error::other("controlled"));
        assert_eq!(warning.code, "WARN_BEADS_STAGING_CLEANUP");
        assert_eq!(
            warning.details.unwrap()["path"],
            path.to_string_lossy().as_ref()
        );
        let error = crate::BeadComposeError::CleanupFailed {
            error: Box::new(crate::BeadComposeError::BdUnavailable {
                executable: "bd".into(),
            }),
            path: path.clone(),
            cleanup: std::io::Error::other("controlled"),
        };
        assert!(
            matches!(&error, crate::BeadComposeError::CleanupFailed { path: retained, .. } if retained == &path)
        );
        assert_eq!(
            error.cleanup_warning().unwrap().code,
            "WARN_BEADS_STAGING_CLEANUP"
        );
    }

    #[test]
    fn cleanup_failure_on_error_preserves_primary_error_and_warning() {
        use std::error::Error;
        let original = crate::BeadComposeError::BdUnavailable {
            executable: "missing-bd".into(),
        };
        let error = super::finish_direct_cleanup(Err(original), Path::new("/staging"), || {
            Err(std::io::Error::other("controlled cleanup failure"))
        })
        .unwrap_err();
        assert_eq!(error.code(), "BEADS_BD_UNAVAILABLE");
        assert!(matches!(error.class(), crate::BeadErrorClass::Execution));
        assert!(error.source().unwrap().to_string().contains("missing-bd"));
        let warning = error.cleanup_warning().unwrap();
        assert_eq!(warning.code, "WARN_BEADS_STAGING_CLEANUP");
        assert!(warning.message.contains("controlled cleanup failure"));
        assert_eq!(
            serde_json::to_value(&error).unwrap()["code"],
            "BEADS_BD_UNAVAILABLE"
        );
    }

    #[test]
    fn where_spawn_failure_is_bd_unavailable() {
        use crate::{CommandSpec, ProcessOutput, ProcessRunner};
        struct Missing;
        impl ProcessRunner for Missing {
            fn run(&self, _: &CommandSpec) -> std::io::Result<ProcessOutput> {
                Err(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "controlled spawn failure",
                ))
            }
        }
        let error =
            super::active_formulas_with_runner(Path::new("."), Path::new("missing-bd"), &Missing)
                .unwrap_err();
        assert!(matches!(
            error,
            crate::BeadComposeError::BdUnavailable { .. }
        ));
        assert_eq!(error.code(), "BEADS_BD_UNAVAILABLE");
    }

    fn assert_discovery_failure(fail_where: bool) {
        use crate::{BeadOperation, BeadRenderBy, CommandSpec, ProcessOutput, ProcessRunner};
        use std::{error::Error, io, time::Duration};
        struct Fake {
            fail_where: bool,
        }
        impl ProcessRunner for Fake {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                let is_where = spec.args[0] == "where";
                let fails = is_where == self.fail_where;
                Ok(ProcessOutput {
                    exit_status: Some(if fails { 7 } else { 0 }),
                    stdout: if is_where {
                        r#"{"path":"/nonexistent-registry"}"#.into()
                    } else {
                        "[]".into()
                    },
                    stderr: if fails {
                        "discovery-sentinel".into()
                    } else {
                        String::new()
                    },
                    elapsed: Duration::ZERO,
                })
            }
        }
        let workspace = tempfile::tempdir().unwrap();
        let input = super::DirectPourInput {
            operand: "missing".into(),
            working_directory: workspace.path().into(),
            variables: Vec::new(),
            operation: BeadOperation::Pour,
            parent: None,
            render_by: BeadRenderBy::ScCompose,
            strict: false,
            allow_uncommitted: false,
            bd_executable: Some("controlled-bd".into()),
            allowed_roots: Vec::new(),
        };
        let error = super::run_direct_pour_with_runner(input, &Fake { fail_where }).unwrap_err();
        assert_eq!(
            error.code(),
            if fail_where {
                "BEADS_WHERE_FAILED"
            } else {
                "BEADS_DIRECT_SOURCE_FAILED"
            }
        );
        assert!(
            error
                .source()
                .unwrap()
                .to_string()
                .contains("discovery-sentinel")
        );
    }

    #[test]
    fn real_formula_list_shapes_and_malformed_output() {
        use crate::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, time::Duration};
        struct Output(&'static str);
        impl ProcessRunner for Output {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                assert_eq!(spec.args, ["formula", "list", "--json"]);
                Ok(ProcessOutput {
                    exit_status: Some(0),
                    stdout: self.0.into(),
                    stderr: String::new(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let root = tempfile::tempdir().unwrap();
        for response in ["null\n", "[]"] {
            assert_eq!(
                super::native_formula_source_with_runner(
                    root.path(),
                    "demo",
                    Path::new("bd"),
                    &Output(response)
                )
                .unwrap(),
                None
            );
        }
        let populated = r#"[{"name":"demo","type":"workflow","description":"","source":"/tmp/demo.formula.toml","steps":1,"vars":0}]"#;
        assert_eq!(
            super::native_formula_source_with_runner(
                root.path(),
                "demo",
                Path::new("bd"),
                &Output(populated)
            )
            .unwrap(),
            Some(PathBuf::from("/tmp/demo.formula.toml"))
        );
        for response in ["not-json", "42", "{}"] {
            let error = super::native_formula_source_with_runner(
                root.path(),
                "demo",
                Path::new("bd"),
                &Output(response),
            )
            .unwrap_err();
            assert_eq!(error.code(), "BEADS_DIRECT_SOURCE_FAILED");
        }
    }

    #[test]
    fn where_failure_preserves_cause() {
        assert_discovery_failure(true);
    }

    #[test]
    fn formula_list_failure_preserves_cause() {
        assert_discovery_failure(false);
    }

    #[test]
    fn direct_execution_returns_ephemeral_receipt_after_controlled_cook_failure() {
        use crate::{BeadOperation, BeadRenderBy, CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, sync::Mutex, time::Duration};
        struct Fake(Mutex<Vec<CommandSpec>>);
        impl ProcessRunner for Fake {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                self.0.lock().unwrap().push(spec.clone());
                Ok(ProcessOutput {
                    exit_status: Some(1),
                    stdout: String::new(),
                    stderr: "controlled cook failure".into(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let workspace = tempfile::tempdir().unwrap();
        std::fs::write(workspace.path().join("demo.formula.toml.j2"), "formula = \"demo\"\nversion = 1\ntype = \"workflow\"\n[[steps]]\nid = \"build\"\ntitle = \"Build\"\n").unwrap();
        let input = super::DirectPourInput {
            operand: "demo.formula.toml.j2".into(),
            working_directory: workspace.path().to_path_buf(),
            variables: Vec::new(),
            operation: BeadOperation::Pour,
            parent: None,
            render_by: BeadRenderBy::ScCompose,
            strict: false,
            allow_uncommitted: false,
            bd_executable: Some("/chosen/bd".into()),
            allowed_roots: Vec::new(),
        };
        let fake = Fake(Mutex::new(Vec::new()));
        let result = super::run_direct_pour_with_runner(input, &fake).unwrap();
        assert!(matches!(
            result.receipt.outcome,
            crate::BeadOutcome::Failed { .. }
        ));
        assert_eq!(result.ephemeral_paths, ["rendered_formula"]);
        assert!(!result.receipt.rendered_formula.exists());
        let calls = fake.0.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].executable, Path::new("/chosen/bd"));
        assert_eq!(calls[0].args.first().map(String::as_str), Some("cook"));
    }

    #[test]
    fn direct_revision_retains_invalid_graph_id_refusal() {
        use crate::{
            BeadId, BeadOperation, BeadRenderBy, CommandSpec, ProcessOutput, ProcessRunner,
        };
        use std::{io, time::Duration};
        struct Fake;
        impl ProcessRunner for Fake {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                assert_eq!(spec.args.first().map(String::as_str), Some("cook"));
                Ok(ProcessOutput {
                    exit_status: Some(0),
                    stdout: r#"{"formula":"demo","type":"workflow","steps":[{"id":"bad/id","title":"Invalid"}]}"#.into(),
                    stderr: String::new(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let root = tempfile::tempdir().unwrap();
        let template = root.path().join("demo.formula.toml.j2");
        std::fs::write(&template, "formula = \"demo\"\n").unwrap();
        let input = super::DirectPourInput {
            operand: template.to_string_lossy().into_owned(),
            working_directory: root.path().to_path_buf(),
            variables: Vec::new(),
            operation: BeadOperation::Repour,
            parent: Some(BeadId::new("proj-1").unwrap()),
            render_by: BeadRenderBy::ScCompose,
            strict: false,
            allow_uncommitted: true,
            bd_executable: Some("fake-bd".into()),
            allowed_roots: Vec::new(),
        };
        let result = super::run_direct_pour_with_runner(input, &Fake).unwrap();
        assert!(matches!(
            result.receipt.outcome,
            crate::BeadOutcome::Refused { .. }
        ));
        let refusal = result.refusal.expect("revision refusal details");
        assert_eq!(refusal.code, "BEADS_GRAPH_ID_INVALID");
        assert!(refusal.details.unwrap()["rule"].is_string());
        assert!(
            result
                .diagnostics
                .iter()
                .any(|d| d.code == "BEADS_GRAPH_ID_INVALID")
        );
        assert!(!result.receipt.rendered_formula.exists());
    }

    #[test]
    fn active_registry_discovery_is_cached_for_direct_execution() {
        use crate::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, sync::Mutex, time::Duration};
        struct Fake(Mutex<Vec<CommandSpec>>);
        impl ProcessRunner for Fake {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                self.0.lock().unwrap().push(spec.clone());
                Ok(ProcessOutput {
                    exit_status: Some(0),
                    stdout: r#"{"path":"/registry"}"#.into(),
                    stderr: String::new(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let fake = Fake(Mutex::new(Vec::new()));
        let mut cache = None;
        for _ in 0..2 {
            assert_eq!(
                super::cached_active_formulas(
                    Path::new("/work"),
                    Path::new("/chosen/bd"),
                    &fake,
                    &mut cache
                )
                .unwrap(),
                Some(PathBuf::from("/registry/formulas"))
            );
        }
        let calls = fake.0.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].args, ["where", "--json"]);
        assert_eq!(calls[0].executable, Path::new("/chosen/bd"));
    }

    #[test]
    fn direct_discovery_uses_controlled_runner_and_selected_executable() {
        use crate::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, sync::Mutex, time::Duration};
        struct Fake {
            calls: Mutex<Vec<CommandSpec>>,
        }
        impl ProcessRunner for Fake {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                self.calls.lock().unwrap().push(spec.clone());
                let stdout = if spec.args[0] == "where" {
                    r#"{"path":"/registry"}"#
                } else {
                    r#"[{"name":"found","source":"/registry/formulas/found.formula.toml"}]"#
                };
                Ok(ProcessOutput {
                    exit_status: Some(0),
                    stdout: stdout.into(),
                    stderr: String::new(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let fake = Fake {
            calls: Mutex::new(Vec::new()),
        };
        let root = Path::new("/workspace");
        let executable = Path::new("/chosen/bd");
        assert_eq!(
            super::active_formulas_with_runner(root, executable, &fake).unwrap(),
            Some(PathBuf::from("/registry/formulas"))
        );
        assert_eq!(
            super::native_formula_source_with_runner(root, "found", executable, &fake).unwrap(),
            Some(PathBuf::from("/registry/formulas/found.formula.toml"))
        );
        let calls = fake.calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(
            calls
                .iter()
                .all(|call| call.executable == executable && call.working_directory == root)
        );
        assert_eq!(calls[0].args, ["where", "--json"]);
        assert_eq!(calls[1].args, ["formula", "list", "--json"]);
    }

    #[test]
    fn direct_io_failures_preserve_code_cause_and_recovery() {
        use std::error::Error;
        use std::fs;
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let not_directory = root.join("file");
        fs::write(&not_directory, "file").unwrap();
        let staging = super::create_direct_staging(&not_directory)
            .err()
            .expect("staging must fail");
        let snapshot = super::capture_external_source(
            &root.join("missing.formula.toml"),
            Path::new("/unrelated-workspace"),
            "missing",
        )
        .unwrap_err();
        for (error, code) in [
            (staging, "BEADS_DIRECT_STAGING_FAILED"),
            (snapshot, "BEADS_DIRECT_SNAPSHOT_FAILED"),
        ] {
            assert_eq!(error.code(), code);
            assert!(error.source().is_some());
            let json = serde_json::to_value(&error).unwrap();
            assert!(json["details"]["path"].as_str().is_some());
            assert!(json["details"]["cause"].as_str().is_some());
            assert!(json["recovery"].as_str().is_some());
        }
    }

    /// Staging directory spelling of the hosted Windows failure (PR954 run
    /// 42196008975): `fs::canonicalize` returns the verbatim form.
    const WINDOWS_CANONICAL_STAGING: &str = r"\\?\C:\Users\runneradmin\AppData\Local\Temp\sc-compose-fixture-bead-graph-e2e-6748-1793958490840348900-11\.sc-compose-pour-212-0";
    /// The engine's receipt spelling of a file in that directory.
    const WINDOWS_RECEIPT_FORMULA: &str = r"C:\Users\runneradmin\AppData\Local\Temp\sc-compose-fixture-bead-graph-e2e-6748-1793958490840348900-11\.sc-compose-pour-212-0\plan-fix.formula.toml";

    /// Staging spellings as `DirectStaging::new` derives them from a raw path
    /// and its canonical form.
    fn spellings(raw: &str, canonical: &str) -> Vec<String> {
        [raw, canonical]
            .into_iter()
            .map(|spelling| without_verbatim_prefix(spelling).into_owned())
            .collect()
    }

    /// A staging value with controlled spellings whose drop touches nothing:
    /// its own path names a directory this test never creates.
    fn controlled_staging(raw: &str, canonical: &str) -> DirectStaging {
        DirectStaging {
            path: std::env::temp_dir().join(format!(
                "sc-compose-never-created-staging-{}",
                std::process::id()
            )),
            spellings: spellings(raw, canonical),
            armed: false,
        }
    }

    #[test]
    fn verbatim_prefix_is_removed_like_the_engine_public_display() {
        for (input, expected) in [
            (r"\\?\C:\Users\a\b", r"C:\Users\a\b"),
            (r"\\?\d:\x", r"d:\x"),
            (r"\\?\UNC\server\share\x", r"\\server\share\x"),
            (r"C:\Users\a", r"C:\Users\a"),
            (r"\\server\share\x", r"\\server\share\x"),
            (r"\\?\Volume{0000}\x", r"\\?\Volume{0000}\x"),
            ("/tmp/x", "/tmp/x"),
        ] {
            assert_eq!(without_verbatim_prefix(input), expected, "{input}");
        }
    }

    #[test]
    fn windows_receipt_spelling_inside_verbatim_canonical_staging_is_contained() {
        // The raw spelling is the 8.3 TEMP form; only the canonical one names
        // the long path the engine prints.
        let staging = spellings(
            r"C:\Users\RUNNER~1\AppData\Local\Temp\sc-compose-fixture-bead-graph-e2e-6748-1793958490840348900-11\.sc-compose-pour-212-0",
            WINDOWS_CANONICAL_STAGING,
        );
        for receipt in [
            WINDOWS_RECEIPT_FORMULA,
            &format!("{WINDOWS_RECEIPT_FORMULA}.graph.json"),
            &format!(r"\\?\{WINDOWS_RECEIPT_FORMULA}"),
            &WINDOWS_CANONICAL_STAGING[4..],
        ] {
            assert!(staging_contains(&staging, Path::new(receipt)), "{receipt}");
        }
    }

    #[test]
    fn verbatim_unc_staging_contains_unc_receipt_spelling() {
        let staging = spellings(
            r"\\server\share\ws\.sc-compose-pour-1-0",
            r"\\?\UNC\server\share\ws\.sc-compose-pour-1-0",
        );
        assert!(staging_contains(
            &staging,
            Path::new(r"\\server\share\ws\.sc-compose-pour-1-0\f.formula.toml")
        ));
    }

    #[test]
    fn paths_outside_staging_are_not_contained() {
        let staging = spellings(WINDOWS_CANONICAL_STAGING, WINDOWS_CANONICAL_STAGING);
        let (outside_root, _) = WINDOWS_CANONICAL_STAGING[4..]
            .rsplit_once('\\')
            .expect("staging parent");
        for path in [
            // Sibling staging directories sharing a name prefix.
            format!(
                "{}0\\plan-fix.formula.toml",
                &WINDOWS_CANONICAL_STAGING[4..]
            ),
            format!(
                "{}-x\\plan-fix.formula.toml",
                &WINDOWS_CANONICAL_STAGING[4..]
            ),
            format!("{outside_root}\\plan-fix.formula.toml"),
            r"D:\Users\runneradmin\plan-fix.formula.toml".to_owned(),
            "plan-fix.formula.toml".to_owned(),
        ] {
            assert!(!staging_contains(&staging, Path::new(&path)), "{path}");
        }
        assert!(!staging_contains(&[String::new()], Path::new("anything")));
    }

    #[test]
    fn hosted_windows_receipt_flags_both_ephemeral_fields() {
        let staging = controlled_staging(
            r"C:\Users\RUNNER~1\AppData\Local\Temp\x\.sc-compose-pour-212-0",
            WINDOWS_CANONICAL_STAGING,
        );
        let receipt = |formula: &str| -> BeadComposeReceipt {
            serde_json::from_value(json!({
                "schema": "sc-compose/beads/v1",
                "operation": "pour",
                "rendered_formula": formula,
                "outcome": "succeeded",
                "graph": {
                    "mode": "pour", "formula": "plan-fix", "revision": "sha256:fb4897d9ac390385c62c7012c02b8c003aeceac7bbdcabbbd944c32865fa44cc",
                    "parent": "cli-73p", "ids": {}, "nodes": [], "edges": [],
                    "plan_path": format!("{formula}.graph.json")
                },
                "stages": []
            }))
            .expect("receipt")
        };
        assert_eq!(
            staging.ephemeral_fields(&receipt(WINDOWS_RECEIPT_FORMULA)),
            [RENDERED_FORMULA_FIELD, PLAN_PATH_FIELD]
        );
        assert!(
            staging
                .ephemeral_fields(&receipt(r"C:\Users\runneradmin\kept.formula.toml"))
                .is_empty()
        );
    }

    #[test]
    fn real_staging_directory_flags_canonical_children_and_is_removed() {
        let dir = std::env::temp_dir().join(format!(
            "sc-compose-staging-unit-{}-{}",
            std::process::id(),
            line!()
        ));
        std::fs::create_dir(&dir).expect("create staging");
        let staging = DirectStaging::new(dir.clone()).expect("staging");
        let canonical: PathBuf = std::fs::canonicalize(&dir).expect("canonical");
        assert!(staging.contains(&dir.join("f.formula.toml")));
        assert!(staging.contains(&canonical.join("f.formula.toml")));
        assert!(!staging.contains(&dir.with_extension("other").join("f.formula.toml")));
        drop(staging);
        assert!(!dir.exists(), "staging must be removed on drop");
    }

    #[test]
    fn unresolvable_staging_directory_is_an_explicit_error() {
        let missing = std::env::temp_dir().join(format!(
            "sc-compose-staging-missing-{}-{}",
            std::process::id(),
            line!()
        ));
        assert!(DirectStaging::new(missing).is_err());
    }
}
