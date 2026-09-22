//! Bounded, read-only SVG and PDF asset intake.
//!
//! This route reads exactly one explicit YAML descriptor and exactly one asset
//! through a descriptor-relative, no-follow workspace handle. It does not
//! render, sanitize, write, load a manifest or registry, discover nearby
//! files, contact a network service, or expose source bytes and URLs.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::Path;

use jacques_core::{
    AssetFormat, content_digest, has_unsafe_yaml_constructs, validate_asset_intake_path,
    validate_asset_intake_yaml,
};
use jacques_types::{Diagnostic, Severity, ValidationReport};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Serialize;

use crate::ReadOnlyWorkspace;

const INSPECTION_SCHEMA_VERSION: &str = "jacques-asset-intake-inspection/v1";
const INSPECTION_KIND: &str = "jacques-asset-intake-inspection";
const MAX_DESCRIPTOR_BYTES: usize = 256 * 1024;
const MAX_ASSET_BYTES: usize = 16 * 1024 * 1024;
const MAX_SVG_EVENTS: usize = 100_000;
const MAX_SVG_DEPTH: usize = 64;
const MAX_SVG_ATTRIBUTES: usize = 128;
const MAX_SVG_ATTRIBUTE_BYTES: usize = 8 * 1024;
const MAX_SVG_TEXT_BYTES: usize = 64 * 1024;
const MAX_SVG_IDS: usize = 4_096;
const MAX_SVG_REFS: usize = 8_192;
const MAX_PDF_TRAILER_BYTES: usize = 4 * 1024;
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Deterministic status for a bounded asset intake result.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetIntakeOutcome {
    /// Every descriptor, byte, digest, and format check passed.
    Valid,
    /// No metadata can be trusted or returned.
    Invalid,
}

/// Safe metadata derived only after a complete successful inspection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIntakeMetadata {
    /// ASCII-safe semantic identifier declared in the closed descriptor.
    pub id: String,
    /// Strict normalized relative path of the inspected asset.
    pub path: String,
    /// Controlled inspected format (`svg` or `pdf`).
    pub format: AssetFormat,
    /// SHA-256 digest over the exact inspected asset bytes.
    pub digest: String,
    /// Declared provenance is not independently verified by this route.
    pub provenance: String,
    /// Controlled statement of what this bounded route did or did not assess.
    pub content_security: String,
    /// Closed list of evidence scopes represented by this result.
    pub inspection_scope: Vec<String>,
    /// Safe structural evidence for a statically validated SVG subset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svg: Option<AssetIntakeSvgEvidence>,
    /// Safe container evidence for a PDF whose active content remains unassessed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pdf: Option<AssetIntakePdfEvidence>,
}

/// Safe SVG evidence that never echoes untrusted markup or attribute values.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIntakeSvgEvidence {
    /// Count of parsed XML elements in the accepted static subset.
    pub element_count: u32,
}

/// Safe PDF container evidence. It is not PDF parsing or active-content analysis.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIntakePdfEvidence {
    /// Controlled header version observed at byte zero.
    pub version: String,
    /// Controlled statement that only bounded container markers were checked.
    pub markers: String,
}

/// Read-only result for one explicit generic SVG/PDF intake descriptor.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIntakeInspection {
    /// Fixed result schema identity.
    pub schema_version: String,
    /// Fixed result kind.
    pub kind: String,
    /// Valid only when all metadata fields are present and diagnostics are empty.
    pub outcome: AssetIntakeOutcome,
    /// Normalized descriptor path, available only on a successful inspection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptor_path: Option<String>,
    /// Digest over exact descriptor bytes, available only on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptor_digest: Option<String>,
    /// Derived metadata, available only on success.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<AssetIntakeMetadata>,
    /// Fixed diagnostics without source bytes, URLs, or hostile paths.
    pub report: ValidationReport,
}

impl AssetIntakeInspection {
    /// Returns true only when all claimed metadata passed every bounded check.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.outcome == AssetIntakeOutcome::Valid
            && self.descriptor_path.is_some()
            && self.descriptor_digest.is_some()
            && self.asset.is_some()
            && self.report.is_valid()
    }
}

