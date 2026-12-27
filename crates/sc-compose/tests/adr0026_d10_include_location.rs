//! Errors raised inside included content name the included file, its own
//! line and the include chain, in text and JSON output (ADR-0026 D10).
#[path = "support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};

use serde_json::Value;
use support::{TempRoot, sc_compose, temp_root, write_file};

struct Run {
    command: String,
    code: Option<i32>,
    text: String,
    json: Value,
}

fn run(root: &Path, command: &str, file: &str, extra: &[&str]) -> Run {
    let mut text_cli = sc_compose();
    text_cli
        .args([command, "--mode", "file", "--root"])
        .arg(root)
        .args(["--file", file])
        .args(extra);
    let text_output = text_cli.run();
    let mut json_cli = sc_compose();
    json_cli
        .args([command, "--mode", "file", "--root"])
        .arg(root)
        .args(["--file", file, "--json"])
        .args(extra);
    let json_output = json_cli.run();
    assert_eq!(text_output.status.code(), json_output.status.code());
    Run {
        command: command.to_owned(),
        code: text_output.status.code(),
        text: format!(
            "{}{}",
            String::from_utf8_lossy(&text_output.stdout),
            String::from_utf8_lossy(&text_output.stderr)
        ),
        json: serde_json::from_slice(&json_output.stdout).unwrap(),
    }
}

/// The single error-severity diagnostic (validation may add warnings).
fn only_diagnostic(run: &Run) -> &Value {
    let errors = run.json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == "error")
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1, "{}", run.json);
    errors[0]
}

fn chain(root: &Path, files: &[&str]) -> Value {
    Value::from(
        files
            .iter()
            .map(|file| root.join(file).display().to_string())
            .collect::<Vec<_>>(),
    )
}

fn canonical_root(label: &str) -> (TempRoot, PathBuf) {
    let fixture = temp_root(label);
    let root = fixture.canonicalize().unwrap();
    (fixture, root)
}

/// Assert the location of the one diagnostic and the text-mode error line.
fn assert_located(
    run: &Run,
    root: &Path,
    file: &str,
    line: u64,
    column: Option<u64>,
    files: &[&str],
) {
    assert_eq!(run.code, Some(2), "{}", run.text);
    let diagnostic = only_diagnostic(run);
    assert_eq!(diagnostic["code"], "ERR_RENDER_TEMPLATE", "{diagnostic}");
    let location = if diagnostic["schema"] == "sc-error/1" {
        &diagnostic["details"]["location"]
    } else {
        diagnostic
    };
    assert_eq!(location["path"], root.join(file).display().to_string());
    assert_eq!(location["line"], line, "{diagnostic}");
    assert_eq!(location["column"], column.map_or(Value::Null, Value::from));
    let include_chain = if diagnostic["schema"] == "sc-error/1" {
        &diagnostic["details"]["include_chain"]
    } else {
        &diagnostic["include_chain"]
    };
    assert_eq!(include_chain, &chain(root, files));
    let native_file = file.split('/').collect::<PathBuf>();
    // `validate` prints its diagnostic list (`location=<path>:<line>[:<column>]`); every other
    // command prints the error line, which ends `(in <file>:<line>)`.
    let location = if run.command == "validate" {
        let column = column.map_or_else(String::new, |column| format!(":{column}"));
        format!(
            "location={}:{line}{column}",
            root.join(&native_file).display()
        )
    } else {
        format!("(in {}:{line})", native_file.display())
    };
    assert!(run.text.contains(&location), "{}", run.text);
}

