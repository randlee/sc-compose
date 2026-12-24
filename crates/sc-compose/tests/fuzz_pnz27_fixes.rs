//! Fixes for fuzz release rel-20261220-0001 that are not pinned by `fuzz_regressions.rs`.

#[path = "support/mod.rs"]
mod support;

use support::{sc_compose, temp_root, write_file};

fn without_log_records(stderr: &str) -> String {
    let mut result = String::new();
    for line in stderr.lines() {
        let mut fields = line.split(' ');
        let timestamp = fields.next().unwrap_or_default();
        let level = fields.next().unwrap_or_default();
        let log = timestamp.starts_with(|ch: char| ch.is_ascii_digit())
            && timestamp.contains('T')
            && timestamp.ends_with('Z')
            && matches!(level, "TRACE" | "DEBUG" | "INFO" | "WARN" | "ERROR");
        if !log {
            result.push_str(line);
            result.push('\n');
        }
    }
    result
}

#[test]
fn log_records_around_an_error_do_not_change_its_text() {
    let error = "ERR_RENDER_RAISED: boom (in t.md:1)\nrecovery: check the template\n";
    let before = "2026-12-22T03:00:00.123Z INFO compose.command started\n";
    let after = "2026-12-22T03:00:01Z WARN compose.command stopped\n";
    for text in [
        format!("{before}{error}"),
        format!("{error}{after}"),
        format!("{before}{error}{after}"),
        error.to_owned(),
    ] {
        assert_eq!(without_log_records(&text), error);
    }
    for similar in [
        "ERR_X: 2026 INFO text\n",
        " 2026-12-22T03:00:00Z INFO text\n",
    ] {
        assert_eq!(without_log_records(similar), similar);
    }
}

fn stderr_of(args: &[&str], root: &std::path::Path) -> (Option<i32>, String) {
    let output = sc_compose().current_dir(root).args(args).run();
    (
        output.status.code(),
        without_log_records(&String::from_utf8_lossy(&output.stderr)),
    )
}

#[test]
fn global_option_after_subcommand_usage_error_keeps_the_coded_prefix() {
    let root = temp_root("pnz27-c4");
    let (_, stderr) = stderr_of(&["--var", "a=b", "render", "--all"], &root);
    assert!(
        stderr.starts_with("ERR_USAGE: error: unexpected argument '--var'"),
        "{stderr}"
    );
}

#[test]
fn frontmatter_init_with_a_missing_parent_reports_the_io_code() {
    let root = temp_root("pnz27-c5");
    let (_, stderr) = stderr_of(&["frontmatter-init", "--file", "nodir/x.md"], &root);
    assert!(stderr.starts_with("ERR_IO:"), "{stderr}");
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
        "v: 0x10000000000000000\n",
        "v: 0o3777777777777777777777\n",
        "v: !!int 18446744073709551616\n",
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
    assert!(
        line.starts_with("ERR_RENDER_RAISED: boom (in r.md:1)"),
        "{line}"
    );
    assert_eq!(line.matches("boom").count(), 1, "{line}");
}

#[test]
fn unbound_variable_text_prints_the_location_once() {
    let root = temp_root("pnz27-f6u");
    write_file(&root.join("u.md"), "{{ u.x }}");
    let (_, stderr) = stderr_of(&["render", "--file", "u.md"], &root);
    let line = stderr.lines().next().unwrap();
    assert!(
        line.starts_with("ERR_VAL_UNBOUND_VARIABLE: undefined variable: u.x (in u.md:1)"),
        "{line}"
    );
}

#[test]
fn raised_exception_in_an_included_file_names_that_file_and_line() {
    let root = temp_root("pnz27-open-a");
    write_file(&root.join("t.md"), "a\n@<r.md>\n");
    write_file(&root.join("r.md"), "x\n{{ raise_exception('boom') }}\n");
    let (_, stderr) = stderr_of(&["render", "--file", "t.md"], &root);
    let line = stderr.lines().next().unwrap();
    assert!(
        line.starts_with("ERR_RENDER_RAISED: boom (in r.md:2)"),
        "{line}"
    );
}

#[test]
fn invalid_var_name_is_named_once_with_the_argument_code() {
    let root = temp_root("pnz27-f10");
    write_file(&root.join("m.md"), "x");
    let (_, stderr) = stderr_of(&["render", "--file", "m.md", "--var", "a b=1"], &root);
    let line = stderr.lines().next().unwrap();
    assert!(line.starts_with("ERR_ARGUMENT:"), "{line}");
    assert_eq!(line.matches("a b").count(), 1, "{line}");
}

