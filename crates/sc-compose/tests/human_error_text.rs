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
