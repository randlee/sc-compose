//! Direct-form Beads execution, including private staging.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::codes;
use crate::error::{cleanup_failed, direct_failure, where_failed};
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
    run_direct_pour_with_cleanup(input, &StdProcessRunner, |path| fs::remove_dir_all(path))
}

#[cfg(test)]
fn run_direct_pour_with_runner(
    input: DirectPourInput,
    runner: &dyn ProcessRunner,
) -> Result<DirectPourOutcome, BeadComposeError> {
    run_direct_pour_with_cleanup(input, runner, |path| fs::remove_dir_all(path))
}

fn run_direct_pour_with_cleanup(
    mut input: DirectPourInput,
    runner: &dyn ProcessRunner,
    remove: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<DirectPourOutcome, BeadComposeError> {
    let (request, staging) = direct_pour_request(&input, runner)
        .map_err(|error| crate::error::with_default_stage(error, crate::BeadStage::Request))?;
    let options = BeadExecutionOptions {
        render_by: input.render_by,
        strict: input.strict,
    };
    let mut execution = crate::ExecuteInput::new(&request, &options, runner);
    execution.root = input.parent.take();
    execution.allow_uncommitted = input.allow_uncommitted;
    execution.host_roots = &input.allowed_roots;
    execution.bd = input.bd_executable.as_deref();
    let outcome = crate::execute(execution).map(|outcome| DirectPourOutcome {
        ephemeral_paths: staging.ephemeral_fields(&outcome.receipt),
        receipt: outcome.receipt,
        diagnostics: outcome.diagnostics,
        refusal: outcome.refusal,
    });
    let path = staging.path.clone();
    finish_direct_cleanup(outcome, &path, || staging.cleanup_with(remove))
}

/// Describe a staging cleanup failure without discarding the primary error.
#[must_use]
pub fn error_cleanup_warning(error: &crate::BeadComposeError) -> Option<crate::BeadDiagnostic> {
    let cleanup = error.detail::<crate::error::Cleanup>()?;
    Some(cleanup_warning(&cleanup.path, &cleanup.cleanup))
}

pub(crate) fn cleanup_warning(path: &Path, error: &std::io::Error) -> crate::BeadDiagnostic {
    let row = sc_composer::codes::warn_beads_staging_cleanup(path.display(), error);
    crate::BeadDiagnostic {
        code: sc_composer::codes::WARN_BEADS_STAGING_CLEANUP
            .wire()
            .to_owned(),
        message: row.message().into_owned(),
        details: Some(
            serde_json::json!({"path": path.to_string_lossy(), "cause": error.to_string()}),
        ),
        recovery: crate::error::error_recovery(&row),
        error: None,
    }
}

fn finish_direct_cleanup(
    result: Result<DirectPourOutcome, BeadComposeError>,
    path: &Path,
    cleanup: impl FnOnce() -> std::io::Result<()>,
) -> Result<DirectPourOutcome, BeadComposeError> {
    match result {
        Ok(mut outcome) => {
            if let Err(error) = cleanup() {
                outcome.ephemeral_paths.clear();
                outcome.diagnostics.push(cleanup_warning(path, &error));
            }
            Ok(outcome)
        }
        Err(error) => Err(with_cleanup_error(error, path, cleanup)),
    }
}

fn with_cleanup_error(
    error: BeadComposeError,
    path: &Path,
    cleanup: impl FnOnce() -> std::io::Result<()>,
) -> BeadComposeError {
    match cleanup() {
        Ok(()) => error,
        Err(cleanup) => cleanup_failed(error, path.to_path_buf(), cleanup),
    }
}

/// Receipt fields a direct pour reports inside its private staging directory.
pub const RENDERED_FORMULA_FIELD: &str = "rendered_formula";
/// Receipt field holding the graph plan path.
pub const PLAN_PATH_FIELD: &str = "graph.plan_path";

/// Private staging directory of a direct pour, removed when the command ends.
struct DirectStaging {
    path: PathBuf,
    rendered_staged: bool,
    armed: bool,
}

impl DirectStaging {
    /// Takes ownership of an already created staging directory; it is removed
    /// on drop even when resolving its canonical spelling fails.
    fn new(path: PathBuf) -> Result<Self, BeadComposeError> {
        fs::canonicalize(&path).map_err(|source| {
            let error = staging_failure(&path, source);
            with_cleanup_error(error, &path, || match fs::remove_dir_all(&path) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                result => result,
            })
        })?;
        Ok(Self {
            path,
            rendered_staged: false,
            armed: true,
        })
    }

    fn cleanup_with(
        mut self,
        remove: impl FnOnce(&Path) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.armed = false;
        remove(&self.path)
    }

    /// Receipt fields whose paths are removed with this staging directory.
    fn ephemeral_fields(&self, receipt: &BeadComposeReceipt) -> Vec<&'static str> {
        if !self.rendered_staged {
            return Vec::new();
        }
        let mut fields = vec![RENDERED_FORMULA_FIELD];
        if receipt
            .graph
            .as_ref()
            .is_some_and(|graph| graph.plan_path.is_some())
        {
            fields.push(PLAN_PATH_FIELD);
        }
        fields
    }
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
    let dir = root.join(crate::snapshot::unique_name(".sc-compose-pour-", ""));
    fs::create_dir(&dir).map_err(|source| staging_failure(&dir, source))?;
    DirectStaging::new(dir)
}

