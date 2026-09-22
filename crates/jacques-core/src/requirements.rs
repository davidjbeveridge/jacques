//! Pure extraction and traceability validation for normative JACQUES requirements.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{Diagnostic, Severity, SourceLocation, ValidationReport};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{fence_start, is_fence, parse_heading};

const REQUIREMENTS_SCHEMA_VERSION: &str = "1.0";
const REQUIREMENTS_KIND: &str = "jacques-requirements";
/// Version of the source-preserving implicit-normativity classification ledger.
pub const NORMATIVITY_CLASSIFICATIONS_SCHEMA_VERSION: &str = "1.0";
const NORMATIVITY_CLASSIFICATIONS_KIND: &str = "jacques-normativity-classifications";

/// A requirement extracted from a marked Markdown block.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedRequirement {
    /// Stable requirement identity from the adjacent Markdown marker.
    pub id: String,
    /// One-based source location of the attached Markdown block.
    pub location: SourceLocation,
    /// One-based final line of the attached Markdown block.
    pub end_line: usize,
    /// Heading ancestry at the source location.
    pub heading_path: Vec<String>,
    /// Original Markdown source block, excluding the marker.
    pub source: String,
    /// SHA-256 of the whitespace-normalized source block.
    pub source_hash: String,
}

/// A normative block indexed from an unmodified Markdown specification.
///
/// Unlike [`ExtractedRequirement`], this representation does not depend on
/// source markers. `SPEC-###` identifiers are assigned from source order so a
/// caller can use the result to create an external traceability ledger without
/// changing the authoritative document.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciledRequirement {
    /// Deterministic neutral identifier assigned in source order.
    pub id: String,
    /// One-based first line of the normative Markdown block.
    pub source_start_line: usize,
    /// One-based final line of the normative Markdown block.
    pub source_end_line: usize,
    /// SHA-256 of the whitespace-normalized source block.
    pub source_hash: String,
    /// Heading ancestry at the source location.
    pub heading_path: Vec<String>,
    /// Original Markdown source block.
    pub source: String,
}

/// Result of scanning a Markdown specification without a requirements ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequirementsInspection {
    /// Marked normative blocks in source order.
    pub requirements: Vec<ExtractedRequirement>,
    /// Marker and coverage diagnostics.
    pub report: ValidationReport,
}

/// Result of validating a specification and its traceability ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequirementsValidation {
    /// Marked normative blocks in source order.
    pub requirements: Vec<ExtractedRequirement>,
    /// All marker, ledger, and source-hash diagnostics.
    pub report: ValidationReport,
}

#[derive(Clone, Debug)]
struct Marker {
    id: String,
    line: usize,
}

#[derive(Clone, Debug)]
struct MarkdownBlock {
    start_line: usize,
    end_line: usize,
    heading_path: Vec<String>,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RequirementsLedger {
    schema_version: String,
    kind: String,
    source: String,
    #[serde(default)]
    coverage: Option<LedgerCoverage>,
    requirements: Vec<LedgerRequirement>,
    /// Independently classified non-uppercase obligations.
    ///
    /// These are deliberately separate from the reconciled uppercase blocks:
    /// the ordinary requirements validator remains responsible for exact
    /// uppercase coverage, while the normativity classifier binds these rows
    /// to its source-preserving candidate inventory.
    #[serde(default)]
    independent_requirements: Vec<LedgerRequirement>,
}

/// The coverage strategy used to bind ledger entries to specification text.
///
/// The default marker strategy keeps the original adjacent-marker contract.
/// `reconciled-blocks` supports an imported authoritative specification whose
/// bytes must not be altered to add markers.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum LedgerCoverage {
    ReconciledBlocks,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct LedgerRequirement {
    id: String,
    owner: String,
    modality: String,
    status: String,
    source_hash: String,
    #[serde(default)]
    source_start_line: Option<usize>,
    #[serde(default)]
    source_end_line: Option<usize>,
    acceptance: Vec<AcceptanceTarget>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AcceptanceTarget {
    id: String,
    evidence: String,
    refs: Vec<String>,
}

/// A non-uppercase normative candidate found in an immutable Markdown source.
///
/// Candidates are deliberately neutral source-order records. Their reviewed
/// disposition lives in `jacques-normativity-classifications`, not in the source
/// Markdown itself.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NormativityCandidate {
    /// Deterministic neutral identifier assigned in source order.
    pub id: String,
    /// One-based first source line.
    pub source_start_line: usize,
    /// One-based final source line.
    pub source_end_line: usize,
    /// SHA-256 of whitespace-normalized candidate source.
    pub source_hash: String,
    /// SHA-256 of the exact candidate source bytes.
    pub raw_source_hash: String,
    /// Heading ancestry at the candidate location.
    pub heading_path: Vec<String>,
    /// Original candidate source.
    pub source: String,
    /// Bounded lexical triggers which put this block into review.
    pub triggers: Vec<NormativityTrigger>,
}

/// A lexical cue that requires a reviewed normativity disposition.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NormativityTrigger {
    /// Lowercase or title-case `must` outside an uppercase-MUST block.
    Must,
    /// `required` or `Required`.
    Required,
    /// `never` or `Never`.
    Never,
    /// `cannot` or `Cannot`.
    Cannot,
    /// A completion predicate phrased as `not complete until`.
    NotCompleteUntil,
    /// A `Definition of done` heading or block.
    DefinitionOfDone,
}

/// Result of validating source-bound implicit-normativity dispositions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NormativityValidation {
    /// Extracted review candidates in source order.
    pub candidates: Vec<NormativityCandidate>,
    /// All ledger, source, and reference diagnostics.
    pub report: ValidationReport,
}

