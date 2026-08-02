//! Versioned records and integrity gates for semantic-routing golden datasets.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as FmtWrite,
    fs,
    io::{BufWriter, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};

/// Schema identifier shared by every table in this release.
pub const GOLDEN_SCHEMA: &str = "symgliph.semantic-routing-gold/v1";

/// Stable artifact category.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    /// A reusable prompt or instruction pattern.
    Pattern,
    /// A callable API or agent tool.
    Tool,
    /// A source document or addressable document section.
    Document,
    /// A source-code symbol.
    CodeSymbol,
}

/// Dataset split. Families must not cross these boundaries.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// Training data.
    Train,
    /// Development and threshold-selection data.
    Validation,
    /// Public evaluation inputs and labels.
    TestPublic,
    /// Sealed evaluation labels.
    TestPrivate,
}

/// How strongly a query-to-target annotation has been established.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationTier {
    /// Imported upstream without independent Symgliph review.
    UpstreamUnreviewed,
    /// Deterministically grounded in exact source.
    VerifiedSource,
    /// Confirmed by the fixed cross-model proof protocol.
    CrossModelValidated,
    /// Independently reviewed and adjudicated by domain experts.
    ExpertAdjudicated,
}

/// Review state for reference answers and constraint annotations.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    /// Only upstream relevance labels are available.
    UpstreamRelevanceOnly,
    /// Exact source and constraints have been checked mechanically.
    SourceVerified,
    /// Multiple model families passed a fixed blinded protocol.
    CrossModelValidated,
    /// Two reviewers and an adjudicator accepted the record.
    ExpertAdjudicated,
}

/// Whether redistribution rights are sufficiently resolved for publication.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseStatus {
    /// An SPDX license and source provenance are recorded.
    Resolved,
    /// The upstream dataset does not declare enough license information.
    NoAssertion,
    /// Redistribution is restricted even if local evaluation is allowed.
    Restricted,
}

/// Human release designation, separate from mechanical review completeness.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CollectionTier {
    /// Useful local or pre-release material that is not designated gold.
    Candidate,
    /// High-value material intentionally preserved in the gold collection.
    Gold,
}

impl CollectionTier {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Candidate => "candidate",
            Self::Gold => "gold",
        }
    }
}

/// One retrievable corpus artifact.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct CorpusRecord {
    /// Schema identifier.
    pub schema: String,
    /// Globally unique, namespaced artifact identifier.
    pub artifact_id: String,
    /// Family used for leakage-safe grouping.
    pub family_id: String,
    /// Artifact category.
    pub kind: ArtifactKind,
    /// Human- and model-facing canonical name.
    pub name: String,
    /// Complete canonical documentation or source text.
    pub content: String,
    /// BLAKE3 digest of `content` bytes.
    pub content_blake3: String,
    /// Canonical upstream URI.
    pub source_uri: String,
    /// Immutable upstream revision.
    pub source_revision: String,
    /// SPDX identifier, or `NOASSERTION`.
    pub source_license: String,
    /// License resolution state.
    pub license_status: LicenseStatus,
}

/// One blind or explicit semantic-routing query.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct QueryRecord {
    /// Schema identifier.
    pub schema: String,
    /// Globally unique query identifier.
    pub query_id: String,
    /// Family used for split isolation.
    pub family_id: String,
    /// User goal without hidden labels when `blind` is true.
    pub goal: String,
    /// Optional retrieval instruction distinct from the goal.
    pub instruction: String,
    /// BLAKE3 digest of the exact goal.
    pub goal_blake3: String,
    /// Dataset split.
    pub split: Split,
    /// BCP-47 language tag.
    pub language: String,
    /// Whether normalized target names are absent from the goal.
    pub blind: bool,
    /// Ambiguity class such as `single_target`, `multi_target`, or `no_match`.
    pub ambiguity: String,
    /// Annotation strength.
    pub annotation_tier: AnnotationTier,
}

/// A graded query-to-artifact relevance judgment.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct QrelRecord {
    /// Schema identifier.
    pub schema: String,
    /// Query identifier.
    pub query_id: String,
    /// Relevant artifact identifier.
    pub artifact_id: String,
    /// Positive integer relevance grade.
    pub relevance: u8,
    /// Dataset split copied from the query for MTEB-style loading.
    pub split: Split,
}

