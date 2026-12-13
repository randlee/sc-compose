use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sc_compose_config::{Environment, load};
use tempfile::TempDir;

fn env(root: &Path) -> Environment {
    Environment {
        home: Some(root.join("home")),
        vars: Vec::new(),
        exe_dir: Some(root.join("bin")),
        current_dir: root.join("project"),
    }
}

fn write(root: &Path, name: &str, text: &str) {
    let path = root.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn dirs(root: &Path, names: &[&str]) {
    for name in names {
        std::fs::create_dir_all(root.join(name)).unwrap();
    }
}

fn get<'a>(
    roots: &'a sc_compose_config::EffectiveRoots,
    name: &str,
) -> &'a sc_compose_config::AllowedRoot {
    roots.roots.iter().find(|root| root.name == name).unwrap()
}

#[test]
fn named_layers_override_disable_and_discover_project_from_descendant() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &[
            "home",
            "bin",
            "project/child/deep",
            "one",
            "two",
            "three",
            "four",
            "five",
            "six",
        ],
    );
    write(
        root,
        "home/.sc/sc-compose.d/10-first.toml",
        "[allowed_roots]\nselected = '../one'\nremoved = '../one'\n",
    );
    write(
        root,
        "home/.sc/sc-compose.d/20-second.toml",
        "[allowed_roots]\nselected = '../two'\n",
    );
    write(root, "home/.sc/sc-compose.d/ignored.txt", "bad TOML");
    write(
        root,
        "home/.sc/sc-compose.toml",
        "[allowed_roots]\nselected = '../three'\n",
    );
    write(
        root,
        "home/.sc/sc-compose.local.toml",
        "[allowed_roots]\nselected = '../four'\n",
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nselected = '../five'\nremoved = false\n",
    );
    write(
        root,
        "project/.sc/sc-compose.local.toml",
        "[allowed_roots]\nselected = '../six'\n",
    );
    let mut environment = env(root);
    let without_env = load(&root.join("project/child/deep"), &environment);
    assert_eq!(
        get(&without_env.roots, "selected").path,
        root.join("six").canonicalize().unwrap()
    );
    assert!(
        get(&without_env.roots, "selected")
            .source
            .contains("sc-compose.local.toml")
    );
    assert!(
        !without_env
            .roots
            .roots
            .iter()
            .any(|entry| entry.name == "removed")
    );
    environment.vars.push((
        "SC_COMPOSE__ALLOWED_ROOTS__SELECTED".into(),
        root.join("one").into_os_string(),
    ));
    let with_env = load(&root.join("project/child"), &environment);
    let selected = get(&with_env.roots, "selected");
    assert_eq!(selected.path, root.join("one").canonicalize().unwrap());
    assert!(
        selected
            .source
            .contains("SC_COMPOSE__ALLOWED_ROOTS__SELECTED")
    );
}

#[test]
fn malformed_layer_unknown_keys_and_bad_paths_warn_without_stopping_others() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/ok", "project/.sc", "bin"]);
    write(root, "home/.sc/sc-compose.d/10-bad.toml", "[broken\n");
    write(
        root,
        "home/.sc/sc-compose.d/20-good.toml",
        "unexpected = 1\n[allowed_roots]\ngood = '~/ok'\nmissing = '~/missing'\nbad = 123\n",
    );
    let mut environment = env(root);
    environment.vars.push((
        "SC_COMPOSE__ALLOWED_ROOTS__RELATIVE".into(),
        "relative".into(),
    ));
    let settings = load(&root.join("project"), &environment);
    assert_eq!(
        get(&settings.roots, "good").path,
        root.join("home/ok").canonicalize().unwrap()
    );
    for needle in ["10-bad.toml", "unexpected", "missing", "bad", "RELATIVE"] {
        assert!(
            settings
                .warnings
                .iter()
                .any(|warning| warning.contains(needle)),
            "{needle}: {:?}",
            settings.warnings
        );
    }
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name == "missing")
    );
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name == "relative")
    );
    assert!(settings.roots.describe().contains("missing"));
}

