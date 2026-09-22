use jacques_core::{
    BrandSnapshotSnapshot, MigrationDocumentKind, MigrationInputDocument, MigrationPlanV1_0ToV1_1,
    MigrationRequest, RegistrySnapshot, STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION,
    StructuralMigrationInputV1_1, build_v1_0_to_v1_1_migration_plan, content_digest,
    generate_local_lockfile_with_brand, migration_plan_id, plan_document_migration,
    validate_manifest_yaml, validate_v1_0_to_v1_1_migration_plan,
};
use serde_json::json;

const STRUCTURAL_INPUT_SCHEMA: &str =
    include_str!("../../../schemas/jacques-structural-migration-input-v1.1.schema.json");

const MANIFEST_V1_0: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const LOCKFILE_V1_0: &str = include_str!("../../../fixtures/minimal/jacques.lock.json");
const MANIFEST_V1_1: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/jacques.yaml");
const GRAPH_MANIFEST_V1_1: &str =
    include_str!("../../../fixtures/workspace-graph-v11/jacques.yaml");
const GRAPH_REGISTRY_V1_1: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const GRAPH_BRAND_V1_1: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");

fn request(kind: MigrationDocumentKind, source: &str, target: &str) -> MigrationRequest {
    MigrationRequest {
        document_kind: kind,
        source: source.to_owned(),
        expected_input_digest: content_digest(source.as_bytes()),
        target_schema_version: target.to_owned(),
        structural_v1_1: None,
    }
}

fn input(path: &str, contents: &str) -> MigrationInputDocument {
    MigrationInputDocument {
        path: path.to_owned(),
        contents: contents.to_owned(),
        expected_digest: content_digest(contents.as_bytes()),
    }
}

