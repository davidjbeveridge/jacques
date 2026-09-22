//! A deliberately bounded MCP surface for JACQUES inspection and local preview.
//!
//! It uses only shared JACQUES runtime loaders, core validators, and an optional
//! daemon-owned in-process preview session. It never accepts a filesystem path
//! from an MCP request. An explicit in-process host may additionally bind one
//! already-reviewed registry-value capability; its path and value remain fixed
//! outside MCP and the request may only echo a redacted confirmation. It has no
//! general persistence, command, network, or code-execution operation.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::{io, io::BufRead, io::Write};

use jacques_core::{
    PresentationInspection, ValidationProfile, validate_design_markdown,
    validate_presentation_registry_yaml,
};
use jacques_runtime::{
    PreviewChange, PreviewSession, PreviewStoreError, ReadOnlyWorkspace,
    ReviewedPresentationRegistryChange, ReviewedPresentationRegistryPreviewApplyError, Workspace,
    load_workspace, read_design_documents, read_presentation_registry,
    resolve_workspace_semantic_presentation, validate_loaded_workspace, validation_envelope_json,
};
use serde_json::{Map, Value, json};

const JSONRPC: &str = "2.0";
const RESOURCE_WORKSPACE: &str = "ui://workspace";
const RESOURCE_SYSTEM_GRAPH: &str = "ui://system-graph";
const RESOURCE_DESIGN_CONTRACT: &str = "ui://design-contract";
const RESOURCE_PRESENTATION: &str = "ui://presentation";
const RESOURCE_PRESENTATION_PREVIEW: &str = "ui://presentation-preview";
const RESOURCE_REVIEWED_PRESENTATION_REGISTRY: &str = "ui://reviewed-presentation-registry";
const MAX_STDIO_FRAME_BYTES: usize = 1024 * 1024;

