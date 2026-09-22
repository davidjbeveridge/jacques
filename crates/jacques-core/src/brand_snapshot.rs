//! Pure parsing and semantic validation for authored brand snapshots.

use std::collections::BTreeSet;

use jacques_types::{
    BRAND_SNAPSHOT_KIND, BRAND_SNAPSHOT_SCHEMA_VERSION, BrandGuidance, BrandSnapshotContract,
    Diagnostic, ExtensionMetadata, Severity, SourceLocation, ValidationReport,
};
use serde_json::{Map, Value};

const BRAND_SNAPSHOT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-brand-snapshot.schema.json");

/// Result of parsing and validating a brand snapshot without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BrandSnapshotValidation {
    /// Typed snapshot when YAML parsing and decoding succeeded.
    pub snapshot: Option<BrandSnapshotContract>,
    /// Deterministically ordered validation diagnostics.
    pub report: ValidationReport,
}

impl BrandSnapshotValidation {
    /// Returns true only when a snapshot decoded and no blocking diagnostic was found.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.snapshot.is_some() && self.report.is_valid()
    }
}

/// Failure while deriving a canonical brand-snapshot JSON projection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BrandSnapshotProjectionError {
    /// The authored YAML did not satisfy the existing brand-snapshot contract.
    Validation(Box<BrandSnapshotValidation>),
    /// The closed typed contract could not be serialized as JSON.
    Serialization(String),
}

/// Projects a valid authored brand-snapshot YAML record to canonical JSON.
///
/// The authored YAML remains authoritative. This pure projection preserves list
/// order, uses the typed contract's deterministic extension-map order, and
/// always ends in exactly one trailing newline.
///
/// # Errors
///
/// Returns the existing brand-snapshot validation result when the authored YAML
/// is invalid. It does not write or otherwise persist the derived JSON.
pub fn project_brand_snapshot_yaml(source: &str) -> Result<String, BrandSnapshotProjectionError> {
    let validation = validate_brand_snapshot_yaml(source);
    if !validation.is_valid() {
        return Err(BrandSnapshotProjectionError::Validation(Box::new(
            validation,
        )));
    }
    let Some(snapshot) = validation.snapshot.as_ref() else {
        return Err(BrandSnapshotProjectionError::Validation(Box::new(
            validation,
        )));
    };
    serialize_brand_snapshot_json(snapshot)
        .map_err(|error| BrandSnapshotProjectionError::Serialization(error.to_string()))
}

/// Serializes a typed brand snapshot as canonical, human-reviewable JSON.
///
/// # Errors
///
/// Returns the serialization error if the supplied typed contract cannot be
/// represented as JSON.
pub fn serialize_brand_snapshot_json(
    snapshot: &BrandSnapshotContract,
) -> Result<String, serde_json::Error> {
    let mut result = serde_json::to_string_pretty(snapshot)?;
    result.push('\n');
    Ok(result)
}

/// Parses only the canonical JSON projection of a valid brand snapshot.
///
/// This rejects non-JSON input, invalid typed/schema/semantic contracts, and
/// JSON whose bytes differ from the canonical pretty projection. It deliberately
/// reuses the authored-contract validation path rather than creating a second
/// validation vocabulary for the derived form.
///
/// # Errors
///
/// Returns a concise parse, validation, or canonicality error.
pub fn parse_canonical_brand_snapshot_json(source: &str) -> Result<BrandSnapshotContract, String> {
    serde_json::from_str::<Value>(source)
        .map_err(|error| format!("brand snapshot JSON could not be parsed: {error}"))?;
    let validation = validate_brand_snapshot_yaml(source);
    if !validation.is_valid() {
        let messages = validation
            .report
            .diagnostics()
            .iter()
            .map(|item| format!("{}: {}", item.code, item.message))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("brand snapshot JSON is invalid: {messages}"));
    }
    let Some(snapshot) = validation.snapshot else {
        return Err("brand snapshot JSON validation did not produce a typed contract".to_owned());
    };
    let canonical = serialize_brand_snapshot_json(&snapshot)
        .map_err(|error| format!("brand snapshot JSON could not be serialized: {error}"))?;
    if source != canonical {
        return Err("brand snapshot JSON is valid but is not the canonical projection".to_owned());
    }
    Ok(snapshot)
}

