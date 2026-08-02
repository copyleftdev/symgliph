use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{CargoContext, FileRecord, Result};

/// Stable schema identifier for compiled semantic graphs.
pub const SEMANTIC_SCHEMA_V3: &str = "symgliph.semantics/v3";

/// Stable description of one semantic analyzer implementation.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct AnalyzerDescriptor {
    /// Globally stable analyzer identifier.
    pub id: String,
    /// Version of the analysis contract or implementation.
    pub version: String,
}

impl AnalyzerDescriptor {
    /// Create a descriptor from a stable identifier and contract version.
    #[must_use]
    pub fn new(id: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            version: version.into(),
        }
    }
}

/// Source file passed to a semantic analyzer.
#[derive(Clone, Copy, Debug)]
pub struct AnalysisSource<'a> {
    /// Immutable file metadata already committed to the corpus root.
    pub record: &'a FileRecord,
    /// Exact file bytes.
    pub bytes: &'a [u8],
}

/// Pluggable source-to-semantics compiler.
pub trait Analyzer: Send + Sync {
    /// Identify the analyzer and the version of its output contract.
    fn descriptor(&self) -> AnalyzerDescriptor;

    /// Return whether this analyzer understands a file record.
    fn supports(&self, file: &FileRecord) -> bool;

    /// Extract semantic nodes and edges from one source file.
    ///
    /// # Errors
    ///
    /// Returns an analyzer-specific error when the file cannot be processed.
    fn analyze(&self, source: AnalysisSource<'_>) -> Result<FileAnalysis>;
}

/// Half-open byte offsets and one-based display lines for a semantic node.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct ByteSpan {
    /// Inclusive byte offset.
    pub start: u64,
    /// Exclusive byte offset.
    pub end: u64,
    /// One-based starting line.
    pub start_line: u64,
    /// One-based ending line.
    pub end_line: u64,
}

/// A definition, declaration, import, or other addressable semantic unit.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct SemanticNode {
    /// Content-derived stable identifier.
    pub id: String,
    /// Analyzer that produced this node.
    pub analyzer: String,
    /// Manifest-relative source path.
    pub path: String,
    /// Cargo crate namespace containing this node, when discovered.
    pub crate_name: Option<String>,
    /// Extensible semantic kind such as `function` or `struct`.
    pub kind: String,
    /// Human-facing symbol name.
    pub name: String,
    /// Analyzer-derived name including its lexical containers.
    pub qualified_name: String,
    /// Compact normalized declaration text.
    pub signature: String,
    /// Exact source provenance.
    pub span: ByteSpan,
}

impl SemanticNode {
    /// Construct a node with a deterministic identifier.
    #[must_use]
    pub fn new(
        analyzer: &AnalyzerDescriptor,
        file: &FileRecord,
        kind: impl Into<String>,
        name: impl Into<String>,
        signature: impl Into<String>,
        span: ByteSpan,
    ) -> Self {
        let kind = kind.into();
        let name = name.into();
        let id = node_id(&analyzer.id, file, &kind, &name, &span);
        Self {
            id,
            analyzer: analyzer.id.clone(),
            path: file.path.clone(),
            crate_name: None,
            kind,
            qualified_name: name.clone(),
            name,
            signature: signature.into(),
            span,
        }
    }

    /// Replace the default qualified name with lexical scope information.
    #[must_use]
    pub fn qualified(mut self, qualified_name: impl Into<String>) -> Self {
        self.qualified_name = qualified_name.into();
        self
    }
}

/// Directed relationship between semantic nodes.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct SemanticEdge {
    /// Source node identifier.
    pub from: String,
    /// Target node identifier.
    pub to: String,
    /// Extensible relationship kind such as `contains`.
    pub kind: String,
}

impl SemanticEdge {
    /// Construct a directed semantic relationship.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>, kind: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            kind: kind.into(),
        }
    }
}

/// A source-level reference that may or may not resolve to a known node.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct SemanticReference {
    /// Content-derived reference identifier.
    pub id: String,
    /// Analyzer that produced the reference.
    pub analyzer: String,
    /// Manifest-relative source path.
    pub path: String,
    /// Cargo crate namespace containing this reference, when discovered.
    pub crate_name: Option<String>,
    /// Containing semantic node, when one exists.
    pub from: Option<String>,
    /// Relationship kind such as `calls`, `invokes`, or `imports`.
    pub kind: String,
    /// Source spelling of the intended target.
    pub target: String,
    /// Local name introduced by an import, when different from its target.
    pub binding: Option<String>,
    /// Exact location of the reference expression.
    pub span: ByteSpan,
    /// Unambiguous target node selected by the resolver.
    pub resolved_to: Option<String>,
    /// Dependency or runtime namespace identified as external to this graph.
    pub external_crate: Option<String>,
}