#[test]
fn independent_layers_warn_per_file_and_keep_lower_scalar_under_table() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.toml",
        "unknown = 1\nbd_executable = 'lower-bd'\n",
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "unknown = 2\n[bd_executable]\nnested = 'ignored'\n",
    );
    write(
        root,
        "project/.sc/sc-compose.local.toml",
        "[allowed_roots]\n",
    );
    let settings = load(&root.join("project"), &env(root));
    assert_eq!(settings.bd_executable, Some(PathBuf::from("lower-bd")));
    let unknown: Vec<_> = settings
        .warnings
        .iter()
        .filter(|w| w.contains("unknown key unknown"))
        .collect();
    assert_eq!(unknown.len(), 2, "{:?}", settings.warnings);
    assert!(
        unknown
            .iter()
            .any(|w| w.contains("home/.sc/sc-compose.toml"))
    );
    assert!(
        unknown
            .iter()
            .any(|w| w.contains("project/.sc/sc-compose.toml"))
    );
    assert!(
        !settings
            .warnings
            .iter()
            .any(|w| w.contains("invalid allowed_roots key allowed_roots"))
    );
}

#[test]
fn file_overrides_feed_roots_and_existing_environment_variables_win() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &[
            "home",
            "project/.sc",
            "bin",
            "file-templates",
            "file-data/examples",
            "file-log",
            "env-templates",
            "env-data/examples",
            "env-log",
        ],
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "templates_dir = '../file-templates'\ndata_dir = '../file-data'\nlog_root = '../file-log'\nbd_executable = 'custom-bd'\n",
    );
    let mut environment = env(root);
    let file = load(&root.join("project"), &environment);
    assert_eq!(
        file.templates_dir,
        root.join("file-templates").canonicalize().unwrap()
    );
    assert_eq!(
        file.data_dir,
        root.join("file-data").canonicalize().unwrap()
    );
    assert_eq!(file.log_root, root.join("file-log").canonicalize().unwrap());
    assert_eq!(file.bd_executable, Some(PathBuf::from("custom-bd")));
    assert_eq!(
        get(&file.roots, "sc-compose-examples").path,
        root.join("file-data/examples").canonicalize().unwrap()
    );
    for (key, path) in [
        ("SC_COMPOSE_TEMPLATE_DIR", "env-templates"),
        ("SC_COMPOSE_DATA_DIR", "env-data"),
        ("SC_LOG_ROOT", "env-log"),
    ] {
        environment
            .vars
            .push((OsString::from(key), root.join(path).into_os_string()));
    }
    environment.vars.push((
        OsString::from("SC_COMPOSE__TEMPLATES_DIR"),
        root.join("ignored-templates").into_os_string(),
    ));
    let overridden = load(&root.join("project"), &environment);
    assert_eq!(overridden.templates_dir, root.join("env-templates"));
    assert_eq!(overridden.data_dir, root.join("env-data"));
    assert_eq!(overridden.log_root, root.join("env-log"));
    assert_eq!(
        get(&overridden.roots, "sc-compose-templates").path,
        overridden.templates_dir.canonicalize().unwrap()
    );
    assert_eq!(
        get(&overridden.roots, "sc-compose-examples").path,
        root.join("env-data/examples").canonicalize().unwrap()
    );
}

#[test]
fn home_is_not_loaded_again_as_project_and_bad_environment_warns() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/child", "home/ok", "bin", "project"]);
    write(
        root,
        "home/.sc/sc-compose.toml",
        "[allowed_roots]\ngood = 'ok'\n",
    );
    let mut environment = env(root);
    environment
        .vars
        .push(("SC_COMPOSE__ALLOWED_ROOTS____BAD".into(), "value".into()));
    let settings = load(&root.join("home/child"), &environment);
    assert_eq!(
        get(&settings.roots, "good").path,
        root.join("home/ok").canonicalize().unwrap()
    );
    assert_eq!(
        settings
            .roots
            .roots
            .iter()
            .filter(|entry| entry.name == "good")
            .count(),
        1
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("SC_COMPOSE__"))
    );
}

