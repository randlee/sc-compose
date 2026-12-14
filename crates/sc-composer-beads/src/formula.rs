//! Shared formula suffixes used by discovery, rendering and publication.

use std::path::Path;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum FormulaFormat {
    Toml,
    Json,
}

#[derive(Clone, Copy)]
pub(crate) struct FormulaSuffix {
    pub(crate) format: FormulaFormat,
    pub(crate) output: &'static str,
    pub(crate) template: &'static str,
}

pub(crate) static FORMULA_SUFFIXES: [FormulaSuffix; 2] = [
    FormulaSuffix {
        format: FormulaFormat::Toml,
        output: ".formula.toml",
        template: ".formula.toml.j2",
    },
    FormulaSuffix {
        format: FormulaFormat::Json,
        output: ".formula.json",
        template: ".formula.json.j2",
    },
];

pub(crate) fn output_suffix(path: &Path) -> Option<&'static FormulaSuffix> {
    let text = path.to_string_lossy();
    FORMULA_SUFFIXES
        .iter()
        .find(|suffix| text.ends_with(suffix.output))
}

pub(crate) fn source_suffix(path: &Path, allow_output: bool) -> Option<&'static FormulaSuffix> {
    let text = path.to_string_lossy();
    FORMULA_SUFFIXES.iter().find(|suffix| {
        text.ends_with(suffix.template) || (allow_output && text.ends_with(suffix.output))
    })
}
