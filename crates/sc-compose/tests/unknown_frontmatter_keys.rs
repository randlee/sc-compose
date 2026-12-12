mod support;

use support::*;

#[test]
fn first_block_unknown_key_warns_in_cli_without_changing_exit_or_render_bytes() {
    let root = temp_root("unknown-frontmatter-key-cli");
    write_file(
        &root.join("known.md.j2"),
        "---\nmetadata: {examples: []}\n---\nHello\n",
    );
    write_file(
        &root.join("unknown.md.j2"),
        "---\nmetadata: {examples: []}\nexamples: [{name: Ada}]\n---\nHello\n",
    );
    for command in ["validate", "render"] {
        for strict in [false, true] {
            for json in [false, true] {
                let outputs = ["known.md.j2", "unknown.md.j2"].map(|file| {
                    let mut cli = sc_compose();
                    cli.args([command, "--mode", "file", "--root"])
                        .arg(&root)
                        .args(["--file", file]);
                    if strict {
                        cli.arg("--strict");
                    }
                    if json {
                        cli.arg("--json");
                    }
                    cli.output().unwrap()
                });
                let [known, unknown] = outputs;
                assert!(known.status.success(), "{known:?}");
                assert_eq!(unknown.status.code(), known.status.code(), "{unknown:?}");
                if json {
                    let baseline = parse_stdout(&known);
                    let value = parse_stdout(&unknown);
                    assert_eq!(baseline["diagnostics"], serde_json::json!([]));
                    let diagnostics = value["diagnostics"].as_array().unwrap();
                    assert_eq!(diagnostics.len(), 1, "{value}");
                    assert_eq!(
                        diagnostics[0]["code"],
                        "WARN_CONFIG_UNKNOWN_FRONTMATTER_KEY"
                    );
                    assert_eq!(diagnostics[0]["severity"], "warning");
                    let message = diagnostics[0]["message"].as_str().unwrap();
                    assert!(message.contains("examples") && message.contains("metadata"));
                    if command == "render" {
                        for key in ["body", "bytes_written", "output_path"] {
                            assert_eq!(value["payload"][key], baseline["payload"][key]);
                        }
                    }
                } else {
                    if command == "validate" {
                        let warning = String::from_utf8_lossy(&unknown.stdout);
                        assert!(
                            warning.contains("examples") && warning.contains("metadata"),
                            "{unknown:?}"
                        );
                    }
                    if command == "render" {
                        assert_eq!(unknown.stdout, known.stdout);
                    }
                }
            }
        }
    }
}
