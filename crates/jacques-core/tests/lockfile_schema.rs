use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-lockfile.schema.json");
const V11_SCHEMA: &str = include_str!("../../../schemas/jacques-lockfile-v1.1.schema.json");
const ROOT_LOCKFILE: &str = include_str!("../../../jacques.lock.json");
const MINIMAL_LOCKFILE: &str = include_str!("../../../fixtures/minimal/jacques.lock.json");

#[test]
fn lockfile_schema_is_a_valid_draft_2020_12_schema() {
    let schema = load_schema();

    jsonschema::draft202012::meta::validate(&schema)
        .expect("the checked-in lockfile schema must satisfy its declared meta-schema");
}

#[test]
fn v11_lockfile_schema_is_a_valid_closed_local_graph_contract() {
    let schema = load_v11_schema();
    jsonschema::draft202012::meta::validate(&schema)
        .expect("the v1.1 lockfile schema must satisfy its declared meta-schema");
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the v1.1 lockfile schema must compile");
    let valid = serde_json::json!({
        "schemaVersion": "1.1",
        "kind": "jacques-lockfile",
        "workspace": { "id": "graph-workspace", "version": "1.0.0", "manifestDigest": "a".repeat(64) },
        "resolvedSystems": [{ "id": "graph-workspace", "version": "1.0.0", "repositoryId": "graph-workspace", "path": ".", "source": "self-system" }],
        "resolvedRepositories": [{ "id": "graph-workspace", "role": "mixed", "topology": "monorepo", "path": ".", "source": "self-repository" }],
        "packageVersions": [],
        "contractVersions": { "manifest": "1.1", "presentationRegistry": null },
        "adapterVersions": [],
        "brandSnapshot": null,
        "presentationRegistry": null,
        "consumerRelationships": [],
        "compatibleSurfaceVersions": [],
        "lastSuccessfulSynchronization": null
    });
    assert!(validator.is_valid(&valid));

    let mut remote = valid;
    remote["resolvedSystems"][0]["source"] = Value::String("remote".to_owned());
    assert!(!validator.is_valid(&remote));
}

#[test]
fn lockfile_schema_accepts_checked_in_canonical_fixtures() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in lockfile schema must compile");

    assert!(validator.is_valid(&load_lockfile(ROOT_LOCKFILE)));
    assert!(validator.is_valid(&load_lockfile(MINIMAL_LOCKFILE)));
}

#[test]
fn lockfile_schema_rejects_unknown_properties_and_invalid_hashes() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in lockfile schema must compile");

    let mut unknown = load_lockfile(MINIMAL_LOCKFILE);
    unknown
        .as_object_mut()
        .expect("fixture root is an object")
        .insert("ordinaryUnknown".to_owned(), Value::Bool(true));
    assert!(!validator.is_valid(&unknown));

    let mut extension = load_lockfile(MINIMAL_LOCKFILE);
    extension
        .as_object_mut()
        .expect("fixture root is an object")
        .insert("x-jacques".to_owned(), serde_json::json!({}));
    assert!(!validator.is_valid(&extension));

    let mut invalid_digest = load_lockfile(MINIMAL_LOCKFILE);
    invalid_digest["workspace"]["manifestDigest"] = Value::String("not-a-digest".to_owned());
    assert!(!validator.is_valid(&invalid_digest));

    let mut unsupported_source = load_lockfile(MINIMAL_LOCKFILE);
    unsupported_source["resolvedSystems"][0]["source"] = Value::String("remote".to_owned());
    assert!(!validator.is_valid(&unsupported_source));
}

fn load_schema() -> Value {
    serde_json::from_str(SCHEMA).expect("the checked-in lockfile schema must be JSON")
}

fn load_v11_schema() -> Value {
    serde_json::from_str(V11_SCHEMA).expect("the v1.1 lockfile schema must be JSON")
}

fn load_lockfile(source: &str) -> Value {
    serde_json::from_str(source).expect("the checked-in lockfile fixture must be JSON")
}
