//! Static boundary checks for the `jacques-core` deterministic kernel.
//!
//! This test intentionally checks only production sources and direct runtime
//! dependencies. Integration tests may read fixtures, but the library itself
//! must remain a pure transformation layer. Adding a new runtime dependency
//! or capability below is an explicit design review event, not an incidental
//! implementation detail.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

const APPROVED_RUNTIME_DEPENDENCIES: &[&str] = &[
    "jsonschema",
    "semver",
    "serde",
    "serde_json",
    "sha2",
    "jacques-types",
    "jacques-yaml-safety",
    "yaml_serde",
];

const APPROVED_CORE_DEPENDENCY_DECLARATIONS: &[(&str, &str)] = &[
    ("jsonschema.workspace", "true"),
    ("semver.workspace", "true"),
    ("serde.workspace", "true"),
    ("serde_json.workspace", "true"),
    ("sha2.workspace", "true"),
    ("jacques-types", "{ path = \"../jacques-types\" }"),
    (
        "jacques-yaml-safety",
        "{ path = \"../jacques-yaml-safety\" }",
    ),
    ("yaml_serde.workspace", "true"),
];

const APPROVED_LOCAL_KERNEL_DEPENDENCY_DECLARATIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "crates/jacques-types/Cargo.toml",
        &[
            ("semver.workspace", "true"),
            ("serde.workspace", "true"),
            ("serde_json.workspace", "true"),
        ],
    ),
    (
        "crates/jacques-yaml-safety/Cargo.toml",
        &[("libyaml-rs", "\"0.3.0\"")],
    ),
];

// Every dependency that reaches the core must use these central workspace
// configurations. This keeps an unrelated crate from enabling jsonschema's
// file, HTTP, async, or TLS feature set by declaring its own configuration.
const APPROVED_WORKSPACE_DEPENDENCY_DECLARATIONS: &[(&str, &str)] = &[
    (
        "jsonschema",
        "{ version = \"0.48.5\", default-features = false }",
    ),
    ("semver", "{ version = \"1.0.27\", features = [\"serde\"] }"),
    (
        "serde",
        "{ version = \"1.0.229\", features = [\"derive\"] }",
    ),
    ("serde_json", "\"1.0.151\""),
    ("sha2", "\"0.10.9\""),
    ("yaml_serde", "\"0.10.7\""),
];

// The normal (not dev/test) closure of jacques-core's reviewed direct
// dependencies. Updating this fingerprint means a reviewer must inspect the
// changed Cargo.lock closure and its capability implications before accepting
// it. It is intentionally not a claim that all third-party code is pure.
const REVIEWED_RUNTIME_CLOSURE_SHA256: &str =
    "903bdcab9a382b69105b56dae7cc75291129861ff4d59ab91ab77d8e57639c48";

// These are qualified paths or crate roots rather than ordinary words. The
// list is deliberately small and maintained with the approved dependency
// allowlist above: it catches direct capabilities that an approved dependency
// cannot express in `jacques-core` source code.
const FORBIDDEN_PRODUCTION_REFERENCES: &[&str] = &[
    "std::env",
    "std::fs",
    "std::io",
    "std::net",
    "std::os",
    "std::process",
    "std::thread",
    "std::time",
    "env!",
    "option_env!",
    "async_std::",
    "chrono::",
    "crossterm::",
    "curl::",
    "dialoguer::",
    "dioxus::",
    "egui::",
    "genai::",
    "getrandom::",
    "hyper::",
    "iced::",
    "inquire::",
    "isahc::",
    "jiff::",
    "mio::",
    "native_tls::",
    "nix::",
    "openai::",
    "rand::",
    "ratatui::",
    "reqwest::",
    "rig::",
    "rustix::",
    "rustls::",
    "slint::",
    "smol::",
    "socket2::",
    "tauri::",
    "time::",
    "tokio::",
    "ureq::",
    "uuid::",
    "winit::",
];

