use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::SemanticGraph;

/// Current stable manifest schema identifier.
pub const SCHEMA_V4: &str = "symgliph.manifest/v4";

const BINARY_MAGIC: &[u8; 8] = b"SYMGLYPH";
const BINARY_VERSION: u16 = 1;
const BINARY_HEADER_BYTES: usize = 8 + 2 + 8 + 32;

/// Rules used to decide which files belong to a corpus.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InclusionPolicy {
    /// Include dotfiles and files beneath hidden directories.
    pub include_hidden: bool,
    /// Respect `.gitignore`, `.ignore`, and global Git ignore rules.
    pub respect_ignore_files: bool,
    /// Follow symbolic links while walking.
    pub follow_symbolic_links: bool,
}

impl Default for InclusionPolicy {
    fn default() -> Self {
        Self {
            include_hidden: false,
            respect_ignore_files: true,
            follow_symbolic_links: false,
        }
    }
}

/// An immutable description of one file in the corpus.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FileRecord {
    /// Forward-slash-separated path relative to the corpus root.
    pub path: String,
    /// BLAKE3 digest of the exact file bytes.
    pub digest: String,
    /// Exact size in bytes.
    pub bytes: u64,
    /// Text line count, or zero for binary content.
    pub lines: u64,
    /// A conservative format label inferred from bytes and file extension.
    pub format: String,
    /// Number of path components, useful as a simple topology signal.
    pub depth: u32,
}

/// Aggregate facts used by renderers and downstream analyzers.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CorpusSummary {
    /// Number of included files.
    pub files: u64,
    /// Total included bytes.
    pub bytes: u64,
    /// Total lines across UTF-8 text files.
    pub lines: u64,
    /// Count of files whose contents are not valid UTF-8.
    pub binary_files: u64,
    /// Largest included file in bytes.
    pub largest_file_bytes: u64,
    /// Greatest path depth in the corpus.
    pub max_depth: u32,
    /// Number of distinct entries at the root of the corpus.
    pub top_level_entries: u64,
    /// File counts grouped by conservative format label.
    pub formats: BTreeMap<String, u64>,
}

/// Portable, deterministic representation of an included corpus.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CorpusManifest {
    /// Versioned schema identifier.
    pub schema: String,
    /// Domain-separated BLAKE3 root over policy and ordered file records.
    pub root: String,
    /// Inclusion rules necessary to reproduce the manifest.
    pub policy: InclusionPolicy,
    /// Aggregate corpus facts.
    pub summary: CorpusSummary,
    /// Versioned, derived semantic graph. Its root may evolve independently
    /// from the exact corpus root as analyzers improve.
    pub semantics: SemanticGraph,
    /// Included files, sorted lexicographically by portable path.
    pub files: Vec<FileRecord>,
}

impl CorpusManifest {
    /// Serialize the manifest as deterministic, human-readable JSON.
    ///
    /// Fields have declaration order and maps are represented by [`BTreeMap`],
    /// so the result is stable for an unchanged crate version and manifest.
    ///
    /// # Errors
    ///
    /// Returns an error if the manifest cannot be represented as JSON.
    pub fn to_pretty_json(&self) -> crate::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Parse a manifest from JSON.
    ///
    /// # Errors
    ///
    /// Returns an error if `json` does not contain a valid manifest.
    pub fn from_json(json: &str) -> crate::Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    /// Encode a compact, checksummed binary artifact.
    ///
    /// The envelope commits to a binary format version, payload length, and
    /// BLAKE3 payload digest. The manifest schema inside remains independently
    /// versioned.
    ///
    /// # Errors
    ///
    /// Returns an error if Postcard cannot encode the manifest.
    pub fn to_binary(&self) -> crate::Result<Vec<u8>> {
        let payload = postcard::to_stdvec(self)?;
        let mut artifact = Vec::with_capacity(BINARY_HEADER_BYTES + payload.len());
        artifact.extend_from_slice(BINARY_MAGIC);
        artifact.extend_from_slice(&BINARY_VERSION.to_le_bytes());
        artifact.extend_from_slice(&(payload.len() as u64).to_le_bytes());
        artifact.extend_from_slice(blake3::hash(&payload).as_bytes());
        artifact.extend_from_slice(&payload);
        Ok(artifact)
    }

    /// Decode and verify a compact binary artifact.
    ///
    /// # Errors
    ///
    /// Returns an error for an unknown envelope, inconsistent length, checksum
    /// mismatch, or invalid Postcard payload.
    pub fn from_binary(artifact: &[u8]) -> crate::Result<Self> {
        if artifact.len() < BINARY_HEADER_BYTES || artifact.get(..8) != Some(BINARY_MAGIC) {
            return Err(crate::Error::BinaryFormat(
                "missing SYMGLYPH envelope".to_owned(),
            ));
        }
        let version = u16::from_le_bytes([artifact[8], artifact[9]]);
        if version != BINARY_VERSION {
            return Err(crate::Error::BinaryFormat(format!(
                "unsupported envelope version {version}"
            )));
        }
        let length = u64::from_le_bytes(
            artifact[10..18]
                .try_into()
                .map_err(|_| crate::Error::BinaryFormat("invalid payload length".to_owned()))?,
        );
        let length = usize::try_from(length)
            .map_err(|_| crate::Error::BinaryFormat("payload is too large".to_owned()))?;
        if artifact.len() != BINARY_HEADER_BYTES + length {
            return Err(crate::Error::BinaryFormat(
                "payload length does not match envelope".to_owned(),
            ));
        }
        let expected = &artifact[18..50];
        let payload = &artifact[BINARY_HEADER_BYTES..];
        if blake3::hash(payload).as_bytes() != expected {
            return Err(crate::Error::BinaryFormat(
                "payload checksum mismatch".to_owned(),
            ));
        }
        Ok(postcard::from_bytes(payload)?)
    }
}

/// Result of checking a manifest against a current corpus.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct VerificationReport {
    /// Root recorded in the supplied manifest.
    pub expected_root: String,
    /// Root calculated from the current files.
    pub actual_root: String,
    /// Whether schema, root, policy, derived summary, and file records match.
    pub corpus_verified: bool,
    /// Semantic root recorded in the supplied manifest.
    pub expected_semantic_root: String,
    /// Semantic root calculated by the current built-in analyzers.
    pub actual_semantic_root: String,
    /// Whether the complete recomputed semantic graph matches.
    pub semantics_verified: bool,
    /// Whether exact corpus identity and derived semantics both verify.
    pub verified: bool,
}
