//! Bounded loopback Presentation Studio daemon.
//!
//! This crate serves fixed, embedded Studio assets and a same-origin JSON API
//! backed by one [`jacques_runtime::PreviewSession`]. It has no watcher, process
//! execution, or remote transport. It normally has no repository writer; an
//! explicit local launch may bind one already-reviewed repository replacement.
//! In-process hosts may share its opaque preview-session and one launch-bound
//! reviewed registry capability with MCP.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt::{self, Write as _};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

use getrandom::fill;
use jacques_core::{
    PresentationConstraint, PresentationInspection, PresentationRegistry, PresentationVariable,
    validate_presentation_registry_yaml,
};
use jacques_runtime::{
    PreviewAccess, PreviewChange, PreviewSession, PreviewSessionOpen, PreviewSessionSnapshot,
    PreviewStoreError, REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION,
    ReadOnlyWorkspace, ReviewedDesignChange, ReviewedDesignChangeApplyOutcome,
    ReviewedDesignChangeApplyResponse, ReviewedDesignChangeRequest, ReviewedDesignChangeSummary,
    ReviewedPresentationRegistryChange, ReviewedPresentationRegistryChangeApplyOutcome,
    ReviewedPresentationRegistryChangeApplyResponse,
    ReviewedPresentationRegistryChangeConfirmation, ReviewedPresentationRegistryChangeRequest,
    ReviewedPresentationRegistryChangeSummary, ReviewedPresentationRegistryPreviewApplyError,
    Workspace, load_workspace, read_design_documents, read_presentation_registry,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_REQUEST_BODY_BYTES: usize = 64 * 1024;
const MAX_REQUEST_LINE_BYTES: usize = 4 * 1024;
const MAX_HEADER_LINE_BYTES: usize = 8 * 1024;
const MAX_HEADER_BYTES: usize = 32 * 1024;
const MAX_HEADER_COUNT: usize = 64;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const NONCE_BYTES: usize = 32;
const STUDIO_BOOTSTRAP_SCHEMA_VERSION: &str = "jacques-studio-bootstrap/v1";
const REVIEWED_DESIGN_APPLY_SCHEMA_VERSION: &str = "jacques-reviewed-design-apply/v1";
const CANCELLATION_POLL_INTERVAL: Duration = Duration::from_millis(5);

/// Inputs accepted by the local daemon launcher.
#[derive(Clone, Debug)]
pub struct DaemonConfig {
    /// A path within the workspace to discover and validate.
    pub workspace: PathBuf,
    /// Loopback port; zero asks the operating system for an available port.
    pub port: u16,
    /// An optional, launch-bound reviewed replacement capability for the local daemon.
    pub reviewed_design: Option<ReviewedDesignChangeRequest>,
    /// An optional, launch-bound reviewed registry-value capability for the local daemon.
    pub reviewed_presentation_registry: Option<ReviewedPresentationRegistryChangeRequest>,
}

/// Server-owned identity used internally to scope the preview session.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrustedScope {
    pub workspace_id: String,
    pub worktree_id: String,
    pub revision_id: String,
}

/// A running daemon after a loopback listener has been opened.
pub struct Daemon {
    listener: TcpListener,
    authority: String,
    nonce: String,
    scope: TrustedScope,
    session: Arc<PreviewSession>,
    registry: PresentationRegistry,
    presentation_inspection: PresentationInspection,
    reviewed_design: Option<ReviewedDesignChange>,
    reviewed_presentation_registry: Option<Arc<ReviewedPresentationRegistryChange>>,
    preview_invalidated: AtomicBool,
    cancellation: DaemonCancellation,
}

/// Process-local capability that can stop one daemon without exposing its listener,
/// workspace, nonce, or preview session.
#[derive(Clone)]
pub struct DaemonCancellation {
    state: Arc<CancellationState>,
}

struct CancellationState {
    cancelled: AtomicBool,
    preview_gate: Mutex<bool>,
    session: Arc<PreviewSession>,
}

/// Non-secret launch details suitable for CLI output.
#[derive(Clone, Eq, PartialEq)]
pub struct DaemonLaunch {
    /// Loopback address only.
    pub address: SocketAddr,
    /// Studio URL. The nonce is in the fragment and therefore never sent in HTTP requests.
    pub studio_url: String,
}

impl fmt::Debug for Daemon {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Daemon")
            .field("listener", &self.listener)
            .field("authority", &self.authority)
            .field("nonce", &"<redacted>")
            .field("scope", &self.scope)
            .field("session", &"<opaque shared preview>")
            .field(
                "reviewed_design",
                &self
                    .reviewed_design
                    .as_ref()
                    .map(ReviewedDesignChange::summary),
            )
            .field(
                "reviewed_presentation_registry",
                &self
                    .reviewed_presentation_registry
                    .as_deref()
                    .map(ReviewedPresentationRegistryChange::summary),
            )
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for DaemonLaunch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DaemonLaunch")
            .field("address", &self.address)
            .field("studio_url", &"<redacted>")
            .finish()
    }
}

impl fmt::Debug for DaemonCancellation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DaemonCancellation")
            .field("cancelled", &self.is_cancelled())
            .finish_non_exhaustive()
    }
}

impl DaemonCancellation {
    /// Requests cancellation and closes the shared preview session exactly once.
    ///
    /// The first caller returns `true`. Later calls are harmless and return `false`.
    #[must_use]
    pub fn cancel(&self) -> bool {
        let mut preview_closed = self
            .state
            .preview_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.state.cancelled.load(Ordering::Acquire) {
            return false;
        }
        self.state.cancelled.store(true, Ordering::Release);
        if !*preview_closed {
            self.state.session.close();
            *preview_closed = true;
        }
        true
    }

    /// Returns whether this cancellation capability has been invoked.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.state.cancelled.load(Ordering::Acquire)
    }
}

/// A small HTTP request model used by the deterministic request boundary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpRequest {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A small HTTP response model used by tests and the TCP adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

/// Refusal from trusted workspace loading or daemon setup.
#[derive(Debug)]
pub enum DaemonError {
    Workspace(String),
    Registry(String),
    Random(String),
    Io(String),
    ReviewedDesign(String),
    ReviewedPresentationRegistry(String),
    Cancellation(String),
}

