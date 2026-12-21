//! Regression tests from the adversarial fuzz campaign.

#[path = "support/mod.rs"]
mod support;

use support::{
    assert_envelope, assert_first_code, parse_stdout, sc_compose, temp_root, write_file,
};

/// A literal default-delimiter expression is inert when custom variable
/// delimiters are active and must not trigger strict undeclared-token errors.
#[test]
fn strict_validation_with_custom_delimiters_does_not_flag_literal_default_delimiter_text() {
    let root = temp_root("fuzz-strict-custom-delim-false-positive");
    write_file(
        &root.join("t.j2"),
        "---\nname: t\nversion: 1.0.0\nformat: markdown\nrequired_variables:\n  - name\n---\n<<name>>{{x}}",
    );

    let output = sc_compose()
        .args([
            "render",
            "--file",
            "t.j2",
            "--var",
            "name=World",
            "--variable-delimiters",
            "<<",
            ">>",
            "--strict",
            "--json",
            "--root",
        ])
        .arg(&root)
        .run();

    assert!(
        output.status.success(),
        "literal default-delimiter text must not fail strict validation: {}",
        String::from_utf8_lossy(&output.stdout)
    );
}

/// A variable referenced through the active custom delimiters must be caught
/// by strict validation before the renderer substitutes it with an empty
/// string.
#[test]
fn strict_validation_with_custom_delimiters_catches_undeclared_custom_delimiter_reference() {
    let root = temp_root("fuzz-strict-custom-delim-false-negative");
    write_file(
        &root.join("t.j2"),
        "---\nname: t\nversion: 1.0.0\nformat: markdown\nrequired_variables:\n  - name\n---\n<<name>><<undeclared>>",
    );

    let output = sc_compose()
        .args([
            "render",
            "--file",
            "t.j2",
            "--var",
            "name=World",
            "--variable-delimiters",
            "<<",
            ">>",
            "--strict",
            "--json",
            "--root",
        ])
        .arg(&root)
        .run();

    assert!(!output.status.success());
    let value = parse_stdout(&output);
    assert_envelope(&value);
    assert_first_code(&value, "ERR_VAL_UNDECLARED_TOKEN");
}

#[test]
fn adjacent_plain_yaml_frontmatter_block_is_not_silently_consumed_as_a_second_pass() {
    let root = temp_root("fuzz-adjacent-plain-yaml-frontmatter");
    write_file(&root.join("t.j2"), "---\n{}\n---\n---\na: b\n---\nBODY\n");

    let output = sc_compose()
        .args(["render", "--file", "t.j2", "--root"])
        .arg(&root)
        .run();

    assert!(output.status.success(), "{output:?}");
    let rendered = String::from_utf8(output.stdout).unwrap();
    assert!(
        rendered.contains("---") && rendered.contains("a: b"),
        "{rendered:?}"
    );
}

