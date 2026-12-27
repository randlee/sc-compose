//! FR-14: implicit escaping of markup emits a located warning.
#[path = "support/mod.rs"]
mod support;
use support::{ScComposeCommand, temp_root, write_file};

#[test]
fn implicit_markup_escape_warns_without_changing_output() {
    let root = temp_root("escaped-markup-warning");
    write_file(&root.join("template.html.j2"), "<p>{{ value }}</p>");
    let output = ScComposeCommand::render_file(&root, "template.html.j2")
        .args(["--var", "value=<b>text</b>"])
        .run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"<p>&lt;b&gt;text&lt;/b&gt;</p>\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("WARN_RENDER_ESCAPED_MARKUP"));
}

#[test]
fn markup_detection_and_explicit_filters_are_consistent() {
    let root = temp_root("escaped-markup-table");
    for (value, escaped, markup) in [
        ("plain", "plain", false),
        ("<word>", "&lt;word&gt;", false),
        ("a & b", "a &amp; b", false),
        ("</unfinished", "&lt;/unfinished", false),
        ("</b>", "&lt;/b&gt;", true),
        ("<br/>", "&lt;br/&gt;", true),
        ("&amp;", "&amp;amp;", true),
    ] {
        for filter in ["", " | e", " | escape", " | safe"] {
            write_file(
                &root.join("template.html.j2"),
                &format!("{{{{ value{filter} }}}}"),
            );
            let output = ScComposeCommand::render_file(&root, "template.html.j2")
                .args(["--var", &format!("value={value}"), "--json"])
                .run();
            assert!(
                output.status.success(),
                "{value} {filter}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                document["payload"]["body"],
                if filter == " | safe" { value } else { escaped },
                "{value} {filter}"
            );
            let warnings: Vec<_> = document["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["code"] == "WARN_RENDER_ESCAPED_MARKUP")
                .collect();
            assert_eq!(
                warnings.len(),
                usize::from(markup && filter.is_empty()),
                "{value} {filter}"
            );
        }
    }
}

#[test]
fn dry_run_lists_markup_warning_only_on_stdout() {
    let root = temp_root("escaped-markup-dry-run");
    write_file(&root.join("template.html.j2"), "{{ value }}");
    let output = ScComposeCommand::render_file(&root, "template.html.j2")
        .args(["--var", "value=<b>text</b>", "--dry-run"])
        .run();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("WARN_RENDER_ESCAPED_MARKUP"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("WARN_RENDER_ESCAPED_MARKUP"));
}

#[test]
fn warnings_locate_distinct_nested_expressions_and_deduplicate_loops() {
    let root = temp_root("escaped-markup-nested");
    write_file(
        &root.join("root.html.j2"),
        "R {{ value }}\n@<middle.html>\n",
    );
    write_file(&root.join("middle.html"), "M {{ value }}\n@<leaf.html>\n");
    write_file(
        &root.join("leaf.html"),
        "{% for item in [value, value] %}\nL {{ item }}\n{% endfor %}\n",
    );
    let output = ScComposeCommand::render_file(&root, "root.html.j2")
        .args(["--var", "value=<b>x</b>", "--json"])
        .run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings: Vec<_> = document["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["code"] == "WARN_RENDER_ESCAPED_MARKUP")
        .collect();
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    for (warning, file, line, depth) in [
        (warnings[0], "root.html.j2", 1, 1),
        (warnings[1], "middle.html", 1, 2),
        (warnings[2], "leaf.html", 2, 3),
    ] {
        assert!(
            warning["path"].as_str().unwrap().ends_with(file),
            "{warning}"
        );
        assert_eq!(warning["line"], line, "{warning}");
        assert_eq!(warning["column"], 6, "{warning}");
        assert_eq!(
            warning["include_chain"].as_array().unwrap().len(),
            depth,
            "{warning}"
        );
    }
}

#[test]
fn stacked_warnings_name_original_and_later_pass_locations() {
    let root = temp_root("escaped-markup-passes");
    write_file(
        &root.join("stack.html.j2"),
        "---\npass: 2\ndefaults:\n  first: \"<i>x</i>\"\n---\n---\npass: 1\ndefaults:\n  second: \"<b>y</b>\"\n---\n{{{ first }}}|{{ second }}\n",
    );
    let output = ScComposeCommand::render_file(&root, "stack.html.j2")
        .args(["--all", "--pass", "2", "--pass", "1", "--json"])
        .run();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings: Vec<_> = doc["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["code"] == "WARN_RENDER_ESCAPED_MARKUP")
        .collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(warnings[0]["line"], 11);
    assert_eq!(
        warnings[0]["message"],
        "`first` contains markup and was escaped"
    );
    assert_eq!(
        warnings[1]["message"],
        "`second` contains markup and was escaped (in stack.html.j2:1 of the pass 1 input)"
    );
    assert!(warnings[1]["line"].is_null());
    assert!(warnings[1]["column"].is_null());
    assert!(
        warnings[1]["path"]
            .as_str()
            .unwrap()
            .ends_with("stack.html.j2")
    );
}

#[test]
fn markdown_and_json_never_warn_for_markup() {
    let root = temp_root("escaped-markup-non-markup-formats");
    for (name, template) in [
        ("test.md.j2", "{{ value }}"),
        ("test.json.j2", "{\"value\": {{ value }}}"),
    ] {
        write_file(&root.join(name), template);
        let output = ScComposeCommand::render_file(&root, name)
            .args(["--var", "value=<b>x</b>", "--json"])
            .run();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(
            !doc["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "WARN_RENDER_ESCAPED_MARKUP")
        );
    }
}

#[test]
fn shipped_examples_do_not_warn_for_sample_variables() {
    for name in [
        "benchmark-run-report",
        "benchmark-summary",
        "changelog-categories",
        "evidence-report",
        "jagged-array-values",
        "release-checklist",
        "report-evidence-summary",
        "sprint-report-html",
    ] {
        let sample = support::repo_root()
            .join("examples")
            .join(format!("{name}.sample-vars.json"));
        let output = support::sc_compose()
            .args(["examples", name, "--var-file"])
            .arg(sample)
            .arg("--json")
            .env("SC_COMPOSE_DATA_DIR", support::repo_root())
            .run();
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let doc: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(
            !doc["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "WARN_RENDER_ESCAPED_MARKUP"),
            "{name}"
        );
    }
}
