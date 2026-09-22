use jacques_types::{
    Artifact, ChangeSet, Diagnostic, Evidence, FileOperation, FileOperationKind, FileState,
    OperationEnvelope, OperationName, OperationOutcome, Severity, ValidationReport,
};

#[test]
fn validation_envelope_has_the_required_stable_shape() {
    let report = ValidationReport::new(vec![Diagnostic::new(
        "JACQUES-TEST-001",
        Severity::Error,
        "Input is invalid.",
        None,
    )]);

    let envelope = OperationEnvelope::from_validation(&report);

    assert_eq!(envelope.operation, OperationName::Validate);
    assert_eq!(envelope.outcome, OperationOutcome::Invalid);
    assert!(envelope.changeset.is_none());
    assert!(envelope.artifacts.is_empty());
    assert!(envelope.evidence.is_empty());
    assert!(envelope.invariant_report().is_valid());
    assert_eq!(
        serde_json::to_string(&envelope).expect("envelope should serialize"),
        "{\"schemaVersion\":\"1.0\",\"operation\":\"validate\",\"outcome\":\"invalid\",\"diagnostics\":[{\"code\":\"JACQUES-TEST-001\",\"severity\":\"error\",\"message\":\"Input is invalid.\"}],\"changeset\":null,\"artifacts\":[],\"evidence\":[]}"
    );
}

#[test]
fn envelopes_normalize_changes_artifacts_and_evidence() {
    let changeset = ChangeSet {
        id: "plan-001".to_owned(),
        manifest_digest: "sha256:manifest".to_owned(),
        scope: vec!["b".to_owned(), "a".to_owned(), "a".to_owned()],
        operations: vec![
            FileOperation {
                path: "b".to_owned(),
                kind: FileOperationKind::ReplaceUtf8,
                before: FileState::Digest {
                    sha256: "sha256:2".to_owned(),
                },
                after_digest: "sha256:2".to_owned(),
                contents: "b".to_owned(),
            },
            FileOperation {
                path: "a".to_owned(),
                kind: FileOperationKind::ReplaceUtf8,
                before: FileState::Digest {
                    sha256: "sha256:1".to_owned(),
                },
                after_digest: "sha256:1".to_owned(),
                contents: "a".to_owned(),
            },
        ],
    };
    let envelope = OperationEnvelope::new(
        OperationName::Plan,
        OperationOutcome::Planned,
        Vec::new(),
        Some(changeset),
        vec![
            Artifact {
                id: "b".to_owned(),
                kind: "report".to_owned(),
                path: None,
                digest: None,
            },
            Artifact {
                id: "a".to_owned(),
                kind: "report".to_owned(),
                path: None,
                digest: None,
            },
        ],
        vec![
            Evidence {
                id: "b".to_owned(),
                kind: "test".to_owned(),
                subject: "b".to_owned(),
                status: "passed".to_owned(),
            },
            Evidence {
                id: "a".to_owned(),
                kind: "test".to_owned(),
                subject: "a".to_owned(),
                status: "passed".to_owned(),
            },
        ],
    );

    let changeset = envelope
        .changeset
        .as_ref()
        .expect("planned outcome should retain plan");
    assert_eq!(changeset.scope, vec!["a", "b"]);
    assert_eq!(changeset.operations[0].path, "a");
    assert_eq!(envelope.artifacts[0].id, "a");
    assert_eq!(envelope.evidence[0].id, "a");
    assert!(envelope.invariant_report().is_valid());
}

#[test]
fn envelopes_reject_outcome_invariant_violations() {
    let envelope = OperationEnvelope::new(
        OperationName::Validate,
        OperationOutcome::Valid,
        vec![Diagnostic::new(
            "JACQUES-TEST-001",
            Severity::Error,
            "Input is invalid.",
            None,
        )],
        None,
        Vec::new(),
        Vec::new(),
    );

    let report = envelope.invariant_report();
    assert!(!report.is_valid());
    assert_eq!(report.diagnostics()[0].code, "JACQUES-OP-002");

    let planned_with_error = OperationEnvelope::new(
        OperationName::Plan,
        OperationOutcome::Planned,
        vec![Diagnostic::new(
            "JACQUES-TEST-002",
            Severity::Error,
            "A planned operation failed.",
            None,
        )],
        Some(ChangeSet {
            id: "plan-002".to_owned(),
            manifest_digest: "sha256:manifest".to_owned(),
            scope: vec!["DESIGN.md".to_owned()],
            operations: vec![FileOperation {
                path: "DESIGN.md".to_owned(),
                kind: FileOperationKind::ReplaceUtf8,
                before: FileState::Digest {
                    sha256: "sha256:2".to_owned(),
                },
                after_digest: "sha256:3".to_owned(),
                contents: "planned".to_owned(),
            }],
        }),
        Vec::new(),
        Vec::new(),
    );
    assert!(
        !planned_with_error.invariant_report().is_valid(),
        "a plan with errors cannot be applyable"
    );
}