/// Connection-local request handler rooted at the MCP process's local workspace.
#[derive(Debug)]
pub struct Server {
    root: PathBuf,
    pinned_root: Option<ReadOnlyWorkspace>,
    lifecycle: Mutex<Lifecycle>,
    preview: Option<Arc<PreviewSession>>,
    reviewed_presentation_registry: Option<Arc<ReviewedPresentationRegistryChange>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Lifecycle {
    AwaitInitialize,
    AwaitInitializedNotification,
    Ready,
}

impl Server {
    /// Creates a server using `root` as the runtime's manifest-discovery start.
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            pinned_root: ReadOnlyWorkspace::open(&root).ok(),
            root,
            lifecycle: Mutex::new(Lifecycle::AwaitInitialize),
            preview: None,
            reviewed_presentation_registry: None,
        }
    }

    /// Creates a server that shares one opaque daemon-owned preview session.
    ///
    /// The capability is process-local and contains no caller-selected root,
    /// path, session identity, revision, nonce, network address, or writer.
    #[must_use]
    pub fn with_preview(
        root: impl Into<PathBuf>,
        pinned_root: ReadOnlyWorkspace,
        preview: Arc<PreviewSession>,
    ) -> Self {
        Self {
            root: root.into(),
            pinned_root: Some(pinned_root),
            lifecycle: Mutex::new(Lifecycle::AwaitInitialize),
            preview: Some(preview),
            reviewed_presentation_registry: None,
        }
    }

    /// Creates a preview server with one launch-bound reviewed registry capability.
    ///
    /// The capability itself fixes the plan, review evidence, target, and value. MCP callers can
    /// only echo the small confirmation projection exposed by this server.
    #[must_use]
    pub fn with_preview_and_reviewed_presentation_registry(
        root: impl Into<PathBuf>,
        pinned_root: ReadOnlyWorkspace,
        preview: Arc<PreviewSession>,
        reviewed_presentation_registry: Arc<ReviewedPresentationRegistryChange>,
    ) -> Self {
        Self {
            root: root.into(),
            pinned_root: Some(pinned_root),
            lifecycle: Mutex::new(Lifecycle::AwaitInitialize),
            preview: Some(preview),
            reviewed_presentation_registry: Some(reviewed_presentation_registry),
        }
    }

    /// Processes exactly one JSON-RPC 2.0 message line.
    ///
    /// Notifications return `None`, as required by JSON-RPC. Parse failures
    /// receive an id of null.
    #[must_use]
    pub fn handle_line(&self, line: &str) -> Option<Value> {
        let Ok(request) = serde_json::from_str::<Value>(line) else {
            return Some(error(Value::Null, -32700, "Parse error", None));
        };
        self.handle_value(&request)
    }

    /// Processes one parsed JSON-RPC value.
    #[must_use]
    pub fn handle_value(&self, request: &Value) -> Option<Value> {
        let Some(object) = request.as_object() else {
            return Some(error(Value::Null, -32600, "Invalid Request", None));
        };
        let id = object.get("id").cloned();
        let response_id = id.clone().unwrap_or(Value::Null);
        if object.get("jsonrpc").and_then(Value::as_str) != Some(JSONRPC)
            || object.get("method").and_then(Value::as_str).is_none()
            || id.as_ref().is_some_and(|value| !valid_id(value))
        {
            return Some(error(Value::Null, -32600, "Invalid Request", None));
        }

        let Some(method) = object.get("method").and_then(Value::as_str) else {
            return Some(error(Value::Null, -32600, "Invalid Request", None));
        };
        let params = object.get("params").unwrap_or(&Value::Null);
        // Notifications are never a substitute for requests. In particular,
        // do not let an id-less tools/call mutate a daemon-owned preview.
        if id.is_none() && method != "notifications/initialized" {
            return None;
        }
        let result = self.dispatch_lifecycle(method, params, id.is_some());
        id.map(|_| response_from(response_id, result))
    }

    fn dispatch_lifecycle(
        &self,
        method: &str,
        params: &Value,
        is_request: bool,
    ) -> Result<Value, Problem> {
        if method == "ping" {
            ping_params(params)?;
            return Ok(json!({}));
        }
        let mut lifecycle = self
            .lifecycle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match *lifecycle {
            Lifecycle::AwaitInitialize => {
                if method != "initialize" || !is_request {
                    return Err(Problem::not_ready("initialize request required"));
                }
                initialize_params(params)?;
                *lifecycle = Lifecycle::AwaitInitializedNotification;
                Ok(initialize_result(
                    self.has_preview(),
                    self.has_reviewed_registry(),
                ))
            }
            Lifecycle::AwaitInitializedNotification => {
                if method == "notifications/initialized" && !is_request {
                    initialized_notification_params(params)?;
                    *lifecycle = Lifecycle::Ready;
                    return Ok(Value::Null);
                }
                Err(Problem::not_ready("initialized notification required"))
            }
            Lifecycle::Ready => {
                if method == "initialize" {
                    return Err(Problem::not_ready("connection is already initialized"));
                }
                self.dispatch_ready(method, params)
            }
        }
    }

    fn dispatch_ready(&self, method: &str, params: &Value) -> Result<Value, Problem> {
        match method {
            "tools/list" => list_params(params).map(|()| self.tools()),
            "resources/list" => list_params(params).map(|()| self.resources()),
            "resources/read" => self.read_resource(params),
            "tools/call" => self.call_tool(params),
            _ => Err(Problem::new(-32601, "Method not found")),
        }
    }

    fn workspace(&self) -> Result<Workspace, Problem> {
        if let Some(pinned_root) = &self.pinned_root {
            if !pinned_root
                .matches_root_path(&self.root)
                .map_err(Problem::workspace)?
            {
                return Err(Problem::workspace(
                    "workspace root identity changed".to_owned(),
                ));
            }
        }
        let workspace =
            load_workspace(&self.root).map_err(|error| Problem::workspace(error.to_string()))?;
        if let Some(pinned_root) = &self.pinned_root {
            if !pinned_root
                .matches_root_path(&self.root)
                .map_err(Problem::workspace)?
            {
                return Err(Problem::workspace(
                    "workspace root identity changed".to_owned(),
                ));
            }
        }
        Ok(workspace)
    }

    fn read_resource(&self, params: &Value) -> Result<Value, Problem> {
        only_keys(params, &["uri", "_meta"])?;
        optional_meta(params)?;
        let uri = object_string(params, "uri")?;
        let content = match uri {
            RESOURCE_PRESENTATION_PREVIEW => self.preview_snapshot()?,
            RESOURCE_REVIEWED_PRESENTATION_REGISTRY => self.reviewed_registry_summary()?,
            RESOURCE_WORKSPACE => workspace_snapshot(&self.workspace()?),
            RESOURCE_SYSTEM_GRAPH => system_graph(&self.workspace()?),
            RESOURCE_DESIGN_CONTRACT => design_snapshot(&self.workspace()?)?,
            RESOURCE_PRESENTATION => presentation_snapshot(&self.workspace()?)?,
            _ => return Err(Problem::new(-32001, "Unknown JACQUES resource")),
        };
        Ok(
            json!({"contents": [{"uri": uri, "mimeType": "application/json", "text": canonical_json(&content)}]}),
        )
    }

    fn call_tool(&self, params: &Value) -> Result<Value, Problem> {
        only_keys(params, &["name", "arguments", "_meta"])?;
        optional_meta(params)?;
        let name = object_string(params, "name")?;
        let arguments = params.get("arguments").unwrap_or(&Value::Null);
        let data = match name {
            "ui.inspect_workspace" => {
                no_params(arguments)?;
                workspace_snapshot(&self.workspace()?)
            }
            "ui.validate" => {
                no_params(arguments)?;
                return self.validate_workspace();
            }
            "ui.presentation.list" => {
                no_params(arguments)?;
                presentation_list(&self.workspace()?)?
            }
            "ui.presentation.get" => {
                no_params(arguments)?;
                presentation_snapshot(&self.workspace()?)?
            }
            "ui.presentation.resolve" => return self.resolve_presentation(arguments),
            "ui.design.inspect" => {
                no_params(arguments)?;
                design_snapshot(&self.workspace()?)?
            }
            "ui.presentation.preview.get" => {
                no_params(arguments)?;
                self.preview_snapshot()?
            }
            "ui.presentation.preview" => self.preview_apply(arguments)?,
            "ui.presentation.undo" => {
                no_params(arguments)?;
                self.preview_snapshot_after("undo")?
            }
            "ui.presentation.redo" => {
                no_params(arguments)?;
                self.preview_snapshot_after("redo")?
            }
            "ui.presentation.reset" => {
                no_params(arguments)?;
                self.preview_snapshot_after("reset")?
            }
            "ui.presentation.persist.get" => {
                no_params(arguments)?;
                self.reviewed_registry_summary()?
            }
            "ui.presentation.persist" => self.reviewed_registry_apply(arguments)?,
            _ => return Err(Problem::new(-32601, "Tool not found")),
        };
        Ok(tool_result(data))
    }

    fn preview(&self) -> Result<&PreviewSession, Problem> {
        self.preview
            .as_deref()
            .ok_or_else(|| Problem::new(-32601, "Tool not found"))
    }

    fn validate_workspace(&self) -> Result<Value, Problem> {
        if self.pinned_root.is_none() {
            return Err(Problem::workspace(
                "launch-pinned workspace root is unavailable".to_owned(),
            ));
        }
        let workspace = self.workspace()?;
        let report = validate_loaded_workspace(&workspace, None);
        self.ensure_workspace_identity()?;
        // Preserve the CLI's stable JSON-line output exactly inside the tool text.
        let text = format!("{}\n", validation_envelope_json(&report));
        let structured_content =
            serde_json::from_str(&text).expect("JACQUES validation envelope JSON is serializable");
        Ok(tool_result_with_text(structured_content, &text))
    }

    fn ensure_workspace_identity(&self) -> Result<(), Problem> {
        let pinned_root = self.pinned_root.as_ref().ok_or_else(|| {
            Problem::workspace("launch-pinned workspace root is unavailable".to_owned())
        })?;
        if !pinned_root
            .matches_root_path(&self.root)
            .map_err(Problem::workspace)?
        {
            return Err(Problem::workspace(
                "workspace root identity changed".to_owned(),
            ));
        }
        Ok(())
    }

    fn resolve_presentation(&self, arguments: &Value) -> Result<Value, Problem> {
        let request = semantic_resolution_request(arguments)?;
        let root = self
            .pinned_root
            .as_ref()
            .ok_or_else(|| Problem::semantic_resolution("workspace-unavailable"))?;
        if !root
            .matches_root_path(&self.root)
            .map_err(Problem::workspace)?
        {
            return Err(Problem::semantic_resolution("workspace-root-changed"));
        }
        let root = root
            .try_clone()
            .map_err(|_| Problem::semantic_resolution("workspace-unavailable"))?;
        let Ok(resolution) =
            resolve_workspace_semantic_presentation(&root, request.surface_id, request.mode)
        else {
            return Ok(semantic_resolution_tool_error());
        };
        if !self
            .pinned_root
            .as_ref()
            .expect("pinned root was checked above")
            .matches_root_path(&self.root)
            .map_err(Problem::workspace)?
        {
            return Err(Problem::semantic_resolution("workspace-root-changed"));
        }
        Ok(tool_result(
            serde_json::to_value(resolution).expect("semantic resolution is serializable"),
        ))
    }

    fn has_preview(&self) -> bool {
        self.preview
            .as_deref()
            .is_some_and(PreviewSession::is_available)
    }

    fn reviewed_registry(&self) -> Result<&ReviewedPresentationRegistryChange, Problem> {
        let capability = self
            .reviewed_presentation_registry
            .as_deref()
            .ok_or_else(|| Problem::new(-32601, "Tool not found"))?;
        if !self.has_preview() {
            return Err(Problem::reviewed_persistence("preview-unavailable"));
        }
        Ok(capability)
    }

    fn has_reviewed_registry(&self) -> bool {
        self.has_preview() && self.reviewed_presentation_registry.is_some()
    }

    fn reviewed_registry_summary(&self) -> Result<Value, Problem> {
        let summary = self.reviewed_registry()?.summary();
        Ok(reviewed_registry_summary_json(summary))
    }

    fn reviewed_registry_apply(&self, arguments: &Value) -> Result<Value, Problem> {
        let capability = self.reviewed_registry()?;
        let confirmation = reviewed_registry_confirmation(arguments)?;
        let response = capability
            .apply_if_matching_mcp_preview(
                self.preview()?,
                confirmation.plan_id,
                confirmation.variable_id,
                confirmation.mode,
                confirmation.before_digest,
                confirmation.after_digest,
            )
            .map_err(|error| Problem::reviewed_persistence_error(&error))?;
        Ok(reviewed_registry_apply_json(&response))
    }

    fn preview_snapshot(&self) -> Result<Value, Problem> {
        preview_json(
            self.preview()?
                .snapshot()
                .map_err(|error| Problem::preview(&error))?,
        )
    }

    fn preview_apply(&self, arguments: &Value) -> Result<Value, Problem> {
        let change = preview_change(arguments)?;
        preview_json(
            self.preview()?
                .apply(change)
                .map_err(|error| Problem::preview(&error))?,
        )
    }

    fn preview_snapshot_after(&self, operation: &str) -> Result<Value, Problem> {
        let session = self.preview()?;
        let snapshot = match operation {
            "undo" => session.undo(),
            "redo" => session.redo(),
            "reset" => session.reset(),
            _ => unreachable!("finite MCP preview operation"),
        }
        .map_err(|error| Problem::preview(&error))?;
        preview_json(snapshot)
    }

    fn tools(&self) -> Value {
        let mut entries = vec![
            json!({"name": "ui.inspect_workspace", "description": "Inspect the manifest-backed JACQUES workspace without mutation.", "inputSchema": {"type": "object", "additionalProperties": false}}),
            json!({"name": "ui.validate", "description": "Validate the launch-pinned JACQUES workspace without mutation.", "inputSchema": {"type": "object", "additionalProperties": false}}),
            json!({"name": "ui.presentation.list", "description": "List validated presentation modes and variables.", "inputSchema": {"type": "object", "additionalProperties": false}}),
            json!({"name": "ui.presentation.get", "description": "Inspect the validated presentation registry and resolved default values.", "inputSchema": {"type": "object", "additionalProperties": false}}),
            json!({"name": "ui.presentation.resolve", "description": "Resolve one declared surface's bound semantic presentation without mutation.", "inputSchema": semantic_resolution_input_schema()}),
            json!({"name": "ui.design.inspect", "description": "Inspect manifest-declared design documents using shared JACQUES validation.", "inputSchema": {"type": "object", "additionalProperties": false}}),
        ];
        if self.has_preview() {
            entries.extend([
                json!({"name": "ui.presentation.preview.get", "description": "Inspect the daemon-owned nonpersistent presentation preview.", "inputSchema": {"type": "object", "additionalProperties": false}}),
                json!({"name": "ui.presentation.preview", "description": "Apply one finite, validated, nonpersistent presentation preview change.", "inputSchema": preview_input_schema()}),
                json!({"name": "ui.presentation.undo", "description": "Undo the most recent nonpersistent presentation preview change.", "inputSchema": {"type": "object", "additionalProperties": false}}),
                json!({"name": "ui.presentation.redo", "description": "Redo the most recently undone nonpersistent presentation preview change.", "inputSchema": {"type": "object", "additionalProperties": false}}),
                json!({"name": "ui.presentation.reset", "description": "Reset the daemon-owned nonpersistent presentation preview.", "inputSchema": {"type": "object", "additionalProperties": false}}),
            ]);
        }
        if self.has_reviewed_registry() {
            entries.extend([
                json!({"name": "ui.presentation.persist.get", "description": "Inspect the redacted confirmation for one launch-bound, accepted registry change.", "inputSchema": {"type": "object", "additionalProperties": false}}),
                json!({"name": "ui.presentation.persist", "description": "Apply the one launch-bound, accepted registry change only when its confirmation and the active preview exactly match.", "inputSchema": reviewed_registry_persist_schema()}),
            ]);
        }
        json!({"tools": entries})
    }

    fn resources(&self) -> Value {
        let mut entries = vec![
            json!({"uri": RESOURCE_WORKSPACE, "name": "JACQUES workspace", "mimeType": "application/json"}),
            json!({"uri": RESOURCE_SYSTEM_GRAPH, "name": "JACQUES system graph", "mimeType": "application/json"}),
            json!({"uri": RESOURCE_DESIGN_CONTRACT, "name": "JACQUES design contract", "mimeType": "application/json"}),
            json!({"uri": RESOURCE_PRESENTATION, "name": "JACQUES presentation registry", "mimeType": "application/json"}),
        ];
        if self.has_preview() {
            entries.push(json!({"uri": RESOURCE_PRESENTATION_PREVIEW, "name": "JACQUES presentation preview", "mimeType": "application/json"}));
        }
        if self.has_reviewed_registry() {
            entries.push(json!({"uri": RESOURCE_REVIEWED_PRESENTATION_REGISTRY, "name": "JACQUES reviewed presentation registry change", "mimeType": "application/json"}));
        }
        json!({"resources": entries})
    }
}