impl SemanticReference {
    /// Construct an unresolved reference with a deterministic identifier.
    #[must_use]
    pub fn new(
        analyzer: &AnalyzerDescriptor,
        file: &FileRecord,
        from: Option<String>,
        kind: impl Into<String>,
        target: impl Into<String>,
        span: ByteSpan,
    ) -> Self {
        let kind = kind.into();
        let target = target.into();
        let id = reference_id(&analyzer.id, file, from.as_deref(), &kind, &target, &span);
        Self {
            id,
            analyzer: analyzer.id.clone(),
            path: file.path.clone(),
            crate_name: None,
            from,
            kind,
            target,
            binding: None,
            span,
            resolved_to: None,
            external_crate: None,
        }
    }

    /// Attach the local binding introduced by an import.
    #[must_use]
    pub fn binding(mut self, binding: impl Into<String>) -> Self {
        self.binding = Some(binding.into());
        self
    }
}

/// Analyzer output for a single file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FileAnalysis {
    /// Extracted semantic nodes.
    pub nodes: Vec<SemanticNode>,
    /// Extracted relationships.
    pub edges: Vec<SemanticEdge>,
    /// Extracted source references awaiting corpus-level resolution.
    pub references: Vec<SemanticReference>,
}

impl FileAnalysis {
    /// Move another analyzer result into this accumulator without cloning graph
    /// records.
    pub fn append(&mut self, mut other: Self) {
        self.nodes.append(&mut other.nodes);
        self.edges.append(&mut other.edges);
        self.references.append(&mut other.references);
    }
}

/// Aggregate semantic graph facts used by renderers and clients.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct SemanticSummary {
    /// Total addressable semantic nodes.
    pub nodes: u64,
    /// Total directed relationships.
    pub edges: u64,
    /// Total extracted source references.
    pub references: u64,
    /// References linked to exactly one corpus node.
    pub resolved_references: u64,
    /// References retained without a guessed target.
    pub unresolved_references: u64,
    /// References classified as belonging to unloaded dependencies.
    pub external_references: u64,
    /// Node counts grouped by semantic kind.
    pub kinds: BTreeMap<String, u64>,
}

/// Versioned semantic graph derived from a corpus.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct SemanticGraph {
    /// Semantic schema identifier.
    pub schema: String,
    /// Digest over analyzer descriptors, nodes, and edges.
    pub root: String,
    /// Ordered analyzer implementations used for this graph.
    pub analyzers: Vec<AnalyzerDescriptor>,
    /// Cargo workspace and dependency namespaces used during resolution.
    pub cargo: CargoContext,
    /// Aggregate semantic facts.
    pub summary: SemanticSummary,
    /// Addressable semantic units in canonical order.
    pub nodes: Vec<SemanticNode>,
    /// Relationships in canonical order.
    pub edges: Vec<SemanticEdge>,
    /// Resolved and unresolved source references in canonical order.
    pub references: Vec<SemanticReference>,
}

impl SemanticGraph {
    /// Find a semantic node by its stable identifier.
    #[must_use]
    pub fn node(&self, id: &str) -> Option<&SemanticNode> {
        self.nodes
            .binary_search_by(|node| node.id.as_str().cmp(id))
            .ok()
            .map(|index| &self.nodes[index])
    }

    /// Find a semantic reference by its stable identifier.
    #[must_use]
    pub fn reference(&self, id: &str) -> Option<&SemanticReference> {
        self.references
            .binary_search_by(|reference| reference.id.as_str().cmp(id))
            .ok()
            .map(|index| &self.references[index])
    }

    /// Return the resolved target node for a reference, when unambiguous.
    #[must_use]
    pub fn resolved_target(&self, reference: &SemanticReference) -> Option<&SemanticNode> {
        reference
            .resolved_to
            .as_deref()
            .and_then(|id| self.node(id))
    }