#[test]
fn error_in_direct_child_names_child_line_and_chain() {
    let (_root_fixture, root) = canonical_root("adr0026-d10-direct");
    write_file(
        &root.join("main.md"),
        "---\nrequired_variables: []\n---\nline one\n@<child.md>\nafter\n",
    );
    write_file(&root.join("child.md"), "c1\n{{ bad syntax }}\nc3\n");
    for command in ["render", "validate"] {
        let extra: &[&str] = if command == "validate" {
            &["--check-render"]
        } else {
            &[]
        };
        let run = run(&root, command, "main.md", extra);
        assert_located(
            &run,
            &root,
            "child.md",
            2,
            Some(8),
            &["main.md", "child.md"],
        );
        if command == "render" {
            let chain_text = format!(
                "include_chain={} -> {}",
                root.join("main.md").display(),
                root.join("child.md").display()
            );
            assert!(run.text.contains(&chain_text), "{}", run.text);
        }
    }
}

#[test]
fn error_in_nested_grandchild_names_grandchild_and_full_chain() {
    let (_root_fixture, root) = canonical_root("adr0026-d10-nested");
    write_file(&root.join("top.md"), "top\n@<parts/mid.md>\nend\n");
    write_file(&root.join("parts/mid.md"), "m1\nm2\n@<leaf.md>\n");
    write_file(&root.join("parts/leaf.md"), "g1\ng2\n{% if %}\n");
    let run = run(&root, "render", "top.md", &[]);
    assert_located(
        &run,
        &root,
        "parts/leaf.md",
        3,
        Some(7),
        &["top.md", "parts/mid.md", "parts/leaf.md"],
    );
}

#[test]
fn error_in_parent_counts_frontmatter_lines() {
    let (_root_fixture, root) = canonical_root("adr0026-d10-parent");
    write_file(&root.join("child.md"), "fine\n");
    write_file(
        &root.join("main.md"),
        "---\nrequired_variables: []\n---\n@<child.md>\nok\n{{ bad syntax }}\n",
    );
    let run = run(&root, "render", "main.md", &[]);
    assert_located(&run, &root, "main.md", 6, Some(8), &["main.md"]);
    // A one-element chain is printed too: one rule for every error.
    assert!(run.text.contains("include_chain="), "{}", run.text);
}

#[test]
fn error_in_crlf_child_counts_crlf_lines() {
    let (_root_fixture, root) = canonical_root("adr0026-d10-crlf");
    write_file(&root.join("main.md"), "top\n@<crlf.md>\n");
    write_file(&root.join("crlf.md"), "c1\r\nc2\r\n{{ bad syntax }}\r\n");
    let run = run(&root, "render", "main.md", &[]);
    assert_located(&run, &root, "crlf.md", 3, Some(8), &["main.md", "crlf.md"]);
}

#[test]
fn undefined_variable_in_child_names_child_line() {
    let (_root_fixture, root) = canonical_root("adr0026-d10-undefined");
    write_file(
        &root.join("main.md"),
        "---\nrequired_variables: []\n---\nm1\n@<child.md>\n",
    );
    write_file(&root.join("child.md"), "c1\n{{ missing.field }}\n");
    let run = run(&root, "render", "main.md", &[]);
    assert_eq!(run.code, Some(2), "{}", run.text);
    let diagnostic = only_diagnostic(&run);
    assert_eq!(
        diagnostic["code"], "ERR_VAL_UNBOUND_VARIABLE",
        "{diagnostic}"
    );
    assert_eq!(
        diagnostic["details"]["location"]["path"],
        root.join("child.md").display().to_string()
    );
    assert_eq!(diagnostic["details"]["location"]["line"], 2);
    assert_eq!(
        diagnostic["details"]["include_chain"],
        chain(&root, &["main.md", "child.md"])
    );
    assert!(run.text.contains("child.md:2)"), "{}", run.text);
}

#[test]
fn first_rendered_pass_error_names_source_line() {
    // Stacked passes render highest first; pass 2 renders the source text.
    let (_root_fixture, root) = canonical_root("adr0026-d10-pass-first");
    write_file(
        &root.join("stacked.md"),
        "---\npass: 2\n---\n---\npass: 1\n---\nfirst\n{{{ bad syntax }}}\n",
    );
    let run = run(&root, "render", "stacked.md", &[]);
    assert_located(&run, &root, "stacked.md", 8, Some(9), &["stacked.md"]);
}