/// Exact evidence and output constraints required by a query.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct EvidenceRecord {
    /// Schema identifier.
    pub schema: String,
    /// Query identifier.
    pub query_id: String,
    /// Artifact containing the evidence.
    pub artifact_id: String,
    /// BLAKE3 digest of the complete artifact source.
    pub source_blake3: String,
    /// Inclusive byte start in the canonical artifact content.
    pub byte_start: usize,
    /// Exclusive byte end in the canonical artifact content.
    pub byte_end: usize,
    /// Deterministically checkable answer constraints.
    pub required_constraints: Vec<String>,
    /// Optional expert reference answer.
    pub reference_answer: Option<String>,
    /// Review state.
    pub review_status: ReviewStatus,
    /// Dataset split.
    pub split: Split,
}

/// A labeled distractor for contrastive retrieval and evaluation.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct HardNegativeRecord {
    /// Schema identifier.
    pub schema: String,
    /// Query identifier.
    pub query_id: String,
    /// Incorrect but plausible artifact identifier.
    pub artifact_id: String,
    /// Rank assigned by the system that mined the negative.
    pub mined_rank: usize,
    /// Mining method and model revision.
    pub mining_provenance: String,
    /// Dataset split.
    pub split: Split,
}

/// Provenance for one imported source collection.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ProvenanceRecord {
    /// Schema identifier.
    pub schema: String,
    /// Stable source identifier.
    pub source_id: String,
    /// Canonical source URI.
    pub source_uri: String,
    /// Immutable source revision.
    pub source_revision: String,
    /// SPDX identifier, or `NOASSERTION`.
    pub source_license: String,
    /// License resolution state.
    pub license_status: LicenseStatus,
    /// Human-readable transformation description.
    pub transformation: String,
}

/// All linked tables before serialization.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct GoldenDataset {
    /// Corpus table.
    pub corpus: Vec<CorpusRecord>,
    /// Query table.
    pub queries: Vec<QueryRecord>,
    /// Relevance judgments.
    pub qrels: Vec<QrelRecord>,
    /// Exact evidence table.
    pub evidence: Vec<EvidenceRecord>,
    /// Hard-negative table.
    pub negatives: Vec<HardNegativeRecord>,
    /// Source provenance table.
    pub provenance: Vec<ProvenanceRecord>,
}

/// Validation report written beside the Hugging Face data files.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GoldenValidation {
    /// Schema identifier.
    pub schema: String,
    /// Whether all structural and cryptographic checks passed.
    pub valid: bool,
    /// Whether every source has resolved redistribution metadata.
    pub publish_ready: bool,
    /// Whether every query was independently expert-adjudicated.
    pub gold_ready: bool,
    /// Blocking validation failures.
    pub errors: Vec<String>,
    /// Non-blocking limitations.
    pub warnings: Vec<String>,
}

/// Deterministic dataset identity and table counts.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GoldenManifest {
    /// Schema identifier.
    pub schema: String,
    /// BLAKE3 commitment over every canonical linked record.
    pub dataset_root: String,
    /// Human collection designation.
    pub collection_tier: CollectionTier,
    /// Corpus row count.
    pub corpus_records: usize,
    /// Query row count.
    pub query_records: usize,
    /// Relevance row count.
    pub qrel_records: usize,
    /// Evidence row count.
    pub evidence_records: usize,
    /// Hard-negative row count.
    pub negative_records: usize,
    /// Provenance row count.
    pub provenance_records: usize,
    /// Whether the generated package may be published as-is.
    pub publish_ready: bool,
    /// Whether the generated package has completed expert adjudication.
    pub gold_ready: bool,
}

impl GoldenDataset {
    /// Sort every table into its canonical order.
    pub fn canonicalize(&mut self) {
        self.corpus.sort();
        self.queries.sort();
        self.qrels.sort();
        self.evidence.sort();
        self.negatives.sort();
        self.provenance.sort();
    }

