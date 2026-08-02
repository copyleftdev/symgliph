//! Reproducible synthetic scale benchmark for Symgliph.

use std::{
    fs::{self, File},
    hint::black_box,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use symgliph::{CorpusBuilder, CorpusManifest};

const DEFAULT_LINES: u64 = 1_000_000;
const DEFAULT_FILES: u64 = 100;
const QUERY_ITERATIONS: u64 = 100_000;

#[derive(Debug)]
struct Options {
    lines: u64,
    files: u64,
    workspace: Option<PathBuf>,
    keep: bool,
}

#[derive(Debug, Serialize)]
struct ScaleReport {
    requested_source_lines: u64,
    generated_files: u64,
    corpus_lines: u64,
    corpus_bytes: u64,
    semantic_nodes: u64,
    semantic_edges: u64,
    semantic_references: u64,
    resolved_references: u64,
    unresolved_references: u64,
    external_references: u64,
    generation_ms: u128,
    build_ms: u128,
    lines_per_second: u64,
    json_encode_ms: u128,
    json_bytes: usize,
    binary_encode_ms: u128,
    binary_bytes: usize,
    binary_decode_ms: u128,
    index_build_ms: u128,
    query_iterations: u64,
    name_query_mean_ns: u128,
    id_query_mean_ns: u128,
    corpus_root: String,
    semantic_root: String,
}

struct Workspace {
    path: PathBuf,
    remove_on_drop: bool,
}

impl Drop for Workspace {
    fn drop(&mut self) {
        if self.remove_on_drop {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn main() -> ExitCode {
    match parse_options().and_then(run) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        },
        Err(error) => fail(error.as_ref()),
    }
}

fn fail(error: &dyn std::error::Error) -> ExitCode {
    eprintln!("scale benchmark failed: {error}");
    ExitCode::FAILURE
}

fn parse_options() -> Result<Options, Box<dyn std::error::Error>> {
    let mut options = Options {
        lines: DEFAULT_LINES,
        files: DEFAULT_FILES,
        workspace: None,
        keep: false,
    };
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--lines" => options.lines = next_number(&mut arguments, "--lines")?,
            "--files" => options.files = next_number(&mut arguments, "--files")?,
            "--workspace" => {
                options.workspace = Some(PathBuf::from(next_value(&mut arguments, "--workspace")?));
            }
            "--keep" => options.keep = true,
            "--help" | "-h" => {
                println!(
                    "Usage: symgliph-scale [--lines N] [--files N] [--workspace PATH] [--keep]"
                );
                std::process::exit(0);
            }
            unknown => return Err(format!("unknown argument: {unknown}").into()),
        }
    }
    if options.files == 0 || options.lines < options.files.saturating_mul(4) {
        return Err("lines must provide at least four lines per nonzero file".into());
    }
    Ok(options)
}

fn next_number(
    arguments: &mut impl Iterator<Item = String>,
    option: &str,
) -> Result<u64, Box<dyn std::error::Error>> {
    Ok(next_value(arguments, option)?.parse()?)
}

fn next_value(
    arguments: &mut impl Iterator<Item = String>,
    option: &str,
) -> Result<String, Box<dyn std::error::Error>> {
    arguments
        .next()
        .ok_or_else(|| format!("{option} requires a value").into())
}