#[test]
fn later_pass_error_says_it_is_in_the_pass_input() {
    // Pass 1 renders the output of pass 2, so its lines are not source lines.
    let (_root_fixture, root) = canonical_root("adr0026-d10-pass-later");
    write_file(
        &root.join("stacked.md"),
        "---\npass: 2\n---\n---\npass: 1\n---\nfirst\n{{ bad syntax }}\n",
    );
    let run = run(&root, "render", "stacked.md", &[]);
    assert_eq!(run.code, Some(2), "{}", run.text);
    let diagnostic = only_diagnostic(&run);
    assert_eq!(diagnostic["code"], "ERR_RENDER_TEMPLATE", "{diagnostic}");
    assert_eq!(diagnostic["line"], Value::Null, "{diagnostic}");
}

const CONDITIONAL_PARENT: &str = "T\n@<{{ \"ca.md\" if flag else \"cb.md\" }}>\n{{ 1 + }}\n";

#[test]
fn parent_error_after_conditional_include_names_parent_line_for_both_branches() {
    // Children without a final newline get the directive's terminator
    // (ADR-0026 D8); the synthetic `{% endif %}` then shares the parent's
    // next line, which must still be reported as that parent line.
    for (ca, cb) in [("ca", "cb"), ("ca\n", "cb\n"), ("ca\r\n", "cb")] {
        let (_root_fixture, root) = canonical_root("adr0026-pe-f2-following");
        write_file(&root.join("main.md"), CONDITIONAL_PARENT);
        write_file(&root.join("ca.md"), ca);
        write_file(&root.join("cb.md"), cb);
        for flag in ["flag=true", "flag="] {
            let run = run(&root, "render", "main.md", &["--var", flag]);
            assert_located(&run, &root, "main.md", 3, Some(8), &["main.md"]);
        }
    }
}

#[test]
fn error_in_conditional_candidate_names_the_candidate_line() {
    let (_root_fixture, root) = canonical_root("adr0026-pe-f2-candidate");
    write_file(
        &root.join("main.md"),
        "T\n@<{{ \"ca.md\" if flag else \"cb.md\" }}>\nend\n",
    );
    write_file(&root.join("ca.md"), "{{ bad syntax }}");
    write_file(&root.join("cb.md"), "ok\n{{ bad syntax }}");
    let then_branch = run(&root, "render", "main.md", &["--var", "flag=true"]);
    assert_located(
        &then_branch,
        &root,
        "ca.md",
        1,
        Some(8),
        &["main.md", "ca.md"],
    );
    // The template is compiled whole, so the first broken candidate is
    // reported whichever branch is selected.
    let else_branch = run(&root, "render", "main.md", &["--var", "flag="]);
    assert_located(
        &else_branch,
        &root,
        "ca.md",
        1,
        Some(8),
        &["main.md", "ca.md"],
    );
    write_file(&root.join("ca.md"), "fine");
    let else_only_broken = run(&root, "render", "main.md", &["--var", "flag="]);
    assert_located(
        &else_only_broken,
        &root,
        "cb.md",
        2,
        Some(8),
        &["main.md", "cb.md"],
    );
}

#[test]
fn parent_error_after_nested_conditional_include_names_the_including_file() {
    let (_root_fixture, root) = canonical_root("adr0026-pe-f2-nested");
    write_file(&root.join("top.md"), "top\n@<parts/mid.md>\nend\n");
    write_file(
        &root.join("parts/mid.md"),
        "m1\n@<{{ \"leaf.md\" if deep else \"flat.md\" }}>\n{{ 1 + }}\n",
    );
    write_file(&root.join("parts/leaf.md"), "g1\ng2");
    write_file(&root.join("parts/flat.md"), "f1");
    for flag in ["deep=true", "deep="] {
        let run = run(&root, "render", "top.md", &["--var", flag]);
        assert_located(
            &run,
            &root,
            "parts/mid.md",
            3,
            Some(8),
            &["top.md", "parts/mid.md"],
        );
    }
}