#[test]
fn undeclared_token_in_an_included_file_is_reported_at_that_file() {
    let root = temp_root("pnz27-f11");
    write_file(&root.join("t.md"), "hi\n@<a.md>\n");
    write_file(&root.join("a.md"), "x\n{{ q.r }}\n");
    let output = sc_compose()
        .current_dir(&root)
        .args(["validate", "--file", "t.md", "--strict", "--json"])
        .run();
    let value = support::parse_stdout(&output);
    let token = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "ERR_VAL_UNDECLARED_TOKEN")
        .unwrap_or_else(|| panic!("{value}"));
    let name = |v: &serde_json::Value| {
        std::path::Path::new(v.as_str().unwrap())
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(name(&token["path"]), "a.md");
    assert_eq!(token["line"], 2);
    assert_eq!(token["column"], 4);
    let chain: Vec<String> = token["include_chain"]
        .as_array()
        .unwrap()
        .iter()
        .map(name)
        .collect();
    assert_eq!(chain, ["t.md", "a.md"]);
    let render = sc_compose()
        .current_dir(&root)
        .args(["render", "--file", "t.md", "--strict"])
        .run();
    let stderr = String::from_utf8_lossy(&render.stderr);
    // The location names the file; the hint is the catalog advice, not the path again.
    assert!(
        stderr.contains("recovery: Declare the variable in frontmatter"),
        "{stderr}"
    );
    assert!(!stderr.contains("recovery: inspect "), "{stderr}");
}

/// Render failures print one message and one location in text; `--json` keeps the bare message
/// and the engine text, with its own location, as the cause.
#[test]
fn render_failures_print_one_message_and_one_location_in_text_and_json() {
    let cases: [(&str, &str, &str, &str, &str); 4] = [
        ("syntax", "ERR_RENDER_TEMPLATE", "a.md", "{{ broken", "a.md"),
        (
            "raise",
            "ERR_RENDER_RAISED",
            "a.md",
            "x\n{{ raise_exception('boom') }}",
            "a.md",
        ),
        (
            "unbound",
            "ERR_VAL_UNBOUND_VARIABLE",
            "a.md",
            "{{ nope.x }}",
            "a.md",
        ),
        ("included", "ERR_RENDER_RAISED", "t.md", "@<a.md>\n", "a.md"),
    ];
    for (label, code, file, body, located_in) in cases {
        let root = temp_root(&format!("pnz27-rc2-{label}"));
        write_file(&root.join(file), body);
        if label == "included" {
            write_file(&root.join("a.md"), "x\n{{ raise_exception('boom') }}");
        }
        let (_, text) = stderr_of(&["render", "--file", file], &root);
        let line = text.lines().next().unwrap();
        assert!(line.starts_with(&format!("{code}: ")), "{label}: {line}");
        assert_eq!(line.matches("(in ").count(), 1, "{label}: {line}");
        assert!(
            line.contains(&format!("(in {located_in}:")),
            "{label}: {line}"
        );
        let json = sc_compose()
            .current_dir(&root)
            .args(["render", "--file", file, "--json"])
            .run();
        let value: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
        let diagnostic = &value["diagnostics"][0];
        assert_eq!(diagnostic["code"], code, "{label}: {value}");
        assert!(
            !diagnostic["message"].as_str().unwrap().contains("(in "),
            "{label}: {value}"
        );
    }
}

/// An integer literal outside `i64..=u64` is `ERR_CONFIG_VARFILE` (exit 3), in JSON and YAML,
/// never a float.
#[test]
fn integer_literals_outside_i64_u64_use_the_varfile_code_in_json_and_yaml() {
    let root = temp_root("pnz27-f12");
    write_file(&root.join("t.md"), "{{ v }}");
    for digits in [
        "170141183460469231731687303715884105727",
        "170141183460469231731687303715884105728",
        "340282366920938463463374607431768211456",
        "1234567890123456789012345678901234567890",
    ] {
        for (file, contents) in [
            ("big.json", format!("{{\"v\": {digits}}}")),
            ("big.yaml", format!("v: {digits}\n")),
        ] {
            write_file(&root.join(file), &contents);
            let (code, stderr) =
                stderr_of(&["render", "--file", "t.md", "--var-file", file], &root);
            assert_eq!(code, Some(3), "{file} {digits}: {stderr}");
            assert!(
                stderr.starts_with("ERR_CONFIG_VARFILE:"),
                "{file} {digits}: {stderr}"
            );
        }
    }
}

