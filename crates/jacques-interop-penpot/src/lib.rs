//! Pure validation for read-only Penpot export-bundle metadata.
//!
//! Penpot project/export data is deliberately opaque here. This crate validates only an authored
//! portable bundle; a separate filesystem-aware adapter may later resolve and inspect its files.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::path::Path;

use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use yaml_serde::Value as YamlValue;

pub const PENPOT_EXPORT_BUNDLE_SCHEMA_VERSION: u32 = 1;
pub const PENPOT_EXPORT_BUNDLE_KIND: &str = "jacques-penpot-export-bundle";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PenpotExportBundleValidation {
    pub bundle: Option<PenpotExportBundle>,
    pub report: ValidationReport,
}
impl PenpotExportBundleValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.bundle.is_some() && self.report.is_valid()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotExportBundle {
    pub schema_version: u32,
    pub kind: String,
    pub source: PenpotSource,
    pub assets: Vec<PenpotAsset>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotSource {
    pub file: String,
    pub application: String,
    #[serde(default)]
    pub digest: Option<String>,
    /// Opaque upstream identity. Consumers MUST redact this rather than present it by default.
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotAsset {
    pub id: String,
    pub source_name: String,
    pub semantic_role: String,
    pub exports: Vec<PenpotExport>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PenpotExport {
    pub format: ExportFormat,
    pub path: String,
    pub digest: String,
    #[serde(default)]
    pub view_box: Option<String>,
    #[serde(default)]
    pub dimensions: Option<Dimensions>,
    #[serde(default)]
    pub scale: Option<u32>,
    #[serde(default)]
    pub accessibility: Option<Accessibility>,
    #[serde(default)]
    pub provenance: Option<Provenance>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Svg,
    Png,
    Pdf,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Accessibility {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    #[serde(default)]
    pub page_id: Option<String>,
    #[serde(default)]
    pub node_id: Option<String>,
    #[serde(default)]
    pub export_id: Option<String>,
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// Parse and validate a v1 Penpot export bundle without reading files or contacting Penpot.
#[must_use]
pub fn validate_penpot_export_bundle_yaml(source: &str) -> PenpotExportBundleValidation {
    let raw = match yaml_serde::from_str::<YamlValue>(source)
        .map_err(|error| error.to_string())
        .and_then(|yaml| serde_json::to_value(yaml).map_err(|error| error.to_string()))
    {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-PEN-001",
                format!("Penpot export-bundle YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-PEN-002",
            "The Penpot export-bundle root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };
    let mut diagnostics = Vec::new();
    validate_structure(root, &mut diagnostics);
    let bundle = match serde_json::from_value::<PenpotExportBundle>(raw) {
        Ok(bundle) => {
            validate_semantics(&bundle, &mut diagnostics);
            Some(bundle)
        }
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-PEN-002",
                format!("Penpot export-bundle fields do not match the v1 contract: {error}"),
                "/",
            ));
            None
        }
    };
    attach_locations(&mut diagnostics, source);
    PenpotExportBundleValidation {
        bundle,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_structure(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    keys(
        root,
        &["schemaVersion", "kind", "source", "assets"],
        "/",
        diagnostics,
    );
    required(
        root,
        &["schemaVersion", "kind", "source", "assets"],
        "/",
        diagnostics,
    );
    if let Some(source) = root.get("source").and_then(Value::as_object) {
        keys(
            source,
            &["file", "application", "digest", "projectId"],
            "/source",
            diagnostics,
        );
        required(source, &["file", "application"], "/source", diagnostics);
    }
    if let Some(assets) = root.get("assets").and_then(Value::as_array) {
        for (i, value) in assets.iter().enumerate() {
            let p = format!("/assets/{i}");
            let Some(asset) = value.as_object() else {
                continue;
            };
            keys(
                asset,
                &["id", "sourceName", "semanticRole", "exports"],
                &p,
                diagnostics,
            );
            required(
                asset,
                &["id", "sourceName", "semanticRole", "exports"],
                &p,
                diagnostics,
            );
            if let Some(exports) = asset.get("exports").and_then(Value::as_array) {
                for (j, value) in exports.iter().enumerate() {
                    let p = format!("{p}/exports/{j}");
                    let Some(export) = value.as_object() else {
                        continue;
                    };
                    keys(
                        export,
                        &[
                            "format",
                            "path",
                            "digest",
                            "viewBox",
                            "dimensions",
                            "scale",
                            "accessibility",
                            "provenance",
                        ],
                        &p,
                        diagnostics,
                    );
                    required(export, &["format", "path", "digest"], &p, diagnostics);
                    if let Some(dim) = export.get("dimensions").and_then(Value::as_object) {
                        keys(
                            dim,
                            &["width", "height"],
                            &format!("{p}/dimensions"),
                            diagnostics,
                        );
                        required(
                            dim,
                            &["width", "height"],
                            &format!("{p}/dimensions"),
                            diagnostics,
                        );
                    }
                    if let Some(a11y) = export.get("accessibility").and_then(Value::as_object) {
                        keys(
                            a11y,
                            &["title", "description"],
                            &format!("{p}/accessibility"),
                            diagnostics,
                        );
                    }
                    if let Some(provenance) = export.get("provenance").and_then(Value::as_object) {
                        keys(
                            provenance,
                            &["pageId", "nodeId", "exportId"],
                            &format!("{p}/provenance"),
                            diagnostics,
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_semantics(bundle: &PenpotExportBundle, diagnostics: &mut Vec<Diagnostic>) {
    if bundle.schema_version != PENPOT_EXPORT_BUNDLE_SCHEMA_VERSION {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "schemaVersion must be 1.".to_owned(),
            "/schemaVersion",
        ));
    }
    if bundle.kind != PENPOT_EXPORT_BUNDLE_KIND {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "kind must be 'jacques-penpot-export-bundle'.".to_owned(),
            "/kind",
        ));
    }
    if bundle.source.application != "penpot" {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "source.application must be 'penpot'.".to_owned(),
            "/source/application",
        ));
    }
    path(&bundle.source.file, "/source/file", diagnostics);
    if !Path::new(&bundle.source.file)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
    {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-004",
            "source.file must name an opaque Penpot JSON export file ending in '.json'.".to_owned(),
            "/source/file",
        ));
    }
    if let Some(digest_value) = &bundle.source.digest {
        digest(digest_value, "/source/digest", diagnostics);
    }
    if let Some(project_id) = &bundle.source.project_id {
        identifier(project_id, "/source/projectId", diagnostics);
    }
    if bundle.assets.is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "assets must contain at least one asset.".to_owned(),
            "/assets",
        ));
    }
    let mut asset_ids = BTreeSet::new();
    let mut export_paths = BTreeSet::new();
    for (i, asset) in bundle.assets.iter().enumerate() {
        let p = format!("/assets/{i}");
        identifier(&asset.id, &format!("{p}/id"), diagnostics);
        nonblank(&asset.source_name, &format!("{p}/sourceName"), diagnostics);
        nonblank(
            &asset.semantic_role,
            &format!("{p}/semanticRole"),
            diagnostics,
        );
        if !asset_ids.insert(&asset.id) {
            diagnostics.push(diagnostic(
                "JACQUES-PEN-004",
                format!("asset id '{}' is duplicated.", asset.id),
                &format!("{p}/id"),
            ));
        }
        if asset.exports.is_empty() {
            diagnostics.push(diagnostic(
                "JACQUES-PEN-003",
                "exports must contain at least one export.".to_owned(),
                &format!("{p}/exports"),
            ));
        }
        for (j, export) in asset.exports.iter().enumerate() {
            let p = format!("{p}/exports/{j}");
            path(&export.path, &format!("{p}/path"), diagnostics);
            digest(&export.digest, &format!("{p}/digest"), diagnostics);
            if !export_paths.insert(&export.path) {
                diagnostics.push(diagnostic(
                    "JACQUES-PEN-004",
                    format!("export path '{}' is duplicated.", export.path),
                    &format!("{p}/path"),
                ));
            }
            if export.scale.is_some_and(|scale| scale == 0) {
                diagnostics.push(diagnostic(
                    "JACQUES-PEN-003",
                    "scale must be greater than zero.".to_owned(),
                    &format!("{p}/scale"),
                ));
            }
            if export
                .dimensions
                .as_ref()
                .is_some_and(|d| d.width == 0 || d.height == 0)
            {
                diagnostics.push(diagnostic(
                    "JACQUES-PEN-003",
                    "dimensions must be positive.".to_owned(),
                    &format!("{p}/dimensions"),
                ));
            }
            match export.format {
                ExportFormat::Svg if export.scale.is_some() || export.dimensions.is_some() => {
                    diagnostics.push(diagnostic(
                        "JACQUES-PEN-004",
                        "PNG-only scale and dimensions must not be attached to an SVG export."
                            .to_owned(),
                        &p,
                    ));
                }
                ExportFormat::Png if export.view_box.is_some() => diagnostics.push(diagnostic(
                    "JACQUES-PEN-004",
                    "SVG-only viewBox must not be attached to a PNG export.".to_owned(),
                    &p,
                )),
                ExportFormat::Pdf
                    if export.view_box.is_some()
                        || export.scale.is_some()
                        || export.dimensions.is_some() =>
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-PEN-004",
                        "SVG/PNG-specific fields must not be attached to a PDF export.".to_owned(),
                        &p,
                    ));
                }
                _ => {}
            }
            if export.format == ExportFormat::Svg
                && export
                    .view_box
                    .as_deref()
                    .is_some_and(|value| value.trim().is_empty())
            {
                diagnostics.push(diagnostic(
                    "JACQUES-PEN-003",
                    "SVG viewBox must not be blank when declared.".to_owned(),
                    &format!("{p}/viewBox"),
                ));
            }
            if let Some(a11y) = &export.accessibility {
                if a11y.title.as_deref().is_none_or(|v| v.trim().is_empty())
                    && a11y
                        .description
                        .as_deref()
                        .is_none_or(|v| v.trim().is_empty())
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-PEN-003",
                        "accessibility must provide a nonblank title or description.".to_owned(),
                        &format!("{p}/accessibility"),
                    ));
                }
            }
            if let Some(provenance) = &export.provenance {
                for (field, value) in [
                    ("pageId", &provenance.page_id),
                    ("nodeId", &provenance.node_id),
                    ("exportId", &provenance.export_id),
                ] {
                    if let Some(value) = value {
                        identifier(value, &format!("{p}/provenance/{field}"), diagnostics);
                    }
                }
            }
        }
    }
}

