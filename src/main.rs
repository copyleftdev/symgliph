//! Command-line interface for compiling and verifying Symgliph artifacts.

use std::{
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
};

use clap::{Parser, Subcommand};
use symgliph::{
    AdaptiveContextRequest, ContextEngine, ContextRequest, CorpusBuilder, CorpusManifest,
    EcebBenchmark, EcebRun, GlyphRenderer, evaluate_eceb, serve_jsonl, verify,
};

#[derive(Debug, Parser)]
#[command(
    name = "symgliph",
    version,
    about = "Compile source-verifiable AI context under an explicit token budget"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build `.symglyph/manifest.json` and `.symglyph/glyph.svg`.
    Build {
        /// Corpus file or directory.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Include hidden files and directories in the corpus.
        #[arg(long)]
        include_hidden: bool,
        /// Do not read `.gitignore`, `.ignore`, or global Git ignores.
        #[arg(long)]
        no_ignore: bool,
        /// Output directory. Defaults to `<root>/.symglyph`.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Verify a saved manifest against the current corpus.
    Verify {
        /// Corpus file or directory.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to verify. Defaults to `<root>/.symglyph/manifest.json`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
    },
    /// List addressable semantic nodes from a saved manifest.
    Inspect {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to inspect. Defaults to `<root>/.symglyph/manifest.json`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
        /// Only show nodes of this semantic kind.
        #[arg(short, long)]
        kind: Option<String>,
    },
    /// List resolved and unresolved semantic references.
    References {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to inspect. Defaults to `<root>/.symglyph/manifest.json`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
        /// Only show references of this relationship kind.
        #[arg(short, long)]
        kind: Option<String>,
        /// Show only references without an unambiguous corpus target.
        #[arg(short, long)]
        unresolved: bool,
    },
    /// Build a verified, token-budgeted prompt for an AI model.
    Pack {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to use. Defaults to `<root>/.symglyph/manifest.symglyph`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
        /// Natural-language or symbol-oriented retrieval query.
        #[arg(short, long)]
        query: String,
        /// Hard `o200k_base` token ceiling for the model prompt.
        #[arg(long, default_value_t = 4_000)]
        max_tokens: usize,
        /// Maximum number of verified source excerpts.
        #[arg(long, default_value_t = 12)]
        max_nodes: usize,
    },
    /// Expand verified context along a deterministic budget ladder.
    AdaptivePack {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to use. Defaults to `<root>/.symglyph/manifest.symglyph`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
        /// Natural-language or symbol-oriented retrieval query.
        #[arg(short, long)]
        query: String,
        /// First `o200k_base` token ceiling attempted.
        #[arg(long, default_value_t = 1_000)]
        min_tokens: usize,
        /// Hard `o200k_base` token ceiling across all rounds.
        #[arg(long, default_value_t = 8_000)]
        max_tokens: usize,
        /// Token-ceiling increase between rounds.
        #[arg(long, default_value_t = 1_000)]
        token_step: usize,
        /// First semantic-node ceiling attempted.
        #[arg(long, default_value_t = 4)]
        min_nodes: usize,
        /// Hard semantic-node ceiling across all rounds.
        #[arg(long, default_value_t = 16)]
        max_nodes: usize,
        /// Semantic-node increase between rounds.
        #[arg(long, default_value_t = 4)]
        node_step: usize,
        /// Required query-term coverage in basis points.
        #[arg(long, default_value_t = 5_000)]
        min_query_term_coverage_bps: u32,
        /// Required number of independently addressable evidence excerpts.
        #[arg(long, default_value_t = 2)]
        min_evidence: usize,
        /// Require every included evidence excerpt to be complete.
        #[arg(long)]
        require_untruncated_evidence: bool,
        /// Exit with status 2 unless the deterministic sufficiency estimator passes.
        #[arg(long)]
        require_sufficient: bool,
    },
    /// Prove token savings against a deterministic full-corpus baseline.
    ProveContext {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to use. Defaults to `<root>/.symglyph/manifest.symglyph`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
        /// Natural-language or symbol-oriented retrieval query.
        #[arg(short, long)]
        query: String,
        /// Hard `o200k_base` token ceiling for the model prompt.
        #[arg(long, default_value_t = 4_000)]
        max_tokens: usize,
        /// Maximum number of verified source excerpts.
        #[arg(long, default_value_t = 12)]
        max_nodes: usize,
        /// Fail when packed/full ratio exceeds this basis-point threshold.
        #[arg(long, default_value_t = 2_500)]
        max_ratio_bps: u32,
    },
    /// Serve context tools over newline-delimited JSON-RPC on stdin/stdout.
    Serve {
        /// Corpus directory containing `.symglyph/manifest.json`.
        #[arg(default_value = ".")]
        root: PathBuf,
        /// Manifest to use. Defaults to `<root>/.symglyph/manifest.symglyph`.
        #[arg(short, long)]
        manifest: Option<PathBuf>,
    },
    /// Evaluate a recorded run under the ECEB quality, policy, and budget gates.
    EvaluateEceb {
        /// ECEB benchmark definition.
        benchmark: PathBuf,
        /// Recorded baseline and compiled-context observations.
        run: PathBuf,
        /// Directory containing the immutable benchmark corpus.
        #[arg(long)]
        corpus: PathBuf,
        /// Optional report destination. Prints JSON to stdout when omitted.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match cli.command {
        Command::Build {
            root,
            include_hidden,
            no_ignore,
            output,
        } => build(&root, include_hidden, no_ignore, output),
        Command::Verify { root, manifest } => verify_command(&root, manifest),
        Command::Inspect {
            root,
            manifest,
            kind,
        } => inspect(&root, manifest, kind.as_deref()),
        Command::References {
            root,
            manifest,
            kind,
            unresolved,
        } => references(&root, manifest, kind.as_deref(), unresolved),
        Command::Pack {
            root,
            manifest,
            query,
            max_tokens,
            max_nodes,
        } => pack(&root, manifest, query, max_tokens, max_nodes),
        Command::AdaptivePack {
            root,
            manifest,
            query,
            min_tokens,
            max_tokens,
            token_step,
            min_nodes,
            max_nodes,
            node_step,
            min_query_term_coverage_bps,
            min_evidence,
            require_untruncated_evidence,
            require_sufficient,
        } => adaptive_pack(
            &root,
            manifest,
            &AdaptiveContextRequest {
                query,
                min_tokens,
                max_tokens,
                token_step,
                min_nodes,
                max_nodes,
                node_step,
                min_query_term_coverage_bps,
                min_evidence,
                require_untruncated_evidence,
            },
            require_sufficient,
        ),
        Command::ProveContext {
            root,
            manifest,
            query,
            max_tokens,
            max_nodes,
            max_ratio_bps,
        } => prove_context(&root, manifest, query, max_tokens, max_nodes, max_ratio_bps),
        Command::Serve { root, manifest } => serve(&root, manifest),
        Command::EvaluateEceb {
            benchmark,
            run,
            corpus,
            output,
        } => evaluate_eceb_command(&benchmark, &run, &corpus, output.as_deref()),
    }
}

