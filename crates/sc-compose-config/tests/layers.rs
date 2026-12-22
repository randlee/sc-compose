use sc_compose_config::{ConfigWarning, LoadContext, SettingSource, load};
use std::path::Path;

fn context(root: &Path, home: Option<&Path>) -> LoadContext {
    LoadContext {
        workspace_root: root.canonicalize().unwrap(),
        workspace_display_root: None,
        current_dir: root.canonicalize().unwrap(),
        home: home.map(Path::to_path_buf),
        exe_dir: Some(root.join("bin")),
        environment: Vec::new(),
    }
}
fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
fn root_names(settings: &sc_compose_config::Settings) -> Vec<&str> {
    settings
        .allowed_roots
        .iter()
        .map(|root| root.name.as_str())
        .collect()
}

#[test]
fn data_dir_default_from_exe_dir() {
    let dir = tempfile::tempdir().unwrap();
    let settings = load(&context(dir.path(), Some(dir.path())));
    assert_eq!(
        settings.data_dir.unwrap(),
        dir.path().join("bin/../share/sc-compose")
    );
}

#[test]
fn fallible_defaults_are_none_without_process_paths() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(dir.path(), None);
    ctx.exe_dir = None;
    let settings = load(&ctx);
    assert!(settings.data_dir.is_none());
    assert!(settings.templates_dir.is_none());
    assert!(settings.warnings.is_empty());
}

#[test]
fn unreadable_project_config_uses_display_path_in_read_error() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(project.join("nested")).unwrap();
    std::fs::create_dir_all(project.join(".sc/sc-compose.toml")).unwrap();
    let display = project.join("nested/..");
    let mut ctx = context(&project, None);
    ctx.workspace_display_root = Some(display.clone());
    let expected_path = display.join(".sc").join("sc-compose.toml");
    let expected_message = sc_config::ConfigError::Read {
        path: expected_path.clone(),
        source: std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "configuration path is not a regular file",
        ),
    }
    .to_string();
    let settings = load(&ctx);
    assert!(settings.warnings.iter().any(|warning| matches!(warning,
        ConfigWarning::FileUnreadable { path, message } if path == &expected_path && message == &expected_message
    )), "{:?}", settings.warnings);
}

#[test]
fn defaults_and_named_layers_have_stable_precedence() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let project = dir.path().join("project");
    for path in [
        home.join("one"),
        home.join("two"),
        project.join("three"),
        project.join("local"),
        project.join("nested"),
    ] {
        std::fs::create_dir_all(path).unwrap();
    }
    write(
        &home.join(".sc/sc-compose.d/a.toml"),
        "[allowed_roots]\nshared = 'one'\n",
    );
    write(
        &home.join(".sc/sc-compose.d/z.toml"),
        "[allowed_roots]\nshared = 'two'\n",
    );
    write(
        &project.join(".sc/sc-compose.toml"),
        "[allowed_roots]\nshared = 'three'\n",
    );
    write(
        &project.join(".sc/sc-compose.local.toml"),
        "[allowed_roots]\nshared = 'local'\n",
    );
    let mut ctx = context(&project.join("nested"), Some(&home));
    ctx.environment.push((
        "SC_COMPOSE__ALLOWED_ROOTS__SHARED".into(),
        "../three".into(),
    ));
    let settings = load(&ctx);
    let root = settings
        .allowed_roots
        .iter()
        .find(|root| root.name == "shared")
        .unwrap();
    assert_eq!(root.path, project.join("three").canonicalize().unwrap());
    assert_eq!(
        root.source,
        SettingSource::Env("SC_COMPOSE__ALLOWED_ROOTS__SHARED".into())
    );
    let names = root_names(&settings);
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
}

#[test]
fn false_disables_lower_layer() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("root")).unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nshared = 'root'\n",
    );
    write(
        &dir.path().join(".sc/sc-compose.local.toml"),
        "[allowed_roots]\nshared = false\n",
    );
    assert!(!root_names(&load(&context(dir.path(), None))).contains(&"shared"));
}

