use jacques_core::{
    BrandSnapshotSnapshot, RegistrySnapshot, content_digest, generate_local_lockfile,
    generate_local_lockfile_with_brand, parse_canonical_lockfile_json, validate_local_lockfile,
    validate_local_lockfile_json, validate_local_lockfile_json_with_brand, validate_manifest_yaml,
};
use jacques_types::{JacquesLockfile, PackageVersion};

const MANIFEST_SOURCE: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const REGISTRY_SOURCE: &str = include_str!("../../../fixtures/minimal/presentation-registry.yaml");
const GRAPH_REGISTRY_SOURCE: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/presentation-registry.yaml");
const GRAPH_BRAND_SOURCE: &str =
    include_str!("../../../fixtures/semantic-runtime-projection/v1/brand-snapshot.yaml");

const GRAPH_MANIFEST_SOURCE: &str = r#"schemaVersion: "1.1"
kind: jacques-manifest
id: graph-workspace
version: 1.0.0
repository:
  role: mixed
  topology: monorepo
repositories:
  - id: design-repo
    role: design-system
    topology: monorepo
    location:
      type: workspace
      path: packages/design
systems:
  - id: primitives
    kind: design-contract
    version: 1.2.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/contracts
  - id: ui-kit
    kind: design-system
    version: 1.3.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/ui
    dependencies:
      - system: primitives
        version: ^1.2
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
  brandSnapshot: brand-snapshot.yaml
policy:
  profile: jacques
  releaseChannel: development
surfaces:
  - id: web
    path: apps/web
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
    capabilityProfile: web-default
    consumes:
      - system: ui-kit
        version: ^1.3
generated: []
validation:
  commands: []
"#;

fn manifest() -> jacques_types::JacquesManifest {
    validate_manifest_yaml(MANIFEST_SOURCE)
        .manifest
        .expect("minimal fixture manifest should parse")
}

fn registry() -> RegistrySnapshot {
    RegistrySnapshot {
        path: "presentation-registry.yaml".to_owned(),
        contents: REGISTRY_SOURCE.to_owned(),
    }
}

fn graph_manifest() -> jacques_types::JacquesManifest {
    validate_manifest_yaml(GRAPH_MANIFEST_SOURCE)
        .manifest
        .expect("graph fixture manifest should parse")
}

fn graph_registry() -> RegistrySnapshot {
    RegistrySnapshot {
        path: "presentation-registry.yaml".to_owned(),
        contents: GRAPH_REGISTRY_SOURCE.to_owned(),
    }
}

fn graph_brand() -> BrandSnapshotSnapshot {
    BrandSnapshotSnapshot {
        path: "brand-snapshot.yaml".to_owned(),
        contents: GRAPH_BRAND_SOURCE.to_owned(),
    }
}

#[test]
fn generates_a_deterministic_canonical_local_lockfile() {
    let manifest = manifest();
    let digest = content_digest(MANIFEST_SOURCE.as_bytes());
    let registry = registry();

    let first = generate_local_lockfile(&manifest, &digest, Some(&registry));
    let second = generate_local_lockfile(&manifest, &digest, Some(&registry));

    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first, second);
    let JacquesLockfile::V1_0(lockfile) = first.lockfile.expect("lockfile should generate") else {
        panic!("a graph-free manifest must preserve the v1.0 lockfile format");
    };
    assert_eq!(lockfile.workspace.manifest_digest.len(), 64);
    assert_eq!(lockfile.resolved_systems.len(), 1);
    assert_eq!(lockfile.resolved_repositories.len(), 1);
    assert!(lockfile.package_versions.is_empty());
    assert_eq!(lockfile.adapter_versions[0].surface_id, "web");
    assert_eq!(
        lockfile.compatible_surface_versions[0].version_requirement,
        "=0.1.0"
    );
    assert_eq!(
        lockfile
            .presentation_registry
            .as_ref()
            .expect("declared registry must resolve")
            .digest
            .len(),
        64
    );
    let canonical_json = first
        .canonical_json
        .expect("canonical JSON should generate");
    assert!(canonical_json.ends_with('\n'));
    assert!(canonical_json.contains("\"brandSnapshot\": null"));
    assert!(!canonical_json.contains("sha256:"));
}

#[test]
fn canonical_lockfile_parser_refuses_whitespace_reformatting_without_live_input_regeneration() {
    let manifest = manifest();
    let generated = generate_local_lockfile(
        &manifest,
        &content_digest(MANIFEST_SOURCE.as_bytes()),
        Some(&registry()),
    );
    let source = generated.canonical_json.expect("canonical lockfile");
    assert_eq!(
        parse_canonical_lockfile_json(&source).expect("canonical lockfile"),
        generated.lockfile.expect("typed lockfile")
    );
    assert!(parse_canonical_lockfile_json(source.trim_end()).is_err());
}

