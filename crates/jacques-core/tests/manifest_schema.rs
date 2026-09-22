use serde_json::Value;

const SCHEMA: &str = include_str!("../../../schemas/jacques-manifest.schema.json");
const MINIMAL_MANIFEST: &str = include_str!("../../../fixtures/minimal/jacques.yaml");

#[test]
fn manifest_schema_is_a_valid_draft_2020_12_schema() {
    let schema = load_schema();

    jsonschema::draft202012::meta::validate(&schema)
        .expect("the checked-in manifest schema must satisfy its declared meta-schema");
}

#[test]
fn manifest_schema_accepts_the_minimal_fixture_and_extensions() {
    let schema = load_schema();
    let instance = load_minimal_manifest();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in manifest schema must compile");

    assert!(validator.is_valid(&instance));
}

#[test]
fn manifest_schema_rejects_ordinary_unknown_keys_and_unsafe_paths() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in manifest schema must compile");

    let mut unknown_key = load_minimal_manifest();
    unknown_key
        .as_object_mut()
        .expect("fixture root is an object")
        .insert("ordinaryUnknown".to_owned(), Value::Bool(true));
    assert!(!validator.is_valid(&unknown_key));

    let mut unsafe_path = load_minimal_manifest();
    unsafe_path["surfaces"][0]["path"] = Value::String("../app".to_owned());
    assert!(!validator.is_valid(&unsafe_path));

    let mut empty_path_segment = load_minimal_manifest();
    empty_path_segment["surfaces"][0]["path"] = Value::String("app//nested".to_owned());
    assert!(!validator.is_valid(&empty_path_segment));
}

#[test]
fn manifest_schema_accepts_a_workspace_root_surface_path() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in manifest schema must compile");
    let mut instance = load_minimal_manifest();
    instance["surfaces"][0]["path"] = Value::String(".".to_owned());
    instance["generated"][0]["path"] = Value::String("src/jacques".to_owned());

    assert!(validator.is_valid(&instance));
}

#[test]
fn manifest_schema_leaves_semantic_adapter_versions_to_the_core() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("the checked-in manifest schema must compile");
    let mut instance = load_minimal_manifest();
    instance["surfaces"][0]["adapter"]["version"] =
        Value::String("not-a-semver-requirement".to_owned());

    assert!(validator.is_valid(&instance));
}

#[test]
fn manifest_schema_accepts_capability_bindings_and_rejects_invalid_capabilities() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    assert!(validator.is_valid(&load_minimal_manifest()));
    let mut invalid = load_minimal_manifest();
    invalid["skills"]["bindings"]["review"] = invalid["skills"]["bindings"]
        .as_object_mut()
        .expect("bindings")
        .remove("review.novice-usability")
        .expect("binding");
    assert!(!validator.is_valid(&invalid));
}

#[test]
fn manifest_schema_accepts_optional_surface_contracts() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let mut instance = load_minimal_manifest();
    instance["design"]["surfaceContracts"] = serde_json::json!({"web": "DESIGN.md"});

    assert!(validator.is_valid(&instance));
}

#[test]
fn manifest_schema_accepts_the_local_workspace_graph_extension() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let mut instance = load_minimal_manifest();
    instance["schemaVersion"] = Value::String("1.1".to_owned());
    instance["design"]["brandSnapshot"] = Value::String("brand-snapshot.yaml".to_owned());
    instance["repositories"] = serde_json::json!([
        {
            "id": "design-repo",
            "role": "design-system",
            "topology": "monorepo",
            "location": { "type": "workspace", "path": "packages/design" }
        }
    ]);
    instance["systems"] = serde_json::json!([
        {
            "id": "ui-kit",
            "kind": "design-system",
            "version": "1.2.0",
            "repository": "design-repo",
            "location": { "type": "workspace", "path": "packages/design/ui" }
        }
    ]);
    instance["surfaces"][0]["consumes"] = serde_json::json!([
        { "system": "ui-kit", "version": "^1.2" }
    ]);

    assert!(validator.is_valid(&instance));
}

#[test]
fn manifest_schema_refuses_uncontracted_external_repository_locations() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let mut instance = load_minimal_manifest();
    instance["schemaVersion"] = Value::String("1.1".to_owned());
    instance["design"]["brandSnapshot"] = Value::String("brand-snapshot.yaml".to_owned());
    instance["repositories"] = serde_json::json!([
        {
            "id": "external-system",
            "role": "design-system",
            "topology": "separate-system",
            "location": {
                "type": "remote",
                "url": "https://example.invalid/jacques.git"
            }
        }
    ]);

    assert!(
        !validator.is_valid(&instance),
        "the v1.1 graph contract permits only explicit workspace-contained locations; it must not silently accept a remote transport"
    );
}

#[test]
fn manifest_schema_rejects_duplicate_design_entry_points() {
    let schema = load_schema();
    let validator = jsonschema::draft202012::options()
        .build(&schema)
        .expect("schema compiles");
    let mut instance = load_minimal_manifest();
    instance["design"]["entryPoints"] = serde_json::json!(["DESIGN.md", "DESIGN.md"]);

    assert!(!validator.is_valid(&instance));
}

fn load_schema() -> Value {
    serde_json::from_str(SCHEMA).expect("the checked-in manifest schema must be JSON")
}

fn load_minimal_manifest() -> Value {
    yaml_serde::from_str(MINIMAL_MANIFEST).expect("the minimal fixture must be YAML")
}
