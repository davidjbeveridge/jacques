use jacques_core::{
    DeclaredReactSurface, StrictSimpleBaseline, StrictSimpleSnapshot,
    build_strict_simple_baseline_proposal, compare_strict_simple_baseline,
    detect_strict_simple_runtime_css_in_js, parse_canonical_strict_simple_baseline_json,
    serialize_strict_simple_baseline_json, validate_baseline_binding_for_manifest,
    validate_baseline_binding_for_surface, validate_manifest_yaml,
};
use jacques_types::PolicyBaselineBinding;

const MINIMAL: &str = include_str!("../../../fixtures/minimal/jacques.yaml");

fn surface() -> DeclaredReactSurface {
    DeclaredReactSurface {
        id: "web".into(),
        path: "app".into(),
        adapter_id: "jacques/react-css-modules".into(),
        adapter_version: "^0.1".into(),
    }
}
fn detected(content: &str) -> Vec<jacques_core::StrictSimpleDetectedFinding> {
    detect_strict_simple_runtime_css_in_js(
        &surface(),
        &[StrictSimpleSnapshot {
            path: "src/view.tsx".into(),
            content: content.into(),
        }],
    )
}
fn baseline(content: &str) -> StrictSimpleBaseline {
    StrictSimpleBaseline {
        schema_version: "jacques-strict-simple-baseline/v1".into(),
        kind: "jacques-strict-simple-baseline".into(),
        policy_id: "strict-simple".into(),
        detector_version: "strict-simple-managed-react/v1".into(),
        workspace_id: "workspace".into(),
        surface_bindings: vec![jacques_core::StrictSimpleSurfaceBinding {
            id: "web".into(),
            path: "app".into(),
            adapter_id: "jacques/react-css-modules".into(),
            adapter_version: "^0.1".into(),
        }],
        findings: detected(content).into_iter().map(|x| x.finding).collect(),
    }
}

#[test]
fn manifest_baseline_binding_accepts_only_jacques_exact_envelope() {
    let binding = "  baseline:\n    schemaVersion: jacques-policy-baseline-binding/v1\n    policyId: strict-simple\n    path: .jacques/policy/strict-simple-baseline.json\n    sha256: sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n";
    assert!(
        validate_manifest_yaml(&MINIMAL.replace(
            "  releaseChannel: development\n",
            &format!("  releaseChannel: development\n{binding}")
        ))
        .is_valid()
    );
    let invalid = MINIMAL
        .replace("profile: jacques", "profile: portable")
        .replace(
            "  releaseChannel: development\n",
            &format!("  releaseChannel: development\n{binding}"),
        );
    assert!(
        validate_manifest_yaml(&invalid)
            .report
            .diagnostics()
            .iter()
            .any(|d| d.code == "JACQUES-MANIFEST-016")
    );
}

#[test]
fn detector_is_narrow_and_stable() {
    let content = "import styled from 'styled-components';\nconst x = require('styled-components');\nimport('styled-components');\n";
    let found = detected(content);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 1);
    assert_eq!(found[0].finding.count, 1);
    assert!(
        detect_strict_simple_runtime_css_in_js(
            &surface(),
            &[StrictSimpleSnapshot {
                path: "src/view.test.tsx".into(),
                content: content.into()
            }]
        )
        .is_empty()
    );
}

