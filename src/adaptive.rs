//! Deterministic adaptive context compilation.
//!
//! Adaptive compilation walks an explicit token/node ladder and stops at the
//! first packet that satisfies a declared evidence-sufficiency heuristic. The
//! heuristic is inspectable and reproducible; it is not a model-quality oracle.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{ContextEngine, ContextPacket, ContextRequest, Error, Result};

/// Stable schema identifier for adaptive context compilation results.
pub const ADAPTIVE_CONTEXT_SCHEMA_V1: &str = "symgliph.adaptive-context/v1";

/// A query and deterministic expansion policy for adaptive context compilation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveContextRequest {
    /// Natural-language or symbol-oriented retrieval query.
    pub query: String,
    /// First token ceiling attempted.
    #[serde(default = "default_min_tokens")]
    pub min_tokens: usize,
    /// Hard token ceiling that no round may exceed.
    #[serde(default = "default_max_tokens")]
    pub max_tokens: usize,
    /// Token-ceiling increase between rounds.
    #[serde(default = "default_token_step")]
    pub token_step: usize,
    /// First semantic-node ceiling attempted.
    #[serde(default = "default_min_nodes")]
    pub min_nodes: usize,
    /// Hard semantic-node ceiling that no round may exceed.
    #[serde(default = "default_max_nodes")]
    pub max_nodes: usize,
    /// Semantic-node increase between rounds.
    #[serde(default = "default_node_step")]
    pub node_step: usize,
    /// Minimum query-term coverage required by the built-in estimator.
    #[serde(default = "default_min_query_term_coverage_bps")]
    pub min_query_term_coverage_bps: u32,
    /// Minimum number of independently addressable evidence excerpts.
    #[serde(default = "default_min_evidence")]
    pub min_evidence: usize,
    /// Require every included excerpt to be complete rather than shortened.
    #[serde(default)]
    pub require_untruncated_evidence: bool,
}

impl AdaptiveContextRequest {
    /// Construct an adaptive request with conservative experiment defaults.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            min_tokens: default_min_tokens(),
            max_tokens: default_max_tokens(),
            token_step: default_token_step(),
            min_nodes: default_min_nodes(),
            max_nodes: default_max_nodes(),
            node_step: default_node_step(),
            min_query_term_coverage_bps: default_min_query_term_coverage_bps(),
            min_evidence: default_min_evidence(),
            require_untruncated_evidence: false,
        }
    }

    fn validate(&self) -> Result<()> {
        let mut failures = Vec::new();
        if self.query.trim().is_empty() {
            failures.push("query must not be empty");
        }
        if query_terms(&self.query).is_empty() {
            failures.push("query must contain at least one searchable term");
        }
        if self.min_tokens == 0 || self.min_tokens > self.max_tokens {
            failures.push("min_tokens must be positive and no greater than max_tokens");
        }
        if self.token_step == 0 {
            failures.push("token_step must be positive");
        }
        if self.min_nodes == 0 || self.min_nodes > self.max_nodes {
            failures.push("min_nodes must be positive and no greater than max_nodes");
        }
        if self.node_step == 0 {
            failures.push("node_step must be positive");
        }
        if self.min_evidence == 0 || self.min_evidence > self.max_nodes {
            failures.push("min_evidence must be positive and no greater than max_nodes");
        }
        if self.min_query_term_coverage_bps > 10_000 {
            failures.push("min_query_term_coverage_bps must not exceed 10000");
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(Error::InvalidAdaptiveRequest(failures.join("; ")))
        }
    }
}

/// Why the adaptive compiler stopped expanding context.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdaptiveStopReason {
    /// The declared deterministic evidence heuristic passed.
    EstimatedSufficient,
    /// Every discoverable candidate fit, but the heuristic still failed.
    CandidateExhausted,
    /// The hard token and node ceilings were reached before the heuristic passed.
    HardLimitReached,
}

/// Inspectable evidence-sufficiency estimate for one adaptive round.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveSufficiency {
    /// Searchable non-stop-word terms derived from the query.
    pub query_terms: Vec<String>,
    /// Query terms found in verified evidence text or evidence metadata.
    pub matched_query_terms: Vec<String>,
    /// Query terms absent from the selected evidence.
    pub missing_query_terms: Vec<String>,
    /// Matched query terms divided by all searchable query terms, in basis points.
    pub query_term_coverage_bps: u32,
    /// Number of verified evidence excerpts in the packet.
    pub evidence_count: usize,
    /// Number of included excerpts shortened by the token budget.
    pub truncated_evidence_count: usize,
    /// Whether every declared heuristic condition passed.
    pub estimated_sufficient: bool,
    /// Failed heuristic conditions. Empty only when `estimated_sufficient` is true.
    pub failures: Vec<String>,
}

