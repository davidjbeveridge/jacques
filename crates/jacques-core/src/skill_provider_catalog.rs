//! Pure parsing and validation for the JACQUES external skill provider catalog.

use std::collections::BTreeSet;

use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const SKILL_PROVIDER_CATALOG_SCHEMA: &str =
    include_str!("../../../schemas/jacques-skill-provider-catalog.schema.json");

/// The origin class for a skill provider selected by JACQUES.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillProviderSource {
    /// A provider declared by the current repository.
    Workspace,
    /// A provider supplied by the current user outside the repository.
    User,
    /// A JACQUES-distributed provider.
    Bundled,
    /// The generic provider considered only after preferred providers fail.
    Fallback,
}

/// A content-addressed external skill provider declaration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkillProviderCatalogEntry {
    /// The provider origin class.
    pub source: SkillProviderSource,
    /// Stable skill identity.
    pub skill: String,
    /// Normalized relative path to the provider's `SKILL.md`.
    pub skill_path: String,
    /// SHA-256 digest of the exact `SKILL.md` bytes.
    pub skill_sha256: String,
    /// Normalized relative path to the provider descriptor.
    pub descriptor_path: String,
    /// SHA-256 digest of the exact descriptor bytes.
    pub descriptor_sha256: String,
}

/// A complete v1 external skill provider catalog.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SkillProviderCatalog {
    /// Catalog compatibility version.
    pub schema_version: u32,
    /// Fixed catalog discriminator.
    pub kind: String,
    /// Cataloged providers in caller-provided precedence order.
    pub providers: Vec<SkillProviderCatalogEntry>,
}

/// Deterministic provider-catalog validation result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SkillProviderCatalogValidation {
    /// Typed catalog when YAML parsing and typed decoding succeeded.
    pub catalog: Option<SkillProviderCatalog>,
    /// Deterministically ordered diagnostics.
    pub report: ValidationReport,
}

impl SkillProviderCatalogValidation {
    /// Returns true only for a typed catalog without blocking diagnostics.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.catalog.is_some() && self.report.is_valid()
    }
}

/// Parses and validates a provider catalog without filesystem access.
///
/// # Panics
///
/// Panics only if the checked-in catalog JSON Schema is malformed.
#[must_use]
pub fn validate_skill_provider_catalog_yaml(source: &str) -> SkillProviderCatalogValidation {
    let raw = match super::parse_yaml_document(source) {
        Ok(value) => value,
        Err(error) => {
            return invalid(
                "JACQUES-SKILL-PROVIDER-CATALOG-001",
                format!("Skill provider catalog YAML could not be parsed: {error}"),
            );
        }
    };
    if !raw.is_object() {
        return invalid(
            "JACQUES-SKILL-PROVIDER-CATALOG-002",
            "The skill provider catalog root must be a mapping.".to_owned(),
        );
    }

    let schema: Value = serde_json::from_str(SKILL_PROVIDER_CATALOG_SCHEMA)
        .expect("checked-in skill provider catalog schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in skill provider catalog schema must compile");
    let mut diagnostics = validator
        .iter_errors(&raw)
        .map(|error| {
            diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-003",
                format!(
                    "Skill provider catalog does not satisfy the v1 structural contract: {error}"
                ),
            )
        })
        .collect::<Vec<_>>();

    let catalog = match serde_json::from_value::<SkillProviderCatalog>(raw) {
        Ok(catalog) => {
            validate_semantics(&catalog, &mut diagnostics);
            Some(catalog)
        }
        Err(error) => {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-004",
                format!("Skill provider catalog fields do not match the v1 contract: {error}"),
            ));
            None
        }
    };

    SkillProviderCatalogValidation {
        catalog,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_semantics(catalog: &SkillProviderCatalog, diagnostics: &mut Vec<Diagnostic>) {
    if catalog.schema_version != 1 || catalog.kind != "jacques-skill-provider-catalog" {
        diagnostics.push(diagnostic(
            "JACQUES-SKILL-PROVIDER-CATALOG-005",
            "Catalog must use schemaVersion 1 and kind 'jacques-skill-provider-catalog'."
                .to_owned(),
        ));
    }

    let mut identities = BTreeSet::new();
    for (index, provider) in catalog.providers.iter().enumerate() {
        if !is_skill_name(&provider.skill) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-006",
                format!(
                    "Provider at index {index} has an invalid skill name '{}'.",
                    provider.skill
                ),
            ));
        }
        if !is_normalized_relative_path(&provider.skill_path)
            || !provider.skill_path.ends_with("SKILL.md")
            || !is_normalized_relative_path(&provider.descriptor_path)
            || !provider.descriptor_path.ends_with("jacques-skill.yaml")
            || provider.skill_path == provider.descriptor_path
        {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-007",
                format!("Provider at index {index} must declare distinct normalized relative SKILL.md and jacques-skill.yaml paths."),
            ));
        }
        if !is_sha256(&provider.skill_sha256) || !is_sha256(&provider.descriptor_sha256) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-008",
                format!(
                    "Provider at index {index} must declare lowercase 64-character SHA-256 digests."
                ),
            ));
        }
        if !identities.insert((provider.source, provider.skill.as_str())) {
            diagnostics.push(diagnostic(
                "JACQUES-SKILL-PROVIDER-CATALOG-009",
                format!(
                    "Provider at index {index} duplicates the source and skill identity '{}:{}'.",
                    provider_source_name(provider.source),
                    provider.skill
                ),
            ));
        }
    }
}

fn invalid(code: &str, message: String) -> SkillProviderCatalogValidation {
    SkillProviderCatalogValidation {
        catalog: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}

fn diagnostic(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}

fn is_skill_name(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_normalized_relative_path(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 1000
        && !value.starts_with('/')
        && !value.starts_with('\\')
        && !value.contains('\\')
        && value.as_bytes().get(1).is_none_or(|byte| *byte != b':')
        && !value.bytes().any(|byte| byte.is_ascii_control())
        && value
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn provider_source_name(source: SkillProviderSource) -> &'static str {
    match source {
        SkillProviderSource::Workspace => "workspace",
        SkillProviderSource::User => "user",
        SkillProviderSource::Bundled => "bundled",
        SkillProviderSource::Fallback => "fallback",
    }
}
