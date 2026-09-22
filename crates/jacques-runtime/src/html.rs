//! Bounded, local HTML-capture intake inspection.
//!
//! This module reads exactly one explicitly selected YAML descriptor and its
//! declared local HTML file. It never renders, fetches, executes, sanitizes,
//! or returns the document source, attribute values, URLs, form values, or
//! extension data.

use std::{collections::BTreeMap, path::Path};

use jacques_core::content_digest;
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Workspace;
#[cfg(unix)]
use crate::secure_apply::{SecureReadError, SecureReadWorkspace};

const SCHEMA: &str = "jacques-html-inspection/v1";
const MAX_DESCRIPTOR_BYTES: usize = 256 * 1024;
const MAX_HTML_BYTES: usize = 2 * 1024 * 1024;
const MAX_TOKENS: usize = 100_000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HtmlDescriptor {
    schema_version: u32,
    kind: String,
    html: HtmlDeclaration,
    #[serde(flatten)]
    extensions: serde_json::Map<String, Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HtmlDeclaration {
    path: String,
    content_type: String,
    digest: String,
    #[serde(flatten)]
    extensions: serde_json::Map<String, Value>,
}

/// Safe, value-free document structure derived by lexical inspection.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlStructure {
    pub has_doctype: bool,
    pub elements: BTreeMap<String, u32>,
    pub warnings: Vec<String>,
}

/// Read-only metadata for one declared local HTML capture.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlMetadata {
    pub path: String,
    pub content_type: String,
    pub digest: String,
    pub structure: HtmlStructure,
}

/// Read-only result for one HTML descriptor and one declared local file.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HtmlInspection {
    pub schema_version: String,
    pub descriptor_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<HtmlMetadata>,
    pub report: ValidationReport,
}

impl HtmlInspection {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.metadata.is_some() && self.report.is_valid()
    }
}

/// Inspects one declared local HTML capture without discovery or mutation.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn inspect_html_intake(workspace: &Workspace, descriptor_path: &str) -> HtmlInspection {
    let descriptor_path = match normalized_path(descriptor_path) {
        Ok(path) => path,
        Err(message) => {
            return result(
                "<invalid-descriptor-path>",
                None,
                vec![diag("JACQUES-HTML-101", message, "/descriptor")],
            );
        }
    };
    let reader = match Reader::open(&workspace.root) {
        Ok(reader) => reader,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-HTML-102", message, "/workspace")],
            );
        }
    };
    let descriptor_bytes = match reader.read(&descriptor_path, MAX_DESCRIPTOR_BYTES) {
        Ok(bytes) => bytes,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-HTML-102", message, "/descriptor")],
            );
        }
    };
    let Ok(descriptor_source) = String::from_utf8(descriptor_bytes) else {
        return result(
            &descriptor_path,
            None,
            vec![diag(
                "JACQUES-HTML-102",
                "HTML descriptor must be a UTF-8 regular file.",
                "/descriptor",
            )],
        );
    };
    let descriptor = match yaml_serde::from_str::<HtmlDescriptor>(&descriptor_source) {
        Ok(value) => value,
        Err(error) => {
            return result(
                &descriptor_path,
                None,
                vec![diag(
                    "JACQUES-HTML-001",
                    format!("HTML descriptor YAML could not be parsed: {error}"),
                    "/",
                )],
            );
        }
    };
    let diagnostics = validate_descriptor(&descriptor);
    if !diagnostics.is_empty() {
        return result(&descriptor_path, None, diagnostics);
    }
    let html_path = match normalized_path(&descriptor.html.path) {
        Ok(path) => path,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-HTML-101", message, "/html/path")],
            );
        }
    };
    let bytes = match reader.read(&html_path, MAX_HTML_BYTES) {
        Ok(bytes) => bytes,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-HTML-102", message, "/html/path")],
            );
        }
    };
    let Ok(source) = std::str::from_utf8(&bytes) else {
        return result(
            &descriptor_path,
            None,
            vec![diag(
                "JACQUES-HTML-103",
                "Declared HTML must be UTF-8.",
                "/html",
            )],
        );
    };
    let structure = match inspect_structure(source) {
        Ok(structure) => structure,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-HTML-103", message, "/html")],
            );
        }
    };
    let digest = content_digest(&bytes);
    let diagnostics = if digest == descriptor.html.digest {
        Vec::new()
    } else {
        vec![diag(
            "JACQUES-HTML-104",
            "HTML digest differs from the descriptor.",
            "/html/digest",
        )]
    };
    result(
        &descriptor_path,
        Some(HtmlMetadata {
            path: html_path,
            content_type: descriptor.html.content_type,
            digest,
            structure,
        }),
        diagnostics,
    )
}

