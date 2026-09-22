use jacques_core::validate_review_evidence_yaml;

#[test]
fn evidence_descriptor_rejects_unsafe_and_duplicate_material() {
    let result = validate_review_evidence_yaml(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: { id: bundle, path: review.yaml, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }\nmaterials:\n  - { id: packet, path: ../packet.yaml, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }\n  - { id: packet, path: ../packet.yaml, sha256: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb }\n",
    );
    assert!(!result.is_valid());
}

#[test]
fn evidence_descriptor_accepts_closed_material_declarations() {
    let result = validate_review_evidence_yaml(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: { id: bundle, path: review.yaml, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }\nmaterials:\n  - { id: packet, path: packet.yaml, sha256: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb }\n",
    );
    assert!(result.is_valid());
}

#[test]
fn evidence_descriptor_rejects_bundle_material_aliases() {
    let result = validate_review_evidence_yaml(
        "schemaVersion: '1.0'\nkind: jacques-review-evidence\nbundle: { id: bundle, path: review.yaml, sha256: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa }\nmaterials:\n  - { id: bundle, path: packet.yaml, sha256: bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb }\n",
    );
    assert!(!result.is_valid());
}