impl NormativityValidation {
    /// Returns whether the classification ledger is complete and valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.report.is_valid()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NormativityLedger {
    schema_version: String,
    kind: String,
    source: String,
    source_byte_length: usize,
    source_sha256: String,
    requirements_ledger: String,
    release_gates: String,
    candidates: Vec<NormativityClassification>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NormativityClassification {
    id: String,
    source_start_line: usize,
    source_end_line: usize,
    source_hash: String,
    raw_source_hash: String,
    disposition: NormativityDisposition,
    references: Vec<NormativityReference>,
    rationale: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
enum NormativityDisposition {
    Independent,
    LinkedRestatement,
    ReleaseGate,
    Explanatory,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NormativityReference {
    kind: NormativityReferenceKind,
    id: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
enum NormativityReferenceKind {
    Requirement,
    ReleaseGate,
}

/// Extracts marked uppercase-MUST/MUST-NOT blocks from a Markdown specification.
///
/// The scanner deliberately ignores YAML frontmatter and fenced code. A marker
/// has the exact form `<!-- jacques:req id="PREFIX-001" -->` and must immediately
/// precede the normative Markdown block it identifies.
#[must_use]
pub fn inspect_requirements(markdown: &str, markdown_path: &str) -> RequirementsInspection {
    let lines = markdown.lines().collect::<Vec<_>>();
    let mut diagnostics = Vec::new();
    let mut requirements = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut heading_path = Vec::new();
    let mut pending_marker: Option<Marker> = None;
    let mut in_frontmatter = lines.first().is_some_and(|line| line.trim() == "---");
    let mut fence_marker = None;
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        let line_number = index + 1;

        if in_frontmatter {
            if index > 0 && matches!(line.trim(), "---" | "...") {
                in_frontmatter = false;
            }
            index += 1;
            continue;
        }

        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker {
            if is_fence(trimmed, marker) {
                fence_marker = None;
            }
            index += 1;
            continue;
        }
        if let Some(marker) = fence_start(trimmed) {
            record_pending_marker_error(
                &mut pending_marker,
                &mut diagnostics,
                markdown_path,
                "A requirement marker must immediately precede a normative Markdown block.",
            );
            fence_marker = Some(marker);
            index += 1;
            continue;
        }

        if line.trim().is_empty() {
            record_pending_marker_error(
                &mut pending_marker,
                &mut diagnostics,
                markdown_path,
                "A requirement marker must not be separated from its normative block by a blank line.",
            );
            index += 1;
            continue;
        }

        if handle_marker_line(
            line,
            line_number,
            &mut pending_marker,
            &mut diagnostics,
            markdown_path,
        ) {
            index += 1;
            continue;
        }

        if let Some(heading) = parse_heading(line_number, line) {
            record_pending_marker_error(
                &mut pending_marker,
                &mut diagnostics,
                markdown_path,
                "A requirement marker cannot identify a heading; place it before a normative prose or list block.",
            );
            update_heading_path(&mut heading_path, usize::from(heading.level), heading.text);
            index += 1;
            continue;
        }

        let (block, next_index) = collect_block(&lines, index, &heading_path);
        process_block(
            block,
            pending_marker.take(),
            markdown_path,
            &mut seen_ids,
            &mut requirements,
            &mut diagnostics,
        );
        index = next_index;
    }

    record_pending_marker_error(
        &mut pending_marker,
        &mut diagnostics,
        markdown_path,
        "A requirement marker must immediately precede a normative Markdown block.",
    );

    requirements.sort_by(|left, right| {
        (left.location.line, &left.id).cmp(&(right.location.line, &right.id))
    });
    RequirementsInspection {
        requirements,
        report: ValidationReport::new(diagnostics),
    }
}

/// Indexes uppercase-MUST/MUST-NOT blocks in an unmodified Markdown source.
///
/// This is intentionally separate from [`inspect_requirements`], whose
/// adjacent-marker contract remains strict for authored specifications.
/// Frontmatter and fenced code are ignored, and results are ordered by source
/// location. The path is accepted for API symmetry with inspection callers;
/// source locations in this external index are represented by line ranges.
#[must_use]
pub fn reconcile_requirements(markdown: &str, _markdown_path: &str) -> Vec<ReconciledRequirement> {
    extract_normative_blocks(markdown)
        .into_iter()
        .enumerate()
        .map(|(index, block)| ReconciledRequirement {
            id: format!("SPEC-{:03}", index + 1),
            source_start_line: block.start_line,
            source_end_line: block.end_line,
            source_hash: source_hash(&block.source),
            heading_path: block.heading_path,
            source: block.source,
        })
        .collect()
}

/// Extracts bounded lower-case and completion-language candidates from an
/// immutable Markdown source.
///
/// This is intentionally a review inventory, not an automatic requirement
/// generator. Existing uppercase-MUST blocks are excluded because the
/// reconciled requirements ledger already owns them. Frontmatter and fenced
/// examples follow the same exclusion rules as the requirements scanner.
#[must_use]
pub fn reconcile_normativity_candidates(markdown: &str) -> Vec<NormativityCandidate> {
    extract_normativity_candidate_blocks(markdown)
        .into_iter()
        .enumerate()
        .map(|(index, block)| NormativityCandidate {
            id: format!("CAND-{:03}", index + 1),
            source_start_line: block.start_line,
            source_end_line: block.end_line,
            source_hash: source_hash(&block.source),
            raw_source_hash: raw_source_hash(&block.source),
            heading_path: block.heading_path,
            triggers: normativity_triggers(&block.source),
            source: block.source,
        })
        .collect()
}

/// Validates a reviewed implicit-normativity ledger without filesystem access.
///
/// The classification ledger is deliberately a separate, source-preserving
/// contract. It binds every extracted candidate to an explicit disposition and
/// verifies any requirement or release-gate reference against supplied,
/// already-read text.
#[must_use]
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub fn validate_normativity_classifications(
    markdown: &str,
    markdown_path: &str,
    requirements_source: &str,
    requirements_path: &str,
    release_gates_source: &str,
    release_gates_path: &str,
    classifications_source: &str,
    classifications_path: &str,
) -> NormativityValidation {
    let candidates = reconcile_normativity_candidates(markdown);
    let ledger = match yaml_serde::from_str::<NormativityLedger>(classifications_source) {
        Ok(ledger) => ledger,
        Err(error) => {
            return NormativityValidation {
                candidates,
                report: ValidationReport::new(vec![normativity_ledger_diagnostic(
                    "JACQUES-NORM-010",
                    format!("Normativity classifications could not be parsed: {error}"),
                    classifications_path,
                )]),
            };
        }
    };

    let mut diagnostics = Vec::new();
    validate_normativity_header(
        &ledger,
        markdown,
        markdown_path,
        requirements_path,
        release_gates_path,
        classifications_path,
        &mut diagnostics,
    );

    let (known_requirements, independent_requirements) =
        normativity_requirement_bindings(requirements_source, requirements_path, &mut diagnostics);
    let release_gate_ids = release_gate_ids(release_gates_source);
    if release_gate_ids.is_empty() {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-010",
            "Release-gate index contains no stable RG-### row identifiers.",
            release_gates_path,
        ));
    }

    let candidates_by_range = candidates
        .iter()
        .map(|candidate| {
            (
                (candidate.source_start_line, candidate.source_end_line),
                candidate,
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut ledger_ids = BTreeSet::new();
    let mut claimed_ranges = BTreeSet::new();

    for classification in &ledger.candidates {
        if !is_normativity_candidate_id(&classification.id) {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-010",
                format!(
                    "Normativity classification id '{}' must use the CAND-### neutral form.",
                    classification.id
                ),
                classifications_path,
            ));
        }
        if !ledger_ids.insert(classification.id.as_str()) {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-002",
                format!(
                    "Duplicate normativity classification id '{}'.",
                    classification.id
                ),
                classifications_path,
            ));
        }
        if classification.source_start_line == 0
            || classification.source_end_line < classification.source_start_line
        {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-010",
                format!(
                    "Normativity classification '{}' has an invalid source line range.",
                    classification.id
                ),
                classifications_path,
            ));
            continue;
        }

        let range = (
            classification.source_start_line,
            classification.source_end_line,
        );
        if !claimed_ranges.insert(range) {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-002",
                format!(
                    "Multiple classifications claim candidate source lines {}-{}.",
                    classification.source_start_line, classification.source_end_line
                ),
                classifications_path,
            ));
        }

        let candidate = if let Some(candidate) = candidates_by_range.get(&range) {
            if classification.id != candidate.id {
                diagnostics.push(normativity_ledger_diagnostic(
                    "JACQUES-NORM-004",
                    format!(
                        "Classification '{}' must bind candidate '{}' at source lines {}-{}.",
                        classification.id,
                        candidate.id,
                        candidate.source_start_line,
                        candidate.source_end_line
                    ),
                    classifications_path,
                ));
            }
            if classification.source_hash != candidate.source_hash
                || classification.raw_source_hash != candidate.raw_source_hash
            {
                diagnostics.push(Diagnostic::new(
                    "JACQUES-NORM-006",
                    Severity::Error,
                    format!(
                        "Classification '{}' source hash drifted; review the candidate before updating the ledger.",
                        classification.id
                    ),
                    Some(SourceLocation::with_path(
                        markdown_path,
                        candidate.source_start_line,
                        1,
                    )),
                ));
            }
            Some(*candidate)
        } else {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-003",
                format!(
                    "Classification '{}' does not match an extracted candidate at source lines {}-{}.",
                    classification.id,
                    classification.source_start_line,
                    classification.source_end_line
                ),
                classifications_path,
            ));
            None
        };

        validate_normativity_classification(
            classification,
            candidate,
            &known_requirements,
            &independent_requirements,
            &release_gate_ids,
            classifications_path,
            &mut diagnostics,
        );
    }

    for candidate in &candidates {
        if !claimed_ranges.contains(&(candidate.source_start_line, candidate.source_end_line)) {
            diagnostics.push(Diagnostic::new(
                "JACQUES-NORM-001",
                Severity::Error,
                format!(
                    "Implicit-normativity candidate '{}' has no reviewed classification.",
                    candidate.id
                ),
                Some(SourceLocation::with_path(
                    markdown_path,
                    candidate.source_start_line,
                    1,
                )),
            ));
        }
    }

    NormativityValidation {
        candidates,
        report: ValidationReport::new(diagnostics),
    }
}