fn minimal_graph_manifest_v1_1() -> String {
    MANIFEST_V1_0
        .replacen("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"", 1)
        .replacen(
            "design:\n",
            "repositories:\n  - id: design-local\n    role: design-system\n    topology: monorepo\n    location:\n      type: workspace\n      path: packages/design\nsystems:\n  - id: primitives\n    kind: design-contract\n    version: 0.1.0\n    repository: design-local\n    location:\n      type: workspace\n      path: packages/design/contracts\ndesign:\n",
            1,
        )
        .replacen(
            "  registry: presentation-registry.yaml\n",
            "  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml\n",
            1,
        )
        .replacen(
            "    capabilityProfile: web-default\n",
            "    capabilityProfile: web-default\n    consumes:\n      - system: primitives\n        version: ^0.1\n",
            1,
        )
}

fn structural_inputs(target_manifest: &str) -> StructuralMigrationInputV1_1 {
    StructuralMigrationInputV1_1 {
        schema_version: STRUCTURAL_MIGRATION_INPUT_V1_1_SCHEMA_VERSION.to_owned(),
        source_manifest: input("jacques.yaml", MANIFEST_V1_0),
        target_manifest: input("jacques.yaml", target_manifest),
        source_registry: Some(input(
            "presentation-registry.yaml",
            include_str!("../../../fixtures/minimal/presentation-registry.yaml"),
        )),
        registry: Some(input(
            "presentation-registry.yaml",
            include_str!(
                "../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml"
            ),
        )),
        brand_snapshot: Some(input(
            "brand-snapshot.yaml",
            include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml"),
        )),
    }
}

fn canonical_graph_lockfile_v1_1() -> String {
    let manifest = validate_manifest_yaml(GRAPH_MANIFEST_V1_1)
        .manifest
        .expect("the graph migration fixture manifest must parse");
    let registry = RegistrySnapshot {
        path: "presentation-registry.yaml".to_owned(),
        contents: GRAPH_REGISTRY_V1_1.to_owned(),
    };
    let brand = BrandSnapshotSnapshot {
        path: "brand-snapshot.yaml".to_owned(),
        contents: GRAPH_BRAND_V1_1.to_owned(),
    };
    generate_local_lockfile_with_brand(
        &manifest,
        &content_digest(GRAPH_MANIFEST_V1_1.as_bytes()),
        Some(&registry),
        Some(&brand),
    )
    .canonical_json
    .expect("the graph migration fixture must generate a canonical v1.1 lockfile")
}

#[test]
fn validated_same_version_manifest_migration_is_byte_preserving_and_idempotent() {
    let first = plan_document_migration(&request(
        MigrationDocumentKind::Manifest,
        MANIFEST_V1_0,
        "1.0",
    ));
    assert!(first.is_valid());
    assert!(first.dry_run);
    assert_eq!(first.planned_contents.as_deref(), Some(MANIFEST_V1_0));
    assert_eq!(
        first.planned_output_digest.as_deref(),
        Some(first.input_digest.as_str())
    );

    let planned = first.planned_contents.as_deref().expect("identity output");
    let second = plan_document_migration(&request(MigrationDocumentKind::Manifest, planned, "1.0"));
    assert_eq!(second, first);
}

#[test]
fn validated_same_version_lockfile_migration_is_byte_preserving_and_idempotent() {
    let first = plan_document_migration(&request(
        MigrationDocumentKind::Lockfile,
        LOCKFILE_V1_0,
        "1.0",
    ));
    assert!(first.is_valid());
    assert!(first.dry_run);
    assert_eq!(first.planned_contents.as_deref(), Some(LOCKFILE_V1_0));

    let planned = first.planned_contents.as_deref().expect("identity output");
    let second = plan_document_migration(&request(MigrationDocumentKind::Lockfile, planned, "1.0"));
    assert_eq!(second, first);
}

#[test]
fn canonical_v11_manifest_and_graph_lockfile_are_byte_preserving_and_idempotent() {
    let lockfile_v1_1 = canonical_graph_lockfile_v1_1();
    let corpus = [
        (MigrationDocumentKind::Manifest, MANIFEST_V1_1),
        (MigrationDocumentKind::Lockfile, lockfile_v1_1.as_str()),
    ];

    for (kind, source) in corpus {
        let first = plan_document_migration(&request(kind, source, "1.1"));
        assert!(
            first.is_valid(),
            "{kind:?}: {:#?}",
            first.report.diagnostics()
        );
        assert!(first.dry_run);
        assert_eq!(first.source_schema_version.as_deref(), Some("1.1"));
        assert_eq!(first.planned_contents.as_deref(), Some(source));
        assert_eq!(
            first.planned_output_digest.as_deref(),
            Some(first.input_digest.as_str())
        );

        let planned = first.planned_contents.as_deref().expect("identity output");
        let second = plan_document_migration(&request(kind, planned, "1.1"));
        assert_eq!(second, first, "{kind:?} v1.1 plan must be reapplicable");
    }
}

#[test]
fn structural_v10_to_v11_migrations_refuse_without_the_versioned_input_contract() {
    for (kind, source) in [
        (MigrationDocumentKind::Manifest, MANIFEST_V1_0),
        (MigrationDocumentKind::Lockfile, LOCKFILE_V1_0),
    ] {
        let result = plan_document_migration(&request(kind, source, "1.1"));
        assert!(!result.is_valid());
        assert!(result.dry_run);
        assert!(result.planned_contents.is_none());
        assert_eq!(result.report.diagnostics()[0].code, "JACQUES-MIGRATION-005");
        assert!(
            result.report.diagnostics()[0]
                .message
                .contains("structuralV1_1 input contract")
        );
    }
}

#[test]
fn explicit_structural_inputs_plan_manifest_and_lockfile_upgrades_idempotently() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let structural_v1_1 = structural_inputs(&target_manifest);

    let mut manifest_request = request(MigrationDocumentKind::Manifest, MANIFEST_V1_0, "1.1");
    manifest_request.structural_v1_1 = Some(structural_v1_1.clone());
    let manifest_result = plan_document_migration(&manifest_request);
    assert!(
        manifest_result.is_valid(),
        "{:#?}",
        manifest_result.report.diagnostics()
    );
    assert!(manifest_result.dry_run);
    assert_eq!(
        manifest_result.planned_contents.as_deref(),
        Some(target_manifest.as_str())
    );
    assert_eq!(
        manifest_result.planned_output_digest.as_deref(),
        Some(content_digest(target_manifest.as_bytes()).as_str())
    );

    let mut lockfile_request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    lockfile_request.structural_v1_1 = Some(structural_v1_1);
    let lockfile_result = plan_document_migration(&lockfile_request);
    assert!(
        lockfile_result.is_valid(),
        "{:#?}",
        lockfile_result.report.diagnostics()
    );
    assert!(lockfile_result.dry_run);
    let planned_lockfile = lockfile_result
        .planned_contents
        .as_deref()
        .expect("v1.1 lockfile");
    assert!(planned_lockfile.contains("\"schemaVersion\": \"1.1\""));
    assert_eq!(
        lockfile_result.planned_output_digest.as_deref(),
        Some(content_digest(planned_lockfile.as_bytes()).as_str())
    );

    let reapply = plan_document_migration(&request(
        MigrationDocumentKind::Manifest,
        manifest_result
            .planned_contents
            .as_deref()
            .expect("v1.1 manifest"),
        "1.1",
    ));
    assert!(reapply.is_valid());
    assert_eq!(reapply.planned_contents, manifest_result.planned_contents);

    let lockfile_reapply = plan_document_migration(&request(
        MigrationDocumentKind::Lockfile,
        planned_lockfile,
        "1.1",
    ));
    assert!(lockfile_reapply.is_valid());
    assert_eq!(
        lockfile_reapply.planned_contents.as_deref(),
        Some(planned_lockfile)
    );
}

