//! Literal-to-variable template initialization (ADR-0006).

use std::path::Path;

use crate::template_header::{TemplateHeader, serialize_header};
use crate::types::{default_pass_number, normalize_pass_number};
use crate::{
    ComposeError, ConfigError, DiagnosticCode, FrontmatterInitResult, RecoveryHint,
    RecoveryHintKind, VariableName, is_json_template_path, parse_template_document,
};

/// Options for converting literal values into a template.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TemplateInitOptions {
    /// Replace an existing frontmatter header.
    pub force: bool,
    /// Return the proposed template without writing it.
    pub dry_run: bool,
}

/// One pass of literal replacements for template initialization.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TemplateInitPass {
    /// Render pass; zero retains the legacy default of pass one.
    pub pass_number: u8,
    /// Variable names and their literal values in the original document.
    pub variables: Vec<(VariableName, String)>,
}

impl TemplateInitPass {
    /// Validate literal replacement names without changing order or duplicates.
    ///
    /// # Errors
    /// Returns `ERR_CONFIG_PARSE` when a variable name is invalid.
    pub fn try_new(
        pass_number: u8,
        pairs: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, ConfigError> {
        let variables = pairs
            .into_iter()
            .map(|(name, value)| {
                VariableName::new(name.clone())
                    .map(|name| (name, value))
                    .map_err(|error| {
                        ConfigError::new(
                            DiagnosticCode::ErrConfigParse,
                            format!("invalid template-init variable `{name}`: {error}"),
                        )
                    })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            pass_number,
            variables,
        })
    }
}

#[derive(Clone, Debug)]
struct PlannedReplacement {
    pass_number: u8,
    variable_name: VariableName,
    value: String,
    brace_count: usize,
}

impl PlannedReplacement {
    fn render_token(&self) -> String {
        format!(
            "{} {} {}",
            "{".repeat(self.brace_count),
            self.variable_name.as_str(),
            "}".repeat(self.brace_count)
        )
    }
}

/// Convert literal values in a file into a single- or multi-pass template.
///
/// Replacements are reserved longest-first, with higher pass numbers breaking ties.
/// A dry run returns the generated document without writing it.
///
/// # Errors
/// Returns [`ComposeError`] for unreadable or protected files, missing/overlapping
/// replacements, invalid existing frontmatter, or header serialization failures.
pub fn template_init(
    path: impl AsRef<Path>,
    passes: &[TemplateInitPass],
    options: TemplateInitOptions,
) -> Result<FrontmatterInitResult, ComposeError> {
    let TemplateInitOptions { force, dry_run } = options;
    if passes.is_empty() {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            "template-init requires at least one --pass N group",
        )
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: "pass one or more --pass N groups followed by --var key=value replacements"
                .to_owned(),
        }))
        .into());
    }
    let canonical = std::fs::canonicalize(path.as_ref()).map_err(|error| {
        template_io_error(
            error,
            DiagnosticCode::ErrConfigParse,
            "failed to canonicalize template-init target",
            path.as_ref(),
        )
    })?;
    let contents = std::fs::read_to_string(&canonical).map_err(|error| {
        template_io_error(
            error,
            DiagnosticCode::ErrConfigParse,
            "failed to read template",
            &canonical,
        )
    })?;
    let parsed = parse_template_document(&contents)?;
    if parsed.frontmatter().is_some() && !force {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigReadonly,
            "frontmatter already exists; rerun with --force to rewrite it",
        )
        .into());
    }

    let replacements = plan_replacements(passes);
    let rewritten_body =
        apply_replacements(&contents, &replacements, is_json_template_path(&canonical))?;
    let frontmatter_text = build_stacked_frontmatter(passes, is_json_template_path(&canonical))?;
    let template_text = format!(
        "{frontmatter_text}{}",
        rewritten_body.trim_start_matches(['\n', '\r'])
    );
    let would_change = template_text != contents;

    if !dry_run && would_change {
        std::fs::write(&canonical, &template_text).map_err(|error| {
            template_io_error(
                error,
                DiagnosticCode::ErrConfigReadonly,
                "failed to write template",
                &canonical,
            )
        })?;
    }

    Ok(FrontmatterInitResult {
        target_path: canonical,
        frontmatter_text,
        template_text,
        discovered_variables: replacements
            .iter()
            .map(|replacement| replacement.variable_name.clone())
            .collect(),
        changed: !dry_run && would_change,
        would_change,
    })
}

