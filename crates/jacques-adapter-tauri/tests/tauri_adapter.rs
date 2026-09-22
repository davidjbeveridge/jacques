use std::{fs, path::PathBuf};

use jacques_adapter_api::{AdapterCapability, SurfaceFamily, validate_descriptor};
use jacques_adapter_tauri::{
    ArtifactPurpose, CAPTURE_PLAN_PATH, CONFIG_PATH, TEST_PLAN_PATH, WorkspaceSnapshot, descriptor,
    detect, inspect, plan, validate_static_structure,
};

fn fixture_snapshot() -> WorkspaceSnapshot {
    let root = fixture_root();
    WorkspaceSnapshot::new([CONFIG_PATH].into_iter().map(|path| {
        (
            path.to_owned(),
            fs::read_to_string(root.join(path)).expect("fixture source"),
        )
    }))
    .expect("safe fixture")
}

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/tauri-react-static")
}

#[test]
fn descriptor_declares_static_tauri_only() {
    let descriptor = descriptor();
    validate_descriptor(&descriptor).expect("valid descriptor");
    assert_eq!(descriptor.surfaces, vec![SurfaceFamily::Tauri]);
    assert!(
        descriptor
            .capabilities
            .contains(&AdapterCapability::Inspect)
    );
    assert!(
        descriptor
            .capabilities
            .contains(&AdapterCapability::ValidateStaticStructure)
    );
    assert!(
        !descriptor
            .capabilities
            .contains(&AdapterCapability::InstallDevBridge)
    );
    assert!(
        descriptor
            .capabilities
            .contains(&AdapterCapability::CapturePlan)
    );
    assert!(
        descriptor
            .capabilities
            .contains(&AdapterCapability::TestPlan)
    );
    assert!(descriptor.required_executables.is_empty());
    assert!(descriptor.paths.write.is_empty());
    assert_eq!(descriptor.paths.read.len(), 1);
    assert_eq!(descriptor.paths.read[0].as_str(), CONFIG_PATH);
}

#[test]
fn plan_produces_repeatable_in_memory_capture_and_test_artifacts() {
    let first = plan(&fixture_snapshot()).expect("plan");
    let second = plan(&fixture_snapshot()).expect("repeat plan");
    assert_eq!(first, second);
    assert_eq!(first.artifacts.len(), 2);

    let capture = first
        .artifacts
        .iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::CapturePlan)
        .expect("capture plan");
    assert_eq!(capture.path.as_str(), CAPTURE_PLAN_PATH);
    let capture_json: serde_json::Value =
        serde_json::from_str(&capture.contents).expect("capture plan JSON");
    assert_eq!(capture_json["kind"], "jacques-tauri-capture-plan");
    assert_eq!(capture_json["configPath"], CONFIG_PATH);
    assert_eq!(capture_json["execution"], "plan-only");
    assert_eq!(capture_json["windowCount"], 1);
    assert!(capture.sha256.starts_with("sha256:"));
    assert_eq!(capture.sha256.len(), 71);

    let test = first
        .artifacts
        .iter()
        .find(|artifact| artifact.purpose == ArtifactPurpose::TestPlan)
        .expect("test plan");
    assert_eq!(test.path.as_str(), TEST_PLAN_PATH);
    let test_json: serde_json::Value =
        serde_json::from_str(&test.contents).expect("test plan JSON");
    assert_eq!(test_json["kind"], "jacques-tauri-test-plan");
    assert_eq!(test_json["buildInvocation"], "plan-only");
    assert_eq!(test_json["configSha256"], capture_json["configSha256"]);
}

#[test]
fn plan_binds_artifact_digests_to_the_exact_configuration_bytes() {
    let original = fixture_snapshot();
    let original_plan = plan(&original).expect("original plan");
    let mutated_source = original
        .get(CONFIG_PATH)
        .expect("fixture config")
        .replace("\"version\": \"0.0.0\"", "\"version\": \"0.0.1\"");
    let mutated = WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), mutated_source)])
        .expect("mutated snapshot");
    let mutated_plan = plan(&mutated).expect("mutated plan");

    assert_eq!(original_plan.inspection, mutated_plan.inspection);
    for (before, after) in original_plan.artifacts.iter().zip(&mutated_plan.artifacts) {
        assert_ne!(before.sha256, after.sha256);
        let before_json: serde_json::Value = serde_json::from_str(&before.contents).expect("JSON");
        let after_json: serde_json::Value = serde_json::from_str(&after.contents).expect("JSON");
        assert_ne!(before_json["configSha256"], after_json["configSha256"]);
    }
}

