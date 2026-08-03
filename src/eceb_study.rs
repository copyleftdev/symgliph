//! Reproducible multi-strategy studies built on top of ECEB.
//!
//! The normative ECEB evaluator answers whether one recorded context strategy
//! satisfies its quality and policy gates. This module addresses a different
//! question: how several retrieval strategies compare on the same pinned tasks.
//! It intentionally scores objective evidence localization separately from any
//! model or judge score.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{AdaptiveContextRound, AdaptiveStopReason};

/// Schema identifier for a pinned public study suite.
pub const ECEB_STUDY_SUITE_SCHEMA_V01: &str = "symgliph.eceb/study-suite-v0.1";
/// Schema identifier for recorded retrieval observations.
pub const ECEB_STUDY_RUN_SCHEMA_V01: &str = "symgliph.eceb/study-run-v0.1";
/// Schema identifier for a comparative study report.
pub const ECEB_STUDY_REPORT_SCHEMA_V01: &str = "symgliph.eceb/study-report-v0.1";

/// Immutable provenance for the upstream task collection.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudySource {
    /// Human-readable source name.
    pub name: String,
    /// Canonical source URL.
    pub url: String,
    /// Immutable source revision.
    pub revision: String,
    /// Dataset license expression recorded by the publisher.
    pub license: String,
}

/// One real-world repository task and its objective evidence labels.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyTask {
    /// Stable upstream task identifier.
    pub task_id: String,
    /// GitHub `owner/repository` identifier.
    pub repository: String,
    /// Immutable repository revision before the gold change.
    pub base_commit: String,
    /// Pull request URL from which the task was derived.
    pub pull_request_url: String,
    /// Issue URLs resolved by the pull request.
    pub issue_urls: Vec<String>,
    /// Issue-grounded query presented to every strategy.
    pub query: String,
    /// Repository-relative files touched by the published fix patch.
    pub gold_paths: Vec<String>,
    /// Declared sampling strata such as `single_file`, `multi_file`, or `docs`.
    pub strata: Vec<String>,
}

/// Versioned public study definition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudySuite {
    /// Schema identifier.
    pub schema: String,
    /// Stable suite identifier.
    pub suite_id: String,
    /// Upstream dataset provenance.
    pub source: StudySource,
    /// Reproducible sampling description.
    pub selection_protocol: String,
    /// Required observations per task and strategy.
    pub required_repetitions: usize,
    /// Pinned tasks in stable order.
    pub tasks: Vec<StudyTask>,
}

/// Context strategies compared by the study profile.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyStrategy {
    /// Every supported text file at the pinned revision.
    FullContext,
    /// Chunked BM25 retrieval with a fixed token budget.
    LexicalBm25,
    /// Chunk embeddings ranked by cosine similarity.
    EmbeddingCosine,
    /// Symgliph lexical seeds plus verified semantic-graph expansion.
    SymgliphCompiled,
    /// Symgliph compiled context expanded along a deterministic sufficiency ladder.
    SymgliphAdaptive,
}

impl StudyStrategy {
    /// Stable strategy name used in reports and filenames.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FullContext => "full_context",
            Self::LexicalBm25 => "lexical_bm25",
            Self::EmbeddingCosine => "embedding_cosine",
            Self::SymgliphCompiled => "symgliph_compiled",
            Self::SymgliphAdaptive => "symgliph_adaptive",
        }
    }
}

/// Adaptive expansion trace attached to one study observation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyAdaptiveTrace {
    /// Why the adaptive compiler stopped.
    pub stop_reason: AdaptiveStopReason,
    /// One-based selected round.
    pub selected_round: usize,
    /// Whether the built-in deterministic estimator passed.
    pub estimated_sufficient: bool,
    /// Complete token/node ladder attempted for this task.
    pub rounds: Vec<AdaptiveContextRound>,
}

/// Provider usage attached to an optional model-localization observation.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyModelUsage {
    /// Requested and provider-routed model identity.
    pub model: String,
    /// Native provider input tokens.
    pub input_tokens: u64,
    /// Native provider output tokens.
    pub output_tokens: u64,
    /// Provider-reported total cost in micro-US-dollars.
    pub cost_microusd: u64,
    /// End-to-end answer latency in milliseconds.
    pub latency_ms: u64,
}

/// One deterministic retrieval result for one task and strategy.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyObservation {
    /// Task identifier from the suite.
    pub task_id: String,
    /// Context strategy used for this observation.
    pub strategy: StudyStrategy,
    /// One-based repetition number.
    pub repetition: usize,
    /// Symgliph corpus root for the pinned repository checkout.
    pub corpus_root: String,
    /// BLAKE3 digest of the exact rendered context.
    pub context_blake3: String,
    /// Local `o200k_base` token count of the rendered context.
    pub prompt_tokens: usize,
    /// Evidence paths in retrieval rank order, deduplicated by first occurrence.
    pub selected_paths: Vec<String>,
    /// Context-construction latency in milliseconds.
    pub retrieval_ms: u64,
    /// Provider-native tokens spent constructing retrieval context, such as embeddings.
    #[serde(default)]
    pub retrieval_input_tokens: u64,
    /// Retrieval-only provider cost in micro-US-dollars.
    #[serde(default)]
    pub retrieval_cost_microusd: u64,
    /// Optional adaptive expansion trace for an adaptive strategy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adaptive_trace: Option<StudyAdaptiveTrace>,
    /// Optional model-predicted files, separate from retrieval evidence.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub predicted_paths: Vec<String>,
    /// Optional provider usage for the localization layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_usage: Option<StudyModelUsage>,
}