/// Validates marked requirements against a YAML ledger without filesystem access.
#[must_use]
pub fn validate_requirements(
    markdown: &str,
    markdown_path: &str,
    ledger_source: &str,
    ledger_path: &str,
) -> RequirementsValidation {
    let ledger = match yaml_serde::from_str::<RequirementsLedger>(ledger_source) {
        Ok(ledger) => ledger,
        Err(error) => {
            let inspection = inspect_requirements(markdown, markdown_path);
            let mut diagnostics = inspection.report.diagnostics().to_vec();
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-011",
                format!("Requirements ledger could not be parsed: {error}"),
                ledger_path,
            ));
            return RequirementsValidation {
                requirements: inspection.requirements,
                report: ValidationReport::new(diagnostics),
            };
        }
    };

    if ledger.coverage == Some(LedgerCoverage::ReconciledBlocks) {
        return validate_reconciled_blocks(markdown, markdown_path, &ledger, ledger_path);
    }

    let inspection = inspect_requirements(markdown, markdown_path);
    let mut diagnostics = inspection.report.diagnostics().to_vec();

    validate_ledger_header(&ledger, ledger_path, markdown_path, &mut diagnostics);
    let extracted_by_id = inspection
        .requirements
        .iter()
        .map(|requirement| (requirement.id.as_str(), requirement))
        .collect::<BTreeMap<_, _>>();
    let mut ledger_ids = BTreeSet::new();

    for requirement in &ledger.requirements {
        if !is_requirement_id(&requirement.id) {
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-005",
                format!("Invalid requirement id '{}'.", requirement.id),
                ledger_path,
            ));
        }
        if !ledger_ids.insert(requirement.id.clone()) {
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-007",
                format!("Duplicate ledger requirement id '{}'.", requirement.id),
                ledger_path,
            ));
        }
        validate_ledger_requirement(requirement, ledger_path, &mut diagnostics);

        match extracted_by_id.get(requirement.id.as_str()) {
            Some(extracted) if requirement.source_hash == extracted.source_hash => {}
            Some(extracted) => diagnostics.push(Diagnostic::new(
                "JACQUES-REQ-010",
                Severity::Error,
                format!(
                    "Requirement '{}' source hash drifted; update the reviewed ledger entry after evaluating the source change.",
                    requirement.id
                ),
                Some(SourceLocation::with_path(
                    markdown_path,
                    extracted.location.line,
                    extracted.location.column,
                )),
            )),
            None => diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-004",
                format!(
                    "Ledger requirement '{}' has no matching source marker.",
                    requirement.id
                ),
                ledger_path,
            )),
        }
    }

    validate_independent_requirements(
        &ledger.independent_requirements,
        &mut ledger_ids,
        ledger_path,
        &mut diagnostics,
    );

    for extracted in &inspection.requirements {
        if !ledger_ids.contains(extracted.id.as_str()) {
            diagnostics.push(Diagnostic::new(
                "JACQUES-REQ-003",
                Severity::Error,
                format!(
                    "Requirement marker '{}' has no corresponding ledger entry.",
                    extracted.id
                ),
                Some(extracted.location.clone()),
            ));
        }
    }

    RequirementsValidation {
        requirements: inspection.requirements,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_reconciled_blocks(
    markdown: &str,
    markdown_path: &str,
    ledger: &RequirementsLedger,
    ledger_path: &str,
) -> RequirementsValidation {
    let mut diagnostics = Vec::new();
    validate_ledger_header(ledger, ledger_path, markdown_path, &mut diagnostics);
    let blocks = extract_normative_blocks(markdown);
    let mut block_by_location = BTreeMap::new();
    for block in &blocks {
        block_by_location.insert((block.start_line, block.end_line), block);
    }

    let mut ledger_ids = BTreeSet::new();
    let mut claimed_locations = BTreeSet::new();
    let mut requirements = Vec::new();
    for requirement in &ledger.requirements {
        if let Some(extracted) = bind_reconciled_requirement(
            requirement,
            &block_by_location,
            markdown_path,
            ledger_path,
            &mut ledger_ids,
            &mut claimed_locations,
            &mut diagnostics,
        ) {
            requirements.push(extracted);
        }
    }

    validate_independent_requirements(
        &ledger.independent_requirements,
        &mut ledger_ids,
        ledger_path,
        &mut diagnostics,
    );

    for block in &blocks {
        if !claimed_locations.contains(&(block.start_line, block.end_line)) {
            diagnostics.push(Diagnostic::new(
                "JACQUES-REQ-003",
                Severity::Error,
                "A normative Markdown block has no corresponding reconciled ledger entry.",
                Some(SourceLocation::with_path(
                    markdown_path,
                    block.start_line,
                    1,
                )),
            ));
        }
    }

    requirements.sort_by(|left, right| {
        (left.location.line, &left.id).cmp(&(right.location.line, &right.id))
    });
    RequirementsValidation {
        requirements,
        report: ValidationReport::new(diagnostics),
    }
}

fn bind_reconciled_requirement(
    requirement: &LedgerRequirement,
    block_by_location: &BTreeMap<(usize, usize), &MarkdownBlock>,
    markdown_path: &str,
    ledger_path: &str,
    ledger_ids: &mut BTreeSet<String>,
    claimed_locations: &mut BTreeSet<(usize, usize)>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<ExtractedRequirement> {
    if !is_requirement_id(&requirement.id) {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-005",
            format!("Invalid requirement id '{}'.", requirement.id),
            ledger_path,
        ));
    }
    if !ledger_ids.insert(requirement.id.clone()) {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-007",
            format!("Duplicate ledger requirement id '{}'.", requirement.id),
            ledger_path,
        ));
    }
    validate_ledger_requirement(requirement, ledger_path, diagnostics);

    let (start_line, end_line) = reconciled_source_range(requirement, ledger_path, diagnostics)?;
    if !claimed_locations.insert((start_line, end_line)) {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-007",
            format!("Multiple ledger requirements claim source lines {start_line}-{end_line}."),
            ledger_path,
        ));
    }

    match block_by_location.get(&(start_line, end_line)) {
        Some(block) if requirement.source_hash == source_hash(&block.source) => {
            Some(ExtractedRequirement {
                id: requirement.id.clone(),
                location: SourceLocation::with_path(markdown_path, block.start_line, 1),
                end_line: block.end_line,
                heading_path: block.heading_path.clone(),
                source: block.source.clone(),
                source_hash: source_hash(&block.source),
            })
        }
        Some(block) => {
            diagnostics.push(Diagnostic::new(
                "JACQUES-REQ-010",
                Severity::Error,
                format!(
                    "Requirement '{}' source hash drifted; update the reviewed ledger entry after evaluating the source change.",
                    requirement.id
                ),
                Some(SourceLocation::with_path(markdown_path, block.start_line, 1)),
            ));
            None
        }
        None => {
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-004",
                format!(
                    "Ledger requirement '{}' does not match a normative source block at lines {start_line}-{end_line}.",
                    requirement.id
                ),
                ledger_path,
            ));
            None
        }
    }
}

