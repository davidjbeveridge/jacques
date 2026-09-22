//! Offline, read-only Penpot export-bundle inspection.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use jacques_core::content_digest;
use jacques_interop_penpot::{
    Dimensions, ExportFormat, PenpotExportBundle, validate_penpot_export_bundle_yaml,
};
use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use serde::Serialize;
use serde::de::IgnoredAny;

use crate::Workspace;
#[cfg(unix)]
use crate::secure_apply::{SecureReadError, SecureReadWorkspace};

const SCHEMA: &str = "jacques-penpot-inspection/v1";
const MAX_BUNDLE: usize = 1024 * 1024;
const MAX_SOURCE: usize = 64 * 1024 * 1024;
const MAX_EXPORT: usize = 16 * 1024 * 1024;
const MAX_SVG_EVENTS: usize = 100_000;
const MAX_SVG_ELEMENT: usize = 128 * 1024;
const MAX_SVG_ATTRIBUTES: usize = 256;
const MAX_SVG_VALUE: usize = 32 * 1024;
const PNG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotObservedSource {
    pub path: String,
    pub digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotObservedExport {
    pub asset_id: String,
    pub format: ExportFormat,
    pub path: String,
    pub digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view_box: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<Dimensions>,
}

/// Safe summary: upstream project IDs, per-export provenance, and extensions are omitted.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotExportBundleSummary {
    pub schema_version: u32,
    pub kind: String,
    pub source_file: String,
    pub source_application: String,
    pub asset_ids: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotInspection {
    pub schema_version: String,
    pub bundle_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle: Option<PenpotExportBundleSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<PenpotObservedSource>,
    pub exports: Vec<PenpotObservedExport>,
    pub report: ValidationReport,
}

impl PenpotInspection {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.bundle.is_some() && self.report.is_valid()
    }
}

impl From<&PenpotExportBundle> for PenpotExportBundleSummary {
    fn from(bundle: &PenpotExportBundle) -> Self {
        Self {
            schema_version: bundle.schema_version,
            kind: bundle.kind.clone(),
            source_file: bundle.source.file.clone(),
            source_application: bundle.source.application.clone(),
            asset_ids: bundle.assets.iter().map(|asset| asset.id.clone()).collect(),
        }
    }
}

#[cfg(unix)]
struct WorkspaceReader {
    inner: SecureReadWorkspace,
}
#[cfg(unix)]
impl WorkspaceReader {
    fn open(root: &Path) -> Result<Self, ReadError> {
        SecureReadWorkspace::open(root)
            .map(|inner| Self { inner })
            .map_err(|error| map_error(&error))
    }
    fn read(&self, path: &str, max: usize) -> Result<Vec<u8>, ReadError> {
        self.inner
            .read_relative_bytes(path, max)
            .map_err(|error| map_error(&error))
    }
}
#[cfg(unix)]
fn map_error(error: &SecureReadError) -> ReadError {
    match error {
        SecureReadError::Unsafe => ReadError::Unsafe,
        SecureReadError::TooLarge => ReadError::TooLarge,
    }
}
#[cfg(not(unix))]
struct WorkspaceReader;
#[cfg(not(unix))]
impl WorkspaceReader {
    fn open(_: &Path) -> Result<Self, ReadError> {
        Err(ReadError::Unsupported)
    }
    fn read(&self, _: &str, _: usize) -> Result<Vec<u8>, ReadError> {
        Err(ReadError::Unsupported)
    }
}
#[derive(Debug)]
enum ReadError {
    Unsafe,
    TooLarge,
    #[cfg(not(unix))]
    Unsupported,
}

