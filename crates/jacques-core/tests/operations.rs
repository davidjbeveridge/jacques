use jacques_core::{
    DesignDocumentSnapshot, DesignReplaceRequest, content_digest, plan_replace_design_document,
    validate_design_replace_changeset, validate_manifest_yaml,
};
use jacques_types::{JacquesManifest, OperationOutcome};

fn fixture_manifest() -> JacquesManifest {
    let validation = validate_manifest_yaml(include_str!("../../../fixtures/minimal/jacques.yaml"));
    validation
        .manifest
        .expect("minimal fixture manifest should parse")
}

fn current_document() -> DesignDocumentSnapshot {
    DesignDocumentSnapshot {
        path: "DESIGN.md".to_owned(),
        contents: include_str!("../../../fixtures/minimal/DESIGN.md").to_owned(),
    }
}

#[test]
fn plans_one_declared_design_document_replacement_deterministically() {
    let manifest = fixture_manifest();
    let current = current_document();
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!(
            "{}\n\nThis paragraph was planned, not applied.\n",
            current.contents
        ),
    };

    let manifest_digest = content_digest(b"manifest");
    let first = plan_replace_design_document(&manifest, &manifest_digest, Some(&current), &request);
    let second =
        plan_replace_design_document(&manifest, &manifest_digest, Some(&current), &request);

    assert_eq!(first.outcome, OperationOutcome::Planned);
    assert_eq!(
        serde_json::to_string(&first).expect("plan should serialize"),
        serde_json::to_string(&second).expect("plan should serialize")
    );
    assert!(first.invariant_report().is_valid());
    let changeset = first
        .changeset
        .as_ref()
        .expect("planned operation must contain a changeset");
    assert_eq!(changeset.scope, ["DESIGN.md"]);
    assert_eq!(changeset.operations.len(), 1);
    assert!(validate_design_replace_changeset(changeset).is_valid());
    assert_eq!(
        first.artifacts[0].digest,
        Some(changeset.operations[0].after_digest.clone())
    );
}

#[test]
fn refuses_an_undeclared_or_invalid_design_document_replacement() {
    let manifest = fixture_manifest();
    let current = current_document();
    let undeclared = DesignReplaceRequest {
        path: "untracked.md".to_owned(),
        contents: current.contents.clone(),
    };
    let invalid = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: "# Broken\n".to_owned(),
    };

    let manifest_digest = content_digest(b"manifest");
    let undeclared_plan =
        plan_replace_design_document(&manifest, &manifest_digest, Some(&current), &undeclared);
    let invalid_plan =
        plan_replace_design_document(&manifest, &manifest_digest, Some(&current), &invalid);

    assert_eq!(undeclared_plan.outcome, OperationOutcome::Invalid);
    assert!(undeclared_plan.changeset.is_none());
    assert!(
        undeclared_plan
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-001")
    );
    assert_eq!(invalid_plan.outcome, OperationOutcome::Invalid);
    assert!(invalid_plan.changeset.is_none());
    assert!(
        invalid_plan
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-PLAN-002")
    );
}

#[test]
fn detects_a_tampered_serialized_changeset() {
    let manifest = fixture_manifest();
    let current = current_document();
    let request = DesignReplaceRequest {
        path: "DESIGN.md".to_owned(),
        contents: format!("{}\n\nForged after planning.\n", current.contents),
    };
    let manifest_digest = content_digest(b"manifest");
    let plan = plan_replace_design_document(&manifest, &manifest_digest, Some(&current), &request);
    let mut changeset = plan.changeset.expect("request should produce a plan");
    changeset.operations[0].contents.push_str("tampered");

    let report = validate_design_replace_changeset(&changeset);

    assert!(!report.is_valid());
    assert!(
        report
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.code == "JACQUES-PLAN-003")
    );
}
