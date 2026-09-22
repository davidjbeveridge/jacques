//! Bounded, local screenshot-intake inspection.
//!
//! This module reads exactly one explicitly selected YAML descriptor and its
//! declared PNG or JPEG through no-follow workspace descriptors. It does not
//! render, OCR, decode pixels, inspect EXIF, capture a browser, or upload data.

use std::path::Path;

use jacques_core::content_digest;
use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Workspace;
#[cfg(unix)]
use crate::secure_apply::{SecureReadError, SecureReadWorkspace};

const SCHEMA: &str = "jacques-screenshot-inspection/v1";
const MAX_DESCRIPTOR_BYTES: usize = 256 * 1024;
const MAX_IMAGE_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScreenshotDescriptor {
    schema_version: u32,
    kind: String,
    screenshot: ScreenshotDeclaration,
    #[serde(flatten)]
    extensions: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScreenshotDeclaration {
    path: String,
    format: String,
    digest: String,
    width: u32,
    height: u32,
    provenance: ScreenshotProvenance,
    #[serde(flatten)]
    extensions: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotProvenance {
    /// Declared local origin; it is not independently verified.
    pub origin: String,
    #[serde(default)]
    pub captured_at: Option<String>,
    #[serde(flatten)]
    extensions: serde_json::Map<String, Value>,
}

/// Deterministic metadata read from the image container, not pixel analysis.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotMetadata {
    /// Normalized repository-relative image path.
    pub path: String,
    /// Observed container format: `png` or `jpeg`.
    pub format: String,
    /// SHA-256 over the exact inspected bytes.
    pub digest: String,
    /// Width extracted from PNG IHDR or JPEG SOF.
    pub width: u32,
    /// Height extracted from PNG IHDR or JPEG SOF.
    pub height: u32,
    /// Authored local provenance, preserved as declaration rather than verified fact.
    pub provenance: ScreenshotProvenance,
}

/// Read-only outcome for one explicit screenshot descriptor.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotInspection {
    /// Fixed result schema identity.
    pub schema_version: String,
    /// Normalized descriptor path, or an invalid sentinel.
    pub descriptor_path: String,
    /// Container metadata when both descriptor and image could be inspected.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<ScreenshotMetadata>,
    /// Descriptor and bounded-read diagnostics.
    pub report: ValidationReport,
}

impl ScreenshotInspection {
    /// Whether descriptor, bytes, digest, and declared dimensions all validate.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.metadata.is_some() && self.report.is_valid()
    }
}

