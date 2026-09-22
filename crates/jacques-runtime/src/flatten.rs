//! Safe, read-only, lossless-only layered `DESIGN.md` resolution.

use std::collections::BTreeSet;
use std::path::Path;

use jacques_core::{
    content_digest, flatten_layered_design_sources, has_unsafe_yaml_constructs,
    inspect_layered_design_controls, validate_manifest_yaml,
};
use jacques_types::{Diagnostic, Severity, SourceLocation};
use serde::Serialize;

use crate::ReadOnlyWorkspace;

const MAX_DESIGN_BYTES: usize = 1024 * 1024;
const MAX_DEPTH: usize = 16;
const MANIFEST_FILE_NAME: &str = "jacques.yaml";

/// The only fidelity states offered by the bounded flatten route.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DesignContractFlattenClassification {
    /// Every emitted byte is raw and exactly owned by a resolved input layer.
    Lossless,
    /// The route refused because it cannot prove lossless composition.
    Unavailable,
}

/// Selected surface identity and adapter provenance.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlattenSurface {
    pub id: String,
    pub path: String,
    pub adapter_id: String,
    pub adapter_version: String,
}

/// One exact input layer in base-to-leaf order.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlattenLayerProvenance {
    pub path: String,
    pub digest: String,
    pub role: String,
}

/// Deterministic read-only result for layered `DESIGN.md` flattening.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignContractFlattenResult {
    pub schema_version: String,
    pub kind: String,
    pub classification: DesignContractFlattenClassification,
    pub source: Option<String>,
    pub output_digest: Option<String>,
    pub manifest_digest: Option<String>,
    pub surface: Option<FlattenSurface>,
    pub layers: Vec<FlattenLayerProvenance>,
    pub diagnostics: Vec<Diagnostic>,
    pub limitations: Vec<String>,
}

impl DesignContractFlattenResult {
    #[must_use]
    pub fn is_lossless(&self) -> bool {
        self.classification == DesignContractFlattenClassification::Lossless
    }
}

