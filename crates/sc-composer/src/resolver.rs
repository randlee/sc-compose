//! Runtime-aware profile resolution and search tracing.

use crate::messages::{FAILED_TO_CANONICALIZE_2, TEMPLATE_PATH_ESCAPES};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::DiagnosticCode;
use crate::error::{ComposeError, ConfigError, ResolveError};
use crate::observer::{
    CompositionObserver, NoopObserver, ResolveAttemptEvent, ResolveOutcomeEvent,
};
use crate::path_containment::{Canonicalization, ContainmentEscape, canonicalize_within_roots};
use crate::types::{
    ComposeMode, ComposeRequest, ConfiningRoot, ProfileKind, ProfileName, ResolveResult,
    ResolverPolicy, RuntimeKind,
};

impl ConfiningRoot {
    /// Resolve an existing candidate path inside this confinement root.
    ///
    /// # Errors
    /// Returns the resolver error for missing, unreadable or escaping paths.
    pub fn confine(&self, candidate: impl AsRef<Path>) -> Result<PathBuf, ComposeError> {
        canonicalize_with_roots(candidate, self.as_path(), &[])
    }
}

/// Resolve the template path targeted by a compose request.
///
/// In file mode, this canonicalizes the explicit path under the configured
/// confinement roots. In profile mode, it performs runtime-aware prompt lookup.
///
/// # Errors
///
/// Returns [`ComposeError`] when resolution fails, when the path escapes the
/// configured roots, or when multiple profile candidates are found.
pub fn resolve_template_path(request: &ComposeRequest) -> Result<ResolveResult, ComposeError> {
    match &request.mode {
        ComposeMode::Profile { kind, name } => resolve_profile_impl(
            request.root.as_path(),
            *kind,
            name,
            request.runtime,
            &request.policy.resolver_policy,
            &request.policy.allowed_roots,
        ),
        ComposeMode::File { template_path } => {
            let resolved_path = canonicalize_with_roots(
                template_path,
                request.root.as_path(),
                &request.policy.allowed_roots,
            )?;

            Ok(ResolveResult {
                resolved_path: resolved_path.clone(),
                attempted_paths: vec![resolved_path],
                ambiguity_candidates: Vec::new(),
            })
        }
    }
}

/// Resolve a profile-mode request to a concrete template path.
///
/// # Errors
///
/// Returns [`ComposeError`] when the request is not in profile mode, when no
/// template is found, or when multiple candidates match an omitted-runtime
/// lookup.
pub fn resolve_profile(request: &ComposeRequest) -> Result<ResolveResult, ComposeError> {
    let mut observer = NoopObserver;
    resolve_profile_with_observer(request, &mut observer)
}

/// Resolve a profile-mode request while emitting observer callbacks.
///
/// # Errors
///
/// Returns [`ComposeError`] when the request is not in profile mode, when no
/// template is found, or when multiple candidates match an omitted-runtime
/// lookup.
pub fn resolve_profile_with_observer(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
) -> Result<ResolveResult, ComposeError> {
    match &request.mode {
        ComposeMode::Profile { .. } => resolve_template_with_observer(request, observer, None),
        ComposeMode::File { .. } => Err(ConfigError::new(
            DiagnosticCode::ErrConfigMode,
            "resolve_profile requires profile mode",
        )
        .into()),
    }
}