#[test]
fn conditional_include_rendered_bytes_are_unchanged() {
    // Control: locating errors must not change what a valid template renders.
    let (_root_fixture, root) = canonical_root("adr0026-pe-f2-bytes");
    write_file(
        &root.join("main.md"),
        "T\n@<{{ \"ca.md\" if flag else \"cb.md\" }}>\n{{ x }}\n",
    );
    for (ca, flag, expected) in [
        ("ca", "flag=true", "T\nca\n1\n"),
        ("ca", "flag=", "T\ncb\n1\n"),
        ("ca\r\n", "flag=true", "T\nca\r\n1\n"),
    ] {
        write_file(&root.join("ca.md"), ca);
        write_file(&root.join("cb.md"), "cb");
        let output = crate::support::ScComposeCommand::render_file(&root, "main.md")
            .arg("--var")
            .arg(flag)
            .arg("--var")
            .arg("x=1")
            .run();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert_eq!(
            String::from_utf8(output.stdout).unwrap(),
            expected,
            "{ca:?} {flag}"
        );
    }
}

#[test]
fn nested_frontmatter_diagnostics_share_the_leaf_file_line() {
    let fixture = tempfile::tempdir().unwrap();
    let root = fixture.path().canonicalize().unwrap();
    let header = "---\nrequired_variables: []\n---\n";
    write_file(
        &root.join("root.json.j2"),
        &format!("{header}@<middle.json.j2>\n"),
    );
    write_file(
        &root.join("middle.json.j2"),
        &format!("{header}@<leaf.json.j2>\n"),
    );
    for (command, fault, extra, code, column) in [
        (
            "validate",
            "{{ missing }}",
            vec!["--strict"],
            "ERR_VAL_UNDECLARED_TOKEN",
            Some(4),
        ),
        (
            "render",
            "{{ missing.field }}",
            vec![],
            "ERR_VAL_UNBOUND_VARIABLE",
            Some(4),
        ),
        (
            "render",
            "{{ bad syntax }}",
            vec![],
            "ERR_RENDER_TEMPLATE",
            None,
        ),
        (
            "validate",
            r#"{"value": "{{ value }}"}"#,
            vec!["--lint"],
            "ERR_JSON_MODE_CONTRACT",
            None,
        ),
    ] {
        write_file(
            &root.join("leaf.json.j2"),
            &format!("{header}é🙂\n{fault}\n"),
        );
        let output = sc_compose()
            .args([command, "--root"])
            .arg(&root)
            .args(["--file", "root.json.j2", "--json"])
            .args(extra)
            .run();
        assert_eq!(output.status.code(), Some(2), "{output:?}");
        let document: Value = serde_json::from_slice(&output.stdout).unwrap();
        let diagnostic = document["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|diagnostic| diagnostic["code"] == code)
            .unwrap_or_else(|| panic!("{document}"));
        assert_eq!(diagnostic["severity"], "error", "{document}");
        let location = if diagnostic["schema"] == "sc-error/1" {
            &diagnostic["details"]["location"]
        } else {
            diagnostic
        };
        assert_eq!(
            location["path"],
            root.join("leaf.json.j2").display().to_string(),
            "{document}"
        );
        assert_eq!(location["line"], 5, "{document}");
        let include_chain = if diagnostic["schema"] == "sc-error/1" {
            &diagnostic["details"]["include_chain"]
        } else {
            &diagnostic["include_chain"]
        };
        assert_eq!(
            include_chain,
            &chain(&root, &["root.json.j2", "middle.json.j2", "leaf.json.j2"])
        );
        if let Some(column) = column {
            assert_eq!(location["column"], column, "{document}");
        }
    }
}