#[test]
fn migration_plan_serialization_receipt_is_byte_stable_and_historical_registry_bound() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let mut lockfile_request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    lockfile_request.structural_v1_1 = Some(structural_inputs(&target_manifest));
    let validation = build_v1_0_to_v1_1_migration_plan(&lockfile_request);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    let plan = validation
        .plan
        .expect("structural migration plan should build");

    assert_eq!(plan.operations[0].path, "jacques.lock.json");
    assert_eq!(plan.operations[1].path, "jacques.yaml");
    let source_registry = plan
        .source_registry
        .as_ref()
        .expect("source registry is retained as historical validation material");
    let target_registry = plan
        .registry
        .as_ref()
        .expect("target registry binding is retained");
    assert_ne!(source_registry.digest, target_registry.digest);
    assert_ne!(source_registry.contents, target_registry.contents);

    let first_bytes = serde_json::to_vec(&plan).expect("migration plan serializes");
    let second_bytes = serde_json::to_vec(&plan).expect("migration plan reserializes");
    assert_eq!(first_bytes, second_bytes);
    let parsed: MigrationPlanV1_0ToV1_1 =
        serde_json::from_slice(&first_bytes).expect("serialized migration plan deserializes");
    assert_eq!(parsed, plan);
    assert_eq!(
        serde_json::to_vec(&parsed).expect("parsed plan serializes"),
        first_bytes
    );

    let mut identity = plan.clone();
    identity.id.clear();
    let identity_digest =
        content_digest(&serde_json::to_vec(&identity).expect("migration plan identity serializes"));
    assert_eq!(plan.id, identity_digest);
    assert_eq!(plan.id, migration_plan_id(&plan));
    assert!(validate_v1_0_to_v1_1_migration_plan(&plan).is_valid());
}

#[test]
fn structural_inputs_refuse_digest_drift_semantic_rewrite_and_undeclared_snapshots() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let mut digest_request = request(MigrationDocumentKind::Manifest, MANIFEST_V1_0, "1.1");
    let mut inputs = structural_inputs(&target_manifest);
    inputs.target_manifest.expected_digest = content_digest(b"stale");
    digest_request.structural_v1_1 = Some(inputs);
    assert_eq!(
        plan_document_migration(&digest_request)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-001"
    );

    let mut rewrite_request = request(MigrationDocumentKind::Manifest, MANIFEST_V1_0, "1.1");
    let mut rewrite = structural_inputs(&target_manifest);
    rewrite.target_manifest.contents =
        target_manifest.replacen("id: minimal-workspace", "id: changed-workspace", 1);
    rewrite.target_manifest.expected_digest =
        content_digest(rewrite.target_manifest.contents.as_bytes());
    rewrite_request.structural_v1_1 = Some(rewrite);
    assert_eq!(
        plan_document_migration(&rewrite_request)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-013"
    );

    let mut lockfile_request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    let mut missing_registry = structural_inputs(&target_manifest);
    missing_registry.registry = None;
    lockfile_request.structural_v1_1 = Some(missing_registry);
    assert_eq!(
        plan_document_migration(&lockfile_request)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-012"
    );
}

#[test]
fn structural_input_wire_schema_and_typed_contract_are_strict() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let inputs = structural_inputs(&target_manifest);
    let wire = serde_json::to_value(&inputs).expect("structural inputs serialize");
    let schema: serde_json::Value =
        serde_json::from_str(STRUCTURAL_INPUT_SCHEMA).expect("schema parses");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    assert!(validator.is_valid(&wire));
    assert_eq!(
        serde_json::from_value::<StructuralMigrationInputV1_1>(wire.clone())
            .expect("typed structural inputs deserialize"),
        inputs
    );

    let mut unknown = wire.clone();
    unknown["unexpected"] = json!(true);
    assert!(!validator.is_valid(&unknown));
    assert!(serde_json::from_value::<StructuralMigrationInputV1_1>(unknown).is_err());

    let mut wrong_version = wire;
    wrong_version["schemaVersion"] = json!("jacques-structural-migration-input/v9");
    assert!(!validator.is_valid(&wrong_version));
}