#[test]
fn plan_refuses_invalid_or_unsafe_configuration_before_artifact_generation() {
    for (frontend_dist, dev_url, expected) in [
        ("../../dist", "http://127.0.0.1:5173", "JACQUES-TAURI-006"),
        ("dist", "https://example.com:5173", "JACQUES-TAURI-007"),
    ] {
        let source = format!(
            r#"{{"$schema":"https://schema.tauri.app/config/2","productName":"x","identifier":"x","build":{{"frontendDist":"{frontend_dist}","devUrl":"{dev_url}"}},"app":{{"windows":[{{}}]}}}}"#
        );
        let snapshot =
            WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), source)]).expect("snapshot");
        assert_eq!(
            plan(&snapshot).expect_err("unsafe config must fail").code,
            expected
        );
    }
}

#[test]
fn fixture_has_deterministic_declared_shell_inspection() {
    let first = inspect(&fixture_snapshot()).expect("static inspection");
    let second = inspect(&fixture_snapshot()).expect("repeat static inspection");
    assert_eq!(first, second);
    assert_eq!(first.product_name, "JACQUES Tauri React Static Fixture");
    assert_eq!(first.identifier, "com.example.jacques.tauri.fixture");
    assert_eq!(first.frontend_dist, "dist");
    assert_eq!(first.dev_url.as_deref(), Some("http://127.0.0.1:5173"));
    assert_eq!(first.window_count, 1);
    validate_static_structure(&fixture_snapshot()).expect("valid static structure");
    assert_eq!(detect(&fixture_snapshot()).expect("detect"), first);
}

#[test]
fn inspection_rejects_unsafe_frontend_paths_and_nonlocal_dev_urls() {
    for (frontend_dist, dev_url, expected) in [
        ("../../dist", "http://127.0.0.1:5173", "JACQUES-TAURI-006"),
        ("..", "http://127.0.0.1:5173", "JACQUES-TAURI-006"),
        ("src/../..", "http://127.0.0.1:5173", "JACQUES-TAURI-006"),
        ("/dist", "http://127.0.0.1:5173", "JACQUES-TAURI-006"),
        ("dist", "https://example.com:5173", "JACQUES-TAURI-007"),
        ("dist", "http://localhost:0", "JACQUES-TAURI-007"),
        (
            "dist",
            "http://localhost:5173/../admin",
            "JACQUES-TAURI-007",
        ),
        (
            "dist",
            "http://localhost:5173/%2e%2e/admin",
            "JACQUES-TAURI-007",
        ),
        ("dist", "http://localhost:5173/a//b", "JACQUES-TAURI-007"),
    ] {
        let source = format!(
            r#"{{"$schema":"https://schema.tauri.app/config/2","productName":"x","identifier":"x","build":{{"frontendDist":"{frontend_dist}","devUrl":"{dev_url}"}},"app":{{"windows":[{{}}]}}}}"#
        );
        let snapshot =
            WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), source)]).expect("snapshot");
        assert_eq!(
            inspect(&snapshot).expect_err("invalid configuration").code,
            expected
        );
    }
}

#[test]
fn frontend_dist_is_resolved_relative_to_src_tauri_without_escaping_workspace() {
    let source = r#"{"$schema":"https://schema.tauri.app/config/2","productName":"x","identifier":"x","build":{"frontendDist":"../dist","devUrl":"http://localhost:5173"},"app":{"windows":[{}]}}"#;
    let snapshot =
        WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), source.to_owned())]).expect("snapshot");
    assert_eq!(
        inspect(&snapshot).expect("valid config").frontend_dist,
        "dist"
    );

    let source = r#"{"$schema":"https://schema.tauri.app/config/2","productName":"x","identifier":"x","build":{"frontendDist":"dist","devUrl":"http://localhost:5173"},"app":{"windows":[{}]}}"#;
    let snapshot =
        WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), source.to_owned())]).expect("snapshot");
    assert_eq!(
        inspect(&snapshot).expect("valid config").frontend_dist,
        "src-tauri/dist"
    );
}