/// Inspect a selected local Penpot bundle. This route does not contact or launch Penpot.
#[must_use]
pub fn inspect_penpot_export_bundle(workspace: &Workspace, bundle_path: &str) -> PenpotInspection {
    let mut diagnostics = Vec::new();
    let bundle_path = match normalized(bundle_path) {
        Ok(path) => path,
        Err(message) => {
            diagnostics.push(diag("JACQUES-PEN-101", message, "/bundle"));
            return result("<invalid-bundle-path>", None, None, vec![], diagnostics);
        }
    };
    let reader = match WorkspaceReader::open(&workspace.root) {
        Ok(reader) => reader,
        Err(error) => {
            diagnostics.push(read_diag(&error, "/workspace"));
            return result(&bundle_path, None, None, vec![], diagnostics);
        }
    };
    if !has_extension(&bundle_path, "yaml") && !has_extension(&bundle_path, "yml") {
        diagnostics.push(diag(
            "JACQUES-PEN-101",
            "Penpot export bundle must use a YAML suffix.",
            "/bundle",
        ));
        return result(&bundle_path, None, None, vec![], diagnostics);
    }
    let source = match reader.read(&bundle_path, MAX_BUNDLE) {
        Ok(bytes) => {
            let Ok(value) = String::from_utf8(bytes) else {
                diagnostics.push(diag(
                    "JACQUES-PEN-102",
                    "Penpot export bundle must be a UTF-8 regular file.",
                    "/bundle",
                ));
                return result(&bundle_path, None, None, vec![], diagnostics);
            };
            value
        }
        Err(error) => {
            diagnostics.push(read_diag(&error, "/bundle"));
            return result(&bundle_path, None, None, vec![], diagnostics);
        }
    };
    let validated = validate_penpot_export_bundle_yaml(&source);
    diagnostics.extend(located(validated.report.diagnostics(), &bundle_path));
    if !validated.is_valid() {
        return result(
            &bundle_path,
            validated
                .bundle
                .as_ref()
                .map(PenpotExportBundleSummary::from),
            None,
            vec![],
            diagnostics,
        );
    }
    let Some(bundle) = validated.bundle else {
        return result(&bundle_path, None, None, vec![], diagnostics);
    };
    let observed_source = inspect_source(&reader, &bundle_path, &bundle, &mut diagnostics);
    let exports = inspect_exports(&reader, &bundle_path, &bundle, &mut diagnostics);
    result(
        &bundle_path,
        Some(PenpotExportBundleSummary::from(&bundle)),
        observed_source,
        exports,
        diagnostics,
    )
}

fn result(
    path: &str,
    bundle: Option<PenpotExportBundleSummary>,
    source: Option<PenpotObservedSource>,
    exports: Vec<PenpotObservedExport>,
    diagnostics: Vec<Diagnostic>,
) -> PenpotInspection {
    PenpotInspection {
        schema_version: SCHEMA.to_owned(),
        bundle_path: path.to_owned(),
        bundle,
        source,
        exports,
        report: ValidationReport::new(diagnostics),
    }
}