#[test]
fn production_dependencies_are_an_explicit_pure_allowlist() {
    let manifest = read_workspace_file("crates/jacques-core/Cargo.toml");
    let actual = direct_runtime_dependencies(&manifest);
    let expected = APPROVED_RUNTIME_DEPENDENCIES
        .iter()
        .map(|dependency| (*dependency).to_owned())
        .collect();

    assert_eq!(
        actual, expected,
        "jacques-core runtime dependencies changed. Update this intentional pure-kernel allowlist only after reviewing the dependency's capability boundary."
    );

    assert_eq!(
        dependency_declarations(&manifest),
        expected_declarations(APPROVED_CORE_DEPENDENCY_DECLARATIONS),
        "jacques-core dependency configuration changed. New features, sources, or dependency options require an explicit core-isolation review."
    );
}

#[test]
fn local_kernel_dependencies_and_shared_configurations_are_pinned() {
    for (manifest_path, expected) in APPROVED_LOCAL_KERNEL_DEPENDENCY_DECLARATIONS {
        let manifest = read_workspace_file(manifest_path);
        assert_eq!(
            dependency_declarations(&manifest),
            expected_declarations(expected),
            "{manifest_path} is a local dependency that executes within the jacques-core boundary; its dependency configuration changed."
        );
    }

    let workspace_manifest = read_workspace_file("Cargo.toml");
    let workspace_dependencies =
        section_declarations(&workspace_manifest, "[workspace.dependencies]");
    for (dependency, expected) in APPROVED_WORKSPACE_DEPENDENCY_DECLARATIONS {
        assert_eq!(
            workspace_dependencies.get(*dependency),
            Some(&(*expected).to_owned()),
            "workspace configuration for {dependency} changed; review its effect-capability surface before updating the core-isolation policy."
        );
    }

    for manifest_path in workspace_crate_manifests() {
        let manifest =
            fs::read_to_string(&manifest_path).expect("workspace crate manifest must be readable");
        let declarations = dependency_declarations(&manifest);
        if let Some(configuration) = declarations.get("jsonschema.workspace") {
            assert_eq!(
                configuration,
                "true",
                "{} must use the central jsonschema configuration",
                display_workspace_path(&manifest_path)
            );
        }
        assert!(
            !declarations.contains_key("jsonschema"),
            "{} must not bypass the central jsonschema configuration",
            display_workspace_path(&manifest_path)
        );
    }
}

#[test]
fn locked_runtime_transitive_closure_requires_review() {
    let lockfile = read_workspace_file("Cargo.lock");
    let closure = locked_runtime_closure(&lockfile);
    let canonical_closure = closure.join("\n");
    let actual = hex_digest(canonical_closure.as_bytes());

    assert_eq!(
        actual, REVIEWED_RUNTIME_CLOSURE_SHA256,
        "jacques-core's normal transitive dependency closure changed. Review the locked closure before replacing the expected fingerprint.\n\n{canonical_closure}"
    );
}

#[test]
fn production_sources_do_not_reference_effect_capabilities() {
    let mut violations = Vec::new();

    for source_root in [
        workspace_root().join("crates/jacques-core/src"),
        workspace_root().join("crates/jacques-types/src"),
        workspace_root().join("crates/jacques-yaml-safety/src"),
    ] {
        for source in rust_sources(&source_root) {
            let contents = fs::read_to_string(&source).expect("core source must be readable");
            let executable_text = strip_comments_and_strings(&contents);
            for forbidden in FORBIDDEN_PRODUCTION_REFERENCES {
                if executable_text.contains(forbidden) {
                    violations.push(format!("{}: {forbidden}", display_workspace_path(&source)));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "jacques-core must not gain filesystem, process, network, environment, clock/time, randomness, agent, or UI capabilities:\n{}",
        violations.join("\n")
    );
}

#[test]
fn source_scanner_does_not_mask_effect_references_after_lifetimes() {
    let executable = strip_comments_and_strings("fn scan<'source>() { std::fs::read(\"x\"); }");

    assert!(executable.contains("std::fs"));
}

#[test]
fn source_scanner_ignores_effect_words_in_comments_and_strings() {
    let executable = strip_comments_and_strings("// std::fs\\nlet message = \"std::fs\";");

    assert!(!executable.contains("std::fs"));
}

fn direct_runtime_dependencies(manifest: &str) -> BTreeSet<String> {
    dependency_declarations(manifest)
        .keys()
        .map(|name| {
            name.split_once('.')
                .map_or_else(|| name.as_str(), |(dependency, _)| dependency)
                .to_owned()
        })
        .collect()
}

fn dependency_declarations(manifest: &str) -> BTreeMap<String, String> {
    section_declarations(manifest, "[dependencies]")
}

fn section_declarations(manifest: &str, target_section: &str) -> BTreeMap<String, String> {
    let mut in_section = false;
    let mut declarations = BTreeMap::new();

    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_section = trimmed == target_section;
            continue;
        }
        if !in_section || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((name, configuration)) = trimmed.split_once('=') {
            declarations.insert(name.trim().to_owned(), configuration.trim().to_owned());
        }
    }

    declarations
}

fn expected_declarations(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(name, configuration)| ((*name).to_owned(), (*configuration).to_owned()))
        .collect()
}

