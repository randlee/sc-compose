//! Thin command-line presentation for the versioned Beads request protocol.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sc_composer_beads::error::{escape_human_text, shell_quote};
use sc_composer_beads::{
    BEADS_SCHEMA_V1, BeadComposeError, BeadComposeReceipt, BeadComposeRequest, BeadDiagnostic,
    BeadEdgeAction, BeadErrorClass, BeadExecution, BeadExecutionOptions, BeadId, BeadOperation,
    BeadOutcome, BeadRenderBy, BeadStageOutcome, CommandSpec, FormulaName, PourAuthorization,
    ProcessRunner, RefusedBeadComposeReceipt, RequestParseOutcome, StdProcessRunner, execute,
    parse_request_for_operation, revision_options_for_request,
};

use crate::CommandError;
use crate::cli::{BeadArgs, BeadRenderByArg, BeadRequestArgs, BeadSubcommand, ParsedBeadRoot};
use crate::exit_codes;
use crate::print_json;

/// Run one Beads request selected by the CLI subcommand.
pub(crate) fn run_bead(
    json: bool,
    args: &BeadArgs,
    settings: &sc_compose_config::Settings,
) -> Result<i32, CommandError> {
    let (args, operation, root, allow_uncommitted) = revision_arguments(args);
    let root = match root.map(ParsedBeadRoot::get).transpose() {
        Ok(root) => root,
        Err(error) => return print_bead_error(&error, operation, json),
    };
    let options = BeadExecutionOptions {
        render_by: match args.render_by {
            BeadRenderByArg::ScCompose => BeadRenderBy::ScCompose,
            BeadRenderByArg::Bd => BeadRenderBy::Bd,
        },
        strict: args.strict,
    };
    let (mut request, staging) = match request_from_args(args, operation, root, json, settings) {
        Ok(prepared) => prepared,
        Err(response) => return response,
    };
    let env = crate::config::environment()?;
    let request_settings = (request.working_directory != env.current_dir)
        .then(|| sc_compose_config::load(&request.working_directory, &env));
    for warning in request_settings.iter().flat_map(|s| &s.warnings) {
        if !settings.warnings.contains(warning) {
            eprintln!("warning: {warning}");
        }
    }
    let settings = request_settings.as_ref().unwrap_or(settings);
    request.allowed_roots.extend(settings.roots.paths());
    if request.bd_executable.is_none() {
        request.bd_executable.clone_from(&settings.bd_executable);
    }
    let revision = revision_options_for_request(&mut request, root.cloned(), allow_uncommitted);
    let mut diagnostics = Vec::new();
    let mut refusal_diagnostic = None;
    let result = execute(
        &request,
        BeadExecution {
            options,
            revision,
            diagnostics: Some(&mut |error| {
                refusal_diagnostic = BeadDiagnostic::refused(error);
                if !json {
                    diagnostics.push(serde_json::to_value(error));
                }
            }),
            ..BeadExecution::default()
        },
    );
    // The staged files are removed before the receipt is printed, so any
    // receipt path inside the staging directory is flagged as ephemeral.
    let ephemeral = match (&result, &staging) {
        (Ok(receipt), Some(staging)) => staging.ephemeral_fields(receipt),
        _ => Vec::new(),
    };
    drop(staging);
    match result {
        Ok(receipt) => {
            if let Some(error) = refusal_diagnostic {
                return print_refused_receipt(
                    &RefusedBeadComposeReceipt { receipt, error },
                    json,
                    &ephemeral,
                );
            }
            let diagnostics = diagnostics
                .into_iter()
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| CommandError::usage(error.into()))?;
            print_receipt(&receipt, json, &diagnostics, &ephemeral)
        }
        Err(error @ BeadComposeError::TemplateOutsideWorkingDirectory { .. }) => {
            let roots = effective_roots(&request.working_directory, &request.allowed_roots);
            let exit_code = bead_error_exit_code(&error);
            print_bead_error_with_roots(&error, operation, json, exit_code, &roots)
        }
        Err(error) => print_bead_error(&error, operation, json),
    }
}

fn effective_roots(working_directory: &Path, allowed_roots: &[PathBuf]) -> String {
    let mut description = String::from("\nEffective roots:");
    for root in std::iter::once(working_directory).chain(allowed_roots.iter().map(PathBuf::as_path))
    {
        if let Ok(root) = sc_composer::ConfiningRoot::new(root) {
            description.push_str("\n  ");
            description.push_str(&root.into_inner().display().to_string());
        }
    }
    description
}

fn revision_arguments(
    args: &BeadArgs,
) -> (
    &BeadRequestArgs,
    BeadOperation,
    Option<&ParsedBeadRoot>,
    bool,
) {
    match &args.command {
        BeadSubcommand::Render(args) => (args, BeadOperation::Render, None, false),
        BeadSubcommand::Validate(args) => (args, BeadOperation::Validate, None, false),
        BeadSubcommand::PreviewAttach(args) => (args, BeadOperation::PreviewAttach, None, false),
        BeadSubcommand::Attach(args) => (args, BeadOperation::Attach, None, false),
        BeadSubcommand::PreviewPour(args) => (
            &args.request,
            BeadOperation::PreviewPour,
            args.root.as_ref(),
            false,
        ),
        BeadSubcommand::Pour(args) => (
            &args.request,
            if args.dry_run {
                BeadOperation::PreviewPour
            } else {
                BeadOperation::Pour
            },
            args.root.as_ref(),
            false,
        ),
        BeadSubcommand::Repour(args) => (
            &args.request,
            if args.dry_run {
                BeadOperation::PreviewRepour
            } else {
                BeadOperation::Repour
            },
            args.root.as_ref(),
            args.allow_uncommitted,
        ),
    }
}

