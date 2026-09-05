//! Static authority checks for the declared UIS adapter surfaces.
//!
//! This is deliberately a narrow production-source audit. It prevents the
//! declared adapters from growing a second semantic resolver while leaving
//! target-specific projection and static inspection code in their own crates.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
struct SemanticAdapter {
    crate_name: &'static str,
    projection_entrypoint: &'static str,
}

const SEMANTIC_ADAPTERS: &[SemanticAdapter] = &[
    SemanticAdapter {
        crate_name: "uis-adapter-react",
        projection_entrypoint: "project_resolved_presentation_bindings",
    },
    SemanticAdapter {
        crate_name: "uis-adapter-web",
        projection_entrypoint: "project_resolved_presentation_bindings",
    },
    SemanticAdapter {
        crate_name: "uis-adapter-react-native",
        projection_entrypoint: "project_resolved_presentation",
    },
    SemanticAdapter {
        crate_name: "uis-adapter-native",
        projection_entrypoint: "project_resolved_presentation",
    },
];

const DECLARED_ADAPTER_CRATES: &[&str] = &[
    "uis-adapter-react",
    "uis-adapter-web",
    "uis-adapter-react-native",
    "uis-adapter-native",
    "uis-adapter-tauri",
];

// This is deliberately a finite production-source inventory, not a workspace
// scan or Rust module parser. Each checked crate lists every Rust file under
// its `src` tree. That makes additions fail closed; integration tests outside
// `src` remain outside this receipt. Studio seals its authored production
// TypeScript/TSX sources; its one checked-in test and ambient declaration are
// separately enumerated below so neither exclusion is implicit.
const PRODUCTION_ENTRY_CRATES: &[&str] = &["uis-cli", "uis-mcp", "uis-daemon"];
const PRODUCTION_SOURCE_FILES: &[(&str, &[&str])] = &[
    ("uis-adapter-react", &["src/lib.rs"]),
    ("uis-adapter-web", &["src/lib.rs"]),
    ("uis-adapter-react-native", &["src/lib.rs"]),
    ("uis-adapter-native", &["src/lib.rs"]),
    ("uis-adapter-tauri", &["src/lib.rs"]),
    ("uis-cli", &["src/main.rs"]),
    (
        "uis-mcp",
        &["src/conformance.rs", "src/lib.rs", "src/main.rs"],
    ),
    ("uis-daemon", &["src/lib.rs"]),
    (
        "uis-runtime",
        &[
            "src/adapter_conformance.rs",
            "src/affinity.rs",
            "src/asset.rs",
            "src/context_packet.rs",
            "src/figma.rs",
            "src/flatten.rs",
            "src/generated_bindings.rs",
            "src/harness.rs",
            "src/html.rs",
            "src/lib.rs",
            "src/mcp_source.rs",
            "src/migration_apply.rs",
            "src/penpot.rs",
            "src/preview_session.rs",
            "src/preview_store.rs",
            "src/reviewed_registry_change.rs",
            "src/screenshot.rs",
            "src/secure_apply.rs",
            "src/semantic_resolution.rs",
            "src/stitch.rs",
        ],
    ),
];
const STUDIO_PRODUCTION_SOURCE_FILES: &[&str] =
    &["App.tsx", "bridge.ts", "data.ts", "main.tsx", "types.ts"];
const STUDIO_TEST_SOURCE_FILES: &[&str] = &["App.test.tsx"];
const STUDIO_AMBIENT_DECLARATION_SOURCE_FILES: &[&str] = &["vite-env.d.ts"];

#[test]
fn declared_surface_inventory_is_explicit_and_complete() {
    let mut actual = workspace_crate_names()
        .into_iter()
        // API and conformance are shared protocol/support crates, not
        // application surfaces. Every remaining uis-adapter-* crate is a
        // declared surface that must appear in this receipt.
        .filter(|crate_name| {
            crate_name.starts_with("uis-adapter-")
                && !matches!(
                    crate_name.as_str(),
                    "uis-adapter-api" | "uis-adapter-conformance"
                )
        })
        .collect::<Vec<_>>();
    let mut expected = DECLARED_ADAPTER_CRATES
        .iter()
        .map(|crate_name| (*crate_name).to_owned())
        .collect::<Vec<_>>();
    actual.sort();
    expected.sort();
    assert_eq!(
        actual, expected,
        "every uis-adapter-* application surface must be explicitly reviewed by this authority receipt"
    );
}

#[test]
fn production_source_inventory_is_explicit_and_complete() {
    for (crate_name, expected) in PRODUCTION_SOURCE_FILES {
        assert_production_source_inventory(crate_name, expected);
    }
}

#[test]
fn studio_production_source_inventory_is_explicit_and_complete() {
    assert_studio_source_inventory();
}

#[test]
fn semantic_adapters_project_only_the_shared_resolved_input() {
    for adapter in SEMANTIC_ADAPTERS {
        let manifest = crate_manifest(adapter.crate_name);
        let code = production_code(adapter.crate_name);

        assert_dependency(&manifest, "uis-adapter-api", adapter.crate_name);
        assert_dependency(&manifest, "uis-core", adapter.crate_name);
        assert_no_dependency(&manifest, "uis-runtime", adapter.crate_name);
        assert!(
            code.contains("ResolvedPresentationInput"),
            "{} must receive the adapter-neutral resolved input at its projection boundary",
            adapter.crate_name
        );
        let projection = projection_function(&code, adapter.projection_entrypoint);
        let signature = projection_signature(projection, adapter.projection_entrypoint);
        assert!(
            signature.contains("input: &ResolvedPresentationInput"),
            "{} must expose {} over ResolvedPresentationInput",
            adapter.crate_name,
            adapter.projection_entrypoint
        );
        assert!(
            projection.contains("validate_resolved_presentation_input(input)"),
            "{} must validate the shared projection transport inside {} before encoding it",
            adapter.crate_name,
            adapter.projection_entrypoint
        );

        // Static planners currently using the core resolver may keep doing so,
        // but a future runtime-only path is valid too. The invariant is that
        // no adapter can define a second resolver.
        if code.contains("resolve_presentation_mode(") {
            assert!(
                code.contains("use uis_core::") && code.contains("resolve_presentation_mode"),
                "{} resolver use must remain the shared uis-core resolver",
                adapter.crate_name
            );
        }
        assert!(!code.contains("fn resolve_presentation_mode"));
        assert!(!has_local_resolver_declaration(&code));
        assert!(!code.contains("mod semantic_resolution"));
    }
}

#[test]
fn tauri_has_no_semantic_registry_or_resolver_authority() {
    let manifest = crate_manifest("uis-adapter-tauri");
    let code = production_code("uis-adapter-tauri");

    assert_dependency(&manifest, "uis-adapter-api", "uis-adapter-tauri");
    assert_no_dependency(&manifest, "uis-runtime", "uis-adapter-tauri");
    for forbidden in [
        "ResolvedPresentationInput",
        "PresentationRegistry",
        "resolve_presentation_mode",
        "resolve_enriched_presentation_registry",
        "semantic_resolution",
    ] {
        assert!(
            !code.contains(forbidden),
            "uis-adapter-tauri must not own semantic presentation authority: {forbidden}"
        );
    }
    assert!(!has_local_semantic_state_declaration(&code));
}

