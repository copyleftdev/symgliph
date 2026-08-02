use std::fmt::Write;

use crate::CorpusManifest;

/// Stable rendering profile for deterministic SVG context glyphs.
pub const GLYPH_PROFILE_SVG_V1: &str = "symgliph.glyph/svg-v1";

/// Rendering controls for a corpus glyph.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlyphOptions {
    /// Square SVG view-box size.
    pub size: u32,
    /// Include a solid background instead of transparency.
    pub background: bool,
}

impl Default for GlyphOptions {
    fn default() -> Self {
        Self {
            size: 512,
            background: true,
        }
    }
}

/// Deterministic SVG renderer for [`CorpusManifest`].
#[derive(Clone, Debug, Default)]
pub struct GlyphRenderer {
    options: GlyphOptions,
}

impl GlyphRenderer {
    /// Create a renderer with explicit options.
    #[must_use]
    pub fn new(options: GlyphOptions) -> Self {
        Self { options }
    }

    /// Render a self-describing SVG visual fingerprint.
    ///
    /// Identity bars are derived from the BLAKE3 root. The central polygon is
    /// driven by corpus-scale and topology metrics. Exact reconstruction still
    /// requires the manifest and original bytes.
    #[must_use]
    pub fn render(&self, manifest: &CorpusManifest) -> String {
        let digest = digest_bytes(&manifest.root);
        let hue = u32::from(digest[0]) * 360 / 256;
        let accent_hue = (hue + 137) % 360;
        let size = self.options.size;
        let mut svg = String::new();

        let _ = write!(
            svg,
            r#"<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="title desc" viewBox="0 0 512 512" width="{size}" height="{size}" data-glyph-profile="{GLYPH_PROFILE_SVG_V1}" data-schema="{}" data-root="{}" data-semantic-root="{}">"#,
            escape_xml(&manifest.schema),
            escape_xml(&manifest.root),
            escape_xml(&manifest.semantics.root)
        );
        let _ = write!(
            svg,
            "<title id=\"title\">Symgliph {}</title><desc id=\"desc\">Visual fingerprint of {} files, {} bytes, root {}</desc>",
            &manifest.root[..12.min(manifest.root.len())],
            manifest.summary.files,
            manifest.summary.bytes,
            manifest.root
        );
        if self.options.background {
            svg.push_str("<rect width=\"512\" height=\"512\" rx=\"72\" fill=\"#0b0d12\"/>");
        }

        let _ = write!(
            svg,
            "<circle cx=\"256\" cy=\"256\" r=\"204\" fill=\"none\" stroke=\"hsl({hue} 82% 62%)\" stroke-width=\"3\" opacity=\".75\"/>"
        );
        svg.push_str("<g id=\"identity\" stroke-linecap=\"round\">");
        for (index, direction) in DIRECTIONS.iter().enumerate() {
            let byte = digest[index];
            let inner = 176_i64;
            let outer = 185_i64 + i64::from(byte % 28);
            let (x1, y1) = radial_point(*direction, inner);
            let (x2, y2) = radial_point(*direction, outer);
            let width = 2 + byte % 5;
            let lightness = 48 + byte % 29;
            let _ = write!(
                svg,
                "<path d=\"M{x1} {y1}L{x2} {y2}\" stroke=\"hsl({accent_hue} 78% {lightness}%)\" stroke-width=\"{width}\"/>"
            );
        }
        svg.push_str("</g>");

        svg.push_str("<g id=\"semantics\">");
        let kind_count = manifest.semantics.summary.kinds.len().max(1);
        for (index, (kind, count)) in manifest.semantics.summary.kinds.iter().enumerate() {
            let direction_index = index * DIRECTIONS.len() / kind_count;
            let (x, y) = radial_point(DIRECTIONS[direction_index], 148);
            let kind_hash = blake3::hash(kind.as_bytes());
            let kind_hue = u32::from(kind_hash.as_bytes()[0]) * 360 / 256;
            let radius = 3 + log_scale(*count) / 12;
            let _ = write!(
                svg,
                "<circle cx=\"{x}\" cy=\"{y}\" r=\"{radius}\" fill=\"hsl({kind_hue} 82% 66%)\"><title>{}: {count}</title></circle>",
                escape_xml(kind)
            );
        }
        svg.push_str("</g>");

        let references = manifest.semantics.summary.references;
        let resolved = manifest.semantics.summary.resolved_references;
        let external = manifest.semantics.summary.external_references;
        let resolution = resolved
            .saturating_mul(842)
            .checked_div(references)
            .unwrap_or(0);
        let _ = write!(
            svg,
            "<g id=\"resolution\" data-resolved=\"{resolved}\" data-external=\"{external}\" data-references=\"{references}\"><circle cx=\"256\" cy=\"256\" r=\"134\" fill=\"none\" stroke=\"#ffffff\" stroke-opacity=\".08\" stroke-width=\"2\"/><circle cx=\"256\" cy=\"256\" r=\"134\" fill=\"none\" stroke=\"hsl({accent_hue} 78% 64%)\" stroke-width=\"3\" stroke-dasharray=\"{resolution} 842\" transform=\"rotate(-90 256 256)\"><title>Resolved references: {resolved} of {references}</title></circle>"
        );
        let external_arc = external
            .saturating_mul(804)
            .checked_div(references)
            .unwrap_or(0);
        let external_hue = (accent_hue + 72) % 360;
        let _ = write!(
            svg,
            "<circle cx=\"256\" cy=\"256\" r=\"128\" fill=\"none\" stroke=\"hsl({external_hue} 70% 60%)\" stroke-width=\"2\" stroke-dasharray=\"{external_arc} 804\" transform=\"rotate(-90 256 256)\"><title>External references: {external} of {references}</title></circle></g>"
        );

        let metrics = normalized_metrics(manifest);
        let mut points = String::new();
        for (index, metric) in metrics.iter().enumerate() {
            let radius = 54 + i64::from(*metric) * 72 / 255;
            let (x, y) = radial_point(DIRECTIONS[index * 2], radius);
            let _ = write!(points, "{x},{y} ");
        }
        let _ = write!(
            svg,
            "<polygon id=\"structure\" points=\"{}\" fill=\"hsl({hue} 72% 48% / .28)\" stroke=\"hsl({hue} 85% 70%)\" stroke-width=\"4\" stroke-linejoin=\"round\"/>",
            points.trim_end()
        );

        let core_radius = 18 + digest[31] % 22;
        let _ = write!(
            svg,
            "<circle id=\"root\" cx=\"256\" cy=\"256\" r=\"{core_radius}\" fill=\"hsl({accent_hue} 80% 64%)\"/><circle cx=\"256\" cy=\"256\" r=\"7\" fill=\"#0b0d12\"/>"
        );
        svg.push_str("</svg>");
        svg
    }
}

