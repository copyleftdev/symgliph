use tree_sitter::{Node, Parser};

use crate::{
    AnalysisSource, Analyzer, AnalyzerDescriptor, ByteSpan, Error, FileAnalysis, Result,
    SemanticEdge, SemanticNode, SemanticReference,
};

const ANALYZER_ID: &str = "symgliph.rust.tree-sitter";

/// Built-in Rust syntax analyzer powered by Tree-sitter.
#[derive(Clone, Copy, Debug, Default)]
pub struct RustAnalyzer;

impl Analyzer for RustAnalyzer {
    fn descriptor(&self) -> AnalyzerDescriptor {
        AnalyzerDescriptor::new(ANALYZER_ID, "2")
    }

    fn supports(&self, file: &crate::FileRecord) -> bool {
        file.format == "rust"
    }

    fn analyze(&self, source: AnalysisSource<'_>) -> Result<FileAnalysis> {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .map_err(|error| analysis_error(source.record, error.to_string()))?;
        let tree = parser
            .parse(source.bytes, None)
            .ok_or_else(|| analysis_error(source.record, "parser returned no tree"))?;
        let mut analysis = FileAnalysis::default();
        let scope = file_scope(&source.record.path);
        walk(tree.root_node(), source, None, &scope, &mut analysis);
        Ok(analysis)
    }
}

fn file_scope(path: &str) -> String {
    let mut components: Vec<&str> = path.split('/').collect();
    if components.first() == Some(&"src") {
        components.remove(0);
    }
    let Some(file) = components.pop() else {
        return String::new();
    };
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if !matches!(stem, "lib" | "main" | "mod") {
        components.push(stem);
    }
    components.join("::")
}

fn walk(
    node: Node<'_>,
    source: AnalysisSource<'_>,
    parent: Option<&str>,
    scope: &str,
    analysis: &mut FileAnalysis,
) {
    let extracted = classify(node).map(|kind| make_node(node, source, kind, scope));
    let current_id = if let Some(semantic) = extracted {
        if let Some(parent) = parent {
            analysis
                .edges
                .push(SemanticEdge::new(parent, &semantic.id, "contains"));
        }
        let id = semantic.id.clone();
        analysis.nodes.push(semantic);
        Some(id)
    } else {
        None
    };
    let current_parent = current_id.as_deref().or(parent);
    let current_scope = current_id
        .as_ref()
        .and_then(|id| analysis.nodes.iter().find(|node| node.id == *id))
        .map_or_else(|| scope.to_owned(), |node| node.qualified_name.clone());

    extract_references(node, source, current_parent, analysis);

    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, current_parent, &current_scope, analysis);
    }
}