/// Inspects one declared local screenshot without mutation or discovery.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn inspect_screenshot_intake(
    workspace: &Workspace,
    descriptor_path: &str,
) -> ScreenshotInspection {
    let descriptor_path = match normalized_path(descriptor_path) {
        Ok(path) => path,
        Err(message) => {
            return result(
                "<invalid-descriptor-path>",
                None,
                vec![diag("JACQUES-SCR-101", message, "/descriptor")],
            );
        }
    };
    let reader = match Reader::open(&workspace.root) {
        Ok(reader) => reader,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-SCR-102", message, "/workspace")],
            );
        }
    };
    let descriptor_bytes = match reader.read(&descriptor_path, MAX_DESCRIPTOR_BYTES) {
        Ok(bytes) => bytes,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-SCR-102", message, "/descriptor")],
            );
        }
    };
    let Ok(descriptor_source) = String::from_utf8(descriptor_bytes) else {
        return result(
            &descriptor_path,
            None,
            vec![diag(
                "JACQUES-SCR-102",
                "Screenshot descriptor must be a UTF-8 regular file.",
                "/descriptor",
            )],
        );
    };
    let descriptor = match yaml_serde::from_str::<ScreenshotDescriptor>(&descriptor_source) {
        Ok(value) => value,
        Err(error) => {
            return result(
                &descriptor_path,
                None,
                vec![diag(
                    "JACQUES-SCR-001",
                    format!("Screenshot descriptor YAML could not be parsed: {error}"),
                    "/",
                )],
            );
        }
    };
    let mut diagnostics = validate_descriptor(&descriptor);
    if !diagnostics.is_empty() {
        return result(&descriptor_path, None, diagnostics);
    }
    let image_path = match normalized_path(&descriptor.screenshot.path) {
        Ok(path) => path,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-SCR-101", message, "/screenshot/path")],
            );
        }
    };
    let bytes = match reader.read(&image_path, MAX_IMAGE_BYTES) {
        Ok(bytes) => bytes,
        Err(message) => {
            return result(
                &descriptor_path,
                None,
                vec![diag("JACQUES-SCR-102", message, "/screenshot/path")],
            );
        }
    };
    let Some((format, width, height)) = image_metadata(&bytes) else {
        return result(
            &descriptor_path,
            None,
            vec![diag(
                "JACQUES-SCR-103",
                "Declared screenshot is not a bounded PNG or baseline/progressive JPEG with dimensions.",
                "/screenshot",
            )],
        );
    };
    if format != descriptor.screenshot.format {
        diagnostics.push(diag(
            "JACQUES-SCR-104",
            "Observed image format differs from the descriptor.",
            "/screenshot/format",
        ));
    }
    if width != descriptor.screenshot.width || height != descriptor.screenshot.height {
        diagnostics.push(diag(
            "JACQUES-SCR-105",
            "Observed image dimensions differ from the descriptor.",
            "/screenshot",
        ));
    }
    let digest = content_digest(&bytes);
    if digest != descriptor.screenshot.digest {
        diagnostics.push(diag(
            "JACQUES-SCR-106",
            "Screenshot digest differs from the descriptor.",
            "/screenshot/digest",
        ));
    }
    result(
        &descriptor_path,
        Some(ScreenshotMetadata {
            path: image_path,
            format,
            digest,
            width,
            height,
            provenance: descriptor.screenshot.provenance,
        }),
        diagnostics,
    )
}

