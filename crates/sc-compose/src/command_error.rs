use std::error::Error as _;
use std::fmt::{self, Write as _};

use sc_error::Error;

#[derive(Debug, Clone)]
pub(crate) struct CommandError {
    pub(crate) exit_code: i32,
    pub(crate) error: Error,
    /// The failure is a write to stdout, so the JSON error document cannot be written there either.
    pub(crate) stdout_failed: bool,
}

impl CommandError {
    pub(crate) fn new(error: Error) -> Self {
        let exit_code = exit_for(error.class());
        Self::with_exit(error, exit_code)
    }

    pub(crate) fn with_exit(error: Error, exit_code: i32) -> Self {
        Self {
            exit_code,
            error,
            stdout_failed: false,
        }
    }

    pub(crate) fn stdout_write(error: Error) -> Self {
        let mut result = Self::new(error);
        result.stdout_failed = true;
        result
    }

    pub(crate) fn is_display(error: &clap::Error) -> bool {
        matches!(
            error.kind(),
            clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
        )
    }

    /// Library parse errors retain their complete document; other failures are usage errors.
    pub(crate) fn parse(error: &crate::cli::CliError) -> Self {
        let (text, library) = match error {
            crate::cli::CliError::Var(library) => (String::new(), Some(library.clone())),
            crate::cli::CliError::Clap(clap) => (
                clap.render().to_string().trim_end().to_owned(),
                clap.source()
                    .and_then(|source| source.downcast_ref::<Error>())
                    .cloned(),
            ),
        };
        Self::new(library.unwrap_or_else(|| Error::usage(&text).with_message(text)))
    }
}

impl From<Error> for CommandError {
    fn from(error: Error) -> Self {
        Self::new(error)
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&human_text(&self.error))
    }
}

/// Plain text from the data `Error::to_json` serialises: headline or validation findings,
/// then causes, attempted paths, path, allowed roots, and recovery hints not already printed.
pub(crate) fn human_text(error: &Error) -> String {
    let fields = error.fields();
    let mut lines = Vec::new();
    match error.detail::<sc_composer::ValidationDiagnostics>() {
        Some(findings) if !findings.0.is_empty() => lines.extend(
            findings
                .0
                .iter()
                .map(crate::commands::compose::diagnostic_text),
        ),
        _ => lines.push(headline(error, &fields)),
    }
    lines.extend(std::iter::successors(error.source(), |link| (*link).source()).map(cause_line));
    let paths = detail_list(&fields, "attempted_paths");
    if !paths.is_empty() {
        lines.push("Attempted paths:".to_owned());
        lines.extend(paths.iter().filter_map(|path| match path {
            sc_error::Field::Text(path) => Some(sc_composer::escape_human_text(path)),
            _ => None,
        }));
    }
    if let Some(sc_error::Field::Text(path)) = fields
        .details
        .iter()
        .find_map(|(key, value)| (*key == "path").then_some(value))
        && !lines.iter().any(|line| line.contains(path))
    {
        lines.push(format!("path: {}", sc_composer::escape_human_text(path)));
    }
    lines.extend(roots_block(&fields));
    for hint in &fields.hints {
        let line = format!("recovery: {}", sc_composer::escape_human_text(hint));
        if !lines
            .iter()
            .any(|text| text.lines().any(|printed| printed == line))
        {
            lines.push(line);
        }
    }
    lines.join("\n")
}

/// `CODE: message`, then the render site and the include chain when the error carries them.
fn headline(error: &Error, fields: &sc_error::ErrorFields<'_>) -> String {
    let mut line = format!("{}: {}", fields.code.wire(), fields.message);
    if let Some(site) = sc_composer::render_site(error) {
        let _ = write!(line, " (in {site})");
    }
    let chain = sc_composer::include_chain(error);
    if !chain.is_empty() {
        let _ = write!(
            line,
            " | include_chain={}",
            sc_composer::include_chain_text(chain)
        );
    }
    line
}

