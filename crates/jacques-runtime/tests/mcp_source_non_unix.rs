#![cfg(not(unix))]

use std::path::Path;

use jacques_runtime::{McpDesignSourceInspectionOutcome, inspect_mcp_design_source};

#[test]
fn refuses_external_mcp_snapshot_reads_when_the_no_follow_reader_is_unavailable() {
    let inspection = inspect_mcp_design_source(Path::new("."), "design/mcp/source.intake.yaml");

    assert_eq!(
        inspection.outcome,
        McpDesignSourceInspectionOutcome::Invalid
    );
    assert!(!inspection.is_valid());
    assert!(inspection.descriptor_digest.is_none());
    assert!(inspection.snapshot_digest.is_none());
    assert!(inspection.summary.is_none());
    assert_eq!(
        inspection.report.diagnostics()[0].code,
        "JACQUES-MCP-SOURCE-102"
    );
}