fn inspect_source(
    reader: &WorkspaceReader,
    bundle_path: &str,
    bundle: &PenpotExportBundle,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<PenpotObservedSource> {
    let path = match resolve(bundle_path, &bundle.source.file) {
        Ok(path) => path,
        Err(message) => {
            diagnostics.push(diag("JACQUES-PEN-101", message, "/source/file"));
            return None;
        }
    };
    if !has_extension(&path, "json") {
        diagnostics.push(diag(
            "JACQUES-PEN-103",
            "Penpot source export must use a .json suffix.",
            "/source/file",
        ));
        return None;
    }
    let bytes = match reader.read(&path, MAX_SOURCE) {
        Ok(bytes) => bytes,
        Err(error) => {
            diagnostics.push(read_diag(&error, "/source/file"));
            return None;
        }
    };
    if serde_json::from_slice::<IgnoredAny>(&bytes).is_err() {
        diagnostics.push(diag(
            "JACQUES-PEN-105",
            "Opaque Penpot source export must contain valid JSON bytes.",
            "/source/file",
        ));
        return None;
    }
    let digest = content_digest(&bytes);
    if bundle
        .source
        .digest
        .as_deref()
        .is_some_and(|expected| expected != digest)
    {
        diagnostics.push(diag(
            "JACQUES-PEN-104",
            "Opaque Penpot export digest differs from the bundle declaration.",
            "/source/digest",
        ));
    }
    Some(PenpotObservedSource { path, digest })
}

fn inspect_exports(
    reader: &WorkspaceReader,
    bundle_path: &str,
    bundle: &PenpotExportBundle,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<PenpotObservedExport> {
    let mut observed = Vec::new();
    for (asset_index, asset) in bundle.assets.iter().enumerate() {
        for (export_index, export) in asset.exports.iter().enumerate() {
            let pointer = format!("/assets/{asset_index}/exports/{export_index}");
            let path = match resolve(bundle_path, &export.path) {
                Ok(path) => path,
                Err(message) => {
                    diagnostics.push(diag("JACQUES-PEN-101", message, &format!("{pointer}/path")));
                    continue;
                }
            };
            if !correct_suffix(export.format, &path) {
                diagnostics.push(diag(
                    "JACQUES-PEN-103",
                    "Declared Penpot export path suffix does not match its format.",
                    &format!("{pointer}/path"),
                ));
                continue;
            }
            let bytes = match reader.read(&path, MAX_EXPORT) {
                Ok(bytes) => bytes,
                Err(error) => {
                    diagnostics.push(read_diag(&error, &format!("{pointer}/path")));
                    continue;
                }
            };
            let digest = content_digest(&bytes);
            if digest != export.digest {
                diagnostics.push(diag(
                    "JACQUES-PEN-104",
                    "Export digest differs from the bundle declaration.",
                    &format!("{pointer}/digest"),
                ));
            }
            let (view_box, dimensions) = match export.format {
                ExportFormat::Svg => match inspect_svg(&bytes) {
                    Ok(view_box) => (view_box, None),
                    Err(message) => {
                        diagnostics.push(diag("JACQUES-PEN-105", message, &pointer));
                        continue;
                    }
                },
                ExportFormat::Png => {
                    let Some(dimensions) = png_dimensions(&bytes) else {
                        diagnostics.push(diag(
                            "JACQUES-PEN-105",
                            "Declared PNG export has no valid PNG signature and IHDR header.",
                            &pointer,
                        ));
                        continue;
                    };
                    (None, Some(dimensions))
                }
                ExportFormat::Pdf => {
                    if bytes.starts_with(b"%PDF-") {
                        (None, None)
                    } else {
                        diagnostics.push(diag(
                            "JACQUES-PEN-105",
                            "Declared PDF export does not start with a PDF header.",
                            &pointer,
                        ));
                        continue;
                    }
                }
            };
            if export
                .view_box
                .as_deref()
                .is_some_and(|expected| view_box.as_deref() != Some(expected.trim()))
            {
                diagnostics.push(diag(
                    "JACQUES-PEN-106",
                    "SVG viewBox differs from the bundle declaration.",
                    &format!("{pointer}/viewBox"),
                ));
            }
            if export
                .dimensions
                .as_ref()
                .is_some_and(|expected| dimensions.as_ref() != Some(expected))
            {
                diagnostics.push(diag(
                    "JACQUES-PEN-106",
                    "PNG dimensions differ from the bundle declaration.",
                    &format!("{pointer}/dimensions"),
                ));
            }
            observed.push(PenpotObservedExport {
                asset_id: asset.id.clone(),
                format: export.format,
                path,
                digest,
                view_box,
                dimensions,
            });
        }
    }
    observed
}

fn correct_suffix(format: ExportFormat, path: &str) -> bool {
    match format {
        ExportFormat::Svg => has_extension(path, "svg"),
        ExportFormat::Png => has_extension(path, "png"),
        ExportFormat::Pdf => has_extension(path, "pdf"),
    }
}

fn has_extension(path: &str, expected: &str) -> bool {
    Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
}
fn png_dimensions(bytes: &[u8]) -> Option<Dimensions> {
    if bytes.len() < 24 || bytes.get(..8) != Some(PNG) || bytes.get(12..16) != Some(b"IHDR") {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    (width > 0 && height > 0).then(|| Dimensions {
        width,
        height,
        extensions: serde_json::Map::new(),
    })
}

fn inspect_svg(bytes: &[u8]) -> Result<Option<String>, String> {
    let mut xml = Reader::from_reader(std::io::Cursor::new(bytes));
    xml.config_mut().trim_text(false);
    let mut buffer = Vec::new();
    let mut events = 0;
    let mut depth = 0;
    let mut found_root = false;
    let mut view_box = None;
    let mut ids = BTreeSet::new();
    loop {
        let event = xml.read_event_into(&mut buffer);
        events += 1;
        if events > MAX_SVG_EVENTS {
            return Err("SVG exceeds the fixed event limit.".to_owned());
        }
        match event {
            Ok(Event::Start(element)) => {
                depth += 1;
                let attributes = svg_attributes(&element)?;
                inspect_svg_element(
                    &element,
                    &attributes,
                    depth,
                    &mut found_root,
                    &mut view_box,
                    &mut ids,
                )?;
            }
            Ok(Event::Empty(element)) => {
                let attributes = svg_attributes(&element)?;
                inspect_svg_element(
                    &element,
                    &attributes,
                    depth + 1,
                    &mut found_root,
                    &mut view_box,
                    &mut ids,
                )?;
            }
            Ok(Event::End(_)) => depth = depth.saturating_sub(1),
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
    found_root
        .then_some(view_box)
        .ok_or_else(|| "Declared SVG export does not contain an svg root element.".to_owned())
}
fn inspect_svg_element(
    element: &BytesStart<'_>,
    attributes: &BTreeMap<String, String>,
    depth: usize,
    found_root: &mut bool,
    view_box: &mut Option<String>,
    ids: &mut BTreeSet<String>,
) -> Result<(), String> {
    if element.as_ref().len() > MAX_SVG_ELEMENT {
        return Err("SVG element exceeds the fixed size limit.".to_owned());
    }
    let name = local_name(element.name().as_ref())?;
    if depth == 1 {
        if *found_root || name != "svg" {
            return Err("Declared SVG export must have exactly one svg root element.".to_owned());
        }
        *found_root = true;
        *view_box = attributes.get("viewBox").cloned();
    }
    if matches!(name.as_str(), "script" | "style" | "foreignObject") {
        return Err("SVG contains an unsafe external-resource-capable element.".to_owned());
    }
    if let Some(id) = attributes.get("id") {
        if !ids.insert(id.clone()) {
            return Err("SVG contains a duplicate id attribute.".to_owned());
        }
    }
    if attributes
        .iter()
        .any(|(name, value)| external_reference(name, value))
    {
        return Err("SVG contains an external resource reference.".to_owned());
    }
    Ok(())
}
fn svg_attributes(element: &BytesStart<'_>) -> Result<BTreeMap<String, String>, String> {
    let mut values = BTreeMap::new();
    for attribute in element.attributes() {
        if values.len() >= MAX_SVG_ATTRIBUTES {
            return Err("SVG element exceeds the fixed attribute limit.".to_owned());
        }
        let attribute =
            attribute.map_err(|error| format!("SVG attribute is malformed: {error}"))?;
        let key = std::str::from_utf8(attribute.key.as_ref())
            .map_err(|_| "SVG attribute name is not UTF-8.".to_owned())?;
        let value = std::str::from_utf8(attribute.value.as_ref())
            .map_err(|_| "SVG attribute value is not UTF-8.".to_owned())?;
        if value.len() > MAX_SVG_VALUE {
            return Err("SVG attribute exceeds the fixed value limit.".to_owned());
        }
        if value.contains('&') {
            return Err("SVG attribute entity references are not supported.".to_owned());
        }
        if values.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err("SVG contains a duplicate attribute.".to_owned());
        }
    }
    Ok(values)
}
fn local_name(bytes: &[u8]) -> Result<String, String> {
    let name =
        std::str::from_utf8(bytes).map_err(|_| "SVG element name is not UTF-8.".to_owned())?;
    Ok(name.rsplit(':').next().unwrap_or(name).to_owned())
}
fn external_reference(attribute: &str, value: &str) -> bool {
    let reference = value.trim();
    let lower = reference.to_ascii_lowercase();
    (matches!(attribute, "href" | "xlink:href" | "src")
        && !reference.starts_with('#')
        && !lower.starts_with("data:image/"))
        || lower.contains("@import")
        || css_external(&lower)
}
fn css_external(value: &str) -> bool {
    let mut rest = value;
    while let Some(offset) = rest.find("url(") {
        let after = &rest[offset + 4..];
        let Some(end) = after.find(')') else {
            return true;
        };
        let target = after[..end].trim().trim_matches(['\'', '"']);
        if !target.starts_with('#') && !target.starts_with("data:image/") {
            return true;
        }
        rest = &after[end + 1..];
    }
    false
}

fn normalized(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains('\0')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        Err("Bundle path must be a normalized repository-relative path.".to_owned())
    } else {
        Ok(value.to_owned())
    }
}
fn resolve(bundle_path: &str, declared: &str) -> Result<String, String> {
    if declared.is_empty()
        || declared.starts_with('/')
        || declared.starts_with('\\')
        || declared.contains('\\')
        || declared.contains('\0')
    {
        return Err("Declared Penpot path must be a relative slash-separated path.".to_owned());
    }
    let mut parts = bundle_path.split('/').collect::<Vec<_>>();
    parts.pop();
    for part in declared.split('/') {
        match part {
            "" | "." => {
                return Err("Declared Penpot path contains an empty or dot component.".to_owned());
            }
            ".." => {
                if parts.pop().is_none() {
                    return Err("Declared Penpot path escapes the workspace root.".to_owned());
                }
            }
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        Err("Declared Penpot path resolves to the workspace root, not a file.".to_owned())
    } else {
        Ok(parts.join("/"))
    }
}
fn read_diag(error: &ReadError, pointer: &str) -> Diagnostic {
    match error {
        ReadError::Unsafe => diag(
            "JACQUES-PEN-102",
            "Declared Penpot file is missing, symbolic-linked, non-regular, or has an unsafe parent.",
            pointer,
        ),
        ReadError::TooLarge => diag(
            "JACQUES-PEN-107",
            "Declared Penpot intake file exceeds this read-only route's fixed size limit.",
            pointer,
        ),
        #[cfg(not(unix))]
        ReadError::Unsupported => diag(
            "JACQUES-PEN-102",
            "Penpot inspection requires a descriptor-relative reader on this host.",
            pointer,
        ),
    }
}
fn diag(code: &str, message: impl Into<String>, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message.into(), None).with_context(pointer, "Penpot intake is read-only and bounded to the selected workspace bundle and its declared files.", "Correct the bundle declaration or local export, then inspect again.")
}
fn located(diagnostics: &[Diagnostic], path: &str) -> Vec<Diagnostic> {
    diagnostics
        .iter()
        .cloned()
        .map(|mut diagnostic| {
            match &mut diagnostic.location {
                Some(location) if location.path.is_none() => location.path = Some(path.to_owned()),
                Some(_) => {}
                None => diagnostic.location = Some(SourceLocation::with_path(path, 1, 1)),
            }
            diagnostic
        })
        .collect()
}
