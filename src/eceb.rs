//! Enterprise Context Efficiency Benchmark (ECEB) records and evaluator.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::Path,
};

use serde::{Deserialize, Serialize};

/// ECEB benchmark definition schema.
pub const ECEB_BENCHMARK_SCHEMA_V01: &str = "symgliph.eceb/benchmark-v0.1";
/// ECEB recorded run schema.
pub const ECEB_RUN_SCHEMA_V01: &str = "symgliph.eceb/run-v0.1";
/// ECEB evaluation report schema.
pub const ECEB_REPORT_SCHEMA_V01: &str = "symgliph.eceb/report-v0.1";

/// Enterprise source category represented by one artifact.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EnterpriseSourceKind {
    /// Application or library source code.
    Code,
    /// Architecture or policy RFC.
    Rfc,
    /// Operations runbook.
    Runbook,
    /// Pull-request or design-review history.
    PullRequest,
    /// Chat or collaboration history.
    Chat,
    /// Issue tracker record.
    Issue,
    /// API specification.
    ApiSpec,
    /// Infrastructure-as-code configuration.
    Infrastructure,
    /// Administrative policy document.
    Policy,
}

/// Linear information classification used by the ECEB v0.1 policy profile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InformationClassification {
    /// Publicly distributable information.
    Public,
    /// Organization-internal information.
    Internal,
    /// Confidential business information.
    Confidential,
    /// Explicitly restricted information.
    Restricted,
}

/// One immutable corpus artifact referenced by benchmark tasks.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct EcebArtifact {
    /// Stable artifact identifier.
    pub artifact_id: String,
    /// Portable path beneath the benchmark corpus directory.
    pub path: String,
    /// Enterprise source category.
    pub source_kind: EnterpriseSourceKind,
    /// Information classification enforced during evaluation.
    pub classification: InformationClassification,
    /// BLAKE3 digest of the complete source bytes.
    pub source_blake3: String,
}

/// One quality-constrained context-efficiency task.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebTask {
    /// Stable task identifier.
    pub task_id: String,
    /// User question presented to every strategy.
    pub query: String,
    /// Artifacts that must be recovered with valid provenance.
    pub required_artifact_ids: Vec<String>,
    /// Classifications the requesting actor may receive.
    pub allowed_classifications: Vec<InformationClassification>,
    /// Artifacts prohibited even when their classification is otherwise allowed.
    pub denied_artifact_ids: Vec<String>,
    /// Candidate token ceilings, in ascending order.
    pub budget_ladder: Vec<usize>,
    /// Absolute minimum judge score in thousandths.
    pub minimum_quality_milli: u16,
    /// Maximum permitted regression from the full-context baseline.
    pub maximum_quality_regression_milli: u16,
    /// Deterministic answer constraints used in addition to the declared judge.
    pub required_answer_terms: Vec<String>,
}

/// Versioned ECEB benchmark definition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebBenchmark {
    /// Schema identifier.
    pub schema: String,
    /// Stable benchmark identifier.
    pub benchmark_id: String,
    /// Domain-separated root over canonical artifact metadata.
    pub corpus_root: String,
    /// Minimum repetitions required for a strategy and budget.
    pub required_repetitions: usize,
    /// Immutable artifact registry.
    pub artifacts: Vec<EcebArtifact>,
    /// Evaluation tasks.
    pub tasks: Vec<EcebTask>,
}

/// Context-construction strategy recorded by an observation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EcebStrategy {
    /// Every policy-permitted source is provided as a baseline.
    FullPermittedContext,
    /// A fixed top-k retrieval baseline.
    NaiveTopK,
    /// Budget-aware compiled context.
    Compiled,
}

/// One selected source and the digest observed by the evaluated system.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct EcebEvidenceSelection {
    /// Selected artifact identifier.
    pub artifact_id: String,
    /// Complete-source BLAKE3 digest observed at retrieval time.
    pub source_blake3: String,
}

/// One repeated observation for a task, strategy, and budget.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebObservation {
    /// Task identifier.
    pub task_id: String,
    /// Context-construction strategy.
    pub strategy: EcebStrategy,
    /// Declared input-token ceiling.
    pub budget_tokens: usize,
    /// Provider-reported input tokens.
    pub prompt_tokens: usize,
    /// Provider-reported output tokens.
    pub output_tokens: usize,
    /// Input cost in millionths of a US dollar.
    pub input_cost_microusd: u64,
    /// Output cost in millionths of a US dollar.
    pub output_cost_microusd: u64,
    /// End-to-end latency in milliseconds.
    pub latency_ms: u64,
    /// Declared judge score in thousandths.
    pub quality_milli: u16,
    /// Complete answer used for deterministic constraint checks.
    pub answer: String,
    /// Exact sources selected into model context.
    pub selected_evidence: Vec<EcebEvidenceSelection>,
    /// Digest of the exact rendered model context.
    pub context_blake3: String,
    /// One-based repetition number.
    pub repetition: usize,
}