#[test]
fn runtime_is_the_lock_bound_workspace_semantic_authority() {
    let manifest = read_workspace_file("crates/uis-runtime/Cargo.toml");
    let source = read_workspace_file("crates/uis-runtime/src/semantic_resolution.rs");
    let code = strip_comments_and_strings(&source);
    let runtime_lib =
        strip_comments_and_strings(&read_workspace_file("crates/uis-runtime/src/lib.rs"));

    assert_dependency(&manifest, "uis-core", "uis-runtime");
    assert_dependency(&manifest, "uis-adapter-api", "uis-runtime");
    for required in [
        "pub fn resolve_workspace_semantic_presentation(",
        "pub fn resolve_workspace_semantic_presentation_at_path(",
        "pub fn resolved_presentation_input(",
        "ReadOnlyWorkspace",
        "validate_local_lockfile_json_with_brand(",
        "resolve_enriched_presentation_registry(",
        "ResolvedPresentationInput::new(",
    ] {
        assert!(
            code.contains(required),
            "uis-runtime semantic authority must retain {required}"
        );
    }
    assert!(
        runtime_lib.contains("mod semantic_resolution;")
            && runtime_lib.contains("resolve_workspace_semantic_presentation"),
        "runtime semantic authority must be exposed through the runtime boundary"
    );
}

#[test]
fn production_validation_and_resolution_entries_route_through_shared_boundaries() {
    for crate_name in PRODUCTION_ENTRY_CRATES {
        let manifest = crate_manifest(crate_name);
        let code = production_code(crate_name);

        assert_dependency(&manifest, "uis-core", crate_name);
        assert_dependency(&manifest, "uis-runtime", crate_name);
        assert!(
            code.contains("use uis_core::"),
            "{crate_name} must route production validation through uis-core"
        );
        assert!(
            code.contains("use uis_runtime::") || code.contains("uis_runtime::"),
            "{crate_name} must route production resolution through uis-runtime"
        );
    }
}

#[test]
fn only_runtime_defines_lock_bound_semantic_resolution_entrypoints() {
    let runtime = production_code("uis-runtime");
    for required in [
        "pub fn resolve_workspace_semantic_presentation(",
        "pub fn resolve_workspace_semantic_presentation_at_path(",
        "ReadOnlyWorkspace::open(workspace_root)",
    ] {
        assert!(
            runtime.contains(required),
            "uis-runtime must retain its lock-bound semantic resolution entrypoint: {required}"
        );
    }

    for crate_name in PRODUCTION_ENTRY_CRATES {
        let code = production_code(crate_name);
        for forbidden in [
            "fn resolve_workspace_semantic_presentation(",
            "fn resolve_workspace_semantic_presentation_at_path(",
            "struct WorkspaceSemanticResolution",
            "enum WorkspaceSemanticResolution",
            "type WorkspaceSemanticResolution",
        ] {
            assert!(
                !code.contains(forbidden),
                "{crate_name} must not define runtime-owned lock-bound semantic resolution: {forbidden}"
            );
        }
    }
}

#[test]
fn non_runtime_production_surfaces_do_not_define_semantic_authority() {
    for crate_name in PRODUCTION_ENTRY_CRATES {
        let code = production_code(crate_name);
        assert!(
            !has_local_semantic_authority_declaration(&code),
            "{crate_name}"
        );
        assert!(
            !has_local_semantic_authority_state_declaration(&code),
            "{crate_name}"
        );
        assert!(!code.contains("mod semantic_resolution"), "{crate_name}");
    }

    for source in STUDIO_PRODUCTION_SOURCE_FILES {
        let code = strip_comments_and_strings(&read_studio_source(source));
        for forbidden in [
            "resolve_workspace_semantic_presentation",
            "WorkspaceSemanticResolution",
            "SemanticResolver",
            "PresentationResolver",
            "ReadOnlyWorkspace",
        ] {
            assert!(
                !code.contains(forbidden),
                "the authored Studio production source {source} must remain a transport/UI client, not semantic authority: {forbidden}"
            );
        }
        assert!(
            !has_studio_semantic_authority_declaration(&code),
            "the authored Studio production source {source} must not declare a local semantic resolver, registry, or engine"
        );
    }
}

#[test]
fn source_scanner_ignores_comments_and_strings() {
    let code = strip_comments_and_strings(
        r##"// fn resolve_presentation_mode() {}
let double = "struct SemanticResolver \" escaped";
let single = 'struct PresentationRegistry \' escaped';
let template = `class SemanticEngine ${"resolveSemanticPresentation"}`;
let raw = r#"fn resolve_semantic_presentation() {}"#;"##,
    );
    assert!(!code.contains("resolve_presentation_mode"));
    assert!(!code.contains("SemanticResolver"));
    assert!(!code.contains("PresentationRegistry"));
    assert!(!code.contains("SemanticEngine"));
    assert!(!code.contains("resolveSemanticPresentation"));
    assert!(!code.contains("resolve_semantic_presentation"));
}

#[test]
fn source_scanner_preserves_template_interpolations_but_not_template_text() {
    let code = strip_comments_and_strings(
        r#"const ignored = `resolveSemanticPresentation ${"resolvePresentationRegistry"}`;
const executable = `${(() => {
    const nested = { label: "SemanticEngine" };
    function resolveSemanticPresentation() {
        return `text ${/* comment */ { value: "ignored" }.value}`;
    }
    return nested;
})()}`;"#,
    );

    assert!(!code.contains("const ignored = `resolveSemanticPresentation"));
    assert!(!code.contains("resolvePresentationRegistry"));
    assert!(code.contains("function resolveSemanticPresentation()"));
    assert!(has_studio_semantic_authority_declaration(&code));
}

