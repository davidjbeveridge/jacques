use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use sha2::{Digest, Sha256};

#[cfg(unix)]
use std::os::unix::fs::symlink;

use jacques_runtime::{
    LOCKFILE_FILE_NAME, MANIFEST_FILE_NAME, ReadOnlyWorkspace, SkillProviderCatalogRequest,
    SkillProviderOrigin, WorkspaceError, discover_repository_skills, discover_skills_with_catalogs,
    discover_workspace, load_workspace, load_workspace_graph, read_design_documents,
    read_lockfile_document, read_presentation_registry, resolve_repository_skill,
    resolve_review_evidence, resolve_skill_with_catalogs,
};

const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");
const MINIMAL_DESIGN: &str = include_str!("../../../fixtures/minimal/DESIGN.md");
const GRAPH_MANIFEST: &str = r#"schemaVersion: "1.1"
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
  - id: ui-kit
    kind: design-system
    version: 1.2.0
    repository: design-repo
    location:
      type: workspace
      path: packages/design/ui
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
        version: ^1.2
generated: []
validation:
  commands: []
"#;
const TOPOLOGY_GRAPH_MANIFEST: &str =
    include_str!("../../../fixtures/workspace-topologies-v11/jacques.yaml");
static TEST_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

struct CatalogProviderFixture<'a> {
    source: &'a str,
    skill: &'a str,
    title: &'a str,
    host: &'a str,
    mutates_repository: bool,
}

#[test]
fn discovers_the_nearest_workspace_manifest() {
    let root = temporary_directory("discovery");
    let nested = root.join("nested/deeper");
    fs::create_dir_all(&nested).expect("nested fixture should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");

    let discovered = discover_workspace(&nested).expect("workspace should be discovered");

    assert_eq!(discovered, root);
    remove_temporary_directory(&root);
}

#[test]
fn loads_manifest_and_declared_design_documents() {
    let root = temporary_directory("load");
    fs::create_dir_all(&root).expect("fixture root should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");
    fs::write(root.join("DESIGN.md"), MINIMAL_DESIGN).expect("design document should write");

    let workspace = load_workspace(root.join("child")).expect("workspace should load");
    let documents = read_design_documents(&workspace).expect("design documents should load");

    assert!(workspace.manifest_validation.is_valid());
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].relative_path, "DESIGN.md");
    assert_eq!(documents[0].source, MINIMAL_DESIGN);
    remove_temporary_directory(&root);
}

