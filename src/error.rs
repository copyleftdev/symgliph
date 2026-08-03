use std::path::PathBuf;

/// Errors produced while compiling or resolving a corpus.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A filesystem operation failed.
    #[error("filesystem operation failed for {path}: {source}")]
    Io {
        /// Path involved in the operation.
        path: PathBuf,
        /// Original I/O error.
        source: std::io::Error,
    },

    /// Walking the input corpus failed.
    #[error("failed while walking the corpus: {0}")]
    Walk(#[from] ignore::Error),

    /// Cargo workspace discovery failed.
    #[error("Cargo metadata failed for {manifest}: {message}")]
    CargoMetadata {
        /// Cargo manifest used for discovery.
        manifest: PathBuf,
        /// Diagnostic returned by Cargo.
        message: String,
    },

    /// A corpus path cannot be represented portably in a JSON manifest.
    #[error("path is not valid UTF-8: {0:?}")]
    NonUtf8Path(PathBuf),

    /// A requested source file is not present in the manifest.
    #[error("source path is not present in the manifest: {0}")]
    UnknownSource(String),

    /// A semantic node is not present in the manifest.
    #[error("semantic node is not present in the manifest: {0}")]
    UnknownSemanticNode(String),

    /// A semantic reference is not present in the manifest.
    #[error("semantic reference is not present in the manifest: {0}")]
    UnknownSemanticReference(String),

    /// A semantic reference has no unambiguous target in the corpus.
    #[error("semantic reference {id} to {target} is unresolved")]
    UnresolvedReference {
        /// Stable reference identifier.
        id: String,
        /// Target spelling found in source.
        target: String,
    },

    /// A reference points into a dependency whose source graph is not loaded.
    #[error("semantic reference {id} targets external crate {krate}")]
    ExternalReference {
        /// Stable reference identifier.
        id: String,
        /// External crate or environment name.
        krate: String,
    },

    /// A language analyzer could not process a source file.
    #[error("analyzer {analyzer} failed for {path}: {message}")]
    Analysis {
        /// Stable analyzer identifier.
        analyzer: String,
        /// Manifest-relative source path.
        path: String,
        /// Human-readable failure detail.
        message: String,
    },

    /// A requested range is outside the source file.
    #[error("invalid byte range {start}..{end} for {path} ({length} bytes)")]
    InvalidRange {
        /// Manifest-relative source path.
        path: String,
        /// Requested start offset.
        start: usize,
        /// Requested end offset.
        end: usize,
        /// Current file length.
        length: usize,
    },

    /// A source file changed after its manifest was built.
    #[error("source digest mismatch for {path}: expected {expected}, found {actual}")]
    DigestMismatch {
        /// Manifest-relative source path.
        path: String,
        /// Digest recorded by the manifest.
        expected: String,
        /// Digest calculated from the current file.
        actual: String,
    },

    /// JSON encoding or decoding failed.
    #[error("manifest serialization failed: {0}")]
    Json(#[from] serde_json::Error),

    /// Compact binary manifest encoding or decoding failed.
    #[error("binary manifest serialization failed: {0}")]
    Binary(#[from] postcard::Error),

    /// A binary artifact envelope is malformed or corrupted.
    #[error("invalid binary manifest: {0}")]
    BinaryFormat(String),

    /// A token budget cannot hold the minimum context kernel.
    #[error("token budget {budget} is too small; at least {minimum} tokens are required")]
    TokenBudgetTooSmall {
        /// Requested maximum tokens.
        budget: usize,
        /// Minimum required for the context header.
        minimum: usize,
    },

    /// An adaptive context request contains an inconsistent expansion policy.
    #[error("invalid adaptive context request: {0}")]
    InvalidAdaptiveRequest(String),

    /// Verified source expected to be text is not valid UTF-8.
    #[error("verified source is not valid UTF-8: {0}")]
    InvalidUtf8Source(String),
}

/// Result type used throughout the crate.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn io_error(path: impl Into<PathBuf>, source: std::io::Error) -> Error {
    Error::Io {
        path: path.into(),
        source,
    }
}
