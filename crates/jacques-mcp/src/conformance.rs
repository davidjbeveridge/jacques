//! Checked-in, in-memory transcript conformance coverage for the bounded MCP surface.
//!
//! This module is deliberately test-only. It drives the production stdio frame reader and
//! [`Server`] directly with a fixed local fixture root and, where required, an injected
//! process-local [`PreviewSession`]. It does not launch a daemon, listener, subprocess, or
//! external MCP server.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use jacques_core::validate_presentation_registry_yaml;
use jacques_runtime::{PreviewAccess, PreviewSession, PreviewSessionOpen};
use serde::Deserialize;
use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde_json::{Value, json};

use crate::{MAX_STDIO_FRAME_BYTES, Server, serve_stdio_io};

const CORPUS: &str = include_str!("../../../fixtures/mcp-conformance/v1/corpus.json");
const CORPUS_SCHEMA_VERSION: &str = "jacques-mcp-transcript-corpus/v1";
const CORPUS_KIND: &str = "jacques-mcp-transcript-corpus";
const FIXTURE_WORKSPACE_IDENTITY: &str = "minimal-v1";
const MAX_SCENARIOS: usize = 16;
const MAX_EXPECTED_RESPONSES: usize = 32;
const MAX_CORPUS_BYTES: usize = 256 * 1024;
const MAX_EXPECTED_BYTES: usize = 128 * 1024;
const NO_ECHO_SECRET: &str = "mcp-conformance-secret-must-not-appear";
const EXTENSION_SECRET: &str = "mcp-manifest-extension-must-not-appear";

