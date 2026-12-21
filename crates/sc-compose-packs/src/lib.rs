//! Template and example pack discovery and import.

mod messages;
mod messages_tests;

mod catalog;
#[cfg(test)]
#[path = "../../test-support/fs_fixture.rs"]
mod fs_fixture;
mod store;

pub use catalog::{Example, load_examples, suggest};
pub use store::{StoreKind, TemplateAddResult, TemplateMeta, TemplatePack, TemplateStore};

use sc_composer::{RecoveryHint, RecoveryHintKind, RecoveryHints};
use std::fmt::Display;

/// A pack discovery, parsing, or filesystem failure.
pub type PackError = sc_error::Error;

type Result<T> = std::result::Result<T, PackError>;

fn review(error: PackError, key: &str) -> PackError {
    with_recovery(
        error,
        RecoveryHints(vec![RecoveryHint::new(
            RecoveryHintKind::ReviewConfiguration {
                key: key.to_owned(),
            },
        )]),
    )
}

fn with_recovery(mut error: PackError, hints: RecoveryHints) -> PackError {
    for hint in &hints.0 {
        let text = match &hint.kind {
            RecoveryHintKind::InspectPath { path } => format!("inspect {}", path.display()),
            _ => hint.to_string(),
        };
        error = error.with_hint(text);
    }
    error.with_detail(hints)
}

fn ctx(path: &std::path::Path) -> impl FnOnce(std::io::Error) -> PackError + '_ {
    move |error| sc_error::Error::io(path, error)
}

fn config_parse(path: &std::path::Path, message: impl Display) -> PackError {
    sc_composer::codes::err_config_parse(message).with_field("path", path)
}

pub(crate) fn parse_file<'a, E: Into<Box<dyn std::error::Error + Send + Sync>>>(
    path: &'a std::path::Path,
    template: &'static str,
) -> impl Fn(E) -> sc_error::Error + 'a {
    move |source| {
        config_parse(path, sc_error::fill(template, &[&path.display()])).with_source(source)
    }
}
