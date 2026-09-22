//! Pure parsing and validation for offline vendor-neutral JACQUES context packets.

use std::collections::BTreeSet;

use jacques_types::{Diagnostic, Severity, ValidationReport};
use jacques_yaml_safety::has_unsafe_yaml_constructs;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::validate_asset_intake_path;

const SCHEMA: &str = include_str!("../../../schemas/jacques-context-packet.schema.json");
pub const MAX_CONTEXT_PACKET_MATERIALS: usize = 32;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPacket {
    pub schema_version: String,
    pub kind: String,
    pub id: String,
    pub consumers: Vec<ContextPacketConsumer>,
    pub materials: Vec<ContextPacketMaterial>,
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContextPacketConsumer {
    Stitch,
    Claude,
    Codex,
    Cursor,
    GithubCopilot,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextPacketMaterial {
    pub id: String,
    pub path: String,
    pub sha256: String,
    #[serde(flatten)]
    pub extensions: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContextPacketValidation {
    pub packet: Option<ContextPacket>,
    pub report: ValidationReport,
}
impl ContextPacketValidation {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.packet.is_some() && self.report.is_valid()
    }
}

#[must_use]
///
/// # Panics
///
/// Panics only if the checked-in JSON Schema is malformed.
pub fn validate_context_packet_yaml(source: &str) -> ContextPacketValidation {
    if has_unsafe_yaml_constructs(source) {
        return invalid(
            "JACQUES-CONTEXT-001",
            "Context packet YAML contains unsupported syntax.",
        );
    }
    let Ok(yaml) = yaml_serde::from_str::<yaml_serde::Value>(source) else {
        return invalid(
            "JACQUES-CONTEXT-001",
            "Context packet YAML could not be parsed.",
        );
    };
    let Ok(raw) = serde_json::to_value(yaml) else {
        return invalid(
            "JACQUES-CONTEXT-001",
            "Context packet YAML could not be parsed.",
        );
    };
    if !raw.is_object() {
        return invalid(
            "JACQUES-CONTEXT-002",
            "The context packet root must be a mapping.",
        );
    }
    let mut diagnostics = Vec::new();
    let schema: Value = serde_json::from_str(SCHEMA).expect("checked-in schema must be JSON");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("checked-in schema must compile");
    if !validator.is_valid(&raw) {
        diagnostics.push(diagnostic(
            "JACQUES-CONTEXT-003",
            "Context packet does not satisfy the closed v1 structural contract.",
        ));
    }
    let packet = if let Ok(packet) = serde_json::from_value::<ContextPacket>(raw) {
        Some(packet)
    } else {
        diagnostics.push(diagnostic(
            "JACQUES-CONTEXT-003",
            "Context packet fields do not satisfy the closed v1 structural contract.",
        ));
        None
    };
    if let Some(packet) = &packet {
        validate_semantics(packet, &mut diagnostics);
    }
    ContextPacketValidation {
        packet,
        report: ValidationReport::new(diagnostics),
    }
}

fn validate_semantics(packet: &ContextPacket, diagnostics: &mut Vec<Diagnostic>) {
    if packet.schema_version != "1" || packet.kind != "jacques-context-packet" {
        diagnostics.push(diagnostic(
            "JACQUES-CONTEXT-004",
            "Context packet must use schemaVersion '1' and kind 'jacques-context-packet'.",
        ));
    }
    if !is_identifier(&packet.id) {
        diagnostics.push(diagnostic(
            "JACQUES-CONTEXT-005",
            "Context packet id is not ASCII-safe.",
        ));
    }
    if !extensions_are_safe(&packet.extensions) {
        diagnostics.push(diagnostic(
            "JACQUES-CONTEXT-006",
            "Context packet permits only x-* extension keys.",
        ));
    }
    let mut ids = BTreeSet::new();
    let mut paths = BTreeSet::new();
    for material in &packet.materials {
        if !is_identifier(&material.id) || !ids.insert(&material.id) {
            diagnostics.push(diagnostic(
                "JACQUES-CONTEXT-007",
                "Context packet material ids must be unique ASCII-safe identifiers.",
            ));
        }
        if !validate_asset_intake_path(&material.path) || !paths.insert(&material.path) {
            diagnostics.push(diagnostic("JACQUES-CONTEXT-008", "Context packet material paths must be unique normalized repository-relative paths."));
        }
        if !is_digest(&material.sha256) {
            diagnostics.push(diagnostic("JACQUES-CONTEXT-009", "Context packet material digest must be sha256: followed by 64 lowercase hexadecimal characters."));
        }
        if !extensions_are_safe(&material.extensions) {
            diagnostics.push(diagnostic(
                "JACQUES-CONTEXT-006",
                "Context packet permits only x-* extension keys.",
            ));
        }
    }
}
fn extensions_are_safe(map: &serde_json::Map<String, Value>) -> bool {
    map.keys()
        .all(|key| key.starts_with("x-") && key.len() <= 66 && key.is_ascii())
}
fn is_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}
fn is_digest(value: &str) -> bool {
    value.strip_prefix("sha256:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}
fn invalid(code: &str, message: &str) -> ContextPacketValidation {
    ContextPacketValidation {
        packet: None,
        report: ValidationReport::new(vec![diagnostic(code, message)]),
    }
}
fn diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None)
}