/// Inspects one explicit generic SVG or PDF asset without manifest or registry access.
///
/// The selected workspace is opened directly through [`ReadOnlyWorkspace`]. Both the descriptor
/// and declared asset are size-bounded no-follow regular-file reads from that pinned root.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn inspect_asset_intake(workspace_root: &Path, descriptor_path: &str) -> AssetIntakeInspection {
    if !is_descriptor_path(descriptor_path) {
        return invalid(
            "JACQUES-ASSET-101",
            "Asset intake requires a strict repository-relative YAML descriptor path.",
            "/descriptor",
        );
    }
    let Ok(root) = ReadOnlyWorkspace::open(workspace_root) else {
        return invalid(
            "JACQUES-ASSET-102",
            "Asset intake workspace is unavailable through the no-follow read-only boundary.",
            "/workspace",
        );
    };
    let Ok(descriptor_bytes) = root.read_relative_bytes(descriptor_path, MAX_DESCRIPTOR_BYTES)
    else {
        return invalid(
            "JACQUES-ASSET-102",
            "Asset intake descriptor is missing, unsafe, non-regular, or exceeds the fixed limit.",
            "/descriptor",
        );
    };
    let Ok(descriptor_source) = String::from_utf8(descriptor_bytes.clone()) else {
        return invalid(
            "JACQUES-ASSET-103",
            "Asset intake descriptor must be an ASCII UTF-8 YAML document without unsafe syntax.",
            "/descriptor",
        );
    };
    if descriptor_preflight_rejects(&descriptor_source) {
        return invalid(
            "JACQUES-ASSET-103",
            "Asset intake descriptor must be an ASCII UTF-8 YAML document without unsafe syntax.",
            "/descriptor",
        );
    }
    let validation = validate_asset_intake_yaml(&descriptor_source);
    if !validation.is_valid() {
        return invalid(
            "JACQUES-ASSET-104",
            "Asset intake descriptor does not satisfy the closed v1 contract.",
            "/descriptor",
        );
    }
    let Some(descriptor) = validation.descriptor else {
        return invalid(
            "JACQUES-ASSET-104",
            "Asset intake descriptor does not satisfy the closed v1 contract.",
            "/descriptor",
        );
    };
    if !validate_asset_intake_path(&descriptor.asset.path) {
        return invalid(
            "JACQUES-ASSET-104",
            "Asset intake descriptor does not satisfy the closed v1 contract.",
            "/descriptor",
        );
    }
    if !asset_suffix_matches_format(&descriptor.asset.path, descriptor.asset.format) {
        return invalid(
            "JACQUES-ASSET-104",
            "Asset intake descriptor does not satisfy the closed v1 contract.",
            "/asset/format",
        );
    }
    let Ok(asset_bytes) = root.read_relative_bytes(&descriptor.asset.path, MAX_ASSET_BYTES) else {
        return invalid(
            "JACQUES-ASSET-105",
            "Declared asset is missing, unsafe, non-regular, or exceeds the fixed limit.",
            "/asset/path",
        );
    };
    let asset_digest = content_digest(&asset_bytes);
    if asset_digest != descriptor.asset.sha256 {
        return invalid(
            "JACQUES-ASSET-106",
            "Declared asset digest does not match the exact inspected bytes.",
            "/asset/sha256",
        );
    }

    let (content_security, inspection_scope, svg, pdf) = match descriptor.asset.format {
        AssetFormat::Svg => {
            let Ok(svg) = validate_static_svg(&asset_bytes) else {
                return invalid(
                    "JACQUES-ASSET-107",
                    "Declared SVG is outside the bounded static safety subset.",
                    "/asset",
                );
            };
            (
                "static-subset-validated".to_owned(),
                vec![
                    "path".to_owned(),
                    "digest".to_owned(),
                    "static-svg-subset".to_owned(),
                ],
                Some(svg),
                None,
            )
        }
        AssetFormat::Pdf => {
            let Some(version) = pdf_container_version(&asset_bytes) else {
                return invalid(
                    "JACQUES-ASSET-108",
                    "Declared PDF does not have the required bounded container markers.",
                    "/asset",
                );
            };
            (
                "unassessed".to_owned(),
                vec![
                    "path".to_owned(),
                    "digest".to_owned(),
                    "container-markers".to_owned(),
                ],
                None,
                Some(AssetIntakePdfEvidence {
                    version,
                    markers: "header-and-bounded-eof".to_owned(),
                }),
            )
        }
    };

    AssetIntakeInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: AssetIntakeOutcome::Valid,
        descriptor_path: Some(descriptor_path.to_owned()),
        descriptor_digest: Some(content_digest(&descriptor_bytes)),
        asset: Some(AssetIntakeMetadata {
            id: descriptor.id,
            path: descriptor.asset.path,
            format: descriptor.asset.format,
            digest: asset_digest,
            provenance: "declared-unverified".to_owned(),
            content_security,
            inspection_scope,
            svg,
            pdf,
        }),
        report: ValidationReport::new(Vec::new()),
    }
}