fn validate_descriptor(value: &HtmlDescriptor) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    if value.schema_version != 1 {
        errors.push(diag(
            "JACQUES-HTML-002",
            "schemaVersion must be 1.",
            "/schemaVersion",
        ));
    }
    if value.kind != "jacques-html-intake" {
        errors.push(diag(
            "JACQUES-HTML-002",
            "kind must be 'jacques-html-intake'.",
            "/kind",
        ));
    }
    if value.html.content_type != "text/html" {
        errors.push(diag(
            "JACQUES-HTML-002",
            "html.contentType must be 'text/html'.",
            "/html/contentType",
        ));
    }
    if !valid_digest(&value.html.digest) {
        errors.push(diag(
            "JACQUES-HTML-002",
            "html.digest must be a lowercase sha256 digest.",
            "/html/digest",
        ));
    }
    for key in value.extensions.keys().chain(value.html.extensions.keys()) {
        if !key.starts_with("x-") {
            errors.push(diag(
                "JACQUES-HTML-002",
                format!("Unknown HTML descriptor key '{key}'."),
                "/",
            ));
        }
    }
    errors
}

fn valid_digest(value: &str) -> bool {
    value.len() == 71
        && value.starts_with("sha256:")
        && value[7..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn inspect_structure(source: &str) -> Result<HtmlStructure, &'static str> {
    let bytes = source.as_bytes();
    let mut output = HtmlStructure::default();
    let mut index = 0;
    let mut tokens = 0;
    while index < bytes.len() {
        let Some(relative) = bytes[index..].iter().position(|byte| *byte == b'<') else {
            break;
        };
        index += relative;
        if bytes[index..].starts_with(b"<!--") {
            let Some(end) = bytes[index + 4..]
                .windows(3)
                .position(|value| value == b"-->")
            else {
                return Err("HTML comment is not terminated within the bounded document.");
            };
            index += 4 + end + 3;
            continue;
        }
        let Some(end) = tag_end(bytes, index + 1) else {
            return Err("HTML tag is not terminated within the bounded document.");
        };
        let token = &source[index + 1..end];
        index = end + 1;
        tokens += 1;
        if tokens > MAX_TOKENS {
            return Err("HTML exceeds this route's fixed lexical-token limit.");
        }
        let trimmed = token.trim_start();
        if trimmed.starts_with('!') {
            if trimmed.eq_ignore_ascii_case("!doctype html") {
                output.has_doctype = true;
            }
            continue;
        }
        if trimmed.starts_with('?') || trimmed.starts_with('/') {
            continue;
        }
        let name_end = trimmed
            .find(|character: char| {
                !(character.is_ascii_alphanumeric() || character == '-' || character == ':')
            })
            .unwrap_or(trimmed.len());
        if name_end == 0 || name_end > 64 {
            return Err("HTML contains an invalid tag name.");
        }
        let name = trimmed[..name_end].to_ascii_lowercase();
        if !name
            .as_bytes()
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b':'))
        {
            return Err("HTML contains an invalid tag name.");
        }
        if let Some(slot) = known_element(&name) {
            *output.elements.entry(slot.to_owned()).or_default() += 1;
        }
        let attributes = &trimmed[name_end..];
        inspect_attributes(attributes, &name, &mut output.warnings)?;
        if matches!(name.as_str(), "script" | "style") {
            let Some(relative_close) = raw_text_close_offset(bytes, index, &name) else {
                return Err("HTML raw-text element is not terminated within the bounded document.");
            };
            index += relative_close;
        }
    }
    output.warnings.sort();
    output.warnings.dedup();
    Ok(output)
}