/// Parses and validates an authored v1 brand snapshot from YAML.
///
/// This deliberately validates only the standalone record: it neither reads referenced assets
/// nor recomputes provenance hashes, resolves source networks, or applies presentation mappings.
#[must_use]
pub fn validate_brand_snapshot_yaml(source: &str) -> BrandSnapshotValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(raw) => raw,
        Err(error) => {
            return invalid(
                "JACQUES-BRAND-001",
                format!("Brand snapshot YAML could not be parsed: {error}"),
                "/",
                source,
            );
        }
    };
    let Some(root) = raw.as_object() else {
        return invalid(
            "JACQUES-BRAND-002",
            "The brand snapshot root must be a mapping.".to_owned(),
            "/",
            source,
        );
    };

    let mut diagnostics = Vec::new();
    validate_root(root, &mut diagnostics);
    validate_known_nested_keys(root, &mut diagnostics);
    let schema_violations = schema_violations(&raw);
    let snapshot = match serde_json::from_value::<BrandSnapshotContract>(raw) {
        Ok(snapshot) => {
            validate_semantics(&snapshot, &mut diagnostics);
            Some(snapshot)
        }
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-002",
                format!("Brand snapshot fields do not match the v1 contract: {error}"),
                "/",
            ));
            None
        }
    };
    for (pointer, message) in schema_violations {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-003",
            format!("Brand snapshot violates its v1 JSON Schema: {message}"),
            &pointer,
        ));
    }
    attach_locations(&mut diagnostics, source);
    BrandSnapshotValidation {
        snapshot,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_root(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    const REQUIRED: &[&str] = &[
        "schemaVersion",
        "kind",
        "id",
        "version",
        "provenance",
        "colors",
        "typography",
        "assets",
        "character",
        "voiceTone",
        "semanticRoles",
    ];
    for key in REQUIRED {
        if !root.contains_key(*key) {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-004",
                format!("Brand snapshot requires a '{key}' field."),
                &format!("/{key}"),
            ));
        }
    }
    keys(
        root,
        &[
            "schemaVersion",
            "kind",
            "id",
            "version",
            "provenance",
            "colors",
            "typography",
            "assets",
            "character",
            "voiceTone",
            "semanticRoles",
            "x-jacques",
            "x-vendor",
        ],
        "/",
        diagnostics,
    );
}

fn validate_known_nested_keys(root: &Map<String, Value>, diagnostics: &mut Vec<Diagnostic>) {
    object(
        root,
        "provenance",
        &["sourceId", "sourceKind", "sourceRevision", "contentHash"],
        diagnostics,
    );
    list(
        root,
        "colors",
        &["id", "value", "name", "description"],
        diagnostics,
    );
    object(root, "typography", &["families", "guidance"], diagnostics);
    nested_list(
        root,
        "typography",
        "families",
        &["id", "family", "role"],
        diagnostics,
    );
    nested_list(
        root,
        "typography",
        "guidance",
        &["id", "guidance"],
        diagnostics,
    );
    list(
        root,
        "assets",
        &["id", "kind", "path", "description"],
        diagnostics,
    );
    object(
        root,
        "character",
        &["icon", "motion", "illustration", "photography"],
        diagnostics,
    );
    for name in ["icon", "motion", "illustration", "photography"] {
        nested_list(root, "character", name, &["id", "guidance"], diagnostics);
    }
    object(root, "voiceTone", &["voice", "tone"], diagnostics);
    for name in ["voice", "tone"] {
        nested_list(root, "voiceTone", name, &["id", "guidance"], diagnostics);
    }
    list(
        root,
        "semanticRoles",
        &["id", "description", "appliesTo"],
        diagnostics,
    );
    extensions(root, "x-jacques", diagnostics);
    extensions(root, "x-vendor", diagnostics);
}