/// Summary of one deterministic token/node attempt.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveContextRound {
    /// One-based round number.
    pub round: usize,
    /// Token ceiling supplied to the ordinary context packer.
    pub max_tokens: usize,
    /// Semantic-node ceiling supplied to the ordinary context packer.
    pub max_nodes: usize,
    /// Exact token count of the resulting prompt.
    pub prompt_tokens: usize,
    /// Number of verified evidence excerpts in the packet.
    pub evidence_count: usize,
    /// Evidence node identifiers not observed in any earlier round.
    pub new_evidence_count: usize,
    /// Deduplicated evidence paths in packet order for round-level recall scoring.
    pub selected_paths: Vec<String>,
    /// Whether candidates or source bytes remained omitted at this round.
    pub truncated: bool,
    /// BLAKE3 digest of the exact rendered prompt.
    pub context_blake3: String,
    /// Deterministic evidence-sufficiency estimate.
    pub sufficiency: AdaptiveSufficiency,
}

/// Final packet and complete expansion trace from adaptive compilation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct AdaptiveContextResult {
    /// Adaptive result schema identifier.
    pub schema: String,
    /// Exact request and stopping policy used.
    pub request: AdaptiveContextRequest,
    /// Why expansion stopped.
    pub stop_reason: AdaptiveStopReason,
    /// One-based round whose packet was selected.
    pub selected_round: usize,
    /// Whether the selected round passed the deterministic estimator.
    pub estimated_sufficient: bool,
    /// Complete ascending budget ladder attempted.
    pub rounds: Vec<AdaptiveContextRound>,
    /// Final ordinary context packet. This is the text supplied to a model.
    pub packet: ContextPacket,
}

impl ContextEngine {
    /// Adaptively expand verified context until the estimator passes or work is exhausted.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid adaptive policy or any ordinary packing,
    /// token-budget, provenance, or UTF-8 failure encountered by a round.
    pub fn pack_adaptive(&self, request: &AdaptiveContextRequest) -> Result<AdaptiveContextResult> {
        self.pack_adaptive_with_path_seeds(request, &[])
    }

    /// Adaptively pack context with candidate paths supplied by an upstream retriever.
    ///
    /// Path seeds influence ranking only. Every emitted byte remains subject to
    /// the same manifest membership and digest checks as [`ContextEngine::pack`].
    ///
    /// # Errors
    ///
    /// Returns the same errors as [`Self::pack_adaptive`].
    pub fn pack_adaptive_with_path_seeds(
        &self,
        request: &AdaptiveContextRequest,
        path_seeds: &[String],
    ) -> Result<AdaptiveContextResult> {
        request.validate()?;
        let mut max_tokens = request.min_tokens;
        let mut max_nodes = request.min_nodes;
        let mut rounds = Vec::new();
        let mut observed_nodes = BTreeSet::new();

        loop {
            let packet_request = |max_tokens| ContextRequest {
                query: request.query.clone(),
                max_tokens,
                max_nodes,
            };
            let packet = match self.pack_with_path_seeds(&packet_request(max_tokens), path_seeds) {
                Err(Error::TokenBudgetTooSmall { minimum, .. })
                    if minimum <= request.max_tokens =>
                {
                    max_tokens = minimum;
                    self.pack_with_path_seeds(&packet_request(max_tokens), path_seeds)?
                }
                result => result?,
            };
            let sufficiency = assess(&packet, request);
            let new_evidence_count = packet
                .evidence
                .iter()
                .filter(|evidence| observed_nodes.insert(evidence.node_id.clone()))
                .count();
            let round = rounds.len() + 1;
            let mut selected_paths = Vec::new();
            for evidence in &packet.evidence {
                if !selected_paths.contains(&evidence.path) {
                    selected_paths.push(evidence.path.clone());
                }
            }
            rounds.push(AdaptiveContextRound {
                round,
                max_tokens,
                max_nodes,
                prompt_tokens: packet.prompt_tokens,
                evidence_count: packet.evidence.len(),
                new_evidence_count,
                selected_paths,
                truncated: packet.truncated,
                context_blake3: blake3::hash(packet.prompt.as_bytes()).to_hex().to_string(),
                sufficiency: sufficiency.clone(),
            });

            let stop_reason = if sufficiency.estimated_sufficient {
                Some(AdaptiveStopReason::EstimatedSufficient)
            } else if !packet.truncated {
                Some(AdaptiveStopReason::CandidateExhausted)
            } else if max_tokens == request.max_tokens && max_nodes == request.max_nodes {
                Some(AdaptiveStopReason::HardLimitReached)
            } else {
                None
            };
            if let Some(stop_reason) = stop_reason {
                return Ok(AdaptiveContextResult {
                    schema: ADAPTIVE_CONTEXT_SCHEMA_V1.to_owned(),
                    request: request.clone(),
                    stop_reason,
                    selected_round: round,
                    estimated_sufficient: sufficiency.estimated_sufficient,
                    rounds,
                    packet,
                });
            }

            max_tokens = grow(max_tokens, request.token_step, request.max_tokens);
            max_nodes = grow(max_nodes, request.node_step, request.max_nodes);
        }
    }
}