#[test]
fn invalid_files_and_keys_warn_without_blocking_other_layers() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    write(&home.join(".sc/sc-compose.toml"), "[broken\n");
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "strict = true\n[allowed_roots]\nbad = 42\nmissing = 'absent'\n",
    );
    let settings = load(&context(dir.path(), Some(&home)));
    assert!(
        settings
            .warnings
            .iter()
            .any(|w| matches!(w, ConfigWarning::FileUnparsable { .. }))
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|w| matches!(w, ConfigWarning::UnknownKey { key, .. } if key == "strict"))
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|w| matches!(w, ConfigWarning::InvalidRoot { name, .. } if name == "bad"))
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|w| matches!(w, ConfigWarning::RootMissing { name, .. } if name == "missing"))
    );
    assert!(
        settings
            .skipped_roots()
            .iter()
            .any(|root| root.name == "missing" && root.reason.contains("does not exist"))
    );
}

#[test]
fn explicit_environment_overrides_file_paths() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "templates_dir = 'file-templates'\nlog_root = 'file-log'\n",
    );
    let mut ctx = context(dir.path(), Some(dir.path()));
    ctx.environment
        .push(("SC_COMPOSE_TEMPLATE_DIR".into(), "env-templates".into()));
    ctx.environment
        .push(("SC_LOG_ROOT".into(), "env-log".into()));
    let settings = load(&ctx);
    assert_eq!(
        settings.templates_dir.unwrap(),
        dir.path().canonicalize().unwrap().join("env-templates")
    );
    assert_eq!(settings.log_root, Path::new("env-log").to_path_buf());
}

#[test]
fn tilde_root_expands_against_context_home() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join("shared")).unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nshared = '~/shared'\n",
    );
    let settings = load(&context(dir.path(), Some(&home)));
    assert!(
        settings
            .allowed_roots
            .iter()
            .any(|root| root.name == "shared"
                && root.path == home.join("shared").canonicalize().unwrap())
    );
}

#[test]
fn non_directory_root_warns_and_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("file"), "x").unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nfile = 'file'\n",
    );
    let settings = load(&context(dir.path(), None));
    assert!(settings.warnings.iter().any(
        |warning| matches!(warning, ConfigWarning::RootNotFolder { name, .. } if name == "file")
    ));
    assert!(!root_names(&settings).contains(&"file"));
}

#[test]
fn invalid_override_warns_and_uses_default() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "templates_dir = 17\n",
    );
    let mut ctx = context(dir.path(), Some(dir.path()));
    // Windows derives its built-in templates directory from APPDATA.
    ctx.environment
        .push(("APPDATA".into(), dir.path().as_os_str().to_owned()));
    let settings = load(&ctx);
    assert_eq!(
        settings.templates_dir.unwrap(),
        dir.path().join(if cfg!(target_os = "macos") {
            "Library/Application Support/sc-compose/templates"
        } else if cfg!(windows) {
            "sc-compose/templates"
        } else {
            ".local/share/sc-compose/templates"
        })
    );
    assert!(settings.warnings.iter().any(|warning| matches!(warning, ConfigWarning::InvalidValue { key, .. } if key == "templates_dir")));
}

#[test]
fn non_toml_dropins_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.d/ignored.txt"),
        "not toml [",
    );
    let settings = load(&context(dir.path(), Some(dir.path())));
    assert!(settings.warnings.is_empty());
}

#[test]
fn environment_false_disables_named_root() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("allowed")).unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nshared = 'allowed'\n",
    );
    let mut ctx = context(dir.path(), None);
    ctx.environment
        .push(("SC_COMPOSE__ALLOWED_ROOTS__SHARED".into(), "false".into()));
    assert!(!root_names(&load(&ctx)).contains(&"shared"));
}

#[test]
fn missing_builtin_directories_are_skipped_silently() {
    let dir = tempfile::tempdir().unwrap();
    let settings = load(&context(dir.path(), Some(dir.path())));
    assert!(settings.allowed_roots.is_empty());
    assert!(settings.warnings.is_empty());
}