/// Recorded observations for one strategy configuration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyRun {
    /// Schema identifier.
    pub schema: String,
    /// Suite identifier.
    pub suite_id: String,
    /// Strategy shared by every observation.
    pub strategy: StudyStrategy,
    /// Exact implementation and parameter description.
    pub configuration: BTreeMap<String, String>,
    /// Per-task repeated observations.
    pub observations: Vec<StudyObservation>,
}

#[derive(Clone, Copy, Debug)]
struct AdaptiveStudyPolicy {
    min_tokens: usize,
    max_tokens: usize,
    token_step: usize,
    min_nodes: usize,
    max_nodes: usize,
    node_step: usize,
    min_query_term_coverage_bps: u32,
    min_evidence: usize,
    require_untruncated_evidence: bool,
}

/// Closed interval over a mean metric, in basis points.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct BootstrapInterval {
    /// Observed arithmetic mean.
    pub mean_bps: u32,
    /// Lower percentile bound.
    pub low_bps: u32,
    /// Upper percentile bound.
    pub high_bps: u32,
    /// Number of deterministic bootstrap resamples.
    pub resamples: usize,
}

/// Objective task-level retrieval and optional localization metrics.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyTaskMetrics {
    /// Task identifier.
    pub task_id: String,
    /// Mean local prompt tokens across repetitions.
    pub prompt_tokens: usize,
    /// Prompt-token reduction against full context.
    pub token_savings_bps: u32,
    /// Fraction of gold paths present in retrieved evidence.
    pub evidence_recall_bps: u32,
    /// Fraction of retrieved paths that are gold paths.
    pub evidence_precision_bps: u32,
    /// Reciprocal rank of the first relevant evidence path.
    pub reciprocal_rank_bps: u32,
    /// Whether every gold path was retrieved.
    pub complete_evidence: bool,
    /// Optional model file-localization recall.
    pub localization_recall_bps: Option<u32>,
    /// Optional model file-localization precision.
    pub localization_precision_bps: Option<u32>,
    /// Whether context identity was stable across repetitions.
    pub repeatable: bool,
}

/// Aggregate metrics for one strategy.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyStrategyReport {
    /// Strategy being reported.
    pub strategy: StudyStrategy,
    /// Exact run configuration.
    pub configuration: BTreeMap<String, String>,
    /// Tasks with enough valid repetitions.
    pub qualified_tasks: usize,
    /// Total tasks in the suite.
    pub total_tasks: usize,
    /// Mean input-token reduction and its paired bootstrap interval.
    pub token_savings: BootstrapInterval,
    /// Mean evidence recall and its bootstrap interval.
    pub evidence_recall: BootstrapInterval,
    /// Mean evidence precision.
    pub mean_evidence_precision_bps: u32,
    /// Mean reciprocal rank.
    pub mean_reciprocal_rank_bps: u32,
    /// Fraction of tasks with complete gold evidence.
    pub complete_evidence_rate_bps: u32,
    /// Mean optional model-localization recall.
    pub mean_localization_recall_bps: Option<u32>,
    /// Mean optional model-localization precision.
    pub mean_localization_precision_bps: Option<u32>,
    /// Mean retrieval-construction latency in milliseconds.
    pub mean_retrieval_ms: u64,
    /// Mean provider-native retrieval input tokens per task.
    pub mean_retrieval_input_tokens: u64,
    /// Mean retrieval-only provider cost per task in micro-US-dollars.
    pub mean_retrieval_cost_microusd: u64,
    /// Total retrieval-only provider cost across all observations.
    pub total_retrieval_cost_microusd: u64,
    /// Total optional localization-model cost across all observations.
    pub total_localization_cost_microusd: u64,
    /// Complete per-task metric vectors.
    pub tasks: Vec<StudyTaskMetrics>,
    /// Structural or coverage failures that prevent a final claim.
    pub failures: Vec<String>,
}

/// Comparative report over all supplied strategy runs.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct StudyReport {
    /// Schema identifier.
    pub schema: String,
    /// Suite identifier.
    pub suite_id: String,
    /// Whether every strategy covers every task with stable repetitions.
    pub passed: bool,
    /// Deterministic bootstrap seed description.
    pub uncertainty_method: String,
    /// Reports ordered by strategy.
    pub strategies: Vec<StudyStrategyReport>,
    /// Matrix-level failures.
    pub failures: Vec<String>,
}

/// Validate and compare recorded strategy runs against a pinned study suite.
///
/// The full-context run supplies the paired token denominator. Retrieval and
/// localization metrics always use exact repository-relative path equality.
///
/// # Errors
///
/// Returns every structural error found before any aggregate claim is emitted.
pub fn evaluate_study(suite: &StudySuite, runs: &[StudyRun]) -> Result<StudyReport, Vec<String>> {
    let mut errors = validate_study(suite, runs);
    if !errors.is_empty() {
        return Err(errors);
    }
    let tasks: BTreeMap<&str, &StudyTask> = suite
        .tasks
        .iter()
        .map(|task| (task.task_id.as_str(), task))
        .collect();
    let Some(full) = runs
        .iter()
        .find(|run| run.strategy == StudyStrategy::FullContext)
    else {
        return Err(vec!["a full_context run is required".to_owned()]);
    };
    let full_tokens = mean_tokens_by_task(full);
    let mut strategies = Vec::new();
    for run in runs {
        strategies.push(evaluate_run(suite, run, &tasks, &full_tokens));
    }
    strategies.sort_by_key(|report| report.strategy);
    for report in &strategies {
        errors.extend(
            report
                .failures
                .iter()
                .map(|failure| format!("{}: {failure}", report.strategy.as_str())),
        );
    }
    Ok(StudyReport {
        schema: ECEB_STUDY_REPORT_SCHEMA_V01.to_owned(),
        suite_id: suite.suite_id.clone(),
        passed: errors.is_empty(),
        uncertainty_method: "10,000 deterministic paired task bootstrap resamples; BLAKE3-derived indices; percentile 95% interval".to_owned(),
        strategies,
        failures: errors,
    })
}

