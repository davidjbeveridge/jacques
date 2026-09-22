use jacques_core::{
    FourWayDriftArtifact, FourWayDriftDigestObservation, FourWayDriftState, FourWayDriftSubject,
    FourWayGeneratedPlatformOutputBinding, build_four_way_drift_report,
    validate_four_way_drift_binding_yaml,
};

const DIGEST_A: &str = "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const DIGEST_B: &str = "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

const VALID: &str = r"schemaVersion: jacques-four-way-drift-binding/v1
kind: jacques-four-way-drift-binding
workspaceId: drift-fixture
designFrontmatter:
  path: DESIGN.md
  sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
generatedPlatformOutputs:
  - surfaceId: web
    adapterId: jacques/react-css-modules
    adapterVersion: ^0.1
    path: app/src/jacques/jacques.presentation.generated.css
    sha256: sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  - surfaceId: web
    adapterId: jacques/react-css-modules
    adapterVersion: ^0.1
    path: app/src/jacques/jacques.presentation.generated.ts
    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
";

fn observation(path: &str, sha256: &str) -> FourWayDriftDigestObservation {
    FourWayDriftDigestObservation {
        path: path.to_owned(),
        sha256: sha256.to_owned(),
    }
}

fn artifact(
    subject: FourWayDriftSubject,
    path: &str,
    state: FourWayDriftState,
) -> FourWayDriftArtifact {
    FourWayDriftArtifact {
        subject,
        surface_id: (subject == FourWayDriftSubject::GeneratedPlatformOutput).then(|| "web".into()),
        adapter_id: (subject == FourWayDriftSubject::GeneratedPlatformOutput)
            .then(|| "jacques/react-css-modules".into()),
        adapter_version: (subject == FourWayDriftSubject::GeneratedPlatformOutput)
            .then(|| "^0.1".into()),
        state,
        expected: Some(observation(path, DIGEST_A)),
        observed: (state != FourWayDriftState::Unavailable).then(|| {
            observation(
                path,
                if state == FourWayDriftState::Clean {
                    DIGEST_A
                } else {
                    DIGEST_B
                },
            )
        }),
        reason: (state == FourWayDriftState::Unavailable).then(|| "unavailable".into()),
    }
}

fn complete_clean_entries() -> Vec<FourWayDriftArtifact> {
    vec![
        artifact(
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::GeneratedPlatformOutput,
            "app/src/jacques/jacques.presentation.generated.css",
            FourWayDriftState::Clean,
        ),
    ]
}

fn expected_generated_outputs(
    entries: &[FourWayDriftArtifact],
) -> Vec<FourWayGeneratedPlatformOutputBinding> {
    entries
        .iter()
        .filter(|entry| entry.subject == FourWayDriftSubject::GeneratedPlatformOutput)
        .filter_map(|entry| {
            let expected = entry.expected.as_ref()?;
            Some(FourWayGeneratedPlatformOutputBinding {
                surface_id: entry.surface_id.clone()?,
                adapter_id: entry.adapter_id.clone()?,
                adapter_version: entry.adapter_version.clone()?,
                path: expected.path.clone(),
                sha256: expected.sha256.clone(),
            })
        })
        .collect()
}

fn build_report(
    entries: Vec<FourWayDriftArtifact>,
) -> Result<jacques_core::FourWayDriftReport, String> {
    let expected = expected_generated_outputs(&entries);
    build_four_way_drift_report("drift-fixture".to_owned(), &expected, entries, Vec::new())
}

#[test]
fn accepts_a_sorted_explicit_binding() {
    let validation = validate_four_way_drift_binding_yaml(VALID);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let binding = validation.binding.expect("binding");
    assert_eq!(binding.workspace_id, "drift-fixture");
    assert_eq!(binding.generated_platform_outputs.len(), 2);
}