    /// Iterate over outgoing graph edges for a semantic node.
    pub fn outgoing<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a SemanticEdge> + 'a {
        let start = self.edges.partition_point(|edge| edge.from.as_str() < id);
        self.edges[start..]
            .iter()
            .take_while(move |edge| edge.from == id)
    }

    /// Build reusable secondary indexes for name, kind, and source-path queries.
    #[must_use]
    pub fn index(&self) -> SemanticIndex<'_> {
        SemanticIndex::new(self)
    }
}

/// Reusable in-memory secondary indexes over a semantic graph.
#[derive(Debug)]
pub struct SemanticIndex<'a> {
    names: HashMap<&'a str, Vec<&'a SemanticNode>>,
    kinds: HashMap<&'a str, Vec<&'a SemanticNode>>,
    paths: HashMap<&'a str, Vec<&'a SemanticNode>>,
    outgoing: HashMap<&'a str, Vec<&'a SemanticEdge>>,
    incoming: HashMap<&'a str, Vec<&'a SemanticEdge>>,
}

impl<'a> SemanticIndex<'a> {
    fn new(graph: &'a SemanticGraph) -> Self {
        let mut index = Self {
            names: HashMap::new(),
            kinds: HashMap::new(),
            paths: HashMap::new(),
            outgoing: HashMap::new(),
            incoming: HashMap::new(),
        };
        for node in &graph.nodes {
            index.names.entry(&node.name).or_default().push(node);
            index.kinds.entry(&node.kind).or_default().push(node);
            index.paths.entry(&node.path).or_default().push(node);
        }
        for edge in &graph.edges {
            index.outgoing.entry(&edge.from).or_default().push(edge);
            index.incoming.entry(&edge.to).or_default().push(edge);
        }
        index
    }

    /// Return all nodes with an exact human-facing name.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&[&'a SemanticNode]> {
        self.names.get(name).map(Vec::as_slice)
    }

    /// Return all nodes of an exact semantic kind.
    #[must_use]
    pub fn kind(&self, kind: &str) -> Option<&[&'a SemanticNode]> {
        self.kinds.get(kind).map(Vec::as_slice)
    }

    /// Return all nodes originating from an exact portable path.
    #[must_use]
    pub fn path(&self, path: &str) -> Option<&[&'a SemanticNode]> {
        self.paths.get(path).map(Vec::as_slice)
    }

    /// Return all outgoing edges from a stable node identifier.
    #[must_use]
    pub fn outgoing(&self, node_id: &str) -> Option<&[&'a SemanticEdge]> {
        self.outgoing.get(node_id).map(Vec::as_slice)
    }

    /// Return all incoming edges to a stable node identifier.
    #[must_use]
    pub fn incoming(&self, node_id: &str) -> Option<&[&'a SemanticEdge]> {
        self.incoming.get(node_id).map(Vec::as_slice)
    }
}

pub(crate) fn compile_graph(
    mut analyzers: Vec<AnalyzerDescriptor>,
    analysis: FileAnalysis,
    cargo: CargoContext,
) -> SemanticGraph {
    analyzers.sort();
    analyzers.dedup();
    let FileAnalysis {
        mut nodes,
        mut edges,
        mut references,
    } = analysis;
    apply_cargo_context(&cargo, &mut nodes, &mut references);
    nodes.sort();
    nodes.dedup();
    references.sort();
    references.dedup();
    resolve_references(&nodes, &mut references, &cargo);
    for reference in &references {
        if let (Some(from), Some(to)) = (&reference.from, &reference.resolved_to) {
            edges.push(SemanticEdge::new(from, to, &reference.kind));
        }
    }
    edges.sort();
    edges.dedup();

    let mut kinds = BTreeMap::new();
    for node in &nodes {
        *kinds.entry(node.kind.clone()).or_insert(0) += 1;
    }
    let summary = SemanticSummary {
        nodes: nodes.len() as u64,
        edges: edges.len() as u64,
        references: references.len() as u64,
        resolved_references: references
            .iter()
            .filter(|reference| reference.resolved_to.is_some())
            .count() as u64,
        unresolved_references: references
            .iter()
            .filter(|reference| {
                reference.resolved_to.is_none() && reference.external_crate.is_none()
            })
            .count() as u64,
        external_references: references
            .iter()
            .filter(|reference| reference.external_crate.is_some())
            .count() as u64,
        kinds,
    };
    let root = semantic_root(&analyzers, &cargo, &nodes, &edges, &references);

    SemanticGraph {
        schema: SEMANTIC_SCHEMA_V3.to_owned(),
        root,
        analyzers,
        cargo,
        summary,
        nodes,
        edges,
        references,
    }
}

