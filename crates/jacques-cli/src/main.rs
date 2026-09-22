//! The initial thin command-line host for deterministic JACQUES core operations.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::{ErrorKind, Read};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use jacques_adapter_native::{
    ADAPTER_VERSION as NATIVE_ADAPTER_VERSION, NativeFramework,
    project_resolved_presentation as project_native_resolved_presentation,
};
use jacques_adapter_react::{
    ADAPTER_ID as REACT_ADAPTER_ID, ADAPTER_VERSION as REACT_ADAPTER_VERSION,
    ArtifactPurpose as ReactArtifactPurpose, WorkspaceSnapshot as ReactWorkspaceSnapshot,
    detect as detect_react, index_components as index_react_components, plan as plan_react,
    plan_next_presentation_bindings, plan_vite_dev_bridge as plan_react_vite_dev_bridge,
    plan_vite_presentation_bindings,
    project_resolved_presentation_bindings as project_react_resolved_presentation_bindings,
    validate_static_structure as validate_react_static,
};
use jacques_adapter_react_native::{
    ADAPTER_VERSION as REACT_NATIVE_ADAPTER_VERSION,
    project_resolved_presentation as project_react_native_resolved_presentation,
};
use jacques_adapter_tauri::{
    ADAPTER_VERSION as TAURI_ADAPTER_VERSION, ArtifactPurpose as TauriArtifactPurpose,
    WorkspaceSnapshot as TauriWorkspaceSnapshot, plan as plan_tauri,
};
use jacques_adapter_web::{
    ADAPTER_VERSION as WEB_ADAPTER_VERSION, ArtifactPurpose as WebArtifactPurpose,
    Framework as WebFramework, WorkspaceSnapshot as WebWorkspaceSnapshot, detect as detect_web,
    index_components as index_web_components, plan as plan_web,
    plan_vite_dev_bridge as plan_web_vite_dev_bridge,
    plan_vite_presentation_bindings as plan_web_vite_presentation_bindings,
    project_resolved_presentation_bindings as project_web_resolved_presentation_bindings,
    validate_static_structure as validate_web_static,
};
use jacques_core::{
    BaselineComparison, BrandSnapshotSnapshot, CheckId, CheckPlan, CheckPlanRequest, CheckTier,
    DeclaredReactSurface, DesignContractExport, DesignContractValidation, DesignDocumentSnapshot,
    DesignReplaceRequest, DtcgProjection, FastCheck, MigrationDocumentKind, MigrationRequest,
    RegistrySnapshot, RuntimeFixture, StrictSimpleDetectedFinding, StrictSimpleSnapshot,
    StructuralMigrationInputV1_1, UiCheck, ValidationProfile,
    build_strict_simple_baseline_proposal, compare_strict_simple_baseline, content_digest,
    detect_strict_simple_runtime_css_in_js, export_extended_jacques, export_strict_stitch,
    generate_local_lockfile_with_brand, has_workspace_graph_declarations, inspect_design_markdown,
    inspect_requirements, parse_canonical_strict_simple_baseline_json, plan_checks,
    plan_component_promotion_yaml, plan_presentation_registry_value_change,
    plan_review_bound_change, project_dtcg_2025_10, project_sarif_2_1_0,
    reconcile_normativity_candidates, reconcile_requirements, resolve_presentation_mode,
    resolve_workspace_graph, serialize_strict_simple_baseline_json,
    validate_baseline_binding_for_manifest, validate_brand_snapshot_yaml,
    validate_component_contract_yaml, validate_component_registry_yaml, validate_design_contract,
    validate_design_markdown, validate_local_lockfile_json_with_brand, validate_manifest_yaml,
    validate_normativity_classifications, validate_phase_4a_receipt_json,
    validate_presentation_registry_yaml, validate_requirements, validate_review_bundle_yaml,
    validate_ui_change_packet_yaml,
};
use jacques_daemon::{Daemon, DaemonConfig};
use jacques_runtime::{
    GENERATED_VITE_DEV_BRIDGE_FILE, GeneratedPresentationBindingsApplyOutcome,
    GeneratedPresentationBindingsInput, GeneratedPresentationBindingsPlan,
    GeneratedPresentationBindingsRequest, LOCKFILE_FILE_NAME, MigrationRecoveryOutcome,
    ReadOnlyWorkspace, ReviewedDesignChange, ReviewedDesignChangeApplyOutcome,
    ReviewedDesignChangeRequest, ReviewedPresentationRegistryChange,
    ReviewedPresentationRegistryChangeApplyOutcome, ReviewedPresentationRegistryChangeRequest,
    SkillProviderCatalogRequest, Workspace, apply_codex_harness_integration, apply_design_replace,
    apply_generated_presentation_bindings, apply_generated_presentation_bindings_with_revalidation,
    apply_v1_0_to_v1_1_migration, build_descriptor_bound_v1_0_to_v1_1_migration_plan,
    detect_harness, discover_repository_skills, discover_skills_with_catalogs, discover_workspace,
    flatten_design_contract, inspect_adapter_conformance, inspect_affinity_sidecar,
    inspect_asset_intake, inspect_context_packet, inspect_figma_export_bundle, inspect_html_intake,
    inspect_mcp_design_source, inspect_penpot_export_bundle, inspect_screenshot_intake,
    load_workspace, persist_review_bound_change_plan,
    persist_review_bound_presentation_registry_value_change_plan,
    persist_v1_0_to_v1_1_migration_plan, plan_codex_harness_integration, plan_design_replace,
    plan_generated_presentation_bindings, plan_stitch_import, read_presentation_registry,
    recover_apply_path, recover_v1_0_to_v1_1_migration, require_workspace_graph_roots,
    resolve_review_evidence, resolve_skill_with_catalogs, resolve_workspace_semantic_presentation,
    resolve_workspace_semantic_presentation_at_path, resolved_presentation_input,
    validate_declared_design_documents, validate_declared_presentation_registry,
    validate_generated_presentation_bindings_plan, workspace_manifest_validation_report,
};
use jacques_types::{
    ChangePlan, ChangePlanMaterial, ChangeSet, ComponentPromotionRequest, Diagnostic, FileState,
    JacquesManifest, OPERATION_SCHEMA_VERSION, OperationEnvelope, OperationName, OperationOutcome,
    PolicyProfile, PresentationRegistryValueChangePlan, Severity, SourceLocation, ValidationReport,
};
#[cfg(unix)]
use rustix::process::{Pid, Signal, kill_process_group, test_kill_process_group};
use semver::{Version, VersionReq};
use serde_json::Value;

fn main() -> ExitCode {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match run(&arguments) {
        Ok(exit_code) => exit_code,
        Err(message) => {
            eprintln!("jacques: {message}");
            ExitCode::from(2)
        }
    }
}
fn run(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        print_help();
        return Ok(ExitCode::SUCCESS);
    };

    match command {
        "validate" => validate_command(&arguments[1..]),
        "check" => check_command(&arguments[1..]),
        "inspect" => inspect_command(&arguments[1..]),
        "design" => design_command(&arguments[1..]),
        "change" => change_command(&arguments[1..]),
        "review" => review_command(&arguments[1..]),
        "brand" => brand_command(&arguments[1..]),
        "lock" => lock_command(&arguments[1..]),
        "registry" => registry_command(&arguments[1..]),
        "presentation" => presentation_command(&arguments[1..]),
        "policy" => policy_command(&arguments[1..]),
        "component" => component_command(&arguments[1..]),
        "migration" => migration_command(&arguments[1..]),
        "requirements" => requirements_command(&arguments[1..]),
        "skills" => skills_command(&arguments[1..]),
        "harness" => harness_command(&arguments[1..]),
        "generate" => generate_command(&arguments[1..]),
        "apply" => apply_command(&arguments[1..]),
        "adapter" => adapter_command(&arguments[1..]),
        "serve" => serve_command(&arguments[1..]),
        "mcp" => mcp_command(&arguments[1..]),
        "--version" | "-V" | "version" => {
            println!("jacques {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        "--help" | "-h" | "help" => {
            print_help();
            Ok(ExitCode::SUCCESS)
        }
        unknown => Err(format!("unknown command '{unknown}'")),
    }
}

/// Produces a review-only strict-simple baseline candidate from one pinned workspace snapshot.
#[allow(clippy::too_many_lines)] // The closed parsing and no-follow snapshot boundary is auditable in one place.
fn policy_command(arguments: &[String]) -> Result<ExitCode, String> {
    if arguments.first().map(String::as_str) != Some("baseline")
        || arguments.get(1).map(String::as_str) != Some("propose")
    {
        return Err("policy requires 'baseline propose'".to_owned());
    }
    let mut workspace = None;
    let mut json = false;
    let mut index = 2;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("policy baseline propose accepts --workspace once".to_owned());
                }
                index += 1;
                workspace = Some(
                    arguments
                        .get(index)
                        .ok_or("policy baseline propose --workspace requires a directory")?
                        .clone(),
                );
            }
            "--json" => {
                if json {
                    return Err("policy baseline propose accepts --json once".to_owned());
                }
                json = true;
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected policy baseline propose argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let workspace = workspace.ok_or("policy baseline propose requires --workspace <dir>")?;
    let root_path = Path::new(&workspace);
    let root = ReadOnlyWorkspace::open(root_path)
        .map_err(|_| "policy baseline propose workspace is unavailable or unsafe".to_owned())?;
    if !root
        .matches_root_path(root_path)
        .map_err(|_| "policy baseline propose workspace is unavailable or unsafe".to_owned())?
    {
        return Err("policy baseline propose workspace changed during inspection".to_owned());
    }
    let manifest_source = root
        .read_relative_utf8("jacques.yaml", CHANGE_INPUT_MAX)
        .map_err(|_| "policy baseline propose manifest cannot be read safely".to_owned())?;
    let validation = validate_manifest_yaml(&manifest_source);
    if !validation.is_valid() {
        return Err("policy baseline propose requires a valid workspace manifest".to_owned());
    }
    let manifest = validation
        .manifest
        .expect("valid manifest retains typed value");
    if manifest.policy.profile != PolicyProfile::Jacques {
        return Err("policy baseline propose requires a JACQUES-profile manifest".to_owned());
    }

    let mut detected = Vec::new();
    for surface in &manifest.surfaces {
        if !matches!(
            surface.adapter.id.as_str(),
            "jacques/react" | "jacques/react-css-modules"
        ) {
            continue;
        }
        // A root React surface shares the static checker's composite
        // `package.json` plus `src/` envelope. The detector itself still sees
        // only `src/`, but a successful candidate cannot exceed the bounds
        // that its later static enforcement will use.
        let files = if surface.path == "." {
            snapshot_root_react_static_files(&root)
        } else {
            root.snapshot_relative_utf8_files(
                &surface.path,
                UI_SNAPSHOT_MAXIMUM_FILES,
                UI_SNAPSHOT_MAXIMUM_DEPTH,
                UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES,
                UI_SNAPSHOT_MAXIMUM_FILE_BYTES,
            )
        }
            .map_err(|_| {
                "policy baseline propose declared React surface is unavailable, unsafe, or exceeds fixed snapshot limits"
                    .to_owned()
            })?;
        let snapshots = files
            .into_iter()
            .filter_map(|(path, content)| {
                let path = if surface.path == "." {
                    path.starts_with("src/").then_some(path)
                } else {
                    path.strip_prefix(&format!("{}/", surface.path))
                        .map(str::to_owned)
                };
                path.map(|path| StrictSimpleSnapshot { path, content })
            })
            .collect::<Vec<_>>();
        let declared = DeclaredReactSurface {
            id: surface.id.clone(),
            path: surface.path.clone(),
            adapter_id: surface.adapter.id.clone(),
            adapter_version: surface.adapter.version.clone(),
        };
        let findings = detect_strict_simple_runtime_css_in_js(&declared, &snapshots);
        detected.push((declared, findings));
    }
    let baseline = build_strict_simple_baseline_proposal(&manifest, &detected)?;
    let source = serialize_strict_simple_baseline_json(&baseline)
        .map_err(|error| format!("policy baseline proposal cannot serialize: {error}"))?;
    if json {
        let envelope = serde_json::json!({
            "schemaVersion": "jacques-strict-simple-baseline-proposal/v1",
            "kind": "jacques-strict-simple-baseline-proposal",
            "baseline": baseline,
            "baselineSha256": content_digest(source.as_bytes()),
            "limitations": [
                "review-only proposal; it does not write or bind a baseline",
                "does not approve findings, grant a deviation, set an expiry, or establish authorization",
                "covers only direct production styled-components imports in declared JACQUES React surfaces"
            ]
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&envelope)
                .expect("strict-simple baseline proposal envelope serializes")
        );
    } else {
        print!("{source}");
    }
    Ok(ExitCode::SUCCESS)
}

fn apply_command(arguments: &[String]) -> Result<ExitCode, String> {
    if arguments.first().map(String::as_str) != Some("recover") {
        return Err("apply requires 'recover'".to_owned());
    }
    let mut workspace = ".";
    let mut json = false;
    let mut index = 1;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments
                    .get(index)
                    .ok_or("--workspace requires a directory")?;
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected apply recover argument '{value}'")),
        }
        index += 1;
    }
    let outcome = recover_apply_path(Path::new(workspace))?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({"outcome": outcome}))
                .expect("recovery result serializes")
        );
    } else {
        println!(
            "{}",
            serde_json::to_string(&outcome).expect("recovery outcome serializes")
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn serve_command(arguments: &[String]) -> Result<ExitCode, String> {
    let config = parse_daemon_config(arguments, "serve")?;
    let (daemon, launch) = Daemon::open(&config).map_err(|error| error.to_string())?;
    println!("Presentation Studio: {}", launch.studio_url);
    let cancellation = daemon.cancellation();
    let signal_cancellation = cancellation.clone();
    ctrlc::set_handler(move || {
        let _ = signal_cancellation.cancel();
    })
    .map_err(|error| format!("could not install serve cancellation handler: {error}"))?;
    daemon
        .serve_until_cancelled(&cancellation)
        .map_err(|error| error.to_string())?;
    Ok(ExitCode::SUCCESS)
}

/// Starts one local daemon and exposes its exact preview session over MCP stdio.
///
/// The listener is loopback-only. Its Studio launch URL is deliberately sent to
/// stderr so it cannot corrupt the stdio JSON-RPC stream. Once standard input
/// closes, the host process exits and its detached local listener exits with it.
fn mcp_command(arguments: &[String]) -> Result<ExitCode, String> {
    let config = parse_daemon_config(arguments, "mcp")?;
    let workspace_root = load_workspace(&config.workspace)
        .map_err(|error| error.to_string())?
        .root;
    let inspection_root = ReadOnlyWorkspace::open(&workspace_root)
        .map_err(|error| format!("could not pin MCP inspection workspace: {error}"))?;
    let (daemon, launch) = Daemon::open(&config).map_err(|error| error.to_string())?;
    eprintln!("Presentation Studio: {}", launch.studio_url);
    let daemon = Arc::new(daemon);
    let preview = daemon.preview_session();
    let server = match daemon.reviewed_presentation_registry_capability() {
        Some(capability) => jacques_mcp::Server::with_preview_and_reviewed_presentation_registry(
            workspace_root,
            inspection_root,
            Arc::clone(&preview),
            capability,
        ),
        None => {
            jacques_mcp::Server::with_preview(workspace_root, inspection_root, Arc::clone(&preview))
        }
    };
    let listener = Arc::clone(&daemon);
    let preview_for_listener = Arc::clone(&preview);
    let _listener = std::thread::Builder::new()
        .name("jacques-preview-daemon".to_owned())
        .spawn(move || {
            let listener_failed = listener.serve_forever().is_err();
            preview_for_listener.close();
            if listener_failed {
                eprintln!("JACQUES preview listener stopped; preview operations are unavailable.");
            }
        })
        .map_err(|error| format!("could not start local preview listener: {error}"))?;
    jacques_mcp::serve_stdio(&server).map_err(|error| error.to_string())?;
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_lines)] // One closed option grammar keeps command-specific writer rejection auditable.
fn parse_daemon_config(arguments: &[String], command: &str) -> Result<DaemonConfig, String> {
    let mut workspace = ".".to_owned();
    let mut port = 0_u16;
    let mut plan_file = None;
    let mut review_evidence = None;
    let mut presentation_registry_plan_file = None;
    let mut presentation_registry_review_evidence = None;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or_else(|| format!("{command} --workspace requires a directory"))?,
                );
            }
            "--port" => {
                index += 1;
                port = arguments
                    .get(index)
                    .ok_or_else(|| format!("{command} --port requires a number"))?
                    .parse::<u16>()
                    .map_err(|_| {
                        format!("{command} --port requires a port from 0 through 65535")
                    })?;
            }
            "--plan-file" => {
                if command != "serve" {
                    return Err("mcp does not expose reviewed DESIGN apply".to_owned());
                }
                plan_file = Some(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--plan-file",
                        "a repository-relative reviewed plan",
                    )?
                    .clone(),
                );
            }
            "--review-evidence" => {
                if command != "serve" {
                    return Err("mcp does not expose reviewed DESIGN apply".to_owned());
                }
                review_evidence = Some(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--review-evidence",
                        "a repository-relative review-evidence descriptor",
                    )?
                    .clone(),
                );
            }
            "--presentation-registry-plan-file" => {
                if command != "serve" && command != "mcp" {
                    return Err("mcp does not expose reviewed repository apply".to_owned());
                }
                if presentation_registry_plan_file.is_some() {
                    return Err(format!(
                        "{command} --presentation-registry-plan-file may be supplied only once"
                    ));
                }
                presentation_registry_plan_file = Some(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--presentation-registry-plan-file",
                        "a repository-relative reviewed plan",
                    )?
                    .clone(),
                );
            }
            "--presentation-registry-review-evidence" => {
                if command != "serve" && command != "mcp" {
                    return Err("mcp does not expose reviewed repository apply".to_owned());
                }
                if presentation_registry_review_evidence.is_some() {
                    return Err(format!(
                        "{command} --presentation-registry-review-evidence may be supplied only once"
                    ));
                }
                presentation_registry_review_evidence = Some(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--presentation-registry-review-evidence",
                        "a repository-relative review-evidence descriptor",
                    )?
                    .clone(),
                );
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected {command} argument '{value}'")),
        }
        index += 1;
    }
    let reviewed_design = match (plan_file, review_evidence) {
        (None, None) => None,
        (Some(plan_file), Some(review_evidence)) => Some(ReviewedDesignChangeRequest {
            plan_file,
            review_evidence,
        }),
        _ => {
            return Err(
                "serve requires --plan-file and --review-evidence together for reviewed repository apply"
                    .to_owned(),
            );
        }
    };
    let reviewed_presentation_registry = match (
        presentation_registry_plan_file,
        presentation_registry_review_evidence,
    ) {
        (None, None) => None,
        (Some(plan_file), Some(review_evidence)) => {
            Some(ReviewedPresentationRegistryChangeRequest {
                plan_file,
                review_evidence,
            })
        }
        _ => {
            return Err(format!(
                "{command} requires --presentation-registry-plan-file and --presentation-registry-review-evidence together for reviewed registry apply"
            ));
        }
    };
    Ok(DaemonConfig {
        workspace: workspace.into(),
        port,
        reviewed_design,
        reviewed_presentation_registry,
    })
}

fn validate_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut profile = None;
    let mut json = false;
    let mut path = None;
    let mut workspace = None;
    let mut index = 0;

    while index < arguments.len() {
        match arguments[index].as_str() {
            "--profile" => {
                index += 1;
                let value = arguments
                    .get(index)
                    .ok_or("--profile requires 'portable' or 'jacques'")?;
                profile = Some(parse_profile(value)?);
            }
            "--json" => json = true,
            "--workspace" => {
                index += 1;
                workspace = Some(
                    arguments
                        .get(index)
                        .ok_or("--workspace requires a directory")?,
                );
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err("validate accepts one DESIGN.md path or --workspace".to_owned());
                }
            }
        }
        index += 1;
    }

    if workspace.is_some() && path.is_some() {
        return Err("validate cannot combine a DESIGN.md path with --workspace".to_owned());
    }

    let report = if let Some(workspace) = workspace {
        validate_workspace(workspace, profile)?
    } else if let Some(path) = path {
        let markdown = fs::read_to_string(path).map_err(|error| error.to_string())?;
        validate_design_markdown(&markdown, profile.unwrap_or(ValidationProfile::Portable))
    } else {
        validate_workspace(".", profile)?
    };
    if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }

    Ok(if report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_profile(value: &str) -> Result<ValidationProfile, String> {
    match value {
        "portable" => Ok(ValidationProfile::Portable),
        "jacques" => Ok(ValidationProfile::Jacques),
        _ => Err(format!("unknown validation profile '{value}'")),
    }
}

fn validate_workspace(
    start: &str,
    profile_override: Option<ValidationProfile>,
) -> Result<ValidationReport, String> {
    let workspace = load_workspace(start).map_err(|error| error.to_string())?;
    Ok(jacques_runtime::validate_loaded_workspace(
        &workspace,
        profile_override,
    ))
}

fn check_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (mode, arguments) = parse_check_arguments(arguments)?;
    let workspace = load_workspace(&arguments.workspace).map_err(|error| error.to_string())?;
    let mut plan = plan_checks(
        workspace.manifest(),
        CheckPlanRequest {
            tier: arguments.tier,
            changed_paths: arguments.changed_paths,
        },
    );
    let manifest_report = workspace_manifest_validation_report(&workspace);
    if !manifest_report.is_valid() {
        plan.diagnostics
            .extend(manifest_report.diagnostics().iter().cloned());
        plan.diagnostics = ValidationReport::new(plan.diagnostics)
            .diagnostics()
            .to_vec();
    }

    match mode {
        CheckCommandMode::Plan => {
            print_check_plan(&plan, arguments.json);
            Ok(if plan.is_valid() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        CheckCommandMode::Run | CheckCommandMode::Legacy => {
            let result = run_check_plan(&workspace, plan);
            if arguments.sarif {
                println!(
                    "{}",
                    serde_json::to_string(&project_sarif_2_1_0(&result.report))
                        .expect("SARIF projections are serializable")
                );
            } else if mode == CheckCommandMode::Legacy {
                if arguments.json {
                    println!("{}", report_as_json(&result.report));
                } else {
                    print_report(&result.report);
                }
            } else {
                print_check_run(&result, arguments.json);
            }
            Ok(if result.report.is_valid() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum CheckCommandMode {
    Legacy,
    Plan,
    Run,
}

#[derive(Debug)]
struct CheckArguments {
    workspace: String,
    json: bool,
    sarif: bool,
    tier: CheckTier,
    changed_paths: Vec<String>,
}

fn parse_check_arguments(
    arguments: &[String],
) -> Result<(CheckCommandMode, CheckArguments), String> {
    let (mode, mut index) = match arguments.first().map(String::as_str) {
        Some("plan") => (CheckCommandMode::Plan, 1),
        Some("run") => (CheckCommandMode::Run, 1),
        _ => (CheckCommandMode::Legacy, 0),
    };
    let mut workspace = ".".to_owned();
    let mut json = false;
    let mut sarif = false;
    let mut tier = CheckTier::Fast;
    let mut changed_paths = Vec::new();
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("check --workspace requires a directory")?,
                );
            }
            "--json" if json => return Err("--json may be specified only once".to_owned()),
            "--json" => json = true,
            "--sarif" if sarif => return Err("--sarif may be specified only once".to_owned()),
            "--sarif" => sarif = true,
            "--ci" => {}
            "--tier" => {
                index += 1;
                tier = parse_check_tier(
                    arguments
                        .get(index)
                        .ok_or("check --tier requires fast, ui, compatibility, or release")?,
                )?;
            }
            "--changed" => {
                index += 1;
                changed_paths.push(
                    arguments
                        .get(index)
                        .ok_or("check --changed requires a repository-relative path")?
                        .clone(),
                );
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected check argument '{value}'")),
        }
        index += 1;
    }
    if sarif && mode != CheckCommandMode::Run {
        return Err("--sarif is supported only by 'jacques check run'".to_owned());
    }
    if sarif && json {
        return Err("--sarif and --json are mutually exclusive".to_owned());
    }
    Ok((
        mode,
        CheckArguments {
            workspace,
            json,
            sarif,
            tier,
            changed_paths,
        },
    ))
}

fn parse_check_tier(value: &str) -> Result<CheckTier, String> {
    match value {
        "fast" => Ok(CheckTier::Fast),
        "ui" => Ok(CheckTier::Ui),
        "compatibility" => Ok(CheckTier::Compatibility),
        "release" => Ok(CheckTier::Release),
        _ => Err(format!(
            "unknown check tier '{value}'; expected fast, ui, compatibility, or release"
        )),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FastCheckRunStatus {
    Passed,
    Failed,
    Blocked,
}

impl FastCheckRunStatus {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Blocked => "blocked",
        }
    }
}

#[derive(Debug)]
struct ExecutedFastCheck {
    id: CheckId,
    status: FastCheckRunStatus,
    blocked_by: Option<CheckId>,
    diagnostics: Vec<Diagnostic>,
    evidence: Option<serde_json::Value>,
}

#[derive(Debug)]
struct FastCheckRun {
    plan: CheckPlan,
    checks: Vec<ExecutedFastCheck>,
    report: ValidationReport,
}

#[allow(clippy::too_many_lines)]
fn run_check_plan(workspace: &Workspace, plan: CheckPlan) -> FastCheckRun {
    let manifest_only =
        plan.checks.len() == 1 && plan.checks[0].id == CheckId::Fast(FastCheck::Manifest);
    if !plan.is_valid() && !manifest_only {
        return FastCheckRun {
            report: plan.report(),
            plan,
            checks: Vec::new(),
        };
    }

    let mut diagnostics = if manifest_only {
        Vec::new()
    } else {
        plan.diagnostics.clone()
    };
    let checks = schedule_check_plan(&plan, |planned| execute_check(workspace, planned));
    for check in &checks {
        diagnostics.extend(check.diagnostics.iter().cloned());
    }

    FastCheckRun {
        plan,
        checks,
        report: ValidationReport::new(diagnostics),
    }
}

/// Applies the fixed private dependency graph to injected check work.
///
/// Only the two explicitly in-process read-only waves use parallel workers.
fn schedule_check_plan<F>(plan: &CheckPlan, execute: F) -> Vec<ExecutedFastCheck>
where
    F: Fn(&jacques_core::PlannedCheck) -> ExecutedFastCheck + Sync,
{
    let mut executed = (0..plan.checks.len()).map(|_| None).collect::<Vec<_>>();
    let mut manifest_valid = true;
    let mut registry_valid = true;
    let mut lockfile_valid = true;

    let manifest_indexes =
        planned_indexes(plan, |id| matches!(id, CheckId::Fast(FastCheck::Manifest)));
    for index in manifest_indexes {
        let check = execute(&plan.checks[index]);
        manifest_valid = check.status == FastCheckRunStatus::Passed;
        executed[index] = Some(check);
    }

    let design_and_registry = planned_indexes(plan, |id| {
        matches!(
            id,
            CheckId::Fast(FastCheck::Design | FastCheck::PresentationRegistry)
        )
    });
    if manifest_valid {
        for (index, check) in execute_parallel_read_only_wave(&design_and_registry, |index| {
            execute(&plan.checks[index])
        }) {
            if check.id == CheckId::Fast(FastCheck::PresentationRegistry) {
                registry_valid = check.status == FastCheckRunStatus::Passed;
            }
            executed[index] = Some(check);
        }
    } else {
        block_checks(
            &mut executed,
            plan,
            &design_and_registry,
            &CheckId::Fast(FastCheck::Manifest),
        );
    }

    let lockfile_and_static = planned_indexes(plan, |id| {
        matches!(
            id,
            CheckId::Fast(FastCheck::Lockfile) | CheckId::Ui(UiCheck::StaticSurface(_))
        )
    });
    if !manifest_valid {
        block_checks(
            &mut executed,
            plan,
            &lockfile_and_static,
            &CheckId::Fast(FastCheck::Manifest),
        );
    } else if !registry_valid {
        block_checks(
            &mut executed,
            plan,
            &lockfile_and_static,
            &CheckId::Fast(FastCheck::PresentationRegistry),
        );
    } else {
        for (index, check) in execute_parallel_read_only_wave(&lockfile_and_static, |index| {
            execute(&plan.checks[index])
        }) {
            if check.id == CheckId::Fast(FastCheck::Lockfile) {
                lockfile_valid = check.status == FastCheckRunStatus::Passed;
            }
            executed[index] = Some(check);
        }
    }

    let runtime_fixtures = planned_indexes(plan, |id| {
        matches!(id, CheckId::Ui(UiCheck::RuntimeFixture(_)))
    });
    if !manifest_valid {
        block_checks(
            &mut executed,
            plan,
            &runtime_fixtures,
            &CheckId::Fast(FastCheck::Manifest),
        );
    } else if !registry_valid {
        block_checks(
            &mut executed,
            plan,
            &runtime_fixtures,
            &CheckId::Fast(FastCheck::PresentationRegistry),
        );
    } else if !lockfile_valid {
        block_checks(
            &mut executed,
            plan,
            &runtime_fixtures,
            &CheckId::Fast(FastCheck::Lockfile),
        );
    } else {
        // Runtime fixtures may launch fixed external tooling; keep them serialized.
        for index in runtime_fixtures {
            executed[index] = Some(execute(&plan.checks[index]));
        }
    }

    executed
        .into_iter()
        .map(|check| check.expect("every planned check must be scheduled or blocked"))
        .collect()
}

fn execute_check(workspace: &Workspace, planned: &jacques_core::PlannedCheck) -> ExecutedFastCheck {
    let mut evidence = None;
    let (report, forced_status) = match &planned.id {
        CheckId::Fast(FastCheck::Manifest) => {
            (workspace_manifest_validation_report(workspace), None)
        }
        CheckId::Fast(FastCheck::Design) => {
            let manifest = workspace
                .manifest()
                .expect("a passed manifest check must retain its typed manifest");
            let profile = match manifest.policy.profile {
                PolicyProfile::Portable => ValidationProfile::Portable,
                PolicyProfile::Jacques => ValidationProfile::Jacques,
            };
            (validate_declared_design_documents(workspace, profile), None)
        }
        CheckId::Fast(FastCheck::PresentationRegistry) => {
            (validate_declared_presentation_registry(workspace), None)
        }
        CheckId::Fast(FastCheck::Lockfile) => (validate_workspace_lockfile(workspace), None),
        CheckId::Ui(UiCheck::StaticSurface(surface_id)) => {
            let static_surface = validate_static_ui_surface(workspace, surface_id);
            evidence = static_surface.evidence;
            (static_surface.report, None)
        }
        CheckId::Ui(UiCheck::RuntimeFixture(fixture)) => {
            let runtime = run_runtime_fixture(workspace, *fixture);
            evidence = Some(runtime.evidence);
            (runtime.report, Some(runtime.status))
        }
    };
    let status = forced_status.unwrap_or(if report.is_valid() {
        FastCheckRunStatus::Passed
    } else {
        FastCheckRunStatus::Failed
    });
    ExecutedFastCheck {
        id: planned.id.clone(),
        status,
        blocked_by: None,
        diagnostics: report.diagnostics().to_vec(),
        evidence,
    }
}

fn planned_indexes<F>(plan: &CheckPlan, predicate: F) -> Vec<usize>
where
    F: Fn(&CheckId) -> bool,
{
    plan.checks
        .iter()
        .enumerate()
        .filter_map(|(index, check)| predicate(&check.id).then_some(index))
        .collect()
}

fn block_checks(
    executed: &mut [Option<ExecutedFastCheck>],
    plan: &CheckPlan,
    indexes: &[usize],
    blocked_by: &CheckId,
) {
    for &index in indexes {
        executed[index] = Some(ExecutedFastCheck {
            id: plan.checks[index].id.clone(),
            status: FastCheckRunStatus::Blocked,
            blocked_by: Some(blocked_by.clone()),
            diagnostics: Vec::new(),
            evidence: None,
        });
    }
}

/// Executes only a caller-selected in-process read-only wave and restores plan order.
fn execute_parallel_read_only_wave<T, F>(indexes: &[usize], execute: F) -> Vec<(usize, T)>
where
    T: Send,
    F: Fn(usize) -> T + Sync,
{
    let mut completed = std::thread::scope(|scope| {
        let execute = &execute;
        let mut completed = Vec::with_capacity(indexes.len());
        for chunk in indexes.chunks(read_only_worker_limit()) {
            let mut handles = Vec::with_capacity(chunk.len());
            for &index in chunk {
                match std::thread::Builder::new()
                    .spawn_scoped(scope, move || (index, execute(index)))
                {
                    Ok(handle) => handles.push(handle),
                    Err(_) => completed.push((index, execute(index))),
                }
            }
            for handle in handles {
                completed.push(
                    handle
                        .join()
                        .expect("read-only check worker must not panic"),
                );
            }
        }
        completed
    });
    completed.sort_unstable_by_key(|(index, _)| *index);
    completed
}

const READ_ONLY_CHECK_WORKERS_MAX: usize = 4;

fn read_only_worker_limit() -> usize {
    std::thread::available_parallelism()
        .map_or(1, std::num::NonZero::get)
        .clamp(1, READ_ONLY_CHECK_WORKERS_MAX)
}

struct RuntimeFixtureRun {
    status: FastCheckRunStatus,
    report: ValidationReport,
    evidence: serde_json::Value,
}

const RUNTIME_FIXTURE_TIMEOUT: Duration = Duration::from_secs(180);
const RUNTIME_FIXTURE_SHUTDOWN_GRACE: Duration = Duration::from_secs(5);
const RUNTIME_FIXTURE_KILL_GRACE: Duration = Duration::from_secs(1);
const RUNTIME_FIXTURE_RUNNER_MAXIMUM_BYTES: usize = 512 * 1024;
const RUNTIME_FIXTURE_OUTPUT_MAXIMUM_BYTES: usize = 128 * 1024;
const RUNTIME_FIXTURE_HELPER: &str = "scripts/validate-vite-keyboard-accessibility.mjs";

#[allow(clippy::too_many_lines)]
fn run_runtime_fixture(workspace: &Workspace, fixture: RuntimeFixture) -> RuntimeFixtureRun {
    let (adapter, fixture_root, runner) = runtime_fixture_mapping(fixture);
    let mut evidence = serde_json::json!({
        "kind": "jacques-fixture-runtime-evidence/v1",
        "fixture": fixture.as_str(), "adapter": adapter, "fixtureRoot": fixture_root,
        "runner": runner, "host": runtime_host(),
        "assertions": ["server-markup", "hydration", "controlled-toggle", "keyboard-enter-space", "accessibility-tree", "production-bridge-exclusion"],
        "scope": "fixture-only",
        "execution": "staged-source-snapshot",
        "snapshotDigest": null
    });
    if !matches!(std::env::consts::OS, "macos" | "linux") {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-006",
            "Fixture runtime evidence is available only on macOS and Linux.",
        );
    }
    let Ok(source_root) = fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
    else {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-006",
            "The compiled JACQUES source checkout is unavailable.",
        );
    };
    let Ok(workspace_root) = fs::canonicalize(&workspace.root) else {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-006",
            "The selected workspace cannot be identified for fixture runtime evidence.",
        );
    };
    if workspace_root != source_root {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-006",
            "Fixture runtime evidence runs only from the compiled JACQUES source checkout.",
        );
    }
    let Some(surface) = workspace.manifest().and_then(|manifest| {
        manifest
            .surfaces
            .iter()
            .find(|surface| runtime_fixture_name(surface) == Some(fixture.as_str()))
    }) else {
        return failed_runtime_fixture(
            &evidence,
            "The planned fixture runtime declaration is absent or does not match its closed mapping.",
        );
    };
    if surface.path != fixture_root || !runtime_adapter_matches(fixture, &surface.adapter.id) {
        return failed_runtime_fixture(
            &evidence,
            "The runtime fixture declaration does not match its required adapter and fixture root.",
        );
    }
    let Ok(reader) = ReadOnlyWorkspace::open(&source_root) else {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-007",
            "The source checkout cannot establish no-follow containment.",
        );
    };
    let Ok(stage) = stage_runtime_fixture(&reader, runner, fixture_root) else {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-007",
            "The fixed runner or fixture root cannot be staged from a no-follow source snapshot.",
        );
    };
    evidence["snapshotDigest"] = serde_json::Value::String(stage.snapshot_digest.clone());
    let mut command = Command::new("node");
    command
        .arg(stage.root.join(runner))
        .current_dir(&stage.root);
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    command.env("JACQUES_RUNTIME_SUPERVISED", "1");
    #[cfg(unix)]
    command.process_group(0);
    let Ok(mut child) = command.spawn() else {
        return blocked_runtime_fixture(
            &evidence,
            "JACQUES-CHECK-006",
            "Node is unavailable for the fixed fixture runtime runner.",
        );
    };
    let process_group = child.id();
    let Ok(output_drainers) = RuntimeFixtureOutputDrainers::start(&mut child) else {
        let cleaned = terminate_fixture_process_tree(
            &mut child,
            process_group,
            RUNTIME_FIXTURE_SHUTDOWN_GRACE,
        );
        return if cleaned {
            failed_runtime_fixture(
                &evidence,
                "The fixed fixture runtime runner could not establish bounded output capture.",
            )
        } else {
            failed_runtime_fixture(
                &evidence,
                "The fixed fixture runtime runner could not establish output capture or clean up its process tree.",
            )
        };
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => {
                if !wait_for_fixture_process_group_exit(process_group, RUNTIME_FIXTURE_KILL_GRACE) {
                    let cleaned = terminate_fixture_process_tree(
                        &mut child,
                        process_group,
                        RUNTIME_FIXTURE_SHUTDOWN_GRACE,
                    );
                    if cleaned {
                        let _ = output_drainers.join();
                    }
                    return failed_runtime_fixture(
                        &evidence,
                        "The fixed fixture runtime runner exited while leaving a process in its supervised group.",
                    );
                }
                let _ = output_drainers.join();
                return RuntimeFixtureRun {
                    status: FastCheckRunStatus::Passed,
                    report: ValidationReport::new(Vec::new()),
                    evidence,
                };
            }
            Ok(Some(_)) => {
                let cleaned = terminate_fixture_process_tree(
                    &mut child,
                    process_group,
                    RUNTIME_FIXTURE_SHUTDOWN_GRACE,
                );
                if !cleaned {
                    return failed_runtime_fixture(
                        &evidence,
                        "The fixed fixture runtime runner failed and its supervised process tree did not exit.",
                    );
                }
                let output = output_drainers.join();
                return if runtime_output_reports_missing_chromium(&output) {
                    blocked_runtime_fixture(
                        &evidence,
                        "JACQUES-CHECK-006",
                        "No local Chromium executable is available for the fixed fixture runtime runner.",
                    )
                } else {
                    failed_runtime_fixture(&evidence, "The fixed fixture runtime runner failed.")
                };
            }
            Ok(None) if start.elapsed() >= RUNTIME_FIXTURE_TIMEOUT => {
                let cleaned = terminate_fixture_process_tree(
                    &mut child,
                    process_group,
                    RUNTIME_FIXTURE_SHUTDOWN_GRACE,
                );
                if cleaned {
                    let _ = output_drainers.join();
                    return failed_runtime_fixture(
                        &evidence,
                        "The fixed fixture runtime runner exceeded its timeout.",
                    );
                }
                return failed_runtime_fixture(
                    &evidence,
                    "The fixed fixture runtime runner exceeded its timeout and its supervised process tree did not exit.",
                );
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => {
                let cleaned = terminate_fixture_process_tree(
                    &mut child,
                    process_group,
                    RUNTIME_FIXTURE_SHUTDOWN_GRACE,
                );
                if cleaned {
                    let _ = output_drainers.join();
                    return failed_runtime_fixture(
                        &evidence,
                        "The fixed fixture runtime runner could not be observed.",
                    );
                }
                return failed_runtime_fixture(
                    &evidence,
                    "The fixed fixture runtime runner could not be observed or clean up its supervised process tree.",
                );
            }
        }
    }
}

