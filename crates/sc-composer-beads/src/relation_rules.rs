//! Expansion of optional formula relation-rule sidecars.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::error::{RelationRuleInvalidReason as Reason, fill, messages};
use crate::execute::NormalizedRequest;
use crate::paths::public_path_buf;
use crate::{BeadComposeError, BeadComposeRequest, BeadEndpoint, BeadRelation};

type RuleResult<T> = Result<T, BeadComposeError>;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Sidecar {
    default_option: Option<String>,
    options: BTreeMap<String, OptionRules>,
    relations: Vec<Rule>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OptionRules {
    relations: Vec<Rule>,
}

#[derive(Clone, Deserialize)]
struct Rule {
    from: String,
    to: String,
    #[serde(rename = "type")]
    kind: crate::BeadDependencyType,
    each: Option<String>,
}

/// Resolve a formula's optional sidecar and append its expanded relations.
pub(crate) fn apply(
    request: &mut BeadComposeRequest,
    normalized: &NormalizedRequest,
) -> RuleResult<()> {
    let Some(path) = sidecar_path(&normalized.template) else {
        return Ok(());
    };
    let canonical = match fs::canonicalize(&path) {
        Ok(path) => path,
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound
                && fs::symlink_metadata(&path).is_err() =>
        {
            return Ok(());
        }
        Err(error) => return Err(invalid(&path, Reason::SidecarInvalid, error)),
    };
    if !std::iter::once(&normalized.working_directory)
        .chain(normalized.allowed_roots.iter())
        .any(|root| canonical.starts_with(root))
    {
        return Err(BeadComposeError::TemplateOutsideWorkingDirectory {
            path: public_path_buf(&canonical),
        });
    }
    let contents = fs::read_to_string(&canonical)
        .map_err(|error| invalid(&canonical, Reason::SidecarInvalid, error))?;
    let sidecar: Sidecar = serde_json::from_str(&contents)
        .map_err(|error| invalid(&path, Reason::SidecarInvalid, error))?;
    let mut variables: BTreeMap<String, Value> = request
        .compose_variables
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    for (name, value) in &request.bead_variables {
        variables
            .entry(name.clone())
            .or_insert_with(|| Value::String(value.clone()));
    }
    let expanded = expand(&sidecar, &variables, &path)?;
    append_unique(&mut request.relations, expanded);
    Ok(())
}

fn append_unique(relations: &mut Vec<BeadRelation>, expanded: Vec<BeadRelation>) {
    for relation in expanded {
        if !relations.contains(&relation) {
            relations.push(relation);
        }
    }
}

fn sidecar_path(template: &Path) -> Option<PathBuf> {
    let name = template.file_name()?.to_str()?;
    let stem = name
        .strip_suffix(".formula.toml.j2")
        .or_else(|| name.strip_suffix(".formula.json.j2"))?;
    Some(template.with_file_name(format!("{stem}.relations.json")))
}

fn expand(
    sidecar: &Sidecar,
    variables: &BTreeMap<String, Value>,
    path: &Path,
) -> RuleResult<Vec<BeadRelation>> {
    let selected = if sidecar.options.is_empty() {
        None
    } else {
        let option = match variables.get("option") {
            Some(Value::String(option)) => option,
            Some(_) => {
                return Err(invalid(
                    path,
                    Reason::VariableNotScalar,
                    messages::OPTION_NOT_STRING,
                ));
            }
            None => sidecar
                .default_option
                .as_deref()
                .ok_or_else(|| invalid(path, Reason::OptionRequired, messages::OPTION_MISSING))?,
        };
        Some(sidecar.options.get(option).ok_or_else(|| {
            invalid(
                path,
                Reason::UnknownOption,
                fill(messages::UNKNOWN_OPTION, &[("option", &option)]),
            )
        })?)
    };
    let mut relations = Vec::new();
    if let Some(option) = selected {
        append_rules(&mut relations, &option.relations, variables, path)?;
    }
    append_rules(&mut relations, &sidecar.relations, variables, path)?;
    Ok(relations)
}

fn append_rules(
    relations: &mut Vec<BeadRelation>,
    rules: &[Rule],
    variables: &BTreeMap<String, Value>,
    path: &Path,
) -> RuleResult<()> {
    for rule in rules {
        let each_values = if let Some(name) = &rule.each {
            let raw = variables.get(name).ok_or_else(|| {
                invalid(
                    path,
                    Reason::VariableMissing,
                    fill(messages::VARIABLE_MISSING, &[("name", &name)]),
                )
            })?;
            let bad_list = || {
                invalid(
                    path,
                    Reason::EachNotList,
                    fill(messages::VARIABLE_NOT_LIST, &[("name", &name)]),
                )
            };
            raw.as_array()
                .cloned()
                .ok_or_else(bad_list)?
                .into_iter()
                .map(|value| {
                    value
                        .as_str()
                        .map(|s| Some(s.to_owned()))
                        .ok_or_else(bad_list)
                })
                .collect::<RuleResult<Vec<_>>>()?
        } else {
            vec![None]
        };
        for each in each_values {
            let each = each.as_deref();
            relations.push(BeadRelation {
                from: BeadEndpoint::try_from(format_string(&rule.from, variables, each, path)?)?,
                to: BeadEndpoint::try_from(format_string(&rule.to, variables, each, path)?)?,
                kind: rule.kind,
            });
        }
    }
    Ok(())
}

fn format_string(
    source: &str,
    variables: &BTreeMap<String, Value>,
    each: Option<&str>,
    path: &Path,
) -> RuleResult<String> {
    let bad = || {
        invalid(
            path,
            Reason::PlaceholderInvalid,
            fill(messages::PLACEHOLDER_INVALID, &[("source", &source)]),
        )
    };
    let mut output = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(index) = rest.find(['{', '}']) {
        output.push_str(&rest[..index]);
        rest = &rest[index..];
        if let Some(tail) = rest.strip_prefix("{{") {
            output.push('{');
            rest = tail;
            continue;
        }
        if let Some(tail) = rest.strip_prefix("}}") {
            output.push('}');
            rest = tail;
            continue;
        }
        if rest.starts_with('}') {
            return Err(bad());
        }
        let tail = &rest[1..];
        let end = tail.find('}').ok_or_else(bad)?;
        let token = &tail[..end];
        if token == "each" {
            output.push_str(each.ok_or_else(bad)?);
        } else {
            let name = token
                .strip_prefix("vars[")
                .and_then(|value| value.strip_suffix(']'))
                .or_else(|| token.strip_prefix("vars."))
                .filter(|name| !name.is_empty())
                .ok_or_else(bad)?;
            let value = variables.get(name).ok_or_else(|| {
                invalid(
                    path,
                    Reason::VariableMissing,
                    fill(messages::VARIABLE_MISSING, &[("name", &name)]),
                )
            })?;
            output.push_str(&scalar_value(value, name, path)?);
        }
        rest = &tail[end + 1..];
    }
    output.push_str(rest);
    Ok(output)
}

fn scalar_value(value: &Value, name: &str, path: &Path) -> RuleResult<String> {
    match value {
        Value::String(value) => Ok(value.clone()),
        Value::Bool(_) | Value::Number(_) => Ok(value.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => Err(invalid(
            path,
            Reason::VariableNotScalar,
            fill(messages::VARIABLE_NOT_SCALAR, &[("name", &name)]),
        )),
    }
}

fn invalid(path: &Path, reason: Reason, detail: impl std::fmt::Display) -> BeadComposeError {
    BeadComposeError::RelationRuleInvalid {
        path: public_path_buf(path),
        reason,
        detail: detail.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn path() -> PathBuf {
        PathBuf::from("sample.relations.json")
    }

    fn parse(value: Value) -> Sidecar {
        serde_json::from_value(value).expect("sidecar")
    }

    #[test]
    fn expands_each_and_both_variable_forms_and_escapes_braces() {
        let variables = BTreeMap::from([
            ("steps".into(), json!(["one", "two"])),
            ("project".into(), json!("proj-1")),
        ]);
        let sidecar = parse(
            json!({"relations":[{"from":"step:{each}","to":"bead:{vars[project]}","type":"related","each":"steps"}]}),
        );
        let expanded = expand(&sidecar, &variables, &path()).unwrap();
        assert_eq!(expanded.len(), 2);
        assert_eq!(expanded[0].from.to_string(), "step:one");
        assert_eq!(expanded[1].from.to_string(), "step:two");
        assert_eq!(
            format_string("step:{{vars.project}}", &variables, None, &path()).unwrap(),
            "step:{vars.project}"
        );
        assert_eq!(
            format_string("{vars.project}", &variables, None, &path()).unwrap(),
            "proj-1"
        );
        assert_eq!(
            format_string(
                "step:{vars.count}",
                &BTreeMap::from([("count".into(), json!(42))]),
                None,
                &path()
            )
            .unwrap(),
            "step:42"
        );
        assert_eq!(
            format_string(
                "{vars.enabled}",
                &BTreeMap::from([("enabled".into(), json!(true))]),
                None,
                &path()
            )
            .unwrap(),
            "true"
        );
    }

    #[test]
    fn selects_option_before_top_level_and_uses_default() {
        let sidecar = parse(
            json!({"default_option":"A","options":{"A":{"relations":[{"from":"step:a","to":"step:b","type":"blocks"}]},"B":{"relations":[{"from":"step:b","to":"step:a","type":"blocks"}]}},"relations":[{"from":"step:c","to":"step:d","type":"related"}]}),
        );
        let variables = BTreeMap::new();
        let expanded = expand(&sidecar, &variables, &path()).unwrap();
        assert_eq!(expanded[0].from.to_string(), "step:a");
        assert_eq!(expanded[1].from.to_string(), "step:c");
        let variables = BTreeMap::from([("option".into(), json!("B"))]);
        let expanded = expand(&sidecar, &variables, &path()).unwrap();
        assert_eq!(expanded[0].from.to_string(), "step:b");
    }

    #[test]
    fn reports_selector_variable_and_placeholder_errors() {
        let sidecar = parse(json!({"options":{"A":{"relations":[]}}}));
        assert!(matches!(
            expand(&sidecar, &BTreeMap::new(), &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::OptionRequired,
                ..
            })
        ));
        let mut vars = BTreeMap::from([("option".into(), json!("B"))]);
        assert!(matches!(
            expand(&sidecar, &vars, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::UnknownOption,
                ..
            })
        ));
        for option in [json!(1), json!(true)] {
            let vars = BTreeMap::from([("option".into(), option)]);
            assert!(matches!(
                expand(&sidecar, &vars, &path()),
                Err(BeadComposeError::RelationRuleInvalid {
                    reason: Reason::VariableNotScalar,
                    ..
                })
            ));
        }
        vars.insert("option".into(), json!("A"));
        let sidecar = parse(
            json!({"relations":[{"from":"step:{vars.missing}","to":"step:b","type":"blocks"}]}),
        );
        assert!(matches!(
            expand(&sidecar, &vars, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::VariableMissing,
                ..
            })
        ));
        let sidecar = parse(
            json!({"relations":[{"from":"step:{each}","to":"step:b","type":"blocks","each":"missing"}]}),
        );
        assert!(matches!(
            expand(&sidecar, &vars, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::VariableMissing,
                ..
            })
        ));
        let sidecar =
            parse(json!({"relations":[{"from":"step:{each}","to":"step:b","type":"blocks"}]}));
        assert!(matches!(
            expand(&sidecar, &vars, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::PlaceholderInvalid,
                ..
            })
        ));
        assert!(matches!(
            format_string("{unknown}", &vars, None, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::PlaceholderInvalid,
                ..
            })
        ));
    }

    #[test]
    fn sidecar_name_accepts_only_formula_templates() {
        assert_eq!(
            sidecar_path(Path::new("x.formula.toml.j2")),
            Some(PathBuf::from("x.relations.json"))
        );
        assert_eq!(
            sidecar_path(Path::new("x.formula.json.j2")),
            Some(PathBuf::from("x.relations.json"))
        );
        assert_eq!(sidecar_path(Path::new("x.toml.j2")), None);
    }

    #[test]
    fn rejects_non_scalar_placeholders_and_malformed_each_variables() {
        let variables = BTreeMap::from([
            ("value".into(), json!({"nested":true})),
            ("items".into(), json!(["ok", 4])),
        ]);
        assert!(matches!(
            format_string("{vars[value]}", &variables, None, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::VariableNotScalar,
                ..
            })
        ));
        let sidecar = parse(
            json!({"relations":[{"from":"step:{each}","to":"step:ok","type":"blocks","each":"items"}]}),
        );
        assert!(matches!(
            expand(&sidecar, &variables, &path()),
            Err(BeadComposeError::RelationRuleInvalid {
                reason: Reason::EachNotList,
                ..
            })
        ));
        let empty = BTreeMap::from([("items".into(), json!([]))]);
        assert!(expand(&sidecar, &empty, &path()).unwrap().is_empty());
    }

    #[test]
    fn drops_exact_duplicates_without_reordering_existing_relations() {
        let first = BeadRelation {
            from: BeadEndpoint::try_from("step:a".to_owned()).unwrap(),
            to: BeadEndpoint::try_from("bead:proj-1".to_owned()).unwrap(),
            kind: crate::BeadDependencyType::Related,
        };
        let second = BeadRelation {
            from: BeadEndpoint::try_from("step:b".to_owned()).unwrap(),
            to: BeadEndpoint::try_from("bead:proj-1".to_owned()).unwrap(),
            kind: crate::BeadDependencyType::Blocks,
        };
        let mut relations = vec![first.clone()];
        append_unique(
            &mut relations,
            vec![first.clone(), second.clone(), second.clone()],
        );
        assert_eq!(relations, vec![first, second]);
    }
}
