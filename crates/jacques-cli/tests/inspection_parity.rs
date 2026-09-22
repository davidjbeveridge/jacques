use std::path::PathBuf;
use std::process::Command;

use jacques_daemon::{Daemon, DaemonConfig, HttpRequest};
use jacques_mcp::Server;
use jacques_runtime::ReadOnlyWorkspace;
use serde_json::{Value, json};

fn fixture_workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/minimal")
}

fn mcp_presentation_inspection(workspace: &PathBuf) -> Value {
    let server = Server::new(workspace);
    server
        .handle_value(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "parity-test", "version": "1"}
            }
        }))
        .expect("MCP initialize response");
    assert!(
        server
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            }))
            .is_none()
    );
    server
        .handle_value(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": "ui.presentation.get", "arguments": {}}
        }))
        .expect("MCP presentation response")["result"]["structuredContent"]
        .clone()
}

fn daemon_presentation_inspection(workspace: PathBuf) -> Value {
    let (daemon, launch) = Daemon::open(&DaemonConfig {
        workspace,
        port: 0,
        reviewed_design: None,
        reviewed_presentation_registry: None,
    })
    .expect("daemon should open fixture workspace");
    let nonce = launch
        .studio_url
        .split_once("jacques-nonce=")
        .and_then(|(_, value)| value.split('#').next())
        .expect("launch URL nonce");
    let response = daemon.handle(HttpRequest {
        method: "GET".to_owned(),
        path: "/api/studio/bootstrap".to_owned(),
        headers: vec![
            ("Origin".to_owned(), format!("http://{}", launch.address)),
            ("X-JACQUES-Nonce".to_owned(), nonce.to_owned()),
        ],
        body: Vec::new(),
    });
    assert_eq!(response.status, 200);
    serde_json::from_slice::<Value>(&response.body).expect("Studio bootstrap JSON")
        ["presentationInspection"]
        .clone()
}

fn initialize(server: &Server) {
    assert!(
        server
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": {"name": "preview-parity-test", "version": "1"}
                }
            }))
            .expect("MCP initialize response")["result"]
            .is_object()
    );
    assert!(
        server
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            }))
            .is_none()
    );
}

fn mcp_preview_call(server: &Server, name: &str, arguments: &Value) -> Value {
    server
        .handle_value(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments}
        }))
        .expect("MCP preview response")
}

fn daemon_request(launch: &jacques_daemon::DaemonLaunch, path: &str, body: Vec<u8>) -> HttpRequest {
    let nonce = launch
        .studio_url
        .split_once("jacques-nonce=")
        .and_then(|(_, value)| value.split('#').next())
        .expect("launch URL nonce");
    HttpRequest {
        method: if body.is_empty() { "GET" } else { "POST" }.to_owned(),
        path: path.to_owned(),
        headers: vec![
            ("Origin".to_owned(), format!("http://{}", launch.address)),
            ("X-JACQUES-Nonce".to_owned(), nonce.to_owned()),
        ],
        body,
    }
}

#[test]
fn presentation_inspection_is_identical_across_cli_mcp_and_studio() {
    let workspace = fixture_workspace();
    let cli_output = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "registry",
            "inspect",
            "--json",
            workspace
                .join("presentation-registry.yaml")
                .to_str()
                .unwrap(),
        ])
        .output()
        .expect("jacques binary should execute");
    assert!(cli_output.status.success());
    let cli: Value = serde_json::from_slice(&cli_output.stdout).expect("CLI inspection JSON");
    let mcp = mcp_presentation_inspection(&workspace);
    let studio = daemon_presentation_inspection(workspace);
    assert_eq!(cli, mcp, "CLI and MCP must expose the canonical projection");
    assert_eq!(
        cli, studio,
        "CLI and Studio must expose the canonical projection"
    );
    assert_eq!(cli["schemaVersion"], "jacques-presentation-inspection/v1");
    assert_eq!(cli["resolvedDefaultValues"]["color.canvas"], "#ffffff");
}

#[test]
fn daemon_studio_and_mcp_share_one_nonpersistent_preview_session() {
    let workspace = fixture_workspace();
    let (daemon, launch) = Daemon::open(&DaemonConfig {
        workspace: workspace.clone(),
        port: 0,
        reviewed_design: None,
        reviewed_presentation_registry: None,
    })
    .expect("daemon should open fixture workspace");
    let pinned_workspace = ReadOnlyWorkspace::open(&workspace).expect("fixture workspace pins");
    let server = Server::with_preview(workspace, pinned_workspace, daemon.preview_session());
    initialize(&server);

    let mcp_change = mcp_preview_call(
        &server,
        "ui.presentation.preview",
        &json!({
            "kind": "set-variable",
            "variableId": "color.canvas",
            "value": "#000000"
        }),
    );
    assert_eq!(
        mcp_change["result"]["structuredContent"]["after"]["resolvedValues"]["color.canvas"],
        json!("#000000")
    );

    let studio_after_mcp =
        daemon.handle(daemon_request(&launch, "/api/studio/bootstrap", Vec::new()));
    assert_eq!(studio_after_mcp.status, 200);
    let studio_after_mcp: Value =
        serde_json::from_slice(&studio_after_mcp.body).expect("Studio bootstrap JSON");
    assert_eq!(
        studio_after_mcp["preview"]["resolvedValues"]["color.canvas"],
        json!("#000000")
    );

    let studio_change = daemon.handle(daemon_request(
        &launch,
        "/api/preview/apply",
        br#"{"kind":"set-mode","mode_id":"dark"}"#.to_vec(),
    ));
    assert_eq!(studio_change.status, 200);
    let mcp_after_studio = mcp_preview_call(&server, "ui.presentation.preview.get", &json!({}));
    assert_eq!(
        mcp_after_studio["result"]["structuredContent"]["activeMode"],
        json!("dark")
    );
    assert!(!mcp_after_studio.to_string().contains("access"));

    let reset = mcp_preview_call(&server, "ui.presentation.reset", &json!({}));
    assert_eq!(
        reset["result"]["structuredContent"]["activeMode"],
        json!("light")
    );
    assert_eq!(
        reset["result"]["structuredContent"]["hasChanges"],
        json!(false)
    );
    let studio_after_reset =
        daemon.handle(daemon_request(&launch, "/api/studio/bootstrap", Vec::new()));
    let studio_after_reset: Value =
        serde_json::from_slice(&studio_after_reset.body).expect("Studio reset bootstrap JSON");
    assert_eq!(studio_after_reset["preview"]["activeMode"], json!("light"));
    assert_eq!(
        studio_after_reset["preview"]["resolvedValues"]["color.canvas"],
        json!("#ffffff")
    );
}