fn blocked_runtime_fixture(
    evidence: &serde_json::Value,
    code: &str,
    message: &str,
) -> RuntimeFixtureRun {
    RuntimeFixtureRun {
        status: FastCheckRunStatus::Blocked,
        report: ValidationReport::new(vec![runtime_diagnostic(code, message)]),
        evidence: evidence.clone(),
    }
}

fn failed_runtime_fixture(evidence: &serde_json::Value, message: &str) -> RuntimeFixtureRun {
    RuntimeFixtureRun {
        status: FastCheckRunStatus::Failed,
        report: ValidationReport::new(vec![runtime_diagnostic("JACQUES-CHECK-008", message)]),
        evidence: evidence.clone(),
    }
}

#[derive(Debug)]
struct RuntimeFixtureStage {
    root: PathBuf,
    snapshot_digest: String,
}

impl Drop for RuntimeFixtureStage {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn stage_runtime_fixture(
    reader: &ReadOnlyWorkspace,
    runner: &str,
    fixture_root: &str,
) -> Result<RuntimeFixtureStage, String> {
    let mut files = BTreeMap::new();
    for path in [runner, RUNTIME_FIXTURE_HELPER] {
        if !runtime_stage_path_is_safe(path) {
            return Err("runtime source mapping is not a safe relative path".to_owned());
        }
        let contents = reader.read_relative_utf8(path, RUNTIME_FIXTURE_RUNNER_MAXIMUM_BYTES)?;
        if files.insert(path.to_owned(), contents).is_some() {
            return Err("runtime source mapping contains a duplicate file".to_owned());
        }
    }
    let fixture_files = reader.snapshot_relative_utf8_files(
        fixture_root,
        UI_SNAPSHOT_MAXIMUM_FILES,
        UI_SNAPSHOT_MAXIMUM_DEPTH,
        UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES,
        UI_SNAPSHOT_MAXIMUM_FILE_BYTES,
    )?;
    if fixture_files.is_empty() {
        return Err("runtime fixture source snapshot is empty".to_owned());
    }
    for (path, contents) in fixture_files {
        if !runtime_stage_path_is_safe(&path)
            || !runtime_fixture_path_is_within(&path, fixture_root)
        {
            return Err("runtime fixture source snapshot contains an unsafe path".to_owned());
        }
        if files.insert(path, contents).is_some() {
            return Err("runtime fixture source snapshot contains a duplicate path".to_owned());
        }
    }
    let snapshot_digest = runtime_fixture_snapshot_digest(&files);
    let root = create_runtime_fixture_stage_directory()?;
    for (path, contents) in &files {
        if let Err(error) = write_runtime_fixture_stage_file(&root, path, contents) {
            let _ = fs::remove_dir_all(&root);
            return Err(error);
        }
    }
    Ok(RuntimeFixtureStage {
        root,
        snapshot_digest,
    })
}

fn runtime_stage_path_is_safe(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && Path::new(path).is_relative()
        && path
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

fn runtime_fixture_path_is_within(path: &str, fixture_root: &str) -> bool {
    path.strip_prefix(fixture_root)
        .is_some_and(|suffix| suffix.starts_with('/'))
}

fn runtime_fixture_snapshot_digest(files: &BTreeMap<String, String>) -> String {
    let mut material = b"jacques-runtime-fixture-snapshot/v1\0".to_vec();
    for (path, contents) in files {
        append_runtime_snapshot_material(&mut material, path.as_bytes());
        append_runtime_snapshot_material(&mut material, contents.as_bytes());
    }
    content_digest(&material)
}

fn append_runtime_snapshot_material(material: &mut Vec<u8>, value: &[u8]) {
    let length = u64::try_from(value.len()).expect("bounded runtime snapshot lengths fit in u64");
    material.extend_from_slice(&length.to_be_bytes());
    material.extend_from_slice(value);
}

fn write_runtime_fixture_stage_file(
    root: &Path,
    relative_path: &str,
    contents: &str,
) -> Result<(), String> {
    let path = root.join(relative_path);
    let Some(parent) = path.parent() else {
        return Err("runtime fixture staging path has no parent".to_owned());
    };
    fs::create_dir_all(parent)
        .map_err(|_| "runtime fixture staging directory could not be created".to_owned())?;
    fs::write(path, contents)
        .map_err(|_| "runtime fixture staging file could not be written".to_owned())
}

#[cfg(unix)]
fn create_runtime_fixture_stage_directory() -> Result<PathBuf, String> {
    let parent = env::temp_dir();
    for _ in 0..32 {
        let mut token = [0_u8; 16];
        getrandom::fill(&mut token)
            .map_err(|_| "runtime fixture staging token could not be generated".to_owned())?;
        let mut suffix = String::with_capacity(token.len() * 2);
        for byte in token {
            let _ = write!(suffix, "{byte:02x}");
        }
        let root = parent.join(format!("jacques-runtime-fixture-{suffix}"));
        match fs::create_dir(&root) {
            Ok(()) => {
                if let Err(error) = fs::set_permissions(&root, fs::Permissions::from_mode(0o700)) {
                    let _ = fs::remove_dir(&root);
                    return Err(format!(
                        "runtime fixture staging directory permissions could not be restricted: {error}"
                    ));
                }
                return Ok(root);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(format!(
                    "runtime fixture staging directory could not be created: {error}"
                ));
            }
        }
    }
    Err("runtime fixture staging directory could not be allocated".to_owned())
}

#[cfg(not(unix))]
fn create_runtime_fixture_stage_directory() -> Result<PathBuf, String> {
    Err("runtime fixture staging is available only on Unix hosts".to_owned())
}

#[derive(Debug)]
struct BoundedRuntimeOutput {
    bytes: Vec<u8>,
    truncated: bool,
}

#[derive(Debug)]
struct RuntimeFixtureOutput {
    stdout: BoundedRuntimeOutput,
    stderr: BoundedRuntimeOutput,
}

#[derive(Debug)]
struct RuntimeFixtureOutputDrainers {
    stdout: JoinHandle<BoundedRuntimeOutput>,
    stderr: JoinHandle<BoundedRuntimeOutput>,
}

impl RuntimeFixtureOutputDrainers {
    fn start(child: &mut Child) -> Result<Self, String> {
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "runtime runner stdout is unavailable".to_owned())?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| "runtime runner stderr is unavailable".to_owned())?;
        Ok(Self {
            stdout: std::thread::spawn(move || drain_runtime_output(stdout)),
            stderr: std::thread::spawn(move || drain_runtime_output(stderr)),
        })
    }

    fn join(self) -> RuntimeFixtureOutput {
        RuntimeFixtureOutput {
            stdout: self.stdout.join().unwrap_or_else(|_| BoundedRuntimeOutput {
                bytes: Vec::new(),
                truncated: true,
            }),
            stderr: self.stderr.join().unwrap_or_else(|_| BoundedRuntimeOutput {
                bytes: Vec::new(),
                truncated: true,
            }),
        }
    }
}

fn drain_runtime_output<R: Read>(mut reader: R) -> BoundedRuntimeOutput {
    let mut bytes = Vec::new();
    let mut truncated = false;
    let mut buffer = [0_u8; 8 * 1024];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                let remaining = RUNTIME_FIXTURE_OUTPUT_MAXIMUM_BYTES.saturating_sub(bytes.len());
                let retained = remaining.min(count);
                bytes.extend_from_slice(&buffer[..retained]);
                truncated |= retained < count;
            }
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => {
                truncated = true;
                break;
            }
        }
    }
    BoundedRuntimeOutput { bytes, truncated }
}

fn runtime_output_reports_missing_chromium(output: &RuntimeFixtureOutput) -> bool {
    let missing_chromium = "No local Chromium executable found";
    [&output.stdout, &output.stderr].into_iter().any(|stream| {
        !stream.truncated && String::from_utf8_lossy(&stream.bytes).contains(missing_chromium)
    })
}

fn wait_for_fixture_process_group_exit(process_group: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if !fixture_process_group_is_alive(process_group) {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[cfg(unix)]
fn fixture_process_group_is_alive(process_group: u32) -> bool {
    fixture_process_group_pid(process_group).is_some_and(|pid| test_kill_process_group(pid).is_ok())
}

#[cfg(unix)]
fn fixture_process_group_pid(process_group: u32) -> Option<Pid> {
    i32::try_from(process_group).ok().and_then(Pid::from_raw)
}

#[cfg(not(unix))]
fn fixture_process_group_is_alive(_process_group: u32) -> bool {
    false
}

fn terminate_fixture_process_tree(
    child: &mut Child,
    process_group: u32,
    graceful_timeout: Duration,
) -> bool {
    #[cfg(unix)]
    {
        signal_fixture_process_group(process_group, Signal::TERM);
        if !wait_for_fixture_process_group_exit(process_group, graceful_timeout) {
            signal_fixture_process_group(process_group, Signal::KILL);
        }
        let group_exited =
            wait_for_fixture_process_group_exit(process_group, RUNTIME_FIXTURE_KILL_GRACE);
        let child_exited = wait_for_fixture_child_exit(child, RUNTIME_FIXTURE_KILL_GRACE);
        group_exited && child_exited
    }
    #[cfg(not(unix))]
    {
        let _ = process_group;
        let _ = child.kill();
        wait_for_fixture_child_exit(child, RUNTIME_FIXTURE_KILL_GRACE)
    }
}

#[cfg(unix)]
fn signal_fixture_process_group(process_group: u32, signal: Signal) {
    if let Some(pid) = fixture_process_group_pid(process_group) {
        let _ = kill_process_group(pid, signal);
    }
}

fn wait_for_fixture_child_exit(child: &mut Child, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return true,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Ok(None) | Err(_) => return false,
        }
    }
}

const fn runtime_fixture_mapping(
    fixture: RuntimeFixture,
) -> (&'static str, &'static str, &'static str) {
    match fixture {
        RuntimeFixture::ReactViteSsrHydration => (
            "jacques/react-css-modules",
            "fixtures/react-vite-bindings",
            "scripts/validate-react-vite-ssr-fixture.mjs",
        ),
        RuntimeFixture::VueViteSsrHydration => (
            "jacques/vue",
            "fixtures/vue-css-modules",
            "scripts/validate-vue-vite-ssr-fixture.mjs",
        ),
        RuntimeFixture::SolidViteSsrHydration => (
            "jacques/solid",
            "fixtures/solid-css-modules",
            "scripts/validate-solid-vite-ssr-fixture.mjs",
        ),
        RuntimeFixture::SvelteViteSsrHydration => (
            "jacques/svelte",
            "fixtures/svelte-css-modules",
            "scripts/validate-svelte-vite-ssr-fixture.mjs",
        ),
    }
}

fn runtime_fixture_name(surface: &jacques_types::SurfaceDeclaration) -> Option<&str> {
    surface
        .extensions
        .get("x-jacques")?
        .get("runtimeFixture")?
        .as_str()
}
fn runtime_adapter_matches(fixture: RuntimeFixture, adapter: &str) -> bool {
    match fixture {
        RuntimeFixture::ReactViteSsrHydration => adapter == "jacques/react-css-modules",
        RuntimeFixture::VueViteSsrHydration => adapter == "jacques/vue",
        RuntimeFixture::SolidViteSsrHydration => adapter == "jacques/solid",
        RuntimeFixture::SvelteViteSsrHydration => adapter == "jacques/svelte",
    }
}
const fn runtime_host() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        "unsupported"
    }
}
fn runtime_diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        "/tier",
        "This is a closed checked-in fixture runtime route, not a general application runner.",
        "Use the exact opted-in fixture mapping and local supported host.",
    )
}

const UI_SNAPSHOT_MAXIMUM_FILES: usize = 512;
const UI_SNAPSHOT_MAXIMUM_DEPTH: usize = 16;
const UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES: usize = 2 * 1024 * 1024;
const UI_SNAPSHOT_MAXIMUM_FILE_BYTES: usize = 256 * 1024;
const STRICT_SIMPLE_BASELINE_MAXIMUM_BYTES: usize = 1024 * 1024;

/// Captures the only inputs consumed by the React adapter for a workspace-root
/// surface. The package descriptor consumes one file and its bytes, while the
/// explicit `src` root consumes one depth level, so the composite input retains
/// the same limits that apply to every other static surface snapshot.
fn snapshot_root_react_static_files(
    reader: &ReadOnlyWorkspace,
) -> Result<Vec<(String, String)>, String> {
    let package_json = reader.read_relative_utf8(
        "package.json",
        UI_SNAPSHOT_MAXIMUM_FILE_BYTES.min(UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES),
    )?;
    let remaining_bytes = UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES
        .checked_sub(package_json.len())
        .ok_or_else(|| "root React static snapshot exceeds its total size limit".to_owned())?;
    let mut files = vec![("package.json".to_owned(), package_json)];
    let mut sources = reader.snapshot_relative_utf8_files(
        "src",
        UI_SNAPSHOT_MAXIMUM_FILES.saturating_sub(1),
        UI_SNAPSHOT_MAXIMUM_DEPTH.saturating_sub(1),
        remaining_bytes,
        UI_SNAPSHOT_MAXIMUM_FILE_BYTES,
    )?;
    files.append(&mut sources);
    Ok(files)
}

/// Validates one declared supported web surface using only a bounded,
/// descriptor-relative source snapshot and in-process adapter APIs.
///
/// This deliberately never reads or executes `validation.commands`, package
/// manager metadata beyond the captured `package.json`, or arbitrary code.
struct StaticUiSurfaceRun {
    report: ValidationReport,
    evidence: Option<serde_json::Value>,
}

impl StaticUiSurfaceRun {
    fn invalid(diagnostic: Diagnostic) -> Self {
        Self {
            report: ValidationReport::new(vec![diagnostic]),
            evidence: None,
        }
    }

    fn report(report: ValidationReport) -> Self {
        Self {
            report,
            evidence: None,
        }
    }
}

#[allow(clippy::too_many_lines)] // One closed adapter dispatch keeps the supported boundary auditable.
fn validate_static_ui_surface(workspace: &Workspace, surface_id: &str) -> StaticUiSurfaceRun {
    let Some(manifest) = workspace.manifest() else {
        return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
            "JACQUES-CHECK-003",
            "UI static validation requires a valid manifest.",
        ));
    };
    let Some((surface_index, surface)) = manifest
        .surfaces
        .iter()
        .enumerate()
        .find(|(_, surface)| surface.id == surface_id)
    else {
        return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
            "JACQUES-CHECK-003",
            "Planned UI surface is no longer declared by the manifest.",
        ));
    };
    if let Some(diagnostic) = ui_static_adapter_version_diagnostic(surface_index, surface) {
        return StaticUiSurfaceRun::invalid(diagnostic);
    }
    if runtime_fixture_name(surface).is_some() && !valid_runtime_fixture_declaration(surface) {
        return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
            "JACQUES-CHECK-005",
            "The x-jacques.runtimeFixture declaration must use one closed fixture name with its exact adapter and fixture root.",
        ));
    }
    let registry = match read_presentation_registry(workspace) {
        Ok(Some(document)) => validate_presentation_registry_yaml(&document.source),
        Ok(None) => {
            return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
                "JACQUES-CHECK-003",
                "UI static validation requires a declared presentation registry.",
            ));
        }
        Err(_) => {
            return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
                "JACQUES-CHECK-003",
                "The declared presentation registry cannot be read for UI static validation.",
            ));
        }
    };
    let Some(registry) = registry.registry else {
        return StaticUiSurfaceRun::report(registry.report);
    };
    let Ok(reader) = ReadOnlyWorkspace::open(&workspace.root) else {
        return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
            "JACQUES-CHECK-003",
            "The workspace cannot provide the required safe read-only UI snapshot.",
        ));
    };
    let files = if surface.path == "."
        && matches!(
            surface.adapter.id.as_str(),
            "jacques/react" | "jacques/react-css-modules"
        ) {
        snapshot_root_react_static_files(&reader)
    } else {
        reader.snapshot_relative_utf8_files(
            &surface.path,
            UI_SNAPSHOT_MAXIMUM_FILES,
            UI_SNAPSHOT_MAXIMUM_DEPTH,
            UI_SNAPSHOT_MAXIMUM_TOTAL_BYTES,
            UI_SNAPSHOT_MAXIMUM_FILE_BYTES,
        )
    };
    let Ok(files) = files else {
        return StaticUiSurfaceRun::invalid(ui_check_diagnostic(
            "JACQUES-CHECK-003",
            "Declared UI surface is unavailable, unsafe, or exceeds the fixed static snapshot limits.",
        ));
    };
    let files = if surface.path == "." {
        // Root snapshots are already repository-relative (for example,
        // `src/App.tsx`), so there is no `./` prefix to remove.
        files
    } else {
        let prefix = format!("{}/", surface.path);
        files
            .into_iter()
            .filter_map(|(path, contents)| {
                path.strip_prefix(&prefix)
                    .map(|path| (path.to_owned(), contents))
            })
            .collect()
    };

    match surface.adapter.id.as_str() {
        "jacques/react" | "jacques/react-css-modules" => {
            match ReactWorkspaceSnapshot::new(files.clone()) {
                Ok(snapshot) => match plan_react(&snapshot, &registry) {
                    Ok(plan) => StaticUiSurfaceRun::report(merge_strict_simple_policy_report(
                        plan.validation,
                        manifest,
                        surface,
                        &files,
                        &reader,
                    )),
                    Err(error) => StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(
                        error.code,
                        error.message,
                    )),
                },
                Err(error) => {
                    StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(error.code, error.message))
                }
            }
        }
        "jacques/vue" | "jacques/solid" | "jacques/svelte" => {
            let framework = match surface.adapter.id.as_str() {
                "jacques/vue" => WebFramework::Vue,
                "jacques/solid" => WebFramework::Solid,
                "jacques/svelte" => WebFramework::Svelte,
                _ => unreachable!("supported adapter match is exhaustive"),
            };
            match WebWorkspaceSnapshot::new(files) {
                Ok(snapshot) => match plan_web(&snapshot, framework, &registry) {
                    Ok(plan) => StaticUiSurfaceRun::report(plan.validation),
                    Err(error) => StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(
                        error.code,
                        error.message,
                    )),
                },
                Err(error) => {
                    StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(error.code, error.message))
                }
            }
        }
        "jacques/tauri" => match TauriWorkspaceSnapshot::new(files) {
            Ok(snapshot) => match plan_tauri(&snapshot) {
                Ok(plan) => {
                    let config_sha256 = content_digest(
                        snapshot
                            .get(jacques_adapter_tauri::CONFIG_PATH)
                            .expect("a successful Tauri plan retains its required config")
                            .as_bytes(),
                    );
                    let artifacts = plan
                        .artifacts
                        .into_iter()
                        .map(|artifact| {
                            let purpose = match artifact.purpose {
                                TauriArtifactPurpose::CapturePlan => "capture-plan",
                                TauriArtifactPurpose::TestPlan => "test-plan",
                            };
                            serde_json::json!({
                                "path": artifact.path.as_str(),
                                "sha256": artifact.sha256,
                                "purpose": purpose,
                            })
                        })
                        .collect::<Vec<_>>();
                    StaticUiSurfaceRun {
                        report: ValidationReport::new(Vec::new()),
                        evidence: Some(serde_json::json!({
                            "kind": "jacques-tauri-static-plan-receipt/v1",
                            "target": surface.id,
                            "adapter": { "id": "jacques/tauri", "version": TAURI_ADAPTER_VERSION },
                            "configPath": jacques_adapter_tauri::CONFIG_PATH,
                            "configSha256": config_sha256,
                            "artifacts": artifacts,
                            "execution": "in-memory-plan-only",
                            "limitations": [
                                "does not write planned artifacts",
                                "does not invoke a build, process, browser, native API, or network",
                                "does not establish Tauri conformance or release eligibility"
                            ]
                        })),
                    }
                }
                Err(error) => {
                    StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(error.code, error.message))
                }
            },
            Err(error) => {
                StaticUiSurfaceRun::invalid(ui_adapter_diagnostic(error.code, error.message))
            }
        },
        _ => StaticUiSurfaceRun::invalid(ui_unsupported_adapter_diagnostic(surface_index)),
    }
}

/// Adds the intentionally narrow strict-simple detector after normal React
/// adapter validation. It does not widen static support or treat deviations as
/// enforcement waivers.
fn merge_strict_simple_policy_report(
    adapter_report: ValidationReport,
    manifest: &JacquesManifest,
    surface: &jacques_types::SurfaceDeclaration,
    files: &[(String, String)],
    reader: &ReadOnlyWorkspace,
) -> ValidationReport {
    if manifest.policy.profile != PolicyProfile::Jacques
        || !matches!(
            surface.adapter.id.as_str(),
            "jacques/react" | "jacques/react-css-modules"
        )
    {
        return adapter_report;
    }

    let declared_surface = DeclaredReactSurface {
        id: surface.id.clone(),
        path: surface.path.clone(),
        adapter_id: surface.adapter.id.clone(),
        adapter_version: surface.adapter.version.clone(),
    };
    let snapshots = files
        .iter()
        .map(|(path, content)| StrictSimpleSnapshot {
            path: path.clone(),
            content: content.clone(),
        })
        .collect::<Vec<_>>();
    let detected = detect_strict_simple_runtime_css_in_js(&declared_surface, &snapshots);
    let mut diagnostics = adapter_report.diagnostics().to_vec();

    let Some(binding) = manifest.policy.baseline.as_ref() else {
        diagnostics.extend(detected.iter().map(|finding| {
            strict_simple_finding_diagnostic(
                "JACQUES-POLICY-002",
                Severity::Error,
                finding,
                surface,
            )
        }));
        return ValidationReport::new(diagnostics);
    };

    let Ok(baseline_source) =
        reader.read_relative_utf8(&binding.path, STRICT_SIMPLE_BASELINE_MAXIMUM_BYTES)
    else {
        diagnostics.push(strict_simple_baseline_diagnostic());
        return ValidationReport::new(diagnostics);
    };
    if content_digest(baseline_source.as_bytes()) != binding.sha256 {
        diagnostics.push(strict_simple_baseline_diagnostic());
        return ValidationReport::new(diagnostics);
    }
    let Ok(baseline) = parse_canonical_strict_simple_baseline_json(&baseline_source) else {
        diagnostics.push(strict_simple_baseline_diagnostic());
        return ValidationReport::new(diagnostics);
    };
    if validate_baseline_binding_for_manifest(binding, &baseline, manifest).is_err() {
        diagnostics.push(strict_simple_baseline_diagnostic());
        return ValidationReport::new(diagnostics);
    }

    let comparison = compare_strict_simple_baseline(
        &detected
            .iter()
            .map(|item| item.finding.clone())
            .collect::<Vec<_>>(),
        &baseline,
        &surface.id,
    );
    diagnostics.extend(strict_simple_comparison_diagnostics(
        comparison, &detected, surface,
    ));
    ValidationReport::new(diagnostics)
}

fn strict_simple_comparison_diagnostics(
    comparison: BaselineComparison,
    detected: &[StrictSimpleDetectedFinding],
    surface: &jacques_types::SurfaceDeclaration,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for finding in comparison.legacy {
        if let Some(detected) = detected.iter().find(|item| item.finding == finding) {
            diagnostics.push(strict_simple_finding_diagnostic(
                "JACQUES-POLICY-004",
                Severity::Warning,
                detected,
                surface,
            ));
        }
    }
    for finding in comparison.new {
        if let Some(detected) = detected.iter().find(|item| item.finding == finding) {
            diagnostics.push(strict_simple_finding_diagnostic(
                "JACQUES-POLICY-002",
                Severity::Error,
                detected,
                surface,
            ));
        }
    }
    for _ in comparison.stale {
        diagnostics.push(
            Diagnostic::new(
                "JACQUES-POLICY-003",
                Severity::Error,
                "A strict-simple baseline finding is no longer present in the current surface.",
                Some(SourceLocation::with_path("jacques.yaml", 1, 1)),
            )
            .with_context(
                "/policy/baseline",
                "The reviewed baseline must exactly account for the current narrow detector output.",
                "Regenerate and review the baseline before binding it to this manifest.",
            ),
        );
    }
    diagnostics
}

fn strict_simple_finding_diagnostic(
    code: &str,
    severity: Severity,
    detected: &StrictSimpleDetectedFinding,
    surface: &jacques_types::SurfaceDeclaration,
) -> Diagnostic {
    Diagnostic::new(
        code,
        severity,
        "Direct production import of styled-components is covered by the strict-simple policy.",
        Some(SourceLocation::with_path(
            if surface.path == "." {
                detected.finding.path.clone()
            } else {
                format!("{}/{}", surface.path, detected.finding.path)
            },
            detected.line,
            1,
        )),
    )
    .with_context(
        "/policy/baseline",
        "This first detector applies only to declared JACQUES React surfaces.",
        "Remove the import or update a reviewed canonical baseline binding.",
    )
}

fn strict_simple_baseline_diagnostic() -> Diagnostic {
    Diagnostic::new(
        "JACQUES-POLICY-001",
        Severity::Error,
        "The strict-simple baseline binding cannot be safely verified.",
        Some(SourceLocation::with_path("jacques.yaml", 1, 1)),
    )
    .with_context(
        "/policy/baseline",
        "Baseline bytes, digest, canonical form, and declared surface identity must all verify before findings are classified.",
        "Restore the exact reviewed canonical baseline and its manifest digest binding.",
    )
}

fn valid_runtime_fixture_declaration(surface: &jacques_types::SurfaceDeclaration) -> bool {
    match runtime_fixture_name(surface) {
        None => true,
        Some("react-vite-ssr-hydration") => {
            surface.adapter.id == "jacques/react-css-modules"
                && surface.path == "fixtures/react-vite-bindings"
        }
        Some("vue-vite-ssr-hydration") => {
            surface.adapter.id == "jacques/vue" && surface.path == "fixtures/vue-css-modules"
        }
        Some("solid-vite-ssr-hydration") => {
            surface.adapter.id == "jacques/solid" && surface.path == "fixtures/solid-css-modules"
        }
        Some("svelte-vite-ssr-hydration") => {
            surface.adapter.id == "jacques/svelte" && surface.path == "fixtures/svelte-css-modules"
        }
        Some(_) => false,
    }
}

fn ui_check_diagnostic(code: &str, message: &str) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        "/tier",
        "The UI tier is limited to bounded static adapter inspection and cannot skip a declared surface.",
        "Use a supported static web adapter and a safe, bounded local source tree.",
    )
}

fn ui_unsupported_adapter_diagnostic(surface_index: usize) -> Diagnostic {
    Diagnostic::new(
        "JACQUES-CHECK-004",
        Severity::Error,
        "Declared surface adapter is not supported by the in-process UI tier.",
        Some(SourceLocation::with_path("jacques.yaml", 1, 1)),
    )
    .with_context(
        format!("/surfaces/{surface_index}/adapter/id"),
        "The UI tier is limited to bounded static adapter inspection and cannot skip a declared surface.",
        "Use a supported static web adapter and a safe, bounded local source tree.",
    )
}

/// Refuse a statically dispatched adapter before capturing its source tree.
///
/// This is intentionally a closed map: it neither consults dependency metadata
/// nor expands static support to newly declared adapters.
fn ui_static_adapter_version_diagnostic(
    surface_index: usize,
    surface: &jacques_types::SurfaceDeclaration,
) -> Option<Diagnostic> {
    let compiled_version = match surface.adapter.id.as_str() {
        "jacques/react" | "jacques/react-css-modules" => REACT_ADAPTER_VERSION,
        "jacques/vue" | "jacques/solid" | "jacques/svelte" => WEB_ADAPTER_VERSION,
        "jacques/tauri" => TAURI_ADAPTER_VERSION,
        _ => return None,
    };
    let valid = VersionReq::parse(&surface.adapter.version)
        .ok()
        .and_then(|requirement| {
            Version::parse(compiled_version)
                .ok()
                .map(|version| requirement.matches(&version))
        })
        .unwrap_or(false);
    (!valid).then(|| {
        Diagnostic::new(
            "JACQUES-CHECK-009",
            Severity::Error,
            "Declared static surface adapter version requirement is invalid or not satisfied by the compiled JACQUES adapter.",
            Some(SourceLocation::with_path("jacques.yaml", 1, 1)),
        )
        .with_context(
            format!("/surfaces/{surface_index}/adapter/version"),
            "The UI tier validates declared static adapter versions before capturing a source snapshot.",
            "Declare a valid semver requirement satisfied by the compiled static adapter.",
        )
    })
}

fn ui_adapter_diagnostic(code: &str, message: String) -> Diagnostic {
    Diagnostic::new(code, Severity::Error, message, None).with_context(
        "/surfaces",
        "The adapter was evaluated from an in-process immutable source snapshot only.",
        "Correct the declared surface structure or generated output ownership before rerunning the UI tier.",
    )
}

fn print_check_plan(plan: &CheckPlan, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string(plan).expect("check plans are serializable")
        );
        return;
    }
    if !plan.is_valid() {
        print_report(&plan.report());
        return;
    }
    println!("{} check plan:", check_tier_name(plan.tier));
    for check in &plan.checks {
        let reasons = check
            .reasons
            .iter()
            .map(|reason| serde_json::to_string(reason).expect("check reasons are serializable"))
            .collect::<Vec<_>>()
            .join(", ");
        println!("  {} ({reasons})", check.id.as_str());
    }
}

fn print_check_run(result: &FastCheckRun, json: bool) {
    if json {
        let checks = result
            .checks
            .iter()
            .map(|check| {
                serde_json::json!({
                    "id": check.id,
                    "status": check.status.as_str(),
                    "blockedBy": check.blocked_by,
                    "diagnostics": check.diagnostics,
                    "evidence": check.evidence,
                })
            })
            .collect::<Vec<_>>();
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "schemaVersion": "jacques-check-run/v2",
                "plan": result.plan,
                "checks": checks,
                "diagnostics": result.report.diagnostics(),
            }))
            .expect("check run results are serializable")
        );
        return;
    }
    if !result.report.is_valid() {
        print_report(&result.report);
        return;
    }
    println!("{} check passed", check_tier_name(result.plan.tier));
}

const fn check_tier_name(tier: CheckTier) -> &'static str {
    match tier {
        CheckTier::Fast => "fast",
        CheckTier::Ui => "ui",
        CheckTier::Compatibility => "compatibility",
        CheckTier::Release => "release",
    }
}

fn harness_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("harness requires 'detect', 'inspect', or 'integrate'".to_owned());
    };
    match command {
        "detect" => harness_detect_command(&arguments[1..]),
        "inspect" => harness_inspect_command(&arguments[1..]),
        "integrate" => harness_integrate_command(&arguments[1..]),
        unknown => Err(format!("unknown harness command '{unknown}'")),
    }
}