fn cause_line(link: &(dyn std::error::Error + 'static)) -> String {
    match link.downcast_ref::<Error>() {
        Some(nested) => format!("caused by: {}: {}", nested.code().wire(), nested.message()),
        None => format!("caused by: {link}"),
    }
}

fn roots_block(fields: &sc_error::ErrorFields<'_>) -> Option<String> {
    let roots = detail_list(fields, "allowed_roots");
    let skipped = detail_list(fields, "skipped_roots");
    let text = |root, key| detail_text(root, key).unwrap_or_default();
    let named = roots.iter().map(|root| {
        let name = detail_text(root, "name").map(|name| format!("{name}: "));
        let source = detail_text(root, "source").map(|source| format!(" ({source})"));
        format!(
            "{}{}{}",
            name.unwrap_or_default(),
            text(root, "path"),
            source.unwrap_or_default()
        )
    });
    let lines: Vec<_> = named
        .chain(
            skipped
                .iter()
                .map(|root| format!("{}, skipped", text(root, "reason"))),
        )
        .collect();
    (!lines.is_empty()).then(|| format!("Allowed roots:\n{}", lines.join("\n")))
}

fn detail_list<'a>(fields: &'a sc_error::ErrorFields<'_>, name: &str) -> &'a [sc_error::Field] {
    fields
        .details
        .iter()
        .find_map(|(key, value)| match value {
            sc_error::Field::List(items) if *key == name => Some(items.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}

fn detail_text<'a>(field: &'a sc_error::Field, name: &str) -> Option<&'a str> {
    let sc_error::Field::Object(entries) = field else {
        return None;
    };
    entries.iter().find_map(|(key, value)| match value {
        sc_error::Field::Text(text) if key == name => Some(text.as_str()),
        _ => None,
    })
}

impl std::error::Error for CommandError {}

#[cfg(test)]
mod write_error_tests {
    #[test]
    fn append_precondition_error_preserves_json_path_and_escapes_recovery_text() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("records\u{202e}.jsonl");
        std::fs::write(&path, "{}").unwrap();
        let composed = sc_composer::ComposeResult {
            rendered_text: "{}".to_owned(),
            resolve_result: sc_composer::ResolveResult {
                resolved_path: "record.json.j2".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let native = sc_composer::write_composed(
            &composed,
            Some(&path),
            sc_composer::WriteOptions {
                dry_run: false,
                append: true,
            },
        )
        .unwrap_err();
        let error = super::CommandError::new(native);
        let document: serde_json::Value = serde_json::from_str(&error.error.to_json()).unwrap();
        assert_eq!(document["code"], "ERR_RENDER_APPEND_NO_FINAL_NEWLINE");
        assert_eq!(document["details"]["path"], serde_json::json!(path));
        let human = error.to_string();
        assert!(!human.contains('\u{202e}'), "{human:?}");
        assert!(
            !human
                .chars()
                .any(|character| character.is_control() && character != '\n')
        );
        let hint = human
            .lines()
            .find(|line| line.starts_with("recovery: inspect "))
            .unwrap();
        assert!(hint.ends_with("records\\u{202E}.jsonl"), "{hint}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
    }
}

pub(crate) fn exit_for(class: sc_error::Class) -> i32 {
    crate::exit_codes::CLASS_EXIT
        .iter()
        .find_map(|(known, exit)| (*known == class).then_some(*exit))
        .unwrap_or(crate::exit_codes::VALIDATION_OR_RENDER_FAIL)
}

#[cfg(test)]
mod exit_class_tests {
    use super::exit_for;
    #[derive(Debug)]
    enum V190Class {
        Resolve,
        Include,
        Validation,
        Render,
        Config,
        Extract,
        Notice,
    }
    use V190Class::*;
    const V190: &[(&str, V190Class, i32)] =
        include!("../../sc-composer/tests/data/error_class_v190.in");

    #[test]
    fn every_code_keeps_its_v190_exit_status() {
        let codes: Vec<_> = sc_composer::codes::ALL
            .iter()
            .chain(sc_compose_config::codes::ALL)
            .collect();
        assert_eq!(codes.len(), 96);
        assert_eq!(V190.len(), 96);
        for (wire, _, exit) in V190 {
            let code = codes
                .iter()
                .find(|code| code.wire() == *wire)
                .unwrap_or_else(|| panic!("missing {wire}"));
            assert_eq!(exit_for(code.class()), *exit, "{wire}");
        }
    }
    #[test]
    fn beads_codes_keep_the_v190_exit_rule() {
        for code in sc_composer_beads::codes::ALL {
            let expected = if code.class() == sc_composer_beads::codes::REQUEST {
                3
            } else {
                2
            };
            assert_eq!(exit_for(code.class()), expected, "{}", code.wire());
        }
    }
    #[test]
    fn library_codes_none_duplicate_a_standard_wire() {
        assert!(
            sc_error::duplicate_wires(&[
                sc_composer::codes::ALL,
                sc_compose_config::codes::ALL,
                sc_composer_beads::codes::ALL,
                sc_error::standard::ALL,
            ])
            .is_empty()
        );
    }
    #[test]
    fn linked_libraries_agree_on_what_each_class_means() {
        assert!(
            sc_error::conflicting_classes(&[
                sc_composer::codes::CATALOG,
                sc_composer_beads::codes::CATALOG,
                sc_compose_config::codes::CATALOG,
                sc_error::standard::CATALOG,
            ])
            .is_empty()
        );
    }
    #[test]
    fn uncovered_classes_have_an_exit() {
        let classes: Vec<_> = sc_composer::codes::CLASSES
            .iter()
            .chain(sc_composer_beads::codes::CLASSES)
            .chain(sc_compose_config::codes::CLASSES)
            .chain(sc_error::standard::CLASSES)
            .copied()
            .collect();
        assert!(sc_error::uncovered_classes(crate::exit_codes::CLASS_EXIT, &classes).is_empty());
    }
    #[test]
    fn exit_for_unknown_class_falls_back_to_validation() {
        sc_error::error_codes! { classes { OTHER } }
        assert_eq!(ALL, []);
        assert_eq!(
            exit_for(CATALOG.classes[0]),
            crate::exit_codes::VALIDATION_OR_RENDER_FAIL
        );
    }
}

#[cfg(test)]
mod usage_code_tests {
    use super::CommandError;
    use crate::cli::parse_cli_from;

    #[test]
    fn unknown_argument_is_usage() {
        let error = parse_cli_from(["sc-compose", "render", "--bogus"]).unwrap_err();
        let error = CommandError::parse(&error);
        assert_eq!(error.error.code(), sc_error::standard::ERR_USAGE);
        assert_eq!(error.exit_code, 3);
    }

    #[test]
    fn pass_group_misuse_is_usage() {
        let error = parse_cli_from(["sc-compose", "render", "--pass", "1"]).unwrap_err();
        assert_eq!(
            CommandError::parse(&error).error.code(),
            sc_error::standard::ERR_USAGE
        );
    }

    #[test]
    fn var_without_separator_keeps_the_library_code() {
        let error = parse_cli_from(["sc-compose", "render", "--var", "bad"]).unwrap_err();
        let error = CommandError::parse(&error);
        assert_eq!(error.error.code(), sc_error::standard::ERR_ARGUMENT);
        let document: serde_json::Value = serde_json::from_str(&error.error.to_json()).unwrap();
        assert_eq!(document["details"]["argument"]["given"], "bad");
        assert_eq!(error.exit_code, 3);
    }

    #[test]
    fn value_parser_error_keeps_the_library_code_through_clap() {
        for args in [
            vec!["sc-compose", "verify", "deployed", "--builtin-var", "bad"],
            vec!["sc-compose", "bead", "pour", "formula.toml", "--var", "bad"],
        ] {
            let error = parse_cli_from(args).unwrap_err();
            let crate::cli::CliError::Clap(clap) = &error else {
                panic!("clap parser error");
            };
            assert!(
                std::error::Error::source(clap)
                    .unwrap()
                    .is::<sc_error::Error>()
            );
            let error = CommandError::parse(&error);
            assert_eq!(error.error.code(), sc_error::standard::ERR_ARGUMENT);
            let document: serde_json::Value = serde_json::from_str(&error.error.to_json()).unwrap();
            assert_eq!(document["details"]["argument"]["given"], "bad");
        }
    }

    #[test]
    fn help_and_version_are_not_failures() {
        for flag in ["--help", "--version"] {
            let error = parse_cli_from(["sc-compose", flag])
                .unwrap_err()
                .into_clap();
            assert!(CommandError::is_display(&error));
            assert_eq!(error.exit_code(), 0);
        }
    }

    #[test]
    fn human_text_prints_each_cause_on_its_own_line() {
        let error = sc_error::Error::internal("first").with_source(
            sc_error::Error::internal("second").with_source(
                sc_error::Error::internal("third").with_source(sc_error::Error::internal("fourth")),
            ),
        );
        assert_eq!(
            CommandError::new(error).to_string(),
            format!(
                "ERR_INTERNAL: internal error: first\ncaused by: ERR_INTERNAL: internal error: second\ncaused by: ERR_INTERNAL: internal error: third\ncaused by: ERR_INTERNAL: internal error: fourth\nrecovery: {}",
                sc_error::standard::ERR_INTERNAL.hint()
            )
        );
    }

    #[test]
    fn display_prints_a_with_hint_only_hint() {
        let error =
            sc_error::Error::argument("name", "a name", "bad").with_hint("inspect\nname\u{202e}");
        let text = CommandError::new(error).to_string();
        assert!(
            text.contains("\nrecovery: inspect\\u{000A}name\\u{202E}"),
            "{text:?}"
        );
        assert!(text.contains("\nrecovery: Pass `name` as a name."));
    }

    #[test]
    fn printed_hints_equal_the_complete_document_hint_list() {
        let error = sc_error::Error::argument("name", "a valid name", "bad")
            .with_hint("review chosen name");
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        let text = CommandError::new(error).to_string();
        let printed: Vec<_> = text
            .lines()
            .skip(1)
            .map(|line| line.strip_prefix("recovery: ").expect("recovery line"))
            .collect();
        assert_eq!(serde_json::json!(printed), document["hints"]);
        assert_eq!(
            printed,
            ["review chosen name", "Pass `name` as a valid name."]
        );
    }

    #[test]
    fn exit_table_covers_standard_classes() {
        assert!(
            sc_error::uncovered_classes(crate::exit_codes::CLASS_EXIT, sc_error::standard::CLASSES)
                .is_empty()
        );
    }
}

#[cfg(test)]
mod human_text_tests {
    use super::human_text;
    use sc_error::{Error, Field};

    #[test]
    fn human_text_causes_equal_the_json_cause_list() {
        let error = Error::internal("outer").with_source(std::io::Error::other("inner"));
        let document: serde_json::Value = serde_json::from_str(&error.to_json()).unwrap();
        let text = human_text(&error);
        let printed: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("caused by: "))
            .collect();
        let expected: Vec<_> = document["cause"]
            .as_array()
            .unwrap()
            .iter()
            .map(|cause| cause["message"].as_str().unwrap())
            .collect();
        assert_eq!(printed, expected);
    }

    #[test]
    fn include_chain_prints_for_any_class_with_one_link() {
        let error = sc_composer::codes::err_include_escape("x")
            .with_detail(sc_composer::IncludeChain(vec!["a.j2".into()]));
        assert_eq!(
            human_text(&error).lines().next().unwrap(),
            "ERR_INCLUDE_ESCAPE: x | include_chain=a.j2"
        );
    }

    #[test]
    fn allowed_roots_precede_recovery() {
        let error = Error::usage("x")
            .with_message("x")
            .with_field(
                "allowed_roots",
                Field::List(vec![
                    Field::Object(vec![
                        ("name".into(), "root".into()),
                        ("path".into(), "/r".into()),
                        ("source".into(), "enforced root".into()),
                    ]),
                    Field::Object(vec![
                        ("name".into(), Field::Null),
                        ("path".into(), "/s".into()),
                        ("source".into(), Field::Null),
                    ]),
                ]),
            )
            .with_field(
                "skipped_roots",
                Field::List(vec![Field::Object(vec![
                    ("name".into(), "m".into()),
                    ("reason".into(), "m does not exist".into()),
                ])]),
            );
        assert_eq!(
            human_text(&error),
            format!(
                "ERR_USAGE: x\nAllowed roots:\nroot: /r (enforced root)\n/s\nm does not exist, skipped\nrecovery: {}",
                sc_error::standard::ERR_USAGE.hint()
            )
        );
    }

    #[test]
    fn validation_findings_print_once_with_their_cause_and_hint() {
        let mut diagnostic = sc_composer::Diagnostic::new(
            sc_composer::DiagnosticSeverity::Error,
            sc_composer::codes::ERR_VAL_EMPTY,
            "m",
        );
        diagnostic.cause = Some(vec!["why".into()]);
        let error = sc_composer::codes::err_val_empty()
            .with_detail(sc_composer::ValidationDiagnostics(vec![diagnostic]));
        assert_eq!(
            human_text(&error),
            "[error] ERR_VAL_EMPTY: m\ncaused by: why\nrecovery: Add content to the template body."
        );
    }
}