#[cfg(unix)]
#[test]
fn symlink_root_is_canonicalized() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "target", "bin"]);
    std::os::unix::fs::symlink(root.join("target"), root.join("link")).unwrap();
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nlink = '../link'\n",
    );
    let settings = load(&root.join("project"), &env(root));
    assert_eq!(
        get(&settings.roots, "link").path,
        root.join("target").canonicalize().unwrap()
    );
}

#[test]
fn sorted_dropins_merge_and_missing_or_non_directory_paths_are_skipped() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project", "bin", "one", "two"]);
    write(root, "regular-file", "not a folder");
    write(
        root,
        "home/.sc/sc-compose.d/z.toml",
        "[allowed_roots]\nchoice = '../two'\n",
    );
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\nchoice = '../one'\nfile = '../regular-file'\n",
    );
    let settings = load(&root.join("project"), &env(root));
    assert_eq!(
        get(&settings.roots, "choice").path,
        root.join("two").canonicalize().unwrap()
    );
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name == "file" && entry.reason.contains("not a directory"))
    );
}

#[test]
fn invalid_directory_override_falls_back_to_builtin_and_warns() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(
        root,
        "project/.sc/sc-compose.toml",
        "templates_dir = '../absent'\nlog_root = '../absent'\n",
    );
    let environment = env(root);
    let settings = load(&root.join("project"), &environment);
    assert_eq!(
        settings.log_root,
        environment.current_dir.join(".sc-compose")
    );
    for key in ["templates_dir", "log_root"] {
        assert!(
            settings
                .warnings
                .iter()
                .any(|warning| warning.contains(key) && warning.contains("sc-compose.toml"))
        );
    }
}

#[test]
fn unknown_home_skips_tilde_entries() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["project/.sc", "bin"]);
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nmissing_home = '~/thing'\n",
    );
    let mut environment = env(root);
    environment.home = None;
    let settings = load(&root.join("project"), &environment);
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name == "missing_home" && entry.reason.contains("home"))
    );
}

#[cfg(windows)]
#[test]
fn nested_directory_root_is_canonicalized_on_windows() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &["home", "project/.sc", "project/nested/target", "bin"],
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nnested = 'nested/target'\n",
    );
    let settings = load(&root.join("project"), &env(root));
    assert_eq!(
        get(&settings.roots, "nested").path,
        root.join("project/nested/target").canonicalize().unwrap()
    );
}

#[cfg(unix)]
#[test]
fn non_unicode_default_paths_do_not_panic() {
    use std::os::unix::ffi::OsStringExt;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["project", "bin"]);
    let home = root.join(OsString::from_vec(b"home-\xff".to_vec()));
    let mut environment = env(root);
    environment.home = Some(home);
    let settings = load(&root.join("project"), &environment);
    assert!(
        settings
            .templates_dir
            .starts_with(environment.home.as_ref().unwrap())
    );
    assert!(
        !settings
            .roots
            .roots
            .iter()
            .any(|entry| entry.name == "sc-compose-templates")
    );
}

#[test]
fn empty_bd_executable_is_skipped_with_source_warning() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(root, "project/.sc/sc-compose.toml", "bd_executable = ''\n");
    let settings = load(&root.join("project"), &env(root));
    assert_eq!(settings.bd_executable, None);
    assert!(
        settings.warnings.iter().any(|warning| {
            warning.contains("sc-compose.toml")
                && warning.contains("bd_executable")
                && warning.contains("empty path")
        }),
        "{:?}",
        settings.warnings
    );
}

#[test]
fn environment_bd_key_does_not_override_file_only_setting() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(
        root,
        "project/.sc/sc-compose.toml",
        "bd_executable = 'my-bd'\n",
    );
    let mut environment = env(root);
    environment
        .vars
        .push(("SC_COMPOSE__BD_EXECUTABLE".into(), "wrong".into()));
    assert_eq!(
        load(&root.join("project"), &environment).bd_executable,
        Some(PathBuf::from("my-bd"))
    );
}