fn harness_detect_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, json) = parse_harness_read_options(arguments)?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let detection = detect_harness(&workspace).map_err(|error| error.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&detection).expect("harness detection serializes")
        );
    } else if detection.no_harness {
        println!("harness: none");
    } else {
        for target in &detection.detected_harnesses {
            println!("harness: {target:?}");
        }
        for artifact in &detection.artifacts {
            println!("{:?}\t{}", artifact.kind, artifact.location);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn harness_inspect_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, json) = parse_harness_read_options(arguments)?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let detection = detect_harness(&workspace).map_err(|error| error.to_string())?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&detection).expect("harness inspection serializes")
        );
    } else {
        println!("workspace: .");
        println!("no harness: {}", detection.no_harness);
        println!("artifacts:");
        for artifact in &detection.artifacts {
            let detail = artifact
                .detail
                .as_deref()
                .map_or(String::new(), |value| format!(" ({value})"));
            println!("- {:?}: {}{detail}", artifact.kind, artifact.location);
        }
        println!("unavailable:");
        for source in &detection.unavailable_sources {
            println!("- {source}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn harness_integrate_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_harness_integrate_options(arguments)?;
    if options.target != "codex" {
        return Err("harness integrate supports only --target codex in this slice".to_owned());
    }
    if options.dry_run == options.write {
        return Err("harness integrate requires exactly one of --dry-run or --write".to_owned());
    }
    let workspace = load_workspace(&options.workspace).map_err(|error| error.to_string())?;
    if options.write {
        let expected_revision = options.expected_revision.ok_or(
            "harness integrate --write requires --expected-revision from a fresh dry-run plan",
        )?;
        let result = apply_codex_harness_integration(&workspace, &expected_revision)
            .map_err(|error| error.to_string())?;
        if options.json {
            println!(
                "{}",
                serde_json::to_string_pretty(&result).expect("harness apply result serializes")
            );
        } else {
            println!("{}: {:?}", result.target_path, result.outcome);
        }
        return Ok(ExitCode::SUCCESS);
    }
    let plan = plan_codex_harness_integration(&workspace).map_err(|error| error.to_string())?;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&plan).expect("harness integration plan serializes")
        );
    } else if plan.patches.is_empty() {
        println!("dry run: no missing JACQUES pointers");
    } else {
        println!("dry run: proposed patches (not applied)");
        for patch in &plan.patches {
            print!("{}", patch.patch);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn parse_harness_read_options(arguments: &[String]) -> Result<(String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("--workspace requires a directory")?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected harness argument '{value}'")),
        }
        index += 1;
    }
    Ok((workspace, json))
}

struct HarnessIntegrateOptions {
    workspace: String,
    json: bool,
    target: String,
    dry_run: bool,
    write: bool,
    expected_revision: Option<String>,
}

fn parse_harness_integrate_options(
    arguments: &[String],
) -> Result<HarnessIntegrateOptions, String> {
    let mut workspace = ".".to_owned();
    let mut json = false;
    let mut target = None;
    let mut dry_run = false;
    let mut write = false;
    let mut expected_revision = None;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("--workspace requires a directory")?,
                );
            }
            "--target" => {
                index += 1;
                target = Some(
                    arguments
                        .get(index)
                        .ok_or("--target requires a harness target")?
                        .clone(),
                );
            }
            "--dry-run" => dry_run = true,
            "--write" => write = true,
            "--expected-revision" => {
                index += 1;
                expected_revision = Some(
                    arguments
                        .get(index)
                        .ok_or("--expected-revision requires a revision digest")?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected harness argument '{value}'")),
        }
        index += 1;
    }
    Ok(HarnessIntegrateOptions {
        workspace,
        json,
        target: target.unwrap_or_else(|| "codex".to_owned()),
        dry_run,
        write,
        expected_revision,
    })
}

fn inspect_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [path] = arguments else {
        return Err("inspect requires exactly one DESIGN.md path".to_owned());
    };
    let markdown = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let inspection = inspect_design_markdown(&markdown);
    println!(
        "title: {}",
        inspection.title.as_deref().unwrap_or("(missing)")
    );
    println!("sections:");
    for section in inspection.sections() {
        println!("- {section}");
    }
    Ok(ExitCode::SUCCESS)
}

fn skills_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(
            "skills requires 'discover', 'capabilities', 'bindings', or 'resolve'".to_owned(),
        );
    };
    match command {
        "discover" => discover_skills_command(&arguments[1..]),
        "capabilities" => skill_capabilities_command(&arguments[1..]),
        "bindings" => skill_bindings_command(&arguments[1..]),
        "resolve" => resolve_skill_command(&arguments[1..]),
        unknown => Err(format!("unknown skills command '{unknown}'")),
    }
}

fn skill_capabilities_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_skill_options(arguments)?;
    let workspace = load_workspace(&options.workspace).map_err(|error| error.to_string())?;
    let discovery = discover_skills(&workspace, &options.catalogs)?;
    let mut capabilities = std::collections::BTreeMap::<String, Vec<String>>::new();
    for skill in &discovery.skills {
        if let Some(descriptor) = &skill.descriptor {
            for capability in &descriptor.provides {
                let providers = capabilities.entry(capability.clone()).or_default();
                if !providers.contains(&skill.name) {
                    providers.push(skill.name.clone());
                }
            }
        }
    }
    for provider in &discovery.catalog_providers {
        for capability in &provider.provides {
            let providers = capabilities.entry(capability.clone()).or_default();
            if !providers.contains(&provider.name) {
                providers.push(provider.name.clone());
            }
        }
    }
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&capabilities).expect("capabilities serialize")
        );
    } else {
        for (capability, skills) in &capabilities {
            println!("{capability}\t{}", skills.join(","));
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn skill_bindings_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_skill_options(arguments)?;
    let workspace = load_workspace(&options.workspace).map_err(|error| error.to_string())?;
    let discovery = discover_skills(&workspace, &options.catalogs)?;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&discovery.bindings).expect("bindings serialize")
        );
    } else {
        for (capability, binding) in &discovery.bindings {
            println!(
                "{capability}\tprefer={}\tfallback={}",
                binding.prefer.join(","),
                binding.fallback.join(",")
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn discover_skills_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_skill_options(arguments)?;
    let workspace = load_workspace(&options.workspace).map_err(|error| error.to_string())?;
    let discovery = discover_skills(&workspace, &options.catalogs)?;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&discovery).expect("skill discovery serializes")
        );
    } else {
        for skill in &discovery.skills {
            println!("{}\t{}", skill.name, skill.skill_path);
        }
        for provider in &discovery.catalog_providers {
            println!("{}\torigin={}", provider.name, provider.origin);
        }
        for source in &discovery.unavailable_sources {
            eprintln!("unavailable: {source}");
        }
    }
    let valid = discovery.skills.iter().all(|skill| skill.report.is_valid());
    Ok(if valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn resolve_skill_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(capability) = arguments.first() else {
        return Err("skills resolve requires a capability".to_owned());
    };
    let options = parse_resolve_skill_options(&arguments[1..])?;
    let workspace = load_workspace(&options.workspace).map_err(|error| error.to_string())?;
    let catalog_requests = catalog_requests(&options.catalogs)?;
    let resolution = resolve_skill_with_catalogs(
        &workspace,
        capability,
        options.selected.as_deref(),
        &options.host,
        &catalog_requests,
    )
    .map_err(|error| error.to_string())?;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&resolution).expect("skill resolution serializes")
        );
    } else if let Some(selected) = &resolution.selected {
        println!("selected: {selected}");
    } else {
        println!("selected: (none)");
    }
    Ok(if resolution.selected.is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

const REACT_VITE_INPUT_FILES: &[&str] = &[
    "package.json",
    "vite.config.ts",
    "vite.config.js",
    "src/main.tsx",
    "src/main.jsx",
];
const NEXT_BINDINGS_INPUT_FILES: &[&str] = &[
    "app/layout.js",
    "app/layout.jsx",
    "app/layout.ts",
    "app/layout.tsx",
    "next.config.js",
    "next.config.mjs",
    "next.config.ts",
    "package.json",
    "src/app/layout.js",
    "src/app/layout.jsx",
    "src/app/layout.ts",
    "src/app/layout.tsx",
];
const VUE_VITE_INPUT_FILES: &[&str] = &[
    "package.json",
    "vite.config.ts",
    "vite.config.js",
    "src/main.ts",
    "src/main.js",
];
const SOLID_VITE_INPUT_FILES: &[&str] = &[
    "package.json",
    "vite.config.ts",
    "vite.config.js",
    "src/main.tsx",
    "src/main.jsx",
];
const SVELTE_VITE_INPUT_FILES: &[&str] = &[
    "package.json",
    "vite.config.ts",
    "vite.config.js",
    "src/main.ts",
    "src/main.js",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ViteBindingsKind {
    React,
    Vue,
    Solid,
    Svelte,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ViteGeneratedArtifact {
    Bindings,
    DevBridge,
}

impl ViteGeneratedArtifact {
    const fn filename(self) -> &'static str {
        match self {
            Self::Bindings => "jacques.presentation.generated.css",
            Self::DevBridge => GENERATED_VITE_DEV_BRIDGE_FILE,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Bindings => "bindings",
            Self::DevBridge => "dev bridge",
        }
    }

    const fn command_target(self, kind: ViteBindingsKind) -> &'static str {
        match self {
            Self::Bindings => kind.command_target(),
            Self::DevBridge => kind.dev_bridge_command_target(),
        }
    }

    const fn validation_schema(self, kind: ViteBindingsKind) -> &'static str {
        match (self, kind) {
            (Self::Bindings, kind) => kind.validation_schema(),
            (Self::DevBridge, ViteBindingsKind::React) => {
                "jacques-react-vite-dev-bridge-validation/v1"
            }
            (Self::DevBridge, ViteBindingsKind::Vue) => "jacques-vue-vite-dev-bridge-validation/v1",
            (Self::DevBridge, ViteBindingsKind::Solid) => {
                "jacques-solid-vite-dev-bridge-validation/v1"
            }
            (Self::DevBridge, ViteBindingsKind::Svelte) => {
                "jacques-svelte-vite-dev-bridge-validation/v1"
            }
        }
    }
}

/// The present source snapshot plus every fixed input's required file state.
#[derive(Debug)]
struct ViteBindingInputs {
    files: BTreeMap<String, String>,
    inputs: Vec<GeneratedPresentationBindingsInput>,
    digest: String,
}

impl ViteBindingsKind {
    const fn command_target(self) -> &'static str {
        match self {
            Self::React => "react-bindings",
            Self::Vue => "vue-bindings",
            Self::Solid => "solid-bindings",
            Self::Svelte => "svelte-bindings",
        }
    }

    const fn display_name(self) -> &'static str {
        match self {
            Self::React => "React",
            Self::Vue => "Vue",
            Self::Solid => "Solid",
            Self::Svelte => "Svelte",
        }
    }

    const fn adapter_id(self) -> &'static str {
        match self {
            Self::React => REACT_ADAPTER_ID,
            Self::Vue => "jacques/vue",
            Self::Solid => "jacques/solid",
            Self::Svelte => "jacques/svelte",
        }
    }

    const fn adapter_version(self) -> &'static str {
        match self {
            Self::React => REACT_ADAPTER_VERSION,
            Self::Vue | Self::Solid | Self::Svelte => WEB_ADAPTER_VERSION,
        }
    }

    const fn input_files(self) -> &'static [&'static str] {
        match self {
            Self::React => REACT_VITE_INPUT_FILES,
            Self::Vue => VUE_VITE_INPUT_FILES,
            Self::Solid => SOLID_VITE_INPUT_FILES,
            Self::Svelte => SVELTE_VITE_INPUT_FILES,
        }
    }

    const fn validation_schema(self) -> &'static str {
        match self {
            Self::React => "jacques-react-bindings-validation/v1",
            Self::Vue => "jacques-vue-bindings-validation/v1",
            Self::Solid => "jacques-solid-bindings-validation/v1",
            Self::Svelte => "jacques-svelte-bindings-validation/v1",
        }
    }

    const fn dev_bridge_command_target(self) -> &'static str {
        match self {
            Self::React => "react-dev-bridge",
            Self::Vue => "vue-dev-bridge",
            Self::Solid => "solid-dev-bridge",
            Self::Svelte => "svelte-dev-bridge",
        }
    }
}

fn generate_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(target) = arguments.first().map(String::as_str) else {
        return Err("generate requires a supported bindings or dev-bridge target".to_owned());
    };
    match target {
        "next-bindings" => next_bindings_command(&arguments[1..]),
        "react-bindings" => bindings_command(
            ViteBindingsKind::React,
            ViteGeneratedArtifact::Bindings,
            &arguments[1..],
        ),
        "vue-bindings" => bindings_command(
            ViteBindingsKind::Vue,
            ViteGeneratedArtifact::Bindings,
            &arguments[1..],
        ),
        "solid-bindings" => bindings_command(
            ViteBindingsKind::Solid,
            ViteGeneratedArtifact::Bindings,
            &arguments[1..],
        ),
        "svelte-bindings" => bindings_command(
            ViteBindingsKind::Svelte,
            ViteGeneratedArtifact::Bindings,
            &arguments[1..],
        ),
        "react-dev-bridge" => bindings_command(
            ViteBindingsKind::React,
            ViteGeneratedArtifact::DevBridge,
            &arguments[1..],
        ),
        "vue-dev-bridge" => bindings_command(
            ViteBindingsKind::Vue,
            ViteGeneratedArtifact::DevBridge,
            &arguments[1..],
        ),
        "solid-dev-bridge" => bindings_command(
            ViteBindingsKind::Solid,
            ViteGeneratedArtifact::DevBridge,
            &arguments[1..],
        ),
        "svelte-dev-bridge" => bindings_command(
            ViteBindingsKind::Svelte,
            ViteGeneratedArtifact::DevBridge,
            &arguments[1..],
        ),
        unknown => Err(format!("unknown generate target '{unknown}'")),
    }
}

fn bindings_command(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
) -> Result<ExitCode, String> {
    let Some(operation) = arguments.first().map(String::as_str) else {
        return Err(format!(
            "generate {} requires 'plan', 'apply', or 'validate'",
            artifact.command_target(kind)
        ));
    };
    match operation {
        "plan" => bindings_plan_command(kind, artifact, &arguments[1..]),
        "apply" => bindings_apply_command(kind, artifact, &arguments[1..]),
        "validate" => bindings_validate_command(kind, artifact, &arguments[1..]),
        unknown => Err(format!(
            "unknown {} operation '{unknown}'",
            artifact.command_target(kind)
        )),
    }
}

fn next_bindings_command(args: &[String]) -> Result<ExitCode, String> {
    let op = args
        .first()
        .map(String::as_str)
        .ok_or("generate next-bindings requires 'plan', 'apply', or 'validate'")?;
    match op {
        "plan" | "validate" => {
            let (workspace_path, surface_id, json) = parse_bindings_surface_options(
                ViteBindingsKind::React,
                ViteGeneratedArtifact::Bindings,
                &args[1..],
                op,
            )?;
            let workspace = load_workspace(&workspace_path).map_err(|e| e.to_string())?;
            let plan = build_next_bindings_plan(&workspace, &surface_id)?;
            let valid = matches!(&plan.before, FileState::Digest { sha256 } if sha256 == &plan.after_digest);
            if op == "plan" {
                if json {
                    println!("{}", serde_json::to_string(&plan).expect("plan serializes"));
                } else {
                    println!("planned: {}\n- {}", plan.id, plan.target_path);
                }
                Ok(ExitCode::SUCCESS)
            } else {
                if json {
                    println!(
                        "{}",
                        serde_json::json!({"schemaVersion":"jacques-next-bindings-validation/v1","surfaceId":surface_id,"targetPath":plan.target_path,"expectedDigest":plan.after_digest,"actual":plan.before,"valid":valid})
                    );
                } else if valid {
                    println!("valid");
                } else {
                    println!("stale: {}", plan.target_path);
                }
                Ok(if valid {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::from(1)
                })
            }
        }
        "apply" => {
            let (workspace_path, plan_file, json) = parse_bindings_apply_options(
                ViteBindingsKind::React,
                ViteGeneratedArtifact::Bindings,
                &args[1..],
            )?;
            let plan: GeneratedPresentationBindingsPlan =
                serde_json::from_str(&fs::read_to_string(plan_file).map_err(|e| e.to_string())?)
                    .map_err(|e| format!("Next.js bindings plan file is not valid JSON: {e}"))?;
            let workspace = load_workspace(&workspace_path).map_err(|e| e.to_string())?;
            let expected = build_next_bindings_plan(&workspace, &plan.surface_id)?;
            ensure_bindings_plan_matches_current_inputs(ViteBindingsKind::React, &plan, &expected)?;
            validate_generated_presentation_bindings_plan(&workspace, &plan)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            let result = apply_generated_presentation_bindings(&workspace, &plan)
                .map_err(|e| format!("{}: {}", e.code, e.message))?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string(&result).expect("apply serializes")
                );
            } else {
                println!(
                    "applied: {}\n- {}",
                    match result.outcome {
                        GeneratedPresentationBindingsApplyOutcome::Changed => "changed",
                        GeneratedPresentationBindingsApplyOutcome::Unchanged => "unchanged",
                    },
                    result.target_path
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("unknown next-bindings operation '{other}'")),
    }
}

fn bindings_plan_command(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
) -> Result<ExitCode, String> {
    let (workspace_path, surface_id, json) =
        parse_bindings_surface_options(kind, artifact, arguments, "plan")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let plan = build_vite_bindings_plan(&workspace, &surface_id, kind, artifact)?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&plan).expect("generated binding plan serializes")
        );
    } else {
        println!("planned: {}", plan.id);
        println!("- {}", plan.target_path);
    }
    Ok(ExitCode::SUCCESS)
}

fn bindings_apply_command(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
) -> Result<ExitCode, String> {
    let (workspace_path, plan_file, json) =
        parse_bindings_apply_options(kind, artifact, arguments)?;
    let source = fs::read_to_string(plan_file).map_err(|error| error.to_string())?;
    let plan =
        serde_json::from_str::<GeneratedPresentationBindingsPlan>(&source).map_err(|error| {
            format!(
                "{} bindings plan file is not valid JSON: {error}",
                kind.display_name()
            )
        })?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let expected = build_vite_bindings_plan(&workspace, &plan.surface_id, kind, artifact)?;
    ensure_bindings_plan_matches_current_inputs(kind, &plan, &expected)?;
    validate_generated_presentation_bindings_plan(&workspace, &plan)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let result = if artifact == ViteGeneratedArtifact::DevBridge {
        apply_generated_presentation_bindings_with_revalidation(&workspace, &plan, || {
            let rebuilt = build_vite_bindings_plan(&workspace, &plan.surface_id, kind, artifact)?;
            ensure_bindings_plan_matches_current_inputs(kind, &plan, &rebuilt)
        })
    } else {
        apply_generated_presentation_bindings(&workspace, &plan)
    }
    .map_err(|error| format!("{}: {}", error.code, error.message))?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("generated binding apply result serializes")
        );
    } else {
        println!(
            "applied: {}",
            match result.outcome {
                GeneratedPresentationBindingsApplyOutcome::Changed => "changed",
                GeneratedPresentationBindingsApplyOutcome::Unchanged => "unchanged",
            }
        );
        println!("- {}", result.target_path);
    }
    Ok(ExitCode::SUCCESS)
}

fn bindings_validate_command(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
) -> Result<ExitCode, String> {
    let (workspace_path, surface_id, json) =
        parse_bindings_surface_options(kind, artifact, arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let plan = build_vite_bindings_plan(&workspace, &surface_id, kind, artifact)?;
    let valid = matches!(
        &plan.before,
        FileState::Digest { sha256 } if sha256 == &plan.after_digest
    );
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "schemaVersion": artifact.validation_schema(kind),
                "surfaceId": surface_id,
                "targetPath": plan.target_path,
                "expectedDigest": plan.after_digest,
                "actual": plan.before,
                "valid": valid,
            }))
            .expect("generated binding validation serializes")
        );
    } else if valid {
        println!("valid");
    } else {
        println!("stale: {}", plan.target_path);
    }
    Ok(if valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_bindings_surface_options(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
    operation: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut surface = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("--workspace may be specified only once".to_owned());
                }
                index += 1;
                workspace = Some(
                    arguments
                        .get(index)
                        .ok_or("--workspace requires a directory")?
                        .clone(),
                );
            }
            "--surface" => {
                if surface.is_some() {
                    return Err("--surface may be specified only once".to_owned());
                }
                index += 1;
                surface = Some(
                    arguments
                        .get(index)
                        .ok_or("--surface requires a declared surface id")?
                        .clone(),
                );
            }
            "--json" if json => return Err("--json may be specified only once".to_owned()),
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected generate {} {operation} argument '{value}'",
                    artifact.command_target(kind)
                ));
            }
        }
        index += 1;
    }
    Ok((
        workspace.unwrap_or_else(|| ".".to_owned()),
        surface.ok_or_else(|| {
            format!(
                "generate {} {operation} requires --surface <declared-id>",
                artifact.command_target(kind)
            )
        })?,
        json,
    ))
}

fn parse_bindings_apply_options(
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
    arguments: &[String],
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut plan_file = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("--workspace may be specified only once".to_owned());
                }
                index += 1;
                workspace = Some(
                    arguments
                        .get(index)
                        .ok_or("--workspace requires a directory")?
                        .clone(),
                );
            }
            "--plan-file" => {
                if plan_file.is_some() {
                    return Err("--plan-file may be specified only once".to_owned());
                }
                index += 1;
                plan_file = Some(
                    arguments
                        .get(index)
                        .ok_or("--plan-file requires generated binding plan JSON")?
                        .clone(),
                );
            }
            "--json" if json => return Err("--json may be specified only once".to_owned()),
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected generate {} apply argument '{value}'",
                    artifact.command_target(kind)
                ));
            }
        }
        index += 1;
    }
    Ok((
        workspace.unwrap_or_else(|| ".".to_owned()),
        plan_file.ok_or_else(|| {
            format!(
                "generate {} apply requires --plan-file <generated-bindings-plan.json>",
                artifact.command_target(kind)
            )
        })?,
        json,
    ))
}

#[allow(clippy::too_many_lines)] // The four adapter/artifact combinations are one closed planner.
fn build_vite_bindings_plan(
    workspace: &Workspace,
    surface_id: &str,
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
) -> Result<GeneratedPresentationBindingsPlan, String> {
    let manifest = workspace
        .manifest()
        .filter(|_| workspace.manifest_validation.is_valid())
        .ok_or("jacques.yaml must be valid before generated bindings can be planned")?;
    let surface = manifest
        .surfaces
        .iter()
        .find(|surface| surface.id == surface_id)
        .ok_or_else(|| format!("surface '{surface_id}' is not declared by jacques.yaml"))?;
    if surface.adapter.id != kind.adapter_id() {
        return Err(format!(
            "surface '{surface_id}' declares adapter '{}'; this command supports only '{}'",
            surface.adapter.id,
            kind.adapter_id()
        ));
    }
    ensure_vite_adapter_version(kind, &surface.adapter.version)?;
    let ViteBindingInputs {
        files,
        inputs,
        digest: input_digest,
    } = read_vite_input_files(workspace, &surface.path, kind, artifact)?;
    let registry_document = read_presentation_registry(workspace)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "generate {} requires design.registry",
                kind.command_target()
            )
        })?;
    let registry_validation = validate_presentation_registry_yaml(&registry_document.source);
    let registry = registry_validation.registry.ok_or_else(|| {
        "the declared presentation registry is invalid; run `jacques registry validate` first"
            .to_owned()
    })?;
    let (artifact_path, css) = match (kind, artifact) {
        (ViteBindingsKind::React, ViteGeneratedArtifact::DevBridge) => {
            let snapshot = ReactWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let artifact = plan_react_vite_dev_bridge(&snapshot, &registry)
                .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
        (ViteBindingsKind::React, ViteGeneratedArtifact::Bindings) => {
            let snapshot = ReactWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let artifact = plan_vite_presentation_bindings(&snapshot, &registry)
                .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
        (ViteBindingsKind::Vue, ViteGeneratedArtifact::Bindings) => {
            let snapshot = WebWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let artifact =
                plan_web_vite_presentation_bindings(&snapshot, WebFramework::Vue, &registry)
                    .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
        (ViteBindingsKind::Solid, ViteGeneratedArtifact::Bindings) => {
            let snapshot = WebWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let artifact =
                plan_web_vite_presentation_bindings(&snapshot, WebFramework::Solid, &registry)
                    .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
        (ViteBindingsKind::Svelte, ViteGeneratedArtifact::Bindings) => {
            let snapshot = WebWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let artifact =
                plan_web_vite_presentation_bindings(&snapshot, WebFramework::Svelte, &registry)
                    .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
        (kind, ViteGeneratedArtifact::DevBridge) => {
            let snapshot = WebWorkspaceSnapshot::new(files).map_err(|error| error.to_string())?;
            let framework = match kind {
                ViteBindingsKind::Vue => WebFramework::Vue,
                ViteBindingsKind::Solid => WebFramework::Solid,
                ViteBindingsKind::Svelte => WebFramework::Svelte,
                ViteBindingsKind::React => unreachable!(),
            };
            let artifact = plan_web_vite_dev_bridge(&snapshot, framework, &registry)
                .map_err(|error| error.to_string())?;
            (artifact.path.as_str().to_owned(), artifact.contents)
        }
    };
    let plan = plan_generated_presentation_bindings(
        workspace,
        &GeneratedPresentationBindingsRequest {
            surface_id: surface.id.clone(),
            adapter_id: surface.adapter.id.clone(),
            adapter_version: surface.adapter.version.clone(),
            registry_digest: content_digest(registry_document.source.as_bytes()),
            input_digest,
            inputs,
            target_filename: artifact.filename().to_owned(),
            css,
        },
    )
    .map_err(|error| format!("{}: {}", error.code, error.message))?;
    let expected_target = if surface.path == "." {
        artifact_path
    } else {
        format!("{}/{}", surface.path, artifact_path)
    };
    if plan.target_path != expected_target {
        return Err(format!(
            "surface '{surface_id}' must declare generated root '{}', matching the {}/Vite {} target",
            expected_target
                .rsplit_once('/')
                .map_or("", |(parent, _)| parent),
            kind.display_name(),
            artifact.label()
        ));
    }
    Ok(plan)
}

fn build_next_bindings_plan(
    workspace: &Workspace,
    surface_id: &str,
) -> Result<GeneratedPresentationBindingsPlan, String> {
    let manifest = workspace
        .manifest()
        .filter(|_| workspace.manifest_validation.is_valid())
        .ok_or("jacques.yaml must be valid before generated bindings can be planned")?;
    let surface = manifest
        .surfaces
        .iter()
        .find(|s| s.id == surface_id)
        .ok_or_else(|| format!("surface '{surface_id}' is not declared by jacques.yaml"))?;
    if surface.adapter.id != REACT_ADAPTER_ID {
        return Err(format!(
            "surface '{surface_id}' declares adapter '{}'; next-bindings supports only '{}'",
            surface.adapter.id, REACT_ADAPTER_ID
        ));
    }
    ensure_vite_adapter_version(ViteBindingsKind::React, &surface.adapter.version)?;
    let (surface_root, canonical_surface) =
        validated_vite_surface_root(workspace, &surface.path, ViteBindingsKind::React)?;
    let mut files = BTreeMap::new();
    for relative in NEXT_BINDINGS_INPUT_FILES {
        if let Some(source) = read_vite_input_file(
            &surface_root,
            &canonical_surface,
            relative,
            ViteBindingsKind::React,
        )? {
            files.insert((*relative).to_owned(), source);
        }
    }
    let inputs = NEXT_BINDINGS_INPUT_FILES
        .iter()
        .map(|relative| {
            let path = if surface.path == "." {
                (*relative).to_owned()
            } else {
                format!("{}/{}", surface.path, relative)
            };
            let state =
                files
                    .get(*relative)
                    .map_or(FileState::Absent, |source| FileState::Digest {
                        sha256: content_digest(source.as_bytes()),
                    });
            GeneratedPresentationBindingsInput { path, state }
        })
        .collect::<Vec<_>>();
    let input_digest =
        content_digest(&serde_json::to_vec(&inputs).expect("Next input states serialize"));
    let registry_document = read_presentation_registry(workspace)
        .map_err(|e| e.to_string())?
        .ok_or("generate next-bindings requires design.registry")?;
    let registry = validate_presentation_registry_yaml(&registry_document.source)
        .registry
        .ok_or(
            "the declared presentation registry is invalid; run `jacques registry validate` first",
        )?;
    let snapshot = ReactWorkspaceSnapshot::new(files).map_err(|e| e.to_string())?;
    let artifact =
        plan_next_presentation_bindings(&snapshot, &registry).map_err(|e| e.to_string())?;
    let plan = plan_generated_presentation_bindings(
        workspace,
        &GeneratedPresentationBindingsRequest {
            surface_id: surface.id.clone(),
            adapter_id: surface.adapter.id.clone(),
            adapter_version: surface.adapter.version.clone(),
            registry_digest: content_digest(registry_document.source.as_bytes()),
            input_digest,
            inputs,
            target_filename: "jacques.presentation.generated.css".to_owned(),
            css: artifact.contents,
        },
    )
    .map_err(|e| format!("{}: {}", e.code, e.message))?;
    let expected = if surface.path == "." {
        artifact.path.as_str().to_owned()
    } else {
        format!("{}/{}", surface.path, artifact.path)
    };
    if plan.target_path != expected {
        return Err(format!(
            "surface '{surface_id}' must declare generated root matching the Next.js app layout target '{expected}'"
        ));
    }
    Ok(plan)
}

fn ensure_vite_adapter_version(kind: ViteBindingsKind, requirement: &str) -> Result<(), String> {
    let requirement = VersionReq::parse(requirement).map_err(|error| {
        format!(
            "{} surface adapter version requirement '{requirement}' is invalid: {error}",
            kind.display_name()
        )
    })?;
    let actual = Version::parse(kind.adapter_version())
        .expect("the compiled Vite adapter version must be valid semver");
    if requirement.matches(&actual) {
        Ok(())
    } else {
        Err(format!(
            "{} surface requires adapter version '{requirement}', but this JACQUES binary provides '{}'",
            kind.display_name(),
            kind.adapter_version()
        ))
    }
}

fn read_vite_input_files(
    workspace: &Workspace,
    surface_path: &str,
    kind: ViteBindingsKind,
    artifact: ViteGeneratedArtifact,
) -> Result<ViteBindingInputs, String> {
    let (surface_root, canonical_surface) =
        validated_vite_surface_root(workspace, surface_path, kind)?;
    let mut files = BTreeMap::new();
    for relative_path in kind.input_files() {
        if let Some(source) =
            read_vite_input_file(&surface_root, &canonical_surface, relative_path, kind)?
        {
            files.insert((*relative_path).to_owned(), source);
        }
    }
    if artifact == ViteGeneratedArtifact::DevBridge {
        for (relative_path, source) in
            read_vite_component_sources(&surface_root, &canonical_surface, kind)?
        {
            files.insert(relative_path, source);
        }
    }
    let mut states = BTreeMap::new();
    for relative_path in kind.input_files() {
        let path = if surface_path == "." {
            (*relative_path).to_owned()
        } else {
            format!("{surface_path}/{relative_path}")
        };
        let state = files
            .get(*relative_path)
            .map_or(FileState::Absent, |source| FileState::Digest {
                sha256: content_digest(source.as_bytes()),
            });
        states.insert(path, state);
    }
    if artifact == ViteGeneratedArtifact::DevBridge {
        for (relative_path, source) in &files {
            if !kind.input_files().contains(&relative_path.as_str()) {
                let path = if surface_path == "." {
                    relative_path.clone()
                } else {
                    format!("{surface_path}/{relative_path}")
                };
                states.insert(
                    path,
                    FileState::Digest {
                        sha256: content_digest(source.as_bytes()),
                    },
                );
            }
        }
    }
    let inputs = states
        .into_iter()
        .map(|(path, state)| GeneratedPresentationBindingsInput { path, state })
        .collect::<Vec<_>>();
    let digest =
        content_digest(&serde_json::to_vec(&inputs).expect("bounded Vite input states serialize"));
    Ok(ViteBindingInputs {
        files,
        inputs,
        digest,
    })
}

fn read_vite_component_sources(
    surface_root: &Path,
    canonical_surface: &Path,
    kind: ViteBindingsKind,
) -> Result<Vec<(String, String)>, String> {
    let mut sources = Vec::new();
    let mut budget = ViteComponentSourceBudget::default();
    read_vite_component_sources_at(
        surface_root,
        canonical_surface,
        Path::new("src"),
        kind,
        &mut sources,
        &mut budget,
    )?;
    sources.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(sources)
}

const MAX_VITE_COMPONENT_TREE_ENTRIES: usize = 512;
const MAX_VITE_COMPONENT_DIRECTORIES: usize = 64;
const MAX_VITE_COMPONENT_DEPTH: usize = 16;
const MAX_VITE_COMPONENT_SOURCES: usize = 256;
const MAX_VITE_COMPONENT_SOURCE_BYTES: u64 = 256 * 1024;
const MAX_VITE_COMPONENT_TOTAL_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Default)]
struct ViteComponentSourceBudget {
    entries: usize,
    directories: usize,
    sources: usize,
    bytes: u64,
}

fn read_vite_component_sources_at(
    surface_root: &Path,
    canonical_surface: &Path,
    relative: &Path,
    kind: ViteBindingsKind,
    sources: &mut Vec<(String, String)>,
    budget: &mut ViteComponentSourceBudget,
) -> Result<(), String> {
    if relative.components().count() > MAX_VITE_COMPONENT_DEPTH {
        return Err("Vite component source tree exceeds the maximum depth".to_owned());
    }
    let directory = surface_root.join(relative);
    let metadata = match fs::symlink_metadata(&directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.to_string()),
    };
    if metadata.file_type().is_symlink() || !metadata.file_type().is_dir() {
        return Err(format!(
            "{}/Vite component source directory '{}' must be a regular directory",
            kind.display_name(),
            relative.display()
        ));
    }
    budget.directories += 1;
    if budget.directories > MAX_VITE_COMPONENT_DIRECTORIES {
        return Err("Vite component source tree exceeds the maximum directory count".to_owned());
    }
    for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name();
        let name = name
            .to_str()
            .ok_or("Vite component source name must be UTF-8")?;
        let child_relative = relative.join(name);
        budget.entries += 1;
        if budget.entries > MAX_VITE_COMPONENT_TREE_ENTRIES {
            return Err("Vite component source tree exceeds the maximum entry count".to_owned());
        }
        let metadata = fs::symlink_metadata(entry.path()).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err(format!(
                "{}/Vite component source '{}' must not be a symbolic link",
                kind.display_name(),
                child_relative.display()
            ));
        }
        if metadata.file_type().is_dir() {
            read_vite_component_sources_at(
                surface_root,
                canonical_surface,
                &child_relative,
                kind,
                sources,
                budget,
            )?;
        } else if !metadata.file_type().is_file() {
            return Err(format!(
                "{}/Vite component source '{}' must be a regular file or directory",
                kind.display_name(),
                child_relative.display()
            ));
        } else if vite_component_extension(kind, child_relative.to_str().unwrap_or_default()) {
            budget.sources += 1;
            if budget.sources > MAX_VITE_COMPONENT_SOURCES {
                return Err(
                    "Vite component source tree exceeds the maximum source count".to_owned(),
                );
            }
            let canonical = fs::canonicalize(entry.path()).map_err(|error| error.to_string())?;
            if !canonical.starts_with(canonical_surface) {
                return Err(format!(
                    "{}/Vite component source '{}' resolves outside its declared surface",
                    kind.display_name(),
                    child_relative.display()
                ));
            }
            let source = read_bounded_vite_component_source(&canonical, budget)?;
            sources.push((child_relative.to_string_lossy().into_owned(), source));
        }
    }
    Ok(())
}

