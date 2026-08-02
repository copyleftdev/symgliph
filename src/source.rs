use std::{
    fs,
    ops::Range,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use crate::{CorpusManifest, Error, Result, error::io_error};

/// Verified access to exact source bytes named by a manifest.
#[derive(Clone, Debug)]
pub struct SourceIndex {
    root: PathBuf,
    manifest: Arc<CorpusManifest>,
}

impl SourceIndex {
    /// Bind a manifest to the directory containing its source files.
    pub fn new(root: impl Into<PathBuf>, manifest: impl Into<Arc<CorpusManifest>>) -> Self {
        let root = root.into();
        let root = if root.is_file() {
            root.parent().unwrap_or_else(|| Path::new("")).to_path_buf()
        } else {
            root
        };
        Self {
            root,
            manifest: manifest.into(),
        }
    }

    /// Access the bound manifest.
    #[must_use]
    pub fn manifest(&self) -> &CorpusManifest {
        &self.manifest
    }

    /// Read an exact byte range after verifying the complete current file.
    ///
    /// # Errors
    ///
    /// Returns an error when the path is absent or unsafe, the file cannot be
    /// read, its digest has changed, or the byte range is outside the file.
    pub fn read_bytes(&self, path: &str, range: Range<usize>) -> Result<SourceSlice> {
        let record = self
            .manifest
            .files
            .binary_search_by(|record| record.path.as_str().cmp(path))
            .ok()
            .map(|index| &self.manifest.files[index])
            .ok_or_else(|| Error::UnknownSource(path.to_owned()))?;

        let relative = safe_relative_path(path)?;
        let absolute = self.root.join(relative);
        let content = fs::read(&absolute).map_err(|error| io_error(&absolute, error))?;
        let actual = blake3::hash(&content).to_hex().to_string();
        if actual != record.digest {
            return Err(Error::DigestMismatch {
                path: path.to_owned(),
                expected: record.digest.clone(),
                actual,
            });
        }
        if range.start > range.end || range.end > content.len() {
            return Err(Error::InvalidRange {
                path: path.to_owned(),
                start: range.start,
                end: range.end,
                length: content.len(),
            });
        }

        Ok(SourceSlice {
            path: path.to_owned(),
            range: range.clone(),
            bytes: content[range].to_vec(),
            file_digest: record.digest.clone(),
        })
    }

    /// Resolve a semantic node to its exact, currently verified source bytes.
    ///
    /// # Errors
    ///
    /// Returns an error when the node is unknown or when its source fails any
    /// check performed by [`Self::read_bytes`].
    pub fn read_node(&self, node_id: &str) -> Result<SourceSlice> {
        let node = self
            .manifest
            .semantics
            .nodes
            .iter()
            .find(|node| node.id == node_id)
            .ok_or_else(|| Error::UnknownSemanticNode(node_id.to_owned()))?;
        let start = usize::try_from(node.span.start).map_err(|_| Error::InvalidRange {
            path: node.path.clone(),
            start: usize::MAX,
            end: usize::MAX,
            length: 0,
        })?;
        let end = usize::try_from(node.span.end).map_err(|_| Error::InvalidRange {
            path: node.path.clone(),
            start,
            end: usize::MAX,
            length: 0,
        })?;
        self.read_bytes(&node.path, start..end)
    }

    /// Resolve the exact source spelling of a semantic reference.
    ///
    /// # Errors
    ///
    /// Returns an error when the reference is unknown or when its source fails
    /// any check performed by [`Self::read_bytes`].
    pub fn read_reference(&self, reference_id: &str) -> Result<SourceSlice> {
        let reference = self
            .manifest
            .semantics
            .reference(reference_id)
            .ok_or_else(|| Error::UnknownSemanticReference(reference_id.to_owned()))?;
        let range = span_range(&reference.path, &reference.span)?;
        self.read_bytes(&reference.path, range)
    }

    /// Resolve a reference to the exact definition bytes selected by the graph.
    ///
    /// # Errors
    ///
    /// Returns an error when the reference is unknown or unresolved, or when
    /// the target source fails any check performed by [`Self::read_node`].
    pub fn read_reference_target(&self, reference_id: &str) -> Result<SourceSlice> {
        let reference = self
            .manifest
            .semantics
            .reference(reference_id)
            .ok_or_else(|| Error::UnknownSemanticReference(reference_id.to_owned()))?;
        if let Some(krate) = &reference.external_crate {
            return Err(Error::ExternalReference {
                id: reference.id.clone(),
                krate: krate.clone(),
            });
        }
        let target =
            reference
                .resolved_to
                .as_deref()
                .ok_or_else(|| Error::UnresolvedReference {
                    id: reference.id.clone(),
                    target: reference.target.clone(),
                })?;
        self.read_node(target)
    }
}

fn span_range(path: &str, span: &crate::ByteSpan) -> Result<Range<usize>> {
    let start = usize::try_from(span.start).map_err(|_| Error::InvalidRange {
        path: path.to_owned(),
        start: usize::MAX,
        end: usize::MAX,
        length: 0,
    })?;
    let end = usize::try_from(span.end).map_err(|_| Error::InvalidRange {
        path: path.to_owned(),
        start,
        end: usize::MAX,
        length: 0,
    })?;
    Ok(start..end)
}

fn safe_relative_path(path: &str) -> Result<PathBuf> {
    let candidate = Path::new(path);
    if candidate.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(Error::UnknownSource(path.to_owned()));
    }
    Ok(candidate.to_path_buf())
}

/// Exact bytes resolved from a verified source file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceSlice {
    /// Manifest-relative file path.
    pub path: String,
    /// Half-open byte range within the complete file.
    pub range: Range<usize>,
    /// Exact bytes in the requested range.
    pub bytes: Vec<u8>,
    /// Digest of the verified complete file.
    pub file_digest: String,
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;
    use crate::CorpusBuilder;

    #[test]
    fn resolves_only_verified_manifest_bytes() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("source.txt"), b"abcdef").unwrap();
        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let index = SourceIndex::new(directory.path(), manifest);

        let slice = index.read_bytes("source.txt", 1..4).unwrap();
        assert_eq!(slice.bytes, b"bcd");

        fs::write(directory.path().join("source.txt"), b"changed").unwrap();
        assert!(matches!(
            index.read_bytes("source.txt", 0..1),
            Err(Error::DigestMismatch { .. })
        ));
    }

    #[test]
    fn resolves_a_semantic_node_to_source() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            b"fn meaning() -> u8 { 42 }",
        )
        .unwrap();
        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let node = manifest
            .semantics
            .nodes
            .iter()
            .find(|node| node.name == "meaning")
            .unwrap()
            .clone();
        let index = SourceIndex::new(directory.path(), manifest);

        let slice = index.read_node(&node.id).unwrap();
        assert_eq!(slice.bytes, b"fn meaning() -> u8 { 42 }");
    }

    #[test]
    fn follows_a_resolved_reference_to_verified_definition() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            b"fn answer() -> u8 { 42 }\nfn ask() { answer(); }",
        )
        .unwrap();
        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let reference = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "answer")
            .unwrap()
            .clone();
        let index = SourceIndex::new(directory.path(), manifest);

        assert_eq!(
            index.read_reference(&reference.id).unwrap().bytes,
            b"answer"
        );
        assert_eq!(
            index.read_reference_target(&reference.id).unwrap().bytes,
            b"fn answer() -> u8 { 42 }"
        );
    }
}