fn asset_suffix_matches_format(path: &str, format: AssetFormat) -> bool {
    match format {
        AssetFormat::Svg => Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "svg"),
        AssetFormat::Pdf => Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "pdf"),
    }
}

fn is_descriptor_path(value: &str) -> bool {
    validate_asset_intake_path(value)
        && Path::new(value)
            .extension()
            .is_some_and(|extension| extension == "yaml" || extension == "yml")
}

fn descriptor_preflight_rejects(source: &str) -> bool {
    if source.is_empty()
        || !source.is_ascii()
        || source
            .as_bytes()
            .iter()
            .enumerate()
            .any(|(index, byte)| *byte == b'\r' && source.as_bytes().get(index + 1) != Some(&b'\n'))
        || source.ends_with('\r')
        || has_unsafe_yaml_constructs(source)
    {
        return true;
    }
    source.lines().any(|line| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let line = line.trim_start_matches([' ', '\t']);
        is_yaml_document_marker(line) || line.starts_with('%')
    })
}

fn is_yaml_document_marker(line: &str) -> bool {
    ["---", "..."].iter().any(|marker| {
        line.strip_prefix(marker)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with([' ', '\t']))
    })
}

fn invalid(code: &str, message: &str, pointer: &str) -> AssetIntakeInspection {
    AssetIntakeInspection {
        schema_version: INSPECTION_SCHEMA_VERSION.to_owned(),
        kind: INSPECTION_KIND.to_owned(),
        outcome: AssetIntakeOutcome::Invalid,
        descriptor_path: None,
        descriptor_digest: None,
        asset: None,
        report: ValidationReport::new(vec![diagnostic(code, message, pointer)]),
    }
}

fn diagnostic(code: &str, message: &str, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        pointer,
        "Generic asset intake is read-only, bounded, and never returns untrusted source bytes.",
        "Correct the explicit descriptor or local file, then inspect it again.",
    )
}

#[derive(Default)]
struct SvgState {
    root_seen: bool,
    stack: Vec<String>,
    ids: BTreeSet<String>,
    references: Vec<String>,
    text_bytes: usize,
    element_count: usize,
}

fn validate_static_svg(bytes: &[u8]) -> Result<AssetIntakeSvgEvidence, ()> {
    if std::str::from_utf8(bytes).is_err() {
        return Err(());
    }
    let mut reader = Reader::from_reader(Cursor::new(bytes));
    reader.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut state = SvgState::default();
    let mut events = 0_usize;

    loop {
        let event = reader.read_event_into(&mut buffer).map_err(|_| ())?;
        events += 1;
        if events > MAX_SVG_EVENTS {
            return Err(());
        }
        match event {
            Event::Start(element) => {
                let depth = state.stack.len().saturating_add(1);
                let name = inspect_svg_element(&element, depth, &mut state)?;
                state.stack.push(name);
            }
            Event::Empty(element) => {
                let depth = state.stack.len().saturating_add(1);
                let _ = inspect_svg_element(&element, depth, &mut state)?;
            }
            Event::End(element) => {
                let name = xml_name(element.name().as_ref())?;
                if name.contains(':') || state.stack.pop().as_deref() != Some(name.as_str()) {
                    return Err(());
                }
            }
            Event::Text(text) => validate_svg_text(text.as_ref(), &mut state)?,
            Event::CData(text) => validate_svg_text(text.as_ref(), &mut state)?,
            Event::Comment(_) => {}
            Event::DocType(_) | Event::GeneralRef(_) | Event::Decl(_) | Event::PI(_) => {
                return Err(());
            }
            Event::Eof => break,
        }
        buffer.clear();
    }
    if !state.root_seen || !state.stack.is_empty() {
        return Err(());
    }
    if state
        .references
        .iter()
        .any(|reference| !state.ids.contains(reference))
    {
        return Err(());
    }
    Ok(AssetIntakeSvgEvidence {
        element_count: u32::try_from(state.element_count).map_err(|_| ())?,
    })
}