/// Resolves an explicitly manifest-bound layer chain and composes only raw,
/// lossless blocks. It never opens a registry or performs a write.
///
/// # Panics
///
/// Panics only if an internal core validator reports a valid manifest or layer
/// inspection without its required typed value.
#[must_use]
#[allow(clippy::too_many_lines)] // Security checks are intentionally adjacent to every read.
pub fn flatten_design_contract(
    workspace_root: &Path,
    surface_id: &str,
) -> DesignContractFlattenResult {
    let mut result = empty_result();
    let Ok(root) = ReadOnlyWorkspace::open(workspace_root) else {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-101",
            "The explicit workspace root is unsafe or unavailable.",
        );
    };
    let Ok(manifest_source) = root.read_relative_utf8(MANIFEST_FILE_NAME, MAX_DESIGN_BYTES) else {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-102",
            "The workspace manifest is unsafe, unavailable, or exceeds the fixed limit.",
        );
    };
    if has_unsafe_yaml_constructs(&manifest_source) {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-116",
            "The workspace manifest contains raw YAML syntax unsupported by this bounded route.",
        );
    }
    result.manifest_digest = Some(content_digest(manifest_source.as_bytes()));
    let validation = validate_manifest_yaml(&manifest_source);
    if !validation.is_valid() {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-103",
            "The workspace manifest is invalid.",
        );
    }
    let manifest = validation
        .manifest
        .expect("valid manifest validation returns a manifest");
    let Some(surface) = manifest
        .surfaces
        .iter()
        .find(|surface| surface.id == surface_id)
    else {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-104",
            "The requested surface has no declared manifest surface.",
        );
    };
    let Some(leaf_path) = manifest.design.surface_contracts.get(surface_id) else {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-105",
            "The requested surface has no explicit design.surfaceContracts binding.",
        );
    };
    if manifest
        .design
        .surface_contracts
        .values()
        .filter(|path| *path == leaf_path)
        .count()
        != 1
    {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-106",
            "The selected design entry point is bound to more than one surface.",
        );
    }
    if declared_once(&manifest.design.entry_points, leaf_path) != 1 {
        return unavailable(
            &mut result,
            "JACQUES-DESIGN-FLATTEN-106",
            "The selected design entry point is not declared exactly once.",
        );
    }

    let mut current = leaf_path.clone();
    let mut seen = BTreeSet::new();
    let mut leaf_to_base = Vec::<LoadedLayer>::new();
    for depth in 0..MAX_DEPTH {
        if !seen.insert(current.clone()) {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-107",
                "The declared layered design chain is cyclic or repeats a parent.",
            );
        }
        let Ok(source) = root.read_relative_utf8(&current, MAX_DESIGN_BYTES) else {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-108",
                "A declared layer is unsafe, unavailable, non-UTF-8, or exceeds the fixed limit.",
            );
        };
        let inspection = inspect_layered_design_controls(&source);
        if !inspection.report.is_valid() {
            return unavailable_with_report(&mut result, inspection.report.diagnostics());
        }
        let controls = inspection
            .controls
            .expect("valid controls inspection returns controls");
        let is_leaf = leaf_to_base.is_empty();
        if is_leaf {
            if controls.surface.as_deref() != Some(surface_id) {
                return unavailable(
                    &mut result,
                    "JACQUES-DESIGN-FLATTEN-109",
                    "The selected leaf does not declare the requested x-jacques.surface.",
                );
            }
        } else {
            if controls.surface.is_some() {
                return unavailable(
                    &mut result,
                    "JACQUES-DESIGN-FLATTEN-110",
                    "A parent layer must not declare x-jacques.surface.",
                );
            }
            if controls.has_x_jacques && controls.extends.is_none() {
                return unavailable(
                    &mut result,
                    "JACQUES-DESIGN-FLATTEN-115",
                    "A parent x-jacques block may contain only its valid extends control.",
                );
            }
        }
        leaf_to_base.push(LoadedLayer {
            path: current.clone(),
            digest: content_digest(source.as_bytes()),
            source,
        });
        let Some(extends) = controls.extends else {
            let resolved = leaf_to_base.into_iter().rev().collect::<Vec<_>>();
            return finish_lossless(&mut result, surface, &resolved);
        };
        let Some(parent) = normalize_child_relative(&current, &extends) else {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-111",
                "A layer extends path is unsafe or escapes the workspace boundary.",
            );
        };
        if parent == current {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-112",
                "A layer must not extend itself.",
            );
        }
        if declared_once(&manifest.design.entry_points, &parent) != 1 {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-113",
                "A resolved parent is not declared exactly once as a design entry point.",
            );
        }
        current = parent;
        if depth + 1 == MAX_DEPTH {
            return unavailable(
                &mut result,
                "JACQUES-DESIGN-FLATTEN-114",
                "The layered design chain exceeds the fixed maximum depth.",
            );
        }
    }
    unreachable!("the bounded depth loop always returns")
}

#[derive(Clone, Debug)]
struct LoadedLayer {
    path: String,
    digest: String,
    source: String,
}

fn finish_lossless(
    result: &mut DesignContractFlattenResult,
    surface: &jacques_types::SurfaceDeclaration,
    layers: &[LoadedLayer],
) -> DesignContractFlattenResult {
    let sources = layers
        .iter()
        .map(|layer| layer.source.clone())
        .collect::<Vec<_>>();
    let flattened = flatten_layered_design_sources(&sources);
    if !flattened.is_lossless() {
        return unavailable_with_report(result, flattened.report.diagnostics());
    }
    let source = flattened.source.expect("lossless flatten returns source");
    result.classification = DesignContractFlattenClassification::Lossless;
    result.output_digest = Some(content_digest(source.as_bytes()));
    result.source = Some(source);
    result.surface = Some(FlattenSurface {
        id: surface.id.clone(),
        path: surface.path.clone(),
        adapter_id: surface.adapter.id.clone(),
        adapter_version: surface.adapter.version.clone(),
    });
    result.layers = layers
        .iter()
        .enumerate()
        .map(|(index, layer)| FlattenLayerProvenance {
            path: layer.path.clone(),
            digest: layer.digest.clone(),
            role: if index == 0 && layers.len() == 1 {
                "leaf"
            } else if index == 0 {
                "base"
            } else if index + 1 == layers.len() {
                "leaf"
            } else {
                "parent"
            }
            .to_owned(),
        })
        .collect();
    result.clone()
}

