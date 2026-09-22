//! Read-only exchange of a pinned, supported subset of `DESIGN.md`.
//!
//! This is deliberately not a full implementation of any third-party DESIGN.md
//! specification. It preserves foreign data for the extended profile and emits
//! only the currently pinned compatible frontmatter keys for the strict profile.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
pub use jacques_yaml_safety::has_unsafe_yaml_constructs;
use serde::Serialize;
use serde_json::Value;

use crate::content_digest;

const STRICT_STITCH_KEYS: &[&str] = &[
    "version",
    "name",
    "description",
    "omitted",
    "colors",
    "typography",
    "rounded",
    "spacing",
    "components",
];

const STRICT_STITCH_TOKEN_GROUPS: &[&str] =
    &["colors", "typography", "rounded", "spacing", "components"];

/// The precise fidelity category of a nonmutating exchange result.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExchangeClassification {
    /// The exchange retained every source byte and semantic value in scope.
    Lossless,
    /// The exchange deliberately removed one or more reported values.
    Lossy,
    /// The source needs a human reconciliation before this exchange can run.
    Manual,
    /// The requested exchange is outside the implemented supported subset.
    Unavailable,
}

/// A value deliberately omitted by an exchange profile.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignContractLoss {
    /// Canonical pointer to the omitted frontmatter key.
    pub pointer: String,
    /// Stable, human-readable reason for the omission.
    pub reason: String,
}

/// The result of inspecting a DESIGN.md contract without filesystem access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignContractValidation {
    /// Whether the document has a complete leading YAML frontmatter block.
    pub has_frontmatter: bool,
    /// Whether the top-level frontmatter mapping contains the JACQUES extension.
    pub has_jacques_extension: bool,
    /// Deterministically ordered parsing and subset-validation diagnostics.
    pub report: ValidationReport,
}

impl DesignContractValidation {
    /// Returns true when the leading frontmatter is valid, if present.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.report.is_valid()
    }
}

/// The result of a pure DESIGN.md exchange operation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DesignContractExport {
    /// Exported bytes when the selected profile can be represented safely.
    pub source: Option<String>,
    /// Fidelity classification for the operation.
    pub classification: ExchangeClassification,
    /// Every omitted key for a lossy profile export, in deterministic order.
    pub losses: Vec<DesignContractLoss>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

/// The bounded control metadata read from one raw layered `DESIGN.md` file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayeredDesignControls {
    /// Whether the document contains exactly one top-level `x-jacques` block.
    pub has_x_jacques: bool,
    /// Declared repository-relative parent path, if any.
    pub extends: Option<String>,
    /// Declared surface identity, if any.
    pub surface: Option<String>,
}

/// Read-only controls inspection used to resolve an explicitly declared layer chain.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayeredDesignInspection {
    /// Parsed control metadata only when the bounded control subset is valid.
    pub controls: Option<LayeredDesignControls>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

/// Pure byte-preserving composition outcome for already-resolved base-to-leaf layers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LayeredDesignFlatten {
    /// Exact flattened bytes, only when all raw blocks compose safely.
    pub source: Option<String>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl LayeredDesignFlatten {
    /// True only when raw composition is lossless and available.
    #[must_use]
    pub fn is_lossless(&self) -> bool {
        self.source.is_some() && self.report.is_valid()
    }
}

/// Inspects only the bounded layer-control subset without changing source bytes.
#[must_use]
pub fn inspect_layered_design_controls(source: &str) -> LayeredDesignInspection {
    match raw_layer(source) {
        Ok(layer) => LayeredDesignInspection {
            controls: Some(layer.controls),
            report: ValidationReport::new(Vec::new()),
        },
        Err(diagnostic) => LayeredDesignInspection {
            controls: None,
            report: ValidationReport::new(vec![*diagnostic]),
        },
    }
}

