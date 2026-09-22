#![cfg(not(unix))]

use std::path::Path;

use jacques_runtime::ReadOnlyWorkspace;

#[test]
fn refuses_descriptor_bound_migration_access_when_no_follow_reads_are_unavailable() {
    let error = ReadOnlyWorkspace::open(Path::new("."))
        .expect_err("descriptor-bound migration planning must require no-follow reads");
    assert_eq!(
        error,
        "descriptor-relative read-only workspace access is unsupported on this host"
    );
}