static TEMPORARY_WORKSPACE_SEQUENCE: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TranscriptCorpus {
    schema_version: String,
    kind: String,
    workspace_identity: String,
    scenarios: Vec<TranscriptScenario>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TranscriptScenario {
    id: String,
    profile: TranscriptProfile,
    stream: TranscriptStream,
    expected: Vec<Value>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum TranscriptProfile {
    Standalone,
    Preview,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum TranscriptStream {
    StandaloneLifecycleLf,
    StandaloneLifecycleCrlf,
    StandalonePartialEof,
    StandaloneEmpty,
    StandaloneInvalidUtf8,
    StandaloneExactLimit,
    StandaloneOversizedDrain,
    StandaloneRejections,
    StandaloneIdSemantics,
    StandaloneLifecycleRefusals,
    PreviewParity,
    PreviewClose,
}

#[derive(Debug)]
struct Replay {
    responses: Vec<Value>,
    stdout: String,
}

struct DuplicateFreeJson;

impl<'de> Deserialize<'de> for DuplicateFreeJson {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(DuplicateFreeJsonVisitor)
    }
}

struct DuplicateFreeJsonVisitor;

impl<'de> Visitor<'de> for DuplicateFreeJsonVisitor {
    type Value = DuplicateFreeJson;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("JSON without duplicate object keys")
    }

    fn visit_bool<E>(self, _value: bool) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_i64<E>(self, _value: i64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_u64<E>(self, _value: u64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_f64<E>(self, _value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_str<E>(self, _value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_string<E>(self, _value: String) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_none<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(DuplicateFreeJson)
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        while sequence.next_element::<DuplicateFreeJson>()?.is_some() {}
        Ok(DuplicateFreeJson)
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut keys = BTreeSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom("duplicate JSON object key"));
            }
            map.next_value::<DuplicateFreeJson>()?;
        }
        Ok(DuplicateFreeJson)
    }
}

#[test]
fn checked_in_v1_transcripts_replay_exactly_through_stdio() {
    let corpus = load_corpus();
    let mut changed = Vec::new();

    for scenario in &corpus.scenarios {
        let replay = replay(scenario);
        let actual = replay
            .responses
            .iter()
            .map(canonical_json)
            .collect::<Vec<_>>();
        let expected = scenario
            .expected
            .iter()
            .map(canonical_json)
            .collect::<Vec<_>>();
        if actual != expected {
            changed.push(scenario.id.as_str());
        }
        assert_response_invariants(&replay.responses, &replay.stdout);
        assert_output_isolated(&replay.stdout);
    }
    assert!(
        changed.is_empty(),
        "MCP conformance transcripts changed: {}",
        changed.join(", ")
    );
}

#[test]
fn preview_profile_adds_only_the_injected_session_capability() {
    let standalone = replay_stream(
        &standalone_server(),
        &ready_then_list_resources_and_tools(b'\n'),
    );
    let (preview_server, _preview) = preview_server();
    let preview = replay_stream(&preview_server, &ready_then_list_resources_and_tools(b'\n'));

    let standalone_tools = response_names(&standalone.responses[1], "tools");
    let preview_tools = response_names(&preview.responses[1], "tools");
    assert!(preview_tools.is_superset(&standalone_tools));
    assert_eq!(
        preview_tools
            .difference(&standalone_tools)
            .cloned()
            .collect::<Vec<_>>(),
        [
            "ui.presentation.preview",
            "ui.presentation.preview.get",
            "ui.presentation.redo",
            "ui.presentation.reset",
            "ui.presentation.undo",
        ]
    );

    let standalone_resources = response_names(&standalone.responses[2], "resources");
    let preview_resources = response_names(&preview.responses[2], "resources");
    assert!(preview_resources.is_superset(&standalone_resources));
    assert_eq!(
        preview_resources
            .difference(&standalone_resources)
            .cloned()
            .collect::<Vec<_>>(),
        ["ui://presentation-preview"]
    );
}

#[test]
fn every_advertised_inspection_tool_and_resource_is_deterministic_and_path_redacted() {
    let first = replay_inspection_surface();
    let second = replay_inspection_surface();
    assert_response_invariants(&first.responses, &first.stdout);
    assert_eq!(
        first
            .responses
            .iter()
            .map(canonical_json)
            .collect::<Vec<_>>(),
        second
            .responses
            .iter()
            .map(canonical_json)
            .collect::<Vec<_>>(),
        "the fixed inspection surface must be deterministic"
    );
    assert_eq!(first.responses.len(), 10);

    for response in &first.responses[1..] {
        assert!(response.get("result").is_some(), "inspection must succeed");
        assert_no_workspace_paths(response);
    }
    let serialized = canonical_json(&Value::Array(first.responses));
    assert!(!serialized.contains(&fixture_workspace().display().to_string()));
    assert!(!serialized.contains("manifestPath"));
}

#[test]
fn manifest_extension_data_is_never_exposed_by_workspace_or_graph_inspection() {
    let root = hostile_extension_workspace();
    let input = frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"workspace-tool","method":"tools/call","params":{"name":"ui.inspect_workspace","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"workspace-resource","method":"resources/read","params":{"uri":"ui://workspace"}}),
            json!({"jsonrpc":"2.0","id":"system-graph-resource","method":"resources/read","params":{"uri":"ui://system-graph"}}),
        ],
        b"\n",
        true,
    );
    let replay = replay_stream(&Server::new(&root), &input);
    let cleanup = fs::remove_dir_all(&root);

    assert_response_invariants(&replay.responses, &replay.stdout);
    assert_eq!(replay.responses.len(), 4);
    for response in &replay.responses[1..] {
        assert!(response.get("result").is_some(), "inspection must succeed");
        assert_no_workspace_paths(response);
    }
    let serialized = canonical_json(&Value::Array(replay.responses));
    assert!(!serialized.contains(EXTENSION_SECRET));
    assert!(!serialized.contains("x-hostile"));
    cleanup.expect("hostile extension workspace should remove");
}