fn validate_descriptor(value: &ScreenshotDescriptor) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    if value.schema_version != 1 {
        errors.push(diag(
            "JACQUES-SCR-002",
            "schemaVersion must be 1.",
            "/schemaVersion",
        ));
    }
    if value.kind != "jacques-screenshot-intake" {
        errors.push(diag(
            "JACQUES-SCR-002",
            "kind must be 'jacques-screenshot-intake'.",
            "/kind",
        ));
    }
    if value.screenshot.format != "png" && value.screenshot.format != "jpeg" {
        errors.push(diag(
            "JACQUES-SCR-002",
            "screenshot.format must be 'png' or 'jpeg'.",
            "/screenshot/format",
        ));
    }
    if !valid_digest(&value.screenshot.digest) {
        errors.push(diag(
            "JACQUES-SCR-002",
            "screenshot.digest must be a lowercase sha256 digest.",
            "/screenshot/digest",
        ));
    }
    if value.screenshot.width == 0 || value.screenshot.height == 0 {
        errors.push(diag(
            "JACQUES-SCR-002",
            "screenshot dimensions must be positive.",
            "/screenshot",
        ));
    }
    if value.screenshot.provenance.origin != "local-manual"
        && value.screenshot.provenance.origin != "local-tool"
    {
        errors.push(diag(
            "JACQUES-SCR-002",
            "provenance.origin must be 'local-manual' or 'local-tool'.",
            "/screenshot/provenance/origin",
        ));
    }
    for key in value
        .extensions
        .keys()
        .chain(value.screenshot.extensions.keys())
        .chain(value.screenshot.provenance.extensions.keys())
    {
        if !key.starts_with("x-") {
            errors.push(diag(
                "JACQUES-SCR-002",
                format!("Unknown screenshot descriptor key '{key}'."),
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

fn image_metadata(bytes: &[u8]) -> Option<(String, u32, u32)> {
    png_dimensions(bytes)
        .map(|(width, height)| ("png".to_owned(), width, height))
        .or_else(|| {
            jpeg_dimensions(bytes).map(|(width, height)| ("jpeg".to_owned(), width, height))
        })
}

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..8) != Some(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut index = 8;
    let mut dimensions = None;
    let mut has_idat = false;
    let mut has_iend = false;
    while index < bytes.len() {
        let length = usize::try_from(u32::from_be_bytes(
            bytes.get(index..index + 4)?.try_into().ok()?,
        ))
        .ok()?;
        let chunk_end = index.checked_add(12)?.checked_add(length)?;
        if chunk_end > bytes.len() {
            return None;
        }
        let kind = bytes.get(index + 4..index + 8)?;
        let data = bytes.get(index + 8..index + 8 + length)?;
        let expected_crc =
            u32::from_be_bytes(bytes.get(index + 8 + length..chunk_end)?.try_into().ok()?);
        if crc32(&bytes[index + 4..index + 8 + length]) != expected_crc {
            return None;
        }
        match kind {
            b"IHDR" if index == 8 && length == 13 => {
                let width = u32::from_be_bytes(data[0..4].try_into().ok()?);
                let height = u32::from_be_bytes(data[4..8].try_into().ok()?);
                if width == 0 || height == 0 {
                    return None;
                }
                dimensions = Some((width, height));
            }
            b"IDAT" => has_idat = true,
            b"IEND" if length == 0 => {
                has_iend = true;
                index = chunk_end;
                break;
            }
            _ => {}
        }
        index = chunk_end;
    }
    if has_iend && index == bytes.len() && has_idat {
        dimensions
    } else {
        None
    }
}

fn jpeg_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.get(..2) != Some(b"\xff\xd8") {
        return None;
    }
    let mut index = 2;
    let mut dimensions = None;
    let mut saw_scan = false;
    while index < bytes.len() {
        if bytes[index] != 0xff {
            return None;
        }
        while bytes.get(index) == Some(&0xff) {
            index += 1;
        }
        let marker = *bytes.get(index)?;
        index += 1;
        if marker == 0xd9 {
            return if saw_scan && index == bytes.len() {
                dimensions
            } else {
                None
            };
        }
        if marker == 0x00 || (0xd0..=0xd7).contains(&marker) {
            return None;
        }
        if marker == 0xda {
            let length = usize::from(u16::from_be_bytes([
                *bytes.get(index)?,
                *bytes.get(index + 1)?,
            ]));
            let components = usize::from(*bytes.get(index + 2)?);
            if dimensions.is_none()
                || length < 8
                || length != 6usize.checked_add(components.checked_mul(2)?)?
                || index.checked_add(length)? > bytes.len()
            {
                return None;
            }
            saw_scan = true;
            index += length;
            loop {
                let byte = *bytes.get(index)?;
                index += 1;
                if byte != 0xff {
                    continue;
                }
                while bytes.get(index) == Some(&0xff) {
                    index += 1;
                }
                let next = *bytes.get(index)?;
                if next == 0x00 {
                    index += 1;
                    continue;
                }
                if (0xd0..=0xd7).contains(&next) {
                    index += 1;
                    continue;
                }
                if next == 0xd9 {
                    index += 1;
                    return if index == bytes.len() {
                        dimensions
                    } else {
                        None
                    };
                }
                // Leave the marker prefix for the outer segment parser. This
                // also handles a legal multi-scan JPEG (SOS ... marker ... SOS).
                index -= 1;
                break;
            }
            continue;
        }
        if marker == 0x01 || (0xd0..=0xd8).contains(&marker) {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([
            *bytes.get(index)?,
            *bytes.get(index + 1)?,
        ]));
        if length < 2 || index.checked_add(length)? > bytes.len() {
            return None;
        }
        if matches!(marker, 0xc0 | 0xc2) {
            let components = usize::from(*bytes.get(index + 7)?);
            if length < 11
                || length != 8usize.checked_add(components.checked_mul(3)?)?
                || dimensions.is_some()
            {
                return None;
            }
            let height = u32::from(u16::from_be_bytes([bytes[index + 3], bytes[index + 4]]));
            let width = u32::from(u16::from_be_bytes([bytes[index + 5], bytes[index + 6]]));
            if width == 0 || height == 0 {
                return None;
            }
            dimensions = Some((width, height));
        }
        index += length;
    }
    None
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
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
    Diagnostic::new(code, Severity::Error, message.into(), None).with_context(pointer, "Screenshot intake is local, read-only, explicitly selected, and bounded to one descriptor and image.", "Correct the descriptor or checked-in local image, then inspect again.")
}

fn result(
    descriptor_path: &str,
    metadata: Option<ScreenshotMetadata>,
    diagnostics: Vec<Diagnostic>,
) -> ScreenshotInspection {
    ScreenshotInspection {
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
            .map_err(|_| "Screenshot inspection requires a safe workspace directory.".to_owned())
    }
    fn read(&self, path: &str, maximum: usize) -> Result<Vec<u8>, String> {
        self.inner.read_relative_bytes(path, maximum).map_err(|error| match error { SecureReadError::Unsafe => "Declared screenshot intake file is missing, symbolic-linked, non-regular, or has an unsafe parent.".to_owned(), SecureReadError::TooLarge => "Declared screenshot intake file exceeds this route's fixed size limit.".to_owned() })
    }
}

#[cfg(test)]
mod tests {
    use super::{crc32, image_metadata, jpeg_dimensions, png_dimensions};

    #[test]
    fn reads_png_ihdr_dimensions_without_decoding_pixels() {
        fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
            let mut bytes = Vec::new();
            bytes.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
            bytes.extend_from_slice(kind);
            bytes.extend_from_slice(data);
            bytes.extend_from_slice(&crc32(&bytes[4..]).to_be_bytes());
            bytes
        }
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = vec![0; 13];
        ihdr[0..4].copy_from_slice(&3u32.to_be_bytes());
        ihdr[4..8].copy_from_slice(&2u32.to_be_bytes());
        bytes.extend(chunk(b"IHDR", &ihdr));
        bytes.extend(chunk(b"IDAT", &[]));
        bytes.extend(chunk(b"IEND", &[]));
        assert_eq!(png_dimensions(&bytes), Some((3, 2)));
        assert_eq!(image_metadata(&bytes), Some(("png".to_owned(), 3, 2)));
    }

    #[test]
    fn rejects_truncated_or_bad_crc_png() {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&13u32.to_be_bytes());
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&[0; 13]);
        bytes.extend_from_slice(&[0; 4]);
        assert_eq!(png_dimensions(&bytes), None);
    }

    #[test]
    fn rejects_non_image_and_truncated_jpeg_metadata() {
        assert_eq!(jpeg_dimensions(b"not an image"), None);
        assert_eq!(jpeg_dimensions(b"\xff\xd8\xff\xc0\0"), None);
    }

    #[test]
    fn accepts_a_complete_progressive_jpeg_with_multiple_scans() {
        let bytes = [
            0xff, 0xd8, // SOI
            0xff, 0xc2, 0, 11, 8, 0, 2, 0, 2, 1, 1, 0x11, 0, 0xff, 0xda, 0, 8, 1, 1, 0, 0, 3, 0, 0,
            0x11, 0xff, 0xda, 0, 8, 1, 1, 0, 0, 3, 0, 0, 0x22, 0xff, 0xd9, // EOI
        ];
        assert_eq!(jpeg_dimensions(&bytes), Some((2, 2)));
    }
}
#[cfg(not(unix))]
struct Reader;
#[cfg(not(unix))]
impl Reader {
    fn open(_: &Path) -> Result<Self, String> {
        Err("Screenshot inspection requires a descriptor-relative reader on this host.".to_owned())
    }
    fn read(&self, _: &str, _: usize) -> Result<Vec<u8>, String> {
        unreachable!()
    }
}