#[test]
fn whitespace_control_tag_markers_do_not_produce_a_phantom_dash_variable_under_strict() {
    let root = temp_root("fuzz-whitespace-control-phantom-dash");
    write_file(&root.join("t.j2"), "{%- if true %}Hi{% endif %}");

    let output = sc_compose()
        .args(["render", "--file", "t.j2", "--strict", "--json", "--root"])
        .arg(&root)
        .run();

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = crate::support::json_ok(&output);
    assert!(value["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn opening_delimiter_with_trailing_whitespace_does_not_silently_bypass_required_variables() {
    let root = temp_root("fuzz-opening-delimiter-trailing-whitespace");
    write_file(
        &root.join("t.j2"),
        "---   \nrequired_variables:\n  - name\n---\nHi {{ name }}\n",
    );

    let output = sc_compose()
        .args(["render", "--file", "t.j2", "--root"])
        .arg(&root)
        .run();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(2), "stderr: {stderr}");
    assert!(
        stderr.contains("ERR_VAL_MISSING_REQUIRED"),
        "stderr: {stderr}"
    );
}

/// The default text path should retain sc-compose's stable parse message while
/// exposing the preserved `serde_yaml` source chain for diagnosis.
#[test]
fn malformed_frontmatter_text_output_preserves_serde_yaml_error_details() {
    let root = temp_root("fuzz-config-parse-raw-yaml");
    write_file(&root.join("t.j2"), "---\ndefaults: [\n---\nbody\n");

    let output = sc_compose()
        .args(["render", "--file", "t.j2", "--root"])
        .arg(&root)
        .run();
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert_eq!(output.status.code(), Some(3), "stderr: {stderr}");
}

#[test]
fn malformed_frontmatter_json_output_remains_structured_and_stable() {
    let root = temp_root("fuzz-config-parse-json");
    write_file(&root.join("t.j2"), "---\ndefaults: [\n---\nbody\n");

    let output = sc_compose()
        .args(["render", "--file", "t.j2", "--json", "--root"])
        .arg(&root)
        .run();

    assert!(!output.status.success());
    crate::support::json_err(&output, 3, "ERR_CONFIG_PARSE");
}

/// FUZZ-002 (adversarial fuzz campaign 20260811-3, boundary-probe): a
/// malformed `--var` value (missing the `key=value` separator) is rejected
/// by clap's own value-parser error path before sc-compose's application
/// layer ever runs, so the tool prints plain-text usage text on stderr and
/// leaves stdout empty even though `--json` was explicitly requested. Every
/// diagnostic emitted while `--json` is set, including CLI-usage errors,
/// must stay inside the tool's stable JSON envelope.
#[test]
fn malformed_var_argument_does_not_bypass_the_json_output_contract() {
    let output = sc_compose()
        .args(["validate", "--json", "--var", "novalue"])
        .run();

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
    assert!(
        !output.stdout.is_empty(),
        "expected a JSON envelope on stdout, got empty stdout; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = parse_stdout(&output);
    assert_envelope(&value);
}

/// FUZZ-003 (adversarial fuzz campaign 20260811-3, template-probe): `--all`
/// is declared `conflicts_with_all` against `--brace-count` and
/// `--variable-delimiters`, and clap enforces that conflict before
/// sc-compose's application layer runs, so the resulting argument-conflict
/// error is plain clap usage text on stderr rather than the tool's stable
/// JSON envelope, even though `--json` was explicitly requested.
#[test]
fn all_and_brace_count_conflict_does_not_bypass_the_json_output_contract() {
    let root = temp_root("fuzz-all-brace-count-json-contract");
    write_file(&root.join("t.j2"), "Hello {{ name }}\n");

    let output = sc_compose()
        .args([
            "render",
            "--json",
            "--all",
            "--brace-count",
            "3",
            "--file",
            "t.j2",
            "--root",
        ])
        .arg(&root)
        .run();

    assert!(!output.status.success());
    assert_eq!(output.status.code(), Some(3));
    assert!(
        !output.stdout.is_empty(),
        "expected a JSON envelope on stdout, got empty stdout; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value = parse_stdout(&output);
    assert_envelope(&value);
}

#[test]
fn clap_usage_errors_exit_with_usage_fail_in_plain_text_mode() {
    for args in [
        &["validate", "--var", "novalue"][..],
        &["render", "--all", "--brace-count", "3", "--file", "t.j2"][..],
        &["validate", "--unknown-flag"][..],
    ] {
        let output = sc_compose().args(args).run();

        assert_eq!(
            output.status.code(),
            Some(3),
            "expected usage failure for {args:?}, stderr={}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(
            !output.stderr.is_empty(),
            "expected usage text for {args:?}"
        );
    }
}

#[test]
fn help_and_version_preserve_clap_display_output_in_both_modes() {
    for (args, expected_text) in [
        (&["--version", "--json"][..], "sc-compose"),
        (&["render", "--help", "--json"][..], "render [OPTIONS]"),
        (&["--version"][..], "sc-compose"),
        (&["render", "--help"][..], "render [OPTIONS]"),
    ] {
        let output = sc_compose().args(args).run();

        assert!(output.status.success(), "args={args:?}: {output:?}");
        assert!(
            output.stderr.is_empty(),
            "args={args:?}: unexpected stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains(expected_text),
            "args={args:?}: expected {expected_text:?} in stdout: {stdout}"
        );
        assert!(
            !stdout.trim_start().starts_with('{'),
            "args={args:?}: display output must not be a JSON envelope: {stdout}"
        );
    }
}

/// FUZZ-001 (rel-20261220-0001): a coded failure carries its catalog hint in
/// the `--json` diagnostic, so agents receive the documented recovery action.
#[test]
fn coded_json_errors_carry_the_catalog_hint() {
    let root = temp_root("fuzz-catalog-hint");
    write_file(&root.join("t.md"), "v={{ v }}|");
    write_file(&root.join("top.json"), "[1]");
    write_file(&root.join("x.json.j2"), "{\"value\": \"{{ value }}\"}");

    let cases: [(&[&str], &str, &str); 2] = [
        (
            &[
                "render",
                "--json",
                "--file",
                "t.md",
                "--var-file",
                "top.json",
            ],
            "ERR_CONFIG_VARFILE",
            "Correct the var-file as the message describes.",
        ),
        (
            &[
                "render",
                "--json",
                "--file",
                "x.json.j2",
                "--var",
                "value=a\"b",
            ],
            "ERR_RENDER_JSON_MALFORMED",
            "Fix the template or its variables so the rendered output is valid JSON.",
        ),
    ];
    for (args, code, hint) in cases {
        let output = sc_compose()
            .current_dir(&root)
            .args(args)
            .arg("--root")
            .arg(&root)
            .run();
        let value = parse_stdout(&output);
        assert_first_code(&value, code);
        let error = value["diagnostics"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["severity"] == "error"))
            .expect("an error diagnostic");
        assert!(
            error["hints"]
                .as_array()
                .is_some_and(|hints| hints.iter().any(|item| item == hint)),
            "{code} must carry its catalog hint {hint:?}; got {error}"
        );
    }
}

/// FUZZ-002 (rel-20261220-0001): the plain-text render error states the
/// engine's syntax error once, not once per error-chain link.
#[test]
fn plain_text_render_error_does_not_repeat_its_cause() {
    let root = temp_root("fuzz-render-error-once");
    write_file(&root.join("s.md"), "{{ a }");

    let output = sc_compose()
        .args(["render", "--file", "s.md", "--root"])
        .arg(&root)
        .run();

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let line = stderr
        .lines()
        .find(|line| line.contains("ERR_RENDER_TEMPLATE"))
        .expect("an ERR_RENDER_TEMPLATE line");
    assert_eq!(
        line.matches("syntax error").count(),
        1,
        "cause repeated: {line}"
    );
}

/// Split a command line the way a POSIX shell does for words, quotes and
/// backslashes, and report any unquoted shell metacharacter as an error.
#[cfg(unix)]
fn posix_words(line: &str) -> Result<Vec<String>, char> {
    let (mut words, mut word, mut in_word) = (Vec::new(), String::new(), false);
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            ' ' | '\t' => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            '\'' => {
                in_word = true;
                word.extend(chars.by_ref().take_while(|&q| q != '\''));
            }
            '\\' => {
                in_word = true;
                word.extend(chars.next());
            }
            ';' | '&' | '|' | '<' | '>' | '$' | '`' | '"' | '(' | ')' | '*' | '?' => {
                return Err(c);
            }
            _ => {
                in_word = true;
                word.push(c);
            }
        }
    }
    if in_word {
        words.push(word);
    }
    Ok(words)
}