type CliResult = Result<ExitCode, Box<dyn std::error::Error>>;

fn build(root: &Path, include_hidden: bool, no_ignore: bool, output: Option<PathBuf>) -> CliResult {
    let output = output.unwrap_or_else(|| root.join(".symglyph"));
    let manifest = CorpusBuilder::new(root)
        .include_hidden(include_hidden)
        .respect_ignore_files(!no_ignore)
        .build()?;
    let glyph = GlyphRenderer::default().render(&manifest);
    fs::create_dir_all(&output)?;
    fs::write(output.join("manifest.json"), manifest.to_pretty_json()?)?;
    fs::write(output.join("manifest.symglyph"), manifest.to_binary()?)?;
    fs::write(output.join("glyph.svg"), glyph)?;
    println!("{}", manifest.root);
    Ok(ExitCode::SUCCESS)
}

fn verify_command(root: &Path, manifest: Option<PathBuf>) -> CliResult {
    let manifest = read_manifest(root, manifest)?;
    let report = verify(root, &manifest)?;
    if report.verified {
        println!(
            "verified corpus={} semantics={}",
            report.actual_root, report.actual_semantic_root
        );
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!(
            "mismatch\n  corpus expected:    {}\n  corpus actual:      {}\n  semantics expected: {}\n  semantics actual:   {}",
            report.expected_root,
            report.actual_root,
            report.expected_semantic_root,
            report.actual_semantic_root
        );
        Ok(ExitCode::from(2))
    }
}