#[test]
fn corpus_parser_rejects_unknown_duplicate_and_oversized_inputs() {
    let unknown = r#"{
        "schemaVersion":"jacques-mcp-transcript-corpus/v1",
        "kind":"jacques-mcp-transcript-corpus",
        "workspaceIdentity":"minimal-v1",
        "scenarios":[],
        "unexpected":true
    }"#;
    let duplicate = r#"{
        "schemaVersion":"jacques-mcp-transcript-corpus/v1",
        "schemaVersion":"jacques-mcp-transcript-corpus/v1",
        "kind":"jacques-mcp-transcript-corpus",
        "workspaceIdentity":"minimal-v1",
        "scenarios":[]
    }"#;
    let oversized = " ".repeat(MAX_CORPUS_BYTES + 1);

    for input in [unknown, duplicate, &oversized] {
        let error = parse_corpus(input).expect_err("invalid corpus must refuse");
        assert!(error.is_ascii());
        assert!(!error.contains("unexpected"));
        assert!(!error.contains("schemaVersion"));
    }
}

#[cfg(unix)]
#[test]
fn unavailable_workspace_errors_are_fixed_and_redacted() {
    let server = Server::new("/dev/null");
    let input = frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"unavailable","method":"tools/call","params":{"name":"ui.design.inspect","arguments":{}}}),
        ],
        b"\n",
        true,
    );
    let replay = replay_stream(&server, &input);
    assert_response_invariants(&replay.responses, &replay.stdout);
    assert_eq!(replay.responses.len(), 2);
    assert_eq!(replay.responses[1]["error"]["code"], -32000);
    assert_eq!(
        replay.responses[1]["error"]["data"],
        json!({"code":"JACQUES-MCP-WORKSPACE"})
    );
    for forbidden in ["/dev/null", "jacques.yaml", "No such file", "not found"] {
        assert!(!replay.stdout.contains(forbidden));
    }
}

fn load_corpus() -> TranscriptCorpus {
    parse_corpus(CORPUS).expect("checked-in MCP transcript corpus must be valid closed JSON")
}

fn parse_corpus(source: &str) -> Result<TranscriptCorpus, &'static str> {
    if source.len() > MAX_CORPUS_BYTES {
        return Err("MCP transcript corpus exceeds the fixed size limit");
    }
    serde_json::from_str::<DuplicateFreeJson>(source)
        .map_err(|_| "MCP transcript corpus is not duplicate-free JSON")?;
    let corpus = serde_json::from_str::<TranscriptCorpus>(source)
        .map_err(|_| "MCP transcript corpus does not satisfy the closed v1 envelope")?;
    if corpus.schema_version != CORPUS_SCHEMA_VERSION
        || corpus.kind != CORPUS_KIND
        || corpus.workspace_identity != FIXTURE_WORKSPACE_IDENTITY
        || corpus.scenarios.is_empty()
        || corpus.scenarios.len() > MAX_SCENARIOS
    {
        return Err("MCP transcript corpus does not satisfy the fixed v1 identity");
    }

    let mut ids = BTreeSet::new();
    let mut expected_bytes = 0_usize;
    for scenario in &corpus.scenarios {
        if !is_fixture_id(&scenario.id)
            || !ids.insert(scenario.id.clone())
            || scenario.expected.len() > MAX_EXPECTED_RESPONSES
        {
            return Err("MCP transcript corpus has an invalid scenario declaration");
        }
        expected_bytes = expected_bytes.saturating_add(
            serde_json::to_vec(&scenario.expected)
                .map_err(|_| "MCP transcript corpus contains invalid expected output")?
                .len(),
        );
        if expected_bytes > MAX_EXPECTED_BYTES {
            return Err("MCP transcript corpus expected output exceeds the fixed size limit");
        }
    }
    Ok(corpus)
}