/// Losslessly composes already-resolved raw documents in base-to-leaf order.
///
/// Parent `x-jacques` control blocks remain resolution metadata and are omitted;
/// the leaf control block is retained verbatim. All ordinary top-level blocks
/// must be disjoint or byte-identical.
///
/// # Panics
///
/// Panics only if the internal nonempty-layer invariant is violated after the
/// empty input check.
#[must_use]
pub fn flatten_layered_design_sources(sources: &[String]) -> LayeredDesignFlatten {
    if sources.is_empty() {
        return layered_unavailable(
            "JACQUES-DESIGN-FLATTEN-001",
            "A layered DESIGN.md flatten requires at least one resolved layer.",
            "/layers",
        );
    }
    let mut layers = Vec::with_capacity(sources.len());
    for source in sources {
        match raw_layer(source) {
            Ok(layer) => layers.push(layer),
            Err(diagnostic) => {
                return LayeredDesignFlatten {
                    source: None,
                    report: ValidationReport::new(vec![*diagnostic]),
                };
            }
        }
    }
    let leaf = layers.last().expect("nonempty layers has a leaf");
    if layers.iter().any(|layer| layer.body != leaf.body) {
        return layered_unavailable(
            "JACQUES-DESIGN-FLATTEN-002",
            "Every resolved layer must retain exactly the leaf Markdown body.",
            "/body",
        );
    }

    let mut retained = BTreeMap::<String, String>::new();
    let mut output_blocks = Vec::new();
    for (index, layer) in layers.iter().enumerate() {
        let is_leaf = index + 1 == layers.len();
        for block in &layer.blocks {
            if block.key == "x-jacques" && !is_leaf {
                if !parent_x_jacques_block_is_omittable(block) {
                    return layered_unavailable(
                        "JACQUES-DESIGN-FLATTEN-009",
                        "A parent x-jacques block contains raw content that cannot be omitted losslessly.",
                        "/frontmatter/x-jacques",
                    );
                }
                continue;
            }
            if let Some(existing) = retained.get(&block.key) {
                if existing != &block.source {
                    return layered_unavailable(
                        "JACQUES-DESIGN-FLATTEN-003",
                        "A top-level raw frontmatter block differs across resolved layers.",
                        "/frontmatter",
                    );
                }
                continue;
            }
            retained.insert(block.key.clone(), block.source.clone());
            output_blocks.push(block.source.as_str());
        }
    }

    let Some(frontmatter) = &leaf.frontmatter else {
        return layered_unavailable(
            "JACQUES-DESIGN-FLATTEN-004",
            "The selected leaf requires a raw YAML frontmatter block.",
            "/frontmatter",
        );
    };
    let mut source = String::new();
    source.push_str(&leaf.source[..frontmatter.yaml_start]);
    for block in output_blocks {
        source.push_str(block);
    }
    source.push_str(&leaf.source[frontmatter.yaml_end..]);
    LayeredDesignFlatten {
        source: Some(source),
        report: ValidationReport::new(Vec::new()),
    }
}

fn parent_x_jacques_block_is_omittable(block: &RawFrontmatterBlock) -> bool {
    let lines = source_lines(&block.source);
    let [header, extends] = lines.as_slice() else {
        return false;
    };
    if header.without_ending() != "x-jacques:" {
        return false;
    }

    // The parent control block is intentionally omitted from the exact output.
    // Accept only a raw spelling whose value is already a plain, untrimmed
    // scalar. In particular, do not use Unicode-aware `trim`: it would erase
    // bytes such as NEL, LS, PS, NBSP, or ordinary trailing spaces/tabs.
    let raw = extends.without_ending();
    let Some(value) = raw.strip_prefix("  extends: ") else {
        return false;
    };
    !value.is_empty()
        && !value.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || matches!(character, '#' | '\'' | '"')
        })
}

/// Inspects a DESIGN.md document's leading YAML frontmatter.
///
/// Unknown keys are retained as foreign data. The only JACQUES-specific constraint in
/// this slice is that a top-level `x-jacques` extension must be a YAML mapping.
#[must_use]
pub fn validate_design_contract(source: &str) -> DesignContractValidation {
    let parsed = parse_frontmatter(source);
    let has_frontmatter = parsed.as_ref().ok().and_then(Option::as_ref).is_some();
    let mut diagnostics = Vec::new();
    let mut has_jacques_extension = false;

    match parsed {
        Ok(Some(frontmatter)) => {
            let Some(root) = frontmatter.root.as_object() else {
                diagnostics.push(diagnostic(
                    "JACQUES-DESIGN-CONTRACT-002",
                    "DESIGN.md frontmatter must have a YAML mapping at its root.",
                    "/frontmatter",
                    1,
                ));
                return DesignContractValidation {
                    has_frontmatter,
                    has_jacques_extension,
                    report: ValidationReport::new(diagnostics),
                };
            };
            if let Some(extension) = root.get("x-jacques") {
                has_jacques_extension = true;
                if !extension.is_object() {
                    diagnostics.push(diagnostic(
                        "JACQUES-DESIGN-CONTRACT-003",
                        "Top-level 'x-jacques' frontmatter must be a YAML mapping.",
                        "/frontmatter/x-jacques",
                        frontmatter.line_for_key("x-jacques").unwrap_or(1),
                    ));
                }
            }
        }
        Ok(None) => {}
        Err(error) => diagnostics.push(error.into_diagnostic()),
    }

    DesignContractValidation {
        has_frontmatter,
        has_jacques_extension,
        report: ValidationReport::new(diagnostics),
    }
}

/// Hashes only the exact leading YAML frontmatter block of a valid `DESIGN.md`.
///
/// The digest includes the opening and closing fence lines and preserves their
/// original line endings. It deliberately excludes the Markdown body, so
/// narrative-only changes do not create a design-frontmatter drift result.
/// `Ok(None)` means the source has no leading frontmatter; callers that need a
/// four-way drift receipt must treat that as unavailable rather than clean.
///
/// # Errors
///
/// Returns the existing deterministic DESIGN.md validation diagnostics when
/// the leading frontmatter is malformed or does not satisfy its contract.
#[allow(clippy::result_large_err)]
pub fn design_frontmatter_digest(source: &str) -> Result<Option<String>, ValidationReport> {
    let validation = validate_design_contract(source);
    if !validation.is_valid() {
        return Err(validation.report);
    }
    match parse_frontmatter(source) {
        Ok(Some(frontmatter)) => Ok(Some(content_digest(
            &frontmatter.source.as_bytes()[..frontmatter.block_end],
        ))),
        Ok(None) => Ok(None),
        Err(error) => Err(ValidationReport::new(vec![error.into_diagnostic()])),
    }
}

