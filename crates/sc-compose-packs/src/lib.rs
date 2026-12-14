//! Template and example pack discovery and import.

mod catalog;
mod store;

pub use catalog::{Example, load_examples, nearest_example};
pub use store::{
    AddError, GetTemplateError, TemplateAddResult, TemplateMeta, TemplatePack, TemplateStore,
};

/// A pack discovery, parsing, or filesystem failure.
#[derive(Debug, thiserror::Error)]
pub enum PackError {
    /// An invalid pack or source.
    #[error("{0}")]
    Message(String),
    /// A failure with its filesystem or parser context.
    #[error("{context}: {source}")]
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
    fn context(source: impl std::error::Error + Send + Sync + 'static, context: String) -> Self {
        Self::Context {
            context,
            source: Box::new(source),
        }
    }
}