impl fmt::Display for DaemonError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Workspace(message)
            | Self::Registry(message)
            | Self::Random(message)
            | Self::Io(message)
            | Self::ReviewedDesign(message)
            | Self::ReviewedPresentationRegistry(message)
            | Self::Cancellation(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for DaemonError {}

impl Daemon {
    /// Opens a local-only daemon and its one server-owned preview session.
    ///
    /// # Errors
    ///
    /// Refuses invalid workspaces, absent/invalid registries, random-source
    /// failures, or inability to bind the requested loopback port.
    #[allow(clippy::too_many_lines)] // Launch capability validation belongs at this one boundary.
    pub fn open(config: &DaemonConfig) -> Result<(Self, DaemonLaunch), DaemonError> {
        if config.reviewed_design.is_some() && config.reviewed_presentation_registry.is_some() {
            return Err(DaemonError::ReviewedPresentationRegistry(
                "serve may bind only one reviewed repository capability per launch".to_owned(),
            ));
        }
        let workspace = load_workspace(&config.workspace)
            .map_err(|error| DaemonError::Workspace(error.to_string()))?;
        let (registry, registry_source, presentation_inspection) = validated_registry(&workspace)?;
        let scope = trusted_scope(&workspace, &registry_source)?;
        let reviewed_design = config
            .reviewed_design
            .as_ref()
            .map(|request| {
                ReadOnlyWorkspace::open(&workspace.root)
                    .map_err(|_| {
                        DaemonError::ReviewedDesign(
                            "reviewed design capability requires a safe local workspace".to_owned(),
                        )
                    })
                    .and_then(|workspace| {
                        ReviewedDesignChange::open(workspace, request.clone()).map_err(|error| {
                            DaemonError::ReviewedDesign(format!(
                                "reviewed design capability was refused: {}",
                                error.reason()
                            ))
                        })
                    })
            })
            .transpose()?;
        let reviewed_presentation_registry = config
            .reviewed_presentation_registry
            .as_ref()
            .map(|request| {
                ReadOnlyWorkspace::open(&workspace.root)
                    .map_err(|_| {
                        DaemonError::ReviewedPresentationRegistry(
                            "reviewed presentation registry capability requires a safe local workspace"
                                .to_owned(),
                        )
                    })
                    .and_then(|workspace| {
                        ReviewedPresentationRegistryChange::open(workspace, request.clone())
                            .map(Arc::new)
                            .map_err(|error| {
                                DaemonError::ReviewedPresentationRegistry(format!(
                                    "reviewed presentation registry capability was refused: {}",
                                    error.reason()
                                ))
                            })
                    })
            })
            .transpose()?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, config.port)).map_err(|error| {
            DaemonError::Io(format!("could not bind loopback listener: {error}"))
        })?;
        let address = listener
            .local_addr()
            .map_err(|error| DaemonError::Io(error.to_string()))?;
        let authority = format!("http://{address}");
        let nonce = random_nonce()?;
        let access = PreviewAccess {
            workspace_id: scope.workspace_id.clone(),
            worktree_id: scope.worktree_id.clone(),
            session_id: digest_hex(nonce.as_bytes()),
            expected_revision: scope.revision_id.clone(),
        };
        let session = Arc::new(
            PreviewSession::open(PreviewSessionOpen {
                access: access.clone(),
                registry: registry.clone(),
                initial_mode: None,
                initial_profile: None,
            })
            .map_err(|error| DaemonError::Registry(error.to_string()))?,
        );
        let cancellation = DaemonCancellation {
            state: Arc::new(CancellationState {
                cancelled: AtomicBool::new(false),
                preview_gate: Mutex::new(false),
                session: Arc::clone(&session),
            }),
        };
        let launch = DaemonLaunch {
            address,
            studio_url: format!("{authority}/#jacques-nonce={nonce}"),
        };
        Ok((
            Self {
                listener,
                authority,
                nonce,
                scope,
                session,
                registry,
                presentation_inspection,
                reviewed_design,
                reviewed_presentation_registry,
                preview_invalidated: AtomicBool::new(false),
                cancellation,
            },
            launch,
        ))
    }

    /// Accepts loopback connections forever. The listener never logs the nonce.
    ///
    /// # Errors
    ///
    /// Returns only when accepting a connection fails.
    pub fn serve_forever(&self) -> Result<(), DaemonError> {
        if self.cancellation.is_cancelled() {
            return Err(DaemonError::Cancellation(
                "daemon has been cancelled".to_owned(),
            ));
        }
        for stream in self.listener.incoming() {
            let mut stream = stream.map_err(|error| DaemonError::Io(error.to_string()))?;
            self.serve_connection(&mut stream);
        }
        Ok(())
    }

    /// Returns a capability that can stop this daemon's bounded local serving loop.
    #[must_use]
    pub fn cancellation(&self) -> DaemonCancellation {
        self.cancellation.clone()
    }

    /// Stops this daemon's preview session and requests cancellation.
    ///
    /// The operation is idempotent and never affects another daemon.
    #[must_use]
    pub fn cancel(&self) -> bool {
        self.cancellation.cancel()
    }

    /// Serves loopback requests until the matching cancellation capability is invoked.
    ///
    /// The listener is temporarily nonblocking so cancellation does not depend on a
    /// new connection. Its original blocking behavior is restored before returning.
    ///
    /// # Errors
    ///
    /// Returns listener failures or a refusal for a capability owned by another daemon.
    pub fn serve_until_cancelled(
        &self,
        cancellation: &DaemonCancellation,
    ) -> Result<(), DaemonError> {
        if !Arc::ptr_eq(&self.cancellation.state, &cancellation.state) {
            return Err(DaemonError::Cancellation(
                "cancellation capability does not belong to this daemon".to_owned(),
            ));
        }
        self.listener
            .set_nonblocking(true)
            .map_err(|error| DaemonError::Io(error.to_string()))?;
        let result = loop {
            if cancellation.is_cancelled() {
                break Ok(());
            }
            match self.listener.accept() {
                Ok((mut stream, _)) => {
                    // BSD-derived platforms may inherit `O_NONBLOCK` from the
                    // listener. Request reads are deadline-bounded, but they
                    // must still wait for bytes that arrive after `accept`.
                    stream
                        .set_nonblocking(false)
                        .map_err(|error| DaemonError::Io(error.to_string()))?;
                    self.serve_connection(&mut stream);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(CANCELLATION_POLL_INTERVAL);
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                Err(error) => break Err(DaemonError::Io(error.to_string())),
            }
        };
        self.listener
            .set_nonblocking(false)
            .map_err(|error| DaemonError::Io(error.to_string()))?;
        result
    }

    /// Handles one accepted connection. Client read and write failures are
    /// deliberately isolated so a local reset cannot stop the listener.
    fn serve_connection(&self, stream: &mut TcpStream) {
        let response =
            read_request(stream).map_or_else(bad_request, |request| self.handle(request));
        let _ = write_response(stream, &response);
    }

    /// Handles an already-bounded request without network or filesystem input.
    #[must_use]
    #[allow(clippy::needless_pass_by_value)] // This boundary consumes a parsed request from the TCP adapter.
    pub fn handle(&self, request: HttpRequest) -> HttpResponse {
        match request.path.as_str() {
            "/" | "/index.html" if request.method == "GET" => {
                static_response(INDEX_HTML, "text/html; charset=utf-8")
            }
            "/assets/jacques-studio.js" if request.method == "GET" => {
                static_response(STUDIO_JS, "text/javascript; charset=utf-8")
            }
            "/assets/jacques-studio.css" if request.method == "GET" => {
                static_response(STUDIO_CSS, "text/css; charset=utf-8")
            }
            path if path.starts_with("/api/") => self.handle_api(&request),
            _ => text_response(404, "not found"),
        }
    }

    /// Returns only hashed server-owned scope IDs; it never returns the nonce.
    #[must_use]
    pub fn scope(&self) -> &TrustedScope {
        &self.scope
    }

    /// Returns the daemon-owned, opaque preview-session capability.
    ///
    /// The handle shares exactly this daemon's in-memory preview state with an
    /// in-process consumer. It exposes no nonce, workspace path, revision,
    /// session identifier, or persistence operation.
    #[must_use]
    pub fn preview_session(&self) -> Arc<PreviewSession> {
        Arc::clone(&self.session)
    }

    /// Returns the exact launch-bound reviewed registry capability, when configured.
    ///
    /// The opaque process-local handle exposes no caller-selected path, review
    /// material location, source contents, nonce, or preview access identity.
    #[must_use]
    pub fn reviewed_presentation_registry_capability(
        &self,
    ) -> Option<Arc<ReviewedPresentationRegistryChange>> {
        self.reviewed_presentation_registry.as_ref().map(Arc::clone)
    }

    fn handle_api(&self, request: &HttpRequest) -> HttpResponse {
        let _preview_gate = self
            .cancellation
            .state
            .preview_gate
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if self.cancellation.is_cancelled() {
            self.preview_invalidated.store(true, Ordering::Release);
            return text_response(409, "preview session requires restart");
        }
        self.handle_api_active(request)
    }

    fn handle_api_active(&self, request: &HttpRequest) -> HttpResponse {
        if request.method != "GET" && request.method != "POST" {
            return text_response(405, "method not allowed");
        }
        if request.body.len() > MAX_REQUEST_BODY_BYTES {
            return text_response(413, "request body too large");
        }
        if let Some(origin) = header(&request.headers, "origin")
            && origin != self.authority
        {
            return text_response(403, "same-origin request required");
        }
        if !header(&request.headers, "x-jacques-nonce")
            .is_some_and(|nonce| constant_time_eq(nonce.as_bytes(), self.nonce.as_bytes()))
        {
            return text_response(401, "authentication required");
        }
        if matches!(
            (request.method.as_str(), request.path.as_str()),
            (
                "POST",
                "/api/reviewed-design/apply" | "/api/reviewed-presentation-registry/apply"
            )
        ) && header(&request.headers, "origin") != Some(self.authority.as_str())
        {
            return text_response(403, "same-origin request required");
        }
        if (self.preview_invalidated.load(Ordering::Acquire) || !self.session.is_available())
            && matches!(
                request.path.as_str(),
                "/api/studio/bootstrap"
                    | "/api/preview"
                    | "/api/preview/apply"
                    | "/api/preview/undo"
                    | "/api/preview/redo"
                    | "/api/preview/reset"
                    | "/api/reviewed-presentation-registry/preview-match"
            )
        {
            return text_response(409, "preview session requires restart");
        }
        let result = match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/studio/bootstrap") => self
                .session
                .snapshot()
                .map(|snapshot| {
                    studio_bootstrap(
                        snapshot,
                        &self.registry,
                        &self.presentation_inspection,
                        self.reviewed_design
                            .as_ref()
                            .map(ReviewedDesignChange::summary),
                        self.reviewed_presentation_registry
                            .as_deref()
                            .map(ReviewedPresentationRegistryChange::summary),
                    )
                })
                .and_then(as_json),
            ("GET", "/api/reviewed-design") => match &self.reviewed_design {
                Some(capability) => as_json(capability.summary()),
                None => return text_response(404, "not found"),
            },
            ("POST", "/api/reviewed-design/apply") => {
                return self.apply_reviewed_design(&request.body);
            }
            ("GET", "/api/reviewed-presentation-registry") => {
                match &self.reviewed_presentation_registry {
                    Some(capability) => as_json(capability.summary()),
                    None => return text_response(404, "not found"),
                }
            }
            ("GET", "/api/reviewed-presentation-registry/preview-match") => {
                let Some(capability) = &self.reviewed_presentation_registry else {
                    return text_response(404, "not found");
                };
                self.session
                    .reviewed_presentation_registry_preview_match(capability.summary())
                    .and_then(as_json)
            }
            ("POST", "/api/reviewed-presentation-registry/apply") => {
                return self.apply_reviewed_presentation_registry(&request.body);
            }
            ("GET", "/api/preview") => self.session.snapshot().and_then(as_json),
            ("POST", "/api/preview/apply") => {
                serde_json::from_slice::<PreviewChange>(&request.body)
                    .map_err(|_| invalid_request())
                    .and_then(|change| self.session.apply(change).and_then(as_json))
            }
            ("POST", "/api/preview/undo") => self.session.undo().and_then(as_json),
            ("POST", "/api/preview/redo") => self.session.redo().and_then(as_json),
            ("POST", "/api/preview/reset") => self.session.reset().and_then(as_json),
            _ => return text_response(404, "not found"),
        };
        match result {
            Ok(value) => json_response(200, &value),
            Err(error) => preview_error(&error),
        }
    }

    fn apply_reviewed_design(&self, body: &[u8]) -> HttpResponse {
        let Some(capability) = &self.reviewed_design else {
            return text_response(404, "not found");
        };
        let request = match serde_json::from_slice::<ReviewedDesignApplyRequest>(body) {
            Ok(request)
                if request.schema_version == REVIEWED_DESIGN_APPLY_SCHEMA_VERSION
                    && capability.confirms(
                        &request.confirmation.plan_id,
                        &request.confirmation.target_path,
                        &request.confirmation.before_digest,
                        &request.confirmation.after_digest,
                    ) =>
            {
                request
            }
            _ => return text_response(422, "reviewed design confirmation refused"),
        };
        let _ = request;
        match capability.apply() {
            Ok(result) => {
                if result.restart_required() {
                    self.preview_invalidated.store(true, Ordering::Release);
                }
                let status = if result.outcome() == ReviewedDesignChangeApplyOutcome::Refused {
                    409
                } else {
                    200
                };
                json_response(status, &result.safe_response())
            }
            Err(error) => json_response(
                409,
                &ReviewedDesignChangeApplyResponse {
                    schema_version: REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
                    outcome: ReviewedDesignChangeApplyOutcome::Refused,
                    summary: capability.summary().clone(),
                    restart_required: false,
                    reason: Some(error.reason()),
                },
            ),
        }
    }

    fn apply_reviewed_presentation_registry(&self, body: &[u8]) -> HttpResponse {
        let Some(capability) = &self.reviewed_presentation_registry else {
            return text_response(404, "not found");
        };
        let request = match serde_json::from_slice::<ReviewedPresentationRegistryApplyRequest>(body)
        {
            Ok(request)
                if request.schema_version
                    == REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION =>
            {
                request
            }
            _ => return text_response(422, "reviewed presentation registry confirmation refused"),
        };
        let response = match capability
            .apply_if_matching_preview(&self.session, &request.confirmation)
        {
            Ok(response) => response,
            Err(ReviewedPresentationRegistryPreviewApplyError::ConfirmationRefused) => {
                return text_response(422, "reviewed presentation registry confirmation refused");
            }
            Err(ReviewedPresentationRegistryPreviewApplyError::PreviewMismatch) => {
                return text_response(409, "reviewed presentation registry preview does not match");
            }
            Err(ReviewedPresentationRegistryPreviewApplyError::Preview(error)) => {
                return preview_error(&error);
            }
            Err(ReviewedPresentationRegistryPreviewApplyError::Change(error)) => {
                return json_response(
                    409,
                    &ReviewedPresentationRegistryChangeApplyResponse {
                        schema_version: REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION,
                        outcome: ReviewedPresentationRegistryChangeApplyOutcome::Refused,
                        summary: capability.summary().clone(),
                        restart_required: false,
                        reason: Some(error.reason()),
                    },
                );
            }
        };
        if response.restart_required {
            self.preview_invalidated.store(true, Ordering::Release);
        }
        let status = if response.outcome == ReviewedPresentationRegistryChangeApplyOutcome::Refused
        {
            409
        } else {
            200
        };
        json_response(status, &response)
    }
}

