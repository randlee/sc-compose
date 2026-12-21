#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

#[test]
fn plain_validate_prints_every_recovery_hint_the_json_carries() {
    let root = temp_root("hint-validate");
    write_file(&root.join("t.md"), "{{ x }}");

    let json_output = sc_compose()
        .current_dir(&root)
        .args(["validate", "--file", "t.md", "--json"])
        .run();
    let plain_output = sc_compose()
        .current_dir(&root)
        .args(["validate", "--file", "t.md"])
        .run();

    let value = support::parse_stdout(&json_output);
    let hints = value["diagnostics"]
        .as_array()
        .expect("diagnostics array")
        .iter()
        .flat_map(|diagnostic| {
            diagnostic["hints"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(serde_json::Value::as_str)
        })
        .collect::<Vec<_>>();
    assert!(!hints.is_empty(), "{value}");

    let plain = String::from_utf8_lossy(&plain_output.stdout);
    for hint in hints {
        assert!(plain.contains(&format!("recovery: {hint}")), "{plain}");
    }
}

#[test]
fn plain_error_prints_every_cause_the_json_carries() {
    let root = temp_root("cause-text");
    write_file(&root.join("r.md"), "{{ raise_exception('boom') }}");
    let plain = sc_compose()
        .current_dir(&root)
        .args(["render", "--file", "r.md"])
        .run();
    let json = sc_compose()
        .current_dir(&root)
        .args(["render", "--file", "r.md", "--json"])
        .run();
    assert_eq!(plain.status.code(), json.status.code());
    assert!(!plain.status.success());
    let document = support::parse_stdout(&json);
    let text = String::from_utf8(plain.stderr).unwrap();
    let printed: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("caused by: "))
        .collect();
    let expected: Vec<_> = document["diagnostics"][0]["cause"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cause| cause["message"].as_str().unwrap())
        .collect();
    assert_eq!(expected, ["template raised an exception"]);
    assert_eq!(printed, expected);
}

#[test]
fn allowed_roots_block_follows_the_json_details_and_precedes_recovery() {
    let directory = temp_root("human-roots");
    let root = directory.join("workspace");
    std::fs::create_dir_all(root.join("extra")).unwrap();
    write_file(&directory.join("denied.j2"), "secret");
    write_file(&root.join("entry.j2"), "@<../denied.j2>\n");
    write_file(
        &root.join(".sc/sc-compose.toml"),
        "[allowed_roots]\nextra = 'extra'\nmissing = 'missing'\ninvalid = 3\n",
    );
    let json = sc_compose()
        .current_dir(&root)
        .args(["render", "--file", "entry.j2", "--root", ".", "--json"])
        .run();
    let plain = sc_compose()
        .current_dir(&root)
        .args(["render", "--file", "entry.j2", "--root", "."])
        .run();
    assert_eq!(plain.status.code(), json.status.code());
    assert!(!plain.status.success());
    let document = support::parse_stdout(&json);
    let details = &document["diagnostics"][0]["details"];
    let roots = details["allowed_roots"].as_array().unwrap();
    let skipped = details["skipped_roots"].as_array().unwrap();
    assert!(!roots.is_empty());
    assert_eq!(skipped.len(), 2);
    let expected: Vec<_> = roots
        .iter()
        .map(|root| {
            let name = root["name"]
                .as_str()
                .map(|name| format!("{name}: "))
                .unwrap_or_default();
            let source = root["source"]
                .as_str()
                .map(|source| format!(" ({source})"))
                .unwrap_or_default();
            format!("{name}{}{source}", root["path"].as_str().unwrap())
        })
        .chain(
            skipped
                .iter()
                .map(|root| format!("{}, skipped", root["reason"].as_str().unwrap())),
        )
        .collect();
    let text = String::from_utf8(plain.stderr).unwrap();
    let lines: Vec<_> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| *line == "Allowed roots:")
        .unwrap();
    let recovery = lines
        .iter()
        .position(|line| line.starts_with("recovery: "))
        .unwrap();
    assert!(start < recovery, "{text}");
    assert_eq!(&lines[start + 1..start + 1 + expected.len()], expected);
    assert_eq!(text.matches("Allowed roots:").count(), 1);
}