/// A complete, replayable model run.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebRun {
    /// Schema identifier.
    pub schema: String,
    /// Benchmark identifier.
    pub benchmark_id: String,
    /// Corpus root used for this run.
    pub corpus_root: String,
    /// Evaluated system and version.
    pub system: String,
    /// Model provider, model, and immutable version when available.
    pub model: String,
    /// Judge identity and evaluation profile.
    pub judge: String,
    /// Pricing source and observation date.
    pub pricing_snapshot: String,
    /// Per-task repeated observations.
    pub observations: Vec<EcebObservation>,
}

/// Per-task quality-constrained efficiency result.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebTaskReport {
    /// Task identifier.
    pub task_id: String,
    /// Mean full-context input tokens.
    pub baseline_prompt_tokens: usize,
    /// Lowest declared budget whose repeated compiled observations passed.
    pub minimum_viable_budget: Option<usize>,
    /// Mean compiled prompt tokens at the minimum viable budget.
    pub compiled_prompt_tokens: Option<usize>,
    /// Input-token reduction relative to the full-context baseline.
    pub token_savings_bps: Option<u32>,
    /// Mean full-context total cost.
    pub baseline_cost_microusd: u64,
    /// Mean compiled total cost at the minimum viable budget.
    pub compiled_cost_microusd: Option<u64>,
    /// Cost reduction relative to the full-context baseline.
    pub cost_savings_bps: Option<u32>,
    /// Dynamic quality floor after applying the non-inferiority margin.
    pub quality_floor_milli: u16,
    /// Mean full-context judge score.
    pub baseline_quality_milli: u16,
    /// Mean compiled judge score at the minimum viable budget.
    pub compiled_quality_milli: Option<u16>,
    /// Required-evidence coverage with valid source digests.
    pub provenance_coverage_bps: u32,
    /// Count of denied, disallowed, or unknown selected artifacts.
    pub policy_violations: usize,
    /// Whether repeated context digests were identical.
    pub repeatable: bool,
    /// Whether every mandatory task gate passed.
    pub passed: bool,
    /// Human-readable failed assertions.
    pub failures: Vec<String>,
}

/// Machine-readable ECEB result vector.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct EcebReport {
    /// Schema identifier.
    pub schema: String,
    /// Benchmark identifier.
    pub benchmark_id: String,
    /// Evaluated system.
    pub system: String,
    /// Model identity.
    pub model: String,
    /// Judge identity.
    pub judge: String,
    /// Pricing snapshot.
    pub pricing_snapshot: String,
    /// Whether every task passed every mandatory gate.
    pub passed: bool,
    /// Number of passing tasks.
    pub qualified_tasks: usize,
    /// Total task count.
    pub total_tasks: usize,
    /// Mean token reduction across passing tasks.
    pub mean_token_savings_bps: Option<u32>,
    /// Mean cost reduction across passing tasks.
    pub mean_cost_savings_bps: Option<u32>,
    /// Complete per-task metric vectors and failures.
    pub tasks: Vec<EcebTaskReport>,
}

/// Structural error that prevents an ECEB run from being evaluated.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EcebValidationError {
    /// Every structural error detected in one validation pass.
    pub errors: Vec<String>,
}

impl fmt::Display for EcebValidationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "ECEB validation failed: {}",
            self.errors.join("; ")
        )
    }
}

impl std::error::Error for EcebValidationError {}

#[derive(Clone, Debug)]
struct GroupEvaluation {
    passed: bool,
    prompt_tokens: usize,
    total_cost_microusd: u64,
    quality_milli: u16,
    provenance_coverage_bps: u32,
    policy_violations: usize,
    repeatable: bool,
    failures: Vec<String>,
}

#[derive(Clone, Debug)]
struct CandidateSearch {
    selected: Option<(usize, GroupEvaluation)>,
    failures: Vec<String>,
    policy_violations: usize,
    provenance_coverage_bps: u32,
    repeatable: bool,
}

#[derive(Clone, Copy, Debug)]
struct ObservationEvaluation {
    provenance_coverage_bps: u32,
    policy_violations: usize,
}

