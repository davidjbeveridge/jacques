use std::fmt::Write;

use jacques_core::{
    ExtractedRequirement, inspect_requirements, reconcile_normativity_candidates,
    reconcile_requirements, validate_normativity_classifications, validate_requirements,
};
use sha2::{Digest, Sha256};

const JACQUES_SPEC: &str = include_str!("../../../docs/JACQUES-SPEC.md");
const JACQUES_REQUIREMENTS: &str = include_str!("../../../docs/requirements.yaml");
const JACQUES_RELEASE_GATES: &str = include_str!("../../../docs/RELEASE-GATES.md");
const JACQUES_NORMATIVITY: &str = include_str!("../../../docs/normativity-classifications.yaml");

#[test]
fn extracts_marked_blocks_and_ignores_fenced_code() {
    let source = r#"# Specification

<!-- jacques:req id="CORE-001" -->
The core MUST remain deterministic:

- no clock;
- no network.

~~~text
This MUST be ignored because it is an example.
~~~

<!-- jacques:req id="RUN-003" -->
Generators MUST NOT overwrite human-owned code.
"#;

    let inspection = inspect_requirements(source, "spec.md");

    assert!(inspection.report.is_valid(), "{:#?}", inspection.report);
    assert_eq!(inspection.requirements.len(), 2);
    assert_eq!(inspection.requirements[0].id, "CORE-001");
    assert!(inspection.requirements[0].source.contains("no clock"));
    assert_eq!(
        inspection.requirements[0].heading_path,
        vec!["Specification"]
    );
    assert_eq!(inspection.requirements[1].id, "RUN-003");
}

#[test]
fn reports_an_unmarked_normative_block() {
    let inspection =
        inspect_requirements("# Specification\n\nThe core MUST remain pure.\n", "spec.md");

    assert!(!inspection.report.is_valid());
    assert_eq!(inspection.report.diagnostics()[0].code, "JACQUES-REQ-001");
}

#[test]
fn reconciles_unmodified_blocks_with_stable_neutral_ids() {
    let source = "# Specification\n\nThe core MUST remain pure.\n\n~~~text\nIgnored MUST example.\n~~~\n\n## Runtime\n\nThe runtime MUST NOT use a network.\n";

    let first = reconcile_requirements(source, "spec.md");
    let second = reconcile_requirements(source, "spec.md");

    assert_eq!(first, second);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].id, "SPEC-001");
    assert_eq!(first[0].source_start_line, 3);
    assert_eq!(first[0].source_end_line, 3);
    assert_eq!(first[0].heading_path, vec!["Specification"]);
    assert_eq!(first[1].id, "SPEC-002");
    assert_eq!(first[1].heading_path, vec!["Specification", "Runtime"]);
    assert!(first[1].source.contains("MUST NOT"));
}

#[test]
fn reports_malformed_and_duplicate_markers() {
    let malformed = inspect_requirements(
        "# Specification\n\n<!-- jacques:req id=CORE-001 -->\nThe core MUST remain pure.\n",
        "spec.md",
    );
    assert!(
        malformed
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REQ-006")
    );

    let duplicate = inspect_requirements(
        "# Specification\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe core MUST remain pure.\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe runtime MUST remain scoped.\n",
        "spec.md",
    );
    assert!(
        duplicate
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REQ-002")
    );
}

#[test]
fn validates_a_ledger_and_detects_source_drift() {
    let source =
        "# Specification\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe core MUST remain pure.\n";
    let inspection = inspect_requirements(source, "spec.md");
    let ledger = ledger_for(&inspection.requirements);

    let valid = validate_requirements(source, "spec.md", &ledger, "requirements.yaml");
    assert!(valid.report.is_valid(), "{:#?}", valid.report);

    let drifted = ledger.replacen("sha256:", "sha256:drift-", 1);
    let drift = validate_requirements(source, "spec.md", &drifted, "requirements.yaml");
    assert!(
        drift
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REQ-010")
    );

    let mismatched_source = ledger.replace("source: spec.md", "source: another-spec.md");
    let mismatch =
        validate_requirements(source, "spec.md", &mismatched_source, "requirements.yaml");
    assert!(
        mismatch
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-REQ-011")
    );
}

