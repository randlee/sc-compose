//! Shared, deterministic SHA-256 identities for text files and resolved
//! template compositions.
//!
//! `sc-sha` deliberately does not read files, discover includes, canonicalize
//! paths, or apply resolver policy. Callers provide UTF-8 file bytes or a
//! fully resolved, ordered manifest. The hashing operations are
//! [`calculate_hash`], [`calculate_composition_hash`], and, for an
//! order-independent set, [`calculate_item_hash`], [`SetTotal`] and
//! [`calculate_set_hash`].

mod composition;
mod digest;
mod file;
mod framing;
mod manifest;
mod set;

pub use composition::{CompositionError, CompositionSha256, calculate_composition_hash};
pub use file::{HashInput, HashResult, ShaError, TemplateSha256, calculate_hash};
pub use manifest::{
    CanonicalSource, CanonicalSourceError, CanonicalSourceUrl, CanonicalTemplatePath,
    ManifestSchemaError, ManifestSchemaVersion, ResolvedIncludeEdge, ResolvedTemplateManifest,
    ResolvedTemplateNode,
};
pub use set::{ItemSha256, SetSha256, SetTotal, calculate_item_hash, calculate_set_hash};