fn direct_variables(input: &DirectPourInput) -> Result<BTreeMap<String, String>, BeadComposeError> {
    let mut variables = std::collections::BTreeMap::new();
    for (key, value) in &input.variables {
        if variables.insert(key.clone(), value.clone()).is_some() {
            return Err(codes::beads_variable_key_duplicate(key));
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
        .ok_or_else(|| source_failure(Path::new(operand), "formula source not found".into()))?;
    let original_source =
        fs::canonicalize(&source).map_err(|error| source_failure(&source, Box::new(error)))?;
    Ok((source, original_source))
}

struct ActiveRegistry<'a> {
    runner: &'a dyn ProcessRunner,
    executable: &'a Path,
    cache: &'a mut RegistryCache,
}

/// A bd-rendered pour writes beside an active registry source; otherwise it stays staged.
fn direct_rendered_formula(
    input: &DirectPourInput,
    root: &Path,
    original_source: &Path,
    registry_file: &str,
    staged_output: PathBuf,
    active_registry: &mut ActiveRegistry<'_>,
) -> Result<PathBuf, BeadComposeError> {
    if !matches!(input.render_by, BeadRenderBy::Bd) {
        return Ok(staged_output);
    }
    let registry = cached_active_formulas(
        root,
        active_registry.executable,
        active_registry.runner,
        active_registry.cache,
    )?;
    if original_source
        .parent()
        .and_then(|parent| fs::canonicalize(parent).ok())
        == fs::canonicalize(&registry).ok()
    {
        Ok(registry.join(registry_file))
    } else {
        Ok(staged_output)
    }
}

fn direct_pour_request(
    input: &DirectPourInput,
    runner: &dyn ProcessRunner,
) -> Result<(BeadComposeRequest, DirectStaging), BeadComposeError> {
    let parent = direct_parent(input.operation, input.parent.as_ref())?;
    let variables = direct_variables(input)?;
    let root = std::path::absolute(&input.working_directory)
        .map_err(|source| staging_failure(&input.working_directory, source))?;
    let executable = input
        .bd_executable
        .as_deref()
        .unwrap_or(Path::new(crate::runner::DEFAULT_BD));
    let operand = input.operand.as_str();
    let mut active_cache = None;
    let (source, original_source) =
        resolve_direct_source(&root, operand, executable, runner, &mut active_cache)?;
    let canonical_root = fs::canonicalize(&root).map_err(|error| staging_failure(&root, error))?;
    let external_snapshot = capture_external_source(&original_source, &canonical_root, operand)?;
    let name = direct_formula_name(&source)?;
    let formula_name = FormulaName::new(&name)?;
    let mut staging = create_direct_staging(&root)?;
    let mut active_registry = ActiveRegistry {
        runner,
        executable,
        cache: &mut active_cache,
    };
    let prepared = prepare_staged_sources(
        input,
        &root,
        &staging.path,
        (&source, &original_source, external_snapshot),
        &name,
        &mut active_registry,
    );
    let (source, rendered_formula) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            let path = staging.path.clone();
            return Err(with_cleanup_error(error, &path, || {
                staging.cleanup_with(|path| fs::remove_dir_all(path))
            }));
        }
    };
    staging.rendered_staged = rendered_formula.starts_with(&staging.path);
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
        expand_relation_rules: false,
        relations: Vec::new(),
    };
    Ok((request, staging))
}