/// Exports the extended JACQUES profile without changing valid source bytes.
#[must_use]
pub fn export_extended_jacques(source: &str) -> DesignContractExport {
    let validation = validate_design_contract(source);
    if validation.is_valid() {
        DesignContractExport {
            source: Some(source.to_owned()),
            classification: ExchangeClassification::Lossless,
            losses: Vec::new(),
            report: validation.report,
        }
    } else {
        DesignContractExport {
            source: None,
            classification: ExchangeClassification::Unavailable,
            losses: Vec::new(),
            report: validation.report,
        }
    }
}

/// Exports the pinned strict Stitch-compatible subset without filesystem access.
///
/// This profile preserves byte-for-byte only the recognized compatible keys and
/// Markdown body. It refuses source constructs whose top-level YAML blocks cannot
/// be identified without changing unrelated data.
#[must_use]
#[allow(clippy::too_many_lines)] // Strict export keeps its validation and byte-preserving removal decisions together.
pub fn export_strict_stitch(source: &str) -> DesignContractExport {
    let validation = validate_design_contract(source);
    if !validation.is_valid() {
        return DesignContractExport {
            source: None,
            classification: ExchangeClassification::Unavailable,
            losses: Vec::new(),
            report: validation.report,
        };
    }

    let Ok(frontmatter) = parse_frontmatter(source) else {
        unreachable!("a valid DESIGN.md contract must have parseable frontmatter state")
    };
    let Some(frontmatter) = frontmatter else {
        let mut strict_diagnostics = validation.report.diagnostics().to_vec();
        validate_strict_sections(source, &mut strict_diagnostics);
        let strict_report = ValidationReport::new(strict_diagnostics);
        return if strict_report.is_valid() {
            DesignContractExport {
                source: Some(source.to_owned()),
                classification: ExchangeClassification::Lossless,
                losses: Vec::new(),
                report: strict_report,
            }
        } else {
            DesignContractExport {
                source: None,
                classification: ExchangeClassification::Unavailable,
                losses: Vec::new(),
                report: strict_report,
            }
        };
    };

    let Some(root) = frontmatter.root.as_object() else {
        return unavailable(
            "JACQUES-DESIGN-CONTRACT-002",
            "DESIGN.md frontmatter must have a YAML mapping at its root.",
            "/frontmatter",
            1,
        );
    };
    let mut strict_diagnostics = validation.report.diagnostics().to_vec();
    if !frontmatter.closed_with_standard_fence {
        strict_diagnostics.push(diagnostic(
            "JACQUES-DESIGN-CONTRACT-007",
            "Strict Stitch export requires an exact closing '---' frontmatter fence; legacy '...' is extended-profile only.",
            "/frontmatter",
            frontmatter.closing_line,
        ));
    }
    validate_strict_stitch_fields(source, root, &frontmatter, &mut strict_diagnostics);
    let strict_report = ValidationReport::new(strict_diagnostics);
    if !strict_report.is_valid() {
        return DesignContractExport {
            source: None,
            classification: ExchangeClassification::Unavailable,
            losses: Vec::new(),
            report: strict_report,
        };
    }
    let retained: BTreeSet<&str> = STRICT_STITCH_KEYS.iter().copied().collect();
    let unsupported: BTreeSet<String> = root
        .keys()
        .filter(|key| !retained.contains(key.as_str()))
        .cloned()
        .collect();
    if unsupported.is_empty() {
        return DesignContractExport {
            source: Some(source.to_owned()),
            classification: ExchangeClassification::Lossless,
            losses: Vec::new(),
            report: strict_report,
        };
    }

    let blocks = match frontmatter.safe_top_level_blocks() {
        Ok(blocks) => blocks,
        Err(error) => {
            return unavailable("JACQUES-DESIGN-CONTRACT-004", &error, "/frontmatter", 1);
        }
    };
    let selected: Vec<FrontmatterBlock> = blocks
        .into_iter()
        .filter(|block| unsupported.contains(&block.key))
        .collect();
    let selected_keys: BTreeSet<&str> = selected.iter().map(|block| block.key.as_str()).collect();
    if selected_keys.len() != unsupported.len()
        || !unsupported
            .iter()
            .all(|key| selected_keys.contains(key.as_str()))
    {
        return unavailable(
            "JACQUES-DESIGN-CONTRACT-004",
            "Strict export could not identify every unsupported top-level YAML block safely.",
            "/frontmatter",
            1,
        );
    }

    let mut output = source.to_owned();
    for block in selected.iter().rev() {
        output.replace_range(block.start..block.end, "");
    }
    let losses = unsupported
        .iter()
        .map(|key| DesignContractLoss {
            pointer: format!("/frontmatter/{}", json_pointer_token(key)),
            reason: "The pinned strict Stitch-compatible subset does not define this key."
                .to_owned(),
        })
        .collect();
    DesignContractExport {
        source: Some(output),
        classification: ExchangeClassification::Lossy,
        losses,
        report: strict_report,
    }
}

