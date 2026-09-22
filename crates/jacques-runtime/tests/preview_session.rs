use std::{
    sync::{Arc, Barrier, mpsc},
    thread,
    time::Duration,
};

use jacques_core::validate_presentation_registry_yaml;
use jacques_runtime::{
    PRESENTATION_PREVIEW_CHANGE_SET_SCHEMA_VERSION, PRESENTATION_PREVIEW_SCHEMA_VERSION,
    PreviewAccess, PreviewChange, PreviewSession, PreviewSessionOpen, PreviewSnapshot,
    PreviewStore, REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION,
    ReviewedPresentationRegistryChangeSummary,
};

const REGISTRY: &str = include_str!("../../../design/presentation/registry.yaml");
const SCHEMA: &str = include_str!("../../../schemas/jacques-presentation-preview.schema.json");
const REVIEWED_REGISTRY_PREVIEW_MATCH_SCHEMA: &str = include_str!(
    "../../../schemas/jacques-reviewed-presentation-registry-preview-match.schema.json"
);

fn access() -> PreviewAccess {
    PreviewAccess {
        workspace_id: "workspace-private".into(),
        worktree_id: "worktree-private".into(),
        session_id: "session-private".into(),
        expected_revision: "revision-private".into(),
    }
}

fn registry() -> jacques_core::PresentationRegistry {
    validate_presentation_registry_yaml(REGISTRY)
        .registry
        .expect("checked-in registry is valid")
}

fn open_input(access: PreviewAccess) -> PreviewSessionOpen {
    PreviewSessionOpen {
        access,
        registry: registry(),
        initial_mode: Some("dark".into()),
        initial_profile: None,
    }
}

fn reviewed_summary() -> ReviewedPresentationRegistryChangeSummary {
    ReviewedPresentationRegistryChangeSummary {
        schema_version: "jacques-reviewed-presentation-registry-change/v1",
        plan_id: "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        target_path: "design/presentation/registry.yaml".into(),
        variable_id: "color.canvas".into(),
        mode: "dark".into(),
        before_digest: "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            .into(),
        after_digest: "sha256:cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
            .into(),
        before_value: "#111111".into(),
        after_value: "#000000".into(),
        review_status: "accepted",
    }
}

fn apply_matching_preview_override(
    session: &PreviewSession,
    summary: &ReviewedPresentationRegistryChangeSummary,
) {
    session
        .apply(PreviewChange::SetVariable {
            variable_id: summary.variable_id.clone(),
            value: summary.after_value.clone(),
        })
        .expect("matching preview override applies");
}

fn assert_reviewed_preview_match_reason(
    session: &PreviewSession,
    summary: &ReviewedPresentationRegistryChangeSummary,
    reason: &'static str,
) {
    assert_eq!(
        session
            .reviewed_presentation_registry_preview_match(summary)
            .expect("match is available")
            .reason,
        Some(reason)
    );
}

fn assert_matches_snapshot(
    actual: &jacques_runtime::PreviewSessionSnapshot,
    expected: &PreviewSnapshot,
) {
    assert_eq!(actual.active_mode, expected.active_mode);
    assert_eq!(actual.active_profile, expected.active_profile);
    assert_eq!(actual.overrides, expected.overrides);
    assert_eq!(actual.resolved_values, expected.resolved_values);
    assert_eq!(actual.has_changes, expected.has_changes);
    assert_eq!(actual.can_undo, expected.can_undo);
    assert_eq!(actual.can_redo, expected.can_redo);
    assert_eq!(actual.diagnostics, expected.diagnostics);
}

#[test]
fn session_dtos_never_serialize_private_access_scope() {
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    let snapshot = session.snapshot().expect("snapshot");
    let change = session
        .apply(PreviewChange::SetVariable {
            variable_id: "color.canvas".into(),
            value: "#000000".into(),
        })
        .expect("change applies");

    for json in [
        serde_json::to_string(&snapshot).expect("snapshot JSON"),
        serde_json::to_string(&change).expect("change JSON"),
    ] {
        for forbidden in ["access", "workspace", "worktree", "session", "revision"] {
            assert!(
                !json.contains(forbidden),
                "sanitized DTO leaked '{forbidden}': {json}"
            );
        }
    }
}