#[test]
fn source_scanner_preserves_template_code_after_regex_braces() {
    let code = strip_comments_and_strings(
        r"const executable = `${/[}]/.test(value) ? (() => {
    abstract class SemanticEngine {}
    return SemanticEngine;
})() : null}`;",
    );

    assert!(!code.contains("/[}]/"));
    assert!(code.contains("abstract class SemanticEngine"));
    assert!(has_studio_semantic_authority_declaration(&code));
}

#[test]
fn source_scanner_accepts_tsx_closing_tags_without_treating_them_as_regexes() {
    let code = strip_comments_and_strings("const view = <section><div>{value}</div></section>;");
    assert!(code.contains("value"));
}

#[test]
#[should_panic(expected = "unterminated template")]
fn source_scanner_fails_closed_on_unterminated_template_interpolation() {
    strip_comments_and_strings("const value = `${unknownLexicalForm();`");
}

#[test]
fn authority_scanner_handles_public_visibility_and_scans_inline_tests() {
    assert!(
        public_function_offset(
            "pub(in crate::adapter) fn project(input: &ResolvedPresentationInput) -> () {}",
            "project"
        )
        .is_some()
    );
    assert!(
        public_function_offset(
            "pub(crate) fn project(input: &ResolvedPresentationInput) -> () {}",
            "project"
        )
        .is_some()
    );
    assert!(has_local_resolver_declaration(
        "#[cfg(test)] mod tests { fn resolve_presentation_mode() {} }"
    ));
    for declaration in [
        "async fn resolve_presentation_mode() {}",
        "const fn resolve_presentation_mode() {}",
        "unsafe fn resolve_presentation_mode() {}",
        "pub extern \"C\" fn resolve_presentation_mode() {}",
        "pub(crate) unsafe extern \"C\" fn resolve_presentation_mode() {}",
    ] {
        assert!(has_local_resolver_declaration(declaration), "{declaration}");
    }
}

#[test]
fn authority_scanner_refuses_obvious_local_authority_names() {
    for declaration in [
        "fn resolve_semantic_presentation() {}",
        "fn resolvePresentationRegistry() {}",
        "struct SemanticEngine;",
        "type PresentationResolverRegistry = ();",
        "enum SemanticResolverState {}",
    ] {
        assert!(
            has_local_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
    for declaration in [
        "fn resolve_cache_entry() {}",
        "struct PresentationMetadata;",
        "struct EngineConfig;",
    ] {
        assert!(
            !has_local_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
}

#[test]
fn rust_authority_scanner_refuses_bounded_hostile_declaration_forms() {
    for declaration in [
        "#[allow(dead_code)] pub struct SemanticEngine;",
        "struct r#SemanticEngine;",
        "static SemanticResolverState: OnceLock<()> = OnceLock::new();",
        "let resolve_semantic_presentation = move |input| input;",
        "let (resolve_semantic_presentation,) = (|input| input,);",
        "macro_rules! PresentationRegistryResolver { () => {} }",
    ] {
        assert!(
            has_local_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
}

#[test]
fn rust_authority_scanner_checks_every_tuple_closure_binding() {
    assert!(has_local_semantic_authority_declaration(
        "let (_, resolve_semantic_presentation) = ((), |input| input);"
    ));
    assert!(!has_local_semantic_authority_declaration(
        "let (_, ordinary_local) = ((), |input| input);"
    ));
}

#[test]
fn dependency_scanner_detects_renamed_and_target_runtime_dependencies() {
    let renamed = r#"
[dependencies]
runtime_alias = { package = "uis-runtime", path = "../uis-runtime" }
"#;
    let target_specific = r#"
[target.'cfg(unix)'.dependencies]
uis-runtime = { path = "../uis-runtime" }
"#;
    let compact_alias = r#"
[dependencies]
runtime_alias={package="uis-runtime",path="../uis-runtime"}
"#;
    let nested_alias = r#"
[dependencies.runtime_alias]
package = "uis-runtime"
path = "../uis-runtime"
"#;
    let nested_target_alias = r#"
[target.'cfg(unix)'.dependencies.runtime_alias]
package = "uis-runtime"
path = "../uis-runtime"
"#;
    let workspace_alias = r"
[dependencies.runtime_alias]
workspace = true
";
    let inline_workspace_alias = r"
[dependencies]
runtime_alias = { workspace = true }
";
    let dotted_workspace_alias = r"
[dependencies]
runtime_alias.workspace = true
";
    let target_inline_workspace_alias = r"
[target.'cfg(unix)'.dependencies]
runtime_alias = { workspace = true }
";
    let target_dotted_workspace_alias = r"
[target.'cfg(unix)'.dependencies]
runtime_alias.workspace = true
";
    let single_quoted_key = r"
[dependencies]
'uis-runtime' = { path = '../uis-runtime' }
";
    let dotted_alias = r#"
[dependencies]
runtime_alias.package = "uis-runtime"
runtime_alias.path = "../uis-runtime"
"#;
    let target_dotted_alias = r#"
[target.'cfg(unix)'.dependencies]
runtime_alias.package = "uis-runtime"
runtime_alias.path = "../uis-runtime"
"#;

    assert!(declares_production_dependency(renamed, "uis-runtime"));
    assert!(declares_production_dependency(
        target_specific,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(compact_alias, "uis-runtime"));
    assert!(declares_production_dependency(nested_alias, "uis-runtime"));
    assert!(declares_production_dependency(
        nested_target_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        workspace_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        inline_workspace_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        dotted_workspace_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        target_inline_workspace_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        target_dotted_workspace_alias,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(
        single_quoted_key,
        "uis-runtime"
    ));
    assert!(declares_production_dependency(dotted_alias, "uis-runtime"));
    assert!(declares_production_dependency(
        target_dotted_alias,
        "uis-runtime"
    ));
    assert!(dependency_declaration(renamed, "uis-runtime").is_some());
}

#[test]
fn production_source_inventory_rejects_an_unlisted_rust_file() {
    let actual = ["src/lib.rs", "src/added_module.rs"];
    assert_eq!(
        unlisted_production_sources(actual, &["src/lib.rs"]),
        vec!["src/added_module.rs"]
    );
}

#[test]
fn studio_source_inventory_classifies_only_explicit_test_and_ambient_exclusions() {
    let classified = classify_studio_source_inventory([
        "App.tsx",
        "App.test.tsx",
        "components/Inspector.tsx",
        "types.d.ts",
        "vite-env.d.ts",
    ]);
    assert_eq!(
        classified.production,
        vec![
            "App.tsx".to_owned(),
            "components/Inspector.tsx".to_owned(),
            "types.d.ts".to_owned(),
        ]
    );
    assert_eq!(classified.tests, vec!["App.test.tsx".to_owned()]);
    assert_eq!(
        classified.ambient_declarations,
        vec!["vite-env.d.ts".to_owned()]
    );
}

#[test]
fn studio_source_inventory_rejects_a_new_test_or_ambient_declaration_until_listed() {
    let classified =
        classify_studio_source_inventory(["App.tsx", "New.test.ts", "custom-env.d.ts"]);
    assert_eq!(
        classified.production,
        vec![
            "App.tsx".to_owned(),
            "New.test.ts".to_owned(),
            "custom-env.d.ts".to_owned(),
        ]
    );
    assert!(classified.tests.is_empty());
    assert!(classified.ambient_declarations.is_empty());
}

#[test]
fn workspace_manifest_scanner_accepts_compact_names_and_refuses_unknown_members() {
    let workspace = r#"
[workspace]
members = ["crates/uis-adapter-next", "crates/uis-core"]
"#;
    assert_eq!(
        workspace_member_paths(workspace).expect("compact members must be supported"),
        ["crates/uis-adapter-next", "crates/uis-core"]
    );
    assert_eq!(
        package_name_from_manifest("[package]\n name=\"uis-adapter-next\"")
            .expect("compact package name must be supported"),
        "uis-adapter-next"
    );
    assert!(workspace_member_paths("[workspace]\nmembers = [\"crates/*\"]").is_err());
    assert!(package_name_from_manifest("[package]\nversion = \"0.1.0\"").is_err());
}

#[test]
fn workspace_dependency_aliases_resolve_or_fail_closed() {
    let workspace = r#"
[workspace.dependencies]
runtime_alias = { package = "uis-runtime", path = "crates/uis-runtime" }
serde = "1"
"#;
    assert_eq!(
        workspace_dependency_package_from_manifest(workspace, "runtime_alias"),
        Some("uis-runtime".to_owned())
    );
    assert_eq!(
        workspace_dependency_package_from_manifest(workspace, "serde"),
        Some("serde".to_owned())
    );
    assert_eq!(
        workspace_dependency_package_from_manifest(workspace, "missing"),
        None
    );
}

#[test]
fn studio_authority_scanner_refuses_declarations_from_prior_audit_examples() {
    for declaration in [
        "function resolveSemanticPresentation() {}",
        "export async function resolvePresentationRegistry() {}",
        "export class SemanticEngine {}",
        "export const resolvePresentationRegistry = () => {}",
        "let resolveSemanticPresentation = async () => {}",
        "var SemanticEngine = () => {}",
    ] {
        assert!(
            has_studio_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
    assert!(!has_studio_semantic_authority_declaration(
        "const resolvePresentationRegistryLabel = 'transport only';"
    ));
}

#[test]
fn studio_authority_scanner_refuses_abstract_classes_and_multiline_arrows() {
    for declaration in [
        "export abstract class SemanticEngine {}",
        "export const resolvePresentationRegistry =\n    async (input: Input) =>\n        input;",
    ] {
        assert!(
            has_studio_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
}

#[test]
fn studio_authority_scanner_refuses_object_method_declarations_but_not_calls() {
    assert!(has_studio_semantic_authority_declaration(
        "const bridge = { resolveSemanticPresentation(input) { return input; } };"
    ));
    assert!(!has_studio_semantic_authority_declaration(
        "bridge.resolveSemanticPresentation(input);"
    ));
}

#[test]
fn studio_authority_scanner_refuses_object_property_arrow_declarations() {
    for declaration in [
        "const bridge = { resolveSemanticPresentation: input => input };",
        "const bridge = { resolvePresentationRegistry: async (input: Input) => input };",
    ] {
        assert!(
            has_studio_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
}

#[test]
fn studio_authority_scanner_refuses_class_methods_after_prior_bodies() {
    for declaration in [
        "class Bridge { harmless() {} resolveSemanticPresentation(input) { return input; } }",
        "class Bridge { public static async *resolvePresentationRegistry<T>(input: T) { yield input; } }",
        "class Bridge { protected override resolveSemanticPresentation<T extends Input>(input: T) { return input; } }",
    ] {
        assert!(
            has_studio_semantic_authority_declaration(declaration),
            "{declaration}"
        );
    }
}

#[test]
fn source_scanner_preserves_rust_lifetimes_before_later_single_quoted_text() {
    let code = strip_comments_and_strings(
        "fn resolve_semantic_presentation<'a>(input: &'a str) { let label = 'x'; }",
    );
    assert!(code.contains("fn resolve_semantic_presentation"));
    assert!(has_local_semantic_authority_declaration(&code));
}

#[test]
fn source_scanner_preserves_rust_lifetimes_in_bounds_and_where_clauses() {
    for declaration in [
        "fn resolve_semantic_presentation<'a: 'b + Send>(input: &'a str) where 'a: 'b { let label = 'x'; }",
        "fn resolve_semantic_presentation<'a + 'b>(input: &'a str) { let label = 'x'; }",
    ] {
        let code = strip_comments_and_strings(declaration);
        assert!(
            code.contains("fn resolve_semantic_presentation"),
            "{declaration}"
        );
        assert!(
            has_local_semantic_authority_declaration(&code),
            "{declaration}"
        );
    }
}

fn has_local_semantic_authority_declaration(code: &str) -> bool {
    rust_declaration_names(code).any(is_local_semantic_authority_name)
}

fn has_studio_semantic_authority_declaration(code: &str) -> bool {
    typescript_declaration_names(code).any(is_local_semantic_authority_name)
        || has_typescript_method_semantic_authority_declaration(code)
        || has_typescript_property_arrow_semantic_authority_declaration(code)
}

fn has_typescript_method_semantic_authority_declaration(code: &str) -> bool {
    let tokens = code_tokens(code);
    (0..tokens.len()).any(|index| {
        let name_index = typescript_method_name_index(&tokens, index);
        let Some(name) = tokens
            .get(name_index)
            .and_then(|token| identifier_token(token))
        else {
            return false;
        };
        is_local_semantic_authority_name(name)
            && typescript_method_parameter_list_follows(&tokens, name_index)
            && typescript_method_declaration_prefix(&tokens, index)
    })
}

fn has_typescript_property_arrow_semantic_authority_declaration(code: &str) -> bool {
    let tokens = code_tokens(code);
    (0..tokens.len()).any(|index| {
        let Some(name) = tokens.get(index).and_then(|token| identifier_token(token)) else {
            return false;
        };
        is_local_semantic_authority_name(name)
            && tokens.get(index + 1) == Some(&":")
            && typescript_method_declaration_prefix(&tokens, index)
            && tokens[index + 2..]
                .iter()
                .take_while(|token| !matches!(**token, ";" | "}"))
                .any(|token| *token == "=>")
    })
}

fn typescript_method_name_index(tokens: &[&str], index: usize) -> usize {
    let mut name_index = index;
    while tokens.get(name_index).is_some_and(|token| {
        matches!(
            *token,
            "abstract"
                | "accessor"
                | "async"
                | "declare"
                | "get"
                | "override"
                | "private"
                | "protected"
                | "public"
                | "readonly"
                | "set"
                | "static"
        ) || *token == "*"
    }) {
        name_index += 1;
    }
    name_index
}

fn typescript_method_parameter_list_follows(tokens: &[&str], name_index: usize) -> bool {
    let mut index = name_index + 1;
    if tokens.get(index) == Some(&"<") {
        let mut depth = 0usize;
        while let Some(token) = tokens.get(index) {
            match *token {
                "<" => depth += 1,
                ">" => {
                    depth = depth
                        .checked_sub(1)
                        .expect("generic depth must not underflow");
                    if depth == 0 {
                        index += 1;
                        break;
                    }
                }
                _ => {}
            }
            index += 1;
        }
        if depth != 0 {
            return false;
        }
    }
    tokens.get(index) == Some(&"(")
}

fn typescript_method_declaration_prefix(tokens: &[&str], index: usize) -> bool {
    index
        .checked_sub(1)
        .and_then(|previous| tokens.get(previous))
        .is_some_and(|previous| matches!(*previous, "{" | "," | ";" | "}"))
}

fn rust_declaration_names(code: &str) -> impl Iterator<Item = &str> {
    let tokens = code_tokens(code);
    (0..tokens.len()).flat_map(move |index| rust_declaration_names_at(&tokens, index))
}

fn rust_declaration_names_at<'a>(tokens: &[&'a str], index: usize) -> Vec<&'a str> {
    match tokens[index] {
        "struct" | "enum" | "type" | "trait" | "union" | "fn" => {
            identifier_token(tokens.get(index + 1).copied().unwrap_or_default())
                .into_iter()
                .collect()
        }
        "static" => {
            let mut name_index = index + 1;
            if tokens.get(name_index) == Some(&"mut") {
                name_index += 1;
            }
            identifier_token(tokens.get(name_index).copied().unwrap_or_default())
                .into_iter()
                .collect()
        }
        "const" if tokens.get(index + 1) != Some(&"fn") => {
            identifier_token(tokens.get(index + 1).copied().unwrap_or_default())
                .into_iter()
                .collect()
        }
        "let" => {
            let mut name_index = index + 1;
            if tokens.get(name_index) == Some(&"mut") {
                name_index += 1;
            }
            let statement = &tokens[name_index..];
            let Some(assignment) = statement.iter().position(|token| *token == "=") else {
                return Vec::new();
            };
            let has_closure = statement[assignment + 1..]
                .iter()
                .take_while(|token| **token != ";")
                .any(|token| matches!(*token, "|" | "||"));
            if has_closure {
                statement[..assignment]
                    .iter()
                    .filter_map(|token| identifier_token(token))
                    .collect()
            } else {
                Vec::new()
            }
        }
        "macro_rules" if tokens.get(index + 1) == Some(&"!") => {
            identifier_token(tokens.get(index + 2).copied().unwrap_or_default())
                .into_iter()
                .collect()
        }
        name if tokens.get(index + 1) == Some(&"!") => identifier_token(name).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn typescript_declaration_names(code: &str) -> impl Iterator<Item = &str> {
    let tokens = code_tokens(code);
    (0..tokens.len()).filter_map(move |index| {
        let token = tokens[index];
        if matches!(token, "function" | "class" | "interface" | "type") {
            return identifier_token(tokens.get(index + 1).copied()?);
        }
        if !matches!(token, "const" | "let" | "var") {
            return None;
        }

        let name = identifier_token(tokens.get(index + 1).copied()?)?;
        let initializer = tokens[index + 2..]
            .iter()
            .take_while(|token| **token != ";")
            .skip_while(|token| **token != "=")
            .skip(1);
        initializer
            .clone()
            .any(|token| matches!(*token, "=>" | "function" | "class"))
            .then_some(name)
    })
}

fn code_tokens(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
            continue;
        }

        let start = index;
        if bytes[index] == b'r'
            && bytes.get(index + 1) == Some(&b'#')
            && bytes
                .get(index + 2)
                .is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_')
        {
            index += 3;
            while bytes
                .get(index)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                index += 1;
            }
        } else if bytes[index].is_ascii_alphabetic() || bytes[index] == b'_' {
            index += 1;
            while bytes
                .get(index)
                .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
            {
                index += 1;
            }
        } else if index + 1 < bytes.len()
            && bytes[index].is_ascii()
            && bytes[index + 1].is_ascii()
            && matches!(
                &code[index..index + 2],
                "=>" | "->" | "::" | "==" | "!=" | "<=" | ">=" | "&&" | "||"
            )
        {
            index += 2;
        } else {
            index += code[index..]
                .chars()
                .next()
                .expect("token must start at a character boundary")
                .len_utf8();
        }
        tokens.push(&code[start..index]);
    }
    tokens
}

fn identifier_token(token: &str) -> Option<&str> {
    let normalized = token.strip_prefix("r#").unwrap_or(token);
    normalized
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        .then_some(normalized)
}

fn has_local_semantic_authority_state_declaration(code: &str) -> bool {
    has_local_semantic_authority_declaration(code)
}

fn has_local_resolver_declaration(code: &str) -> bool {
    rust_declaration_names(code).any(is_local_resolver_name)
}

fn projection_signature<'a>(projection: &'a str, entrypoint: &str) -> &'a str {
    let end = projection
        .find(") ->")
        .unwrap_or_else(|| panic!("projection entrypoint {entrypoint} lacks a typed return"));
    &projection[..=end]
}

fn projection_function<'a>(code: &'a str, entrypoint: &str) -> &'a str {
    let offset = public_function_offset(code, entrypoint)
        .unwrap_or_else(|| panic!("missing public semantic projection entrypoint {entrypoint}"));
    let tail = &code[offset..];
    let open = tail
        .find('{')
        .unwrap_or_else(|| panic!("projection entrypoint {entrypoint} lacks a body"));
    let close = matching_brace(tail, open)
        .unwrap_or_else(|| panic!("projection entrypoint {entrypoint} has an unclosed body"));
    &tail[..=close]
}

fn public_function_offset(code: &str, entrypoint: &str) -> Option<usize> {
    let mut offset = 0;
    for line in code.split_inclusive('\n') {
        let (is_public, declaration) = declaration_visibility(line);
        if is_public && declaration.starts_with(&format!("fn {entrypoint}(")) {
            return Some(offset + line.len() - declaration.len());
        }
        offset += line.len();
    }
    None
}

fn matching_brace(source: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn declaration_visibility(line: &str) -> (bool, &str) {
    let mut rest = line.trim_start();
    let Some(after_pub) = rest.strip_prefix("pub") else {
        return (false, rest);
    };
    if !after_pub.is_empty()
        && !after_pub.chars().next().is_some_and(char::is_whitespace)
        && !after_pub.starts_with('(')
    {
        return (false, rest);
    }
    rest = after_pub.trim_start();
    if rest.starts_with('(') {
        let close = matching_delimiter(rest, '(', ')')
            .expect("visibility qualifier must close before a declaration");
        rest = rest[close + 1..].trim_start();
    }
    (true, rest)
}

fn matching_delimiter(source: &str, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, character) in source.char_indices() {
        if character == open {
            depth += 1;
        } else if character == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(offset);
            }
        }
    }
    None
}

fn has_local_semantic_state_declaration(code: &str) -> bool {
    has_local_semantic_authority_declaration(code)
}

fn is_local_semantic_authority_name(name: &str) -> bool {
    matches!(
        name,
        "resolve_workspace_semantic_presentation"
            | "resolve_workspace_semantic_presentation_at_path"
            | "resolved_presentation_input"
    ) || is_semantic_authority_fragment(&name.to_ascii_lowercase())
}

fn is_local_resolver_name(name: &str) -> bool {
    let normalized = name.to_ascii_lowercase();
    normalized.starts_with("resolve_")
        || (normalized.starts_with("resolve")
            && !normalized.starts_with("resolved")
            && normalized.contains("presentation"))
        || is_semantic_authority_fragment(&normalized)
}

fn is_semantic_authority_fragment(normalized_name: &str) -> bool {
    ["semanticresolver", "semanticregistry", "semanticengine"]
        .iter()
        .any(|fragment| normalized_name.contains(fragment))
        || normalized_name.contains("workspacesemanticresolution")
        || (normalized_name.starts_with("resolve")
            && ((normalized_name.contains("semantic") && normalized_name.contains("presentation"))
                || normalized_name.contains("presentationregistry")))
        || normalized_name == "presentationregistry"
        || [
            "presentationresolver",
            "presentationresolution",
            "presentationregistryresolver",
            "presentationregistryengine",
        ]
        .iter()
        .any(|fragment| normalized_name.contains(fragment))
}

fn crate_manifest(crate_name: &str) -> String {
    read_workspace_file(&format!("crates/{crate_name}/Cargo.toml"))
}

fn production_source(crate_name: &str) -> String {
    production_source_files(crate_name)
        .iter()
        .map(|relative_path| {
            fs::read_to_string(
                workspace_root()
                    .join("crates")
                    .join(crate_name)
                    .join(relative_path),
            )
            .expect("declared production source must be readable")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn production_source_files(crate_name: &str) -> &'static [&'static str] {
    PRODUCTION_SOURCE_FILES
        .iter()
        .find_map(|(declared_crate, files)| (*declared_crate == crate_name).then_some(*files))
        .unwrap_or_else(|| panic!("{crate_name} has no declared production source inventory"))
}

fn assert_production_source_inventory(crate_name: &str, expected: &[&str]) {
    let source_root = workspace_root().join("crates").join(crate_name).join("src");
    let actual = rust_sources_under(&source_root)
        .into_iter()
        .map(|path| {
            path.strip_prefix(workspace_root().join("crates").join(crate_name))
                .expect("production source must remain under its scoped crate")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect::<Vec<_>>();
    let unlisted = unlisted_production_sources(actual.iter().map(String::as_str), expected);
    let missing = expected
        .iter()
        .filter(|path| !actual.iter().any(|actual_path| actual_path == **path))
        .map(|path| (*path).to_owned())
        .collect::<Vec<_>>();
    assert!(
        unlisted.is_empty() && missing.is_empty(),
        "{crate_name} production Rust inventory changed; add every src/**/*.rs file to PRODUCTION_SOURCE_FILES (unlisted: {unlisted:?}; missing: {missing:?})"
    );
}

fn rust_sources_under(directory: &Path) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    for entry in fs::read_dir(directory).expect("scoped crate src directory must be readable") {
        let path = entry
            .expect("scoped source directory entry must be readable")
            .path();
        if path.is_dir() {
            sources.extend(rust_sources_under(&path));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            sources.push(path);
        }
    }
    sources.sort();
    sources
}

#[derive(Default)]
struct StudioSourceInventory {
    production: Vec<String>,
    tests: Vec<String>,
    ambient_declarations: Vec<String>,
}

fn assert_studio_source_inventory() {
    let source_root = workspace_root().join("studio/presentation-studio/src");
    let actual = typescript_sources_under(&source_root)
        .into_iter()
        .map(|path| {
            path.strip_prefix(&source_root)
                .expect("Studio source must remain under its scoped src directory")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect::<Vec<_>>();
    let inventory = classify_studio_source_inventory(actual.iter().map(String::as_str));
    assert_eq!(
        inventory.production,
        STUDIO_PRODUCTION_SOURCE_FILES
            .iter()
            .map(|source| (*source).to_owned())
            .collect::<Vec<_>>(),
        "Studio production TypeScript/TSX inventory changed; add every authored src/**/*.ts or src/**/*.tsx file to STUDIO_PRODUCTION_SOURCE_FILES"
    );
    assert_eq!(
        inventory.tests,
        STUDIO_TEST_SOURCE_FILES
            .iter()
            .map(|source| (*source).to_owned())
            .collect::<Vec<_>>(),
        "Studio test-source exclusions are explicit; list every excluded test source in STUDIO_TEST_SOURCE_FILES"
    );
    assert_eq!(
        inventory.ambient_declarations,
        STUDIO_AMBIENT_DECLARATION_SOURCE_FILES
            .iter()
            .map(|source| (*source).to_owned())
            .collect::<Vec<_>>(),
        "Studio ambient declaration exclusions are explicit; list every excluded declaration source in STUDIO_AMBIENT_DECLARATION_SOURCE_FILES"
    );
}

fn classify_studio_source_inventory<'a>(
    sources: impl IntoIterator<Item = &'a str>,
) -> StudioSourceInventory {
    let mut inventory = StudioSourceInventory::default();
    for source in sources {
        if STUDIO_TEST_SOURCE_FILES.contains(&source) {
            inventory.tests.push(source.to_owned());
        } else if STUDIO_AMBIENT_DECLARATION_SOURCE_FILES.contains(&source) {
            inventory.ambient_declarations.push(source.to_owned());
        } else {
            inventory.production.push(source.to_owned());
        }
    }
    inventory.production.sort();
    inventory.tests.sort();
    inventory.ambient_declarations.sort();
    inventory
}

fn typescript_sources_under(directory: &Path) -> Vec<PathBuf> {
    let mut sources = Vec::new();
    for entry in fs::read_dir(directory).expect("scoped Studio src directory must be readable") {
        let path = entry
            .expect("scoped Studio source directory entry must be readable")
            .path();
        if path.is_dir() {
            sources.extend(typescript_sources_under(&path));
        } else if path
            .extension()
            .is_some_and(|extension| extension == "ts" || extension == "tsx")
        {
            sources.push(path);
        }
    }
    sources.sort();
    sources
}

fn read_studio_source(relative_path: &str) -> String {
    read_workspace_file(&format!("studio/presentation-studio/src/{relative_path}"))
}

fn unlisted_production_sources<'a>(
    actual: impl IntoIterator<Item = &'a str>,
    expected: &[&str],
) -> Vec<String> {
    let mut unlisted = actual
        .into_iter()
        .filter(|path| !expected.contains(path))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    unlisted.sort();
    unlisted
}

fn production_code(crate_name: &str) -> String {
    strip_comments_and_strings(&production_source(crate_name))
}

fn assert_dependency(manifest: &str, dependency: &str, crate_name: &str) {
    assert!(
        dependency_declaration(manifest, dependency).is_some_and(|declared| {
            declared.path.as_deref() == Some(&format!("../{dependency}"))
        }),
        "{crate_name} must retain its reviewed {dependency} dependency at ../{dependency}"
    );
}

fn assert_no_dependency(manifest: &str, dependency: &str, crate_name: &str) {
    assert!(
        !declares_production_dependency(manifest, dependency),
        "{crate_name} must not depend on {dependency}; adapters do not own runtime resolution"
    );
}

#[derive(Debug)]
struct DependencyDeclaration {
    package: String,
    path: Option<String>,
}

#[derive(Default)]
struct NestedDependency {
    key: String,
    package: Option<String>,
    path: Option<String>,
    workspace: bool,
}

fn declares_production_dependency(manifest: &str, dependency: &str) -> bool {
    dependency_declaration(manifest, dependency).is_some()
}

fn dependency_declaration(manifest: &str, dependency: &str) -> Option<DependencyDeclaration> {
    production_dependency_declarations(manifest)
        .into_iter()
        .find(|declared| declared.package == dependency)
}

fn production_dependency_declarations(manifest: &str) -> Vec<DependencyDeclaration> {
    let mut direct_dependencies = false;
    let mut nested_dependency: Option<NestedDependency> = None;
    let mut dotted_dependencies = BTreeMap::new();
    let mut declarations = Vec::new();

    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            flush_nested_dependency(&mut nested_dependency, &mut declarations);
            flush_dotted_dependencies(&mut dotted_dependencies, &mut declarations);
            direct_dependencies = is_production_dependency_table(trimmed);
            nested_dependency =
                nested_production_dependency_table(trimmed).map(|key| NestedDependency {
                    key,
                    ..NestedDependency::default()
                });
            continue;
        }
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        if let Some(nested) = nested_dependency.as_mut() {
            match key.trim() {
                "package" => nested.package = toml_string(value),
                "path" => nested.path = toml_string(value),
                "workspace" => nested.workspace = value.trim() == "true",
                _ => {}
            }
        } else if direct_dependencies {
            let raw_key = unquote_toml_key(key.trim());
            if let Some((dependency_key, field)) = raw_key.rsplit_once('.')
                && matches!(field, "package" | "path" | "workspace")
            {
                let dependency_key = unquote_toml_key(dependency_key).to_owned();
                let dependency = dotted_dependencies
                    .entry(dependency_key.clone())
                    .or_insert_with(|| NestedDependency {
                        key: dependency_key,
                        ..NestedDependency::default()
                    });
                match field {
                    "package" => dependency.package = toml_string(value),
                    "path" => dependency.path = toml_string(value),
                    "workspace" => dependency.workspace = value.trim() == "true",
                    _ => unreachable!("matched dotted dependency field"),
                }
                continue;
            }
            let dotted_workspace = raw_key
                .strip_suffix(".workspace")
                .is_some_and(|_| value.trim() == "true");
            let key = raw_key.strip_suffix(".workspace").unwrap_or(raw_key);
            let workspace_inherited = dotted_workspace || inline_toml_bool(value, "workspace");
            let package = if workspace_inherited {
                // The workspace dependency declaration is deliberately out of
                // scope for this finite manifest scanner. Resolve its explicit
                // root entry when possible; an unknown inherited alias could
                // name uis-runtime, so reject it as such rather than letting
                // an adapter route around runtime authority.
                workspace_dependency_package(key).unwrap_or_else(|| "uis-runtime".to_owned())
            } else {
                inline_toml_string(value, "package").unwrap_or_else(|| key.to_owned())
            };
            declarations.push(DependencyDeclaration {
                package,
                path: inline_toml_string(value, "path"),
            });
        }
    }
    flush_nested_dependency(&mut nested_dependency, &mut declarations);
    flush_dotted_dependencies(&mut dotted_dependencies, &mut declarations);
    declarations
}

fn flush_nested_dependency(
    nested: &mut Option<NestedDependency>,
    declarations: &mut Vec<DependencyDeclaration>,
) {
    if let Some(nested) = nested.take() {
        declarations.push(DependencyDeclaration {
            // Resolve an explicit root workspace alias when it is available.
            // An unknown inherited alias could name runtime, so reject it as
            // runtime instead of silently authorizing an adapter dependency.
            package: if nested.workspace {
                workspace_dependency_package(&nested.key)
                    .unwrap_or_else(|| "uis-runtime".to_owned())
            } else {
                nested.package.unwrap_or(nested.key)
            },
            path: nested.path,
        });
    }
}

fn flush_dotted_dependencies(
    dotted: &mut BTreeMap<String, NestedDependency>,
    declarations: &mut Vec<DependencyDeclaration>,
) {
    for (_, dependency) in std::mem::take(dotted) {
        flush_nested_dependency(&mut Some(dependency), declarations);
    }
}

fn is_production_dependency_table(table: &str) -> bool {
    table == "[dependencies]"
        || (table.starts_with("[target.") && table.ends_with(".dependencies]"))
}

fn nested_production_dependency_table(table: &str) -> Option<String> {
    let table = table.strip_prefix('[')?.strip_suffix(']')?;
    let suffix = if let Some(key) = table.strip_prefix("dependencies.") {
        key
    } else {
        table.rsplit_once(".dependencies.")?.1
    };
    (!suffix.is_empty()).then(|| unquote_toml_key(suffix).to_owned())
}

fn unquote_toml_key(key: &str) -> &str {
    let key = key.trim();
    for quote in ['"', '\''] {
        if let Some(unquoted) = key
            .strip_prefix(quote)
            .and_then(|unquoted| unquoted.strip_suffix(quote))
        {
            return unquoted;
        }
    }
    key
}

fn inline_toml_string(value: &str, field: &str) -> Option<String> {
    let value = value
        .trim()
        .strip_prefix('{')?
        .strip_suffix('}')?
        .split(',')
        .find_map(|entry| {
            let (name, value) = entry.trim().split_once('=')?;
            (name.trim() == field).then_some(value.trim())
        })?;
    toml_string(value)
}

fn inline_toml_bool(value: &str, field: &str) -> bool {
    value
        .trim()
        .strip_prefix('{')
        .and_then(|value| value.strip_suffix('}'))
        .is_some_and(|value| {
            value.split(',').any(|entry| {
                entry
                    .trim()
                    .split_once('=')
                    .is_some_and(|(name, value)| name.trim() == field && value.trim() == "true")
            })
        })
}

fn workspace_dependency_package(key: &str) -> Option<String> {
    workspace_dependency_package_from_manifest(&read_workspace_file("Cargo.toml"), key)
}

fn workspace_dependency_package_from_manifest(manifest: &str, key: &str) -> Option<String> {
    let mut in_workspace_dependencies = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_workspace_dependencies = line == "[workspace.dependencies]";
            continue;
        }
        if !in_workspace_dependencies || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((declared_key, value)) = line.split_once('=') else {
            continue;
        };
        if unquote_toml_key(declared_key.trim()) != key {
            continue;
        }
        return Some(inline_toml_string(value, "package").unwrap_or_else(|| key.to_owned()));
    }
    None
}

fn toml_string(value: &str) -> Option<String> {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some(value) = value.strip_prefix(quote) {
            return Some(value.split_once(quote)?.0.to_owned());
        }
    }
    None
}

fn workspace_crate_names() -> Vec<String> {
    let root_manifest = read_workspace_file("Cargo.toml");
    workspace_member_paths(&root_manifest)
        .unwrap_or_else(|error| panic!("workspace members must use strict receipt syntax: {error}"))
        .into_iter()
        .map(|member| {
            let manifest_path = workspace_root().join(&member).join("Cargo.toml");
            let manifest = fs::read_to_string(&manifest_path).unwrap_or_else(|error| {
                panic!(
                    "workspace member {member:?} must have a readable Cargo.toml at {}: {error}",
                    manifest_path.display()
                )
            });
            package_name_from_manifest(&manifest).unwrap_or_else(|error| {
                panic!(
                    "workspace member {member:?} must have a strict [package] name declaration: {error}"
                )
            })
        })
        .collect()
}

fn workspace_member_paths(manifest: &str) -> Result<Vec<String>, String> {
    let mut in_workspace = false;
    let mut members: Option<String> = None;
    let mut collecting_members = false;

    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if collecting_members {
                return Err("workspace members array must close before another table".to_owned());
            }
            in_workspace = line == "[workspace]";
            continue;
        }
        if !in_workspace || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if collecting_members {
            let value = members
                .as_mut()
                .expect("collecting members requires a value");
            value.push('\n');
            value.push_str(line);
            collecting_members = !line.contains(']');
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            if line.starts_with("members") {
                return Err("workspace members declaration lacks =".to_owned());
            }
            continue;
        };
        if key.trim() != "members" {
            continue;
        }
        if members.is_some() {
            return Err("workspace members must be declared once".to_owned());
        }
        let value = value.trim();
        if !value.starts_with('[') {
            return Err("workspace members must be an explicit string array".to_owned());
        }
        collecting_members = !value.contains(']');
        members = Some(value.to_owned());
    }

    if collecting_members {
        return Err("workspace members array must close".to_owned());
    }
    let members = members.ok_or_else(|| "missing [workspace].members".to_owned())?;
    let members = members
        .strip_prefix('[')
        .expect("validated workspace members must start with [");
    let (members, trailing) = members
        .split_once(']')
        .ok_or_else(|| "workspace members array must close".to_owned())?;
    if !trailing.trim().is_empty() {
        return Err("workspace members declaration must not contain trailing syntax".to_owned());
    }

    let mut paths = Vec::new();
    for entry in members.split(',').filter(|entry| !entry.trim().is_empty()) {
        let entry = entry.trim();
        let path = entry
            .strip_prefix('"')
            .and_then(|entry| entry.strip_suffix('"'))
            .ok_or_else(|| format!("unsupported workspace member syntax: {entry}"))?;
        if path.is_empty() || path.contains(['*', '?', '{', '"']) {
            return Err(format!("unsupported workspace member path: {path}"));
        }
        paths.push(path.to_owned());
    }
    (!paths.is_empty())
        .then_some(paths)
        .ok_or_else(|| "workspace members array must not be empty".to_owned())
}

fn package_name_from_manifest(manifest: &str) -> Result<String, String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_package = line == "[package]";
            continue;
        }
        if !in_package || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err("unsupported [package] declaration".to_owned());
        };
        if key.trim() != "name" {
            continue;
        }
        return value
            .trim()
            .strip_prefix('"')
            .and_then(|value| value.strip_suffix('"'))
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| "package name must be one non-empty quoted string".to_owned());
    }
    Err("missing [package].name".to_owned())
}

fn read_workspace_file(relative_path: &str) -> String {
    fs::read_to_string(workspace_root().join(relative_path))
        .expect("surface authority policy input must be readable")
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("uis-core manifest must be nested under the workspace root")
        .to_owned()
}

fn strip_comments_and_strings(source: &str) -> String {
    // This deliberately is not a general Rust or TypeScript parser. It is a
    // bounded lexer for this finite receipt's comments and literal forms. It
    // blanks template text and regular-expression bodies but recursively scans
    // `${...}` code with brace nesting. Slash disambiguation uses the bounded
    // expression contexts below; unsupported or unterminated literal forms
    // panic instead of silently hiding the rest of a source file. Newlines are
    // retained so a failure can still be located in the authored source.
    let mut lexer = SourceLexer {
        chars: source.chars().peekable(),
        result: String::with_capacity(source.len()),
    };
    lexer.scan_code(false);
    lexer.result
}

struct SourceLexer<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    result: String,
}

impl SourceLexer<'_> {
    fn scan_code(&mut self, stop_at_template_close: bool) {
        let mut brace_depth = 0usize;
        let mut can_start_expression = true;
        while let Some(character) = self.chars.next() {
            if let Some((consumed, hashes)) = raw_string_opener(character, &self.chars) {
                self.blank(character);
                for _ in 0..consumed {
                    let next = self.chars.next().expect("raw string opener must continue");
                    self.blank(next);
                }
                self.scan_raw_string(hashes);
                can_start_expression = false;
                continue;
            }
            match character {
                '/' if self.chars.peek() == Some(&'/') => {
                    self.blank(character);
                    let next = self
                        .chars
                        .next()
                        .expect("line comment marker must continue");
                    self.blank(next);
                    self.scan_line_comment();
                }
                '/' if self.chars.peek() == Some(&'*') => {
                    self.blank(character);
                    let next = self
                        .chars
                        .next()
                        .expect("block comment marker must continue");
                    self.blank(next);
                    self.scan_block_comment(1);
                }
                // The closing slash in a TSX tag follows `<`, where normal
                // expression-context disambiguation would otherwise treat it
                // as a regular-expression opener. This finite lexer does not
                // parse TSX; it only preserves the slash so the surrounding
                // source remains available to the authority declarations.
                '/' if self.result.ends_with('<') => {
                    self.result.push(character);
                    can_start_expression = true;
                }
                '/' if can_start_expression => {
                    self.blank(character);
                    self.scan_regex();
                    can_start_expression = false;
                }
                '/' => {
                    self.result.push(character);
                    can_start_expression = true;
                }
                '"' => {
                    self.blank(character);
                    self.scan_quoted('"');
                    can_start_expression = false;
                }
                '\'' if is_single_quoted_literal(&self.result, &self.chars) => {
                    self.blank(character);
                    self.scan_quoted('\'');
                    can_start_expression = false;
                }
                '`' => {
                    self.blank(character);
                    self.scan_template();
                    can_start_expression = false;
                }
                '{' if stop_at_template_close => {
                    brace_depth += 1;
                    self.result.push(character);
                    can_start_expression = true;
                }
                '}' if stop_at_template_close && brace_depth == 0 => {
                    self.result.push(character);
                    return;
                }
                '}' if stop_at_template_close => {
                    brace_depth -= 1;
                    self.result.push(character);
                    can_start_expression = false;
                }
                character if character.is_ascii_alphabetic() || character == '_' => {
                    can_start_expression = self.scan_identifier(character);
                }
                character if character.is_ascii_digit() => {
                    self.scan_number(character);
                    can_start_expression = false;
                }
                '+' | '-' if self.chars.peek() == Some(&character) => {
                    self.scan_paired_operator(character);
                    // Prefix ++/-- still expects an expression; postfix ++/-- does not.
                }
                ')' | ']' | '}' | '.' => {
                    self.result.push(character);
                    can_start_expression = false;
                }
                '(' | '[' | '{' | ',' | ';' | ':' | '?' | '=' | '!' | '&' | '|' | '+' | '-'
                | '*' | '%' | '^' | '~' | '<' | '>' => {
                    self.result.push(character);
                    can_start_expression = true;
                }
                _ => self.result.push(character),
            }
        }
        assert!(
            !stop_at_template_close,
            "unterminated template interpolation"
        );
    }

    fn scan_identifier(&mut self, first: char) -> bool {
        let start = self.result.len();
        self.result.push(first);
        while self
            .chars
            .peek()
            .is_some_and(|next| next.is_ascii_alphanumeric() || *next == '_')
        {
            self.result
                .push(self.chars.next().expect("identifier must continue"));
        }
        matches!(
            &self.result[start..],
            "await"
                | "case"
                | "delete"
                | "do"
                | "else"
                | "in"
                | "instanceof"
                | "new"
                | "of"
                | "return"
                | "throw"
                | "typeof"
                | "void"
                | "yield"
        )
    }

    fn scan_number(&mut self, first: char) {
        self.result.push(first);
        while self
            .chars
            .peek()
            .is_some_and(|next| next.is_ascii_alphanumeric() || *next == '_')
        {
            self.result
                .push(self.chars.next().expect("number must continue"));
        }
    }

    fn scan_paired_operator(&mut self, first: char) {
        self.result.push(first);
        self.result
            .push(self.chars.next().expect("paired operator must continue"));
    }

    fn scan_line_comment(&mut self) {
        while let Some(character) = self.chars.next() {
            self.blank(character);
            if character == '\n' {
                return;
            }
        }
    }

    fn scan_block_comment(&mut self, mut depth: usize) {
        while let Some(character) = self.chars.next() {
            if character == '/' && self.chars.peek() == Some(&'*') {
                self.blank(character);
                let next = self
                    .chars
                    .next()
                    .expect("block comment marker must continue");
                self.blank(next);
                depth += 1;
            } else if character == '*' && self.chars.peek() == Some(&'/') {
                self.blank(character);
                let next = self
                    .chars
                    .next()
                    .expect("block comment marker must continue");
                self.blank(next);
                depth -= 1;
                if depth == 0 {
                    return;
                }
            } else {
                self.blank(character);
            }
        }
        panic!("unterminated block comment");
    }

    fn scan_quoted(&mut self, delimiter: char) {
        let mut escaped = false;
        while let Some(character) = self.chars.next() {
            self.blank(character);
            if character == delimiter && !escaped {
                return;
            }
            escaped = character == '\\' && !escaped;
        }
        panic!("unterminated quoted literal");
    }

    fn scan_raw_string(&mut self, hashes: usize) {
        while let Some(character) = self.chars.next() {
            self.blank(character);
            if character == '"' && raw_string_closer(&self.chars, hashes) {
                for _ in 0..hashes {
                    let next = self.chars.next().expect("raw string closer must continue");
                    self.blank(next);
                }
                return;
            }
        }
        panic!("unterminated raw string literal");
    }

    fn scan_regex(&mut self) {
        let mut escaped = false;
        let mut in_character_class = false;
        while let Some(character) = self.chars.next() {
            assert!(character != '\n', "unterminated regular expression literal");
            self.blank(character);
            if escaped {
                escaped = false;
                continue;
            }
            match character {
                '\\' => escaped = true,
                '[' => in_character_class = true,
                ']' => in_character_class = false,
                '/' if !in_character_class => {
                    while self.chars.peek().is_some_and(char::is_ascii_alphabetic) {
                        let flag = self.chars.next().expect("regex flag must continue");
                        self.blank(flag);
                    }
                    return;
                }
                _ => {}
            }
        }
        panic!("unterminated regular expression literal");
    }

    fn scan_template(&mut self) {
        while let Some(character) = self.chars.next() {
            match character {
                '\\' => {
                    self.blank(character);
                    if let Some(escaped) = self.chars.next() {
                        self.blank(escaped);
                    }
                }
                '`' => {
                    self.blank(character);
                    return;
                }
                '$' if self.chars.peek() == Some(&'{') => {
                    self.blank(character);
                    self.result
                        .push(self.chars.next().expect("template interpolation must open"));
                    self.scan_code(true);
                }
                _ => self.blank(character),
            }
        }
        panic!("unterminated template literal");
    }

    fn blank(&mut self, character: char) {
        self.result.push(if character == '\n' { '\n' } else { ' ' });
    }
}