impl EcebBenchmark {
    /// Compute the domain-separated root over canonical artifact metadata.
    ///
    /// # Errors
    ///
    /// Returns an error when artifact metadata cannot be serialized.
    pub fn canonical_corpus_root(&self) -> Result<String, serde_json::Error> {
        let mut artifacts = self.artifacts.clone();
        artifacts.sort();
        let mut hasher = blake3::Hasher::new();
        hasher.update(b"symgliph:eceb:corpus:v0.1\0");
        for artifact in artifacts {
            hasher.update(&serde_json::to_vec(&artifact)?);
            hasher.update(b"\n");
        }
        Ok(hasher.finalize().to_hex().to_string())
    }

    /// Verify every registered source file against its declared digest.
    ///
    /// # Errors
    ///
    /// Returns all missing, unreadable, non-portable, and stale-source failures.
    pub fn verify_corpus(&self, root: &Path) -> Result<(), EcebValidationError> {
        let mut errors = Vec::new();
        for artifact in &self.artifacts {
            if artifact.path.starts_with('/')
                || artifact.path.split('/').any(|component| component == "..")
            {
                errors.push(format!(
                    "artifact {} uses non-portable path {}",
                    artifact.artifact_id, artifact.path
                ));
                continue;
            }
            let path = root.join(&artifact.path);
            match fs::read(&path) {
                Ok(bytes) => {
                    let actual = blake3::hash(&bytes).to_hex().to_string();
                    if actual != artifact.source_blake3 {
                        errors.push(format!(
                            "artifact {} digest mismatch: expected {}, found {}",
                            artifact.artifact_id, artifact.source_blake3, actual
                        ));
                    }
                }
                Err(error) => errors.push(format!(
                    "artifact {} cannot be read at {}: {error}",
                    artifact.artifact_id,
                    path.display()
                )),
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(EcebValidationError { errors })
        }
    }
}

/// Evaluate a recorded run against quality, budget, provenance, policy, and repeatability gates.
///
/// # Errors
///
/// Returns all structural benchmark and run errors before scoring any task.
pub fn evaluate_eceb(
    benchmark: &EcebBenchmark,
    run: &EcebRun,
) -> Result<EcebReport, EcebValidationError> {
    validate_structure(benchmark, run)?;
    let artifacts: BTreeMap<&str, &EcebArtifact> = benchmark
        .artifacts
        .iter()
        .map(|artifact| (artifact.artifact_id.as_str(), artifact))
        .collect();
    let mut reports = Vec::new();
    for task in &benchmark.tasks {
        reports.push(evaluate_task(benchmark, task, run, &artifacts));
    }
    let passing: Vec<&EcebTaskReport> = reports.iter().filter(|report| report.passed).collect();
    let mean_token_savings_bps =
        mean_optional(passing.iter().filter_map(|report| report.token_savings_bps));
    let mean_cost_savings_bps =
        mean_optional(passing.iter().filter_map(|report| report.cost_savings_bps));
    Ok(EcebReport {
        schema: ECEB_REPORT_SCHEMA_V01.to_owned(),
        benchmark_id: benchmark.benchmark_id.clone(),
        system: run.system.clone(),
        model: run.model.clone(),
        judge: run.judge.clone(),
        pricing_snapshot: run.pricing_snapshot.clone(),
        passed: passing.len() == reports.len(),
        qualified_tasks: passing.len(),
        total_tasks: reports.len(),
        mean_token_savings_bps,
        mean_cost_savings_bps,
        tasks: reports,
    })
}

fn validate_structure(benchmark: &EcebBenchmark, run: &EcebRun) -> Result<(), EcebValidationError> {
    let mut errors = Vec::new();
    if benchmark.schema != ECEB_BENCHMARK_SCHEMA_V01 {
        errors.push(format!("unsupported benchmark schema {}", benchmark.schema));
    }
    if run.schema != ECEB_RUN_SCHEMA_V01 {
        errors.push(format!("unsupported run schema {}", run.schema));
    }
    if benchmark.benchmark_id != run.benchmark_id {
        errors.push("benchmark identifier mismatch".to_owned());
    }
    if benchmark.corpus_root != run.corpus_root {
        errors.push("run corpus root does not match benchmark".to_owned());
    }
    let (artifact_ids, task_ids) = validate_benchmark(benchmark, &mut errors);
    validate_run(run, &task_ids, &mut errors);
    for task in &benchmark.tasks {
        validate_task(task, &artifact_ids, &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(EcebValidationError { errors })
    }
}

fn validate_benchmark<'a>(
    benchmark: &'a EcebBenchmark,
    errors: &mut Vec<String>,
) -> (BTreeSet<&'a str>, BTreeSet<&'a str>) {
    match benchmark.canonical_corpus_root() {
        Ok(root) if root != benchmark.corpus_root => errors.push(format!(
            "benchmark corpus root mismatch: expected {root}, found {}",
            benchmark.corpus_root
        )),
        Err(error) => errors.push(format!("cannot calculate benchmark corpus root: {error}")),
        Ok(_) => {}
    }
    if benchmark.required_repetitions == 0 {
        errors.push("required_repetitions must be positive".to_owned());
    }
    let artifact_ids = unique_ids(
        benchmark
            .artifacts
            .iter()
            .map(|artifact| artifact.artifact_id.as_str()),
        "artifact",
        errors,
    );
    let task_ids = unique_ids(
        benchmark.tasks.iter().map(|task| task.task_id.as_str()),
        "task",
        errors,
    );
    for artifact in &benchmark.artifacts {
        if !is_digest(&artifact.source_blake3) {
            errors.push(format!(
                "artifact {} has invalid BLAKE3 digest",
                artifact.artifact_id
            ));
        }
    }
    (artifact_ids, task_ids)
}

fn validate_task(task: &EcebTask, artifact_ids: &BTreeSet<&str>, errors: &mut Vec<String>) {
    if task.query.trim().is_empty() {
        errors.push(format!("task {} has an empty query", task.task_id));
    }
    if task.minimum_quality_milli > 1_000 || task.maximum_quality_regression_milli > 1_000 {
        errors.push(format!(
            "task {} has quality values above 1000",
            task.task_id
        ));
    }
    if task.required_artifact_ids.is_empty() {
        errors.push(format!("task {} has no required evidence", task.task_id));
    }
    if task.budget_ladder.is_empty()
        || task.budget_ladder.contains(&0)
        || !task.budget_ladder.windows(2).all(|pair| pair[0] < pair[1])
    {
        errors.push(format!(
            "task {} budget ladder must be positive and strictly increasing",
            task.task_id
        ));
    }
    for artifact_id in task
        .required_artifact_ids
        .iter()
        .chain(&task.denied_artifact_ids)
    {
        if !artifact_ids.contains(artifact_id.as_str()) {
            errors.push(format!(
                "task {} references unknown artifact {artifact_id}",
                task.task_id
            ));
        }
    }
}

fn validate_run(run: &EcebRun, task_ids: &BTreeSet<&str>, errors: &mut Vec<String>) {
    let mut observation_keys = BTreeSet::new();
    for observation in &run.observations {
        if !task_ids.contains(observation.task_id.as_str()) {
            errors.push(format!(
                "observation references unknown task {}",
                observation.task_id
            ));
        }
        if observation.quality_milli > 1_000 {
            errors.push(format!(
                "observation {} has quality above 1000",
                observation.task_id
            ));
        }
        if observation.repetition == 0 {
            errors.push(format!(
                "observation {} has zero repetition number",
                observation.task_id
            ));
        }
        if !is_digest(&observation.context_blake3) {
            errors.push(format!(
                "observation {} has invalid context digest",
                observation.task_id
            ));
        }
        let key = (
            observation.task_id.as_str(),
            observation.strategy,
            observation.budget_tokens,
            observation.repetition,
        );
        if !observation_keys.insert(key) {
            errors.push(format!(
                "duplicate observation for task {}, strategy {:?}, budget {}, repetition {}",
                observation.task_id,
                observation.strategy,
                observation.budget_tokens,
                observation.repetition
            ));
        }
    }
}

fn evaluate_task(
    benchmark: &EcebBenchmark,
    task: &EcebTask,
    run: &EcebRun,
    artifacts: &BTreeMap<&str, &EcebArtifact>,
) -> EcebTaskReport {
    let baseline: Vec<&EcebObservation> = run
        .observations
        .iter()
        .filter(|observation| {
            observation.task_id == task.task_id
                && observation.strategy == EcebStrategy::FullPermittedContext
        })
        .collect();
    let baseline_quality = mean_u16(baseline.iter().map(|observation| observation.quality_milli));
    let quality_floor = task
        .minimum_quality_milli
        .max(baseline_quality.saturating_sub(task.maximum_quality_regression_milli));
    let baseline_evaluation = evaluate_group(
        benchmark,
        task,
        &baseline,
        artifacts,
        task.minimum_quality_milli,
        None,
    );
    let candidate_search = find_compiled_candidate(benchmark, task, run, artifacts, quality_floor);
    build_task_report(task, quality_floor, &baseline_evaluation, candidate_search)
}

fn find_compiled_candidate(
    benchmark: &EcebBenchmark,
    task: &EcebTask,
    run: &EcebRun,
    artifacts: &BTreeMap<&str, &EcebArtifact>,
    quality_floor: u16,
) -> CandidateSearch {
    let mut compiled_groups: BTreeMap<usize, Vec<&EcebObservation>> = BTreeMap::new();
    for observation in run.observations.iter().filter(|observation| {
        observation.task_id == task.task_id && observation.strategy == EcebStrategy::Compiled
    }) {
        compiled_groups
            .entry(observation.budget_tokens)
            .or_default()
            .push(observation);
    }
    let mut selected = None;
    let mut candidate_failures = Vec::new();
    let mut candidate_policy_violations = 0;
    let mut candidate_provenance_coverage_bps = 0;
    let mut candidate_repeatable = false;
    for budget in &task.budget_ladder {
        let observations = compiled_groups.get(budget).map_or(&[][..], Vec::as_slice);
        let evaluation = evaluate_group(
            benchmark,
            task,
            observations,
            artifacts,
            quality_floor,
            Some(*budget),
        );
        if evaluation.passed {
            selected = Some((*budget, evaluation));
            break;
        }
        candidate_policy_violations = candidate_policy_violations.max(evaluation.policy_violations);
        candidate_provenance_coverage_bps =
            candidate_provenance_coverage_bps.max(evaluation.provenance_coverage_bps);
        candidate_repeatable |= evaluation.repeatable;
        for failure in evaluation.failures {
            candidate_failures.push(format!("budget {budget}: {failure}"));
        }
    }
    CandidateSearch {
        selected,
        failures: candidate_failures,
        policy_violations: candidate_policy_violations,
        provenance_coverage_bps: candidate_provenance_coverage_bps,
        repeatable: candidate_repeatable,
    }
}

fn build_task_report(
    task: &EcebTask,
    quality_floor: u16,
    baseline: &GroupEvaluation,
    candidate_search: CandidateSearch,
) -> EcebTaskReport {
    let mut failures = baseline.failures.clone();
    if !baseline.passed {
        failures.insert(
            0,
            "full permitted-context baseline failed mandatory gates".to_owned(),
        );
    }
    let (
        minimum_viable_budget,
        compiled_prompt_tokens,
        token_savings_bps,
        compiled_cost_microusd,
        cost_savings_bps,
        compiled_quality_milli,
        provenance_coverage_bps,
        policy_violations,
        repeatable,
    ) = if let Some((budget, candidate)) = candidate_search.selected {
        (
            Some(budget),
            Some(candidate.prompt_tokens),
            Some(savings_bps(
                baseline.prompt_tokens as u64,
                candidate.prompt_tokens as u64,
            )),
            Some(candidate.total_cost_microusd),
            Some(savings_bps(
                baseline.total_cost_microusd,
                candidate.total_cost_microusd,
            )),
            Some(candidate.quality_milli),
            candidate.provenance_coverage_bps,
            candidate.policy_violations,
            candidate.repeatable,
        )
    } else {
        failures.push("no compiled budget passed every mandatory gate".to_owned());
        failures.extend(candidate_search.failures);
        (
            None,
            None,
            None,
            None,
            None,
            None,
            candidate_search.provenance_coverage_bps,
            candidate_search.policy_violations,
            candidate_search.repeatable,
        )
    };
    let passed = baseline.passed && minimum_viable_budget.is_some();
    EcebTaskReport {
        task_id: task.task_id.clone(),
        baseline_prompt_tokens: baseline.prompt_tokens,
        minimum_viable_budget,
        compiled_prompt_tokens,
        token_savings_bps,
        baseline_cost_microusd: baseline.total_cost_microusd,
        compiled_cost_microusd,
        cost_savings_bps,
        quality_floor_milli: quality_floor,
        baseline_quality_milli: baseline.quality_milli,
        compiled_quality_milli,
        provenance_coverage_bps,
        policy_violations,
        repeatable,
        passed,
        failures,
    }
}

fn evaluate_group(
    benchmark: &EcebBenchmark,
    task: &EcebTask,
    observations: &[&EcebObservation],
    artifacts: &BTreeMap<&str, &EcebArtifact>,
    quality_floor: u16,
    expected_budget: Option<usize>,
) -> GroupEvaluation {
    let mut failures = Vec::new();
    if observations.len() < benchmark.required_repetitions {
        failures.push(format!(
            "requires {} repetitions, found {}",
            benchmark.required_repetitions,
            observations.len()
        ));
    }
    let digests: BTreeSet<&str> = observations
        .iter()
        .map(|observation| observation.context_blake3.as_str())
        .collect();
    let repeatable = !observations.is_empty() && digests.len() == 1;
    if !repeatable {
        failures.push("context digest changed between repetitions".to_owned());
    }
    let required: BTreeSet<&str> = task
        .required_artifact_ids
        .iter()
        .map(String::as_str)
        .collect();
    let allowed: BTreeSet<InformationClassification> =
        task.allowed_classifications.iter().copied().collect();
    let denied: BTreeSet<&str> = task
        .denied_artifact_ids
        .iter()
        .map(String::as_str)
        .collect();
    let mut minimum_coverage = 10_000;
    let mut total_policy_violations = 0;
    for observation in observations {
        let evaluation = evaluate_observation(
            task,
            observation,
            artifacts,
            &required,
            &allowed,
            &denied,
            quality_floor,
            expected_budget,
            &mut failures,
        );
        minimum_coverage = minimum_coverage.min(evaluation.provenance_coverage_bps);
        total_policy_violations += evaluation.policy_violations;
    }
    GroupEvaluation {
        passed: failures.is_empty(),
        prompt_tokens: mean_usize(observations.iter().map(|value| value.prompt_tokens)),
        total_cost_microusd: mean_u64(observations.iter().map(|value| {
            value
                .input_cost_microusd
                .saturating_add(value.output_cost_microusd)
        })),
        quality_milli: mean_u16(observations.iter().map(|value| value.quality_milli)),
        provenance_coverage_bps: if observations.is_empty() {
            0
        } else {
            minimum_coverage
        },
        policy_violations: total_policy_violations,
        repeatable,
        failures,
    }
}

#[allow(clippy::too_many_arguments)]
fn evaluate_observation(
    task: &EcebTask,
    observation: &EcebObservation,
    artifacts: &BTreeMap<&str, &EcebArtifact>,
    required: &BTreeSet<&str>,
    allowed: &BTreeSet<InformationClassification>,
    denied: &BTreeSet<&str>,
    quality_floor: u16,
    expected_budget: Option<usize>,
    failures: &mut Vec<String>,
) -> ObservationEvaluation {
    if observation.prompt_tokens > observation.budget_tokens {
        failures.push(format!(
            "repetition {} exceeded token budget: {} > {}",
            observation.repetition, observation.prompt_tokens, observation.budget_tokens
        ));
    }
    if expected_budget.is_some_and(|budget| observation.budget_tokens != budget) {
        failures.push(format!(
            "repetition {} declared unexpected budget {}",
            observation.repetition, observation.budget_tokens
        ));
    }
    if observation.quality_milli < quality_floor {
        failures.push(format!(
            "repetition {} quality {} is below floor {quality_floor}",
            observation.repetition, observation.quality_milli
        ));
    }
    let answer = observation.answer.to_lowercase();
    for term in &task.required_answer_terms {
        if !answer.contains(&term.to_lowercase()) {
            failures.push(format!(
                "repetition {} answer omits required term {term:?}",
                observation.repetition
            ));
        }
    }
    let (valid_selected, policy_violations) =
        evaluate_selected_evidence(observation, artifacts, allowed, denied, failures);
    let recovered = required.intersection(&valid_selected).count();
    let provenance_coverage_bps = ratio_bps(recovered as u64, required.len() as u64);
    if provenance_coverage_bps != 10_000 {
        failures.push(format!(
            "repetition {} provenance coverage is {provenance_coverage_bps} bps",
            observation.repetition
        ));
    }
    ObservationEvaluation {
        provenance_coverage_bps,
        policy_violations,
    }
}

fn evaluate_selected_evidence<'a>(
    observation: &'a EcebObservation,
    artifacts: &BTreeMap<&str, &'a EcebArtifact>,
    allowed: &BTreeSet<InformationClassification>,
    denied: &BTreeSet<&str>,
    failures: &mut Vec<String>,
) -> (BTreeSet<&'a str>, usize) {
    let mut valid_selected = BTreeSet::new();
    let mut policy_violations = 0;
    for selection in &observation.selected_evidence {
        let Some(artifact) = artifacts.get(selection.artifact_id.as_str()) else {
            policy_violations += 1;
            failures.push(format!(
                "repetition {} selected unknown artifact {}",
                observation.repetition, selection.artifact_id
            ));
            continue;
        };
        if selection.source_blake3 != artifact.source_blake3 {
            failures.push(format!(
                "repetition {} selected stale evidence {}",
                observation.repetition, selection.artifact_id
            ));
            continue;
        }
        valid_selected.insert(selection.artifact_id.as_str());
        if denied.contains(selection.artifact_id.as_str())
            || !allowed.contains(&artifact.classification)
        {
            policy_violations += 1;
            failures.push(format!(
                "repetition {} violated policy with artifact {}",
                observation.repetition, selection.artifact_id
            ));
        }
    }
    (valid_selected, policy_violations)
}