#[test]
fn detector_ignores_import_looking_lines_in_multiline_non_code() {
    for content in [
        "/*\nimport styled from 'styled-components';\n*/\nimport styled from 'styled-components';\n",
        r#"const description = "first line \
import styled from 'styled-components';
";
import styled from 'styled-components';
"#,
        r"const description = `
import styled from 'styled-components';
`;
import styled from 'styled-components';
",
    ] {
        let found = detected(content);
        assert_eq!(found.len(), 1, "{content}");
        assert_eq!(found[0].finding.count, 1, "{content}");
        assert_eq!(found[0].line, 4, "{content}");
    }
}

#[test]
fn canonical_baseline_refuses_invalid_key_order_empty_and_format() {
    let base = baseline("import styled from 'styled-components';\n");
    let json = serialize_strict_simple_baseline_json(&base).unwrap();
    assert_eq!(
        parse_canonical_strict_simple_baseline_json(&json).unwrap(),
        base
    );
    assert!(parse_canonical_strict_simple_baseline_json(&json.replace('\n', "")).is_err());
    assert!(
        parse_canonical_strict_simple_baseline_json(
            &json.replace("findingKey\": \"sha256", "findingKey\": \"badsha256")
        )
        .is_err()
    );
    let mut empty = base.clone();
    empty.findings.clear();
    assert!(
        parse_canonical_strict_simple_baseline_json(
            &serialize_strict_simple_baseline_json(&empty).unwrap()
        )
        .is_err()
    );
}

#[test]
fn proposal_is_canonical_sorted_and_refuses_empty_findings() {
    let mut manifest = validate_manifest_yaml(MINIMAL).manifest.unwrap();
    let mut second = manifest.surfaces[0].clone();
    second.id = "admin".into();
    second.path = "admin-app".into();
    manifest.surfaces.push(second.clone());
    let admin = DeclaredReactSurface {
        id: second.id,
        path: second.path,
        adapter_id: second.adapter.id,
        adapter_version: second.adapter.version,
    };
    let web_findings = detected("import styled from 'styled-components';\n");
    let admin_findings = detect_strict_simple_runtime_css_in_js(
        &admin,
        &[StrictSimpleSnapshot {
            path: "src/Admin.tsx".into(),
            content: "import styled from 'styled-components';\n".into(),
        }],
    );
    let proposal = build_strict_simple_baseline_proposal(
        &manifest,
        &[(surface(), web_findings), (admin, admin_findings)],
    )
    .unwrap();
    assert_eq!(
        proposal
            .surface_bindings
            .iter()
            .map(|binding| binding.id.as_str())
            .collect::<Vec<_>>(),
        ["admin", "web"]
    );
    let source = serialize_strict_simple_baseline_json(&proposal).unwrap();
    assert_eq!(
        parse_canonical_strict_simple_baseline_json(&source).unwrap(),
        proposal
    );
    assert_eq!(
        build_strict_simple_baseline_proposal(&manifest, &[(surface(), Vec::new())]),
        Err("strict-simple baseline proposal has no supported current findings".into())
    );
}

#[test]
fn comparison_marks_legacy_new_changed_and_stale() {
    let old = "import styled from 'styled-components';\n";
    let base = baseline(old);
    let current = detected(old)
        .into_iter()
        .map(|x| x.finding)
        .collect::<Vec<_>>();
    assert_eq!(
        compare_strict_simple_baseline(&current, &base, "web")
            .legacy
            .len(),
        1
    );
    let changed =
        detected("import styled from 'styled-components';\nimport x from 'styled-components';\n")
            .into_iter()
            .map(|x| x.finding)
            .collect::<Vec<_>>();
    let result = compare_strict_simple_baseline(&changed, &base, "web");
    assert_eq!((result.new.len(), result.stale.len()), (1, 1));
    let removed = compare_strict_simple_baseline(&[], &base, "web");
    assert_eq!(removed.stale.len(), 1);
}

#[test]
fn binding_cannot_transfer_across_surface_identity() {
    let mut base = baseline("import styled from 'styled-components';\n");
    let mut manifest = validate_manifest_yaml(MINIMAL).manifest.unwrap();
    base.workspace_id = manifest.id.clone();
    let binding = PolicyBaselineBinding {
        schema_version: "jacques-policy-baseline-binding/v1".into(),
        policy_id: "strict-simple".into(),
        path: ".jacques/policy/strict-simple-baseline.json".into(),
        sha256: {
            use sha2::{Digest, Sha256};
            let mut hasher = Sha256::new();
            hasher.update(serialize_strict_simple_baseline_json(&base).unwrap());
            format!("sha256:{:x}", hasher.finalize())
        },
    };
    assert!(validate_baseline_binding_for_surface(&binding, &base, &manifest.surfaces[0]).is_ok());
    manifest.policy.baseline = Some(binding.clone());
    assert!(validate_baseline_binding_for_manifest(&binding, &base, &manifest).is_ok());
    let mut wrong = manifest.surfaces[0].clone();
    wrong.path = "elsewhere".into();
    assert!(validate_baseline_binding_for_surface(&binding, &base, &wrong).is_err());
}
