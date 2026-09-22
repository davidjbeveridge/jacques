//! Read-only Stitch `DESIGN.md` import/reconciliation planning.
//!
//! It produces no replacement content and has no write path. Exact source,
//! target, manifest, and registry bytes are bound for a later reviewed change.

use jacques_core::{
    ExchangeClassification, content_digest, export_strict_stitch, validate_manifest_yaml,
};
use serde::Serialize;

use std::path::Path;

use crate::ReadOnlyWorkspace;

const MAX_DESIGN_BYTES: usize = 1024 * 1024;
const MANIFEST_FILE_NAME: &str = "jacques.yaml";

/// A compatible candidate requiring a separate reviewed mutation plan.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StitchImportCandidate {
    pub kind: String,
    pub source_digest: String,
    pub target_digest: String,
    pub disposition: String,
}

/// One strict-interchange omission with a stable source pointer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StitchImportLoss {
    pub pointer: String,
    pub reason: String,
}

/// A bounded source-versus-target reconciliation conflict.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StitchImportConflict {
    pub pointer: String,
    pub reason: String,
}

/// A deterministic, no-follow, read-only Stitch reconciliation plan.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StitchImportPlan {
    pub schema_version: String,
    pub operation: String,
    /// `lossless`, `lossy`, `manual`, or `unavailable`.
    pub classification: String,
    pub source_path: String,
    pub source_digest: Option<String>,
    pub target_path: String,
    pub target_digest: Option<String>,
    pub manifest_digest: Option<String>,
    pub registry_path: Option<String>,
    pub registry_digest: Option<String>,
    pub candidates: Vec<StitchImportCandidate>,
    pub losses: Vec<StitchImportLoss>,
    pub conflicts: Vec<StitchImportConflict>,
    pub manual_reconciliation: Vec<String>,
    pub limitations: Vec<String>,
    pub diagnostics: Vec<String>,
}

impl StitchImportPlan {
    #[must_use]
    pub fn is_compatible(&self) -> bool {
        self.classification == "lossless"
    }
}

/// Plans only the classification of one explicit repository-relative Stitch
/// source against one declared destination. It never parses, flattens, or
/// changes registry modes, aliases, or values.
///
/// # Panics
///
/// Panics only if the shared manifest validator reports valid data without a
/// parsed manifest, or a source classification reaches an impossible branch.
#[must_use]
#[allow(clippy::too_many_lines)] // The no-follow reads and every drift binding stay auditable in one planner.
pub fn plan_stitch_import(
    workspace_root: &Path,
    source_path: &str,
    target_path: &str,
) -> StitchImportPlan {
    let mut plan = empty_plan(source_path, target_path);
    let root = match ReadOnlyWorkspace::open(workspace_root) {
        Ok(root) => root,
        Err(error) => return unavailable(&mut plan, format!("workspace: {error}")),
    };
    let manifest_source = match root.read_relative_utf8(MANIFEST_FILE_NAME, MAX_DESIGN_BYTES) {
        Ok(source) => source,
        Err(error) => return unavailable(&mut plan, format!("manifest: {error}")),
    };
    plan.manifest_digest = Some(content_digest(manifest_source.as_bytes()));
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return unavailable(&mut plan, "manifest: invalid jacques.yaml".to_owned());
    }
    let manifest = manifest_validation
        .manifest
        .expect("a valid manifest validation has a manifest");
    if !manifest
        .design
        .entry_points
        .iter()
        .any(|path| path == target_path)
    {
        return unavailable(
            &mut plan,
            format!("target: '{target_path}' is not a manifest-declared DESIGN.md entry point"),
        );
    }
    if let Some(registry_path) = &manifest.design.registry {
        plan.registry_path = Some(registry_path.clone());
        let registry = match root.read_relative_bytes(registry_path, MAX_DESIGN_BYTES) {
            Ok(bytes) => bytes,
            Err(error) => return unavailable(&mut plan, format!("registry: {error}")),
        };
        plan.registry_digest = Some(content_digest(&registry));
    }
    let source = match root.read_relative_utf8(source_path, MAX_DESIGN_BYTES) {
        Ok(source) => source,
        Err(error) => return unavailable(&mut plan, format!("source: {error}")),
    };
    let target = match root.read_relative_utf8(target_path, MAX_DESIGN_BYTES) {
        Ok(target) => target,
        Err(error) => return unavailable(&mut plan, format!("target: {error}")),
    };
    let source_digest = content_digest(source.as_bytes());
    let target_digest = content_digest(target.as_bytes());
    plan.source_digest = Some(source_digest.clone());
    plan.target_digest = Some(target_digest.clone());

    let strict = export_strict_stitch(&source);
    plan.losses = strict.losses.clone().into_iter().map(loss).collect();
    match strict.classification {
        ExchangeClassification::Unavailable => {
            set_classification(&mut plan, "unavailable");
            plan.diagnostics = diagnostics(&strict)
                .into_iter()
                .map(|value| format!("source: {value}"))
                .collect();
            return plan;
        }
        ExchangeClassification::Manual => {
            set_classification(&mut plan, "manual");
            plan.manual_reconciliation = diagnostics(&strict)
                .into_iter()
                .map(|value| format!("source: {value}"))
                .collect();
            return plan;
        }
        ExchangeClassification::Lossless | ExchangeClassification::Lossy => {}
    }
    let target_strict = export_strict_stitch(&target);
    if target_strict.classification == ExchangeClassification::Unavailable {
        set_classification(&mut plan, "unavailable");
        plan.diagnostics = diagnostics(&target_strict)
            .into_iter()
            .map(|value| format!("target: {value}"))
            .collect();
        return plan;
    }
    if target_strict.classification != ExchangeClassification::Lossless {
        set_classification(&mut plan, "manual");
        plan.conflicts.push(StitchImportConflict {
            pointer: "/frontmatter".to_owned(),
            reason: "target has fields outside the strict Stitch subset and cannot be replaced implicitly".to_owned(),
        });
        plan.manual_reconciliation.push(
            "preserve or explicitly reconcile the target's strict-interchange losses".to_owned(),
        );
        return plan;
    }
    if strict.source != target_strict.source {
        set_classification(&mut plan, "manual");
        plan.conflicts.push(StitchImportConflict {
            pointer: "/".to_owned(),
            reason: "strict Stitch source and declared target differ; no overwrite or merge is available".to_owned(),
        });
        plan.manual_reconciliation.push(
            "review the bounded source-versus-target conflict and create a separate reviewed change if appropriate".to_owned(),
        );
        return plan;
    }
    match strict.classification {
        ExchangeClassification::Lossless => {
            set_classification(&mut plan, "lossless");
            plan.candidates
                .push(candidate(source_digest, target_digest));
        }
        ExchangeClassification::Lossy => {
            set_classification(&mut plan, "lossy");
            plan.candidates
                .push(candidate(source_digest, target_digest));
            plan.manual_reconciliation.push(
                "reconcile every reported strict-interchange loss before any reviewed change"
                    .to_owned(),
            );
        }
        ExchangeClassification::Manual | ExchangeClassification::Unavailable => unreachable!(
            "source manual/unavailable classifications return before target inspection"
        ),
    }
    plan
}