fn object(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(value) = root.get(name).and_then(Value::as_object) {
        keys(value, allowed, &format!("/{name}"), diagnostics);
    }
}

fn list(
    root: &Map<String, Value>,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(values) = root.get(name).and_then(Value::as_array) {
        for (index, value) in values.iter().enumerate() {
            if let Some(value) = value.as_object() {
                keys(value, allowed, &format!("/{name}/{index}"), diagnostics);
            }
        }
    }
}

fn nested_list(
    root: &Map<String, Value>,
    parent: &str,
    name: &str,
    allowed: &[&str],
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(values) = root
        .get(parent)
        .and_then(Value::as_object)
        .and_then(|value| value.get(name))
        .and_then(Value::as_array)
    {
        for (index, value) in values.iter().enumerate() {
            if let Some(value) = value.as_object() {
                keys(
                    value,
                    allowed,
                    &format!("/{parent}/{name}/{index}"),
                    diagnostics,
                );
            }
        }
    }
}

fn extensions(root: &Map<String, Value>, name: &str, diagnostics: &mut Vec<Diagnostic>) {
    if let Some(values) = root.get(name).and_then(Value::as_object) {
        for (key, value) in values {
            if let Some(value) = value.as_object() {
                keys(
                    value,
                    &["note", "references", "tags"],
                    &format!("/{name}/{key}"),
                    diagnostics,
                );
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
        if !allowed.contains(&key.as_str()) {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-005",
                format!("Unknown brand snapshot key '{key}'."),
                &format!("{pointer}/{key}"),
            ));
        }
    }
}