fn is_fixture_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn replay(scenario: &TranscriptScenario) -> Replay {
    match scenario.profile {
        TranscriptProfile::Standalone => {
            assert!(
                !matches!(
                    scenario.stream,
                    TranscriptStream::PreviewParity | TranscriptStream::PreviewClose
                ),
                "preview stream requires the synthetic preview profile"
            );
            replay_stream(&standalone_server(), &stream_bytes(scenario.stream))
        }
        TranscriptProfile::Preview => {
            assert!(
                matches!(
                    scenario.stream,
                    TranscriptStream::PreviewParity | TranscriptStream::PreviewClose
                ),
                "preview profile accepts only fixed preview streams"
            );
            let (server, preview) = preview_server();
            if scenario.stream == TranscriptStream::PreviewClose {
                let mut first = replay_stream(&server, &preview_initialization());
                preview.close();
                let second = replay_stream(&server, &preview_after_close());
                first.responses.extend(second.responses);
                first.stdout.push_str(&second.stdout);
                first
            } else {
                replay_stream(&server, &stream_bytes(scenario.stream))
            }
        }
    }
}

fn replay_stream(server: &Server, input: &[u8]) -> Replay {
    let mut stdout = Vec::new();
    serve_stdio_io(server, Cursor::new(input), &mut stdout)
        .expect("in-memory MCP conformance stream should not fail");
    let stdout = String::from_utf8(stdout).expect("MCP stdio output must remain UTF-8 JSON lines");
    let responses = stdout
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).expect("MCP stdout must contain JSON-RPC"))
        .collect();
    Replay { responses, stdout }
}

fn standalone_server() -> Server {
    Server::new(fixture_workspace())
}

fn preview_server() -> (Server, Arc<PreviewSession>) {
    let registry = validate_presentation_registry_yaml(include_str!(
        "../../../fixtures/minimal/presentation-registry.yaml"
    ))
    .registry
    .expect("minimal registry fixture must stay valid");
    let preview = Arc::new(
        PreviewSession::open(PreviewSessionOpen {
            access: PreviewAccess {
                workspace_id: "fixture-workspace".to_owned(),
                worktree_id: "fixture-worktree".to_owned(),
                session_id: "fixture-session".to_owned(),
                expected_revision: "fixture-revision".to_owned(),
            },
            registry,
            initial_mode: None,
            initial_profile: None,
        })
        .expect("synthetic preview session should open"),
    );
    (
        Server::with_preview(
            fixture_workspace(),
            jacques_runtime::ReadOnlyWorkspace::open(&fixture_workspace())
                .expect("fixture workspace pins"),
            Arc::clone(&preview),
        ),
        preview,
    )
}

fn fixture_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/minimal")
}

fn hostile_extension_workspace() -> PathBuf {
    let sequence = TEMPORARY_WORKSPACE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "jacques-mcp-conformance-extension-{}-{sequence}",
        std::process::id()
    ));
    fs::create_dir_all(&root).expect("hostile extension workspace should create");
    fs::write(
        root.join("jacques.yaml"),
        format!(
            r#"schemaVersion: "1.0"
kind: jacques-manifest
id: hostile-extension-fixture
version: 0.1.0
repository:
  role: application-system
  topology: embedded
  x-hostile-repository:
    manifestPath: /private/{EXTENSION_SECRET}/repository
design:
  entryPoints:
    - DESIGN.md
  registry: presentation-registry.yaml
  x-hostile-design:
    root: /private/{EXTENSION_SECRET}/design
policy:
  profile: jacques
  releaseChannel: development
  x-hostile-policy:
    nested: {EXTENSION_SECRET}
surfaces:
  - id: web
    path: app
    adapter:
      id: jacques/react-css-modules
      version: ^0.1
      x-hostile-adapter:
        root: /private/{EXTENSION_SECRET}/adapter
    capabilityProfile: web-default
    x-hostile-surface:
      manifestPath: /private/{EXTENSION_SECRET}/surface
generated:
  - path: app/src/jacques
    owner: web
    x-hostile-generated:
      root: /private/{EXTENSION_SECRET}/generated
validation:
  commands:
    - id: test
      argv:
        - pnpm
        - test
      x-hostile-command:
        root: /private/{EXTENSION_SECRET}/command
x-hostile:
  root: /private/{EXTENSION_SECRET}/top
  manifestPath: /private/{EXTENSION_SECRET}/top-manifest
"#,
        ),
    )
    .expect("hostile extension manifest should write");
    root
}