fn validate_study(suite: &StudySuite, runs: &[StudyRun]) -> Vec<String> {
    let mut errors = Vec::new();
    if suite.schema != ECEB_STUDY_SUITE_SCHEMA_V01 {
        errors.push(format!("unsupported suite schema {}", suite.schema));
    }
    if suite.required_repetitions == 0 {
        errors.push("required_repetitions must be positive".to_owned());
    }
    let mut task_ids = BTreeSet::new();
    for task in &suite.tasks {
        if !task_ids.insert(task.task_id.as_str()) {
            errors.push(format!("duplicate task {}", task.task_id));
        }
        if task.gold_paths.is_empty() {
            errors.push(format!("task {} has no gold paths", task.task_id));
        }
        if task.query.trim().is_empty() {
            errors.push(format!("task {} has an empty query", task.task_id));
        }
        if !is_digest(&task.base_commit) {
            errors.push(format!("task {} has invalid base commit", task.task_id));
        }
    }
    let mut strategies = BTreeSet::new();
    for run in runs {
        if run.schema != ECEB_STUDY_RUN_SCHEMA_V01 {
            errors.push(format!("unsupported run schema {}", run.schema));
        }
        if run.suite_id != suite.suite_id {
            errors.push(format!("{} run suite mismatch", run.strategy.as_str()));
        }
        if !strategies.insert(run.strategy) {
            errors.push(format!("duplicate {} run", run.strategy.as_str()));
        }
        let adaptive_policy = adaptive_policy_for_run(run, &mut errors);
        let mut keys = BTreeSet::new();
        for observation in &run.observations {
            if observation.strategy != run.strategy {
                errors.push(format!(
                    "observation {} strategy differs from its run",
                    observation.task_id
                ));
            }
            if !task_ids.contains(observation.task_id.as_str()) {
                errors.push(format!(
                    "observation references unknown task {}",
                    observation.task_id
                ));
            }
            if observation.repetition == 0 {
                errors.push(format!(
                    "observation {} has repetition zero",
                    observation.task_id
                ));
            }
            if !keys.insert((observation.task_id.as_str(), observation.repetition)) {
                errors.push(format!(
                    "duplicate observation {} repetition {}",
                    observation.task_id, observation.repetition
                ));
            }
            if !is_digest(&observation.corpus_root) || !is_digest(&observation.context_blake3) {
                errors.push(format!(
                    "observation {} has invalid digest",
                    observation.task_id
                ));
            }
            if has_duplicates(&observation.selected_paths) {
                errors.push(format!(
                    "observation {} selected paths are not deduplicated",
                    observation.task_id
                ));
            }
            match (run.strategy, &observation.adaptive_trace) {
                (StudyStrategy::SymgliphAdaptive, Some(trace)) => {
                    validate_adaptive_trace(
                        observation,
                        trace,
                        adaptive_policy.as_ref(),
                        &mut errors,
                    );
                }
                (StudyStrategy::SymgliphAdaptive, None) => errors.push(format!(
                    "adaptive observation {} has no expansion trace",
                    observation.task_id
                )),
                (_, Some(_)) => errors.push(format!(
                    "non-adaptive observation {} contains an adaptive trace",
                    observation.task_id
                )),
                (_, None) => {}
            }
        }
    }
    if !strategies.contains(&StudyStrategy::FullContext) {
        errors.push("a full_context run is required".to_owned());
    }
    errors
}

fn adaptive_policy_for_run(
    run: &StudyRun,
    errors: &mut Vec<String>,
) -> Option<AdaptiveStudyPolicy> {
    (run.strategy == StudyStrategy::SymgliphAdaptive)
        .then(|| parse_adaptive_policy(&run.configuration, errors))
        .flatten()
}