fn assess(packet: &ContextPacket, request: &AdaptiveContextRequest) -> AdaptiveSufficiency {
    let query_terms = query_terms(&request.query);
    let evidence_text = packet
        .prompt
        .find("--- BEGIN VERIFIED SOURCE")
        .map_or("", |offset| &packet.prompt[offset..]);
    let evidence_terms = text_terms(evidence_text, false);
    let matched: Vec<String> = query_terms.intersection(&evidence_terms).cloned().collect();
    let missing: Vec<String> = query_terms.difference(&evidence_terms).cloned().collect();
    let query_term_coverage_bps = ratio_bps(matched.len(), query_terms.len());
    let truncated_evidence_count = packet
        .evidence
        .iter()
        .filter(|evidence| evidence.truncated)
        .count();
    let mut failures = Vec::new();
    if query_term_coverage_bps < request.min_query_term_coverage_bps {
        failures.push(format!(
            "query term coverage {query_term_coverage_bps}bps is below {}bps",
            request.min_query_term_coverage_bps
        ));
    }
    if packet.evidence.len() < request.min_evidence {
        failures.push(format!(
            "evidence count {} is below {}",
            packet.evidence.len(),
            request.min_evidence
        ));
    }
    if request.require_untruncated_evidence && truncated_evidence_count > 0 {
        failures.push(format!(
            "{truncated_evidence_count} evidence excerpts are truncated"
        ));
    }
    AdaptiveSufficiency {
        query_terms: query_terms.into_iter().collect(),
        matched_query_terms: matched,
        missing_query_terms: missing,
        query_term_coverage_bps,
        evidence_count: packet.evidence.len(),
        truncated_evidence_count,
        estimated_sufficient: failures.is_empty(),
        failures,
    }
}

fn grow(current: usize, step: usize, maximum: usize) -> usize {
    current.saturating_add(step).min(maximum)
}

fn query_terms(query: &str) -> BTreeSet<String> {
    text_terms(query, true)
}

fn text_terms(text: &str, remove_stop_words: bool) -> BTreeSet<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|term| term.len() > 1)
        .map(str::to_ascii_lowercase)
        .filter(|term| !remove_stop_words || !STOP_WORDS.contains(&term.as_str()))
        .collect()
}

fn ratio_bps(numerator: usize, denominator: usize) -> u32 {
    if denominator == 0 {
        return 0;
    }
    u32::try_from(
        (numerator as u128)
            .saturating_mul(10_000)
            .checked_div(denominator as u128)
            .unwrap_or(0),
    )
    .unwrap_or(10_000)
}

const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "as", "at", "be", "by", "do", "does", "for", "from", "how", "in",
    "is", "it", "of", "on", "or", "that", "the", "this", "to", "what", "where", "which", "with",
];

const fn default_min_tokens() -> usize {
    1_000
}

const fn default_max_tokens() -> usize {
    8_000
}

const fn default_token_step() -> usize {
    1_000
}

const fn default_min_nodes() -> usize {
    4
}

const fn default_max_nodes() -> usize {
    16
}

const fn default_node_step() -> usize {
    4
}

const fn default_min_query_term_coverage_bps() -> u32 {
    5_000
}