#[cfg(unix)]
#[test]
fn workspace_graph_reopens_only_declared_no_follow_local_roots() {
    let root = temporary_directory("workspace-graph");
    let outside = temporary_directory("workspace-graph-outside");
    fs::create_dir_all(root.join("packages/design/ui")).expect("system root");
    fs::create_dir_all(root.join("apps/web")).expect("surface root");
    fs::create_dir_all(&outside).expect("outside root");
    fs::write(root.join(MANIFEST_FILE_NAME), GRAPH_MANIFEST).expect("manifest");

    let loaded = load_workspace_graph(root.join("apps/web")).expect("local graph loads");
    assert_eq!(loaded.root, root);
    assert_eq!(loaded.graph.repositories.len(), 2);
    assert_eq!(loaded.graph.systems.len(), 2);
    assert_eq!(loaded.graph.relationships.len(), 1);

    fs::remove_dir_all(root.join("packages/design")).expect("replace declared repository");
    symlink(&outside, root.join("packages/design")).expect("repository symlink");
    assert!(matches!(
        load_workspace_graph(&root),
        Err(WorkspaceError::WorkspaceGraphUnavailable)
    ));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn workspace_graph_reopens_all_declared_topology_roots_without_following_surface_links() {
    let root = temporary_directory("workspace-topologies");
    let outside = temporary_directory("workspace-topologies-outside");
    for path in [
        "apps/embedded",
        "apps/embedded/ui",
        "apps/embedded/client",
        "workspaces/mono",
        "workspaces/mono/packages/ui",
        "workspaces/mono/apps/web",
        "vendor/foundations",
        "vendor/foundations/contract",
        "surfaces/web",
        "apps/mixed",
        "apps/mixed/ui",
        "apps/mixed/web",
        "apps/remotes",
        "apps/remotes/contract",
        "apps/remotes/catalog",
        "consumers/external",
    ] {
        fs::create_dir_all(root.join(path)).expect("declared topology root");
    }
    fs::create_dir_all(&outside).expect("outside root");
    fs::write(root.join(MANIFEST_FILE_NAME), TOPOLOGY_GRAPH_MANIFEST).expect("manifest");

    let loaded = load_workspace_graph(root.join("apps/remotes/catalog"))
        .expect("all declared local topology roots load");
    assert_eq!(loaded.graph.repositories.len(), 7);
    assert_eq!(loaded.graph.systems.len(), 6);
    assert_eq!(loaded.graph.relationships.len(), 6);

    fs::remove_dir_all(root.join("surfaces/web")).expect("replace per-surface root");
    symlink(&outside, root.join("surfaces/web")).expect("per-surface root symlink");
    assert!(matches!(
        load_workspace_graph(&root),
        Err(WorkspaceError::WorkspaceGraphUnavailable)
    ));
    fs::remove_file(root.join("surfaces/web")).expect("remove per-surface root link");
    fs::create_dir_all(root.join("surfaces/web")).expect("restore per-surface root");

    fs::remove_dir_all(root.join("vendor/foundations"))
        .expect("replace declared separate-system repository");
    symlink(&outside, root.join("vendor/foundations")).expect("separate-system repository symlink");
    assert!(matches!(
        load_workspace_graph(&root),
        Err(WorkspaceError::WorkspaceGraphUnavailable)
    ));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[test]
fn invalid_manifest_cannot_authorize_declared_document_reads() {
    let root = temporary_directory("invalid-manifest");
    fs::create_dir_all(&root).expect("fixture root should create");
    let unsafe_manifest = MINIMAL_MANIFEST.replace("- DESIGN.md", "- ../outside.md");
    fs::write(root.join(MANIFEST_FILE_NAME), unsafe_manifest).expect("manifest should write");

    let workspace = load_workspace(&root).expect("workspace should load for validation");
    let error = read_design_documents(&workspace)
        .expect_err("invalid manifest must not authorize a design-document read");

    assert!(!workspace.manifest_validation.is_valid());
    assert!(matches!(error, WorkspaceError::ManifestUnavailable));
    remove_temporary_directory(&root);
}

#[test]
fn loads_the_optional_presentation_registry() {
    let root = temporary_directory("registry");
    fs::create_dir_all(root.join("design/presentation"))
        .expect("registry fixture directory should create");
    let manifest = MINIMAL_MANIFEST.replace(
        "  registry: presentation-registry.yaml\n",
        "  registry: design/presentation/registry.yaml\n",
    );
    let registry_source = "schemaVersion: \"1.0\"\nkind: jacques-presentation-registry\n";
    fs::write(root.join(MANIFEST_FILE_NAME), manifest).expect("manifest should write");
    fs::write(
        root.join("design/presentation/registry.yaml"),
        registry_source,
    )
    .expect("registry should write");

    let workspace = load_workspace(&root).expect("workspace should load");
    let registry = read_presentation_registry(&workspace)
        .expect("registry should load")
        .expect("registry is declared");

    assert_eq!(registry.relative_path, "design/presentation/registry.yaml");
    assert_eq!(registry.source, registry_source);
    assert!(
        registry
            .path
            .starts_with(fs::canonicalize(&root).expect("root canonicalizes"))
    );
    remove_temporary_directory(&root);
}

#[test]
fn invalid_manifest_cannot_authorize_presentation_registry_reads() {
    let root = temporary_directory("invalid-registry-manifest");
    fs::create_dir_all(&root).expect("fixture root should create");
    let invalid_manifest = MINIMAL_MANIFEST.replace(
        "  registry: presentation-registry.yaml\n",
        "  registry: ../outside.yaml\n",
    );
    fs::write(root.join(MANIFEST_FILE_NAME), invalid_manifest).expect("manifest should write");

    let workspace = load_workspace(&root).expect("workspace should load for validation");
    let error = read_presentation_registry(&workspace)
        .expect_err("invalid manifest must not authorize a registry read");

    assert!(!workspace.manifest_validation.is_valid());
    assert!(matches!(error, WorkspaceError::ManifestUnavailable));
    remove_temporary_directory(&root);
}

#[test]
fn loads_only_the_fixed_workspace_root_lockfile() {
    let root = temporary_directory("lockfile");
    fs::create_dir_all(&root).expect("fixture root should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");
    let source = "{\"kind\":\"jacques-lockfile\"}\n";
    fs::write(root.join(LOCKFILE_FILE_NAME), source).expect("lockfile should write");

    let workspace = load_workspace(&root).expect("workspace should load");
    let lockfile = read_lockfile_document(&workspace).expect("lockfile should load");

    assert_eq!(lockfile.source, source);
    assert_eq!(
        lockfile.path,
        fs::canonicalize(root.join(LOCKFILE_FILE_NAME)).expect("lockfile canonicalizes")
    );
    remove_temporary_directory(&root);
}

#[test]
fn invalid_manifest_cannot_authorize_lockfile_reads() {
    let root = temporary_directory("invalid-lockfile-manifest");
    fs::create_dir_all(&root).expect("fixture root should create");
    let invalid_manifest = MINIMAL_MANIFEST.replace("kind: jacques-manifest", "kind: invalid");
    fs::write(root.join(MANIFEST_FILE_NAME), invalid_manifest).expect("manifest should write");
    fs::write(root.join(LOCKFILE_FILE_NAME), "{}\n").expect("lockfile should write");

    let workspace = load_workspace(&root).expect("workspace should load for validation");
    let error = read_lockfile_document(&workspace)
        .expect_err("invalid manifest must not authorize a lockfile read");

    assert!(!workspace.manifest_validation.is_valid());
    assert!(matches!(error, WorkspaceError::ManifestUnavailable));
    remove_temporary_directory(&root);
}

#[test]
fn discovers_repository_local_skills_and_resolves_manifest_binding() {
    let root = temporary_directory("skills");
    fs::create_dir_all(root.join("skills/interface-intuition-audit")).expect("skill directory");
    fs::create_dir_all(root.join("skills/jacques-review")).expect("skill directory");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    fs::write(
        root.join("skills/interface-intuition-audit/SKILL.md"),
        "# Cold audit\n",
    )
    .expect("skill");
    fs::write(
        root.join("skills/interface-intuition-audit/jacques-skill.yaml"),
        include_str!(
            "../../../fixtures/minimal/skills/interface-intuition-audit/jacques-skill.yaml"
        ),
    )
    .expect("descriptor");
    fs::write(
        root.join("skills/jacques-review/SKILL.md"),
        "# Fallback review\n",
    )
    .expect("skill");

    let workspace = load_workspace(&root).expect("workspace");
    let first = discover_repository_skills(&workspace).expect("discover skills");
    let second = discover_repository_skills(&workspace).expect("discover skills again");
    assert_eq!(first, second);
    assert_eq!(
        first
            .skills
            .iter()
            .map(|skill| skill.name.as_str())
            .collect::<Vec<_>>(),
        ["interface-intuition-audit", "jacques-review"]
    );
    assert!(
        first
            .skills
            .iter()
            .any(|skill| skill.descriptor.is_none() && skill.name == "jacques-review")
    );
    assert!(
        first
            .unavailable_sources
            .iter()
            .any(|source| source == "user-installed-skills:not-inspected")
    );

    let resolution =
        resolve_repository_skill(&workspace, "review.novice-usability", None).expect("resolve");
    assert_eq!(
        resolution.selected.as_deref(),
        Some("interface-intuition-audit")
    );
    let explicit = resolve_repository_skill(
        &workspace,
        "review.novice-usability",
        Some("jacques-review"),
    )
    .expect("resolve");
    assert_eq!(explicit.selected.as_deref(), Some("jacques-review"));
    remove_temporary_directory(&root);
}

#[test]
fn falls_back_to_a_repository_local_provider_without_inspecting_external_sources() {
    let root = temporary_directory("skills-fallback");
    fs::create_dir_all(root.join("skills/jacques-review")).expect("skill directory");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    fs::write(
        root.join("skills/jacques-review/SKILL.md"),
        "# Fallback review\n",
    )
    .expect("skill");

    let workspace = load_workspace(&root).expect("workspace");
    let resolution =
        resolve_repository_skill(&workspace, "review.novice-usability", None).expect("resolve");

    assert_eq!(resolution.selected.as_deref(), Some("jacques-review"));
    assert_eq!(
        resolution.considered,
        ["interface-intuition-audit", "jacques-review"]
    );
    assert_eq!(
        resolution.unavailable_sources,
        [
            "user-installed-skills:not-inspected",
            "bundled-first-party-skills:not-configured",
            "generic-first-party-fallback:not-configured",
        ]
    );
    remove_temporary_directory(&root);
}

#[test]
fn reports_a_bad_local_descriptor_without_treating_it_as_a_provider() {
    let root = temporary_directory("invalid-skill-descriptor");
    fs::create_dir_all(root.join("skills/bad-skill")).expect("skill directory");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    fs::write(root.join("skills/bad-skill/SKILL.md"), "# Bad skill\n").expect("skill");
    fs::write(
        root.join("skills/bad-skill/jacques-skill.yaml"),
        "schemaVersion: 1\nskill: wrong-name\nprovides:\n  - review.novice-usability\n",
    )
    .expect("descriptor");

    let workspace = load_workspace(&root).expect("workspace");
    let discovery = discover_repository_skills(&workspace).expect("discover skills");
    let bad = discovery.skills.first().expect("bad skill is listed");
    assert_eq!(bad.name, "bad-skill");
    assert!(bad.descriptor.is_none());
    assert!(
        bad.report
            .diagnostics()
            .iter()
            .any(|item| item.code == "JACQUES-SKILL-008")
    );
    let resolution =
        resolve_repository_skill(&workspace, "review.novice-usability", Some("bad-skill"))
            .expect("resolve");
    assert_eq!(
        resolution.selected.as_deref(),
        Some("bad-skill"),
        "an explicit local selection remains available even without a descriptor"
    );
    remove_temporary_directory(&root);
}

#[test]
fn empty_catalog_route_filters_repository_local_skills_by_host() {
    let root = temporary_directory("local-skill-host");
    fs::create_dir_all(root.join("skills/interface-intuition-audit")).expect("skill directory");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    fs::write(
        root.join("skills/interface-intuition-audit/SKILL.md"),
        "# Host-bound audit\n",
    )
    .expect("skill");
    fs::write(
        root.join("skills/interface-intuition-audit/jacques-skill.yaml"),
        include_str!(
            "../../../fixtures/minimal/skills/interface-intuition-audit/jacques-skill.yaml"
        ),
    )
    .expect("descriptor");
    let workspace = load_workspace(&root).expect("workspace");

    let resolution = resolve_skill_with_catalogs(
        &workspace,
        "review.novice-usability",
        None,
        "other-host",
        &[],
    )
    .expect("resolution");
    assert!(resolution.selected.is_none());
    assert!(resolution.selected_provider.is_none());
    remove_temporary_directory(&root);
}

#[test]
fn explicit_catalog_provider_is_digest_bound_redacted_and_never_an_apply_authority() {
    let workspace_root = temporary_directory("catalog-workspace");
    let catalog_root = temporary_directory("catalog-user");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let sentinel = catalog_root.join("sentinel.txt");
    fs::write(&sentinel, "must-not-change").expect("sentinel");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[CatalogProviderFixture {
            source: "user",
            skill: "interface-intuition-audit",
            title: "External interface audit",
            host: "codex",
            mutates_repository: true,
        }],
    );
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    let discovery = discover_skills_with_catalogs(&workspace, std::slice::from_ref(&request))
        .expect("discovery");
    assert!(discovery.skills.is_empty());
    assert_eq!(discovery.catalog_providers.len(), 1);
    assert_eq!(
        discovery.catalog_providers[0].origin,
        SkillProviderOrigin::User
    );
    assert!(discovery.catalog_providers[0].mutates_repository);
    assert!(
        !discovery
            .unavailable_sources
            .iter()
            .any(|source| source == "user-installed-skills:not-inspected")
    );

    let resolution = resolve_skill_with_catalogs(
        &workspace,
        "review.novice-usability",
        None,
        "codex",
        &[request],
    )
    .expect("resolution");
    assert_eq!(
        resolution.selected.as_deref(),
        Some("interface-intuition-audit")
    );
    assert_eq!(
        resolution
            .selected_provider
            .as_ref()
            .map(|provider| provider.origin),
        Some(SkillProviderOrigin::User)
    );
    assert_eq!(
        fs::read_to_string(&sentinel).expect("sentinel still readable"),
        "must-not-change"
    );
    let serialized = serde_json::to_string(&resolution).expect("resolution serializes");
    assert!(!serialized.contains(&catalog_root.display().to_string()));
    assert!(!serialized.contains("private-catalog-skill-body"));
    assert!(!serialized.contains("private-catalog-descriptor-value"));
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
}

#[test]
fn explicit_catalog_resolution_uses_workspace_then_user_then_bundled_then_fallback() {
    let workspace_root = temporary_directory("catalog-precedence-workspace");
    let catalog_root = temporary_directory("catalog-precedence");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[
            CatalogProviderFixture {
                source: "fallback",
                skill: "jacques-review",
                title: "Fallback review",
                host: "codex",
                mutates_repository: false,
            },
            CatalogProviderFixture {
                source: "bundled",
                skill: "jacques-review",
                title: "Bundled review",
                host: "codex",
                mutates_repository: false,
            },
            CatalogProviderFixture {
                source: "user",
                skill: "jacques-review",
                title: "User review",
                host: "codex",
                mutates_repository: false,
            },
            CatalogProviderFixture {
                source: "workspace",
                skill: "jacques-review",
                title: "Workspace review",
                host: "codex",
                mutates_repository: false,
            },
        ],
    );
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    let resolution = resolve_skill_with_catalogs(
        &workspace,
        "review.novice-usability",
        None,
        "codex",
        &[request],
    )
    .expect("resolution");
    assert_eq!(resolution.selected.as_deref(), Some("jacques-review"));
    assert_eq!(
        resolution
            .selected_provider
            .as_ref()
            .map(|provider| provider.origin),
        Some(SkillProviderOrigin::Workspace)
    );
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
}