fn read_bounded_vite_component_source(
    path: &Path,
    budget: &mut ViteComponentSourceBudget,
) -> Result<String, String> {
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_VITE_COMPONENT_SOURCE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_VITE_COMPONENT_SOURCE_BYTES
        || budget.bytes.saturating_add(bytes.len() as u64) > MAX_VITE_COMPONENT_TOTAL_BYTES
    {
        return Err("Vite component source tree exceeds the source-byte limit".to_owned());
    }
    let source = String::from_utf8(bytes).map_err(|_| "Vite component source must be UTF-8")?;
    budget.bytes += source.len() as u64;
    Ok(source)
}

fn vite_component_extension(kind: ViteBindingsKind, path: &str) -> bool {
    let extension = Path::new(path).extension().and_then(|value| value.to_str());
    match kind {
        ViteBindingsKind::React | ViteBindingsKind::Solid => {
            matches!(extension, Some("tsx" | "jsx"))
        }
        ViteBindingsKind::Vue => extension == Some("vue"),
        ViteBindingsKind::Svelte => extension == Some("svelte"),
    }
}

fn validated_vite_surface_root(
    workspace: &Workspace,
    surface_path: &str,
    kind: ViteBindingsKind,
) -> Result<(std::path::PathBuf, std::path::PathBuf), String> {
    let workspace_root = fs::canonicalize(&workspace.root).map_err(|error| error.to_string())?;
    let surface_root = workspace.root.join(surface_path);
    let surface_metadata = fs::symlink_metadata(&surface_root).map_err(|error| {
        format!(
            "declared {} surface '{surface_path}' could not be inspected: {error}",
            kind.display_name()
        )
    })?;
    if surface_metadata.file_type().is_symlink() || !surface_metadata.file_type().is_dir() {
        return Err(format!(
            "declared {} surface '{surface_path}' must be a regular in-workspace directory",
            kind.display_name()
        ));
    }
    let canonical_surface = fs::canonicalize(&surface_root).map_err(|error| error.to_string())?;
    if !canonical_surface.starts_with(&workspace_root) {
        return Err(format!(
            "declared {} surface '{surface_path}' resolves outside the workspace",
            kind.display_name()
        ));
    }
    Ok((surface_root, canonical_surface))
}

fn read_vite_input_file(
    surface_root: &Path,
    canonical_surface: &Path,
    relative_path: &str,
    kind: ViteBindingsKind,
) -> Result<Option<String>, String> {
    if let Some(parent) = Path::new(relative_path).parent() {
        let mut directory = surface_root.to_owned();
        for segment in parent.components() {
            directory.push(segment.as_os_str());
            match fs::symlink_metadata(&directory) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(format!(
                        "{}/Vite input parent '{}' must not be a symbolic link",
                        kind.display_name(),
                        directory.display()
                    ));
                }
                Ok(metadata) if metadata.file_type().is_dir() => {}
                Ok(_) => {
                    return Err(format!(
                        "{}/Vite input parent '{}' must be a directory",
                        kind.display_name(),
                        directory.display()
                    ));
                }
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(error.to_string()),
            }
        }
    }
    let candidate = surface_root.join(relative_path);
    match fs::symlink_metadata(&candidate) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!(
            "{}/Vite input '{relative_path}' must not be a symbolic link",
            kind.display_name()
        )),
        Ok(metadata) if !metadata.file_type().is_file() => Err(format!(
            "{}/Vite input '{relative_path}' must be a regular file",
            kind.display_name()
        )),
        Ok(_) => {
            let canonical = fs::canonicalize(&candidate).map_err(|error| error.to_string())?;
            if !canonical.starts_with(canonical_surface) {
                return Err(format!(
                    "{}/Vite input '{relative_path}' resolves outside its declared surface",
                    kind.display_name()
                ));
            }
            fs::read_to_string(canonical)
                .map(Some)
                .map_err(|error| error.to_string())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

fn ensure_bindings_plan_matches_current_inputs(
    kind: ViteBindingsKind,
    supplied: &GeneratedPresentationBindingsPlan,
    expected: &GeneratedPresentationBindingsPlan,
) -> Result<(), String> {
    let same_authority = supplied.schema_version == expected.schema_version
        && supplied.manifest_digest == expected.manifest_digest
        && supplied.registry_digest == expected.registry_digest
        && supplied.input_digest == expected.input_digest
        && supplied.inputs == expected.inputs
        && supplied.surface_id == expected.surface_id
        && supplied.adapter_id == expected.adapter_id
        && supplied.adapter_version == expected.adapter_version
        && supplied.generated_root == expected.generated_root
        && supplied.target_path == expected.target_path
        && supplied.css == expected.css
        && supplied.after_digest == expected.after_digest;
    if !same_authority {
        return Err(format!(
            "generated bindings plan no longer matches the current {}/Vite, registry, or manifest inputs",
            kind.display_name()
        ));
    }
    let current_is_expected_output = matches!(
        &expected.before,
        FileState::Digest { sha256 } if sha256 == &supplied.after_digest
    );
    if supplied.before != expected.before && !current_is_expected_output {
        return Err(
            "generated bindings plan target precondition no longer matches the current target"
                .to_owned(),
        );
    }
    Ok(())
}

struct SkillOptions {
    workspace: String,
    json: bool,
    catalogs: Vec<String>,
}

struct ResolveSkillOptions {
    workspace: String,
    json: bool,
    selected: Option<String>,
    host: String,
    catalogs: Vec<String>,
}

fn parse_skill_options(arguments: &[String]) -> Result<SkillOptions, String> {
    let mut options = SkillOptions {
        workspace: ".".to_owned(),
        json: false,
        catalogs: Vec::new(),
    };
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                options.workspace.clone_from(required_skill_option_value(
                    arguments,
                    &mut index,
                    "--workspace",
                    "a directory",
                )?);
            }
            "--provider-catalog" => {
                options.catalogs.push(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--provider-catalog",
                        "a catalog path",
                    )?
                    .clone(),
                );
            }
            "--json" => options.json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected skills argument '{value}'")),
        }
        index += 1;
    }
    Ok(options)
}

fn parse_resolve_skill_options(arguments: &[String]) -> Result<ResolveSkillOptions, String> {
    let mut options = ResolveSkillOptions {
        workspace: ".".to_owned(),
        json: false,
        selected: None,
        host: "codex".to_owned(),
        catalogs: Vec::new(),
    };
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                options.workspace.clone_from(required_skill_option_value(
                    arguments,
                    &mut index,
                    "--workspace",
                    "a directory",
                )?);
            }
            "--skill" => {
                options.selected = Some(
                    required_skill_option_value(arguments, &mut index, "--skill", "a skill name")?
                        .clone(),
                );
            }
            "--host" => {
                options.host.clone_from(required_skill_option_value(
                    arguments,
                    &mut index,
                    "--host",
                    "a host name",
                )?);
            }
            "--provider-catalog" => {
                options.catalogs.push(
                    required_skill_option_value(
                        arguments,
                        &mut index,
                        "--provider-catalog",
                        "a catalog path",
                    )?
                    .clone(),
                );
            }
            "--json" => options.json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected skills argument '{value}'")),
        }
        index += 1;
    }
    Ok(options)
}

fn required_skill_option_value<'a>(
    arguments: &'a [String],
    index: &mut usize,
    option: &str,
    label: &str,
) -> Result<&'a String, String> {
    *index += 1;
    let value = arguments
        .get(*index)
        .filter(|value| !value.starts_with('-'))
        .ok_or_else(|| format!("{option} requires {label}"))?;
    Ok(value)
}

fn catalog_requests(paths: &[String]) -> Result<Vec<SkillProviderCatalogRequest>, String> {
    paths
        .iter()
        .map(|path| {
            SkillProviderCatalogRequest::from_catalog_file(path).map_err(|error| error.to_string())
        })
        .collect()
}

fn discover_skills(
    workspace: &Workspace,
    catalogs: &[String],
) -> Result<jacques_runtime::SkillDiscovery, String> {
    let catalog_requests = catalog_requests(catalogs)?;
    if catalog_requests.is_empty() {
        discover_repository_skills(workspace).map_err(|error| error.to_string())
    } else {
        discover_skills_with_catalogs(workspace, &catalog_requests)
            .map_err(|error| error.to_string())
    }
}

fn adapter_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("adapter requires 'conformance', 'phase4a', or 'projection'".to_owned());
    };
    match command {
        "conformance" => adapter_conformance_command(&arguments[1..]),
        "phase4a" => adapter_phase_4a_command(&arguments[1..]),
        "projection" => adapter_projection_command(&arguments[1..]),
        unknown => Err(format!("unknown adapter command '{unknown}'")),
    }
}

const PHASE_4A_RECEIPT_VALIDATION_SCHEMA_VERSION: &str = "jacques-phase-4a-receipt-validation/v1";
const PHASE_4A_RECEIPT_MAXIMUM_BYTES: usize = 256 * 1024;

/// Validates one checked-in Phase 4A receipt through a pinned no-follow workspace reader.
///
/// This route only validates receipt syntax and the core's fixed semantic rules. It neither runs
/// the recorded command nor establishes adapter conformance, release eligibility, or runtime
/// evidence freshness.
fn adapter_phase_4a_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("adapter phase4a requires 'validate'".to_owned());
    };
    if command != "validate" {
        return Err("adapter phase4a supports only read-only validate".to_owned());
    }
    let (workspace, receipt) = parse_adapter_phase_4a_options(&arguments[1..])?;
    let response = (|| {
        let root =
            ReadOnlyWorkspace::open(Path::new(&workspace)).map_err(|_| "workspace-unavailable")?;
        let source = root
            .read_relative_utf8(&receipt, PHASE_4A_RECEIPT_MAXIMUM_BYTES)
            .map_err(|_| "receipt-unavailable")?;
        let validation = validate_phase_4a_receipt_json(&source);
        let item = validation.receipt.ok_or("receipt-invalid")?;
        if !validation.errors.is_empty() {
            return Err("receipt-invalid");
        }
        Ok(serde_json::json!({
            "schemaVersion": PHASE_4A_RECEIPT_VALIDATION_SCHEMA_VERSION,
            "outcome": "valid",
            "receiptDigest": content_digest(source.as_bytes()),
            "receipt": {
                "schemaVersion": item.schema_version,
                "target": item.target,
                "adapterId": item.adapter.id,
                "adapterVersion": item.adapter.version,
                "surface": item.surface,
                "fixtureId": item.fixture.id,
                "fixtureDigest": item.fixture.input_digest,
                "runnerDigest": item.execution.runner_sha256,
                "commonContract": phase_4a_common_contract_counts(
                    &serde_json::to_value(&item.common_contract)
                        .expect("Phase 4A common contract serializes"),
                ),
                "targetStatus": item.target_result.status,
                "outcome": item.outcome,
                "deviationCount": item.explicit_deviations.len(),
            },
            "releaseEligible": false,
            "limitations": [
                "read-only receipt validation only",
                "does not run the recorded command or establish evidence freshness",
                "does not establish adapter conformance or release eligibility",
            ],
        }))
    })();
    match response {
        Ok(response) => {
            println!(
                "{}",
                serde_json::to_string(&response).expect("Phase 4A response serializes")
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(reason) => {
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "schemaVersion": PHASE_4A_RECEIPT_VALIDATION_SCHEMA_VERSION,
                    "outcome": "invalid",
                    "reason": reason,
                    "releaseEligible": false,
                }))
                .expect("Phase 4A refusal serializes")
            );
            Ok(ExitCode::from(1))
        }
    }
}

fn parse_adapter_phase_4a_options(arguments: &[String]) -> Result<(String, String), String> {
    let mut workspace = None;
    let mut receipt = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        let option = arguments[index].as_str();
        match option {
            "--workspace" => set_adapter_phase_4a_option(
                &mut workspace,
                option,
                adapter_phase_4a_value(arguments, &mut index, option)?,
            )?,
            "--receipt" => set_adapter_phase_4a_option(
                &mut receipt,
                option,
                adapter_phase_4a_value(arguments, &mut index, option)?,
            )?,
            "--json" if !json => json = true,
            "--json" => {
                return Err("adapter phase4a validate --json may be supplied only once".to_owned());
            }
            _ if option.starts_with('-') => {
                return Err(format!(
                    "unknown adapter phase4a validate option '{option}'"
                ));
            }
            _ => return Err("unexpected adapter phase4a validate argument".to_owned()),
        }
        index += 1;
    }
    if !json {
        return Err("adapter phase4a validate requires --json".to_owned());
    }
    let workspace = workspace.ok_or("adapter phase4a validate requires --workspace <dir>")?;
    let receipt =
        receipt.ok_or("adapter phase4a validate requires --receipt <repository-relative-json>")?;
    if !phase_4a_receipt_path_is_safe(&receipt) {
        return Err(
            "adapter phase4a validate --receipt must be a safe repository-relative JSON path"
                .to_owned(),
        );
    }
    Ok((workspace, receipt))
}

fn set_adapter_phase_4a_option(
    slot: &mut Option<String>,
    option: &str,
    value: String,
) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!(
            "adapter phase4a validate {option} may be specified only once"
        ));
    }
    Ok(())
}

fn adapter_phase_4a_value(
    arguments: &[String],
    index: &mut usize,
    option: &str,
) -> Result<String, String> {
    *index += 1;
    arguments
        .get(*index)
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or_else(|| format!("adapter phase4a validate {option} requires a value"))
}

fn phase_4a_receipt_path_is_safe(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension == "json")
        && !path.contains('\\')
        && Path::new(path).is_relative()
        && path
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

fn phase_4a_common_contract_counts(contract: &Value) -> Value {
    let mut passed = 0;
    let mut blocked = 0;
    let mut failed = 0;
    let entries = contract
        .as_object()
        .expect("core Phase 4A common contract serializes as an object");
    for result in entries.values() {
        match result.get("status").and_then(Value::as_str) {
            Some("passed") => passed += 1,
            Some("blocked") => blocked += 1,
            Some("failed") => failed += 1,
            _ => unreachable!("core Phase 4A receipt schema guarantees a status enum"),
        }
    }
    serde_json::json!({"passed": passed, "blocked": blocked, "failed": failed})
}

const ADAPTER_SEMANTIC_PROJECTION_SCHEMA_VERSION: &str = "jacques-adapter-semantic-projection/v1";

fn adapter_projection_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut surface = None;
    let mut mode = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        let option = arguments[index].as_str();
        match option {
            "--workspace" => set_presentation_option(
                &mut workspace,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--surface" => set_presentation_option(
                &mut surface,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--mode" => set_presentation_option(
                &mut mode,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--json" if !json => json = true,
            "--json" => {
                return Err("adapter projection --json may be supplied only once".to_owned());
            }
            other => return Err(format!("unknown adapter projection option '{other}'")),
        }
        index += 1;
    }
    if !json {
        return Err("adapter projection requires --json".to_owned());
    }
    let workspace = workspace.ok_or("adapter projection requires --workspace <root>")?;
    let surface = surface.ok_or("adapter projection requires --surface <id>")?;
    if !is_presentation_identifier(&surface) {
        return Err("adapter projection --surface must be a lowercase identifier".to_owned());
    }
    if mode
        .as_deref()
        .is_some_and(|value| !is_presentation_identifier(value))
    {
        return Err("adapter projection --mode must be a lowercase identifier".to_owned());
    }

    let response = (|| {
        let root =
            ReadOnlyWorkspace::open(Path::new(&workspace)).map_err(|_| "workspace-unavailable")?;
        let resolution = resolve_workspace_semantic_presentation(&root, &surface, mode.as_deref())
            .map_err(|_| "resolution-refused")?;
        let input = resolved_presentation_input(&resolution).map_err(|_| "projection-refused")?;
        adapter_semantic_projection_response(&resolution, &input)
    })();

    match response {
        Ok(response) => {
            println!(
                "{}",
                serde_json::to_string(&response).expect("adapter projection response serializes")
            );
            Ok(ExitCode::SUCCESS)
        }
        Err(reason) => {
            println!(
                "{}",
                serde_json::to_string(&adapter_semantic_projection_refusal(reason))
                    .expect("adapter projection refusal serializes")
            );
            Ok(ExitCode::from(1))
        }
    }
}

#[allow(clippy::too_many_lines)] // The seven supported adapters are a deliberately closed dispatch map.
fn adapter_semantic_projection_response(
    resolution: &jacques_runtime::WorkspaceSemanticResolution,
    input: &jacques_adapter_api::ResolvedPresentationInput,
) -> Result<Value, &'static str> {
    // The adapter choice is lock-bound through `resolution`; keep the identity
    // carried by the independently validated adapter input bound to it too.
    if resolution.surface_id != input.surface_id
        || resolution.capability_profile_id != input.capability_profile_id
        || resolution.mode_id != input.mode_id
    {
        return Err("projection-refused");
    }
    let adapter_version = ensure_semantic_projection_adapter_version(
        &resolution.adapter_id,
        &resolution.adapter_version_requirement,
    )?;
    let input_receipt = input.receipt().map_err(|_| "projection-refused")?;
    let (format, contents, artifact_sha256, receipt_schema_version, receipt_sha256) =
        match resolution.adapter_id.as_str() {
            "jacques/react" | "jacques/react-css-modules" => {
                let artifact = project_react_resolved_presentation_bindings(input)
                    .map_err(|_| "projection-refused")?;
                (
                    "css",
                    artifact.contents,
                    artifact.sha256,
                    input_receipt.schema_version.clone(),
                    input_receipt.sha256.clone(),
                )
            }
            "jacques/vue" | "jacques/vue-css-modules" => {
                let artifact = project_web_resolved_presentation_bindings(WebFramework::Vue, input)
                    .map_err(|_| "projection-refused")?;
                (
                    "css",
                    artifact.contents,
                    artifact.sha256,
                    input_receipt.schema_version.clone(),
                    input_receipt.sha256.clone(),
                )
            }
            "jacques/solid" | "jacques/solid-css-modules" => {
                let artifact =
                    project_web_resolved_presentation_bindings(WebFramework::Solid, input)
                        .map_err(|_| "projection-refused")?;
                (
                    "css",
                    artifact.contents,
                    artifact.sha256,
                    input_receipt.schema_version.clone(),
                    input_receipt.sha256.clone(),
                )
            }
            "jacques/svelte" | "jacques/svelte-css-modules" => {
                let artifact =
                    project_web_resolved_presentation_bindings(WebFramework::Svelte, input)
                        .map_err(|_| "projection-refused")?;
                (
                    "css",
                    artifact.contents,
                    artifact.sha256,
                    input_receipt.schema_version.clone(),
                    input_receipt.sha256.clone(),
                )
            }
            "jacques/react-native" => {
                let projection = project_react_native_resolved_presentation(input)
                    .map_err(|_| "projection-refused")?;
                (
                    "typescript",
                    projection.bindings.clone(),
                    content_digest(projection.bindings.as_bytes()),
                    projection.receipt.schema_version,
                    projection.receipt.sha256,
                )
            }
            "jacques/swiftui" => {
                let projection =
                    project_native_resolved_presentation(input, NativeFramework::SwiftUi)
                        .map_err(|_| "projection-refused")?;
                (
                    "swift",
                    projection.bindings.clone(),
                    content_digest(projection.bindings.as_bytes()),
                    projection.receipt.schema_version,
                    projection.receipt.sha256,
                )
            }
            "jacques/compose" => {
                let projection =
                    project_native_resolved_presentation(input, NativeFramework::Compose)
                        .map_err(|_| "projection-refused")?;
                (
                    "kotlin",
                    projection.bindings.clone(),
                    content_digest(projection.bindings.as_bytes()),
                    projection.receipt.schema_version,
                    projection.receipt.sha256,
                )
            }
            _ => return Err("unsupported-surface-adapter"),
        };
    Ok(serde_json::json!({
        "schemaVersion": ADAPTER_SEMANTIC_PROJECTION_SCHEMA_VERSION,
        "outcome": "static-bound-projection",
        "adapterId": resolution.adapter_id,
        "adapterVersionRequirement": resolution.adapter_version_requirement,
        "adapterVersion": adapter_version,
        "surfaceId": resolution.surface_id,
        "capabilityProfileId": resolution.capability_profile_id,
        "modeId": resolution.mode_id,
        "resolvedInput": {
            "schemaVersion": input_receipt.schema_version,
            "sha256": input_receipt.sha256,
        },
        "projectionReceipt": {
            "schemaVersion": receipt_schema_version,
            "surfaceId": input.surface_id,
            "capabilityProfileId": input.capability_profile_id,
            "modeId": input.mode_id,
            "sha256": receipt_sha256,
        },
        "artifact": {
            "format": format,
            "sha256": artifact_sha256,
            "contents": contents,
        },
        "releaseEligible": false,
        "limitations": [
            "read-only bound projection only",
            "does not install generated output",
            "does not run an adapter build, runtime bridge, browser, simulator, or device",
            "does not establish adapter conformance",
        ],
    }))
}

fn ensure_semantic_projection_adapter_version(
    adapter_id: &str,
    version_requirement: &str,
) -> Result<&'static str, &'static str> {
    let actual = match adapter_id {
        "jacques/react" | "jacques/react-css-modules" => REACT_ADAPTER_VERSION,
        "jacques/vue"
        | "jacques/vue-css-modules"
        | "jacques/solid"
        | "jacques/solid-css-modules"
        | "jacques/svelte"
        | "jacques/svelte-css-modules" => WEB_ADAPTER_VERSION,
        "jacques/react-native" => REACT_NATIVE_ADAPTER_VERSION,
        "jacques/swiftui" | "jacques/compose" => NATIVE_ADAPTER_VERSION,
        _ => return Err("unsupported-surface-adapter"),
    };
    let requirement = VersionReq::parse(version_requirement).map_err(|_| "projection-refused")?;
    let actual_version =
        Version::parse(actual).expect("the compiled semantic projection adapter version is valid");
    if requirement.matches(&actual_version) {
        Ok(actual)
    } else {
        Err("projection-refused")
    }
}

fn adapter_semantic_projection_refusal(reason: &str) -> Value {
    serde_json::json!({
        "schemaVersion": ADAPTER_SEMANTIC_PROJECTION_SCHEMA_VERSION,
        "outcome": "refused",
        "reason": reason,
        "releaseEligible": false,
    })
}

fn adapter_conformance_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(
            "adapter conformance requires 'inspect', 'validate', 'run-react-vite', 'run-vue-vite', 'run-solid-vite', or 'run-svelte-vite'".to_owned(),
        );
    };
    match command {
        "inspect" | "validate" => inspect_adapter_conformance_command(&arguments[1..], command),
        "run-react-vite" => run_react_vite_adapter_conformance(&arguments[1..]),
        "run-vue-vite" => run_vue_vite_adapter_conformance(&arguments[1..]),
        "run-solid-vite" => run_solid_vite_adapter_conformance(&arguments[1..]),
        "run-svelte-vite" => run_svelte_vite_adapter_conformance(&arguments[1..]),
        _ => Err(
            "adapter conformance supports only read-only inspect, validate, and the pinned nonpromotable React/Vite, Vue/Vite, Solid/Vite, or Svelte/Vite routes"
                .to_owned(),
        ),
    }
}

const REACT_VITE_CONFORMANCE_REPORT: &str =
    "fixtures/adapter-conformance/v1/react-vite-report.json";
const REACT_VITE_CONFORMANCE_REPORT_DIGEST: &str =
    "sha256:af1b27560a192fca32659c64f5c93b0cb5d076951ba5a9c1b2afa48321b6f601";
// This is intentionally a binary-embedded registry, not an ambient workspace
// read. It lets the runner prove the pure planner against one frozen input.
const REACT_VITE_CONFORMANCE_REGISTRY: &str =
    include_str!("../../../design/presentation/registry.yaml");
const REACT_VITE_CONFORMANCE_FILES: [(&str, &str); 15] = [
    (
        "index.html",
        "sha256:ff891b555e7a4dba07d7c8f991199fd789b1143deec0978fd2e24ca58d76464a",
    ),
    (
        "package-lock.json",
        "sha256:b1bbbb55f6877528be2810aa219ef38d6fc3085d0a7048b0f4b176771ceaf9b0",
    ),
    (
        "package.json",
        "sha256:b79324a6b854d08c59487983bf39bcc3d9b655e354e0a90c2fa27e5fd5485ccb",
    ),
    (
        "server.mjs",
        "sha256:72aaaa372cc4fae64bb68b625542c162f64a6561cfe373eb33e0cf0c60cae678",
    ),
    (
        "src/App.jsx",
        "sha256:0c8aec36f20f09ef01c657cda8b89f3927bade498c32aeb84efcba2f2ea0048d",
    ),
    (
        "src/App.module.css",
        "sha256:a0317dc0fb5994926b2354d31b3841b871306242ee028df29462bd79c90a633f",
    ),
    (
        "src/BehaviorFrame.jsx",
        "sha256:7f1fd5c8af6ef06707d01ad8dac72d3127e43120732296cc58923de10cd4b770",
    ),
    (
        "src/BehaviorFrame.module.css",
        "sha256:17b938395a0ece2bc4d0d1fdead2c8bde11245232ba293eb3cd16a3aca591acf",
    ),
    (
        "src/entry-client.jsx",
        "sha256:405438dd25da5b7a43eb512a2786b0ebc132261f1e7b375c2e74b1e72cc54ac1",
    ),
    (
        "src/entry-server.jsx",
        "sha256:b3ab3935c4fe44c6d0b45207e9b05f001e223f34663e40c958a4f8e538c5d394",
    ),
    (
        "src/main.jsx",
        "sha256:b1f77e5cb97133eae89b1979120df52dd297a4be43921e4da9e30129f6003bc4",
    ),
    (
        "src/jacques.dev-bridge.ts",
        "sha256:d4e6b7c65c1176859072ce833a07157ae6b668f3c2f6e2071de7132160c216d5",
    ),
    (
        "src/jacques.presentation.generated.css",
        "sha256:61f19d7713134ac562601dee13cb4824a92a8a067b1728ddbc99cd1e442eef1f",
    ),
    (
        "ssr.html",
        "sha256:efae7bd28aa458dd6105d16778c825038a8a280796ba2df03cfd354958f590c1",
    ),
    (
        "vite.ssr-client.config.js",
        "sha256:456a20111bed6b4c75ffd247d4d53f63666ca431c99b74a7418c50c2e90098c7",
    ),
];

const VUE_VITE_CONFORMANCE_REPORT: &str = "fixtures/adapter-conformance/v1/vue-vite-report.json";
const VUE_VITE_CONFORMANCE_REPORT_DIGEST: &str =
    "sha256:7f4dabe5972315a1485f2b3f3310504c2b3cb953d597352f6ab067b90350a981";
const VUE_VITE_CONFORMANCE_REGISTRY: &str =
    include_str!("../../../design/presentation/registry.yaml");
const VUE_VITE_CONFORMANCE_FILES: [(&str, &str); 17] = [
    (
        "index.html",
        "sha256:43fdff0f12c36f60f70c0fe79d7f793698181c6f836d7c34ebcddf15678cd586",
    ),
    (
        "package-lock.json",
        "sha256:08bea5ccb8f7c7bda4df8775ddd80281d1fe570fb97ef341de9430df77838744",
    ),
    (
        "package.json",
        "sha256:649cf0f0a2dc2a03970bd5e54f9f0c50a1b5bdfab4b8386c600015ae2e06712b",
    ),
    (
        "server.mjs",
        "sha256:c2041ba139161b901c6d7dacb77c3bc2c84d5bfc8b932e504025851a80bef0b0",
    ),
    (
        "src/App.vue",
        "sha256:1917d1cf66a423d40cfca19d69443bc2a49b3d881550b51797c558698c658cae",
    ),
    (
        "src/components/AccountSummary.module.css",
        "sha256:a8ab515a9502f94dde1b5eff58c7de8b06de0ece818f3e2224c1543dfa877354",
    ),
    (
        "src/components/AccountSummary.vue",
        "sha256:64ac9a9cb7cbd0f7ea044cf8758093823cf6db5d50e97f97753c3db2b70ac29b",
    ),
    (
        "src/components/BehaviorFrame.module.css",
        "sha256:17b938395a0ece2bc4d0d1fdead2c8bde11245232ba293eb3cd16a3aca591acf",
    ),
    (
        "src/components/BehaviorFrame.vue",
        "sha256:93ec8160941a01cb6acda9770782703b70f114ccfc219ee503da15e82ca17a43",
    ),
    (
        "src/entry-client.ts",
        "sha256:472d54a0bf119d0fbece760d12e82121c8c3caeb9dac9bc66b99ae1472bdaeaf",
    ),
    (
        "src/entry-server.ts",
        "sha256:84020e0b506db6eaa2343f4f9a10bd2ec3fe8ab153ebf49f5d6e4e4f96906da4",
    ),
    (
        "src/main.ts",
        "sha256:b74a43963782a2d25f35028282d8b5ba443a735f07093754f9382ac1e36c0362",
    ),
    (
        "src/jacques.dev-bridge.ts",
        "sha256:276a206019f3ca1d0ba53404f235e110e87b227c64fa8f9e0b431f0905051947",
    ),
    (
        "src/jacques.presentation.generated.css",
        "sha256:aee185aef792a645425aea0d76dd79c7a12a01a867df5d2c7ad89b9a00272bf3",
    ),
    (
        "ssr.html",
        "sha256:b5c07c207e799b19c4150c929e87a2161a21c35c5a98abd16d02331093a491d1",
    ),
    (
        "vite.config.ts",
        "sha256:865405b920ba08b5d281ecbc48b1112c429b1761202f0a6013e3b9d11e324486",
    ),
    (
        "vite.ssr-client.config.ts",
        "sha256:91e93a2a2ebac1f0fcd6f08088566933e65c28b74e20084174dc8e052d55c569",
    ),
];

const SOLID_VITE_CONFORMANCE_REPORT: &str =
    "fixtures/adapter-conformance/v1/solid-vite-report.json";
const SOLID_VITE_CONFORMANCE_REPORT_DIGEST: &str =
    "sha256:62443bbd700e9c5f66e68e43b8593f205d885816bd6d4c11f08ec1139e8f104c";
const SOLID_VITE_CONFORMANCE_REGISTRY: &str =
    include_str!("../../../design/presentation/registry.yaml");
const SOLID_VITE_CONFORMANCE_FILES: [(&str, &str); 17] = [
    (
        "index.html",
        "sha256:bd8249672d5c0dcf418dc30d8f2aec36482c05e4c0aa67473c790909984d8b67",
    ),
    (
        "package-lock.json",
        "sha256:fa957a4375aaf520abfc61d32aaf6ab2570a9fbfa898499699b1926049c0dd47",
    ),
    (
        "package.json",
        "sha256:ab10b6d9e5d2cda38202e1b645624ddf0d67e330e376ccaf55822f6fc7b2b456",
    ),
    (
        "server.mjs",
        "sha256:97c2581add884a04d0b0bd83f4fc2716272774847f6e8a02a367a6b56e77dca9",
    ),
    (
        "src/App.tsx",
        "sha256:0f51712a1e819eb6b69bb8e0c32242e49db9d50f9223afc5b91e0955d5347089",
    ),
    (
        "src/components/AccountSummary.module.css",
        "sha256:8e0336e1969c20a37134cbb1048afa4245724edaa9d225c88af31f51b675d42b",
    ),
    (
        "src/components/AccountSummary.tsx",
        "sha256:9de4bff2c525f917fa9af18ed9b21557649e311a8b31d3bff4146aa090af4e8e",
    ),
    (
        "src/components/BehaviorBoundary.tsx",
        "sha256:d2b3cbd66c71751483b2159543e7ccbdc8a3bc96b05f86141c39f6d20788ec52",
    ),
    (
        "src/entry-client.tsx",
        "sha256:ffccd98170e2dcfbac3c7a3e76030e33e1717139eec716cd1dc9ccd6e1c3da5c",
    ),
    (
        "src/entry-server.tsx",
        "sha256:6b8c35de13644a5d6fff6afdeb93837e8b3e351253d547bf0e994c3e7a338cd5",
    ),
    (
        "src/main.tsx",
        "sha256:cf78796c419ec100224def72932e3aa3b5870c973b2b5d0dd8885ed6753640d4",
    ),
    (
        "src/jacques.dev-bridge.ts",
        "sha256:fd730b637aeab3ca89e00ed68ff0a3b3c8ab0c389deb5c333889cba2fb3cca3f",
    ),
    (
        "src/jacques.presentation.generated.css",
        "sha256:1a91d863121a02c4d6d318414fc1fa95d9109d0d4dbf1794ee8d90aca814442a",
    ),
    (
        "ssr.html",
        "sha256:8103de1748d0dffe0db4b7a4144c26d214a4c5da0dd73a5a16acf94cebc0cd41",
    ),
    (
        "vite.config.ts",
        "sha256:75e4bafd5be384e090691dc5965c9538766cc8b90775adcecee78a0da54849b3",
    ),
    (
        "vite.ssr-client.config.ts",
        "sha256:205a62fe00f939d9400d8fd0491dea0b6717323daec9cdde5ae928222404a20b",
    ),
    (
        "vite.ssr-server.config.ts",
        "sha256:20535471c98f49aa09f2e77d2558429a3c194557a8e8ceb24eda7593db16b55f",
    ),
];

const SVELTE_VITE_CONFORMANCE_REPORT: &str =
    "fixtures/adapter-conformance/v1/svelte-vite-report.json";
const SVELTE_VITE_CONFORMANCE_REPORT_DIGEST: &str =
    "sha256:df016d2300882e99ee19e0187bb5976e2127839ecac398d7f6855b98ce88404a";
const SVELTE_VITE_CONFORMANCE_REGISTRY: &str =
    include_str!("../../../design/presentation/registry.yaml");
const SVELTE_VITE_CONFORMANCE_FILES: [(&str, &str); 17] = [
    (
        "index.html",
        "sha256:e1bda4634c4fcb9e3bac478a6e45bc4b772640b3e1792aecc9950f6ffb1c568e",
    ),
    (
        "package-lock.json",
        "sha256:38d273584897c29fcef64bf5adca7f50ded77b1f07393f09dbebc0b98fa6a4dd",
    ),
    (
        "package.json",
        "sha256:4ba6bbe2e9f41672be4d537649b3a058e52af7de9e7373be0eddf4e80d63b766",
    ),
    (
        "server.mjs",
        "sha256:dfe719dafad3356f6060d5b5fd0a6f9bbf2528f0ddea752b703dba3e7072ad6e",
    ),
    (
        "src/App.svelte",
        "sha256:741dec0bfacfd6f2104d835bcaa60afc3566852b64627de85ffcb4b4674e8f45",
    ),
    (
        "src/entry-client.ts",
        "sha256:495a5e730514c5c77593bd9b0c52178e94b921ccaeadd58754d7374ff2745790",
    ),
    (
        "src/entry-server.ts",
        "sha256:f236d0fddbdc9829665ff3397426382050cbf6ca56113a7375cdaa5ba46b6db5",
    ),
    (
        "src/lib/AccountSummary.module.css",
        "sha256:8e0336e1969c20a37134cbb1048afa4245724edaa9d225c88af31f51b675d42b",
    ),
    (
        "src/lib/AccountSummary.svelte",
        "sha256:37fdb15a177a6e17dfbcad4221289ba402b50e94c5cd3e8b5a010b5392b2ffb7",
    ),
    (
        "src/lib/BehaviorBoundary.svelte",
        "sha256:5f69c86e6ee764dcf1d403ec243f0d3be42fe4d39ecd2d9b0871b707cb61f82e",
    ),
    (
        "src/main.ts",
        "sha256:08c28c5fbadd2486e792164dfaeb1714f9f020ce05c3d3a9cb5ec2c7d72701f1",
    ),
    (
        "src/jacques.dev-bridge.ts",
        "sha256:6fc93a7976213315955133cddf3fe043f75e7a17c9b0004c2f63771ff0670a0d",
    ),
    (
        "src/jacques.presentation.generated.css",
        "sha256:2543eb9d0ed7fb417fd346b9c51d354a6cba413e5b4bf981c5ee7aed300357a2",
    ),
    (
        "ssr.html",
        "sha256:0679c1f044417498d55bfb475a415a8f26b05b3466052bb5c262afd6fdb506c1",
    ),
    (
        "vite.config.ts",
        "sha256:9417785234cebc5f69541bde238029b68cd22927ea7a0209081527562f332650",
    ),
    (
        "vite.ssr-client.config.ts",
        "sha256:c474418f027d003cd112fed612e8f49720eb9b6ff137aad0603af3d6c0a5f2a6",
    ),
    (
        "vite.ssr-server.config.ts",
        "sha256:9417785234cebc5f69541bde238029b68cd22927ea7a0209081527562f332650",
    ),
];