fn candidate(source_digest: String, target_digest: String) -> StitchImportCandidate {
    StitchImportCandidate {
        kind: "strict-stitch-design-document".to_owned(),
        source_digest,
        target_digest,
        disposition: "review-required; no content was applied".to_owned(),
    }
}

fn loss(loss: jacques_core::DesignContractLoss) -> StitchImportLoss {
    StitchImportLoss {
        pointer: loss.pointer,
        reason: loss.reason,
    }
}

fn diagnostics(export: &jacques_core::DesignContractExport) -> Vec<String> {
    let values = export
        .report
        .diagnostics()
        .iter()
        .map(|value| format!("{}: {}", value.code, value.message))
        .collect::<Vec<_>>();
    if values.is_empty() {
        vec!["source is outside the implemented strict Stitch interchange".to_owned()]
    } else {
        values
    }
}

fn unavailable(plan: &mut StitchImportPlan, diagnostic: String) -> StitchImportPlan {
    set_classification(plan, "unavailable");
    plan.diagnostics.push(diagnostic);
    plan.clone()
}

fn set_classification(plan: &mut StitchImportPlan, classification: &str) {
    classification.clone_into(&mut plan.classification);
}

fn empty_plan(source_path: &str, target_path: &str) -> StitchImportPlan {
    StitchImportPlan {
        schema_version: "1.0".to_owned(),
        operation: "stitch-import-reconciliation-plan".to_owned(),
        classification: "unavailable".to_owned(),
        source_path: source_path.to_owned(), source_digest: None,
        target_path: target_path.to_owned(), target_digest: None,
        manifest_digest: None, registry_path: None, registry_digest: None,
        candidates: Vec::new(), losses: Vec::new(), conflicts: Vec::new(), manual_reconciliation: Vec::new(),
        limitations: vec![
            "read-only: this command never writes DESIGN.md or the presentation registry".to_owned(),
            "source, target, manifest, and declared registry are bound by digest".to_owned(),
            "no modes, aliases, or registry values are coerced, flattened, or read as presentation data".to_owned(),
        ],
        diagnostics: Vec::new(),
    }
}