#[test]
fn shared_preview_schema_is_valid_and_rejects_private_access() {
    let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("preview schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("preview schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("preview schema compiles");
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    let snapshot =
        serde_json::to_value(session.snapshot().expect("snapshot")).expect("snapshot serializes");
    let change = serde_json::to_value(
        session
            .apply(PreviewChange::SetVariable {
                variable_id: "color.canvas".into(),
                value: "#000000".into(),
            })
            .expect("change applies"),
    )
    .expect("change serializes");
    assert_eq!(
        snapshot["schemaVersion"],
        PRESENTATION_PREVIEW_SCHEMA_VERSION
    );
    assert_eq!(
        change["schemaVersion"],
        PRESENTATION_PREVIEW_CHANGE_SET_SCHEMA_VERSION
    );
    assert!(validator.is_valid(&snapshot), "{snapshot}");
    assert!(validator.is_valid(&change), "{change}");

    let mut leak = snapshot;
    leak["access"] = serde_json::json!({"sessionId": "private"});
    assert!(!validator.is_valid(&leak));
}

#[test]
fn session_transitions_and_refusals_match_the_underlying_store() {
    let scope = access();
    let session = PreviewSession::open(open_input(scope.clone())).expect("session opens");
    let mut store = PreviewStore::new();
    store.open(open_input(scope.clone())).expect("store opens");

    assert_matches_snapshot(
        &session.snapshot().expect("session snapshot"),
        &store.inspect(&scope).expect("store snapshot"),
    );

    let change = PreviewChange::SetVariable {
        variable_id: "color.canvas".into(),
        value: "#000000".into(),
    };
    let session_change = session.apply(change.clone()).expect("session applies");
    let store_change = store.apply(&scope, change).expect("store applies");
    assert_eq!(session_change.change, store_change.change);
    assert_matches_snapshot(&session_change.before, &store_change.before);
    assert_matches_snapshot(&session_change.after, &store_change.after);

    assert_matches_snapshot(
        &session.undo().expect("session undo"),
        &store.undo(&scope).expect("store undo"),
    );
    assert_matches_snapshot(
        &session.redo().expect("session redo"),
        &store.redo(&scope).expect("store redo"),
    );
    assert_matches_snapshot(
        &session.reset().expect("session reset"),
        &store.reset(&scope).expect("store reset"),
    );

    let invalid = PreviewChange::SetMode {
        mode_id: "missing".into(),
    };
    assert_eq!(
        session
            .apply(invalid.clone())
            .expect_err("session refusal")
            .report,
        store
            .apply(&scope, invalid)
            .expect_err("store refusal")
            .report
    );
}

#[test]
fn host_can_close_a_session_after_listener_death() {
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    assert!(session.is_available());
    session.close();
    session.close();
    assert!(!session.is_available());

    for result in [
        session.snapshot().map(|_| ()),
        session
            .apply(PreviewChange::SetMode {
                mode_id: "light".into(),
            })
            .map(|_| ()),
        session.undo().map(|_| ()),
        session.redo().map(|_| ()),
        session.reset().map(|_| ()),
        session
            .reviewed_presentation_registry_preview_match(&reviewed_summary())
            .map(|_| ()),
    ] {
        assert_eq!(
            result
                .expect_err("closed session is unavailable")
                .report
                .diagnostics()[0]
                .code,
            "JACQUES-PREVIEW-013"
        );
    }
}

#[test]
fn reviewed_registry_preview_match_proves_exact_active_preview_without_leaking_contents() {
    let schema: serde_json::Value = serde_json::from_str(REVIEWED_REGISTRY_PREVIEW_MATCH_SCHEMA)
        .expect("preview match schema JSON");
    jsonschema::draft202012::meta::validate(&schema).expect("preview match schema meta-valid");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("preview match schema compiles");
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    let summary = reviewed_summary();

    let before = session
        .reviewed_presentation_registry_preview_match(&summary)
        .expect("available session responds");
    assert!(!before.eligible);
    assert_eq!(before.reason, Some("preview-override-count-mismatch"));

    apply_matching_preview_override(&session, &summary);
    let matched = session
        .reviewed_presentation_registry_preview_match(&summary)
        .expect("available session responds");
    assert!(matched.eligible);
    assert_eq!(matched.reason, None);
    let json = serde_json::to_value(&matched).expect("match serializes");
    assert_eq!(
        json["schemaVersion"],
        REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MATCH_SCHEMA_VERSION
    );
    assert!(validator.is_valid(&json), "{json}");
    let serialized = serde_json::to_string(&matched).expect("match serializes");
    for forbidden in [
        "color.canvas",
        "#000000",
        "workspace",
        "worktree",
        "session",
    ] {
        assert!(
            !serialized.contains(forbidden),
            "preview match leaked '{forbidden}': {serialized}"
        );
    }
}

#[test]
fn reviewed_registry_preview_match_requires_the_exact_current_preview_state() {
    let summary = reviewed_summary();
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    session
        .apply(PreviewChange::SetVariable {
            variable_id: summary.variable_id.clone(),
            value: summary.after_value.clone(),
        })
        .expect("matching preview override applies");
    assert!(
        session
            .reviewed_presentation_registry_preview_match(&summary)
            .expect("match is available")
            .eligible
    );

    session.undo().expect("undo applies");
    assert_reviewed_preview_match_reason(&session, &summary, "preview-override-count-mismatch");
    session.redo().expect("redo applies");
    assert!(
        session
            .reviewed_presentation_registry_preview_match(&summary)
            .expect("match is available")
            .eligible
    );
    session
        .apply(PreviewChange::SetMode {
            mode_id: "light".into(),
        })
        .expect("mode change applies");
    assert_reviewed_preview_match_reason(&session, &summary, "preview-mode-mismatch");
    session
        .apply(PreviewChange::SetMode {
            mode_id: "dark".into(),
        })
        .expect("mode change restores target mode");
    assert!(
        session
            .reviewed_presentation_registry_preview_match(&summary)
            .expect("match is available")
            .eligible
    );

    let extra = PreviewSession::open(open_input(access())).expect("extra session opens");
    apply_matching_preview_override(&extra, &summary);
    extra
        .apply(PreviewChange::SetVariable {
            variable_id: "color.text.primary".into(),
            value: "#ffffff".into(),
        })
        .expect("extra override applies");
    assert_reviewed_preview_match_reason(&extra, &summary, "preview-override-count-mismatch");

    let reset = PreviewSession::open(open_input(access())).expect("reset session opens");
    apply_matching_preview_override(&reset, &summary);
    reset.reset().expect("reset applies");
    assert_reviewed_preview_match_reason(&reset, &summary, "preview-override-count-mismatch");
    apply_matching_preview_override(&reset, &summary);
    assert!(
        reset
            .reviewed_presentation_registry_preview_match(&summary)
            .expect("match is available")
            .eligible
    );

    let mut profile_registry = registry();
    profile_registry.variables[1].constraints.push(
        jacques_core::PresentationConstraint::Profiles {
            allowed: vec!["desktop".into()],
        },
    );
    let profile = PreviewSession::open(PreviewSessionOpen {
        access: access(),
        registry: profile_registry,
        initial_mode: Some("dark".into()),
        initial_profile: None,
    })
    .expect("profile session opens");
    apply_matching_preview_override(&profile, &summary);
    profile
        .apply(PreviewChange::SetProfile {
            profile_id: Some("desktop".into()),
        })
        .expect("profile change applies");
    assert_reviewed_preview_match_reason(&profile, &summary, "preview-profile-active");
    profile
        .apply(PreviewChange::SetProfile { profile_id: None })
        .expect("profile clears");
    assert!(
        profile
            .reviewed_presentation_registry_preview_match(&summary)
            .expect("match is available")
            .eligible
    );
}

#[test]
fn reviewed_registry_preview_match_holds_the_session_lock_through_the_continuation() {
    let summary = reviewed_summary();
    let session = Arc::new(PreviewSession::open(open_input(access())).expect("session opens"));
    apply_matching_preview_override(&session, &summary);

    let (entered_send, entered_receive) = mpsc::channel();
    let (release_send, release_receive) = mpsc::channel();
    let continuation_session = Arc::clone(&session);
    let continuation_summary = summary.clone();
    let continuation = thread::spawn(move || {
        continuation_session
            .with_reviewed_presentation_registry_preview_match(
                &continuation_summary,
                || {
                    entered_send.send(()).expect("continuation reports entry");
                    release_receive
                        .recv()
                        .expect("continuation receives release");
                    "source write completed"
                },
                |_| false,
            )
            .expect("match check succeeds")
    });

    entered_receive
        .recv_timeout(Duration::from_secs(1))
        .expect("continuation should hold the matching preview lock");
    let start = Arc::new(Barrier::new(2));
    let (mutated_send, mutated_receive) = mpsc::channel();
    let mutation_session = Arc::clone(&session);
    let mutation_start = Arc::clone(&start);
    let mutation = thread::spawn(move || {
        mutation_start.wait();
        let result = mutation_session.apply(PreviewChange::SetVariable {
            variable_id: "color.text.primary".into(),
            value: "#ffffff".into(),
        });
        mutated_send
            .send(result.is_ok())
            .expect("mutation reports completion");
    });
    start.wait();
    assert!(
        mutated_receive
            .recv_timeout(Duration::from_millis(100))
            .is_err(),
        "a preview mutation must wait while the source decision is in progress"
    );
    release_send.send(()).expect("continuation releases");
    assert_eq!(
        continuation.join().expect("continuation joins"),
        Some("source write completed")
    );
    assert!(
        mutated_receive
            .recv_timeout(Duration::from_secs(1))
            .expect("mutation completes after continuation")
    );
    mutation.join().expect("mutation joins");
    assert_reviewed_preview_match_reason(&session, &summary, "preview-override-count-mismatch");
}

#[test]
fn reviewed_registry_preview_match_can_invalidate_the_session_before_unlocking() {
    let summary = reviewed_summary();
    let session = PreviewSession::open(open_input(access())).expect("session opens");
    apply_matching_preview_override(&session, &summary);

    assert_eq!(
        session
            .with_reviewed_presentation_registry_preview_match(&summary, || "written", |_| true)
            .expect("match check succeeds"),
        Some("written")
    );
    assert!(!session.is_available());
    assert_eq!(
        session
            .snapshot()
            .expect_err("invalidated session refuses later preview reads")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-013"
    );
}
