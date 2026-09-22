use std::fs;

use jacques_adapter_api::{ResolvedPresentationInput, ResolvedPresentationValue};
use jacques_adapter_native::{
    ArtifactPurpose, NativeFramework, WorkspaceSnapshot, descriptor, plan,
};
use jacques_core::validate_presentation_registry_yaml;

fn registry() -> jacques_core::PresentationRegistry {
    validate_presentation_registry_yaml(
        r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: fixture
version: 1.0.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.text
    type: color
    values:
      light: "#102030"
"##,
    )
    .registry
    .expect("registry")
}

fn registry_with_variables(variables: &str) -> jacques_core::PresentationRegistry {
    validate_presentation_registry_yaml(&format!(
        "schemaVersion: '1.0'\nkind: jacques-presentation-registry\nid: fixture\nversion: 1.0.0\ndefaultMode: light\nmodes:\n  - id: light\nvariables:\n{variables}"
    ))
    .registry
    .expect("registry")
}

fn resolved_input() -> ResolvedPresentationInput {
    ResolvedPresentationInput::new(
        "ios",
        "compact_profile",
        "dark",
        vec![
            ResolvedPresentationValue {
                variable_id: "accent.color".to_owned(),
                value: "#102030".to_owned(),
            },
            ResolvedPresentationValue {
                variable_id: "ui_title".to_owned(),
                value: "A \"title\"".to_owned(),
            },
        ],
    )
    .expect("resolved input")
}

#[test]
fn projects_resolved_input_deterministically_with_mode_profile_receipt() {
    let input = resolved_input();
    let swift =
        jacques_adapter_native::project_resolved_presentation(&input, NativeFramework::SwiftUi)
            .expect("SwiftUI projection");
    assert_eq!(
        swift,
        jacques_adapter_native::project_resolved_presentation(&input, NativeFramework::SwiftUi)
            .expect("repeat")
    );
    assert!(
        swift
            .bindings
            .contains("JACQUES_ACCENT_COLOR = \"#102030\"")
    );
    assert!(
        swift
            .bindings
            .contains("JACQUES_UI_TITLE = \"A \\\"title\\\"\"")
    );
    assert_eq!(
        swift.receipt.schema_version,
        "jacques-native-presentation-projection/v1"
    );
    assert_eq!(swift.receipt.surface_id, "ios");
    assert_eq!(swift.receipt.capability_profile_id, "compact_profile");
    assert_eq!(swift.receipt.mode_id, "dark");
    assert_eq!(
        swift.receipt.sha256,
        input.receipt().expect("input receipt").sha256
    );

    let compose =
        jacques_adapter_native::project_resolved_presentation(&input, NativeFramework::Compose)
            .expect("Compose projection");
    assert!(
        compose
            .bindings
            .contains("const val JACQUES_ACCENT_COLOR = \"#102030\"")
    );
    assert_eq!(compose.receipt, swift.receipt);
}

#[test]
fn resolved_projection_rejects_invalid_and_colliding_native_identifiers() {
    let mut invalid = resolved_input();
    invalid.values.reverse();
    assert!(
        jacques_adapter_native::project_resolved_presentation(&invalid, NativeFramework::SwiftUi)
            .is_err()
    );

    let collision = ResolvedPresentationInput::new(
        "ios",
        "compact",
        "dark",
        vec![
            ResolvedPresentationValue {
                variable_id: "color-a".to_owned(),
                value: "one".to_owned(),
            },
            ResolvedPresentationValue {
                variable_id: "color.a".to_owned(),
                value: "two".to_owned(),
            },
        ],
    )
    .expect("adapter API allows distinct semantic IDs");
    let error =
        jacques_adapter_native::project_resolved_presentation(&collision, NativeFramework::SwiftUi)
            .expect_err("native identifier collision must be rejected");
    assert_eq!(error.code, "JACQUES-NATIVE-006");
}