#[test]
fn rejects_unsorted_or_ambiguous_output_bindings() {
    let unsorted = VALID.replace(
        "  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.css\n    sha256: sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\n  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.ts\n    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.ts\n    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n  - surfaceId: web\n    adapterId: jacques/react-css-modules\n    adapterVersion: ^0.1\n    path: app/src/jacques/jacques.presentation.generated.css\n    sha256: sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    );
    assert!(!validate_four_way_drift_binding_yaml(&unsorted).is_valid());

    let duplicate_path = VALID.replace(
        "path: app/src/jacques/jacques.presentation.generated.ts",
        "path: app/src/jacques/jacques.presentation.generated.css",
    );
    assert!(!validate_four_way_drift_binding_yaml(&duplicate_path).is_valid());
}

#[test]
fn report_order_and_aggregate_state_are_deterministic() {
    let report = build_report(vec![
        artifact(
            FourWayDriftSubject::GeneratedPlatformOutput,
            "app/src/jacques/z.css",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            FourWayDriftState::Drifted,
        ),
        artifact(
            FourWayDriftSubject::GeneratedPlatformOutput,
            "app/src/jacques/a.css",
            FourWayDriftState::Clean,
        ),
    ])
    .expect("schema-conformant report");
    assert_eq!(report.state, FourWayDriftState::Drifted);
    assert_eq!(
        report
            .entries
            .iter()
            .map(|entry| (
                entry.subject,
                entry.expected.as_ref().unwrap().path.as_str()
            ))
            .collect::<Vec<_>>(),
        vec![
            (FourWayDriftSubject::DesignFrontmatter, "DESIGN.md"),
            (
                FourWayDriftSubject::PresentationRegistry,
                "presentation-registry.yaml"
            ),
            (FourWayDriftSubject::BrandContract, "brand-snapshot.yaml"),
            (
                FourWayDriftSubject::GeneratedPlatformOutput,
                "app/src/jacques/a.css"
            ),
            (
                FourWayDriftSubject::GeneratedPlatformOutput,
                "app/src/jacques/z.css"
            ),
        ]
    );
    let repeated = build_report(report.entries.clone()).expect("schema-conformant repeated report");
    assert_eq!(
        serde_json::to_string(&report).expect("serializable"),
        serde_json::to_string(&repeated).expect("serializable")
    );
}

#[test]
fn unavailable_entry_prevents_a_clean_receipt() {
    let report = build_report(vec![
        artifact(
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::GeneratedPlatformOutput,
            "app/src/jacques/missing.css",
            FourWayDriftState::Unavailable,
        ),
    ])
    .expect("schema-conformant unavailable report");
    assert_eq!(report.state, FourWayDriftState::Unavailable);
    assert!(!report.is_clean());
}

#[test]
fn incomplete_or_schema_invalid_subject_coverage_is_refused_before_report_emission() {
    let expected = expected_generated_outputs(&complete_clean_entries());
    for entries in [
        Vec::new(),
        vec![artifact(
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            FourWayDriftState::Clean,
        )],
    ] {
        let error =
            build_four_way_drift_report("drift-fixture".to_owned(), &expected, entries, Vec::new())
                .expect_err("incomplete four-way evidence must be refused");
        assert!(error.contains("complete"), "{error}");
    }
}

#[test]
fn schema_invalid_unavailable_evidence_is_refused_before_report_emission() {
    let mut invalid_unavailable = artifact(
        FourWayDriftSubject::GeneratedPlatformOutput,
        "app/src/jacques/missing.css",
        FourWayDriftState::Unavailable,
    );
    invalid_unavailable.reason = None;
    let entries = vec![
        artifact(
            FourWayDriftSubject::DesignFrontmatter,
            "DESIGN.md",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::PresentationRegistry,
            "presentation-registry.yaml",
            FourWayDriftState::Clean,
        ),
        artifact(
            FourWayDriftSubject::BrandContract,
            "brand-snapshot.yaml",
            FourWayDriftState::Clean,
        ),
        invalid_unavailable,
    ];
    let expected = expected_generated_outputs(&entries);
    let error =
        build_four_way_drift_report("drift-fixture".to_owned(), &expected, entries, Vec::new())
            .expect_err("an unavailable entry without a reason violates the report schema");
    assert!(error.contains("schema-conformant"), "{error}");
}

#[test]
fn clean_status_recomputes_complete_receipt_invariants() {
    let report = build_report(complete_clean_entries()).expect("complete clean report");
    assert!(report.is_clean());

    let mut drifted_entry = report.clone();
    drifted_entry.entries[0].state = FourWayDriftState::Drifted;
    assert!(!drifted_entry.is_clean());

    let mut empty_entries = report.clone();
    empty_entries.entries.clear();
    assert!(!empty_entries.is_clean());

    let mut invalid_envelope = report;
    invalid_envelope.schema_version = "not-a-four-way-report".to_owned();
    assert!(!invalid_envelope.is_clean());
}

#[test]
fn clean_status_retains_the_complete_binding_output_set_in_memory() {
    let mut entries = complete_clean_entries();
    entries.push(artifact(
        FourWayDriftSubject::GeneratedPlatformOutput,
        "app/src/jacques/jacques.presentation.generated.ts",
        FourWayDriftState::Clean,
    ));
    let report = build_report(entries).expect("complete two-output report");
    assert!(report.is_clean());

    let mut truncated = report.clone();
    truncated.entries.retain(|entry| {
        entry.expected.as_ref().is_none_or(|expected| {
            expected.path != "app/src/jacques/jacques.presentation.generated.ts"
        })
    });
    assert!(
        !truncated.is_clean(),
        "removing one bound generated output must invalidate clean status"
    );

    let serialized = serde_json::to_string(&report).expect("serializable report");
    let deserialized = serde_json::from_str::<jacques_core::FourWayDriftReport>(&serialized)
        .expect("deserializable");
    assert!(
        !deserialized.is_clean(),
        "serialized reports require fresh manifest-pinned binding validation"
    );
}

#[test]
fn path_mismatched_observations_cannot_be_clean() {
    let mut direct = build_report(complete_clean_entries()).expect("complete clean report");
    direct.entries[0]
        .observed
        .as_mut()
        .expect("clean observation")
        .path = "other-DESIGN.md".to_owned();
    assert!(!direct.is_clean());

    let error =
        build_report(direct.entries).expect_err("path-mismatched observations must be refused");
    assert!(error.contains("schema-conformant"), "{error}");
}
