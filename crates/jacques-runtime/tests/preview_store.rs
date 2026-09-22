use jacques_core::{PresentationConstraint, validate_presentation_registry_yaml};
use jacques_runtime::{
    MAX_PREVIEW_HISTORY, MAX_PREVIEW_IDENTIFIER_BYTES, MAX_PREVIEW_VALUE_BYTES, PreviewAccess,
    PreviewChange, PreviewSessionOpen, PreviewStore,
};

const REGISTRY: &str = include_str!("../../../design/presentation/registry.yaml");
const ENRICHED_CONSTRAINT_REGISTRY: &str = r##"
schemaVersion: "1.0"
kind: jacques-presentation-registry
id: preview-constraints
version: 1.0.0
defaultMode: light
modes:
  - id: light
variables:
  - id: color.canvas
    type: color
    domain: canvas
    label: Canvas
    description: Application canvas.
    kind: color
    ownership: application-owned
    defaultValue: "#ffffff"
    values:
      light: "#ffffff"
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light]
  - id: color.text
    type: color
    domain: text
    label: Text
    description: Primary text.
    kind: color
    ownership: application-owned
    defaultValue: "#000000"
    values:
      light: "#000000"
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light]
    constraints:
      - kind: contrast
        foreground: color.text
        background: color.canvas
        minimumRatio: 4.5
  - id: control.height
    type: length
    domain: control
    label: Control height
    description: Compact control height.
    kind: length
    ownership: application-owned
    defaultValue: 40px
    values:
      light: 40px
    editableInDev: true
    allowedScopes: [web]
    allowedModes: [light]
    constraints:
      - kind: minimum
        value: 32
      - kind: maximum
        value: 48
      - kind: step
        value: 4
      - kind: unit
        value: px
"##;

fn access() -> PreviewAccess {
    PreviewAccess {
        workspace_id: "workspace-a".into(),
        worktree_id: "worktree-a".into(),
        session_id: "studio-a".into(),
        expected_revision: "sha256:one".into(),
    }
}

fn registry() -> jacques_core::PresentationRegistry {
    let validation = validate_presentation_registry_yaml(REGISTRY);
    assert!(validation.is_valid());
    validation.registry.expect("registry")
}

fn enriched_constraint_registry() -> jacques_core::PresentationRegistry {
    let validation = validate_presentation_registry_yaml(ENRICHED_CONSTRAINT_REGISTRY);
    assert!(
        validation.is_valid(),
        "{:#?}",
        validation.report.diagnostics()
    );
    validation.registry.expect("enriched registry")
}

#[test]
fn preview_is_scoped_to_exact_workspace_worktree_session_and_revision() {
    let mut store = PreviewStore::new();
    let scope = access();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: registry(),
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");

    let mut wrong_worktree = scope.clone();
    wrong_worktree.worktree_id = "worktree-b".into();
    assert_eq!(
        store
            .inspect(&wrong_worktree)
            .expect_err("scope mismatch")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-002"
    );
    let mut drifted = scope;
    drifted.expected_revision = "sha256:two".into();
    assert_eq!(
        store
            .inspect(&drifted)
            .expect_err("revision drift")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-003"
    );
}

#[test]
fn validates_unknown_locked_and_constraint_violating_overrides() {
    let mut constrained = registry();
    constrained.variables[0]
        .constraints
        .push(PresentationConstraint::EnumValues {
            values: vec!["#ffffff".into()],
        });
    let scope = access();
    let mut store = PreviewStore::new();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: constrained,
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");

    for (variable_id, value, expected) in [
        ("unknown.variable", "x", "JACQUES-PREVIEW-005"),
        ("typography.ui.family", "Arial", "JACQUES-PREVIEW-006"),
        ("color.canvas", "#000000", "JACQUES-PREVIEW-009"),
    ] {
        assert_eq!(
            store
                .apply(
                    &scope,
                    PreviewChange::SetVariable {
                        variable_id: variable_id.into(),
                        value: value.into()
                    }
                )
                .expect_err("invalid override")
                .report
                .diagnostics()[0]
                .code,
            expected
        );
    }
}