pub(crate) fn canonicalize_with_roots(
    path: impl AsRef<Path>,
    root: &Path,
    allowed_roots: &[ConfiningRoot],
) -> Result<PathBuf, ComposeError> {
    let root_path = root;
    let root = ConfiningRoot::new(root_path).map_err(|error| {
        ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            crate::fill(FAILED_TO_CANONICALIZE_2, &[&root_path.display()]),
        )
        .with_source(error)
    })?;

    let mut containment_roots = allowed_roots.to_vec();
    // Preserve the caller's lexical root alias for missing absolute paths
    // (for example `/var` versus its canonical `/private/var` on macOS).
    containment_roots.push(ConfiningRoot::from_path_buf(root_path.to_path_buf()));

    match canonicalize_within_roots(path, &root, &containment_roots) {
        Ok(Canonicalization::Existing(canonical)) => Ok(canonical),
        Ok(Canonicalization::Missing { candidate, source }) => {
            let (code, message) = crate::diagnostics::filesystem_failure(
                &candidate,
                &source,
                crate::diagnostics::FilesystemOperation::ResolvePath,
            );
            Err(ResolveError::new(code, message, vec![candidate])
                .with_source(source)
                .into())
        }
        Err(ContainmentEscape { candidate }) => {
            Err(ResolveError::new(
                DiagnosticCode::ErrResolveEscape,
                crate::fill(
                    TEMPLATE_PATH_ESCAPES,
                    &[&crate::path_utils::lexical_display(
                        &crate::path_containment::normalize_path(&candidate),
                    )
                    .display()],
                ),
                vec![candidate],
            )
            .into())
        }
    }
}

pub(crate) fn resolve_template_with_observer(
    request: &ComposeRequest,
    observer: &mut dyn CompositionObserver,
    supplied: Option<ResolveResult>,
) -> Result<ResolveResult, ComposeError> {
    observer.on_resolve_attempt(&ResolveAttemptEvent {
        template: match &request.mode {
            ComposeMode::Profile { kind, name } => format!("{kind:?}:{name}"),
            ComposeMode::File { template_path } => {
                crate::path_utils::to_forward_slash(template_path)
            }
        },
    });
    let result = supplied.map_or_else(|| resolve_template_path(request), Ok);
    match &result {
        Ok(resolved) => observer.on_resolve_outcome(&ResolveOutcomeEvent {
            resolved_path: Some(resolved.resolved_path.clone()),
            attempted_paths: resolved.attempted_paths.clone(),
            code: None,
        }),
        Err(ComposeError::Resolve(error)) => observer.on_resolve_outcome(&ResolveOutcomeEvent {
            resolved_path: None,
            attempted_paths: error.attempted_paths().to_vec(),
            code: Some(error.code()),
        }),
        Err(_) => {}
    }
    result
}

fn resolve_profile_impl(
    root: &Path,
    kind: ProfileKind,
    name: &ProfileName,
    runtime: Option<RuntimeKind>,
    resolver_policy: &ResolverPolicy,
    allowed_roots: &[ConfiningRoot],
) -> Result<ResolveResult, ComposeError> {
    let candidate_directories = candidate_directories(root, kind, runtime, resolver_policy);
    let probes = filename_probes(kind, name, resolver_policy);

    let mut attempted_paths = Vec::new();
    let mut attempted_seen = BTreeSet::new();
    let mut matches = Vec::new();
    let mut matched_seen = BTreeSet::new();
    let mut first_invalid = None;

    for directory in candidate_directories {
        for probe in &probes {
            let candidate = directory.join(probe);
            if attempted_seen.insert(candidate.clone()) {
                attempted_paths.push(candidate.clone());
            }
            let canonical = match canonicalize_with_roots(&candidate, root, allowed_roots) {
                Ok(path) => path,
                Err(ComposeError::Resolve(error))
                    if error.code() == DiagnosticCode::ErrResolveNotFound =>
                {
                    continue;
                }
                Err(error) => {
                    if first_invalid.is_none() {
                        first_invalid = Some(error);
                    }
                    continue;
                }
            };
            if canonical.is_file() && matched_seen.insert(canonical.clone()) {
                matches.push(canonical);
            }
        }
    }

    match matches.as_slice() {
        [resolved_path] => Ok(ResolveResult {
            resolved_path: resolved_path.clone(),
            attempted_paths,
            ambiguity_candidates: Vec::new(),
        }),
        [] => match first_invalid {
            Some(error) => Err(error),
            None => Err(ResolveError::new(
                DiagnosticCode::ErrResolveNotFound,
                format!("no {kind:?} profile named `{name}` was found"),
                attempted_paths,
            )
            .into()),
        },
        _ => Err(ResolveError::new(
            DiagnosticCode::ErrResolveAmbiguous,
            format!("multiple {kind:?} profiles named `{name}` matched; specify a runtime"),
            attempted_paths,
        )
        .into()),
    }
}