fn classify(node: Node<'_>) -> Option<&'static str> {
    match node.kind() {
        "function_item" => Some("function"),
        "struct_item" => Some("struct"),
        "enum_item" => Some("enum"),
        "trait_item" => Some("trait"),
        "type_item" | "associated_type" => Some("type_alias"),
        "const_item" => Some("constant"),
        "static_item" => Some("static"),
        "mod_item" => Some("module"),
        "impl_item" => Some("implementation"),
        "macro_definition" => Some("macro"),
        "use_declaration" => Some("import"),
        _ => None,
    }
}

fn make_node(node: Node<'_>, source: AnalysisSource<'_>, kind: &str, scope: &str) -> SemanticNode {
    let span = byte_span(node);
    let signature = signature(node, source.bytes);
    let name = node
        .child_by_field_name("name")
        .and_then(|name| source.bytes.get(name.byte_range()))
        .and_then(|name| std::str::from_utf8(name).ok())
        .map_or_else(|| signature.clone(), str::to_owned);
    let qualified_name = if scope.is_empty() {
        name.clone()
    } else {
        format!("{scope}::{name}")
    };
    SemanticNode::new(
        &AnalyzerDescriptor::new(ANALYZER_ID, "2"),
        source.record,
        kind,
        name,
        signature,
        span,
    )
    .qualified(qualified_name)
}

fn extract_references(
    node: Node<'_>,
    source: AnalysisSource<'_>,
    parent: Option<&str>,
    analysis: &mut FileAnalysis,
) {
    let Some(parent) = parent else {
        return;
    };
    let descriptor = AnalyzerDescriptor::new(ANALYZER_ID, "2");
    match node.kind() {
        "call_expression" => {
            if let Some(target_node) = node.child_by_field_name("function")
                && let Some(target) = reference_target(target_node, source.bytes)
            {
                analysis.references.push(SemanticReference::new(
                    &descriptor,
                    source.record,
                    Some(parent.to_owned()),
                    "calls",
                    target,
                    byte_span(target_node),
                ));
            }
        }
        "macro_invocation" => {
            if let Some(target_node) = node.named_child(0)
                && let Some(target) = reference_target(target_node, source.bytes)
            {
                analysis.references.push(SemanticReference::new(
                    &descriptor,
                    source.record,
                    Some(parent.to_owned()),
                    "invokes",
                    target,
                    byte_span(target_node),
                ));
            }
        }
        "use_declaration" => {
            let declaration = node_text(node, source.bytes);
            for (target, binding) in import_targets(declaration) {
                analysis.references.push(
                    SemanticReference::new(
                        &descriptor,
                        source.record,
                        Some(parent.to_owned()),
                        "imports",
                        target,
                        byte_span(node),
                    )
                    .binding(binding),
                );
            }
        }
        _ => {}
    }
}

fn reference_target(node: Node<'_>, source: &[u8]) -> Option<String> {
    match node.kind() {
        "field_expression" => {
            let field = node
                .child_by_field_name("field")
                .and_then(|field| reference_target(field, source))?;
            let receiver = node
                .child_by_field_name("value")
                .map(|value| node_text(value, source).trim());
            if receiver == Some("self") {
                Some(format!("Self::{field}"))
            } else {
                Some(field)
            }
        }
        "generic_function" => node
            .child_by_field_name("function")
            .or_else(|| node.named_child(0))
            .and_then(|function| reference_target(function, source)),
        _ => {
            let target = node_text(node, source).trim();
            (!target.is_empty()).then(|| target.trim_end_matches('!').to_owned())
        }
    }
}

fn import_targets(declaration: &str) -> Vec<(String, String)> {
    let path = declaration
        .trim()
        .split_once("use ")
        .map_or(declaration, |(_, path)| path)
        .trim_end_matches(';')
        .trim();
    if path.ends_with('*') {
        return Vec::new();
    }
    if let Some((prefix, rest)) = path.split_once('{') {
        let prefix = prefix.trim_end_matches("::").trim();
        let members = rest.rsplit_once('}').map_or(rest, |(members, _)| members);
        return members
            .split(',')
            .map(str::trim)
            .filter(|member| !member.is_empty() && *member != "self" && *member != "*")
            .map(|member| {
                let (target, binding) = member
                    .split_once(" as ")
                    .map_or((member, target_leaf_name(member)), |(target, binding)| {
                        (target, binding)
                    });
                (format!("{prefix}::{target}"), binding.to_owned())
            })
            .collect();
    }
    let (target, binding) = path
        .split_once(" as ")
        .map_or((path, target_leaf_name(path)), |(target, binding)| {
            (target, binding)
        });
    vec![(target.to_owned(), binding.to_owned())]
}

fn target_leaf_name(target: &str) -> &str {
    target
        .rsplit("::")
        .find(|component| !component.is_empty())
        .unwrap_or(target)
}

fn byte_span(node: Node<'_>) -> ByteSpan {
    ByteSpan {
        start: node.start_byte() as u64,
        end: node.end_byte() as u64,
        start_line: node.start_position().row as u64 + 1,
        end_line: node.end_position().row as u64 + 1,
    }
}

fn node_text<'a>(node: Node<'_>, source: &'a [u8]) -> &'a str {
    source
        .get(node.byte_range())
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .unwrap_or_default()
}

fn signature(node: Node<'_>, source: &[u8]) -> String {
    let bytes = source.get(node.byte_range()).unwrap_or_default();
    let end = bytes
        .iter()
        .position(|byte| *byte == b'{')
        .unwrap_or(bytes.len());
    let declaration = std::str::from_utf8(&bytes[..end]).unwrap_or_default();
    let normalized = declaration.split_whitespace().collect::<Vec<_>>().join(" ");
    normalized.chars().take(240).collect()
}

fn analysis_error(record: &crate::FileRecord, message: impl Into<String>) -> Error {
    Error::Analysis {
        analyzer: ANALYZER_ID.to_owned(),
        path: record.path.clone(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use crate::CorpusBuilder;

    #[test]
    fn extracts_rust_symbols_and_containment() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            "use std::fmt;\nstruct Glyph;\nimpl Glyph { fn render(&self) {} }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let kinds = &manifest.semantics.summary.kinds;
        assert_eq!(kinds.get("import"), Some(&1));
        assert_eq!(kinds.get("struct"), Some(&1));
        assert_eq!(kinds.get("implementation"), Some(&1));
        assert_eq!(kinds.get("function"), Some(&1));
        assert!(
            manifest
                .semantics
                .edges
                .iter()
                .any(|edge| edge.kind == "contains")
        );
    }

    #[test]
    fn resolves_local_calls_and_imported_definitions() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            "struct Glyph;\nuse crate::Glyph;\nfn helper() {}\nfn render() { helper(); missing(); }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let references = &manifest.semantics.references;
        assert!(references.iter().any(|reference| {
            reference.kind == "calls"
                && reference.target == "helper"
                && reference.resolved_to.is_some()
        }));
        assert!(references.iter().any(|reference| {
            reference.kind == "calls"
                && reference.target == "missing"
                && reference.resolved_to.is_none()
        }));
        assert!(references.iter().any(|reference| {
            reference.kind == "imports"
                && reference.target == "crate::Glyph"
                && reference.resolved_to.is_some()
        }));
    }

    #[test]
    fn does_not_guess_between_ambiguous_targets() {
        let directory = tempdir().unwrap();
        fs::write(directory.path().join("a.rs"), "fn helper() {}\n").unwrap();
        fs::write(directory.path().join("b.rs"), "fn helper() {}\n").unwrap();
        fs::write(directory.path().join("c.rs"), "fn caller() { helper(); }\n").unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let reference = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "helper")
            .unwrap();
        assert!(reference.resolved_to.is_none());
    }

    #[test]
    fn qualified_external_call_does_not_resolve_by_leaf_name() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            "struct Local; impl Local { fn new() {} } fn caller() { Vec::new(); }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let reference = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "Vec::new")
            .unwrap();
        assert!(reference.resolved_to.is_none());
    }

    #[test]
    fn follows_local_import_aliases() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            "mod tools { pub fn helper() {} }\nuse crate::tools::helper as run;\nfn caller() { run(); }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let reference = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.kind == "calls" && reference.target == "run")
            .unwrap();
        let target = manifest
            .semantics
            .resolved_target(reference)
            .expect("alias should resolve to its imported definition");
        assert_eq!(target.name, "helper");
    }

    #[test]
    fn cargo_context_qualifies_crate_paths_and_dependencies() {
        let directory = tempdir().unwrap();
        fs::create_dir(directory.path().join("src")).unwrap();
        fs::create_dir_all(directory.path().join("vendor/outside/src")).unwrap();
        fs::write(
            directory.path().join("Cargo.toml"),
            "[package]\nname='sample-app'\nversion='0.1.0'\nedition='2024'\n[dependencies]\noutside={path='vendor/outside'}\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("vendor/outside/Cargo.toml"),
            "[package]\nname='outside'\nversion='0.1.0'\nedition='2024'\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("vendor/outside/src/lib.rs"),
            "pub fn dependency() {}\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("src/lib.rs"),
            "fn local() {}\nfn caller() { crate::local(); outside::dependency(); }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let local = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "crate::local")
            .unwrap();
        assert!(local.resolved_to.is_some());
        let external = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "outside::dependency")
            .unwrap();
        assert_eq!(external.external_crate.as_deref(), Some("outside"));
        assert_eq!(manifest.semantics.cargo.crates[0].name, "sample_app");
    }

    #[test]
    fn resolves_crate_root_reexports_in_child_modules() {
        let directory = tempdir().unwrap();
        fs::create_dir(directory.path().join("src")).unwrap();
        fs::write(
            directory.path().join("Cargo.toml"),
            "[package]\nname='reexports'\nversion='0.1.0'\nedition='2024'\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("src/lib.rs"),
            "mod child; mod tools { pub fn helper() {} } pub use tools::helper as run;\n",
        )
        .unwrap();
        fs::write(
            directory.path().join("src/child.rs"),
            "use crate::run; pub fn caller() { run(); }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let call = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.kind == "calls" && reference.target == "run")
            .unwrap();
        let target = manifest
            .semantics
            .resolved_target(call)
            .expect("re-exported call should resolve");
        assert_eq!(target.name, "helper");
    }

    #[test]
    fn resolves_self_method_calls_to_the_containing_implementation() {
        let directory = tempdir().unwrap();
        fs::write(
            directory.path().join("lib.rs"),
            "struct Glyph; impl Glyph { fn render(&self) {} fn call(&self) { self.render(); } }\n",
        )
        .unwrap();

        let manifest = CorpusBuilder::new(directory.path()).build().unwrap();
        let call = manifest
            .semantics
            .references
            .iter()
            .find(|reference| reference.target == "Self::render")
            .unwrap();
        let target = manifest
            .semantics
            .resolved_target(call)
            .expect("self method should resolve inside its implementation");
        assert_eq!(target.name, "render");

        let index = manifest.semantics.index();
        assert_eq!(index.named("render").unwrap().len(), 1);
        assert_eq!(index.kind("function").unwrap().len(), 2);
        assert_eq!(index.path("lib.rs").unwrap().len(), 4);
    }
}