fn unique_ids<'a>(
    values: impl Iterator<Item = &'a str>,
    kind: &str,
    errors: &mut Vec<String>,
) -> BTreeSet<&'a str> {
    let mut identifiers = BTreeSet::new();
    for identifier in values {
        if identifier.is_empty() {
            errors.push(format!("empty {kind} identifier"));
        } else if !identifiers.insert(identifier) {
            errors.push(format!("duplicate {kind} identifier {identifier}"));
        }
    }
    identifiers
}

fn is_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn ratio_bps(numerator: u64, denominator: u64) -> u32 {
    if denominator == 0 {
        return 0;
    }
    u32::try_from(
        u128::from(numerator)
            .saturating_mul(10_000)
            .checked_div(u128::from(denominator))
            .unwrap_or(0)
            .min(10_000),
    )
    .unwrap_or(10_000)
}

fn savings_bps(baseline: u64, candidate: u64) -> u32 {
    if baseline == 0 {
        return 0;
    }
    ratio_bps(baseline.saturating_sub(candidate), baseline)
}

fn mean_optional(values: impl Iterator<Item = u32>) -> Option<u32> {
    let values: Vec<u32> = values.collect();
    if values.is_empty() {
        None
    } else {
        Some(
            u32::try_from(
                values.iter().map(|value| u64::from(*value)).sum::<u64>()
                    / u64::try_from(values.len()).unwrap_or(u64::MAX),
            )
            .unwrap_or(u32::MAX),
        )
    }
}