fn parse_adaptive_policy(
    configuration: &BTreeMap<String, String>,
    errors: &mut Vec<String>,
) -> Option<AdaptiveStudyPolicy> {
    let initial_errors = errors.len();
    let min_tokens = parse_configuration(configuration, "adaptive_min_tokens", errors)?;
    let max_tokens = parse_configuration(configuration, "budget_tokens", errors)?;
    let token_step = parse_configuration(configuration, "adaptive_token_step", errors)?;
    let min_nodes = parse_configuration(configuration, "adaptive_min_nodes", errors)?;
    let max_nodes = parse_configuration(configuration, "top_k", errors)?;
    let node_step = parse_configuration(configuration, "adaptive_node_step", errors)?;
    let min_query_term_coverage_bps = parse_configuration(
        configuration,
        "adaptive_min_query_term_coverage_bps",
        errors,
    )?;
    let min_evidence = parse_configuration(configuration, "adaptive_min_evidence", errors)?;
    let require_untruncated_evidence = parse_configuration(
        configuration,
        "adaptive_require_untruncated_evidence",
        errors,
    )?;
    if min_tokens == 0 || min_tokens > max_tokens || token_step == 0 {
        errors.push("adaptive run has invalid token ladder configuration".to_owned());
    }
    if min_nodes == 0 || min_nodes > max_nodes || node_step == 0 {
        errors.push("adaptive run has invalid node ladder configuration".to_owned());
    }
    if min_evidence == 0 || min_evidence > max_nodes {
        errors.push("adaptive run has invalid minimum evidence configuration".to_owned());
    }
    if min_query_term_coverage_bps > 10_000 {
        errors.push("adaptive run has invalid query-term threshold".to_owned());
    }
    if errors.len() != initial_errors {
        return None;
    }
    Some(AdaptiveStudyPolicy {
        min_tokens,
        max_tokens,
        token_step,
        min_nodes,
        max_nodes,
        node_step,
        min_query_term_coverage_bps,
        min_evidence,
        require_untruncated_evidence,
    })
}

fn parse_configuration<T: std::str::FromStr>(
    configuration: &BTreeMap<String, String>,
    key: &str,
    errors: &mut Vec<String>,
) -> Option<T> {
    let Some(value) = configuration.get(key) else {
        errors.push(format!("adaptive run configuration is missing {key}"));
        return None;
    };
    if let Ok(value) = value.parse() {
        Some(value)
    } else {
        errors.push(format!("adaptive run configuration has invalid {key}"));
        None
    }
}

fn validate_adaptive_trace(
    observation: &StudyObservation,
    trace: &StudyAdaptiveTrace,
    policy: Option<&AdaptiveStudyPolicy>,
    errors: &mut Vec<String>,
) {
    let label = format!("adaptive observation {}", observation.task_id);
    if trace.rounds.is_empty() {
        errors.push(format!("{label} has no rounds"));
        return;
    }
    if trace.selected_round != trace.rounds.len() {
        errors.push(format!(
            "{label} selected round {} does not equal final round {}",
            trace.selected_round,
            trace.rounds.len()
        ));
    }
    let query_terms = &trace.rounds[0].sufficiency.query_terms;
    for (index, round) in trace.rounds.iter().enumerate() {
        if &round.sufficiency.query_terms != query_terms {
            errors.push(format!(
                "{label} round {} changed the query-term set",
                round.round
            ));
        }
        validate_adaptive_round(
            &label,
            index,
            round,
            trace.rounds.get(index + 1),
            policy,
            errors,
        );
    }
    let final_round = trace.rounds.last().expect("checked non-empty");
    if final_round.prompt_tokens != observation.prompt_tokens
        || final_round.context_blake3 != observation.context_blake3
    {
        errors.push(format!(
            "{label} final round does not match the recorded context"
        ));
    }
    if final_round.selected_paths != observation.selected_paths {
        errors.push(format!(
            "{label} final paths do not match the recorded evidence"
        ));
    }
    if final_round.sufficiency.estimated_sufficient != trace.estimated_sufficient {
        errors.push(format!(
            "{label} final sufficiency does not match its trace summary"
        ));
    }
    match trace.stop_reason {
        AdaptiveStopReason::EstimatedSufficient if !trace.estimated_sufficient => errors.push(
            format!("{label} claims estimated sufficiency but its estimator failed"),
        ),
        AdaptiveStopReason::CandidateExhausted
            if trace.estimated_sufficient || final_round.truncated =>
        {
            errors.push(format!("{label} has an inconsistent exhaustion stop"));
        }
        AdaptiveStopReason::HardLimitReached
            if trace.estimated_sufficient || !final_round.truncated =>
        {
            errors.push(format!("{label} has an inconsistent hard-limit stop"));
        }
        _ => {}
    }
    if trace.stop_reason == AdaptiveStopReason::HardLimitReached
        && policy.is_some_and(|policy| {
            final_round.max_tokens != policy.max_tokens || final_round.max_nodes != policy.max_nodes
        })
    {
        errors.push(format!(
            "{label} claims a hard limit before reaching both configured maxima"
        ));
    }
}