#[test]
fn downgrade_requests_are_explicitly_refused_without_normalizing_v11_documents() {
    let lockfile_v1_1 = canonical_graph_lockfile_v1_1();
    for (kind, source) in [
        (MigrationDocumentKind::Manifest, MANIFEST_V1_1),
        (MigrationDocumentKind::Lockfile, lockfile_v1_1.as_str()),
    ] {
        let result = plan_document_migration(&request(kind, source, "1.0"));
        assert!(!result.is_valid());
        assert!(result.dry_run);
        assert_eq!(result.source_schema_version.as_deref(), Some("1.1"));
        assert!(result.planned_contents.is_none());
        assert!(result.planned_output_digest.is_none());
        assert_eq!(result.report.diagnostics()[0].code, "JACQUES-MIGRATION-004");
        assert!(
            result.report.diagnostics()[0]
                .message
                .contains("Unsupported migration target '1.0'")
        );
    }
}

#[test]
fn invalid_digest_and_invalid_or_unknown_sources_are_refused() {
    let mut invalid_digest = request(MigrationDocumentKind::Manifest, MANIFEST_V1_0, "1.0");
    invalid_digest.expected_input_digest = content_digest(b"different input");
    assert_eq!(
        plan_document_migration(&invalid_digest)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-001"
    );

    let malformed = request(MigrationDocumentKind::Lockfile, "{", "1.0");
    assert_eq!(
        plan_document_migration(&malformed).report.diagnostics()[0].code,
        "JACQUES-MIGRATION-002"
    );

    let unknown = request(
        MigrationDocumentKind::Lockfile,
        r#"{"schemaVersion":"9.9","kind":"jacques-lockfile"}"#,
        "9.9",
    );
    assert_eq!(
        plan_document_migration(&unknown).report.diagnostics()[0].code,
        "JACQUES-MIGRATION-003"
    );

    let unknown_manifest = request(
        MigrationDocumentKind::Manifest,
        &MANIFEST_V1_0.replacen("schemaVersion: \"1.0\"", "schemaVersion: \"9.9\"", 1),
        "9.9",
    );
    assert_eq!(
        plan_document_migration(&unknown_manifest)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-003"
    );

    let noncanonical = request(
        MigrationDocumentKind::Lockfile,
        &LOCKFILE_V1_0.replacen("\n  \"schemaVersion\"", "\n    \"schemaVersion\"", 1),
        "1.0",
    );
    assert_eq!(
        plan_document_migration(&noncanonical).report.diagnostics()[0].code,
        "JACQUES-MIGRATION-002"
    );
}

#[test]
fn complete_plan_is_serializable_stable_and_has_the_fixed_review_order() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let mut request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    request.structural_v1_1 = Some(structural_inputs(&target_manifest));

    let first = build_v1_0_to_v1_1_migration_plan(&request);
    let second = build_v1_0_to_v1_1_migration_plan(&request);
    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first, second);
    let plan = first.plan.expect("complete migration plan");
    assert_eq!(plan.operations.len(), 2);
    assert_eq!(plan.operations[0].path, "jacques.lock.json");
    assert_eq!(plan.operations[1].path, "jacques.yaml");
    assert_eq!(plan.operations[0].before_contents, LOCKFILE_V1_0);
    assert_eq!(plan.operations[1].before_contents, MANIFEST_V1_0);
    assert_eq!(plan.operations[1].after_contents, target_manifest);
    assert!(
        plan.operations
            .iter()
            .all(|operation| operation.diff.starts_with("--- a/"))
    );
    assert!(plan.registry.is_some());
    assert!(plan.brand_snapshot.is_some());

    let wire = serde_json::to_string(&plan).expect("plan serializes");
    let round_trip: MigrationPlanV1_0ToV1_1 =
        serde_json::from_str(&wire).expect("plan deserializes");
    assert_eq!(round_trip, plan);
    assert!(validate_v1_0_to_v1_1_migration_plan(&plan).is_valid());
}