fn candidate_directories(
    root: &Path,
    kind: ProfileKind,
    runtime: Option<RuntimeKind>,
    resolver_policy: &ResolverPolicy,
) -> Vec<PathBuf> {
    if !resolver_policy.candidate_directories.is_empty() {
        return resolver_policy
            .candidate_directories
            .iter()
            .map(|path| {
                if path.is_absolute() {
                    path.clone()
                } else {
                    root.join(path)
                }
            })
            .collect();
    }

    let mut directories = Vec::new();
    let mut seen = BTreeSet::new();

    let runtimes: Vec<RuntimeKind> =
        runtime.map_or_else(|| DEFAULT_RUNTIME_ORDER.to_vec(), |runtime| vec![runtime]);

    for runtime in runtimes {
        for relative in runtime_chain(runtime, kind) {
            let directory = root.join(relative);
            if seen.insert(directory.clone()) {
                directories.push(directory);
            }
        }
    }

    directories
}

fn filename_probes(
    kind: ProfileKind,
    name: &ProfileName,
    resolver_policy: &ResolverPolicy,
) -> Vec<PathBuf> {
    if !resolver_policy.filename_probes.is_empty() {
        return resolver_policy
            .filename_probes
            .iter()
            .map(PathBuf::from)
            .collect();
    }

    match kind {
        ProfileKind::Agent | ProfileKind::Command => vec![
            PathBuf::from(format!("{}.md.j2", name.as_str())),
            PathBuf::from(format!("{}.md", name.as_str())),
            PathBuf::from(format!("{}.j2", name.as_str())),
        ],
        ProfileKind::Skill => vec![
            PathBuf::from(name.as_str()).join("SKILL.md.j2"),
            PathBuf::from(name.as_str()).join("SKILL.md"),
            PathBuf::from(name.as_str()).join("SKILL.j2"),
        ],
    }
}