/// Runs one MCP server over the process's standard input and output.
///
/// Only JSON-RPC request responses are written to standard output. Embedding
/// hosts can use this to pair a daemon-owned preview session with stdio while
/// keeping the protocol stream clean.
///
/// # Errors
///
/// Returns standard-input or standard-output errors.
pub fn serve_stdio(server: &Server) -> io::Result<()> {
    let stdin = io::stdin();
    serve_stdio_io(server, stdin.lock(), io::stdout().lock())
}

fn serve_stdio_io<R: BufRead, W: Write>(
    server: &Server,
    mut input: R,
    mut output: W,
) -> io::Result<()> {
    let mut frame = Vec::with_capacity(4096);
    loop {
        match read_stdio_frame(&mut input, &mut frame)? {
            StdioFrame::Eof => return Ok(()),
            StdioFrame::Oversized => {
                // Do not reflect any part of hostile or sensitive input.
                writeln!(
                    output,
                    "{}",
                    error(Value::Null, -32600, "Invalid Request", None)
                )?;
                output.flush()?;
            }
            StdioFrame::Line(line) => {
                if let Some(response) = server.handle_line(line) {
                    writeln!(output, "{response}")?;
                    output.flush()?;
                }
            }
        }
    }
}

enum StdioFrame<'a> {
    Eof,
    Oversized,
    Line(&'a str),
}

fn read_stdio_frame<'a, R: BufRead>(
    input: &mut R,
    frame: &'a mut Vec<u8>,
) -> io::Result<StdioFrame<'a>> {
    frame.clear();
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return if frame.is_empty() {
                Ok(StdioFrame::Eof)
            } else {
                Ok(StdioFrame::Line(std::str::from_utf8(frame).unwrap_or("")))
            };
        }
        let consumed = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |index| index + 1);
        let complete = consumed < available.len() || available.last() == Some(&b'\n');
        if frame.len().saturating_add(consumed) > MAX_STDIO_FRAME_BYTES {
            input.consume(consumed);
            if !complete {
                drain_stdio_line(input)?;
            }
            return Ok(StdioFrame::Oversized);
        }
        frame.extend_from_slice(&available[..consumed]);
        input.consume(consumed);
        if complete {
            while matches!(frame.last(), Some(b'\n' | b'\r')) {
                frame.pop();
            }
            return Ok(StdioFrame::Line(std::str::from_utf8(frame).unwrap_or("")));
        }
    }
}

fn drain_stdio_line<R: BufRead>(input: &mut R) -> io::Result<()> {
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return Ok(());
        }
        let consumed = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |index| index + 1);
        let complete = consumed < available.len() || available.last() == Some(&b'\n');
        input.consume(consumed);
        if complete {
            return Ok(());
        }
    }
}

#[derive(Debug)]
struct Problem {
    code: i64,
    message: &'static str,
    data: Option<Value>,
}

impl Problem {
    fn new(code: i64, message: &'static str) -> Self {
        Self {
            code,
            message,
            data: None,
        }
    }
    fn workspace(_message: String) -> Self {
        let mut data = Map::new();
        data.insert(
            "code".to_owned(),
            Value::String("JACQUES-MCP-WORKSPACE".to_owned()),
        );
        Self {
            code: -32000,
            message: "JACQUES workspace unavailable",
            data: Some(Value::Object(data)),
        }
    }
    fn not_ready(detail: &'static str) -> Self {
        Self {
            code: -32002,
            message: "MCP connection is not ready",
            data: Some(json!({"code": "JACQUES-MCP-LIFECYCLE", "message": detail})),
        }
    }
    fn cursor() -> Self {
        Self {
            code: -32003,
            message: "Invalid or unissued cursor",
            data: Some(json!({"code": "JACQUES-MCP-CURSOR"})),
        }
    }
    fn preview(error: &PreviewStoreError) -> Self {
        Self {
            code: -32004,
            message: "JACQUES preview operation was refused",
            data: Some(json!({"code": "JACQUES-MCP-PREVIEW", "report": error.report})),
        }
    }
    fn reviewed_persistence(reason: &'static str) -> Self {
        Self {
            code: -32005,
            message: "JACQUES reviewed presentation persistence was refused",
            data: Some(json!({"code": "JACQUES-MCP-REVIEWED-PERSISTENCE", "reason": reason})),
        }
    }
    fn semantic_resolution(reason: &'static str) -> Self {
        Self {
            code: -32006,
            message: "JACQUES semantic presentation resolution was refused",
            data: Some(json!({"code": "JACQUES-MCP-SEMANTIC-RESOLUTION", "reason": reason})),
        }
    }
    fn reviewed_persistence_error(error: &ReviewedPresentationRegistryPreviewApplyError) -> Self {
        let reason = match error {
            ReviewedPresentationRegistryPreviewApplyError::ConfirmationRefused => {
                "confirmation-refused"
            }
            ReviewedPresentationRegistryPreviewApplyError::PreviewMismatch => "preview-mismatch",
            ReviewedPresentationRegistryPreviewApplyError::Preview(_) => "preview-unavailable",
            ReviewedPresentationRegistryPreviewApplyError::Change(_) => "apply-refused",
        };
        Self::reviewed_persistence(reason)
    }
}

fn valid_id(value: &Value) -> bool {
    value.is_string()
        || value
            .as_number()
            .is_some_and(|number| number.is_i64() || number.is_u64())
}
fn error(id: Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut body = Map::new();
    body.insert("code".to_owned(), Value::Number(code.into()));
    body.insert("message".to_owned(), Value::String(message.to_owned()));
    if let Some(data) = data {
        body.insert("data".to_owned(), data);
    }
    let mut response = Map::new();
    response.insert("jsonrpc".to_owned(), Value::String(JSONRPC.to_owned()));
    response.insert("id".to_owned(), id);
    response.insert("error".to_owned(), Value::Object(body));
    Value::Object(response)
}
fn response_from(id: Value, result: Result<Value, Problem>) -> Value {
    match result {
        Ok(result) => json!({"jsonrpc": JSONRPC, "id": id, "result": result}),
        Err(problem) => error(id, problem.code, problem.message, problem.data),
    }
}
fn initialize_result(preview_available: bool, reviewed_persistence_available: bool) -> Value {
    let instructions = if reviewed_persistence_available {
        "JACQUES inspection, one daemon-owned nonpersistent presentation preview, and one launch-bound accepted reviewed registry change are available. Persistence accepts neither paths nor values and requires the exact exposed confirmation plus an exact active preview match. No commands, network listeners, or arbitrary execution are exposed."
    } else if preview_available {
        "JACQUES inspection and one daemon-owned, nonpersistent presentation preview are available. This server exposes no persistence, commands, paths, network listeners, or arbitrary execution."
    } else {
        "Read-only JACQUES inspection only. This server does not expose preview, persistence, commands, paths, network listeners, or arbitrary execution."
    };
    json!({
        "protocolVersion": "2025-06-18",
        "serverInfo": {"name": "jacques-mcp", "version": env!("CARGO_PKG_VERSION")},
        "capabilities": {"tools": {"listChanged": false}, "resources": {"listChanged": false}},
        "instructions": instructions
    })
}
fn initialize_params(value: &Value) -> Result<(), Problem> {
    only_keys(
        value,
        &["protocolVersion", "capabilities", "clientInfo", "_meta"],
    )?;
    object_string(value, "protocolVersion")?;
    if value
        .get("capabilities")
        .and_then(Value::as_object)
        .is_none()
    {
        return Err(Problem::new(-32602, "Invalid params"));
    }
    let client_info = value
        .get("clientInfo")
        .and_then(Value::as_object)
        .ok_or_else(|| Problem::new(-32602, "Invalid params"))?;
    if client_info.get("name").and_then(Value::as_str).is_none()
        || client_info.get("version").and_then(Value::as_str).is_none()
    {
        return Err(Problem::new(-32602, "Invalid params"));
    }
    optional_meta(value)?;
    Ok(())
}
fn initialized_notification_params(value: &Value) -> Result<(), Problem> {
    if value.is_null() {
        return Ok(());
    }
    only_keys(value, &["_meta"])?;
    optional_meta(value)
}
fn list_params(value: &Value) -> Result<(), Problem> {
    if value.is_null() {
        return Ok(());
    }
    only_keys(value, &["cursor", "_meta"])?;
    optional_meta(value)?;
    match value.get("cursor") {
        None | Some(Value::Null) => Ok(()),
        Some(Value::String(cursor)) if cursor.is_empty() => Ok(()),
        Some(Value::String(_)) => Err(Problem::cursor()),
        Some(_) => Err(Problem::new(-32602, "Invalid params")),
    }
}
fn ping_params(value: &Value) -> Result<(), Problem> {
    if value.is_null() {
        return Ok(());
    }
    only_keys(value, &["_meta"])?;
    optional_meta(value)
}
fn optional_meta(value: &Value) -> Result<(), Problem> {
    if value.get("_meta").is_none_or(Value::is_object) {
        Ok(())
    } else {
        Err(Problem::new(-32602, "Invalid params"))
    }
}
fn no_params(value: &Value) -> Result<(), Problem> {
    if value.is_null() || value.as_object().is_some_and(Map::is_empty) {
        Ok(())
    } else {
        Err(Problem::new(-32602, "Invalid params"))
    }
}