    /// Validate identifiers, split isolation, digests, ranges, and licenses.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub fn validate(&self) -> GoldenValidation {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();
        let corpus = unique_map(
            self.corpus
                .iter()
                .map(|record| (&record.artifact_id, record)),
            "artifact",
            &mut errors,
        );
        let queries = unique_map(
            self.queries.iter().map(|record| (&record.query_id, record)),
            "query",
            &mut errors,
        );
        let mut qrel_pairs = BTreeSet::new();
        let mut query_targets: BTreeMap<&str, Vec<&CorpusRecord>> = BTreeMap::new();

        for record in &self.corpus {
            require_schema(&record.schema, &record.artifact_id, &mut errors);
            if blake3::hash(record.content.as_bytes()).to_hex().as_str() != record.content_blake3 {
                errors.push(format!(
                    "artifact {} has an invalid content digest",
                    record.artifact_id
                ));
            }
        }
        for record in &self.queries {
            require_schema(&record.schema, &record.query_id, &mut errors);
            if blake3::hash(record.goal.as_bytes()).to_hex().as_str() != record.goal_blake3 {
                errors.push(format!(
                    "query {} has an invalid goal digest",
                    record.query_id
                ));
            }
        }
        for record in &self.qrels {
            require_schema(&record.schema, &record.query_id, &mut errors);
            if record.relevance == 0 {
                errors.push(format!(
                    "qrel {} -> {} is not positive",
                    record.query_id, record.artifact_id
                ));
            }
            if !qrel_pairs.insert((&record.query_id, &record.artifact_id)) {
                errors.push(format!(
                    "duplicate qrel {} -> {}",
                    record.query_id, record.artifact_id
                ));
            }
            match (
                queries.get(record.query_id.as_str()),
                corpus.get(record.artifact_id.as_str()),
            ) {
                (Some(query), Some(artifact)) => {
                    if query.split != record.split {
                        errors.push(format!("qrel {} has a split mismatch", record.query_id));
                    }
                    query_targets
                        .entry(&record.query_id)
                        .or_default()
                        .push(artifact);
                }
                (None, _) => {
                    errors.push(format!("qrel references missing query {}", record.query_id));
                }
                (_, None) => errors.push(format!(
                    "qrel references missing artifact {}",
                    record.artifact_id
                )),
            }
        }
        for query in &self.queries {
            let Some(targets) = query_targets.get(query.query_id.as_str()) else {
                if query.ambiguity != "no_match" {
                    errors.push(format!("query {} has no positive target", query.query_id));
                }
                continue;
            };
            if query.blind
                && targets.iter().any(|target| {
                    let name = normalize_words(&target.name);
                    !name.is_empty() && normalize_words(&query.goal).contains(&name)
                })
            {
                errors.push(format!(
                    "blind query {} leaks a target name",
                    query.query_id
                ));
            }
        }

        let mut evidence_pairs = BTreeSet::new();
        for record in &self.evidence {
            require_schema(&record.schema, &record.query_id, &mut errors);
            evidence_pairs.insert((&record.query_id, &record.artifact_id));
            let Some(query) = queries.get(record.query_id.as_str()) else {
                errors.push(format!(
                    "evidence references missing query {}",
                    record.query_id
                ));
                continue;
            };
            let Some(artifact) = corpus.get(record.artifact_id.as_str()) else {
                errors.push(format!(
                    "evidence references missing artifact {}",
                    record.artifact_id
                ));
                continue;
            };
            if query.split != record.split {
                errors.push(format!("evidence {} has a split mismatch", record.query_id));
            }
            if record.source_blake3 != artifact.content_blake3 {
                errors.push(format!(
                    "evidence {} has a stale source digest",
                    record.query_id
                ));
            }
            if record.byte_start > record.byte_end || record.byte_end > artifact.content.len() {
                errors.push(format!(
                    "evidence {} has an invalid byte range",
                    record.query_id
                ));
            }
        }
        for (query_id, artifact_id) in &qrel_pairs {
            if !evidence_pairs.contains(&(query_id, artifact_id)) {
                errors.push(format!(
                    "qrel {query_id} -> {artifact_id} has no exact evidence"
                ));
            }
        }