#[test]
fn existing_builtin_directories_are_canonical() {
    let dir = tempfile::tempdir().unwrap();
    let templates = dir.path().join("templates");
    let data = dir.path().join("data");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::create_dir_all(data.join("examples")).unwrap();
    let mut ctx = context(dir.path(), None);
    ctx.environment.push((
        "SC_COMPOSE_TEMPLATE_DIR".into(),
        templates.as_os_str().into(),
    ));
    ctx.environment
        .push(("SC_COMPOSE_DATA_DIR".into(), data.as_os_str().into()));
    let settings = load(&ctx);
    assert_eq!(
        root_names(&settings),
        ["sc-compose-examples", "sc-compose-templates"]
    );
    assert!(
        settings
            .allowed_roots
            .iter()
            .all(|root| root.path == root.path.canonicalize().unwrap())
    );
}

#[test]
fn log_root_default_uses_current_dir_not_workspace_root() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let cwd = dir.path().join("cwd");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&cwd).unwrap();
    let mut ctx = context(&work, None);
    ctx.current_dir = cwd.canonicalize().unwrap();
    assert_eq!(load(&ctx).log_root, ctx.current_dir.join(".sc-compose"));
}

#[test]
fn legacy_env_relative_paths_resolve_against_current_dir() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path().join("work");
    let cwd = dir.path().join("cwd");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&cwd).unwrap();
    let mut ctx = context(&work, None);
    ctx.current_dir = cwd.canonicalize().unwrap();
    ctx.environment
        .push(("SC_COMPOSE_TEMPLATE_DIR".into(), "templates".into()));
    ctx.environment
        .push(("SC_COMPOSE_DATA_DIR".into(), "data".into()));
    ctx.environment.push(("SC_LOG_ROOT".into(), "logs".into()));
    let settings = load(&ctx);
    assert_eq!(
        settings.templates_dir.unwrap(),
        ctx.current_dir.join("templates")
    );
    assert_eq!(settings.data_dir.unwrap(), ctx.current_dir.join("data"));
    assert_eq!(settings.log_root, Path::new("logs"));
}

#[test]
fn unreadable_file_warns_without_blocking_other_layers() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    std::fs::create_dir_all(home.join(".sc/sc-compose.toml")).unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "log_root = 'logs'\n",
    );
    let settings = load(&context(dir.path(), Some(&home)));
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| matches!(warning, ConfigWarning::FileUnreadable { .. }))
    );
    #[cfg(windows)]
    let expected = {
        use std::path::{Component, PathBuf, Prefix};

        let canonical = dir.path().canonicalize().unwrap();
        let mut components = canonical.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            panic!("canonical Windows path must have a prefix");
        };
        let mut display = match prefix.kind() {
            Prefix::VerbatimDisk(drive) => PathBuf::from(format!("{}:\\", char::from(drive))),
            Prefix::VerbatimUNC(server, share) => {
                let mut path = PathBuf::from(r"\\");
                path.push(server);
                path.push(share);
                path
            }
            _ => panic!("expected a canonical disk or UNC path"),
        };
        for component in components {
            if !matches!(component, Component::RootDir) {
                display.push(component.as_os_str());
            }
        }
        display.join("logs")
    };
    #[cfg(not(windows))]
    let expected = dir.path().canonicalize().unwrap().join("logs");
    assert_eq!(settings.log_root, expected);
}

