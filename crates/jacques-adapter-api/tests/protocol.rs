use jacques_adapter_api::{
    ADAPTER_API_SCHEMA_VERSION, AdapterDescriptor, AdapterRequest, AdapterResponse, ProtocolHello,
    RequiredExecutable, WorkspacePath, establish_session, negotiate, validate_descriptor,
    validate_request, validate_response, validate_session_request, validate_session_response,
};
use serde_json::{Map, Value, json};

const DESCRIPTOR_FIXTURE: &str = include_str!("../../../fixtures/minimal/adapter-descriptor.yaml");

fn descriptor() -> AdapterDescriptor {
    let value = yaml_serde::from_str(DESCRIPTOR_FIXTURE).expect("fixture YAML");
    serde_json::from_value(value).expect("typed descriptor")
}

fn session() -> jacques_adapter_api::AdapterSession {
    establish_session(
        &ProtocolHello {
            schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
            kind: "jacques-adapter-hello".to_owned(),
            protocol_versions: vec!["1.0.0".to_owned()],
        },
        &descriptor(),
    )
    .expect("session")
}

fn artifact_result(result_kind: &str, artifact_field: &str, path: &str) -> Value {
    let mut result = Map::new();
    result.insert("result".to_owned(), Value::String(result_kind.to_owned()));
    result.insert(
        artifact_field.to_owned(),
        json!([{"path": path, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]),
    );
    Value::Object(result)
}

#[test]
fn accepts_a_deterministic_descriptor_and_negotiates_highest_shared_revision() {
    let descriptor = descriptor();
    validate_descriptor(&descriptor).expect("valid descriptor");
    let result = negotiate(
        &ProtocolHello {
            schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
            kind: "jacques-adapter-hello".to_owned(),
            protocol_versions: vec!["0.9.0".to_owned(), "1.0.0".to_owned()],
        },
        &descriptor,
    )
    .expect("negotiation");
    assert_eq!(result.protocol_version, "1.0.0");
    assert_eq!(result.adapter.id, "jacques/react");
}

#[test]
fn rejects_paths_that_can_escape_or_reinterpret_the_workspace() {
    for path in [
        "",
        "../secrets",
        "apps/../secrets",
        "/tmp/work",
        "C:/work",
        "apps\\web",
        "apps//web",
        "apps/web/",
    ] {
        assert!(WorkspacePath::parse(path).is_err(), "{path}");
    }
    assert_eq!(
        WorkspacePath::parse("apps/web/src").unwrap().as_str(),
        "apps/web/src"
    );
}

#[test]
fn invalid_workspace_path_errors_do_not_reflect_control_text() {
    let error = WorkspacePath::parse("apps/\u{001b}[2J").expect_err("control path rejected");
    assert_eq!(error.code, "JACQUES-ADAPTER-001");
    assert!(!error.message.contains('\u{001b}'));
    assert!(!error.message.contains("apps/"));
}

#[test]
fn typed_response_validation_rejects_c0_c1_and_terminal_escape_text() {
    for outcome in [
        json!({"status":"failure","error":{"code":"failed","message":"bad\u{001b}[2J"}}),
        json!({"status":"failure","error":{"code":"failed","message":"bad","remediation":"\u{0085}bad"}}),
        json!({"status":"success","result":{"result":"inspection","surface":{"id":"web","root":"apps/web"},"facts":["\u{009b}bad"]}}),
        json!({"status":"success","result":{"result":"validation","diagnostics":[{"code":"JACQUES\u{001b}","severity":"error","message":"bad"}]}}),
        json!({"status":"success","result":{"result":"validation","diagnostics":[{"code":"JACQUES-1","severity":"error","message":"bad\u{0085}"}]}}),
    ] {
        let response: AdapterResponse = serde_json::from_value(json!({
          "schemaVersion":"1.0", "kind":"jacques-adapter-response", "requestId":"a",
          "protocolVersion":"1.0.0", "outcome": outcome
        }))
        .expect("typed response");
        assert!(validate_response(&response).is_err());
    }
}

#[test]
fn rejects_unknown_fields_and_noncanonical_descriptor_ordering() {
    let mut raw: serde_json::Value = yaml_serde::from_str(DESCRIPTOR_FIXTURE).expect("fixture");
    raw["unexpected"] = json!(true);
    assert!(serde_json::from_value::<AdapterDescriptor>(raw).is_err());

    let mut unordered_paths = descriptor();
    unordered_paths.paths.read.reverse();
    assert_eq!(
        validate_descriptor(&unordered_paths).unwrap_err().code,
        "JACQUES-ADAPTER-011"
    );

    let node = descriptor().required_executables.remove(0);
    let cargo = RequiredExecutable {
        name: "cargo".to_owned(),
        version_requirement: Some(">=1".to_owned()),
    };
    let mut unordered_executables = descriptor();
    unordered_executables.required_executables = vec![node.clone(), cargo];
    assert_eq!(
        validate_descriptor(&unordered_executables)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-011"
    );

    let mut duplicate_executables = descriptor();
    duplicate_executables.required_executables = vec![node.clone(), node];
    assert_eq!(
        validate_descriptor(&duplicate_executables)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-011"
    );
}

#[test]
fn rejects_empty_protocol_offers_and_disallows_unearned_conformance_statuses() {
    let mut empty_descriptor = descriptor();
    empty_descriptor.protocol_versions.clear();
    assert_eq!(
        validate_descriptor(&empty_descriptor).unwrap_err().code,
        "JACQUES-ADAPTER-017"
    );

    let error = negotiate(
        &ProtocolHello {
            schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
            kind: "jacques-adapter-hello".to_owned(),
            protocol_versions: vec![],
        },
        &descriptor(),
    )
    .unwrap_err();
    assert_eq!(error.code, "JACQUES-ADAPTER-017");

    let claimed = DESCRIPTOR_FIXTURE.replace("discoveryStatus: declared", "conformance: verified");
    let raw: serde_json::Value = yaml_serde::from_str(&claimed).expect("YAML");
    assert!(serde_json::from_value::<AdapterDescriptor>(raw).is_err());
}

#[test]
fn request_is_closed_and_requires_an_advertised_capability() {
    let source = json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-7",
        "protocolVersion": "1.0.0", "operation": {
          "type": "inspect", "surface": {"id": "web", "root": "apps/web"}
        }
    });
    let request: AdapterRequest = serde_json::from_value(source).expect("closed inspect request");
    validate_request(&request, &descriptor()).expect("advertised request");

    let shell = json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-7",
        "protocolVersion": "1.0.0", "operation": {"type": "shell", "command": "rm -rf /"}
    });
    assert!(serde_json::from_value::<AdapterRequest>(shell).is_err());
}

