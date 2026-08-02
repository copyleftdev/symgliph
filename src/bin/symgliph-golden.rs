//! Build and validate Hugging Face packages for semantic-routing evaluation.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::ExitCode,
};

use arrow_array::{Array, StringArray};
use clap::{Parser, Subcommand};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde::Deserialize;
use serde_json::Value;
use symgliph::{
    AnnotationTier, ArtifactKind, CollectionTier, CorpusRecord, EvidenceRecord, GoldenDataset,
    HardNegativeRecord, LicenseStatus, ProvenanceRecord, QrelRecord, QueryRecord, ReviewStatus,
    Split,
};

const TOOLRET_QUERY_REVISION: &str = "6d7b85937b47a11cdd0dfe374c42f57236407124";
const TOOLRET_TOOL_REVISION: &str = "e06c38c75612b6536bd959e08cdd345894aba6a7";
const SCHEMA: &str = "symgliph.semantic-routing-gold/v1";

#[derive(Debug, Parser)]
#[command(about = "Build and validate Symgliph semantic-routing golden datasets")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build the publishable Fabric seed from exact source and blind cases.
    BuildFabric {
        /// Compiled deterministic Fabric subset.
        #[arg(long)]
        subset: PathBuf,
        /// Blind discovery specification.
        #[arg(long, default_value = "benchmarks/fabric-discovery.json")]
        spec: PathBuf,
        /// Optional successful cross-model proof report used to mine negatives.
        #[arg(long)]
        proof: Option<PathBuf>,
        /// Hugging Face dataset package directory.
        #[arg(long, default_value = "datasets/semantic-routing-gold")]
        output: PathBuf,
    },
    /// Import pinned local `ToolRet` Parquet checkouts as a non-publishable candidate.
    ImportToolret {
        /// Local checkout of `hugFu/ToolRet-Queries`.
        #[arg(long)]
        queries_root: PathBuf,
        /// Local checkout of `mangopy/ToolRet-Tools`.
        #[arg(long)]
        tools_root: PathBuf,
        /// Hugging Face dataset package directory.
        #[arg(long, default_value = ".symglyph/golden/toolret-candidate")]
        output: PathBuf,
        /// Immutable `ToolRet` query dataset revision.
        #[arg(long, default_value = TOOLRET_QUERY_REVISION)]
        query_revision: String,
        /// Immutable `ToolRet` corpus dataset revision.
        #[arg(long, default_value = TOOLRET_TOOL_REVISION)]
        tool_revision: String,
    },
    /// Revalidate an emitted package without rebuilding it.
    Validate {
        /// Dataset package directory.
        root: PathBuf,
    },
    /// Merge linked packages while preserving validation and license gates.
    Merge {
        /// Input package directories.
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
        /// Combined Hugging Face dataset package directory.
        #[arg(long, default_value = ".symglyph/golden/combined-candidate")]
        output: PathBuf,
    },
}

#[derive(Debug, Deserialize)]
struct FabricSpec {
    schema: String,
    fabric_commit: String,
    cases: Vec<FabricCase>,
}

#[derive(Debug, Deserialize)]
struct FabricCase {
    pattern: String,
    goal: String,
    #[serde(default)]
    required_constraints: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ProofReport {
    proof_passed: bool,
    comparisons: Vec<ProofComparison>,
}

#[derive(Debug, Deserialize)]
struct ProofComparison {
    question_id: String,
    semantic_candidates: Vec<String>,
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("golden dataset error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Args) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match args.command {
        Command::BuildFabric {
            subset,
            spec,
            proof,
            output,
        } => {
            let dataset = build_fabric(&subset, &spec, proof.as_deref())?;
            write_and_report(
                &dataset,
                &output,
                "Symgliph Semantic Routing Gold — Fabric Seed",
                CollectionTier::Gold,
            )
        }
        Command::ImportToolret {
            queries_root,
            tools_root,
            output,
            query_revision,
            tool_revision,
        } => {
            let dataset =
                import_toolret(&queries_root, &tools_root, &query_revision, &tool_revision)?;
            write_and_report(
                &dataset,
                &output,
                "Symgliph Semantic Routing Gold — ToolRet License Candidate",
                CollectionTier::Candidate,
            )
        }
        Command::Validate { root } => {
            let dataset = read_package(&root)?;
            let validation = dataset.validate();
            println!("{}", serde_json::to_string_pretty(&validation)?);
            Ok(if validation.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            })
        }
        Command::Merge { inputs, output } => {
            let mut combined = GoldenDataset::default();
            for input in inputs {
                extend_dataset(&mut combined, read_package(&input)?);
            }
            write_and_report(
                &combined,
                &output,
                "Symgliph Semantic Routing Gold — Combined Candidate",
                CollectionTier::Candidate,
            )
        }
    }
}