fn reconciled_source_range(
    requirement: &LedgerRequirement,
    ledger_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(usize, usize)> {
    let (Some(start_line), Some(end_line)) =
        (requirement.source_start_line, requirement.source_end_line)
    else {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Reconciled requirement '{}' must declare sourceStartLine and sourceEndLine.",
                requirement.id
            ),
            ledger_path,
        ));
        return None;
    };
    if start_line == 0 || end_line < start_line {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Reconciled requirement '{}' has an invalid source line range.",
                requirement.id
            ),
            ledger_path,
        ));
        return None;
    }
    Some((start_line, end_line))
}

type IndependentRequirementBinding = (usize, usize, String, String);

fn validate_normativity_header(
    ledger: &NormativityLedger,
    markdown: &str,
    markdown_path: &str,
    requirements_path: &str,
    release_gates_path: &str,
    classifications_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if ledger.schema_version != NORMATIVITY_CLASSIFICATIONS_SCHEMA_VERSION {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-010",
            format!(
                "Normativity classifications schemaVersion must be '{NORMATIVITY_CLASSIFICATIONS_SCHEMA_VERSION}'."
            ),
            classifications_path,
        ));
    }
    if ledger.kind != NORMATIVITY_CLASSIFICATIONS_KIND {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-010",
            format!(
                "Normativity classifications kind must be '{NORMATIVITY_CLASSIFICATIONS_KIND}'."
            ),
            classifications_path,
        ));
    }
    validate_normativity_path(
        "source",
        &ledger.source,
        markdown_path,
        classifications_path,
        diagnostics,
    );
    validate_normativity_path(
        "requirementsLedger",
        &ledger.requirements_ledger,
        requirements_path,
        classifications_path,
        diagnostics,
    );
    validate_normativity_path(
        "releaseGates",
        &ledger.release_gates,
        release_gates_path,
        classifications_path,
        diagnostics,
    );
    if ledger.source_byte_length != markdown.len()
        || ledger.source_sha256 != raw_source_hash(markdown)
    {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-005",
            "Normativity classifications sourceByteLength or sourceSha256 does not bind the exact validated source bytes.",
            classifications_path,
        ));
    }
}