#[test]
fn response_requires_sorted_artifacts_and_never_carries_commands() {
    let valid = json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "run-7",
        "protocolVersion": "1.0.0", "outcome": {
          "status": "success", "result": {"result": "generatedArtifacts", "artifacts": [
            {"path": "apps/web/.jacques/tokens.css", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
          ]}
        }
    });
    let response: AdapterResponse = serde_json::from_value(valid).expect("valid response");
    validate_response(&response).expect("valid output");

    let invalid = json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "run-7",
        "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
          "result": "generatedArtifacts", "artifacts": [
            {"path": "apps/web/.jacques/tokens.css", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
          ], "command": "do not execute this"
        }}
    });
    assert!(serde_json::from_value::<AdapterResponse>(invalid).is_err());
}

#[test]
fn session_binds_one_negotiated_version_and_declared_request_roots() {
    let session = session();
    let mut request: AdapterRequest = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-7",
        "protocolVersion": "1.0.0", "operation": {
          "type": "inspect", "surface": {"id": "web", "root": "apps/web"}
        }
    }))
    .expect("request");
    validate_session_request(&session, &request).expect("declared read root");

    request.protocol_version = "2.0.0".to_owned();
    assert_eq!(
        validate_session_request(&session, &request)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-014"
    );

    let outside_read: AdapterRequest = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-8",
        "protocolVersion": "1.0.0", "operation": {
          "type": "inspect", "surface": {"id": "docs", "root": "docs"}
        }
    }))
    .expect("request");
    assert_eq!(
        validate_session_request(&session, &outside_read)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-018"
    );

    let outside_write: AdapterRequest = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-9",
        "protocolVersion": "1.0.0", "operation": {
          "type": "generatePresentationBindings", "profileId": "default", "outputRoot": "apps/web/src"
        }
    }))
    .expect("request");
    assert_eq!(
        validate_session_request(&session, &outside_write)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-018"
    );
}