fn validate_adaptive_round(
    label: &str,
    index: usize,
    round: &AdaptiveContextRound,
    next: Option<&AdaptiveContextRound>,
    policy: Option<&AdaptiveStudyPolicy>,
    errors: &mut Vec<String>,
) {
    if round.round != index + 1 {
        errors.push(format!("{label} has non-sequential round numbers"));
    }
    if round.prompt_tokens > round.max_tokens {
        errors.push(format!(
            "{label} round {} exceeds its token ceiling",
            round.round
        ));
    }
    if round.new_evidence_count > round.evidence_count {
        errors.push(format!(
            "{label} round {} reports more new than total evidence",
            round.round
        ));
    }
    if has_duplicates(&round.selected_paths) {
        errors.push(format!(
            "{label} round {} selected paths are not deduplicated",
            round.round
        ));
    }
    if round.evidence_count != round.sufficiency.evidence_count {
        errors.push(format!(
            "{label} round {} evidence counts disagree",
            round.round
        ));
    }
    if !is_digest(&round.context_blake3) {
        errors.push(format!(
            "{label} round {} has an invalid context digest",
            round.round
        ));
    }
    let coverage = ratio_bps(
        round.sufficiency.matched_query_terms.len(),
        round.sufficiency.query_terms.len(),
    );
    if coverage != round.sufficiency.query_term_coverage_bps {
        errors.push(format!(
            "{label} round {} has inconsistent query-term coverage",
            round.round
        ));
    }
    let query_terms: BTreeSet<_> = round.sufficiency.query_terms.iter().collect();
    let matched_terms: BTreeSet<_> = round.sufficiency.matched_query_terms.iter().collect();
    let missing_terms: BTreeSet<_> = round.sufficiency.missing_query_terms.iter().collect();
    if !matched_terms.is_disjoint(&missing_terms)
        || matched_terms
            .union(&missing_terms)
            .copied()
            .collect::<BTreeSet<_>>()
            != query_terms
    {
        errors.push(format!(
            "{label} round {} has an inconsistent query-term partition",
            round.round
        ));
    }
    if let Some(policy) = policy {
        validate_adaptive_round_against_policy(label, index, round, next, policy, errors);
    }
    if next.is_some() && round.sufficiency.estimated_sufficient {
        errors.push(format!(
            "{label} continued after round {} was estimated sufficient",
            round.round
        ));
    }
    if let Some(next) = next {
        let expands = next.max_tokens >= round.max_tokens
            && next.max_nodes >= round.max_nodes
            && (next.max_tokens > round.max_tokens || next.max_nodes > round.max_nodes);
        if !expands {
            errors.push(format!(
                "{label} does not use a strictly expanding ladder after round {}",
                round.round
            ));
        }
    }
}

fn validate_adaptive_round_against_policy(
    label: &str,
    index: usize,
    round: &AdaptiveContextRound,
    next: Option<&AdaptiveContextRound>,
    policy: &AdaptiveStudyPolicy,
    errors: &mut Vec<String>,
) {
    if round.max_tokens > policy.max_tokens || round.max_nodes > policy.max_nodes {
        errors.push(format!(
            "{label} round {} exceeds its configured adaptive maxima",
            round.round
        ));
    }
    if index == 0 && (round.max_tokens < policy.min_tokens || round.max_nodes != policy.min_nodes) {
        errors.push(format!(
            "{label} does not start at its configured adaptive minima"
        ));
    }
    if let Some(next) = next {
        let expected_tokens = round
            .max_tokens
            .saturating_add(policy.token_step)
            .min(policy.max_tokens);
        let expected_nodes = round
            .max_nodes
            .saturating_add(policy.node_step)
            .min(policy.max_nodes);
        if next.max_tokens != expected_tokens || next.max_nodes != expected_nodes {
            errors.push(format!(
                "{label} round {} does not follow the configured ladder",
                round.round
            ));
        }
    }
    let expected_sufficient = round.sufficiency.query_term_coverage_bps
        >= policy.min_query_term_coverage_bps
        && round.evidence_count >= policy.min_evidence
        && (!policy.require_untruncated_evidence
            || round.sufficiency.truncated_evidence_count == 0);
    if round.sufficiency.estimated_sufficient != expected_sufficient {
        errors.push(format!(
            "{label} round {} has a sufficiency result inconsistent with its policy",
            round.round
        ));
    }
    if round.sufficiency.failures.is_empty() != expected_sufficient {
        errors.push(format!(
            "{label} round {} has failures inconsistent with its sufficiency result",
            round.round
        ));
    }
}

fn evaluate_run(
    suite: &StudySuite,
    run: &StudyRun,
    tasks: &BTreeMap<&str, &StudyTask>,
    full_tokens: &BTreeMap<&str, usize>,
) -> StudyStrategyReport {
    let mut grouped: BTreeMap<&str, Vec<&StudyObservation>> = BTreeMap::new();
    for observation in &run.observations {
        grouped
            .entry(observation.task_id.as_str())
            .or_default()
            .push(observation);
    }
    let mut failures = Vec::new();
    let mut metrics = Vec::new();
    for task in &suite.tasks {
        let observations = grouped
            .get(task.task_id.as_str())
            .map_or(&[][..], Vec::as_slice);
        if observations.len() < suite.required_repetitions {
            failures.push(format!(
                "task {} requires {} repetitions, found {}",
                task.task_id,
                suite.required_repetitions,
                observations.len()
            ));
            continue;
        }
        let baseline = full_tokens.get(task.task_id.as_str()).copied().unwrap_or(0);
        metrics.push(task_metrics(
            tasks[task.task_id.as_str()],
            observations,
            baseline,
        ));
    }
    let token_values: Vec<u32> = metrics
        .iter()
        .map(|metric| metric.token_savings_bps)
        .collect();
    let recall_values: Vec<u32> = metrics
        .iter()
        .map(|metric| metric.evidence_recall_bps)
        .collect();
    StudyStrategyReport {
        strategy: run.strategy,
        configuration: run.configuration.clone(),
        qualified_tasks: metrics.len(),
        total_tasks: suite.tasks.len(),
        token_savings: bootstrap_interval(&token_values, run.strategy, b"tokens"),
        evidence_recall: bootstrap_interval(&recall_values, run.strategy, b"recall"),
        mean_evidence_precision_bps: mean_u32(
            metrics.iter().map(|metric| metric.evidence_precision_bps),
        ),
        mean_reciprocal_rank_bps: mean_u32(metrics.iter().map(|metric| metric.reciprocal_rank_bps)),
        complete_evidence_rate_bps: ratio_bps(
            metrics
                .iter()
                .filter(|metric| metric.complete_evidence)
                .count(),
            metrics.len(),
        ),
        mean_localization_recall_bps: mean_optional(
            metrics
                .iter()
                .filter_map(|metric| metric.localization_recall_bps),
        ),
        mean_localization_precision_bps: mean_optional(
            metrics
                .iter()
                .filter_map(|metric| metric.localization_precision_bps),
        ),
        mean_retrieval_ms: mean_u64(
            run.observations
                .iter()
                .map(|observation| observation.retrieval_ms),
        ),
        mean_retrieval_input_tokens: mean_u64(
            run.observations
                .iter()
                .map(|observation| observation.retrieval_input_tokens),
        ),
        mean_retrieval_cost_microusd: mean_u64(
            run.observations
                .iter()
                .map(|observation| observation.retrieval_cost_microusd),
        ),
        total_retrieval_cost_microusd: run
            .observations
            .iter()
            .map(|observation| observation.retrieval_cost_microusd)
            .sum(),
        total_localization_cost_microusd: run
            .observations
            .iter()
            .filter_map(|observation| observation.model_usage.as_ref())
            .map(|usage| usage.cost_microusd)
            .sum(),
        tasks: metrics,
        failures,
    }
}