fn prepare_staged_sources(
    input: &DirectPourInput,
    root: &Path,
    dir: &Path,
    sources: (&Path, &Path, Option<SourceSnapshot>),
    name: &str,
    active_registry: &mut ActiveRegistry<'_>,
) -> Result<(PathBuf, PathBuf), BeadComposeError> {
    let (source, original_source, external_snapshot) = sources;
    let source = if let Some((source_root, files)) = external_snapshot {
        write_source_snapshot(dir, &source_root, original_source, files)?
    } else {
        source.to_path_buf()
    };
    let suffix = crate::formula::source_suffix(&source, true)
        .unwrap_or(&crate::formula::FORMULA_SUFFIXES[0]);
    let registry_file = format!("{name}{}", suffix.output);
    let rendered_formula = direct_rendered_formula(
        input,
        root,
        original_source,
        &registry_file,
        dir.join(&registry_file),
        active_registry,
    )?;
    Ok((source, rendered_formula))
}

fn direct_parent(
    operation: BeadOperation,
    root: Option<&BeadId>,
) -> Result<Option<BeadId>, BeadComposeError> {
    let bad = |message: String| codes::beads_direct_request_invalid(message);
    if !matches!(
        operation,
        BeadOperation::Pour
            | BeadOperation::PreviewPour
            | BeadOperation::Repour
            | BeadOperation::PreviewRepour
    ) {
        return Err(bad(
            crate::error::messages::DIRECT_OPERATION_UNSUPPORTED.into()
        ));
    }
    if matches!(
        operation,
        BeadOperation::Repour | BeadOperation::PreviewRepour
    ) && root.is_none()
    {
        return Err(bad(
            crate::error::messages::DIRECT_REPOUR_ROOT_REQUIRED.into()
        ));
    }
    Ok(root.cloned())
}

type SourceSnapshot = (PathBuf, std::collections::BTreeMap<PathBuf, String>);

fn snapshot_failure(
    path: &Path,
    error: impl Into<Box<dyn std::error::Error + Send + Sync>>,
) -> BeadComposeError {
    direct_failure(
        codes::beads_direct_snapshot_failed(path.display()),
        path,
        error.into(),
    )
}

fn staging_failure(path: &Path, error: std::io::Error) -> BeadComposeError {
    direct_failure(
        codes::beads_direct_staging_failed(path.display()),
        path,
        Box::new(error),
    )
}

fn source_failure(
    path: &Path,
    error: Box<dyn std::error::Error + Send + Sync>,
) -> BeadComposeError {
    direct_failure(
        codes::beads_direct_source_failed(path.display()),
        path,
        error,
    )
}

fn capture_external_source(
    source: &Path,
    workspace: &Path,
    operand: &str,
) -> Result<Option<SourceSnapshot>, BeadComposeError> {
    if source.starts_with(workspace) || operand.contains(['/', '\\']) {
        return Ok(None);
    }
    let root = source
        .parent()
        .ok_or_else(|| snapshot_failure(source, String::from("formula source has no parent")))?
        .to_path_buf();
    let confined = sc_composer::ConfiningRoot::new(&root)?;
    let expanded =
        sc_composer::expand_includes(source, &confined, &sc_composer::ComposePolicy::default())
            .map_err(|error| snapshot_failure(source, error))?;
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
        .ok_or_else(|| codes::beads_formula_extension_unsupported(source.display()))
}

fn write_source_snapshot(
    dir: &Path,
    source_root: &Path,
    source: &Path,
    files: std::collections::BTreeMap<PathBuf, String>,
) -> Result<PathBuf, BeadComposeError> {
    let snapshot_root = dir.join("source");
    for (path, contents) in files {
        let relative = path
            .strip_prefix(source_root)
            .map_err(|error| snapshot_failure(&path, error))?;
        let destination = snapshot_root.join(relative);
        let parent = destination.parent().ok_or_else(|| {
            snapshot_failure(&destination, String::from("formula snapshot has no parent"))
        })?;
        fs::create_dir_all(parent)
            .and_then(|()| fs::write(&destination, contents))
            .map_err(|error| snapshot_failure(&destination, error))?;
    }
    let relative = source
        .strip_prefix(source_root)
        .map_err(|error| snapshot_failure(source, error))?;
    Ok(snapshot_root.join(relative))
}

type RegistryCache = Option<PathBuf>;

