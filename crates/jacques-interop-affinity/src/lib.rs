//! Portable validation for authored Affinity export sidecars.
//!
//! This crate deliberately does not parse or automate Affinity documents. An Affinity file is an
//! opaque, user-owned source artifact; this sidecar records the semantic exports that JACQUES may
//! later resolve and inspect through a separate, filesystem-aware integration.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;

use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use yaml_serde::Value as YamlValue;

/// The sole supported Affinity sidecar schema revision.
pub const AFFINITY_SIDECAR_SCHEMA_VERSION: u32 = 1;
/// The canonical Affinity sidecar discriminator.
pub const AFFINITY_SIDECAR_KIND: &str = "jacques-affinity-sidecar";

/// A fully decoded Affinity sidecar and its deterministic validation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AffinitySidecarValidation {
    /// The typed sidecar when its YAML shape decoded successfully.
    pub sidecar: Option<AffinitySidecar>,
    /// Deterministically ordered validation diagnostics.
    pub report: ValidationReport,
}

impl AffinitySidecarValidation {
    /// Returns true only if decoding succeeded and all semantic checks pass.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.sidecar.is_some() && self.report.is_valid()
    }
}

/// An authored sidecar describing semantic exports from an Affinity document.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinitySidecar {
    /// The fixed integer v1 schema version.
    pub schema_version: u32,
    /// The fixed sidecar kind.
    pub kind: String,
    /// The opaque Affinity source document declaration.
    pub source: AffinitySource,
    /// Semantic assets exported from the source document.
    pub assets: Vec<AffinityAsset>,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// A reference to the native source artifact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinitySource {
    /// Relative native-document path, resolved and contained by a filesystem-aware integration.
    pub file: String,
    /// Must be `affinity` in v1.
    pub application: String,
    /// Optional `sha256:`-prefixed lowercase digest recorded at sidecar authoring time.
    #[serde(default)]
    pub digest: Option<String>,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// A semantically named asset in the native source.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinityAsset {
    /// Stable semantic identifier, unique within the sidecar.
    pub id: String,
    /// The human-facing source layer, page, or object name.
    pub source_name: String,
    /// The semantic use of this asset.
    pub semantic_role: String,
    /// Named variants expected from this asset.
    pub required_variants: Vec<String>,
    /// Concrete exports for the asset variants.
    pub exports: Vec<AffinityExport>,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// A concrete export produced from an Affinity source artifact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AffinityExport {
    /// The required variant fulfilled by this export.
    pub variant: String,
    /// The portable output format.
    pub format: ExportFormat,
    /// Relative export path, resolved and contained by a filesystem-aware integration.
    pub path: String,
    /// `sha256:`-prefixed lowercase digest of the exported bytes.
    pub digest: String,
    /// Optional raster scale; only meaningful for PNG.
    #[serde(default)]
    pub scale: Option<u32>,
    /// Optional raster dimensions; only meaningful for PNG.
    #[serde(default)]
    pub dimensions: Option<Dimensions>,
    /// Optional SVG view box; only meaningful for SVG.
    #[serde(default)]
    pub view_box: Option<String>,
    /// Optional SVG font allow-list; only meaningful for SVG.
    #[serde(default)]
    pub allowed_fonts: Option<Vec<String>>,
    /// Optional SVG raw color allow-list; only meaningful for SVG.
    #[serde(default)]
    pub allowed_raw_colors: Option<Vec<String>>,
    /// Optional SVG raster-embedding permission; only meaningful for SVG.
    #[serde(default)]
    pub allow_raster_embedding: Option<bool>,
    /// Optional accessible description for the export.
    #[serde(default)]
    pub accessibility: Option<Accessibility>,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// The format supported by a v1 export declaration.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    /// Scalable Vector Graphics.
    Svg,
    /// Portable Network Graphics.
    Png,
}

/// Positive pixel dimensions for a raster export.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Dimensions {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// Accessible text associated with an export.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Accessibility {
    /// Short accessible title.
    #[serde(default)]
    pub title: Option<String>,
    /// Longer accessible description.
    #[serde(default)]
    pub description: Option<String>,
    /// Vendor or future extension data, restricted to `x-*` keys by validation.
    #[serde(flatten)]
    pub extensions: Map<String, Value>,
}