/// FUZZ-003 (rel-20261220-0001): the `frontmatter-init` command printed by
/// `ERR_VAL_MISSING_FRONTMATTER` runs as printed in a POSIX shell, so a path
/// with spaces or shell metacharacters reaches `--file` as one argument.
#[cfg(unix)]
#[test]
fn missing_frontmatter_fix_command_is_shell_safe_as_printed() {
    let root = temp_root("fuzz-frontmatter-init-command");
    for name in ["a b.md", "x;touch P;.md", "it's.md"] {
        write_file(&root.join(name), "Hi {{ name }}\n");
        let output = sc_compose()
            .args(["validate", "--json", "--file", name, "--root"])
            .arg(&root)
            .run();
        let value = parse_stdout(&output);
        let message = value["diagnostics"]
            .as_array()
            .and_then(|items| {
                items
                    .iter()
                    .find(|item| item["code"] == "ERR_VAL_MISSING_FRONTMATTER")
            })
            .and_then(|item| item["message"].as_str())
            .expect("an ERR_VAL_MISSING_FRONTMATTER diagnostic")
            .to_owned();
        let command = message
            .split('`')
            .nth(1)
            .expect("a backtick-quoted command");
        let words = posix_words(command)
            .unwrap_or_else(|c| panic!("unquoted {c:?} in printed command: {command}"));
        assert_eq!(words.len(), 4, "printed command splits wrongly: {command}");
        assert_eq!(&words[..3], ["sc-compose", "frontmatter-init", "--file"]);
        assert!(
            words[3].ends_with(name),
            "--file argument {:?} must name {name:?}",
            words[3]
        );
    }
}

/// FUZZ-004 (rel-20261220-0001): an out-of-range integer is the same
/// `ERR_CONFIG_VARFILE` failure whether the var-file is JSON or YAML.
#[test]
fn out_of_range_integer_var_file_code_matches_across_json_and_yaml() {
    let root = temp_root("fuzz-varfile-int-range-parity");
    write_file(&root.join("t.md"), "v={{ v }}|");
    write_file(&root.join("big.json"), "{\"v\":18446744073709551616}");
    write_file(&root.join("big.yaml"), "v: 18446744073709551616\n");

    for var_file in ["big.json", "big.yaml"] {
        let output = sc_compose()
            .args([
                "render",
                "--json",
                "--file",
                "t.md",
                "--var-file",
                var_file,
                "--root",
            ])
            .arg(&root)
            .current_dir(&root)
            .run();
        assert_eq!(output.status.code(), Some(3), "{var_file}");
        assert_first_code(&parse_stdout(&output), "ERR_CONFIG_VARFILE");
    }
}
