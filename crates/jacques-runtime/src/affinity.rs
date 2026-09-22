//! Offline, read-only Affinity sidecar and export inspection.
//!
//! Native Affinity documents are deliberately treated as opaque bytes. This
//! integration neither launches Affinity nor interprets its proprietary file
//! format; it validates the explicitly declared sidecar and portable exports.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jacques_core::content_digest;
use jacques_interop_affinity::{
    Accessibility, AffinityExport, AffinitySidecar, Dimensions, ExportFormat,
    validate_affinity_sidecar_yaml,
};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Serialize;

use crate::Workspace;
#[cfg(unix)]
use crate::secure_apply::{SecureReadError, SecureReadWorkspace};

const INSPECTION_SCHEMA_VERSION: &str = "jacques-affinity-inspection/v1";
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const INVALID_SIDECAR_PATH: &str = "<invalid-sidecar-path>";
const MAX_SIDECAR_BYTES: usize = 1024 * 1024;
const MAX_AFFINITY_SOURCE_BYTES: usize = 64 * 1024 * 1024;
const MAX_PORTABLE_EXPORT_BYTES: usize = 16 * 1024 * 1024;
const MAX_SVG_EVENTS: usize = 100_000;
const MAX_SVG_ELEMENT_BYTES: usize = 128 * 1024;
const MAX_SVG_ATTRIBUTES_PER_ELEMENT: usize = 256;
const MAX_SVG_ATTRIBUTE_VALUE_BYTES: usize = 32 * 1024;
const MAX_SVG_ACCESSIBLE_TEXT_BYTES: usize = 16 * 1024;

/// Read-only evidence observed for a sidecar-declared opaque source file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinityObservedSource {
    /// The normalized repository-relative source path.
    pub path: String,
    /// SHA-256 digest computed from the opaque source bytes.
    pub digest: String,
}

/// Read-only evidence observed for one sidecar-declared portable export.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinityObservedExport {
    /// Semantic asset identity from the sidecar.
    pub asset_id: String,
    /// Required sidecar variant satisfied by this export.
    pub variant: String,
    /// Declared portable export format.
    pub format: ExportFormat,
    /// The normalized repository-relative export path.
    pub path: String,
    /// SHA-256 digest computed from the inspected export bytes.
    pub digest: String,
    /// Observed SVG viewBox or PNG dimensions when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_box: Option<String>,
    /// Observed PNG dimensions when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Dimensions>,
    /// Observed SVG accessible title when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Observed SVG accessible description when available.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Deterministic read-only result for one explicitly selected Affinity sidecar.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinityInspection {
    /// Fixed inspection schema identity.
    pub schema_version: String,
    /// Normalized repository-relative sidecar path.
    pub sidecar_path: String,
    /// Sanitized parsed-sidecar summary when its authored validation succeeded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidecar: Option<AffinitySidecarSummary>,
    /// Opaque source evidence when it could be inspected safely.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<AffinityObservedSource>,
    /// Portable export evidence in sidecar order.
    pub exports: Vec<AffinityObservedExport>,
    /// Sidecar and filesystem/export diagnostics.
    pub report: ValidationReport,
}

/// Inspection-safe summary of a parsed Affinity sidecar.
///
/// This intentionally omits arbitrary `x-*` extension data from the local
/// inspection JSON boundary.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinitySidecarSummary {
    /// Authored schema revision.
    pub schema_version: u32,
    /// Authored sidecar kind.
    pub kind: String,
    /// Declared source file, still relative to the selected sidecar.
    pub source_file: String,
    /// Declared source application identifier.
    pub source_application: String,
    /// Stable semantic asset identities in sidecar order.
    pub asset_ids: Vec<String>,
}

impl From<&AffinitySidecar> for AffinitySidecarSummary {
    fn from(sidecar: &AffinitySidecar) -> Self {
        Self {
            schema_version: sidecar.schema_version,
            kind: sidecar.kind.clone(),
            source_file: sidecar.source.file.clone(),
            source_application: sidecar.source.application.clone(),
            asset_ids: sidecar
                .assets
                .iter()
                .map(|asset| asset.id.clone())
                .collect(),
        }
    }
}

#[cfg(unix)]
struct AffinityWorkspaceReader {
    inner: SecureReadWorkspace,
}