#[test]
fn requirement_hashes_ignore_whitespace_but_not_wording() {
    let compact = inspect_requirements(
        "# Specification\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe core MUST remain pure.\n",
        "spec.md",
    );
    let spaced = inspect_requirements(
        "# Specification\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe   core\nMUST remain   pure.\n",
        "spec.md",
    );
    let changed = inspect_requirements(
        "# Specification\n\n<!-- jacques:req id=\"CORE-001\" -->\nThe core MUST become distributed.\n",
        "spec.md",
    );

    assert_eq!(
        compact.requirements[0].source_hash,
        spaced.requirements[0].source_hash
    );
    assert_ne!(
        compact.requirements[0].source_hash,
        changed.requirements[0].source_hash
    );
}

#[test]
fn checked_in_specification_has_a_matching_traceability_ledger() {
    let validation = validate_requirements(
        JACQUES_SPEC,
        "docs/JACQUES-SPEC.md",
        JACQUES_REQUIREMENTS,
        "docs/requirements.yaml",
    );

    assert!(validation.report.is_valid(), "{:#?}", validation.report);
    assert_eq!(validation.requirements.len(), 98);
}

#[test]
fn reconciled_coverage_binds_an_unmodified_specification_by_lines_and_hashes() {
    let source = "# Specification\n\nThe core MUST remain pure.\n\nGenerators MUST NOT overwrite human-owned code.\n";
    let core_hash = hash_for("CORE-001", "The core MUST remain pure.");
    let generator_hash = hash_for("GEN-002", "Generators MUST NOT overwrite human-owned code.");
    let ledger = format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\ncoverage: reconciled-blocks\nrequirements:\n  - id: CORE-001\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceStartLine: 3\n    sourceEndLine: 3\n    sourceHash: {core_hash}\n    acceptance:\n      - id: core-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n  - id: GEN-002\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceStartLine: 5\n    sourceEndLine: 5\n    sourceHash: {generator_hash}\n    acceptance:\n      - id: generator-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n"
    );

    let validation = validate_requirements(source, "spec.md", &ledger, "requirements.yaml");

    assert!(validation.report.is_valid(), "{:#?}", validation.report);
    assert_eq!(validation.requirements.len(), 2);
    assert_eq!(validation.requirements[0].id, "CORE-001");
    assert_eq!(validation.requirements[1].id, "GEN-002");
}

#[test]
fn reconciled_coverage_rejects_orphans_duplicate_claims_and_hash_drift() {
    let source = "# Specification\n\nThe core MUST remain pure.\n\nGenerators MUST NOT overwrite human-owned code.\n";
    let core_hash = hash_for("CORE-001", "The core MUST remain pure.");
    let ledger = format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\ncoverage: reconciled-blocks\nrequirements:\n  - id: CORE-001\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceStartLine: 3\n    sourceEndLine: 3\n    sourceHash: sha256:drift-{core_hash}\n    acceptance:\n      - id: core-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n  - id: DUP-002\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceStartLine: 3\n    sourceEndLine: 3\n    sourceHash: {core_hash}\n    acceptance:\n      - id: duplicate-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n  - id: ORPHAN-003\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceStartLine: 99\n    sourceEndLine: 99\n    sourceHash: {core_hash}\n    acceptance:\n      - id: orphan-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n"
    );

    let validation = validate_requirements(source, "spec.md", &ledger, "requirements.yaml");
    let codes = validation
        .report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();

    assert!(codes.contains(&"JACQUES-REQ-010"));
    assert!(codes.contains(&"JACQUES-REQ-007"));
    assert!(codes.contains(&"JACQUES-REQ-004"));
    assert!(codes.contains(&"JACQUES-REQ-003"));
}