#[allow(clippy::too_many_lines)] // Fixed snapshot and pure-operation boundaries stay linear for auditability.
fn run_react_vite_adapter_conformance(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, report_path, json) =
        parse_adapter_conformance_options(arguments, "run-react-vite")?;
    if report_path != REACT_VITE_CONFORMANCE_REPORT {
        return Err(
            "adapter conformance run-react-vite accepts only the checked-in React/Vite v1 report"
                .to_owned(),
        );
    }
    let inspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !inspection.is_valid()
        || inspection.report_digest.as_deref() != Some(REACT_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-react-vite requires a valid verified React/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let boundary = ReadOnlyWorkspace::open(Path::new(&workspace_path)).map_err(
        |_| "adapter conformance run-react-vite requires a safe Unix workspace boundary",
    )?;
    let mut files = Vec::new();
    for (relative, expected_digest) in REACT_VITE_CONFORMANCE_FILES {
        let path = format!("fixtures/react-vite-bindings/{relative}");
        let bytes = boundary.read_relative_bytes(&path, 512 * 1024).map_err(
            |_| "adapter conformance run-react-vite fixture snapshot is unavailable or unsafe",
        )?;
        if content_digest(&bytes) != expected_digest {
            return Err(
                "adapter conformance run-react-vite fixture snapshot is unavailable or unsafe"
                    .to_owned(),
            );
        }
        let value = String::from_utf8(bytes).map_err(
            |_| "adapter conformance run-react-vite fixture snapshot is unavailable or unsafe",
        )?;
        files.push((relative.to_owned(), value));
    }
    let snapshot = ReactWorkspaceSnapshot::new(files.clone())
        .map_err(|_| "adapter conformance run-react-vite fixture snapshot is invalid")?;
    let detection = detect_react(&snapshot).map_err(
        |_| "adapter conformance run-react-vite could not detect the pinned React fixture",
    )?;
    let components = index_react_components(&snapshot, &detection.surface_root);
    let validation = validate_react_static(&snapshot, &detection, &components);
    if !validation.is_valid() {
        return Err("adapter conformance run-react-vite fixture snapshot is invalid".to_owned());
    }
    let registry = validate_presentation_registry_yaml(REACT_VITE_CONFORMANCE_REGISTRY)
        .registry
        .ok_or("adapter conformance run-react-vite embedded planner input is invalid")?;
    let plan = plan_react(&snapshot, &registry).map_err(
        |_| "adapter conformance run-react-vite pure planner refused the fixture (plan)",
    )?;
    let screenshot_plan = react_capture_plan(&plan).ok_or(
        "adapter conformance run-react-vite pure planner refused the fixture (screenshot-plan)",
    )?;
    let test_plan = react_test_plan(&plan)
        .ok_or("adapter conformance run-react-vite pure planner refused the fixture (test-plan)")?;
    let bindings = plan_vite_presentation_bindings(&snapshot, &registry).map_err(
        |_| "adapter conformance run-react-vite pure planner refused the fixture (bindings)",
    )?;
    let bridge = plan_react_vite_dev_bridge(&snapshot, &registry).map_err(
        |_| "adapter conformance run-react-vite pure planner refused the fixture (bridge)",
    )?;
    if snapshot.get(bindings.path.as_str()) != Some(bindings.contents.as_str())
        || snapshot.get(bridge.path.as_str()) != Some(bridge.contents.as_str())
    {
        return Err("adapter conformance run-react-vite fixture snapshot is invalid".to_owned());
    }
    let mut overlay_files = files.into_iter().collect::<BTreeMap<_, _>>();
    for artifact in &plan.artifacts {
        overlay_files.insert(artifact.path.as_str().to_owned(), artifact.contents.clone());
    }
    let overlay = ReactWorkspaceSnapshot::new(overlay_files)
        .map_err(|_| "adapter conformance run-react-vite pure planner refused the fixture")?;
    let overlay_plan = plan_react(&overlay, &registry)
        .map_err(|_| "adapter conformance run-react-vite pure planner refused the fixture")?;
    if !overlay_plan.is_installation_idempotent(&overlay)
        || overlay_plan.artifacts != plan.artifacts
    {
        return Err(
            "adapter conformance run-react-vite pure planner was not deterministic".to_owned(),
        );
    }
    if react_capture_plan(&overlay_plan) != Some(screenshot_plan) {
        return Err(
            "adapter conformance run-react-vite screenshot planner was not deterministic"
                .to_owned(),
        );
    }
    if react_test_plan(&overlay_plan) != Some(test_plan) {
        return Err(
            "adapter conformance run-react-vite test planner was not deterministic".to_owned(),
        );
    }
    if !react_vite_planner_refuses_unsupported_snapshot(&registry) {
        return Err(
            "adapter conformance run-react-vite safe unsupported boundary is invalid".to_owned(),
        );
    }
    let reinspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !reinspection.is_valid()
        || reinspection.report_digest.as_deref() != Some(REACT_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-react-vite requires a stable verified React/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let report_digest = inspection
        .report_digest
        .expect("valid inspection has report digest");
    let result = react_vite_conformance_run_result(
        &report_digest,
        components.len(),
        screenshot_plan,
        test_plan,
    );
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("run result serializable")
        );
    } else {
        println!(
            "outcome: completed\nbaseline-verdict: nonConformant\nrelease-eligible: false\nrunner: pure-in-memory-static\ncomponents: {}",
            components.len(),
        );
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_lines)] // Fixed snapshot and pure-operation boundaries stay linear for auditability.
fn run_vue_vite_adapter_conformance(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, report_path, json) =
        parse_adapter_conformance_options(arguments, "run-vue-vite")?;
    if report_path != VUE_VITE_CONFORMANCE_REPORT {
        return Err(
            "adapter conformance run-vue-vite accepts only the checked-in Vue/Vite v1 report"
                .to_owned(),
        );
    }
    let inspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !inspection.is_valid()
        || inspection.report_digest.as_deref() != Some(VUE_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-vue-vite requires a valid verified Vue/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let boundary = ReadOnlyWorkspace::open(Path::new(&workspace_path))
        .map_err(|_| "adapter conformance run-vue-vite requires a safe Unix workspace boundary")?;
    let mut files = Vec::new();
    for (relative, expected_digest) in VUE_VITE_CONFORMANCE_FILES {
        let path = format!("fixtures/vue-css-modules/{relative}");
        let bytes = boundary.read_relative_bytes(&path, 512 * 1024).map_err(
            |_| "adapter conformance run-vue-vite fixture snapshot is unavailable or unsafe",
        )?;
        if content_digest(&bytes) != expected_digest {
            return Err(
                "adapter conformance run-vue-vite fixture snapshot is unavailable or unsafe"
                    .to_owned(),
            );
        }
        let value = String::from_utf8(bytes).map_err(
            |_| "adapter conformance run-vue-vite fixture snapshot is unavailable or unsafe",
        )?;
        files.push((relative.to_owned(), value));
    }
    let snapshot = WebWorkspaceSnapshot::new(files.clone())
        .map_err(|_| "adapter conformance run-vue-vite fixture snapshot is invalid")?;
    let detection = detect_web(&snapshot, WebFramework::Vue)
        .map_err(|_| "adapter conformance run-vue-vite could not detect the pinned Vue fixture")?;
    let components = index_web_components(&snapshot, &detection);
    let validation = validate_web_static(&snapshot, &detection, &components);
    if !validation.is_valid() {
        return Err("adapter conformance run-vue-vite fixture snapshot is invalid".to_owned());
    }
    let registry = validate_presentation_registry_yaml(VUE_VITE_CONFORMANCE_REGISTRY)
        .registry
        .ok_or("adapter conformance run-vue-vite embedded planner input is invalid")?;
    let plan = plan_web(&snapshot, WebFramework::Vue, &registry)
        .map_err(|_| "adapter conformance run-vue-vite pure planner refused the fixture (plan)")?;
    let screenshot_plan = web_capture_plan(&plan).ok_or(
        "adapter conformance run-vue-vite pure planner refused the fixture (screenshot-plan)",
    )?;
    let test_plan = web_test_plan(&plan)
        .ok_or("adapter conformance run-vue-vite pure planner refused the fixture (test-plan)")?;
    let bindings = plan_web_vite_presentation_bindings(&snapshot, WebFramework::Vue, &registry)
        .map_err(
            |_| "adapter conformance run-vue-vite pure planner refused the fixture (bindings)",
        )?;
    let bridge = plan_web_vite_dev_bridge(&snapshot, WebFramework::Vue, &registry).map_err(
        |_| "adapter conformance run-vue-vite pure planner refused the fixture (bridge)",
    )?;
    if snapshot.get(bindings.path.as_str()) != Some(bindings.contents.as_str())
        || snapshot.get(bridge.path.as_str()) != Some(bridge.contents.as_str())
    {
        return Err("adapter conformance run-vue-vite fixture snapshot is invalid".to_owned());
    }
    let mut overlay_files = files.into_iter().collect::<BTreeMap<_, _>>();
    for artifact in &plan.artifacts {
        overlay_files.insert(artifact.path.as_str().to_owned(), artifact.contents.clone());
    }
    let overlay = WebWorkspaceSnapshot::new(overlay_files)
        .map_err(|_| "adapter conformance run-vue-vite pure planner refused the fixture")?;
    let overlay_plan = plan_web(&overlay, WebFramework::Vue, &registry).map_err(
        |_| "adapter conformance run-vue-vite pure planner refused the fixture (replan)",
    )?;
    if !overlay_plan.is_installation_idempotent(&overlay)
        || overlay_plan.artifacts != plan.artifacts
    {
        return Err(
            "adapter conformance run-vue-vite pure planner was not deterministic".to_owned(),
        );
    }
    if web_capture_plan(&overlay_plan) != Some(screenshot_plan) {
        return Err(
            "adapter conformance run-vue-vite screenshot planner was not deterministic".to_owned(),
        );
    }
    if web_test_plan(&overlay_plan) != Some(test_plan) {
        return Err(
            "adapter conformance run-vue-vite test planner was not deterministic".to_owned(),
        );
    }
    if !vue_vite_planner_refuses_unsupported_snapshot(&registry) {
        return Err(
            "adapter conformance run-vue-vite safe unsupported boundary is invalid".to_owned(),
        );
    }
    let reinspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !reinspection.is_valid()
        || reinspection.report_digest.as_deref() != Some(VUE_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-vue-vite requires a stable verified Vue/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let report_digest = inspection
        .report_digest
        .expect("valid inspection has report digest");
    let result = vue_vite_conformance_run_result(
        &report_digest,
        components.len(),
        screenshot_plan,
        test_plan,
    );
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("run result serializable")
        );
    } else {
        println!(
            "outcome: completed\nbaseline-verdict: nonConformant\nrelease-eligible: false\nrunner: pure-in-memory-static\ncomponents: {}",
            components.len(),
        );
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_lines)] // Fixed snapshot and pure-operation boundaries stay linear for auditability.
fn run_solid_vite_adapter_conformance(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, report_path, json) =
        parse_adapter_conformance_options(arguments, "run-solid-vite")?;
    if report_path != SOLID_VITE_CONFORMANCE_REPORT {
        return Err(
            "adapter conformance run-solid-vite accepts only the checked-in Solid/Vite v1 report"
                .to_owned(),
        );
    }
    let inspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !inspection.is_valid()
        || inspection.report_digest.as_deref() != Some(SOLID_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-solid-vite requires a valid verified Solid/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let boundary = ReadOnlyWorkspace::open(Path::new(&workspace_path)).map_err(
        |_| "adapter conformance run-solid-vite requires a safe Unix workspace boundary",
    )?;
    let mut files = Vec::new();
    for (relative, expected_digest) in SOLID_VITE_CONFORMANCE_FILES {
        let path = format!("fixtures/solid-css-modules/{relative}");
        let bytes = boundary.read_relative_bytes(&path, 512 * 1024).map_err(
            |_| "adapter conformance run-solid-vite fixture snapshot is unavailable or unsafe",
        )?;
        if content_digest(&bytes) != expected_digest {
            return Err(
                "adapter conformance run-solid-vite fixture snapshot is unavailable or unsafe"
                    .to_owned(),
            );
        }
        let value = String::from_utf8(bytes).map_err(
            |_| "adapter conformance run-solid-vite fixture snapshot is unavailable or unsafe",
        )?;
        files.push((relative.to_owned(), value));
    }
    let snapshot = WebWorkspaceSnapshot::new(files.clone())
        .map_err(|_| "adapter conformance run-solid-vite fixture snapshot is invalid")?;
    let detection = detect_web(&snapshot, WebFramework::Solid).map_err(
        |_| "adapter conformance run-solid-vite could not detect the pinned Solid fixture",
    )?;
    let components = index_web_components(&snapshot, &detection);
    let validation = validate_web_static(&snapshot, &detection, &components);
    if !validation.is_valid() {
        return Err("adapter conformance run-solid-vite fixture snapshot is invalid".to_owned());
    }
    let registry = validate_presentation_registry_yaml(SOLID_VITE_CONFORMANCE_REGISTRY)
        .registry
        .ok_or("adapter conformance run-solid-vite embedded planner input is invalid")?;
    let plan = plan_web(&snapshot, WebFramework::Solid, &registry).map_err(
        |_| "adapter conformance run-solid-vite pure planner refused the fixture (plan)",
    )?;
    let screenshot_plan = web_capture_plan(&plan).ok_or(
        "adapter conformance run-solid-vite pure planner refused the fixture (screenshot-plan)",
    )?;
    let test_plan = web_test_plan(&plan)
        .ok_or("adapter conformance run-solid-vite pure planner refused the fixture (test-plan)")?;
    let bindings = plan_web_vite_presentation_bindings(&snapshot, WebFramework::Solid, &registry)
        .map_err(
        |_| "adapter conformance run-solid-vite pure planner refused the fixture (bindings)",
    )?;
    let bridge = plan_web_vite_dev_bridge(&snapshot, WebFramework::Solid, &registry).map_err(
        |_| "adapter conformance run-solid-vite pure planner refused the fixture (bridge)",
    )?;
    if snapshot.get(bindings.path.as_str()) != Some(bindings.contents.as_str())
        || snapshot.get(bridge.path.as_str()) != Some(bridge.contents.as_str())
    {
        return Err("adapter conformance run-solid-vite fixture snapshot is invalid".to_owned());
    }
    let mut overlay_files = files.into_iter().collect::<BTreeMap<_, _>>();
    for artifact in &plan.artifacts {
        overlay_files.insert(artifact.path.as_str().to_owned(), artifact.contents.clone());
    }
    let overlay = WebWorkspaceSnapshot::new(overlay_files)
        .map_err(|_| "adapter conformance run-solid-vite pure planner refused the fixture")?;
    let overlay_plan = plan_web(&overlay, WebFramework::Solid, &registry).map_err(
        |_| "adapter conformance run-solid-vite pure planner refused the fixture (replan)",
    )?;
    if !overlay_plan.is_installation_idempotent(&overlay)
        || overlay_plan.artifacts != plan.artifacts
    {
        return Err(
            "adapter conformance run-solid-vite pure planner was not deterministic".to_owned(),
        );
    }
    if web_capture_plan(&overlay_plan) != Some(screenshot_plan) {
        return Err(
            "adapter conformance run-solid-vite screenshot planner was not deterministic"
                .to_owned(),
        );
    }
    if web_test_plan(&overlay_plan) != Some(test_plan) {
        return Err(
            "adapter conformance run-solid-vite test planner was not deterministic".to_owned(),
        );
    }
    if !solid_vite_planner_refuses_unsupported_snapshot(&registry) {
        return Err(
            "adapter conformance run-solid-vite safe unsupported boundary is invalid".to_owned(),
        );
    }
    let reinspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !reinspection.is_valid()
        || reinspection.report_digest.as_deref() != Some(SOLID_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-solid-vite requires a stable verified Solid/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let report_digest = inspection
        .report_digest
        .expect("valid inspection has report digest");
    let result = solid_vite_conformance_run_result(
        &report_digest,
        components.len(),
        screenshot_plan,
        test_plan,
    );
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("run result serializable")
        );
    } else {
        println!(
            "outcome: completed\nbaseline-verdict: nonConformant\nrelease-eligible: false\nrunner: pure-in-memory-static\ncomponents: {}",
            components.len()
        );
    }
    Ok(ExitCode::SUCCESS)
}

#[allow(clippy::too_many_lines)] // Fixed snapshot and pure-operation boundaries stay linear for auditability.
fn run_svelte_vite_adapter_conformance(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, report_path, json) =
        parse_adapter_conformance_options(arguments, "run-svelte-vite")?;
    if report_path != SVELTE_VITE_CONFORMANCE_REPORT {
        return Err(
            "adapter conformance run-svelte-vite accepts only the checked-in Svelte/Vite v1 report"
                .to_owned(),
        );
    }
    let inspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !inspection.is_valid()
        || inspection.report_digest.as_deref() != Some(SVELTE_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err(
            "adapter conformance run-svelte-vite requires a valid verified Svelte/Vite v1 snapshot"
                .to_owned(),
        );
    }
    let boundary = ReadOnlyWorkspace::open(Path::new(&workspace_path)).map_err(
        |_| "adapter conformance run-svelte-vite requires a safe Unix workspace boundary",
    )?;
    let mut files = Vec::new();
    for (relative, expected_digest) in SVELTE_VITE_CONFORMANCE_FILES {
        let path = format!("fixtures/svelte-css-modules/{relative}");
        let bytes = boundary.read_relative_bytes(&path, 512 * 1024).map_err(
            |_| "adapter conformance run-svelte-vite fixture snapshot is unavailable or unsafe",
        )?;
        if content_digest(&bytes) != expected_digest {
            return Err(
                "adapter conformance run-svelte-vite fixture snapshot is unavailable or unsafe"
                    .to_owned(),
            );
        }
        let value = String::from_utf8(bytes).map_err(
            |_| "adapter conformance run-svelte-vite fixture snapshot is unavailable or unsafe",
        )?;
        files.push((relative.to_owned(), value));
    }
    let snapshot = WebWorkspaceSnapshot::new(files.clone())
        .map_err(|_| "adapter conformance run-svelte-vite fixture snapshot is invalid")?;
    let detection = detect_web(&snapshot, WebFramework::Svelte).map_err(
        |_| "adapter conformance run-svelte-vite could not detect the pinned Svelte fixture",
    )?;
    let components = index_web_components(&snapshot, &detection);
    if !validate_web_static(&snapshot, &detection, &components).is_valid() {
        return Err("adapter conformance run-svelte-vite fixture snapshot is invalid".to_owned());
    }
    let registry = validate_presentation_registry_yaml(SVELTE_VITE_CONFORMANCE_REGISTRY)
        .registry
        .ok_or("adapter conformance run-svelte-vite embedded planner input is invalid")?;
    let plan = plan_web(&snapshot, WebFramework::Svelte, &registry).map_err(
        |_| "adapter conformance run-svelte-vite pure planner refused the fixture (plan)",
    )?;
    let screenshot_plan = web_capture_plan(&plan).ok_or(
        "adapter conformance run-svelte-vite pure planner refused the fixture (screenshot-plan)",
    )?;
    let test_plan = web_test_plan(&plan).ok_or(
        "adapter conformance run-svelte-vite pure planner refused the fixture (test-plan)",
    )?;
    let bindings = plan_web_vite_presentation_bindings(&snapshot, WebFramework::Svelte, &registry)
        .map_err(
            |_| "adapter conformance run-svelte-vite pure planner refused the fixture (bindings)",
        )?;
    let bridge = plan_web_vite_dev_bridge(&snapshot, WebFramework::Svelte, &registry).map_err(
        |_| "adapter conformance run-svelte-vite pure planner refused the fixture (bridge)",
    )?;
    if snapshot.get(bindings.path.as_str()) != Some(bindings.contents.as_str())
        || snapshot.get(bridge.path.as_str()) != Some(bridge.contents.as_str())
    {
        return Err("adapter conformance run-svelte-vite fixture snapshot is invalid".to_owned());
    }
    let mut overlay_files = files.into_iter().collect::<BTreeMap<_, _>>();
    for artifact in &plan.artifacts {
        overlay_files.insert(artifact.path.as_str().to_owned(), artifact.contents.clone());
    }
    let overlay = WebWorkspaceSnapshot::new(overlay_files)
        .map_err(|_| "adapter conformance run-svelte-vite pure planner refused the fixture")?;
    let overlay_plan = plan_web(&overlay, WebFramework::Svelte, &registry).map_err(
        |_| "adapter conformance run-svelte-vite pure planner refused the fixture (replan)",
    )?;
    if !overlay_plan.is_installation_idempotent(&overlay)
        || overlay_plan.artifacts != plan.artifacts
    {
        return Err(
            "adapter conformance run-svelte-vite pure planner was not deterministic".to_owned(),
        );
    }
    if web_capture_plan(&overlay_plan) != Some(screenshot_plan) {
        return Err(
            "adapter conformance run-svelte-vite screenshot planner was not deterministic"
                .to_owned(),
        );
    }
    if web_test_plan(&overlay_plan) != Some(test_plan) {
        return Err(
            "adapter conformance run-svelte-vite test planner was not deterministic".to_owned(),
        );
    }
    if !svelte_vite_planner_refuses_unsupported_snapshot(&registry) {
        return Err(
            "adapter conformance run-svelte-vite safe unsupported boundary is invalid".to_owned(),
        );
    }
    let reinspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if !reinspection.is_valid()
        || reinspection.report_digest.as_deref() != Some(SVELTE_VITE_CONFORMANCE_REPORT_DIGEST)
    {
        return Err("adapter conformance run-svelte-vite requires a stable verified Svelte/Vite v1 snapshot".to_owned());
    }
    let report_digest = inspection
        .report_digest
        .expect("valid inspection has report digest");
    let result = svelte_vite_conformance_run_result(
        &report_digest,
        components.len(),
        screenshot_plan,
        test_plan,
    );
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("run result serializable")
        );
    } else {
        println!(
            "outcome: completed\nbaseline-verdict: nonConformant\nrelease-eligible: false\nrunner: pure-in-memory-static\ncomponents: {}",
            components.len()
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn vue_vite_planner_refuses_unsupported_snapshot(
    registry: &jacques_core::PresentationRegistry,
) -> bool {
    let Ok(snapshot) = WebWorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"vue":"3.5.13","vite":"6.4.3"}}"#.to_owned(),
        ),
        ("src/main.ts".to_owned(), "export {};\n".to_owned()),
    ]) else {
        return false;
    };
    plan_web_vite_presentation_bindings(&snapshot, WebFramework::Vue, registry).is_err()
}

fn react_capture_plan(plan: &jacques_adapter_react::ReactAdapterPlan) -> Option<&str> {
    plan.artifacts
        .iter()
        .find(|artifact| artifact.purpose == ReactArtifactPurpose::CapturePlan)
        .map(|artifact| artifact.contents.as_str())
}

fn react_test_plan(plan: &jacques_adapter_react::ReactAdapterPlan) -> Option<&str> {
    plan.artifacts
        .iter()
        .find(|artifact| artifact.purpose == ReactArtifactPurpose::TestPlan)
        .map(|artifact| artifact.contents.as_str())
}

fn web_capture_plan(plan: &jacques_adapter_web::Plan) -> Option<&str> {
    plan.artifacts
        .iter()
        .find(|artifact| artifact.purpose == WebArtifactPurpose::CapturePlan)
        .map(|artifact| artifact.contents.as_str())
}

fn web_test_plan(plan: &jacques_adapter_web::Plan) -> Option<&str> {
    plan.artifacts
        .iter()
        .find(|artifact| artifact.purpose == WebArtifactPurpose::TestPlan)
        .map(|artifact| artifact.contents.as_str())
}

fn solid_vite_planner_refuses_unsupported_snapshot(
    registry: &jacques_core::PresentationRegistry,
) -> bool {
    let Ok(snapshot) = WebWorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"solid-js":"1.9.15","vite":"6.4.3"}}"#.to_owned(),
        ),
        ("src/main.tsx".to_owned(), "export {};\n".to_owned()),
    ]) else {
        return false;
    };
    plan_web_vite_presentation_bindings(&snapshot, WebFramework::Solid, registry).is_err()
}

fn svelte_vite_planner_refuses_unsupported_snapshot(
    registry: &jacques_core::PresentationRegistry,
) -> bool {
    let Ok(snapshot) = WebWorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"svelte":"5.0.0","vite":"6.4.3"}}"#.to_owned(),
        ),
        ("src/main.ts".to_owned(), "export {};\n".to_owned()),
    ]) else {
        return false;
    };
    plan_web_vite_presentation_bindings(&snapshot, WebFramework::Svelte, registry).is_err()
}

fn react_vite_planner_refuses_unsupported_snapshot(
    registry: &jacques_core::PresentationRegistry,
) -> bool {
    let Ok(snapshot) = ReactWorkspaceSnapshot::new([
        (
            "package.json".to_owned(),
            r#"{"dependencies":{"react":"18.0.0","vite":"5.0.0"}}"#.to_owned(),
        ),
        (
            "src/main.jsx".to_owned(),
            "import { createRoot } from 'react-dom/client';\n".to_owned(),
        ),
    ]) else {
        return false;
    };
    plan_vite_presentation_bindings(&snapshot, registry).is_err()
}

fn react_vite_conformance_run_result(
    report_digest: &str,
    component_count: usize,
    screenshot_plan: &str,
    test_plan: &str,
) -> Value {
    let checks = [
        ("framework-detection", "observedPassed"),
        ("surface-root-detection", "observedPassed"),
        ("component-indexing", "observedPassed"),
        ("design-system-ownership-detection", "unsupported"),
        ("import-boundary-validation", "observedPassed"),
        ("presentation-binding-generation", "observedPassed"),
        ("development-preview-override-application", "unsupported"),
        ("component-inspection", "unsupported"),
        ("fixture-planning", "observedPassed"),
        ("screenshot-planning", "observedPassed"),
        ("static-validation", "observedPassed"),
        ("native-or-framework-build-invocation", "unsupported"),
        ("generated-file-validation", "observedPassed"),
        ("idempotent-installation", "unsupported"),
        ("safe-failure-when-unsupported", "observedPassed"),
    ];
    serde_json::json!({
        "schemaVersion": "jacques-adapter-conformance-run/v1",
        "kind": "jacques-adapter-conformance-run",
        "outcome": "completed",
        "scope": "react-vite-fixture-v1",
        "runner": {"id": "jacques/react-vite-in-memory-static", "mode": "pure-in-memory", "releaseEligible": false},
        "reportDigest": report_digest,
        "baselineVerdict": "nonConformant",
        "checks": checks.into_iter().map(|(requirement, status)| serde_json::json!({"requirement": requirement, "status": status})).collect::<Vec<_>>(),
        "receipts": [
            {"operation": "react-static-analysis", "status": "observedPassed", "componentCount": component_count},
            {"operation": "react-pure-planning", "status": "observedPassed"},
            {"operation": "screenshot-plan", "status": "observedPassed", "planDigest": content_digest(screenshot_plan.as_bytes())},
            {"operation": "test-plan", "status": "observedPassed", "planDigest": content_digest(test_plan.as_bytes())},
            {"operation": "unsupported-runtime-boundary", "status": "observedPassed"}
        ],
        "counts": {"observedPassed": 10, "observedFailed": 0, "unsupported": 5, "notRun": 0},
        "limitations": ["no-write", "no-process", "no-network", "no-browser", "no-runtime", "no-accessibility", "no-release-conformance"]
    })
}

fn vue_vite_conformance_run_result(
    report_digest: &str,
    component_count: usize,
    screenshot_plan: &str,
    test_plan: &str,
) -> Value {
    let checks = [
        ("framework-detection", "observedPassed"),
        ("surface-root-detection", "observedPassed"),
        ("component-indexing", "observedPassed"),
        ("design-system-ownership-detection", "unsupported"),
        ("import-boundary-validation", "observedPassed"),
        ("presentation-binding-generation", "observedPassed"),
        ("development-preview-override-application", "unsupported"),
        ("component-inspection", "unsupported"),
        ("fixture-planning", "observedPassed"),
        ("screenshot-planning", "observedPassed"),
        ("static-validation", "observedPassed"),
        ("native-or-framework-build-invocation", "unsupported"),
        ("generated-file-validation", "observedPassed"),
        ("idempotent-installation", "unsupported"),
        ("safe-failure-when-unsupported", "observedPassed"),
    ];
    serde_json::json!({
        "schemaVersion": "jacques-adapter-conformance-run/v1",
        "kind": "jacques-adapter-conformance-run",
        "outcome": "completed",
        "scope": "vue-vite-fixture-v1",
        "runner": {"id": "jacques/vue-vite-in-memory-static", "mode": "pure-in-memory", "releaseEligible": false},
        "reportDigest": report_digest,
        "baselineVerdict": "nonConformant",
        "checks": checks.into_iter().map(|(requirement, status)| serde_json::json!({"requirement": requirement, "status": status})).collect::<Vec<_>>(),
        "receipts": [
            {"operation": "vue-static-analysis", "status": "observedPassed", "componentCount": component_count},
            {"operation": "vue-pure-planning", "status": "observedPassed"},
            {"operation": "screenshot-plan", "status": "observedPassed", "planDigest": content_digest(screenshot_plan.as_bytes())},
            {"operation": "test-plan", "status": "observedPassed", "planDigest": content_digest(test_plan.as_bytes())},
            {"operation": "unsupported-runtime-boundary", "status": "observedPassed"}
        ],
        "counts": {"observedPassed": 10, "observedFailed": 0, "unsupported": 5, "notRun": 0},
        "limitations": ["no-write", "no-process", "no-network", "no-browser", "no-runtime", "no-accessibility", "no-release-conformance"]
    })
}

fn solid_vite_conformance_run_result(
    report_digest: &str,
    component_count: usize,
    screenshot_plan: &str,
    test_plan: &str,
) -> Value {
    let checks = [
        ("framework-detection", "observedPassed"),
        ("surface-root-detection", "observedPassed"),
        ("component-indexing", "observedPassed"),
        ("design-system-ownership-detection", "unsupported"),
        ("import-boundary-validation", "observedPassed"),
        ("presentation-binding-generation", "observedPassed"),
        ("development-preview-override-application", "unsupported"),
        ("component-inspection", "unsupported"),
        ("fixture-planning", "observedPassed"),
        ("screenshot-planning", "observedPassed"),
        ("static-validation", "observedPassed"),
        ("native-or-framework-build-invocation", "unsupported"),
        ("generated-file-validation", "observedPassed"),
        ("idempotent-installation", "unsupported"),
        ("safe-failure-when-unsupported", "observedPassed"),
    ];
    serde_json::json!({
        "schemaVersion": "jacques-adapter-conformance-run/v1", "kind": "jacques-adapter-conformance-run",
        "outcome": "completed", "scope": "solid-vite-fixture-v1",
        "runner": {"id": "jacques/solid-vite-in-memory-static", "mode": "pure-in-memory", "releaseEligible": false},
        "reportDigest": report_digest, "baselineVerdict": "nonConformant",
        "checks": checks.into_iter().map(|(requirement, status)| serde_json::json!({"requirement": requirement, "status": status})).collect::<Vec<_>>(),
        "receipts": [
            {"operation": "solid-static-analysis", "status": "observedPassed", "componentCount": component_count},
            {"operation": "solid-pure-planning", "status": "observedPassed"},
            {"operation": "screenshot-plan", "status": "observedPassed", "planDigest": content_digest(screenshot_plan.as_bytes())},
            {"operation": "test-plan", "status": "observedPassed", "planDigest": content_digest(test_plan.as_bytes())},
            {"operation": "unsupported-runtime-boundary", "status": "observedPassed"}
        ],
        "counts": {"observedPassed": 10, "observedFailed": 0, "unsupported": 5, "notRun": 0},
        "limitations": ["no-write", "no-process", "no-network", "no-browser", "no-runtime", "no-accessibility", "no-release-conformance"]
    })
}

fn svelte_vite_conformance_run_result(
    report_digest: &str,
    component_count: usize,
    screenshot_plan: &str,
    test_plan: &str,
) -> Value {
    let checks = [
        ("framework-detection", "observedPassed"),
        ("surface-root-detection", "observedPassed"),
        ("component-indexing", "observedPassed"),
        ("design-system-ownership-detection", "unsupported"),
        ("import-boundary-validation", "observedPassed"),
        ("presentation-binding-generation", "observedPassed"),
        ("development-preview-override-application", "unsupported"),
        ("component-inspection", "unsupported"),
        ("fixture-planning", "observedPassed"),
        ("screenshot-planning", "observedPassed"),
        ("static-validation", "observedPassed"),
        ("native-or-framework-build-invocation", "unsupported"),
        ("generated-file-validation", "observedPassed"),
        ("idempotent-installation", "unsupported"),
        ("safe-failure-when-unsupported", "observedPassed"),
    ];
    serde_json::json!({
        "schemaVersion": "jacques-adapter-conformance-run/v1", "kind": "jacques-adapter-conformance-run",
        "outcome": "completed", "scope": "svelte-vite-fixture-v1",
        "runner": {"id": "jacques/svelte-vite-in-memory-static", "mode": "pure-in-memory", "releaseEligible": false},
        "reportDigest": report_digest, "baselineVerdict": "nonConformant",
        "checks": checks.into_iter().map(|(requirement, status)| serde_json::json!({"requirement": requirement, "status": status})).collect::<Vec<_>>(),
        "receipts": [
            {"operation": "svelte-static-analysis", "status": "observedPassed", "componentCount": component_count},
            {"operation": "svelte-pure-planning", "status": "observedPassed"},
            {"operation": "screenshot-plan", "status": "observedPassed", "planDigest": content_digest(screenshot_plan.as_bytes())},
            {"operation": "test-plan", "status": "observedPassed", "planDigest": content_digest(test_plan.as_bytes())},
            {"operation": "unsupported-runtime-boundary", "status": "observedPassed"}
        ],
        "counts": {"observedPassed": 10, "observedFailed": 0, "unsupported": 5, "notRun": 0},
        "limitations": ["no-write", "no-process", "no-network", "no-browser", "no-runtime", "no-accessibility", "no-release-conformance"]
    })
}