#[cfg(unix)]
impl AffinityWorkspaceReader {
    fn open(root: &Path) -> Result<Self, AffinityPathReadError> {
        SecureReadWorkspace::open(root)
            .map(|inner| Self { inner })
            .map_err(|error| match error {
                SecureReadError::Unsafe => AffinityPathReadError::Unsafe,
                SecureReadError::TooLarge => AffinityPathReadError::TooLarge,
            })
    }
}

#[cfg(not(unix))]
struct AffinityWorkspaceReader;

#[cfg(not(unix))]
impl AffinityWorkspaceReader {
    fn open(_: &Path) -> Result<Self, AffinityPathReadError> {
        Err(AffinityPathReadError::Unsupported)
    }
}

impl AffinityInspection {
    /// Returns true only when every sidecar, source, and export check passed.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.sidecar.is_some() && self.report.is_valid()
    }
}

/// Inspects one explicitly supplied Affinity sidecar without writing or launching anything.
///
/// The selected sidecar path must be normalized and repository-relative. Source and export
/// paths resolve from its directory; their `..` components are allowed only while remaining
/// within the workspace, and every existing component must be non-symbolic-link.
#[must_use]
pub fn inspect_affinity_sidecar(workspace: &Workspace, sidecar_path: &str) -> AffinityInspection {
    let mut diagnostics = Vec::new();
    let sidecar_path = match normalized_workspace_path(sidecar_path) {
        Ok(path) => path,
        Err(message) => {
            diagnostics.push(runtime_diagnostic("JACQUES-AFF-101", message, "/sidecar"));
            return inspection(INVALID_SIDECAR_PATH, None, None, Vec::new(), diagnostics);
        }
    };
    let reader = match AffinityWorkspaceReader::open(&workspace.root) {
        Ok(reader) => reader,
        Err(error) => {
            diagnostics.push(path_read_diagnostic(&error, "/workspace"));
            return inspection(&sidecar_path, None, None, Vec::new(), diagnostics);
        }
    };
    let sidecar_bytes = match read_regular_workspace_file(&reader, &sidecar_path, MAX_SIDECAR_BYTES)
    {
        Ok(bytes) => bytes,
        Err(error) => {
            diagnostics.push(path_read_diagnostic(&error, "/sidecar"));
            return inspection(&sidecar_path, None, None, Vec::new(), diagnostics);
        }
    };
    let Ok(sidecar_source) = String::from_utf8(sidecar_bytes) else {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-102",
            "Affinity sidecar must be a UTF-8 regular file.",
            "/sidecar",
        ));
        return inspection(&sidecar_path, None, None, Vec::new(), diagnostics);
    };
    let validation = validate_affinity_sidecar_yaml(&sidecar_source);
    diagnostics.extend(with_sidecar_path(
        validation.report.diagnostics(),
        &sidecar_path,
    ));
    let sidecar_is_valid = validation.is_valid();
    let sidecar = validation.sidecar;
    if !sidecar_is_valid {
        return inspection(
            &sidecar_path,
            sidecar.as_ref().map(AffinitySidecarSummary::from),
            None,
            Vec::new(),
            diagnostics,
        );
    }
    let Some(sidecar) = sidecar else {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-102",
            "Affinity sidecar could not be decoded after validation.",
            "/sidecar",
        ));
        return inspection(&sidecar_path, None, None, Vec::new(), diagnostics);
    };
    let source = inspect_source(&reader, &sidecar_path, &sidecar, &mut diagnostics);
    let exports = inspect_exports(&reader, &sidecar_path, &sidecar, &mut diagnostics);
    inspection(
        &sidecar_path,
        Some(AffinitySidecarSummary::from(&sidecar)),
        source,
        exports,
        diagnostics,
    )
}

fn inspection(
    sidecar_path: &str,
    sidecar: Option<AffinitySidecarSummary>,
    source: Option<AffinityObservedSource>,
    exports: Vec<AffinityObservedExport>,
    diagnostics: Vec<Diagnostic>,
) -> AffinityInspection {
    AffinityInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        sidecar_path: sidecar_path.to_owned(),
        sidecar,
        source,
        exports,
        report: ValidationReport::new(diagnostics),
    }
}