macro_rules! runtime_table {
    ($($runtime:ident => $directory:literal $(, $fallback:literal)?);+ $(;)?) => {
        const DEFAULT_RUNTIME_ORDER: &[RuntimeKind] = &[$(RuntimeKind::$runtime),+];
        fn runtime_chain(runtime: RuntimeKind, kind: ProfileKind) -> &'static [&'static str] {
            match (runtime, kind) {
                $((RuntimeKind::$runtime, ProfileKind::Agent) => &[concat!($directory, "/agents"), ".agents/agents" $(, concat!($fallback, "/agents"))?],
                  (RuntimeKind::$runtime, ProfileKind::Command) => &[concat!($directory, "/commands"), ".agents/commands" $(, concat!($fallback, "/commands"))?],
                  (RuntimeKind::$runtime, ProfileKind::Skill) => &[concat!($directory, "/skills"), ".agents/skills" $(, concat!($fallback, "/skills"))?],)+
            }
        }
    };
}
runtime_table! {
    Claude => ".claude";
    Hermes => ".hermes", ".claude";
    Codex => ".codex", ".claude";
    Gemini => ".gemini", ".claude";
    Opencode => ".opencode", ".claude";
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{resolve_profile_impl, runtime_chain};
    use crate::observer::{CompositionObserver, ResolveAttemptEvent, ResolveOutcomeEvent};
    use crate::types::{
        ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, ProfileKind, ProfileName,
    };
    use crate::{ComposeError, DiagnosticCode};

    #[derive(Default)]
    struct CapturingObserver {
        attempts: Vec<ResolveAttemptEvent>,
        resolve: Vec<ResolveOutcomeEvent>,
    }

    impl CompositionObserver for CapturingObserver {
        fn on_resolve_attempt(&mut self, event: &ResolveAttemptEvent) {
            self.attempts.push(event.clone());
        }

        fn on_resolve_outcome(&mut self, event: &ResolveOutcomeEvent) {
            self.resolve.push(event.clone());
        }
    }

    #[test]
    fn resolves_agent_command_and_skill_profiles_across_runtime_and_shared_roots() {
        let root = temp_root("resolver_profile_matrix");
        write_file(&root.join(".claude/agents/agent.md"), "agent");
        write_file(&root.join(".agents/commands/command.md"), "command");
        write_file(&root.join(".codex/skills/skill/SKILL.md.j2"), "skill");

        let agent = resolve_profile_impl(
            &root,
            ProfileKind::Agent,
            &ProfileName::new("agent").unwrap(),
            None,
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap();
        let command = resolve_profile_impl(
            &root,
            ProfileKind::Command,
            &ProfileName::new("command").unwrap(),
            Some(crate::types::RuntimeKind::Claude),
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap();
        let skill = resolve_profile_impl(
            &root,
            ProfileKind::Skill,
            &ProfileName::new("skill").unwrap(),
            Some(crate::types::RuntimeKind::Codex),
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap();

        assert!(agent.resolved_path.ends_with("agent.md"));
        assert!(command.resolved_path.ends_with("command.md"));
        assert!(skill.resolved_path.ends_with("SKILL.md.j2"));
        assert!(!agent.attempted_paths.is_empty());
    }

    #[test]
    fn hermes_runtime_resolves_its_namespace_then_shared_and_claude_fallbacks() {
        use crate::types::RuntimeKind;

        assert_eq!(
            runtime_chain(RuntimeKind::Hermes, ProfileKind::Agent),
            &[".hermes/agents", ".agents/agents", ".claude/agents"]
        );
        assert_eq!(
            runtime_chain(RuntimeKind::Hermes, ProfileKind::Command),
            &[".hermes/commands", ".agents/commands", ".claude/commands"]
        );
        assert_eq!(
            runtime_chain(RuntimeKind::Hermes, ProfileKind::Skill),
            &[".hermes/skills", ".agents/skills", ".claude/skills"]
        );

        let root = temp_root("resolver_hermes_runtime");
        write_file(&root.join(".hermes/agents/hermes.md"), "hermes agent");
        write_file(&root.join(".agents/commands/shared.md"), "shared command");
        write_file(
            &root.join(".claude/skills/fallback/SKILL.md"),
            "fallback skill",
        );

        let policy = crate::types::ResolverPolicy::default();
        let agent = resolve_profile_impl(
            &root,
            ProfileKind::Agent,
            &ProfileName::new("hermes").unwrap(),
            Some(RuntimeKind::Hermes),
            &policy,
            &[],
        )
        .unwrap();
        let command = resolve_profile_impl(
            &root,
            ProfileKind::Command,
            &ProfileName::new("shared").unwrap(),
            Some(RuntimeKind::Hermes),
            &policy,
            &[],
        )
        .unwrap();
        let skill = resolve_profile_impl(
            &root,
            ProfileKind::Skill,
            &ProfileName::new("fallback").unwrap(),
            Some(RuntimeKind::Hermes),
            &policy,
            &[],
        )
        .unwrap();

        assert!(agent.resolved_path.ends_with(".hermes/agents/hermes.md"));
        assert!(
            command
                .resolved_path
                .ends_with(".agents/commands/shared.md")
        );
        assert!(
            skill
                .resolved_path
                .ends_with(".claude/skills/fallback/SKILL.md")
        );
    }

    #[test]
    fn omitted_runtime_reports_ambiguity() {
        let root = temp_root("resolver_ambiguity");
        write_file(&root.join(".claude/agents/name.md"), "claude");
        write_file(&root.join(".codex/agents/name.md"), "codex");

        let error = resolve_profile_impl(
            &root,
            ProfileKind::Agent,
            &ProfileName::new("name").unwrap(),
            None,
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap_err();

        match error {
            ComposeError::Resolve(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrResolveAmbiguous);
                assert!(!error.attempted_paths().is_empty());
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn explicit_file_mode_canonicalizes_within_root() {
        let root = temp_root("resolver_file_mode");
        let file = root.join("nested/template.md.j2");
        write_file(&file, "hello");

        let request = ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("nested/template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        };

        let result = super::resolve_template_path(&request).unwrap();
        assert!(result.resolved_path.ends_with("nested/template.md.j2"));
    }

    #[cfg(unix)]
    #[test]
    fn permission_denied_file_mode_reports_permission_denied() {
        use std::os::unix::fs::PermissionsExt;

        let root = temp_root("resolver_permission_denied");
        let blocked = root.join("blocked");
        let template = blocked.join("template.md.j2");
        write_file(&template, "hello");
        let mut permissions = fs::metadata(&blocked).unwrap().permissions();
        permissions.set_mode(0o000);
        fs::set_permissions(&blocked, permissions).unwrap();

        let error = super::canonicalize_with_roots(&template, &root, &[]).unwrap_err();

        let mut restore = fs::metadata(&blocked).unwrap().permissions();
        restore.set_mode(0o700);
        fs::set_permissions(&blocked, restore).unwrap();

        match error {
            ComposeError::Resolve(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrIncludePermissionDenied);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn missing_file_mode_still_reports_not_found() {
        let root = temp_root("resolver_missing_file");
        let error = super::canonicalize_with_roots(Path::new("missing/template.md.j2"), &root, &[])
            .unwrap_err();

        match error {
            ComposeError::Resolve(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrResolveNotFound);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn out_of_root_resolution_does_not_reveal_path_existence() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path().join("root");
        fs::create_dir(&root).unwrap();
        let candidate = root.join("..").join("oracle.md.j2");

        write_file(&candidate, "outside");
        let existing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();
        let _ = fs::remove_file(&candidate);
        let missing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();

        match (missing_error, existing_error) {
            (ComposeError::Resolve(missing), ComposeError::Resolve(existing)) => {
                assert_eq!(missing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(existing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(missing.message(), existing.message());
            }
            (missing, existing) => panic!("unexpected errors: {missing}, {existing}"),
        }
    }

    #[test]
    fn escape_message_does_not_touch_the_filesystem() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path().join("root");
        fs::create_dir(&root).unwrap();
        let outside = sandbox.path().join("outside");
        fs::create_dir(&outside).unwrap();
        let candidate = root.join("..").join("outside/x.j2");
        let ComposeError::Resolve(missing) =
            super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err()
        else {
            panic!("expected resolver escape");
        };
        fs::write(&candidate, "outside").unwrap();
        let ComposeError::Resolve(existing) =
            super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err()
        else {
            panic!("expected resolver escape");
        };
        assert_eq!(missing.code(), DiagnosticCode::ErrResolveEscape);
        assert_eq!(existing.code(), DiagnosticCode::ErrResolveEscape);
        assert_eq!(missing.message(), existing.message());
        assert!(
            !missing
                .message()
                .split(['/', '\\'])
                .any(|part| part == "..")
        );
        assert_eq!(missing.attempted_paths(), std::slice::from_ref(&candidate));
        assert_eq!(existing.attempted_paths(), std::slice::from_ref(&candidate));
    }

    #[test]
    fn in_root_missing_file_remains_not_found() {
        let root = temp_root("resolver_in_root_missing");
        let candidate = root.join("missing/template.md.j2");
        let error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();

        match error {
            ComposeError::Resolve(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrResolveNotFound);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn in_root_existing_file_still_resolves() {
        let root = temp_root("resolver_in_root_existing");
        let candidate = root.join("nested/template.md.j2");
        write_file(&candidate, "hello");

        let resolved = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap();

        assert_eq!(resolved, candidate.canonicalize().unwrap());
    }

    #[test]
    fn dot_dot_escape_has_existence_independent_message() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path().join("root");
        fs::create_dir(&root).unwrap();
        let candidate = root.join("..").join("oracle.md.j2");
        write_file(&candidate, "outside");

        let existing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();
        fs::remove_file(&candidate).unwrap();
        let missing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();

        match (existing_error, missing_error) {
            (ComposeError::Resolve(existing), ComposeError::Resolve(missing)) => {
                assert_eq!(existing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(missing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(existing.message(), missing.message());
            }
            (existing, missing) => panic!("unexpected errors: {existing}, {missing}"),
        }
    }

    #[test]
    fn sibling_prefix_escape_has_existence_independent_message() {
        let root = temp_root("resolver_sibling_prefix");
        let sibling = root.parent().unwrap().join(format!(
            "{}-evil",
            root.file_name().unwrap().to_string_lossy()
        ));
        let candidate = sibling.join("template.md.j2");
        write_file(&candidate, "outside");

        let existing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();
        fs::remove_file(&candidate).unwrap();
        let missing_error = super::canonicalize_with_roots(&candidate, &root, &[]).unwrap_err();

        match (existing_error, missing_error) {
            (ComposeError::Resolve(existing), ComposeError::Resolve(missing)) => {
                assert_eq!(existing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(missing.code(), DiagnosticCode::ErrResolveEscape);
                assert_eq!(existing.message(), missing.message());
            }
            (existing, missing) => panic!("unexpected errors: {existing}, {missing}"),
        }
    }

    #[test]
    fn configured_allowed_root_remains_available_to_file_resolution() {
        let root = temp_root("resolver_allowed_root");
        let allowed = temp_root("resolver_allowed_root_shared");
        let candidate = allowed.join("template.md.j2");
        write_file(&candidate, "hello");

        let resolved = super::canonicalize_with_roots(
            &candidate,
            &root,
            &[ConfiningRoot::new(&allowed).unwrap()],
        )
        .unwrap();

        assert_eq!(resolved, candidate.canonicalize().unwrap());
    }

    #[test]
    fn profile_lookup_accepts_a_configured_allowed_root() {
        let root = temp_root("resolver_profile_root");
        let allowed = temp_root("resolver_profile_allowed");
        let candidate = allowed.join("example.md");
        write_file(&candidate, "hello");
        let policy = crate::types::ResolverPolicy {
            candidate_directories: vec![allowed.clone()],
            filename_probes: vec!["example.md".to_owned()],
            ..Default::default()
        };
        let resolved = resolve_profile_impl(
            &root,
            ProfileKind::Agent,
            &ProfileName::new("example").unwrap(),
            None,
            &policy,
            &[ConfiningRoot::new(&allowed).unwrap()],
        )
        .unwrap();
        assert_eq!(resolved.resolved_path, candidate.canonicalize().unwrap());
    }

    #[test]
    fn invalid_candidate_does_not_mask_configured_allowed_root() {
        let root = temp_root("resolver_profile_fallback_root");
        let denied = temp_root("resolver_profile_fallback_denied");
        let allowed = temp_root("resolver_profile_fallback_allowed");
        write_file(&denied.join("example.md"), "denied");
        let candidate = allowed.join("example.md");
        write_file(&candidate, "allowed");
        let policy = crate::types::ResolverPolicy {
            candidate_directories: vec![denied, allowed.clone()],
            filename_probes: vec!["example.md".to_owned()],
            ..Default::default()
        };
        let resolved = resolve_profile_impl(
            &root,
            ProfileKind::Agent,
            &ProfileName::new("example").unwrap(),
            None,
            &policy,
            &[ConfiningRoot::new(&allowed).unwrap()],
        )
        .unwrap();
        assert_eq!(resolved.resolved_path, candidate.canonicalize().unwrap());
    }

    #[test]
    fn symlink_escape_is_rejected_with_resolver_error_surface() {
        let root = temp_root("resolver_symlink_escape");
        let outside = root.parent().unwrap().join("resolver-symlink-outside.md");
        let linked = root.join("linked-template.md.j2");
        write_file(&outside, "outside");
        if !create_symlink_if_supported(&outside, &linked) {
            return;
        }

        let error = super::canonicalize_with_roots(&linked, &root, &[]).unwrap_err();

        match error {
            ComposeError::Resolve(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrResolveEscape);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn resolve_profile_rejects_file_mode_with_mode_code() {
        let root = temp_root("resolver_mode_mismatch");
        write_file(&root.join("template.md.j2"), "hello");
        let request = ComposeRequest {
            runtime: None,
            mode: ComposeMode::File {
                template_path: PathBuf::from("template.md.j2"),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        };

        let error = super::resolve_profile(&request).unwrap_err();

        match error {
            ComposeError::Config(error) => {
                assert_eq!(error.code(), DiagnosticCode::ErrConfigMode);
            }
            other => panic!("unexpected error: {other}"),
        }
    }

    #[test]
    fn resolve_profile_with_observer_emits_failure_outcome() {
        let root = temp_root("resolver_observer_failure");
        let mut observer = CapturingObserver::default();
        let request = ComposeRequest {
            runtime: Some(crate::types::RuntimeKind::Claude),
            mode: ComposeMode::Profile {
                kind: ProfileKind::Agent,
                name: ProfileName::new("missing").unwrap(),
            },
            root: ConfiningRoot::new(&root).unwrap(),
            vars_input: BTreeMap::default(),
            vars_env: BTreeMap::default(),
            vars_defaults: BTreeMap::default(),
            guidance_block: None,
            user_prompt: None,
            policy: ComposePolicy::default(),
        };

        let error = super::resolve_profile_with_observer(&request, &mut observer).unwrap_err();

        assert!(matches!(error, ComposeError::Resolve(_)));
        assert_eq!(observer.resolve.len(), 1);
        assert_eq!(
            observer.resolve[0].code,
            Some(DiagnosticCode::ErrResolveNotFound)
        );
        assert!(observer.resolve[0].resolved_path.is_none());
    }

    fn temp_root(label: &str) -> PathBuf {
        let prefix = format!("sc-compose-{label}-");
        tempfile::Builder::new()
            .prefix(&prefix)
            .tempdir()
            .unwrap()
            .keep()
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    #[cfg(unix)]
    fn create_symlink_if_supported(target: &Path, link: &Path) -> bool {
        std::os::unix::fs::symlink(target, link).is_ok()
    }

    #[cfg(windows)]
    fn create_symlink_if_supported(target: &Path, link: &Path) -> bool {
        match std::os::windows::fs::symlink_file(target, link) {
            Ok(()) => true,
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => false,
            Err(error) => panic!("failed to create symlink: {error}"),
        }
    }
}

#[cfg(test)]
mod confine_tests {
    use super::*;

    #[test]
    fn confine_resolves_inside_and_rejects_escape_and_missing() {
        let sandbox = tempfile::tempdir().unwrap();
        let directory = sandbox.path().join("root");
        std::fs::create_dir(&directory).unwrap();
        let inside = directory.join("inside.j2");
        let outside = sandbox.path().join("outside.j2");
        std::fs::write(&inside, "inside").unwrap();
        std::fs::write(&outside, "outside").unwrap();
        let root = ConfiningRoot::new(&directory).unwrap();
        assert_eq!(
            root.confine("inside.j2").unwrap(),
            inside.canonicalize().unwrap()
        );
        assert_eq!(
            root.confine(&outside).unwrap_err().code(),
            Some(DiagnosticCode::ErrResolveEscape)
        );
        assert_eq!(
            root.confine("missing.j2").unwrap_err().code(),
            Some(DiagnosticCode::ErrResolveNotFound)
        );
    }
    #[cfg(windows)]
    #[test]
    fn escape_message_uses_lexical_display_and_retains_the_attempted_candidate() {
        let sandbox = tempfile::tempdir().unwrap();
        let directory = sandbox.path().join("root");
        std::fs::create_dir(&directory).unwrap();
        let outside = sandbox.path().join("outside.j2");
        std::fs::write(&outside, "outside").unwrap();
        let root = ConfiningRoot::new(&directory).unwrap();
        let ComposeError::Resolve(error) = root.confine(&outside).unwrap_err() else {
            panic!("expected resolver escape");
        };
        assert_eq!(error.code(), DiagnosticCode::ErrResolveEscape);
        assert!(!error.message().contains(r"\\?\"));
        assert_eq!(error.attempted_paths(), &[outside]);
    }
}