fn request_from_args(
    args: &BeadRequestArgs,
    operation: BeadOperation,
    root: Option<&BeadId>,
    json: bool,
    settings: &sc_compose_config::Settings,
) -> Result<(BeadComposeRequest, Option<DirectStaging>), Result<i32, CommandError>> {
    let mut staging = None;
    let mut request = if let Some(request_path) = &args.request {
        let input = match fs::read_to_string(request_path) {
            Ok(input) => input,
            Err(error) => {
                let error = BeadComposeError::RequestReadFailed {
                    path: request_path.clone(),
                    source: error,
                };
                return Err(print_bead_error(&error, operation, json));
            }
        };
        match parse_request_for_operation(&input, operation) {
            Ok(RequestParseOutcome::Ready(request)) => request,
            Ok(RequestParseOutcome::Refused(mut receipt)) => {
                receipt.receipt.operation = operation;
                return Err(print_refused_receipt(&receipt, json, &[]));
            }
            // An identifier error that survives parsing is outside the attach
            // family (attach identifiers become refused receipts): ADR-0023 calls
            // it a request error, exit 3, keeping the native typed error.
            Err(error @ BeadComposeError::GraphIdInvalid { .. }) => {
                return Err(print_bead_error_with_exit(
                    &error,
                    operation,
                    json,
                    exit_codes::USAGE_FAIL,
                ));
            }
            Err(error) => return Err(print_bead_error(&error, operation, json)),
        }
    } else {
        match direct_pour_request(args, operation, root, settings) {
            Ok((request, dir)) => {
                staging = Some(dir);
                request
            }
            Err(error) => return Err(print_direct_error(&error, operation, json)),
        }
    };
    request.operation = operation;
    Ok((request, staging))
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
}

impl DirectStaging {
    /// Takes ownership of an already created staging directory; it is removed
    /// on drop even when resolving its canonical spelling fails.
    fn new(path: PathBuf) -> std::io::Result<Self> {
        let mut staging = Self {
            path,
            spellings: Vec::new(),
        };
        let canonical = fs::canonicalize(&staging.path)?;
        staging.spellings = [staging.path.as_path(), canonical.as_path()]
            .into_iter()
            .map(|spelling| without_verbatim_prefix(&spelling.to_string_lossy()).into_owned())
            .collect();
        Ok(staging)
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

/// The spelling the engine's public path display gives a canonical Windows
/// path: `\\?\C:\x` becomes `C:\x` and `\\?\UNC\server\share\x` becomes
/// `\\server\share\x`; every other spelling is unchanged.
fn without_verbatim_prefix(text: &str) -> std::borrow::Cow<'_, str> {
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return std::borrow::Cow::Owned(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest)
            if rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && rest.as_bytes().get(1) == Some(&b':') =>
        {
            std::borrow::Cow::Borrowed(rest)
        }
        _ => std::borrow::Cow::Borrowed(text),
    }
}

impl Drop for DirectStaging {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.path) {
            eprintln!(
                "warning: could not remove staging directory {}: {error}",
                self.path.display()
            );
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
    DirectStaging::new(dir.clone()).map_err(|source| BeadComposeError::DirectStagingFailed {
        path: dir,
        source: Box::new(source),
    })
}