fn inspect_adapter_conformance_command(
    arguments: &[String],
    command: &str,
) -> Result<ExitCode, String> {
    let (workspace_path, report_path, json) =
        parse_adapter_conformance_options(arguments, command)?;
    let inspection = inspect_adapter_conformance(Path::new(&workspace_path), &report_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection)
                .expect("adapter conformance inspection is serializable")
        );
    } else if inspection.is_valid() {
        let summary = inspection
            .summary
            .as_ref()
            .expect("valid adapter conformance inspection has a summary");
        println!("baseline-verdict: {}", summary.baseline_verdict.as_str());
        println!("runner: not-implemented");
        println!("passed: {}", summary.counts.passed);
        println!("failed: {}", summary.counts.failed);
        println!("unsupported: {}", summary.counts.unsupported);
        println!("not-run: {}", summary.counts.not_run);
        print_report(&inspection.report);
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_adapter_conformance_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut report = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                if workspace.is_some() {
                    return Err(
                        "adapter conformance --workspace may be specified only once".to_owned()
                    );
                }
                workspace = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or("adapter conformance --workspace requires a directory")?
                        .clone(),
                );
            }
            "--report" => {
                index += 1;
                if report.is_some() {
                    return Err(
                        "adapter conformance --report may be specified only once".to_owned()
                    );
                }
                report = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or(
                            "adapter conformance --report requires a repository-relative report path",
                        )?
                        .clone(),
                );
            }
            "--json" if json => {
                return Err("adapter conformance --json may be specified only once".to_owned());
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err("unknown adapter conformance option".to_owned());
            }
            _ => return Err(format!("unexpected adapter conformance {command} argument")),
        }
        index += 1;
    }
    let workspace = workspace.ok_or("adapter conformance requires --workspace <dir>")?;
    let report = report.ok_or_else(|| {
        format!("adapter conformance {command} requires --report <repository-relative-path>")
    })?;
    Ok((workspace, report, json))
}

fn design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(
            "design requires 'plan', 'apply', 'contract', 'affinity', or an adapter operation such as 'inspect <adapter>'"
                .to_owned(),
        );
    };
    match command {
        "plan" => design_plan_command(&arguments[1..]),
        "apply" => design_apply_command(&arguments[1..]),
        "contract" => design_contract_command(&arguments[1..]),
        "affinity" => affinity_design_command(&arguments[1..]),
        "penpot" => penpot_design_command(&arguments[1..]),
        "figma" => figma_design_command(&arguments[1..]),
        "screenshot" => screenshot_design_command(&arguments[1..]),
        "html" => html_design_command(&arguments[1..]),
        "asset" => asset_design_command(&arguments[1..]),
        "mcp-source" => mcp_source_design_command(&arguments[1..]),
        "context" => context_packet_design_command(&arguments[1..]),
        "import" if arguments.get(1).is_some_and(|source| source == "stitch") => {
            stitch_import_command(&arguments[2..])
        }
        "inspect" | "validate" | "package" | "import" | "diff" | "watch" => {
            design_source_operation_command(command, &arguments[1..])
        }
        unknown => Err(format!("unknown design command '{unknown}'")),
    }
}

fn stitch_import_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace_path = ".";
    let mut source_path = None;
    let mut target_path = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace_path = arguments
                    .get(index)
                    .ok_or("--workspace requires a directory")?;
            }
            "--source" => {
                index += 1;
                source_path = Some(
                    arguments
                        .get(index)
                        .ok_or("--source requires a repository-relative DESIGN.md path")?,
                );
            }
            "--target" => {
                index += 1;
                target_path = Some(
                    arguments
                        .get(index)
                        .ok_or("--target requires a manifest-declared DESIGN.md path")?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design import stitch argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let source_path = source_path
        .ok_or("design import stitch requires --source <repository-relative-DESIGN.md>")?;
    let target_path = target_path
        .ok_or("design import stitch requires --target <manifest-declared-DESIGN.md>")?;
    let plan = plan_stitch_import(Path::new(workspace_path), source_path, target_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&plan).expect("Stitch import plan is serializable")
        );
    } else {
        println!("{}", plan.classification);
        for loss in &plan.losses {
            println!("loss: {} ({})", loss.pointer, loss.reason);
        }
        for item in &plan.manual_reconciliation {
            println!("manual: {item}");
        }
        for diagnostic in &plan.diagnostics {
            println!("unavailable: {diagnostic}");
        }
    }
    Ok(if plan.is_compatible() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn design_source_operation_command(
    operation: &str,
    arguments: &[String],
) -> Result<ExitCode, String> {
    let Some(source) = arguments.first().map(String::as_str) else {
        return Err(format!(
            "design {operation} requires a design-source adapter"
        ));
    };
    match source {
        "affinity" => match operation {
            "inspect" => inspect_affinity_sidecar_command(&arguments[1..]),
            "validate" => validate_affinity_sidecar_command(&arguments[1..]),
            "package" | "import" | "diff" | "watch" => Err(format!(
                "design affinity {operation} is not implemented in the read-only v1 sidecar slice"
            )),
            _ => Err(format!("unknown design source operation '{operation}'")),
        },
        "penpot" => match operation {
            "inspect" => inspect_penpot_export_bundle_command(&arguments[1..]),
            "validate" => validate_penpot_export_bundle_command(&arguments[1..]),
            "package" | "import" | "diff" | "watch" => Err(format!(
                "design penpot {operation} is not implemented in the read-only v1 export-bundle slice"
            )),
            _ => Err(format!("unknown design source operation '{operation}'")),
        },
        "figma" => match operation {
            "inspect" => inspect_figma_export_bundle_command(&arguments[1..]),
            "validate" => validate_figma_export_bundle_command(&arguments[1..]),
            "package" | "import" | "diff" | "watch" => Err(format!(
                "design figma {operation} is not implemented in the read-only v1 export-bundle slice"
            )),
            _ => Err(format!("unknown design source operation '{operation}'")),
        },
        "screenshot" => match operation {
            "inspect" => inspect_screenshot_command(&arguments[1..]),
            "validate" => validate_screenshot_command(&arguments[1..]),
            unsupported => Err(format!(
                "design screenshot {unsupported} is not implemented in the read-only v1 intake slice"
            )),
        },
        "html" => match operation {
            "inspect" => inspect_html_command(&arguments[1..]),
            "validate" => validate_html_command(&arguments[1..]),
            unsupported => Err(format!(
                "design html {unsupported} is not implemented in the read-only v1 intake slice"
            )),
        },
        "asset" => match operation {
            "inspect" => inspect_asset_command(&arguments[1..]),
            "validate" => validate_asset_command(&arguments[1..]),
            _ => Err(
                "design asset supports only read-only inspect and validate in the v1 intake slice"
                .to_owned(),
            ),
        },
        "mcp-source" => match operation {
            "inspect" => inspect_mcp_source_command(&arguments[1..]),
            "validate" => validate_mcp_source_command(&arguments[1..]),
            _ => Err(
                "design mcp-source supports only read-only inspect and validate in the offline v1 snapshot intake slice"
                    .to_owned(),
            ),
        },
        "context" => match operation {
            "inspect" => inspect_context_packet_command(&arguments[1..]),
            "validate" => validate_context_packet_command(&arguments[1..]),
            _ => Err("design context supports only read-only inspect and validate in the offline v1 packet slice".to_owned()),
        },
        unknown => Err(format!("unknown design-source adapter '{unknown}'")),
    }
}

fn context_packet_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design context requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_context_packet_command(&arguments[1..]),
        "validate" => validate_context_packet_command(&arguments[1..]),
        _ => Err("design context supports only read-only inspect and validate in the offline v1 packet slice".to_owned()),
    }
}

fn inspect_context_packet_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, packet_path, json) = parse_context_packet_options(arguments, "inspect")?;
    let inspection = inspect_context_packet(Path::new(&workspace_path), &packet_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("context packet inspection is serializable")
        );
    } else if inspection.is_valid() {
        let summary = inspection
            .summary
            .as_ref()
            .expect("valid context packet inspection has a summary");
        println!("consumers: {}", summary.consumer_count);
        println!("materials: {}", summary.material_count);
        print_report(&inspection.report);
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_context_packet_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, packet_path, json) = parse_context_packet_options(arguments, "validate")?;
    let inspection = inspect_context_packet(Path::new(&workspace_path), &packet_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_context_packet_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut packet = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                if workspace.is_some() {
                    return Err("design context --workspace may be specified only once".to_owned());
                }
                workspace = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or("design context --workspace requires a directory")?
                        .clone(),
                );
            }
            "--packet" => {
                index += 1;
                if packet.is_some() {
                    return Err("design context --packet may be specified only once".to_owned());
                }
                packet = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or(
                            "design context --packet requires a repository-relative packet path",
                        )?
                        .clone(),
                );
            }
            "--json" if json => {
                return Err("design context --json may be specified only once".to_owned());
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err("unknown design context option".to_owned());
            }
            _ => return Err(format!("unexpected design context {command} argument")),
        }
        index += 1;
    }
    Ok((
        workspace.ok_or("design context requires --workspace <dir>")?,
        packet.ok_or_else(|| {
            format!("design context {command} requires --packet <repository-relative-path>")
        })?,
        json,
    ))
}

fn mcp_source_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design mcp-source requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_mcp_source_command(&arguments[1..]),
        "validate" => validate_mcp_source_command(&arguments[1..]),
        _ => Err(
            "design mcp-source supports only read-only inspect and validate in the offline v1 snapshot intake slice"
                .to_owned(),
        ),
    }
}

fn inspect_mcp_source_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_mcp_source_options(arguments, "inspect")?;
    let inspection = inspect_mcp_design_source(Path::new(&workspace_path), &descriptor_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("MCP source inspection is serializable")
        );
    } else if inspection.is_valid() {
        let summary = inspection
            .summary
            .as_ref()
            .expect("valid MCP source inspection has a summary");
        println!("artifacts: {}", summary.artifact_count);
        println!("payload-verification: {}", summary.payload_verification);
        print_report(&inspection.report);
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_mcp_source_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_mcp_source_options(arguments, "validate")?;
    let inspection = inspect_mcp_design_source(Path::new(&workspace_path), &descriptor_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_mcp_source_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut descriptor = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                if workspace.is_some() {
                    return Err(
                        "design mcp-source --workspace may be specified only once".to_owned()
                    );
                }
                workspace = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or("design mcp-source --workspace requires a directory")?
                        .clone(),
                );
            }
            "--descriptor" => {
                index += 1;
                if descriptor.is_some() {
                    return Err(
                        "design mcp-source --descriptor may be specified only once".to_owned()
                    );
                }
                descriptor = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or(
                            "design mcp-source --descriptor requires a repository-relative descriptor path",
                        )?
                        .clone(),
                );
            }
            "--json" if json => {
                return Err("design mcp-source --json may be specified only once".to_owned());
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err("unknown design mcp-source option".to_owned());
            }
            _ => {
                return Err(format!("unexpected design mcp-source {command} argument"));
            }
        }
        index += 1;
    }
    let workspace = workspace.ok_or("design mcp-source requires --workspace <dir>")?;
    let descriptor = descriptor.ok_or_else(|| {
        format!("design mcp-source {command} requires --descriptor <repository-relative-path>")
    })?;
    Ok((workspace, descriptor, json))
}

fn asset_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design asset requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_asset_command(&arguments[1..]),
        "validate" => validate_asset_command(&arguments[1..]),
        _ => Err(
            "design asset supports only read-only inspect and validate in the v1 intake slice"
                .to_owned(),
        ),
    }
}

fn inspect_asset_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_asset_options(arguments, "inspect")?;
    let inspection = inspect_asset_intake(Path::new(&workspace_path), &descriptor_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("asset inspection is serializable")
        );
    } else if inspection.is_valid() {
        let asset = inspection
            .asset
            .as_ref()
            .expect("valid asset inspection has metadata");
        let descriptor = inspection
            .descriptor_path
            .as_deref()
            .expect("valid asset inspection has descriptor path");
        let format = match asset.format {
            jacques_core::AssetFormat::Svg => "svg",
            jacques_core::AssetFormat::Pdf => "pdf",
        };
        println!("descriptor: {descriptor}");
        println!("asset: {} ({format})", asset.path);
        println!("content-security: {}", asset.content_security);
        print_report(&inspection.report);
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_asset_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_asset_options(arguments, "validate")?;
    let inspection = inspect_asset_intake(Path::new(&workspace_path), &descriptor_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_asset_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = None;
    let mut descriptor = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                if workspace.is_some() {
                    return Err("design asset --workspace may be specified only once".to_owned());
                }
                workspace = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or("design asset --workspace requires a directory")?
                        .clone(),
                );
            }
            "--descriptor" => {
                index += 1;
                if descriptor.is_some() {
                    return Err("design asset --descriptor may be specified only once".to_owned());
                }
                descriptor = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or(
                            "design asset --descriptor requires a repository-relative descriptor path",
                        )?
                        .clone(),
                );
            }
            "--json" if json => {
                return Err("design asset --json may be specified only once".to_owned());
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err("unknown design asset option".to_owned());
            }
            _ => {
                return Err(format!("unexpected design asset {command} argument"));
            }
        }
        index += 1;
    }
    let workspace = workspace.ok_or("design asset requires --workspace <dir>")?;
    let descriptor = descriptor.ok_or_else(|| {
        format!("design asset {command} requires --descriptor <repository-relative-path>")
    })?;
    Ok((workspace, descriptor, json))
}

fn html_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design html requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_html_command(&arguments[1..]),
        "validate" => validate_html_command(&arguments[1..]),
        unsupported => Err(format!(
            "design html {unsupported} is not implemented in the read-only v1 intake slice"
        )),
    }
}

fn inspect_html_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_html_options(arguments, "inspect")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_html_intake(&workspace, &descriptor_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("HTML inspection is serializable")
        );
    } else {
        println!("descriptor: {}", inspection.descriptor_path);
        if let Some(metadata) = &inspection.metadata {
            println!("html: {}", metadata.path);
        }
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_html_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_html_options(arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_html_intake(&workspace, &descriptor_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_html_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut descriptor = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("design html --workspace requires a directory")?,
                );
            }
            "--descriptor" => {
                index += 1;
                descriptor = Some(
                    arguments
                        .get(index)
                        .ok_or("design html --descriptor requires a repository-relative path")?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design html {command} argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let descriptor = descriptor.ok_or_else(|| {
        format!("design html {command} requires --descriptor <repository-relative-path>")
    })?;
    Ok((workspace, descriptor, json))
}

fn screenshot_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design screenshot requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_screenshot_command(&arguments[1..]),
        "validate" => validate_screenshot_command(&arguments[1..]),
        unsupported => Err(format!(
            "design screenshot {unsupported} is not implemented in the read-only v1 intake slice"
        )),
    }
}

fn inspect_screenshot_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_screenshot_options(arguments, "inspect")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_screenshot_intake(&workspace, &descriptor_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("screenshot inspection is serializable")
        );
    } else {
        println!("descriptor: {}", inspection.descriptor_path);
        if let Some(metadata) = &inspection.metadata {
            println!(
                "image: {} {}x{}",
                metadata.path, metadata.width, metadata.height
            );
        }
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_screenshot_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, descriptor_path, json) = parse_screenshot_options(arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_screenshot_intake(&workspace, &descriptor_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_screenshot_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut descriptor = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("design screenshot --workspace requires a directory")?,
                );
            }
            "--descriptor" => {
                index += 1;
                descriptor = Some(
                    arguments
                        .get(index)
                        .ok_or(
                            "design screenshot --descriptor requires a repository-relative path",
                        )?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design screenshot {command} argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let descriptor = descriptor.ok_or_else(|| {
        format!("design screenshot {command} requires --descriptor <repository-relative-path>")
    })?;
    Ok((workspace, descriptor, json))
}

fn affinity_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design affinity requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_affinity_sidecar_command(&arguments[1..]),
        "validate" => validate_affinity_sidecar_command(&arguments[1..]),
        "package" | "import" | "diff" | "watch" => Err(format!(
            "design affinity {command} is not implemented in the read-only v1 sidecar slice"
        )),
        unknown => Err(format!("unknown design affinity command '{unknown}'")),
    }
}

fn penpot_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design penpot requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_penpot_export_bundle_command(&arguments[1..]),
        "validate" => validate_penpot_export_bundle_command(&arguments[1..]),
        "package" | "import" | "diff" | "watch" => Err(format!(
            "design penpot {command} is not implemented in the read-only v1 export-bundle slice"
        )),
        unknown => Err(format!("unknown design penpot command '{unknown}'")),
    }
}

fn inspect_penpot_export_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, bundle_path, json) = parse_penpot_options(arguments, "inspect")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_penpot_export_bundle(&workspace, &bundle_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("Penpot inspection is serializable")
        );
    } else {
        println!("bundle: {}", inspection.bundle_path);
        if let Some(source) = &inspection.source {
            println!("source: {}", source.path);
        }
        println!("exports: {}", inspection.exports.len());
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_penpot_export_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, bundle_path, json) = parse_penpot_options(arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_penpot_export_bundle(&workspace, &bundle_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_penpot_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut bundle = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("design penpot --workspace requires a directory")?,
                );
            }
            "--bundle" => {
                index += 1;
                bundle = Some(
                    arguments
                        .get(index)
                        .ok_or("design penpot --bundle requires a repository-relative path")?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design penpot {command} argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let bundle = bundle.ok_or_else(|| {
        format!("design penpot {command} requires --bundle <repository-relative-path>")
    })?;
    Ok((workspace, bundle, json))
}

fn figma_design_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("design figma requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_figma_export_bundle_command(&arguments[1..]),
        "validate" => validate_figma_export_bundle_command(&arguments[1..]),
        "package" | "import" | "diff" | "watch" => Err(format!(
            "design figma {command} is not implemented in the read-only v1 export-bundle slice"
        )),
        unknown => Err(format!("unknown design figma command '{unknown}'")),
    }
}

fn inspect_affinity_sidecar_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, sidecar_path, json) = parse_affinity_options(arguments, "inspect")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_affinity_sidecar(&workspace, &sidecar_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("Affinity inspection is serializable")
        );
    } else {
        println!("sidecar: {}", inspection.sidecar_path);
        if let Some(source) = &inspection.source {
            println!("source: {}", source.path);
        }
        println!("exports: {}", inspection.exports.len());
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_affinity_sidecar_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, sidecar_path, json) = parse_affinity_options(arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_affinity_sidecar(&workspace, &sidecar_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn inspect_figma_export_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, bundle_path, json) = parse_figma_options(arguments, "inspect")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_figma_export_bundle(&workspace, &bundle_path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&inspection).expect("Figma inspection is serializable")
        );
    } else {
        println!("bundle: {}", inspection.bundle_path);
        if let Some(source) = &inspection.source {
            println!("source: {}", source.path);
        }
        println!("exports: {}", inspection.exports.len());
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_figma_export_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, bundle_path, json) = parse_figma_options(arguments, "validate")?;
    let workspace = load_workspace(&workspace_path).map_err(|error| error.to_string())?;
    let inspection = inspect_figma_export_bundle(&workspace, &bundle_path);
    if json {
        println!("{}", report_as_json(&inspection.report));
    } else {
        print_report(&inspection.report);
    }
    Ok(if inspection.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_affinity_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut sidecar = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("design affinity --workspace requires a directory")?,
                );
            }
            "--sidecar" => {
                index += 1;
                sidecar = Some(
                    arguments
                        .get(index)
                        .ok_or("design affinity --sidecar requires a repository-relative path")?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design affinity {command} argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let sidecar = sidecar.ok_or_else(|| {
        format!("design affinity {command} requires --sidecar <repository-relative-path>")
    })?;
    Ok((workspace, sidecar, json))
}

fn parse_figma_options(
    arguments: &[String],
    command: &str,
) -> Result<(String, String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut bundle = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or("design figma --workspace requires a directory")?,
                );
            }
            "--bundle" => {
                index += 1;
                bundle = Some(
                    arguments
                        .get(index)
                        .ok_or("design figma --bundle requires a repository-relative path")?
                        .clone(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design figma {command} argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let bundle = bundle.ok_or_else(|| {
        format!("design figma {command} requires --bundle <repository-relative-path>")
    })?;
    Ok((workspace, bundle, json))
}

fn design_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(
            "design contract requires 'inspect', 'validate', 'export', or 'flatten'".to_owned(),
        );
    };
    match command {
        "inspect" => inspect_design_contract_command(&arguments[1..]),
        "validate" => validate_design_contract_command(&arguments[1..]),
        "export" => export_design_contract_command(&arguments[1..]),
        "flatten" => flatten_design_contract_command(&arguments[1..]),
        unknown => Err(format!("unknown design contract command '{unknown}'")),
    }
}

fn flatten_design_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut surface = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or("design contract flatten --workspace requires a directory")?,
                );
            }
            "--surface" => {
                index += 1;
                surface = Some(
                    arguments
                        .get(index)
                        .filter(|value| !value.starts_with('-'))
                        .ok_or(
                            "design contract flatten --surface requires a declared surface id",
                        )?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                return Err(format!(
                    "unexpected design contract flatten argument '{value}'"
                ));
            }
        }
        index += 1;
    }
    let workspace = workspace.ok_or("design contract flatten requires --workspace <dir>")?;
    let surface = surface.ok_or("design contract flatten requires --surface <declared-id>")?;
    let result = flatten_design_contract(Path::new(workspace), surface);
    if json {
        println!(
            "{}",
            serde_json::to_string(&result).expect("flatten result is serializable")
        );
    } else if let Some(source) = &result.source {
        print!("{source}");
    } else {
        print_report(&ValidationReport::new(result.diagnostics.clone()));
    }
    Ok(if result.is_lossless() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn inspect_design_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (path, json) = parse_design_contract_path_arguments(arguments, "design contract inspect")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_design_contract(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        println!(
            "{}",
            design_contract_validation_as_json(&validation, &report)
        );
    } else {
        println!("frontmatter: {}", validation.has_frontmatter);
        println!("x-jacques: {}", validation.has_jacques_extension);
        print_report(&report);
    }
    Ok(if validation.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_design_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (path, json) = parse_design_contract_path_arguments(arguments, "design contract validate")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_design_contract(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        println!(
            "{}",
            design_contract_validation_as_json(&validation, &report)
        );
    } else {
        print_report(&report);
    }
    Ok(if validation.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn parse_design_contract_path_arguments<'a>(
    arguments: &'a [String],
    command: &str,
) -> Result<(&'a str, bool), String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(format!("{command} requires exactly one input path"));
                }
            }
        }
    }
    Ok((
        path.ok_or_else(|| format!("{command} requires exactly one input path"))?,
        json,
    ))
}

fn export_design_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut profile = None;
    let mut target = None;
    let mut path = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--profile" => {
                index += 1;
                profile = Some(
                    arguments
                        .get(index)
                        .ok_or("design contract export --profile requires a profile")?
                        .as_str(),
                );
            }
            "--target" => {
                index += 1;
                target = Some(
                    arguments
                        .get(index)
                        .ok_or("design contract export --target requires a target")?
                        .as_str(),
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err("design contract export requires exactly one input path".to_owned());
                }
            }
        }
        index += 1;
    }

    let path = path.ok_or("design contract export requires exactly one input path")?;
    match (profile, target) {
        (Some(_), Some(_)) => {
            Err("design contract export accepts either --profile or --target, not both".to_owned())
        }
        (Some(profile), None) => export_design_contract_profile(profile, path, json),
        (None, Some("dtcg")) => export_dtcg_projection(path, json),
        (None, Some(target)) => Err(format!("unknown design contract export target '{target}'")),
        (None, None) => Err(
            "design contract export requires --profile strict-stitch|extended-jacques or --target dtcg"
                .to_owned(),
        ),
    }
}

fn export_design_contract_profile(
    profile: &str,
    path: &str,
    json: bool,
) -> Result<ExitCode, String> {
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let export = match profile {
        "strict-stitch" => export_strict_stitch(&source),
        "extended-jacques" => export_extended_jacques(&source),
        _ => return Err(format!("unknown DESIGN.md export profile '{profile}'")),
    };
    let report = report_with_document_path(&export.report, path);
    if json {
        println!("{}", design_contract_export_as_json(&export, &report));
    } else if let Some(output) = &export.source {
        print!("{output}");
        print_design_contract_losses_to_stderr(&export);
        print_report_to_stderr(&report);
    } else {
        print_report(&report);
    }
    Ok(if export.source.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn export_dtcg_projection(path: &str, json: bool) -> Result<ExitCode, String> {
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let registry_validation = validate_presentation_registry_yaml(&source);
    if !registry_validation.is_valid() {
        let report = report_with_document_path(&registry_validation.report, path);
        if json {
            println!("{}", report_as_json(&report));
        } else {
            print_report(&report);
        }
        return Ok(ExitCode::from(1));
    }
    let registry = registry_validation
        .registry
        .expect("a valid registry validation returns a registry");
    let projection = project_dtcg_2025_10(&registry);
    let report = report_with_document_path(&projection.report, path);
    if json {
        println!("{}", dtcg_projection_as_json(&projection, &report));
    } else if let Some(output) = &projection.source {
        print!("{output}");
        print_report_to_stderr(&report);
    } else {
        print_report(&report);
    }
    Ok(if projection.is_available() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn design_plan_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = ".";
    let mut target_path = None;
    let mut contents_file = None;
    let mut json = false;
    let mut index = 0;

    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments
                    .get(index)
                    .ok_or("--workspace requires a directory")?;
            }
            "--path" => {
                index += 1;
                target_path = Some(
                    arguments
                        .get(index)
                        .ok_or("--path requires a declared DESIGN.md path")?,
                );
            }
            "--contents-file" => {
                index += 1;
                contents_file = Some(
                    arguments
                        .get(index)
                        .ok_or("--contents-file requires a UTF-8 file")?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected design plan argument '{value}'")),
        }
        index += 1;
    }

    let target_path = target_path.ok_or("design plan requires --path <declared-DESIGN.md>")?;
    let contents_file = contents_file.ok_or("design plan requires --contents-file <UTF8-file>")?;
    let contents = fs::read_to_string(contents_file).map_err(|error| error.to_string())?;
    let workspace = load_workspace(workspace).map_err(|error| error.to_string())?;
    let envelope = plan_design_replace(
        &workspace,
        &DesignReplaceRequest {
            path: target_path.to_owned(),
            contents,
        },
    );
    print_operation(&envelope, json);
    Ok(operation_exit_code(&envelope))
}

fn design_apply_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = ".";
    let mut plan_file = None;
    let mut json = false;
    let mut index = 0;

    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments
                    .get(index)
                    .ok_or("--workspace requires a directory")?;
            }
            "--plan-file" => {
                index += 1;
                plan_file = Some(
                    arguments
                        .get(index)
                        .ok_or("--plan-file requires plan JSON")?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected design apply argument '{value}'")),
        }
        index += 1;
    }

    let plan_file = plan_file.ok_or("design apply requires --plan-file <plan.json>")?;
    let source = fs::read_to_string(plan_file).map_err(|error| error.to_string())?;
    let changeset = deserialize_design_plan(&source)?;
    let workspace = load_workspace(workspace).map_err(|error| error.to_string())?;
    let envelope = apply_design_replace(&workspace, &changeset);
    print_operation(&envelope, json);
    Ok(operation_exit_code(&envelope))
}

fn deserialize_design_plan(source: &str) -> Result<ChangeSet, String> {
    let value = serde_json::from_str::<Value>(source)
        .map_err(|error| format!("plan file is not valid JSON: {error}"))?;
    let object = value
        .as_object()
        .ok_or("plan file must contain a JSON object".to_owned())?;
    let has_envelope_field = [
        "schemaVersion",
        "operation",
        "outcome",
        "diagnostics",
        "changeset",
        "artifacts",
        "evidence",
    ]
    .iter()
    .any(|field| object.contains_key(*field));

    if has_envelope_field {
        let envelope = serde_json::from_value::<OperationEnvelope>(value).map_err(|error| {
            format!("plan envelope could not be parsed as an operation envelope: {error}")
        })?;
        if envelope.schema_version != OPERATION_SCHEMA_VERSION {
            return Err(format!(
                "plan envelope schemaVersion '{}' is unsupported; expected '{OPERATION_SCHEMA_VERSION}'",
                envelope.schema_version
            ));
        }
        if !envelope.invariant_report().is_valid() {
            return Err("plan envelope violates operation-protocol invariants".to_owned());
        }
        if envelope.operation == OperationName::Plan
            && envelope.outcome == OperationOutcome::Planned
        {
            return envelope
                .changeset
                .ok_or("planned operation envelope does not contain a changeset".to_owned());
        }
        return Err("plan file must contain a planned design operation envelope".to_owned());
    }
    serde_json::from_value::<ChangeSet>(value).map_err(|error| {
        format!(
            "plan file must contain a planned operation envelope or bare changeset JSON: {error}"
        )
    })
}

struct LocalLockfileInputs {
    manifest: JacquesManifest,
    manifest_digest: String,
    registry_snapshot: Option<RegistrySnapshot>,
    brand_snapshot: Option<BrandSnapshotSnapshot>,
}

fn brand_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("brand requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "inspect" => inspect_brand_snapshot_command(&arguments[1..]),
        "validate" => validate_brand_snapshot_command(&arguments[1..]),
        unknown => Err(format!("unknown brand command '{unknown}'")),
    }
}

fn inspect_brand_snapshot_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [path] = arguments else {
        return Err("brand inspect requires exactly one brand-snapshot YAML path".to_owned());
    };
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_brand_snapshot_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if let Some(snapshot) = &validation.snapshot {
        println!("id: {}", snapshot.id);
        println!("version: {}", snapshot.version);
        println!("source id: {}", snapshot.provenance.source_id);
        println!("content hash: {}", snapshot.provenance.content_hash);
        println!("colors: {}", snapshot.colors.len());
        println!("typefaces: {}", snapshot.typography.families.len());
        println!("assets: {}", snapshot.assets.len());
        println!("semantic roles: {}", snapshot.semantic_roles.len());
    }
    if !report.is_valid() {
        print_report(&report);
    }
    Ok(if validation.snapshot.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_brand_snapshot_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "brand validate requires exactly one brand-snapshot YAML path".to_owned(),
                    );
                }
            }
        }
    }
    let path = path.ok_or("brand validate requires exactly one brand-snapshot YAML path")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_brand_snapshot_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }
    Ok(if validation.snapshot.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn change_command(arguments: &[String]) -> Result<ExitCode, String> {
    let json = arguments.iter().any(|argument| argument == "--json");
    let result = change_command_inner(arguments);
    let raw_validate_argument_error = arguments
        .first()
        .is_some_and(|command| command == "validate");
    if json && !raw_validate_argument_error {
        return match result {
            Ok(exit_code) => Ok(exit_code),
            Err(_) => Ok(change_error("invalid request")),
        };
    }
    result
}

fn change_command_inner(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("change requires 'inspect', 'validate', 'plan', or 'apply'".to_owned());
    };
    match command {
        "inspect" => inspect_ui_change_packet_command(&arguments[1..]),
        "validate" => validate_ui_change_packet_command(&arguments[1..]),
        "plan" => change_plan_command(&arguments[1..]),
        "apply" => change_apply_command(&arguments[1..]),
        unknown => Err(format!("unknown change command '{unknown}'")),
    }
}

const CHANGE_INPUT_MAX: usize = 16 * 1024 * 1024;

fn change_plan_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace, packet, path, contents, json) = parse_change_plan_arguments(arguments)?;
    if !json {
        return Err("change plan requires --json to prevent accidental content output".to_owned());
    }
    let root = ReadOnlyWorkspace::open(Path::new(&workspace))?;
    let packet_source = root.read_relative_utf8(&packet, CHANGE_INPUT_MAX)?;
    if !validate_ui_change_packet_yaml(&packet_source).is_valid() {
        return Ok(change_error("invalid plan"));
    }
    let manifest_source = root.read_relative_utf8("jacques.yaml", CHANGE_INPUT_MAX)?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Ok(change_error("invalid plan"));
    }
    let manifest = manifest_validation.manifest.ok_or("invalid plan")?;
    let target_source = root.read_relative_utf8(&path, CHANGE_INPUT_MAX)?;
    let desired = root.read_relative_utf8(&contents, CHANGE_INPUT_MAX)?;
    let registry = match &manifest.design.registry {
        Some(path) => {
            let source = root.read_relative_bytes(path, CHANGE_INPUT_MAX)?;
            if !validate_presentation_registry_yaml(
                std::str::from_utf8(&source).map_err(|_| "invalid plan")?,
            )
            .is_valid()
            {
                return Ok(change_error("invalid plan"));
            }
            Some(ChangePlanMaterial {
                path: path.clone(),
                sha256: content_digest(&source),
            })
        }
        None => None,
    };
    let plan = plan_review_bound_change(
        ChangePlanMaterial {
            path: packet,
            sha256: content_digest(packet_source.as_bytes()),
        },
        ChangePlanMaterial {
            path: "jacques.yaml".to_owned(),
            sha256: content_digest(manifest_source.as_bytes()),
        },
        registry,
        &DesignDocumentSnapshot {
            path: path.clone(),
            contents: target_source,
        },
        &DesignReplaceRequest {
            path,
            contents: desired,
        },
        &manifest,
    )
    .map_err(|_| "invalid plan".to_owned())?;
    let artifact =
        persist_review_bound_change_plan(root, &plan).map_err(|_| "invalid plan".to_owned())?;
    println!(
        "{}",
        serde_json::to_string(&serde_json::json!({
            "schemaVersion": "jacques-change-plan-result/v1",
            "outcome": "planned",
            "privatePlan": artifact,
            "plan": redacted_change_plan(&plan),
        }))
        .expect("redacted plan result serializes")
    );
    Ok(ExitCode::SUCCESS)
}

fn parse_change_plan_arguments(
    arguments: &[String],
) -> Result<(String, String, String, String, bool), String> {
    let mut workspace = None;
    let mut packet = None;
    let mut path = None;
    let mut contents = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments.get(index).cloned();
            }
            "--packet" => {
                index += 1;
                packet = arguments.get(index).cloned();
            }
            "--path" => {
                index += 1;
                path = arguments.get(index).cloned();
            }
            "--contents-file" => {
                index += 1;
                contents = arguments.get(index).cloned();
            }
            "--json" => json = true,
            value => return Err(format!("unknown option '{value}'")),
        }
        index += 1;
    }
    Ok((
        workspace.ok_or("change plan requires --workspace <root>")?,
        packet.ok_or("change plan requires --packet <repo-relative YAML>")?,
        path.ok_or("change plan requires --path <declared DESIGN.md>")?,
        contents.ok_or("change plan requires --contents-file <repo-relative UTF8>")?,
        json,
    ))
}

fn change_apply_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut plan_file = None;
    let mut evidence = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments.get(index).cloned();
            }
            "--plan-file" => {
                index += 1;
                plan_file = arguments.get(index).cloned();
            }
            "--review-evidence" => {
                index += 1;
                evidence = arguments.get(index).cloned();
            }
            "--json" => json = true,
            value => return Err(format!("unknown option '{value}'")),
        }
        index += 1;
    }
    if !json {
        return Err("change apply requires --json to prevent accidental content output".to_owned());
    }
    let workspace = workspace.ok_or("change apply requires --workspace <root>")?;
    let plan_file = plan_file.ok_or("change apply requires --plan-file <repo-relative JSON>")?;
    let evidence =
        evidence.ok_or("change apply requires --review-evidence <repo-relative YAML>")?;
    let root = ReadOnlyWorkspace::open(Path::new(&workspace))?;
    let change = match ReviewedDesignChange::open(
        root,
        ReviewedDesignChangeRequest {
            plan_file,
            review_evidence: evidence,
        },
    ) {
        Ok(change) => change,
        Err(error) => return Ok(change_error(error.reason())),
    };
    let result = match change.apply() {
        Ok(result) => result,
        Err(error) => return Ok(change_error(error.reason())),
    };
    println!(
        "{}",
        serde_json::to_string(&result.redacted_operation_value())
            .expect("redacted operation serializes")
    );
    Ok(
        if result.outcome() == ReviewedDesignChangeApplyOutcome::Refused {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        },
    )
}

fn redacted_change_plan(plan: &ChangePlan) -> Value {
    let mut value = serde_json::to_value(plan).expect("plan serializes");
    if let Some(operation) = value
        .pointer_mut("/changeset/operations/0")
        .and_then(Value::as_object_mut)
    {
        operation.remove("contents");
    }
    value
}