fn keys(
    object: &Map<String, Value>,
    allowed: &[&str],
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) && !is_extension(key) {
            diagnostics.push(diagnostic(
                "JACQUES-PEN-002",
                format!("Unknown Penpot export-bundle key '{key}'."),
                &format!("{pointer}/{key}"),
            ));
        }
    }
}
fn required(
    object: &Map<String, Value>,
    fields: &[&str],
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for field in fields {
        if !object.contains_key(*field) {
            diagnostics.push(diagnostic(
                "JACQUES-PEN-002",
                format!("Required field '{field}' is missing."),
                &format!("{pointer}/{field}"),
            ));
        }
    }
}
fn is_extension(key: &str) -> bool {
    key.strip_prefix("x-").is_some_and(|tail| !tail.is_empty())
}
fn identifier(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.is_empty()
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        diagnostics.push(diagnostic("JACQUES-PEN-003", "Value must be a nonempty ASCII semantic identifier using letters, digits, dots, hyphens, or underscores.".to_owned(), pointer));
    }
}
fn nonblank(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.trim().is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "Value must not be blank.".to_owned(),
            pointer,
        ));
    }
}
fn path(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.is_empty()
        || value.starts_with('/')
        || value.contains('\\')
        || value.contains('\0')
        || value.split('/').any(|part| part.is_empty() || part == ".")
    {
        diagnostics.push(diagnostic("JACQUES-PEN-003", "Path must be a nonempty relative slash-separated path without empty or current-directory segments. Parent segments are resolved and contained by the filesystem integration.".to_owned(), pointer));
    }
}
fn digest(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    let Some(hex) = value.strip_prefix("sha256:") else {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "Digest must be a sha256: prefixed lowercase SHA-256 digest.".to_owned(),
            pointer,
        ));
        return;
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        diagnostics.push(diagnostic(
            "JACQUES-PEN-003",
            "Digest must be a sha256: prefixed lowercase SHA-256 digest.".to_owned(),
            pointer,
        ));
    }
}
fn diagnostic(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(pointer, "Penpot export bundles are portable metadata; source data and exports are resolved by a separate integration.", "Correct the export bundle at this JSON pointer and validate it again.")
}
fn invalid(
    code: &str,
    message: String,
    pointer: &str,
    source: &str,
) -> PenpotExportBundleValidation {
    let mut diagnostic = diagnostic(code, message, pointer);
    diagnostic.location = location_for(source, pointer);
    PenpotExportBundleValidation {
        bundle: None,
        report: ValidationReport::new(vec![diagnostic]),
    }
}
fn attach_locations(diagnostics: &mut [Diagnostic], source: &str) {
    for diagnostic in diagnostics {
        if let Some(pointer) = diagnostic.pointer.as_deref() {
            diagnostic.location = location_for(source, pointer);
        }
    }
}
fn location_for(source: &str, pointer: &str) -> Option<SourceLocation> {
    let key = pointer
        .rsplit('/')
        .next()?
        .replace("~1", "/")
        .replace("~0", "~");
    source.lines().enumerate().find_map(|(i, line)| {
        let trimmed = line.trim_start().trim_start_matches("- ");
        (key.is_empty() || trimmed.starts_with(&format!("{key}:")))
            .then(|| SourceLocation::new(i + 1, line.len() - line.trim_start().len() + 1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    fn valid() -> String {
        format!(
            "schemaVersion: 1\nkind: jacques-penpot-export-bundle\nx-vendor: retained\nsource:\n  file: exports/penpot.json\n  application: penpot\n  digest: {D}\n  projectId: project.123\nassets:\n  - id: brand.logo\n    sourceName: Brand Logo\n    semanticRole: brand-mark\n    exports:\n      - format: svg\n        path: exports/logo.svg\n        digest: {D}\n        viewBox: 0 0 24 24\n        accessibility: {{ title: Brand logo }}\n        provenance: {{ pageId: page.1, nodeId: node.2 }}\n      - format: png\n        path: exports/logo.png\n        digest: {D}\n        scale: 2\n        dimensions: {{ width: 48, height: 48 }}\n      - format: pdf\n        path: exports/logo.pdf\n        digest: {D}\n"
        )
    }
    fn codes(value: &PenpotExportBundleValidation) -> Vec<&str> {
        value
            .report
            .diagnostics()
            .iter()
            .map(|d| d.code.as_str())
            .collect()
    }
    #[test]
    fn accepts_valid_bundle_and_extensions() {
        let result = validate_penpot_export_bundle_yaml(&valid());
        assert!(result.is_valid(), "{:?}", result.report.diagnostics());
        let bundle = result.bundle.unwrap();
        assert_eq!(bundle.extensions["x-vendor"], "retained");
        assert_eq!(bundle.source.project_id.as_deref(), Some("project.123"));
    }
    #[test]
    fn validates_the_checked_in_portable_export_fixture() {
        let fixture =
            include_str!("../../../fixtures/penpot-export/design/penpot/brand-export.penpot.yaml");
        let result = validate_penpot_export_bundle_yaml(fixture);
        assert!(result.is_valid(), "{:?}", result.report.diagnostics());
    }
    #[test]
    fn rejects_invalid_yaml_and_non_mapping_root() {
        assert_eq!(
            codes(&validate_penpot_export_bundle_yaml("assets: [")),
            vec!["JACQUES-PEN-001"]
        );
        assert_eq!(
            codes(&validate_penpot_export_bundle_yaml("- item")),
            vec!["JACQUES-PEN-002"]
        );
    }
    #[test]
    fn rejects_duplicate_yaml_keys() {
        let source = valid().replacen(
            "kind: jacques-penpot-export-bundle",
            "kind: jacques-penpot-export-bundle\nkind: duplicate",
            1,
        );
        assert_eq!(
            codes(&validate_penpot_export_bundle_yaml(&source)),
            vec!["JACQUES-PEN-001"]
        );
    }
    #[test]
    fn rejects_unknown_non_namespaced_fields() {
        let result = validate_penpot_export_bundle_yaml(
            &valid().replace("x-vendor: retained", "surprise: no"),
        );
        assert!(codes(&result).contains(&"JACQUES-PEN-002"));
    }
    #[test]
    fn rejects_bad_identity_paths_and_digests() {
        let result = validate_penpot_export_bundle_yaml(
            &valid()
                .replace("project.123", "a/b")
                .replace("exports/logo.svg", "/escape.svg")
                .replace(D, "BAD"),
        );
        assert!(codes(&result).contains(&"JACQUES-PEN-003"));
    }
    #[test]
    fn rejects_duplicate_asset_ids_and_export_paths() {
        let source = format!(
            "{}  - id: brand.logo\n    sourceName: Other\n    semanticRole: icon\n    exports:\n      - format: svg\n        path: exports/logo.svg\n        digest: {D}\n",
            valid()
        );
        assert!(codes(&validate_penpot_export_bundle_yaml(&source)).contains(&"JACQUES-PEN-004"));
    }
    #[test]
    fn rejects_wrong_contract_and_empty_collections() {
        let result = validate_penpot_export_bundle_yaml(
            "schemaVersion: 2\nkind: wrong\nsource: { file: source.json, application: figma }\nassets: []\n",
        );
        assert!(codes(&result).contains(&"JACQUES-PEN-003"));
    }
    #[test]
    fn rejects_format_specific_fields_and_invalid_optional_objects() {
        let source = valid()
            .replace(
                "format: png\n        path",
                "format: png\n        viewBox: 0 0 1 1\n        path",
            )
            .replace(
                "format: pdf\n        path",
                "format: pdf\n        dimensions: { width: 0, height: 48 }\n        path",
            )
            .replace("title: Brand logo", "title: '   '");
        let result = validate_penpot_export_bundle_yaml(&source);
        assert!(codes(&result).contains(&"JACQUES-PEN-004"));
        assert!(codes(&result).contains(&"JACQUES-PEN-003"));
    }
    #[test]
    fn requires_a_json_source_and_nonblank_declared_svg_view_box() {
        let source = valid()
            .replace("exports/penpot.json", "exports/penpot.bin")
            .replace("viewBox: 0 0 24 24", "viewBox: ' '");
        let result = validate_penpot_export_bundle_yaml(&source);
        assert!(codes(&result).contains(&"JACQUES-PEN-004"));
        assert!(codes(&result).contains(&"JACQUES-PEN-003"));
    }
}