fn as_json(value: impl Serialize) -> Result<serde_json::Value, PreviewStoreError> {
    serde_json::to_value(value).map_err(|_| invalid_request())
}

const INDEX_HTML: &[u8] = include_bytes!("../studio-dist/index.html");
const STUDIO_JS: &[u8] = include_bytes!("../studio-dist/jacques-studio.js");
const STUDIO_CSS: &[u8] = include_bytes!("../studio-dist/jacques-studio.css");

/// The exact browser confirmation required to invoke the launch-bound reviewed change.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewedDesignApplyRequest {
    schema_version: String,
    confirmation: ReviewedDesignConfirmation,
}

/// Content-free fields the browser received from the bootstrap summary.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewedDesignConfirmation {
    plan_id: String,
    target_path: String,
    before_digest: String,
    after_digest: String,
}

/// The exact browser confirmation required to invoke one reviewed registry value change.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewedPresentationRegistryApplyRequest {
    schema_version: String,
    confirmation: ReviewedPresentationRegistryChangeConfirmation,
}

/// The finite, deliberately projection-free initial Studio data model.
///
/// This is a view over canonical registry and preview-store values, not a
/// second presentation contract. In particular it does not serialize raw
/// registry values, extensions, projections, source text, paths, or the
/// internal preview access identity.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioBootstrap {
    schema_version: &'static str,
    preview: PreviewSessionSnapshot,
    registry: StudioRegistry,
    presentation_inspection: PresentationInspection,
    profiles: Vec<String>,
    variables: Vec<StudioVariable>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reviewed_design: Option<ReviewedDesignChangeSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reviewed_presentation_registry: Option<ReviewedPresentationRegistryChangeSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioRegistry {
    id: String,
    version: String,
    modes: Vec<StudioMode>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioMode {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    extends: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct StudioVariable {
    id: String,
    #[serde(rename = "type")]
    value_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    domain: Option<jacques_core::PresentationDomain>,
    #[serde(skip_serializing_if = "Option::is_none")]
    label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    editable: bool,
    allowed_modes: Vec<String>,
    allowed_scopes: Vec<String>,
    constraints: Vec<PresentationConstraint>,
    affects: Vec<String>,
}

fn studio_bootstrap(
    snapshot: PreviewSessionSnapshot,
    registry: &PresentationRegistry,
    presentation_inspection: &PresentationInspection,
    reviewed_design: Option<&ReviewedDesignChangeSummary>,
    reviewed_presentation_registry: Option<&ReviewedPresentationRegistryChangeSummary>,
) -> StudioBootstrap {
    StudioBootstrap {
        schema_version: STUDIO_BOOTSTRAP_SCHEMA_VERSION,
        preview: snapshot,
        registry: StudioRegistry {
            id: registry.id.clone(),
            version: registry.version.to_string(),
            modes: registry
                .modes
                .iter()
                .map(|mode| StudioMode {
                    id: mode.id.clone(),
                    extends: mode.extends.clone(),
                })
                .collect(),
        },
        presentation_inspection: presentation_inspection.clone(),
        profiles: declared_profiles(registry),
        variables: registry.variables.iter().map(studio_variable).collect(),
        reviewed_design: reviewed_design.cloned(),
        reviewed_presentation_registry: reviewed_presentation_registry.cloned(),
    }
}

fn declared_profiles(registry: &PresentationRegistry) -> Vec<String> {
    registry
        .variables
        .iter()
        .flat_map(|variable| variable.constraints.iter())
        .filter_map(|constraint| match constraint {
            PresentationConstraint::Profiles { allowed } => Some(allowed),
            _ => None,
        })
        .flatten()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn studio_variable(variable: &PresentationVariable) -> StudioVariable {
    StudioVariable {
        id: variable.id.clone(),
        value_type: variable.value_type.clone(),
        domain: variable.domain,
        label: variable.label.clone(),
        description: variable.description.clone(),
        editable: variable.is_editable_in_dev(),
        allowed_modes: variable.allowed_modes.clone(),
        allowed_scopes: variable.allowed_scopes.clone(),
        constraints: variable.constraints.clone(),
        affects: variable.affects.clone(),
    }
}

fn validated_registry(
    workspace: &Workspace,
) -> Result<
    (
        jacques_core::PresentationRegistry,
        String,
        PresentationInspection,
    ),
    DaemonError,
> {
    let document = read_presentation_registry(workspace)
        .map_err(|error| DaemonError::Registry(error.to_string()))?
        .ok_or_else(|| {
            DaemonError::Registry("workspace does not declare a presentation registry".to_owned())
        })?;
    let validation = validate_presentation_registry_yaml(&document.source);
    let inspection = PresentationInspection::from_validation(&validation);
    validation
        .registry
        .filter(|_| validation.report.is_valid())
        .map(|registry| (registry, document.source, inspection))
        .ok_or_else(|| DaemonError::Registry("presentation registry is not valid".to_owned()))
}

fn trusted_scope(
    workspace: &Workspace,
    registry_source: &str,
) -> Result<TrustedScope, DaemonError> {
    let root = std::fs::canonicalize(&workspace.root)
        .map_err(|error| DaemonError::Workspace(error.to_string()))?;
    let documents = read_design_documents(workspace)
        .map_err(|error| DaemonError::Workspace(error.to_string()))?;
    let mut material = workspace.manifest_source.clone();
    material.push_str(registry_source);
    for document in documents {
        material.push_str(&document.relative_path);
        material.push_str(&document.source);
    }
    let root_bytes = root.to_string_lossy();
    Ok(TrustedScope {
        workspace_id: digest_hex(root_bytes.as_bytes()),
        worktree_id: digest_hex(root_bytes.as_bytes()),
        revision_id: digest_hex(material.as_bytes()),
    })
}

fn random_nonce() -> Result<String, DaemonError> {
    let mut bytes = [0_u8; NONCE_BYTES];
    fill(&mut bytes).map_err(|error| {
        DaemonError::Random(format!("could not create authentication nonce: {error}"))
    })?;
    let mut nonce = String::with_capacity(NONCE_BYTES * 2);
    for byte in bytes {
        write!(nonce, "{byte:02x}").expect("writing to String cannot fail");
    }
    Ok(nonce)
}

fn digest_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn constant_time_eq(candidate: &[u8], expected: &[u8]) -> bool {
    let mut difference = candidate.len() ^ expected.len();
    for (index, expected_byte) in expected.iter().enumerate() {
        difference |= usize::from(*expected_byte ^ candidate.get(index).copied().unwrap_or(0));
    }
    difference == 0
}
fn header<'a>(headers: &'a [(String, String)], wanted: &str) -> Option<&'a str> {
    headers
        .iter()
        .find_map(|(name, value)| name.eq_ignore_ascii_case(wanted).then_some(value.trim()))
}
fn invalid_request() -> PreviewStoreError {
    PreviewStoreError {
        report: jacques_types::ValidationReport::new(vec![jacques_types::Diagnostic::new(
            "JACQUES-DAEMON-004",
            jacques_types::Severity::Error,
            "Preview request JSON is invalid.",
            None,
        )]),
    }
}
fn preview_error(error: &PreviewStoreError) -> HttpResponse {
    // Current preview-store failures are bounded validation/refusal reports,
    // not concurrent-write conflicts. Reserve 409 for a future explicit drift
    // or conflict contract.
    json_response(422, &error.report)
}
fn static_response(bytes: &[u8], content_type: &'static str) -> HttpResponse {
    HttpResponse {
        status: 200,
        content_type,
        body: bytes.to_vec(),
    }
}
fn text_response(status: u16, body: &str) -> HttpResponse {
    HttpResponse {
        status,
        content_type: "text/plain; charset=utf-8",
        body: body.as_bytes().to_vec(),
    }
}
fn json_response(value: u16, body: &impl Serialize) -> HttpResponse {
    HttpResponse {
        status: value,
        content_type: "application/json; charset=utf-8",
        body: serde_json::to_vec(body).unwrap_or_else(|_| b"{}".to_vec()),
    }
}
fn bad_request(_: std::io::Error) -> HttpResponse {
    text_response(400, "bad request")
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<HttpRequest> {
    stream.set_write_timeout(Some(REQUEST_TIMEOUT))?;
    let deadline = Instant::now() + REQUEST_TIMEOUT;
    let mut consumed = 0;
    let line = read_bounded_line(stream, deadline, MAX_REQUEST_LINE_BYTES, &mut consumed)?;
    let mut parts = line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| std::io::Error::other("missing method"))?
        .to_owned();
    let path = parts
        .next()
        .ok_or_else(|| std::io::Error::other("missing path"))?
        .to_owned();
    if parts.next() != Some("HTTP/1.1")
        || parts.next().is_some()
        || !path.starts_with('/')
        || path.contains('?')
        || path.contains('#')
    {
        return Err(std::io::Error::other("invalid request target"));
    }
    let mut headers = Vec::new();
    loop {
        let line = read_bounded_line(stream, deadline, MAX_HEADER_LINE_BYTES, &mut consumed)?;
        if line == "\r\n" || line == "\n" {
            break;
        }
        if headers.len() == MAX_HEADER_COUNT {
            return Err(std::io::Error::other("too many headers"));
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| std::io::Error::other("invalid header"))?;
        let value = value.trim();
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte))
            || value
                .bytes()
                .any(|byte| byte.is_ascii_control() && byte != b'\t')
        {
            return Err(std::io::Error::other("invalid header"));
        }
        headers.push((name.to_owned(), value.to_owned()));
    }
    if header(&headers, "transfer-encoding").is_some() {
        return Err(std::io::Error::other("transfer encoding is not supported"));
    }
    let mut lengths = headers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map(|(_, value)| {
            value
                .parse::<usize>()
                .map_err(|_| std::io::Error::other("invalid content length"))
        });
    let length = lengths.next().transpose()?.unwrap_or(0);
    if lengths.next().is_some() {
        return Err(std::io::Error::other("duplicate content length"));
    }
    if length > MAX_REQUEST_BODY_BYTES {
        return Err(std::io::Error::other("request body too large"));
    }
    let mut body = vec![0; length];
    read_exact_before_deadline(stream, deadline, &mut body)?;
    Ok(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn read_bounded_line(
    stream: &mut TcpStream,
    deadline: Instant,
    maximum: usize,
    consumed: &mut usize,
) -> std::io::Result<String> {
    let mut bytes = Vec::with_capacity(maximum.min(1024));
    loop {
        // Check before allocating or reading another byte. This keeps a
        // no-newline line bounded instead of relying on `read_until`'s
        // post-read size check.
        if bytes.len() >= maximum {
            return Err(std::io::Error::other("request line is too large"));
        }
        let byte = read_byte_before_deadline(stream, deadline)?;
        bytes.push(byte);
        *consumed = consumed
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("request is too large"))?;
        if *consumed > MAX_HEADER_BYTES + MAX_REQUEST_LINE_BYTES {
            return Err(std::io::Error::other("request headers are too large"));
        }
        if byte == b'\n' {
            return String::from_utf8(bytes)
                .map_err(|_| std::io::Error::other("request is not UTF-8"));
        }
    }
}

