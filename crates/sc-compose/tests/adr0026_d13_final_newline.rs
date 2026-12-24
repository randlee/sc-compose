//! ADR-0026 D13: retain exactly the expanded template's final line break.
#[path = "support/mod.rs"]
mod support;
use support::{ScComposeCommand, temp_root, write_file};

#[test]
fn final_newline_follows_expanded_template_in_file_and_stdout() {
    let root = temp_root("adr0026-d13-final-newline");
    for frontmatter in [false, true] {
        for (name, body, selected, file, stdout) in [
            ("none", "x", false, "x", "x\n"),
            ("lf", "x\n", false, "x\n", "x\n"),
            ("extra", "x\n\n\n", false, "x\n", "x\n"),
            ("crlf", "x\r\n", false, "x\r\n", "x\r\n"),
            (
                "block-lf-true",
                "{% if q %}x{% endif %}\n",
                true,
                "x\n",
                "x\n",
            ),
            (
                "block-lf-false",
                "{% if q %}x{% endif %}\n",
                false,
                "",
                "\n",
            ),
            (
                "block-crlf-true",
                "{% if q %}x{% endif %}\r\n",
                true,
                "x\r\n",
                "x\r\n",
            ),
            (
                "block-crlf-false",
                "{% if q %}x{% endif %}\r\n",
                false,
                "",
                "\n",
            ),
            ("include", "@<child.md>", false, "x\n", "x\n"),
        ] {
            let source = format!(
                "{}{}",
                if frontmatter {
                    "---\nmetadata: {}\n---\n"
                } else {
                    ""
                },
                body
            );
            write_file(&root.join("template.j2"), &source);
            write_file(&root.join("child.md"), "x\n");
            let mut cmd = ScComposeCommand::render_file(&root, "template.j2");
            if selected {
                cmd.args(["--var", "q=true"]);
            }
            let output = cmd.run();
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                output.stdout,
                stdout.as_bytes(),
                "{name} frontmatter={frontmatter} stdout"
            );
            let path = root.join("out.txt");
            let mut cmd = ScComposeCommand::render_file(&root, "template.j2");
            if selected {
                cmd.args(["--var", "q=true"]);
            }
            let output = cmd.arg("--output").arg(&path).run();
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                std::fs::read(&path).unwrap(),
                file.as_bytes(),
                "{name} frontmatter={frontmatter} file"
            );
            let mut cmd = ScComposeCommand::render_file(&root, "template.j2");
            if selected {
                cmd.args(["--var", "q=true"]);
            }
            let output = cmd.arg("--json").run();
            assert!(
                output.status.success(),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let envelope: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                envelope["payload"]["body"], file,
                "{name} frontmatter={frontmatter} JSON"
            );
        }
    }
}

#[test]
fn text_dry_run_prints_one_final_line_break() {
    let root = temp_root("adr0026-d13-dry-run");
    write_file(&root.join("template.j2"), "x\n\n");
    let output = ScComposeCommand::render_file(&root, "template.j2")
        .arg("--dry-run")
        .run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.ends_with(b"\nx\n"), "{:?}", output.stdout);
    assert!(!output.stdout.ends_with(b"\nx\n\n"));
}