fn inspect(root: &Path, manifest: Option<PathBuf>, kind: Option<&str>) -> CliResult {
    let manifest = read_manifest(root, manifest)?;
    for node in manifest
        .semantics
        .nodes
        .iter()
        .filter(|node| kind.is_none_or(|kind| node.kind == kind))
    {
        println!(
            "{}\t{}:{}\t{}\t{}",
            node.kind,
            node.path,
            node.span.start_line,
            node.qualified_name,
            node.id.get(..12).unwrap_or(&node.id)
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn references(
    root: &Path,
    manifest: Option<PathBuf>,
    kind: Option<&str>,
    unresolved: bool,
) -> CliResult {
    let manifest = read_manifest(root, manifest)?;
    for reference in manifest.semantics.references.iter().filter(|reference| {
        kind.is_none_or(|kind| reference.kind == kind)
            && (!unresolved || reference.resolved_to.is_none())
    }) {
        let internal = reference
            .resolved_to
            .as_deref()
            .and_then(|id| manifest.semantics.node(id))
            .map(|node| node.qualified_name.as_str());
        let external;
        let resolution = if let Some(internal) = internal {
            internal
        } else if let Some(krate) = &reference.external_crate {
            external = format!("external:{krate}");
            &external
        } else {
            "?"
        };
        println!(
            "{}\t{}:{}\t{}\t→ {}",
            reference.kind, reference.path, reference.span.start_line, reference.target, resolution
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn pack(
    root: &Path,
    manifest: Option<PathBuf>,
    query: String,
    max_tokens: usize,
    max_nodes: usize,
) -> CliResult {
    let engine = context_engine(root, manifest)?;
    let packet = engine.pack(&ContextRequest {
        query,
        max_tokens,
        max_nodes,
    })?;
    println!("{}", serde_json::to_string_pretty(&packet)?);
    Ok(ExitCode::SUCCESS)
}

fn adaptive_pack(
    root: &Path,
    manifest: Option<PathBuf>,
    request: &AdaptiveContextRequest,
    require_sufficient: bool,
) -> CliResult {
    let engine = context_engine(root, manifest)?;
    let result = engine.pack_adaptive(request)?;
    let passed = result.estimated_sufficient;
    println!("{}", serde_json::to_string_pretty(&result)?);
    if require_sufficient && !passed {
        eprintln!(
            "adaptive context estimate failed after {} rounds: {:?}",
            result.rounds.len(),
            result.stop_reason
        );
        Ok(ExitCode::from(2))
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn prove_context(
    root: &Path,
    manifest: Option<PathBuf>,
    query: String,
    max_tokens: usize,
    max_nodes: usize,
    max_ratio_bps: u32,
) -> CliResult {
    let engine = context_engine(root, manifest)?;
    let proof = engine.prove(&ContextRequest {
        query,
        max_tokens,
        max_nodes,
    })?;
    let passed = proof.budget_satisfied
        && proof.evidence_count > 0
        && proof.packed_ratio_bps <= max_ratio_bps;
    println!("{}", serde_json::to_string_pretty(&proof)?);
    if passed {
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!(
            "context proof failed: budget_satisfied={} evidence_count={} ratio_bps={} threshold_bps={}",
            proof.budget_satisfied, proof.evidence_count, proof.packed_ratio_bps, max_ratio_bps
        );
        Ok(ExitCode::from(2))
    }
}

fn serve(root: &Path, manifest: Option<PathBuf>) -> CliResult {
    let engine = context_engine(root, manifest)?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    serve_jsonl(&engine, stdin.lock(), stdout.lock())?;
    Ok(ExitCode::SUCCESS)
}

fn evaluate_eceb_command(
    benchmark_path: &Path,
    run_path: &Path,
    corpus: &Path,
    output: Option<&Path>,
) -> CliResult {
    let benchmark: EcebBenchmark = serde_json::from_slice(&fs::read(benchmark_path)?)?;
    let run: EcebRun = serde_json::from_slice(&fs::read(run_path)?)?;
    benchmark.verify_corpus(corpus)?;
    let report = evaluate_eceb(&benchmark, &run)?;
    let encoded = serde_json::to_vec_pretty(&report)?;
    if let Some(path) = output {
        fs::write(path, &encoded)?;
    } else {
        println!("{}", String::from_utf8(encoded)?);
    }
    if report.passed {
        Ok(ExitCode::SUCCESS)
    } else {
        eprintln!(
            "ECEB failed: qualified_tasks={}/{}",
            report.qualified_tasks, report.total_tasks
        );
        Ok(ExitCode::from(2))
    }
}

fn context_engine(
    root: &Path,
    manifest: Option<PathBuf>,
) -> Result<ContextEngine, Box<dyn std::error::Error>> {
    let manifest = Arc::new(read_manifest(root, manifest)?);
    Ok(ContextEngine::new(root, manifest))
}

fn read_manifest(
    root: &Path,
    manifest: Option<PathBuf>,
) -> Result<CorpusManifest, Box<dyn std::error::Error>> {
    let path = manifest.unwrap_or_else(|| {
        let binary = root.join(".symglyph/manifest.symglyph");
        if binary.is_file() {
            binary
        } else {
            root.join(".symglyph/manifest.json")
        }
    });
    let artifact = fs::read(path)?;
    if artifact.starts_with(b"SYMGLYPH") {
        Ok(CorpusManifest::from_binary(&artifact)?)
    } else {
        Ok(CorpusManifest::from_json(&String::from_utf8(artifact)?)?)
    }
}