fn tag_end(bytes: &[u8], mut index: usize) -> Option<usize> {
    let mut quote = None;
    while let Some(byte) = bytes.get(index).copied() {
        if matches!(byte, b'\'' | b'\"') {
            if quote == Some(byte) {
                quote = None;
            } else if quote.is_none() {
                quote = Some(byte);
            }
        } else if byte == b'>' && quote.is_none() {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn known_element(name: &str) -> Option<&'static str> {
    match name {
        "html" => Some("html"),
        "head" => Some("head"),
        "body" => Some("body"),
        "main" => Some("main"),
        "section" => Some("section"),
        "form" => Some("form"),
        "input" => Some("input"),
        "button" => Some("button"),
        "a" => Some("a"),
        "img" => Some("img"),
        "script" => Some("script"),
        "style" => Some("style"),
        "link" => Some("link"),
        "iframe" => Some("iframe"),
        _ => None,
    }
}

fn inspect_attributes(
    attributes: &str,
    tag: &str,
    warnings: &mut Vec<String>,
) -> Result<(), &'static str> {
    if tag == "script" {
        warnings.push("scripts-present".to_owned());
    }
    if tag == "iframe" {
        warnings.push("iframes-present".to_owned());
    }
    if tag == "form" {
        warnings.push("forms-present".to_owned());
    }
    inspect_attribute_names(attributes.as_bytes(), warnings)?;
    Ok(())
}

/// Lexes only attribute names. Values are skipped as opaque bytes and never retained.
fn inspect_attribute_names(bytes: &[u8], warnings: &mut Vec<String>) -> Result<(), &'static str> {
    let mut index = 0;
    while index < bytes.len() {
        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index += 1;
        }
        if bytes.get(index) == Some(&b'/') {
            index += 1;
            continue;
        }
        let name_start = index;
        while bytes
            .get(index)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(*byte, b'=' | b'/'))
        {
            index += 1;
        }
        if name_start == index {
            // The outer tag lexer has already found the closing `>`, so this is
            // malformed attribute punctuation rather than a value to interpret.
            index += 1;
            continue;
        }
        let name = &bytes[name_start..index];
        if ascii_starts_with_ignore_case(name, b"on") {
            warnings.push("event-handler-attributes-present".to_owned());
        }
        if matches_ascii_name(name, b"src")
            || matches_ascii_name(name, b"href")
            || matches_ascii_name(name, b"action")
            || matches_ascii_name(name, b"srcset")
        {
            warnings.push("resource-or-navigation-attributes-present".to_owned());
        }

        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index += 1;
        }
        if bytes.get(index) != Some(&b'=') {
            continue;
        }
        index += 1;
        while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
            index += 1;
        }
        match bytes.get(index).copied() {
            Some(quote @ (b'\'' | b'\"')) => {
                index += 1;
                while bytes.get(index) != Some(&quote) {
                    if index >= bytes.len() {
                        return Err("HTML contains an unterminated attribute quote.");
                    }
                    index += 1;
                }
                index += 1;
            }
            Some(_) => {
                while bytes
                    .get(index)
                    .is_some_and(|byte| !byte.is_ascii_whitespace())
                {
                    index += 1;
                }
            }
            // `attribute=` is a valid empty unquoted value. Its bytes are not
            // part of the projection, so there is nothing further to inspect.
            None => break,
        }
    }
    Ok(())
}

fn matches_ascii_name(name: &[u8], expected: &[u8]) -> bool {
    name.len() == expected.len() && ascii_starts_with_ignore_case(name, expected)
}

fn ascii_starts_with_ignore_case(value: &[u8], prefix: &[u8]) -> bool {
    value.len() >= prefix.len()
        && value
            .iter()
            .zip(prefix)
            .all(|(actual, expected)| actual.eq_ignore_ascii_case(expected))
}

/// Finds a syntactically delimited raw-text closing tag without copying the tail.
fn raw_text_close_offset(bytes: &[u8], start: usize, name: &str) -> Option<usize> {
    let name = name.as_bytes();
    let mut index = start;
    while index.saturating_add(name.len()).saturating_add(2) <= bytes.len() {
        if bytes.get(index) == Some(&b'<')
            && bytes.get(index + 1) == Some(&b'/')
            && ascii_starts_with_ignore_case(&bytes[index + 2..], name)
        {
            let terminator = bytes.get(index + 2 + name.len()).copied();
            if terminator.is_some_and(|byte| byte.is_ascii_whitespace() || byte == b'>') {
                return Some(index - start);
            }
        }
        index += 1;
    }
    None
}

fn normalized_path(value: &str) -> Result<String, String> {
    if value.is_empty()
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains('\0')
        || value
            .split('/')
            .any(|part| part.is_empty() || matches!(part, "." | ".."))
    {
        return Err(
            "Path must be a normalized repository-relative slash-separated file path.".to_owned(),
        );
    }
    Ok(value.to_owned())
}

