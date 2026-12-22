//! Runtime-aware profile resolution and search tracing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::codes;
use crate::details::AttemptedPaths;
use crate::error::ComposeError;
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
        canonicalize_with_roots(candidate, self, &[], &ResolverPolicy::default())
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
            &request.root,
            *kind,
            name,
            request.runtime,
            &request.policy.resolver_policy,
            &request.policy.allowed_roots,
        ),
        ComposeMode::File { template_path } => {
            let resolved_path = canonicalize_with_roots(
                template_path,
                &request.root,
                &request.policy.allowed_roots,
                &request.policy.resolver_policy,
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
        ComposeMode::File { .. } => Err(sc_error::Error::argument(
            "mode",
            "file or profile with its request fields",
            "file",
        )
        .with_message("resolve_profile requires profile mode")),
    }
}

pub(crate) fn canonicalize_with_roots(
    path: impl AsRef<Path>,
    root: &ConfiningRoot,
    allowed_roots: &[ConfiningRoot],
    resolver_policy: &ResolverPolicy,
) -> Result<PathBuf, ComposeError> {
    let root_path = root.as_path();
    let canonical_root = ConfiningRoot::new(root_path)?;

    let mut containment_roots = allowed_roots.to_vec();
    // Preserve the caller's lexical root alias for missing absolute paths
    // (for example `/var` versus its canonical `/private/var` on macOS).
    containment_roots.push(ConfiningRoot::from_path_buf(root_path.to_path_buf()));

    match canonicalize_within_roots(path, &canonical_root, &containment_roots) {
        Ok(Canonicalization::Existing(canonical)) => Ok(canonical),
        Ok(Canonicalization::Missing { candidate, source }) => {
            let (code, message) = crate::diagnostics::filesystem_failure(
                &candidate,
                &source,
                crate::diagnostics::FilesystemOperation::ResolvePath,
            );
            Err(resolver_io_error(code, message, candidate, source))
        }
        Err(ContainmentEscape { candidate }) => {
            let display = crate::path_utils::lexical_display(
                &crate::path_containment::normalize_path(&candidate),
            );
            Err(resolver_policy.with_root_details(
                codes::err_resolve_escape(display.display())
                    .with_detail(AttemptedPaths(vec![candidate])),
                canonical_root.as_path(),
                allowed_roots,
            ))
        }
    }
}

pub(crate) fn resolver_io_error(
    code: sc_error::Code,
    message: String,
    candidate: PathBuf,
    source: std::io::Error,
) -> ComposeError {
    sc_error::Error::from_code(code, &message)
        .with_message(message)
        .with_class(codes::RESOLVE)
        .with_field("path", candidate.as_path())
        .with_detail(AttemptedPaths(vec![candidate]))
        .with_source(source)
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
        Err(error) if error.class() == codes::RESOLVE => {
            observer.on_resolve_outcome(&ResolveOutcomeEvent {
                resolved_path: None,
                attempted_paths: error
                    .detail::<AttemptedPaths>()
                    .map_or_else(Vec::new, |paths| paths.0.clone()),
                code: Some(error.code()),
            });
        }
        Err(_) => {}
    }
    result
}

