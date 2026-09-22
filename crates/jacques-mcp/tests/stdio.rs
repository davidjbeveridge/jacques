//! Real-process stdio regression coverage for the standalone `jacques-mcp` binary.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use jacques_core::{
    BrandSnapshotSnapshot, RegistrySnapshot, content_digest, generate_local_lockfile_with_brand,
    validate_manifest_yaml,
};
use jacques_runtime::resolve_workspace_semantic_presentation_at_path;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const PROCESS_CORPUS: &str =
    include_str!("../../../fixtures/mcp-conformance/v1/stdio-process-corpus.json");
const TRANSCRIPT_CORPUS: &str = include_str!("../../../fixtures/mcp-conformance/v1/corpus.json");
const PROCESS_CORPUS_SCHEMA_VERSION: &str = "jacques-mcp-stdio-process-corpus/v1";
const PROCESS_CORPUS_KIND: &str = "jacques-mcp-stdio-process-corpus";
const TRANSCRIPT_CORPUS_SCHEMA_VERSION: &str = "jacques-mcp-transcript-corpus/v1";
const TRANSCRIPT_CORPUS_KIND: &str = "jacques-mcp-transcript-corpus";
const FIXTURE_WORKSPACE_IDENTITY: &str = "minimal-v1";
// This mirrors the fixed production stdio protocol limit. A boundary change in
// the server changes this corpus scenario's observed behavior.
const MAX_STDIO_FRAME_BYTES: usize = 1024 * 1024;
const NO_ECHO_SECRET: &str = "mcp-conformance-secret-must-not-appear";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProcessCorpus {
    schema_version: String,
    kind: String,
    workspace_identity: String,
    scenarios: Vec<ProcessScenario>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProcessScenario {
    id: String,
    input: ProcessInput,
    expected_transcript: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "kebab-case")]
enum ProcessInput {
    StandaloneLifecycleLf,
    StandaloneLifecycleCrlf,
    StandalonePartialEof,
    StandaloneEmpty,
    StandaloneInvalidUtf8,
    StandaloneExactLimit,
    StandaloneOversizedDrain,
    StandaloneRejections,
    StandaloneLifecycleRefusals,
}

impl ProcessInput {
    const ALL: [Self; 9] = [
        Self::StandaloneLifecycleLf,
        Self::StandaloneLifecycleCrlf,
        Self::StandalonePartialEof,
        Self::StandaloneEmpty,
        Self::StandaloneInvalidUtf8,
        Self::StandaloneExactLimit,
        Self::StandaloneOversizedDrain,
        Self::StandaloneRejections,
        Self::StandaloneLifecycleRefusals,
    ];

    fn transcript_id(self) -> &'static str {
        match self {
            Self::StandaloneLifecycleLf => "standalone-lifecycle-lf",
            Self::StandaloneLifecycleCrlf => "standalone-lifecycle-crlf",
            Self::StandalonePartialEof => "standalone-partial-eof",
            Self::StandaloneEmpty => "standalone-empty",
            Self::StandaloneInvalidUtf8 => "standalone-invalid-utf8",
            Self::StandaloneExactLimit => "standalone-exact-limit",
            Self::StandaloneOversizedDrain => "standalone-oversized-drain",
            Self::StandaloneRejections => "standalone-rejections",
            Self::StandaloneLifecycleRefusals => "standalone-lifecycle-refusals",
        }
    }

    fn bytes(self) -> Vec<u8> {
        match self {
            Self::StandaloneLifecycleLf => standalone_lifecycle(b'\n'),
            Self::StandaloneLifecycleCrlf => standalone_lifecycle_crlf(),
            Self::StandalonePartialEof => partial_eof(),
            Self::StandaloneEmpty => Vec::new(),
            Self::StandaloneInvalidUtf8 => vec![0xff, b'\n'],
            Self::StandaloneExactLimit => exact_limit_frame(),
            Self::StandaloneOversizedDrain => oversized_then_ping(),
            Self::StandaloneRejections => standalone_rejections(),
            Self::StandaloneLifecycleRefusals => standalone_lifecycle_refusals(),
        }
    }
}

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
    stream: String,
    expected: Vec<Value>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
enum TranscriptProfile {
    Standalone,
    Preview,
}

#[derive(Debug)]
struct ChildReplay {
    stdout: String,
    responses: Vec<Value>,
}

#[test]
fn checked_in_v1_process_corpus_replays_through_the_compiled_standalone_binary() {
    let process_corpus = load_process_corpus();
    let transcripts = load_transcript_corpus();

    for scenario in process_corpus.scenarios {
        let expected = transcripts
            .get(scenario.expected_transcript.as_str())
            .expect("process corpus must reference a checked-in transcript");
        assert_eq!(expected.profile, TranscriptProfile::Standalone);
        assert_eq!(expected.stream, scenario.input.transcript_id());
        assert_eq!(scenario.expected_transcript, scenario.input.transcript_id());

        let replay = run_standalone(&scenario.input.bytes());
        assert_eq!(
            canonical_responses(&replay.responses),
            canonical_responses(&expected.expected),
            "real-process transcript drifted: {}",
            scenario.id
        );
    }
}