fn apply_cargo_context(
    cargo: &CargoContext,
    nodes: &mut [SemanticNode],
    references: &mut [SemanticReference],
) {
    for node in nodes {
        if let Some(krate) = cargo.crate_for_path(&node.path) {
            node.crate_name = Some(krate.name.clone());
            node.qualified_name = format!("{}::{}", krate.name, node.qualified_name);
        }
    }
    for reference in references {
        reference.crate_name = cargo
            .crate_for_path(&reference.path)
            .map(|krate| krate.name.clone());
    }
}

fn resolve_references(
    nodes: &[SemanticNode],
    references: &mut [SemanticReference],
    cargo: &CargoContext,
) {
    let index = ResolverIndex::new(nodes);
    for reference in references
        .iter_mut()
        .filter(|reference| reference.kind == "imports")
    {
        resolve_one(&index, reference, cargo);
    }
    resolve_root_bindings(references);
    let mut aliases = HashMap::new();
    for reference in references
        .iter()
        .filter(|reference| reference.kind == "imports")
    {
        if let Some(binding) = &reference.binding {
            aliases.insert(
                (reference.path.clone(), binding.clone()),
                (
                    reference.resolved_to.clone(),
                    reference.external_crate.clone(),
                ),
            );
        }
    }
    for reference in references
        .iter_mut()
        .filter(|reference| reference.kind != "imports")
    {
        if !reference.target.contains("::")
            && let Some((resolved_to, external_crate)) =
                aliases.get(&(reference.path.clone(), reference.target.clone()))
        {
            reference.resolved_to.clone_from(resolved_to);
            reference.external_crate.clone_from(external_crate);
            continue;
        }
        resolve_one(&index, reference, cargo);
    }
}

fn resolve_root_bindings(references: &mut [SemanticReference]) {
    let mut root_bindings = HashMap::new();
    for reference in references.iter().filter(|reference| {
        reference.kind == "imports"
            && is_crate_root(&reference.path)
            && reference.resolved_to.is_some()
    }) {
        if let (Some(krate), Some(binding), Some(target)) = (
            &reference.crate_name,
            &reference.binding,
            &reference.resolved_to,
        ) {
            root_bindings.insert((krate.clone(), binding.clone()), target.clone());
        }
    }
    for reference in references.iter_mut().filter(|reference| {
        reference.kind == "imports"
            && reference.resolved_to.is_none()
            && reference.external_crate.is_none()
    }) {
        let Some(binding) = reference
            .target
            .strip_prefix("crate::")
            .filter(|binding| !binding.contains("::"))
        else {
            continue;
        };
        if let Some(target) = reference
            .crate_name
            .as_ref()
            .and_then(|krate| root_bindings.get(&(krate.clone(), binding.to_owned())))
        {
            reference.resolved_to = Some(target.clone());
        }
    }
}

fn is_crate_root(path: &str) -> bool {
    path.ends_with("src/lib.rs") || path.ends_with("src/main.rs")
}

struct ResolverIndex<'a> {
    ids: HashMap<&'a str, &'a SemanticNode>,
    names: HashMap<&'a str, Vec<&'a SemanticNode>>,
    qualified: HashMap<String, Vec<&'a SemanticNode>>,
}

impl<'a> ResolverIndex<'a> {
    fn new(nodes: &'a [SemanticNode]) -> Self {
        let mut index = Self {
            ids: HashMap::with_capacity(nodes.len()),
            names: HashMap::new(),
            qualified: HashMap::new(),
        };
        for node in nodes {
            index.ids.insert(&node.id, node);
            index.names.entry(&node.name).or_default().push(node);
            let qualified = normalize_node_name(&node.qualified_name);
            index
                .qualified
                .entry(qualified.clone())
                .or_default()
                .push(node);
            for (offset, _) in qualified.match_indices("::") {
                let suffix = &qualified[offset + 2..];
                if suffix.contains("::") {
                    index
                        .qualified
                        .entry(suffix.to_owned())
                        .or_default()
                        .push(node);
                }
            }
        }
        index
    }
}