#[test]
fn session_binds_responses_to_request_and_declared_output_roots() {
    let session = session();
    let request: AdapterRequest = serde_json::from_value(json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "run-10",
      "protocolVersion": "1.0.0", "operation": {
        "type": "generatePresentationBindings", "profileId": "default", "outputRoot": "apps/web/.jacques"
      }
    }))
    .expect("request");
    let valid: AdapterResponse = serde_json::from_value(json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "run-10",
      "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
        "result": "generatedArtifacts", "artifacts": [{"path": "apps/web/.jacques/tokens.css", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]
      }}
    }))
    .expect("response");
    validate_session_response(&session, &request, &valid).expect("bound response");

    let outside: AdapterResponse = serde_json::from_value(json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "run-10",
      "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
        "result": "generatedArtifacts", "artifacts": [{"path": "apps/web/src/tokens.css", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]
      }}
    }))
    .expect("response");
    assert_eq!(
        validate_session_response(&session, &request, &outside)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-018"
    );

    let wrong_result: AdapterResponse = serde_json::from_value(json!({
      "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "run-10",
      "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
        "result": "validation", "diagnostics": []
      }}
    }))
    .expect("response");
    assert_eq!(
        validate_session_response(&session, &request, &wrong_result)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-016"
    );
}

#[test]
fn session_rejects_declared_sibling_roots_and_accepts_requested_surface_results() {
    let inspect_request: AdapterRequest = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "inspect-1",
        "protocolVersion": "1.0.0", "operation": {
          "type": "inspect", "surface": {"id": "web", "root": "apps/web"}
        }
    }))
    .expect("request");
    let allowed_inspection: AdapterResponse = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "inspect-1",
        "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
          "result": "inspection", "surface": {"id": "web", "root": "apps/web"}, "facts": []
        }}
    }))
    .expect("response");
    validate_session_response(&session(), &inspect_request, &allowed_inspection)
        .expect("requested inspection surface");

    let sibling_inspection: AdapterResponse = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "inspect-1",
        "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
          "result": "inspection", "surface": {"id": "ui", "root": "packages/ui"}, "facts": []
        }}
    }))
    .expect("response");
    assert_eq!(
        validate_session_response(&session(), &inspect_request, &sibling_inspection)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-018"
    );

    for (operation, result_kind, allowed_path, sibling_path) in [
        (
            "indexComponents",
            "componentIndex",
            "apps/web/components/button.tsx",
            "packages/ui/components/button.tsx",
        ),
        (
            "validateStaticStructure",
            "validation",
            "apps/web/components/button.tsx",
            "packages/ui/components/button.tsx",
        ),
    ] {
        let request: AdapterRequest = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": operation,
            "protocolVersion": "1.0.0", "operation": {
              "type": operation, "surface": {"id": "web", "root": "apps/web"}
            }
        }))
        .expect("request");
        let response_result = if result_kind == "componentIndex" {
            json!({"result": result_kind, "components": [{"path": allowed_path, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]})
        } else {
            json!({"result": result_kind, "diagnostics": [{"code": "E1", "severity": "error", "message": "bad", "path": allowed_path}]})
        };
        let allowed: AdapterResponse = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": operation,
            "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": response_result}
        }))
        .expect("response");
        validate_session_response(&session(), &request, &allowed).expect("requested surface path");

        let response_result = if result_kind == "componentIndex" {
            json!({"result": result_kind, "components": [{"path": sibling_path, "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]})
        } else {
            json!({"result": result_kind, "diagnostics": [{"code": "E1", "severity": "error", "message": "bad", "path": sibling_path}]})
        };
        let sibling: AdapterResponse = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": operation,
            "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": response_result}
        }))
        .expect("response");
        assert_eq!(
            validate_session_response(&session(), &request, &sibling)
                .unwrap_err()
                .code,
            "JACQUES-ADAPTER-018",
            "{operation} sibling root"
        );
    }
}