#[test]
fn standalone_inspection_surface_is_process_deterministic_and_path_free() {
    let input = inspection_surface_input();
    let first = run_standalone(&input);
    let second = run_standalone(&input);

    assert_eq!(first.stdout, second.stdout, "fresh child output drifted");
    assert_eq!(
        canonical_responses(&first.responses),
        canonical_responses(&second.responses),
        "fresh child response objects drifted"
    );
    assert_eq!(first.responses.len(), 10);
    assert_eq!(
        first
            .responses
            .iter()
            .map(|response| response["id"].clone())
            .collect::<Vec<_>>(),
        vec![
            json!(1),
            json!("inspect-workspace"),
            json!("validate"),
            json!("presentation-list"),
            json!("presentation-get"),
            json!("design-inspect"),
            json!("workspace-resource"),
            json!("system-graph-resource"),
            json!("design-resource"),
            json!("presentation-resource"),
        ]
    );
    for response in &first.responses {
        assert_no_workspace_paths(response);
    }
    assert!(!first.stdout.contains("x-example-vendor"));
}

#[test]
fn standalone_validate_matches_cli_json_without_mutation() {
    let workspace = fixture_workspace();
    let target_dir = std::env::temp_dir().join(format!(
        "jacques-mcp-validate-cli-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos()
    ));
    let input = frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"validate","method":"tools/call","params":{"name":"ui.validate","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":"invalid-params","method":"tools/call","params":{"name":"ui.validate","arguments":{"workspace":"/tmp/forbidden"}}}),
        ],
        b"\n",
        true,
    );
    let replay = run_standalone_at(&input, &workspace);
    let cli = Command::new("cargo")
        .args([
            "run",
            "--quiet",
            "-p",
            "jacques-cli",
            "--",
            "validate",
            "--workspace",
            workspace.to_str().expect("UTF-8 workspace"),
            "--json",
        ])
        .env("CARGO_TARGET_DIR", &target_dir)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .expect("CLI should execute");
    fs::remove_dir_all(&target_dir).expect("temporary CLI target removes");
    assert!(
        cli.status.success(),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli_json: Value = serde_json::from_slice(&cli.stdout).expect("CLI JSON");
    assert_eq!(replay.responses[1]["result"]["structuredContent"], cli_json);
    assert_eq!(
        replay.responses[1]["result"]["content"][0]["text"],
        String::from_utf8(cli.stdout).expect("CLI JSON is UTF-8")
    );
    assert!(replay.responses[1]["result"].get("isError").is_none());
    assert_eq!(replay.responses[2]["error"]["code"], -32602);
}