        let mut negative_pairs = BTreeSet::new();
        for record in &self.negatives {
            require_schema(&record.schema, &record.query_id, &mut errors);
            let pair = (&record.query_id, &record.artifact_id);
            if !negative_pairs.insert(pair) {
                errors.push(format!(
                    "duplicate negative {} -> {}",
                    record.query_id, record.artifact_id
                ));
            }
            if qrel_pairs.contains(&pair) {
                errors.push(format!(
                    "gold target is also negative {} -> {}",
                    record.query_id, record.artifact_id
                ));
            }
            if !queries.contains_key(record.query_id.as_str()) {
                errors.push(format!(
                    "negative references missing query {}",
                    record.query_id
                ));
            }
            if !corpus.contains_key(record.artifact_id.as_str()) {
                errors.push(format!(
                    "negative references missing artifact {}",
                    record.artifact_id
                ));
            }
        }

        let mut family_splits: BTreeMap<&str, BTreeSet<Split>> = BTreeMap::new();
        let mut normalized_goals: BTreeMap<String, Split> = BTreeMap::new();
        for query in &self.queries {
            family_splits
                .entry(&query.family_id)
                .or_default()
                .insert(query.split);
            let normalized = normalize_words(&query.goal);
            if let Some(existing) = normalized_goals.insert(normalized, query.split)
                && existing != query.split
            {
                errors.push(format!("duplicate goal crosses into {:?}", query.split));
            }
        }
        for (family, splits) in family_splits {
            if splits.len() > 1 {
                errors.push(format!("family {family} crosses split boundaries"));
            }
        }

        let publish_ready = self
            .provenance
            .iter()
            .all(|source| source.license_status == LicenseStatus::Resolved)
            && self
                .corpus
                .iter()
                .all(|artifact| artifact.license_status == LicenseStatus::Resolved);
        if !publish_ready {
            warnings.push("one or more sources have unresolved redistribution metadata".to_owned());
        }
        let gold_ready = self
            .queries
            .iter()
            .all(|query| query.annotation_tier == AnnotationTier::ExpertAdjudicated)
            && self
                .evidence
                .iter()
                .all(|record| record.review_status == ReviewStatus::ExpertAdjudicated);
        if !gold_ready {
            warnings.push("expert double-review and adjudication are not complete".to_owned());
        }
        if self.negatives.is_empty() {
            warnings.push("no hard negatives are present".to_owned());
        }

        GoldenValidation {
            schema: GOLDEN_SCHEMA.to_owned(),
            valid: errors.is_empty(),
            publish_ready,
            gold_ready,
            errors,
            warnings,
        }
    }

    /// Commit to all canonical records with BLAKE3.
    ///
    /// # Errors
    ///
    /// Returns an error if a canonical record cannot be serialized.
    pub fn dataset_root(&self) -> Result<String, serde_json::Error> {
        let mut canonical = self.clone();
        canonical.canonicalize();
        let mut hasher = blake3::Hasher::new();
        hash_table(&mut hasher, "corpus", &canonical.corpus)?;
        hash_table(&mut hasher, "queries", &canonical.queries)?;
        hash_table(&mut hasher, "qrels", &canonical.qrels)?;
        hash_table(&mut hasher, "evidence", &canonical.evidence)?;
        hash_table(&mut hasher, "negatives", &canonical.negatives)?;
        hash_table(&mut hasher, "provenance", &canonical.provenance)?;
        Ok(hasher.finalize().to_hex().to_string())
    }

    /// Write a deterministic Hugging Face-compatible JSONL package.
    ///
    /// # Errors
    ///
    /// Returns an error for failed validation, serialization, or filesystem I/O.
    pub fn write_huggingface(
        &self,
        output: &Path,
        title: &str,
        collection_tier: CollectionTier,
    ) -> Result<GoldenManifest, Box<dyn std::error::Error>> {
        let mut canonical = self.clone();
        canonical.canonicalize();
        let validation = canonical.validate();
        if !validation.valid {
            return Err(format!(
                "golden dataset validation failed: {}",
                validation.errors.join("; ")
            )
            .into());
        }
        fs::create_dir_all(output.join("data"))?;
        write_jsonl(&output.join("data/corpus.jsonl"), &canonical.corpus)?;
        write_jsonl(&output.join("data/provenance.jsonl"), &canonical.provenance)?;
        let query_files =
            write_partitioned(output, "queries", &canonical.queries, |record| record.split)?;
        let qrel_files =
            write_partitioned(output, "qrels", &canonical.qrels, |record| record.split)?;
        let evidence_files =
            write_partitioned(output, "evidence", &canonical.evidence, |record| {
                record.split
            })?;
        let negative_files =
            write_partitioned(output, "negatives", &canonical.negatives, |record| {
                record.split
            })?;

        let manifest = GoldenManifest {
            schema: GOLDEN_SCHEMA.to_owned(),
            dataset_root: canonical.dataset_root()?,
            collection_tier,
            corpus_records: canonical.corpus.len(),
            query_records: canonical.queries.len(),
            qrel_records: canonical.qrels.len(),
            evidence_records: canonical.evidence.len(),
            negative_records: canonical.negatives.len(),
            provenance_records: canonical.provenance.len(),
            publish_ready: validation.publish_ready,
            gold_ready: validation.gold_ready,
        };
        fs::write(
            output.join("manifest.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        fs::write(
            output.join("VALIDATION.json"),
            serde_json::to_vec_pretty(&validation)?,
        )?;
        fs::write(
            output.join("README.md"),
            dataset_card(
                title,
                &manifest,
                &query_files,
                &qrel_files,
                &evidence_files,
                &negative_files,
            ),
        )?;
        Ok(manifest)
    }
}