fn diag(code: &str, message: impl Into<String>, pointer: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message.into(), None).with_context(pointer, "HTML intake is local, read-only, explicitly selected, and bounded to one descriptor and HTML file.", "Correct the descriptor or checked-in local HTML, then inspect again.")
}

fn result(
    descriptor_path: &str,
    metadata: Option<HtmlMetadata>,
    diagnostics: Vec<Diagnostic>,
) -> HtmlInspection {
    HtmlInspection {
        schema_version: SCHEMA.to_owned(),
        descriptor_path: descriptor_path.to_owned(),
        metadata,
        report: ValidationReport::new(diagnostics),
    }
}

#[cfg(unix)]
struct Reader {
    inner: SecureReadWorkspace,
}
#[cfg(unix)]
impl Reader {
    fn open(root: &Path) -> Result<Self, String> {
        SecureReadWorkspace::open(root)
            .map(|inner| Self { inner })
            .map_err(|_| "HTML inspection requires a safe workspace directory.".to_owned())
    }
    fn read(&self, path: &str, maximum: usize) -> Result<Vec<u8>, String> {
        self.inner.read_relative_bytes(path, maximum).map_err(|error| match error { SecureReadError::Unsafe => "Declared HTML intake file is missing, symbolic-linked, non-regular, or has an unsafe parent.".to_owned(), SecureReadError::TooLarge => "Declared HTML intake file exceeds this route's fixed size limit.".to_owned() })
    }
}
#[cfg(not(unix))]
struct Reader;
#[cfg(not(unix))]
impl Reader {
    fn open(_: &Path) -> Result<Self, String> {
        Err("HTML inspection requires a descriptor-relative reader on this host.".to_owned())
    }
    fn read(&self, _: &str, _: usize) -> Result<Vec<u8>, String> {
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::inspect_structure;
    #[test]
    fn produces_value_free_structure_and_warnings() {
        let result = inspect_structure("<!doctype html><html><body><form action='secret'><input value='hidden'><script src='https://private'></script></form></body></html>").unwrap();
        assert!(result.has_doctype);
        assert_eq!(result.elements.get("form"), Some(&1));
        assert!(result.warnings.contains(&"forms-present".to_owned()));
        assert!(result.warnings.contains(&"scripts-present".to_owned()));
        assert!(!serde_json::to_string(&result).unwrap().contains("secret"));
    }

    #[test]
    fn accepts_quoted_angles_and_raw_script_text_without_interpreting_it() {
        let result = inspect_structure("<html><body><a href='https://example.test/?q=a>b'>x</a><script>if (a < b) { x = '<not-a-tag>'; }</script></body></html>").unwrap();
        assert_eq!(result.elements.get("a"), Some(&1));
        assert_eq!(result.elements.get("script"), Some(&1));
    }

    #[test]
    fn detects_attribute_names_across_html_whitespace_without_retaining_values() {
        let result = inspect_structure(
            "<html><body><form\naction = 'https://secret.example'><input\tonclick = \"redacted()\" value='private'></form></body></html>",
        )
        .unwrap();
        assert!(
            result
                .warnings
                .contains(&"resource-or-navigation-attributes-present".to_owned())
        );
        assert!(
            result
                .warnings
                .contains(&"event-handler-attributes-present".to_owned())
        );
        let json = serde_json::to_string(&result).unwrap();
        assert!(!json.contains("secret.example"));
        assert!(!json.contains("redacted"));
        assert!(!json.contains("private"));
    }

    #[test]
    fn does_not_treat_raw_text_that_merely_starts_like_a_close_tag_as_markup() {
        let result = inspect_structure(
            "<html><body><script>const value = '</script-not><iframe src=\"https://secret.example\">';</script></body></html>",
        )
        .unwrap();
        assert_eq!(result.elements.get("script"), Some(&1));
        assert!(!result.elements.contains_key("iframe"));
        assert!(!result.warnings.contains(&"iframes-present".to_owned()));
        assert!(
            !serde_json::to_string(&result)
                .unwrap()
                .contains("secret.example")
        );
    }

    #[test]
    fn recognizes_case_insensitive_raw_text_closing_tags() {
        let result =
            inspect_structure("<html><body><script>const value = 1;</SCRIPT></body></html>")
                .unwrap();
        assert_eq!(result.elements.get("script"), Some(&1));
    }
}
