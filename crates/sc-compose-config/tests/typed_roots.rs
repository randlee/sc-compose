use sc_compose_config::{ConfigWarning, SettingSource, Settings};

#[test]
fn load_from_returns_io_error_with_path() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing");
    let error = sc_compose_config::load_from(&missing).unwrap_err();
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["path"], serde_json::json!(missing));
    assert_eq!(document["cause"][0]["kind"], "NotFound");
    assert_eq!(
        document["hints"],
        serde_json::json!([sc_error::standard::ERR_IO.hint()])
    );
    assert!(
        std::error::Error::source(&error)
            .unwrap()
            .is::<std::io::Error>()
    );
}

#[test]
fn skipped_roots_lists_the_skipped_warnings() {
    let directory = tempfile::tempdir().unwrap();
    let mut settings = Settings::builtin(directory.path(), &[]);
    settings.warnings = vec![
        ConfigWarning::RootMissing {
            name: "missing".into(),
            path: "missing".into(),
            source: SettingSource::BuiltIn,
        },
        ConfigWarning::RootNotFolder {
            name: "file".into(),
            path: "file".into(),
            source: SettingSource::BuiltIn,
        },
        ConfigWarning::InvalidRoot {
            name: "invalid".into(),
            source: SettingSource::BuiltIn,
            message: "not a path".into(),
        },
        ConfigWarning::InvalidValue {
            key: "allowed_roots.legacy".into(),
            source: SettingSource::BuiltIn,
            message: "not a path".into(),
        },
        ConfigWarning::InvalidValue {
            key: "log_root".into(),
            source: SettingSource::BuiltIn,
            message: "not a path".into(),
        },
        ConfigWarning::UnknownKey {
            key: "other".into(),
            source: SettingSource::BuiltIn,
        },
    ];
    let skipped = settings.skipped_roots();
    assert_eq!(
        skipped
            .iter()
            .map(|root| root.name.as_str())
            .collect::<Vec<_>>(),
        ["missing", "file", "invalid", "legacy"]
    );
    for (root, warning) in skipped.iter().zip(&settings.warnings) {
        assert_eq!(root.reason, warning.to_string());
    }
}

#[test]
fn load_workspace_from_rejects_a_regular_file_with_its_path_and_cause() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let error = sc_compose_config::load_workspace_from(file.path()).unwrap_err();
    let expected = sc_error::Error::io(
        file.path(),
        std::io::Error::new(
            std::io::ErrorKind::NotADirectory,
            "working directory is not a directory",
        ),
    );
    assert_eq!(error.to_json(), expected.to_json());
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["path"], serde_json::json!(file.path()));
    assert_eq!(
        document["hints"],
        serde_json::json!([sc_error::standard::ERR_IO.hint()])
    );
    let cause = std::error::Error::source(&error)
        .unwrap()
        .downcast_ref::<std::io::Error>()
        .unwrap();
    assert_eq!(cause.kind(), std::io::ErrorKind::NotADirectory);
    assert_eq!(cause.to_string(), "working directory is not a directory");
    assert_eq!(cause.raw_os_error(), None);
}

#[test]
fn load_workspace_from_missing_directory_keeps_the_native_io_document() {
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing");
    let source = std::fs::metadata(&missing).unwrap_err();
    let expected = sc_error::Error::io(&missing, source);
    let error = sc_compose_config::load_workspace_from(&missing).unwrap_err();
    assert_eq!(error.to_json(), expected.to_json());
    assert_eq!(error.code(), sc_error::standard::ERR_IO);
    let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
    assert_eq!(document["details"]["path"], serde_json::json!(missing));
    assert_eq!(
        document["hints"],
        serde_json::json!([sc_error::standard::ERR_IO.hint()])
    );
    assert_eq!(
        std::error::Error::source(&error)
            .unwrap()
            .downcast_ref::<std::io::Error>()
            .unwrap()
            .kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
fn load_from_keeps_accepting_a_canonical_regular_file() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let canonical = file.path().canonicalize().unwrap();
    sc_compose_config::load_from(&canonical).expect("load_from continues accepting file paths");
}
