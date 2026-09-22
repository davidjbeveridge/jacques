//! Pure SARIF 2.1.0 projection for JACQUES validation diagnostics.

use std::collections::BTreeSet;

use jacques_types::{Diagnostic, Severity, ValidationReport};
use serde_json::{Map, Value, json};

const SARIF_SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";
const SARIF_VERSION: &str = "2.1.0";

/// Projects a JACQUES validation report into a deterministic SARIF 2.1.0 log.
///
/// The projection is entirely in-memory. Locations are included only when their path is a
/// normalized repository-relative path and their one-based line and column are usable by SARIF.
/// Accepted paths are percent-encoded as relative URIs; absolute or otherwise unsafe paths are
/// deliberately omitted.
#[must_use]
pub fn project_sarif_2_1_0(report: &ValidationReport) -> Value {
    let mut diagnostics = report.diagnostics().iter().collect::<Vec<_>>();
    diagnostics.sort_by(|left, right| diagnostic_sort_key(left).cmp(&diagnostic_sort_key(right)));

    let rules = diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|code| json!({ "id": code, "name": code }))
        .collect::<Vec<_>>();
    let results = diagnostics.into_iter().map(result).collect::<Vec<_>>();

    json!({
        "$schema": SARIF_SCHEMA,
        "version": SARIF_VERSION,
        "runs": [{
            "tool": { "driver": { "name": "JACQUES", "rules": rules } },
            "results": results,
        }],
    })
}

fn result(diagnostic: &Diagnostic) -> Value {
    let mut result = Map::new();
    result.insert("ruleId".to_owned(), Value::String(diagnostic.code.clone()));
    result.insert(
        "level".to_owned(),
        Value::String(sarif_level(diagnostic.severity).to_owned()),
    );
    result.insert("message".to_owned(), json!({ "text": diagnostic.message }));
    if let Some(location) = sarif_location(diagnostic) {
        result.insert("locations".to_owned(), Value::Array(vec![location]));
    }
    Value::Object(result)
}

fn diagnostic_sort_key(
    diagnostic: &Diagnostic,
) -> (Option<String>, usize, usize, &str, Severity, &str) {
    let location = sarif_location_parts(diagnostic);
    (
        location.as_ref().map(|(uri, _, _)| uri.clone()),
        location.as_ref().map_or(usize::MAX, |(_, line, _)| *line),
        location
            .as_ref()
            .map_or(usize::MAX, |(_, _, column)| *column),
        &diagnostic.code,
        diagnostic.severity,
        &diagnostic.message,
    )
}

fn sarif_location(diagnostic: &Diagnostic) -> Option<Value> {
    let (uri, line, column) = sarif_location_parts(diagnostic)?;
    Some(json!({
        "physicalLocation": {
            "artifactLocation": { "uri": uri },
            "region": { "startLine": line, "startColumn": column },
        },
    }))
}

fn sarif_location_parts(diagnostic: &Diagnostic) -> Option<(String, usize, usize)> {
    let location = diagnostic.location.as_ref()?;
    let path = location.path.as_deref()?;
    (location.line > 0 && location.column > 0 && is_safe_relative_path(path))
        .then(|| (encode_relative_uri(path), location.line, location.column))
}

const fn sarif_level(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Note => "note",
    }
}

fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 1000
        && !path.starts_with('/')
        && !path.starts_with('\\')
        && !path.contains('\\')
        && path.as_bytes().get(1).is_none_or(|byte| *byte != b':')
        && path
            .split('/')
            .next()
            .is_some_and(|segment| !segment.contains(':'))
        && !path.bytes().any(|byte| byte.is_ascii_control())
        && path
            .split('/')
            .all(|segment| !segment.is_empty() && segment != "." && segment != "..")
}

fn encode_relative_uri(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'.'
                    | b'_'
                    | b'~'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
                    | b':'
                    | b'@'
                    | b'/'
            )
        {
            encoded.push(char::from(byte));
        } else {
            use std::fmt::Write as _;
            write!(encoded, "%{byte:02X}").expect("writing to String cannot fail");
        }
    }
    encoded
}