fn unique_map<'a, T>(
    values: impl Iterator<Item = (&'a String, &'a T)>,
    kind: &str,
    errors: &mut Vec<String>,
) -> BTreeMap<&'a str, &'a T> {
    let mut output = BTreeMap::new();
    for (id, value) in values {
        if output.insert(id.as_str(), value).is_some() {
            errors.push(format!("duplicate {kind} identifier {id}"));
        }
    }
    output
}

fn require_schema(schema: &str, id: &str, errors: &mut Vec<String>) {
    if schema != GOLDEN_SCHEMA {
        errors.push(format!("record {id} uses unsupported schema {schema}"));
    }
}

fn normalize_words(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn hash_table<T: Serialize>(
    hasher: &mut blake3::Hasher,
    name: &str,
    records: &[T],
) -> Result<(), serde_json::Error> {
    hasher.update(name.as_bytes());
    hasher.update(&[0]);
    for record in records {
        hasher.update(&serde_json::to_vec(record)?);
        hasher.update(b"\n");
    }
    Ok(())
}

fn write_jsonl<T: Serialize>(path: &Path, records: &[T]) -> Result<(), Box<dyn std::error::Error>> {
    let mut writer = BufWriter::new(fs::File::create(path)?);
    for record in records {
        serde_json::to_writer(&mut writer, record)?;
        writer.write_all(b"\n")?;
    }
    writer.flush()?;
    Ok(())
}

fn write_partitioned<T: Serialize>(
    output: &Path,
    table: &str,
    records: &[T],
    split_of: impl Fn(&T) -> Split,
) -> Result<Vec<(String, String)>, Box<dyn std::error::Error>> {
    let mut partitions: BTreeMap<Split, Vec<&T>> = BTreeMap::new();
    for record in records {
        partitions.entry(split_of(record)).or_default().push(record);
    }
    let directory = output.join("data").join(table);
    fs::create_dir_all(&directory)?;
    for split in [
        Split::Train,
        Split::Validation,
        Split::TestPublic,
        Split::TestPrivate,
    ] {
        let stale = directory.join(format!("{}.jsonl", split_name(split)));
        if stale.is_file() {
            fs::remove_file(stale)?;
        }
    }
    let mut files = Vec::new();
    for (split, partition) in partitions {
        let split_name = split_name(split);
        let relative = format!("data/{table}/{split_name}.jsonl");
        write_jsonl(&output.join(&relative), &partition)?;
        files.push((split_name.to_owned(), relative));
    }
    Ok(files)
}

const fn split_name(split: Split) -> &'static str {
    match split {
        Split::Train => "train",
        Split::Validation => "validation",
        Split::TestPublic => "test_public",
        Split::TestPrivate => "test_private",
    }
}