fn task_metrics(
    task: &StudyTask,
    observations: &[&StudyObservation],
    full_tokens: usize,
) -> StudyTaskMetrics {
    let prompt_tokens = mean_usize(observations.iter().map(|value| value.prompt_tokens));
    let evidence_recall = mean_u32(
        observations
            .iter()
            .map(|value| path_recall(&task.gold_paths, &value.selected_paths)),
    );
    let evidence_precision = mean_u32(
        observations
            .iter()
            .map(|value| path_precision(&task.gold_paths, &value.selected_paths)),
    );
    let reciprocal_rank = mean_u32(
        observations
            .iter()
            .map(|value| reciprocal_rank_bps(&task.gold_paths, &value.selected_paths)),
    );
    let localization_observations: Vec<_> = observations
        .iter()
        .filter(|value| value.model_usage.is_some())
        .copied()
        .collect();
    let digests: BTreeSet<&str> = observations
        .iter()
        .map(|value| value.context_blake3.as_str())
        .collect();
    StudyTaskMetrics {
        task_id: task.task_id.clone(),
        prompt_tokens,
        token_savings_bps: savings_bps(full_tokens, prompt_tokens),
        evidence_recall_bps: evidence_recall,
        evidence_precision_bps: evidence_precision,
        reciprocal_rank_bps: reciprocal_rank,
        complete_evidence: evidence_recall == 10_000,
        localization_recall_bps: (!localization_observations.is_empty()).then(|| {
            mean_u32(
                localization_observations
                    .iter()
                    .map(|value| path_recall(&task.gold_paths, &value.predicted_paths)),
            )
        }),
        localization_precision_bps: (!localization_observations.is_empty()).then(|| {
            mean_u32(
                localization_observations
                    .iter()
                    .map(|value| path_precision(&task.gold_paths, &value.predicted_paths)),
            )
        }),
        repeatable: digests.len() == 1,
    }
}

fn mean_tokens_by_task(run: &StudyRun) -> BTreeMap<&str, usize> {
    let mut grouped: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for observation in &run.observations {
        grouped
            .entry(observation.task_id.as_str())
            .or_default()
            .push(observation.prompt_tokens);
    }
    grouped
        .into_iter()
        .map(|(task, values)| (task, mean_usize(values.into_iter())))
        .collect()
}

fn path_recall(gold: &[String], selected: &[String]) -> u32 {
    let gold: BTreeSet<&str> = gold.iter().map(String::as_str).collect();
    let selected: BTreeSet<&str> = selected.iter().map(String::as_str).collect();
    ratio_bps(gold.intersection(&selected).count(), gold.len())
}

fn path_precision(gold: &[String], selected: &[String]) -> u32 {
    if selected.is_empty() {
        return 0;
    }
    let gold: BTreeSet<&str> = gold.iter().map(String::as_str).collect();
    let selected: BTreeSet<&str> = selected.iter().map(String::as_str).collect();
    ratio_bps(gold.intersection(&selected).count(), selected.len())
}

fn reciprocal_rank_bps(gold: &[String], selected: &[String]) -> u32 {
    let gold: BTreeSet<&str> = gold.iter().map(String::as_str).collect();
    selected
        .iter()
        .position(|path| gold.contains(path.as_str()))
        .and_then(|index| u32::try_from(10_000 / (index + 1)).ok())
        .unwrap_or(0)
}

fn bootstrap_interval(values: &[u32], strategy: StudyStrategy, metric: &[u8]) -> BootstrapInterval {
    const RESAMPLES: usize = 10_000;
    if values.is_empty() {
        return BootstrapInterval {
            mean_bps: 0,
            low_bps: 0,
            high_bps: 0,
            resamples: RESAMPLES,
        };
    }
    let mut means = Vec::with_capacity(RESAMPLES);
    for sample in 0..RESAMPLES {
        let mut sum = 0_u64;
        for draw in 0..values.len() {
            let mut hasher = blake3::Hasher::new();
            hasher.update(b"symgliph:eceb:bootstrap:v0.1\0");
            hasher.update(strategy.as_str().as_bytes());
            hasher.update(metric);
            hasher.update(&sample.to_le_bytes());
            hasher.update(&draw.to_le_bytes());
            let digest = hasher.finalize();
            let mut bytes = [0_u8; 8];
            bytes.copy_from_slice(&digest.as_bytes()[..8]);
            let index = usize::try_from(u64::from_le_bytes(bytes)).unwrap_or(0) % values.len();
            sum += u64::from(values[index]);
        }
        means.push(u32::try_from(sum / values.len() as u64).unwrap_or(u32::MAX));
    }
    means.sort_unstable();
    BootstrapInterval {
        mean_bps: mean_u32(values.iter().copied()),
        low_bps: means[RESAMPLES * 25 / 1_000],
        high_bps: means[RESAMPLES * 975 / 1_000],
        resamples: RESAMPLES,
    }
}