fn normalize_child_relative(child: &str, extends: &str) -> Option<String> {
    if extends.is_empty()
        || extends.starts_with('/')
        || extends.contains('\\')
        || extends.contains('\0')
        || extends.chars().any(char::is_control)
    {
        return None;
    }
    let mut segments = child.split('/').collect::<Vec<_>>();
    segments.pop()?;
    let mut normalized = segments
        .into_iter()
        .filter(|segment| !segment.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    for segment in extends.split('/') {
        match segment {
            "" => return None,
            "." => {}
            ".." => {
                normalized.pop()?;
            }
            segment if !is_portable_extends_component(segment) => return None,
            segment => normalized.push(segment.to_owned()),
        }
    }
    (!normalized.is_empty()).then(|| normalized.join("/"))
}

fn is_portable_extends_component(segment: &str) -> bool {
    !segment.ends_with([' ', '.'])
        && !segment.chars().any(|character| {
            character.is_ascii_control()
                || matches!(
                    character,
                    '\\' | ':' | '?' | '#' | '*' | '"' | '<' | '>' | '|'
                )
        })
}

fn declared_once(entry_points: &[String], path: &str) -> usize {
    entry_points
        .iter()
        .filter(|entry| entry.as_str() == path)
        .count()
}

fn empty_result() -> DesignContractFlattenResult {
    DesignContractFlattenResult {
        schema_version: "1.0".to_owned(),
        kind: "jacques-design-contract-flatten".to_owned(),
        classification: DesignContractFlattenClassification::Unavailable,
        source: None,
        output_digest: None,
        manifest_digest: None,
        surface: None,
        layers: Vec::new(),
        diagnostics: Vec::new(),
        limitations: vec![
            "read-only: this route never writes DESIGN.md, a registry, or any workspace file"
                .to_owned(),
            "only explicit manifest bindings and declared entry points are read".to_owned(),
            "modes, profiles, mappings, and non-lossless frontmatter composition are unavailable"
                .to_owned(),
        ],
    }
}

fn unavailable(
    result: &mut DesignContractFlattenResult,
    code: &str,
    message: &str,
) -> DesignContractFlattenResult {
    unavailable_with_report(result, &[flatten_diagnostic(code, message)])
}

fn unavailable_with_report(
    result: &mut DesignContractFlattenResult,
    diagnostics: &[Diagnostic],
) -> DesignContractFlattenResult {
    result.classification = DesignContractFlattenClassification::Unavailable;
    result.source = None;
    result.output_digest = None;
    result.manifest_digest = None;
    result.surface = None;
    result.layers.clear();
    result.diagnostics = diagnostics
        .iter()
        .map(|diagnostic| {
            if diagnostic.code.starts_with("JACQUES-DESIGN-FLATTEN-") {
                diagnostic.clone()
            } else {
                flatten_diagnostic(
                    &diagnostic.code,
                    "A declared DESIGN.md layer is malformed or unsupported.",
                )
            }
        })
        .collect();
    result.clone()
}

fn flatten_diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, Some(SourceLocation::new(1, 1))).with_context(
        "/",
        "Layered DESIGN.md flattening must preserve every emitted byte and stay within the declared workspace boundary.",
        "Use explicit declared layer bindings and reconcile unsupported or conflicting source constructs.",
    )
}