/// Validates the pinned public frontmatter field types used by strict export.
///
/// Extended JACQUES remains an opaque-preservation profile; this intentionally does
/// not make it a full Google DESIGN.md validator. Strict export fails closed so
/// it never labels malformed standard data as compatible.
fn validate_strict_stitch_fields(
    source: &str,
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !root.contains_key("name") {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            "name",
            "Strict Stitch frontmatter requires a string 'name' field.",
        );
    }
    string_field(root, frontmatter, "version", diagnostics);
    string_field(root, frontmatter, "name", diagnostics);
    string_field(root, frontmatter, "description", diagnostics);
    omitted_field(root, frontmatter, diagnostics);
    color_map(root, frontmatter, diagnostics);
    typography_map(root, frontmatter, diagnostics);
    dimension_map(root, frontmatter, "rounded", false, diagnostics);
    dimension_map(root, frontmatter, "spacing", true, diagnostics);
    components_map(root, frontmatter, diagnostics);
    validate_strict_sections(source, diagnostics);
}

fn string_field(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    key: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if let Some(value) = root.get(key) {
        if !value.is_string() {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                key,
                format!("Strict Stitch field '{key}' must be a string."),
            );
        }
    }
}

fn omitted_field(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(value) = root.get("omitted") else {
        return;
    };
    let Some(entries) = value.as_array() else {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            "omitted",
            "Strict Stitch field 'omitted' must be an array of section names or section objects.",
        );
        return;
    };
    for (index, entry) in entries.iter().enumerate() {
        if entry.is_string() {
            continue;
        }
        let Some(object) = entry.as_object() else {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                "omitted",
                format!("Strict Stitch field 'omitted[{index}]' must be a string or object."),
            );
            continue;
        };
        if !object.get("section").is_some_and(Value::is_string)
            || object.get("reason").is_some_and(|item| !item.is_string())
            || object.keys().any(|key| key != "section" && key != "reason")
        {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                "omitted",
                format!(
                    "Strict Stitch omitted entry {index} must have string 'section' and optional string 'reason' only."
                ),
            );
        }
    }
}

fn color_map(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(value) = root.get("colors") else {
        return;
    };
    let Some(colors) = value.as_object() else {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            "colors",
            "Strict Stitch field 'colors' must be a mapping of token names to CSS color strings.",
        );
        return;
    };
    for (token, color) in colors {
        if !color.as_str().is_some_and(is_safe_color_literal) {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                "colors",
                format!(
                    "Strict Stitch color token '{token}' must be 'transparent' or a 3, 4, 6, or 8 digit hex literal."
                ),
            );
        }
    }
}

fn typography_map(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(value) = root.get("typography") else {
        return;
    };
    let Some(tokens) = value.as_object() else {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            "typography",
            "Strict Stitch field 'typography' must be a mapping of typography token objects.",
        );
        return;
    };
    for (token, typography) in tokens {
        let Some(properties) = typography.as_object() else {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                "typography",
                format!("Strict Stitch typography token '{token}' must be an object."),
            );
            continue;
        };
        for (property, property_value) in properties {
            let valid = match property.as_str() {
                "fontFamily" | "fontFeature" | "fontVariation" => property_value.is_string(),
                "fontSize" => property_value
                    .as_str()
                    .is_some_and(is_nonnegative_dimension),
                "letterSpacing" => property_value.as_str().is_some_and(is_signed_dimension),
                "fontWeight" => is_font_weight(property_value),
                "lineHeight" => {
                    is_nonnegative_number(property_value)
                        || property_value
                            .as_str()
                            .is_some_and(is_nonnegative_dimension)
                }
                _ => false,
            };
            if !valid {
                strict_diagnostic(
                    diagnostics,
                    frontmatter,
                    "typography",
                    format!(
                        "Strict Stitch typography token '{token}.{property}' has an unsupported type or property."
                    ),
                );
            }
        }
    }
}

fn dimension_map(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    key: &str,
    allow_number: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(value) = root.get(key) else {
        return;
    };
    let Some(tokens) = value.as_object() else {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            key,
            format!("Strict Stitch field '{key}' must be a mapping of dimensions."),
        );
        return;
    };
    for (token, value) in tokens {
        if !(value.as_str().is_some_and(is_nonnegative_dimension)
            || (allow_number && is_nonnegative_number(value)))
        {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                key,
                format!(
                    "Strict Stitch {key} token '{token}' must be a px, em, or rem dimension{}.",
                    if allow_number { " or number" } else { "" }
                ),
            );
        }
    }
}