#[test]
fn explicit_catalog_provider_is_ineligible_for_an_unsupported_host() {
    let workspace_root = temporary_directory("catalog-host-workspace");
    let catalog_root = temporary_directory("catalog-host");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[CatalogProviderFixture {
            source: "user",
            skill: "interface-intuition-audit",
            title: "Host-specific audit",
            host: "another-host",
            mutates_repository: false,
        }],
    );
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    let resolution = resolve_skill_with_catalogs(
        &workspace,
        "review.novice-usability",
        Some("interface-intuition-audit"),
        "codex",
        &[request],
    )
    .expect("resolution");
    assert!(resolution.selected.is_none());
    assert!(resolution.selected_provider.is_none());
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
}

#[test]
fn changed_catalog_provider_bytes_fail_closed_without_path_or_content_disclosure() {
    let workspace_root = temporary_directory("catalog-digest-workspace");
    let catalog_root = temporary_directory("catalog-digest");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[CatalogProviderFixture {
            source: "user",
            skill: "interface-intuition-audit",
            title: "Digest-bound audit",
            host: "codex",
            mutates_repository: false,
        }],
    );
    fs::write(
        catalog_root.join("providers/user-interface-intuition-audit/SKILL.md"),
        "# Replaced\nprivate-catalog-tamper-body\n",
    )
    .expect("tamper skill source");
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    let error = discover_skills_with_catalogs(&workspace, &[request])
        .expect_err("digest mismatch must fail closed")
        .to_string();
    assert_eq!(error, "skill provider catalog is invalid or unavailable");
    assert!(!error.contains(&catalog_root.display().to_string()));
    assert!(!error.contains("private-catalog-tamper-body"));
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
}