#[test]
fn reconciles_implicit_candidates_without_promoting_uppercase_or_fenced_text() {
    let source = "---\nrequired: ignored\n---\n# Specification\n\nA surface must preserve task context.\n\n~~~text\nThis must be ignored.\n~~~\n\nThe core MUST remain pure.\n\n## Definition of done\n";

    let candidates = reconcile_normativity_candidates(source);

    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0].id, "CAND-001");
    assert_eq!(candidates[0].source_start_line, 6);
    assert!(candidates[0].source.contains("must preserve"));
    assert_eq!(candidates[1].id, "CAND-002");
    assert_eq!(candidates[1].source_start_line, 14);
    assert!(candidates[1].triggers.iter().any(|trigger| {
        serde_json::to_string(trigger).is_ok_and(|value| value == "\"definition-of-done\"")
    }));
}

#[test]
fn validates_complete_source_bound_normativity_classifications() {
    let source =
        "# Specification\n\nA surface must preserve task context.\n\n## Definition of done\n";
    let candidates = reconcile_normativity_candidates(source);
    let requirements = format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\nrequirements: []\nindependentRequirements:\n  - id: IMP-001\n    owner: jacques-core\n    modality: implicit\n    status: planned\n    sourceStartLine: {}\n    sourceEndLine: {}\n    sourceHash: {}\n    acceptance:\n      - id: implicit-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n",
        candidates[0].source_start_line, candidates[0].source_end_line, candidates[0].source_hash,
    );
    let classifications = classifications_for(source, &candidates);
    let release_gates = "| ID | Release deliverable |\n|---|---|\n| RG-001 | Core |\n";

    let validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &classifications,
        "normativity.yaml",
    );

    assert!(validation.is_valid(), "{:#?}", validation.report);
    assert_eq!(validation.candidates, candidates);
}

#[test]
fn normativity_validator_rejects_incomplete_duplicate_or_drifted_classifications() {
    let source =
        "# Specification\n\nA surface must preserve task context.\n\n## Definition of done\n";
    let candidates = reconcile_normativity_candidates(source);
    let requirements = format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\nrequirements: []\nindependentRequirements:\n  - id: IMP-001\n    owner: jacques-core\n    modality: implicit\n    status: planned\n    sourceStartLine: {}\n    sourceEndLine: {}\n    sourceHash: {}\n    acceptance:\n      - id: implicit-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n",
        candidates[0].source_start_line, candidates[0].source_end_line, candidates[0].source_hash,
    );
    let release_gates = "| ID | Release deliverable |\n|---|---|\n| RG-001 | Core |\n";
    let valid = classifications_for(source, &candidates);

    let incomplete = valid
        .split("  - id: CAND-002")
        .next()
        .expect("fixture includes the second candidate")
        .to_owned();
    let incomplete_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &incomplete,
        "normativity.yaml",
    );
    assert!(
        incomplete_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-001")
    );

    let duplicate = valid.replacen("  - id: CAND-002", "  - id: CAND-001", 1);
    let duplicate_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &duplicate,
        "normativity.yaml",
    );
    assert!(
        duplicate_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-002")
    );

    let drifted = valid.replacen(
        &candidates[0].raw_source_hash,
        "sha256:0000000000000000000000000000000000000000000000000000000000000000",
        1,
    );
    let drifted_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &drifted,
        "normativity.yaml",
    );
    assert!(
        drifted_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-006")
    );

    let source_drift = valid.replacen(
        &format!("sourceByteLength: {}", source.len()),
        "sourceByteLength: 1",
        1,
    );
    let source_drift_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &source_drift,
        "normativity.yaml",
    );
    assert!(
        source_drift_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-005")
    );
}