#[test]
fn generated_artifacts_cannot_use_a_sibling_declared_write_root() {
    let mut descriptor = descriptor();
    descriptor
        .paths
        .write
        .push(WorkspacePath::parse("packages/ui/.jacques").expect("path"));
    let session = establish_session(
        &ProtocolHello {
            schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
            kind: "jacques-adapter-hello".to_owned(),
            protocol_versions: vec!["1.0.0".to_owned()],
        },
        &descriptor,
    )
    .expect("session");
    let request: AdapterRequest = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": "generate-1",
        "protocolVersion": "1.0.0", "operation": {
          "type": "generatePresentationBindings", "profileId": "default", "outputRoot": "apps/web/.jacques"
        }
    }))
    .expect("request");
    let sibling: AdapterResponse = serde_json::from_value(json!({
        "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": "generate-1",
        "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": {
          "result": "generatedArtifacts", "artifacts": [{"path": "packages/ui/.jacques/tokens.css", "sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]
        }}
    }))
    .expect("response");
    assert_eq!(
        validate_session_response(&session, &request, &sibling)
            .unwrap_err()
            .code,
        "JACQUES-ADAPTER-018"
    );
}

#[test]
fn artifact_operations_bind_to_explicit_output_roots() {
    let mut descriptor = descriptor();
    descriptor
        .paths
        .write
        .push(WorkspacePath::parse("packages/ui/.jacques").expect("path"));
    let session = establish_session(
        &ProtocolHello {
            schema_version: ADAPTER_API_SCHEMA_VERSION.to_owned(),
            kind: "jacques-adapter-hello".to_owned(),
            protocol_versions: vec!["1.0.0".to_owned()],
        },
        &descriptor,
    )
    .expect("session");

    for (request_id, operation, result_kind, artifact_field) in [
        (
            "install",
            json!({"type": "installDevBridge", "surface": {"id": "web", "root": "apps/web"}, "outputRoot": "apps/web/.jacques"}),
            "patchPlan",
            "artifacts",
        ),
        (
            "fixture",
            json!({"type": "buildFixturePlan", "componentId": "button", "contractPath": "apps/web/button.json", "outputRoot": "apps/web/.jacques"}),
            "fixturePlan",
            "fixtures",
        ),
        (
            "capture",
            json!({"type": "capturePlan", "surface": {"id": "web", "root": "apps/web"}, "targetId": "button", "outputRoot": "apps/web/.jacques"}),
            "capturePlan",
            "captures",
        ),
        (
            "test",
            json!({"type": "testPlan", "surface": {"id": "web", "root": "apps/web"}, "outputRoot": "apps/web/.jacques"}),
            "testPlan",
            "tests",
        ),
    ] {
        let request: AdapterRequest = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-request", "requestId": request_id,
            "protocolVersion": "1.0.0", "operation": operation
        }))
        .expect("request with output root");
        let result = artifact_result(result_kind, artifact_field, "apps/web/.jacques/plan.json");
        let allowed: AdapterResponse = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": request_id,
            "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": result}
        }))
        .expect("response");
        validate_session_response(&session, &request, &allowed).expect("requested output root");

        let result = artifact_result(
            result_kind,
            artifact_field,
            "packages/ui/.jacques/plan.json",
        );
        let sibling: AdapterResponse = serde_json::from_value(json!({
            "schemaVersion": "1.0", "kind": "jacques-adapter-response", "requestId": request_id,
            "protocolVersion": "1.0.0", "outcome": {"status": "success", "result": result}
        }))
        .expect("response");
        assert_eq!(
            validate_session_response(&session, &request, &sibling)
                .unwrap_err()
                .code,
            "JACQUES-ADAPTER-018",
            "{request_id} sibling output root"
        );
    }
}
