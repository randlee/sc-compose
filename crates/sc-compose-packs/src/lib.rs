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

/// Classification of a pack operation failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackErrorKind {
    /// A filesystem operation failed.
    Io,
    /// A manifest is invalid.
    Manifest,
    /// Multiple examples have the same name.
    Collision,
    /// A source or pack name is invalid.
    InvalidName,
    /// A pack has no unique renderable template.
    NotRenderable,
    /// The destination already exists.
    AlreadyExists,
}

/// A pack discovery, parsing, or filesystem failure.
pub type PackError = sc_error::Error;

type Result<T> = std::result::Result<T, PackError>;

/// Return this crate's typed pack classification, if it built the error.
#[must_use]
pub fn pack_error_kind(error: &PackError) -> Option<PackErrorKind> {
    error.detail::<PackErrorKind>().copied()
}

fn kind_code(kind: PackErrorKind) -> fn(&dyn Display) -> PackError {
    match kind {
        PackErrorKind::Io => |detail| sc_composer::codes::err_config_read(detail),
        PackErrorKind::Manifest | PackErrorKind::InvalidName => {
            |detail| sc_composer::codes::err_config_parse(detail)
        }
        PackErrorKind::Collision | PackErrorKind::NotRenderable => {
            |detail| sc_composer::codes::err_config_pack_not_renderable(detail)
        }
        PackErrorKind::AlreadyExists => unreachable!("already-exists errors need destination"),
    }
}

fn kind_hints(kind: PackErrorKind) -> Vec<RecoveryHint> {
    let review = |key: &str| {
        vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
            key: key.to_owned(),
        })]
    };
    match kind {
        PackErrorKind::NotRenderable => review("ensure exactly one root .j2 file"),
        PackErrorKind::Collision => review("rename one colliding example"),
        PackErrorKind::Io
        | PackErrorKind::Manifest
        | PackErrorKind::InvalidName
        | PackErrorKind::AlreadyExists => Vec::new(),
    }
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "designed signature; callers pass formatted messages"
)]
fn pack_error(kind: PackErrorKind, message: String) -> PackError {
    kind_code(kind)(&message)
        .with_detail(kind)
        .with_detail(RecoveryHints(kind_hints(kind)))
}

fn ctx<'a, E: std::error::Error + Send + Sync + 'static>(
    template: &'a str,
    args: &'a [&'a dyn Display],
) -> impl FnOnce(E) -> PackError + 'a {
    move |error| {
        let kind = if (&error as &dyn std::error::Error).is::<std::io::Error>() {
            PackErrorKind::Io
        } else {
            PackErrorKind::Manifest
        };
        pack_error(kind, sc_error::fill(template, args)).with_source(error)
    }
}

#[cfg(test)]
mod error_tests {
    use super::{PackError, PackErrorKind, kind_code, pack_error, pack_error_kind};
    use sc_composer::codes;

    #[test]
    fn kind_survives_with_source_and_foreign_errors_have_none() {
        let source = std::io::Error::other("denied");
        let error = codes::err_config_read("read failed")
            .with_detail(PackErrorKind::Io)
            .with_source(source);
        assert_eq!(pack_error_kind(&error), Some(PackErrorKind::Io));
        assert!(pack_error_kind(&codes::err_config_parse("foreign")).is_none());

        let original = pack_error(PackErrorKind::Collision, "collision".to_owned());
        let rollback = codes::err_config_pack_not_renderable("cleanup failed")
            .with_detail(PackErrorKind::Collision)
            .with_source(original);
        assert_eq!(pack_error_kind(&rollback), Some(PackErrorKind::Collision));
        let _: PackError = rollback;
    }

    #[test]
    fn kind_codes_match_v190() {
        let cases = [
            (PackErrorKind::Io, codes::ERR_CONFIG_READ),
            (PackErrorKind::Manifest, codes::ERR_CONFIG_PARSE),
            (
                PackErrorKind::Collision,
                codes::ERR_CONFIG_PACK_NOT_RENDERABLE,
            ),
            (PackErrorKind::InvalidName, codes::ERR_CONFIG_PARSE),
            (
                PackErrorKind::NotRenderable,
                codes::ERR_CONFIG_PACK_NOT_RENDERABLE,
            ),
            (
                PackErrorKind::AlreadyExists,
                codes::ERR_CONFIG_TEMPLATE_EXISTS,
            ),
        ];
        for (kind, expected) in cases {
            let error = if kind == PackErrorKind::AlreadyExists {
                codes::err_config_template_exists("destination").with_detail(kind)
            } else {
                kind_code(kind)(&"detail").with_detail(kind)
            };
            assert_eq!(error.code(), Some(expected));
            assert_eq!(pack_error_kind(&error), Some(kind));
        }
    }
}