fn run(options: Options) -> Result<ScaleReport, Box<dyn std::error::Error>> {
    let workspace = create_workspace(options.workspace, options.keep)?;
    eprintln!(
        "generating {} Rust lines across {} files in {}",
        options.lines,
        options.files,
        workspace.path.display()
    );
    let started = Instant::now();
    generate_corpus(&workspace.path, options.lines, options.files)?;
    let generation_ms = started.elapsed().as_millis();

    eprintln!("building semantic graph");
    let started = Instant::now();
    let manifest = CorpusBuilder::new(&workspace.path)
        .discover_cargo(false)
        .build()?;
    let build_ms = started.elapsed().as_millis();
    let lines_per_second = rate(options.lines, build_ms);

    eprintln!("encoding readable and compact artifacts");
    let started = Instant::now();
    let json = manifest.to_pretty_json()?;
    let json_encode_ms = started.elapsed().as_millis();
    let json_bytes = json.len();
    drop(json);

    let started = Instant::now();
    let binary = manifest.to_binary()?;
    let binary_encode_ms = started.elapsed().as_millis();
    let binary_bytes = binary.len();
    let corpus_root = manifest.root.clone();
    let semantic_root = manifest.semantics.root.clone();
    let corpus_lines = manifest.summary.lines;
    let corpus_bytes = manifest.summary.bytes;
    let semantic_nodes = manifest.semantics.summary.nodes;
    let semantic_edges = manifest.semantics.summary.edges;
    let semantic_references = manifest.semantics.summary.references;
    let resolved_references = manifest.semantics.summary.resolved_references;
    let unresolved_references = manifest.semantics.summary.unresolved_references;
    let external_references = manifest.semantics.summary.external_references;
    if corpus_lines != options.lines {
        return Err(format!(
            "generated {} lines but manifest counted {corpus_lines}",
            options.lines
        )
        .into());
    }
    drop(manifest);

    let started = Instant::now();
    let manifest = CorpusManifest::from_binary(&binary)?;
    let binary_decode_ms = started.elapsed().as_millis();
    if manifest.root != corpus_root || manifest.semantics.root != semantic_root {
        return Err("binary round-trip changed an artifact root".into());
    }
    drop(binary);

    eprintln!("measuring indexed queries");
    let (index_build_ms, name_query_mean_ns, id_query_mean_ns) = measure_queries(&manifest)?;

    Ok(ScaleReport {
        requested_source_lines: options.lines,
        generated_files: options.files,
        corpus_lines,
        corpus_bytes,
        semantic_nodes,
        semantic_edges,
        semantic_references,
        resolved_references,
        unresolved_references,
        external_references,
        generation_ms,
        build_ms,
        lines_per_second,
        json_encode_ms,
        json_bytes,
        binary_encode_ms,
        binary_bytes,
        binary_decode_ms,
        index_build_ms,
        query_iterations: QUERY_ITERATIONS,
        name_query_mean_ns,
        id_query_mean_ns,
        corpus_root,
        semantic_root,
    })
}

fn measure_queries(
    manifest: &CorpusManifest,
) -> Result<(u128, u128, u128), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let index = manifest.semantics.index();
    let index_build_ms = started.elapsed().as_millis();
    let query_nodes: Vec<_> = manifest
        .semantics
        .nodes
        .iter()
        .filter(|node| node.kind == "function" && node.name != "drive")
        .take(10_000)
        .collect();
    if query_nodes.is_empty() {
        return Err("generated graph contains no queryable functions".into());
    }

    let started = Instant::now();
    for iteration in 0..QUERY_ITERATIONS {
        let slot = usize::try_from(iteration).unwrap_or_default() % query_nodes.len();
        let node = query_nodes[slot];
        black_box(index.named(&node.name));
    }
    let name_query_mean_ns = started.elapsed().as_nanos() / u128::from(QUERY_ITERATIONS);

    let started = Instant::now();
    for iteration in 0..QUERY_ITERATIONS {
        let slot = usize::try_from(iteration).unwrap_or_default() % query_nodes.len();
        let node = query_nodes[slot];
        black_box(manifest.semantics.node(&node.id));
    }
    let id_query_mean_ns = started.elapsed().as_nanos() / u128::from(QUERY_ITERATIONS);
    Ok((index_build_ms, name_query_mean_ns, id_query_mean_ns))
}

fn create_workspace(
    requested: Option<PathBuf>,
    keep: bool,
) -> Result<Workspace, Box<dyn std::error::Error>> {
    let path = requested.unwrap_or_else(|| {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        std::env::temp_dir().join(format!("symgliph-scale-{}-{nonce}", std::process::id()))
    });
    fs::create_dir_all(&path)?;
    Ok(Workspace {
        remove_on_drop: !keep,
        path,
    })
}

fn generate_corpus(root: &Path, lines: u64, files: u64) -> std::io::Result<()> {
    let source = root.join("src");
    fs::create_dir_all(&source)?;
    let base = lines / files;
    let remainder = lines % files;
    for file_index in 0..files {
        let file_lines = base + u64::from(file_index < remainder);
        let path = source.join(format!("generated_{file_index:04}.rs"));
        generate_file(&path, file_index, file_lines)?;
    }
    Ok(())
}

fn generate_file(path: &Path, file_index: u64, lines: u64) -> std::io::Result<()> {
    let mut output = BufWriter::new(File::create(path)?);
    let definitions = (lines - 2) / 2;
    let calls = lines - definitions - 2;
    for symbol in 0..definitions {
        writeln!(output, "pub fn f_{file_index:04}_{symbol:05}() {{}}")?;
    }
    writeln!(output, "pub fn drive() {{")?;
    for call in 0..calls {
        writeln!(output, "    f_{file_index:04}_{:05}();", call % definitions)?;
    }
    writeln!(output, "}}")?;
    output.flush()
}

fn rate(lines: u64, milliseconds: u128) -> u64 {
    let rate = u128::from(lines)
        .saturating_mul(1_000)
        .checked_div(milliseconds)
        .unwrap_or(u128::from(lines));
    u64::try_from(rate).unwrap_or(u64::MAX)
}