fn inspect_svg_element(
    element: &BytesStart<'_>,
    depth: usize,
    state: &mut SvgState,
) -> Result<String, ()> {
    if depth > MAX_SVG_DEPTH || element.as_ref().len() > MAX_SVG_ATTRIBUTE_BYTES {
        return Err(());
    }
    let name = xml_name(element.name().as_ref())?;
    if name.contains(':') || !is_allowed_svg_element(&name) {
        return Err(());
    }
    let attributes = svg_attributes(element)?;
    if depth == 1 {
        if state.root_seen
            || name != "svg"
            || attributes.get("xmlns").map(String::as_str) != Some(SVG_NAMESPACE)
        {
            return Err(());
        }
        state.root_seen = true;
    } else if name == "svg" || attributes.contains_key("xmlns") {
        return Err(());
    }
    for (key, value) in &attributes {
        validate_svg_attribute(&name, key, value, depth == 1, state)?;
    }
    state.element_count = state.element_count.saturating_add(1);
    Ok(name)
}

fn xml_name(bytes: &[u8]) -> Result<String, ()> {
    std::str::from_utf8(bytes)
        .map(str::to_owned)
        .map_err(|_| ())
}

fn svg_attributes(element: &BytesStart<'_>) -> Result<BTreeMap<String, String>, ()> {
    let mut attributes = BTreeMap::new();
    for attribute in element.attributes().with_checks(true) {
        if attributes.len() >= MAX_SVG_ATTRIBUTES {
            return Err(());
        }
        let attribute = attribute.map_err(|_| ())?;
        let key = xml_name(attribute.key.as_ref())?;
        let value = std::str::from_utf8(attribute.value.as_ref())
            .map_err(|_| ())?
            .to_owned();
        if value.len() > MAX_SVG_ATTRIBUTE_BYTES || value.contains('&') {
            return Err(());
        }
        if attributes.insert(key, value).is_some() {
            return Err(());
        }
    }
    Ok(attributes)
}

fn is_allowed_svg_element(name: &str) -> bool {
    matches!(
        name,
        "svg"
            | "g"
            | "defs"
            | "symbol"
            | "use"
            | "path"
            | "rect"
            | "circle"
            | "ellipse"
            | "line"
            | "polyline"
            | "polygon"
            | "linearGradient"
            | "radialGradient"
            | "stop"
            | "clipPath"
            | "mask"
            | "pattern"
            | "marker"
    )
}

fn validate_svg_attribute(
    element: &str,
    key: &str,
    value: &str,
    is_root: bool,
    state: &mut SvgState,
) -> Result<(), ()> {
    // Root namespace identity was checked before this loop. It is not an
    // external resource reference and must not go through URL screening.
    if is_root && key == "xmlns" {
        return Ok(());
    }
    let lower_key = key.to_ascii_lowercase();
    if key.contains(':')
        || (key.starts_with("xmlns") && !(is_root && key == "xmlns"))
        || lower_key == "style"
        || lower_key.starts_with("on")
        || !is_allowed_svg_attribute(key, is_root)
        || has_unsafe_resource_form(value)
    {
        return Err(());
    }
    if key == "id"
        && (!is_safe_svg_id(value)
            || state.ids.len() >= MAX_SVG_IDS
            || !state.ids.insert(value.to_owned()))
    {
        return Err(());
    }
    if key == "href" {
        if !is_reference_capable_element(element) {
            return Err(());
        }
        state
            .references
            .push(parse_direct_reference(value).ok_or(())?);
        if state.references.len() > MAX_SVG_REFS {
            return Err(());
        }
    } else if value.to_ascii_lowercase().contains("url(") {
        if !is_url_reference_attribute(key) {
            return Err(());
        }
        state.references.push(parse_url_reference(value).ok_or(())?);
        if state.references.len() > MAX_SVG_REFS {
            return Err(());
        }
    }
    Ok(())
}