struct SemanticResolutionRequest<'a> {
    surface_id: &'a str,
    mode: Option<&'a str>,
}

fn semantic_resolution_request(value: &Value) -> Result<SemanticResolutionRequest<'_>, Problem> {
    only_keys(value, &["surfaceId", "mode"])?;
    let surface_id = object_string(value, "surfaceId")?;
    if !presentation_identifier(surface_id) {
        return Err(Problem::new(-32602, "Invalid params"));
    }
    let mode = match value.get("mode") {
        None => None,
        Some(Value::String(value)) if presentation_identifier(value) => Some(value.as_str()),
        Some(_) => return Err(Problem::new(-32602, "Invalid params")),
    };
    Ok(SemanticResolutionRequest { surface_id, mode })
}

fn presentation_identifier(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}
fn object_string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Problem> {
    value
        .as_object()
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
        .ok_or_else(|| Problem::new(-32602, "Invalid params"))
}
fn only_keys(value: &Value, allowed: &[&str]) -> Result<(), Problem> {
    let object = value
        .as_object()
        .ok_or_else(|| Problem::new(-32602, "Invalid params"))?;
    if object.keys().all(|key| allowed.contains(&key.as_str())) {
        Ok(())
    } else {
        Err(Problem::new(-32602, "Invalid params"))
    }
}
fn canonical_json(value: &Value) -> String {
    serde_json::to_string(value).expect("JACQUES MCP values are JSON")
}
fn tool_result(data: Value) -> Value {
    let text = canonical_json(&data);
    tool_result_with_text(data, &text)
}

fn tool_result_with_text(data: Value, text: &str) -> Value {
    let mut result = Map::new();
    result.insert(
        "content".to_owned(),
        json!([{"type": "text", "text": text}]),
    );
    result.insert("structuredContent".to_owned(), data);
    Value::Object(result)
}

fn semantic_resolution_tool_error() -> Value {
    let refusal = json!({
        "schemaVersion": "jacques-presentation-resolution/v1",
        "outcome": "refused",
        "reason": "resolution-refused",
    });
    json!({
        "content": [{"type": "text", "text": canonical_json(&refusal)}],
        "isError": true,
    })
}

fn preview_input_schema() -> Value {
    json!({
        "oneOf": [
            {"type": "object", "additionalProperties": false, "required": ["kind", "variableId", "value"], "properties": {"kind": {"const": "set-variable"}, "variableId": {"type": "string", "minLength": 1}, "value": {"type": "string"}}},
            {"type": "object", "additionalProperties": false, "required": ["kind", "modeId"], "properties": {"kind": {"const": "set-mode"}, "modeId": {"type": "string", "minLength": 1}}},
            {"type": "object", "additionalProperties": false, "required": ["kind", "profileId"], "properties": {"kind": {"const": "set-profile"}, "profileId": {"type": ["string", "null"], "minLength": 1}}}
        ]
    })
}

fn semantic_resolution_input_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["surfaceId"],
        "properties": {
            "surfaceId": {"type": "string", "pattern": "^[a-z][a-z0-9-]{1,63}$"},
            "mode": {"type": "string", "pattern": "^[a-z][a-z0-9-]{1,63}$"}
        }
    })
}

fn reviewed_registry_persist_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["confirmation"],
        "properties": {
            "confirmation": {
                "type": "object",
                "additionalProperties": false,
                "required": ["planId", "variableId", "mode", "beforeDigest", "afterDigest"],
                "properties": {
                    "planId": {"type": "string", "minLength": 1},
                    "variableId": {"type": "string", "minLength": 1},
                    "mode": {"type": "string", "minLength": 1},
                    "beforeDigest": {"type": "string", "minLength": 1},
                    "afterDigest": {"type": "string", "minLength": 1}
                }
            }
        }
    })
}

#[derive(Debug)]
struct ReviewedRegistryConfirmation<'a> {
    plan_id: &'a str,
    variable_id: &'a str,
    mode: &'a str,
    before_digest: &'a str,
    after_digest: &'a str,
}

fn reviewed_registry_confirmation(
    value: &Value,
) -> Result<ReviewedRegistryConfirmation<'_>, Problem> {
    only_keys(value, &["confirmation"])?;
    let confirmation = value
        .as_object()
        .and_then(|object| object.get("confirmation"))
        .ok_or_else(|| Problem::new(-32602, "Invalid params"))?;
    only_keys(
        confirmation,
        &[
            "planId",
            "variableId",
            "mode",
            "beforeDigest",
            "afterDigest",
        ],
    )?;
    Ok(ReviewedRegistryConfirmation {
        plan_id: nonempty_object_string(confirmation, "planId")?,
        variable_id: nonempty_object_string(confirmation, "variableId")?,
        mode: nonempty_object_string(confirmation, "mode")?,
        before_digest: nonempty_object_string(confirmation, "beforeDigest")?,
        after_digest: nonempty_object_string(confirmation, "afterDigest")?,
    })
}

fn reviewed_registry_summary_json(
    summary: &jacques_runtime::ReviewedPresentationRegistryChangeSummary,
) -> Value {
    json!({
        "schemaVersion": "jacques-mcp-reviewed-presentation-registry/v1",
        "planId": &summary.plan_id,
        "variableId": &summary.variable_id,
        "mode": &summary.mode,
        "beforeDigest": &summary.before_digest,
        "afterDigest": &summary.after_digest,
        "reviewStatus": summary.review_status,
    })
}

fn reviewed_registry_apply_json(
    response: &jacques_runtime::ReviewedPresentationRegistryChangeApplyResponse,
) -> Value {
    json!({
        "schemaVersion": "jacques-mcp-reviewed-presentation-persist/v1",
        "outcome": response.outcome,
        "restartRequired": response.restart_required,
        "reviewStatus": response.summary.review_status,
    })
}

fn preview_change(value: &Value) -> Result<PreviewChange, Problem> {
    let kind = nonempty_object_string(value, "kind")?;
    match kind {
        "set-variable" => {
            only_keys(value, &["kind", "variableId", "value"])?;
            Ok(PreviewChange::SetVariable {
                variable_id: nonempty_object_string(value, "variableId")?.to_owned(),
                value: object_string(value, "value")?.to_owned(),
            })
        }
        "set-mode" => {
            only_keys(value, &["kind", "modeId"])?;
            Ok(PreviewChange::SetMode {
                mode_id: nonempty_object_string(value, "modeId")?.to_owned(),
            })
        }
        "set-profile" => {
            only_keys(value, &["kind", "profileId"])?;
            Ok(PreviewChange::SetProfile {
                profile_id: nullable_nonempty_object_string(value, "profileId")?,
            })
        }
        _ => Err(Problem::new(-32602, "Invalid params")),
    }
}

fn nonempty_object_string<'a>(value: &'a Value, key: &str) -> Result<&'a str, Problem> {
    let value = object_string(value, key)?;
    if value.is_empty() {
        return Err(Problem::new(-32602, "Invalid params"));
    }
    Ok(value)
}

fn nullable_nonempty_object_string(value: &Value, key: &str) -> Result<Option<String>, Problem> {
    match value.as_object().and_then(|object| object.get(key)) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(value)) if !value.is_empty() => Ok(Some(value.clone())),
        _ => Err(Problem::new(-32602, "Invalid params")),
    }
}

fn preview_json(value: impl serde::Serialize) -> Result<Value, Problem> {
    serde_json::to_value(value).map_err(|_| Problem::new(-32603, "Internal error"))
}

fn workspace_snapshot(workspace: &Workspace) -> Value {
    json!({
        "manifestValid": workspace.manifest_validation.is_valid(),
        "manifest": workspace.manifest().map(manifest_snapshot),
        "diagnostics": workspace.manifest_validation.report.diagnostics(),
    })
}

fn system_graph(workspace: &Workspace) -> Value {
    let manifest = workspace.manifest();
    json!({
        "workspaceId": manifest.map(|item| &item.id),
        "repository": manifest.map(|item| repository_snapshot(&item.repository)),
        "surfaces": manifest.map_or_else(Vec::new, |item| {
            item.surfaces.iter().map(surface_snapshot).collect()
        }),
        "design": manifest.map(|item| design_inputs_snapshot(&item.design)),
    })
}

/// Produces the fixed manifest metadata projection that is safe to expose over MCP.
///
/// The authored manifest preserves arbitrary `x-*` extension values for local
/// interoperability. They are deliberately not a part of this remote inspection shape.
fn manifest_snapshot(manifest: &jacques_types::JacquesManifest) -> Value {
    json!({
        "schemaVersion": &manifest.schema_version,
        "kind": &manifest.kind,
        "id": &manifest.id,
        "version": manifest.version.to_string(),
        "repository": repository_snapshot(&manifest.repository),
        "design": design_inputs_snapshot(&manifest.design),
        "policy": {
            "profile": manifest.policy.profile,
            "releaseChannel": manifest.policy.release_channel,
        },
        "surfaces": manifest.surfaces.iter().map(surface_snapshot).collect::<Vec<_>>(),
        "generated": manifest.generated.iter().map(|root| json!({
            "path": &root.path,
            "owner": &root.owner,
        })).collect::<Vec<_>>(),
    })
}