fn inspect_source(
    reader: &AffinityWorkspaceReader,
    sidecar_path: &str,
    sidecar: &AffinitySidecar,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<AffinityObservedSource> {
    let path = match resolve_from_sidecar(sidecar_path, &sidecar.source.file) {
        Ok(path) => path,
        Err(message) => {
            diagnostics.push(runtime_diagnostic(
                "JACQUES-AFF-101",
                message,
                "/source/file",
            ));
            return None;
        }
    };
    let bytes = match read_regular_workspace_file(reader, &path, MAX_AFFINITY_SOURCE_BYTES) {
        Ok(bytes) => bytes,
        Err(error) => {
            diagnostics.push(path_read_diagnostic(&error, "/source/file"));
            return None;
        }
    };
    let digest = content_digest(&bytes);
    if sidecar
        .source
        .digest
        .as_deref()
        .is_some_and(|expected| expected != digest)
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-103",
            "Opaque Affinity source digest differs from the sidecar declaration.",
            "/source/digest",
        ));
    }
    Some(AffinityObservedSource { path, digest })
}

fn inspect_exports(
    reader: &AffinityWorkspaceReader,
    sidecar_path: &str,
    sidecar: &AffinitySidecar,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<AffinityObservedExport> {
    let mut observed = Vec::new();
    for (asset_index, asset) in sidecar.assets.iter().enumerate() {
        for (export_index, export) in asset.exports.iter().enumerate() {
            let pointer = format!("/assets/{asset_index}/exports/{export_index}");
            let path = match resolve_from_sidecar(sidecar_path, &export.path) {
                Ok(path) => path,
                Err(message) => {
                    diagnostics.push(runtime_diagnostic(
                        "JACQUES-AFF-101",
                        message,
                        &format!("{pointer}/path"),
                    ));
                    continue;
                }
            };
            let bytes = match read_regular_workspace_file(reader, &path, MAX_PORTABLE_EXPORT_BYTES)
            {
                Ok(bytes) => bytes,
                Err(error) => {
                    diagnostics.push(path_read_diagnostic(&error, &format!("{pointer}/path")));
                    continue;
                }
            };
            let digest = content_digest(&bytes);
            if digest != export.digest {
                diagnostics.push(runtime_diagnostic(
                    "JACQUES-AFF-104",
                    "Export digest differs from the sidecar declaration.",
                    &format!("{pointer}/digest"),
                ));
            }
            let analysis = match export.format {
                ExportFormat::Svg => inspect_svg(&bytes, export, &pointer, diagnostics),
                ExportFormat::Png => inspect_png(&bytes, export, &pointer, diagnostics),
            };
            if let Some(analysis) = analysis {
                observed.push(AffinityObservedExport {
                    asset_id: asset.id.clone(),
                    variant: export.variant.clone(),
                    format: export.format,
                    path,
                    digest,
                    view_box: analysis.view_box,
                    dimensions: analysis.dimensions,
                    title: analysis.title,
                    description: analysis.description,
                });
            }
        }
    }
    observed
}

#[derive(Default)]
struct ExportAnalysis {
    view_box: Option<String>,
    dimensions: Option<Dimensions>,
    title: Option<String>,
    description: Option<String>,
}

fn inspect_png(
    bytes: &[u8],
    export: &AffinityExport,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExportAnalysis> {
    let Some((width, height)) = png_dimensions(bytes) else {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-105",
            "Declared PNG export does not contain a valid PNG signature and IHDR header.",
            pointer,
        ));
        return None;
    };
    let dimensions = Dimensions {
        width,
        height,
        extensions: serde_json::Map::default(),
    };
    if export
        .dimensions
        .as_ref()
        .is_some_and(|expected| expected != &dimensions)
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-106",
            "PNG dimensions differ from the sidecar declaration.",
            &format!("{pointer}/dimensions"),
        ));
    }
    Some(ExportAnalysis {
        dimensions: Some(dimensions),
        ..ExportAnalysis::default()
    })
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 24
        || bytes.get(..8) != Some(PNG_SIGNATURE)
        || bytes.get(12..16) != Some(b"IHDR")
    {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    (width > 0 && height > 0).then_some((width, height))
}

