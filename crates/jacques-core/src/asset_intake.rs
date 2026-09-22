//! Pure parsing and validation for read-only JACQUES asset intake descriptors.

use jacques_types::{Diagnostic, Severity, ValidationReport};
use jacques_yaml_safety::has_unsafe_yaml_constructs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-asset-intake.schema.json");

/// A closed declaration of one content-addressed, read-only design asset.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetIntakeDescriptor {
    /// Descriptor compatibility version.
    pub schema_version: String,
    /// Fixed descriptor kind.
    pub kind: String,
    /// Stable asset identity.
    pub id: String,
    /// The only minimal, non-assertive provenance declaration accepted in v1.
    pub provenance: AssetIntakeProvenance,
    /// The asset to inspect without modifying it.
    pub asset: AssetIntakeAsset,
}

/// The single content-addressed asset declared by an intake descriptor.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetIntakeAsset {
    /// Strict, normalized path relative to the workspace root.
    pub path: String,
    /// Declared source format.
    pub format: AssetFormat,
    /// Expected asset bytes, encoded as a lowercase SHA-256 content digest.
    pub sha256: String,
}

/// Formats supported by the initial read-only asset intake.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetFormat {
    /// Scalable Vector Graphics.
    Svg,
    /// Portable Document Format.
    Pdf,
}

/// Minimal provenance permitted for a read-only author-supplied asset.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum AssetIntakeProvenance {
    /// The descriptor author declares the asset; JACQUES does not independently verify it.
    #[serde(rename = "author-declared")]
    AuthorDeclared,
}

/// Deterministic descriptor validation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetIntakeValidation {
    /// Typed descriptor when parsing and decoding succeeded.
    pub descriptor: Option<AssetIntakeDescriptor>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl AssetIntakeValidation {
    /// Returns true only for a typed descriptor without blocking diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.descriptor.is_some() && self.report.is_valid()
    }
}

/// Parses and validates an asset intake descriptor without filesystem access.
///
/// This function validates only the authored declaration. Runtime code owns
/// bounded source preflight, no-follow reads, asset byte hashing, and the
/// emitted digest of the exact descriptor bytes.
///
/// # Panics
///
/// Panics only if the checked-in schema is malformed, which is a repository
/// invariant covered by schema tests.
#[must_use]
pub fn validate_asset_intake_yaml(source: &str) -> AssetIntakeValidation {
    if has_unsafe_yaml_constructs(source) {
        return invalid(
            "JACQUES-ASSET-INTAKE-001",
            "Asset intake YAML contains unsupported syntax.",
        );
    }
    let Ok(raw) = parse_descriptor_yaml(source) else {
        return invalid(
            "JACQUES-ASSET-INTAKE-001",
            "Asset intake YAML could not be parsed.",
        );
    };
    if !raw.is_object() {
        return invalid(
            "JACQUES-ASSET-INTAKE-002",
            "The asset intake root must be a mapping.",
        );
    }

    let mut diagnostics = Vec::new();
    let schema: Value = serde_json::from_str(SCHEMA).expect("checked-in schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in schema must compile");
    if !validator.is_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-003",
            "Asset intake does not satisfy the closed v1 structural contract.",
        ));
    }

    let descriptor = if let Ok(descriptor) = serde_json::from_value::<AssetIntakeDescriptor>(raw) {
        Some(descriptor)
    } else {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-003",
            "Asset intake fields do not satisfy the closed v1 structural contract.",
        ));
        None
    };
    if let Some(descriptor) = &descriptor {
        validate_semantics(descriptor, &mut diagnostics);
    }
    AssetIntakeValidation {
        descriptor,
        report: ValidationReport::new(diagnostics),
    }
}

/// Decodes YAML in two explicit stages. `yaml_serde::Mapping` rejects duplicate
/// mapping keys while producing its YAML value, so no duplicate-bearing source
/// reaches JSON conversion where a key could otherwise be collapsed.
fn parse_descriptor_yaml(source: &str) -> Result<Value, ()> {
    let yaml = yaml_serde::from_str::<yaml_serde::Value>(source).map_err(|_| ())?;
    serde_json::to_value(yaml).map_err(|_| ())
}

fn validate_semantics(descriptor: &AssetIntakeDescriptor, diagnostics: &mut Vec<Diagnostic>) {
    if descriptor.schema_version != "1" || descriptor.kind != "jacques-asset-intake" {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-004",
            "Asset intake must use schemaVersion '1' and kind 'jacques-asset-intake'.",
        ));
    }
    if !is_asset_identifier(&descriptor.id) {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-005",
            "Asset intake id is not ASCII-safe.",
        ));
    }
    if !validate_asset_intake_path(&descriptor.asset.path) {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-006",
            "Asset intake path is not a normalized ASCII slash path.",
        ));
    }
    if !is_sha256_digest(&descriptor.asset.sha256) {
        diagnostics.push(diagnostic(
            "JACQUES-ASSET-INTAKE-007",
            "Asset intake digest must be sha256: followed by 64 lowercase hexadecimal characters.",
        ));
    }
}

fn is_asset_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

/// Returns whether `value` is a strict normalized asset path.
///
/// Accepted paths are ASCII-only, relative, slash-separated, bounded to 512
/// bytes, and composed of non-dot components containing only ASCII letters,
/// digits, `.`, `_`, and `-`. This is shared by runtime callers so they do not
/// drift from the descriptor's declared path grammar.
#[must_use]
pub fn validate_asset_intake_path(value: &str) -> bool {
    if value.is_empty() || value.len() > 512 || !value.is_ascii() || value.starts_with('/') {
        return false;
    }
    value.split('/').all(|segment| {
        !segment.is_empty()
            && segment != "."
            && segment != ".."
            && segment
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            && segment
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    })
}

fn is_sha256_digest(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return false;
    };
    hex.len() == 64
        && hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn invalid(code: &str, message: &str) -> AssetIntakeValidation {
    AssetIntakeValidation {
        descriptor: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}