#[allow(clippy::too_many_lines)]
fn validate_semantics(snapshot: &BrandSnapshotContract, diagnostics: &mut Vec<Diagnostic>) {
    if snapshot.schema_version != BRAND_SNAPSHOT_SCHEMA_VERSION {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-006",
            format!("schemaVersion must be '{BRAND_SNAPSHOT_SCHEMA_VERSION}'."),
            "/schemaVersion",
        ));
    }
    if snapshot.kind != BRAND_SNAPSHOT_KIND {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-006",
            format!("kind must be '{BRAND_SNAPSHOT_KIND}'."),
            "/kind",
        ));
    }
    identifier(&snapshot.id, "snapshot", "/id", diagnostics);
    nonblank(
        &snapshot.provenance.source_id,
        "provenance sourceId",
        "/provenance/sourceId",
        diagnostics,
    );
    if let Some(revision) = &snapshot.provenance.source_revision {
        nonblank(
            revision,
            "provenance sourceRevision",
            "/provenance/sourceRevision",
            diagnostics,
        );
    }
    if !is_sha256(&snapshot.provenance.content_hash) {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-006",
            "provenance contentHash must be an unprefixed lowercase SHA-256 digest.".to_owned(),
            "/provenance/contentHash",
        ));
    }

    unique(
        snapshot.colors.iter().map(|value| value.id.as_str()),
        "color",
        "/colors",
        diagnostics,
    );
    for (index, color) in snapshot.colors.iter().enumerate() {
        identifier(
            &color.id,
            "color",
            &format!("/colors/{index}/id"),
            diagnostics,
        );
        nonblank(
            &color.value,
            "color value",
            &format!("/colors/{index}/value"),
            diagnostics,
        );
        optional_nonblank(
            color.name.as_deref(),
            "color name",
            &format!("/colors/{index}/name"),
            diagnostics,
        );
        optional_nonblank(
            color.description.as_deref(),
            "color description",
            &format!("/colors/{index}/description"),
            diagnostics,
        );
    }
    unique(
        snapshot
            .typography
            .families
            .iter()
            .map(|value| value.id.as_str()),
        "typeface",
        "/typography/families",
        diagnostics,
    );
    for (index, typeface) in snapshot.typography.families.iter().enumerate() {
        identifier(
            &typeface.id,
            "typeface",
            &format!("/typography/families/{index}/id"),
            diagnostics,
        );
        nonblank(
            &typeface.family,
            "typeface family",
            &format!("/typography/families/{index}/family"),
            diagnostics,
        );
        optional_nonblank(
            typeface.role.as_deref(),
            "typeface role",
            &format!("/typography/families/{index}/role"),
            diagnostics,
        );
    }
    unique(
        snapshot.assets.iter().map(|value| value.id.as_str()),
        "asset",
        "/assets",
        diagnostics,
    );
    let mut asset_kind_paths = BTreeSet::new();
    for (index, asset) in snapshot.assets.iter().enumerate() {
        identifier(
            &asset.id,
            "asset",
            &format!("/assets/{index}/id"),
            diagnostics,
        );
        if let Some(path) = &asset.path {
            if !is_safe_relative_path(path) {
                diagnostics.push(diagnostic(
                    "JACQUES-BRAND-007",
                    format!("Asset '{}' has an unsafe relative path '{path}'.", asset.id),
                    &format!("/assets/{index}/path"),
                ));
            }
            if !asset_kind_paths.insert((asset.kind, path.as_str())) {
                diagnostics.push(diagnostic(
                    "JACQUES-BRAND-008",
                    format!("Duplicate asset kind/path pair '{:?}:{path}'.", asset.kind),
                    &format!("/assets/{index}/path"),
                ));
            }
        }
        optional_nonblank(
            asset.description.as_deref(),
            "asset description",
            &format!("/assets/{index}/description"),
            diagnostics,
        );
    }

    let guidance = [
        (
            "/typography/guidance",
            snapshot.typography.guidance.as_slice(),
        ),
        ("/character/icon", snapshot.character.icon.as_slice()),
        ("/character/motion", snapshot.character.motion.as_slice()),
        (
            "/character/illustration",
            snapshot.character.illustration.as_slice(),
        ),
        (
            "/character/photography",
            snapshot.character.photography.as_slice(),
        ),
        ("/voiceTone/voice", snapshot.voice_tone.voice.as_slice()),
        ("/voiceTone/tone", snapshot.voice_tone.tone.as_slice()),
    ];
    let mut guidance_ids = BTreeSet::new();
    for (pointer, entries) in guidance {
        validate_guidance(entries, pointer, &mut guidance_ids, diagnostics);
    }

    unique(
        snapshot
            .semantic_roles
            .iter()
            .map(|value| value.id.as_str()),
        "semantic role",
        "/semanticRoles",
        diagnostics,
    );
    for (index, role) in snapshot.semantic_roles.iter().enumerate() {
        identifier(
            &role.id,
            "semantic role",
            &format!("/semanticRoles/{index}/id"),
            diagnostics,
        );
        nonblank(
            &role.description,
            "semantic role description",
            &format!("/semanticRoles/{index}/description"),
            diagnostics,
        );
        if role.applies_to.is_empty() {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-006",
                "semantic role appliesTo must not be empty.".to_owned(),
                &format!("/semanticRoles/{index}/appliesTo"),
            ));
        }
        let mut media = BTreeSet::new();
        for medium in &role.applies_to {
            if !media.insert(*medium) {
                diagnostics.push(diagnostic(
                    "JACQUES-BRAND-008",
                    format!("Semantic role '{}' repeats an appliesTo medium.", role.id),
                    &format!("/semanticRoles/{index}/appliesTo"),
                ));
            }
        }
    }
    validate_extensions(&snapshot.jacques_extensions, "/x-jacques", diagnostics);
    validate_extensions(&snapshot.vendor_extensions, "/x-vendor", diagnostics);
}

fn validate_guidance(
    entries: &[BrandGuidance],
    pointer: &str,
    ids: &mut BTreeSet<String>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (index, entry) in entries.iter().enumerate() {
        let item = format!("{pointer}/{index}");
        identifier(&entry.id, "guidance", &format!("{item}/id"), diagnostics);
        if !ids.insert(entry.id.clone()) {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-008",
                format!("Duplicate guidance '{}'.", entry.id),
                &format!("{item}/id"),
            ));
        }
        nonblank(
            &entry.guidance,
            "guidance",
            &format!("{item}/guidance"),
            diagnostics,
        );
    }
}