fn components_map(
    root: &serde_json::Map<String, Value>,
    frontmatter: &Frontmatter,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(value) = root.get("components") else {
        return;
    };
    let Some(components) = value.as_object() else {
        strict_diagnostic(
            diagnostics,
            frontmatter,
            "components",
            "Strict Stitch field 'components' must be a mapping of component token maps.",
        );
        return;
    };
    for (component, properties) in components {
        let Some(properties) = properties.as_object() else {
            strict_diagnostic(
                diagnostics,
                frontmatter,
                "components",
                format!("Strict Stitch component '{component}' must be a mapping."),
            );
            continue;
        };
        for (property, value) in properties {
            if !value.is_string()
                || !valid_component_value(value.as_str().expect("string checked"), root)
            {
                strict_diagnostic(
                    diagnostics,
                    frontmatter,
                    "components",
                    format!(
                        "Strict Stitch component value '{component}.{property}' must be a string or token reference."
                    ),
                );
            }
        }
    }
}

fn strict_diagnostic(
    diagnostics: &mut Vec<Diagnostic>,
    frontmatter: &Frontmatter,
    key: &str,
    message: impl AsRef<str>,
) {
    diagnostics.push(diagnostic(
        "JACQUES-DESIGN-CONTRACT-005",
        message.as_ref(),
        &format!("/frontmatter/{key}"),
        frontmatter.line_for_key(key).unwrap_or(1),
    ));
}

fn validate_strict_sections(source: &str, diagnostics: &mut Vec<Diagnostic>) {
    let mut previous = None;
    let mut seen = BTreeSet::new();
    for heading in super::inspect_design_markdown(source).headings {
        let Some((canonical, order)) = canonical_section(&heading.text) else {
            continue;
        };
        if heading.level != 2
            || !seen.insert(canonical)
            || previous.is_some_and(|before| order < before)
        {
            diagnostics.push(Diagnostic::new(
                "JACQUES-DESIGN-CONTRACT-006", Severity::Error,
                format!("Known DESIGN.md section '{canonical}' must be one nonduplicated H2 in canonical order."),
                Some(heading.location),
            ).with_context("/markdown/sections", "Strict export preserves unknown prose but requires known public sections to remain unambiguous.", "Use one H2 heading for each known section in canonical order."));
        }
        previous = Some(order);
    }
}

fn canonical_section(value: &str) -> Option<(&'static str, u8)> {
    match value.trim().to_ascii_lowercase().as_str() {
        "overview" | "brand & style" => Some(("Overview", 1)),
        "colors" => Some(("Colors", 2)),
        "typography" => Some(("Typography", 3)),
        "layout" | "layout & spacing" => Some(("Layout", 4)),
        "elevation & depth" | "elevation" => Some(("Elevation & Depth", 5)),
        "shapes" => Some(("Shapes", 6)),
        "components" => Some(("Components", 7)),
        "do's and don'ts" => Some(("Do's and Don'ts", 8)),
        _ => None,
    }
}