fn workspace_crate_manifests() -> Vec<PathBuf> {
    let crate_root = workspace_root().join("crates");
    let mut manifests = Vec::new();

    for entry in fs::read_dir(crate_root).expect("workspace crates directory must be readable") {
        let entry = entry.expect("workspace crate directory entry must be readable");
        let manifest = entry.path().join("Cargo.toml");
        if manifest.is_file() {
            manifests.push(manifest);
        }
    }

    manifests.sort();
    manifests
}

fn rust_sources(root: &Path) -> Vec<PathBuf> {
    let mut pending = vec![root.to_owned()];
    let mut sources = Vec::new();

    while let Some(path) = pending.pop() {
        for entry in fs::read_dir(&path).expect("core source directory must be readable") {
            let entry = entry.expect("core source directory entry must be readable");
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                sources.push(path);
            }
        }
    }

    sources.sort();
    sources
}

fn strip_comments_and_strings(source: &str) -> String {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Code,
        LineComment,
        BlockComment(usize),
        String { escaped: bool },
        Character { escaped: bool },
    }

    let mut result = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut state = State::Code;

    while let Some(character) = chars.next() {
        match state {
            State::Code if character == '/' && chars.peek() == Some(&'/') => {
                chars.next();
                state = State::LineComment;
                result.push(' ');
            }
            State::Code if character == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                state = State::BlockComment(1);
                result.push(' ');
            }
            State::Code if character == '"' => {
                state = State::String { escaped: false };
                result.push(' ');
            }
            State::Code if character == '\'' && is_character_literal(&chars) => {
                state = State::Character { escaped: false };
                result.push(' ');
            }
            State::Code => result.push(character),
            State::LineComment if character == '\n' => {
                state = State::Code;
                result.push('\n');
            }
            State::LineComment => result.push(' '),
            State::BlockComment(depth) if character == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                state = State::BlockComment(depth + 1);
                result.push(' ');
            }
            State::BlockComment(1) if character == '*' && chars.peek() == Some(&'/') => {
                chars.next();
                state = State::Code;
                result.push(' ');
            }
            State::BlockComment(depth) if character == '*' && chars.peek() == Some(&'/') => {
                chars.next();
                state = State::BlockComment(depth - 1);
                result.push(' ');
            }
            State::BlockComment(_) => result.push(if character == '\n' { '\n' } else { ' ' }),
            State::String { escaped } if character == '"' && !escaped => {
                state = State::Code;
                result.push(' ');
            }
            State::String { escaped } => {
                state = State::String {
                    escaped: character == '\\' && !escaped,
                };
                result.push(if character == '\n' { '\n' } else { ' ' });
            }
            State::Character { escaped } if character == '\'' && !escaped => {
                state = State::Code;
                result.push(' ');
            }
            State::Character { escaped } => {
                state = State::Character {
                    escaped: character == '\\' && !escaped,
                };
                result.push(if character == '\n' { '\n' } else { ' ' });
            }
        }
    }

    result
}

fn is_character_literal(chars: &std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    let mut candidate = chars.clone();
    let mut escaped = false;

    for _ in 0..12 {
        let Some(character) = candidate.next() else {
            return false;
        };
        if character == '\n' {
            return false;
        }
        if character == '\'' && !escaped {
            return true;
        }
        escaped = character == '\\' && !escaped;
    }

    false
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("jacques-core manifest must be nested under the workspace root")
        .to_owned()
}