#[test]
fn enforces_step_and_contrast_against_the_candidate_preview_state() {
    let scope = access();
    let mut store = PreviewStore::new();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: enriched_constraint_registry(),
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");

    for value in ["33px", "49px"] {
        assert_eq!(
            store
                .apply(
                    &scope,
                    PreviewChange::SetVariable {
                        variable_id: "control.height".into(),
                        value: value.into(),
                    },
                )
                .expect_err("numeric constraint violation")
                .report
                .diagnostics()[0]
                .code,
            "JACQUES-PREVIEW-009"
        );
    }
    assert_eq!(
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.text".into(),
                    value: "#777777".into(),
                },
            )
            .expect_err("candidate contrast violation")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-009"
    );
    assert_eq!(
        store
            .inspect(&scope)
            .expect("failed change is not retained")
            .resolved_values["color.text"],
        "#000000"
    );
    store
        .apply(
            &scope,
            PreviewChange::SetVariable {
                variable_id: "color.canvas".into(),
                value: "#777777".into(),
            },
        )
        .expect("contrast-valid background override");
    assert_eq!(
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.text".into(),
                    value: "#333333".into(),
                },
            )
            .expect_err("contrast uses the existing background override")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-009"
    );
    assert_eq!(
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.canvas".into(),
                    value: "#eeeeee".into(),
                },
            )
            .expect("valid candidate contrast")
            .after
            .resolved_values["color.canvas"],
        "#eeeeee"
    );
}

#[test]
fn applies_immediately_and_supports_undo_redo_and_reset_to_open_state() {
    let scope = access();
    let mut store = PreviewStore::new();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: registry(),
            initial_mode: Some("dark".into()),
            initial_profile: None,
        })
        .expect("session opens");
    let change = store
        .apply(
            &scope,
            PreviewChange::SetVariable {
                variable_id: "color.canvas".into(),
                value: "#000000".into(),
            },
        )
        .expect("applies");
    assert_eq!(change.before.resolved_values["color.canvas"], "#102b3a");
    assert_eq!(change.after.resolved_values["color.canvas"], "#000000");
    assert_eq!(change.after.overrides.len(), 1);
    assert!(change.after.has_changes);

    assert_eq!(
        store.undo(&scope).expect("undo").resolved_values["color.canvas"],
        "#102b3a"
    );
    assert!(store.inspect(&scope).expect("inspect").can_redo);
    assert_eq!(
        store.redo(&scope).expect("redo").resolved_values["color.canvas"],
        "#000000"
    );
    let reset = store.reset(&scope).expect("reset");
    assert_eq!(reset.active_mode, "dark");
    assert!(reset.overrides.is_empty());
    assert!(!reset.has_changes);
    assert_eq!(reset.resolved_values["color.canvas"], "#102b3a");
}

#[test]
fn review_readiness_tracks_mode_and_profile_changes_and_clears_on_undo_or_reset() {
    let scope = access();
    let mut constrained_registry = registry();
    constrained_registry.variables[0]
        .constraints
        .push(PresentationConstraint::Profiles {
            allowed: vec!["desktop".into()],
        });
    let mut store = PreviewStore::new();
    let opened = store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: constrained_registry,
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");
    assert!(!opened.has_changes);

    let mode = store
        .apply(
            &scope,
            PreviewChange::SetMode {
                mode_id: "dark".into(),
            },
        )
        .expect("mode applies");
    assert!(mode.after.has_changes);
    assert!(!store.undo(&scope).expect("undo mode").has_changes);

    let profile = store
        .apply(
            &scope,
            PreviewChange::SetProfile {
                profile_id: Some("desktop".into()),
            },
        )
        .expect("profile applies");
    assert!(profile.after.has_changes);
    assert!(!store.reset(&scope).expect("reset profile").has_changes);
}