#[test]
fn semantic_resolution_stdio_matches_the_shared_cli_authority() {
    let root = semantic_workspace();
    let input = frames(
        &[
            initialize("2025-06-18"),
            initialized_notification(),
            json!({"jsonrpc":"2.0","id":"default","method":"tools/call","params":{"name":"ui.presentation.resolve","arguments":{"surfaceId":"web"}}}),
            json!({"jsonrpc":"2.0","id":"dark","method":"tools/call","params":{"name":"ui.presentation.resolve","arguments":{"surfaceId":"web","mode":"dark"}}}),
            json!({"jsonrpc":"2.0","id":"invalid","method":"tools/call","params":{"name":"ui.presentation.resolve","arguments":{"surfaceId":"Web","path":"/tmp/forbidden"}}}),
            json!({"jsonrpc":"2.0","id":"refused","method":"tools/call","params":{"name":"ui.presentation.resolve","arguments":{"surfaceId":"missing"}}}),
        ],
        b"\n",
        true,
    );
    let replay = run_standalone_at(&input, &root);
    let default = resolve_workspace_semantic_presentation_at_path(&root, "web", None)
        .expect("default authority result");
    let dark = resolve_workspace_semantic_presentation_at_path(&root, "web", Some("dark"))
        .expect("dark authority result");
    let cli = Command::new("cargo")
        .args([
            "run",
            "--quiet",
            "-p",
            "jacques-cli",
            "--",
            "presentation",
            "resolve",
            "--workspace",
            root.to_str().expect("UTF-8 workspace"),
            "--surface",
            "web",
            "--mode",
            "dark",
            "--json",
        ])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .expect("CLI should execute");
    assert!(
        cli.status.success(),
        "{}",
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli_json: Value = serde_json::from_slice(&cli.stdout).expect("CLI JSON");
    assert_eq!(
        replay.responses[1]["result"]["structuredContent"],
        serde_json::to_value(default).expect("JSON")
    );
    assert_eq!(
        replay.responses[2]["result"]["structuredContent"],
        serde_json::to_value(dark).expect("JSON")
    );
    assert_eq!(replay.responses[2]["result"]["structuredContent"], cli_json);
    assert_eq!(replay.responses[3]["error"]["code"], -32602);
    assert!(replay.responses[4].get("error").is_none());
    assert_eq!(replay.responses[4]["result"]["isError"], true);
    assert!(replay.responses[4]["result"]["structuredContent"].is_null());
    let refusal: Value = serde_json::from_str(
        replay.responses[4]["result"]["content"][0]["text"]
            .as_str()
            .expect("refusal text"),
    )
    .expect("refusal JSON");
    assert_eq!(refusal["outcome"], "refused");
    assert!(!replay.responses[4].to_string().contains("values"));
    fs::remove_dir_all(root).expect("semantic fixture cleanup");
}

fn load_process_corpus() -> ProcessCorpus {
    let corpus: ProcessCorpus =
        serde_json::from_str(PROCESS_CORPUS).expect("process corpus must remain closed JSON");
    assert_eq!(corpus.schema_version, PROCESS_CORPUS_SCHEMA_VERSION);
    assert_eq!(corpus.kind, PROCESS_CORPUS_KIND);
    assert_eq!(corpus.workspace_identity, FIXTURE_WORKSPACE_IDENTITY);
    assert_eq!(corpus.scenarios.len(), ProcessInput::ALL.len());

    let mut ids = BTreeSet::new();
    let mut inputs = BTreeSet::new();
    for scenario in &corpus.scenarios {
        assert!(
            !scenario.id.is_empty()
                && scenario.id.is_ascii()
                && scenario
                    .id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-'),
            "process corpus scenario id must remain a fixed ASCII slug"
        );
        assert!(ids.insert(scenario.id.as_str()));
        assert!(inputs.insert(scenario.input));
        assert_eq!(scenario.expected_transcript, scenario.input.transcript_id());
    }
    assert_eq!(inputs, BTreeSet::from(ProcessInput::ALL));
    corpus
}

fn load_transcript_corpus() -> BTreeMap<String, TranscriptScenario> {
    let corpus: TranscriptCorpus = serde_json::from_str(TRANSCRIPT_CORPUS)
        .expect("canonical transcript corpus must remain closed JSON");
    assert_eq!(corpus.schema_version, TRANSCRIPT_CORPUS_SCHEMA_VERSION);
    assert_eq!(corpus.kind, TRANSCRIPT_CORPUS_KIND);
    assert_eq!(corpus.workspace_identity, FIXTURE_WORKSPACE_IDENTITY);

    let mut scenarios = BTreeMap::new();
    for scenario in corpus.scenarios {
        assert!(
            scenarios.insert(scenario.id.clone(), scenario).is_none(),
            "canonical transcript ids must remain unique"
        );
    }
    scenarios
}

fn run_standalone(input: &[u8]) -> ChildReplay {
    let workspace = fixture_workspace();
    run_standalone_at(input, &workspace)
}

fn run_standalone_at(input: &[u8], workspace: &Path) -> ChildReplay {
    let before = fixture_tree_digest(workspace);
    let mut child = Command::new(env!("CARGO_BIN_EXE_jacques-mcp"))
        .current_dir(workspace)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("jacques-mcp binary should start");

    // A single inspection transcript can produce more output than a pipe can
    // buffer. Writing it synchronously while leaving stdout unread deadlocks:
    // the child blocks on stdout and the parent blocks on stdin. `wait_with_output`
    // drains stdout/stderr concurrently, so keep the input writer independent
    // and let its drop close stdin when the fixed corpus is fully written.
    let mut stdin = child.stdin.take().expect("stdin should be piped");
    let input = input.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input));

    let output = child
        .wait_with_output()
        .expect("jacques-mcp binary should exit after EOF");
    writer
        .join()
        .expect("fixed process corpus input writer should not panic")
        .expect("fixed process corpus input should write");
    assert!(
        output.status.success(),
        "standalone binary should exit cleanly: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "standalone binary must not write protocol-adjacent stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        fixture_tree_digest(workspace),
        before,
        "standalone binary must not mutate the fixed fixture workspace"
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout should remain UTF-8 JSON lines");
    assert_output_isolated(&stdout);
    let responses = parse_responses(&stdout);
    assert_response_invariants(&responses, &stdout);
    ChildReplay { stdout, responses }
}

fn fixture_workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/minimal")
}

