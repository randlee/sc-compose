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

fn review(key: &str) -> RecoveryHints {
    RecoveryHints(vec![RecoveryHint::new(
        RecoveryHintKind::ReviewConfiguration {
            key: key.to_owned(),
        },
    )])
}

fn ctx<'a, E: std::error::Error + Send + Sync + 'static>(
    template: &'a str,
    args: &'a [&'a dyn Display],
) -> impl FnOnce(E) -> PackError + 'a {
    move |error| {
        let message = sc_error::fill(template, args);
        let error_value = if (&error as &dyn std::error::Error).is::<std::io::Error>() {
            sc_composer::codes::err_config_read(&message)
        } else {
            sc_composer::codes::err_config_parse(&message)
        };
        error_value.with_source(error)
    }
}
