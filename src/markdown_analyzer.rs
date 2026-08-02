use crate::{
    AnalysisSource, Analyzer, AnalyzerDescriptor, ByteSpan, Error, FileAnalysis, SemanticEdge,
    SemanticNode,
};

/// Lightweight analyzer for Markdown documents and heading-delimited sections.
#[derive(Clone, Copy, Debug, Default)]
pub struct MarkdownAnalyzer;

impl Analyzer for MarkdownAnalyzer {
    fn descriptor(&self) -> AnalyzerDescriptor {
        AnalyzerDescriptor::new("symgliph.markdown", "1")
    }

    fn supports(&self, file: &crate::FileRecord) -> bool {
        file.format == "markdown"
    }

    fn analyze(&self, source: AnalysisSource<'_>) -> crate::Result<FileAnalysis> {
        let text = std::str::from_utf8(source.bytes).map_err(|error| Error::Analysis {
            analyzer: self.descriptor().id,
            path: source.record.path.clone(),
            message: error.to_string(),
        })?;
        let descriptor = self.descriptor();
        let document_name = document_name(&source.record.path);
        let end_line = source.record.lines.max(1);
        let document = SemanticNode::new(
            &descriptor,
            source.record,
            "document",
            &document_name,
            &document_name,
            ByteSpan {
                start: 0,
                end: source.record.bytes,
                start_line: 1,
                end_line,
            },
        )
        .qualified(format!("{document_name}::document"));
        let headings = headings(text);
        let mut nodes = vec![document.clone()];
        let mut edges = Vec::new();
        for (index, heading) in headings.iter().enumerate() {
            let end = headings[index + 1..]
                .iter()
                .find(|candidate| candidate.level <= heading.level)
                .map_or(source.bytes.len(), |candidate| candidate.start);
            let end_line = line_number(&source.bytes[..end]);
            let section = SemanticNode::new(
                &descriptor,
                source.record,
                "section",
                &heading.title,
                format!("{} {}", "#".repeat(heading.level), heading.title),
                ByteSpan {
                    start: heading.start as u64,
                    end: end as u64,
                    start_line: heading.line,
                    end_line,
                },
            )
            .qualified(format!("{document_name}::{}", heading.title));
            edges.push(SemanticEdge::new(&document.id, &section.id, "contains"));
            nodes.push(section);
        }
        Ok(FileAnalysis {
            nodes,
            edges,
            references: Vec::new(),
        })
    }
}

#[derive(Debug)]
struct Heading {
    start: usize,
    line: u64,
    level: usize,
    title: String,
}

fn headings(text: &str) -> Vec<Heading> {
    let mut result = Vec::new();
    let mut offset = 0_usize;
    for (index, line) in text.split_inclusive('\n').enumerate() {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let level = trimmed.bytes().take_while(|byte| *byte == b'#').count();
        if (1..=6).contains(&level)
            && trimmed
                .as_bytes()
                .get(level)
                .is_some_and(u8::is_ascii_whitespace)
        {
            let title = trimmed[level..]
                .trim()
                .trim_end_matches('#')
                .trim()
                .to_owned();
            if !title.is_empty() {
                result.push(Heading {
                    start: offset,
                    line: u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1),
                    level,
                    title,
                });
            }
        }
        offset += line.len();
    }
    result
}

fn document_name(path: &str) -> String {
    let mut components = path.rsplit('/');
    let file = components.next().unwrap_or(path);
    if file.eq_ignore_ascii_case("system.md") {
        components.next().unwrap_or(file).to_owned()
    } else {
        file.strip_suffix(".md").unwrap_or(file).to_owned()
    }
}

fn line_number(bytes: &[u8]) -> u64 {
    u64::try_from(memchr::memchr_iter(b'\n', bytes).count())
        .unwrap_or(u64::MAX)
        .saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FileRecord;

    #[test]
    fn extracts_document_and_nested_heading_sections() {
        let bytes = b"# IDENTITY\nPurpose.\n\n## Detail\nMore.\n\n# OUTPUT\nExact.\n";
        let record = FileRecord {
            path: "patterns/analyze_claims/system.md".to_owned(),
            digest: blake3::hash(bytes).to_hex().to_string(),
            bytes: bytes.len() as u64,
            lines: 8,
            format: "markdown".to_owned(),
            depth: 3,
        };
        let analysis = MarkdownAnalyzer
            .analyze(AnalysisSource {
                record: &record,
                bytes,
            })
            .unwrap();

        assert_eq!(analysis.nodes.len(), 4);
        assert_eq!(analysis.edges.len(), 3);
        let identity = analysis
            .nodes
            .iter()
            .find(|node| node.name == "IDENTITY")
            .unwrap();
        let start = usize::try_from(identity.span.start).unwrap();
        let end = usize::try_from(identity.span.end).unwrap();
        assert_eq!(
            &bytes[start..end],
            b"# IDENTITY\nPurpose.\n\n## Detail\nMore.\n\n"
        );
        assert_eq!(identity.qualified_name, "analyze_claims::IDENTITY");
    }
}