fn template_io_error(
    error: std::io::Error,
    code: DiagnosticCode,
    action: &str,
    path: &Path,
) -> ConfigError {
    ConfigError::new(code, format!("{action}: {}", path.display()))
        .with_source(error)
        .with_recovery_hint(RecoveryHint::new(RecoveryHintKind::InspectPath {
            path: path.to_path_buf(),
        }))
}

fn plan_replacements(passes: &[TemplateInitPass]) -> Vec<PlannedReplacement> {
    let mut replacements = Vec::new();
    for init_pass in passes {
        let brace_count = usize::from(normalize_pass_number(init_pass.pass_number)) + 1;
        for (name, value) in &init_pass.variables {
            replacements.push(PlannedReplacement {
                pass_number: normalize_pass_number(init_pass.pass_number),
                variable_name: name.clone(),
                value: value.clone(),
                brace_count,
            });
        }
    }
    replacements.sort_by(|left, right| {
        right
            .value
            .len()
            .cmp(&left.value.len())
            .then_with(|| right.pass_number.cmp(&left.pass_number))
    });
    replacements
}

fn apply_replacements(
    original: &str,
    replacements: &[PlannedReplacement],
    consume_json_string_quotes: bool,
) -> Result<String, ConfigError> {
    let mut missing = Vec::new();
    for replacement in replacements {
        if !original.contains(&replacement.value) {
            missing.push(format!(
                "{}={}",
                replacement.variable_name.as_str(),
                replacement.value
            ));
        }
    }
    if !missing.is_empty() {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            format!(
                "values not found in file: {}. Check for typos or differences in whitespace/encoding.",
                missing.join(", ")
            ),
        ));
    }

    let mut occupied = Vec::<(usize, usize)>::new();
    let mut planned = Vec::<(usize, usize, String)>::new();
    let mut unavailable = Vec::new();

    for replacement in replacements {
        let spans = find_available_spans(
            original,
            &replacement.value,
            &occupied,
            consume_json_string_quotes,
        );
        if spans.is_empty() {
            unavailable.push(format!(
                "{}={}",
                replacement.variable_name.as_str(),
                replacement.value
            ));
            continue;
        }
        for (start, end) in spans {
            occupied.push((start, end));
            planned.push((start, end, replacement.render_token()));
        }
    }

    if !unavailable.is_empty() {
        return Err(ConfigError::new(
            DiagnosticCode::ErrConfigParse,
            format!(
                "values could not be substituted without overlap: {}. Check for typos, duplicate literal assignments, or overlapping replacements.",
                unavailable.join(", ")
            ),
        ));
    }

    planned.sort_by_key(|(start, _, _)| *start);
    let mut rewritten = String::with_capacity(original.len());
    let mut cursor = 0;
    for (start, end, token) in planned {
        rewritten.push_str(&original[cursor..start]);
        rewritten.push_str(&token);
        cursor = end;
    }
    rewritten.push_str(&original[cursor..]);
    Ok(rewritten)
}

fn find_available_spans(
    haystack: &str,
    needle: &str,
    occupied: &[(usize, usize)],
    consume_json_string_quotes: bool,
) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut search_from = 0;
    while let Some(relative_start) = haystack[search_from..].find(needle) {
        let value_start = search_from + relative_start;
        let value_end = value_start + needle.len();
        let consumes_quotes = consume_json_string_quotes
            && value_start > 0
            && value_end < haystack.len()
            && haystack.as_bytes()[value_start - 1] == b'"'
            && haystack.as_bytes()[value_end] == b'"';
        let start = if consumes_quotes {
            value_start - 1
        } else {
            value_start
        };
        let end = if consumes_quotes {
            value_end + 1
        } else {
            value_end
        };
        if !occupied
            .iter()
            .any(|(taken_start, taken_end)| start < *taken_end && end > *taken_start)
        {
            spans.push((start, end));
        }
        search_from = value_end;
    }
    spans
}

