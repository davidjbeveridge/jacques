//! End-to-end coverage for the combined `jacques mcp` preview host.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

#[test]
fn mcp_subcommand_cohosts_one_studio_preview_without_protocol_noise() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/minimal");
    let mut child = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "mcp",
            "--workspace",
            workspace.to_str().expect("UTF-8 fixture"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("jacques mcp should start");
    let input = concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"mcp-host-test\",\"version\":\"1\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"ui.presentation.preview\",\"arguments\":{\"kind\":\"set-variable\",\"variableId\":\"color.canvas\",\"value\":\"#000000\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"ui.presentation.preview.get\",\"arguments\":{}}}\n"
    );
    child
        .stdin
        .take()
        .expect("stdin pipe")
        .write_all(input.as_bytes())
        .expect("write MCP transcript");
    let output = child.wait_with_output().expect("jacques mcp should exit");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8(output.stderr).expect("stderr UTF-8");
    assert!(stderr.starts_with("Presentation Studio: http://127.0.0.1:"));
    assert!(stderr.contains("#jacques-nonce="));

    let stdout = String::from_utf8(output.stdout).expect("MCP stdout UTF-8");
    let lines = stdout.lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 4, "only MCP requests may emit stdout");
    let initialize: Value = serde_json::from_str(lines[0]).expect("initialize response");
    assert_eq!(initialize["result"]["protocolVersion"], json!("2025-06-18"));
    let tools: Value = serde_json::from_str(lines[1]).expect("tool list response");
    assert!(
        tools["result"]["tools"]
            .to_string()
            .contains("ui.presentation.preview")
    );
    let change: Value = serde_json::from_str(lines[2]).expect("preview response");
    assert_eq!(
        change["result"]["structuredContent"]["after"]["resolvedValues"]["color.canvas"],
        json!("#000000")
    );
    let snapshot: Value = serde_json::from_str(lines[3]).expect("preview snapshot response");
    assert_eq!(
        snapshot["result"]["structuredContent"]["resolvedValues"]["color.canvas"],
        json!("#000000")
    );
    assert!(!stdout.contains("private-session"));
}

#[test]
fn mcp_process_shares_one_authenticated_loopback_preview_with_studio() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/minimal");
    let mut child = Command::new(env!("CARGO_BIN_EXE_jacques"))
        .args([
            "mcp",
            "--workspace",
            workspace.to_str().expect("UTF-8 fixture"),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("jacques mcp should start");

    let mut stderr = BufReader::new(child.stderr.take().expect("stderr pipe"));
    let mut launch_line = String::new();
    stderr
        .read_line(&mut launch_line)
        .expect("read loopback launch URL");
    let (address, nonce) = launch_line
        .trim()
        .strip_prefix("Presentation Studio: http://")
        .and_then(|url| url.split_once("/#jacques-nonce="))
        .expect("MCP host must publish a loopback Studio URL with a nonce");
    assert!(
        address.starts_with("127.0.0.1:"),
        "launch URL must be loopback"
    );

    let unauthenticated = preview_http(address, None);
    assert!(
        unauthenticated.starts_with("HTTP/1.1 401 "),
        "preview endpoint must refuse a request without the launch nonce: {unauthenticated}"
    );

    let mut stdout = BufReader::new(child.stdout.take().expect("stdout pipe"));
    let input = child.stdin.as_mut().expect("stdin pipe");
    input
        .write_all(concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"cross-process-preview-test\",\"version\":\"1\"}}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"ui.presentation.preview\",\"arguments\":{\"kind\":\"set-variable\",\"variableId\":\"color.canvas\",\"value\":\"#000000\"}}}\n"
        ).as_bytes())
        .expect("write MCP transcript");
    input.flush().expect("flush MCP transcript");

    let mut response = String::new();
    stdout
        .read_line(&mut response)
        .expect("read initialize response");
    response.clear();
    stdout
        .read_line(&mut response)
        .expect("read preview mutation response");
    let mutation: Value = serde_json::from_str(&response).expect("preview mutation JSON");
    assert_eq!(
        mutation["result"]["structuredContent"]["after"]["resolvedValues"]["color.canvas"],
        json!("#000000")
    );

    let authenticated = preview_http(address, Some(nonce));
    assert!(
        authenticated.starts_with("HTTP/1.1 200 "),
        "authenticated loopback preview must succeed: {authenticated}"
    );
    assert!(
        authenticated.contains("\"color.canvas\":\"#000000\""),
        "Studio's authenticated HTTP view must observe the MCP-owned preview mutation: {authenticated}"
    );
    assert!(
        !authenticated.contains("workspaceId") && !authenticated.contains("sessionId"),
        "preview response must not expose trusted session scope"
    );

    drop(child.stdin.take());
    let output = child
        .wait_with_output()
        .expect("jacques mcp should exit after stdin closes");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn preview_http(address: &str, nonce: Option<&str>) -> String {
    let mut stream = TcpStream::connect(address).expect("connect loopback daemon");
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("set read timeout");
    stream
        .set_write_timeout(Some(Duration::from_secs(2)))
        .expect("set write timeout");
    let nonce_header =
        nonce.map_or_else(String::new, |value| format!("X-JACQUES-Nonce: {value}\r\n"));
    stream
        .write_all(
            format!("GET /api/preview HTTP/1.1\r\nHost: {address}\r\n{nonce_header}\r\n")
                .as_bytes(),
        )
        .expect("request preview snapshot");
    stream.shutdown(Shutdown::Write).expect("finish request");
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .expect("read preview response");
    response
}