fn fixture(name: &str, paths: &[&str]) -> WorkspaceSnapshot {
    let root = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    WorkspaceSnapshot::new(paths.iter().map(|path| {
        (
            (*path).to_owned(),
            fs::read_to_string(format!("{root}/{path}")).expect("fixture"),
        )
    }))
    .expect("safe")
}

const COMPOSE_FIXTURE_PATHS: &[&str] = &[
    "build.gradle.kts",
    "settings.gradle.kts",
    "app/build.gradle.kts",
    "app/src/main/AndroidManifest.xml",
    "app/src/main/java/example/AccountCard.kt",
    "app/src/main/java/example/MainActivity.kt",
    "app/src/main/java/jacques/JACQUESGeneratedPresentation.kt",
    "app/src/main/java/jacques/JACQUESDevBridge.kt",
    "app/src/main/java/jacques/JACQUESFixturePlan.kt",
    ".jacques/plans/compose-preview-plan.json",
    ".jacques/plans/compose-test-plan.json",
];

fn compose_fixture_with_replacement(path: &str, replacement: &str) -> WorkspaceSnapshot {
    let root = format!("{}/../../fixtures/compose", env!("CARGO_MANIFEST_DIR"));
    WorkspaceSnapshot::new(COMPOSE_FIXTURE_PATHS.iter().map(|fixture_path| {
        let contents = if *fixture_path == path {
            replacement.to_owned()
        } else {
            fs::read_to_string(format!("{root}/{fixture_path}")).expect("fixture")
        };
        ((*fixture_path).to_owned(), contents)
    }))
    .expect("safe")
}

#[test]
fn plans_swiftui_from_explicit_evidence() {
    let snapshot = fixture("swiftui", &["Package.swift", "Sources/AccountCard.swift"]);
    let first = plan(&snapshot, &registry(), NativeFramework::SwiftUi).expect("plan");
    assert_eq!(first.components[0].id, "AccountCard");
    assert_eq!(
        first,
        plan(&snapshot, &registry(), NativeFramework::SwiftUi).expect("repeat")
    );
    assert!(!first.is_installation_idempotent(&snapshot));
    assert!(
        first
            .artifacts
            .iter()
            .any(|a| a.contents.contains("not-implemented"))
    );
}

#[test]
fn checked_in_swiftui_fixture_matches_adapter_projection() {
    let snapshot = fixture(
        "swiftui",
        &[
            "Package.swift",
            "Sources/AccountCard.swift",
            "Sources/JACQUESGeneratedPresentation.swift",
            "Sources/JACQUESDevBridge.swift",
            "Sources/JACQUESFixturePlan.swift",
            ".jacques/plans/swiftui-preview-plan.json",
            ".jacques/plans/swiftui-test-plan.json",
        ],
    );
    let output = plan(&snapshot, &registry(), NativeFramework::SwiftUi).expect("plan");
    assert!(output.validation.is_valid(), "{:?}", output.validation);
    for artifact in &output.artifacts {
        assert_eq!(
            snapshot.get(artifact.path.as_str()),
            Some(artifact.contents.as_str()),
            "stale projection: {}",
            artifact.path
        );
    }
    assert!(output.is_installation_idempotent(&snapshot));
    assert_eq!(
        output
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect::<Vec<_>>(),
        ["AccountCard"]
    );
}

