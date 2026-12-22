//! Hand-written YAML serialization for generated template headers.

use std::collections::BTreeMap;
use std::fmt::Write as _;

pub(crate) struct TemplateHeader {
    pub(crate) pass: Option<u8>,
    pub(crate) required_variables: Vec<String>,
    pub(crate) defaults: BTreeMap<String, String>,
    pub(crate) json_escape_mode: Option<&'static str>,
}

pub(crate) fn render_header(value: &TemplateHeader) -> String {
    let mut yaml = String::new();
    if let Some(pass) = value.pass {
        let _ = writeln!(yaml, "pass: {pass}");
    }
    yaml.push_str("required_variables:");
    if value.required_variables.is_empty() {
        yaml.push('\n');
    } else {
        yaml.push('\n');
        for name in &value.required_variables {
            yaml.push_str("  - ");
            yaml.push_str(&scalar(name));
            yaml.push('\n');
        }
    }
    if value.pass.is_none()
        && let Some(mode) = value.json_escape_mode
    {
        yaml.push_str("json_escape_mode: ");
        yaml.push_str(&scalar(mode));
        yaml.push('\n');
    }
    if value.defaults.is_empty() {
        yaml.push_str("defaults: {}\n");
    } else {
        yaml.push_str("defaults:\n");
        for (key, item) in &value.defaults {
            yaml.push_str("  ");
            yaml.push_str(&scalar(key));
            yaml.push_str(": ");
            yaml.push_str(&scalar(item));
            yaml.push('\n');
        }
    }
    if value.pass.is_none() {
        yaml.push_str("metadata: {}\n");
    } else if let Some(mode) = value.json_escape_mode {
        yaml.push_str("json_escape_mode: ");
        yaml.push_str(&scalar(mode));
        yaml.push('\n');
    }
    yaml
}

fn scalar(value: &str) -> String {
    if value.is_empty() {
        "''".to_owned()
    } else if value.contains('\n') {
        let trailing_newlines = value.chars().rev().take_while(|ch| *ch == '\n').count();
        let indicator = match trailing_newlines {
            0 => "-",
            1 => "",
            _ => "+",
        };
        let content = value.trim_end_matches('\n').replace('\n', "\n    ");
        let trailing_breaks = "\n".repeat(trailing_newlines.saturating_sub(1));
        format!("|{indicator}\n    {content}{trailing_breaks}")
    } else if value.contains(['\u{2028}', '\u{2029}']) {
        let content = value
            .replace('\u{2028}', "\u{2028}    ")
            .replace('\u{2029}', "\u{2029}    ")
            .replace('\'', "''");
        format!("'{content}'")
    } else if safe_plain(value) {
        value.to_owned()
    } else {
        serde_json::to_string(value).expect("string serialization is infallible")
    }
}

fn safe_plain(value: &str) -> bool {
    if value.is_empty()
        || value.trim() != value
        || value.chars().any(char::is_control)
        || !crate::yaml_events::plain_scalar_is_string(value)
    {
        return false;
    }
    if value.starts_with([
        '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@',
        '`',
    ]) || value.starts_with("---")
        || value.starts_with("...")
        || value.contains(": ")
        || value.contains(" #")
    {
        return false;
    }
    true
}

pub(crate) fn single_pass_header(names: &[crate::VariableName], json: bool) -> String {
    let header = TemplateHeader {
        pass: None,
        required_variables: names.iter().map(|name| name.as_str().to_owned()).collect(),
        defaults: BTreeMap::new(),
        json_escape_mode: json.then_some("auto"),
    };
    let yaml = render_header(&header);
    format!("---\n{yaml}---\n")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{TemplateHeader, render_header};

    #[test]
    fn header_emitter_matches_frozen_layout_table() {
        let cases = [
            (
                TemplateHeader {
                    pass: None,
                    required_variables: vec!["name".into()],
                    defaults: BTreeMap::new(),
                    json_escape_mode: None,
                },
                "required_variables:\n  - name\ndefaults: {}\nmetadata: {}\n",
            ),
            (
                TemplateHeader {
                    pass: Some(2),
                    required_variables: vec!["name".into(), "task.id".into()],
                    defaults: [
                        ("name".into(), "Ada".into()),
                        ("note".into(), "two words".into()),
                    ]
                    .into(),
                    json_escape_mode: Some("auto"),
                },
                "pass: 2\nrequired_variables:\n  - name\n  - task.id\ndefaults:\n  name: Ada\n  note: two words\njson_escape_mode: auto\n",
            ),
            (
                TemplateHeader {
                    pass: None,
                    required_variables: Vec::new(),
                    defaults: [
                        ("empty".into(), String::new()),
                        ("quote".into(), "it's fine".into()),
                        ("line".into(), "one\ntwo".into()),
                        ("line-ending".into(), "one\ntwo\n".into()),
                        ("unicode-separator".into(), "one\u{2028}two".into()),
                    ]
                    .into(),
                    json_escape_mode: Some("legacy"),
                },
                "required_variables:\njson_escape_mode: legacy\ndefaults:\n  empty: ''\n  line: |-\n    one\n    two\n  line-ending: |\n    one\n    two\n  quote: it's fine\n  unicode-separator: 'one\u{2028}    two'\nmetadata: {}\n",
            ),
        ];
        for (index, (header, expected)) in cases.into_iter().enumerate() {
            assert_eq!(render_header(&header), expected, "header case {index}");
        }
    }
}