fn read_byte_before_deadline(stream: &mut TcpStream, deadline: Instant) -> std::io::Result<u8> {
    let mut byte = [0_u8; 1];
    read_exact_before_deadline(stream, deadline, &mut byte)?;
    Ok(byte[0])
}

fn read_exact_before_deadline(
    stream: &mut TcpStream,
    deadline: Instant,
    bytes: &mut [u8],
) -> std::io::Result<()> {
    let mut offset = 0;
    while offset < bytes.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "request deadline exceeded",
            ));
        }
        stream.set_read_timeout(Some(remaining))?;
        match stream.read(&mut bytes[offset..]) {
            Ok(0) => return Err(std::io::Error::other("unexpected end of request")),
            Ok(read) => offset += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn write_response(stream: &mut TcpStream, response: &HttpResponse) -> std::io::Result<()> {
    let reason = match response.status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        422 => "Unprocessable Content",
        413 => "Payload Too Large",
        503 => "Service Unavailable",
        _ => "Error",
    };
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'; connect-src 'self'; script-src 'self'; style-src 'self'\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        response.content_type,
        response.body.len()
    )?;
    stream.write_all(&response.body)
}

/// Opens a daemon from a workspace path and runs it until the process ends.
///
/// # Errors
///
/// Returns setup or listener errors. The launch URL is returned before serving.
#[allow(clippy::needless_pass_by_value)] // CLI transfers ownership of launch configuration to this terminal operation.
pub fn serve(config: DaemonConfig) -> Result<(), DaemonError> {
    let (daemon, launch) = Daemon::open(&config)?;
    println!("Presentation Studio: {}", launch.studio_url);
    daemon.serve_forever()
}