fn is_safe_color_literal(value: &str) -> bool {
    if value == "transparent" {
        return true;
    }
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_component_value(value: &str, root: &serde_json::Map<String, Value>) -> bool {
    if !(value.contains('{') || value.contains('}')) {
        return true;
    }
    let Some(path) = value
        .strip_prefix('{')
        .and_then(|item| item.strip_suffix('}'))
    else {
        return false;
    };
    if path.is_empty()
        || path.split('.').any(|part| {
            part.is_empty()
                || !part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
    {
        return false;
    }
    let Some(first_segment) = path.split('.').next() else {
        return false;
    };
    if !STRICT_STITCH_TOKEN_GROUPS.contains(&first_segment) {
        return false;
    }
    let mut current = Value::Object(root.clone());
    for part in path.split('.') {
        let Some(next) = current.as_object().and_then(|object| object.get(part)) else {
            return false;
        };
        current = next.clone();
    }
    true
}

fn is_font_weight(value: &Value) -> bool {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|item| item.parse::<f64>().ok()))
        .is_some_and(|number| number.is_finite() && (1.0..=1000.0).contains(&number))
}

fn is_nonnegative_number(value: &Value) -> bool {
    value
        .as_f64()
        .is_some_and(|number| number.is_finite() && number >= 0.0)
}

fn is_signed_dimension(value: &str) -> bool {
    let Some(number) = value
        .strip_suffix("px")
        .or_else(|| value.strip_suffix("rem"))
        .or_else(|| value.strip_suffix("em"))
    else {
        return false;
    };
    !number.is_empty()
        && number.parse::<f64>().is_ok_and(f64::is_finite)
        && number.chars().any(|character| character.is_ascii_digit())
}

fn is_nonnegative_dimension(value: &str) -> bool {
    is_signed_dimension(value)
        && value
            .strip_suffix("px")
            .or_else(|| value.strip_suffix("rem"))
            .or_else(|| value.strip_suffix("em"))
            .is_some_and(|number| number.parse::<f64>().is_ok_and(|number| number >= 0.0))
}

fn unavailable(code: &str, message: &str, pointer: &str, line: usize) -> DesignContractExport {
    DesignContractExport {
        source: None,
        classification: ExchangeClassification::Unavailable,
        losses: Vec::new(),
        report: ValidationReport::new(vec![diagnostic(code, message, pointer, line)]),
    }
}

#[derive(Clone, Debug)]
struct Frontmatter {
    root: Value,
    yaml_start: usize,
    yaml_end: usize,
    block_end: usize,
    closed_with_standard_fence: bool,
    closing_line: usize,
    key_lines: BTreeMap<String, usize>,
    source: String,
}

impl Frontmatter {
    fn line_for_key(&self, key: &str) -> Option<usize> {
        self.key_lines.get(key).copied()
    }

    fn safe_top_level_blocks(&self) -> Result<Vec<FrontmatterBlock>, String> {
        let root = self
            .root
            .as_object()
            .ok_or_else(|| "DESIGN.md frontmatter root is not a mapping.".to_owned())?;
        let mut headers = Vec::new();
        for (line_index, line) in lines_in_range(&self.source, self.yaml_start, self.yaml_end)
            .into_iter()
            .enumerate()
        {
            let content = line.without_ending();
            if content.is_empty() || content.starts_with('#') {
                continue;
            }
            if content.starts_with(' ') || content.starts_with('\t') {
                continue;
            }
            let key = parse_bare_top_level_key(content).ok_or_else(|| {
                "Strict export supports only unquoted, plainly keyed top-level YAML mappings."
                    .to_owned()
            })?;
            if !root.contains_key(key) {
                return Err("Strict export found a top-level YAML key that did not decode in the frontmatter mapping.".to_owned());
            }
            headers.push((key.to_owned(), line.start, line.end, line_index));
        }

        let parsed_keys: BTreeSet<&str> = root.keys().map(String::as_str).collect();
        let header_keys: BTreeSet<&str> =
            headers.iter().map(|(key, _, _, _)| key.as_str()).collect();
        if headers.len() != header_keys.len() || parsed_keys != header_keys {
            return Err("Strict export could not match each parsed frontmatter key to one safe top-level YAML header.".to_owned());
        }

        let lines = lines_in_range(&self.source, self.yaml_start, self.yaml_end);
        let mut blocks = Vec::new();
        for (index, (key, start, header_end, line_index)) in headers.iter().enumerate() {
            let next_header_start = headers
                .get(index + 1)
                .map_or(self.yaml_end, |(_, next_start, _, _)| *next_start);
            let mut end = *header_end;
            for line in lines.iter().skip(*line_index + 1) {
                if line.start >= next_header_start {
                    break;
                }
                let content = line.without_ending();
                if content.starts_with(' ') || content.starts_with('\t') {
                    end = line.end;
                }
            }
            blocks.push(FrontmatterBlock {
                key: key.clone(),
                start: *start,
                end,
            });
        }
        Ok(blocks)
    }
}

#[derive(Clone, Debug)]
struct FrontmatterBlock {
    key: String,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug)]
struct RawFrontmatterBlock {
    key: String,
    source: String,
}

#[derive(Clone, Debug)]
struct RawDesignLayer {
    source: String,
    frontmatter: Option<Frontmatter>,
    blocks: Vec<RawFrontmatterBlock>,
    body: String,
    controls: LayeredDesignControls,
}

fn raw_layer(source: &str) -> Result<RawDesignLayer, Box<Diagnostic>> {
    if raw_leading_frontmatter_has_unsafe_constructs(source) {
        return Err(Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-006",
            "Layered DESIGN.md contains raw YAML syntax that cannot be losslessly composed.",
            "/frontmatter",
        )));
    }
    let frontmatter =
        parse_frontmatter(source).map_err(|error| Box::new(error.into_diagnostic()))?;
    let Some(frontmatter) = frontmatter else {
        return Ok(RawDesignLayer {
            source: source.to_owned(),
            frontmatter: None,
            blocks: Vec::new(),
            body: source.to_owned(),
            controls: LayeredDesignControls {
                has_x_jacques: false,
                extends: None,
                surface: None,
            },
        });
    };
    let root = frontmatter.root.as_object().ok_or_else(|| {
        Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-005",
            "Layered DESIGN.md frontmatter must be a mapping.",
            "/frontmatter",
        ))
    })?;
    reject_unsupported_layer_features(root)?;
    let controls = layered_controls(root)?;
    let blocks = frontmatter.safe_top_level_blocks().map_err(|_| {
        Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-006",
            "Layered DESIGN.md requires plainly keyed, non-aliased raw top-level YAML blocks.",
            "/frontmatter",
        ))
    })?;
    if raw_frontmatter_has_unsafe_constructs(&frontmatter)
        || !frontmatter_is_fully_block_owned(&frontmatter, &blocks)
    {
        return Err(Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-006",
            "Layered DESIGN.md contains raw YAML syntax that cannot be losslessly composed.",
            "/frontmatter",
        )));
    }
    let blocks = blocks
        .into_iter()
        .map(|block| RawFrontmatterBlock {
            key: block.key,
            source: frontmatter.source[block.start..block.end].to_owned(),
        })
        .collect();
    let body = frontmatter.source[frontmatter.yaml_end..].to_owned();
    Ok(RawDesignLayer {
        source: source.to_owned(),
        frontmatter: Some(frontmatter),
        blocks,
        body,
        controls,
    })
}