fn is_allowed_svg_attribute(key: &str, is_root: bool) -> bool {
    if is_root && key == "xmlns" {
        return true;
    }
    matches!(
        key,
        "id" | "class"
            | "viewBox"
            | "width"
            | "height"
            | "x"
            | "y"
            | "x1"
            | "y1"
            | "x2"
            | "y2"
            | "cx"
            | "cy"
            | "r"
            | "rx"
            | "ry"
            | "d"
            | "points"
            | "transform"
            | "fill"
            | "fill-rule"
            | "fill-opacity"
            | "stroke"
            | "stroke-width"
            | "stroke-linecap"
            | "stroke-linejoin"
            | "stroke-miterlimit"
            | "stroke-dasharray"
            | "stroke-dashoffset"
            | "stroke-opacity"
            | "opacity"
            | "display"
            | "visibility"
            | "preserveAspectRatio"
            | "gradientUnits"
            | "gradientTransform"
            | "spreadMethod"
            | "offset"
            | "stop-color"
            | "stop-opacity"
            | "clipPathUnits"
            | "maskUnits"
            | "maskContentUnits"
            | "patternUnits"
            | "patternContentUnits"
            | "patternTransform"
            | "markerWidth"
            | "markerHeight"
            | "refX"
            | "refY"
            | "orient"
            | "markerUnits"
            | "pathLength"
            | "vector-effect"
            | "shape-rendering"
            | "role"
            | "aria-label"
            | "aria-hidden"
            | "focusable"
            | "href"
    )
}

fn is_reference_capable_element(element: &str) -> bool {
    matches!(
        element,
        "use" | "linearGradient" | "radialGradient" | "pattern" | "marker"
    )
}

fn is_url_reference_attribute(key: &str) -> bool {
    matches!(
        key,
        "fill" | "stroke" | "clip-path" | "mask" | "marker-start" | "marker-mid" | "marker-end"
    )
}

fn is_safe_svg_id(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=128).contains(&bytes.len())
        && bytes
            .first()
            .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'_' | b'-' | b'.'))
}

fn has_unsafe_resource_form(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("data:")
        || lower.contains("javascript:")
        || lower.contains("http:")
        || lower.contains("https:")
        || lower.contains("file:")
        || lower.contains("//")
        || lower.contains("@import")
}

fn parse_direct_reference(value: &str) -> Option<String> {
    value
        .strip_prefix('#')
        .filter(|id| is_safe_svg_id(id))
        .map(str::to_owned)
}

fn parse_url_reference(value: &str) -> Option<String> {
    value
        .strip_prefix("url(#")
        .and_then(|value| value.strip_suffix(')'))
        .filter(|id| is_safe_svg_id(id))
        .map(str::to_owned)
}

fn validate_svg_text(bytes: &[u8], state: &mut SvgState) -> Result<(), ()> {
    state.text_bytes = state.text_bytes.saturating_add(bytes.len());
    if state.text_bytes > MAX_SVG_TEXT_BYTES || !bytes.iter().all(u8::is_ascii_whitespace) {
        return Err(());
    }
    Ok(())
}

fn pdf_container_version(bytes: &[u8]) -> Option<String> {
    let version = if bytes.len() >= 9 && bytes.starts_with(b"%PDF-1.") {
        match bytes[7] {
            b'0'..=b'7' if is_pdf_header_terminator(bytes[8]) => {
                format!("1.{}", char::from(bytes[7]))
            }
            _ => return None,
        }
    } else if bytes.len() >= 9
        && bytes.starts_with(b"%PDF-2.0")
        && is_pdf_header_terminator(bytes[8])
    {
        "2.0".to_owned()
    } else {
        return None;
    };
    let tail_start = bytes.len().saturating_sub(MAX_PDF_TRAILER_BYTES);
    let tail = &bytes[tail_start..];
    let eof_start = tail.windows(5).rposition(|window| window == b"%%EOF")?;
    tail[eof_start + 5..]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n' | 0x0c))
        .then_some(version)
}

fn is_pdf_header_terminator(byte: u8) -> bool {
    matches!(byte, b'\r' | b'\n')
}