#[test]
fn normativity_validator_rejects_orphaned_or_unresolved_dispositions() {
    let source =
        "# Specification\n\nA surface must preserve task context.\n\n## Definition of done\n";
    let candidates = reconcile_normativity_candidates(source);
    let requirements = format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\nrequirements: []\nindependentRequirements:\n  - id: IMP-001\n    owner: jacques-core\n    modality: implicit\n    status: planned\n    sourceStartLine: {}\n    sourceEndLine: {}\n    sourceHash: {}\n    acceptance:\n      - id: implicit-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs\n",
        candidates[0].source_start_line, candidates[0].source_end_line, candidates[0].source_hash,
    );
    let release_gates = "| ID | Release deliverable |\n|---|---|\n| RG-001 | Core |\n";
    let valid = classifications_for(source, &candidates);

    let orphaned = valid
        .replacen(
            &format!("sourceStartLine: {}", candidates[0].source_start_line),
            "sourceStartLine: 999",
            1,
        )
        .replacen(
            &format!("sourceEndLine: {}", candidates[0].source_end_line),
            "sourceEndLine: 999",
            1,
        );
    let orphaned_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &orphaned,
        "normativity.yaml",
    );
    assert!(
        orphaned_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-003")
    );

    let unknown_requirement = valid.replacen("id: IMP-001", "id: IMP-404", 1);
    let unknown_requirement_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &unknown_requirement,
        "normativity.yaml",
    );
    assert!(
        unknown_requirement_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-008")
    );

    let invalid_shape = valid.replacen("disposition: independent", "disposition: explanatory", 1);
    let invalid_shape_validation = validate_normativity_classifications(
        source,
        "spec.md",
        &requirements,
        "requirements.yaml",
        release_gates,
        "RELEASE-GATES.md",
        &invalid_shape,
        "normativity.yaml",
    );
    assert!(
        invalid_shape_validation
            .report
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NORM-007")
    );
}

#[test]
fn checked_in_implicit_normativity_ledger_has_complete_source_bound_coverage() {
    let validation = validate_normativity_classifications(
        JACQUES_SPEC,
        "docs/JACQUES-SPEC.md",
        JACQUES_REQUIREMENTS,
        "docs/requirements.yaml",
        JACQUES_RELEASE_GATES,
        "docs/RELEASE-GATES.md",
        JACQUES_NORMATIVITY,
        "docs/normativity-classifications.yaml",
    );

    assert!(validation.is_valid(), "{:#?}", validation.report);
    assert_eq!(validation.candidates.len(), 30);
}

fn hash_for(id: &str, block: &str) -> String {
    let source = format!("<!-- jacques:req id=\"{id}\" -->\n{block}\n");
    inspect_requirements(&source, "hash.md").requirements[0]
        .source_hash
        .clone()
}

fn raw_hash(source: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(source.as_bytes()))
}

fn classifications_for(source: &str, candidates: &[jacques_core::NormativityCandidate]) -> String {
    format!(
        "schemaVersion: \"1.0\"\nkind: jacques-normativity-classifications\nsource: spec.md\nsourceByteLength: {}\nsourceSha256: {}\nrequirementsLedger: requirements.yaml\nreleaseGates: RELEASE-GATES.md\ncandidates:\n  - id: {}\n    sourceStartLine: {}\n    sourceEndLine: {}\n    sourceHash: {}\n    rawSourceHash: {}\n    disposition: independent\n    references:\n      - kind: requirement\n        id: IMP-001\n    rationale: \"Standalone source obligation.\"\n  - id: {}\n    sourceStartLine: {}\n    sourceEndLine: {}\n    sourceHash: {}\n    rawSourceHash: {}\n    disposition: release-gate\n    references:\n      - kind: release-gate\n        id: RG-001\n    rationale: \"Completion gate.\"\n",
        source.len(),
        raw_hash(source),
        candidates[0].id,
        candidates[0].source_start_line,
        candidates[0].source_end_line,
        candidates[0].source_hash,
        candidates[0].raw_source_hash,
        candidates[1].id,
        candidates[1].source_start_line,
        candidates[1].source_end_line,
        candidates[1].source_hash,
        candidates[1].raw_source_hash,
    )
}

fn ledger_for(requirements: &[ExtractedRequirement]) -> String {
    let mut entries = String::new();
    for requirement in requirements {
        writeln!(
            entries,
            "  - id: {}\n    owner: jacques-core\n    modality: must\n    status: planned\n    sourceHash: {}\n    acceptance:\n      - id: {}-test\n        evidence: deterministic-test\n        refs:\n          - crates/jacques-core/tests/requirements.rs",
            requirement.id,
            requirement.source_hash,
            requirement.id.to_ascii_lowercase(),
        )
        .expect("writing to a String cannot fail");
    }
    format!(
        "schemaVersion: \"1.0\"\nkind: jacques-requirements\nsource: spec.md\nrequirements:\n{entries}"
    )
}