fn write_and_report(
    dataset: &GoldenDataset,
    output: &Path,
    title: &str,
    collection_tier: CollectionTier,
) -> Result<ExitCode, Box<dyn std::error::Error>> {
    let manifest = dataset.write_huggingface(output, title, collection_tier)?;
    println!("{}", serde_json::to_string_pretty(&manifest)?);
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_lines)]
fn build_fabric(
    subset: &Path,
    spec_path: &Path,
    proof_path: Option<&Path>,
) -> Result<GoldenDataset, Box<dyn std::error::Error>> {
    let spec: FabricSpec = serde_json::from_slice(&fs::read(spec_path)?)?;
    if spec.schema != "symgliph.fabric-discovery/v1" {
        return Err(format!("unsupported Fabric discovery schema {}", spec.schema).into());
    }
    let provenance_text = fs::read_to_string(subset.join("provenance.tsv"))?;
    if !provenance_text.lines().any(|line| {
        line.strip_prefix("fabric_commit\t")
            .is_some_and(|commit| commit == spec.fabric_commit)
    }) {
        return Err("Fabric subset and discovery specification revisions differ".into());
    }

    let proof = proof_path
        .map(fs::read)
        .transpose()?
        .map(|bytes| serde_json::from_slice::<ProofReport>(&bytes))
        .transpose()?;
    if proof.as_ref().is_some_and(|report| !report.proof_passed) {
        return Err("the supplied cross-model proof did not pass".into());
    }
    let candidates = proof.as_ref().map(proof_candidates).unwrap_or_default();
    let tier = if proof.is_some() {
        AnnotationTier::CrossModelValidated
    } else {
        AnnotationTier::VerifiedSource
    };
    let review = if proof.is_some() {
        ReviewStatus::CrossModelValidated
    } else {
        ReviewStatus::SourceVerified
    };

    let mut dataset = GoldenDataset::default();
    let mut pattern_paths = Vec::new();
    collect_named_files(subset, "system.md", &mut pattern_paths)?;
    pattern_paths.sort();
    let mut artifact_ids = BTreeMap::new();
    for path in pattern_paths {
        let pattern = path
            .parent()
            .and_then(Path::file_name)
            .and_then(|value| value.to_str())
            .ok_or("Fabric pattern path is not valid UTF-8")?;
        let artifact_id = format!("fabric:{}:{pattern}", spec.fabric_commit);
        let content = fs::read_to_string(&path)?;
        artifact_ids.insert(pattern.to_owned(), artifact_id.clone());
        dataset.corpus.push(CorpusRecord {
            schema: SCHEMA.to_owned(),
            artifact_id,
            family_id: format!("fabric:{}", spec.fabric_commit),
            kind: ArtifactKind::Pattern,
            name: pattern.to_owned(),
            content_blake3: digest(&content),
            content,
            source_uri: format!(
                "https://github.com/danielmiessler/Fabric/blob/{}/data/patterns/{pattern}/system.md",
                spec.fabric_commit
            ),
            source_revision: spec.fabric_commit.clone(),
            source_license: "MIT".to_owned(),
            license_status: LicenseStatus::Resolved,
        });
    }

    for (index, case) in spec.cases.iter().enumerate() {
        let query_id = format!("fabric:{}:discovery:{:04}", spec.fabric_commit, index + 1);
        let artifact_id = artifact_ids
            .get(&case.pattern)
            .ok_or_else(|| format!("target pattern {} is missing", case.pattern))?
            .clone();
        let artifact = dataset
            .corpus
            .iter()
            .find(|record| record.artifact_id == artifact_id)
            .ok_or("target artifact was not built")?;
        if normalize_words(&case.goal).contains(&normalize_words(&case.pattern)) {
            return Err(format!("blind goal leaks target pattern {}", case.pattern).into());
        }
        dataset.queries.push(QueryRecord {
            schema: SCHEMA.to_owned(),
            query_id: query_id.clone(),
            family_id: format!("fabric:{}", spec.fabric_commit),
            goal: case.goal.clone(),
            instruction: "Retrieve the single pattern that best satisfies the user's goal."
                .to_owned(),
            goal_blake3: digest(&case.goal),
            split: Split::TestPublic,
            language: "en".to_owned(),
            blind: true,
            ambiguity: "single_target".to_owned(),
            annotation_tier: tier,
        });
        dataset.qrels.push(QrelRecord {
            schema: SCHEMA.to_owned(),
            query_id: query_id.clone(),
            artifact_id: artifact_id.clone(),
            relevance: 1,
            split: Split::TestPublic,
        });
        dataset.evidence.push(EvidenceRecord {
            schema: SCHEMA.to_owned(),
            query_id: query_id.clone(),
            artifact_id: artifact_id.clone(),
            source_blake3: artifact.content_blake3.clone(),
            byte_start: 0,
            byte_end: artifact.content.len(),
            required_constraints: case.required_constraints.clone(),
            reference_answer: None,
            review_status: review,
            split: Split::TestPublic,
        });
        if let Some(ranked) = candidates.get(&format!("fabric-discovery-{:02}", index + 1)) {
            for (rank, candidate) in ranked.iter().enumerate() {
                if candidate == &case.pattern {
                    continue;
                }
                let negative_id = artifact_ids
                    .get(candidate)
                    .ok_or_else(|| format!("proof candidate {candidate} is missing"))?;
                dataset.negatives.push(HardNegativeRecord {
                    schema: SCHEMA.to_owned(),
                    query_id: query_id.clone(),
                    artifact_id: negative_id.clone(),
                    mined_rank: rank + 1,
                    mining_provenance:
                        "openai/text-embedding-3-small via symgliph.openrouter-proof/v1".to_owned(),
                    split: Split::TestPublic,
                });
            }
        }
    }
    dataset.provenance.push(ProvenanceRecord {
        schema: SCHEMA.to_owned(),
        source_id: "danielmiessler/Fabric".to_owned(),
        source_uri: "https://github.com/danielmiessler/Fabric".to_owned(),
        source_revision: spec.fabric_commit,
        source_license: "MIT".to_owned(),
        license_status: LicenseStatus::Resolved,
        transformation: "Deterministic 24-pattern subset with six blind goals, exact source digests, and cross-model-mined negatives.".to_owned(),
    });
    Ok(dataset)
}