fn validate_normativity_path(
    field: &str,
    actual: &str,
    expected_path: &str,
    classifications_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let expected = normalized_relative_path(expected_path);
    if normalized_relative_path(actual).is_none_or(|path| path != actual)
        || expected.as_deref() != Some(actual)
    {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-010",
            format!(
                "Normativity classifications {field} must be the normalized repository-relative path of its validated input."
            ),
            classifications_path,
        ));
    }
}

fn normativity_requirement_bindings(
    requirements_source: &str,
    requirements_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> (
    BTreeSet<String>,
    BTreeMap<String, IndependentRequirementBinding>,
) {
    let ledger = match yaml_serde::from_str::<RequirementsLedger>(requirements_source) {
        Ok(ledger) => ledger,
        Err(error) => {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-010",
                format!(
                    "Requirements ledger could not be parsed for normativity references: {error}"
                ),
                requirements_path,
            ));
            return (BTreeSet::new(), BTreeMap::new());
        }
    };
    let mut ids = BTreeSet::new();
    for requirement in ledger
        .requirements
        .iter()
        .chain(ledger.independent_requirements.iter())
    {
        ids.insert(requirement.id.clone());
    }
    let independent = ledger
        .independent_requirements
        .iter()
        .filter_map(|requirement| {
            Some((
                requirement.id.clone(),
                (
                    requirement.source_start_line?,
                    requirement.source_end_line?,
                    requirement.source_hash.clone(),
                    requirement.modality.clone(),
                ),
            ))
        })
        .collect();
    (ids, independent)
}

fn release_gate_ids(markdown: &str) -> BTreeSet<String> {
    markdown
        .lines()
        .filter_map(|line| {
            let cell = line.trim().strip_prefix('|')?.split('|').next()?.trim();
            is_release_gate_id(cell).then(|| cell.to_owned())
        })
        .collect()
}

#[allow(clippy::too_many_lines)]
fn validate_normativity_classification(
    classification: &NormativityClassification,
    candidate: Option<&NormativityCandidate>,
    known_requirements: &BTreeSet<String>,
    independent_requirements: &BTreeMap<String, IndependentRequirementBinding>,
    release_gate_ids: &BTreeSet<String>,
    classifications_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if classification.rationale.trim().is_empty() || classification.rationale.len() > 1_024 {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-007",
            format!(
                "Classification '{}' needs a nonempty rationale no longer than 1024 bytes.",
                classification.id
            ),
            classifications_path,
        ));
    }

    let mut references = BTreeSet::new();
    for reference in &classification.references {
        if reference.id.trim().is_empty()
            || !references.insert((reference.kind, reference.id.as_str()))
        {
            diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-007",
                format!(
                    "Classification '{}' has an empty or duplicate reference.",
                    classification.id
                ),
                classifications_path,
            ));
        }
        match reference.kind {
            NormativityReferenceKind::Requirement
                if !known_requirements.contains(&reference.id) =>
            {
                diagnostics.push(normativity_ledger_diagnostic(
                    "JACQUES-NORM-008",
                    format!(
                        "Classification '{}' references unknown requirement '{}'.",
                        classification.id, reference.id
                    ),
                    classifications_path,
                ));
            }
            NormativityReferenceKind::ReleaseGate if !release_gate_ids.contains(&reference.id) => {
                diagnostics.push(normativity_ledger_diagnostic(
                    "JACQUES-NORM-008",
                    format!(
                        "Classification '{}' references unknown release gate '{}'.",
                        classification.id, reference.id
                    ),
                    classifications_path,
                ));
            }
            _ => {}
        }
    }

    let valid_shape = match classification.disposition {
        NormativityDisposition::Independent => {
            classification.references.len() == 1
                && classification.references[0].kind == NormativityReferenceKind::Requirement
        }
        NormativityDisposition::LinkedRestatement => {
            !classification.references.is_empty()
                && classification
                    .references
                    .iter()
                    .all(|reference| reference.kind == NormativityReferenceKind::Requirement)
        }
        NormativityDisposition::ReleaseGate => {
            classification.references.len() == 1
                && classification.references[0].kind == NormativityReferenceKind::ReleaseGate
        }
        NormativityDisposition::Explanatory => classification.references.is_empty(),
    };
    if !valid_shape {
        diagnostics.push(normativity_ledger_diagnostic(
            "JACQUES-NORM-007",
            format!(
                "Classification '{}' has invalid references for its disposition.",
                classification.id
            ),
            classifications_path,
        ));
    }

    if classification.disposition == NormativityDisposition::Independent {
        let Some(candidate) = candidate else {
            return;
        };
        let Some(reference) = classification.references.first() else {
            return;
        };
        match independent_requirements.get(&reference.id) {
            Some((start_line, end_line, source_hash, modality))
                if *start_line == candidate.source_start_line
                    && *end_line == candidate.source_end_line
                    && source_hash == &candidate.source_hash
                    && modality == "implicit" => {}
            _ => diagnostics.push(normativity_ledger_diagnostic(
                "JACQUES-NORM-009",
                format!(
                    "Independent classification '{}' must bind one matching implicit requirement row in requirements.yaml.",
                    classification.id
                ),
                classifications_path,
            )),
        }
    }
}

