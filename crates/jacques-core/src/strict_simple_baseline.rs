//! Pure, deliberately narrow strict-simple legacy baseline support.
//!
//! Coverage is only direct, one-line ESM imports of `styled-components` in
//! production React source. It does not interpret package manifests, aliases,
//! `CommonJS`, dynamic imports, or other CSS-in-JS libraries.

use std::collections::{BTreeMap, BTreeSet};

use jacques_types::{JacquesManifest, PolicyBaselineBinding, PolicyProfile, SurfaceDeclaration};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SCHEMA_VERSION: &str = "jacques-strict-simple-baseline/v1";
const KIND: &str = "jacques-strict-simple-baseline";
const POLICY_ID: &str = "strict-simple";
const DETECTOR_VERSION: &str = "strict-simple-managed-react/v1";
const DETECTOR_ID: &str = "strict-simple-managed-react-import/v1";
const RULE_ID: &str = "strict-simple.runtime-css-in-js";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrictSimpleBaseline {
    pub schema_version: String,
    pub kind: String,
    pub policy_id: String,
    pub detector_version: String,
    pub workspace_id: String,
    pub surface_bindings: Vec<StrictSimpleSurfaceBinding>,
    pub findings: Vec<StrictSimpleFinding>,
}
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrictSimpleSurfaceBinding {
    pub id: String,
    pub path: String,
    pub adapter_id: String,
    pub adapter_version: String,
}
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StrictSimpleFinding {
    pub surface_id: String,
    pub rule_id: String,
    pub path: String,
    pub source_sha256: String,
    pub detector_id: String,
    pub subject: String,
    pub count: u64,
    pub finding_key: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeclaredReactSurface {
    pub id: String,
    pub path: String,
    pub adapter_id: String,
    pub adapter_version: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrictSimpleSnapshot {
    pub path: String,
    pub content: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StrictSimpleDetectedFinding {
    pub finding: StrictSimpleFinding,
    pub line: usize,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BaselineComparison {
    pub legacy: Vec<StrictSimpleFinding>,
    pub new: Vec<StrictSimpleFinding>,
    pub stale: Vec<StrictSimpleFinding>,
}

/// Builds the review-only canonical baseline from the current narrow detector output.
///
/// The caller supplies only snapshots it safely captured from declared React surfaces.
/// This function neither reads a prior baseline nor interprets it as input.
///
/// # Errors
///
/// Returns an error when the manifest is not a JACQUES-policy workspace, a supplied surface is
/// not the exact declared React surface, or the detector found nothing to review.
pub fn build_strict_simple_baseline_proposal(
    manifest: &JacquesManifest,
    detected: &[(DeclaredReactSurface, Vec<StrictSimpleDetectedFinding>)],
) -> Result<StrictSimpleBaseline, String> {
    if manifest.policy.profile != PolicyProfile::Jacques {
        return Err("strict-simple baseline proposal requires a JACQUES-profile manifest".into());
    }

    let mut surface_bindings = Vec::new();
    let mut findings = Vec::new();
    for (surface, surface_findings) in detected {
        let Some(declared) = manifest.surfaces.iter().find(|item| item.id == surface.id) else {
            return Err("strict-simple baseline proposal names an undeclared surface".into());
        };
        if !react_adapter(&surface.adapter_id)
            || declared.path != surface.path
            || declared.adapter.id != surface.adapter_id
            || declared.adapter.version != surface.adapter_version
        {
            return Err(
                "strict-simple baseline proposal surface does not match a declared React surface"
                    .into(),
            );
        }
        if surface_findings.is_empty() {
            continue;
        }
        surface_bindings.push(StrictSimpleSurfaceBinding {
            id: surface.id.clone(),
            path: surface.path.clone(),
            adapter_id: surface.adapter_id.clone(),
            adapter_version: surface.adapter_version.clone(),
        });
        findings.extend(surface_findings.iter().map(|item| item.finding.clone()));
    }
    surface_bindings.sort();
    findings.sort();
    if findings.is_empty() {
        return Err("strict-simple baseline proposal has no supported current findings".into());
    }
    let baseline = StrictSimpleBaseline {
        schema_version: SCHEMA_VERSION.into(),
        kind: KIND.into(),
        policy_id: POLICY_ID.into(),
        detector_version: DETECTOR_VERSION.into(),
        workspace_id: manifest.id.clone(),
        surface_bindings,
        findings,
    };
    validate_baseline(&baseline)?;
    Ok(baseline)
}
/// Serializes a typed baseline as canonical pretty JSON with one trailing newline.
///
/// # Errors
///
/// Returns serialization failures from `serde_json`.
pub fn serialize_strict_simple_baseline_json(
    value: &StrictSimpleBaseline,
) -> Result<String, serde_json::Error> {
    let mut json = serde_json::to_string_pretty(value)?;
    json.push('\n');
    Ok(json)
}
/// Parses only a semantically valid, byte-for-byte canonical baseline projection.
///
/// # Errors
///
/// Returns a concise parsing, semantic, or canonicality failure.
pub fn parse_canonical_strict_simple_baseline_json(
    source: &str,
) -> Result<StrictSimpleBaseline, String> {
    let value: StrictSimpleBaseline = serde_json::from_str(source)
        .map_err(|error| format!("strict-simple baseline JSON could not be parsed: {error}"))?;
    validate_baseline(&value)?;
    let canonical = serialize_strict_simple_baseline_json(&value).map_err(|e| e.to_string())?;
    if source != canonical {
        return Err(
            "strict-simple baseline JSON is valid but is not the canonical projection".into(),
        );
    }
    Ok(value)
}

pub fn detect_strict_simple_runtime_css_in_js(
    surface: &DeclaredReactSurface,
    snapshots: &[StrictSimpleSnapshot],
) -> Vec<StrictSimpleDetectedFinding> {
    if !react_adapter(&surface.adapter_id) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for snapshot in snapshots {
        if !source_path(&snapshot.path) || excluded(&snapshot.path) {
            continue;
        }
        let mut lexical_state = LexicalState::Code;
        let lines = snapshot
            .content
            .lines()
            .enumerate()
            .filter_map(|(index, line)| {
                let is_direct_import = lexical_state == LexicalState::Code && direct_import(line);
                advance_lexical_state(line, &mut lexical_state);
                is_direct_import.then_some(index + 1)
            })
            .collect::<Vec<_>>();
        if let Some(&line) = lines.first() {
            let mut finding = StrictSimpleFinding {
                surface_id: surface.id.clone(),
                rule_id: RULE_ID.into(),
                path: snapshot.path.clone(),
                source_sha256: digest(&snapshot.content),
                detector_id: DETECTOR_ID.into(),
                subject: "styled-components".into(),
                count: lines.len() as u64,
                finding_key: String::new(),
            };
            finding.finding_key = finding_key(&finding);
            found.push(StrictSimpleDetectedFinding { finding, line });
        }
    }
    found.sort_by(|a, b| a.finding.cmp(&b.finding).then(a.line.cmp(&b.line)));
    found
}

pub fn compare_strict_simple_baseline(
    current: &[StrictSimpleFinding],
    baseline: &StrictSimpleBaseline,
    surface_id: &str,
) -> BaselineComparison {
    let old = baseline
        .findings
        .iter()
        .filter(|f| f.surface_id == surface_id)
        .cloned()
        .map(|finding| (finding.finding_key.clone(), finding))
        .collect::<BTreeMap<_, _>>();
    let now = current
        .iter()
        .filter(|f| f.surface_id == surface_id)
        .cloned()
        .map(|finding| (finding.finding_key.clone(), finding))
        .collect::<BTreeMap<_, _>>();
    let mut legacy = Vec::new();
    let mut new = Vec::new();
    let mut stale = Vec::new();
    for (key, value) in &now {
        if old.get(key).is_some_and(|old| old.count == value.count) {
            legacy.push(value.clone());
        } else {
            new.push(value.clone());
        }
    }
    for key in old.keys() {
        if !now.contains_key(key) {
            stale.push(old[key].clone());
        }
    }
    BaselineComparison { legacy, new, stale }
}

/// Verifies that a baseline binding remains attached to one exact declared surface.
///
/// # Errors
///
/// Returns an error when the binding envelope or surface adapter/path/version differs.
pub fn validate_baseline_binding_for_surface(
    binding: &PolicyBaselineBinding,
    baseline: &StrictSimpleBaseline,
    surface: &SurfaceDeclaration,
) -> Result<(), String> {
    if binding.schema_version != "jacques-policy-baseline-binding/v1"
        || binding.policy_id != POLICY_ID
        || binding.path != ".jacques/policy/strict-simple-baseline.json"
    {
        return Err("invalid strict-simple baseline binding".into());
    }
    let canonical =
        serialize_strict_simple_baseline_json(baseline).map_err(|error| error.to_string())?;
    if binding.sha256 != digest(&canonical) {
        return Err("baseline binding digest does not match the supplied baseline".into());
    }
    let expected = baseline
        .surface_bindings
        .iter()
        .find(|item| item.id == surface.id)
        .ok_or("baseline has no declared surface binding")?;
    if expected.path != surface.path
        || expected.adapter_id != surface.adapter.id
        || expected.adapter_version != surface.adapter.version
    {
        return Err("baseline surface binding does not match declared surface identity".into());
    }
    Ok(())
}

/// Verifies a binding and every baseline surface against one manifest.
///
/// # Errors
///
/// Returns an error when workspace, digest, or bound surface identity differs.
pub fn validate_baseline_binding_for_manifest(
    binding: &PolicyBaselineBinding,
    baseline: &StrictSimpleBaseline,
    manifest: &JacquesManifest,
) -> Result<(), String> {
    validate_baseline(baseline)?;
    if baseline.workspace_id != manifest.id {
        return Err("baseline workspaceId does not match the manifest id".into());
    }
    if manifest.policy.baseline.as_ref() != Some(binding) {
        return Err("supplied baseline binding does not match the manifest declaration".into());
    }
    for expected in &baseline.surface_bindings {
        let surface = manifest
            .surfaces
            .iter()
            .find(|surface| surface.id == expected.id)
            .ok_or("baseline surface binding names an unknown manifest surface")?;
        validate_baseline_binding_for_surface(binding, baseline, surface)?;
    }
    Ok(())
}

fn validate_baseline(value: &StrictSimpleBaseline) -> Result<(), String> {
    if value.schema_version != SCHEMA_VERSION
        || value.kind != KIND
        || value.policy_id != POLICY_ID
        || value.detector_version != DETECTOR_VERSION
        || !identifier(&value.workspace_id)
        || value.findings.is_empty()
    {
        return Err("strict-simple baseline has an invalid required envelope".into());
    }
    if value.surface_bindings.is_empty()
        || !strict_sorted(&value.surface_bindings)
        || !strict_sorted(&value.findings)
    {
        return Err("strict-simple baseline bindings and findings must be nonempty and sorted without duplicates".into());
    }
    let bindings = value
        .surface_bindings
        .iter()
        .map(|b| b.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut binding_ids = BTreeSet::new();
    for b in &value.surface_bindings {
        if !identifier(&b.id)
            || !(b.path == "." || path(&b.path))
            || b.adapter_version.is_empty()
            || !react_adapter(&b.adapter_id)
            || !binding_ids.insert(&b.id)
        {
            return Err("strict-simple baseline has an invalid surface binding".into());
        }
    }
    for f in &value.findings {
        if !bindings.contains(f.surface_id.as_str())
            || f.rule_id != RULE_ID
            || f.detector_id != DETECTOR_ID
            || !path(&f.path)
            || !digest_valid(&f.source_sha256)
            || f.subject != "styled-components"
            || f.count == 0
            || f.finding_key != finding_key(f)
        {
            return Err("strict-simple baseline has an invalid finding".into());
        }
    }
    Ok(())
}
/// Hashes a fixed-field canonical JSON array, with unambiguous field boundaries.
fn finding_key(f: &StrictSimpleFinding) -> String {
    let mut h = Sha256::new();
    h.update(
        serde_json::to_vec(&(
            f.surface_id.as_str(),
            f.rule_id.as_str(),
            f.path.as_str(),
            f.source_sha256.as_str(),
            f.detector_id.as_str(),
            f.subject.as_str(),
        ))
        .expect("serializable"),
    );
    format!("sha256:{:x}", h.finalize())
}
fn digest(content: &str) -> String {
    let mut h = Sha256::new();
    h.update(content.as_bytes());
    format!("sha256:{:x}", h.finalize())
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !s.starts_with('-')
        && !s.ends_with('-')
}
fn path(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('/')
        && !s.contains('\\')
        && !s.split('/').any(|p| p.is_empty() || p == "." || p == "..")
}
fn digest_valid(s: &str) -> bool {
    s.len() == 71
        && s.starts_with("sha256:")
        && s[7..]
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn react_adapter(s: &str) -> bool {
    matches!(s, "jacques/react" | "jacques/react-css-modules")
}
fn source_path(s: &str) -> bool {
    s.starts_with("src/")
        && [".js", ".jsx", ".ts", ".tsx"]
            .iter()
            .any(|suffix| s.ends_with(suffix))
}
fn excluded(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.contains("/__tests__/")
        || lower.contains(".test.")
        || lower.contains(".spec.")
        || lower.contains(".stories.")
        || lower.contains(".story.")
        || lower.contains("/generated/")
        || lower.contains(".generated.")
}
fn direct_import(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("import ") && t.ends_with(" from \"styled-components\";")
        || t.starts_with("import ") && t.ends_with(" from 'styled-components';")
        || t == "import \"styled-components\";"
        || t == "import 'styled-components';"
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum LexicalState {
    Code,
    BlockComment,
    SingleQuotedString,
    DoubleQuotedString,
    TemplateLiteral,
}

/// Advances a deliberately small lexical guard between source lines.
///
/// This is not a JavaScript parser. It only tracks the multiline contexts that
/// can make an import-looking line non-code while keeping direct static imports
/// after those contexts detectable.
fn advance_lexical_state(line: &str, state: &mut LexicalState) {
    let chars = line.as_bytes();
    let mut index = 0;
    while index < chars.len() {
        match *state {
            LexicalState::Code => match chars[index] {
                b'/' if chars.get(index + 1) == Some(&b'/') => break,
                b'/' if chars.get(index + 1) == Some(&b'*') => {
                    *state = LexicalState::BlockComment;
                    index += 2;
                }
                b'\'' => {
                    *state = LexicalState::SingleQuotedString;
                    index += 1;
                }
                b'\"' => {
                    *state = LexicalState::DoubleQuotedString;
                    index += 1;
                }
                b'`' => {
                    *state = LexicalState::TemplateLiteral;
                    index += 1;
                }
                _ => index += 1,
            },
            LexicalState::BlockComment => {
                if chars[index] == b'*' && chars.get(index + 1) == Some(&b'/') {
                    *state = LexicalState::Code;
                    index += 2;
                } else {
                    index += 1;
                }
            }
            LexicalState::SingleQuotedString => {
                if chars[index] == b'\\' && index + 1 < chars.len() {
                    index += 2;
                } else if chars[index] == b'\'' {
                    *state = LexicalState::Code;
                    index += 1;
                } else {
                    index += 1;
                }
            }
            LexicalState::DoubleQuotedString => {
                if chars[index] == b'\\' && index + 1 < chars.len() {
                    index += 2;
                } else if chars[index] == b'\"' {
                    *state = LexicalState::Code;
                    index += 1;
                } else {
                    index += 1;
                }
            }
            LexicalState::TemplateLiteral => {
                if chars[index] == b'\\' && index + 1 < chars.len() {
                    index += 2;
                } else if chars[index] == b'`' {
                    *state = LexicalState::Code;
                    index += 1;
                } else {
                    index += 1;
                }
            }
        }
    }
    if matches!(
        state,
        LexicalState::SingleQuotedString | LexicalState::DoubleQuotedString
    ) && !ends_with_unescaped_backslash(chars)
    {
        *state = LexicalState::Code;
    }
}

fn ends_with_unescaped_backslash(chars: &[u8]) -> bool {
    chars
        .iter()
        .rev()
        .take_while(|&&byte| byte == b'\\')
        .count()
        % 2
        == 1
}
fn strict_sorted<T: Ord>(items: &[T]) -> bool {
    items.windows(2).all(|p| p[0] < p[1])
}