const DIRECTIONS: [(i64, i64); 16] = [
    (0, -10_000),
    (3_827, -9_239),
    (7_071, -7_071),
    (9_239, -3_827),
    (10_000, 0),
    (9_239, 3_827),
    (7_071, 7_071),
    (3_827, 9_239),
    (0, 10_000),
    (-3_827, 9_239),
    (-7_071, 7_071),
    (-9_239, 3_827),
    (-10_000, 0),
    (-9_239, -3_827),
    (-7_071, -7_071),
    (-3_827, -9_239),
];

fn radial_point(direction: (i64, i64), radius: i64) -> (i64, i64) {
    (
        256 + direction.0 * radius / 10_000,
        256 + direction.1 * radius / 10_000,
    )
}

fn digest_bytes(hex: &str) -> [u8; 32] {
    let mut output = [0_u8; 32];
    for (index, byte) in output.iter_mut().enumerate() {
        let offset = index * 2;
        if let Some(pair) = hex.get(offset..offset + 2) {
            *byte = u8::from_str_radix(pair, 16).unwrap_or_default();
        }
    }
    output
}

fn normalized_metrics(manifest: &CorpusManifest) -> [u8; 8] {
    let summary = &manifest.summary;
    [
        log_scale(summary.files),
        log_scale(summary.bytes),
        log_scale(summary.lines),
        log_scale(summary.formats.len() as u64),
        log_scale(manifest.semantics.summary.nodes),
        log_scale(manifest.semantics.summary.kinds.len() as u64),
        linear_scale(u64::from(summary.max_depth), 16),
        linear_scale(summary.top_level_entries, 32),
    ]
}