/// Parses and validates a v1 Affinity export sidecar from YAML.
///
/// The operation is pure: it validates only the sidecar's content and does not access its native
/// source file, exported paths, hashes, or design application.
#[must_use]
pub fn validate_affinity_sidecar_yaml(source: &str) -> AffinitySidecarValidation {
    let raw = match yaml_serde::from_str::<YamlValue>(source)
        .map_err(|error| error.to_string())
        .and_then(|yaml| serde_json::to_value(yaml).map_err(|error| error.to_string()))
    {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-AFF-001",
                format!("Affinity sidecar YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-AFF-002",
            "The Affinity sidecar root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };

    let mut diagnostics = Vec::new();
    validate_structure(root, &mut diagnostics);
    let sidecar = match serde_json::from_value::<AffinitySidecar>(raw) {
        Ok(sidecar) => {
            validate_semantics(&sidecar, &mut diagnostics);
            Some(sidecar)
        }
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-AFF-002",
                format!("Affinity sidecar fields do not match the v1 contract: {error}"),
                "/",
            ));
            None
        }
    };
    attach_locations(&mut diagnostics, source);
    AffinitySidecarValidation {
        sidecar,
        report: ValidationReport::new(diagnostics),
    }
}

#[allow(clippy::too_many_lines)]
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
            &["file", "application", "digest"],
            "/source",
            diagnostics,
        );
        required(source, &["file", "application"], "/source", diagnostics);
    }
    if let Some(assets) = root.get("assets").and_then(Value::as_array) {
        for (asset_index, asset) in assets.iter().enumerate() {
            let pointer = format!("/assets/{asset_index}");
            let Some(asset) = asset.as_object() else {
                continue;
            };
            keys(
                asset,
                &[
                    "id",
                    "sourceName",
                    "semanticRole",
                    "requiredVariants",
                    "exports",
                ],
                &pointer,
                diagnostics,
            );
            required(
                asset,
                &[
                    "id",
                    "sourceName",
                    "semanticRole",
                    "requiredVariants",
                    "exports",
                ],
                &pointer,
                diagnostics,
            );
            if let Some(exports) = asset.get("exports").and_then(Value::as_array) {
                for (export_index, export) in exports.iter().enumerate() {
                    let export_pointer = format!("{pointer}/exports/{export_index}");
                    let Some(export) = export.as_object() else {
                        continue;
                    };
                    keys(
                        export,
                        &[
                            "variant",
                            "format",
                            "path",
                            "digest",
                            "scale",
                            "dimensions",
                            "viewBox",
                            "allowedFonts",
                            "allowedRawColors",
                            "allowRasterEmbedding",
                            "accessibility",
                        ],
                        &export_pointer,
                        diagnostics,
                    );
                    required(
                        export,
                        &["variant", "format", "path", "digest"],
                        &export_pointer,
                        diagnostics,
                    );
                    if let Some(dimensions) = export.get("dimensions").and_then(Value::as_object) {
                        keys(
                            dimensions,
                            &["width", "height"],
                            &format!("{export_pointer}/dimensions"),
                            diagnostics,
                        );
                        required(
                            dimensions,
                            &["width", "height"],
                            &format!("{export_pointer}/dimensions"),
                            diagnostics,
                        );
                    }
                    if let Some(accessibility) =
                        export.get("accessibility").and_then(Value::as_object)
                    {
                        keys(
                            accessibility,
                            &["title", "description"],
                            &format!("{export_pointer}/accessibility"),
                            diagnostics,
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_semantics(sidecar: &AffinitySidecar, diagnostics: &mut Vec<Diagnostic>) {
    if sidecar.schema_version != AFFINITY_SIDECAR_SCHEMA_VERSION {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "schemaVersion must be 1.".to_owned(),
            "/schemaVersion",
        ));
    }
    if sidecar.kind != AFFINITY_SIDECAR_KIND {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "kind must be 'jacques-affinity-sidecar'.".to_owned(),
            "/kind",
        ));
    }
    if sidecar.source.application != "affinity" {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "source.application must be 'affinity'.".to_owned(),
            "/source/application",
        ));
    }
    path(&sidecar.source.file, "/source/file", diagnostics);
    if let Some(source_digest) = &sidecar.source.digest {
        digest(source_digest, "/source/digest", diagnostics);
    }
    if sidecar.assets.is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "assets must contain at least one asset.".to_owned(),
            "/assets",
        ));
    }

    let mut asset_ids = BTreeSet::new();
    let mut export_paths = BTreeSet::new();
    for (asset_index, asset) in sidecar.assets.iter().enumerate() {
        let base = format!("/assets/{asset_index}");
        identifier(&asset.id, &format!("{base}/id"), diagnostics);
        nonblank(
            &asset.source_name,
            &format!("{base}/sourceName"),
            diagnostics,
        );
        nonblank(
            &asset.semantic_role,
            &format!("{base}/semanticRole"),
            diagnostics,
        );
        if !asset_ids.insert(&asset.id) {
            diagnostics.push(diagnostic(
                "JACQUES-AFF-004",
                format!("asset id '{}' is duplicated.", asset.id),
                &format!("{base}/id"),
            ));
        }
        if asset.required_variants.is_empty() {
            diagnostics.push(diagnostic(
                "JACQUES-AFF-003",
                "requiredVariants must not be empty.".to_owned(),
                &format!("{base}/requiredVariants"),
            ));
        }
        let mut required = BTreeSet::new();
        for (variant_index, variant) in asset.required_variants.iter().enumerate() {
            let pointer = format!("{base}/requiredVariants/{variant_index}");
            identifier(variant, &pointer, diagnostics);
            if !required.insert(variant) {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    format!("required variant '{variant}' is duplicated."),
                    &pointer,
                ));
            }
        }
        let mut actual = BTreeSet::new();
        for (export_index, export) in asset.exports.iter().enumerate() {
            let pointer = format!("{base}/exports/{export_index}");
            identifier(&export.variant, &format!("{pointer}/variant"), diagnostics);
            if !actual.insert(&export.variant) {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    format!(
                        "export variant '{}' is duplicated for this asset.",
                        export.variant
                    ),
                    &format!("{pointer}/variant"),
                ));
            }
            if !required.contains(&export.variant) {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    format!(
                        "export variant '{}' is not declared by requiredVariants.",
                        export.variant
                    ),
                    &format!("{pointer}/variant"),
                ));
            }
            path(&export.path, &format!("{pointer}/path"), diagnostics);
            if !export_paths.insert(&export.path) {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    format!("export path '{}' is duplicated.", export.path),
                    &format!("{pointer}/path"),
                ));
            }
            digest(&export.digest, &format!("{pointer}/digest"), diagnostics);
            if export.scale.is_some_and(|scale| scale == 0) {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-003",
                    "scale must be greater than zero.".to_owned(),
                    &format!("{pointer}/scale"),
                ));
            }
            if export
                .dimensions
                .as_ref()
                .is_some_and(|value| value.width == 0 || value.height == 0)
            {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-003",
                    "dimensions must be positive.".to_owned(),
                    &format!("{pointer}/dimensions"),
                ));
            }
            if export.format == ExportFormat::Png
                && (export.view_box.is_some()
                    || export.allowed_fonts.is_some()
                    || export.allowed_raw_colors.is_some()
                    || export.allow_raster_embedding.is_some())
            {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    "SVG-only fields must not be attached to a PNG export.".to_owned(),
                    &pointer,
                ));
            }
            if export.format == ExportFormat::Svg
                && (export.scale.is_some() || export.dimensions.is_some())
            {
                diagnostics.push(diagnostic(
                    "JACQUES-AFF-004",
                    "PNG-only scale and dimensions must not be attached to an SVG export."
                        .to_owned(),
                    &pointer,
                ));
            }
            if let Some(accessibility) = &export.accessibility {
                if accessibility
                    .title
                    .as_deref()
                    .is_none_or(|value| value.trim().is_empty())
                    && accessibility
                        .description
                        .as_deref()
                        .is_none_or(|value| value.trim().is_empty())
                {
                    diagnostics.push(diagnostic(
                        "JACQUES-AFF-003",
                        "accessibility must provide a nonblank title or description.".to_owned(),
                        &format!("{pointer}/accessibility"),
                    ));
                }
            }
        }
        for variant in required.difference(&actual) {
            diagnostics.push(diagnostic(
                "JACQUES-AFF-004",
                format!("required variant '{variant}' has no export."),
                &format!("{base}/requiredVariants"),
            ));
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
                "JACQUES-AFF-002",
                format!("Unknown Affinity sidecar key '{key}'."),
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
                "JACQUES-AFF-002",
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
        diagnostics.push(diagnostic("JACQUES-AFF-003", "Value must be a nonempty ASCII semantic identifier using letters, digits, dots, hyphens, or underscores.".to_owned(), pointer));
    }
}
fn nonblank(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.trim().is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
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
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "Path must be a nonempty relative slash-separated path without empty or current-directory segments. Parent segments are resolved and contained by the filesystem integration.".to_owned(),
            pointer,
        ));
    }
}
fn digest(value: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    let Some(hex) = value.strip_prefix("sha256:") else {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "Digest must be a sha256: prefixed lowercase SHA-256 digest.".to_owned(),
            pointer,
        ));
        return;
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        diagnostics.push(diagnostic(
            "JACQUES-AFF-003",
            "Digest must be a sha256: prefixed lowercase SHA-256 digest.".to_owned(),
            pointer,
        ));
    }
}
fn diagnostic(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(pointer, "Affinity sidecars are portable metadata; native documents and exports are resolved by a separate integration.", "Correct the sidecar at this JSON pointer and validate it again.")
}
fn invalid(code: &str, message: String, pointer: &str, source: &str) -> AffinitySidecarValidation {
    let mut diagnostic = diagnostic(code, message, pointer);
    diagnostic.location = location_for(source, pointer);
    AffinitySidecarValidation {
        sidecar: None,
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
    source.lines().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim_start().trim_start_matches("- ");
        (key.is_empty() || trimmed.starts_with(&format!("{key}:")))
            .then(|| SourceLocation::new(index + 1, line.len() - line.trim_start().len() + 1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    fn valid() -> String {
        format!(
            "schemaVersion: 1\nkind: jacques-affinity-sidecar\nx-vendor: preserved\nsource:\n  file: ../sources/brand.afdesign\n  application: affinity\n  digest: {DIGEST}\nassets:\n  - id: brand.logo.primary\n    sourceName: Logo Lockup\n    semanticRole: brand-mark\n    requiredVariants: [default, mono]\n    exports:\n      - variant: default\n        format: svg\n        path: ../exports/logo.svg\n        digest: {DIGEST}\n        viewBox: 0 0 24 24\n        allowedFonts: []\n        allowedRawColors: ['#102b3a']\n        allowRasterEmbedding: false\n        accessibility:\n          title: Brand logo\n      - variant: mono\n        format: png\n        path: ../exports/logo-mono.png\n        digest: {DIGEST}\n        scale: 2\n        dimensions: {{ width: 48, height: 48 }}\n"
        )
    }
    fn codes(value: &AffinitySidecarValidation) -> Vec<&str> {
        value
            .report
            .diagnostics()
            .iter()
            .map(|item| item.code.as_str())
            .collect()
    }

    #[test]
    fn accepts_valid_sidecar_and_extensions() {
        let result = validate_affinity_sidecar_yaml(&valid());
        assert!(result.is_valid(), "{:?}", result.report.diagnostics());
        let sidecar = result.sidecar.unwrap();
        assert_eq!(sidecar.assets.len(), 1);
        assert_eq!(sidecar.extensions["x-vendor"], "preserved");
        assert!(
            serde_json::to_value(sidecar)
                .unwrap()
                .get("x-vendor")
                .is_some()
        );
    }
    #[test]
    fn rejects_invalid_yaml() {
        assert_eq!(
            codes(&validate_affinity_sidecar_yaml("assets: [")),
            vec!["JACQUES-AFF-001"]
        );
    }
    #[test]
    fn rejects_unknown_key_but_allows_x_extension() {
        let invalid = valid().replace("x-vendor: preserved", "unapproved: no");
        assert!(codes(&validate_affinity_sidecar_yaml(&invalid)).contains(&"JACQUES-AFF-002"));
    }
    #[test]
    fn rejects_bad_paths_and_digests() {
        let invalid = valid()
            .replace("../exports/logo.svg", "/escape.svg")
            .replace(DIGEST, "BAD");
        assert!(codes(&validate_affinity_sidecar_yaml(&invalid)).contains(&"JACQUES-AFF-003"));
    }
    #[test]
    fn rejects_duplicate_and_missing_variants_and_paths() {
        let invalid = valid()
            .replace(
                "requiredVariants: [default, mono]",
                "requiredVariants: [default, default, missing]",
            )
            .replace("variant: mono", "variant: default")
            .replace("exports/logo-mono.png", "exports/logo.svg");
        assert!(codes(&validate_affinity_sidecar_yaml(&invalid)).contains(&"JACQUES-AFF-004"));
    }
    #[test]
    fn rejects_duplicate_asset_ids() {
        let duplicate_asset = valid().replace(
            "        dimensions: { width: 48, height: 48 }\n",
            "        dimensions: { width: 48, height: 48 }\n  - id: brand.logo.primary\n    sourceName: Duplicate\n    semanticRole: icon\n    requiredVariants: [default]\n    exports:\n      - variant: default\n        format: svg\n        path: ../exports/duplicate.svg\n        digest: sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n",
        );
        assert!(
            codes(&validate_affinity_sidecar_yaml(&duplicate_asset)).contains(&"JACQUES-AFF-004")
        );
    }
    #[test]
    fn rejects_wrong_schema_and_kind() {
        let invalid = valid()
            .replace("schemaVersion: 1", "schemaVersion: 2")
            .replace("kind: jacques-affinity-sidecar", "kind: another-kind");
        assert!(codes(&validate_affinity_sidecar_yaml(&invalid)).contains(&"JACQUES-AFF-003"));
    }
    #[test]
    fn rejects_format_specific_fields() {
        let invalid = valid().replace(
            "format: png\n        path",
            "format: png\n        viewBox: 0 0 1 1\n        path",
        );
        assert!(codes(&validate_affinity_sidecar_yaml(&invalid)).contains(&"JACQUES-AFF-004"));
    }
}
