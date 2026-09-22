#![cfg(not(unix))]

use std::path::Path;

use jacques_runtime::{AdapterConformanceInspectionOutcome, inspect_adapter_conformance};

#[test]
fn refuses_conformance_evidence_reads_when_the_no_follow_reader_is_unavailable() {
    let inspection = inspect_adapter_conformance(
        Path::new("."),
        "fixtures/adapter-conformance/v1/react-vite-report.json",
    );
    assert_eq!(
        inspection.outcome,
        AdapterConformanceInspectionOutcome::Invalid
    );
    assert!(!inspection.is_valid());
    assert!(inspection.report_digest.is_none());
    assert!(inspection.summary.is_none());
    assert_eq!(
        inspection.report.diagnostics()[0].code,
        "JACQUES-ADAPTER-CONFORMANCE-102"
    );
}