fn dataset_card(
    title: &str,
    manifest: &GoldenManifest,
    query_files: &[(String, String)],
    qrel_files: &[(String, String)],
    evidence_files: &[(String, String)],
    negative_files: &[(String, String)],
) -> String {
    let license = if manifest.publish_ready {
        "mit"
    } else {
        "other"
    };
    let mut card = format!(
        "---\npretty_name: \"{title}\"\nlicense: {license}\nlanguage:\n- en\ntask_categories:\n- text-retrieval\n- question-answering\ntags:\n- semantic-routing\n- tool-retrieval\n- provenance\n- mteb\nconfigs:\n"
    );
    append_config(
        &mut card,
        "corpus",
        &[("corpus".to_owned(), "data/corpus.jsonl".to_owned())],
    );
    append_config(&mut card, "queries", query_files);
    append_config(&mut card, "qrels", qrel_files);
    append_config(&mut card, "evidence", evidence_files);
    if !negative_files.is_empty() {
        append_config(&mut card, "negatives", negative_files);
    }
    append_config(
        &mut card,
        "provenance",
        &[("sources".to_owned(), "data/provenance.jsonl".to_owned())],
    );
    write!(
        card,
        r"---

# {title}

Versioned linked tables for blind semantic routing, verified evidence recovery,
constraint preservation, and token/cost evaluation.

- Schema: `{schema}`
- Dataset root: `{root}`
- Collection tier: {collection_tier}
- Corpus records: {corpus}
- Queries: {queries}
- Qrels: {qrels}
- Exact evidence records: {evidence}
- Hard negatives: {negatives}
- Publication-ready: {publish_ready}
- Expert-gold-ready: {gold_ready}

`collection_tier` is an intentional value and preservation designation.
`publish_ready` covers redistribution metadata and structural validation.
`gold_ready` independently requires expert review and adjudication.
See `VALIDATION.json` and `manifest.json` before using or publishing the data.
",
        schema = manifest.schema,
        root = manifest.dataset_root,
        collection_tier = manifest.collection_tier.as_str(),
        corpus = manifest.corpus_records,
        queries = manifest.query_records,
        qrels = manifest.qrel_records,
        evidence = manifest.evidence_records,
        negatives = manifest.negative_records,
        publish_ready = manifest.publish_ready,
        gold_ready = manifest.gold_ready,
    )
    .expect("writing to a string cannot fail");
    card
}

