use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use ignore::WalkBuilder;

use crate::{
    Analyzer, CargoContext, CorpusManifest, CorpusSummary, FileAnalysis, FileRecord,
    InclusionPolicy, MarkdownAnalyzer, Result, RustAnalyzer, VerificationReport, error::io_error,
    model::SCHEMA_V4, semantic::compile_graph,
};

/// Deterministic corpus compiler.
pub struct CorpusBuilder {
    root: PathBuf,
    policy: InclusionPolicy,
    analyzers: Vec<Box<dyn Analyzer>>,
    discover_cargo: bool,
}

impl CorpusBuilder {
    /// Create a builder rooted at a file or directory.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            policy: InclusionPolicy::default(),
            analyzers: vec![Box::new(RustAnalyzer), Box::new(MarkdownAnalyzer)],
            discover_cargo: true,
        }
    }

    /// Replace the default inclusion policy.
    #[must_use]
    pub fn policy(mut self, policy: InclusionPolicy) -> Self {
        self.policy = policy;
        self
    }

    /// Include or exclude hidden paths.
    #[must_use]
    pub fn include_hidden(mut self, include: bool) -> Self {
        self.policy.include_hidden = include;
        self
    }

    /// Respect or ignore conventional ignore files.
    #[must_use]
    pub fn respect_ignore_files(mut self, respect: bool) -> Self {
        self.policy.respect_ignore_files = respect;
        self
    }

    /// Add a language or domain analyzer to the compilation pipeline.
    #[must_use]
    pub fn analyzer(mut self, analyzer: impl Analyzer + 'static) -> Self {
        self.analyzers.push(Box::new(analyzer));
        self
    }

    /// Remove all built-in analyzers for an identity-only manifest.
    #[must_use]
    pub fn without_analyzers(mut self) -> Self {
        self.analyzers.clear();
        self
    }

    /// Enable or disable Cargo workspace discovery for semantic resolution.
    #[must_use]
    pub fn discover_cargo(mut self, discover: bool) -> Self {
        self.discover_cargo = discover;
        self
    }

    /// Compile the current corpus into a manifest.
    ///
    /// # Errors
    ///
    /// Returns an error when the root cannot be accessed, a file cannot be
    /// read, the walker fails, or a path is not valid UTF-8.
    pub fn build(self) -> Result<CorpusManifest> {
        let canonical_root =
            fs::canonicalize(&self.root).map_err(|error| io_error(self.root.clone(), error))?;
        let root_is_file = canonical_root.is_file();
        let cargo = if self.discover_cargo {
            CargoContext::discover(&canonical_root)?
        } else {
            CargoContext::default()
        };

        let mut walker = WalkBuilder::new(&canonical_root);
        walker
            .hidden(!self.policy.include_hidden)
            .follow_links(self.policy.follow_symbolic_links)
            .git_ignore(self.policy.respect_ignore_files)
            .git_global(self.policy.respect_ignore_files)
            .git_exclude(self.policy.respect_ignore_files)
            .ignore(self.policy.respect_ignore_files);

        let descriptors = self
            .analyzers
            .iter()
            .map(|analyzer| analyzer.descriptor())
            .collect();
        let mut files = Vec::new();
        let mut analysis = FileAnalysis::default();
        for entry in walker.build() {
            let entry = entry?;
            let Some(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_file() {
                continue;
            }

            let absolute = entry.path();
            let relative = if root_is_file {
                absolute.file_name().map_or(absolute, Path::new)
            } else {
                absolute.strip_prefix(&canonical_root).unwrap_or(absolute)
            };
            let path = portable_path(relative)?;
            let content = fs::read(absolute).map_err(|error| io_error(absolute, error))?;
            let record = record_file(path, relative, &content);
            let source = crate::AnalysisSource {
                record: &record,
                bytes: &content,
            };
            for analyzer in &self.analyzers {
                if analyzer.supports(&record) {
                    analysis.append(analyzer.analyze(source)?);
                }
            }
            files.push(record);
        }

        files.sort_by(|left, right| left.path.cmp(&right.path));
        let summary = summarize(&files);
        let root = corpus_root(&self.policy, &files);
        let semantics = compile_graph(descriptors, analysis, cargo);

        Ok(CorpusManifest {
            schema: SCHEMA_V4.to_owned(),
            root,
            policy: self.policy,
            summary,
            semantics,
            files,
        })
    }
}

/// Verify a manifest against the files currently present beneath `root`.
///
/// # Errors
///
/// Returns the same filesystem, walking, and path errors as
/// [`CorpusBuilder::build`].
pub fn verify(root: impl Into<PathBuf>, manifest: &CorpusManifest) -> Result<VerificationReport> {
    let current = CorpusBuilder::new(root)
        .policy(manifest.policy.clone())
        .discover_cargo(!manifest.semantics.cargo.crates.is_empty())
        .build()?;
    let corpus_verified = manifest.schema == SCHEMA_V4
        && current.root == manifest.root
        && current.policy == manifest.policy
        && current.summary == manifest.summary
        && current.files == manifest.files;
    let semantics_verified = current.semantics == manifest.semantics;
    Ok(VerificationReport {
        expected_root: manifest.root.clone(),
        actual_root: current.root.clone(),
        corpus_verified,
        expected_semantic_root: manifest.semantics.root.clone(),
        actual_semantic_root: current.semantics.root,
        semantics_verified,
        verified: corpus_verified && semantics_verified,
    })
}

