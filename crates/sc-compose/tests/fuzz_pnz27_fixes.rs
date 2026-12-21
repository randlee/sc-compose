//! Fixes for fuzz release rel-20261220-0001 that are not pinned by `fuzz_regressions.rs`.

#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

fn stderr_of(args: &[&str], root: &std::path::Path) -> (Option<i32>, String) {
    let output = sc_compose().current_dir(root).args(args).run();
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn global_option_after_subcommand_usage_error_keeps_the_coded_prefix() {
    let root = temp_root("pnz27-c4");
    let (_, stderr) = stderr_of(&["--var", "a=b", "render", "--all"], &root);
    assert!(
        stderr.starts_with("ERR_CONFIG_PARSE: error: unexpected argument '--var'"),
        "{stderr}"
    );
}

#[test]
fn frontmatter_init_with_a_missing_parent_reports_the_resolve_not_found_code() {
    let root = temp_root("pnz27-c5");
    let (_, stderr) = stderr_of(&["frontmatter-init", "--file", "nodir/x.md"], &root);
    assert!(stderr.starts_with("ERR_RESOLVE_NOT_FOUND:"), "{stderr}");
}

#[test]
fn escape_error_lists_the_enforced_root_first() {
    let root = temp_root("pnz27-c2");
    write_file(&root.join("e.md"), "@<../../../etc/hosts>\n");
    let (_, stderr) = stderr_of(&["render", "--file", "e.md", "--root", "."], &root);
    let roots = stderr
        .split("Allowed roots:\n")
        .nth(1)
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(
        roots.lines().next().unwrap().ends_with("(enforced root)"),
        "{stderr}"
    );
}

#[test]
fn yaml_out_of_range_integers_use_the_varfile_code() {
    let root = temp_root("pnz27-f4");
    write_file(&root.join("t.md"), "{{ v }}");
    for body in [
        "v: 18446744073709551616\n",
        "v: -9223372036854775809\n",
        "a: &x 18446744073709551616\nb: *x\n",
        "18446744073709551616: x\n",
    ] {
        write_file(&root.join("big.yaml"), body);
        let (code, stderr) = stderr_of(
            &["render", "--file", "t.md", "--var-file", "big.yaml"],
            &root,
        );
        assert_eq!(code, Some(3), "{stderr}");
        assert!(stderr.contains("ERR_CONFIG_VARFILE"), "{stderr}");
    }
}

#[cfg(unix)]
#[test]
fn quoted_frontmatter_init_path_is_accepted_by_the_cli() {
    let root = temp_root("pnz27-f3");
    write_file(&root.join("a b.md"), "{{ x }}");
    let output = sc_compose()
        .current_dir(&root)
        .args(["validate", "--file", "a b.md", "--json"])
        .run();
    let value = support::parse_stdout(&output);
    let message = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "ERR_VAL_MISSING_FRONTMATTER")
        .unwrap_or_else(|| panic!("{value}"))["message"]
        .as_str()
        .unwrap()
        .to_owned();
    let command = message.split('`').nth(1).unwrap();
    let quoted = command
        .strip_prefix("sc-compose frontmatter-init --file ")
        .unwrap();
    let path = quoted.strip_prefix('\'').and_then(|q| q.strip_suffix('\''));
    let path = path.unwrap_or_else(|| panic!("not single-quoted: {command}"));
    let output = sc_compose()
        .args(["frontmatter-init", "--dry-run", "--file", path])
        .run();
    assert!(output.status.success(), "{command}: {output:?}");
}

#[test]
fn raised_exception_text_does_not_repeat_the_message() {
    let root = temp_root("pnz27-f6");
    write_file(&root.join("r.md"), "{{ raise_exception('boom') }}");
    let (_, stderr) = stderr_of(&["render", "--file", "r.md"], &root);
    let line = stderr.lines().next().unwrap();
    assert_eq!(
        line,
        "ERR_RENDER_RAISED: boom: template raised an exception"
    );
}

#[test]
fn unbound_variable_text_prints_the_location_once() {
    let root = temp_root("pnz27-f6u");
    write_file(&root.join("u.md"), "{{ u.x }}");
    let (_, stderr) = stderr_of(&["render", "--file", "u.md"], &root);
    let line = stderr.lines().next().unwrap();
    assert_eq!(
        line,
        "ERR_VAL_UNBOUND_VARIABLE: undefined variable: u.x (u.md:1): undefined value"
    );
}