fn semantic_workspace() -> PathBuf {
    let root = std::env::temp_dir().join(format!("jacques-mcp-semantic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("app/src/jacques")).expect("workspace directories");
    let manifest = "schemaVersion: \"1.1\"\nkind: jacques-manifest\nid: mcp-stdio-semantic\nversion: 0.1.0\nrepository:\n  role: application-system\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: app\n    adapter: { id: jacques/react-css-modules, version: ^0.1 }\n    capabilityProfile: full\ngenerated:\n  - path: app/src/jacques\n    owner: web\nvalidation:\n  commands:\n    - id: test\n      argv: [pnpm, test]\n";
    let registry = "schemaVersion: \"1.1\"\nkind: jacques-presentation-registry\nid: mcp-stdio-registry\nversion: 0.1.0\ndefaultMode: light\nmodes: [{ id: light }, { id: dark, extends: light }]\ncapabilityProfiles: [{ id: full }]\nsurfaces: [{ id: web }]\nvariables:\n  - id: canvas\n    type: color\n    kind: color\n    ownership: brand-derived\n    derivesFrom: brand.color.canvas\n    resolution:\n      base: { kind: brand-color, id: brand-blue }\n      modeOverrides:\n        dark: { kind: brand-color, id: neutral-ink }\n";
    let brand = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");
    fs::write(root.join("DESIGN.md"), "# Fixture\n").expect("design fixture");
    fs::write(root.join("jacques.yaml"), manifest).expect("manifest fixture");
    fs::write(root.join("presentation-registry.yaml"), registry).expect("registry fixture");
    fs::write(root.join("brand-snapshot.yaml"), brand).expect("brand fixture");
    let manifest_value = validate_manifest_yaml(manifest)
        .manifest
        .expect("manifest valid");
    let lock = generate_local_lockfile_with_brand(
        &manifest_value,
        &content_digest(manifest.as_bytes()),
        Some(&RegistrySnapshot {
            path: "presentation-registry.yaml".to_owned(),
            contents: registry.to_owned(),
        }),
        Some(&BrandSnapshotSnapshot {
            path: "brand-snapshot.yaml".to_owned(),
            contents: brand.to_owned(),
        }),
    );
    fs::write(
        root.join("jacques.lock.json"),
        lock.canonical_json.expect("lockfile"),
    )
    .expect("lock fixture");
    root
}

fn fixture_tree_digest(root: &Path) -> BTreeMap<PathBuf, String> {
    let mut digests = BTreeMap::new();
    digest_tree(root, root, &mut digests);
    digests
}

fn digest_tree(root: &Path, current: &Path, digests: &mut BTreeMap<PathBuf, String>) {
    let mut entries = fs::read_dir(current)
        .expect("fixture directory should remain readable")
        .collect::<Result<Vec<_>, _>>()
        .expect("fixture directory entries should remain readable");
    entries.sort_by_key(fs::DirEntry::file_name);

    for entry in entries {
        let path = entry.path();
        let metadata =
            fs::symlink_metadata(&path).expect("fixture metadata should remain readable");
        assert!(
            !metadata.file_type().is_symlink(),
            "fixed MCP fixture must not contain symlinks: {}",
            path.display()
        );
        if metadata.is_dir() {
            digest_tree(root, &path, digests);
        } else if metadata.is_file() {
            let relative = path
                .strip_prefix(root)
                .expect("fixture child must be rooted")
                .to_path_buf();
            let bytes = fs::read(&path).expect("fixture file should remain readable");
            digests.insert(relative, format!("{:x}", Sha256::digest(bytes)));
        } else {
            panic!(
                "fixed MCP fixture has an unsupported file type: {}",
                path.display()
            );
        }
    }
}

fn parse_responses(stdout: &str) -> Vec<Value> {
    if stdout.is_empty() {
        return Vec::new();
    }
    assert!(stdout.ends_with('\n'), "every response must be line framed");
    stdout
        .lines()
        .map(|line| {
            assert!(
                !line.is_empty(),
                "stdio output must not contain blank lines"
            );
            serde_json::from_str(line).expect("stdout must contain only JSON-RPC response objects")
        })
        .collect()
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

fn inspection_surface_input() -> Vec<u8> {
    frames(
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
    )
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
            "real MCP process output reflected hostile input"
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
            for child in object.values() {
                assert_no_workspace_paths(child);
            }
        }
        Value::Array(values) => {
            for child in values {
                assert_no_workspace_paths(child);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

fn canonical_responses(values: &[Value]) -> Vec<String> {
    values.iter().map(canonical_json).collect()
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
        Value::Object(values) => {
            let mut members = values
                .iter()
                .map(|(key, value)| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(key).expect("fixed JSON key serializes"),
                        canonical_json(value)
                    )
                })
                .collect::<Vec<_>>();
            members.sort();
            format!("{{{}}}", members.join(","))
        }
    }
}