fn stream_bytes(stream: TranscriptStream) -> Vec<u8> {
    match stream {
        TranscriptStream::StandaloneLifecycleLf => standalone_lifecycle(b'\n'),
        TranscriptStream::StandaloneLifecycleCrlf => standalone_lifecycle_crlf(),
        TranscriptStream::StandalonePartialEof => partial_eof(),
        TranscriptStream::StandaloneEmpty => Vec::new(),
        TranscriptStream::StandaloneInvalidUtf8 => vec![0xff, b'\n'],
        TranscriptStream::StandaloneExactLimit => exact_limit_frame(),
        TranscriptStream::StandaloneOversizedDrain => oversized_then_ping(),
        TranscriptStream::StandaloneRejections => standalone_rejections(),
        TranscriptStream::StandaloneIdSemantics => standalone_id_semantics(),
        TranscriptStream::StandaloneLifecycleRefusals => standalone_lifecycle_refusals(),
        TranscriptStream::PreviewParity => preview_parity(),
        TranscriptStream::PreviewClose => unreachable!("preview close has two fixed phases"),
    }
}

fn standalone_lifecycle(ending: u8) -> Vec<u8> {
    frames(
        &[
            json!({"jsonrpc":"2.0","id":0,"method":"tools/list"}),
            initialize("2024-11-05"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"cursor":"","_meta":{}}}),
            json!({"jsonrpc":"2.0","id":3,"method":"resources/list","params":{"_meta":{}}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"ui.design.inspect","arguments":{},"_meta":{}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"ui://design-contract","_meta":{}}}),
        ],
        &[ending],
        true,
    )
}

fn standalone_lifecycle_crlf() -> Vec<u8> {
    frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"crlf-ping","method":"ping","params":{"_meta":{}}}),
        ],
        b"\r\n",
        true,
    )
}

fn partial_eof() -> Vec<u8> {
    serde_json::to_vec(&json!({"jsonrpc":"2.0","id":"partial","method":"ping","params":{}}))
        .expect("fixed partial frame serializes")
}

fn exact_limit_frame() -> Vec<u8> {
    let prefix = br#"{"jsonrpc":"2.0","id":"exact-limit","method":"ping","padding":""#;
    let suffix = b"\"}\n";
    let padding = MAX_STDIO_FRAME_BYTES
        .checked_sub(prefix.len() + suffix.len())
        .expect("fixed exact-limit prefix fits frame");
    let mut frame = Vec::with_capacity(MAX_STDIO_FRAME_BYTES);
    frame.extend_from_slice(prefix);
    frame.extend(std::iter::repeat_n(b'x', padding));
    frame.extend_from_slice(suffix);
    assert_eq!(frame.len(), MAX_STDIO_FRAME_BYTES);
    frame
}

fn oversized_then_ping() -> Vec<u8> {
    let secret = NO_ECHO_SECRET.as_bytes();
    let mut input = secret
        .iter()
        .copied()
        .cycle()
        .take(MAX_STDIO_FRAME_BYTES + 1)
        .collect::<Vec<_>>();
    input.push(b'\n');
    input.extend(frames(
        &[json!({"jsonrpc":"2.0","id":"after-drain","method":"ping","params":{}})],
        b"\n",
        true,
    ));
    input
}