fn inspect_svg(
    bytes: &[u8],
    export: &AffinityExport,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExportAnalysis> {
    let analysis = match analyze_svg(bytes) {
        Ok(analysis) => analysis,
        Err(message) => {
            diagnostics.push(runtime_diagnostic("JACQUES-AFF-105", message, pointer));
            return None;
        }
    };
    if export
        .view_box
        .as_deref()
        .is_some_and(|expected| analysis.view_box.as_deref() != Some(expected.trim()))
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-107",
            "SVG viewBox differs from the sidecar declaration.",
            &format!("{pointer}/viewBox"),
        ));
    }
    if analysis.duplicate_id {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-108",
            "SVG contains a duplicate id attribute.",
            pointer,
        ));
    }
    validate_svg_fonts(&analysis, export, pointer, diagnostics);
    if !export.allow_raster_embedding.unwrap_or(false) && analysis.has_raster_embedding {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-110",
            "SVG contains a data-URI raster embedding, which this export forbids.",
            pointer,
        ));
    }
    if analysis.has_external_resource {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-112",
            "SVG contains a resource reference outside its declared portable bytes.",
            pointer,
        ));
    }
    validate_svg_raw_colors(&analysis, export, pointer, diagnostics);
    validate_svg_accessibility(
        &analysis,
        export.accessibility.as_ref(),
        pointer,
        diagnostics,
    );
    Some(ExportAnalysis {
        view_box: analysis.view_box,
        title: nonempty(&analysis.title),
        description: nonempty(&analysis.description),
        ..ExportAnalysis::default()
    })
}

#[allow(clippy::struct_excessive_bools)]
#[derive(Default)]
struct SvgAnalysis {
    found_svg: bool,
    view_box: Option<String>,
    duplicate_id: bool,
    has_raster_embedding: bool,
    has_external_resource: bool,
    uses_text: bool,
    fonts: BTreeSet<String>,
    raw_colors: BTreeSet<String>,
    title: String,
    description: String,
}

