#[cfg(unix)]
#[test]
fn builtin_ignores_non_unicode_log_root() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::path::Path;

    let current_dir = Path::new("/workspace");
    let environment = vec![(
        sc_compose_config::LOG_ROOT_ENV.into(),
        OsString::from_vec(vec![0xff]),
    )];

    let settings = sc_compose_config::Settings::builtin(current_dir, &environment);

    assert_eq!(settings.log_root, current_dir.join(".sc-compose"));
}