fn raw_string_opener(
    first: char,
    chars: &std::iter::Peekable<std::str::Chars<'_>>,
) -> Option<(usize, usize)> {
    let mut candidate = chars.clone();
    let has_byte_prefix = first == 'b' && candidate.next() == Some('r');
    if first != 'r' && !has_byte_prefix {
        return None;
    }
    let mut hashes = 0;
    while candidate.next_if_eq(&'#').is_some() {
        hashes += 1;
    }
    (candidate.next() == Some('"')).then_some((hashes + 1 + usize::from(has_byte_prefix), hashes))
}

fn raw_string_closer(chars: &std::iter::Peekable<std::str::Chars<'_>>, hashes: usize) -> bool {
    let mut candidate = chars.clone();
    (0..hashes).all(|_| candidate.next() == Some('#'))
}

fn is_single_quoted_literal(
    prior_code: &str,
    chars: &std::iter::Peekable<std::str::Chars<'_>>,
) -> bool {
    let mut candidate = chars.clone();
    let Some(first) = candidate.next() else {
        return false;
    };
    // Rust lifetimes start with an identifier but do not have a closing quote.
    // Recognize the unambiguous generic/reference contexts before looking for a
    // JavaScript/TypeScript single-quoted string farther ahead.
    if (first.is_ascii_alphabetic() || first == '_')
        && matches!(
            prior_code
                .chars()
                .rev()
                .find(|character| !character.is_whitespace()),
            Some('&' | '<')
        )
    {
        return false;
    }

    // A lifetime can appear in bounds and where clauses as `'a: 'b` or
    // `'a + 'b`. Do not search arbitrarily far ahead for a later JavaScript
    // quote: first consume the identifier and recognize Rust's immediate
    // lifetime separators.
    if first.is_ascii_alphabetic() || first == '_' {
        while candidate
            .peek()
            .is_some_and(|character| character.is_ascii_alphanumeric() || *character == '_')
        {
            candidate.next();
        }
        if candidate.peek().is_none()
            || candidate.peek().is_some_and(|character| {
                matches!(
                    *character,
                    ':' | '+' | ',' | '>' | ')' | ']' | '=' | ';' | '{'
                )
            })
        {
            return false;
        }
    }

    let mut escaped = false;
    for character in std::iter::once(first).chain(candidate) {
        if character == '\n' && !escaped {
            return false;
        }
        if character == '\'' && !escaped {
            return true;
        }
        escaped = character == '\\' && !escaped;
    }
    false
}
