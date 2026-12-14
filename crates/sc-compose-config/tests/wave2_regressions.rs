use std::path::Path;

use sc_compose_config::{ConfigWarning, LoadContext, load};

fn context(root: &Path, home: Option<&Path>) -> LoadContext {
    LoadContext {
        workspace_root: root.canonicalize().unwrap(),
        workspace_display_root: None,
        current_dir: Some(root.canonicalize().unwrap()),
        home: home.map(Path::to_path_buf),
        exe_dir: Some(root.join("bin")),
        environment: Vec::new(),
    }
}

#[test]
fn empty_legacy_path_overrides_warn_and_keep_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(dir.path(), Some(dir.path()));
    let defaults = load(&ctx);
    for key in [
        "SC_COMPOSE_TEMPLATE_DIR",
        "SC_COMPOSE_DATA_DIR",
        "SC_LOG_ROOT",
    ] {
        ctx.environment.push((key.into(), "".into()));
    }
    let result = load(&ctx);
    assert_eq!(result.templates_dir, defaults.templates_dir);
    assert_eq!(result.data_dir, defaults.data_dir);
    assert_eq!(result.log_root, defaults.log_root);
    for key in ["templates_dir", "data_dir", "log_root"] {
        assert!(result.warnings.iter().any(|warning| matches!(warning, ConfigWarning::InvalidValue { key: actual, .. } if actual == key)), "missing warning for {key}");
    }
}

#[test]
fn unreadable_dropin_directory_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let sc = dir.path().join(".sc");
    std::fs::create_dir(&sc).unwrap();
    let dropins = sc.join("sc-compose.d");
    std::fs::write(&dropins, "not a directory").unwrap();
    let result = load(&context(dir.path(), Some(dir.path())));
    assert!(result.warnings.iter().any(
        |warning| matches!(warning, ConfigWarning::FileUnreadable { path, .. } if path == &dropins)
    ));
}

#[test]
fn home_config_is_not_read_again_as_project() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    std::fs::create_dir(home.join(".sc")).unwrap();
    std::fs::write(home.join(".sc/sc-compose.toml"), "unexpected = true\n").unwrap();
    let project = home.join("child");
    std::fs::create_dir(&project).unwrap();
    let settings = load(&context(&project, Some(home)));
    assert_eq!(settings.warnings.iter().filter(|warning| matches!(warning, ConfigWarning::UnknownKey { key, .. } if key == "unexpected")).count(), 1);
}

#[test]
fn home_nearest_project_does_not_fall_through_to_an_older_ancestor() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path();
    let home = parent.join("home");
    let project = home.join("child");
    std::fs::create_dir_all(parent.join(".sc")).unwrap();
    std::fs::create_dir_all(home.join(".sc")).unwrap();
    std::fs::create_dir(&project).unwrap();
    std::fs::write(parent.join(".sc/sc-compose.toml"), "distant = true\n").unwrap();
    std::fs::write(home.join(".sc/sc-compose.toml"), "home_only = true\n").unwrap();
    let settings = load(&context(&project, Some(&home)));
    let unknown = settings
        .warnings
        .iter()
        .filter_map(|warning| match warning {
            ConfigWarning::UnknownKey { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(unknown, ["home_only"]);
}

#[cfg(unix)]
#[test]
fn non_unicode_legacy_overrides_warn_and_keep_defaults() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = tempfile::tempdir().unwrap();
    let mut ctx = context(dir.path(), Some(dir.path()));
    let defaults = load(&ctx);
    for key in [
        "SC_COMPOSE_TEMPLATE_DIR",
        "SC_COMPOSE_DATA_DIR",
        "SC_LOG_ROOT",
    ] {
        ctx.environment
            .push((key.into(), OsString::from_vec(vec![0xff])));
    }
    let result = load(&ctx);
    assert_eq!(result.templates_dir, defaults.templates_dir);
    assert_eq!(result.data_dir, defaults.data_dir);
    assert_eq!(result.log_root, defaults.log_root);
    for key in ["templates_dir", "data_dir", "log_root"] {
        assert!(result.warnings.iter().any(|warning| matches!(warning, ConfigWarning::InvalidValue { key: actual, .. } if actual == key)));
    }
}