fn standalone_rejections() -> Vec<u8> {
    frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!([{"jsonrpc":"2.0","id":"batch","method":"ping","params":{}}]),
            json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":"ignored"}}),
            json!({"jsonrpc":"2.0","id":"cancel-request","method":"notifications/cancelled","params":{"requestId":"ignored"}}),
            json!({"jsonrpc":"2.0","id":"unknown-tool","method":"tools/call","params":{"name":"ui.presentation.persist","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"unknown-resource","method":"resources/read","params":{"uri":"ui://unknown"}}),
            json!({"jsonrpc":"2.0","id":"bad-cursor","method":"tools/list","params":{"cursor":"unissued"}}),
            json!({"jsonrpc":"2.0","id":"hostile-arguments","method":"tools/call","params":{"name":"ui.inspect_workspace","arguments":{"path":"/tmp/mcp-conformance-secret-must-not-appear","command":"sh -c mcp-conformance-secret-must-not-appear","css":"body{color:red}"}}}),
        ],
        b"\n",
        true,
    )
}

fn standalone_id_semantics() -> Vec<u8> {
    frames(
        &[
            json!({"jsonrpc":"2.0","id":null,"method":"ping","params":{}}),
            json!({"jsonrpc":"2.0","id":1.5,"method":"ping","params":{}}),
            json!({"jsonrpc":"2.0","method":"ping","params":{}}),
            json!({"jsonrpc":"2.0","id":"string-id","method":"ping","params":{}}),
        ],
        b"\n",
        true,
    )
}

fn standalone_lifecycle_refusals() -> Vec<u8> {
    frames(
        &[
            json!({"jsonrpc":"2.0","method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"mcp-conformance","version":"1"},"_meta":{}}}),
            json!({"jsonrpc":"2.0","id":"malformed-initialize","method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":[]}}),
            initialize("2025-06-18"),
            json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{"unexpected":true}}),
            json!({"jsonrpc":"2.0","id":"still-awaiting","method":"tools/list","params":{}}),
            initialized_notification(),
            initialize("2025-06-18"),
            json!({"jsonrpc":"2.0","id":"ready-tools","method":"tools/list","params":{}}),
        ],
        b"\n",
        true,
    )
}

fn preview_parity() -> Vec<u8> {
    frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
            json!({"jsonrpc":"2.0","id":3,"method":"resources/list","params":{}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"ui.presentation.preview.get","arguments":{}}}),
            json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"ui.presentation.preview","arguments":{"kind":"set-variable","variableId":"color.canvas","value":"#000000"}}}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"ui.presentation.preview","arguments":{"kind":"set-variable","variableId":"color.canvas","value":"#000000","css":"body{color:red}"}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"resources/read","params":{"uri":"ui://presentation-preview"}}),
        ],
        b"\n",
        true,
    )
}

fn preview_initialization() -> Vec<u8> {
    frames(
        &[initialize("2025-06-18"), initialized_notification()],
        b"\n",
        true,
    )
}

fn preview_after_close() -> Vec<u8> {
    frames(
        &[
            json!({"jsonrpc":"2.0","id":"closed-tools","method":"tools/list","params":{}}),
            json!({"jsonrpc":"2.0","id":"closed-resources","method":"resources/list","params":{}}),
            json!({"jsonrpc":"2.0","id":"closed-preview","method":"tools/call","params":{"name":"ui.presentation.preview.get","arguments":{}}}),
        ],
        b"\n",
        true,
    )
}

fn ready_then_list_resources_and_tools(ending: u8) -> Vec<u8> {
    frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"tools","method":"tools/list","params":{}}),
            json!({"jsonrpc":"2.0","id":"resources","method":"resources/list","params":{}}),
        ],
        &[ending],
        true,
    )
}