fn extract_normativity_candidate_blocks(markdown: &str) -> Vec<MarkdownBlock> {
    let lines = markdown.lines().collect::<Vec<_>>();
    let mut blocks = Vec::new();
    let mut heading_path = Vec::new();
    let mut in_frontmatter = lines.first().is_some_and(|line| line.trim() == "---");
    let mut fence_marker = None;
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        let line_number = index + 1;
        if in_frontmatter {
            if index > 0 && matches!(line.trim(), "---" | "...") {
                in_frontmatter = false;
            }
            index += 1;
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker {
            if is_fence(trimmed, marker) {
                fence_marker = None;
            }
            index += 1;
            continue;
        }
        if let Some(marker) = fence_start(trimmed) {
            fence_marker = Some(marker);
            index += 1;
            continue;
        }
        if line.trim().is_empty() || matches!(parse_marker(line), Ok(Some(_)) | Err(_)) {
            index += 1;
            continue;
        }
        if let Some(heading) = parse_heading(line_number, line) {
            update_heading_path(&mut heading_path, usize::from(heading.level), heading.text);
            if !contains_normative_term(line) && !normativity_triggers(line).is_empty() {
                blocks.push(MarkdownBlock {
                    start_line: line_number,
                    end_line: line_number,
                    heading_path: heading_path.clone(),
                    source: line.to_owned(),
                });
            }
            index += 1;
            continue;
        }
        let (block, next_index) = collect_block(&lines, index, &heading_path);
        if !contains_normative_term(&block.source)
            && !normativity_triggers(&block.source).is_empty()
        {
            blocks.push(block);
        }
        index = next_index;
    }
    blocks
}

fn normativity_triggers(source: &str) -> Vec<NormativityTrigger> {
    let mut triggers = Vec::new();
    for word in source.split(|character: char| !character.is_ascii_alphabetic()) {
        let trigger = match word.to_ascii_lowercase().as_str() {
            "must" if word != "MUST" => Some(NormativityTrigger::Must),
            "required" => Some(NormativityTrigger::Required),
            "never" => Some(NormativityTrigger::Never),
            "cannot" => Some(NormativityTrigger::Cannot),
            _ => None,
        };
        if let Some(trigger) = trigger.filter(|trigger| !triggers.contains(trigger)) {
            triggers.push(trigger);
        }
    }
    let normalized = source.to_ascii_lowercase();
    for trigger in [
        ("not complete until", NormativityTrigger::NotCompleteUntil),
        ("definition of done", NormativityTrigger::DefinitionOfDone),
    ] {
        if normalized.contains(trigger.0) && !triggers.contains(&trigger.1) {
            triggers.push(trigger.1);
        }
    }
    triggers
}

