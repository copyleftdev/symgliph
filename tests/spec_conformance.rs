//! Executable conformance vectors for the Symgliph 0.1 draft specification.

use std::{fs, path::Path};

use serde::Deserialize;
use symgliph::{
    CONTEXT_SCHEMA_V1, ContextEngine, ContextRequest, CorpusBuilder, GLYPH_PROFILE_SVG_V1,
    GlyphRenderer, InclusionPolicy, SEMANTIC_SCHEMA_V3, verify,
};

#[derive(Debug, Deserialize)]
struct Vector {
    schema: String,
    profiles: Vec<String>,
    input: Input,
    expected: Expected,
}

#[derive(Debug, Deserialize)]
struct Input {
    corpus: String,
    policy: InclusionPolicy,
    context_request: ContextRequest,
}

#[derive(Debug, Deserialize)]
struct Expected {
    corpus_root: String,
    semantic_root: String,
    manifest_json_blake3: String,
    manifest_binary_blake3: String,
    glyph_svg_blake3: String,
    context_prompt_blake3: String,
    prompt_tokens: usize,
    evidence_node_ids: Vec<String>,
    evidence_excerpt_digests: Vec<String>,
}

fn digest(bytes: impl AsRef<[u8]>) -> String {
    blake3::hash(bytes.as_ref()).to_hex().to_string()
}

fn load_vector() -> Vector {
    serde_json::from_str(include_str!("../spec/vectors/basic/vector.json"))
        .expect("the mandatory conformance vector must be valid JSON")
}

#[test]
fn mandatory_full_v01_vector_is_byte_exact() {
    let vector = load_vector();
    assert_eq!(vector.schema, "symgliph.conformance/vector-v1");
    for profile in [
        "symgliph.manifest/v4",
        SEMANTIC_SCHEMA_V3,
        GLYPH_PROFILE_SVG_V1,
        CONTEXT_SCHEMA_V1,
    ] {
        assert!(vector.profiles.iter().any(|candidate| candidate == profile));
    }

    let vector_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("spec/vectors/basic");
    let corpus = vector_root.join(&vector.input.corpus);
    let manifest = CorpusBuilder::new(&corpus)
        .policy(vector.input.policy)
        .discover_cargo(false)
        .build()
        .expect("the vector corpus must compile");
    let manifest_json = manifest.to_pretty_json().unwrap();
    let manifest_binary = manifest.to_binary().unwrap();
    let glyph = GlyphRenderer::default().render(&manifest);
    let packet = ContextEngine::new(&corpus, manifest.clone())
        .pack(&vector.input.context_request)
        .expect("the vector context request must pack");

    let actual = Expected {
        corpus_root: manifest.root.clone(),
        semantic_root: manifest.semantics.root.clone(),
        manifest_json_blake3: digest(manifest_json),
        manifest_binary_blake3: digest(manifest_binary),
        glyph_svg_blake3: digest(&glyph),
        context_prompt_blake3: digest(&packet.prompt),
        prompt_tokens: packet.prompt_tokens,
        evidence_node_ids: packet
            .evidence
            .iter()
            .map(|evidence| evidence.node_id.clone())
            .collect(),
        evidence_excerpt_digests: packet
            .evidence
            .iter()
            .map(|evidence| evidence.excerpt_digest.clone())
            .collect(),
    };
    eprintln!("actual vector values: {actual:#?}");

    assert_eq!(actual.corpus_root, vector.expected.corpus_root);
    assert_eq!(actual.semantic_root, vector.expected.semantic_root);
    assert_eq!(
        actual.manifest_json_blake3,
        vector.expected.manifest_json_blake3
    );
    assert_eq!(
        actual.manifest_binary_blake3,
        vector.expected.manifest_binary_blake3
    );
    assert_eq!(actual.glyph_svg_blake3, vector.expected.glyph_svg_blake3);
    assert_eq!(
        actual.context_prompt_blake3,
        vector.expected.context_prompt_blake3
    );
    assert_eq!(actual.prompt_tokens, vector.expected.prompt_tokens);
    assert_eq!(actual.evidence_node_ids, vector.expected.evidence_node_ids);
    assert_eq!(
        actual.evidence_excerpt_digests,
        vector.expected.evidence_excerpt_digests
    );
    assert!(glyph.contains(&format!("data-glyph-profile=\"{GLYPH_PROFILE_SVG_V1}\"")));
}

#[test]
fn mandatory_negative_checks_fail_closed() {
    let vector = load_vector();
    let source_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("spec/vectors/basic/corpus");
    let temporary = tempfile::tempdir().unwrap();
    for name in ["guide.md", "lib.rs"] {
        fs::copy(source_root.join(name), temporary.path().join(name)).unwrap();
    }
    let manifest = CorpusBuilder::new(temporary.path())
        .policy(vector.input.policy)
        .discover_cargo(false)
        .build()
        .unwrap();
    let engine = ContextEngine::new(temporary.path(), manifest.clone());

    let mut corrupt_summary = manifest.clone();
    corrupt_summary.summary.lines += 1;
    let report = verify(temporary.path(), &corrupt_summary).unwrap();
    assert!(!report.corpus_verified);
    assert!(!report.verified);

    fs::write(
        temporary.path().join("lib.rs"),
        b"mutated after compilation\n",
    )
    .unwrap();
    let error = engine.pack(&vector.input.context_request).unwrap_err();
    assert!(matches!(error, symgliph::Error::DigestMismatch { .. }));

    let mut binary = manifest.to_binary().unwrap();
    let last = binary.last_mut().unwrap();
    *last ^= 1;
    assert!(symgliph::CorpusManifest::from_binary(&binary).is_err());

    let clean_engine = ContextEngine::new(&source_root, manifest_for(&source_root));
    let error = clean_engine
        .pack(&ContextRequest {
            query: vector.input.context_request.query,
            max_tokens: 1,
            max_nodes: 1,
        })
        .unwrap_err();
    assert!(matches!(error, symgliph::Error::TokenBudgetTooSmall { .. }));
}

fn manifest_for(path: &Path) -> symgliph::CorpusManifest {
    CorpusBuilder::new(path)
        .discover_cargo(false)
        .build()
        .unwrap()
}