#[test]
fn render_policy_keys_are_reported_as_unknown() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "strict = true\nunknown_var_mode = 'error'\njson_escape_mode = 'auto'\n",
    );
    let settings = load(&context(dir.path(), None));
    let keys = settings
        .warnings
        .iter()
        .filter_map(|warning| match warning {
            ConfigWarning::UnknownKey { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(keys, ["json_escape_mode", "strict", "unknown_var_mode"]);
}

#[cfg(unix)]
#[test]
fn non_unicode_optional_override_warns_and_uses_default() {
    use std::os::unix::ffi::OsStringExt;
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "log_root = 'configured'\n",
    );
    let mut ctx = context(dir.path(), None);
    ctx.environment.push((
        "SC_COMPOSE__LOG_ROOT".into(),
        std::ffi::OsString::from_vec(vec![0xff]),
    ));
    let settings = load(&ctx);
    assert_eq!(settings.log_root, ctx.current_dir.join(".sc-compose"));
    assert!(settings.warnings.iter().any(
        |warning| matches!(warning, ConfigWarning::InvalidValue { key, .. } if key == "log_root")
    ));
}

#[cfg(unix)]
#[test]
fn root_canonicalization_loop_reports_invalid_value_with_io_cause() {
    let dir = tempfile::tempdir().unwrap();
    let looping = dir.path().join("loop");
    std::os::unix::fs::symlink("loop", &looping).unwrap();
    let io_error = looping.canonicalize().unwrap_err();
    assert_ne!(io_error.kind(), std::io::ErrorKind::NotFound);
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nlooping = 'loop'\nmissing = 'absent'\n",
    );
    let settings = load(&context(dir.path(), None));
    assert!(settings.warnings.iter().any(|warning| matches!(warning,
        ConfigWarning::InvalidRoot { name, message, .. } if name == "looping" && message.contains(&io_error.to_string())
    )), "{:?}", settings.warnings);
    assert!(settings.warnings.iter().any(|warning| matches!(warning,
        ConfigWarning::RootMissing { name, .. } if name == "missing"
    )));
    assert!(!root_names(&settings).contains(&"looping"));
}

#[cfg(unix)]
#[test]
fn typed_allowed_root_preserves_symlink_parent_components() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let real = temp.path().join("real");
    std::fs::create_dir_all(real.join("nested")).unwrap();
    std::fs::create_dir_all(real.join("child")).unwrap();
    std::fs::create_dir_all(project.join("child")).unwrap();
    symlink(real.join("nested"), project.join("alias")).unwrap();
    let project = project.canonicalize().unwrap();
    write(
        &project.join(".sc/sc-compose.toml"),
        "[allowed_roots]\npeer = 'alias/../child'\n",
    );
    let settings = load(&context(&project, None));
    let peer = settings
        .allowed_roots
        .iter()
        .find(|root| root.name == "peer")
        .unwrap();
    assert_eq!(peer.path, real.join("child").canonicalize().unwrap());
    let expected = project.join("alias/../child");
    assert!(
        settings
            .allowed_roots
            .iter()
            .any(|root| root.display_path == expected)
    );
}

#[cfg(windows)]
#[test]
fn explicit_verbatim_workspace_path_stays_verbatim_in_source() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("workspace");
    write(
        &root.join(".sc/sc-compose.toml"),
        "[allowed_roots]\npeer = '.'\n",
    );
    let explicit = root.canonicalize().unwrap();
    assert!(explicit.to_string_lossy().starts_with(r"\\?\"));
    let settings = sc_compose_config::load_from(&explicit).unwrap();
    let peer = settings
        .allowed_roots
        .iter()
        .find(|root| root.name == "peer")
        .unwrap();
    assert_eq!(peer.display_path, explicit);
    assert!(peer.source.to_string().contains(r"\\?\"));
}

#[cfg(unix)]
#[test]
fn symlink_workspace_discovers_the_canonical_parent_project() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("real");
    let workspace = project.join("nested");
    let alias = temp.path().join("alias");
    std::fs::create_dir_all(&workspace).unwrap();
    std::fs::create_dir_all(project.join("peer")).unwrap();
    write(
        &project.join(".sc/sc-compose.toml"),
        "[allowed_roots]\npeer = 'peer'\n",
    );
    symlink(&workspace, &alias).unwrap();
    let mut ctx = context(&workspace, None);
    ctx.workspace_display_root = Some(alias);
    let settings = load(&ctx);
    let peer = settings
        .allowed_roots
        .iter()
        .find(|root| root.name == "peer")
        .expect("canonical parent project configuration must load");
    assert_eq!(peer.path, project.join("peer").canonicalize().unwrap());
}

#[test]
fn project_parse_warning_uses_presented_workspace_path() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let home = temp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    write(&project.join(".sc/sc-compose.toml"), "[allowed_roots\n");
    let mut ctx = context(&project, Some(&home));
    ctx.workspace_display_root = Some(project.clone());
    let settings = load(&ctx);
    let warning = settings
        .warnings
        .iter()
        .find_map(|warning| match warning {
            ConfigWarning::FileUnparsable { path, .. } => Some(path),
            _ => None,
        })
        .expect("parse warning");
    assert_eq!(warning, &project.join(".sc").join("sc-compose.toml"));
}

#[cfg(windows)]
#[test]
fn mixed_case_log_root_is_consistent_between_builtin_and_load() {
    let root = tempfile::tempdir().unwrap();
    let mut ctx = context(root.path(), None);
    ctx.environment
        .push(("sC_lOg_RoOt".into(), "chosen-logs".into()));
    let builtin = sc_compose_config::Settings::builtin(&ctx.current_dir, &ctx.environment);
    let loaded = load(&ctx);
    assert_eq!(builtin.log_root, Path::new("chosen-logs"));
    assert_eq!(loaded.log_root, builtin.log_root);
}

#[test]
fn invalid_root_displays_like_the_old_key_form() {
    let warning = ConfigWarning::InvalidRoot {
        name: "bad".into(),
        source: SettingSource::BuiltIn,
        message: "expected a path or false".into(),
    };
    assert_eq!(
        warning.to_string(),
        format!(
            "invalid allowed_roots.bad ({}): expected a path or false",
            SettingSource::BuiltIn
        )
    );
}

#[test]
fn skipped_roots_lists_an_invalid_root() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nbad = 3\n",
    );
    let settings = load(&context(dir.path(), None));
    assert!(
        settings
            .skipped_roots()
            .iter()
            .any(|root| root.name == "bad" && root.reason.contains("allowed_roots.bad"))
    );
}