fn proof_candidates(report: &ProofReport) -> BTreeMap<String, Vec<String>> {
    let mut output = BTreeMap::new();
    for comparison in &report.comparisons {
        output
            .entry(comparison.question_id.clone())
            .or_insert_with(|| comparison.semantic_candidates.clone());
    }
    output
}

#[allow(clippy::too_many_lines)]
fn import_toolret(
    queries_root: &Path,
    tools_root: &Path,
    query_revision: &str,
    tool_revision: &str,
) -> Result<GoldenDataset, Box<dyn std::error::Error>> {
    let mut dataset = GoldenDataset::default();
    let mut tool_files = Vec::new();
    collect_named_files(tools_root, ".parquet", &mut tool_files)?;
    tool_files.sort();
    let mut tool_ids = BTreeMap::new();

    for path in tool_files {
        let config = parent_name(&path)?;
        for row in parquet_string_rows(&path, &["id", "documentation"])? {
            let upstream_id = required_column(&row, "id")?;
            let content = required_column(&row, "documentation")?;
            let artifact_id = format!("toolret:{upstream_id}");
            let name = serde_json::from_str::<Value>(content)
                .ok()
                .and_then(|value| value.get("name").and_then(Value::as_str).map(str::to_owned))
                .unwrap_or_else(|| upstream_id.to_owned());
            tool_ids.insert(upstream_id.to_owned(), artifact_id.clone());
            dataset.corpus.push(CorpusRecord {
                schema: SCHEMA.to_owned(),
                artifact_id,
                family_id: format!("toolret:{config}"),
                kind: ArtifactKind::Tool,
                name,
                content: content.to_owned(),
                content_blake3: digest(content),
                source_uri: format!(
                    "https://huggingface.co/datasets/mangopy/ToolRet-Tools/tree/{tool_revision}/{config}"
                ),
                source_revision: tool_revision.to_owned(),
                source_license: "NOASSERTION".to_owned(),
                license_status: LicenseStatus::NoAssertion,
            });
        }
    }

    let corpus_by_id = dataset
        .corpus
        .iter()
        .map(|record| (record.artifact_id.as_str(), record))
        .collect::<BTreeMap<_, _>>();
    let mut query_files = Vec::new();
    collect_named_files(queries_root, ".parquet", &mut query_files)?;
    query_files.sort();
    for path in query_files {
        let config = parent_name(&path)?;
        for row in
            parquet_string_rows(&path, &["id", "query", "instruction", "labels", "category"])?
        {
            let upstream_id = required_column(&row, "id")?;
            let goal = required_column(&row, "query")?;
            let labels_text = normalize_nonfinite_json(required_column(&row, "labels")?);
            let labels: Value = serde_json::from_str(&labels_text)?;
            let label_array = labels.as_array().ok_or("ToolRet labels are not an array")?;
            let query_id = format!("toolret:{config}:{upstream_id}");
            let mut targets = Vec::new();
            for label in label_array {
                let upstream_target = label
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or("ToolRet label has no id")?;
                let relevance = label.get("relevance").and_then(Value::as_u64).unwrap_or(1);
                if relevance == 0 {
                    continue;
                }
                let artifact_id = tool_ids
                    .get(upstream_target)
                    .ok_or_else(|| {
                        format!("ToolRet target {upstream_target} is absent from corpus")
                    })?
                    .clone();
                targets.push(artifact_id.clone());
                dataset.qrels.push(QrelRecord {
                    schema: SCHEMA.to_owned(),
                    query_id: query_id.clone(),
                    artifact_id: artifact_id.clone(),
                    relevance: u8::try_from(relevance.min(u64::from(u8::MAX)))?,
                    split: Split::TestPublic,
                });
                let artifact = corpus_by_id
                    .get(artifact_id.as_str())
                    .ok_or("ToolRet target lookup failed")?;
                dataset.evidence.push(EvidenceRecord {
                    schema: SCHEMA.to_owned(),
                    query_id: query_id.clone(),
                    artifact_id,
                    source_blake3: artifact.content_blake3.clone(),
                    byte_start: 0,
                    byte_end: artifact.content.len(),
                    required_constraints: Vec::new(),
                    reference_answer: None,
                    review_status: ReviewStatus::UpstreamRelevanceOnly,
                    split: Split::TestPublic,
                });
            }
            if targets.is_empty() {
                return Err(format!("ToolRet query {query_id} has no positive labels").into());
            }
            let blind = targets.iter().all(|target_id| {
                corpus_by_id.get(target_id.as_str()).is_none_or(|artifact| {
                    let name = normalize_words(&artifact.name);
                    name.is_empty() || !normalize_words(goal).contains(&name)
                })
            });
            dataset.queries.push(QueryRecord {
                schema: SCHEMA.to_owned(),
                query_id,
                family_id: format!("toolret:{config}"),
                goal: goal.to_owned(),
                instruction: row.get("instruction").cloned().unwrap_or_default(),
                goal_blake3: digest(goal),
                split: Split::TestPublic,
                language: "en".to_owned(),
                blind,
                ambiguity: if targets.len() == 1 {
                    "single_target".to_owned()
                } else {
                    "multi_target".to_owned()
                },
                annotation_tier: AnnotationTier::UpstreamUnreviewed,
            });
        }
    }
    drop(corpus_by_id);

    dataset.provenance.extend([
        ProvenanceRecord {
            schema: SCHEMA.to_owned(),
            source_id: "hugFu/ToolRet-Queries".to_owned(),
            source_uri: "https://huggingface.co/datasets/hugFu/ToolRet-Queries".to_owned(),
            source_revision: query_revision.to_owned(),
            source_license: "NOASSERTION".to_owned(),
            license_status: LicenseStatus::NoAssertion,
            transformation:
                "Pinned Parquet rows normalized into queries, qrels, and full-artifact evidence."
                    .to_owned(),
        },
        ProvenanceRecord {
            schema: SCHEMA.to_owned(),
            source_id: "mangopy/ToolRet-Tools".to_owned(),
            source_uri: "https://huggingface.co/datasets/mangopy/ToolRet-Tools".to_owned(),
            source_revision: tool_revision.to_owned(),
            source_license: "NOASSERTION".to_owned(),
            license_status: LicenseStatus::NoAssertion,
            transformation:
                "Pinned Parquet corpus normalized without changing canonical documentation."
                    .to_owned(),
        },
    ]);
    Ok(dataset)
}