fn direct_variables(
    args: &BeadRequestArgs,
) -> Result<std::collections::BTreeMap<String, String>, BeadComposeError> {
    let mut variables = std::collections::BTreeMap::new();
    for (key, value) in &args.vars {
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
) -> anyhow::Result<(PathBuf, PathBuf)> {
    let source = resolve_direct_formula(root, operand, executable)?.ok_or_else(|| {
        BeadComposeError::DirectSourceFailed {
            path: PathBuf::from(operand),
            source: Box::new(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "formula source not found",
            )),
        }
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
    args: &BeadRequestArgs,
    root: &Path,
    original_source: &Path,
    registry_file: &str,
    staged_output: PathBuf,
    executable: &Path,
) -> PathBuf {
    if !matches!(args.render_by, BeadRenderByArg::Bd) {
        return staged_output;
    }
    active_formulas_with_runner(root, executable, &StdProcessRunner)
        .ok()
        .flatten()
        .filter(|registry| {
            original_source
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok())
                == fs::canonicalize(registry).ok()
        })
        .map_or(staged_output, |registry| registry.join(registry_file))
}

fn direct_pour_request(
    args: &BeadRequestArgs,
    operation: BeadOperation,
    root: Option<&BeadId>,
    settings: &sc_compose_config::Settings,
) -> anyhow::Result<(BeadComposeRequest, DirectStaging)> {
    let bad = |message: String| BeadComposeError::DirectRequestInvalid { message };
    let parent = direct_parent(operation, root)?;
    let variables = direct_variables(args)?;
    let root = std::env::current_dir().map_err(|source| BeadComposeError::DirectStagingFailed {
        path: PathBuf::from("."),
        source: Box::new(source),
    })?;
    let operand = args
        .formula
        .as_deref()
        .ok_or_else(|| bad("formula is required".into()))?;
    let executable = settings.bd_executable.as_deref().unwrap_or(Path::new("bd"));
    let (mut source, original_source) = resolve_direct_source(&root, operand, executable)?;
    let canonical_root =
        fs::canonicalize(&root).map_err(|error| BeadComposeError::DirectStagingFailed {
            path: root.clone(),
            source: Box::new(error),
        })?;
    let policy =
        crate::config::confined_policy(sc_composer::ComposePolicy::default(), &settings.roots);
    let external_snapshot =
        capture_external_source(&original_source, &canonical_root, operand, &policy)?;
    let name = direct_formula_name(&source)?;
    let formula_name = FormulaName::new(&name)?;
    let staging = create_direct_staging(&root)?;
    let dir = staging.path.clone();
    if let Some((source_root, files)) = external_snapshot {
        source = write_source_snapshot(&dir, &source_root, &original_source, files)?;
    }
    let extension = if source.to_string_lossy().ends_with(".formula.json.j2")
        || source.to_string_lossy().ends_with(".formula.json")
    {
        "json"
    } else {
        "toml"
    };
    let registry_file = format!("{name}.formula.{extension}");
    let rendered_formula = direct_rendered_formula(
        args,
        &root,
        &original_source,
        &registry_file,
        dir.join(&registry_file),
        executable,
    );
    let request = BeadComposeRequest {
        schema: BEADS_SCHEMA_V1.into(),
        operation,
        working_directory: root,
        allowed_roots: Vec::new(),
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
    Ok((request, staging))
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
    policy: &sc_composer::ComposePolicy,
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
    let expanded = sc_composer::expand_includes(source, &confined, policy)
        .map_err(|error| failure(source, Box::new(error)))?;
    // Staged snapshots must remain self-contained beneath their source root.
    if let Some(path) = expanded
        .source_texts
        .keys()
        .find(|path| !path.starts_with(&root))
    {
        return Err(failure(
            path,
            Box::new(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                format!(
                    "snapshot include {} is outside source root {}",
                    path.display(),
                    root.display()
                ),
            )),
        ));
    }
    Ok(Some((root, expanded.source_texts)))
}

fn direct_formula_name(source: &Path) -> Result<String, BeadComposeError> {
    source
        .file_name()
        .and_then(|value| value.to_str())
        .and_then(|value| {
            value
                .strip_suffix(".formula.toml.j2")
                .or_else(|| value.strip_suffix(".formula.json.j2"))
                .or_else(|| value.strip_suffix(".formula.toml"))
                .or_else(|| value.strip_suffix(".formula.json"))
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

#[derive(serde::Deserialize)]
struct WhereOutput {
    path: PathBuf,
}

#[derive(serde::Deserialize)]
struct FormulaListEntry {
    name: Option<String>,
    source: Option<PathBuf>,
}

fn active_formulas_with_runner(
    root: &Path,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> anyhow::Result<Option<PathBuf>> {
    let output = runner
        .run(&CommandSpec {
            executable: executable.to_path_buf(),
            args: vec!["where".into(), "--json".into()],
            working_directory: root.to_path_buf(),
        })
        .map_err(|source| {
            anyhow::Error::new(BeadComposeError::BdUnavailable {
                executable: executable.to_path_buf(),
            })
            .context(source)
        })?;
    if output.exit_status != Some(0) {
        return Err(
            anyhow::Error::new(BeadComposeError::ActiveRegistryResolutionFailed {
                exit_status: output.exit_status,
            })
            .context(std::io::Error::other(output.stderr)),
        );
    }
    let value: WhereOutput = serde_json::from_str(&output.stdout)
        .map_err(|source| direct_discovery_error("bd where", source))?;
    Ok(Some(value.path.join("formulas")))
}

fn direct_discovery_error(
    path: &str,
    source: impl std::error::Error + Send + Sync + 'static,
) -> BeadComposeError {
    BeadComposeError::DirectSourceFailed {
        path: PathBuf::from(path),
        source: Box::new(source),
    }
}

fn resolve_direct_formula(
    root: &Path,
    operand: &str,
    executable: &Path,
) -> anyhow::Result<Option<PathBuf>> {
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
    let active = active_formulas_with_runner(root, executable, &StdProcessRunner);
    let mut directories = Vec::new();
    if let Ok(Some(active)) = &active {
        directories.push(active.clone());
    }
    directories.push(root.join(".beads/formulas"));
    if let Some(home) = std::env::home_dir() {
        directories.push(home.join(".beads/formulas"));
    }
    if let Some(shared) = std::env::var_os("GT_ROOT") {
        directories.push(PathBuf::from(shared).join(".beads/formulas"));
    }
    let native = native_formula_source_with_runner(root, operand, executable, &StdProcessRunner);
    for directory in directories {
        for suffix in ["formula.toml.j2", "formula.json.j2"] {
            let path = directory.join(format!("{operand}.{suffix}"));
            if path.is_file() {
                return Ok(Some(path));
            }
        }
        if let Ok(Some(path)) = &native
            && path
                .parent()
                .and_then(|parent| fs::canonicalize(parent).ok())
                == fs::canonicalize(&directory).ok()
        {
            return Ok(Some(path.clone()));
        }
    }
    if matches!(native, Ok(Some(_))) {
        return native;
    }
    active?;
    native
}

fn native_formula_source_with_runner(
    root: &Path,
    operand: &str,
    executable: &Path,
    runner: &dyn ProcessRunner,
) -> anyhow::Result<Option<PathBuf>> {
    let output = runner
        .run(&CommandSpec {
            executable: executable.to_path_buf(),
            args: vec!["formula".into(), "list".into(), "--json".into()],
            working_directory: root.to_path_buf(),
        })
        .map_err(|source| {
            anyhow::Error::new(BeadComposeError::BdUnavailable {
                executable: executable.to_path_buf(),
            })
            .context(source)
        })?;
    if output.exit_status != Some(0) {
        return Err(direct_discovery_error(
            "bd formula list",
            std::io::Error::other(format!("exit {:?}: {}", output.exit_status, output.stderr)),
        )
        .into());
    }
    let entries: Vec<FormulaListEntry> = serde_json::from_str(&output.stdout)
        .map_err(|source| direct_discovery_error("bd formula list", source))?;
    Ok(entries
        .into_iter()
        .find(|entry| entry.name.as_deref() == Some(operand))
        .and_then(|entry| entry.source))
}

fn print_refused_receipt(
    receipt: &RefusedBeadComposeReceipt,
    json: bool,
    ephemeral: &[&str],
) -> Result<i32, CommandError> {
    if json {
        print_json(with_ephemeral_paths(receipt, ephemeral)?, Vec::new())
            .map_err(CommandError::usage)?;
    } else {
        let diagnostic = serde_json::to_value(&receipt.error)
            .map_err(|error| CommandError::usage(error.into()))?;
        print_human_receipt(&receipt.receipt, &[diagnostic], ephemeral);
    }
    Ok(exit_codes::VALIDATION_OR_RENDER_FAIL)
}

/// The JSON receipt plus an additive `ephemeral_paths` list naming the
/// receipt fields whose files were removed when the command ended. The field
/// is absent when every reported path is kept.
fn with_ephemeral_paths(
    receipt: &impl serde::Serialize,
    ephemeral: &[&str],
) -> Result<serde_json::Value, CommandError> {
    let mut value =
        serde_json::to_value(receipt).map_err(|error| CommandError::usage(error.into()))?;
    if !ephemeral.is_empty()
        && let Some(fields) = value.as_object_mut()
    {
        fields.insert("ephemeral_paths".into(), serde_json::json!(ephemeral));
    }
    Ok(value)
}

/// Human label for a receipt path, flagged when the command removed it.
fn human_path(path: &Path, field: &str, ephemeral: &[&str]) -> String {
    let text = escape_human_text(&path.display().to_string());
    if ephemeral.contains(&field) {
        format!("{text} (ephemeral: removed when this command exited)")
    } else {
        text
    }
}

fn print_receipt(
    receipt: &BeadComposeReceipt,
    json: bool,
    diagnostics: &[serde_json::Value],
    ephemeral: &[&str],
) -> Result<i32, CommandError> {
    let exit_code = match &receipt.outcome {
        BeadOutcome::Succeeded => exit_codes::SUCCESS,
        _ => exit_codes::VALIDATION_OR_RENDER_FAIL,
    };
    if json {
        print_json(with_ephemeral_paths(receipt, ephemeral)?, Vec::new())
            .map_err(CommandError::usage)?;
    } else {
        print_human_receipt(receipt, diagnostics, ephemeral);
    }
    Ok(exit_code)
}

fn print_direct_error(
    error: &anyhow::Error,
    operation: BeadOperation,
    json: bool,
) -> Result<i32, CommandError> {
    let Some(typed) = error.downcast_ref::<BeadComposeError>() else {
        return Err(CommandError::usage(anyhow::anyhow!(error.to_string())));
    };
    let cause = if json {
        String::new()
    } else {
        error
            .downcast_ref::<std::io::Error>()
            .map_or_else(String::new, |source| format!("\nCause: {source}"))
    };
    print_bead_error_with_roots(typed, operation, json, bead_error_exit_code(typed), &cause)
}

fn print_bead_error(
    error: &BeadComposeError,
    operation: BeadOperation,
    json: bool,
) -> Result<i32, CommandError> {
    let exit_code = bead_error_exit_code(error);
    print_bead_error_with_exit(error, operation, json, exit_code)
}

fn bead_error_exit_code(error: &BeadComposeError) -> i32 {
    match error.class() {
        BeadErrorClass::Request => exit_codes::USAGE_FAIL,
        // An execution failure, or a class added by a newer library.
        _ => exit_codes::VALIDATION_OR_RENDER_FAIL,
    }
}

fn print_bead_error_with_exit(
    error: &BeadComposeError,
    operation: BeadOperation,
    json: bool,
    exit_code: i32,
) -> Result<i32, CommandError> {
    print_bead_error_with_roots(error, operation, json, exit_code, "")
}

fn print_bead_error_with_roots(
    error: &BeadComposeError,
    operation: BeadOperation,
    json: bool,
    exit_code: i32,
    roots: &str,
) -> Result<i32, CommandError> {
    if json {
        let mut envelope =
            serde_json::to_value(error).map_err(|error| CommandError::usage(error.into()))?;
        if !roots.is_empty()
            && let Some(message) = envelope["message"].as_str()
        {
            envelope["message"] = format!("{message}{roots}").into();
        }
        print_json(
            serde_json::json!({
                "schema": BEADS_SCHEMA_V1,
                "operation": operation,
                "error": envelope,
            }),
            Vec::new(),
        )
        .map_err(CommandError::usage)?;
    } else {
        eprintln!(
            "{}{}",
            human_bead_error(error).map_err(|error| CommandError::usage(error.into()))?,
            escape_human_text(roots)
        );
    }
    Ok(exit_code)
}

/// Present the library's canonical error envelope without duplicating its recovery rules.
fn human_bead_error(error: &BeadComposeError) -> Result<String, serde_json::Error> {
    let envelope = serde_json::to_value(error)?;
    let mut output = format!(
        "{}: {}",
        error.code(),
        escape_human_text(&error.to_string())
    );
    output.push_str(&human_error_fields(&envelope));
    Ok(output)
}

fn human_error_fields(envelope: &serde_json::Value) -> String {
    let mut output = String::new();
    if let Some(fields) = envelope.as_object() {
        for (name, value) in fields {
            if matches!(name.as_str(), "code" | "message") || value.is_null() {
                continue;
            }
            output.push('\n');
            output.push_str(name);
            output.push_str(": ");
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            output.push_str(&escape_human_text(&text));
        }
    }
    output
}

fn print_human_receipt(
    receipt: &BeadComposeReceipt,
    diagnostics: &[serde_json::Value],
    ephemeral: &[&str],
) {
    println!(
        "rendered_formula: {}",
        human_path(&receipt.rendered_formula, RENDERED_FORMULA_FIELD, ephemeral)
    );
    if let Some(mode) = receipt.pour_mode {
        println!("pour_mode: {}", mode.as_str());
    }
    println!("outcome: {}", receipt.outcome.as_str());
    for stage in &receipt.stages {
        let state = if let BeadStageOutcome::Failed { code } = &stage.outcome {
            format!("{} ({code})", stage.outcome.as_str())
        } else {
            stage.outcome.as_str().to_owned()
        };
        if !matches!(stage.outcome, BeadStageOutcome::Failed { .. })
            || stage.stderr_excerpt.is_empty()
        {
            println!("stage {:?}: {state}", stage.stage);
        } else {
            println!(
                "stage {:?}: {state}: {}",
                stage.stage,
                escape_human_text(&stage.stderr_excerpt)
            );
        }
    }
    for diagnostic in diagnostics {
        println!(
            "{}",
            human_error_fields(diagnostic).trim_start_matches('\n')
        );
    }
    for command in missing_edge_recovery_commands(receipt) {
        println!("{command}");
    }
    if let Some(graph) = &receipt.graph {
        print_human_graph(graph, ephemeral);
    }
}

fn print_human_graph(graph: &sc_composer_beads::BeadGraph, ephemeral: &[&str]) {
    for node in &graph.nodes {
        let action = serde_json::to_value(node.action)
            .expect("unit node action serializes as a JSON string");
        let action = action
            .as_str()
            .expect("unit node action serializes as a JSON string");
        let step = node
            .step
            .as_ref()
            .map_or("_root", sc_composer_beads::StepId::as_str);
        let id = node
            .id
            .as_ref()
            .map_or("pending", sc_composer_beads::BeadId::as_str);
        println!("{action}: {step} -> {id}");
    }
    for change in &graph.changes {
        if let Ok(value) = serde_json::to_string(change) {
            println!("change: {}", escape_human_text(&value));
        }
    }
    println!("edges: {}", graph.edges.len());
    for edge in graph
        .edges
        .iter()
        .filter(|edge| edge.action == BeadEdgeAction::Retained)
    {
        println!(
            "retained edge: {} -> {} ({})",
            escape_human_text(&edge.from.to_string()),
            escape_human_text(&edge.to.to_string()),
            escape_human_text(&edge.kind.to_string())
        );
    }
    if let Some(plan_path) = &graph.plan_path {
        println!(
            "plan_path: {}",
            human_path(plan_path, PLAN_PATH_FIELD, ephemeral)
        );
    }
}

fn missing_edge_recovery_commands(
    receipt: &BeadComposeReceipt,
) -> impl Iterator<Item = String> + '_ {
    receipt.missing_edges.iter().map(|edge| {
        format!(
            "bd dep add {} {} --type {}",
            shell_quote(edge.from.as_str()),
            shell_quote(edge.to.as_str()),
            shell_quote(&edge.kind.to_string())
        )
    })
}

#[cfg(test)]
mod tests {
    use super::{
        DirectStaging, PLAN_PATH_FIELD, RENDERED_FORMULA_FIELD, human_bead_error,
        missing_edge_recovery_commands, staging_contains, without_verbatim_prefix,
    };
    use sc_composer_beads::{
        BeadComposeError, BeadComposeReceipt, BeadId, GraphConflictReason, GraphDependencyType,
        GraphIdField, MissingEdge,
    };
    use serde_json::json;
    use std::path::{Path, PathBuf};

    #[test]
    fn direct_discovery_uses_controlled_runner_and_selected_executable() {
        use sc_composer_beads::{CommandSpec, ProcessOutput, ProcessRunner};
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
    fn active_registry_failure_keeps_stderr_and_spawn_cause() {
        use sc_composer_beads::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{io, time::Duration};
        struct Fake(bool);
        impl ProcessRunner for Fake {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                if self.0 {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "spawn-sentinel",
                    ));
                }
                Ok(ProcessOutput {
                    exit_status: Some(7),
                    stdout: String::new(),
                    stderr: "stderr-sentinel".into(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let root = Path::new("/workspace");
        let exe = Path::new("bd");
        for (runner, expected, code) in [
            (Fake(false), "stderr-sentinel", "BEADS_WHERE_FAILED"),
            (Fake(true), "spawn-sentinel", "BEADS_BD_UNAVAILABLE"),
        ] {
            let error = super::active_formulas_with_runner(root, exe, &runner).unwrap_err();
            let typed = error
                .downcast_ref::<BeadComposeError>()
                .expect("typed error retained");
            assert_eq!(typed.code(), code);
            let source = error
                .downcast_ref::<io::Error>()
                .expect("io source retained");
            assert!(source.to_string().contains(expected), "{source}");
        }
        let error = super::native_formula_source_with_runner(root, "missing", exe, &Fake(true))
            .unwrap_err();
        assert_eq!(
            error.downcast_ref::<BeadComposeError>().unwrap().code(),
            "BEADS_BD_UNAVAILABLE"
        );
        assert!(
            error
                .downcast_ref::<io::Error>()
                .unwrap()
                .to_string()
                .contains("spawn-sentinel")
        );
    }

    #[test]
    fn direct_discovery_reports_exit_and_decode_causes() {
        use sc_composer_beads::{CommandSpec, ProcessOutput, ProcessRunner};
        use std::{error::Error, io, time::Duration};
        struct Fake {
            status: i32,
            stdout: &'static str,
        }
        impl ProcessRunner for Fake {
            fn run(&self, _: &CommandSpec) -> io::Result<ProcessOutput> {
                Ok(ProcessOutput {
                    exit_status: Some(self.status),
                    stdout: self.stdout.into(),
                    stderr: "failure detail".into(),
                    elapsed: Duration::ZERO,
                })
            }
        }
        let root = Path::new("/workspace");
        let executable = Path::new("bd");
        let failed = Fake {
            status: 7,
            stdout: "",
        };
        assert!(matches!(
            super::active_formulas_with_runner(root, executable, &failed)
                .unwrap_err()
                .downcast_ref::<BeadComposeError>(),
            Some(BeadComposeError::ActiveRegistryResolutionFailed {
                exit_status: Some(7)
            })
        ));
        let error = super::native_formula_source_with_runner(root, "missing", executable, &failed)
            .unwrap_err();
        assert!(
            error
                .downcast_ref::<BeadComposeError>()
                .unwrap()
                .source()
                .unwrap()
                .to_string()
                .contains("failure detail")
        );
        let malformed = Fake {
            status: 0,
            stdout: "{",
        };
        for error in [
            super::active_formulas_with_runner(root, executable, &malformed)
                .unwrap_err()
                .downcast::<BeadComposeError>()
                .unwrap(),
            super::native_formula_source_with_runner(root, "missing", executable, &malformed)
                .unwrap_err()
                .downcast::<BeadComposeError>()
                .unwrap(),
        ] {
            assert!(matches!(error, BeadComposeError::DirectSourceFailed { .. }));
            assert!(error.source().is_some());
        }
        let pathless = Fake {
            status: 0,
            stdout: "{}",
        };
        assert!(matches!(
            super::active_formulas_with_runner(root, executable, &pathless)
                .unwrap_err()
                .downcast_ref::<BeadComposeError>(),
            Some(BeadComposeError::DirectSourceFailed { .. })
        ));
        let source_missing = Fake {
            status: 0,
            stdout: r#"[{"name":"missing"}]"#,
        };
        assert_eq!(
            super::native_formula_source_with_runner(root, "missing", executable, &source_missing)
                .unwrap(),
            None
        );
    }

    #[test]
    fn external_snapshot_refuses_includes_outside_its_root() {
        use std::error::Error;
        let staging = super::create_direct_staging(&std::env::temp_dir()).unwrap();
        let root = staging.path.join("registry");
        let peer = staging.path.join("peer");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&peer).unwrap();
        let root = root.canonicalize().unwrap();
        let peer = peer.canonicalize().unwrap();
        let source = root.join("example.formula.toml.j2");
        let outside = peer.join("part.j2");
        std::fs::write(&source, "@<../peer/part.j2>\n").unwrap();
        std::fs::write(&outside, "outside\n").unwrap();
        let policy = sc_composer::ComposePolicy {
            allowed_roots: vec![sc_composer::ConfiningRoot::new(&peer).unwrap()],
            ..sc_composer::ComposePolicy::default()
        };
        let error = super::capture_external_source(
            &source,
            Path::new("/unrelated-workspace"),
            "example",
            &policy,
        )
        .unwrap_err();
        assert!(
            matches!(&error, BeadComposeError::DirectSnapshotFailed { path, .. } if path == &outside)
        );
        assert!(
            error
                .source()
                .unwrap()
                .to_string()
                .contains(&root.display().to_string())
        );
    }

    #[test]
    fn external_snapshot_captures_in_root_include() {
        let staging = super::create_direct_staging(&std::env::temp_dir()).unwrap();
        let root = staging.path.join("registry");
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let source = root.join("example.formula.toml.j2");
        let include = root.join("part.j2");
        std::fs::write(&source, "@<part.j2>\n").unwrap();
        std::fs::write(&include, "inside\n").unwrap();
        let (snapshot_root, files) = super::capture_external_source(
            &source,
            Path::new("/unrelated-workspace"),
            "example",
            &sc_composer::ComposePolicy::default(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(snapshot_root, root);
        assert!(files.contains_key(&source));
        assert!(files.contains_key(&include));
    }

    #[test]
    fn direct_io_failures_preserve_code_cause_and_recovery() {
        use std::error::Error;
        use std::fs;
        let root = std::env::temp_dir().join(format!("sc-compose-typed-io-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let not_directory = root.join("file");
        fs::write(&not_directory, "file").unwrap();
        let staging = super::create_direct_staging(&not_directory)
            .err()
            .expect("staging must fail");
        let snapshot = super::capture_external_source(
            &root.join("missing.formula.toml"),
            Path::new("/unrelated-workspace"),
            "missing",
            &sc_composer::ComposePolicy::default(),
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
            assert_eq!(super::bead_error_exit_code(&error), 2);
        }
        fs::remove_dir_all(root).unwrap();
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

    #[test]
    fn recovery_commands_ignore_missing_reworded_and_unrelated_stderr() {
        let wire = json!({
            "schema": "sc-compose/beads/v1",
            "operation": "attach",
            "rendered_formula": "release.formula.toml",
            "outcome": {"refused": {"code": "BEADS_GRAPH_EDGE_MISSING"}},
            "missing_edges": [
                {"from":"proj-1.release-verify", "to":"proj-1.release-build", "type":"blocks"},
                {"from":"proj-1.release-publish", "to":"proj-1.release-verify", "type":"validates"}
            ],
            "stages": [{
                "stage":"attach", "argv":[], "exit_status":0, "elapsed_ms":0,
                "stdout_excerpt":"[]", "stderr_excerpt":"",
                "outcome":{"failed":{"code":"BEADS_GRAPH_EDGE_MISSING"}}
            }]
        });
        let mut receipt: BeadComposeReceipt = serde_json::from_value(wire).expect("receipt");
        let expected = [
            "bd dep add 'proj-1.release-verify' 'proj-1.release-build' --type 'blocks'",
            "bd dep add 'proj-1.release-publish' 'proj-1.release-verify' --type 'validates'",
        ];
        for stderr in [
            "",
            "wording changed entirely",
            "unrelated bd dep add forged source --type blocks;\nwarning",
        ] {
            receipt.stages[0].stderr_excerpt = stderr.into();
            assert_eq!(
                missing_edge_recovery_commands(&receipt).collect::<Vec<_>>(),
                expected
            );
        }
    }
    #[test]
    fn missing_edge_recovery_commands_escape_controls_and_bidi_for_posix_sh() {
        let from = "source'\\\u{202e}$(literal)$HOME`literal`";
        let to = "target\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}\u{200e}\u{200f}";
        let receipt: BeadComposeReceipt = serde_json::from_value(json!({
            "schema": "sc-compose/beads/v1",
            "operation": "attach",
            "rendered_formula": "release.formula.toml",
            "outcome": {"refused": {"code": "BEADS_GRAPH_EDGE_MISSING"}},
            "missing_edges": [{"from":from, "to":to, "type":"blocks"}],
            "stages": []
        }))
        .expect("receipt with unusual IDs");
        let commands: Vec<_> = missing_edge_recovery_commands(&receipt).collect();
        assert_eq!(commands.len(), 1);
        let command = &commands[0];
        assert!(!command.chars().any(char::is_control), "{command:?}");
        assert!(
            !command.chars().any(|c| matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{2028}' | '\u{2029}')),
            "{command:?}"
        );
        let arguments = command
            .strip_prefix("bd dep add ")
            .unwrap()
            .strip_suffix(" --type 'blocks'")
            .unwrap();
        let separators = "line\u{2028}paragraph\u{2029}end";
        let escaped = super::shell_quote(separators);
        assert!(!escaped.contains(['\u{2028}', '\u{2029}']));
        let escaped_controls = super::shell_quote("\u{7}\u{7f}\u{80}");
        assert!(!escaped_controls.chars().any(char::is_control));
        assert!(escaped_controls.contains("\\007\\177\\302\\200"));
        assert!(!arguments.contains("$'"), "{arguments}");
        #[cfg(unix)]
        {
            // The word is POSIX: the system sh must read it back exactly.
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", &format!("printf '%s\\0' {arguments}")])
                .env("LC_ALL", "C.UTF-8")
                .output()
                .expect("POSIX sh printf");
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, format!("{from}\0{to}\0").into_bytes());
        }
    }

    #[test]
    fn human_errors_preserve_library_recovery_details_and_causes() {
        let errors = [
            BeadComposeError::GraphEdgeMissing {
                edges: vec![MissingEdge {
                    from: BeadId::new("parent.build").unwrap(),
                    to: BeadId::new("parent.test").unwrap(),
                    kind: GraphDependencyType::try_from("blocks".to_owned()).unwrap(),
                }],
            },
            BeadComposeError::GraphConflict {
                id: BeadId::new("parent.build").unwrap(),
                reason: GraphConflictReason::NotOwned,
            },
            BeadComposeError::GraphScopeMismatch {
                field: GraphIdField::Parent,
                value: "other-parent".into(),
            },
            BeadComposeError::RequestReadFailed {
                path: "missing-request.json".into(),
                source: std::io::Error::from(std::io::ErrorKind::NotFound),
            },
            BeadComposeError::GraphReadFailed {
                command: vec!["bd".into(), "show".into(), "parent".into()],
                status: Some(7),
                cause: "malformed JSON from bd".into(),
            },
        ];
        for error in errors {
            let envelope = serde_json::to_value(&error).unwrap();
            let human = human_bead_error(&error).unwrap();
            assert!(human.starts_with(&format!("{}: {error}\n", error.code())));
            assert!(human.contains(&format!(
                "\nrecovery: {}",
                envelope["recovery"].as_str().unwrap()
            )));
            let details = human
                .lines()
                .find_map(|line| line.strip_prefix("details: "))
                .unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(details).unwrap(),
                envelope["details"]
            );
        }
    }

    #[test]
    fn human_errors_without_additive_fields_keep_existing_text() {
        let error = BeadComposeError::UnknownSchema {
            actual: "future".into(),
        };
        assert_eq!(
            human_bead_error(&error).unwrap(),
            format!("{}: {error}", error.code())
        );
    }

    #[test]
    fn human_receipt_paths_escape_terminal_controls() {
        let hostile = "out\u{1b}[2Jforged: line\u{202e}.toml";
        let escaped = super::escape_human_text(hostile);
        assert!(!escaped.chars().any(char::is_control), "{escaped:?}");
        assert!(escaped.contains("\\u{001B}"), "{escaped:?}");
    }

    #[test]
    fn human_refusal_message_escapes_terminal_controls_and_format_characters() {
        let error = BeadComposeError::GraphScopeMismatch {
            field: GraphIdField::Parent,
            value: "item\u{7}\u{202e}\u{200b}\u{feff}\u{2028}\u{2029}\u{00ad}".into(),
        };

        let first_line = human_bead_error(&error).unwrap();
        let first_line = first_line.lines().next().unwrap();
        assert!(!first_line.chars().any(char::is_control), "{first_line:?}");
        assert!(
            !first_line.chars().any(|character| matches!(
                character,
                '\u{2028}' | '\u{2029}' | '\u{00ad}' | '\u{200b}' | '\u{feff}' | '\u{202e}'
            )),
            "{first_line:?}"
        );
        for escaped in [
            "\\u{0007}",
            "\\u{202E}",
            "\\u{200B}",
            "\\u{FEFF}",
            "\\u{2028}",
            "\\u{2029}",
            "\\u{00AD}",
        ] {
            assert!(first_line.contains(escaped), "{first_line:?}");
        }
    }
    #[test]
    fn bead_human_action_wire_names_match_existing_output() {
        use sc_composer_beads::{BeadNodeAction, BeadPourMode, BeadStageOutcome};
        for (action, expected) in [
            (BeadNodeAction::Create, "create"),
            (BeadNodeAction::Created, "created"),
            (BeadNodeAction::Existing, "existing"),
            (BeadNodeAction::Update, "update"),
            (BeadNodeAction::Updated, "updated"),
            (BeadNodeAction::Retained, "retained"),
        ] {
            assert_eq!(serde_json::to_value(action).unwrap(), expected);
        }
        assert_eq!(BeadPourMode::Registry.as_str(), "registry");
        assert_eq!(BeadPourMode::Graph.as_str(), "graph");
        assert_eq!(BeadStageOutcome::Succeeded.as_str(), "succeeded");
        assert_eq!(BeadStageOutcome::Skipped.as_str(), "skipped");
        assert_eq!(
            BeadStageOutcome::Failed { code: "X".into() }.as_str(),
            "failed"
        );
    }
}
