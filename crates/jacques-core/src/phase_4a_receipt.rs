//! Strict Phase 4A receipt contract.
use crate::content_digest;
use serde::{Deserialize, Serialize};
use serde_json::Value;
const SCHEMA: &str = include_str!("../../../schemas/jacques-phase-4a-receipt.schema.json");
pub const PHASE_4A_RECEIPT_SCHEMA_VERSION: &str = "jacques-phase-4a-receipt/v1";
const TAURI_EXPLICIT_DEVIATIONS: [(&str, &str); 3] = [
    (
        "browser-dom-accessibility-tree",
        "bounded native host exposes macOS AX/native state rather than a Chromium DOM AX tree",
    ),
    (
        "native-live-region-observation",
        "macOS AX does not expose the polite live-region node/text; authored role/live/atomic contract is statically checked while native AX verifies the control state",
    ),
    (
        "native-shell-runtime",
        "native app/WebView build and interaction are verified instead of web SSR/hydration",
    ),
];
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase4aReceipt {
    #[serde(rename = "schemaVersion")]
    pub schema_version: String,
    pub kind: String,
    pub target: String,
    pub adapter: Adapter,
    pub surface: String,
    pub fixture: Fixture,
    pub execution: Execution,
    #[serde(rename = "commonContract")]
    pub common_contract: CommonContract,
    #[serde(rename = "keyboardCapability")]
    pub keyboard_capability: KeyboardCapability,
    #[serde(rename = "platformCapabilities")]
    pub platform_capabilities: PlatformCapabilities,
    #[serde(rename = "targetResult")]
    pub target_result: TargetResult,
    #[serde(rename = "explicitDeviations")]
    pub explicit_deviations: Vec<Deviation>,
    pub outcome: Outcome,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Adapter {
    pub id: String,
    pub version: String,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub id: String,
    pub root: String,
    #[serde(rename = "inputDigest")]
    pub input_digest: String,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    #[serde(rename = "commandId")]
    pub command_id: String,
    pub command: String,
    pub runner: String,
    #[serde(rename = "runnerSha256")]
    pub runner_sha256: String,
    #[serde(rename = "hostProfile")]
    pub host_profile: String,
    #[serde(rename = "runtimeEvidence")]
    pub runtime_evidence: RuntimeEvidence,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeEvidence {
    pub result: RuntimeResult,
    #[serde(rename = "resultTranscriptSha256")]
    pub result_transcript_sha256: String,
    #[serde(rename = "hostPlatform")]
    pub host_platform: HostPlatform,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeResult {
    #[serde(rename = "schemaVersion")]
    pub schema_version: String,
    pub target: String,
    #[serde(rename = "runId")]
    pub run_id: String,
    pub outcome: CheckStatus,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HostPlatform {
    Darwin,
    Linux,
    Win32,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResultStatus {
    pub status: CheckStatus,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CommonContract {
    #[serde(rename = "semantic-token-variant-state")]
    pub semantic_token_variant_state: ResultStatus,
    #[serde(rename = "controlled-toggle-input-retention")]
    pub controlled_toggle_input_retention: ResultStatus,
    #[serde(rename = "child-slot-event")]
    pub child_slot_event: ResultStatus,
    #[serde(rename = "css-modules-frame")]
    pub css_modules_frame: ResultStatus,
    #[serde(rename = "keyboard-accessible-control")]
    pub keyboard_accessible_control: ResultStatus,
    #[serde(rename = "keyboard-enter")]
    pub keyboard_enter: ResultStatus,
    #[serde(rename = "keyboard-space")]
    pub keyboard_space: ResultStatus,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TargetResult {
    pub status: CheckStatus,
    pub verifier: String,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Deviation {
    pub requirement: String,
    pub reason: String,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Passed,
    Blocked,
    Failed,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyboardCapability {
    Supported,
    Unsupported,
}
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlatformCapabilities {
    pub darwin: PlatformCapability,
    pub linux: PlatformCapability,
    pub win32: PlatformCapability,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformCapability {
    Supported,
    Unsupported,
}
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    Blocked,
    Failed,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Phase4aReceiptValidation {
    pub receipt: Option<Phase4aReceipt>,
    pub errors: Vec<String>,
}
impl Phase4aReceiptValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.receipt.is_some() && self.errors.is_empty()
    }
}
/// # Panics
///
/// Panics only if the checked-in schema is invalid.
#[must_use]
pub fn validate_phase_4a_receipt_json(source: &str) -> Phase4aReceiptValidation {
    let raw: Value = match serde_json::from_str(source) {
        Ok(v) => v,
        Err(e) => return invalid(format!("invalid JSON: {e}")),
    };
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let mut errors = validator
        .iter_errors(&raw)
        .map(|e| e.to_string())
        .collect::<Vec<_>>();
    let receipt = serde_json::from_value::<Phase4aReceipt>(raw)
        .map_err(|e| errors.push(format!("typed decode failed: {e}")))
        .ok();
    if let Some(ref r) = receipt {
        validate_semantics(r, &mut errors);
    }
    if errors.is_empty() {
        Phase4aReceiptValidation { receipt, errors }
    } else {
        Phase4aReceiptValidation {
            receipt: None,
            errors,
        }
    }
}
fn validate_semantics(r: &Phase4aReceipt, e: &mut Vec<String>) {
    let x = match r.target.as_str() {
        "react-vite" => (
            "jacques/react",
            "web",
            "fixtures/react-vite-bindings",
            "vite",
            "scripts/validate-react-vite-ssr-fixture.sh",
            "phase-4a.receipt.react-vite.v1",
            "bash scripts/validate-react-vite-ssr-fixture.sh",
        ),
        "vue-vite" => (
            "jacques/vue",
            "web",
            "fixtures/vue-css-modules",
            "vite",
            "scripts/validate-vue-vite-ssr-fixture.sh",
            "phase-4a.receipt.vue-vite.v1",
            "bash scripts/validate-vue-vite-ssr-fixture.sh",
        ),
        "solid-vite" => (
            "jacques/solid",
            "web",
            "fixtures/solid-css-modules",
            "vite",
            "scripts/validate-solid-vite-ssr-fixture.sh",
            "phase-4a.receipt.solid-vite.v1",
            "bash scripts/validate-solid-vite-ssr-fixture.sh",
        ),
        "svelte-vite" => (
            "jacques/svelte",
            "web",
            "fixtures/svelte-css-modules",
            "vite",
            "scripts/validate-svelte-vite-ssr-fixture.sh",
            "phase-4a.receipt.svelte-vite.v1",
            "bash scripts/validate-svelte-vite-ssr-fixture.sh",
        ),
        "tauri-react" => (
            "jacques/tauri",
            "desktop",
            "fixtures/tauri-react-static",
            "macos-tauri-webview",
            "scripts/validate-tauri-react-runtime-fixture.mjs",
            "phase-4a.receipt.tauri-react.v1",
            "node scripts/validate-tauri-react-runtime-fixture.mjs",
        ),
        _ => return,
    };
    if (
        r.adapter.id.as_str(),
        r.adapter.version.as_str(),
        r.surface.as_str(),
        r.fixture.root.as_str(),
        r.execution.host_profile.as_str(),
        r.execution.runner.as_str(),
        r.execution.command_id.as_str(),
        r.execution.command.as_str(),
        r.target_result.verifier.as_str(),
    ) != (x.0, "0.1.0", x.1, x.2, x.3, x.4, x.5, x.6, x.4)
    {
        e.push("target mapping is invalid".into());
    }
    if r.fixture.id != r.target {
        e.push("fixture id must equal target".into());
    }
    if r.platform_capabilities != expected_platform_capabilities(&r.target) {
        e.push("platform capability statement is invalid for target".into());
    }
    for h in [&r.fixture.input_digest, &r.execution.runner_sha256] {
        if !is_hash(h) {
            e.push("invalid sha256 digest".into());
        }
    }
    validate_runtime_evidence(r, e);
    validate_outcome(r, e);
    let expected_deviations = if r.target == "tauri-react" {
        &TAURI_EXPLICIT_DEVIATIONS[..]
    } else {
        &[]
    };
    if r.explicit_deviations.len() != expected_deviations.len()
        || r.explicit_deviations.iter().zip(expected_deviations).any(
            |(actual, (requirement, reason))| {
                actual.requirement != *requirement || actual.reason != *reason
            },
        )
    {
        e.push("explicit deviations are invalid for target".into());
    }
}
fn validate_runtime_evidence(r: &Phase4aReceipt, e: &mut Vec<String>) {
    let evidence = &r.execution.runtime_evidence;
    if evidence.result.schema_version != "jacques-phase-4a-runtime-result/v1"
        || evidence.result.target != r.target
        || evidence.result.outcome != r.target_result.status
    {
        e.push("runtime evidence result is invalid for target".into());
    }
    let transcript = format!(
        "JACQUES_PHASE_4A_RUNTIME_RESULT {}",
        serde_json::to_string(&evidence.result).expect("runtime evidence serializes")
    );
    if !is_hash(&evidence.result_transcript_sha256)
        || evidence.result_transcript_sha256 != content_digest(transcript.as_bytes())
    {
        e.push("runtime evidence transcript digest is invalid".into());
    }
    let supported = match evidence.host_platform {
        HostPlatform::Darwin => r.platform_capabilities.darwin,
        HostPlatform::Linux => r.platform_capabilities.linux,
        HostPlatform::Win32 => r.platform_capabilities.win32,
    };
    if !matches!(supported, PlatformCapability::Supported) {
        e.push("runtime evidence host is unsupported for target".into());
    }
}
fn validate_outcome(r: &Phase4aReceipt, e: &mut Vec<String>) {
    let probes = [
        &r.common_contract.semantic_token_variant_state,
        &r.common_contract.controlled_toggle_input_retention,
        &r.common_contract.child_slot_event,
        &r.common_contract.css_modules_frame,
        &r.common_contract.keyboard_accessible_control,
        &r.common_contract.keyboard_enter,
        &r.common_contract.keyboard_space,
    ];
    let expected = if probes
        .iter()
        .any(|x| matches!(x.status, CheckStatus::Failed))
        || matches!(r.target_result.status, CheckStatus::Failed)
    {
        Outcome::Failed
    } else if probes
        .iter()
        .all(|x| matches!(x.status, CheckStatus::Passed))
        && matches!(r.keyboard_capability, KeyboardCapability::Supported)
        && matches!(r.target_result.status, CheckStatus::Passed)
    {
        Outcome::Passed
    } else {
        Outcome::Blocked
    };
    if r.outcome != expected {
        e.push("outcome must match the aggregate probe, capability, and target result".into());
    }
}
fn expected_platform_capabilities(target: &str) -> PlatformCapabilities {
    PlatformCapabilities {
        darwin: PlatformCapability::Supported,
        linux: if target == "tauri-react" {
            PlatformCapability::Unsupported
        } else {
            PlatformCapability::Supported
        },
        win32: PlatformCapability::Unsupported,
    }
}
fn is_hash(s: &str) -> bool {
    s.len() == 71
        && s.starts_with("sha256:")
        && s[7..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
fn invalid(e: String) -> Phase4aReceiptValidation {
    Phase4aReceiptValidation {
        receipt: None,
        errors: vec![e],
    }
}
