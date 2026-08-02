//! Compile a directory of files into a deterministic, verifiable glyph artifact.
//!
//! Symgliph deliberately separates three jobs:
//!
//! - [`CorpusBuilder`] decides which bytes belong to a corpus and records them.
//! - [`CorpusManifest`] gives those bytes a stable Merkle-style identity.
//! - [`GlyphRenderer`] turns the manifest into a compact visual fingerprint.
//!
//! The SVG is not claimed to contain the corpus. It is a visual interface to the
//! manifest, whose hashes can be checked against the exact source files.

mod cargo_context;
mod context;
mod corpus;
mod error;
mod glyph;
mod golden;
mod markdown_analyzer;
mod model;
mod rust_analyzer;
mod semantic;
mod source;
mod tool_server;

pub use cargo_context::{CargoContext, CrateDescriptor};
pub use context::{
    CONTEXT_SCHEMA_V1, ContextEngine, ContextEvidence, ContextPacket, ContextProof, ContextRequest,
    FullContext,
};
pub use corpus::{CorpusBuilder, verify};
pub use error::{Error, Result};
pub use glyph::{GLYPH_PROFILE_SVG_V1, GlyphOptions, GlyphRenderer};
pub use golden::{
    AnnotationTier, ArtifactKind, CollectionTier, CorpusRecord, EvidenceRecord, GoldenDataset,
    GoldenManifest, GoldenValidation, HardNegativeRecord, LicenseStatus, ProvenanceRecord,
    QrelRecord, QueryRecord, ReviewStatus, Split,
};
pub use markdown_analyzer::MarkdownAnalyzer;
pub use model::{
    CorpusManifest, CorpusSummary, FileRecord, InclusionPolicy, SCHEMA_V4, VerificationReport,
};
pub use rust_analyzer::RustAnalyzer;
pub use semantic::{
    AnalysisSource, Analyzer, AnalyzerDescriptor, ByteSpan, FileAnalysis, SEMANTIC_SCHEMA_V3,
    SemanticEdge, SemanticGraph, SemanticIndex, SemanticNode, SemanticReference, SemanticSummary,
};
pub use source::{SourceIndex, SourceSlice};
pub use tool_server::serve_jsonl;