fn portable_path(path: &Path) -> Result<String> {
    let mut components = Vec::new();
    for component in path.components() {
        let component = component
            .as_os_str()
            .to_str()
            .ok_or_else(|| crate::Error::NonUtf8Path(path.to_path_buf()))?;
        components.push(component);
    }
    Ok(components.join("/"))
}

fn record_file(path: String, native_relative: &Path, content: &[u8]) -> FileRecord {
    let is_text = std::str::from_utf8(content).is_ok();
    let lines = if is_text { line_count(content) } else { 0 };
    let format = if is_text {
        format_label(native_relative)
    } else {
        "binary".to_owned()
    };

    FileRecord {
        digest: blake3::hash(content).to_hex().to_string(),
        bytes: content.len() as u64,
        lines,
        format,
        depth: u32::try_from(native_relative.components().count()).unwrap_or(u32::MAX),
        path,
    }
}

fn line_count(content: &[u8]) -> u64 {
    if content.is_empty() {
        return 0;
    }
    let newlines = memchr::memchr_iter(b'\n', content).count() as u64;
    newlines + u64::from(content.last() != Some(&b'\n'))
}

fn format_label(path: &Path) -> String {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();

    match extension.as_str() {
        "rs" => "rust",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hh" | "hpp" => "cpp",
        "go" => "go",
        "py" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "jsx" => "jsx",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "rb" => "ruby",
        "swift" => "swift",
        "md" | "mdx" => "markdown",
        "txt" | "" => "text",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "xml" => "xml",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" | "sass" => "scss",
        "sql" => "sql",
        "sh" | "bash" | "zsh" => "shell",
        "svg" => "svg",
        other => other,
    }
    .to_owned()
}

fn summarize(files: &[FileRecord]) -> CorpusSummary {
    let mut formats = BTreeMap::new();
    let mut top_level = BTreeSet::new();
    let mut summary = CorpusSummary {
        files: files.len() as u64,
        bytes: 0,
        lines: 0,
        binary_files: 0,
        largest_file_bytes: 0,
        max_depth: 0,
        top_level_entries: 0,
        formats: BTreeMap::new(),
    };

    for file in files {
        summary.bytes += file.bytes;
        summary.lines += file.lines;
        summary.binary_files += u64::from(file.format == "binary");
        summary.largest_file_bytes = summary.largest_file_bytes.max(file.bytes);
        summary.max_depth = summary.max_depth.max(file.depth);
        if let Some(first) = file.path.split('/').next() {
            top_level.insert(first);
        }
        *formats.entry(file.format.clone()).or_insert(0) += 1;
    }
    summary.top_level_entries = top_level.len() as u64;
    summary.formats = formats;
    summary
}

fn corpus_root(policy: &InclusionPolicy, files: &[FileRecord]) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"symgliph:corpus:v1\0");
    hasher.update(&[u8::from(policy.include_hidden)]);
    hasher.update(&[u8::from(policy.respect_ignore_files)]);
    hasher.update(&[u8::from(policy.follow_symbolic_links)]);

    for file in files {
        update_len_prefixed(&mut hasher, file.path.as_bytes());
        hasher.update(&file.bytes.to_le_bytes());
        update_len_prefixed(&mut hasher, file.digest.as_bytes());
    }
    hasher.finalize().to_hex().to_string()
}

fn update_len_prefixed(hasher: &mut blake3::Hasher, value: &[u8]) {
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value);
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn root_is_stable_and_changes_with_content() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("a.rs"), "fn main() {}\n").unwrap();
        fs::create_dir(directory.path().join("docs")).unwrap();
        fs::write(directory.path().join("docs/readme.md"), "# Hello\n").unwrap();

        let first = CorpusBuilder::new(directory.path()).build().unwrap();
        let second = CorpusBuilder::new(directory.path()).build().unwrap();
        assert_eq!(first, second);
        assert_eq!(first.summary.files, 2);
        assert_eq!(first.summary.lines, 2);

        fs::write(directory.path().join("a.rs"), "fn changed() {}\n").unwrap();
        let changed = CorpusBuilder::new(directory.path()).build().unwrap();
        assert_ne!(first.root, changed.root);
    }

    #[test]
    fn hidden_files_follow_the_recorded_policy() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("visible"), "yes").unwrap();
        fs::write(directory.path().join(".hidden"), "secret").unwrap();

        let normal = CorpusBuilder::new(directory.path()).build().unwrap();
        let complete = CorpusBuilder::new(directory.path())
            .include_hidden(true)
            .build()
            .unwrap();

        assert_eq!(normal.summary.files, 1);
        assert_eq!(complete.summary.files, 2);
        assert_ne!(normal.root, complete.root);
    }

    #[test]
    fn verification_checks_corpus_and_semantics_independently() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("lib.rs"), "fn glyph() {}\n").unwrap();
        let mut manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        manifest.semantics.root = "00".repeat(32);

        let report = verify(directory.path(), &manifest).unwrap();
        assert!(report.corpus_verified);
        assert!(!report.semantics_verified);
        assert!(!report.verified);
    }

    #[test]
    fn binary_manifest_is_stable_checksummed_and_equivalent() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("lib.rs"), "fn glyph() {}\n").unwrap();
        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();

        let first = manifest.to_binary().unwrap();
        let second = manifest.to_binary().unwrap();
        assert_eq!(first, second);
        assert_eq!(CorpusManifest::from_binary(&first).unwrap(), manifest);

        let mut corrupted = first;
        *corrupted.last_mut().unwrap() ^= 1;
        assert!(matches!(
            CorpusManifest::from_binary(&corrupted),
            Err(crate::Error::BinaryFormat(_))
        ));
    }
}