fn savings_bps(baseline: usize, candidate: usize) -> u32 {
    if baseline == 0 || candidate >= baseline {
        return 0;
    }
    ratio_bps(baseline - candidate, baseline)
}

fn ratio_bps(numerator: usize, denominator: usize) -> u32 {
    if denominator == 0 {
        return 0;
    }
    u32::try_from(
        (numerator as u128)
            .saturating_mul(10_000)
            .checked_div(denominator as u128)
            .unwrap_or(0)
            .min(10_000),
    )
    .unwrap_or(10_000)
}

fn mean_usize(values: impl Iterator<Item = usize>) -> usize {
    let values: Vec<usize> = values.collect();
    if values.is_empty() {
        return 0;
    }
    values.iter().sum::<usize>() / values.len()
}

fn mean_u32(values: impl Iterator<Item = u32>) -> u32 {
    let values: Vec<u32> = values.collect();
    if values.is_empty() {
        return 0;
    }
    u32::try_from(values.iter().map(|value| u64::from(*value)).sum::<u64>() / values.len() as u64)
        .unwrap_or(u32::MAX)
}

fn mean_u64(values: impl Iterator<Item = u64>) -> u64 {
    let values: Vec<u64> = values.collect();
    if values.is_empty() {
        return 0;
    }
    u64::try_from(
        values.iter().map(|value| u128::from(*value)).sum::<u128>() / values.len() as u128,
    )
    .unwrap_or(u64::MAX)
}

fn mean_optional(values: impl Iterator<Item = u32>) -> Option<u32> {
    let values: Vec<u32> = values.collect();
    (!values.is_empty()).then(|| mean_u32(values.into_iter()))
}

fn has_duplicates(values: &[String]) -> bool {
    let unique: BTreeSet<&str> = values.iter().map(String::as_str).collect();
    unique.len() != values.len()
}

