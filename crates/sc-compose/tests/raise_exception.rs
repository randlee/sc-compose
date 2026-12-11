#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

#[test]
fn raised_exception_has_location_for_render_and_checked_validation() {
    let root = temp_root("raised-exception").canonicalize().unwrap();
    write_file(&root.join("main.md.j2"), "before\n@<child.md.j2>\n");
    write_file(
        &root.join("child.md.j2"),
        "child\n{{ raise_exception('halt here') }}\n",
    );
    for command in ["render", "validate"] {
        let mut cli = sc_compose();
        cli.args([command, "--mode", "file", "--root"])
            .arg(&root)
            .args(["--file", "main.md.j2", "--strict", "--json"]);
        if command == "validate" {
            cli.arg("--check-render");
        }
        let output = cli.output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let diagnostic = json["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["code"] == "ERR_RENDER_RAISED")
            .unwrap_or_else(|| panic!("{json}"));
        assert!(
            diagnostic["message"]
                .as_str()
                .unwrap()
                .contains("halt here"),
            "{json}"
        );
        assert_eq!(
            diagnostic["path"],
            root.join("child.md.j2").display().to_string()
        );
        assert_eq!(diagnostic["line"], 2);
        assert!(
            !json["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "ERR_VAL_UNDECLARED_TOKEN"),
            "{json}"
        );
    }
}