fn repository_snapshot(repository: &jacques_types::RepositoryDeclaration) -> Value {
    json!({
        "role": repository.role,
        "topology": repository.topology,
    })
}

fn design_inputs_snapshot(design: &jacques_types::DesignInputs) -> Value {
    json!({
        "entryPoints": &design.entry_points,
        "surfaceContracts": &design.surface_contracts,
        "registry": &design.registry,
    })
}

fn surface_snapshot(surface: &jacques_types::SurfaceDeclaration) -> Value {
    json!({
        "id": &surface.id,
        "path": &surface.path,
        "adapter": {
            "id": &surface.adapter.id,
            "version": &surface.adapter.version,
        },
        "capabilityProfile": &surface.capability_profile,
    })
}

fn presentation_list(workspace: &Workspace) -> Result<Value, Problem> {
    let Some(document) = read_presentation_registry(workspace)
        .map_err(|error| Problem::workspace(error.to_string()))?
    else {
        return Ok(json!({"present": false, "modes": [], "variables": []}));
    };
    let validation = validate_presentation_registry_yaml(&document.source);
    let inspection = PresentationInspection::from_validation(&validation);
    Ok(json!({
        "present": inspection.present,
        "valid": inspection.valid,
        "modes": inspection.registry.map_or_else(Vec::new, |registry| registry.modes),
        "variables": inspection.variables,
        "diagnostics": inspection.diagnostics,
    }))
}
fn presentation_snapshot(workspace: &Workspace) -> Result<Value, Problem> {
    let Some(document) = read_presentation_registry(workspace)
        .map_err(|error| Problem::workspace(error.to_string()))?
    else {
        return Ok(serde_json::to_value(PresentationInspection::absent())
            .expect("presentation inspection is serializable"));
    };
    let validation = validate_presentation_registry_yaml(&document.source);
    Ok(
        serde_json::to_value(PresentationInspection::from_validation(&validation))
            .expect("presentation inspection is serializable"),
    )
}
fn design_snapshot(workspace: &Workspace) -> Result<Value, Problem> {
    let profile =
        workspace
            .manifest()
            .map_or(ValidationProfile::Portable, |manifest| {
                match manifest.policy.profile {
                    jacques_types::PolicyProfile::Portable => ValidationProfile::Portable,
                    jacques_types::PolicyProfile::Jacques => ValidationProfile::Jacques,
                }
            });
    let documents =
        read_design_documents(workspace).map_err(|error| Problem::workspace(error.to_string()))?;
    let documents: Vec<Value> = documents.into_iter().map(|document| { let validation = validate_design_markdown(&document.source, profile); json!({"path": document.relative_path, "valid": validation.is_valid(), "diagnostics": validation.diagnostics()}) }).collect();
    Ok(json!({"documents": documents}))
}