fn analyze_svg(bytes: &[u8]) -> Result<SvgAnalysis, String> {
    let mut reader = Reader::from_reader(std::io::Cursor::new(bytes));
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut analysis = SvgAnalysis::default();
    let mut ids = BTreeSet::new();
    let mut depth = 0_usize;
    let mut title_depth = None;
    let mut description_depth = None;
    let mut event_count = 0_usize;

    loop {
        let event = reader.read_event_into(&mut buffer);
        event_count += 1;
        if event_count > MAX_SVG_EVENTS {
            return Err("SVG exceeds this route's fixed event limit.".to_owned());
        }
        match event {
            Ok(Event::Start(element)) => {
                depth += 1;
                inspect_svg_element(
                    &element,
                    &mut analysis,
                    &mut ids,
                    &mut title_depth,
                    &mut description_depth,
                    depth,
                )?;
            }
            Ok(Event::Empty(element)) => {
                inspect_svg_element(
                    &element,
                    &mut analysis,
                    &mut ids,
                    &mut title_depth,
                    &mut description_depth,
                    depth + 1,
                )?;
            }
            Ok(Event::Text(text)) => append_svg_text(
                text.as_ref(),
                &mut analysis,
                title_depth.is_some(),
                description_depth.is_some(),
            )?,
            Ok(Event::CData(text)) => append_svg_text(
                text.as_ref(),
                &mut analysis,
                title_depth.is_some(),
                description_depth.is_some(),
            )?,
            Ok(Event::End(element)) => {
                let name = local_name(element.name().as_ref())?;
                if name == "title" && title_depth == Some(depth) {
                    title_depth = None;
                }
                if (name == "desc" || name == "description") && description_depth == Some(depth) {
                    description_depth = None;
                }
                depth = depth.saturating_sub(1);
            }
            Ok(Event::DocType(_)) => {
                return Err("SVG must not contain a DOCTYPE declaration.".to_owned());
            }
            Ok(Event::GeneralRef(_)) => {
                return Err("SVG entity references are not supported.".to_owned());
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => return Err(format!("SVG could not be parsed safely: {error}")),
        }
        buffer.clear();
    }
    if !analysis.found_svg {
        return Err("Declared SVG export does not contain an svg root element.".to_owned());
    }
    Ok(analysis)
}

#[allow(clippy::too_many_arguments)]
fn inspect_svg_element(
    element: &BytesStart<'_>,
    analysis: &mut SvgAnalysis,
    ids: &mut BTreeSet<String>,
    title_depth: &mut Option<usize>,
    description_depth: &mut Option<usize>,
    depth: usize,
) -> Result<(), String> {
    if element.as_ref().len() > MAX_SVG_ELEMENT_BYTES {
        return Err("SVG element exceeds this route's fixed size limit.".to_owned());
    }
    let name = local_name(element.name().as_ref())?;
    let attributes = svg_attributes(element)?;
    if depth == 1 {
        if analysis.found_svg {
            return Err("Declared SVG export must contain exactly one root element.".to_owned());
        }
        if name != "svg" {
            return Err("Declared SVG export root element must be svg.".to_owned());
        }
        analysis.found_svg = true;
        analysis.view_box = attributes.get("viewBox").cloned();
    }
    if name == "title" {
        *title_depth = Some(depth);
    }
    if name == "desc" || name == "description" {
        *description_depth = Some(depth);
    }
    if name == "text" || name == "tspan" || name == "font" {
        analysis.uses_text = true;
    }
    if matches!(name.as_str(), "script" | "style" | "foreignObject") {
        analysis.has_external_resource = true;
    }
    if attributes.values().any(|value| contains_data_image(value)) {
        analysis.has_raster_embedding = true;
    }
    if let Some(id) = attributes.get("id") {
        if !ids.insert(id.clone()) {
            analysis.duplicate_id = true;
        }
    }
    for (attribute, value) in &attributes {
        if attribute == "font-family" {
            analysis.fonts.extend(font_family_values(value));
        }
        if matches!(
            attribute.as_str(),
            "fill" | "stroke" | "color" | "stop-color" | "flood-color" | "style"
        ) {
            analysis.raw_colors.extend(raw_color_literals(value));
        }
        if attribute == "style" {
            analysis.fonts.extend(style_font_family_values(value));
        }
        if has_external_svg_reference(attribute, value) {
            analysis.has_external_resource = true;
        }
    }
    Ok(())
}

fn append_svg_text(
    bytes: &[u8],
    analysis: &mut SvgAnalysis,
    in_title: bool,
    in_description: bool,
) -> Result<(), String> {
    let value =
        std::str::from_utf8(bytes).map_err(|_| "SVG text is not valid UTF-8.".to_owned())?;
    if in_title {
        append_bounded_svg_text(&mut analysis.title, value)?;
    }
    if in_description {
        append_bounded_svg_text(&mut analysis.description, value)?;
    }
    Ok(())
}

fn local_name(bytes: &[u8]) -> Result<String, String> {
    let name =
        std::str::from_utf8(bytes).map_err(|_| "SVG element name is not UTF-8.".to_owned())?;
    Ok(name.rsplit(':').next().unwrap_or(name).to_owned())
}

fn svg_attributes(element: &BytesStart<'_>) -> Result<BTreeMap<String, String>, String> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes() {
        if attributes.len() >= MAX_SVG_ATTRIBUTES_PER_ELEMENT {
            return Err("SVG element exceeds this route's fixed attribute limit.".to_owned());
        }
        let attribute =
            attribute.map_err(|error| format!("SVG attribute is malformed: {error}"))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| "SVG attribute name is not UTF-8.".to_owned())?;
        let value = std::str::from_utf8(attribute.value.as_ref())
            .map_err(|_| "SVG attribute value is not UTF-8.".to_owned())?;
        if value.len() > MAX_SVG_ATTRIBUTE_VALUE_BYTES {
            return Err("SVG attribute exceeds this route's fixed value limit.".to_owned());
        }
        if value.contains('&') {
            return Err("SVG attribute entity references are not supported.".to_owned());
        }
        if attributes
            .insert(key.to_owned(), value.to_owned())
            .is_some()
        {
            return Err("SVG contains a duplicate attribute.".to_owned());
        }
    }
    Ok(attributes)
}

fn append_bounded_svg_text(current: &mut String, value: &str) -> Result<(), String> {
    if current.len().saturating_add(value.len()) > MAX_SVG_ACCESSIBLE_TEXT_BYTES {
        return Err("SVG accessible text exceeds this route's fixed size limit.".to_owned());
    }
    current.push_str(value);
    Ok(())
}