/// Validates a CLI workspace argument before it reaches filesystem discovery.
#[must_use]
pub fn workspace_argument(value: &str) -> Option<PathBuf> {
    (!value.is_empty() && Path::new(value).is_dir()).then(|| PathBuf::from(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jacques_core::{
        DesignDocumentSnapshot, DesignReplaceRequest, content_digest,
        plan_presentation_registry_value_change, plan_review_bound_change, validate_manifest_yaml,
    };
    use jacques_runtime::{
        ReviewedDesignChangeRequest, ReviewedPresentationRegistryChangeRequest,
        persist_review_bound_change_plan,
        persist_review_bound_presentation_registry_value_change_plan,
    };
    use jacques_types::ChangePlanMaterial;
    use std::fs;
    use std::net::Shutdown;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn daemon() -> (Daemon, DaemonLaunch) {
        Daemon::open(&DaemonConfig {
            workspace: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal"),
            port: 0,
            reviewed_design: None,
            reviewed_presentation_registry: None,
        })
        .expect("minimal fixture should create a daemon")
    }

    #[test]
    fn daemon_refuses_multiple_reviewed_repository_capabilities_per_launch() {
        let result = Daemon::open(&DaemonConfig {
            workspace: PathBuf::from("not-opened-because-capabilities-conflict"),
            port: 0,
            reviewed_design: Some(ReviewedDesignChangeRequest {
                plan_file: "private-design-plan.json".to_owned(),
                review_evidence: "design-review.yaml".to_owned(),
            }),
            reviewed_presentation_registry: Some(ReviewedPresentationRegistryChangeRequest {
                plan_file: "private-registry-plan.json".to_owned(),
                review_evidence: "registry-review.yaml".to_owned(),
            }),
        });
        assert!(matches!(
            result,
            Err(DaemonError::ReviewedPresentationRegistry(message))
                if message == "serve may bind only one reviewed repository capability per launch"
        ));
    }

    fn temporary_directory(label: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "jacques-daemon-{label}-{}-{unique}",
            std::process::id()
        ))
    }

    fn raw_digest(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn write_review_evidence_for_plan(root: &Path, plan_path: &str, verdict: &str) {
        let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let review = root.join("review/strategy-results");
        fs::create_dir_all(&review).expect("review material directory should create");
        for name in [
            "code.diff",
            "presentation.diff",
            "component-contract.diff",
            "before-wide.png",
            "after-wide.png",
            "wide.diff.png",
            "accessibility.md",
            "overflow.md",
            "content-quality.md",
            "responsive.md",
            "consumer-impact.md",
            "novice-audit.md",
        ] {
            fs::copy(
                fixture_root.join("review/strategy-results").join(name),
                review.join(name),
            )
            .expect("review material should copy");
        }
        let bundle = include_str!("../../../fixtures/minimal/review-bundle-strategy-results.yaml")
            .replace(
                "fixtures/minimal/ui-change-packet-strategy-results.yaml",
                "ui-change-packet.yaml",
            )
            .replace("docs/BUILD-PLAN.md", plan_path)
            .replace("status: pending", &format!("status: {verdict}"));
        fs::write(root.join("review-bundle.yaml"), &bundle).expect("review bundle should write");
        let bundle_digest = raw_digest(bundle.as_bytes());
        let packet_digest =
            raw_digest(&fs::read(root.join("ui-change-packet.yaml")).expect("packet should read"));
        let plan_digest = raw_digest(&fs::read(root.join(plan_path)).expect("plan should read"));
        let evidence =
            include_str!("../../../fixtures/minimal/review-evidence-strategy-results.yaml")
                .replace(
                    "fixtures/minimal/review-bundle-strategy-results.yaml",
                    "review-bundle.yaml",
                )
                .replace(
                    "432dc504da98ab2444fe40838069909d83b043c437605b22f0081a1787816830",
                    &bundle_digest,
                )
                .replace(
                    "fixtures/minimal/ui-change-packet-strategy-results.yaml",
                    "ui-change-packet.yaml",
                )
                .replace(
                    "475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c",
                    &packet_digest,
                );
        let implementation_material = evidence
            .lines()
            .map(|line| {
                if line.contains("id: implementation-plan") {
                    format!(
                        "  - {{ id: implementation-plan, path: {plan_path}, sha256: {plan_digest} }}"
                    )
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(root.join("review-evidence.yaml"), implementation_material)
            .expect("review evidence should write");
    }

    fn reviewed_daemon(label: &str) -> (Daemon, DaemonLaunch, PathBuf, String) {
        let root = temporary_directory(label);
        fs::create_dir_all(&root).expect("workspace root should create");
        let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal");
        for relative in ["jacques.yaml", "DESIGN.md", "presentation-registry.yaml"] {
            fs::copy(fixture_root.join(relative), root.join(relative))
                .expect("workspace fixture should copy");
        }
        fs::copy(
            fixture_root.join("ui-change-packet-strategy-results.yaml"),
            root.join("ui-change-packet.yaml"),
        )
        .expect("change packet should copy");
        let sentinel = format!("reviewed-daemon-{label}-replacement-content");
        let desired = format!(
            "{}\n\n<!-- {sentinel} -->\n",
            include_str!("../../../fixtures/minimal/DESIGN.md")
        );
        fs::write(root.join("proposed.md"), &desired).expect("proposed document should write");
        let manifest_source =
            fs::read_to_string(root.join("jacques.yaml")).expect("manifest should read");
        let manifest = validate_manifest_yaml(&manifest_source)
            .manifest
            .expect("fixture manifest should validate");
        let packet_source =
            fs::read_to_string(root.join("ui-change-packet.yaml")).expect("packet should read");
        let registry =
            fs::read(root.join("presentation-registry.yaml")).expect("registry should read");
        let plan = plan_review_bound_change(
            ChangePlanMaterial {
                path: "ui-change-packet.yaml".to_owned(),
                sha256: content_digest(packet_source.as_bytes()),
            },
            ChangePlanMaterial {
                path: "jacques.yaml".to_owned(),
                sha256: content_digest(manifest_source.as_bytes()),
            },
            Some(ChangePlanMaterial {
                path: "presentation-registry.yaml".to_owned(),
                sha256: content_digest(&registry),
            }),
            &DesignDocumentSnapshot {
                path: "DESIGN.md".to_owned(),
                contents: include_str!("../../../fixtures/minimal/DESIGN.md").to_owned(),
            },
            &DesignReplaceRequest {
                path: "DESIGN.md".to_owned(),
                contents: desired,
            },
            &manifest,
        )
        .expect("reviewed plan should build");
        let artifact = persist_review_bound_change_plan(
            ReadOnlyWorkspace::open(&root).expect("workspace should open"),
            &plan,
        )
        .expect("reviewed plan should persist");
        let plan_path = artifact.path.expect("private plan path should be present");
        write_review_evidence_for_plan(&root, &plan_path, "accepted");
        let (daemon, launch) = Daemon::open(&DaemonConfig {
            workspace: root.clone(),
            port: 0,
            reviewed_design: Some(ReviewedDesignChangeRequest {
                plan_file: plan_path,
                review_evidence: "review-evidence.yaml".to_owned(),
            }),
            reviewed_presentation_registry: None,
        })
        .expect("reviewed daemon should open");
        (daemon, launch, root, sentinel)
    }

    fn reviewed_presentation_registry_daemon(
        label: &str,
    ) -> (Daemon, DaemonLaunch, PathBuf, String) {
        let root = temporary_directory(label);
        fs::create_dir_all(&root).expect("workspace root should create");
        let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal");
        for relative in ["jacques.yaml", "DESIGN.md", "presentation-registry.yaml"] {
            fs::copy(fixture_root.join(relative), root.join(relative))
                .expect("workspace fixture should copy");
        }
        fs::copy(
            fixture_root.join("ui-change-packet-strategy-results.yaml"),
            root.join("ui-change-packet.yaml"),
        )
        .expect("change packet should copy");
        let sentinel = format!("reviewed-registry-daemon-{label}-private-source");
        let registry_path = root.join("presentation-registry.yaml");
        let registry_source = fs::read_to_string(&registry_path).expect("registry should read");
        fs::write(&registry_path, format!("{registry_source}\n# {sentinel}\n"))
            .expect("registry sentinel should write");
        let manifest_source =
            fs::read_to_string(root.join("jacques.yaml")).expect("manifest should read");
        let manifest = validate_manifest_yaml(&manifest_source)
            .manifest
            .expect("fixture manifest should validate");
        let packet_source =
            fs::read_to_string(root.join("ui-change-packet.yaml")).expect("packet should read");
        let registry_source = fs::read_to_string(&registry_path).expect("registry should read");
        let plan = plan_presentation_registry_value_change(
            ChangePlanMaterial {
                path: "ui-change-packet.yaml".to_owned(),
                sha256: content_digest(packet_source.as_bytes()),
            },
            ChangePlanMaterial {
                path: "jacques.yaml".to_owned(),
                sha256: content_digest(manifest_source.as_bytes()),
            },
            ChangePlanMaterial {
                path: "presentation-registry.yaml".to_owned(),
                sha256: content_digest(registry_source.as_bytes()),
            },
            &registry_source,
            &jacques_core::PresentationRegistryValueChangeRequest {
                variable_id: "color.canvas".to_owned(),
                mode: "light".to_owned(),
                value: "#fefefe".to_owned(),
            },
            &manifest,
        )
        .expect("reviewed registry plan should build");
        let artifact = persist_review_bound_presentation_registry_value_change_plan(
            ReadOnlyWorkspace::open(&root).expect("workspace should open"),
            &plan,
        )
        .expect("reviewed registry plan should persist");
        let plan_path = artifact.path.expect("private plan path should be present");
        write_review_evidence_for_plan(&root, &plan_path, "accepted");
        let (daemon, launch) = Daemon::open(&DaemonConfig {
            workspace: root.clone(),
            port: 0,
            reviewed_design: None,
            reviewed_presentation_registry: Some(ReviewedPresentationRegistryChangeRequest {
                plan_file: plan_path,
                review_evidence: "review-evidence.yaml".to_owned(),
            }),
        })
        .expect("reviewed registry daemon should open");
        (daemon, launch, root, sentinel)
    }

    fn authenticated(launch: &DaemonLaunch, method: &str, path: &str, body: &[u8]) -> HttpRequest {
        let origin = format!("http://{}", launch.address);
        let nonce = launch
            .studio_url
            .split("#jacques-nonce=")
            .nth(1)
            .expect("launch URL nonce");
        HttpRequest {
            method: method.to_owned(),
            path: path.to_owned(),
            body: body.to_vec(),
            headers: vec![
                ("Origin".to_owned(), origin),
                ("X-JACQUES-Nonce".to_owned(), nonce.to_owned()),
            ],
        }
    }

    #[test]
    fn binds_loopback_uses_a_256_bit_fragment_nonce_and_never_exposes_it_in_scope() {
        let (daemon, launch) = daemon();
        assert_eq!(
            launch.address.ip(),
            std::net::IpAddr::V4(Ipv4Addr::LOCALHOST)
        );
        let nonce = launch
            .studio_url
            .split("#jacques-nonce=")
            .nth(1)
            .expect("nonce fragment");
        assert_eq!(nonce.len(), NONCE_BYTES * 2);
        assert!(!format!("{:?}", daemon.scope()).contains(nonce));
        assert!(
            !launch
                .studio_url
                .split('#')
                .next()
                .expect("URL base")
                .contains(nonce)
        );
    }

    #[test]
    fn serves_only_fixed_assets_and_refuses_path_traversal() {
        let (daemon, _) = daemon();
        assert_eq!(
            daemon
                .handle(HttpRequest {
                    method: "GET".to_owned(),
                    path: "/".to_owned(),
                    headers: vec![],
                    body: vec![]
                })
                .status,
            200
        );
        assert_eq!(
            daemon
                .handle(HttpRequest {
                    method: "GET".to_owned(),
                    path: "/assets/jacques-studio.css".to_owned(),
                    headers: vec![],
                    body: vec![]
                })
                .status,
            200
        );
        assert_eq!(
            daemon
                .handle(HttpRequest {
                    method: "GET".to_owned(),
                    path: "/assets/jacques-studio.js".to_owned(),
                    headers: vec![],
                    body: vec![]
                })
                .status,
            200
        );
        assert_eq!(
            daemon
                .handle(HttpRequest {
                    method: "GET".to_owned(),
                    path: "/../../jacques.yaml".to_owned(),
                    headers: vec![],
                    body: vec![]
                })
                .status,
            404
        );
    }

    #[test]
    fn requires_nonce_and_rejects_wrong_origins_for_preview_requests() {
        let (daemon, launch) = daemon();
        let mut request = authenticated(&launch, "GET", "/api/preview", b"");
        request
            .headers
            .retain(|(name, _)| name != "X-JACQUES-Nonce");
        assert_eq!(daemon.handle(request).status, 401);
        let mut request = authenticated(&launch, "GET", "/api/preview", b"");
        request.headers[0].1 = "http://localhost:1".to_owned();
        assert_eq!(daemon.handle(request).status, 403);
        let mut request = authenticated(&launch, "GET", "/api/preview", b"");
        request.headers.retain(|(name, _)| name != "Origin");
        assert_eq!(daemon.handle(request).status, 200);

        let mut request = authenticated(&launch, "GET", "/api/studio/bootstrap", b"");
        request
            .headers
            .retain(|(name, _)| name != "X-JACQUES-Nonce");
        assert_eq!(daemon.handle(request).status, 401);
        let mut request = authenticated(&launch, "GET", "/api/studio/bootstrap", b"");
        request.headers[0].1 = "http://localhost:1".to_owned();
        assert_eq!(daemon.handle(request).status, 403);
    }

    #[test]
    fn studio_bootstrap_is_versioned_authenticated_and_projection_free() {
        let (daemon, launch) = daemon();
        let response = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        assert_eq!(response.status, 200);
        assert_eq!(response.content_type, "application/json; charset=utf-8");
        let body: serde_json::Value = serde_json::from_slice(&response.body).expect("bootstrap");
        assert_eq!(
            body.get("schemaVersion")
                .and_then(serde_json::Value::as_str),
            Some(STUDIO_BOOTSTRAP_SCHEMA_VERSION)
        );
        assert_eq!(
            body.get("registry")
                .and_then(|registry| registry.get("id"))
                .and_then(serde_json::Value::as_str),
            Some("minimal-presentation")
        );
        assert_eq!(
            body.get("preview")
                .and_then(|preview| preview.get("activeMode"))
                .and_then(serde_json::Value::as_str),
            Some("light")
        );
        assert_eq!(
            body.get("preview")
                .and_then(|preview| preview.get("hasChanges")),
            Some(&serde_json::json!(false))
        );
        assert!(
            body.get("preview")
                .and_then(|preview| preview.get("access"))
                .is_none()
        );
        assert_eq!(body.get("profiles"), Some(&serde_json::json!([])));
        let variables = body
            .get("variables")
            .and_then(serde_json::Value::as_array)
            .expect("finite variables");
        assert_eq!(variables.len(), 2);
        let first = &variables[0];
        assert_eq!(first.get("id"), Some(&serde_json::json!("color.canvas")));
        assert_eq!(first.get("type"), Some(&serde_json::json!("color")));
        for forbidden in ["values", "projections", "extensions", "source", "path"] {
            assert!(
                first.get(forbidden).is_none(),
                "bootstrap leaked {forbidden}"
            );
            assert!(
                !response
                    .body
                    .windows(forbidden.len())
                    .any(|window| window == forbidden.as_bytes())
            );
        }
        assert!(!String::from_utf8_lossy(&response.body).contains("x-example-vendor"));

        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br#"{"kind":"set-mode","mode_id":"dark"}"#,
                ))
                .status,
            200
        );
        let changed = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        let changed: serde_json::Value = serde_json::from_slice(&changed.body).expect("changed");
        assert_eq!(
            changed
                .get("preview")
                .and_then(|preview| preview.get("hasChanges")),
            Some(&serde_json::json!(true))
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "POST", "/api/preview/undo", b""))
                .status,
            200
        );
        let restored = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        let restored: serde_json::Value = serde_json::from_slice(&restored.body).expect("restored");
        assert_eq!(
            restored
                .get("preview")
                .and_then(|preview| preview.get("hasChanges")),
            Some(&serde_json::json!(false))
        );
    }

    #[test]
    fn reviewed_design_route_is_absent_without_an_explicit_launch_capability() {
        let (daemon, launch) = daemon();
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "GET", "/api/reviewed-design", b""))
                .status,
            404
        );
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-design/apply",
                    br"{}",
                ))
                .status,
            404
        );
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "GET",
                    "/api/reviewed-presentation-registry/preview-match",
                    b"",
                ))
                .status,
            404
        );
        let bootstrap = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        let bootstrap: serde_json::Value =
            serde_json::from_slice(&bootstrap.body).expect("bootstrap should be JSON");
        assert!(bootstrap.get("reviewedDesign").is_none());
        assert!(bootstrap.get("reviewedPresentationRegistry").is_none());
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "GET",
                    "/api/reviewed-presentation-registry",
                    b"",
                ))
                .status,
            404
        );
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-presentation-registry/apply",
                    br"{}",
                ))
                .status,
            404
        );
    }

    #[test]
    #[allow(clippy::too_many_lines)] // Covers content redaction, confirmation binding, and session invalidation together.
    fn reviewed_presentation_registry_requires_exact_confirmation_redacts_source_and_invalidates_preview()
     {
        let (daemon, launch, root, sentinel) = reviewed_presentation_registry_daemon("apply");
        let bootstrap = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        assert_eq!(bootstrap.status, 200);
        let bootstrap: serde_json::Value =
            serde_json::from_slice(&bootstrap.body).expect("bootstrap should be JSON");
        let summary = bootstrap
            .get("reviewedPresentationRegistry")
            .cloned()
            .expect("reviewed registry summary should be present");
        assert!(bootstrap.get("reviewedDesign").is_none());
        assert_eq!(summary["targetPath"], "presentation-registry.yaml");
        assert_eq!(summary["variableId"], "color.canvas");
        assert_eq!(summary["mode"], "light");
        assert_eq!(summary["beforeValue"], "#ffffff");
        assert_eq!(summary["afterValue"], "#fefefe");
        let bootstrap_text = serde_json::to_string(&bootstrap).expect("bootstrap should serialize");
        for forbidden in [
            ".jacques/plans/",
            "review-evidence.yaml",
            sentinel.as_str(),
            "contents",
        ] {
            assert!(
                !bootstrap_text.contains(forbidden),
                "bootstrap leaked {forbidden}"
            );
        }

        let confirmation = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "variableId": summary["variableId"],
                "mode": summary["mode"],
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        }))
        .expect("confirmation should serialize");
        let mut missing_origin = authenticated(
            &launch,
            "POST",
            "/api/reviewed-presentation-registry/apply",
            &confirmation,
        );
        missing_origin.headers.retain(|(name, _)| name != "Origin");
        assert_eq!(daemon.handle(missing_origin).status, 403);

        let incorrect = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": REVIEWED_PRESENTATION_REGISTRY_CHANGE_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "variableId": summary["variableId"],
                "mode": "dark",
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        }))
        .expect("incorrect confirmation should serialize");
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-presentation-registry/apply",
                    &incorrect,
                ))
                .status,
            422
        );

        let unauthenticated_match = daemon.handle(HttpRequest {
            method: "GET".to_owned(),
            path: "/api/reviewed-presentation-registry/preview-match".to_owned(),
            headers: vec![],
            body: vec![],
        });
        assert_eq!(unauthenticated_match.status, 401);
        let mut match_without_origin = authenticated(
            &launch,
            "GET",
            "/api/reviewed-presentation-registry/preview-match",
            b"",
        );
        match_without_origin
            .headers
            .retain(|(name, _)| name != "Origin");
        assert_eq!(daemon.handle(match_without_origin).status, 200);

        let initial_match = daemon.handle(authenticated(
            &launch,
            "GET",
            "/api/reviewed-presentation-registry/preview-match",
            b"",
        ));
        assert_eq!(initial_match.status, 200);
        let initial_match: serde_json::Value =
            serde_json::from_slice(&initial_match.body).expect("initial match should be JSON");
        assert_eq!(initial_match["eligible"], false);
        assert!(initial_match.get("reason").is_some());
        assert!(
            !initial_match.to_string().contains(&sentinel),
            "match must not expose source contents"
        );

        let refused_without_matching_preview = daemon.handle(authenticated(
            &launch,
            "POST",
            "/api/reviewed-presentation-registry/apply",
            &confirmation,
        ));
        assert_eq!(refused_without_matching_preview.status, 409);
        assert!(
            fs::read_to_string(root.join("presentation-registry.yaml"))
                .expect("registry should read")
                .contains("#ffffff"),
            "a mismatched preview must not write the reviewed source"
        );

        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br##"{"kind":"set-variable","variable_id":"color.canvas","value":"#fefefe"}"##,
                ))
                .status,
            200
        );
        let exact_match = daemon.handle(authenticated(
            &launch,
            "GET",
            "/api/reviewed-presentation-registry/preview-match",
            b"",
        ));
        assert_eq!(exact_match.status, 200);
        let exact_match: serde_json::Value =
            serde_json::from_slice(&exact_match.body).expect("exact match should be JSON");
        assert_eq!(exact_match["eligible"], true);
        assert!(exact_match.get("reason").is_none());

        let applied = daemon.handle(authenticated(
            &launch,
            "POST",
            "/api/reviewed-presentation-registry/apply",
            &confirmation,
        ));
        assert_eq!(applied.status, 200);
        let applied: serde_json::Value =
            serde_json::from_slice(&applied.body).expect("apply response should be JSON");
        assert_eq!(applied["outcome"], "changed");
        assert_eq!(applied["restartRequired"], true);
        let applied_text =
            serde_json::to_string(&applied).expect("apply response should serialize");
        assert!(!applied_text.contains(&sentinel));
        assert!(!applied_text.contains("contents"));
        let registry = fs::read_to_string(root.join("presentation-registry.yaml"))
            .expect("registry should read");
        assert!(registry.contains("#fefefe"));
        assert!(registry.contains(&sentinel));
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "GET", "/api/preview", b""))
                .status,
            409,
            "a source write must invalidate the old preview session"
        );
        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    fn shared_reviewed_registry_capability_closes_studio_preview_without_http_state() {
        let (daemon, launch, root, _) = reviewed_presentation_registry_daemon("shared-apply");
        let capability = daemon
            .reviewed_presentation_registry_capability()
            .expect("reviewed registry capability should be shared");
        let summary = capability.summary();
        let confirmation = ReviewedPresentationRegistryChangeConfirmation {
            plan_id: summary.plan_id.clone(),
            target_path: summary.target_path.clone(),
            variable_id: summary.variable_id.clone(),
            mode: summary.mode.clone(),
            before_digest: summary.before_digest.clone(),
            after_digest: summary.after_digest.clone(),
        };
        let preview = daemon.preview_session();
        preview
            .apply(PreviewChange::SetVariable {
                variable_id: summary.variable_id.clone(),
                value: summary.after_value.clone(),
            })
            .expect("matching shared preview should apply");
        let response = capability
            .apply_if_matching_preview(&preview, &confirmation)
            .expect("shared capability should apply exact reviewed change");
        assert!(response.restart_required);
        assert!(
            !daemon.preview_invalidated.load(Ordering::Acquire),
            "the external in-process apply does not mutate HTTP-only state"
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "GET", "/api/preview", b""))
                .status,
            409,
            "closed shared session must still put Studio into restart-required state"
        );
        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    fn reviewed_registry_preview_match_requires_exact_current_one_override() {
        let (daemon, launch, root, _) = reviewed_presentation_registry_daemon("preview-match");
        let match_status = |daemon: &Daemon| {
            let response = daemon.handle(authenticated(
                &launch,
                "GET",
                "/api/reviewed-presentation-registry/preview-match",
                b"",
            ));
            assert_eq!(response.status, 200);
            serde_json::from_slice::<serde_json::Value>(&response.body)
                .expect("preview match should be JSON")["eligible"]
                .as_bool()
                .expect("preview match must contain eligibility")
        };

        assert!(!match_status(&daemon));
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br##"{"kind":"set-variable","variable_id":"color.canvas","value":"#fefefe"}"##,
                ))
                .status,
            200
        );
        assert!(match_status(&daemon));

        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br#"{"kind":"set-mode","mode_id":"dark"}"#,
                ))
                .status,
            200
        );
        assert!(
            !match_status(&daemon),
            "another override must invalidate the match"
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "POST", "/api/preview/undo", b""))
                .status,
            200
        );
        assert!(
            match_status(&daemon),
            "redo/undo history is not authoritative; the restored current state is"
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "POST", "/api/preview/reset", b""))
                .status,
            200
        );
        assert!(
            !match_status(&daemon),
            "reset removes the required direct override"
        );
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br##"{"kind":"set-variable","variable_id":"color.canvas","value":"#fefefe"}"##,
                ))
                .status,
            200
        );
        assert!(
            match_status(&daemon),
            "a deliberate exact preview can restore eligibility"
        );

        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    fn reviewed_design_apply_requires_an_exact_origin() {
        let (daemon, launch, root, sentinel) = reviewed_daemon("origin");
        let bootstrap = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        let bootstrap: serde_json::Value =
            serde_json::from_slice(&bootstrap.body).expect("bootstrap should be JSON");
        let summary = bootstrap
            .get("reviewedDesign")
            .cloned()
            .expect("reviewed design summary should be present");
        let confirmation = serde_json::to_vec(&serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        }))
        .expect("confirmation should serialize");

        let mut missing_origin =
            authenticated(&launch, "POST", "/api/reviewed-design/apply", &confirmation);
        missing_origin.headers.retain(|(name, _)| name != "Origin");
        assert_eq!(daemon.handle(missing_origin).status, 403);

        let mut wrong_origin =
            authenticated(&launch, "POST", "/api/reviewed-design/apply", &confirmation);
        wrong_origin.headers[0].1 = "http://localhost:1".to_owned();
        assert_eq!(daemon.handle(wrong_origin).status, 403);
        assert!(
            !fs::read_to_string(root.join("DESIGN.md"))
                .expect("design should read")
                .contains(&sentinel),
            "an origin refusal must not write"
        );
        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    #[allow(clippy::too_many_lines)] // One end-to-end capability proof keeps redaction and lifecycle assertions together.
    fn reviewed_design_requires_exact_confirmation_redacts_content_and_invalidates_preview_after_write()
     {
        let (daemon, launch, root, sentinel) = reviewed_daemon("apply");
        let bootstrap = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        assert_eq!(bootstrap.status, 200);
        let bootstrap: serde_json::Value =
            serde_json::from_slice(&bootstrap.body).expect("bootstrap should be JSON");
        let summary = bootstrap
            .get("reviewedDesign")
            .cloned()
            .expect("reviewed design summary should be present");
        let bootstrap_text = serde_json::to_string(&bootstrap).expect("bootstrap should serialize");
        for forbidden in [
            ".jacques/plans/",
            "review-evidence.yaml",
            "proposed.md",
            sentinel.as_str(),
            "contents",
        ] {
            assert!(
                !bootstrap_text.contains(forbidden),
                "bootstrap leaked {forbidden}"
            );
        }

        let incorrect = serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": "other.md",
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        });
        let incorrect = serde_json::to_vec(&incorrect).expect("confirmation should serialize");
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-design/apply",
                    &incorrect,
                ))
                .status,
            422
        );
        assert!(
            !fs::read_to_string(root.join("DESIGN.md"))
                .expect("design should read")
                .contains(&sentinel)
        );

        let stale_before = serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "beforeDigest": "sha256:other-before",
                "afterDigest": summary["afterDigest"],
            },
        });
        let stale_before =
            serde_json::to_vec(&stale_before).expect("confirmation should serialize");
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-design/apply",
                    &stale_before,
                ))
                .status,
            422,
            "the browser must echo the exact displayed before digest"
        );

        let unexpected = serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
                "path": "DESIGN.md",
            },
        });
        let unexpected = serde_json::to_vec(&unexpected).expect("confirmation should serialize");
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/reviewed-design/apply",
                    &unexpected,
                ))
                .status,
            422,
            "the browser cannot add a caller-selected path"
        );

        let confirmation = serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        });
        let confirmation =
            serde_json::to_vec(&confirmation).expect("confirmation should serialize");
        let applied = daemon.handle(authenticated(
            &launch,
            "POST",
            "/api/reviewed-design/apply",
            &confirmation,
        ));
        assert_eq!(applied.status, 200);
        let applied_text = String::from_utf8_lossy(&applied.body);
        for forbidden in [
            ".jacques/plans/",
            "review-evidence.yaml",
            "proposed.md",
            sentinel.as_str(),
            "contents",
        ] {
            assert!(
                !applied_text.contains(forbidden),
                "apply leaked {forbidden}"
            );
        }
        let applied: serde_json::Value = serde_json::from_slice(&applied.body).expect("apply JSON");
        assert_eq!(applied["outcome"], "changed");
        assert_eq!(applied["restartRequired"], true);
        assert!(
            fs::read_to_string(root.join("DESIGN.md"))
                .expect("design should read")
                .contains(&sentinel)
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""))
                .status,
            409
        );
        assert_eq!(
            daemon
                .handle(authenticated(&launch, "POST", "/api/preview/reset", b""))
                .status,
            409
        );

        let repeated = daemon.handle(authenticated(
            &launch,
            "POST",
            "/api/reviewed-design/apply",
            &confirmation,
        ));
        assert_eq!(repeated.status, 200);
        let repeated: serde_json::Value =
            serde_json::from_slice(&repeated.body).expect("repeat JSON");
        assert_eq!(repeated["outcome"], "unchanged");
        assert_eq!(repeated["restartRequired"], false);
        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    fn reviewed_design_refuses_drift_without_writing() {
        let (daemon, launch, root, sentinel) = reviewed_daemon("drift");
        let bootstrap = daemon.handle(authenticated(&launch, "GET", "/api/studio/bootstrap", b""));
        let bootstrap: serde_json::Value =
            serde_json::from_slice(&bootstrap.body).expect("bootstrap should be JSON");
        let summary = bootstrap
            .get("reviewedDesign")
            .cloned()
            .expect("reviewed design summary should be present");
        fs::write(root.join("DESIGN.md"), "# Independent drift\n").expect("target should drift");
        let confirmation = serde_json::json!({
            "schemaVersion": REVIEWED_DESIGN_APPLY_SCHEMA_VERSION,
            "confirmation": {
                "planId": summary["planId"],
                "targetPath": summary["targetPath"],
                "beforeDigest": summary["beforeDigest"],
                "afterDigest": summary["afterDigest"],
            },
        });
        let confirmation =
            serde_json::to_vec(&confirmation).expect("confirmation should serialize");
        let refused = daemon.handle(authenticated(
            &launch,
            "POST",
            "/api/reviewed-design/apply",
            &confirmation,
        ));
        assert_eq!(refused.status, 409);
        let refused: serde_json::Value =
            serde_json::from_slice(&refused.body).expect("refusal should be JSON");
        assert_eq!(refused["outcome"], "refused");
        assert_eq!(refused["reason"], "revision drift");
        assert!(
            !fs::read_to_string(root.join("DESIGN.md"))
                .expect("target should read")
                .contains(&sentinel)
        );
        drop(daemon);
        fs::remove_dir_all(root).expect("reviewed workspace should remove");
    }

    #[test]
    fn applies_only_bounded_json_preview_intents_and_keeps_daemons_isolated() {
        let (first, first_launch) = daemon();
        let (second, second_launch) = daemon();
        let apply = br##"{"kind":"set-variable","variable_id":"color.canvas","value":"#000000"}"##;
        let applied = first.handle(authenticated(
            &first_launch,
            "POST",
            "/api/preview/apply",
            apply,
        ));
        assert_eq!(applied.status, 200);
        let applied_body = String::from_utf8_lossy(&applied.body);
        for forbidden in [
            "access",
            "workspaceId",
            "worktreeId",
            "sessionId",
            "expectedRevision",
        ] {
            assert!(
                !applied_body.contains(forbidden),
                "preview apply leaked {forbidden}"
            );
        }
        let first_preview = first.handle(authenticated(&first_launch, "GET", "/api/preview", b""));
        let second_preview =
            second.handle(authenticated(&second_launch, "GET", "/api/preview", b""));
        assert!(String::from_utf8_lossy(&first_preview.body).contains("#000000"));
        assert!(!String::from_utf8_lossy(&second_preview.body).contains("#000000"));
        let invalid = first.handle(authenticated(
            &first_launch,
            "POST",
            "/api/preview/apply",
            b"{}",
        ));
        assert_eq!(invalid.status, 422);
        assert_eq!(invalid.content_type, "application/json; charset=utf-8");
        assert!(String::from_utf8_lossy(&invalid.body).contains("JACQUES-DAEMON-004"));
        let unknown_field = first.handle(authenticated(
            &first_launch,
            "POST",
            "/api/preview/apply",
            br#"{"kind":"set-mode","mode_id":"dark","path":"/tmp"}"#,
        ));
        assert_eq!(unknown_field.status, 422);
        let after_refusal = first.handle(authenticated(&first_launch, "GET", "/api/preview", b""));
        assert!(String::from_utf8_lossy(&after_refusal.body).contains("#000000"));
        assert!(!String::from_utf8_lossy(&after_refusal.body).contains("\"dark\""));
    }

    #[test]
    fn revision_identity_changes_when_canonical_input_changes() {
        let workspace = load_workspace(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal"),
        )
        .expect("workspace");
        let original = trusted_scope(&workspace, "registry").expect("scope");
        let changed = trusted_scope(&workspace, "registry changed").expect("scope");
        assert_eq!(original.workspace_id, changed.workspace_id);
        assert_eq!(original.worktree_id, changed.worktree_id);
        assert_ne!(original.revision_id, changed.revision_id);
    }

    fn raw_request(launch: &DaemonLaunch, request: &str) -> TcpStream {
        let mut stream = TcpStream::connect(launch.address).expect("connect loopback daemon");
        stream
            .write_all(request.as_bytes())
            .expect("write raw request");
        stream
            .shutdown(Shutdown::Write)
            .expect("finish raw request");
        stream
    }

    fn serve_one(daemon: &Daemon) {
        let (mut stream, _) = daemon.listener.accept().expect("accept test client");
        daemon.serve_connection(&mut stream);
    }

    fn response(mut stream: TcpStream) -> String {
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("read daemon response");
        response
    }

    struct CancelOnDrop(DaemonCancellation);

    impl Drop for CancelOnDrop {
        fn drop(&mut self) {
            let _ = self.0.cancel();
        }
    }

    #[test]
    fn cancellation_is_idempotent_closes_the_shared_session_and_refuses_preview_mutation() {
        let (daemon, launch) = daemon();
        let preview = daemon.preview_session();
        let cancellation = daemon.cancellation();

        assert!(cancellation.cancel(), "the first cancellation must win");
        assert!(cancellation.is_cancelled());
        assert!(
            !cancellation.cancel(),
            "later cancellation requests must not close the session again"
        );
        assert!(
            !preview.is_available(),
            "cancellation must invalidate the one shared preview session"
        );
        assert_eq!(
            daemon
                .handle(authenticated(
                    &launch,
                    "POST",
                    "/api/preview/apply",
                    br##"{"kind":"set-variable","variable_id":"color.canvas","value":"#000000"}"##,
                ))
                .status,
            409,
            "no preview mutation may run after cancellation"
        );
    }

    #[test]
    fn serve_until_cancelled_exits_and_prevents_any_future_accept_loop() {
        let (daemon, launch) = daemon();
        let cancellation = daemon.cancellation();
        let served_response = std::thread::scope(|scope| {
            let worker_cancellation = cancellation.clone();
            let daemon_ref = &daemon;
            let worker =
                scope.spawn(move || daemon_ref.serve_until_cancelled(&worker_cancellation));
            let cancel_on_drop = CancelOnDrop(cancellation.clone());
            let mut stream = TcpStream::connect(launch.address).expect("connect loopback daemon");
            std::thread::sleep(Duration::from_millis(50));
            stream
                .write_all(b"GET / HTTP/1.1\r\nHost: local\r\n\r\n")
                .expect("write raw request");
            stream
                .shutdown(Shutdown::Write)
                .expect("finish raw request");
            let served_response = response(stream);
            drop(cancel_on_drop);
            worker
                .join()
                .expect("serving thread should not panic")
                .expect("cancelled loop should exit cleanly");
            served_response
        });
        assert!(served_response.starts_with("HTTP/1.1 200"));

        assert!(matches!(
            daemon.serve_forever(),
            Err(DaemonError::Cancellation(_))
        ));
    }

    #[test]
    fn cancellation_capability_cannot_stop_another_daemon() {
        let (first, _) = daemon();
        let (second, _) = daemon();
        let foreign = first.cancellation();

        assert!(matches!(
            second.serve_until_cancelled(&foreign),
            Err(DaemonError::Cancellation(_))
        ));
        assert!(second.preview_session().is_available());
    }

    #[test]
    fn raw_tcp_get_without_origin_is_nonce_authenticated() {
        let (daemon, launch) = daemon();
        let nonce = launch
            .studio_url
            .split("#jacques-nonce=")
            .nth(1)
            .expect("nonce");
        let stream = raw_request(
            &launch,
            &format!("GET /api/preview HTTP/1.1\r\nX-JACQUES-Nonce: {nonce}\r\n\r\n"),
        );
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn early_client_disconnect_does_not_stop_the_listener() {
        let (daemon, launch) = daemon();
        let mut dropped = TcpStream::connect(launch.address).expect("connect reset client");
        dropped
            .write_all(b"GET / HTTP/1.1\r\nHost: local\r\n\r\n")
            .expect("write reset client request");
        let reset_socket = socket2::Socket::from(dropped);
        reset_socket
            .set_linger(Some(Duration::ZERO))
            .expect("configure reset client");
        drop(reset_socket);
        serve_one(&daemon);

        let stream = raw_request(&launch, "GET / HTTP/1.1\r\nHost: local\r\n\r\n");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn malformed_and_oversized_raw_requests_are_refused_without_halting_listener() {
        let (daemon, launch) = daemon();
        for request in [
            "GET / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n".to_owned(),
            "GET / HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n".to_owned(),
            format!(
                "GET / HTTP/1.1\r\nX-Long: {}",
                "x".repeat(MAX_HEADER_LINE_BYTES - "X-Long: ".len())
            ),
        ] {
            let stream = raw_request(&launch, &request);
            serve_one(&daemon);
            assert!(response(stream).starts_with("HTTP/1.1 400"));
        }
        let stream = raw_request(&launch, "GET / HTTP/1.1\r\nHost: local\r\n\r\n");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn unterminated_overlong_request_line_is_bounded_and_releases_listener() {
        let (daemon, launch) = daemon();
        let mut stream = TcpStream::connect(launch.address).expect("connect oversized client");
        stream
            .write_all(&vec![b'G'; MAX_REQUEST_LINE_BYTES])
            .expect("write unterminated request line");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 400"));

        let stream = raw_request(&launch, "GET / HTTP/1.1\r\nHost: local\r\n\r\n");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn slow_incomplete_request_times_out_and_listener_remains_available() {
        let (daemon, launch) = daemon();
        let mut stream = TcpStream::connect(launch.address).expect("connect slow client");
        stream
            .write_all(b"GET / HTTP/1.1\r\nHost: local\r\n")
            .expect("start slow request");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 400"));

        let stream = raw_request(&launch, "GET / HTTP/1.1\r\nHost: local\r\n\r\n");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn byte_drip_cannot_extend_deadline_and_releases_listener() {
        let (daemon, launch) = daemon();
        let mut drip = TcpStream::connect(launch.address).expect("connect byte-drip client");
        std::thread::scope(|scope| {
            let server = scope.spawn(|| serve_one(&daemon));
            for index in 0..7 {
                if index != 0 {
                    std::thread::sleep(Duration::from_millis(300));
                }
                let _ = drip.write_all(b"G");
            }
            server.join().expect("serve byte-drip connection");
        });
        assert!(response(drip).starts_with("HTTP/1.1 400"));

        let stream = raw_request(&launch, "GET / HTTP/1.1\r\nHost: local\r\n\r\n");
        serve_one(&daemon);
        assert!(response(stream).starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn debug_output_redacts_nonces() {
        let (daemon, launch) = daemon();
        let nonce = launch
            .studio_url
            .split("#jacques-nonce=")
            .nth(1)
            .expect("nonce");
        assert!(!format!("{daemon:?}").contains(nonce));
        assert!(!format!("{launch:?}").contains(nonce));
    }
}