fn append_config(card: &mut String, name: &str, files: &[(String, String)]) {
    write!(card, "- config_name: {name}\n  data_files:\n")
        .expect("writing to a string cannot fail");
    for (split, path) in files {
        write!(card, "  - split: {split}\n    path: {path}\n")
            .expect("writing to a string cannot fail");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> GoldenDataset {
        let content = "Only output one sentence.".to_owned();
        let digest = blake3::hash(content.as_bytes()).to_hex().to_string();
        GoldenDataset {
            corpus: vec![CorpusRecord {
                schema: GOLDEN_SCHEMA.to_owned(),
                artifact_id: "fixture:pattern".to_owned(),
                family_id: "fixture".to_owned(),
                kind: ArtifactKind::Pattern,
                name: "one_sentence".to_owned(),
                content: content.clone(),
                content_blake3: digest.clone(),
                source_uri: "https://example.invalid/pattern".to_owned(),
                source_revision: "abc123".to_owned(),
                source_license: "MIT".to_owned(),
                license_status: LicenseStatus::Resolved,
            }],
            queries: vec![QueryRecord {
                schema: GOLDEN_SCHEMA.to_owned(),
                query_id: "fixture:query".to_owned(),
                family_id: "fixture".to_owned(),
                goal: "Condense this idea as much as possible.".to_owned(),
                instruction: String::new(),
                goal_blake3: blake3::hash(b"Condense this idea as much as possible.")
                    .to_hex()
                    .to_string(),
                split: Split::TestPublic,
                language: "en".to_owned(),
                blind: true,
                ambiguity: "single_target".to_owned(),
                annotation_tier: AnnotationTier::ExpertAdjudicated,
            }],
            qrels: vec![QrelRecord {
                schema: GOLDEN_SCHEMA.to_owned(),
                query_id: "fixture:query".to_owned(),
                artifact_id: "fixture:pattern".to_owned(),
                relevance: 1,
                split: Split::TestPublic,
            }],
            evidence: vec![EvidenceRecord {
                schema: GOLDEN_SCHEMA.to_owned(),
                query_id: "fixture:query".to_owned(),
                artifact_id: "fixture:pattern".to_owned(),
                source_blake3: digest,
                byte_start: 0,
                byte_end: content.len(),
                required_constraints: vec!["one sentence".to_owned()],
                reference_answer: Some("Clarity comes from compression.".to_owned()),
                review_status: ReviewStatus::ExpertAdjudicated,
                split: Split::TestPublic,
            }],
            negatives: Vec::new(),
            provenance: vec![ProvenanceRecord {
                schema: GOLDEN_SCHEMA.to_owned(),
                source_id: "fixture".to_owned(),
                source_uri: "https://example.invalid".to_owned(),
                source_revision: "abc123".to_owned(),
                source_license: "MIT".to_owned(),
                license_status: LicenseStatus::Resolved,
                transformation: "test fixture".to_owned(),
            }],
        }
    }

    #[test]
    fn validates_and_hashes_a_linked_dataset() {
        let dataset = fixture();
        let validation = dataset.validate();
        assert!(validation.valid);
        assert!(validation.publish_ready);
        assert!(validation.gold_ready);
        assert_eq!(
            dataset.dataset_root().unwrap(),
            dataset.dataset_root().unwrap()
        );
    }

    #[test]
    fn rejects_stale_evidence_and_target_name_leakage() {
        let mut dataset = fixture();
        dataset.evidence[0].source_blake3 = "stale".to_owned();
        dataset.queries[0].goal = "Use one_sentence now.".to_owned();
        dataset.queries[0].goal_blake3 = blake3::hash(dataset.queries[0].goal.as_bytes())
            .to_hex()
            .to_string();
        let validation = dataset.validate();
        assert!(!validation.valid);
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("stale"))
        );
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("leaks"))
        );
    }

    #[test]
    fn supports_explicit_no_match_queries() {
        let mut dataset = fixture();
        dataset.queries[0].ambiguity = "no_match".to_owned();
        dataset.qrels.clear();
        dataset.evidence.clear();
        assert!(dataset.validate().valid);
    }

    #[test]
    fn writes_native_hugging_face_splits() {
        let directory = tempfile::tempdir().unwrap();
        let manifest = fixture()
            .write_huggingface(directory.path(), "Fixture", CollectionTier::Gold)
            .unwrap();
        assert!(
            directory
                .path()
                .join("data/queries/test_public.jsonl")
                .is_file()
        );
        assert!(
            directory
                .path()
                .join("data/qrels/test_public.jsonl")
                .is_file()
        );
        assert!(manifest.publish_ready);
        assert_eq!(manifest.collection_tier, CollectionTier::Gold);
        let card = fs::read_to_string(directory.path().join("README.md")).unwrap();
        assert!(card.contains("split: test_public"));
        assert!(!card.contains("config_name: negatives"));
    }

    #[test]
    fn rejects_family_split_leakage_and_gold_negative_collisions() {
        let mut dataset = fixture();
        let mut leaked_query = dataset.queries[0].clone();
        leaked_query.query_id = "fixture:query:validation".to_owned();
        leaked_query.goal = "Summarize this without extra words.".to_owned();
        leaked_query.goal_blake3 = blake3::hash(leaked_query.goal.as_bytes())
            .to_hex()
            .to_string();
        leaked_query.split = Split::Validation;
        leaked_query.ambiguity = "no_match".to_owned();
        dataset.queries.push(leaked_query);
        dataset.negatives.push(HardNegativeRecord {
            schema: GOLDEN_SCHEMA.to_owned(),
            query_id: "fixture:query".to_owned(),
            artifact_id: "fixture:pattern".to_owned(),
            mined_rank: 1,
            mining_provenance: "fixture".to_owned(),
            split: Split::TestPublic,
        });
        let validation = dataset.validate();
        assert!(!validation.valid);
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("split boundaries"))
        );
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("also negative"))
        );
    }
}