#[cfg(not(unix))]
#[test]
fn explicit_catalogs_refuse_on_hosts_without_safe_no_follow_reads() {
    let workspace_root = temporary_directory("catalog-unsupported-workspace");
    let catalog_root = temporary_directory("catalog-unsupported");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[CatalogProviderFixture {
            source: "user",
            skill: "interface-intuition-audit",
            title: "Unsupported catalog audit",
            host: "codex",
            mutates_repository: false,
        }],
    );
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    assert_eq!(
        discover_skills_with_catalogs(&workspace, &[request])
            .expect_err("unsupported host must refuse explicit catalogs")
            .to_string(),
        "skill provider catalog is invalid or unavailable"
    );
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
}

#[cfg(unix)]
#[test]
fn explicit_catalog_refuses_a_symlinked_provider_file() {
    let workspace_root = temporary_directory("catalog-symlink-workspace");
    let catalog_root = temporary_directory("catalog-symlink");
    let outside = temporary_directory("catalog-symlink-outside");
    fs::create_dir_all(&workspace_root).expect("workspace root");
    fs::create_dir_all(&catalog_root).expect("catalog root");
    fs::create_dir_all(&outside).expect("outside root");
    fs::write(workspace_root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    let catalog = write_provider_catalog(
        &catalog_root,
        &[CatalogProviderFixture {
            source: "user",
            skill: "interface-intuition-audit",
            title: "Linked audit",
            host: "codex",
            mutates_repository: false,
        }],
    );
    let local_skill = catalog_root.join("providers/user-interface-intuition-audit/SKILL.md");
    let outside_skill = outside.join("SKILL.md");
    fs::write(
        &outside_skill,
        "# Linked audit\nprivate-catalog-skill-body\n",
    )
    .expect("outside source");
    fs::remove_file(&local_skill).expect("replace local source");
    symlink(&outside_skill, &local_skill).expect("provider symlink");
    let request = SkillProviderCatalogRequest::from_catalog_file(&catalog).expect("request");
    let workspace = load_workspace(&workspace_root).expect("workspace");

    let error = discover_skills_with_catalogs(&workspace, &[request])
        .expect_err("symlinked provider must fail closed")
        .to_string();
    assert_eq!(error, "skill provider catalog is invalid or unavailable");
    remove_temporary_directory(&workspace_root);
    remove_temporary_directory(&catalog_root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn a_symlinked_skill_cannot_escape_the_workspace() {
    let root = temporary_directory("skills-symlink-root");
    let outside = temporary_directory("skills-symlink-outside");
    fs::create_dir_all(root.join("skills")).expect("skills root");
    fs::create_dir_all(&outside).expect("outside");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest");
    fs::write(outside.join("SKILL.md"), "# Outside\n").expect("outside skill");
    symlink(&outside, root.join("skills/outside")).expect("skill symlink");
    let workspace = load_workspace(&root).expect("workspace");
    assert!(matches!(
        discover_repository_skills(&workspace),
        Err(WorkspaceError::PathOutsideRoot { .. })
    ));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn a_symlinked_design_document_cannot_escape_the_workspace() {
    let root = temporary_directory("symlink-root");
    let outside = temporary_directory("symlink-outside");
    fs::create_dir_all(&root).expect("workspace fixture should create");
    fs::create_dir_all(&outside).expect("outside fixture should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");
    let outside_design = outside.join("DESIGN.md");
    fs::write(&outside_design, MINIMAL_DESIGN).expect("outside design document should write");
    symlink(&outside_design, root.join("DESIGN.md")).expect("symlink should create");

    let workspace = load_workspace(&root).expect("workspace should load");
    let error = read_design_documents(&workspace)
        .expect_err("a symlinked entry point must not escape the workspace");

    assert!(matches!(error, WorkspaceError::PathOutsideRoot { .. }));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn a_symlinked_presentation_registry_cannot_escape_the_workspace() {
    let root = temporary_directory("registry-symlink-root");
    let outside = temporary_directory("registry-symlink-outside");
    fs::create_dir_all(root.join("design/presentation"))
        .expect("workspace fixture directory should create");
    fs::create_dir_all(&outside).expect("outside fixture should create");
    let manifest = MINIMAL_MANIFEST.replace(
        "  registry: presentation-registry.yaml\n",
        "  registry: design/presentation/registry.yaml\n",
    );
    fs::write(root.join(MANIFEST_FILE_NAME), manifest).expect("manifest should write");
    let outside_registry = outside.join("registry.yaml");
    fs::write(&outside_registry, "registry: outside\n").expect("outside registry should write");
    symlink(
        &outside_registry,
        root.join("design/presentation/registry.yaml"),
    )
    .expect("registry symlink should create");

    let workspace = load_workspace(&root).expect("workspace should load");
    let error = read_presentation_registry(&workspace)
        .expect_err("a symlinked registry must not escape the workspace");

    assert!(matches!(error, WorkspaceError::PathOutsideRoot { .. }));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn a_symlinked_lockfile_cannot_escape_the_workspace() {
    let root = temporary_directory("lockfile-symlink-root");
    let outside = temporary_directory("lockfile-symlink-outside");
    fs::create_dir_all(&root).expect("workspace fixture root should create");
    fs::create_dir_all(&outside).expect("outside fixture root should create");
    fs::write(root.join(MANIFEST_FILE_NAME), MINIMAL_MANIFEST).expect("manifest should write");
    let outside_lockfile = outside.join(LOCKFILE_FILE_NAME);
    fs::write(&outside_lockfile, "{}\n").expect("outside lockfile should write");
    symlink(&outside_lockfile, root.join(LOCKFILE_FILE_NAME))
        .expect("lockfile symlink should create");

    let workspace = load_workspace(&root).expect("workspace should load");
    let error = read_lockfile_document(&workspace)
        .expect_err("a symlinked lockfile must not escape the workspace");

    assert!(matches!(error, WorkspaceError::PathOutsideRoot { .. }));
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[cfg(unix)]
#[test]
fn review_evidence_refuses_direct_and_intermediate_descriptor_symlinks_without_contents() {
    let root = temporary_directory("review-evidence-symlink-root");
    let outside = temporary_directory("review-evidence-symlink-outside");
    fs::create_dir_all(&root).expect("root should create");
    fs::create_dir_all(&outside).expect("outside should create");
    fs::write(outside.join("evidence.yaml"), "not material contents\n")
        .expect("outside descriptor should write");
    symlink(outside.join("evidence.yaml"), root.join("evidence.yaml"))
        .expect("direct symlink should create");
    let workspace = ReadOnlyWorkspace::open(&root).expect("read-only root should open");
    let direct = resolve_review_evidence(&workspace, "evidence.yaml");
    assert_eq!(direct.outcome, "invalid");
    assert!(direct.bundle.is_none());
    assert!(direct.materials.is_empty());
    assert!(
        !direct
            .diagnostics
            .join(" ")
            .contains("not material contents")
    );
    fs::remove_file(root.join("evidence.yaml")).expect("direct symlink should remove");
    symlink(&outside, root.join("nested")).expect("intermediate symlink should create");
    let intermediate = resolve_review_evidence(&workspace, "nested/evidence.yaml");
    assert_eq!(intermediate.outcome, "invalid");
    assert!(intermediate.bundle.is_none());
    remove_temporary_directory(&root);
    remove_temporary_directory(&outside);
}

#[test]
fn orphaned_evidence_material_is_rejected_before_the_sentinel_is_read() {
    let root = temporary_directory("review-evidence-orphan");
    fs::create_dir_all(&root).expect("root should create");
    let bundle = "schemaVersion: '1.0'\nkind: jacques-review-bundle\nid: review-bundle\nversion: 0.1.0\ntitle: Review\nchangePacket: { id: packet, path: packet.yaml, description: packet }\nimplementationPlan: { id: plan, path: plan.md, description: plan }\ncodeDiff: { id: code, path: code.diff, description: code }\npresentationDiff: { id: presentation, path: presentation.diff, description: presentation }\ncomponentContractDiff: { id: contract, path: contract.diff, description: contract }\nbeforeScreenshots: [{ id: before, comparisonId: compare, path: before.png, description: before }]\nafterScreenshots: [{ id: after, comparisonId: compare, path: after.png, description: after }]\nvisualDiffs: [{ id: visual, beforeScreenshotId: before, afterScreenshotId: after, path: visual.png, description: visual }]\naccessibilityReport: { id: accessibility, path: accessibility.md, description: accessibility }\noverflowReport: { id: overflow, path: overflow.md, description: overflow }\ncontentQualityReport: { id: content, path: content.md, description: content }\nresponsiveReport: { id: responsive, path: responsive.md, description: responsive }\nconsumerImpactReport: { id: consumer, path: consumer.md, description: consumer }\nexternalSkillFindings: [{ id: finding, path: finding.md, description: finding }]\nfinalVerdict: { status: pending, rationale: pending }\n";
    fs::write(root.join("bundle.yaml"), bundle).expect("bundle should write");
    fs::write(root.join("sentinel.txt"), "sentinel-private-material")
        .expect("sentinel should write");
    let material_ids = [
        ("packet", "packet.yaml"),
        ("plan", "plan.md"),
        ("code", "code.diff"),
        ("presentation", "presentation.diff"),
        ("contract", "contract.diff"),
        ("before", "before.png"),
        ("after", "after.png"),
        ("visual", "visual.png"),
        ("accessibility", "accessibility.md"),
        ("overflow", "overflow.md"),
        ("content", "content.md"),
        ("responsive", "responsive.md"),
        ("consumer", "consumer.md"),
        ("finding", "finding.md"),
    ];
    let hash = format!("{:x}", Sha256::digest(bundle.as_bytes()));
    let mut descriptor = format!(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: {{ id: review-bundle, path: bundle.yaml, sha256: {hash} }}\nmaterials:\n"
    );
    for (id, path) in material_ids {
        writeln!(descriptor, "  - {{ id: {id}, path: {path}, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }}")
            .expect("string formatting should succeed");
    }
    descriptor.push_str("  - { id: orphan, path: sentinel.txt, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }\n");
    fs::write(root.join("evidence.yaml"), descriptor).expect("descriptor should write");
    let workspace = ReadOnlyWorkspace::open(&root).expect("read-only root should open");
    let result = resolve_review_evidence(&workspace, "evidence.yaml");
    assert_eq!(result.outcome, "invalid");
    assert!(result.materials.is_empty());
    assert!(
        !serde_json::to_string(&result)
            .expect("result serializes")
            .contains("sentinel-private-material")
    );
    remove_temporary_directory(&root);
}

#[test]
fn malformed_evidence_diagnostics_do_not_echo_descriptor_values() {
    let root = temporary_directory("review-evidence-sanitized-diagnostic");
    fs::create_dir_all(&root).expect("root should create");
    fs::write(
        root.join("evidence.yaml"),
        "secretValue: top-secret-token-123\n",
    )
    .expect("descriptor should write");
    let workspace = ReadOnlyWorkspace::open(&root).expect("read-only root should open");
    let result = resolve_review_evidence(&workspace, "evidence.yaml");
    let json = serde_json::to_string(&result).expect("result serializes");
    assert_eq!(result.diagnostics, vec!["descriptor-invalid"]);
    assert!(!json.contains("top-secret-token-123"));
    remove_temporary_directory(&root);
}

#[test]
#[allow(clippy::too_many_lines)] // The v1/v2 evidence compatibility proof intentionally shares one fixed material fixture.
fn review_evidence_v11_digest_binds_and_normalizes_policy_deviations() {
    let root = temporary_directory("review-evidence-policy-deviations");
    fs::create_dir_all(&root).expect("root should create");
    let manifest = MINIMAL_MANIFEST.replace(
        "  releaseChannel: development",
        "  releaseChannel: development\n  deviations:\n    schemaVersion: jacques-policy-deviations/v1\n    policyId: strict-simple\n    items:\n      - id: allow-sx-props\n        ruleId: strict-simple.sx-props\n        surfaceIds: [web]\n        reason: Temporary editor migration.\n      - id: allow-runtime-css-in-js\n        ruleId: strict-simple.runtime-css-in-js\n        surfaceIds: [web]\n        reason: Required temporarily while the owned editor surface is migrated.",
    );
    fs::write(root.join("jacques.yaml"), &manifest).expect("manifest should write");
    let bundle = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml")
        .replacen("schemaVersion: \"1.0\"", "schemaVersion: \"1.1\"", 1)
        .replace(
            "title: Strategy results status review",
            "title: Strategy results status review\nworkspaceManifest:\n  id: workspace-manifest\n  path: jacques.yaml\n  description: Authored workspace manifest containing declared policy deviations.\npolicyDeviations:\n  schemaVersion: jacques-policy-deviations/v1\n  policyId: strict-simple\n  items:\n    - id: allow-runtime-css-in-js\n      ruleId: strict-simple.runtime-css-in-js\n      surfaceIds: [web]\n      reason: Required temporarily while the owned editor surface is migrated.\n    - id: allow-sx-props\n      ruleId: strict-simple.sx-props\n      surfaceIds: [web]\n      reason: Temporary editor migration.",
        );
    fs::write(root.join("review-bundle.yaml"), &bundle).expect("bundle should write");
    let material_paths = [
        (
            "packet",
            "fixtures/minimal/ui-change-packet-strategy-results.yaml",
        ),
        ("implementation-plan", "docs/BUILD-PLAN.md"),
        ("code-diff", "review/strategy-results/code.diff"),
        (
            "presentation-diff",
            "review/strategy-results/presentation.diff",
        ),
        (
            "contract-diff",
            "review/strategy-results/component-contract.diff",
        ),
        ("before-wide", "review/strategy-results/before-wide.png"),
        ("after-wide", "review/strategy-results/after-wide.png"),
        ("visual-diff-wide", "review/strategy-results/wide.diff.png"),
        (
            "accessibility-report",
            "review/strategy-results/accessibility.md",
        ),
        ("overflow-report", "review/strategy-results/overflow.md"),
        (
            "content-quality-report",
            "review/strategy-results/content-quality.md",
        ),
        ("responsive-report", "review/strategy-results/responsive.md"),
        (
            "consumer-impact-report",
            "review/strategy-results/consumer-impact.md",
        ),
        (
            "external-skill-finding",
            "review/strategy-results/novice-audit.md",
        ),
    ];
    let mut descriptor = format!(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: {{ id: strategy-results-review, path: review-bundle.yaml, sha256: {} }}\nmaterials:\n",
        sha256_hex(bundle.as_bytes())
    );
    for (id, path) in material_paths {
        let contents = if id == "packet" {
            include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml")
                .as_bytes()
        } else {
            b"review material\n"
        };
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("parent should create");
        fs::write(&file, contents).expect("material should write");
        writeln!(
            descriptor,
            "  - {{ id: {id}, path: {path}, sha256: {} }}",
            sha256_hex(contents)
        )
        .expect("descriptor formats");
    }
    writeln!(
        descriptor,
        "  - {{ id: workspace-manifest, path: jacques.yaml, sha256: {} }}",
        sha256_hex(manifest.as_bytes())
    )
    .expect("descriptor formats");
    fs::write(root.join("evidence.yaml"), &descriptor).expect("descriptor should write");
    let workspace = ReadOnlyWorkspace::open(&root).expect("workspace should open");
    let result = resolve_review_evidence(&workspace, "evidence.yaml");
    assert_eq!(result.outcome, "valid", "{:#?}", result.diagnostics);
    assert_eq!(
        result.schema_version,
        "jacques-review-evidence-resolution/v2"
    );
    assert_eq!(
        result
            .policy_deviations
            .expect("v2 policy deviations")
            .items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["allow-runtime-css-in-js", "allow-sx-props"]
    );

    let bad = descriptor.replace(
        &sha256_hex(manifest.as_bytes()),
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    );
    fs::write(root.join("evidence.yaml"), bad).expect("bad descriptor should write");
    let failure = resolve_review_evidence(&workspace, "evidence.yaml");
    assert_eq!(failure.outcome, "invalid");
    assert!(failure.policy_deviations.is_none());

    let legacy_bundle =
        include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml");
    fs::write(root.join("review-bundle.yaml"), legacy_bundle).expect("legacy bundle should write");
    let mut legacy_descriptor = format!(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: {{ id: strategy-results-review, path: review-bundle.yaml, sha256: {} }}\nmaterials:\n",
        sha256_hex(legacy_bundle.as_bytes())
    );
    for (id, path) in material_paths {
        let contents = if id == "packet" {
            include_str!("../../../fixtures/minimal/ui-change-packet-strategy-results.yaml")
                .as_bytes()
        } else {
            b"review material\n"
        };
        writeln!(
            legacy_descriptor,
            "  - {{ id: {id}, path: {path}, sha256: {} }}",
            sha256_hex(contents)
        )
        .expect("legacy descriptor formats");
    }
    fs::write(root.join("evidence.yaml"), legacy_descriptor)
        .expect("legacy descriptor should write");
    let legacy = resolve_review_evidence(&workspace, "evidence.yaml");
    assert_eq!(legacy.outcome, "valid", "{:#?}", legacy.diagnostics);
    assert_eq!(
        legacy.schema_version,
        "jacques-review-evidence-resolution/v1"
    );
    assert!(legacy.policy_deviations.is_none());
    remove_temporary_directory(&root);
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write_provider_catalog(root: &Path, providers: &[CatalogProviderFixture<'_>]) -> PathBuf {
    let mut catalog =
        "schemaVersion: 1\nkind: jacques-skill-provider-catalog\nproviders:\n".to_owned();
    for provider in providers {
        let directory = root.join(format!("providers/{}-{}", provider.source, provider.skill));
        fs::create_dir_all(&directory).expect("provider directory");
        let skill_source = format!("# {}\nprivate-catalog-skill-body\n", provider.title);
        let descriptor_source = format!(
            "schemaVersion: 1\nskill: {}\nprovides:\n  - review.novice-usability\nmutatesRepository: {}\nsupportedHosts:\n  - {}\nx-sentinel: private-catalog-descriptor-value\n",
            provider.skill, provider.mutates_repository, provider.host
        );
        let skill_path = format!("providers/{}-{}/SKILL.md", provider.source, provider.skill);
        let descriptor_path = format!(
            "providers/{}-{}/jacques-skill.yaml",
            provider.source, provider.skill
        );
        let skill_digest = format!("{:x}", Sha256::digest(skill_source.as_bytes()));
        let descriptor_digest = format!("{:x}", Sha256::digest(descriptor_source.as_bytes()));
        fs::write(directory.join("SKILL.md"), &skill_source).expect("catalog skill source");
        fs::write(directory.join("jacques-skill.yaml"), &descriptor_source)
            .expect("catalog descriptor source");
        writeln!(
            catalog,
            "  - source: {}\n    skill: {}\n    skillPath: {}\n    skillSha256: {}\n    descriptorPath: {}\n    descriptorSha256: {}",
            provider.source,
            provider.skill,
            skill_path,
            skill_digest,
            descriptor_path,
            descriptor_digest,
        )
        .expect("catalog formatting");
    }
    let path = root.join("catalog.yaml");
    fs::write(&path, catalog).expect("catalog source");
    path
}

fn temporary_directory(label: &str) -> PathBuf {
    let sequence = TEST_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "jacques-runtime-{label}-{}-{sequence}",
        std::process::id()
    ))
}

fn remove_temporary_directory(path: &PathBuf) {
    if path.exists() {
        fs::remove_dir_all(path).expect("temporary fixture should remove");
    }
}