#[cfg(windows)]
#[test]
fn describe_displays_canonical_disk_path_without_verbatim_prefix() {
    let roots = sc_compose_config::EffectiveRoots {
        roots: vec![sc_compose_config::AllowedRoot {
            name: "selected".into(),
            path: PathBuf::from(r"\\?\C:\allowed"),
            source: "test".into(),
        }],
        skipped: Vec::new(),
    };
    let description = roots.describe();
    assert!(!description.contains(r"\\?\"), "{description}");
    assert!(description.contains(r"C:\allowed"), "{description}");
}

#[cfg(windows)]
#[test]
fn allowed_roots_environment_prefix_is_case_insensitive_on_windows() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project", "bin", "allowed"]);
    let mut environment = env(root);
    environment.vars.push((
        "Sc_CoMpOsE__AlLoWeD_RoOtS__Selected".into(),
        root.join("allowed").into_os_string(),
    ));
    let settings = load(&root.join("project"), &environment);
    assert_eq!(
        get(&settings.roots, "selected").path,
        root.join("allowed").canonicalize().unwrap()
    );
}

#[cfg(windows)]
#[test]
fn non_unicode_windows_environment_suffix_still_warns() {
    use std::os::windows::ffi::OsStringExt;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project", "bin"]);
    let mut environment = env(root);
    let mut name = "Sc_Compose__Allowed_Roots__"
        .encode_utf16()
        .collect::<Vec<_>>();
    name.push(0xd800);
    environment
        .vars
        .push((OsString::from_wide(&name), "unused".into()));
    let settings = load(&root.join("project"), &environment);
    assert!(!settings.warnings.is_empty());
}

#[cfg(windows)]
#[test]
fn d5_environment_directory_names_are_case_insensitive_on_windows() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &[
            "home",
            "project",
            "bin",
            "lower-templates",
            "lower-data",
            "lower-log",
        ],
    );
    let mut environment = env(root);
    for (key, path) in [
        ("sc_compose_template_dir", "lower-templates"),
        ("sc_compose_data_dir", "lower-data"),
        ("sc_log_root", "lower-log"),
    ] {
        environment
            .vars
            .push((key.into(), root.join(path).into_os_string()));
    }

    let settings = load(&root.join("project"), &environment);

    assert_eq!(settings.templates_dir, root.join("lower-templates"));
    assert_eq!(settings.data_dir, root.join("lower-data"));
    assert_eq!(settings.log_root, root.join("lower-log"));
}

#[test]
fn tilde_component_resolves_home_and_nested_paths() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/ok", "project/.sc", "bin"]);
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nhome = '~'\nnested = '~/ok'\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert_eq!(
        get(&settings.roots, "home").path,
        root.join("home").canonicalize().unwrap()
    );
    assert_eq!(
        get(&settings.roots, "nested").path,
        root.join("home/ok").canonicalize().unwrap()
    );
}

#[cfg(unix)]
#[test]
fn non_unicode_environment_warns_without_discarding_file_roots() {
    use std::os::unix::ffi::OsStringExt;
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "home/ok", "project", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.toml",
        "[allowed_roots]\ngood = '~/ok'\n",
    );
    let mut environment = env(root);
    environment.vars.push((
        OsString::from_vec(b"SC_COMPOSE__ALLOWED_ROOTS__\xff".to_vec()),
        "value".into(),
    ));
    let settings = load(&root.join("project"), &environment);
    assert_eq!(
        get(&settings.roots, "good").path,
        root.join("home/ok").canonicalize().unwrap()
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("SC_COMPOSE__"))
    );
}

#[test]
fn explicit_environment_directories_can_be_created_later() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project", "bin"]);
    let mut environment = env(root);
    for (key, path) in [
        ("SC_COMPOSE_TEMPLATE_DIR", "new/templates"),
        ("SC_COMPOSE_DATA_DIR", "new/data"),
        ("SC_LOG_ROOT", "new/logs"),
    ] {
        environment
            .vars
            .push((key.into(), root.join(path).into_os_string()));
    }
    let settings = load(&root.join("project"), &environment);
    assert_eq!(settings.templates_dir, root.join("new/templates"));
    assert_eq!(settings.data_dir, root.join("new/data"));
    assert_eq!(settings.log_root, root.join("new/logs"));
}