fn resolve_one(index: &ResolverIndex<'_>, reference: &mut SemanticReference, cargo: &CargoContext) {
    let leaf = target_leaf(&reference.target);
    let qualified_target = qualified_target(reference, index, cargo);
    let is_qualified = qualified_target.contains("::");
    let mut candidates: Vec<&SemanticNode> = if is_qualified {
        index
            .qualified
            .get(&qualified_target)
            .into_iter()
            .flatten()
            .copied()
            .collect()
    } else {
        index
            .names
            .get(leaf)
            .into_iter()
            .flatten()
            .copied()
            .collect()
    };
    candidates.retain(|node| is_target_kind(&reference.kind, &node.kind));

    if !is_qualified {
        let same_file: Vec<&SemanticNode> = candidates
            .iter()
            .copied()
            .filter(|node| node.path == reference.path)
            .collect();
        if same_file.len() == 1 {
            candidates = same_file;
        }
    }
    if candidates.len() == 1 {
        reference.resolved_to = Some(candidates[0].id.clone());
        return;
    }
    reference.external_crate = external_crate(reference, cargo);
}

fn qualified_target(
    reference: &SemanticReference,
    index: &ResolverIndex<'_>,
    cargo: &CargoContext,
) -> String {
    let value = reference.target.trim();
    if let Some(rest) = value.strip_prefix("Self::")
        && let Some(container) = reference
            .from
            .as_deref()
            .and_then(|id| index.ids.get(id).copied())
            .map(|node| normalize_node_name(&node.qualified_name))
            .and_then(|name| {
                name.rsplit_once("::")
                    .map(|(container, _)| container.to_owned())
            })
    {
        return format!("{container}::{rest}");
    }
    if let Some(module) = module_namespace(reference, cargo) {
        if let Some(rest) = value.strip_prefix("self::") {
            return format!("{module}::{rest}");
        }
        if let Some(mut rest) = value.strip_prefix("super::") {
            let mut parent = module;
            while let Some(next) = rest.strip_prefix("super::") {
                parent = parent
                    .rsplit_once("::")
                    .map_or_else(String::new, |(parent, _)| parent.to_owned());
                rest = next;
            }
            parent = parent
                .rsplit_once("::")
                .map_or_else(String::new, |(parent, _)| parent.to_owned());
            return format!("{parent}::{rest}");
        }
    }
    normalize_qualified(value, reference.crate_name.as_deref())
}

fn module_namespace(reference: &SemanticReference, cargo: &CargoContext) -> Option<String> {
    let krate = cargo.crate_for_path(&reference.path)?;
    let path = if krate.root.is_empty() {
        reference.path.as_str()
    } else {
        reference.path.strip_prefix(&format!("{}/", krate.root))?
    };
    let source = path.strip_prefix("src/")?;
    let mut components: Vec<&str> = source.split('/').collect();
    let file = components.pop()?;
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if !matches!(stem, "lib" | "main" | "mod") {
        components.push(stem);
    }
    let mut namespace = vec![krate.name.as_str()];
    namespace.extend(components);
    Some(namespace.join("::"))
}

fn normalize_qualified(value: &str, current_crate: Option<&str>) -> String {
    let value = value.trim();
    let owned;
    let value = if let Some(rest) = value.strip_prefix("crate::") {
        owned = current_crate.map_or_else(|| rest.to_owned(), |krate| format!("{krate}::{rest}"));
        &owned
    } else {
        value.trim_start_matches("self::")
    };
    normalize_node_name(value)
}

fn normalize_node_name(value: &str) -> String {
    value
        .strip_prefix("impl ")
        .unwrap_or(value)
        .replace("::impl ", "::")
}

fn external_crate(reference: &SemanticReference, cargo: &CargoContext) -> Option<String> {
    let first = reference.target.split("::").next()?;
    if matches!(first, "std" | "core" | "alloc") {
        return Some(first.to_owned());
    }
    let krate = reference.crate_name.as_deref()?;
    cargo
        .crates
        .iter()
        .find(|descriptor| descriptor.name == krate)
        .and_then(|descriptor| descriptor.dependencies.get(first))
        .cloned()
}

fn target_leaf(target: &str) -> &str {
    target
        .rsplit([':', '.'])
        .find(|part| !part.is_empty())
        .unwrap_or(target)
        .trim_start_matches("r#")
}