#[test]
fn checked_in_swiftui_fixture_has_runnable_macos_host_and_verification() {
    let root = format!("{}/../../fixtures/swiftui", env!("CARGO_MANIFEST_DIR"));
    let package = fs::read_to_string(format!("{root}/Package.swift")).expect("package");
    let app =
        fs::read_to_string(format!("{root}/App/JACQUESSwiftUIFixtureApp.swift")).expect("app");
    let verification = fs::read_to_string(format!(
        "{root}/Verification/JACQUESSwiftUIFixtureVerification.swift"
    ))
    .expect("verification");
    let card = fs::read_to_string(format!("{root}/Sources/AccountCard.swift")).expect("card");
    let presentation =
        fs::read_to_string(format!("{root}/Sources/JACQUESGeneratedPresentation.swift"))
            .expect("presentation");
    let bridge =
        fs::read_to_string(format!("{root}/Sources/JACQUESDevBridge.swift")).expect("bridge");
    let fixture =
        fs::read_to_string(format!("{root}/Sources/JACQUESFixturePlan.swift")).expect("fixture");

    for required in [
        ".library(name: \"JACQUESSwiftUIFixture\"",
        ".executable(name: \"JACQUESSwiftUIFixtureApp\"",
        "name: \"JACQUESSwiftUIFixtureApp\"",
        "path: \"App\"",
        "name: \"JACQUESSwiftUIFixtureVerification\"",
        "path: \"Verification\"",
    ] {
        assert!(package.contains(required), "package is missing {required}");
    }
    for required in [
        "@main",
        "WindowGroup(\"JACQUES SwiftUI Fixture\")",
        "JACQUESFixtureHost",
        "AccountCard()",
        "JACQUESDevBridge.metadata",
        "Button(candidate.actionTitle)",
        ".accessibilityIdentifier(\"jacques-swiftui-state-\\(candidate.rawValue)\")",
        ".accessibilityLabel(candidate.actionTitle)",
        "jacques-swiftui-inspection-output",
    ] {
        assert!(app.contains(required), "app host is missing {required}");
    }
    for required in [
        "JACQUESPresentationValues()",
        "JACQUESDevBridge.metadata",
        "JACQUESFixtureState.loading.rawValue",
        "swiftui fixture verification passed",
    ] {
        assert!(
            verification.contains(required),
            "verification executable is missing {required}"
        );
    }
    assert!(card.contains("public struct AccountCard: View"));
    assert!(presentation.contains("public struct JACQUESPresentationValues: Equatable, Sendable"));
    assert!(bridge.contains("public struct JACQUESInspectionMetadata: Equatable"));
    assert!(fixture.contains("public struct JACQUESFixtureHost<Content: View>: View"));
}

