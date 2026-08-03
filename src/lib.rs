//! Research protocol and context compiler for source-verifiable AI context.
//!
//! Symgliph deliberately separates four jobs:
//!
//! - [`CorpusBuilder`] decides which bytes belong to a corpus and records them.
//! - [`CorpusManifest`] gives those bytes a stable Merkle-style identity.
//! - [`ContextEngine`] selects and verifies ordinary-text evidence beneath a
//!   declared token budget.
//! - [`GlyphRenderer`] optionally turns corpus identity and aggregate structure
//!   into a deterministic visual fingerprint.
//!
//! Source verification establishes integrity and provenance, not retrieval
//! relevance or model-answer correctness. The optional SVG is not model input
//! and is not claimed to contain the corpus. Experimental adaptive packing
//! records every attempted budget and treats sufficiency only as an inspectable
//! stopping estimate.

mod adaptive;
mod cargo_context;
mod context;
mod corpus;
mod eceb;
mod eceb_study;
mod error;
mod glyph;
mod golden;
mod markdown_analyzer;
mod model;
mod rust_analyzer;
mod semantic;
mod source;
mod tool_server;

pub use adaptive::{
    ADAPTIVE_CONTEXT_SCHEMA_V1, AdaptiveContextRequest, AdaptiveContextResult,
    AdaptiveContextRound, AdaptiveStopReason, AdaptiveSufficiency,
};
pub use cargo_context::{CargoContext, CrateDescriptor};
pub use context::{
    CONTEXT_SCHEMA_V1, ContextEngine, ContextEvidence, ContextPacket, ContextProof, ContextRequest,
    FullContext,
};
pub use corpus::{CorpusBuilder, verify};
pub use eceb::{
    ECEB_BENCHMARK_SCHEMA_V01, ECEB_REPORT_SCHEMA_V01, ECEB_RUN_SCHEMA_V01, EcebArtifact,
    EcebBenchmark, EcebEvidenceSelection, EcebObservation, EcebReport, EcebRun, EcebStrategy,
    EcebTask, EcebTaskReport, EcebValidationError, EnterpriseSourceKind, InformationClassification,
    evaluate_eceb,
};
pub use eceb_study::{
    BootstrapInterval, ECEB_STUDY_REPORT_SCHEMA_V01, ECEB_STUDY_RUN_SCHEMA_V01,
    ECEB_STUDY_SUITE_SCHEMA_V01, StudyAdaptiveTrace, StudyModelUsage, StudyObservation,
    StudyReport, StudyRun, StudySource, StudyStrategy, StudyStrategyReport, StudySuite, StudyTask,
    StudyTaskMetrics, evaluate_study,
};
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
