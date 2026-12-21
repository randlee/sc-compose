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
    let args: Vec<&str> = command.split(' ').collect();
    assert_eq!(&args[..3], ["sc-compose", "frontmatter-init", "--file"]);
    let output = sc_compose().args(&args[1..]).arg("--dry-run").run();
    assert!(output.status.success(), "{command}: {output:?}");
}
