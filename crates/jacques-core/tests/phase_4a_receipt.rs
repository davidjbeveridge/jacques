use jacques_core::{content_digest, validate_phase_4a_receipt_json};
use serde_json::{Value, json};

fn runtime_evidence(target: &str, outcome: &str) -> Value {
    let result = format!(
        r#"{{"schemaVersion":"jacques-phase-4a-runtime-result/v1","target":"{target}","runId":"cccccccccccccccccccccccccccccccc","outcome":"{outcome}"}}"#
    );
    json!({
        "result": serde_json::from_str::<Value>(&result).unwrap(),
        "resultTranscriptSha256": content_digest(format!("JACQUES_PHASE_4A_RUNTIME_RESULT {result}").as_bytes()),
        "hostPlatform": "darwin"
    })
}

fn v() -> Value {
    let mut x = json!({"schemaVersion":"jacques-phase-4a-receipt/v1","kind":"jacques-phase-4a-receipt","target":"react-vite","adapter":{"id":"jacques/react","version":"0.1.0"},"surface":"web","fixture":{"id":"react-vite","root":"fixtures/react-vite-bindings","inputDigest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},"execution":{"commandId":"phase-4a.receipt.react-vite.v1","command":"bash scripts/validate-react-vite-ssr-fixture.sh","runner":"scripts/validate-react-vite-ssr-fixture.sh","runnerSha256":"sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","hostProfile":"vite","runtimeEvidence":runtime_evidence("react-vite", "passed")},"commonContract":{},"keyboardCapability":"supported","platformCapabilities":{"darwin":"supported","linux":"supported","win32":"unsupported"},"targetResult":{"status":"passed","verifier":"scripts/validate-react-vite-ssr-fixture.sh"},"explicitDeviations":[],"outcome":"passed"});
    for k in [
        "semantic-token-variant-state",
        "controlled-toggle-input-retention",
        "child-slot-event",
        "css-modules-frame",
        "keyboard-accessible-control",
        "keyboard-enter",
        "keyboard-space",
    ] {
        x["commonContract"][k] = json!({"status":"passed"});
    }
    x
}

fn tauri_v() -> Value {
    let mut x = v();
    x["target"] = json!("tauri-react");
    x["adapter"]["id"] = json!("jacques/tauri");
    x["surface"] = json!("desktop");
    x["fixture"]["id"] = json!("tauri-react");
    x["fixture"]["root"] = json!("fixtures/tauri-react-static");
    x["execution"]["commandId"] = json!("phase-4a.receipt.tauri-react.v1");
    x["execution"]["command"] = json!("node scripts/validate-tauri-react-runtime-fixture.mjs");
    x["execution"]["runner"] = json!("scripts/validate-tauri-react-runtime-fixture.mjs");
    x["execution"]["hostProfile"] = json!("macos-tauri-webview");
    x["execution"]["runtimeEvidence"] = runtime_evidence("tauri-react", "passed");
    x["targetResult"]["verifier"] = json!("scripts/validate-tauri-react-runtime-fixture.mjs");
    x["platformCapabilities"]["linux"] = json!("unsupported");
    x["explicitDeviations"] = json!([
        {"requirement":"browser-dom-accessibility-tree","reason":"bounded native host exposes macOS AX/native state rather than a Chromium DOM AX tree"},
        {"requirement":"native-live-region-observation","reason":"macOS AX does not expose the polite live-region node/text; authored role/live/atomic contract is statically checked while native AX verifies the control state"},
        {"requirement":"native-shell-runtime","reason":"native app/WebView build and interaction are verified instead of web SSR/hydration"}
    ]);
    x
}
#[test]
fn accepts() {
    assert!(validate_phase_4a_receipt_json(&serde_json::to_string(&v()).unwrap()).is_valid());
    assert!(validate_phase_4a_receipt_json(&serde_json::to_string(&tauri_v()).unwrap()).is_valid());
}

#[test]
fn rejects_invalid_target_specific_deviations() {
    let mut missing_tauri_deviation = tauri_v();
    missing_tauri_deviation["explicitDeviations"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&missing_tauri_deviation).unwrap())
            .is_valid()
    );

    let mut changed_tauri_deviation = tauri_v();
    changed_tauri_deviation["explicitDeviations"][1]["reason"] = json!("changed");
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&changed_tauri_deviation).unwrap())
            .is_valid()
    );

    let mut web_deviation = v();
    web_deviation["explicitDeviations"] = json!([{
        "requirement": "native-shell-runtime",
        "reason": "not applicable to a web target"
    }]);
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&web_deviation).unwrap()).is_valid()
    );
}
#[test]
fn rejects_mutations() {
    for (k, x) in [
        ("keyboardCapability", json!("unsupported")),
        ("target", json!("vue-vite")),
        ("execution.command", json!("wrong")),
    ] {
        let mut y = v();
        if k.starts_with("execution.") {
            y["execution"]["command"] = x;
        } else {
            y[k] = x;
        }
        assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&y).unwrap()).is_valid());
    }
    let mut y = v();
    y["fixture"]["inputDigest"] = json!("bad");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&y).unwrap()).is_valid());
    let mut platform = v();
    platform["platformCapabilities"]["win32"] = json!("supported");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&platform).unwrap()).is_valid());
    let mut transcript = v();
    transcript["execution"]["runtimeEvidence"]["resultTranscriptSha256"] =
        json!("sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&transcript).unwrap()).is_valid()
    );
    let mut unsupported_host = v();
    unsupported_host["execution"]["runtimeEvidence"]["hostPlatform"] = json!("win32");
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&unsupported_host).unwrap())
            .is_valid()
    );
}
#[test]
fn rejects_missing_probe() {
    let mut y = v();
    y["commonContract"]
        .as_object_mut()
        .unwrap()
        .remove("keyboard-space");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&y).unwrap()).is_valid());
}

#[test]
fn rejects_inconsistent_blocked_and_failed_outcomes() {
    let mut blocked = v();
    blocked["outcome"] = json!("blocked");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&blocked).unwrap()).is_valid());

    let mut blocked_with_failure = v();
    blocked_with_failure["outcome"] = json!("blocked");
    blocked_with_failure["commonContract"]["css-modules-frame"]["status"] = json!("failed");
    assert!(
        !validate_phase_4a_receipt_json(&serde_json::to_string(&blocked_with_failure).unwrap())
            .is_valid()
    );

    let mut failed = v();
    failed["outcome"] = json!("failed");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&failed).unwrap()).is_valid());
    let mut version = v();
    version["adapter"]["version"] = json!("0.2.0");
    assert!(!validate_phase_4a_receipt_json(&serde_json::to_string(&version).unwrap()).is_valid());
}

#[test]
fn accepts_only_the_aggregate_outcome() {
    let mut blocked = v();
    blocked["commonContract"]["keyboard-space"]["status"] = json!("blocked");
    blocked["outcome"] = json!("blocked");
    assert!(validate_phase_4a_receipt_json(&serde_json::to_string(&blocked).unwrap()).is_valid());

    let mut failed = v();
    failed["targetResult"]["status"] = json!("failed");
    failed["execution"]["runtimeEvidence"] = runtime_evidence("react-vite", "failed");
    failed["outcome"] = json!("failed");
    assert!(validate_phase_4a_receipt_json(&serde_json::to_string(&failed).unwrap()).is_valid());
}