fn is_target_kind(reference_kind: &str, node_kind: &str) -> bool {
    match reference_kind {
        "calls" => node_kind == "function",
        "invokes" => node_kind == "macro",
        "imports" => !matches!(node_kind, "import" | "implementation"),
        _ => true,
    }
}

fn semantic_root(
    analyzers: &[AnalyzerDescriptor],
    cargo: &CargoContext,
    nodes: &[SemanticNode],
    edges: &[SemanticEdge],
    references: &[SemanticReference],
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"symgliph:semantics:v3\0");
    for analyzer in analyzers {
        hash_field(&mut hasher, analyzer.id.as_bytes());
        hash_field(&mut hasher, analyzer.version.as_bytes());
    }
    for krate in &cargo.crates {
        hash_field(&mut hasher, krate.name.as_bytes());
        hash_field(&mut hasher, krate.package.as_bytes());
        hash_field(&mut hasher, krate.root.as_bytes());
        for dependency in &krate.dependencies {
            hash_field(&mut hasher, dependency.as_bytes());
        }
    }
    for node in nodes {
        hash_field(&mut hasher, node.id.as_bytes());
        hash_field(&mut hasher, node.analyzer.as_bytes());
        hash_field(&mut hasher, node.path.as_bytes());
        hash_optional(&mut hasher, node.crate_name.as_deref());
        hash_field(&mut hasher, node.kind.as_bytes());
        hash_field(&mut hasher, node.name.as_bytes());
        hash_field(&mut hasher, node.qualified_name.as_bytes());
        hash_field(&mut hasher, node.signature.as_bytes());
        hasher.update(&node.span.start.to_le_bytes());
        hasher.update(&node.span.end.to_le_bytes());
    }
    for edge in edges {
        hash_field(&mut hasher, edge.from.as_bytes());
        hash_field(&mut hasher, edge.to.as_bytes());
        hash_field(&mut hasher, edge.kind.as_bytes());
    }
    for reference in references {
        hash_field(&mut hasher, reference.id.as_bytes());
        hash_field(&mut hasher, reference.analyzer.as_bytes());
        hash_field(&mut hasher, reference.path.as_bytes());
        hash_optional(&mut hasher, reference.crate_name.as_deref());
        hash_optional(&mut hasher, reference.from.as_deref());
        hash_field(&mut hasher, reference.kind.as_bytes());
        hash_field(&mut hasher, reference.target.as_bytes());
        hash_optional(&mut hasher, reference.binding.as_deref());
        hasher.update(&reference.span.start.to_le_bytes());
        hasher.update(&reference.span.end.to_le_bytes());
        hash_optional(&mut hasher, reference.resolved_to.as_deref());
        hash_optional(&mut hasher, reference.external_crate.as_deref());
    }
    hasher.finalize().to_hex().to_string()
}

fn reference_id(
    analyzer: &str,
    file: &FileRecord,
    from: Option<&str>,
    kind: &str,
    target: &str,
    span: &ByteSpan,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"symgliph:semantic-reference:v1\0");
    hash_field(&mut hasher, analyzer.as_bytes());
    hash_field(&mut hasher, file.digest.as_bytes());
    hash_field(&mut hasher, file.path.as_bytes());
    hash_optional(&mut hasher, from);
    hash_field(&mut hasher, kind.as_bytes());
    hash_field(&mut hasher, target.as_bytes());
    hasher.update(&span.start.to_le_bytes());
    hasher.update(&span.end.to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

fn hash_optional(hasher: &mut blake3::Hasher, value: Option<&str>) {
    match value {
        Some(value) => {
            hasher.update(&[1]);
            hash_field(hasher, value.as_bytes());
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

pub(crate) fn node_id(
    analyzer: &str,
    file: &FileRecord,
    kind: &str,
    name: &str,
    span: &ByteSpan,
) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"symgliph:semantic-node:v1\0");
    hash_field(&mut hasher, analyzer.as_bytes());
    hash_field(&mut hasher, file.digest.as_bytes());
    hash_field(&mut hasher, file.path.as_bytes());
    hash_field(&mut hasher, kind.as_bytes());
    hash_field(&mut hasher, name.as_bytes());
    hasher.update(&span.start.to_le_bytes());
    hasher.update(&span.end.to_le_bytes());
    hasher.finalize().to_hex().to_string()
}

fn hash_field(hasher: &mut blake3::Hasher, value: &[u8]) {
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value);
}