#[test]
fn missing_builtin_roots_are_silent_but_configured_roots_warn() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nmissing = '../absent'\n",
    );
    let settings = load(&root.join("project"), &env(root));
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name == "missing")
    );
    assert!(
        !settings
            .roots
            .skipped
            .iter()
            .any(|entry| entry.name.starts_with("sc-compose-"))
    );
    assert!(
        !settings
            .warnings
            .iter()
            .any(|warning| warning.contains("sc-compose-examples")
                || warning.contains("sc-compose-templates"))
    );
}

#[test]
fn fuzz_bp_1213_001_empty_dropin_root_does_not_grant_home() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "bin"]);
    write(root, "home/secret.md", "HOMESECRET\n");
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\nx = ''\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert!(settings.roots.roots.is_empty(), "{:?}", settings.roots);
    assert!(settings.roots.skipped.iter().any(|entry| entry.name == "x"
        && entry.source.contains("a.toml")
        && entry.reason.contains("empty")));
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("allowed_roots.x")
                && warning.contains("a.toml")
                && warning.contains("empty"))
    );
}

#[test]
fn fuzz_bp_1213_002_scalar_root_map_keeps_earlier_named_roots() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "out", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\nout = '../out'\n",
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "allowed_roots = 'x'\nbd_executable = 'custom-bd'\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert_eq!(settings.roots.roots.len(), 1, "{:?}", settings.roots);
    let retained = get(&settings.roots, "out");
    assert_eq!(retained.path, root.join("out").canonicalize().unwrap());
    assert!(retained.source.contains("a.toml"));
    assert_eq!(settings.bd_executable, None);
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("allowed_roots")
                && warning.contains("project")
                && warning.contains("sc-compose.toml"))
    );
}

#[test]
fn scalar_root_map_between_valid_layers_does_not_erase_lower_roots() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home", "project/.sc", "one", "two", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\none = '../one'\n",
    );
    write(root, "home/.sc/sc-compose.toml", "allowed_roots = 'x'\n");
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\ntwo = '../two'\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert_eq!(settings.roots.roots.len(), 2, "{:?}", settings.roots);
    assert_eq!(
        get(&settings.roots, "one").path,
        root.join("one").canonicalize().unwrap()
    );
    assert_eq!(
        get(&settings.roots, "two").path,
        root.join("two").canonicalize().unwrap()
    );
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("allowed_roots")
                && warning.contains("home")
                && warning.contains("sc-compose.toml"))
    );
}

#[test]
fn fuzz_bp_1214_003_bad_later_entry_keeps_earlier_root_and_neighbor() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/r1", "project/.sc", "neighbor", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\na = '~/r1'\n",
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\na = ''\nneighbor = '../neighbor'\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert_eq!(
        get(&settings.roots, "a").path,
        root.join("home/r1").canonicalize().unwrap()
    );
    assert!(get(&settings.roots, "a").source.contains("a.toml"));
    assert_eq!(
        get(&settings.roots, "neighbor").path,
        root.join("neighbor").canonicalize().unwrap()
    );
    assert!(settings.roots.skipped.iter().any(|entry| entry.name == "a"
        && entry.source.contains("project")
        && entry.reason == "empty path"));
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("allowed_roots.a")
                && warning.contains("project")
                && warning.contains("empty path"))
    );
}

#[test]
fn invalid_environment_root_keeps_file_root_and_reports_skipped_entry() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/r1", "project/.sc", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.toml",
        "[allowed_roots]\na = '~/r1'\n",
    );
    let mut environment = env(root);
    environment
        .vars
        .push(("SC_COMPOSE__ALLOWED_ROOTS__A".into(), "relative".into()));
    let settings = load(&root.join("project"), &environment);
    let retained = get(&settings.roots, "a");
    assert_eq!(retained.path, root.join("home/r1").canonicalize().unwrap());
    assert!(retained.source.contains("sc-compose.toml"));
    assert!(settings.roots.skipped.iter().any(|entry| entry.name == "a"
        && entry.source.contains("SC_COMPOSE__ALLOWED_ROOTS__A")));
    assert!(
        settings
            .warnings
            .iter()
            .any(|warning| warning.contains("allowed_roots.a")
                && warning.contains("SC_COMPOSE__ALLOWED_ROOTS__A"))
    );
}