#[test]
fn swiftui_projection_contract_rejects_placeholder_environment_bridge_and_fixture() {
    let snapshot = WorkspaceSnapshot::new([
        ("Package.swift".to_owned(), "import SwiftUI".to_owned()),
        (
            "Sources/AccountCard.swift".to_owned(),
            "import SwiftUI\nstruct AccountCard: View { var body: some View { Text(\"card\") } }"
                .to_owned(),
        ),
        (
            "Sources/JACQUESGeneratedPresentation.swift".to_owned(),
            "enum JACQUESPresentation {}".to_owned(),
        ),
        (
            "Sources/JACQUESDevBridge.swift".to_owned(),
            "enum JACQUESDevBridge {}".to_owned(),
        ),
        (
            "Sources/JACQUESFixturePlan.swift".to_owned(),
            "enum JACQUESFixtureState {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::SwiftUi).expect("plan");
    let codes = output
        .validation
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-NATIVE-113"));
    assert!(codes.contains(&"JACQUES-NATIVE-114"));
    assert!(codes.contains(&"JACQUES-NATIVE-115"));
}

#[test]
fn swiftui_indexes_direct_view_protocols_but_not_similarly_named_protocols() {
    let snapshot = WorkspaceSnapshot::new([
        ("Package.swift".to_owned(), "import SwiftUI".to_owned()),
        (
            "Sources/Views.swift".to_owned(),
            "struct AccountViewModel: View {}\nstruct AccountCard: View {}\nstruct State: ViewModelProtocol {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan(&snapshot, &registry(), NativeFramework::SwiftUi)
            .expect("plan")
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect::<Vec<_>>(),
        ["AccountCard", "AccountViewModel"]
    );
}

#[test]
fn plans_compose_from_explicit_evidence() {
    let snapshot = fixture(
        "compose",
        &[
            "build.gradle.kts",
            "app/src/main/java/example/AccountCard.kt",
        ],
    );
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    assert_eq!(output.components[0].id, "AccountCard");
    assert!(
        output
            .artifacts
            .iter()
            .any(|a| a.path.as_str().ends_with("compose-test-plan.json"))
    );
}

#[test]
fn checked_in_compose_fixture_matches_every_generated_projection() {
    let snapshot = fixture("compose", COMPOSE_FIXTURE_PATHS);
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    assert!(output.validation.is_valid(), "{:?}", output.validation);
    for artifact in output.artifacts.iter().filter(|artifact| {
        matches!(
            artifact.purpose,
            ArtifactPurpose::PresentationBindings
                | ArtifactPurpose::DevBridge
                | ArtifactPurpose::FixturePlan
        )
    }) {
        assert_eq!(
            snapshot.get(artifact.path.as_str()),
            Some(artifact.contents.as_str()),
            "stale projection: {}",
            artifact.path
        );
    }
    assert!(output.is_installation_idempotent(&snapshot));
}

#[test]
fn compose_static_contract_rejects_missing_typed_fixture_state_tags() {
    let path = "app/src/main/java/jacques/JACQUESFixturePlan.kt";
    let source = fs::read_to_string(format!(
        "{}/../../fixtures/compose/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
    .replace("val testTag: String,\n", "");
    let output = plan(
        &compose_fixture_with_replacement(path, &source),
        &registry(),
        NativeFramework::Compose,
    )
    .expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-116")
    );
}

#[test]
fn compose_static_contract_rejects_missing_card_state_semantics() {
    let path = "app/src/main/java/example/AccountCard.kt";
    let source = fs::read_to_string(format!(
        "{}/../../fixtures/compose/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
    .replace(".testTag(state.testTag)", ".testTag(\"account-card\")");
    let output = plan(
        &compose_fixture_with_replacement(path, &source),
        &registry(),
        NativeFramework::Compose,
    )
    .expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-117")
    );
}

#[test]
fn compose_static_contract_rejects_non_equivalent_state_mapping() {
    let path = "app/src/main/java/example/MainActivity.kt";
    let source = fs::read_to_string(format!(
        "{}/../../fixtures/compose/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
    .replace(
        "JACQUESFixtureState.Error -> AccountCardState.Error",
        "JACQUESFixtureState.Error -> AccountCardState.Empty",
    );
    let output = plan(
        &compose_fixture_with_replacement(path, &source),
        &registry(),
        NativeFramework::Compose,
    )
    .expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-118")
    );
}

#[test]
fn compose_projection_contract_rejects_placeholder_bindings() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "build.gradle.kts".to_owned(),
            "plugins { id(\"com.android.application\") }".to_owned(),
        ),
        (
            "app/src/main/java/example/AccountCard.kt".to_owned(),
            "package example\nimport androidx.compose.runtime.Composable\n@Composable\nfun AccountCard() {}".to_owned(),
        ),
        (
            "app/src/main/java/jacques/JACQUESGeneratedPresentation.kt".to_owned(),
            "object JACQUESPresentation {}".to_owned(),
        ),
        (
            "app/src/main/java/jacques/JACQUESDevBridge.kt".to_owned(),
            "object JACQUESDevBridge {}".to_owned(),
        ),
        (
            "app/src/main/java/jacques/JACQUESFixturePlan.kt".to_owned(),
            "package jacques".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    let codes = output
        .validation
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-NATIVE-106"));
    assert!(codes.contains(&"JACQUES-NATIVE-107"));
    assert!(codes.contains(&"JACQUES-NATIVE-108"));
    assert!(codes.contains(&"JACQUES-NATIVE-109"));
}

#[test]
fn compose_static_contract_rejects_an_android_module_without_compose_compiler_setup() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "build.gradle.kts".to_owned(),
            "plugins { id(\"org.jetbrains.kotlin.android\") version \"2.1.21\" apply false }".to_owned(),
        ),
        (
            "app/build.gradle.kts".to_owned(),
            "plugins { id(\"org.jetbrains.kotlin.android\") }".to_owned(),
        ),
        (
            "app/src/main/java/example/AccountCard.kt".to_owned(),
            "package example\nimport androidx.compose.runtime.Composable\n@Composable\nfun AccountCard() {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-109")
    );
}

#[test]
fn compose_static_contract_accepts_any_matching_kotlin_and_compiler_plugin_versions() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "build.gradle.kts".to_owned(),
            "plugins {\n  id(\"org.jetbrains.kotlin.android\") version \"2.2.0\" apply false\n  id(\"org.jetbrains.kotlin.plugin.compose\") version \"2.2.0\" apply false\n}".to_owned(),
        ),
        (
            "app/build.gradle.kts".to_owned(),
            "plugins {\n  id(\"com.android.application\")\n  id(\"org.jetbrains.kotlin.plugin.compose\")\n}\nandroid { buildFeatures { compose = true } }".to_owned(),
        ),
        (
            "app/src/main/java/example/AccountCard.kt".to_owned(),
            "package example\nimport androidx.compose.runtime.Composable\n@Composable\nfun AccountCard() {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    assert!(
        !output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-109")
    );
}

#[test]
fn compose_static_contract_rejects_mismatched_kotlin_and_compiler_plugin_versions() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "build.gradle.kts".to_owned(),
            "plugins {\n  id(\"org.jetbrains.kotlin.android\") version \"2.2.0\" apply false\n  id(\"org.jetbrains.kotlin.plugin.compose\") version \"2.1.21\" apply false\n}".to_owned(),
        ),
        (
            "app/src/main/java/example/AccountCard.kt".to_owned(),
            "package example\nimport androidx.compose.runtime.Composable\n@Composable\nfun AccountCard() {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == "JACQUES-NATIVE-109")
    );
}