fn reject_unsupported_layer_features(
    root: &serde_json::Map<String, Value>,
) -> Result<(), Box<Diagnostic>> {
    if let Some(pointer) =
        find_unsupported_layer_feature(&Value::Object(root.clone()), "/frontmatter")
    {
        let pointer = safe_layered_diagnostic_pointer(&pointer);
        return Err(Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-007",
            "Layered DESIGN.md modes, profiles, and mappings are not normed in this bounded flatten route.",
            pointer,
        )));
    }
    Ok(())
}

/// Keeps plain-text diagnostics safe when a hostile quoted YAML key decodes to
/// a terminal control, format, bidi, or arbitrarily long sequence. JSON Pointer
/// escaping does not make arbitrary decoded keys terminal-safe, so retain the
/// stable owned root instead of propagating input bytes into a human terminal
/// path.
fn safe_layered_diagnostic_pointer(pointer: &str) -> &str {
    const MAX_SAFE_POINTER_BYTES: usize = 256;
    let is_safe = pointer.len() <= MAX_SAFE_POINTER_BYTES
        && pointer.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'~' | b'_' | b'-' | b'.')
        });
    if is_safe { pointer } else { "/frontmatter" }
}

fn find_unsupported_layer_feature(value: &Value, pointer: &str) -> Option<String> {
    match value {
        Value::Object(object) => {
            let mut keys = object.keys().collect::<Vec<_>>();
            keys.sort_unstable();
            for key in keys {
                let child_pointer = format!("{pointer}/{}", json_pointer_token(key));
                if matches!(key.as_str(), "modes" | "profiles" | "mappings") {
                    return Some(child_pointer);
                }
                if let Some(found) = find_unsupported_layer_feature(&object[key], &child_pointer) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(values) => values.iter().enumerate().find_map(|(index, value)| {
            find_unsupported_layer_feature(value, &format!("{pointer}/{index}"))
        }),
        _ => None,
    }
}

fn layered_controls(
    root: &serde_json::Map<String, Value>,
) -> Result<LayeredDesignControls, Box<Diagnostic>> {
    let Some(value) = root.get("x-jacques") else {
        return Ok(LayeredDesignControls {
            has_x_jacques: false,
            extends: None,
            surface: None,
        });
    };
    let extension = value.as_object().ok_or_else(|| {
        Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-008",
            "Layered DESIGN.md x-jacques control data must be a mapping.",
            "/frontmatter/x-jacques",
        ))
    })?;
    if extension
        .keys()
        .any(|key| key != "extends" && key != "surface")
    {
        return Err(Box::new(layered_diagnostic(
            "JACQUES-DESIGN-FLATTEN-008",
            "Layered DESIGN.md x-jacques may contain only string extends and surface controls.",
            "/frontmatter/x-jacques",
        )));
    }
    let extends = extension.get("extends").map_or(Ok(None), |value| {
        value
            .as_str()
            .map(|value| Some(value.to_owned()))
            .ok_or_else(|| {
                Box::new(layered_diagnostic(
                    "JACQUES-DESIGN-FLATTEN-008",
                    "Layered DESIGN.md x-jacques.extends must be a string.",
                    "/frontmatter/x-jacques/extends",
                ))
            })
    })?;
    let surface = extension.get("surface").map_or(Ok(None), |value| {
        value
            .as_str()
            .map(|value| Some(value.to_owned()))
            .ok_or_else(|| {
                Box::new(layered_diagnostic(
                    "JACQUES-DESIGN-FLATTEN-008",
                    "Layered DESIGN.md x-jacques.surface must be a string.",
                    "/frontmatter/x-jacques/surface",
                ))
            })
    })?;
    Ok(LayeredDesignControls {
        has_x_jacques: true,
        extends,
        surface,
    })
}

fn raw_leading_frontmatter_has_unsafe_constructs(source: &str) -> bool {
    let lines = source_lines(source);
    let Some(first) = lines.first() else {
        return false;
    };
    if first.without_ending() != "---" {
        return false;
    }
    let Some(closing) = lines
        .iter()
        .skip(1)
        .find(|line| matches!(line.without_ending(), "---" | "..."))
    else {
        return false;
    };
    raw_frontmatter_range_has_unsafe_constructs(source, first.end, closing.start)
}

fn raw_frontmatter_has_unsafe_constructs(frontmatter: &Frontmatter) -> bool {
    raw_frontmatter_range_has_unsafe_constructs(
        &frontmatter.source,
        frontmatter.yaml_start,
        frontmatter.yaml_end,
    )
}

fn raw_frontmatter_range_has_unsafe_constructs(source: &str, start: usize, end: usize) -> bool {
    has_unsafe_yaml_constructs(&source[start..end])
}

fn frontmatter_is_fully_block_owned(
    frontmatter: &Frontmatter,
    blocks: &[FrontmatterBlock],
) -> bool {
    let mut cursor = frontmatter.yaml_start;
    for block in blocks {
        if frontmatter.source[cursor..block.start].is_empty() {
            cursor = block.end;
        } else {
            return false;
        }
    }
    frontmatter.source[cursor..frontmatter.yaml_end].is_empty()
}