fn change_error(reason: &str) -> ExitCode {
    println!(
        "{}",
        serde_json::json!({"schemaVersion":"jacques-change-apply/v1", "outcome":"refused", "reason":reason})
    );
    ExitCode::from(1)
}

fn review_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("review requires 'inspect', 'validate', or 'evidence'".to_owned());
    };
    match command {
        "inspect" => inspect_review_bundle_command(&arguments[1..]),
        "validate" => validate_review_bundle_command(&arguments[1..]),
        "evidence" => review_evidence_command(&arguments[1..]),
        unknown => Err(format!("unknown review command '{unknown}'")),
    }
}

fn review_evidence_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut descriptor = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace = arguments.get(index).cloned();
            }
            "--descriptor" => {
                index += 1;
                descriptor = arguments.get(index).cloned();
            }
            "--json" => json = true,
            value => return Err(format!("unknown option '{value}'")),
        }
        index += 1;
    }
    let workspace = workspace.ok_or("review evidence requires --workspace <root>")?;
    let descriptor = descriptor.ok_or("review evidence requires --descriptor <relative YAML>")?;
    if !json {
        return Err(
            "review evidence requires --json to prevent accidental material output".to_owned(),
        );
    }
    let root = ReadOnlyWorkspace::open(Path::new(&workspace))?;
    let result = resolve_review_evidence(&root, &descriptor);
    println!(
        "{}",
        serde_json::to_string(&result).expect("evidence JSON serializes")
    );
    Ok(if result.outcome == "valid" {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn inspect_review_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [path] = arguments else {
        return Err("review inspect requires exactly one review-bundle YAML path".to_owned());
    };
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_review_bundle_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if let Some(bundle) = &validation.bundle {
        println!("id: {}", bundle.id);
        println!("version: {}", bundle.version);
        println!("title: {}", bundle.title);
        println!("change packet: {}", bundle.change_packet.path);
        println!("final verdict: {:?}", bundle.final_verdict.status);
        println!(
            "screenshots: {} before, {} after",
            bundle.before_screenshots.len(),
            bundle.after_screenshots.len()
        );
    }
    if !report.is_valid() {
        print_report(&report);
    }
    Ok(if validation.bundle.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_review_bundle_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "review validate requires exactly one review-bundle YAML path".to_owned(),
                    );
                }
            }
        }
    }
    let path = path.ok_or("review validate requires exactly one review-bundle YAML path")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_review_bundle_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }
    Ok(if validation.bundle.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn inspect_ui_change_packet_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [path] = arguments else {
        return Err("change inspect requires exactly one UI change-packet YAML path".to_owned());
    };
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_ui_change_packet_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if let Some(packet) = &validation.packet {
        println!("id: {}", packet.id);
        println!("version: {}", packet.version);
        println!("title: {}", packet.title);
        println!("workflow stage: {:?}", packet.workflow_stage);
        println!("approval status: {:?}", packet.approval_status);
        println!("affected surfaces:");
        for surface in &packet.affected_surfaces {
            println!("- {} ({:?})", surface.surface_id, surface.impact);
        }
        println!("states:");
        for state in &packet.states {
            println!("- {} ({:?})", state.id, state.kind);
        }
    }
    if !report.is_valid() {
        print_report(&report);
    }
    Ok(if validation.packet.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_ui_change_packet_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut sarif = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" if !json => json = true,
            "--json" => return Err("change validate --json may be specified only once".to_owned()),
            "--sarif" if !sarif => sarif = true,
            "--sarif" => {
                return Err("change validate --sarif may be specified only once".to_owned());
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "change validate requires exactly one UI change-packet YAML path"
                            .to_owned(),
                    );
                }
            }
        }
    }
    if json && sarif {
        return Err("change validate --json and --sarif are mutually exclusive".to_owned());
    }
    let path = path.ok_or("change validate requires exactly one UI change-packet YAML path")?;
    let source = if sarif {
        read_standalone_sarif_input(path, "change validate")?
    } else {
        fs::read_to_string(path).map_err(|error| error.to_string())?
    };
    let validation = validate_ui_change_packet_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if sarif {
        println!(
            "{}",
            serde_json::to_string(&project_sarif_2_1_0(&report))
                .expect("change packet SARIF is serializable")
        );
    } else if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }
    Ok(if validation.packet.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn lock_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("lock requires 'generate' or 'validate'".to_owned());
    };
    match command {
        "generate" => generate_lockfile_command(&arguments[1..]),
        "validate" => validate_lockfile_command(&arguments[1..]),
        unknown => Err(format!("unknown lock command '{unknown}'")),
    }
}

fn generate_lockfile_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, json) = parse_lock_workspace_arguments(arguments, "lock generate")?;
    let inputs = match pinned_local_lockfile_inputs(Path::new(&workspace_path)) {
        Ok(inputs) => inputs,
        Err(report) => {
            print_lockfile_report(&report, json);
            return Ok(ExitCode::from(1));
        }
    };
    let generation = generate_local_lockfile_with_brand(
        &inputs.manifest,
        &inputs.manifest_digest,
        inputs.registry_snapshot.as_ref(),
        inputs.brand_snapshot.as_ref(),
    );
    if !generation.is_valid() {
        print_lockfile_report(&generation.report, json);
        return Ok(ExitCode::from(1));
    }
    print!(
        "{}",
        generation
            .canonical_json
            .expect("a valid lockfile generation has canonical JSON")
    );
    Ok(ExitCode::SUCCESS)
}

fn validate_lockfile_command(arguments: &[String]) -> Result<ExitCode, String> {
    let (workspace_path, json) = parse_lock_workspace_arguments(arguments, "lock validate")?;
    let report = validate_pinned_workspace_lockfile(Path::new(&workspace_path));
    print_lockfile_report(&report, json);
    Ok(if report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_workspace_lockfile(workspace: &Workspace) -> ValidationReport {
    let mut diagnostics = validate_pinned_workspace_lockfile(&workspace.root)
        .diagnostics()
        .to_vec();
    for diagnostic in &mut diagnostics {
        if diagnostic.location.is_none() {
            diagnostic.location = Some(SourceLocation::with_path(LOCKFILE_FILE_NAME, 1, 1));
        }
    }
    ValidationReport::new(diagnostics)
}

fn parse_lock_workspace_arguments(
    arguments: &[String],
    command: &str,
) -> Result<(String, bool), String> {
    let mut workspace = ".".to_owned();
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                index += 1;
                workspace.clone_from(
                    arguments
                        .get(index)
                        .ok_or_else(|| format!("{command} --workspace requires a directory"))?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected {command} argument '{value}'")),
        }
        index += 1;
    }
    Ok((workspace, json))
}

fn pinned_local_lockfile_inputs(root_path: &Path) -> Result<LocalLockfileInputs, ValidationReport> {
    let root = ReadOnlyWorkspace::open(root_path).map_err(|_| {
        pinned_lockfile_read_report(
            "/",
            "The explicit workspace root is unavailable or unsafe for lockfile resolution.",
        )
    })?;
    if !root.matches_root_path(root_path).map_err(|_| {
        pinned_lockfile_read_report(
            "/",
            "The explicit workspace root is unavailable or unsafe for lockfile resolution.",
        )
    })? {
        return Err(pinned_lockfile_read_report(
            "/",
            "The explicit workspace root changed during lockfile resolution.",
        ));
    }
    pinned_local_lockfile_inputs_from_root(&root)
}

fn pinned_local_lockfile_inputs_from_root(
    root: &ReadOnlyWorkspace,
) -> Result<LocalLockfileInputs, ValidationReport> {
    let manifest_source = root
        .read_relative_utf8("jacques.yaml", CHANGE_INPUT_MAX)
        .map_err(|_| {
            pinned_lockfile_read_report(
                "/",
                "The fixed workspace manifest could not be read safely.",
            )
        })?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Err(manifest_validation.report);
    }
    let manifest = manifest_validation
        .manifest
        .expect("valid manifest retains typed value");
    if has_workspace_graph_declarations(&manifest) {
        let graph_validation = resolve_workspace_graph(&manifest);
        if !graph_validation.is_valid() {
            return Err(graph_validation.report);
        }
        let graph = graph_validation
            .graph
            .expect("a valid workspace graph resolution retains its projection");
        require_workspace_graph_roots(root, &manifest, &graph).map_err(|_| {
            pinned_lockfile_read_report(
                "/",
                "The declared workspace-graph roots could not be read safely.",
            )
        })?;
    }
    let registry_snapshot = match manifest.design.registry.as_deref() {
        Some(path) => Some(RegistrySnapshot {
            path: path.to_owned(),
            contents: root
                .read_relative_utf8(path, CHANGE_INPUT_MAX)
                .map_err(|_| {
                    pinned_lockfile_read_report(
                        "/design/registry",
                        "The declared presentation registry could not be read safely.",
                    )
                })?,
        }),
        None => None,
    };
    let brand_snapshot = match manifest.design.brand_snapshot.as_deref() {
        Some(path) => Some(BrandSnapshotSnapshot {
            path: path.to_owned(),
            contents: root
                .read_relative_utf8(path, CHANGE_INPUT_MAX)
                .map_err(|_| {
                    pinned_lockfile_read_report(
                        "/design/brandSnapshot",
                        "The declared brand snapshot could not be read safely.",
                    )
                })?,
        }),
        None => None,
    };
    Ok(LocalLockfileInputs {
        manifest,
        manifest_digest: content_digest(manifest_source.as_bytes()),
        registry_snapshot,
        brand_snapshot,
    })
}

fn validate_pinned_workspace_lockfile(root_path: &Path) -> ValidationReport {
    let Ok(root) = ReadOnlyWorkspace::open(root_path) else {
        return pinned_lockfile_read_report(
            "/",
            "The explicit workspace root is unavailable or unsafe for lockfile validation.",
        );
    };
    let Ok(true) = root.matches_root_path(root_path) else {
        return pinned_lockfile_read_report(
            "/",
            "The explicit workspace root is unavailable or unsafe for lockfile validation.",
        );
    };
    let inputs = match pinned_local_lockfile_inputs_from_root(&root) {
        Ok(inputs) => inputs,
        Err(report) => return report,
    };
    let Ok(source) = root.read_relative_utf8(LOCKFILE_FILE_NAME, CHANGE_INPUT_MAX) else {
        return pinned_lockfile_read_report(
            "/",
            "The fixed workspace lockfile could not be read safely.",
        );
    };
    validate_local_lockfile_json_with_brand(
        &inputs.manifest,
        &inputs.manifest_digest,
        inputs.registry_snapshot.as_ref(),
        inputs.brand_snapshot.as_ref(),
        &source,
    )
}

fn pinned_lockfile_read_report(pointer: &str, message: &str) -> ValidationReport {
    ValidationReport::new(vec![Diagnostic::new("JACQUES-LOCK-008", Severity::Error, message, None).with_context(pointer, "Lockfile resolution may read only fixed or manifest-declared inputs through the pinned workspace root.", "Restore the in-workspace file and regenerate or validate the lockfile again.")])
}

fn print_lockfile_report(report: &ValidationReport, json: bool) {
    if json {
        println!("{}", report_as_json(report));
    } else {
        print_report(report);
    }
}

fn registry_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("registry requires 'inspect', 'resolve', 'validate', or 'persist'".to_owned());
    };
    match command {
        "inspect" => inspect_registry_command(&arguments[1..]),
        "resolve" => resolve_registry_command(&arguments[1..]),
        "validate" => validate_registry_command(&arguments[1..]),
        "persist" => registry_persist_command(&arguments[1..]),
        unknown => Err(format!("unknown registry command '{unknown}'")),
    }
}

fn presentation_command(arguments: &[String]) -> Result<ExitCode, String> {
    match arguments.first().map(String::as_str) {
        Some("resolve") => presentation_resolve_command(&arguments[1..]),
        Some(other) => Err(format!("unknown presentation command '{other}'")),
        None => Err("presentation requires 'resolve'".to_owned()),
    }
}

fn presentation_resolve_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut surface = None;
    let mut mode = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        let option = arguments[index].as_str();
        match option {
            "--workspace" => set_presentation_option(
                &mut workspace,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--surface" => set_presentation_option(
                &mut surface,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--mode" => set_presentation_option(
                &mut mode,
                option,
                presentation_value(arguments, &mut index, option)?,
            )?,
            "--json" if !json => json = true,
            "--json" => {
                return Err("presentation resolve --json may be supplied only once".to_owned());
            }
            other => return Err(format!("unknown presentation resolve option '{other}'")),
        }
        index += 1;
    }
    if !json {
        return Err("presentation resolve requires --json".to_owned());
    }
    let workspace = workspace.ok_or("presentation resolve requires --workspace <root>")?;
    let surface = surface.ok_or("presentation resolve requires --surface <id>")?;
    if !is_presentation_identifier(&surface) {
        return Err("presentation resolve --surface must be a lowercase identifier".to_owned());
    }
    if mode
        .as_deref()
        .is_some_and(|value| !is_presentation_identifier(value))
    {
        return Err("presentation resolve --mode must be a lowercase identifier".to_owned());
    }
    let result = resolve_workspace_semantic_presentation_at_path(
        Path::new(&workspace),
        &surface,
        mode.as_deref(),
    );
    match result {
        Ok(result) => {
            println!(
                "{}",
                serde_json::to_string(&result).expect("semantic resolution serializes")
            );
            Ok(if result.report.is_valid() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
        Err(reason) => {
            println!(
                "{}",
                serde_json::json!({"schemaVersion":"jacques-presentation-resolution/v1", "outcome":"refused", "reason": reason})
            );
            Ok(ExitCode::from(1))
        }
    }
}

fn presentation_value(
    arguments: &[String],
    index: &mut usize,
    option: &str,
) -> Result<String, String> {
    *index += 1;
    arguments
        .get(*index)
        .filter(|value| !value.starts_with('-'))
        .cloned()
        .ok_or_else(|| format!("{option} requires a value"))
}

fn set_presentation_option(
    slot: &mut Option<String>,
    option: &str,
    value: String,
) -> Result<(), String> {
    if slot.replace(value).is_some() {
        return Err(format!(
            "presentation resolve {option} may be supplied only once"
        ));
    }
    Ok(())
}

fn is_presentation_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn registry_persist_command(arguments: &[String]) -> Result<ExitCode, String> {
    let json = arguments.iter().any(|argument| argument == "--json");
    let result = registry_persist_command_inner(arguments);
    if json {
        return match result {
            Ok(exit_code) => Ok(exit_code),
            Err(_) => Ok(registry_persist_error("invalid request")),
        };
    }
    result
}

fn registry_persist_command_inner(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("registry persist requires 'plan' or 'apply'".to_owned());
    };
    match command {
        "plan" => registry_persist_plan_command(&arguments[1..]),
        "apply" => registry_persist_apply_command(&arguments[1..]),
        unknown => Err(format!("unknown registry persist command '{unknown}'")),
    }
}

fn registry_persist_plan_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_registry_persist_plan_arguments(arguments)?;
    if !options.json {
        return Err(
            "registry persist plan requires --json to prevent accidental content output".to_owned(),
        );
    }
    let root = ReadOnlyWorkspace::open(Path::new(&options.workspace))?;
    let packet_source = root.read_relative_utf8(&options.packet, CHANGE_INPUT_MAX)?;
    if !validate_ui_change_packet_yaml(&packet_source).is_valid() {
        return Ok(registry_persist_error("invalid plan"));
    }
    let manifest_source = root.read_relative_utf8("jacques.yaml", CHANGE_INPUT_MAX)?;
    let manifest_validation = validate_manifest_yaml(&manifest_source);
    if !manifest_validation.is_valid() {
        return Ok(registry_persist_error("invalid plan"));
    }
    let manifest = manifest_validation.manifest.ok_or("invalid plan")?;
    let Some(registry_path) = manifest.design.registry.clone() else {
        return Ok(registry_persist_error("invalid plan"));
    };
    let registry_source = root.read_relative_utf8(&registry_path, CHANGE_INPUT_MAX)?;
    let plan = plan_presentation_registry_value_change(
        ChangePlanMaterial {
            path: options.packet,
            sha256: content_digest(packet_source.as_bytes()),
        },
        ChangePlanMaterial {
            path: "jacques.yaml".to_owned(),
            sha256: content_digest(manifest_source.as_bytes()),
        },
        ChangePlanMaterial {
            path: registry_path,
            sha256: content_digest(registry_source.as_bytes()),
        },
        &registry_source,
        &jacques_core::PresentationRegistryValueChangeRequest {
            variable_id: options.variable,
            mode: options.mode,
            value: options.value,
        },
        &manifest,
    )
    .map_err(|_| "invalid plan".to_owned())?;
    let artifact = persist_review_bound_presentation_registry_value_change_plan(root, &plan)
        .map_err(|_| "invalid plan".to_owned())?;
    println!(
        "{}",
        serde_json::to_string(&serde_json::json!({
            "schemaVersion": "jacques-presentation-registry-change-plan-result/v1",
            "outcome": "planned",
            "privatePlan": artifact,
            "plan": redacted_presentation_registry_value_change_plan(&plan),
        }))
        .expect("redacted registry plan result serializes")
    );
    Ok(ExitCode::SUCCESS)
}

struct RegistryPersistPlanOptions {
    workspace: String,
    packet: String,
    variable: String,
    mode: String,
    value: String,
    json: bool,
}

fn parse_registry_persist_plan_arguments(
    arguments: &[String],
) -> Result<RegistryPersistPlanOptions, String> {
    let mut workspace = None;
    let mut packet = None;
    let mut variable = None;
    let mut mode = None;
    let mut value = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        let option = arguments[index].as_str();
        match option {
            "--workspace" => set_registry_persist_option(
                &mut workspace,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--packet" => set_registry_persist_option(
                &mut packet,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--variable" => set_registry_persist_option(
                &mut variable,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--mode" => set_registry_persist_option(
                &mut mode,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--value" => set_registry_persist_option(
                &mut value,
                option,
                take_registry_persist_literal(arguments, &mut index, option)?,
            )?,
            "--json" if !json => json = true,
            "--json" => {
                return Err("registry persist plan --json may be specified only once".to_owned());
            }
            other => return Err(format!("unknown registry persist plan option '{other}'")),
        }
        index += 1;
    }
    Ok(RegistryPersistPlanOptions {
        workspace: workspace.ok_or("registry persist plan requires --workspace <root>")?,
        packet: packet.ok_or("registry persist plan requires --packet <repo-relative YAML>")?,
        variable: variable.ok_or("registry persist plan requires --variable <id>")?,
        mode: mode.ok_or("registry persist plan requires --mode <declared-mode>")?,
        value: value.ok_or("registry persist plan requires --value <literal>")?,
        json,
    })
}

fn registry_persist_apply_command(arguments: &[String]) -> Result<ExitCode, String> {
    let options = parse_registry_persist_apply_arguments(arguments)?;
    if !options.json {
        return Err(
            "registry persist apply requires --json to prevent accidental content output"
                .to_owned(),
        );
    }
    let root = ReadOnlyWorkspace::open(Path::new(&options.workspace))?;
    let change = match ReviewedPresentationRegistryChange::open(
        root,
        ReviewedPresentationRegistryChangeRequest {
            plan_file: options.plan_file,
            review_evidence: options.review_evidence,
        },
    ) {
        Ok(change) => change,
        Err(error) => return Ok(registry_persist_error(error.reason())),
    };
    let result = match change.apply() {
        Ok(result) => result,
        Err(error) => return Ok(registry_persist_error(error.reason())),
    };
    println!(
        "{}",
        serde_json::to_string(&result.safe_response())
            .expect("reviewed registry apply response serializes")
    );
    Ok(
        if result.outcome() == ReviewedPresentationRegistryChangeApplyOutcome::Refused {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        },
    )
}

struct RegistryPersistApplyOptions {
    workspace: String,
    plan_file: String,
    review_evidence: String,
    json: bool,
}

fn parse_registry_persist_apply_arguments(
    arguments: &[String],
) -> Result<RegistryPersistApplyOptions, String> {
    let mut workspace = None;
    let mut plan_file = None;
    let mut review_evidence = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        let option = arguments[index].as_str();
        match option {
            "--workspace" => set_registry_persist_option(
                &mut workspace,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--plan-file" => set_registry_persist_option(
                &mut plan_file,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--review-evidence" => set_registry_persist_option(
                &mut review_evidence,
                option,
                take_registry_persist_value(arguments, &mut index, option)?,
            )?,
            "--json" if !json => json = true,
            "--json" => {
                return Err("registry persist apply --json may be specified only once".to_owned());
            }
            other => return Err(format!("unknown registry persist apply option '{other}'")),
        }
        index += 1;
    }
    Ok(RegistryPersistApplyOptions {
        workspace: workspace.ok_or("registry persist apply requires --workspace <root>")?,
        plan_file: plan_file
            .ok_or("registry persist apply requires --plan-file <repo-relative JSON>")?,
        review_evidence: review_evidence
            .ok_or("registry persist apply requires --review-evidence <repo-relative YAML>")?,
        json,
    })
}

fn take_registry_persist_value(
    arguments: &[String],
    index: &mut usize,
    option: &str,
) -> Result<String, String> {
    *index += 1;
    let value = arguments
        .get(*index)
        .filter(|value| !value.starts_with('-'))
        .ok_or_else(|| format!("{option} requires a value"))?;
    Ok(value.clone())
}

fn take_registry_persist_literal(
    arguments: &[String],
    index: &mut usize,
    option: &str,
) -> Result<String, String> {
    *index += 1;
    arguments
        .get(*index)
        .cloned()
        .ok_or_else(|| format!("{option} requires a value"))
}

fn set_registry_persist_option(
    slot: &mut Option<String>,
    option: &str,
    value: String,
) -> Result<(), String> {
    if slot.is_some() {
        return Err(format!(
            "registry persist {option} may be specified only once"
        ));
    }
    *slot = Some(value);
    Ok(())
}

fn redacted_presentation_registry_value_change_plan(
    plan: &PresentationRegistryValueChangePlan,
) -> Value {
    let mut value = serde_json::to_value(plan).expect("registry value change plan serializes");
    if let Some(operation) = value
        .pointer_mut("/operation")
        .and_then(Value::as_object_mut)
    {
        operation.remove("contents");
    }
    value
}

fn registry_persist_error(reason: &str) -> ExitCode {
    println!(
        "{}",
        serde_json::json!({
            "schemaVersion": "jacques-presentation-registry-apply/v1",
            "outcome": "refused",
            "reason": reason,
        })
    );
    ExitCode::from(1)
}

fn inspect_registry_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "registry inspect requires exactly one registry YAML path".to_owned()
                    );
                }
            }
        }
    }
    let path = path.ok_or("registry inspect requires exactly one registry YAML path")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_presentation_registry_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        let inspection = jacques_core::PresentationInspection::from_validation(&validation);
        println!(
            "{}",
            serde_json::to_string(&inspection)
                .expect("presentation inspection JSON is serializable")
        );
    }
    if !json {
        if let Some(registry) = &validation.registry {
            println!("id: {}", registry.id);
            println!("version: {}", registry.version);
            println!("default mode: {}", registry.default_mode);
            println!("resolved variables:");
            for (id, value) in &validation.resolved_default_values {
                println!("- {id}: {value}");
            }
        }
        if !report.is_valid() {
            print_report(&report);
        }
    }
    Ok(if validation.registry.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn resolve_registry_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut mode = None;
    let mut path = None;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--mode" => {
                index += 1;
                mode = Some(
                    arguments
                        .get(index)
                        .ok_or("registry resolve --mode requires a declared mode")?,
                );
            }
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "registry resolve requires exactly one registry YAML path".to_owned()
                    );
                }
            }
        }
        index += 1;
    }
    let mode = mode.ok_or("registry resolve requires --mode <declared-mode>")?;
    let path = path.ok_or("registry resolve requires exactly one registry YAML path")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_presentation_registry_yaml(&source);
    let validation_report = report_with_document_path(&validation.report, path);
    let Some(registry) = validation.registry else {
        print_resolution_report(&validation_report, json);
        return Ok(ExitCode::from(1));
    };
    if !validation_report.is_valid() {
        print_resolution_report(&validation_report, json);
        return Ok(ExitCode::from(1));
    }
    let resolution = resolve_presentation_mode(&registry, mode);
    let report = report_with_document_path(&resolution.report, path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "mode": resolution.mode_id,
                "values": resolution.values,
                "report": report_as_value(&report),
            }))
            .expect("registry resolution JSON is serializable")
        );
    } else {
        println!("mode: {}", resolution.mode_id);
        for (id, value) in &resolution.values {
            println!(
                "- {id}: {} (source mode: {}; alias chain: {})",
                value.value,
                value.source_mode,
                value.alias_chain.join(" -> ")
            );
        }
        print_report(&report);
    }
    Ok(if report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn print_resolution_report(report: &ValidationReport, json: bool) {
    if json {
        println!("{}", report_as_json(report));
    } else {
        print_report(report);
    }
}

fn validate_registry_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "registry validate requires exactly one registry YAML path".to_owned()
                    );
                }
            }
        }
    }
    let path = path.ok_or("registry validate requires exactly one registry YAML path")?;
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_presentation_registry_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }
    Ok(if validation.registry.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn component_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("component requires 'inspect' or 'validate'".to_owned());
    };
    match command {
        "registry" => component_registry_command(&arguments[1..]),
        "promote" => component_promote_command(&arguments[1..]),
        "inspect" => inspect_component_contract_command(&arguments[1..]),
        "validate" => validate_component_contract_command(&arguments[1..]),
        unknown => Err(format!("unknown component command '{unknown}'")),
    }
}

#[allow(clippy::too_many_lines)] // Closed flag parsing and deterministic review output stay auditable together.
fn migration_command(arguments: &[String]) -> Result<ExitCode, String> {
    match arguments.first().map(String::as_str) {
        Some("plan") => migration_plan_command(&arguments[1..]),
        Some("apply") => migration_apply_command(&arguments[1..]),
        Some("recover") => migration_recover_command(&arguments[1..]),
        _ => Err("migration requires 'plan', 'apply', or 'recover'".to_owned()),
    }
}

#[allow(clippy::too_many_lines)] // Closed flag parsing and deterministic review output stay auditable together.
fn migration_plan_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut input = None;
    let mut save = false;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("migration plan accepts --workspace once".to_owned());
                }
                let value = arguments
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .ok_or("migration plan --workspace requires a directory")?;
                workspace = Some(value.clone());
                index += 1;
            }
            "--input" => {
                if input.is_some() {
                    return Err("migration plan accepts --input once".to_owned());
                }
                let value = arguments
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .ok_or("migration plan --input requires a workspace-relative JSON path")?;
                input = Some(value.clone());
                index += 1;
            }
            "--save" if !save => save = true,
            "--save" => return Err("migration plan accepts --save once".to_owned()),
            "--json" if !json => json = true,
            "--json" => return Err("migration plan accepts --json once".to_owned()),
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected migration plan argument '{value}'")),
        }
        index += 1;
    }
    let workspace = workspace.ok_or("migration plan requires --workspace <dir>")?;
    let input = input.ok_or("migration plan requires --input <workspace-relative-JSON>")?;
    let root = ReadOnlyWorkspace::open(Path::new(&workspace))
        .map_err(|_| "migration plan workspace is unavailable or unsafe".to_owned())?;
    let input_source = root
        .read_relative_utf8(&input, 16 * 1024 * 1024)
        .map_err(|error| format!("migration plan input cannot be read safely: {error}"))?;
    let structural: StructuralMigrationInputV1_1 =
        serde_json::from_str(&input_source).map_err(|error| {
            format!("migration plan input must be structural migration JSON: {error}")
        })?;
    let source = root
        .read_relative_utf8(LOCKFILE_FILE_NAME, 16 * 1024 * 1024)
        .map_err(|error| {
            format!("migration plan source lockfile cannot be read safely: {error}")
        })?;
    let request = MigrationRequest {
        document_kind: MigrationDocumentKind::Lockfile,
        expected_input_digest: content_digest(source.as_bytes()),
        source,
        target_schema_version: "1.1".to_owned(),
        structural_v1_1: Some(structural),
    };
    let result = build_descriptor_bound_v1_0_to_v1_1_migration_plan(&root, &request);
    let Some(plan) = result.plan else {
        if json {
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "schemaVersion": "jacques-migration-review/v1",
                    "valid": false,
                    "diagnostics": result.report.diagnostics(),
                    "limitations": migration_plan_limitations(),
                }))
                .expect("migration review JSON serializes")
            );
        } else {
            print_report(&result.report);
        }
        return Ok(ExitCode::from(1));
    };
    if !result.report.is_valid() {
        if json {
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "schemaVersion": "jacques-migration-review/v1",
                    "valid": false,
                    "diagnostics": result.report.diagnostics(),
                    "limitations": migration_plan_limitations(),
                }))
                .expect("migration review JSON serializes")
            );
        } else {
            print_report(&result.report);
        }
        return Ok(ExitCode::from(1));
    }
    let artifact = if save {
        Some(
            persist_v1_0_to_v1_1_migration_plan(root, &plan)
                .map_err(|error| format!("migration plan could not be saved: {error}"))?,
        )
    } else {
        None
    };
    if json {
        let mut review = serde_json::json!({
            "schemaVersion": "jacques-migration-review/v1",
            "valid": true,
            "plan": plan,
            "reviewDiffs": plan.operations.iter().map(|operation| serde_json::json!({
                "path": operation.path,
                "diff": operation.diff,
            })).collect::<Vec<_>>(),
            "limitations": migration_plan_limitations(),
        });
        if let Some(artifact) = artifact {
            review["artifact"] = serde_json::to_value(artifact).expect("artifact serializes");
        }
        println!(
            "{}",
            serde_json::to_string(&review).expect("migration review JSON serializes")
        );
    } else {
        println!("planned: {}", plan.id);
        for operation in &plan.operations {
            println!("{}", operation.diff);
        }
        if let Some(artifact) = artifact {
            println!("saved: {}", artifact.path.unwrap_or(artifact.id));
        }
        println!("limitations: does not apply or migrate extra files");
    }
    Ok(ExitCode::SUCCESS)
}

fn migration_apply_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut plan = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("migration apply accepts --workspace once".to_owned());
                }
                let value = arguments
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .ok_or("migration apply --workspace requires a directory")?;
                workspace = Some(value.clone());
                index += 1;
            }
            "--plan" => {
                if plan.is_some() {
                    return Err("migration apply accepts --plan once".to_owned());
                }
                let value = arguments
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .ok_or("migration apply --plan requires a private plan path")?;
                plan = Some(value.clone());
                index += 1;
            }
            "--json" if !json => json = true,
            "--json" => return Err("migration apply accepts --json once".to_owned()),
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected migration apply argument '{value}'")),
        }
        index += 1;
    }
    let workspace = workspace.ok_or("migration apply requires --workspace <dir>")?;
    let plan = plan.ok_or("migration apply requires --plan <private-plan-path>")?;
    let result = apply_v1_0_to_v1_1_migration(Path::new(&workspace), &plan)
        .map_err(|error| format!("migration apply refused: {error}"))?;
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "schemaVersion": "jacques-migration-apply/v1",
                "outcome": result.outcome,
                "changedFiles": result.changed_files,
            }))
            .expect("migration apply JSON serializes")
        );
    } else {
        println!("applied: {}", result.changed_files.join(", "));
    }
    Ok(ExitCode::SUCCESS)
}

fn migration_recover_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut workspace = None;
    let mut json = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--workspace" => {
                if workspace.is_some() {
                    return Err("migration recover accepts --workspace once".to_owned());
                }
                let value = arguments
                    .get(index + 1)
                    .filter(|value| !value.starts_with('-'))
                    .ok_or("migration recover --workspace requires a directory")?;
                workspace = Some(value.clone());
                index += 1;
            }
            "--json" if !json => json = true,
            "--json" => return Err("migration recover accepts --json once".to_owned()),
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => return Err(format!("unexpected migration recover argument '{value}'")),
        }
        index += 1;
    }
    let workspace = workspace.ok_or("migration recover requires --workspace <dir>")?;
    let outcome = recover_v1_0_to_v1_1_migration(Path::new(&workspace))
        .map_err(|error| format!("migration recover refused: {error}"))?;
    let changed_files = match outcome {
        MigrationRecoveryOutcome::RolledBackLockfile => vec![LOCKFILE_FILE_NAME],
        _ => Vec::new(),
    };
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "schemaVersion": "jacques-migration-recovery/v1",
                "outcome": outcome,
                "changedFiles": changed_files,
            }))
            .expect("migration recovery JSON serializes")
        );
    } else {
        println!(
            "recovery: {}",
            serde_json::to_string(&outcome)
                .expect("outcome serializes")
                .trim_matches('"')
        );
    }
    Ok(
        if outcome == MigrationRecoveryOutcome::ConflictNoOverwrite {
            ExitCode::from(1)
        } else {
            ExitCode::SUCCESS
        },
    )
}

fn migration_plan_limitations() -> [&'static str; 2] {
    [
        "This command reviews a canonical plan only; it does not apply it.",
        "This protocol does not migrate extra files or infer target content.",
    ]
}