#[test]
fn compose_static_contract_rejects_missing_launcher_and_fixture_wiring() {
    let snapshot = WorkspaceSnapshot::new([
        (
            "build.gradle.kts".to_owned(),
            "plugins {\n  id(\"org.jetbrains.kotlin.android\") version \"2.1.21\" apply false\n  id(\"org.jetbrains.kotlin.plugin.compose\") version \"2.1.21\" apply false\n}".to_owned(),
        ),
        (
            "app/build.gradle.kts".to_owned(),
            "plugins {\n  id(\"com.android.application\")\n  id(\"org.jetbrains.kotlin.plugin.compose\")\n}\nandroid { buildFeatures { compose = true } }".to_owned(),
        ),
        (
            "app/src/main/AndroidManifest.xml".to_owned(),
            "<manifest><application /></manifest>".to_owned(),
        ),
        (
            "app/src/main/java/example/AccountCard.kt".to_owned(),
            "package example\nimport androidx.compose.runtime.Composable\n@Composable\nfun AccountCard() {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::Compose).expect("plan");
    let codes = output
        .validation
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<Vec<_>>();
    assert!(codes.contains(&"JACQUES-NATIVE-111"));
    assert!(codes.contains(&"JACQUES-NATIVE-112"));
}

#[test]
fn rejects_unsafe_or_ambiguous_inputs() {
    assert!(WorkspaceSnapshot::new([("../outside.swift".to_owned(), String::new())]).is_err());
    let snapshot = WorkspaceSnapshot::new([
        ("Package.swift".to_owned(), "// no framework".to_owned()),
        ("Sources/App.swift".to_owned(), "struct App {}".to_owned()),
    ])
    .expect("snapshot");
    assert_eq!(
        plan(&snapshot, &registry(), NativeFramework::SwiftUi)
            .expect_err("unsupported")
            .code,
        "JACQUES-NATIVE-003"
    );
}

#[test]
fn reports_stale_projection_and_valid_descriptors() {
    let snapshot = WorkspaceSnapshot::new([
        ("Package.swift".to_owned(), "import SwiftUI".to_owned()),
        (
            "Sources/Card.swift".to_owned(),
            "import SwiftUI\nstruct Card: View {}".to_owned(),
        ),
        (
            "Sources/JACQUESGeneratedPresentation.swift".to_owned(),
            "stale".to_owned(),
        ),
    ])
    .expect("snapshot");
    let output = plan(&snapshot, &registry(), NativeFramework::SwiftUi).expect("plan");
    assert!(
        output
            .validation
            .diagnostics()
            .iter()
            .any(|d| d.code == "JACQUES-NATIVE-105")
    );
    jacques_adapter_api::validate_descriptor(&descriptor(NativeFramework::SwiftUi))
        .expect("swift descriptor");
    jacques_adapter_api::validate_descriptor(&descriptor(NativeFramework::Compose))
        .expect("compose descriptor");
}

#[test]
fn serializes_native_literals_and_rejects_normalized_identifier_collisions() {
    let snapshot = fixture("swiftui", &["Package.swift", "Sources/AccountCard.swift"]);
    let safe = registry_with_variables(
        "  - id: color.text\n    type: color\n    values:\n      light: 'say \"hi\" $value'\n",
    );
    let swift = plan(&snapshot, &safe, NativeFramework::SwiftUi).expect("swift plan");
    let bindings = swift
        .artifacts
        .iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::PresentationBindings)
        .expect("bindings");
    assert!(
        bindings
            .contents
            .contains("static let JACQUES_COLOR_TEXT = \"say \\\"hi\\\" $value\"")
    );

    let compose = plan(
        &fixture(
            "compose",
            &[
                "build.gradle.kts",
                "app/src/main/java/example/AccountCard.kt",
            ],
        ),
        &safe,
        NativeFramework::Compose,
    )
    .expect("compose plan");
    let bindings = compose
        .artifacts
        .iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::PresentationBindings)
        .expect("bindings");
    assert!(
        bindings
            .contents
            .contains("const val JACQUES_COLOR_TEXT = \"say \\\"hi\\\" \\$value\"")
    );

    let collision = registry_with_variables(
        "  - id: color.text\n    type: color\n    values:\n      light: '#102030'\n  - id: color-text\n    type: color\n    values:\n      light: '#405060'\n",
    );
    assert_eq!(
        plan(&snapshot, &collision, NativeFramework::SwiftUi)
            .expect_err("collision")
            .code,
        "JACQUES-NATIVE-006"
    );
}

#[test]
fn native_roots_require_a_slash_boundary_and_descriptors_are_framework_specific() {
    let false_swift_root = WorkspaceSnapshot::new([
        (
            "Package.swift".to_owned(),
            "// no framework marker".to_owned(),
        ),
        (
            "SourcesElse/App.swift".to_owned(),
            "import SwiftUI\nstruct App: View {}".to_owned(),
        ),
    ])
    .expect("snapshot");
    assert_eq!(
        plan(&false_swift_root, &registry(), NativeFramework::SwiftUi)
            .expect_err("not under Sources")
            .code,
        "JACQUES-NATIVE-003"
    );

    let swift = descriptor(NativeFramework::SwiftUi);
    let compose = descriptor(NativeFramework::Compose);
    assert_eq!(
        swift
            .paths
            .read
            .iter()
            .map(jacques_adapter_api::WorkspacePath::as_str)
            .collect::<Vec<_>>(),
        ["Package.swift", "Sources"]
    );
    assert!(
        !swift
            .paths
            .write
            .iter()
            .any(|path| path.as_str() == "app/src/main")
    );
    assert_eq!(
        compose
            .paths
            .read
            .iter()
            .map(jacques_adapter_api::WorkspacePath::as_str)
            .collect::<Vec<_>>(),
        [
            "app/build.gradle.kts",
            "app/src/main",
            "build.gradle.kts",
            "settings.gradle.kts",
        ]
    );
    assert!(
        !compose
            .paths
            .write
            .iter()
            .any(|path| path.as_str() == "Sources")
    );
    assert_eq!(
        compose
            .paths
            .write
            .iter()
            .map(jacques_adapter_api::WorkspacePath::as_str)
            .collect::<Vec<_>>(),
        [".jacques", "app/src/main"]
    );
}