fn read_workspace_file(relative_path: &str) -> String {
    fs::read_to_string(workspace_root().join(relative_path))
        .expect("workspace isolation policy input must be readable")
}

fn display_workspace_path(path: &Path) -> String {
    path.strip_prefix(workspace_root())
        .expect("core source must be within workspace")
        .display()
        .to_string()
}

#[derive(Debug)]
struct LockedPackage {
    name: String,
    version: String,
    source: Option<String>,
    checksum: Option<String>,
    dependencies: Vec<String>,
}

fn locked_runtime_closure(lockfile: &str) -> Vec<String> {
    let packages = lockfile_packages(lockfile);
    let roots = direct_runtime_dependencies(&read_workspace_file("crates/jacques-core/Cargo.toml"));
    let mut pending = roots.into_iter().collect::<Vec<_>>();
    let mut visited = BTreeSet::new();
    let mut records = Vec::new();

    while let Some(dependency) = pending.pop() {
        let package = resolve_locked_package(&packages, &dependency);
        let identity = format!("{}@{}", package.name, package.version);
        if !visited.insert(identity) {
            continue;
        }

        pending.extend(package.dependencies.iter().cloned());
        records.push(canonical_locked_package(package));
    }

    records.sort();
    records
}

fn lockfile_packages(lockfile: &str) -> Vec<LockedPackage> {
    lockfile
        .split("\n[[package]]\n")
        .skip(1)
        .map(|block| LockedPackage {
            name: required_lockfile_string(block, "name"),
            version: required_lockfile_string(block, "version"),
            source: optional_lockfile_string(block, "source"),
            checksum: optional_lockfile_string(block, "checksum"),
            dependencies: lockfile_dependencies(block),
        })
        .collect()
}

fn required_lockfile_string(block: &str, field: &str) -> String {
    optional_lockfile_string(block, field)
        .unwrap_or_else(|| panic!("lockfile package missing {field}"))
}

fn optional_lockfile_string(block: &str, field: &str) -> Option<String> {
    let prefix = format!("{field} = \"");
    block.lines().find_map(|line| {
        line.strip_prefix(&prefix)
            .and_then(|value| value.strip_suffix('"'))
            .map(ToOwned::to_owned)
    })
}

fn lockfile_dependencies(block: &str) -> Vec<String> {
    let Some((_, dependency_block)) = block.split_once("dependencies = [\n") else {
        return Vec::new();
    };
    let dependency_block = dependency_block
        .split_once("]\n")
        .map_or(dependency_block, |(dependencies, _)| dependencies);

    dependency_block
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix('"'))
        .filter_map(|line| line.strip_suffix("\","))
        .map(ToOwned::to_owned)
        .collect()
}

fn resolve_locked_package<'a>(
    packages: &'a [LockedPackage],
    dependency: &str,
) -> &'a LockedPackage {
    let (name, version) = locked_dependency_identity(dependency);
    let matches = packages
        .iter()
        .filter(|package| {
            package.name == name && version.is_none_or(|version| package.version == version)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        matches.len(),
        1,
        "locked dependency {dependency} must resolve to exactly one package version for the core isolation audit"
    );
    matches[0]
}

fn locked_dependency_identity(dependency: &str) -> (&str, Option<&str>) {
    let mut words = dependency.split(' ');
    let name = words.next().expect("locked dependency must have a name");
    let version = words.next().filter(|word| {
        word.chars()
            .next()
            .is_some_and(|character| character.is_ascii_digit())
    });
    (name, version)
}

fn canonical_locked_package(package: &LockedPackage) -> String {
    let mut dependencies = package.dependencies.clone();
    dependencies.sort();
    format!(
        "name={}\\nversion={}\\nsource={}\\nchecksum={}\\ndependencies={}",
        package.name,
        package.version,
        package.source.as_deref().unwrap_or("workspace"),
        package.checksum.as_deref().unwrap_or("workspace"),
        dependencies.join(",")
    )
}

fn hex_digest(input: &[u8]) -> String {
    let digest = Sha256::digest(input);
    format!("{digest:x}")
}
