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

use sc_composer::{RecoveryHint, RecoveryHintKind};

/// A pack discovery, parsing, or filesystem failure.
pub type PackError = sc_error::Error;

type Result<T> = std::result::Result<T, PackError>;

fn review(key: &str) -> RecoveryHint {
    RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
        key: key.to_owned(),
    })
}

fn ctx(path: &std::path::Path) -> impl FnOnce(std::io::Error) -> PackError + '_ {
    move |error| sc_error::Error::io(path, error)
}