#[test]
fn inspection_rejects_non_v2_configuration() {
    let snapshot = WorkspaceSnapshot::new([(CONFIG_PATH.to_owned(), r#"{"$schema":"https://schema.tauri.app/config/1","productName":"x","identifier":"x","build":{"frontendDist":"../dist"},"app":{"windows":[{}]}}"#.to_owned())]).expect("snapshot");
    assert_eq!(
        inspect(&snapshot).expect_err("v1 must fail").code,
        "JACQUES-TAURI-004"
    );
}

#[test]
fn checked_in_fixture_pins_native_build_menu_and_webview_bridge_inputs() {
    let root = fixture_root();
    for path in [
        "package-lock.json",
        "index.html",
        "vite.config.js",
        "src/App.jsx",
        "src/styles.css",
        "src-tauri/Cargo.toml",
        "src-tauri/Cargo.lock",
        "src-tauri/build.rs",
        "src-tauri/src/main.rs",
        "src-tauri/capabilities/default.json",
        "src-tauri/icons/icon.svg",
        "src-tauri/icons/icon.png",
    ] {
        assert!(
            root.join(path).is_file(),
            "fixture input must exist: {path}"
        );
    }

    let package: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join("package.json")).expect("fixture package"),
    )
    .expect("valid fixture package JSON");
    assert_eq!(
        package["devDependencies"]["@tauri-apps/cli"].as_str(),
        Some("2.11.4")
    );
    assert_eq!(
        package["dependencies"]["@tauri-apps/api"].as_str(),
        Some("2.11.1")
    );
    assert_eq!(package["scripts"]["build"].as_str(), Some("vite build"));

    let frontend = fs::read_to_string(root.join("src/App.jsx")).expect("fixture frontend");
    assert!(frontend.contains("@tauri-apps/api/core"));
    assert!(frontend.contains("invoke('record_webview_action')"));
    assert!(frontend.contains("invoke('record_input_retention'"));
    assert!(frontend.contains("id=\"jacques-tauri-webview-activate\""));
    assert!(frontend.contains("aria-label=\"Activate Tauri bridge\""));
    assert!(frontend.contains("Bridge status:"));

    let cargo =
        fs::read_to_string(root.join("src-tauri/Cargo.toml")).expect("fixture Cargo manifest");
    assert!(cargo.contains("tauri = { version = \"=2.11.5\", features = [] }"));
    assert!(cargo.contains("tauri-build = \"=2.6.3\""));

    let configuration: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join(CONFIG_PATH)).expect("fixture configuration"),
    )
    .expect("valid fixture configuration JSON");
    assert_eq!(
        configuration["build"]["beforeBuildCommand"].as_str(),
        Some("npm run build")
    );
    assert_eq!(
        configuration["build"]["beforeDevCommand"].as_str(),
        Some("npm run dev -- --host 127.0.0.1 --port 5173 --strictPort")
    );
    assert_eq!(
        configuration["app"]["security"]["csp"]["default-src"].as_str(),
        Some("'self' asset:")
    );
    assert_eq!(configuration["bundle"]["active"].as_bool(), Some(false));

    let capability: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(root.join("src-tauri/capabilities/default.json"))
            .expect("fixture capability"),
    )
    .expect("valid fixture capability JSON");
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
    assert_eq!(
        capability["permissions"],
        serde_json::json!(["core:default"])
    );

    let main =
        fs::read_to_string(root.join("src-tauri/src/main.rs")).expect("fixture native source");
    assert!(main.contains("About JACQUES Fixture"));
    assert!(main.contains("native menu active"));
    assert!(main.contains("#[tauri::command]"));
    assert!(main.contains("fn record_webview_action"));
    assert!(main.contains("JACQUES Tauri React Fixture — webview action active"));
    assert!(main.contains("Native bridge acknowledged"));
    assert!(main.contains("fn record_input_retention"));
    assert!(main.contains("uncontrolled input retained"));
    assert!(main.contains("SET_PERSISTED_INPUT_MENU_ID"));
    assert!(main.contains("Set persisted input"));
    assert!(main.contains("window.eval("));
    assert!(main.contains("tauri::generate_handler!["));
    assert!(main.contains("record_input_retention,"));
    assert!(main.contains("record_webview_action"));
    let icon = fs::read(root.join("src-tauri/icons/icon.png")).expect("fixture PNG icon");
    assert!(icon.starts_with(b"\x89PNG\r\n\x1a\n"));
}