#[test]
fn snapshots_and_diagnostics_are_deterministic() {
    let scope = access();
    let mut first = PreviewStore::new();
    let mut second = PreviewStore::new();
    for store in [&mut first, &mut second] {
        store
            .open(PreviewSessionOpen {
                access: scope.clone(),
                registry: registry(),
                initial_mode: None,
                initial_profile: None,
            })
            .expect("session opens");
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.surface".into(),
                    value: "#eeeeee".into(),
                },
            )
            .expect("applies");
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.canvas".into(),
                    value: "#dddddd".into(),
                },
            )
            .expect("applies");
    }
    assert_eq!(
        serde_json::to_string(&first.inspect(&scope).expect("snapshot")).expect("json"),
        serde_json::to_string(&second.inspect(&scope).expect("snapshot")).expect("json")
    );
    let diagnostics = first
        .apply(
            &scope,
            PreviewChange::SetMode {
                mode_id: "missing".into(),
            },
        )
        .expect_err("invalid mode")
        .report
        .diagnostics()
        .to_vec();
    assert_eq!(
        diagnostics,
        jacques_types::ValidationReport::new(diagnostics.clone()).diagnostics()
    );
}

#[test]
fn refuses_unsafe_or_nonfinite_values_and_oversized_inputs() {
    let scope = access();
    let mut store = PreviewStore::new();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: registry(),
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");

    for value in [
        "#fff",
        "#fff; color: red",
        "url(https://example.test/x)",
        "var(--untrusted-color)",
    ] {
        assert_eq!(
            store
                .apply(
                    &scope,
                    PreviewChange::SetVariable {
                        variable_id: "color.canvas".into(),
                        value: value.into(),
                    },
                )
                .expect_err("unsafe value is refused")
                .report
                .diagnostics()[0]
                .code,
            "JACQUES-PREVIEW-009"
        );
    }
    for value in ["NaNpx", "infpx"] {
        assert_eq!(
            store
                .apply(
                    &scope,
                    PreviewChange::SetVariable {
                        variable_id: "space.layout.default".into(),
                        value: value.into(),
                    },
                )
                .expect_err("nonfinite value is refused")
                .report
                .diagnostics()[0]
                .code,
            "JACQUES-PREVIEW-009"
        );
    }
    for value in ["16ms", "16deg", "1em"] {
        assert_eq!(
            store
                .apply(
                    &scope,
                    PreviewChange::SetVariable {
                        variable_id: "space.layout.default".into(),
                        value: value.into(),
                    },
                )
                .expect_err("non-length unit is refused")
                .report
                .diagnostics()[0]
                .code,
            "JACQUES-PREVIEW-009"
        );
    }

    let oversized_id = "m".repeat(MAX_PREVIEW_IDENTIFIER_BYTES + 1);
    assert_eq!(
        store
            .apply(
                &scope,
                PreviewChange::SetMode {
                    mode_id: oversized_id,
                },
            )
            .expect_err("oversized identifier")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-012"
    );
    assert_eq!(
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.canvas".into(),
                    value: "#".to_owned() + &"a".repeat(MAX_PREVIEW_VALUE_BYTES),
                },
            )
            .expect_err("oversized value")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-009"
    );
}

#[test]
fn retains_a_bounded_deterministic_history() {
    let scope = access();
    let mut store = PreviewStore::new();
    store
        .open(PreviewSessionOpen {
            access: scope.clone(),
            registry: registry(),
            initial_mode: None,
            initial_profile: None,
        })
        .expect("session opens");
    for index in 0..=MAX_PREVIEW_HISTORY {
        store
            .apply(
                &scope,
                PreviewChange::SetVariable {
                    variable_id: "color.canvas".into(),
                    value: format!("#{index:06x}"),
                },
            )
            .expect("change applies");
    }
    for _ in 0..MAX_PREVIEW_HISTORY {
        store.undo(&scope).expect("retained undo applies");
    }
    assert_eq!(
        store
            .undo(&scope)
            .expect_err("oldest state was evicted")
            .report
            .diagnostics()[0]
            .code,
        "JACQUES-PREVIEW-010"
    );
}