#[test]
fn complete_plan_refuses_manifest_lockfile_auxiliary_and_path_drift() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let mut request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    request.structural_v1_1 = Some(structural_inputs(&target_manifest));

    let mut mismatch = request.clone();
    mismatch
        .structural_v1_1
        .as_mut()
        .expect("inputs")
        .source_manifest
        .contents = format!("{MANIFEST_V1_0}\n");
    let inputs = mismatch.structural_v1_1.as_mut().expect("inputs");
    inputs.source_manifest.expected_digest =
        content_digest(inputs.source_manifest.contents.as_bytes());
    assert_eq!(
        build_v1_0_to_v1_1_migration_plan(&mismatch)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-009"
    );

    let mut bad_aux_path = request.clone();
    bad_aux_path
        .structural_v1_1
        .as_mut()
        .expect("inputs")
        .registry
        .as_mut()
        .expect("registry")
        .path = "../presentation-registry.yaml".to_owned();
    assert_eq!(
        build_v1_0_to_v1_1_migration_plan(&bad_aux_path)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-019"
    );

    let mut bad_aux_digest = request.clone();
    bad_aux_digest
        .structural_v1_1
        .as_mut()
        .expect("inputs")
        .registry
        .as_mut()
        .expect("registry")
        .expected_digest = content_digest(b"wrong");
    assert_eq!(
        build_v1_0_to_v1_1_migration_plan(&bad_aux_digest)
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-MIGRATION-001"
    );

    let valid = build_v1_0_to_v1_1_migration_plan(&request)
        .plan
        .expect("valid plan");
    let mut unexpected_path = valid.clone();
    unexpected_path.operations[1].path = "other.yaml".to_owned();
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&unexpected_path).diagnostics()[0].code,
        "JACQUES-MIGRATION-015"
    );
    let mut bad_binding = valid;
    bad_binding.registry.as_mut().expect("registry").path = "renamed-registry.yaml".to_owned();
    bad_binding.id = migration_plan_id(&bad_binding);
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&bad_binding).diagnostics()[0].code,
        "JACQUES-MIGRATION-020"
    );

    let mut omitted_binding = bad_binding;
    omitted_binding.registry = None;
    omitted_binding.id = migration_plan_id(&omitted_binding);
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&omitted_binding).diagnostics()[0].code,
        "JACQUES-MIGRATION-020"
    );
}

#[test]
fn complete_plan_refuses_recomputed_id_semantic_and_generated_lockfile_forgery() {
    let target_manifest = minimal_graph_manifest_v1_1();
    let mut request = request(MigrationDocumentKind::Lockfile, LOCKFILE_V1_0, "1.1");
    request.structural_v1_1 = Some(structural_inputs(&target_manifest));
    let valid = build_v1_0_to_v1_1_migration_plan(&request)
        .plan
        .expect("valid plan");

    let mut semantic_rewrite = valid.clone();
    semantic_rewrite.operations[1].after_contents = semantic_rewrite.operations[1]
        .after_contents
        .replacen("id: minimal-workspace", "id: rewritten-workspace", 1);
    refresh_operation(&mut semantic_rewrite.operations[1]);
    semantic_rewrite.id = migration_plan_id(&semantic_rewrite);
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&semantic_rewrite).diagnostics()[0].code,
        "JACQUES-MIGRATION-021"
    );

    let mut forged_lockfile = valid.clone();
    forged_lockfile.operations[0].after_contents = forged_lockfile.operations[0]
        .after_contents
        .replacen("\"version\": \"0.1.0\"", "\"version\": \"0.1.1\"", 1);
    refresh_operation(&mut forged_lockfile.operations[0]);
    forged_lockfile.id = migration_plan_id(&forged_lockfile);
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&forged_lockfile).diagnostics()[0].code,
        "JACQUES-MIGRATION-020"
    );

    let mut forged_source_lockfile = valid;
    forged_source_lockfile.operations[0].before_contents = forged_source_lockfile.operations[0]
        .before_contents
        .replacen("\"version\": \"0.1.0\"", "\"version\": \"0.1.1\"", 1);
    refresh_operation(&mut forged_source_lockfile.operations[0]);
    forged_source_lockfile.id = migration_plan_id(&forged_source_lockfile);
    assert_eq!(
        validate_v1_0_to_v1_1_migration_plan(&forged_source_lockfile).diagnostics()[0].code,
        "JACQUES-MIGRATION-020"
    );
}

fn refresh_operation(operation: &mut jacques_core::MigrationPlanOperation) {
    operation.before_digest = content_digest(operation.before_contents.as_bytes());
    operation.after_digest = content_digest(operation.after_contents.as_bytes());
    operation.diff = test_diff(
        &operation.path,
        &operation.before_contents,
        &operation.after_contents,
    );
}

fn test_diff(path: &str, before: &str, after: &str) -> String {
    let before_lines = before.lines().collect::<Vec<_>>();
    let after_lines = after.lines().collect::<Vec<_>>();
    let mut diff = format!(
        "--- a/{path}\n+++ b/{path}\n@@ -1,{} +1,{} @@\n",
        before_lines.len(),
        after_lines.len()
    );
    for line in before_lines {
        diff.push('-');
        diff.push_str(line);
        diff.push('\n');
    }
    for line in after_lines {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    if before.ends_with('\n') != after.ends_with('\n') {
        diff.push_str("\\ No newline at end of file\n");
    }
    diff
}