fn is_digest(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
        || value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AdaptiveSufficiency;

    fn task() -> StudyTask {
        StudyTask {
            task_id: "task-1".to_owned(),
            repository: "owner/repo".to_owned(),
            base_commit: "a".repeat(40),
            pull_request_url: "https://example.test/pull/1".to_owned(),
            issue_urls: vec!["https://example.test/issues/1".to_owned()],
            query: "Where should this be fixed?".to_owned(),
            gold_paths: vec!["src/a.rs".to_owned(), "src/b.rs".to_owned()],
            strata: vec!["multi_file".to_owned()],
        }
    }

    fn observation(strategy: StudyStrategy, selected_paths: &[&str]) -> StudyObservation {
        StudyObservation {
            task_id: "task-1".to_owned(),
            strategy,
            repetition: 1,
            corpus_root: "b".repeat(64),
            context_blake3: "c".repeat(64),
            prompt_tokens: if strategy == StudyStrategy::FullContext {
                10_000
            } else {
                1_000
            },
            selected_paths: selected_paths.iter().map(ToString::to_string).collect(),
            retrieval_ms: 1,
            retrieval_input_tokens: 0,
            retrieval_cost_microusd: 0,
            adaptive_trace: None,
            predicted_paths: Vec::new(),
            model_usage: None,
        }
    }

    fn adaptive_configuration() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("adaptive_min_evidence".to_owned(), "2".to_owned()),
            ("adaptive_min_nodes".to_owned(), "2".to_owned()),
            (
                "adaptive_min_query_term_coverage_bps".to_owned(),
                "10000".to_owned(),
            ),
            ("adaptive_min_tokens".to_owned(), "1000".to_owned()),
            ("adaptive_node_step".to_owned(), "1".to_owned()),
            (
                "adaptive_require_untruncated_evidence".to_owned(),
                "false".to_owned(),
            ),
            ("adaptive_token_step".to_owned(), "1000".to_owned()),
            ("budget_tokens".to_owned(), "1000".to_owned()),
            ("top_k".to_owned(), "2".to_owned()),
        ])
    }

    #[test]
    fn reports_paired_token_and_retrieval_metrics() {
        let suite = StudySuite {
            schema: ECEB_STUDY_SUITE_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            source: StudySource {
                name: "source".to_owned(),
                url: "https://example.test".to_owned(),
                revision: "d".repeat(40),
                license: "CC0-1.0".to_owned(),
            },
            selection_protocol: "fixed".to_owned(),
            required_repetitions: 1,
            tasks: vec![task()],
        };
        let full = StudyRun {
            schema: ECEB_STUDY_RUN_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            strategy: StudyStrategy::FullContext,
            configuration: BTreeMap::new(),
            observations: vec![observation(
                StudyStrategy::FullContext,
                &["src/a.rs", "src/b.rs", "README.md"],
            )],
        };
        let lexical = StudyRun {
            schema: ECEB_STUDY_RUN_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            strategy: StudyStrategy::LexicalBm25,
            configuration: BTreeMap::new(),
            observations: vec![observation(
                StudyStrategy::LexicalBm25,
                &["src/b.rs", "README.md"],
            )],
        };
        let report = evaluate_study(&suite, &[full, lexical]).unwrap();
        let lexical = report
            .strategies
            .iter()
            .find(|value| value.strategy == StudyStrategy::LexicalBm25)
            .unwrap();
        assert_eq!(lexical.token_savings.mean_bps, 9_000);
        assert_eq!(lexical.evidence_recall.mean_bps, 5_000);
        assert_eq!(lexical.mean_evidence_precision_bps, 5_000);
        assert_eq!(lexical.mean_reciprocal_rank_bps, 10_000);
        assert!(!lexical.tasks[0].complete_evidence);
    }

    #[test]
    fn rejects_missing_full_context_and_duplicate_paths() {
        let suite = StudySuite {
            schema: ECEB_STUDY_SUITE_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            source: StudySource {
                name: "source".to_owned(),
                url: "https://example.test".to_owned(),
                revision: "d".repeat(40),
                license: "CC0-1.0".to_owned(),
            },
            selection_protocol: "fixed".to_owned(),
            required_repetitions: 1,
            tasks: vec![task()],
        };
        let run = StudyRun {
            schema: ECEB_STUDY_RUN_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            strategy: StudyStrategy::LexicalBm25,
            configuration: BTreeMap::new(),
            observations: vec![observation(
                StudyStrategy::LexicalBm25,
                &["src/a.rs", "src/a.rs"],
            )],
        };
        let errors = evaluate_study(&suite, &[run]).unwrap_err();
        assert!(errors.iter().any(|error| error.contains("full_context")));
        assert!(errors.iter().any(|error| error.contains("deduplicated")));
    }

    #[test]
    fn validates_adaptive_budget_ladder_provenance() {
        let suite = StudySuite {
            schema: ECEB_STUDY_SUITE_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            source: StudySource {
                name: "source".to_owned(),
                url: "https://example.test".to_owned(),
                revision: "d".repeat(40),
                license: "CC0-1.0".to_owned(),
            },
            selection_protocol: "fixed".to_owned(),
            required_repetitions: 1,
            tasks: vec![task()],
        };
        let full = StudyRun {
            schema: ECEB_STUDY_RUN_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            strategy: StudyStrategy::FullContext,
            configuration: BTreeMap::new(),
            observations: vec![observation(
                StudyStrategy::FullContext,
                &["src/a.rs", "src/b.rs"],
            )],
        };
        let mut adaptive_observation =
            observation(StudyStrategy::SymgliphAdaptive, &["src/a.rs", "src/b.rs"]);
        adaptive_observation.adaptive_trace = Some(StudyAdaptiveTrace {
            stop_reason: AdaptiveStopReason::EstimatedSufficient,
            selected_round: 1,
            estimated_sufficient: true,
            rounds: vec![AdaptiveContextRound {
                round: 1,
                max_tokens: 1_000,
                max_nodes: 2,
                prompt_tokens: 1_000,
                evidence_count: 2,
                new_evidence_count: 2,
                selected_paths: vec!["src/a.rs".to_owned(), "src/b.rs".to_owned()],
                truncated: false,
                context_blake3: "c".repeat(64),
                sufficiency: AdaptiveSufficiency {
                    query_terms: vec!["fixed".to_owned()],
                    matched_query_terms: vec!["fixed".to_owned()],
                    missing_query_terms: Vec::new(),
                    query_term_coverage_bps: 10_000,
                    evidence_count: 2,
                    truncated_evidence_count: 0,
                    estimated_sufficient: true,
                    failures: Vec::new(),
                },
            }],
        });
        let adaptive = StudyRun {
            schema: ECEB_STUDY_RUN_SCHEMA_V01.to_owned(),
            suite_id: "suite".to_owned(),
            strategy: StudyStrategy::SymgliphAdaptive,
            configuration: adaptive_configuration(),
            observations: vec![adaptive_observation],
        };

        let report = evaluate_study(&suite, &[full.clone(), adaptive.clone()]).unwrap();
        assert!(report.passed);

        let mut invalid = adaptive.clone();
        invalid.observations[0]
            .adaptive_trace
            .as_mut()
            .unwrap()
            .selected_round = 2;
        let errors = evaluate_study(&suite, &[full.clone(), invalid]).unwrap_err();
        assert!(errors.iter().any(|error| error.contains("selected round")));

        let mut early_hard_limit = adaptive;
        early_hard_limit
            .configuration
            .insert("budget_tokens".to_owned(), "2000".to_owned());
        early_hard_limit
            .configuration
            .insert("top_k".to_owned(), "3".to_owned());
        let trace = early_hard_limit.observations[0]
            .adaptive_trace
            .as_mut()
            .unwrap();
        trace.stop_reason = AdaptiveStopReason::HardLimitReached;
        trace.estimated_sufficient = false;
        let round = &mut trace.rounds[0];
        round.truncated = true;
        round.sufficiency.matched_query_terms.clear();
        round.sufficiency.missing_query_terms = vec!["fixed".to_owned()];
        round.sufficiency.query_term_coverage_bps = 0;
        round.sufficiency.estimated_sufficient = false;
        round.sufficiency.failures = vec!["threshold not met".to_owned()];
        let errors = evaluate_study(&suite, &[full, early_hard_limit]).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|error| error.contains("before reaching both configured maxima"))
        );
    }
}