fn is_normativity_candidate_id(value: &str) -> bool {
    let Some(suffix) = value.strip_prefix("CAND-") else {
        return false;
    };
    suffix.len() >= 3 && suffix.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_release_gate_id(value: &str) -> bool {
    let Some(suffix) = value.strip_prefix("RG-") else {
        return false;
    };
    suffix.len() == 3 && suffix.bytes().all(|byte| byte.is_ascii_digit())
}

fn extract_normative_blocks(markdown: &str) -> Vec<MarkdownBlock> {
    let lines = markdown.lines().collect::<Vec<_>>();
    let mut blocks = Vec::new();
    let mut heading_path = Vec::new();
    let mut in_frontmatter = lines.first().is_some_and(|line| line.trim() == "---");
    let mut fence_marker = None;
    let mut index = 0;

    while index < lines.len() {
        let line = lines[index];
        let line_number = index + 1;
        if in_frontmatter {
            if index > 0 && matches!(line.trim(), "---" | "...") {
                in_frontmatter = false;
            }
            index += 1;
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker {
            if is_fence(trimmed, marker) {
                fence_marker = None;
            }
            index += 1;
            continue;
        }
        if let Some(marker) = fence_start(trimmed) {
            fence_marker = Some(marker);
            index += 1;
            continue;
        }
        if line.trim().is_empty() || matches!(parse_marker(line), Ok(Some(_)) | Err(_)) {
            index += 1;
            continue;
        }
        if let Some(heading) = parse_heading(line_number, line) {
            update_heading_path(&mut heading_path, usize::from(heading.level), heading.text);
            index += 1;
            continue;
        }
        let (block, next_index) = collect_block(&lines, index, &heading_path);
        if contains_normative_term(&block.source) {
            blocks.push(block);
        }
        index = next_index;
    }
    blocks
}

fn collect_block(
    lines: &[&str],
    start_index: usize,
    heading_path: &[String],
) -> (MarkdownBlock, usize) {
    let mut index = start_index;
    let mut content = Vec::new();
    while index < lines.len() {
        let line = lines[index];
        if line.trim().is_empty()
            || parse_heading(index + 1, line).is_some()
            || matches!(parse_marker(line), Ok(Some(_)) | Err(_))
            || fence_start(line.trim_start()).is_some()
        {
            break;
        }
        content.push(line);
        index += 1;
    }

    let paragraph_ends_with_colon = content
        .last()
        .is_some_and(|line| line.trim_end().ends_with(':'));
    if paragraph_ends_with_colon {
        let mut candidate = index;
        while candidate < lines.len() && lines[candidate].trim().is_empty() {
            candidate += 1;
        }
        if candidate < lines.len() && is_list_start(lines[candidate]) {
            content.push("");
            index = candidate;
            while index < lines.len() {
                let line = lines[index];
                if parse_heading(index + 1, line).is_some()
                    || matches!(parse_marker(line), Ok(Some(_)) | Err(_))
                    || fence_start(line.trim_start()).is_some()
                {
                    break;
                }
                if line.trim().is_empty() {
                    let mut next = index + 1;
                    while next < lines.len() && lines[next].trim().is_empty() {
                        next += 1;
                    }
                    if next >= lines.len() || !is_list_start(lines[next]) {
                        break;
                    }
                }
                content.push(line);
                index += 1;
            }
        }
    }

    let end_line = start_index + content.len();
    (
        MarkdownBlock {
            start_line: start_index + 1,
            end_line,
            heading_path: heading_path.to_vec(),
            source: content.join("\n"),
        },
        index,
    )
}

fn process_block(
    block: MarkdownBlock,
    marker: Option<Marker>,
    markdown_path: &str,
    seen_ids: &mut BTreeSet<String>,
    requirements: &mut Vec<ExtractedRequirement>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let normative = contains_normative_term(&block.source);
    match (normative, marker) {
        (true, None) => diagnostics.push(Diagnostic::new(
            "JACQUES-REQ-001",
            Severity::Error,
            "A Markdown block containing MUST or MUST NOT requires an adjacent jacques:req marker.",
            Some(SourceLocation::with_path(
                markdown_path,
                block.start_line,
                1,
            )),
        )),
        (false, Some(marker)) => diagnostics.push(marker_diagnostic(
            "JACQUES-REQ-006",
            "A requirement marker must identify a block containing MUST or MUST NOT.",
            markdown_path,
            marker.line,
        )),
        (false, None) => {}
        (true, Some(marker)) => {
            if !is_requirement_id(&marker.id) {
                diagnostics.push(marker_diagnostic(
                    "JACQUES-REQ-005",
                    format!("Invalid requirement id '{}'.", marker.id),
                    markdown_path,
                    marker.line,
                ));
            }
            if !seen_ids.insert(marker.id.clone()) {
                diagnostics.push(marker_diagnostic(
                    "JACQUES-REQ-002",
                    format!("Duplicate source requirement id '{}'.", marker.id),
                    markdown_path,
                    marker.line,
                ));
            }
            requirements.push(ExtractedRequirement {
                id: marker.id,
                location: SourceLocation::with_path(markdown_path, block.start_line, 1),
                end_line: block.end_line,
                heading_path: block.heading_path,
                source_hash: source_hash(&block.source),
                source: block.source,
            });
        }
    }
}

fn record_pending_marker_error(
    pending_marker: &mut Option<Marker>,
    diagnostics: &mut Vec<Diagnostic>,
    markdown_path: &str,
    message: &'static str,
) {
    if let Some(pending) = pending_marker.take() {
        diagnostics.push(marker_diagnostic(
            "JACQUES-REQ-006",
            message,
            markdown_path,
            pending.line,
        ));
    }
}

fn handle_marker_line(
    line: &str,
    line_number: usize,
    pending_marker: &mut Option<Marker>,
    diagnostics: &mut Vec<Diagnostic>,
    markdown_path: &str,
) -> bool {
    match parse_marker(line) {
        Ok(Some(marker)) => {
            if let Some(previous) = pending_marker.replace(Marker {
                id: marker,
                line: line_number,
            }) {
                diagnostics.push(marker_diagnostic(
                    "JACQUES-REQ-006",
                    "A requirement marker must immediately precede a normative Markdown block.",
                    markdown_path,
                    previous.line,
                ));
            }
            true
        }
        Ok(None) => false,
        Err(message) => {
            diagnostics.push(marker_diagnostic(
                "JACQUES-REQ-006",
                message,
                markdown_path,
                line_number,
            ));
            true
        }
    }
}

fn update_heading_path(path: &mut Vec<String>, level: usize, text: String) {
    path.truncate(level.saturating_sub(1));
    while path.len() < level.saturating_sub(1) {
        path.push(String::new());
    }
    path.push(text);
}

fn parse_marker(line: &str) -> Result<Option<String>, &'static str> {
    let trimmed = line.trim();
    if !trimmed.contains("jacques:req") {
        return Ok(None);
    }
    let Some(inner) = trimmed
        .strip_prefix("<!--")
        .and_then(|value| value.strip_suffix("-->"))
        .map(str::trim)
    else {
        return Err("Malformed jacques:req marker.");
    };
    let Some(id) = inner
        .strip_prefix("jacques:req id=\"")
        .and_then(|value| value.strip_suffix('\"'))
    else {
        return Err(
            "A jacques:req marker must use exactly: <!-- jacques:req id=\"PREFIX-001\" -->.",
        );
    };
    if id.is_empty() {
        return Err("A jacques:req marker must include a nonempty id.");
    }
    Ok(Some(id.to_owned()))
}

fn contains_normative_term(source: &str) -> bool {
    source
        .split(|character: char| !character.is_ascii_alphabetic())
        .any(|word| word == "MUST")
}

fn is_list_start(line: &str) -> bool {
    let trimmed = line.trim_start();
    if matches!(trimmed.as_bytes().first(), Some(b'-' | b'*' | b'+')) {
        return trimmed
            .as_bytes()
            .get(1)
            .is_some_and(u8::is_ascii_whitespace);
    }
    let digit_count = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    digit_count > 0
        && trimmed.as_bytes().get(digit_count) == Some(&b'.')
        && trimmed
            .as_bytes()
            .get(digit_count + 1)
            .is_some_and(u8::is_ascii_whitespace)
}

fn is_requirement_id(value: &str) -> bool {
    let Some((prefix, suffix)) = value.rsplit_once('-') else {
        return false;
    };
    !prefix.is_empty()
        && prefix
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'-')
        && suffix.len() >= 3
        && suffix.bytes().all(|byte| byte.is_ascii_digit())
}