#[cfg(test)]
mod conformance;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use std::path::Path;

    use jacques_core::{
        BrandSnapshotSnapshot, PresentationRegistryValueChangeRequest, RegistrySnapshot,
        content_digest, generate_local_lockfile_with_brand,
        plan_presentation_registry_value_change, validate_manifest_yaml,
        validate_presentation_registry_yaml,
    };
    use jacques_runtime::{
        PreviewAccess, PreviewSessionOpen, ReviewedPresentationRegistryChangeRequest,
        persist_review_bound_presentation_registry_value_change_plan,
    };
    use jacques_types::{ChangePlanMaterial, OperationEnvelope};
    use sha2::{Digest, Sha256};

    fn server() -> Server {
        Server::new(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("fixtures/minimal"),
        )
    }

    fn preview_server() -> Server {
        preview_server_with_session().0
    }

    fn preview_server_with_session() -> (Server, Arc<PreviewSession>) {
        let registry = validate_presentation_registry_yaml(include_str!(
            "../../../fixtures/minimal/presentation-registry.yaml"
        ))
        .registry
        .expect("minimal registry should be valid");
        let preview = PreviewSession::open(PreviewSessionOpen {
            access: PreviewAccess {
                workspace_id: "private-workspace".to_owned(),
                worktree_id: "private-worktree".to_owned(),
                session_id: "private-session".to_owned(),
                expected_revision: "private-revision".to_owned(),
            },
            registry,
            initial_mode: None,
            initial_profile: None,
        })
        .expect("preview session should open");
        let preview = Arc::new(preview);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/minimal");
        let server = Server::with_preview(
            &root,
            ReadOnlyWorkspace::open(&root).expect("fixture workspace pins"),
            Arc::clone(&preview),
        );
        (server, preview)
    }
    fn request(method: &str) -> Value {
        json!({"jsonrpc":"2.0", "id":1, "method":method})
    }
    fn initialize_request(version: &str) -> Value {
        json!({"jsonrpc":"2.0", "id":1, "method":"initialize", "params":{"protocolVersion":version, "capabilities":{}, "clientInfo":{"name":"jacques-mcp-test", "version":"0.1"}, "_meta":{}}})
    }
    fn ready_server() -> Server {
        ready(server())
    }

    fn ready_preview_server() -> Server {
        ready(preview_server())
    }

    fn ready(server: Server) -> Server {
        assert!(
            server
                .handle_value(&initialize_request("2025-06-18"))
                .unwrap()["result"]
                .is_object()
        );
        assert!(
            server
                .handle_value(&json!({"jsonrpc":"2.0", "method":"notifications/initialized", "params":{"_meta":{}}}))
                .is_none()
        );
        server
    }

    fn temporary_directory(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "jacques-mcp-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos()
        ))
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn write_review_evidence_for_plan(root: &Path, plan_path: &str) {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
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
                fixture.join("review/strategy-results").join(name),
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
            .replace("status: pending", "status: accepted");
        fs::write(root.join("review-bundle.yaml"), &bundle).expect("review bundle should write");
        let evidence =
            include_str!("../../../fixtures/minimal/review-evidence-strategy-results.yaml")
                .replace(
                    "fixtures/minimal/review-bundle-strategy-results.yaml",
                    "review-bundle.yaml",
                )
                .replace(
                    "432dc504da98ab2444fe40838069909d83b043c437605b22f0081a1787816830",
                    &sha256_hex(bundle.as_bytes()),
                )
                .replace(
                    "fixtures/minimal/ui-change-packet-strategy-results.yaml",
                    "ui-change-packet.yaml",
                )
                .replace(
                    "475c814f5273371ec594634d50981f09d315a00cd06835dd3f4d37572882f82c",
                    &sha256_hex(
                        &fs::read(root.join("ui-change-packet.yaml")).expect("packet should read"),
                    ),
                )
                .replace("docs/BUILD-PLAN.md", plan_path)
                .replace(
                    &sha256_hex(include_bytes!("../../../docs/BUILD-PLAN.md")),
                    &sha256_hex(&fs::read(root.join(plan_path)).expect("plan should read")),
                );
        fs::write(root.join("review-evidence.yaml"), evidence)
            .expect("review evidence should write");
    }

    fn reviewed_registry_server() -> (Server, PathBuf) {
        let root = temporary_directory("reviewed-registry");
        fs::create_dir_all(&root).expect("workspace root should create");
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("fixtures/minimal");
        for relative in ["jacques.yaml", "DESIGN.md", "presentation-registry.yaml"] {
            fs::copy(fixture.join(relative), root.join(relative)).expect("fixture should copy");
        }
        fs::copy(
            fixture.join("ui-change-packet-strategy-results.yaml"),
            root.join("ui-change-packet.yaml"),
        )
        .expect("packet should copy");
        let manifest_source =
            fs::read_to_string(root.join("jacques.yaml")).expect("manifest should read");
        let registry_source = fs::read_to_string(root.join("presentation-registry.yaml"))
            .expect("registry should read");
        let packet_source =
            fs::read_to_string(root.join("ui-change-packet.yaml")).expect("packet should read");
        let manifest = validate_manifest_yaml(&manifest_source)
            .manifest
            .expect("manifest valid");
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
            &PresentationRegistryValueChangeRequest {
                variable_id: "color.canvas".to_owned(),
                mode: "light".to_owned(),
                value: "#fefefe".to_owned(),
            },
            &manifest,
        )
        .expect("plan should build");
        let plan_path = persist_review_bound_presentation_registry_value_change_plan(
            ReadOnlyWorkspace::open(&root).expect("workspace pins"),
            &plan,
        )
        .expect("plan persists")
        .path
        .expect("private plan path");
        write_review_evidence_for_plan(&root, &plan_path);
        let capability = Arc::new(
            ReviewedPresentationRegistryChange::open(
                ReadOnlyWorkspace::open(&root).expect("workspace pins"),
                ReviewedPresentationRegistryChangeRequest {
                    plan_file: plan_path,
                    review_evidence: "review-evidence.yaml".to_owned(),
                },
            )
            .expect("reviewed capability opens"),
        );
        let preview = Arc::new(
            PreviewSession::open(PreviewSessionOpen {
                access: PreviewAccess {
                    workspace_id: "test".to_owned(),
                    worktree_id: "test".to_owned(),
                    session_id: "test".to_owned(),
                    expected_revision: "test".to_owned(),
                },
                registry: validate_presentation_registry_yaml(&registry_source)
                    .registry
                    .expect("registry valid"),
                initial_mode: None,
                initial_profile: None,
            })
            .expect("preview opens"),
        );
        let server = Server::with_preview_and_reviewed_presentation_registry(
            &root,
            ReadOnlyWorkspace::open(&root).expect("workspace pins"),
            preview,
            capability,
        );
        (server, root)
    }

    fn tool(server: &Server, name: &str, arguments: &Value) -> Value {
        server
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": {"name": name, "arguments": arguments}
            }))
            .expect("MCP request response")
    }

    fn assert_semantic_tool_refusal(response: &Value) {
        assert!(
            response.get("error").is_none(),
            "refusal must be a tool result"
        );
        let result = response["result"].as_object().expect("tool result");
        assert_eq!(result.get("isError"), Some(&Value::Bool(true)));
        assert!(!result.contains_key("structuredContent"));
        let text = result["content"][0]["text"].as_str().expect("refusal text");
        let refusal: Value = serde_json::from_str(text).expect("canonical refusal JSON");
        assert_eq!(
            refusal,
            json!({"schemaVersion":"jacques-presentation-resolution/v1", "outcome":"refused", "reason":"resolution-refused"})
        );
        for forbidden in [
            "values",
            "presentation-registry.yaml",
            "brand-snapshot.yaml",
            "jacques.yaml",
        ] {
            assert!(
                !response.to_string().contains(forbidden),
                "refusal leaked {forbidden}"
            );
        }
    }

    fn semantic_resolution_server() -> (Server, PathBuf) {
        let root = temporary_directory("semantic-resolution");
        fs::create_dir_all(root.join("app/src/jacques")).expect("workspace directories");
        let manifest = "schemaVersion: \"1.1\"\nkind: jacques-manifest\nid: mcp-semantic-fixture\nversion: 0.1.0\nrepository:\n  role: application-system\n  topology: embedded\ndesign:\n  entryPoints: [DESIGN.md]\n  registry: presentation-registry.yaml\n  brandSnapshot: brand-snapshot.yaml\npolicy:\n  profile: jacques\n  releaseChannel: development\nsurfaces:\n  - id: web\n    path: app\n    adapter: { id: jacques/react-css-modules, version: ^0.1 }\n    capabilityProfile: full\ngenerated:\n  - path: app/src/jacques\n    owner: web\nvalidation:\n  commands:\n    - id: test\n      argv: [pnpm, test]\n";
        let registry = "schemaVersion: \"1.1\"\nkind: jacques-presentation-registry\nid: mcp-semantic-registry\nversion: 0.1.0\ndefaultMode: light\nmodes:\n  - id: light\n  - id: dark\n    extends: light\ncapabilityProfiles: [{ id: full }]\nsurfaces: [{ id: web }]\nvariables:\n  - id: canvas\n    type: color\n    kind: color\n    ownership: brand-derived\n    derivesFrom: brand.color.canvas\n    resolution:\n      base: { kind: brand-color, id: brand-blue }\n      modeOverrides:\n        dark: { kind: brand-color, id: neutral-ink }\n";
        let brand = include_str!("../../../fixtures/minimal/brand-snapshot.yaml");
        fs::write(root.join("DESIGN.md"), "# Fixture\n").expect("design fixture");
        fs::write(root.join("jacques.yaml"), manifest).expect("manifest fixture");
        fs::write(root.join("presentation-registry.yaml"), registry).expect("registry fixture");
        fs::write(root.join("brand-snapshot.yaml"), brand).expect("brand fixture");
        let manifest_value = validate_manifest_yaml(manifest)
            .manifest
            .expect("manifest valid");
        let lock = generate_local_lockfile_with_brand(
            &manifest_value,
            &content_digest(manifest.as_bytes()),
            Some(&RegistrySnapshot {
                path: "presentation-registry.yaml".to_owned(),
                contents: registry.to_owned(),
            }),
            Some(&BrandSnapshotSnapshot {
                path: "brand-snapshot.yaml".to_owned(),
                contents: brand.to_owned(),
            }),
        );
        fs::write(
            root.join(jacques_runtime::LOCKFILE_FILE_NAME),
            lock.canonical_json.expect("lockfile"),
        )
        .expect("lock fixture");
        (Server::new(&root), root)
    }

    #[test]
    fn initializes_then_lists_only_safe_tools() {
        let server = ready_server();
        let response = server.handle_value(&request("tools/list")).unwrap();
        let names: Vec<&str> = response["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "ui.inspect_workspace",
                "ui.validate",
                "ui.presentation.list",
                "ui.presentation.get",
                "ui.presentation.resolve",
                "ui.design.inspect"
            ]
        );
        assert_eq!(
            server
                .handle_value(&initialize_request("2025-06-18"))
                .unwrap()["error"]["code"],
            -32002
        );
    }

    #[test]
    fn validate_uses_shared_authority_and_rejects_all_arguments() {
        let server = ready_server();
        let response = tool(&server, "ui.validate", &json!({}));
        let workspace = load_workspace(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("fixtures/minimal"),
        )
        .expect("fixture workspace loads");
        assert_eq!(
            response["result"]["structuredContent"],
            serde_json::to_value(OperationEnvelope::from_validation(
                &validate_loaded_workspace(&workspace, None,)
            ))
            .expect("validation envelope serializes")
        );
        assert!(response["result"].get("isError").is_none());
        assert_eq!(
            tool(&server, "ui.validate", &json!({"path":"/tmp/forbidden"}))["error"]["code"],
            -32602
        );
    }

    #[test]
    fn validate_returns_invalid_diagnostics_as_a_successful_tool_result() {
        let root = temporary_directory("invalid-validate");
        fs::create_dir_all(&root).expect("temporary workspace creates");
        fs::write(root.join("jacques.yaml"), "id: invalid\n").expect("invalid manifest writes");
        let server = ready(Server::new(&root));

        let response = tool(&server, "ui.validate", &json!({}));
        assert!(response.get("error").is_none());
        assert!(response["result"].get("isError").is_none());
        assert_eq!(
            response["result"]["structuredContent"]["outcome"],
            "invalid"
        );
        assert!(
            response["result"]["structuredContent"]["diagnostics"]
                .as_array()
                .is_some_and(|diagnostics| !diagnostics.is_empty())
        );
        fs::remove_dir_all(root).expect("temporary workspace removes");
    }

    #[test]
    fn validate_fails_closed_when_the_launch_root_could_not_be_pinned() {
        let mut server = ready_server();
        server.pinned_root = None;
        let response = tool(&server, "ui.validate", &json!({}));
        assert_eq!(response["error"]["code"], -32000);
        assert_eq!(response["error"]["data"]["code"], "JACQUES-MCP-WORKSPACE");
    }

    #[test]
    fn semantic_resolution_is_closed_bound_and_redacted() {
        let (server, root) = semantic_resolution_server();
        let server = ready(server);
        let tools = server
            .handle_value(&request("tools/list"))
            .expect("tool list");
        let schema = tools["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .find(|tool| tool["name"] == "ui.presentation.resolve")
            .expect("resolve tool")["inputSchema"]
            .clone();
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["required"], json!(["surfaceId"]));
        let default = tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web"}),
        );
        let explicit = tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web", "mode":"dark"}),
        );
        assert_eq!(
            default["result"]["structuredContent"]["schemaVersion"],
            "jacques-presentation-resolution/v1"
        );
        assert_eq!(default["result"]["structuredContent"]["modeId"], "light");
        assert_eq!(explicit["result"]["structuredContent"]["modeId"], "dark");
        let serialized = explicit.to_string();
        for forbidden in [
            "presentation-registry.yaml",
            "brand-snapshot.yaml",
            "jacques.yaml",
            "mcp-semantic-registry",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "resolution leaked {forbidden}"
            );
        }
        for arguments in [
            json!({}),
            json!({"surfaceId":"Web"}),
            json!({"surfaceId":"web", "mode":"Dark"}),
            json!({"surfaceId":"web", "path":"/tmp/no-io"}),
            json!({"surfaceId": 1}),
        ] {
            assert_eq!(
                tool(&server, "ui.presentation.resolve", &arguments)["error"]["code"],
                -32602
            );
        }
        assert_semantic_tool_refusal(&tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"missing"}),
        ));
        assert_semantic_tool_refusal(&tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web", "mode":"missing"}),
        ));
        fs::write(root.join("presentation-registry.yaml"), "drift").expect("drift fixture");
        assert_semantic_tool_refusal(&tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web"}),
        ));
        fs::remove_dir_all(root).expect("fixture cleanup");

        let (server, root) = semantic_resolution_server();
        let server = ready(server);
        fs::write(root.join("brand-snapshot.yaml"), "drift").expect("brand drift fixture");
        assert_semantic_tool_refusal(&tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web"}),
        ));
        fs::remove_dir_all(root).expect("brand fixture cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn semantic_resolution_refuses_workspace_root_replacement_without_leaking_paths() {
        let (server, root) = semantic_resolution_server();
        let server = ready(server);
        let replaced_root = root.with_file_name(format!(
            "{}-replaced",
            root.file_name()
                .and_then(std::ffi::OsStr::to_str)
                .expect("temporary root name")
        ));
        fs::rename(&root, &replaced_root).expect("move original root aside");
        fs::create_dir_all(&root).expect("replacement root");

        let response = tool(
            &server,
            "ui.presentation.resolve",
            &json!({"surfaceId":"web"}),
        );
        assert_eq!(response["error"]["code"], -32006);
        assert_eq!(
            response["error"]["data"]["reason"],
            "workspace-root-changed"
        );
        assert!(
            response["result"].is_null(),
            "refusal must not return values"
        );
        let serialized = response.to_string();
        for forbidden in [
            root.display().to_string(),
            replaced_root.display().to_string(),
        ] {
            assert!(
                !serialized.contains(&forbidden),
                "refusal leaked {forbidden}"
            );
        }
        fs::remove_dir_all(&root).expect("replacement cleanup");
        fs::remove_dir_all(&replaced_root).expect("original cleanup");
    }

    #[test]
    fn resources_are_deterministic_and_read_only() {
        let server = ready_server();
        let response = server
            .handle_value(&json!({"jsonrpc":"2.0", "id":1, "method":"resources/list", "params":{"cursor":"", "_meta":{}}}))
            .unwrap();
        assert_eq!(
            response["result"]["resources"][0]["uri"],
            RESOURCE_WORKSPACE
        );
        let read = json!({"jsonrpc":"2.0", "id":"read", "method":"resources/read", "params":{"uri":RESOURCE_PRESENTATION, "_meta":{}}});
        assert_eq!(
            server.handle_value(&read).unwrap()["result"]["contents"][0]["uri"],
            RESOURCE_PRESENTATION
        );
    }

    #[test]
    fn presentation_list_is_a_path_free_sanitized_summary() {
        let server = ready_server();
        let response = server
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": "ui.presentation.list", "arguments": {}}
            }))
            .expect("presentation list response");
        let data = &response["result"]["structuredContent"];
        assert!(data["path"].is_null());
        let serialized = data.to_string();
        for forbidden in ["values", "projections", "x-example-vendor"] {
            assert!(
                !serialized.contains(forbidden),
                "presentation list leaked {forbidden}"
            );
        }
        assert_eq!(data["modes"][0]["id"], "light");
        assert_eq!(data["variables"][0]["id"], "color.canvas");
    }

    #[test]
    fn rejects_mutation_and_paths() {
        let server = ready_server();
        let mutation = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":"ui.presentation.persist", "arguments":{}}});
        assert_eq!(
            server.handle_value(&mutation).unwrap()["error"]["code"],
            -32601
        );
        let path = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":"ui.inspect_workspace", "arguments":{"path":"/tmp"}}});
        assert_eq!(server.handle_value(&path).unwrap()["error"]["code"], -32602);
    }

    #[test]
    fn reviewed_registry_confirmation_is_strict_and_redacted() {
        let valid = json!({"confirmation": {
            "planId": "plan-1",
            "variableId": "color.canvas",
            "mode": "light",
            "beforeDigest": "before",
            "afterDigest": "after"
        }});
        let parsed = reviewed_registry_confirmation(&valid).expect("valid confirmation");
        assert_eq!(parsed.plan_id, "plan-1");
        for invalid in [
            json!({}),
            json!({"confirmation": {"planId": "plan-1"}}),
            json!({"confirmation": {"planId": "plan-1", "variableId": "color.canvas", "mode": "light", "beforeDigest": "before", "afterDigest": "after", "path": "/tmp"}}),
            json!({"confirmation": {"planId": "plan-1", "variableId": "color.canvas", "mode": "light", "beforeDigest": "before", "afterDigest": "after"}, "value": "#000"}),
        ] {
            assert_eq!(
                reviewed_registry_confirmation(&invalid).unwrap_err().code,
                -32602
            );
        }
        let summary = jacques_runtime::ReviewedPresentationRegistryChangeSummary {
            schema_version: "jacques-reviewed-presentation-registry-change/v1",
            plan_id: "plan-1".to_owned(),
            target_path: "presentation-registry.yaml".to_owned(),
            variable_id: "color.canvas".to_owned(),
            mode: "light".to_owned(),
            before_digest: "before".to_owned(),
            after_digest: "after".to_owned(),
            before_value: "#ffffff".to_owned(),
            after_value: "#000000".to_owned(),
            review_status: "accepted",
        };
        let redacted = reviewed_registry_summary_json(&summary);
        let serialized = redacted.to_string();
        for forbidden in [
            "targetPath",
            "beforeValue",
            "afterValue",
            "#ffffff",
            "#000000",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "summary leaked {forbidden}"
            );
        }
        assert_eq!(redacted["planId"], "plan-1");
    }

    #[test]
    fn reviewed_registry_capability_requires_exact_preview_and_withdraws_after_apply() {
        let (server, root) = reviewed_registry_server();
        let server = ready(server);
        let tools = server
            .handle_value(&request("tools/list"))
            .expect("tools list");
        assert!(
            tools["result"]["tools"]
                .to_string()
                .contains("ui.presentation.persist")
        );
        let resource = server
            .handle_value(&json!({"jsonrpc":"2.0", "id":2, "method":"resources/read", "params":{"uri":RESOURCE_REVIEWED_PRESENTATION_REGISTRY}}))
            .expect("reviewed resource");
        let summary = &resource["result"]["contents"][0]["text"];
        assert!(!summary.to_string().contains("presentation-registry.yaml"));
        assert!(!summary.to_string().contains("#fefefe"));
        let confirmation: Value =
            serde_json::from_str(summary.as_str().expect("summary text")).expect("summary JSON");
        let mismatched = tool(
            &server,
            "ui.presentation.persist",
            &json!({"confirmation": {
                "planId": confirmation["planId"], "variableId": confirmation["variableId"],
                "mode": confirmation["mode"], "beforeDigest": "wrong", "afterDigest": confirmation["afterDigest"]
            }}),
        );
        assert_eq!(mismatched["error"]["code"], -32005);
        assert_eq!(
            mismatched["error"]["data"]["reason"],
            "confirmation-refused"
        );
        assert!(
            fs::read_to_string(root.join("presentation-registry.yaml"))
                .expect("registry read")
                .contains("#ffffff")
        );

        let preview = tool(
            &server,
            "ui.presentation.preview",
            &json!({"kind":"set-variable", "variableId":"color.canvas", "value":"#fefefe"}),
        );
        assert!(preview["result"].is_object());
        let exact_confirmation = json!({
            "planId": confirmation["planId"],
            "variableId": confirmation["variableId"],
            "mode": confirmation["mode"],
            "beforeDigest": confirmation["beforeDigest"],
            "afterDigest": confirmation["afterDigest"],
        });
        let applied = tool(
            &server,
            "ui.presentation.persist",
            &json!({"confirmation": exact_confirmation}),
        );
        assert_eq!(applied["result"]["structuredContent"]["outcome"], "changed");
        assert_eq!(
            applied["result"]["structuredContent"]["restartRequired"],
            true
        );
        assert!(
            fs::read_to_string(root.join("presentation-registry.yaml"))
                .expect("registry read")
                .contains("#fefefe")
        );
        let after = server
            .handle_value(&request("tools/list"))
            .expect("tools after apply");
        assert!(
            !after["result"]["tools"]
                .to_string()
                .contains("ui.presentation.persist")
        );
        assert_eq!(
            tool(&server, "ui.presentation.persist", &json!({}))["error"]["code"],
            -32005
        );
        fs::remove_dir_all(root).expect("cleanup");
    }

    #[cfg(unix)]
    #[test]
    fn cohosted_validate_refuses_a_workspace_root_replaced_after_pinning() {
        let parent = std::env::temp_dir().join(format!(
            "jacques-mcp-replaced-root-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos()
        ));
        let root = parent.join("workspace");
        let moved_root = parent.join("original-workspace");
        fs::create_dir_all(&root).expect("temporary workspace");
        fs::write(
            root.join("jacques.yaml"),
            include_str!("../../../fixtures/minimal/jacques.yaml"),
        )
        .expect("temporary manifest");
        let (_, preview) = preview_server_with_session();
        let server = ready(Server::with_preview(
            &root,
            ReadOnlyWorkspace::open(&root).expect("temporary workspace pins"),
            preview,
        ));

        fs::rename(&root, &moved_root).expect("move original workspace away");
        fs::create_dir(&root).expect("replacement workspace");
        fs::write(root.join("jacques.yaml"), "id: replacement\n").expect("replacement manifest");

        let response = tool(&server, "ui.validate", &json!({}));
        assert_eq!(response["error"]["code"], -32000);
        assert_eq!(response["error"]["data"]["code"], "JACQUES-MCP-WORKSPACE");
        fs::remove_dir_all(&parent).expect("remove temporary workspace");
    }

    #[test]
    fn preview_tools_share_one_private_session_and_reject_unbounded_inputs() {
        let server = ready_preview_server();
        let list = server
            .handle_value(&request("tools/list"))
            .expect("tool list");
        let names = list["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect::<Vec<_>>();
        assert!(names.contains(&"ui.presentation.preview"));
        assert!(names.contains(&"ui.presentation.preview.get"));
        assert!(names.contains(&"ui.presentation.undo"));
        assert!(names.contains(&"ui.presentation.redo"));
        assert!(names.contains(&"ui.presentation.reset"));

        let initial = tool(&server, "ui.presentation.preview.get", &json!({}));
        assert_eq!(
            initial["result"]["structuredContent"]["resolvedValues"]["color.canvas"],
            json!("#ffffff")
        );
        let initial_json = initial["result"]["structuredContent"].to_string();
        for forbidden in [
            "access",
            "workspace",
            "worktree",
            "session",
            "revision",
            "path",
        ] {
            assert!(
                !initial_json.contains(forbidden),
                "preview leaked {forbidden}"
            );
        }

        let applied = tool(
            &server,
            "ui.presentation.preview",
            &json!({"kind": "set-variable", "variableId": "color.canvas", "value": "#000000"}),
        );
        assert_eq!(
            applied["result"]["structuredContent"]["after"]["resolvedValues"]["color.canvas"],
            json!("#000000")
        );
        assert_eq!(
            tool(&server, "ui.presentation.undo", &json!({}))["result"]["structuredContent"]["resolvedValues"]
                ["color.canvas"],
            json!("#ffffff")
        );
        assert_eq!(
            tool(&server, "ui.presentation.redo", &json!({}))["result"]["structuredContent"]["resolvedValues"]
                ["color.canvas"],
            json!("#000000")
        );
        assert_eq!(
            tool(&server, "ui.presentation.reset", &json!({}))["result"]["structuredContent"]["hasChanges"],
            json!(false)
        );

        let invalid = tool(
            &server,
            "ui.presentation.preview",
            &json!({"kind": "set-mode", "modeId": "dark", "path": "/tmp"}),
        );
        assert_eq!(invalid["error"]["code"], json!(-32602));
        assert_eq!(
            tool(&server, "ui.presentation.preview.get", &json!({}))["result"]["structuredContent"]
                ["hasChanges"],
            json!(false)
        );

        let refused = tool(
            &server,
            "ui.presentation.preview",
            &json!({"kind": "set-mode", "modeId": "not-declared"}),
        );
        assert_eq!(refused["error"]["code"], json!(-32004));
        assert_eq!(
            refused["error"]["data"]["code"],
            json!("JACQUES-MCP-PREVIEW")
        );
    }

    #[test]
    fn preview_resource_exists_only_with_the_daemon_owned_capability() {
        let standalone = ready_server();
        let standalone_resources = standalone
            .handle_value(&request("resources/list"))
            .expect("standalone resources");
        assert!(
            !standalone_resources["result"]["resources"]
                .to_string()
                .contains(RESOURCE_PRESENTATION_PREVIEW)
        );
        assert_eq!(
            tool(&standalone, "ui.presentation.preview.get", &json!({}))["error"]["code"],
            json!(-32601)
        );

        let shared = ready_preview_server();
        let resources = shared
            .handle_value(&request("resources/list"))
            .expect("shared resources");
        assert!(
            resources["result"]["resources"]
                .to_string()
                .contains(RESOURCE_PRESENTATION_PREVIEW)
        );
        let preview = shared
            .handle_value(&json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "resources/read",
                "params": {"uri": RESOURCE_PRESENTATION_PREVIEW}
            }))
            .expect("preview resource");
        assert_eq!(
            preview["result"]["contents"][0]["uri"],
            json!(RESOURCE_PRESENTATION_PREVIEW)
        );
        assert!(!preview.to_string().contains("private-session"));
    }

    #[test]
    fn closed_preview_is_not_advertised_and_refuses_stale_tool_calls() {
        let (server, preview) = preview_server_with_session();
        let server = ready(server);
        preview.close();

        let tools = server
            .handle_value(&request("tools/list"))
            .expect("tool list response");
        assert!(
            !tools["result"]["tools"]
                .to_string()
                .contains("ui.presentation.preview")
        );
        assert_eq!(
            tool(&server, "ui.presentation.preview.get", &json!({}))["error"]["code"],
            json!(-32004)
        );
    }

    #[test]
    fn rejects_invalid_protocol_and_suppresses_notifications() {
        assert_eq!(
            server().handle_line("not json").unwrap()["error"]["code"],
            -32700
        );
        assert_eq!(
            server()
                .handle_value(&json!({"jsonrpc":"1.0", "id":1, "method":"tools/list"}))
                .unwrap()["error"]["code"],
            -32600
        );
        assert!(
            server()
                .handle_value(&json!({"jsonrpc":"2.0", "method":"tools/list"}))
                .is_none()
        );
        assert_eq!(
            server()
                .handle_value(&json!({"jsonrpc":"1.0", "method":"tools/list"}))
                .unwrap()["error"]["code"],
            -32600
        );
        assert_eq!(
            server()
                .handle_value(&json!({"jsonrpc":"2.0", "id":null, "method":"ping"}))
                .unwrap()["error"]["code"],
            -32600
        );
        assert_eq!(
            server()
                .handle_value(&json!({"jsonrpc":"2.0", "id":1.5, "method":"ping"}))
                .unwrap()["error"]["code"],
            -32600
        );
    }

    #[test]
    fn idless_requests_do_not_advance_lifecycle_or_mutate_preview() {
        let server = preview_server();
        let initialize = initialize_request("2025-06-18");
        let mut idless_initialize = initialize.clone();
        idless_initialize
            .as_object_mut()
            .expect("request object")
            .remove("id");
        assert!(server.handle_value(&idless_initialize).is_none());
        assert!(server.handle_value(&initialize).unwrap()["result"].is_object());
        assert!(
            server
                .handle_value(&json!({"jsonrpc":"2.0", "method":"notifications/initialized"}))
                .is_none()
        );

        let idless_mutation = json!({
            "jsonrpc": "2.0",
            "method": "tools/call",
            "params": {
                "name": "ui.presentation.preview",
                "arguments": {"kind": "set-variable", "variableId": "color.canvas", "value": "#000000"}
            }
        });
        assert!(server.handle_value(&idless_mutation).is_none());
        assert_eq!(
            tool(&server, "ui.presentation.preview.get", &json!({}))["result"]["structuredContent"]
                ["resolvedValues"]["color.canvas"],
            json!("#ffffff")
        );
    }

    #[test]
    fn stdio_bounds_and_drains_oversized_frames_without_echoing_them() {
        let secret = "oversized-secret-must-not-be-echoed";
        let mut input = secret.repeat((MAX_STDIO_FRAME_BYTES / secret.len()) + 1);
        input.push('\n');
        input.push_str(r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#);
        input.push('\n');
        let mut output = Vec::new();

        serve_stdio_io(&server(), Cursor::new(input), &mut output).expect("stdio server succeeds");

        let output = String::from_utf8(output).expect("JSON output");
        assert!(!output.contains(secret));
        let responses: Vec<Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON-RPC response"))
            .collect();
        assert_eq!(responses.len(), 2);
        assert_eq!(responses[0]["id"], Value::Null);
        assert_eq!(responses[0]["error"]["code"], -32600);
        assert_eq!(responses[1]["id"], 7);
        assert_eq!(responses[1]["result"], json!({}));
    }

    #[test]
    fn accepts_generic_meta_and_reports_unissued_cursors() {
        let server = ready_server();
        let list = json!({"jsonrpc":"2.0", "id":1, "method":"tools/list", "params":{"cursor":"", "_meta":{}}});
        assert!(server.handle_value(&list).unwrap()["result"]["tools"].is_array());
        let cursor = json!({"jsonrpc":"2.0", "id":2, "method":"tools/list", "params":{"cursor":"unissued", "_meta":{}}});
        assert_eq!(
            server.handle_value(&cursor).unwrap()["error"]["code"],
            -32003
        );
        let ping = json!({"jsonrpc":"2.0", "id":3, "method":"ping", "params":{"_meta":{}}});
        assert_eq!(server.handle_value(&ping).unwrap()["result"], json!({}));
        let tool = json!({"jsonrpc":"2.0", "id":4, "method":"tools/call", "params":{"name":"ui.inspect_workspace", "arguments":{}, "_meta":{}}});
        assert!(server.handle_value(&tool).unwrap()["result"]["structuredContent"].is_object());
    }

    #[test]
    fn requires_negotiated_initialize_then_initialized_notification() {
        let server = server();
        assert_eq!(
            server.handle_value(&request("tools/list")).unwrap()["error"]["code"],
            -32002
        );
        assert_eq!(
            server.handle_value(&request("ping")).unwrap()["result"],
            json!({})
        );
        assert_eq!(
            server.handle_value(&request("initialize")).unwrap()["error"]["code"],
            -32602
        );
        let initialized = server
            .handle_value(&initialize_request("2024-11-05"))
            .unwrap();
        assert_eq!(initialized["result"]["protocolVersion"], "2025-06-18");
        assert_eq!(
            server.handle_value(&request("tools/list")).unwrap()["error"]["code"],
            -32002
        );
        assert!(
            server
                .handle_value(&json!({"jsonrpc":"2.0", "method":"notifications/initialized", "params":{"_meta":{}}}))
                .is_none()
        );
        assert!(server.handle_value(&request("tools/list")).unwrap()["result"]["tools"].is_array());
    }
}
