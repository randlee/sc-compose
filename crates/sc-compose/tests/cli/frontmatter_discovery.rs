//! The default render path uses frontmatter-aware discovery, without --strict.
use crate::support::*;
use serde_json::Value;

#[test]
fn render_frontmatter_tag_blocks_without_undeclared_token_warnings() {
    for body in [
        "{% autoescape false %}hi {{ x }}{% endautoescape %}",
        "{% raw %}{{ hidden }}{% endraw %}hi {{ x }}",
        "{% filter upper %}hi {{ x }}{% endfilter %}",
    ] {
        let fixture = TempFixture::new("frontmatter-tag-render");
        write_file(
            &fixture.path.join("template.md.j2"),
            &format!("---\nrequired_variables: [x]\n---\n{body}"),
        );
        let output = sc_compose()
            .args(["render", "--root"])
            .arg(&fixture.path)
            .args(["--file", "template.md.j2", "--var", "x=a<b", "--json"])
            .run();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(
            value["diagnostics"].as_array().unwrap().is_empty(),
            "{body}: {value}"
        );
    }
}

#[test]
fn printed_frontmatter_init_command_is_accepted_by_the_cli() {
    let root = temp_root("printed-frontmatter-init");
    write_file(&root.join("main.md.j2"), "{{ x }}");
    let output = sc_compose()
        .args(["validate", "--root"])
        .arg(&root)
        .args(["--file", "main.md.j2", "--json"])
        .run();
    let value = parse_stdout(&output);
    let message = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == "ERR_VAL_MISSING_FRONTMATTER")
        .unwrap_or_else(|| panic!("no missing-frontmatter diagnostic: {value}"))["message"]
        .as_str()
        .unwrap()
        .to_owned();
    let command = message.split('`').nth(1).unwrap();
    let args = split_printed_command(command);
    assert_eq!(args[..3], ["sc-compose", "frontmatter-init", "--file"]);
    let output = sc_compose().args(&args[1..]).arg("--dry-run").run();
    assert!(output.status.success(), "{command}: {output:?}");
}

/// Split a printed command with the quoting `quote_shell_arg` emits: single-quoted words, `'\''`
/// for a quote on Unix, and a doubled ASCII quote inside quotes in PowerShell on Windows (the typographic quotes `quote_shell_arg` also doubles are not needed for temp paths).
fn split_printed_command(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quoted = false;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if quoted && cfg!(windows) && chars.peek() == Some(&'\'') => {
                chars.next();
                word.push('\'');
            }
            '\'' => {
                quoted = !quoted;
                in_word = true;
            }
            '\\' if !quoted && !cfg!(windows) && chars.peek() == Some(&'\'') => {
                chars.next();
                word.push('\'');
            }
            ' ' if !quoted => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            c => {
                word.push(c);
                in_word = true;
            }
        }
    }
    assert!(!quoted, "unterminated quote in {command}");
    if in_word {
        words.push(word);
    }
    words
}

#[test]
fn printed_command_splitting_follows_the_quoting_rule() {
    assert_eq!(
        split_printed_command("a 'b c' d"),
        ["a", "b c", "d"].map(String::from)
    );
    if cfg!(windows) {
        assert_eq!(
            split_printed_command("x 'it''s'"),
            ["x", "it's"].map(String::from)
        );
    } else {
        assert_eq!(
            split_printed_command(r"x 'it'\''s'"),
            ["x", "it's"].map(String::from)
        );
    }
}