fn cached_active_formulas(
    root: &Path,
    executable: &Path,
    runner: &dyn ProcessRunner,
    cache: &mut RegistryCache,
) -> Result<PathBuf, BeadComposeError> {
    if let Some(active) = cache {
        return Ok(active.clone());
    }
    let active = active_formulas_with_runner(root, executable, runner)?;
    *cache = Some(active.clone());
    Ok(active)
}

fn active_formulas_with_runner(
    root: &Path,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> Result<PathBuf, BeadComposeError> {
    let output = runner
        .run(&crate::pour::registry_where_spec(executable, root))
        .map_err(|source| {
            crate::runner::classify_process_error(
                source,
                crate::BeadStage::ResolveActiveRegistry,
                executable,
                None,
            )
        })?;
    if output.exit_status != Some(0) {
        return Err(where_failed(Some(
            crate::error::short_cause(output.diagnostic()).into(),
        )));
    }
    let path = crate::pour::parse_active_beads_dir(&output.stdout)
        .ok_or_else(|| where_failed(Some("bd where returned no usable registry path".into())))?;
    Ok(path.join("formulas"))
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
    let active = cached_active_formulas(root, executable, runner, active_cache)?;
    let mut directories = vec![active];
    directories.push(root.join(".beads/formulas"));
    if let Some(home) = std::env::home_dir() {
        directories.push(home.join(".beads/formulas"));
    }
    if let Some(shared) = std::env::var_os("GT_ROOT") {
        directories.push(PathBuf::from(shared).join(".beads/formulas"));
    }
    let native = native_formula_source_with_runner(root, operand, executable, runner)?;
    let mut components = Path::new(operand).components();
    let single_component =
        matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none();
    for directory in directories {
        if single_component {
            for suffix in &crate::formula::FORMULA_SUFFIXES {
                let path = directory.join(format!("{operand}{}", suffix.template));
                if path.is_file() {
                    return Ok(Some(path));
                }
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
    if let Some(native) = native {
        return Ok(Some(native));
    }
    crate::FormulaName::new(operand.to_owned())?;
    Ok(None)
}

fn native_formula_source_with_runner(
    root: &Path,
    operand: &str,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> Result<Option<PathBuf>, BeadComposeError> {
    let fail = |source: Box<dyn std::error::Error + Send + Sync>| {
        source_failure(Path::new(operand), source)
    };
    let output = runner
        .run(&CommandSpec {
            executable: executable.to_path_buf(),
            args: vec!["formula".into(), "list".into(), "--json".into()],
            working_directory: root.to_path_buf(),
        })
        .map_err(|source| fail(Box::new(source)))?;
    if output.exit_status != Some(0) {
        return Err(fail(crate::error::short_cause(output.diagnostic()).into()));
    }
    let values: serde_json::Value =
        serde_json::from_str(&output.stdout).map_err(|source| fail(Box::new(source)))?;
    if values.is_null() {
        return Ok(None);
    }
    let entries = values
        .as_array()
        .ok_or_else(|| fail(String::from("bd formula list returned a non-array").into()))?;
    Ok(entries
        .iter()
        .find(|entry| entry.get("name").and_then(serde_json::Value::as_str) == Some(operand))
        .and_then(|entry| entry.get("source").and_then(serde_json::Value::as_str))
        .map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::{DirectStaging, PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD};
    use crate::BeadComposeReceipt;
    use serde_json::json;
    use std::path::{Path, PathBuf};

    struct RegistryRunner {
        registry_root: PathBuf,
        formulas: String,
        calls: std::sync::Mutex<Vec<crate::CommandSpec>>,
    }

    impl RegistryRunner {
        fn new(registry_root: PathBuf, formulas: String) -> Self {
            Self {
                registry_root,
                formulas,
                calls: std::sync::Mutex::new(Vec::new()),
            }
        }
    }

    impl crate::ProcessRunner for RegistryRunner {
        fn run(&self, spec: &crate::CommandSpec) -> std::io::Result<crate::ProcessOutput> {
            self.calls.lock().unwrap().push(spec.clone());
            let stdout = if spec.args == ["where", "--json"] {
                json!({"path": self.registry_root}).to_string()
            } else if spec.args == ["formula", "list", "--json"] {
                self.formulas.clone()
            } else {
                panic!("unexpected registry command: {:?}", spec.args);
            };
            Ok(crate::ProcessOutput {
                exit_status: Some(0),
                stdout,
                stderr: String::new(),
                elapsed: std::time::Duration::ZERO,
            })
        }
    }

    #[test]
    fn operand_that_is_not_a_file_registry_name_or_formula_name_is_refused() {
        let workspace = tempfile::tempdir().unwrap();
        let runner = RegistryRunner::new(workspace.path().join("registry"), "[]".into());
        for operand in ["..", "-x", "a/b", r"sub\formula"] {
            let error = super::resolve_direct_formula(
                workspace.path(),
                operand,
                Path::new("bd"),
                &runner,
                &mut None,
            )
            .unwrap_err();
            assert_eq!(
                crate::error_code(&error),
                "BEADS_GRAPH_ID_INVALID",
                "{operand}"
            );
        }
        let calls = runner.calls.lock().unwrap();
        let (pairs, remainder) = calls.as_chunks::<2>();
        assert_eq!(pairs.len(), 4);
        assert!(remainder.is_empty());
        for pair in pairs {
            assert_eq!(pair[0].args, ["where", "--json"]);
            assert_eq!(pair[1].args, ["formula", "list", "--json"]);
        }
    }

    #[test]
    fn valid_name_missing_from_registry_is_source_not_found() {
        use crate::{BeadOperation, BeadRenderBy};
        use std::error::Error;

        let workspace = tempfile::tempdir().unwrap();
        let runner = RegistryRunner::new(workspace.path().join("registry"), "[]".into());
        let input = super::DirectPourInput {
            operand: "missing".into(),
            working_directory: workspace.path().to_path_buf(),
            variables: Vec::new(),
            operation: BeadOperation::Pour,
            parent: None,
            render_by: BeadRenderBy::ScCompose,
            strict: false,
            allow_uncommitted: false,
            bd_executable: Some("controlled-bd".into()),
            allowed_roots: Vec::new(),
        };
        let error = super::run_direct_pour_with_runner(input, &runner).unwrap_err();
        assert_eq!(crate::error_code(&error), "BEADS_DIRECT_SOURCE_FAILED");
        assert!(
            error
                .source()
                .unwrap()
                .to_string()
                .contains("formula source not found")
        );
    }

    #[test]
    fn legacy_registry_name_outside_the_grammar_still_resolves() {
        let workspace = tempfile::tempdir().unwrap();
        let formulas_dir = workspace.path().join("registry/formulas");
        std::fs::create_dir_all(&formulas_dir).unwrap();
        let source = formulas_dir.join("legacy name.formula.toml.j2");
        std::fs::write(&source, "controlled source").unwrap();
        let formulas = json!([{"name": "legacy name", "source": source}]).to_string();
        let runner = RegistryRunner::new(workspace.path().join("registry"), formulas);

        let resolved = super::resolve_direct_formula(
            workspace.path(),
            "legacy name",
            Path::new("bd"),
            &runner,
            &mut None,
        )
        .unwrap();
        assert_eq!(resolved, Some(source));
    }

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
        assert_eq!(crate::error_code(&error), "BEADS_BD_UNAVAILABLE");
        assert_eq!(
            crate::cleanup_warning(&error).unwrap().code,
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
        let error = crate::error::cleanup_failed(
            crate::codes::beads_bd_unavailable("bd"),
            path.clone(),
            std::io::Error::other("controlled"),
        );
        assert_eq!(
            crate::cleanup_warning(&error).unwrap().details.unwrap()["path"],
            path.to_string_lossy().as_ref()
        );
        assert_eq!(
            crate::cleanup_warning(&error).unwrap().code,
            "WARN_BEADS_STAGING_CLEANUP"
        );
    }

    #[test]
    fn cleanup_failure_on_error_preserves_primary_error_and_warning() {
        let original = crate::codes::beads_bd_unavailable("missing-bd");
        let primary_code = original.code();
        let error = super::finish_direct_cleanup(Err(original), Path::new("/staging"), || {
            Err(std::io::Error::other("controlled cleanup failure"))
        })
        .unwrap_err();
        assert_eq!(error.code(), primary_code);
        assert_eq!(crate::error_code(&error), "BEADS_BD_UNAVAILABLE");
        assert_eq!(error.class(), crate::codes::EXECUTION);
        // The wrapper is now the primary error itself, so the primary is its
        // message rather than its `source()`.
        assert!(error.to_string().contains("missing-bd"));
        let warning = crate::cleanup_warning(&error).unwrap();
        assert_eq!(warning.code, "WARN_BEADS_STAGING_CLEANUP");
        assert!(warning.message.contains("controlled cleanup failure"));
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap()["code"],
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
        assert_eq!(crate::error_code(&error), "BEADS_BD_UNAVAILABLE");
    }

    fn assert_discovery_snapshot_failure(fail_where: bool) {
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
            crate::error_code(&error),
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
            assert_eq!(crate::error_code(&error), "BEADS_DIRECT_SOURCE_FAILED");
        }
    }

    #[test]
    fn where_failure_preserves_cause() {
        assert_discovery_snapshot_failure(true);
    }

    #[test]
    fn formula_list_failure_preserves_cause() {
        assert_discovery_snapshot_failure(false);
    }

    #[test]
    fn formula_discovery_failures_keep_a_bounded_first_line_diagnostic() {
        use crate::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{error::Error, io, time::Duration};

        struct DiagnosticOutput;
        impl ProcessRunner for DiagnosticOutput {
            fn run(&self, spec: &CommandSpec) -> io::Result<ProcessOutput> {
                let where_query = spec.args.first().is_some_and(|arg| arg == "where");
                Ok(ProcessOutput {
                    exit_status: Some(7),
                    stdout: if where_query {
                        "stdout fallback\nignored second line".into()
                    } else {
                        String::new()
                    },
                    stderr: if where_query {
                        String::new()
                    } else {
                        format!("first diagnostic {}\nignored second line", "x".repeat(300))
                    },
                    elapsed: Duration::ZERO,
                })
            }
        }

        let root = tempfile::tempdir().unwrap();
        let runner = DiagnosticOutput;
        let where_error =
            super::active_formulas_with_runner(root.path(), Path::new("bd"), &runner).unwrap_err();
        assert_eq!(where_error.source().unwrap().to_string(), "stdout fallback");

        let formula_error =
            super::native_formula_source_with_runner(root.path(), "demo", Path::new("bd"), &runner)
                .unwrap_err();
        let cause = formula_error.source().unwrap().to_string();
        assert!(cause.starts_with("first diagnostic "));
        assert_eq!(cause.len(), 256);
    }

    #[test]
    fn direct_execution_returns_ephemeral_receipt_after_controlled_cook_snapshot_failure() {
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
                PathBuf::from("/registry/formulas")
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
            PathBuf::from("/registry/formulas")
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
            assert_eq!(crate::error_code(&error), code);
            assert!(error.source().is_some());
            let json = serde_json::from_str::<serde_json::Value>(&error.to_json()).unwrap();
            assert!(json["details"]["path"].as_str().is_some());
            assert!(json["details"]["cause"].as_str().is_some());
            assert!(
                json["hints"]
                    .as_array()
                    .unwrap()
                    .last()
                    .unwrap()
                    .as_str()
                    .is_some()
            );
        }
    }

    #[test]
    fn hosted_windows_receipt_flags_both_ephemeral_fields() {
        let staging = DirectStaging {
            path: PathBuf::new(),
            rendered_staged: true,
            armed: false,
        };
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
            staging.ephemeral_fields(&receipt(r"C:\Users\runneradmin\plan.formula.toml")),
            [RENDERED_FORMULA_FIELD, PLAN_PATH_FIELD]
        );
        let unstaged = DirectStaging {
            path: PathBuf::new(),
            rendered_staged: false,
            armed: false,
        };
        assert!(
            unstaged
                .ephemeral_fields(&receipt(r"C:\Users\runneradmin\kept.formula.toml"))
                .is_empty()
        );
        let mut without_graph = receipt(r"C:\Users\runneradmin\plan.formula.toml");
        without_graph.graph = None;
        assert_eq!(
            staging.ephemeral_fields(&without_graph),
            [RENDERED_FORMULA_FIELD]
        );
    }

    #[test]
    fn real_staging_directory_is_removed() {
        let parent = tempfile::tempdir().unwrap();
        let dir = parent.path().join("stage");
        std::fs::create_dir(&dir).unwrap();
        let staging = DirectStaging::new(dir.clone()).unwrap();
        drop(staging);
        assert!(!dir.exists(), "staging must be removed on drop");
    }

    #[test]
    fn unresolvable_staging_directory_is_an_explicit_error() {
        let parent = tempfile::tempdir().unwrap();
        let missing = parent.path().join("missing");
        assert!(DirectStaging::new(missing).is_err());
    }
}