#[test]
fn bad_entry_after_explicit_disable_does_not_restore_older_root() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(root, &["home/r1", "project/.sc", "bin"]);
    write(
        root,
        "home/.sc/sc-compose.d/a.toml",
        "[allowed_roots]\na = '~/r1'\n",
    );
    write(
        root,
        "home/.sc/sc-compose.toml",
        "[allowed_roots]\na = false\n",
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\na = ''\n",
    );

    let settings = load(&root.join("project"), &env(root));

    assert!(!settings.roots.roots.iter().any(|entry| entry.name == "a"));
    assert!(settings.roots.skipped.iter().any(|entry| entry.name == "a"
        && entry.source.contains("project")
        && entry.reason == "empty path"));
}

#[test]
fn empty_directory_overrides_do_not_grant_current_directory_roots() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &[
            "home",
            "project/.sc",
            "other/examples",
            "bin",
            "safe-templates",
            "safe-data/examples",
            "safe-log",
        ],
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "templates_dir = '../safe-templates'\ndata_dir = '../safe-data'\nlog_root = '../safe-log'\n",
    );
    let mut environment = env(root);
    environment.current_dir = root.join("other");
    for name in [
        "SC_COMPOSE_TEMPLATE_DIR",
        "SC_COMPOSE_DATA_DIR",
        "SC_LOG_ROOT",
    ] {
        environment.vars.push((name.into(), OsString::new()));
    }
    let settings = load(&root.join("project"), &environment);
    assert_eq!(
        settings.templates_dir,
        root.join("safe-templates").canonicalize().unwrap()
    );
    assert_eq!(
        settings.data_dir,
        root.join("safe-data").canonicalize().unwrap()
    );
    assert_eq!(
        settings.log_root,
        root.join("safe-log").canonicalize().unwrap()
    );
    assert!(
        !settings
            .roots
            .paths()
            .contains(&root.join("other").canonicalize().unwrap())
    );
    assert!(
        !settings
            .roots
            .paths()
            .contains(&root.join("other/examples").canonicalize().unwrap())
    );
}

#[test]
fn builtin_roots_keep_order_provenance_and_override_fallback() {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    dirs(
        root,
        &[
            "home",
            "project/.sc",
            "bin",
            "templates",
            "data/examples",
            "extra",
        ],
    );
    let mut environment = env(root);
    environment.vars.push((
        "SC_COMPOSE_TEMPLATE_DIR".into(),
        root.join("templates").into_os_string(),
    ));
    environment.vars.push((
        "SC_COMPOSE_DATA_DIR".into(),
        root.join("data").into_os_string(),
    ));
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\na = '../extra'\nsc-compose-templates = ''\nz = '../extra'\n",
    );
    let settings = load(&root.join("project"), &environment);
    let names: Vec<_> = settings
        .roots
        .roots
        .iter()
        .map(|root| root.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["a", "sc-compose-examples", "sc-compose-templates", "z"]
    );
    for name in ["sc-compose-examples", "sc-compose-templates"] {
        assert_eq!(get(&settings.roots, name).source, "default sc-compose");
    }
    assert!(
        settings
            .roots
            .skipped
            .iter()
            .any(|row| row.name == "sc-compose-templates" && row.reason == "empty path")
    );
    write(
        root,
        "project/.sc/sc-compose.toml",
        "[allowed_roots]\nsc-compose-templates = false\n",
    );
    let settings = load(&root.join("project"), &environment);
    assert!(
        !settings
            .roots
            .roots
            .iter()
            .any(|row| row.name == "sc-compose-templates")
    );
    assert_eq!(
        get(&settings.roots, "sc-compose-examples").source,
        "default sc-compose"
    );
}