fn log_scale(value: u64) -> u8 {
    if value == 0 {
        return 0;
    }
    let bits = 64 - value.leading_zeros();
    let lower = 1_u64 << (bits - 1);
    let fraction = if bits >= 64 {
        0
    } else {
        u32::try_from((value - lower) * 16 / lower).unwrap_or(15)
    };
    ((bits * 16 + fraction).min(255)) as u8
}

fn linear_scale(value: u64, full_scale: u64) -> u8 {
    u8::try_from((value.min(full_scale) * 255) / full_scale).unwrap_or(255)
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{CargoContext, CorpusSummary, InclusionPolicy, SemanticGraph, SemanticSummary};

    #[test]
    fn renderer_is_deterministic_and_embeds_identity() {
        let manifest = CorpusManifest {
            schema: "symgliph.manifest/v4".to_owned(),
            root: "01".repeat(32),
            policy: InclusionPolicy::default(),
            summary: CorpusSummary {
                files: 3,
                bytes: 144,
                lines: 12,
                binary_files: 0,
                largest_file_bytes: 80,
                max_depth: 2,
                top_level_entries: 2,
                formats: BTreeMap::from([("rust".to_owned(), 3)]),
            },
            semantics: SemanticGraph {
                schema: "symgliph.semantics/v3".to_owned(),
                root: "02".repeat(32),
                analyzers: Vec::new(),
                cargo: CargoContext::default(),
                summary: SemanticSummary::default(),
                nodes: Vec::new(),
                edges: Vec::new(),
                references: Vec::new(),
            },
            files: Vec::new(),
        };
        let renderer = GlyphRenderer::default();
        let first = renderer.render(&manifest);
        let second = renderer.render(&manifest);
        assert_eq!(first, second);
        assert!(first.contains(&format!("data-root=\"{}\"", manifest.root)));
        assert!(first.contains("id=\"identity\""));
        assert!(first.contains("id=\"structure\""));
        assert!(first.contains("id=\"semantics\""));
        assert!(first.contains("id=\"resolution\""));
    }

    #[test]
    fn renderer_accepts_the_full_digest_byte_range() {
        let manifest = CorpusManifest {
            schema: "symgliph.manifest/v4".to_owned(),
            root: "ff".repeat(32),
            policy: InclusionPolicy::default(),
            summary: CorpusSummary {
                files: 1,
                bytes: 1,
                lines: 1,
                binary_files: 0,
                largest_file_bytes: 1,
                max_depth: 1,
                top_level_entries: 1,
                formats: BTreeMap::from([("rust".to_owned(), 1)]),
            },
            semantics: SemanticGraph {
                schema: "symgliph.semantics/v3".to_owned(),
                root: "ff".repeat(32),
                analyzers: Vec::new(),
                cargo: CargoContext::default(),
                summary: SemanticSummary {
                    nodes: 1,
                    edges: 0,
                    references: 1,
                    resolved_references: 1,
                    unresolved_references: 0,
                    external_references: 0,
                    kinds: BTreeMap::from([("function".to_owned(), 1)]),
                },
                nodes: Vec::new(),
                edges: Vec::new(),
                references: Vec::new(),
            },
            files: Vec::new(),
        };

        let svg = GlyphRenderer::default().render(&manifest);
        assert!(svg.contains("hsl(358"));
    }
}