fn parquet_string_rows(
    path: &Path,
    columns: &[&str],
) -> Result<Vec<BTreeMap<String, String>>, Box<dyn std::error::Error>> {
    let file = fs::File::open(path)?;
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)?
        .with_batch_size(2_048)
        .build()?;
    let mut rows = Vec::new();
    for batch in reader {
        let batch = batch?;
        let arrays = columns
            .iter()
            .map(|column| {
                batch
                    .column_by_name(column)
                    .ok_or_else(|| format!("{} has no {column} column", path.display()))?
                    .as_any()
                    .downcast_ref::<StringArray>()
                    .ok_or_else(|| format!("{} column {column} is not UTF-8", path.display()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        for index in 0..batch.num_rows() {
            let mut row = BTreeMap::new();
            for (column, array) in columns.iter().zip(&arrays) {
                if !array.is_null(index) {
                    row.insert((*column).to_owned(), array.value(index).to_owned());
                }
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

fn required_column<'a>(
    row: &'a BTreeMap<String, String>,
    column: &str,
) -> Result<&'a str, Box<dyn std::error::Error>> {
    row.get(column)
        .map(String::as_str)
        .ok_or_else(|| format!("missing required column {column}").into())
}

fn collect_named_files(
    directory: &Path,
    suffix: &str,
    output: &mut Vec<PathBuf>,
) -> Result<(), Box<dyn std::error::Error>> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if !entry.file_name().to_string_lossy().starts_with('.') {
                collect_named_files(&path, suffix, output)?;
            }
        } else if file_type.is_file()
            && (entry.file_name() == suffix
                || entry.file_name().to_string_lossy().ends_with(suffix))
        {
            output.push(path);
        }
    }
    Ok(())
}

fn parent_name(path: &Path) -> Result<&str, Box<dyn std::error::Error>> {
    path.parent()
        .and_then(Path::file_name)
        .and_then(|value| value.to_str())
        .ok_or_else(|| format!("{} has no UTF-8 parent", path.display()).into())
}

fn read_package(root: &Path) -> Result<GoldenDataset, Box<dyn std::error::Error>> {
    Ok(GoldenDataset {
        corpus: read_jsonl(&root.join("data/corpus.jsonl"))?,
        queries: read_partitioned(root, "queries")?,
        qrels: read_partitioned(root, "qrels")?,
        evidence: read_partitioned(root, "evidence")?,
        negatives: read_partitioned(root, "negatives")?,
        provenance: read_jsonl(&root.join("data/provenance.jsonl"))?,
    })
}

fn read_partitioned<T: for<'de> Deserialize<'de>>(
    root: &Path,
    table: &str,
) -> Result<Vec<T>, Box<dyn std::error::Error>> {
    let directory = root.join("data").join(table);
    if directory.is_dir() {
        let mut files = Vec::new();
        collect_named_files(&directory, ".jsonl", &mut files)?;
        files.sort();
        let mut records = Vec::new();
        for file in files {
            records.extend(read_jsonl(&file)?);
        }
        Ok(records)
    } else {
        read_jsonl(&root.join("data").join(format!("{table}.jsonl")))
    }
}

fn extend_dataset(target: &mut GoldenDataset, mut source: GoldenDataset) {
    target.corpus.append(&mut source.corpus);
    target.queries.append(&mut source.queries);
    target.qrels.append(&mut source.qrels);
    target.evidence.append(&mut source.evidence);
    target.negatives.append(&mut source.negatives);
    target.provenance.append(&mut source.provenance);
}

fn read_jsonl<T: for<'de> Deserialize<'de>>(
    path: &Path,
) -> Result<Vec<T>, Box<dyn std::error::Error>> {
    BufReader::new(fs::File::open(path)?)
        .lines()
        .filter_map(|line| match line {
            Ok(line) if line.trim().is_empty() => None,
            other => Some(other),
        })
        .map(|line| Ok(serde_json::from_str(&line?)?))
        .collect()
}

fn digest(value: &str) -> String {
    blake3::hash(value.as_bytes()).to_hex().to_string()
}

fn normalize_words(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize_nonfinite_json(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            output.push(byte);
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if byte == b'"' {
            in_string = true;
            output.push(byte);
            index += 1;
            continue;
        }
        let replacement = [
            b"-Infinity".as_slice(),
            b"Infinity".as_slice(),
            b"NaN".as_slice(),
        ]
        .into_iter()
        .find(|token| {
            bytes[index..].starts_with(token)
                && json_token_boundary(bytes, index, index + token.len())
        });
        if let Some(token) = replacement {
            output.extend_from_slice(b"null");
            index += token.len();
        } else {
            output.push(byte);
            index += 1;
        }
    }
    String::from_utf8(output).expect("normalizing JSON preserves UTF-8")
}

fn json_token_boundary(bytes: &[u8], start: usize, end: usize) -> bool {
    let is_boundary = |byte: u8| byte.is_ascii_whitespace() || b"[:,{}]".contains(&byte);
    (start == 0 || is_boundary(bytes[start - 1])) && (end == bytes.len() || is_boundary(bytes[end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proof_candidates_are_deduplicated_by_question() {
        let report = ProofReport {
            proof_passed: true,
            comparisons: vec![
                ProofComparison {
                    question_id: "q1".to_owned(),
                    semantic_candidates: vec!["target".to_owned(), "negative".to_owned()],
                },
                ProofComparison {
                    question_id: "q1".to_owned(),
                    semantic_candidates: vec!["target".to_owned(), "negative".to_owned()],
                },
            ],
        };
        assert_eq!(proof_candidates(&report).len(), 1);
    }

    #[test]
    fn normalizes_only_bare_nonfinite_json_values() {
        let source = r#"[{"parameters":NaN,"description":"NaN and Infinity","x":-Infinity}]"#;
        let normalized = normalize_nonfinite_json(source);
        assert_eq!(
            normalized,
            r#"[{"parameters":null,"description":"NaN and Infinity","x":null}]"#
        );
        serde_json::from_str::<Value>(&normalized).unwrap();
    }
}