fn validate_extensions(
    extensions: &std::collections::BTreeMap<String, ExtensionMetadata>,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for (key, metadata) in extensions {
        nonblank(
            &metadata.note,
            "extension note",
            &format!("{pointer}/{key}/note"),
            diagnostics,
        );
        for (index, reference) in metadata.references.iter().enumerate() {
            nonblank(
                reference,
                "extension reference",
                &format!("{pointer}/{key}/references/{index}"),
                diagnostics,
            );
        }
        for (index, tag) in metadata.tags.iter().enumerate() {
            identifier(
                tag,
                "extension tag",
                &format!("{pointer}/{key}/tags/{index}"),
                diagnostics,
            );
        }
    }
}

fn unique<I, S>(values: I, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>)
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut seen = BTreeSet::new();
    for value in values {
        let value = value.as_ref();
        if !seen.insert(value.to_owned()) {
            diagnostics.push(diagnostic(
                "JACQUES-BRAND-008",
                format!("Duplicate {label} '{value}'."),
                pointer,
            ));
        }
    }
}

fn identifier(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if !is_identifier(value) {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-006",
            format!("Invalid {label} identifier '{value}'."),
            pointer,
        ));
    }
}
fn nonblank(value: &str, label: &str, pointer: &str, diagnostics: &mut Vec<Diagnostic>) {
    if value.trim().is_empty() {
        diagnostics.push(diagnostic(
            "JACQUES-BRAND-006",
            format!("{label} must not be blank."),
            pointer,
        ));
    }
}
fn optional_nonblank(
    value: Option<&str>,
    label: &str,
    pointer: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(value) = value {
        nonblank(value, label, pointer, diagnostics);
    }
}
fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}
fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
fn is_safe_relative_path(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1000
        && !value.starts_with('/')
        && !value.contains("//")
        && value
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-' | b'/'))
        && value
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
}

fn schema_violations(raw: &Value) -> Vec<(String, String)> {
    let schema: Value = serde_json::from_str(BRAND_SNAPSHOT_SCHEMA)
        .expect("checked-in brand snapshot schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in brand snapshot schema must compile");
    let mut values = validator
        .iter_errors(raw)
        .map(|error| {
            let pointer = error.instance_path().to_string();
            (
                if pointer.is_empty() {
                    "/".to_owned()
                } else {
                    pointer
                },
                error.to_string(),
            )
        })
        .collect::<Vec<_>>();
    values.sort_unstable();
    values
}
fn invalid(code: &str, message: String, pointer: &str, source: &str) -> BrandSnapshotValidation {
    let mut item = diagnostic(code, message, pointer);
    item.location = location_for(source, pointer);
    BrandSnapshotValidation {
        snapshot: None,
        report: ValidationReport::new(vec![item]),
    }
}
fn diagnostic(code: &str, message: String, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(pointer, "Brand snapshots retain intrinsic, source-provided brand information in a closed portable record.", "Correct the value at this JSON pointer and validate the brand snapshot again.")
}
fn attach_locations(diagnostics: &mut [Diagnostic], source: &str) {
    for item in diagnostics {
        if let Some(pointer) = item.pointer.as_deref() {
            item.location = location_for(source, pointer);
        }
    }
}
fn location_for(source: &str, pointer: &str) -> Option<SourceLocation> {
    let key = pointer
        .rsplit('/')
        .next()?
        .replace("~1", "/")
        .replace("~0", "~");
    if key.is_empty() {
        return source
            .lines()
            .position(|line| !line.trim().is_empty())
            .map(|line| SourceLocation::new(line + 1, 1));
    }
    source.lines().enumerate().find_map(|(index, line)| {
        let trimmed = line.trim_start().trim_start_matches("- ");
        (trimmed.starts_with(&format!("{key}:")) || trimmed.starts_with(&format!("{key}: ")))
            .then(|| SourceLocation::new(index + 1, line.len() - line.trim_start().len() + 1))
    })
}
