use sc_compose_config::{ConfigWarning, SettingSource};
use sc_error::Severity;

#[test]
fn warning_codes_are_the_six_wires() {
    let source = SettingSource::BuiltIn;
    let warnings = [
        (
            ConfigWarning::FileUnparsable {
                path: "config.toml".into(),
                line: 1,
                column: 2,
                message: "invalid".into(),
            },
            "WARN_CONFIG_FILE_UNPARSABLE",
        ),
        (
            ConfigWarning::FileUnreadable {
                path: "config.toml".into(),
                message: "denied".into(),
            },
            "WARN_CONFIG_FILE_UNREADABLE",
        ),
        (
            ConfigWarning::UnknownKey {
                key: "unknown".into(),
                source: source.clone(),
            },
            "WARN_CONFIG_UNKNOWN_KEY",
        ),
        (
            ConfigWarning::RootMissing {
                name: "templates".into(),
                path: "templates".into(),
                source: source.clone(),
            },
            "WARN_CONFIG_ROOT_MISSING",
        ),
        (
            ConfigWarning::RootNotFolder {
                name: "templates".into(),
                path: "templates".into(),
                source: source.clone(),
            },
            "WARN_CONFIG_ROOT_NOT_FOLDER",
        ),
        (
            ConfigWarning::InvalidRoot {
                name: "bad".into(),
                source: source.clone(),
                message: "x".into(),
            },
            "WARN_CONFIG_INVALID_VALUE",
        ),
        (
            ConfigWarning::InvalidValue {
                key: "log_root".into(),
                source,
                message: "invalid path".into(),
            },
            "WARN_CONFIG_INVALID_VALUE",
        ),
    ];

    for (warning, expected) in warnings {
        assert_eq!(warning.code().wire(), expected);
    }
}

#[test]
fn codes_all_has_six_unique_rows() {
    let wires: std::collections::HashSet<_> = sc_compose_config::codes::ALL
        .iter()
        .map(|code| code.wire())
        .collect();
    assert_eq!(sc_compose_config::codes::ALL.len(), 6);
    assert_eq!(wires.len(), 6);
    assert!(sc_compose_config::codes::ALL.iter().all(|code| {
        code.class() == sc_compose_config::codes::NOTICE
            && code.severity() == Severity::Warning
            && code.message() == "{detail}"
            && !code.hint().is_empty()
    }));
}

#[test]
fn config_rows_are_in_the_registry() {
    let registry = include_str!("../../../docs/error-code-registry.md");
    for code in sc_compose_config::codes::ALL {
        let prefix = format!("| `{}` |", code.wire());
        let row = registry
            .lines()
            .find(|line| line.starts_with(&prefix))
            .unwrap_or_else(|| panic!("{} is missing from the error-code registry", code.wire()));
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        assert_eq!(cells[2].trim_matches('`'), code.class().name(), "{row}");
    }
}