fn contains_data_image(value: &str) -> bool {
    value.to_ascii_lowercase().contains("data:image/")
}

fn has_external_svg_reference(attribute: &str, value: &str) -> bool {
    let reference = value.trim();
    let lower = reference.to_ascii_lowercase();
    (matches!(attribute, "href" | "xlink:href" | "src")
        && !reference.starts_with('#')
        && !lower.starts_with("data:image/"))
        || has_external_css_url(reference, &lower)
}

fn has_external_css_url(value: &str, lower: &str) -> bool {
    if lower.contains("@import") {
        return true;
    }
    let mut offset = 0;
    while let Some(relative_start) = lower[offset..].find("url(") {
        let start = offset + relative_start + 4;
        let Some(relative_end) = lower[start..].find(')') else {
            return true;
        };
        let end = start + relative_end;
        let reference = value[start..end].trim().trim_matches(['\'', '"']);
        let normalized = reference.to_ascii_lowercase();
        if !reference.starts_with('#') && !normalized.starts_with("data:image/") {
            return true;
        }
        offset = end + 1;
    }
    false
}

fn validate_svg_fonts(
    analysis: &SvgAnalysis,
    export: &AffinityExport,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let allowed = export
        .allowed_fonts
        .as_ref()
        .map(|values| {
            values
                .iter()
                .map(|value| normalize_literal(value))
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    if (analysis.uses_text && allowed.is_empty())
        || analysis
            .fonts
            .iter()
            .any(|font| !allowed.contains(&normalize_literal(font)))
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-109",
            "SVG uses text or a font outside the declared allow-list.",
            &format!("{pointer}/allowedFonts"),
        ));
    }
}

fn validate_svg_raw_colors(
    analysis: &SvgAnalysis,
    export: &AffinityExport,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let allowed = export
        .allowed_raw_colors
        .as_ref()
        .map(|values| {
            values
                .iter()
                .map(|value| normalize_literal(value))
                .collect::<BTreeSet<_>>()
        })
        .unwrap_or_default();
    if analysis
        .raw_colors
        .iter()
        .any(|color| !allowed.contains(&normalize_literal(color)))
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-111",
            "SVG contains a raw color outside the declared allow-list.",
            &format!("{pointer}/allowedRawColors"),
        ));
    }
}

fn validate_svg_accessibility(
    analysis: &SvgAnalysis,
    expected: Option<&Accessibility>,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(expected) = expected else {
        return;
    };
    if expected
        .title
        .as_deref()
        .is_some_and(|title| analysis.title.trim() != title.trim())
        || expected
            .description
            .as_deref()
            .is_some_and(|description| analysis.description.trim() != description.trim())
    {
        diagnostics.push(runtime_diagnostic(
            "JACQUES-AFF-113",
            "SVG title or description differs from the declared accessibility metadata.",
            &format!("{pointer}/accessibility"),
        ));
    }
}

fn font_family_values(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.trim_matches(['\'', '"']).to_owned())
        .collect()
}

fn style_font_family_values(style: &str) -> Vec<String> {
    style
        .split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .filter(|(name, _)| name.trim().eq_ignore_ascii_case("font-family"))
        .flat_map(|(_, value)| font_family_values(value))
        .collect()
}

fn raw_color_literals(value: &str) -> Vec<String> {
    let bytes = value.as_bytes();
    let lower = value.to_ascii_lowercase();
    let lower_bytes = lower.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            let start = index;
            index += 1;
            let digits_start = index;
            while index < bytes.len() && bytes[index].is_ascii_hexdigit() {
                index += 1;
            }
            let digits = index - digits_start;
            if matches!(digits, 3 | 4 | 6 | 8) {
                found.push(value[start..index].to_ascii_lowercase());
            }
            continue;
        }
        for function in ["rgb(", "rgba(", "hsl(", "hsla("] {
            if lower_bytes[index..].starts_with(function.as_bytes()) {
                if let Some(end) = lower_bytes[index..].iter().position(|byte| *byte == b')') {
                    found.push(normalize_literal(&value[index..=index + end]));
                    index += end + 1;
                    break;
                }
            }
        }
        index += 1;
    }
    found
}