fn resolve_profile_impl(
    root: &ConfiningRoot,
    kind: ProfileKind,
    name: &ProfileName,
    runtime: Option<RuntimeKind>,
    resolver_policy: &ResolverPolicy,
    allowed_roots: &[ConfiningRoot],
) -> Result<ResolveResult, ComposeError> {
    let candidate_directories =
        candidate_directories(root.as_path(), kind, runtime, resolver_policy);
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
            let canonical =
                match canonicalize_with_roots(&candidate, root, allowed_roots, resolver_policy) {
                    Ok(path) => path,
                    Err(error)
                        if error.class() == codes::RESOLVE
                            && error.code() == codes::ERR_RESOLVE_NOT_FOUND =>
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
            None => Err(codes::err_resolve_not_found(format!(
                "no {kind:?} profile named `{name}` was found"
            ))
            .with_detail(AttemptedPaths(attempted_paths))),
        },
        _ => Err(codes::err_resolve_ambiguous(format!("{kind:?}"), name)
            .with_detail(AttemptedPaths(attempted_paths))),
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
    use crate::fs_fixture::{temp_root, write_file};
    use crate::observer::{CompositionObserver, ResolveAttemptEvent, ResolveOutcomeEvent};
    use crate::test_helpers::attempted_paths;
    use crate::types::{
        ComposeMode, ComposePolicy, ComposeRequest, ConfiningRoot, ProfileKind, ProfileName,
    };

    #[test]
    fn resolver_run_time_codes_are_resolve_class() {
        for code in [
            crate::codes::ERR_INCLUDE_PERMISSION_DENIED,
            crate::codes::ERR_INCLUDE_FILESYSTEM_LOOP,
            crate::codes::ERR_RESOLVE_NOT_FOUND,
        ] {
            let error = super::resolver_io_error(
                code,
                "controlled message".to_owned(),
                PathBuf::from("candidate"),
                std::io::Error::other("source"),
            );
            assert_eq!(error.code(), code);
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.message(), "controlled message");
            assert_eq!(
                error.detail::<crate::AttemptedPaths>().unwrap().0,
                [PathBuf::from("candidate")]
            );
        }
    }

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
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            ProfileKind::Agent,
            &ProfileName::new("agent").unwrap(),
            None,
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap();
        let command = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            ProfileKind::Command,
            &ProfileName::new("command").unwrap(),
            Some(crate::types::RuntimeKind::Claude),
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap();
        let skill = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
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
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            ProfileKind::Agent,
            &ProfileName::new("hermes").unwrap(),
            Some(RuntimeKind::Hermes),
            &policy,
            &[],
        )
        .unwrap();
        let command = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            ProfileKind::Command,
            &ProfileName::new("shared").unwrap(),
            Some(RuntimeKind::Hermes),
            &policy,
            &[],
        )
        .unwrap();
        let skill = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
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
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            ProfileKind::Agent,
            &ProfileName::new("name").unwrap(),
            None,
            &crate::types::ResolverPolicy::default(),
            &[],
        )
        .unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.code(), crate::codes::ERR_RESOLVE_AMBIGUOUS);
            assert!(!attempted_paths(&error).is_empty());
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

        let error = super::canonicalize_with_roots(
            &template,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        let mut restore = fs::metadata(&blocked).unwrap().permissions();
        restore.set_mode(0o700);
        fs::set_permissions(&blocked, restore).unwrap();

        {
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.code(), crate::codes::ERR_INCLUDE_PERMISSION_DENIED);
        }
    }

    #[test]
    fn missing_file_mode_still_reports_not_found() {
        let root = temp_root("resolver_missing_file");
        let error = super::canonicalize_with_roots(
            Path::new("missing/template.md.j2"),
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.code(), crate::codes::ERR_RESOLVE_NOT_FOUND);
        }
    }

    #[test]
    fn out_of_root_resolution_does_not_reveal_path_existence() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path().join("root");
        fs::create_dir(&root).unwrap();
        let candidate = root.join("..").join("oracle.md.j2");

        write_file(&candidate, "outside");
        let existing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();
        let _ = fs::remove_file(&candidate);
        let missing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            let missing = missing_error;
            let existing = existing_error;
            assert_eq!(missing.class(), crate::codes::RESOLVE);
            assert_eq!(existing.class(), crate::codes::RESOLVE);
            assert_eq!(missing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(existing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(missing.message(), existing.message());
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
        let missing = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();
        assert_eq!(missing.class(), crate::codes::RESOLVE);
        fs::write(&candidate, "outside").unwrap();
        let existing = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();
        assert_eq!(existing.class(), crate::codes::RESOLVE);
        assert_eq!(missing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
        assert_eq!(existing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
        assert_eq!(missing.message(), existing.message());
        assert!(
            !missing
                .message()
                .split(['/', '\\'])
                .any(|part| part == "..")
        );
        assert_eq!(attempted_paths(&missing), std::slice::from_ref(&candidate));
        assert_eq!(attempted_paths(&existing), std::slice::from_ref(&candidate));
    }

    #[test]
    fn in_root_missing_file_remains_not_found() {
        let root = temp_root("resolver_in_root_missing");
        let candidate = root.join("missing/template.md.j2");
        let error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.code(), crate::codes::ERR_RESOLVE_NOT_FOUND);
        }
    }

    #[test]
    fn in_root_existing_file_still_resolves() {
        let root = temp_root("resolver_in_root_existing");
        let candidate = root.join("nested/template.md.j2");
        write_file(&candidate, "hello");

        let resolved = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap();

        assert_eq!(resolved, candidate.canonicalize().unwrap());
    }

    #[test]
    fn dot_dot_escape_has_existence_independent_message() {
        let sandbox = tempfile::tempdir().unwrap();
        let root = sandbox.path().join("root");
        fs::create_dir(&root).unwrap();
        let candidate = root.join("..").join("oracle.md.j2");
        write_file(&candidate, "outside");

        let existing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();
        fs::remove_file(&candidate).unwrap();
        let missing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.clone()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            let existing = existing_error;
            let missing = missing_error;
            assert_eq!(existing.class(), crate::codes::RESOLVE);
            assert_eq!(missing.class(), crate::codes::RESOLVE);
            assert_eq!(existing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(missing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(existing.message(), missing.message());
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

        let existing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();
        fs::remove_file(&candidate).unwrap();
        let missing_error = super::canonicalize_with_roots(
            &candidate,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            let existing = existing_error;
            let missing = missing_error;
            assert_eq!(existing.class(), crate::codes::RESOLVE);
            assert_eq!(missing.class(), crate::codes::RESOLVE);
            assert_eq!(existing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(missing.code(), crate::codes::ERR_RESOLVE_ESCAPE);
            assert_eq!(existing.message(), missing.message());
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
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[ConfiningRoot::new(&allowed).unwrap()],
            &crate::ResolverPolicy::default(),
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
            candidate_directories: vec![allowed.to_path_buf()],
            filename_probes: vec!["example.md".to_owned()],
            ..crate::ResolverPolicy::default()
        };
        let resolved = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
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
            candidate_directories: vec![denied.to_path_buf(), allowed.to_path_buf()],
            filename_probes: vec!["example.md".to_owned()],
            ..crate::ResolverPolicy::default()
        };
        let resolved = resolve_profile_impl(
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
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

        let error = super::canonicalize_with_roots(
            &linked,
            &ConfiningRoot::from_path_buf(root.to_path_buf()),
            &[],
            &crate::ResolverPolicy::default(),
        )
        .unwrap_err();

        {
            assert_eq!(error.class(), crate::codes::RESOLVE);
            assert_eq!(error.code(), crate::codes::ERR_RESOLVE_ESCAPE);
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

        {
            assert_eq!(error.class(), sc_error::standard::ARGUMENT);
            assert_eq!(error.code(), sc_error::standard::ERR_ARGUMENT);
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

        assert_eq!(error.class(), crate::codes::RESOLVE);
        assert_eq!(observer.resolve.len(), 1);
        assert_eq!(
            observer.resolve[0].code,
            Some(crate::codes::ERR_RESOLVE_NOT_FOUND)
        );
        assert!(observer.resolve[0].resolved_path.is_none());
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
    #[cfg(windows)]
    use crate::test_helpers::attempted_paths;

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
            crate::codes::ERR_RESOLVE_ESCAPE
        );
        assert_eq!(
            root.confine("missing.j2").unwrap_err().code(),
            crate::codes::ERR_RESOLVE_NOT_FOUND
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
        let error = root.confine(&outside).unwrap_err();
        assert_eq!(error.class(), crate::codes::RESOLVE);
        assert_eq!(error.code(), crate::codes::ERR_RESOLVE_ESCAPE);
        assert!(!error.message().contains(r"\\?\"));
        assert_eq!(attempted_paths(&error), &[outside]);
    }
}