#[test]
fn bare_allowed_roots_table_error_is_not_a_skipped_root() {
    let dir = tempfile::tempdir().unwrap();
    write(
        &dir.path().join(".sc/sc-compose.toml"),
        "allowed_roots = 3\n",
    );
    let settings = load(&context(dir.path(), None));
    assert!(settings.warnings.iter().any(|warning| matches!(
        warning,
        ConfigWarning::InvalidValue { key, .. } if key == "allowed_roots"
    )));
    assert!(settings.skipped_roots().is_empty());
}

#[test]
fn invalid_local_root_replaces_the_existing_project_root() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("shared")).unwrap();
    write(
        &directory.path().join(".sc/sc-compose.toml"),
        "[allowed_roots]\nshared = 'shared'\n",
    );
    let local = directory.path().join(".sc/sc-compose.local.toml");
    write(&local, "[allowed_roots]\nshared = 3\n");
    let mut ctx = context(directory.path(), None);
    ctx.workspace_display_root = Some(directory.path().to_path_buf());
    let settings = load(&ctx);
    assert!(
        !settings
            .allowed_roots
            .iter()
            .any(|root| root.name == "shared")
    );
    let warnings: Vec<_> = settings
        .warnings
        .iter()
        .filter(|warning| {
            matches!(
                warning, ConfigWarning::InvalidRoot { name, .. } if name == "shared"
            )
        })
        .collect();
    assert_eq!(warnings.len(), 1);
    assert!(
        matches!(warnings[0], ConfigWarning::InvalidRoot { source: SettingSource::Local(path), message, .. }
        if path == &local && message == "expected a path or false")
    );
    let skipped: Vec<_> = settings
        .skipped_roots()
        .into_iter()
        .filter(|root| root.name == "shared")
        .collect();
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].reason, warnings[0].to_string());
}

#[test]
fn lowercase_environment_root_names_follow_platform_case_rules() {
    let directory = tempfile::tempdir().unwrap();
    let shared = directory.path().join("shared");
    std::fs::create_dir(&shared).unwrap();
    let mut ctx = context(directory.path(), None);
    let name = "sc_compose__allowed_roots__shared";
    ctx.environment
        .push((name.into(), shared.as_os_str().to_owned()));
    let settings = load(&ctx);
    let roots: Vec<_> = settings
        .allowed_roots
        .iter()
        .filter(|root| root.name == "shared")
        .collect();
    assert_eq!(roots.len(), usize::from(cfg!(windows)));
    if cfg!(windows) {
        assert_eq!(roots[0].path, shared.canonicalize().unwrap());
        assert_eq!(roots[0].source, SettingSource::Env(name.to_owned()));
    }
    assert!(settings.warnings.is_empty());
}