fn build_stacked_frontmatter(
    passes: &[TemplateInitPass],
    is_json_template: bool,
) -> Result<String, ConfigError> {
    let single_pass_compat =
        passes.len() == 1 && normalize_pass_number(passes[0].pass_number) == default_pass_number();
    if single_pass_compat {
        let variables = passes[0]
            .variables
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        return crate::frontmatter_init::build_frontmatter(&variables, is_json_template);
    }

    let mut text = String::new();
    for init_pass in passes {
        let header = TemplateHeader {
            pass: Some(normalize_pass_number(init_pass.pass_number)),
            required_variables: init_pass
                .variables
                .iter()
                .map(|(name, _)| name.as_str().to_owned())
                .collect(),
            defaults: init_pass
                .variables
                .iter()
                .map(|(name, value)| (name.as_str().to_owned(), value.clone()))
                .collect(),
            json_escape_mode: is_json_template.then_some("auto"),
        };
        let yaml = serialize_header(&header)?;
        text.push_str("---\n");
        text.push_str(&yaml);
        text.push_str("---\n");
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{TemplateInitPass, normalize_pass_number, serialize_header, template_init};
    use crate::{Renderer, VariableName, parse_template_document};
    use serde::ser::{Error as _, Serializer};

    #[test]
    fn template_init_builds_multi_pass_template() {
        let root = temp_root("template_init_multi_pass");
        let template = root.join("agent.md");
        write_file(&template, "deploy test for wyvern");

        let result = template_init(
            &template,
            &[
                TemplateInitPass {
                    pass_number: 2,
                    variables: vec![(VariableName::new("team").unwrap(), "wyvern".to_owned())],
                },
                TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(VariableName::new("task").unwrap(), "test".to_owned())],
                },
            ],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap();

        assert!(result.template_text.contains("pass: 2"));
        assert!(result.template_text.contains("pass: 1"));
        assert!(result.template_text.contains("{{{ team }}}"));
        assert!(result.template_text.contains("{{ task }}"));
    }

    #[test]
    fn template_init_single_pass_matches_legacy_frontmatter_shape() {
        let root = temp_root("template_init_single_pass");
        let template = root.join("agent.md");
        write_file(&template, "deploy test");

        let result = template_init(
            &template,
            &[TemplateInitPass {
                pass_number: 1,
                variables: vec![(VariableName::new("task").unwrap(), "test".to_owned())],
            }],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap();

        assert_eq!(
            result.frontmatter_text,
            "---\nrequired_variables:\n  - task\ndefaults: {}\nmetadata: {}\n---\n"
        );
        assert!(result.template_text.contains("{{ task }}"));
        assert!(!result.template_text.contains("pass: 1"));
    }

    #[test]
    fn template_init_json_round_trips_string_values_through_render() {
        let root = temp_root("template_init_json_round_trip");
        let template = root.join("payload.json");
        let original = "{\n  \"worktree_path\": \"/tmp/wt\",\n  \"enabled\": true\n}";
        write_file(&template, original);

        let result = template_init(
            &template,
            &[TemplateInitPass {
                pass_number: 1,
                variables: vec![(
                    VariableName::new("worktree_path").unwrap(),
                    "/tmp/wt".to_owned(),
                )],
            }],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap();

        assert!(result.template_text.contains("json_escape_mode: auto"));
        let parsed = parse_template_document(&result.template_text).unwrap();
        assert!(
            parsed
                .body()
                .contains("\"worktree_path\": {{ worktree_path }}")
        );

        let rendered = Renderer::new()
            .render_named(
                "payload.json.j2",
                parsed.body(),
                serde_json::json!({"worktree_path": "/tmp/wt"}),
            )
            .unwrap();
        assert_eq!(rendered, original);
    }

    #[test]
    fn fuzz_001_template_init_uses_shared_json_path_detector() {
        let root = temp_root("template_init_json_path_variants");
        for (fixture, file_name) in [
            ("uppercase-content", "payload.JSON.j2"),
            ("uppercase-template", "payload.json.J2"),
            ("stacked-suffix", "payload.json.j2.j2"),
        ] {
            let template = root.join(fixture).join(file_name);
            write_file(&template, "{\"worktree_path\": \"/tmp/wt\"}\n");

            let result = template_init(
                &template,
                &[TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(
                        VariableName::new("worktree_path").unwrap(),
                        "/tmp/wt".to_owned(),
                    )],
                }],
                crate::TemplateInitOptions {
                    force: false,
                    dry_run: true,
                },
            )
            .unwrap_or_else(|error| panic!("template-init failed for {file_name}: {error}"));

            assert!(
                result.template_text.contains("json_escape_mode: auto"),
                "template-init misclassified {file_name}: {}",
                result.template_text
            );
            assert!(
                result
                    .template_text
                    .contains("\"worktree_path\": {{ worktree_path }}"),
                "template-init retained legacy quoting for {file_name}: {}",
                result.template_text
            );
        }
    }

    #[test]
    fn template_init_replaces_longest_value_first() {
        let root = temp_root("template_init_longest_first");
        let template = root.join("agent.md");
        write_file(&template, "/home/wyvern/worktrees/wyvern owned by wyvern");

        let result = template_init(
            &template,
            &[
                TemplateInitPass {
                    pass_number: 2,
                    variables: vec![(
                        VariableName::new("worktree_path").unwrap(),
                        "/home/wyvern/worktrees/wyvern".to_owned(),
                    )],
                },
                TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(VariableName::new("team").unwrap(), "wyvern".to_owned())],
                },
            ],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap();

        assert!(
            result
                .template_text
                .contains("{{{ worktree_path }}} owned by {{ team }}")
        );
        assert!(
            !result
                .template_text
                .contains("{{ team }}/worktrees/{{ team }}")
        );
    }

    #[test]
    fn template_init_rejects_duplicate_literal_assignments() {
        let root = temp_root("template_init_duplicate_literal");
        let template = root.join("agent.md");
        write_file(&template, "alpha alpha");

        let error = template_init(
            &template,
            &[
                TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(VariableName::new("first").unwrap(), "alpha".to_owned())],
                },
                TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(VariableName::new("second").unwrap(), "alpha".to_owned())],
                },
            ],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap_err();

        assert_eq!(error.code(), Some(crate::DiagnosticCode::ErrConfigParse));
    }

    #[test]
    fn template_init_does_not_rewrite_inside_inserted_tokens() {
        let root = temp_root("template_init_token_overlap");
        let template = root.join("agent.md");
        write_file(&template, "team me");

        let result = template_init(
            &template,
            &[
                TemplateInitPass {
                    pass_number: 2,
                    variables: vec![(VariableName::new("team_name").unwrap(), "team".to_owned())],
                },
                TemplateInitPass {
                    pass_number: 1,
                    variables: vec![(VariableName::new("suffix").unwrap(), "me".to_owned())],
                },
            ],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap();

        assert!(
            result
                .template_text
                .contains("{{{ team_name }}} {{ suffix }}")
        );
        assert!(
            !result
                .template_text
                .contains("{{{ tea{{ suffix }}_name }}}")
        );
    }

    #[test]
    fn template_init_reports_values_not_found() {
        let root = temp_root("template_init_missing_value");
        let template = root.join("agent.md");
        write_file(&template, "deploy test");

        let error = template_init(
            &template,
            &[TemplateInitPass {
                pass_number: 1,
                variables: vec![(VariableName::new("team").unwrap(), "wyvern".to_owned())],
            }],
            crate::TemplateInitOptions {
                force: false,
                dry_run: true,
            },
        )
        .unwrap_err();

        assert_eq!(error.code(), Some(crate::DiagnosticCode::ErrConfigParse));
    }

    #[test]
    fn init_pass_zero_normalizes_to_default_pass_number() {
        assert_eq!(normalize_pass_number(0), 1);
    }

    #[test]
    fn build_stacked_frontmatter_serialization_failure_is_structured() {
        struct FailingSerialize;

        impl serde::Serialize for FailingSerialize {
            fn serialize<S>(&self, _serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                Err(S::Error::custom("boom"))
            }
        }

        let error = serialize_header(&FailingSerialize).unwrap_err();
        assert!(
            std::error::Error::source(&error)
                .unwrap()
                .is::<serde_yaml::Error>()
        );
    }

    fn temp_root(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("sc-compose-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn write_file(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }
}