fn replay_inspection_surface() -> Replay {
    let input = frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"inspect-workspace","method":"tools/call","params":{"name":"ui.inspect_workspace","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"validate","method":"tools/call","params":{"name":"ui.validate","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"presentation-list","method":"tools/call","params":{"name":"ui.presentation.list","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"presentation-get","method":"tools/call","params":{"name":"ui.presentation.get","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"design-inspect","method":"tools/call","params":{"name":"ui.design.inspect","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"workspace-resource","method":"resources/read","params":{"uri":"ui://workspace"}}),
            json!({"jsonrpc":"2.0","id":"system-graph-resource","method":"resources/read","params":{"uri":"ui://system-graph"}}),
            json!({"jsonrpc":"2.0","id":"design-resource","method":"resources/read","params":{"uri":"ui://design-contract"}}),
            json!({"jsonrpc":"2.0","id":"presentation-resource","method":"resources/read","params":{"uri":"ui://presentation"}}),
        ],
        b"\n",
        true,
    );
    replay_stream(&standalone_server(), &input)
}

fn initialize(version: &str) -> Value {
    json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":version,"capabilities":{},"clientInfo":{"name":"mcp-conformance","version":"1"},"_meta":{}}})
}

fn initialized_notification() -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{"_meta":{}}})
}

fn frames(values: &[Value], ending: &[u8], terminate_last: bool) -> Vec<u8> {
    let mut output = Vec::new();
    for (index, value) in values.iter().enumerate() {
        output.extend(serde_json::to_vec(value).expect("fixed JSON-RPC frame serializes"));
        if terminate_last || index + 1 < values.len() {
            output.extend_from_slice(ending);
        }
    }
    output
}

fn response_names(response: &Value, member: &str) -> BTreeSet<String> {
    response["result"][member]
        .as_array()
        .expect("fixture list response")
        .iter()
        .map(|item| {
            item[if member == "tools" { "name" } else { "uri" }]
                .as_str()
                .expect("fixture item identity")
                .to_owned()
        })
        .collect()
}

fn assert_output_isolated(stdout: &str) {
    for forbidden in [
        NO_ECHO_SECRET,
        "/tmp/mcp-conformance-secret-must-not-appear",
        "sh -c mcp-conformance-secret-must-not-appear",
        "body{color:red}",
        "\u{1b}",
    ] {
        assert!(
            !stdout.contains(forbidden),
            "MCP transcript output reflected hostile input"
        );
    }
}

fn assert_response_invariants(responses: &[Value], stdout: &str) {
    assert_eq!(stdout.lines().count(), responses.len());
    for response in responses {
        let object = response
            .as_object()
            .expect("MCP response must remain a JSON object");
        assert_eq!(
            object.get("jsonrpc"),
            Some(&Value::String("2.0".to_owned()))
        );
        assert!(object.contains_key("id"));
        assert_ne!(object.contains_key("result"), object.contains_key("error"));
        if let Some(error) = object.get("error") {
            let error = error.as_object().expect("MCP error must remain an object");
            assert!(error.get("code").is_some_and(Value::is_number));
            assert!(error.get("message").is_some_and(Value::is_string));
        }
    }
}

fn assert_no_workspace_paths(value: &Value) {
    match value {
        Value::Object(object) => {
            assert!(!object.contains_key("root"));
            assert!(!object.contains_key("manifestPath"));
            if object.get("mimeType") == Some(&Value::String("application/json".to_owned()))
                && let Some(text) = object.get("text").and_then(Value::as_str)
            {
                let structured = serde_json::from_str::<Value>(text)
                    .expect("MCP JSON resource content must remain structured JSON");
                assert_no_workspace_paths(&structured);
            }
            for value in object.values() {
                assert_no_workspace_paths(value);
            }
        }
        Value::Array(values) => {
            for value in values {
                assert_no_workspace_paths(value);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.to_string(),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(map) => {
            let mut entries = map.iter().collect::<Vec<_>>();
            entries.sort_unstable_by_key(|(left, _)| *left);
            format!(
                "{{{}}}",
                entries
                    .into_iter()
                    .map(|(key, value)| format!(
                        "{}:{}",
                        Value::String(key.clone()),
                        canonical_json(value)
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    }
}
