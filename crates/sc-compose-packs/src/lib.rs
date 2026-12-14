//! Template and example pack discovery and import.

mod catalog;
mod store;

pub use catalog::{Example, load_examples, nearest_example, suggest};
pub use store::{
    AddError, GetTemplateError, TemplateAddResult, TemplateMeta, TemplatePack, TemplateStore,
};

use sc_composer::{DiagnosticCode, RecoveryHint, RecoveryHintKind};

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
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// An invalid pack or source.
    #[error("{0}")]
    Message(String),
    /// A classified pack failure.
    #[error("{message}")]
    Classified {
        /// Failure category.
        kind: PackErrorKind,
        /// Context for the failure.
        message: String,
    },
    /// A pack does not have exactly one root template.
    #[error("template pack {} is not renderable because it has {count} root-level `*.j2` files", path.display())]
    TemplateCount {
        /// Pack directory.
        path: std::path::PathBuf,
        /// Number of root template files.
        count: usize,
    },
    /// A failed import whose cleanup also failed.
    #[error("failed to remove partial import {}: {cleanup}", path.display())]
    Rollback {
        /// Partial destination.
        path: std::path::PathBuf,
        /// The original import failure.
        #[source]
        source: Box<PackError>,
        /// The cleanup failure.
        cleanup: std::io::Error,
    },
    /// A destination pack already exists.
    #[error("template pack already exists at {}", .destination.display())]
    AlreadyExists {
        /// Existing destination.
        destination: std::path::PathBuf,
    },
    /// A failure with its filesystem or parser context.
    #[error("{context}")]
    Context {
        /// Operation that failed.
        context: String,
        /// Underlying failure.
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
}

type Result<T> = std::result::Result<T, PackError>;

impl PackError {
    /// Return the failure category.
    #[must_use]
    pub fn kind(&self) -> PackErrorKind {
        match self {
            Self::Message(_) => PackErrorKind::InvalidName,
            Self::Classified { kind, .. } => *kind,
            Self::AlreadyExists { .. } => PackErrorKind::AlreadyExists,
            Self::TemplateCount { .. } => PackErrorKind::NotRenderable,
            Self::Rollback { source, .. } => source.kind(),
            Self::Context { source, .. } if source.is::<std::io::Error>() => PackErrorKind::Io,
            Self::Context { .. } => PackErrorKind::Manifest,
        }
    }

    /// Return the stable diagnostic code for this failure.
    #[must_use]
    pub fn code(&self) -> DiagnosticCode {
        match self.kind() {
            PackErrorKind::Io => DiagnosticCode::ErrConfigRead,
            PackErrorKind::Collision | PackErrorKind::NotRenderable => {
                DiagnosticCode::ErrConfigPackNotRenderable
            }
            PackErrorKind::AlreadyExists => DiagnosticCode::ErrConfigTemplateExists,
            PackErrorKind::Manifest | PackErrorKind::InvalidName => DiagnosticCode::ErrConfigParse,
        }
    }

    /// Return actionable recovery hints for this failure.
    #[must_use]
    pub fn recovery_hints(&self) -> Vec<RecoveryHint> {
        match self.kind() {
            PackErrorKind::Collision => {
                vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                    key: "rename one colliding example".to_owned(),
                })]
            }
            PackErrorKind::NotRenderable => {
                let key = match self {
                    Self::TemplateCount { count: 0, .. } => "add a root .j2 file",
                    Self::TemplateCount { .. } => "keep exactly one root .j2 file",
                    _ => "ensure exactly one root .j2 file",
                };
                vec![RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                    key: key.to_owned(),
                })]
            }
            PackErrorKind::AlreadyExists => match self {
                Self::AlreadyExists { destination } => vec![
                    RecoveryHint::new(RecoveryHintKind::InspectPath {
                        path: destination.clone(),
                    }),
                    RecoveryHint::new(RecoveryHintKind::ReviewConfiguration {
                        key: "delete the existing template or use a different name".to_owned(),
                    }),
                ],
                _ => Vec::new(),
            },
            _ => Vec::new(),
        }
    }

    fn context(source: impl std::error::Error + Send + Sync + 'static, context: String) -> Self {
        Self::Context {
            context,
            source: Box::new(source),
        }
    }
}
