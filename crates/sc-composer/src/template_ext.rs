//! Helpers for classifying template filename extensions.

use std::path::Path;

const TEMPLATE_SUFFIXES: &[&str] = &[".j2", ".jinja2", ".jinja"];

/// Whether a path ends in a supported template suffix, case-insensitively.
#[must_use]
pub fn is_j2_template(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        TEMPLATE_SUFFIXES
            .iter()
            .any(|suffix| extension.eq_ignore_ascii_case(&suffix[1..]))
    })
}

/// Remove every recognized template suffix from a filename.
///
/// Template suffixes are compared case-insensitively so path classification
/// remains consistent on case-sensitive and case-insensitive filesystems.
#[must_use]
pub fn strip_all_template_suffixes(mut name: &str) -> &str {
    while let Some(stripped) = strip_one_template_suffix_case_insensitive(name) {
        name = stripped;
    }
    name
}

/// Return the content extension after removing all template suffixes.
///
/// The returned extension preserves its source casing. Callers that recognize
/// a specific content format should compare it case-insensitively.
#[must_use]
pub fn template_content_extension(name: &str) -> Option<&str> {
    Path::new(strip_all_template_suffixes(name))
        .extension()
        .and_then(|extension| extension.to_str())
}

/// Return whether a template path is a JSON template.
///
/// JSON classification removes stacked template suffixes and compares both
/// template suffixes and the JSON extension case-insensitively.
#[must_use]
pub fn is_json_template_path(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(template_content_extension)
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

fn strip_one_template_suffix_case_insensitive(name: &str) -> Option<&str> {
    TEMPLATE_SUFFIXES.iter().find_map(|suffix| {
        let start = name.len().checked_sub(suffix.len())?;
        let candidate = name.get(start..)?;
        candidate
            .eq_ignore_ascii_case(suffix)
            .then_some(&name[..start])
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{is_json_template_path, strip_all_template_suffixes};

    #[test]
    fn generalized_suffix_classification_handles_stacked_and_case_variant_names() {
        for (name, expected) in [
            ("payload.json.j2.j2", "payload.json"),
            ("payload.JSON.J2", "payload.JSON"),
            ("payload.json.JINJA2", "payload.json"),
            ("payload.j2.j2", "payload"),
        ] {
            assert_eq!(strip_all_template_suffixes(name), expected, "name={name}");
        }

        for path in ["payload.json.j2.j2", "payload.JSON.j2", "payload.json.J2"] {
            assert!(is_json_template_path(Path::new(path)), "path={path}");
        }
        assert!(!is_json_template_path(Path::new("payload.j2.j2")));
    }
}