fn layered_unavailable(code: &str, message: &str, pointer: &str) -> LayeredDesignFlatten {
    LayeredDesignFlatten {
        source: None,
        report: ValidationReport::new(vec![layered_diagnostic(code, message, pointer)]),
    }
}

fn layered_diagnostic(code: &str, message: &str, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, Some(SourceLocation::new(1, 1))).with_context(
        pointer,
        "Layered flattening is available only when every raw block has deterministic ownership and byte-preserving composition.",
        "Use declared plain YAML controls and reconcile collisions or unsupported layering features before flattening.",
    )
}

#[derive(Clone, Copy, Debug)]
struct SourceLine<'a> {
    start: usize,
    end: usize,
    text: &'a str,
}

impl SourceLine<'_> {
    fn without_ending(&self) -> &str {
        let mut end = self.text.len();
        let bytes = self.text.as_bytes();
        if bytes.last() == Some(&b'\n') {
            end -= 1;
            if end > 0 && bytes[end - 1] == b'\r' {
                end -= 1;
            }
        } else if bytes.last() == Some(&b'\r') {
            end -= 1;
        }
        &self.text[..end]
    }
}

#[derive(Debug)]
struct FrontmatterError {
    code: &'static str,
    message: String,
    pointer: &'static str,
    line: usize,
}

impl FrontmatterError {
    fn into_diagnostic(self) -> Diagnostic {
        diagnostic(self.code, &self.message, self.pointer, self.line)
    }
}

fn parse_frontmatter(source: &str) -> Result<Option<Frontmatter>, FrontmatterError> {
    let lines = source_lines(source);
    let Some(first) = lines.first() else {
        return Ok(None);
    };
    if first.without_ending() != "---" {
        return Ok(None);
    }
    let Some((closing_index, closing)) = lines
        .iter()
        .enumerate()
        .skip(1)
        .find(|(_, line)| matches!(line.without_ending(), "---" | "..."))
    else {
        return Err(FrontmatterError {
            code: "JACQUES-DESIGN-CONTRACT-001",
            message:
                "DESIGN.md frontmatter opens with '---' but has no closing '---' or '...' line."
                    .to_owned(),
            pointer: "/frontmatter",
            line: 1,
        });
    };
    let yaml_source = &source[first.end..closing.start];
    let root = super::parse_yaml_document(yaml_source).map_err(|error| FrontmatterError {
        code: "JACQUES-DESIGN-CONTRACT-001",
        message: format!("DESIGN.md frontmatter YAML could not be parsed: {error}"),
        pointer: "/frontmatter",
        line: 2,
    })?;
    let mut key_lines = BTreeMap::new();
    if let Some(mapping) = root.as_object() {
        for (line_number, line) in lines.iter().enumerate().take(closing_index).skip(1) {
            if let Some(key) = parse_bare_top_level_key(line.without_ending()) {
                if mapping.contains_key(key) {
                    key_lines.insert(key.to_owned(), line_number + 1);
                }
            }
        }
    }
    Ok(Some(Frontmatter {
        root,
        yaml_start: first.end,
        yaml_end: closing.start,
        block_end: closing.end,
        closed_with_standard_fence: closing.without_ending() == "---",
        closing_line: closing_index + 1,
        key_lines,
        source: source.to_owned(),
    }))
}

fn source_lines(source: &str) -> Vec<SourceLine<'_>> {
    let mut lines = Vec::new();
    let mut start = 0;
    for segment in source.split_inclusive('\n') {
        let end = start + segment.len();
        lines.push(SourceLine {
            start,
            end,
            text: segment,
        });
        start = end;
    }
    if start < source.len() {
        lines.push(SourceLine {
            start,
            end: source.len(),
            text: &source[start..],
        });
    }
    lines
}

fn lines_in_range(source: &str, start: usize, end: usize) -> Vec<SourceLine<'_>> {
    source_lines(source)
        .into_iter()
        .filter(|line| line.start >= start && line.end <= end)
        .collect()
}

fn parse_bare_top_level_key(line: &str) -> Option<&str> {
    if line.is_empty() || line.starts_with(' ') || line.starts_with('\t') || line.starts_with('#') {
        return None;
    }
    let colon = line.find(':')?;
    let key = line[..colon].trim_end();
    let remainder = &line[colon + 1..];
    let safe_value_start = remainder.is_empty()
        || remainder.chars().next().is_some_and(|character| {
            matches!(
                character,
                ' ' | '\t' | '#' | '{' | '[' | '&' | '*' | '!' | '|' | '>'
            )
        });
    (!key.is_empty()
        && safe_value_start
        && !key
            .chars()
            .any(|character| matches!(character, '\'' | '"' | '?')))
    .then_some(key)
}

fn json_pointer_token(value: &str) -> String {
    value.replace('~', "~0").replace('/', "~1")
}

fn diagnostic(code: &str, message: &str, pointer: &str, line: usize) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::new(line, 1)),
    )
    .with_context(
        pointer,
        "Exchange profiles must preserve all compatible content or report exactly what they omit.",
        "Use plain top-level YAML keys or reconcile the document manually before strict export.",
    )
}