fn source_hash(source: &str) -> String {
    let normalized = source.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("sha256:{:x}", Sha256::digest(normalized.as_bytes()))
}

fn raw_source_hash(source: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(source.as_bytes()))
}

fn validate_ledger_header(
    ledger: &RequirementsLedger,
    ledger_path: &str,
    markdown_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if ledger.schema_version != REQUIREMENTS_SCHEMA_VERSION {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-011",
            format!("Requirements ledger schemaVersion must be '{REQUIREMENTS_SCHEMA_VERSION}'."),
            ledger_path,
        ));
    }
    if ledger.kind != REQUIREMENTS_KIND {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-011",
            format!("Requirements ledger kind must be '{REQUIREMENTS_KIND}'."),
            ledger_path,
        ));
    }
    let expected_source = normalized_relative_path(markdown_path);
    if normalized_relative_path(&ledger.source).is_none_or(|source| source != ledger.source)
        || expected_source.as_deref() != Some(ledger.source.as_str())
    {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-011",
            "Requirements ledger source must be the normalized repository-relative path of the validated specification.",
            ledger_path,
        ));
    }
}

fn normalized_relative_path(path: &str) -> Option<String> {
    let normalized = path.replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.starts_with("//")
        || normalized.as_bytes().get(1) == Some(&b':')
    {
        return None;
    }
    let path = normalized.strip_prefix("./").unwrap_or(&normalized);
    if path.is_empty()
        || path
            .split('/')
            .any(|segment| segment.is_empty() || matches!(segment, "." | ".."))
    {
        return None;
    }
    Some(path.to_owned())
}

fn validate_ledger_requirement(
    requirement: &LedgerRequirement,
    ledger_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if requirement.owner.is_empty()
        || requirement.modality != "must"
        || !matches!(
            requirement.status.as_str(),
            "planned" | "in-progress" | "verified"
        )
        || requirement.source_hash.is_empty()
    {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Ledger requirement '{}' must declare owner, modality 'must', status, and sourceHash.",
                requirement.id
            ),
            ledger_path,
        ));
    }
    if requirement.acceptance.is_empty() {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Ledger requirement '{}' must declare at least one acceptance target.",
                requirement.id
            ),
            ledger_path,
        ));
    }
    let has_evidence = requirement.acceptance.iter().any(|target| {
        !target.id.is_empty() && !target.evidence.is_empty() && !target.refs.is_empty()
    });
    if requirement.status == "verified" && !has_evidence {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-009",
            format!(
                "Verified requirement '{}' needs an evidence-bearing acceptance target.",
                requirement.id
            ),
            ledger_path,
        ));
    } else if requirement
        .acceptance
        .iter()
        .any(|target| target.id.is_empty() || target.evidence.is_empty() || target.refs.is_empty())
    {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Every acceptance target for '{}' needs id, evidence, and at least one reference.",
                requirement.id
            ),
            ledger_path,
        ));
    }
}

fn validate_independent_ledger_requirement(
    requirement: &LedgerRequirement,
    ledger_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if requirement.owner.is_empty()
        || requirement.modality != "implicit"
        || !matches!(
            requirement.status.as_str(),
            "planned" | "in-progress" | "verified"
        )
        || requirement.source_hash.is_empty()
    {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Independent requirement '{}' must declare owner, modality 'implicit', status, and sourceHash.",
                requirement.id
            ),
            ledger_path,
        ));
    }
    let _ = reconciled_source_range(requirement, ledger_path, diagnostics);
    if requirement.acceptance.is_empty() {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Independent requirement '{}' must declare at least one acceptance target.",
                requirement.id
            ),
            ledger_path,
        ));
    }
    let has_evidence = requirement.acceptance.iter().any(|target| {
        !target.id.is_empty() && !target.evidence.is_empty() && !target.refs.is_empty()
    });
    if requirement.status == "verified" && !has_evidence {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-009",
            format!(
                "Verified independent requirement '{}' needs an evidence-bearing acceptance target.",
                requirement.id
            ),
            ledger_path,
        ));
    } else if requirement
        .acceptance
        .iter()
        .any(|target| target.id.is_empty() || target.evidence.is_empty() || target.refs.is_empty())
    {
        diagnostics.push(ledger_diagnostic(
            "JACQUES-REQ-008",
            format!(
                "Every acceptance target for independent requirement '{}' needs id, evidence, and at least one reference.",
                requirement.id
            ),
            ledger_path,
        ));
    }
}

fn validate_independent_requirements(
    requirements: &[LedgerRequirement],
    ledger_ids: &mut BTreeSet<String>,
    ledger_path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for requirement in requirements {
        if !is_requirement_id(&requirement.id) {
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-005",
                format!("Invalid independent requirement id '{}'.", requirement.id),
                ledger_path,
            ));
        }
        if !ledger_ids.insert(requirement.id.clone()) {
            diagnostics.push(ledger_diagnostic(
                "JACQUES-REQ-007",
                format!("Duplicate ledger requirement id '{}'.", requirement.id),
                ledger_path,
            ));
        }
        validate_independent_ledger_requirement(requirement, ledger_path, diagnostics);
    }
}

fn marker_diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    markdown_path: &str,
    line: usize,
) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::with_path(markdown_path, line, 1)),
    )
}

fn ledger_diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    ledger_path: &str,
) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::with_path(ledger_path, 1, 1)),
    )
}

fn normativity_ledger_diagnostic(
    code: impl Into<String>,
    message: impl Into<String>,
    ledger_path: &str,
) -> Diagnostic {
    Diagnostic::new(
        code,
        Severity::Error,
        message,
        Some(SourceLocation::with_path(ledger_path, 1, 1)),
    )
}