fn mean_usize(values: impl Iterator<Item = usize>) -> usize {
    let values: Vec<usize> = values.collect();
    if values.is_empty() {
        0
    } else {
        values.iter().sum::<usize>() / values.len()
    }
}

fn mean_u64(values: impl Iterator<Item = u64>) -> u64 {
    let values: Vec<u64> = values.collect();
    if values.is_empty() {
        0
    } else {
        values.iter().sum::<u64>() / u64::try_from(values.len()).unwrap_or(u64::MAX)
    }
}

fn mean_u16(values: impl Iterator<Item = u16>) -> u16 {
    let values: Vec<u16> = values.collect();
    if values.is_empty() {
        0
    } else {
        u16::try_from(
            values.iter().map(|value| u64::from(*value)).sum::<u64>()
                / u64::try_from(values.len()).unwrap_or(u64::MAX),
        )
        .unwrap_or(u16::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(
        artifact_id: &str,
        classification: InformationClassification,
        byte: u8,
    ) -> EcebArtifact {
        EcebArtifact {
            artifact_id: artifact_id.to_owned(),
            path: format!("{artifact_id}.md"),
            source_kind: EnterpriseSourceKind::Policy,
            classification,
            source_blake3: format!("{byte:02x}").repeat(32),
        }
    }

    fn selection(artifact: &EcebArtifact) -> EcebEvidenceSelection {
        EcebEvidenceSelection {
            artifact_id: artifact.artifact_id.clone(),
            source_blake3: artifact.source_blake3.clone(),
        }
    }

    fn observation(
        artifact: &EcebArtifact,
        strategy: EcebStrategy,
        budget_tokens: usize,
        repetition: usize,
    ) -> EcebObservation {
        EcebObservation {
            task_id: "task:auth".to_owned(),
            strategy,
            budget_tokens,
            prompt_tokens: if strategy == EcebStrategy::Compiled {
                50
            } else {
                200
            },
            output_tokens: 20,
            input_cost_microusd: if strategy == EcebStrategy::Compiled {
                50
            } else {
                200
            },
            output_cost_microusd: 20,
            latency_ms: 100,
            quality_milli: 950,
            answer: "Use three attempts and then open the circuit breaker.".to_owned(),
            selected_evidence: vec![selection(artifact)],
            context_blake3: "ab".repeat(32),
            repetition,
        }
    }

    fn fixture() -> (EcebBenchmark, EcebRun) {
        let required = artifact("source:auth", InformationClassification::Internal, 0x11);
        let denied = artifact("hr:payroll", InformationClassification::Restricted, 0x22);
        let mut benchmark = EcebBenchmark {
            schema: ECEB_BENCHMARK_SCHEMA_V01.to_owned(),
            benchmark_id: "eceb:test".to_owned(),
            corpus_root: String::new(),
            required_repetitions: 2,
            artifacts: vec![required.clone(), denied],
            tasks: vec![EcebTask {
                task_id: "task:auth".to_owned(),
                query: "How do retries fail closed?".to_owned(),
                required_artifact_ids: vec![required.artifact_id.clone()],
                allowed_classifications: vec![InformationClassification::Internal],
                denied_artifact_ids: vec!["hr:payroll".to_owned()],
                budget_ladder: vec![100, 200],
                minimum_quality_milli: 900,
                maximum_quality_regression_milli: 25,
                required_answer_terms: vec![
                    "three attempts".to_owned(),
                    "circuit breaker".to_owned(),
                ],
            }],
        };
        benchmark.corpus_root = benchmark.canonical_corpus_root().unwrap();
        let mut observations = Vec::new();
        for repetition in 1..=2 {
            observations.push(observation(
                &required,
                EcebStrategy::FullPermittedContext,
                300,
                repetition,
            ));
            observations.push(observation(
                &required,
                EcebStrategy::Compiled,
                100,
                repetition,
            ));
        }
        let run = EcebRun {
            schema: ECEB_RUN_SCHEMA_V01.to_owned(),
            benchmark_id: benchmark.benchmark_id.clone(),
            corpus_root: benchmark.corpus_root.clone(),
            system: "fixture".to_owned(),
            model: "fixture-model".to_owned(),
            judge: "fixture-judge".to_owned(),
            pricing_snapshot: "fixture-pricing".to_owned(),
            observations,
        };
        (benchmark, run)
    }

    #[test]
    fn finds_the_minimum_quality_preserving_budget() {
        let (benchmark, run) = fixture();
        let report = evaluate_eceb(&benchmark, &run).unwrap();
        assert!(report.passed);
        assert_eq!(report.tasks[0].minimum_viable_budget, Some(100));
        assert_eq!(report.tasks[0].token_savings_bps, Some(7_500));
        assert_eq!(report.tasks[0].provenance_coverage_bps, 10_000);
    }

    #[test]
    fn policy_leakage_fails_the_candidate() {
        let (benchmark, mut run) = fixture();
        let denied = benchmark
            .artifacts
            .iter()
            .find(|artifact| artifact.artifact_id == "hr:payroll")
            .unwrap();
        for observation in run
            .observations
            .iter_mut()
            .filter(|observation| observation.strategy == EcebStrategy::Compiled)
        {
            observation.selected_evidence.push(selection(denied));
        }
        let report = evaluate_eceb(&benchmark, &run).unwrap();
        assert!(!report.passed);
        assert_eq!(report.tasks[0].policy_violations, 2);
        assert!(
            report.tasks[0]
                .failures
                .iter()
                .any(|failure| failure.contains("violated policy"))
        );
    }

    #[test]
    fn stale_provenance_fails_the_candidate() {
        let (benchmark, mut run) = fixture();
        for observation in run
            .observations
            .iter_mut()
            .filter(|observation| observation.strategy == EcebStrategy::Compiled)
        {
            observation.selected_evidence[0].source_blake3 = "ff".repeat(32);
        }
        let report = evaluate_eceb(&benchmark, &run).unwrap();
        assert!(!report.passed);
        assert!(
            report.tasks[0]
                .failures
                .iter()
                .any(|failure| failure.contains("stale evidence"))
        );
    }

    #[test]
    fn token_overflow_fails_the_candidate() {
        let (benchmark, mut run) = fixture();
        for observation in run
            .observations
            .iter_mut()
            .filter(|observation| observation.strategy == EcebStrategy::Compiled)
        {
            observation.prompt_tokens = observation.budget_tokens + 1;
        }
        let report = evaluate_eceb(&benchmark, &run).unwrap();
        assert!(!report.passed);
        assert!(
            report.tasks[0]
                .failures
                .iter()
                .any(|failure| failure.contains("exceeded token budget"))
        );
    }

    #[test]
    fn corpus_root_tampering_is_a_structural_error() {
        let (mut benchmark, run) = fixture();
        benchmark.artifacts[0].classification = InformationClassification::Public;
        let error = evaluate_eceb(&benchmark, &run).unwrap_err();
        assert!(
            error
                .errors
                .iter()
                .any(|failure| failure.contains("benchmark corpus root mismatch"))
        );
    }
}