fn normalize_literal(value: &str) -> String {
    value
        .chars()
        .filter(|character| !character.is_whitespace())
        .collect::<String>()
        .to_ascii_lowercase()
}

fn nonempty(value: &str) -> Option<String> {
    let value = value.trim().to_owned();
    (!value.is_empty()).then_some(value)
}

#[derive(Debug)]
enum AffinityPathReadError {
    Unsafe,
    TooLarge,
    #[cfg(not(unix))]
    Unsupported,
}

fn normalized_workspace_path(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains('\0')
    {
        return Err("Sidecar path must be a normalized repository-relative path.".to_owned());
    }
    let components = value.split('/').collect::<Vec<_>>();
    if components
        .iter()
        .any(|component| component.is_empty() || matches!(*component, "." | ".."))
    {
        return Err("Sidecar path must not contain empty, dot, or parent components.".to_owned());
    }
    Ok(components.join("/"))
}

fn resolve_from_sidecar(sidecar_path: &str, declared: &str) -> Result<String, String> {
    if declared.is_empty()
        || declared.starts_with('/')
        || declared.starts_with('\\')
        || declared.contains('\\')
        || declared.contains('\0')
    {
        return Err("Declared Affinity path must be a relative slash-separated path.".to_owned());
    }
    let mut components = sidecar_path.split('/').collect::<Vec<_>>();
    components.pop();
    for component in declared.split('/') {
        match component {
            "" | "." => {
                return Err("Declared Affinity path contains an empty or dot component.".to_owned());
            }
            ".." => {
                if components.pop().is_none() {
                    return Err("Declared Affinity path escapes the workspace root.".to_owned());
                }
            }
            component => components.push(component),
        }
    }
    if components.is_empty() {
        return Err(
            "Declared Affinity path resolves to the workspace root, not a file.".to_owned(),
        );
    }
    Ok(components.join("/"))
}

fn read_regular_workspace_file(
    reader: &AffinityWorkspaceReader,
    relative_path: &str,
    max_bytes: usize,
) -> Result<Vec<u8>, AffinityPathReadError> {
    #[cfg(unix)]
    {
        reader
            .inner
            .read_relative_bytes(relative_path, max_bytes)
            .map_err(|error| match error {
                SecureReadError::Unsafe => AffinityPathReadError::Unsafe,
                SecureReadError::TooLarge => AffinityPathReadError::TooLarge,
            })
    }
    #[cfg(not(unix))]
    {
        let _ = (reader, relative_path, max_bytes);
        Err(AffinityPathReadError::Unsupported)
    }
}

fn path_read_diagnostic(error: &AffinityPathReadError, pointer: &str) -> Diagnostic {
    match error {
        AffinityPathReadError::Unsafe => runtime_diagnostic(
            "JACQUES-AFF-102",
            "Declared Affinity file is missing, symbolic-linked, non-regular, or has an unsafe parent.",
            pointer,
        ),
        AffinityPathReadError::TooLarge => runtime_diagnostic(
            "JACQUES-AFF-114",
            "Declared Affinity intake file exceeds this read-only route's fixed size limit.",
            pointer,
        ),
        #[cfg(not(unix))]
        AffinityPathReadError::Unsupported => runtime_diagnostic(
            "JACQUES-AFF-102",
            "Affinity sidecar inspection requires a descriptor-relative reader on this host.",
            pointer,
        ),
    }
}

fn runtime_diagnostic(code: &str, message: impl Into<String>, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message.into(), None).with_context(
        pointer,
        "Affinity intake is read-only and bounded to the selected workspace sidecar and its declared files.",
        "Correct the sidecar declaration or the local source/export file, then inspect again.",
    )
}

fn with_sidecar_path(diagnostics: &[Diagnostic], sidecar_path: &str) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .cloned()
        .map(|mut diagnostic| {
            match &mut diagnostic.location {
                Some(location) if location.path.is_none() => {
                    location.path = Some(sidecar_path.to_owned());
                }
                Some(_) => {}
                None => {
                    diagnostic.location = Some(SourceLocation::with_path(sidecar_path, 1, 1));
                }
            }
            diagnostic
        })
        .collect()
}
