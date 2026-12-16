//! Compatibility of optional and required frontmatter variable names.
#[path = "support/mod.rs"]
mod support;

use support::{ScComposeCommand, temp_root, write_file};

#[test]
fn invalid_optional_variable_name_does_not_prevent_rendering() {
    let root = temp_root("optional-variable-name");
    write_file(
        &root.join("template.j2"),
        "---\nvariables:\n  'bad name': {required: false}\n---\nbody\n",
    );
    let output = ScComposeCommand::render_file(&root, "template.j2").run();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.stdout, b"body\n");
}

#[test]
fn invalid_required_variable_names_remain_configuration_errors() {
    let root = temp_root("required-variable-name");
    for frontmatter in [
        "variables:\n  'bad name': {required: true}",
        "required_variables: ['bad name']",
    ] {
        write_file(
            &root.join("template.j2"),
            &format!("---\n{frontmatter}\n---\nbody\n"),
        );
        let output = ScComposeCommand::render_file(&root, "template.j2").run();
        assert_eq!(
            output.status.code(),
            Some(3),
            "{frontmatter}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("ERR_CONFIG_PARSE"),
            "{frontmatter}"
        );
    }
}