#[test]
fn validates_only_the_exact_supported_local_resolution() {
    let manifest = manifest();
    let digest = content_digest(MANIFEST_SOURCE.as_bytes());
    let registry = registry();
    let generation = generate_local_lockfile(&manifest, &digest, Some(&registry));
    let JacquesLockfile::V1_0(lockfile) = generation.lockfile.expect("lockfile should generate")
    else {
        panic!("a graph-free manifest must preserve the v1.0 lockfile format");
    };

    let valid = validate_local_lockfile(
        &manifest,
        &digest,
        Some(&registry),
        &JacquesLockfile::V1_0(lockfile.clone()),
    );
    assert!(valid.is_valid(), "{:#?}", valid.diagnostics());

    let mut unsupported = lockfile;
    unsupported.package_versions.push(PackageVersion {
        name: "remote-package".to_owned(),
        version: "1.2.3".to_owned(),
    });
    unsupported.brand_snapshot = Some(jacques_types::BrandSnapshot {
        path: "brand.yaml".to_owned(),
        hash: "a".repeat(64),
    });
    unsupported.last_successful_synchronization = Some(jacques_types::SynchronizationRecord {
        synchronized_at: "2026-01-01T00:00:00Z".to_owned(),
        manifest_digest: "a".repeat(64),
    });

    let report = validate_local_lockfile(
        &manifest,
        &digest,
        Some(&registry),
        &JacquesLockfile::V1_0(unsupported),
    );
    assert!(!report.is_valid());
    assert!(
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == "JACQUES-LOCK-005")
            .count()
            >= 3
    );
}

#[test]
fn refuses_mismatched_or_missing_registry_inputs_and_tampered_identity() {
    let manifest = manifest();
    let digest = content_digest(MANIFEST_SOURCE.as_bytes());
    let wrong_registry = RegistrySnapshot {
        path: "other.yaml".to_owned(),
        contents: REGISTRY_SOURCE.to_owned(),
    };

    let missing = generate_local_lockfile(&manifest, &digest, None);
    assert!(!missing.is_valid());
    assert!(has_code(&missing.report, "JACQUES-LOCK-004"));

    let mismatched = generate_local_lockfile(&manifest, &digest, Some(&wrong_registry));
    assert!(!mismatched.is_valid());
    assert!(has_code(&mismatched.report, "JACQUES-LOCK-004"));

    let registry = registry();
    let JacquesLockfile::V1_0(mut lockfile) =
        generate_local_lockfile(&manifest, &digest, Some(&registry))
            .lockfile
            .expect("lockfile should generate")
    else {
        panic!("a graph-free manifest must preserve the v1.0 lockfile format");
    };
    lockfile.kind = "forged-lockfile".to_owned();
    lockfile.workspace.manifest_digest = "not-a-digest".to_owned();
    let report = validate_local_lockfile(
        &manifest,
        &digest,
        Some(&registry),
        &JacquesLockfile::V1_0(lockfile),
    );

    assert!(!report.is_valid());
    assert!(has_code(&report, "JACQUES-LOCK-003"));
    assert!(has_code(&report, "JACQUES-LOCK-001"));
    assert!(has_code(&report, "JACQUES-LOCK-005"));
}

#[test]
fn refuses_an_unknown_typed_manifest_version_without_falling_back_to_v10() {
    let mut manifest = manifest();
    manifest.schema_version = "9.9".to_owned();
    let generation = generate_local_lockfile(
        &manifest,
        &content_digest(MANIFEST_SOURCE.as_bytes()),
        Some(&registry()),
    );

    assert!(!generation.is_valid());
    assert!(has_code(&generation.report, "JACQUES-LOCK-004"));
}

#[test]
fn raw_json_validation_requires_parseable_canonical_source() {
    let manifest = manifest();
    let digest = content_digest(MANIFEST_SOURCE.as_bytes());
    let registry = registry();
    let canonical = generate_local_lockfile(&manifest, &digest, Some(&registry))
        .canonical_json
        .expect("canonical fixture should generate");

    let valid = validate_local_lockfile_json(&manifest, &digest, Some(&registry), &canonical);
    assert!(valid.is_valid(), "{:#?}", valid.diagnostics());

    let invalid = validate_local_lockfile_json(&manifest, &digest, Some(&registry), "{");
    assert!(!invalid.is_valid());
    assert!(has_code(&invalid, "JACQUES-LOCK-006"));

    let with_extension = format!(
        "{},\n  \"x-jacques\": {{}}\n}}\n",
        canonical
            .strip_suffix("}\n")
            .expect("canonical lockfile ends with its root closing brace")
    );
    let extension_report =
        validate_local_lockfile_json(&manifest, &digest, Some(&registry), &with_extension);
    assert!(!extension_report.is_valid());
    assert!(has_code(&extension_report, "JACQUES-LOCK-006"));

    let noncanonical = canonical.replacen("\n  \"schemaVersion\"", "\n    \"schemaVersion\"", 1);
    let report = validate_local_lockfile_json(&manifest, &digest, Some(&registry), &noncanonical);
    assert!(!report.is_valid());
    assert!(has_code(&report, "JACQUES-LOCK-007"));
}