const fn default_min_evidence() -> usize {
    2
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use tempfile::tempdir;

    use super::*;
    use crate::CorpusBuilder;

    fn engine() -> (tempfile::TempDir, ContextEngine) {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("auth.rs"),
            "pub fn authorize_request() -> bool { true }\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("retry.rs"),
            "pub fn retry_failed_request() -> bool { true }\n",
        )
        .unwrap();
        let manifest = Arc::new(CorpusBuilder::new(directory.path()).build().unwrap());
        let engine = ContextEngine::new(directory.path(), manifest);
        (directory, engine)
    }

    #[test]
    fn expands_until_the_declared_estimator_passes() {
        let (_directory, engine) = engine();
        let result = engine
            .pack_adaptive(&AdaptiveContextRequest {
                query: "authorize and retry requests".to_owned(),
                min_tokens: 400,
                max_tokens: 1_200,
                token_step: 400,
                min_nodes: 1,
                max_nodes: 3,
                node_step: 1,
                min_query_term_coverage_bps: 6_600,
                min_evidence: 2,
                require_untruncated_evidence: true,
            })
            .unwrap();

        assert_eq!(result.stop_reason, AdaptiveStopReason::EstimatedSufficient);
        assert!(result.estimated_sufficient);
        assert!(result.rounds.len() >= 2, "{result:#?}");
        assert!(!result.rounds[0].sufficiency.estimated_sufficient);
        assert!(result.packet.prompt_tokens <= result.request.max_tokens);
        assert_eq!(result.packet.evidence.len(), 2);
    }

    #[test]
    fn reports_candidate_exhaustion_without_claiming_quality() {
        let (_directory, engine) = engine();
        let result = engine
            .pack_adaptive(&AdaptiveContextRequest {
                query: "nonexistent quantum allocator".to_owned(),
                min_tokens: 400,
                max_tokens: 800,
                token_step: 200,
                min_nodes: 1,
                max_nodes: 4,
                node_step: 1,
                min_query_term_coverage_bps: 10_000,
                min_evidence: 1,
                require_untruncated_evidence: false,
            })
            .unwrap();

        assert_eq!(result.stop_reason, AdaptiveStopReason::CandidateExhausted);
        assert!(!result.estimated_sufficient);
        assert_eq!(result.rounds.len(), 1);
        assert!(result.packet.evidence.is_empty());
    }

    #[test]
    fn reports_a_hard_limit_when_omitted_candidates_remain() {
        let (_directory, engine) = engine();
        let result = engine
            .pack_adaptive(&AdaptiveContextRequest {
                query: "authorize retry".to_owned(),
                min_tokens: 400,
                max_tokens: 400,
                token_step: 100,
                min_nodes: 1,
                max_nodes: 1,
                node_step: 1,
                min_query_term_coverage_bps: 10_000,
                min_evidence: 1,
                require_untruncated_evidence: false,
            })
            .unwrap();

        assert_eq!(result.stop_reason, AdaptiveStopReason::HardLimitReached);
        assert!(!result.estimated_sufficient);
        assert!(result.packet.truncated);
    }

    #[test]
    fn rejects_an_invalid_expansion_policy() {
        let (_directory, engine) = engine();
        let error = engine
            .pack_adaptive(&AdaptiveContextRequest {
                query: "authorize".to_owned(),
                min_tokens: 800,
                max_tokens: 400,
                token_step: 0,
                min_nodes: 0,
                max_nodes: 1,
                node_step: 0,
                min_query_term_coverage_bps: 10_001,
                min_evidence: 2,
                require_untruncated_evidence: false,
            })
            .unwrap_err();

        assert!(matches!(error, Error::InvalidAdaptiveRequest(_)));
    }

    #[test]
    fn raises_the_first_rung_to_fit_the_context_kernel() {
        let (_directory, engine) = engine();
        let result = engine
            .pack_adaptive(&AdaptiveContextRequest {
                query: format!("authorize retry {}", "detailed incident ".repeat(80)),
                min_tokens: 1,
                max_tokens: 800,
                token_step: 100,
                min_nodes: 1,
                max_nodes: 2,
                node_step: 1,
                min_query_term_coverage_bps: 0,
                min_evidence: 1,
                require_untruncated_evidence: false,
            })
            .unwrap();

        assert!(result.rounds[0].max_tokens > 1);
        assert!(result.rounds[0].max_tokens <= 800);
        assert!(result.rounds[0].prompt_tokens <= result.rounds[0].max_tokens);
    }

    #[test]
    fn adaptive_compilation_is_deterministic() {
        let (_directory, engine) = engine();
        let request = AdaptiveContextRequest::new("authorize retry");
        let first = engine.pack_adaptive(&request).unwrap();
        let second = engine.pack_adaptive(&request).unwrap();

        assert_eq!(first, second);
    }
}