/// A root-file token gets the same origin an included one does (approved FR-24.2 exception
/// PNZ27-F7-ROOT-TOKEN-LOCATION): the file, the line, the column of the reference and the chain.
#[test]
fn undeclared_token_in_the_root_file_is_reported_with_line_column_and_chain() {
    let root = temp_root("pnz27-f7-root");
    write_file(&root.join("t.md"), "hi\n  {{ b }}\n");
    let output = sc_compose()
        .current_dir(&root)
        .args(["validate", "--file", "t.md", "--json"])
        .run();
    let value = support::parse_stdout(&output);
    let token = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "ERR_VAL_UNDECLARED_TOKEN")
        .unwrap_or_else(|| panic!("{value}"));
    let file = token["path"].as_str().unwrap();
    assert!(file.ends_with("t.md"), "{file}");
    assert_eq!(token["line"], 2);
    assert_eq!(token["column"], 6);
    assert_eq!(token["include_chain"], serde_json::json!([file]));
}

#[test]
fn unbound_variable_in_an_included_file_is_reported_at_its_token() {
    let root = temp_root("pnz27-fuzz14");
    write_file(&root.join("u.md"), "a\n{{ u.x }}\n");
    write_file(&root.join("t.md"), "@<u.md>\n");
    let output = sc_compose()
        .current_dir(&root)
        .args([
            "validate",
            "--file",
            "t.md",
            "--unknown-var-mode",
            "error",
            "--json",
        ])
        .run();
    let value = support::parse_stdout(&output);
    let unbound = value["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["code"] == "ERR_VAL_UNBOUND_VARIABLE")
        .unwrap_or_else(|| panic!("{value}"));
    let path = unbound["path"].as_str().unwrap();
    assert!(path.ends_with("u.md"), "{path}");
    assert_eq!(unbound["line"], 2);
    let chain: Vec<_> = unbound["include_chain"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file.as_str().unwrap().rsplit(['/', '\\']).next().unwrap())
        .collect();
    assert_eq!(chain, ["t.md", "u.md"]);
}

#[test]
fn json_causes_never_repeat_the_message_or_the_engine_location() {
    let root = temp_root("pnz27-fuzz15");
    write_file(&root.join("syntax.md"), "x {{ a b }}\n");
    write_file(&root.join("filter.md"), "{{ a|nosuch }}\n");
    write_file(&root.join("nested.md"), "ok\n@<inner.md>\n");
    write_file(&root.join("inner.md"), "q\n{{ nope( }}\n");
    write_file(&root.join("raise.md"), "{{ raise_exception(\"boom\") }}\n");
    let cases = [
        ("syntax.md", "syntax.md", 1, serde_json::json!([])),
        ("filter.md", "filter.md", 1, serde_json::json!([])),
        ("nested.md", "inner.md", 2, serde_json::json!([])),
        (
            "raise.md",
            "raise.md",
            1,
            serde_json::json!([{"message": "template raised an exception"}]),
        ),
    ];
    for (file, template, line, causes) in cases {
        let output = sc_compose()
            .current_dir(&root)
            .args(["render", "--file", file, "--json"])
            .run();
        let value = support::parse_stdout(&output);
        let diagnostic = &value["diagnostics"][0];
        assert_eq!(diagnostic["cause"], causes, "{file}: {value}");
        let location = &diagnostic["details"]["location"];
        assert_eq!(location["template"], template, "{file}: {value}");
        assert_eq!(location["line"], line, "{file}: {value}");
        assert_eq!(
            location["site"],
            format!("{template}:{line}"),
            "{file}: {value}"
        );
        let message = diagnostic["message"].as_str().unwrap();
        assert!(!message.contains("(in "), "{file}: {message}");
    }
}

#[test]
fn a_lone_dash_in_a_yaml_flow_collection_is_a_parse_error() {
    let root = temp_root("pnz27-fuzz13");
    write_file(&root.join("t.md"), "{{ v }}");
    for body in ["v: [-]\n", "v: [a, -]\n", "v: {a: -}\n"] {
        write_file(&root.join("v.yaml"), body);
        let (code, stderr) =
            stderr_of(&["render", "--file", "t.md", "--var-file", "v.yaml"], &root);
        assert_eq!(code, Some(3), "{body}: {stderr}");
        assert!(stderr.starts_with("ERR_CONFIG_PARSE:"), "{body}: {stderr}");
    }
}

#[test]
fn mismatched_xml_end_tag_names_the_parser_error_once() {
    let root = temp_root("pnz27-fuzz17");
    write_file(&root.join("t.xml.j2"), "<a><b>{{ x }}</b></a>\n");
    write_file(&root.join("r.xml"), "<a><b>1</a>\n");
    let run = |json: bool| {
        let mut command = sc_compose();
        command
            .current_dir(&root)
            .args(["extract", "t.xml.j2", "r.xml"]);
        if json {
            command.arg("--json");
        }
        command.run()
    };
    let text = String::from_utf8_lossy(&run(false).stderr).into_owned();
    let value = support::parse_stdout(&run(true));
    let cause = "expected `</b>`, but `</a>` was found";
    assert_eq!(
        value["diagnostics"][0]["cause"],
        serde_json::json!([{"message":cause}]),
        "{value}"
    );
    assert!(
        text.contains(&format!(
            "ERR_EXTRACT_MALFORMED: XML parser rejected input\ncaused by: {cause}\n"
        )),
        "{text}"
    );
    assert_eq!(text.matches(cause).count(), 1, "{text}");
}

#[test]
fn a_missing_pack_emits_the_catalog_hint_once_in_json() {
    let root = temp_root("pnz27-pack-not-found");
    let templates = root.join("templates");
    std::fs::create_dir(&templates).unwrap();
    let output = sc_compose()
        .current_dir(&root)
        .env("SC_COMPOSE_TEMPLATE_DIR", &templates)
        .args(["templates", "nope", "--json"])
        .run();
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = &json["diagnostics"][0];
    assert_eq!(diagnostic["code"], "ERR_CONFIG_PACK_NOT_FOUND");
    assert_eq!(
        diagnostic["hints"],
        serde_json::json!(["List the available packs and use one of those names."])
    );
}

fn json_hints(
    root: &std::path::Path,
    env: Option<(&str, &std::path::Path)>,
    args: &[&str],
) -> (String, Vec<String>) {
    let mut command = sc_compose();
    command.current_dir(root);
    if let Some((key, value)) = env {
        command.env(key, value);
    }
    let output = command.args(args).arg("--json").run();
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = &json["diagnostics"][0];
    let hints = diagnostic["hints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hint| hint.as_str().unwrap().to_owned())
        .collect();
    (diagnostic["code"].as_str().unwrap().to_owned(), hints)
}

#[test]
fn a_not_renderable_pack_emits_the_catalog_hint_once_in_json() {
    let root = temp_root("pnz27-pack-not-renderable");
    let templates = root.join("templates");
    std::fs::create_dir_all(templates.join("empty")).unwrap();
    let (code, hints) = json_hints(
        &root,
        Some(("SC_COMPOSE_TEMPLATE_DIR", &templates)),
        &["templates", "empty"],
    );
    assert_eq!(code, "ERR_CONFIG_PACK_NOT_RENDERABLE");
    assert_eq!(
        hints,
        ["Keep exactly one root .j2 file in the pack and give each example pack a unique name."]
    );
}

#[test]
fn init_of_a_missing_root_names_it_in_the_inspect_path_hint() {
    let root = temp_root("pnz27-init-missing");
    let (code, hints) = json_hints(&root, None, &["init", "--root", "missingroot"]);
    assert_eq!(code, "ERR_IO");
    assert_eq!(
        hints,
        ["inspect missingroot", sc_error::standard::ERR_IO.hint()]
    );
}

#[test]
fn a_lone_dash_flow_entry_in_a_var_file_is_a_parse_error() {
    let root = temp_root("pnz27-fuzz013");
    write_file(&root.join("t.md"), "{{ v }}");
    for body in ["[-]\n", "v: [-]\n", "v: {a: -}\n"] {
        write_file(&root.join("lone.yaml"), body);
        let (code, stderr) = stderr_of(
            &["render", "--file", "t.md", "--var-file", "lone.yaml"],
            &root,
        );
        assert_eq!(code, Some(3), "{body}: {stderr}");
        assert!(stderr.starts_with("ERR_CONFIG_PARSE:"), "{body}: {stderr}");
    }
}

#[test]
fn init_of_a_regular_file_names_the_root_in_the_message() {
    let root = temp_root("pnz27-fuzz033");
    write_file(&root.join("afile"), "x");
    let (_, stderr) = stderr_of(&["init", "--root", "afile"], &root);
    assert!(stderr.contains("failed to access"), "{stderr}");
    assert!(stderr.contains("afile"), "{stderr}");
    assert!(!stderr.contains(".gitignore"), "{stderr}");
}

#[test]
fn malformed_rendered_json_plain_stderr_names_the_checked_render_contract() {
    let root = temp_root("pnz27-fuzz038");
    write_file(&root.join("t.json.j2"), "{\"a\": {{ a }}\n");
    let (code, stderr) = stderr_of(
        &[
            "render",
            "--root",
            ".",
            "--file",
            "t.json.j2",
            "--var",
            "a=1",
        ],
        &root,
    );
    assert_eq!(code, Some(2), "{stderr}");
    assert!(
        stderr.contains(
            "ERR_RENDER_JSON_MALFORMED: the rendered output failed its checked-render contract: rendered JSON is invalid at line 2, column 0, byte offset 10"
        ),
        "{stderr}"
    );
}