#[test]
fn raw_json_validation_does_not_duplicate_failed_generation_diagnostics() {
    let manifest = manifest();
    let digest = content_digest(MANIFEST_SOURCE.as_bytes());
    let registry = registry();
    let canonical = generate_local_lockfile(&manifest, &digest, Some(&registry))
        .canonical_json
        .expect("canonical fixture should generate");
    let invalid_registry = RegistrySnapshot {
        path: registry.path,
        contents: REGISTRY_SOURCE.replace("kind: jacques-presentation-registry", "kind: invalid"),
    };

    let report =
        validate_local_lockfile_json(&manifest, &digest, Some(&invalid_registry), &canonical);
    assert!(!report.is_valid());
    assert_eq!(
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == "JACQUES-LOCK-004")
            .count(),
        1
    );
    assert_eq!(
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == "JACQUES-REGISTRY-003")
            .count(),
        1
    );
}

#[test]
fn graph_declarations_generate_a_deterministic_v11_lockfile_projection() {
    let manifest = graph_manifest();
    let digest = content_digest(GRAPH_MANIFEST_SOURCE.as_bytes());
    let registry = graph_registry();
    let brand = graph_brand();
    let first =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));
    let second =
        generate_local_lockfile_with_brand(&manifest, &digest, Some(&registry), Some(&brand));

    assert!(first.is_valid(), "{:#?}", first.report.diagnostics());
    assert_eq!(first, second);
    let JacquesLockfile::V1_1(lockfile) = first.lockfile.expect("graph lockfile should generate")
    else {
        panic!("a manifest with local graph declarations must use lockfile v1.1");
    };
    assert_eq!(lockfile.resolved_repositories.len(), 2);
    assert_eq!(lockfile.resolved_systems.len(), 3);
    assert_eq!(lockfile.resolved_systems[0].id, "graph-workspace");
    assert_eq!(lockfile.resolved_systems[1].repository_id, "design-repo");
    assert_eq!(
        lockfile.resolved_systems[1].path,
        "packages/design/contracts"
    );
    assert_eq!(lockfile.consumer_relationships.len(), 2);
    assert_eq!(
        lockfile.consumer_relationships[0].consumer_kind,
        jacques_types::ConsumerKindV1_1::System
    );
    assert_eq!(
        lockfile.consumer_relationships[1].consumer_kind,
        jacques_types::ConsumerKindV1_1::Surface
    );
    assert_eq!(lockfile.compatible_surface_versions.len(), 1);
    assert_eq!(lockfile.compatible_surface_versions[0].surface_id, "web");
    assert_eq!(lockfile.compatible_surface_versions[0].system_id, "ui-kit");
    assert_eq!(
        lockfile.compatible_surface_versions[0]
            .resolved_system_version
            .to_string(),
        "1.3.0"
    );
    assert!(lockfile.package_versions.is_empty());
    assert!(lockfile.last_successful_synchronization.is_none());
}

#[test]
fn graph_lockfile_validation_rejects_tampered_graph_fields_and_v10_migration_input() {
    let graph_manifest = graph_manifest();
    let digest = content_digest(GRAPH_MANIFEST_SOURCE.as_bytes());
    let graph_registry = graph_registry();
    let brand = graph_brand();
    let generated = generate_local_lockfile_with_brand(
        &graph_manifest,
        &digest,
        Some(&graph_registry),
        Some(&brand),
    );
    let JacquesLockfile::V1_1(mut lockfile) = generated.lockfile.expect("graph lockfile") else {
        panic!("graph fixture must use v1.1");
    };
    lockfile.resolved_systems[1].path = "forged/path".to_owned();
    lockfile.consumer_relationships[1].consumer_kind = jacques_types::ConsumerKindV1_1::System;
    lockfile.compatible_surface_versions[0].resolved_system_version = "9.0.0".parse().unwrap();
    let report = jacques_core::validate_local_lockfile_with_brand(
        &graph_manifest,
        &digest,
        Some(&graph_registry),
        Some(&brand),
        &JacquesLockfile::V1_1(lockfile),
    );
    assert!(!report.is_valid());
    assert!(
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == "JACQUES-LOCK-005")
            .count()
            >= 3
    );

    let legacy_source = generate_local_lockfile(
        &manifest(),
        &content_digest(MANIFEST_SOURCE.as_bytes()),
        Some(&registry()),
    )
    .canonical_json
    .expect("legacy lockfile source");
    let migration = validate_local_lockfile_json_with_brand(
        &graph_manifest,
        &digest,
        Some(&graph_registry),
        Some(&brand),
        &legacy_source,
    );
    assert!(!migration.is_valid());
    assert!(has_code(&migration, "JACQUES-LOCK-009"));
}

fn has_code(report: &jacques_types::ValidationReport, code: &str) -> bool {
    report
        .diagnostics()
        .iter()
        .any(|diagnostic| diagnostic.code == code)
}