fn component_promote_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut request_path = None;
    let mut workspace = None;
    let mut json = false;
    let mut dry_run = false;
    let mut index = 0;
    while index < arguments.len() {
        match arguments[index].as_str() {
            "--request" => {
                index += 1;
                request_path = arguments.get(index).cloned();
            }
            "--workspace" => {
                index += 1;
                workspace = arguments.get(index).cloned();
            }
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            value => return Err(format!("unknown option '{value}'")),
        }
        index += 1;
    }
    if !dry_run {
        return Err("component promote is proposal-only and requires --dry-run".to_owned());
    }
    let workspace = workspace.ok_or("component promote requires --workspace <manifest-root>")?;
    let request_path =
        request_path.ok_or("component promote requires --request <repository-relative-YAML>")?;
    let root = ReadOnlyWorkspace::open(Path::new(&workspace))?;
    let request_source = read_workspace_file(&root, &request_path)?;
    let request: ComponentPromotionRequest = yaml_serde::from_str(&request_source)
        .map_err(|error| format!("component promote request cannot be decoded: {error}"))?;
    let mut sources = BTreeMap::new();
    for path in [
        &request.candidate.contract_path,
        &request.inputs.registry.path,
        &request.inputs.change_packet.path,
    ] {
        sources.insert(path.clone(), read_workspace_file(&root, path)?);
    }
    for evidence in &request.search_evidence {
        sources.insert(
            evidence.path.clone(),
            read_workspace_file(&root, &evidence.path)?,
        );
    }
    let plan = plan_component_promotion_yaml(&request_source, &sources);
    if json {
        println!(
            "{}",
            serde_json::to_string(&serde_json::json!({
                "schemaVersion": "jacques-component-promotion-inspection/v1", "operation": "dry-run",
                "proposal": plan.proposal, "diagnostics": plan.report.diagnostics(),
            }))
            .expect("promotion JSON serializes")
        );
    } else {
        println!("outcome: {:?}", plan.proposal.outcome);
        println!("candidate: {}", plan.proposal.candidate_id);
        print_report(&plan.report);
    }
    Ok(if plan.report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn read_workspace_file(root: &ReadOnlyWorkspace, relative: &str) -> Result<String, String> {
    root.read_relative_utf8(relative, 1024 * 1024)
        .map_err(|error| format!("component promote cannot safely read '{relative}': {error}"))
}

fn read_standalone_sarif_input(path: &str, command: &str) -> Result<String, String> {
    ReadOnlyWorkspace::open(Path::new("."))
        .and_then(|root| root.read_relative_utf8(path, CHANGE_INPUT_MAX))
        .map_err(|error| {
            format!("{command} --sarif requires a safe CWD-relative regular UTF-8 path: {error}")
        })
}

fn component_registry_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("component registry requires 'inspect' or 'validate'".to_owned());
    };
    if !matches!(command, "inspect" | "validate") {
        return Err(format!("unknown component registry command '{command}'"));
    }
    let mut json = false;
    let mut sarif = false;
    let mut path = None;
    for argument in &arguments[1..] {
        match argument.as_str() {
            "--json" if !json => json = true,
            "--json" => {
                return Err("component registry --json may be specified only once".to_owned());
            }
            "--sarif" if !sarif => sarif = true,
            "--sarif" => {
                return Err("component registry --sarif may be specified only once".to_owned());
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "component registry accepts exactly one registry YAML path".to_owned()
                    );
                }
            }
        }
    }
    if json && sarif {
        return Err("component registry --json and --sarif are mutually exclusive".to_owned());
    }
    if sarif && command != "validate" {
        return Err(
            "--sarif is supported only by 'jacques component registry validate'".to_owned(),
        );
    }
    let path = path.ok_or("component registry requires exactly one registry YAML path")?;
    let source = if sarif {
        read_standalone_sarif_input(path, "component registry validate")?
    } else {
        fs::read_to_string(path).map_err(|error| error.to_string())?
    };
    let validation = validate_component_registry_yaml(&source, &BTreeMap::new());
    let report = report_with_document_path(&validation.report, path);
    if command == "inspect" {
        if json {
            let outcome = if validation.registry.is_some() && report.is_valid() {
                "valid"
            } else {
                "invalid"
            };
            println!(
                "{}",
                serde_json::to_string(&serde_json::json!({
                    "schemaVersion": "jacques-component-registry-inspection/v1",
                    "operation": "inspect",
                    "outcome": outcome,
                    "registry": validation.registry,
                    "diagnostics": report.diagnostics(),
                }))
                .expect("component registry inspection JSON is serializable")
            );
        }
        if !json {
            if let Some(registry) = &validation.registry {
                println!("id: {}", registry.id);
                println!("version: {}", registry.version);
                println!("components:");
                for component in &registry.components {
                    println!(
                        "- {} ({:?}, {})",
                        component.id, component.status, component.contract_path
                    );
                }
            }
            print_report(&report);
        }
    }
    if sarif && command == "validate" {
        println!(
            "{}",
            serde_json::to_string(&project_sarif_2_1_0(&report))
                .expect("component registry SARIF is serializable")
        );
    } else if json && command == "validate" {
        println!("{}", report_as_json(&report));
    } else if !json && command == "validate" {
        print_report(&report);
    }
    Ok(if validation.registry.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn inspect_component_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [path] = arguments else {
        return Err(
            "component inspect requires exactly one component-contract YAML path".to_owned(),
        );
    };
    let source = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let validation = validate_component_contract_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if let Some(contract) = &validation.contract {
        println!("id: {}", contract.id);
        println!("version: {}", contract.version);
        println!("semantic name: {}", contract.semantic_name);
        println!("ownership: {:?}", contract.ownership);
        println!("layer: {:?}", contract.layer);
        println!("states:");
        for state in &contract.states {
            println!("- {} ({:?})", state.id, state.kind);
        }
        println!("fixtures:");
        for fixture in &contract.fixtures {
            println!("- {}", fixture.id);
        }
    }
    if !report.is_valid() {
        print_report(&report);
    }
    Ok(if validation.contract.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_component_contract_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut sarif = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" if !json => json = true,
            "--json" => {
                return Err("component validate --json may be specified only once".to_owned());
            }
            "--sarif" if !sarif => sarif = true,
            "--sarif" => {
                return Err("component validate --sarif may be specified only once".to_owned());
            }
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "component validate requires exactly one component-contract YAML path"
                            .to_owned(),
                    );
                }
            }
        }
    }
    if json && sarif {
        return Err("component validate --json and --sarif are mutually exclusive".to_owned());
    }
    let path =
        path.ok_or("component validate requires exactly one component-contract YAML path")?;
    let source = if sarif {
        read_standalone_sarif_input(path, "component validate")?
    } else {
        fs::read_to_string(path).map_err(|error| error.to_string())?
    };
    let validation = validate_component_contract_yaml(&source);
    let report = report_with_document_path(&validation.report, path);
    if sarif {
        println!(
            "{}",
            serde_json::to_string(&project_sarif_2_1_0(&report))
                .expect("component contract SARIF is serializable")
        );
    } else if json {
        println!("{}", report_as_json(&report));
    } else {
        print_report(&report);
    }
    Ok(if validation.contract.is_some() && report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn report_with_document_path(report: &ValidationReport, path: &str) -> ValidationReport {
    let mut diagnostics = report.diagnostics().to_vec();
    for diagnostic in &mut diagnostics {
        attach_document_path(diagnostic, path);
    }
    ValidationReport::new(diagnostics)
}

fn attach_document_path(diagnostic: &mut Diagnostic, path: &str) {
    if let Some(location) = &mut diagnostic.location {
        if location.path.is_none() {
            location.path = Some(path.to_owned());
        }
    } else {
        diagnostic.location = Some(SourceLocation::with_path(path, 1, 1));
    }
}

fn requirements_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err(
            "requirements requires 'inspect', 'reconcile', 'validate', or 'candidates'".to_owned(),
        );
    };
    match command {
        "inspect" => inspect_requirements_command(&arguments[1..]),
        "reconcile" => reconcile_requirements_command(&arguments[1..]),
        "validate" => validate_requirements_command(&arguments[1..]),
        "candidates" => normativity_candidates_command(&arguments[1..]),
        unknown => Err(format!("unknown requirements command '{unknown}'")),
    }
}

fn normativity_candidates_command(arguments: &[String]) -> Result<ExitCode, String> {
    let Some(command) = arguments.first().map(String::as_str) else {
        return Err("requirements candidates requires 'reconcile' or 'validate'".to_owned());
    };
    match command {
        "reconcile" => reconcile_normativity_candidates_command(&arguments[1..]),
        "validate" => validate_normativity_candidates_command(&arguments[1..]),
        unknown => Err(format!(
            "unknown requirements candidates command '{unknown}'"
        )),
    }
}

fn reconcile_normativity_candidates_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "requirements candidates reconcile requires exactly one specification Markdown path"
                            .to_owned(),
                    );
                }
            }
        }
    }
    let path = path.ok_or(
        "requirements candidates reconcile requires exactly one specification Markdown path",
    )?;
    let specification = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let candidates = reconcile_normativity_candidates(&specification);
    if json {
        println!(
            "{}",
            serde_json::to_string(&candidates).expect("normativity candidates are serializable")
        );
    } else {
        for candidate in &candidates {
            let triggers = candidate
                .triggers
                .iter()
                .map(|trigger| serde_json::to_string(trigger).expect("trigger serializes"))
                .collect::<Vec<_>>()
                .join(",");
            println!(
                "{} {}-{} {} {} [{}]",
                candidate.id,
                candidate.source_start_line,
                candidate.source_end_line,
                candidate.source_hash,
                candidate.raw_source_hash,
                triggers
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn validate_normativity_candidates_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut paths = Vec::new();
    for argument in arguments {
        if argument == "--json" {
            json = true;
        } else if argument.starts_with('-') {
            return Err(format!("unknown option '{argument}'"));
        } else {
            paths.push(argument);
        }
    }
    let [
        specification_path,
        requirements_path,
        release_gates_path,
        classifications_path,
    ] = paths.as_slice()
    else {
        return Err("requirements candidates validate requires specification Markdown, requirements YAML, release-gates Markdown, and classifications YAML paths".to_owned());
    };
    let specification =
        fs::read_to_string(specification_path).map_err(|error| error.to_string())?;
    let requirements = fs::read_to_string(requirements_path).map_err(|error| error.to_string())?;
    let release_gates =
        fs::read_to_string(release_gates_path).map_err(|error| error.to_string())?;
    let classifications =
        fs::read_to_string(classifications_path).map_err(|error| error.to_string())?;
    let validation = validate_normativity_classifications(
        &specification,
        &workspace_relative_path(specification_path),
        &requirements,
        &workspace_relative_path(requirements_path),
        &release_gates,
        &workspace_relative_path(release_gates_path),
        &classifications,
        classifications_path,
    );
    if json {
        println!("{}", report_as_json(&validation.report));
    } else {
        print_report(&validation.report);
    }
    Ok(if validation.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn reconcile_requirements_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path = None;
    for argument in arguments {
        match argument.as_str() {
            "--json" => json = true,
            value if value.starts_with('-') => return Err(format!("unknown option '{value}'")),
            value => {
                if path.replace(value).is_some() {
                    return Err(
                        "requirements reconcile requires exactly one specification Markdown path"
                            .to_owned(),
                    );
                }
            }
        }
    }
    let path =
        path.ok_or("requirements reconcile requires exactly one specification Markdown path")?;
    let specification = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let requirements = reconcile_requirements(&specification, path);
    if json {
        println!(
            "{}",
            serde_json::to_string(&requirements).expect("reconciled requirements are serializable")
        );
    } else {
        for requirement in &requirements {
            println!(
                "{} {}-{} {}",
                requirement.id,
                requirement.source_start_line,
                requirement.source_end_line,
                requirement.source_hash
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn inspect_requirements_command(arguments: &[String]) -> Result<ExitCode, String> {
    let [specification_path] = arguments else {
        return Err(
            "requirements inspect requires exactly one specification Markdown path".to_owned(),
        );
    };
    let specification =
        fs::read_to_string(specification_path).map_err(|error| error.to_string())?;
    let inspection = inspect_requirements(&specification, specification_path);
    for requirement in &inspection.requirements {
        println!(
            "{} {}:{} {}",
            requirement.id,
            requirement
                .location
                .path
                .as_deref()
                .unwrap_or(specification_path),
            requirement.location.line,
            requirement.source_hash
        );
    }
    print_report(&inspection.report);

    Ok(if inspection.report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn validate_requirements_command(arguments: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut paths = Vec::new();
    for argument in arguments {
        if argument == "--json" {
            json = true;
        } else if argument.starts_with('-') {
            return Err(format!("unknown option '{argument}'"));
        } else {
            paths.push(argument);
        }
    }
    let [specification_path, ledger_path] = paths.as_slice() else {
        return Err(
            "requirements validate requires a specification Markdown path and requirements YAML path"
                .to_owned(),
        );
    };
    let specification =
        fs::read_to_string(specification_path).map_err(|error| error.to_string())?;
    let ledger = fs::read_to_string(ledger_path).map_err(|error| error.to_string())?;
    let source_path = workspace_relative_path(specification_path);
    let validation = validate_requirements(&specification, &source_path, &ledger, ledger_path);

    if json {
        println!("{}", report_as_json(&validation.report));
    } else {
        print_report(&validation.report);
    }
    Ok(if validation.report.is_valid() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

fn workspace_relative_path(path: &str) -> String {
    let Ok(root) = discover_workspace(path) else {
        return path.to_owned();
    };
    let Ok(canonical_root) = fs::canonicalize(root) else {
        return path.to_owned();
    };
    let Ok(canonical_path) = fs::canonicalize(path) else {
        return path.to_owned();
    };
    canonical_path.strip_prefix(canonical_root).map_or_else(
        |_| path.to_owned(),
        |relative_path| relative_path.to_string_lossy().replace('\\', "/"),
    )
}

fn print_report(report: &ValidationReport) {
    if report.diagnostics().is_empty() {
        println!("valid");
        return;
    }
    for diagnostic in report.diagnostics() {
        let location = diagnostic
            .location
            .as_ref()
            .map(|location| format!(":{}:{}", location.line, location.column))
            .unwrap_or_default();
        let pointer = diagnostic
            .pointer
            .as_deref()
            .map(|pointer| format!(" {pointer}"))
            .unwrap_or_default();
        println!(
            "{}{} [{}]{} {}",
            diagnostic.severity, location, diagnostic.code, pointer, diagnostic.message
        );
        if let Some(remediation) = &diagnostic.remediation {
            println!("  fix: {remediation}");
        }
    }
}

fn print_report_to_stderr(report: &ValidationReport) {
    for diagnostic in report.diagnostics() {
        let location = diagnostic
            .location
            .as_ref()
            .map(|location| format!(":{}:{}", location.line, location.column))
            .unwrap_or_default();
        let pointer = diagnostic
            .pointer
            .as_deref()
            .map(|pointer| format!(" {pointer}"))
            .unwrap_or_default();
        eprintln!(
            "{}{} [{}]{} {}",
            diagnostic.severity, location, diagnostic.code, pointer, diagnostic.message
        );
        if let Some(remediation) = &diagnostic.remediation {
            eprintln!("  fix: {remediation}");
        }
    }
}

fn print_design_contract_losses_to_stderr(export: &DesignContractExport) {
    for loss in &export.losses {
        eprintln!(
            "warning [JACQUES-DESIGN-CONTRACT-LOSS] {} {}",
            loss.pointer, loss.reason
        );
    }
}

fn design_contract_validation_as_json(
    validation: &DesignContractValidation,
    report: &ValidationReport,
) -> String {
    serde_json::to_string(&serde_json::json!({
        "hasFrontmatter": validation.has_frontmatter,
        "hasJacquesExtension": validation.has_jacques_extension,
        "report": report_as_value(report),
    }))
    .expect("DESIGN.md contract inspection JSON is serializable")
}

fn design_contract_export_as_json(
    export: &DesignContractExport,
    report: &ValidationReport,
) -> String {
    let losses = export
        .losses
        .iter()
        .map(|loss| serde_json::json!({"pointer": loss.pointer, "reason": loss.reason}))
        .collect::<Vec<_>>();
    serde_json::to_string(&serde_json::json!({
        "classification": export.classification,
        "source": export.source,
        "losses": losses,
        "report": report_as_value(report),
    }))
    .expect("DESIGN.md contract export JSON is serializable")
}

fn dtcg_projection_as_json(projection: &DtcgProjection, report: &ValidationReport) -> String {
    serde_json::to_string(&serde_json::json!({
        "classification": projection.classification,
        "source": projection.source,
        "issues": projection.issues,
        "losses": projection.losses,
        "report": report_as_value(report),
    }))
    .expect("DTCG projection JSON is serializable")
}

fn report_as_value(report: &ValidationReport) -> Value {
    serde_json::to_value(OperationEnvelope::from_validation(report))
        .expect("JACQUES operation envelopes are serializable")
}

fn report_as_json(report: &ValidationReport) -> String {
    jacques_runtime::validation_envelope_json(report)
}

fn print_operation(envelope: &OperationEnvelope, json: bool) {
    if json {
        println!(
            "{}",
            serde_json::to_string(envelope).expect("JACQUES operation envelopes are serializable")
        );
        return;
    }
    if !envelope.diagnostics.is_empty() {
        print_report(&ValidationReport::new(envelope.diagnostics.clone()));
        return;
    }
    match envelope.outcome {
        OperationOutcome::Planned => {
            let changeset = envelope
                .changeset
                .as_ref()
                .expect("a planned operation always has a changeset");
            println!("planned: {}", changeset.id);
            for path in &changeset.scope {
                println!("- {path}");
            }
        }
        OperationOutcome::Applied => {
            let status = envelope
                .evidence
                .first()
                .map_or("applied", |evidence| evidence.status.as_str());
            println!("applied: {status}");
        }
        OperationOutcome::Valid => println!("valid"),
        OperationOutcome::Invalid => {
            print_report(&ValidationReport::new(envelope.diagnostics.clone()));
        }
    }
}

fn operation_exit_code(envelope: &OperationEnvelope) -> ExitCode {
    if envelope.outcome == OperationOutcome::Invalid {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn print_help() {
    println!(
        "  jacques migration plan --workspace <dir> --input <workspace-relative-JSON> [--save] [--json]\n    (review-only canonical v1.0-to-v1.1 plan; --save stores only the private validated plan)\n  jacques migration apply --workspace <dir> --plan <private-plan-path> [--json]\n  jacques migration recover --workspace <dir> [--json]"
    );
    println!(
        "JACQUES deterministic jacques toolkit\n\nUSAGE:\n  jacques validate [--workspace <dir>] [--profile portable|jacques] [--json]\n  jacques validate [--profile portable|jacques] [--json] <DESIGN.md>\n  jacques check [--workspace <dir>] [--ci] [--json]\n  jacques check plan|run [--workspace <dir>] [--tier fast|ui|compatibility|release] [--changed <repository-relative-path>]... [--ci] [--json]\n  jacques inspect <DESIGN.md>\n  jacques design plan --workspace <dir> --path <declared-DESIGN.md> --contents-file <UTF8-file> [--json]\n  jacques design apply --workspace <dir> --plan-file <plan.json> [--json]\n  jacques design contract inspect <DESIGN.md> [--json]\n  jacques design contract validate <DESIGN.md> [--json]\n  jacques design contract export --profile strict-stitch|extended-jacques <DESIGN.md> [--json]\n  jacques design contract export --target dtcg <PRESENTATION-REGISTRY.yaml> [--json]\n  jacques design contract flatten --workspace <dir> --surface <declared-id> [--json]\n  jacques design affinity inspect --workspace <dir> --sidecar <repository-relative-path> [--json]\n  jacques design affinity validate --workspace <dir> --sidecar <repository-relative-path> [--json]\n  jacques change inspect <UI-CHANGE-PACKET.yaml>\n  jacques change validate <UI-CHANGE-PACKET.yaml> [--json|--sarif]\n  jacques brand inspect <BRAND-SNAPSHOT.yaml>\n  jacques brand validate <BRAND-SNAPSHOT.yaml> [--json]\n  jacques policy baseline propose --workspace <dir> [--json]\n    (read-only strict-simple baseline candidate; review and manual placement are required before any binding)\n  jacques lock generate --workspace <dir> [--json]\n  jacques lock validate --workspace <dir> [--json]\n  jacques registry inspect <REGISTRY.yaml>\n  jacques registry resolve <REGISTRY.yaml> --mode <declared-mode> [--json]\n  jacques registry validate <REGISTRY.yaml> [--json]\n  jacques registry persist plan --workspace <dir> --packet <repo-relative-YAML> --variable <id> --mode <declared-mode> --value <literal> --json\n  jacques registry persist apply --workspace <dir> --plan-file <private-plan.json> --review-evidence <repo-relative-YAML> --json\n  jacques component inspect <COMPONENT-CONTRACT.yaml>\n  jacques component validate <COMPONENT-CONTRACT.yaml> [--json|--sarif]\n  jacques requirements inspect <SPEC.md>\n  jacques requirements reconcile <SPEC.md> [--json]\n  jacques requirements validate <SPEC.md> <REQUIREMENTS.yaml> [--json]\n  jacques requirements candidates reconcile <SPEC.md> [--json]\n  jacques requirements candidates validate <SPEC.md> <REQUIREMENTS.yaml> <RELEASE-GATES.md> <CLASSIFICATIONS.yaml> [--json]\n  jacques skills discover [--workspace <dir>] [--provider-catalog <path>]... [--json]\n  jacques skills resolve <capability> [--workspace <dir>] [--skill <name>] [--host <host>] [--provider-catalog <path>]... [--json]"
    );
    println!(
        "  jacques check run [--workspace <dir>] [--tier fast|ui|compatibility|release] [--changed <repository-relative-path>]... [--ci] --sarif\n    (`check run` SARIF is a diagnostics-only projection and cannot be combined with its JACQUES-specific --json run envelope)"
    );
    println!(
        "  jacques generate next-bindings plan|apply|validate --workspace <dir> [--surface <declared-id>|--plan-file <plan.json>] [--json]
  jacques generate react-bindings plan --workspace <dir> --surface <declared-id> [--json]\n  jacques generate react-bindings apply --workspace <dir> --plan-file <generated-bindings-plan.json> [--json]\n  jacques generate react-bindings validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate vue-bindings plan --workspace <dir> --surface <declared-id> [--json]\n  jacques generate vue-bindings apply --workspace <dir> --plan-file <generated-bindings-plan.json> [--json]\n  jacques generate vue-bindings validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate solid-bindings plan --workspace <dir> --surface <declared-id> [--json]\n  jacques generate solid-bindings apply --workspace <dir> --plan-file <generated-bindings-plan.json> [--json]\n  jacques generate solid-bindings validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate svelte-bindings plan --workspace <dir> --surface <declared-id> [--json]\n  jacques generate svelte-bindings apply --workspace <dir> --plan-file <generated-bindings-plan.json> [--json]\n  jacques generate svelte-bindings validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate react-dev-bridge plan|apply|validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate vue-dev-bridge plan|apply|validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate solid-dev-bridge plan|apply|validate --workspace <dir> --surface <declared-id> [--json]\n  jacques generate svelte-dev-bridge plan|apply|validate --workspace <dir> --surface <declared-id> [--json]"
    );
    println!(
        "  jacques component registry inspect <COMPONENT-REGISTRY.yaml> [--json]\n  jacques component registry validate <COMPONENT-REGISTRY.yaml> [--json|--sarif]\n    (Standalone validation SARIF is diagnostics-only, requires one safe CWD-relative regular UTF-8 path, and is mutually exclusive with --json.)"
    );
    println!(
        "  jacques design import stitch --workspace <dir> --source <repository-relative-DESIGN.md> --target <manifest-declared-DESIGN.md> [--json]\n  jacques design inspect affinity --workspace <dir> --sidecar <repository-relative-path> [--json]\n  jacques design validate affinity --workspace <dir> --sidecar <repository-relative-path> [--json]\n    (the nested `jacques design affinity inspect|validate` form is also accepted)\n  jacques design inspect penpot --workspace <dir> --bundle <repository-relative-path> [--json]\n  jacques design validate penpot --workspace <dir> --bundle <repository-relative-path> [--json]\n    (the nested `jacques design penpot inspect|validate` form is also accepted)\n  jacques design inspect figma --workspace <dir> --bundle <repository-relative-path> [--json]\n  jacques design validate figma --workspace <dir> --bundle <repository-relative-path> [--json]\n    (the nested `jacques design figma inspect|validate` form is also accepted)"
    );
    println!(
        "  jacques design inspect screenshot --workspace <dir> --descriptor <repository-relative-path> [--json]\n  jacques design validate screenshot --workspace <dir> --descriptor <repository-relative-path> [--json]\n    (the nested `jacques design screenshot inspect|validate` form is also accepted)\n  jacques design inspect html --workspace <dir> --descriptor <repository-relative-path> [--json]\n  jacques design validate html --workspace <dir> --descriptor <repository-relative-path> [--json]\n    (the nested `jacques design html inspect|validate` form is also accepted)"
    );
    println!(
        "  jacques design inspect asset --workspace <dir> --descriptor <repository-relative-path> [--json]\n  jacques design validate asset --workspace <dir> --descriptor <repository-relative-path> [--json]\n    (the nested `jacques design asset inspect|validate` form is also accepted)"
    );
    println!(
        "  jacques design inspect mcp-source --workspace <dir> --descriptor <repository-relative-path> [--json]\n  jacques design validate mcp-source --workspace <dir> --descriptor <repository-relative-path> [--json]\n    (the nested `jacques design mcp-source inspect|validate` form is also accepted)"
    );
    println!(
        "  jacques design context inspect --workspace <dir> --packet <repository-relative-path> [--json]\n  jacques design context validate --workspace <dir> --packet <repository-relative-path> [--json]\n    (the `jacques design inspect|validate context` form is also accepted)"
    );
    println!(
        "  jacques adapter projection --workspace <dir> --surface <declared-id> [--mode <declared-mode>] --json\n    (read-only lock-bound projection; never a build, runtime, or conformance claim)\n  jacques adapter phase4a validate --workspace <dir> --receipt <repository-relative-json> --json\n    (read-only receipt validation; never runs evidence or establishes conformance)\n  jacques adapter conformance inspect --workspace <dir> --report <repository-relative-path> [--json]\n  jacques adapter conformance validate --workspace <dir> --report <repository-relative-path> [--json]\n  jacques adapter conformance run-react-vite --workspace <dir> --report fixtures/adapter-conformance/v1/react-vite-report.json [--json]\n  jacques adapter conformance run-vue-vite --workspace <dir> --report fixtures/adapter-conformance/v1/vue-vite-report.json [--json]\n  jacques adapter conformance run-solid-vite --workspace <dir> --report fixtures/adapter-conformance/v1/solid-vite-report.json [--json]\n  jacques adapter conformance run-svelte-vite --workspace <dir> --report fixtures/adapter-conformance/v1/svelte-vite-report.json [--json]\n    (Unix-only; v1 evidence integrity plus pinned nonpersistent React/Vite, Vue/Vite, Solid/Vite, and Svelte/Vite static checks, never conformance)"
    );
    println!(
        "  jacques skills capabilities [--workspace <dir>] [--provider-catalog <path>]... [--json]\n  jacques skills bindings [--workspace <dir>] [--provider-catalog <path>]... [--json]\n  jacques harness detect [--workspace <dir>] [--json]\n  jacques harness inspect [--workspace <dir>] [--json]\n  jacques harness integrate --target codex --dry-run [--workspace <dir>] [--json]\n  jacques harness integrate --target codex --expected-revision <digest> --write [--workspace <dir>] [--json]\n  jacques serve [--workspace <dir>] [--port <0-65535>] [--plan-file <repo-relative-plan>] [--review-evidence <repo-relative-YAML>] [--presentation-registry-plan-file <repo-relative-plan>] [--presentation-registry-review-evidence <repo-relative-YAML>]\n  jacques mcp [--workspace <dir>] [--port <0-65535>] [--presentation-registry-plan-file <repo-relative-plan>] [--presentation-registry-review-evidence <repo-relative-YAML>]"
    );
}

#[cfg(test)]
mod runtime_fixture_tests {
    use std::io::Cursor;

    use super::*;

    #[test]
    fn runtime_output_drain_is_bounded_without_stopping_the_read() {
        let source = vec![b'x'; RUNTIME_FIXTURE_OUTPUT_MAXIMUM_BYTES * 4];
        let output = drain_runtime_output(Cursor::new(source));

        assert_eq!(output.bytes.len(), RUNTIME_FIXTURE_OUTPUT_MAXIMUM_BYTES);
        assert!(output.truncated);
    }

    #[test]
    fn runtime_snapshot_digest_is_stable_and_content_bound() {
        let mut files = BTreeMap::new();
        files.insert("scripts/runner.mjs".to_owned(), "runner".to_owned());
        files.insert("fixtures/example/App.jsx".to_owned(), "app".to_owned());
        let first = runtime_fixture_snapshot_digest(&files);
        let second = runtime_fixture_snapshot_digest(&files);
        files.insert("fixtures/example/App.jsx".to_owned(), "changed".to_owned());

        assert_eq!(first, second);
        assert_ne!(first, runtime_fixture_snapshot_digest(&files));
    }

    #[test]
    fn adapter_projection_refuses_an_input_from_a_different_resolution() {
        let resolution = jacques_runtime::WorkspaceSemanticResolution {
            schema_version: "jacques-presentation-resolution/v1".to_owned(),
            surface_id: "react-web".to_owned(),
            adapter_id: "jacques/react-css-modules".to_owned(),
            adapter_version_requirement: "^0.1".to_owned(),
            capability_profile_id: "react-web".to_owned(),
            mode_id: "dark".to_owned(),
            values: BTreeMap::new(),
            report: ValidationReport::default(),
        };
        let input = jacques_adapter_api::ResolvedPresentationInput::new(
            "other-web",
            "react-web",
            "dark",
            vec![jacques_adapter_api::ResolvedPresentationValue {
                variable_id: "color.canvas".to_owned(),
                value: "#102B3A".to_owned(),
            }],
        )
        .expect("fixture input should be valid");

        assert_eq!(
            adapter_semantic_projection_response(&resolution, &input),
            Err("projection-refused")
        );
    }

    #[cfg(unix)]
    #[test]
    fn runtime_process_tree_supervisor_kills_a_term_ignoring_grandchild() {
        let mut command = Command::new("sh");
        command.args(["-c", "trap '' TERM; (trap '' TERM; sleep 30) & wait"]);
        command.stdout(Stdio::null()).stderr(Stdio::null());
        command.process_group(0);
        let mut child = command.spawn().expect("supervisor fixture should spawn");
        let process_group = child.id();

        std::thread::sleep(Duration::from_millis(20));
        assert!(fixture_process_group_is_alive(process_group));
        assert!(terminate_fixture_process_tree(
            &mut child,
            process_group,
            Duration::from_millis(20),
        ));
        assert!(!fixture_process_group_is_alive(process_group));
    }
}

#[cfg(test)]
mod check_executor_tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    fn planned(id: CheckId) -> jacques_core::PlannedCheck {
        jacques_core::PlannedCheck {
            id,
            reasons: Vec::new(),
        }
    }

    fn plan(checks: Vec<jacques_core::PlannedCheck>) -> CheckPlan {
        CheckPlan {
            schema_version: "jacques-check-plan/v1".to_owned(),
            tier: CheckTier::Ui,
            changed_paths: Vec::new(),
            checks,
            diagnostics: Vec::new(),
        }
    }

    fn completed(
        planned: &jacques_core::PlannedCheck,
        status: FastCheckRunStatus,
    ) -> ExecutedFastCheck {
        ExecutedFastCheck {
            id: planned.id.clone(),
            status,
            blocked_by: None,
            diagnostics: Vec::new(),
            evidence: None,
        }
    }

    fn next_started(starts: &mpsc::Receiver<String>) -> String {
        starts
            .recv_timeout(Duration::from_secs(1))
            .expect("expected check wave to start within its bounded coordination window")
    }

    struct ControlledSchedule {
        starts: mpsc::Receiver<String>,
        releases: BTreeMap<String, mpsc::Sender<()>>,
        result: mpsc::Receiver<Vec<ExecutedFastCheck>>,
    }

    impl ControlledSchedule {
        fn start(plan: CheckPlan) -> Self {
            let (starts_sender, starts) = mpsc::channel();
            let mut releases = BTreeMap::new();
            let mut receivers = BTreeMap::new();
            for check in &plan.checks {
                let (sender, receiver) = mpsc::channel();
                releases.insert(check.id.as_str(), sender);
                receivers.insert(check.id.as_str(), receiver);
            }
            let receivers = Arc::new(Mutex::new(receivers));
            let (result_sender, result) = mpsc::channel();
            std::thread::spawn({
                let receivers = Arc::clone(&receivers);
                move || {
                    let checks = schedule_check_plan(&plan, move |check| {
                        let id = check.id.as_str();
                        starts_sender
                            .send(id.clone())
                            .expect("test receiver exists");
                        receivers
                            .lock()
                            .expect("test release map is available")
                            .remove(&id)
                            .expect("every synthetic check has one release")
                            .recv_timeout(Duration::from_secs(2))
                            .expect("test must release each started check");
                        completed(check, FastCheckRunStatus::Passed)
                    });
                    result_sender.send(checks).expect("test receiver exists");
                }
            });
            Self {
                starts,
                releases,
                result,
            }
        }

        fn release(&self, id: &str) {
            self.releases[id].send(()).expect("release started check");
        }

        fn release_wave(&self, expected: &[&str]) {
            if read_only_worker_limit() >= expected.len() {
                let started = (0..expected.len())
                    .map(|_| next_started(&self.starts))
                    .collect::<BTreeSet<_>>();
                assert_eq!(
                    started,
                    expected.iter().map(|id| (*id).to_owned()).collect()
                );
                for id in expected {
                    self.release(id);
                }
            } else {
                for id in expected {
                    assert_eq!(next_started(&self.starts), *id);
                    self.release(id);
                }
            }
        }

        fn finish(self) -> Vec<ExecutedFastCheck> {
            self.result
                .recv_timeout(Duration::from_secs(1))
                .expect("scheduler must finish after controlled releases")
        }
    }

    #[test]
    fn scheduler_enforces_waves_and_restores_planned_order() {
        let plan = plan(vec![
            planned(CheckId::Fast(FastCheck::Manifest)),
            planned(CheckId::Fast(FastCheck::Design)),
            planned(CheckId::Fast(FastCheck::PresentationRegistry)),
            planned(CheckId::Fast(FastCheck::Lockfile)),
            planned(CheckId::Ui(UiCheck::StaticSurface("web".to_owned()))),
            planned(CheckId::Ui(UiCheck::RuntimeFixture(
                RuntimeFixture::ReactViteSsrHydration,
            ))),
            planned(CheckId::Ui(UiCheck::RuntimeFixture(
                RuntimeFixture::VueViteSsrHydration,
            ))),
        ]);
        let schedule = ControlledSchedule::start(plan);
        assert_eq!(next_started(&schedule.starts), "manifest");
        schedule.release("manifest");
        schedule.release_wave(&["design", "presentation-registry"]);
        schedule.release_wave(&["lockfile", "ui-static-surface:web"]);

        assert_eq!(
            next_started(&schedule.starts),
            "ui-runtime-fixture:react-vite-ssr-hydration"
        );
        assert!(
            schedule
                .starts
                .recv_timeout(Duration::from_millis(100))
                .is_err()
        );
        schedule.release("ui-runtime-fixture:react-vite-ssr-hydration");
        assert_eq!(
            next_started(&schedule.starts),
            "ui-runtime-fixture:vue-vite-ssr-hydration"
        );
        schedule.release("ui-runtime-fixture:vue-vite-ssr-hydration");

        let checks = schedule.finish();
        assert_eq!(
            checks
                .iter()
                .map(|check| check.id.as_str())
                .collect::<Vec<_>>(),
            [
                "manifest",
                "design",
                "presentation-registry",
                "lockfile",
                "ui-static-surface:web",
                "ui-runtime-fixture:react-vite-ssr-hydration",
                "ui-runtime-fixture:vue-vite-ssr-hydration",
            ]
        );
    }

    #[test]
    fn scheduler_keeps_warnings_nonblocking_and_preserves_blocker_identity() {
        let plan = plan(vec![
            planned(CheckId::Fast(FastCheck::Manifest)),
            planned(CheckId::Fast(FastCheck::PresentationRegistry)),
            planned(CheckId::Fast(FastCheck::Lockfile)),
            planned(CheckId::Ui(UiCheck::StaticSurface("web".to_owned()))),
        ]);
        let checks = schedule_check_plan(&plan, |check| {
            let mut result = completed(check, FastCheckRunStatus::Passed);
            if check.id == CheckId::Fast(FastCheck::Manifest) {
                result.diagnostics.push(Diagnostic::new(
                    "JACQUES-TEST-WARNING",
                    Severity::Warning,
                    "synthetic nonblocking warning",
                    None,
                ));
                result.evidence = Some(serde_json::json!({"synthetic": "manifest"}));
            }
            if check.id == CheckId::Fast(FastCheck::PresentationRegistry) {
                result.status = FastCheckRunStatus::Failed;
            }
            result
        });

        assert_eq!(checks[0].status, FastCheckRunStatus::Passed);
        assert_eq!(checks[0].diagnostics[0].code, "JACQUES-TEST-WARNING");
        assert_eq!(
            checks[0].evidence,
            Some(serde_json::json!({"synthetic": "manifest"}))
        );
        assert_eq!(checks[1].status, FastCheckRunStatus::Failed);
        assert_eq!(checks[2].status, FastCheckRunStatus::Blocked);
        assert_eq!(checks[3].status, FastCheckRunStatus::Blocked);
        assert_eq!(
            checks[2].blocked_by,
            Some(CheckId::Fast(FastCheck::PresentationRegistry))
        );
        assert_eq!(
            checks[3].blocked_by,
            Some(CheckId::Fast(FastCheck::PresentationRegistry))
        );
    }
}
