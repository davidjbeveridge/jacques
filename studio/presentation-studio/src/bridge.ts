import type { PresentationConstraint, PresentationDomain, PresentationInspection, PresentationInspectionMode, PresentationInspectionRegistry, PresentationUnit, PreviewChange, PreviewSnapshot, ReviewedDesignChangeApplyResponse, ReviewedDesignChangeSummary, ReviewedPresentationRegistryChangeApplyResponse, ReviewedPresentationRegistryChangeSummary, ReviewedPresentationRegistryPreviewMatch, ReviewedPresentationRegistryPreviewMismatchReason, StudioBootstrap, StudioRegistry, StudioVariable } from "./types";

const NONCE_FRAGMENT = /^#jacques-nonce=([a-f0-9]{64})$/i;
const DEMO_FRAGMENT = /^#jacques-demo=1$/;
const SESSION_KEY = "jacques.studio.nonce";
const API = "/api";

export class StudioBridgeError extends Error {
  public constructor(public readonly status: number | null, message: string) {
    super(message);
    this.name = "StudioBridgeError";
  }
}

function object(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : null;
}
function text(value: unknown): string | null { return typeof value === "string" ? value : null; }
function bool(value: unknown): boolean | null { return typeof value === "boolean" ? value : null; }
function number(value: unknown): number | null { return typeof value === "number" && Number.isFinite(value) ? value : null; }
function stringArray(value: unknown): string[] | null { return Array.isArray(value) && value.every((item) => typeof item === "string") ? [...value] : null; }
function exactKeys(value: Record<string, unknown>, keys: string[]): boolean { return Object.keys(value).length === keys.length && keys.every((key) => key in value); }

const DOMAINS = new Set<PresentationDomain>([
  "brand-mapping", "canvas", "surface", "text", "typography", "layout", "action", "control", "field", "navigation", "panel", "table", "status", "overlay", "motion", "focus", "data-visualization", "environment",
]);
const UNITS = new Set(["px", "rem", "em", "percent", "ms", "s", "deg"]);
const REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MISMATCH_REASONS = new Set<ReviewedPresentationRegistryPreviewMismatchReason>([
  "review-not-accepted", "preview-mode-mismatch", "preview-profile-active", "preview-override-count-mismatch", "preview-override-mismatch", "preview-resolution-mismatch",
]);

function domain(value: unknown): PresentationDomain | null {
  return typeof value === "string" && DOMAINS.has(value as PresentationDomain) ? value as PresentationDomain : null;
}

function decodeConstraint(value: unknown): PresentationConstraint | null {
  const input = object(value); const kind = input && text(input.kind);
  if (!input || !kind) return null;
  const numeric = (expected: "minimum" | "maximum" | "step") => exactKeys(input, ["kind", "value"]) && kind === expected && number(input.value) !== null ? { kind: expected, value: number(input.value)! } : null;
  switch (kind) {
    case "minimum": return numeric("minimum");
    case "maximum": return numeric("maximum");
    case "step": return numeric("step");
    case "unit": {
      const value = text(input.value);
      return exactKeys(input, ["kind", "value"]) && value && UNITS.has(value) ? { kind, value: value as PresentationUnit } : null;
    }
    case "enum-values": {
      const values = stringArray(input.values);
      return exactKeys(input, ["kind", "values"]) && values ? { kind, values } : null;
    }
    case "references": {
      const ids = stringArray(input.ids);
      return exactKeys(input, ["kind", "ids"]) && ids ? { kind, ids } : null;
    }
    case "modes":
    case "profiles": {
      const allowed = stringArray(input.allowed);
      return exactKeys(input, ["kind", "allowed"]) && allowed ? { kind, allowed } : null;
    }
    case "contrast": {
      const foreground = text(input.foreground); const background = text(input.background); const minimumRatio = number(input.minimumRatio);
      return exactKeys(input, ["kind", "foreground", "background", "minimumRatio"]) && foreground && background && minimumRatio !== null ? { kind, foreground, background, minimumRatio } : null;
    }
    default: return null;
  }
}

function decodeSnapshot(value: unknown): PreviewSnapshot | null {
  const input = object(value); if (!input) return null;
  const activeMode = text(input.activeMode); const canUndo = bool(input.canUndo); const canRedo = bool(input.canRedo); const hasChanges = bool(input.hasChanges);
  const resolvedValues = object(input.resolvedValues);
  if (!activeMode || canUndo === null || canRedo === null || hasChanges === null || !resolvedValues || !Object.values(resolvedValues).every((item) => typeof item === "string") || !("diagnostics" in input)) return null;
  const activeProfile = input.activeProfile === undefined ? undefined : text(input.activeProfile) ?? undefined;
  if (input.activeProfile !== undefined && activeProfile === undefined || !Array.isArray(input.overrides)) return null;
  const overrides = input.overrides.map((raw) => {
    const item = object(raw); const modeId = item && text(item.modeId); const variableId = item && text(item.variableId); const output = item && text(item.value);
    const profileId = item?.profileId === undefined ? undefined : text(item.profileId) ?? undefined;
    return modeId && variableId && output && (item?.profileId === undefined || profileId !== undefined) ? { modeId, variableId, value: output, ...(profileId ? { profileId } : {}) } : null;
  });
  return overrides.every(Boolean) ? { activeMode, ...(activeProfile ? { activeProfile } : {}), overrides: overrides as PreviewSnapshot["overrides"], resolvedValues: resolvedValues as Record<string, string>, canUndo, canRedo, hasChanges, diagnostics: input.diagnostics } : null;
}

function decodeRegistry(value: unknown): StudioRegistry | null {
  const input = object(value); if (!input) return null;
  const id = text(input.id); const version = text(input.version);
  if (!id || !version || !Array.isArray(input.modes)) return null;
  const modes = input.modes.map((raw) => {
    const item = object(raw); const modeId = item && text(item.id); const extendsId = item?.extends === undefined ? undefined : text(item.extends) ?? undefined;
    return modeId && (item?.extends === undefined || extendsId !== undefined) ? { id: modeId, ...(extendsId ? { extends: extendsId } : {}) } : null;
  });
  return modes.every(Boolean) ? { id, version, modes: modes as StudioRegistry["modes"] } : null;
}
function decodeVariables(value: unknown): StudioVariable[] | null {
  if (!Array.isArray(value)) return null;
  const variables = value.map((raw): StudioVariable | null => {
    const item = object(raw); if (!item) return null;
    const variableId = text(item.id); const type = text(item.type); const editable = bool(item.editable);
    const allowedModes = stringArray(item.allowedModes); const allowedScopes = stringArray(item.allowedScopes); const affects = stringArray(item.affects);
    const constraints = Array.isArray(item.constraints) ? item.constraints.map(decodeConstraint) : null;
    const optionalText = (key: "label" | "description") => item[key] === undefined ? undefined : text(item[key]) ?? null;
    const variableDomain = item.domain === undefined ? undefined : domain(item.domain);
    const label = optionalText("label"); const description = optionalText("description");
    if (!variableId || !type || editable === null || !allowedModes || !allowedScopes || !affects || !constraints || !constraints.every(Boolean) || variableDomain === null || label === null || description === null) return null;
    return { id: variableId, type, editable, allowedModes, allowedScopes, constraints: constraints as PresentationConstraint[], affects, ...(variableDomain ? { domain: variableDomain } : {}), ...(label ? { label } : {}), ...(description ? { description } : {}) };
  });
  return variables.every(Boolean) ? variables as StudioVariable[] : null;
}

function decodeInspectionRegistry(value: unknown): PresentationInspectionRegistry | null {
  const input = object(value); if (!input) return null;
  const id = text(input.id); const version = text(input.version); const defaultMode = text(input.defaultMode);
  if (!id || !version || !defaultMode || !Array.isArray(input.modes)) return null;
  const modes = input.modes.map((raw): PresentationInspectionMode | null => {
    const item = object(raw); const modeId = item && text(item.id);
    const extendsId = item?.extends === null ? null : item?.extends === undefined ? undefined : text(item.extends) ?? undefined;
    return modeId && (item?.extends === null || item?.extends === undefined || extendsId !== undefined) ? { id: modeId, extends: extendsId ?? null } : null;
  });
  return modes.every(Boolean) ? { id, version, defaultMode, modes: modes as PresentationInspectionMode[] } : null;
}

function decodeInspection(value: unknown): PresentationInspection | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const present = bool(input.present); const valid = bool(input.valid);
  const registry = input.registry === null ? null : decodeInspectionRegistry(input.registry);
  const variables = decodeVariables(input.variables);
  const resolvedDefaultValues = object(input.resolvedDefaultValues);
  if (schemaVersion !== "jacques-presentation-inspection/v1" || present === null || valid === null || (input.registry !== null && !registry) || !variables || !resolvedDefaultValues || !Object.values(resolvedDefaultValues).every((item) => typeof item === "string") || !("diagnostics" in input)) return null;
  return { schemaVersion, present, valid, registry, variables, resolvedDefaultValues: resolvedDefaultValues as Record<string, string>, diagnostics: input.diagnostics };
}

function decodeReviewedDesignSummary(value: unknown): ReviewedDesignChangeSummary | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const planId = text(input.planId); const targetPath = text(input.targetPath); const beforeDigest = text(input.beforeDigest); const afterDigest = text(input.afterDigest); const reviewStatus = text(input.reviewStatus);
  if (schemaVersion !== "jacques-reviewed-design-change/v1" || !planId || !targetPath || !beforeDigest || !afterDigest || reviewStatus !== "accepted") return null;
  return { schemaVersion, planId, targetPath, beforeDigest, afterDigest, reviewStatus };
}

function decodeReviewedDesignApplyResponse(value: unknown): ReviewedDesignChangeApplyResponse | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const outcome = text(input.outcome); const summary = decodeReviewedDesignSummary(input.summary); const restartRequired = bool(input.restartRequired);
  const reason = input.reason === undefined ? undefined : text(input.reason) ?? null;
  if (schemaVersion !== "jacques-reviewed-design-apply/v1" || !summary || restartRequired === null || reason === null || !["changed", "unchanged", "changed-unverified", "refused"].includes(outcome ?? "")) return null;
  return { schemaVersion, outcome: outcome as ReviewedDesignChangeApplyResponse["outcome"], summary, restartRequired, ...(reason ? { reason } : {}) };
}

function decodeReviewedPresentationRegistrySummary(value: unknown): ReviewedPresentationRegistryChangeSummary | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const planId = text(input.planId); const targetPath = text(input.targetPath); const variableId = text(input.variableId); const mode = text(input.mode); const beforeDigest = text(input.beforeDigest); const afterDigest = text(input.afterDigest); const beforeValue = text(input.beforeValue); const afterValue = text(input.afterValue); const reviewStatus = text(input.reviewStatus);
  if (!exactKeys(input, ["schemaVersion", "planId", "targetPath", "variableId", "mode", "beforeDigest", "afterDigest", "beforeValue", "afterValue", "reviewStatus"]) || schemaVersion !== "jacques-reviewed-presentation-registry-change/v1" || !planId || !targetPath || !variableId || !mode || !beforeDigest || !afterDigest || !beforeValue || !afterValue || reviewStatus !== "accepted") return null;
  return { schemaVersion, planId, targetPath, variableId, mode, beforeDigest, afterDigest, beforeValue, afterValue, reviewStatus };
}

function decodeReviewedPresentationRegistryApplyResponse(value: unknown): ReviewedPresentationRegistryChangeApplyResponse | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const outcome = text(input.outcome); const summary = decodeReviewedPresentationRegistrySummary(input.summary); const restartRequired = bool(input.restartRequired);
  const reason = input.reason === undefined ? undefined : text(input.reason) ?? null;
  const allowedKeys = input.reason === undefined ? ["schemaVersion", "outcome", "summary", "restartRequired"] : ["schemaVersion", "outcome", "summary", "restartRequired", "reason"];
  if (!exactKeys(input, allowedKeys) || schemaVersion !== "jacques-reviewed-presentation-registry-apply/v1" || !summary || restartRequired === null || reason === null || !["changed", "unchanged", "changed-unverified", "refused"].includes(outcome ?? "")) return null;
  return { schemaVersion, outcome: outcome as ReviewedPresentationRegistryChangeApplyResponse["outcome"], summary, restartRequired, ...(reason ? { reason } : {}) };
}

function decodeReviewedPresentationRegistryPreviewMatch(value: unknown): ReviewedPresentationRegistryPreviewMatch | null {
  const input = object(value); if (!input) return null;
  const schemaVersion = text(input.schemaVersion); const eligible = bool(input.eligible);
  const reason = input.reason === undefined ? undefined : text(input.reason) ?? null;
  if (schemaVersion !== "jacques-reviewed-presentation-registry-preview-match/v1" || eligible === null || reason === null) return null;
  if (eligible) return exactKeys(input, ["schemaVersion", "eligible"]) ? { schemaVersion, eligible: true } : null;
  if (!exactKeys(input, ["schemaVersion", "eligible", "reason"]) || !reason || !REVIEWED_PRESENTATION_REGISTRY_PREVIEW_MISMATCH_REASONS.has(reason as ReviewedPresentationRegistryPreviewMismatchReason)) return null;
  return { schemaVersion, eligible: false, reason: reason as ReviewedPresentationRegistryPreviewMismatchReason };
}

export function decodeBootstrap(value: unknown): StudioBootstrap {
  const input = object(value); const schemaVersion = input && text(input.schemaVersion);
  const preview = input && decodeSnapshot(input.preview); const registry = input && decodeRegistry(input.registry); const presentationInspection = input && decodeInspection(input.presentationInspection); const profiles = input && stringArray(input.profiles); const variables = input && decodeVariables(input.variables);
  const reviewedDesign = input?.reviewedDesign === undefined ? undefined : decodeReviewedDesignSummary(input.reviewedDesign);
  const reviewedPresentationRegistry = input?.reviewedPresentationRegistry === undefined ? undefined : decodeReviewedPresentationRegistrySummary(input.reviewedPresentationRegistry);
  if (schemaVersion !== "jacques-studio-bootstrap/v1" || !preview || !registry || !presentationInspection || !profiles || !variables || (input?.reviewedDesign !== undefined && !reviewedDesign) || (input?.reviewedPresentationRegistry !== undefined && !reviewedPresentationRegistry)) throw new StudioBridgeError(null, "The local preview service returned an unsupported response.");
  return { schemaVersion, preview, registry, presentationInspection, profiles, variables, ...(reviewedDesign ? { reviewedDesign } : {}), ...(reviewedPresentationRegistry ? { reviewedPresentationRegistry } : {}) };
}

export function consumeLaunchFragment(location: Location = window.location, storage: Storage = window.sessionStorage): { demo: boolean; nonce: boolean } {
  const hash = location.hash; const nonce = hash.match(NONCE_FRAGMENT)?.[1]; const demo = DEMO_FRAGMENT.test(hash);
  if (nonce) storage.setItem(SESSION_KEY, nonce);
  if (nonce || demo) history.replaceState(null, "", `${location.pathname}${location.search}`);
  return { demo, nonce: Boolean(nonce) };
}
export function explicitDemo(location: Location = window.location): boolean { return DEMO_FRAGMENT.test(location.hash); }

export class StudioBridge {
  public constructor(private readonly nonce: string) {}
  private async request(path: string, method: "GET" | "POST", body?: unknown): Promise<unknown> {
    let response: Response;
    try { response = await fetch(`${API}${path}`, { method, headers: { "X-JACQUES-Nonce": this.nonce, ...(body !== undefined ? { "Content-Type": "application/json" } : {}) }, ...(body !== undefined ? { body: JSON.stringify(body) } : {}) }); }
    catch { throw new StudioBridgeError(null, "The local preview service is unavailable. Your last accepted preview is still shown."); }
    if (!response.ok) {
      const reviewed = path.startsWith("/reviewed-design") || path.startsWith("/reviewed-presentation-registry");
      throw new StudioBridgeError(response.status, response.status === 401 ? "This preview session is no longer authorized. Your last accepted preview is still shown." : reviewed ? "The reviewed repository change was refused. No repository change was confirmed." : response.status === 409 ? "The preview session needs a Studio restart." : "The preview change was refused. Your last accepted preview is still shown.");
    }
    try { return await response.json(); } catch { throw new StudioBridgeError(response.status, "The local preview service returned an invalid response."); }
  }
  async bootstrap(): Promise<StudioBootstrap> { return decodeBootstrap(await this.request("/studio/bootstrap", "GET")); }
  async apply(change: PreviewChange): Promise<PreviewSnapshot> { return this.snapshot(await this.request("/preview/apply", "POST", wireChange(change)), true); }
  async undo(): Promise<PreviewSnapshot> { return this.snapshot(await this.request("/preview/undo", "POST")); }
  async redo(): Promise<PreviewSnapshot> { return this.snapshot(await this.request("/preview/redo", "POST")); }
  async reset(): Promise<PreviewSnapshot> { return this.snapshot(await this.request("/preview/reset", "POST")); }
  async applyReviewedDesign(summary: ReviewedDesignChangeSummary): Promise<ReviewedDesignChangeApplyResponse> {
    const value = await this.request("/reviewed-design/apply", "POST", {
      schemaVersion: "jacques-reviewed-design-apply/v1",
      confirmation: { planId: summary.planId, targetPath: summary.targetPath, beforeDigest: summary.beforeDigest, afterDigest: summary.afterDigest },
    });
    const response = decodeReviewedDesignApplyResponse(value);
    if (!response) throw new StudioBridgeError(null, "The local preview service returned an unsupported response.");
    return response;
  }
  async applyReviewedPresentationRegistry(summary: ReviewedPresentationRegistryChangeSummary): Promise<ReviewedPresentationRegistryChangeApplyResponse> {
    const value = await this.request("/reviewed-presentation-registry/apply", "POST", {
      schemaVersion: "jacques-reviewed-presentation-registry-apply/v1",
      confirmation: { planId: summary.planId, targetPath: summary.targetPath, variableId: summary.variableId, mode: summary.mode, beforeDigest: summary.beforeDigest, afterDigest: summary.afterDigest },
    });
    const response = decodeReviewedPresentationRegistryApplyResponse(value);
    if (!response) throw new StudioBridgeError(null, "The local preview service returned an unsupported response.");
    return response;
  }
  async reviewedPresentationRegistryPreviewMatch(): Promise<ReviewedPresentationRegistryPreviewMatch> {
    const response = decodeReviewedPresentationRegistryPreviewMatch(await this.request("/reviewed-presentation-registry/preview-match", "GET"));
    if (!response) throw new StudioBridgeError(null, "The local preview service returned an unsupported response.");
    return response;
  }
  private snapshot(value: unknown, changeSet = false): PreviewSnapshot {
    const direct = decodeSnapshot(value); const wrapper = object(value); const fromChange = wrapper && decodeSnapshot(wrapper.after);
    if ((changeSet && !fromChange) || (!changeSet && !direct)) throw new StudioBridgeError(null, "The local preview service returned an unsupported response.");
    return changeSet ? fromChange! : direct!;
  }
}

function wireChange(change: PreviewChange): Record<string, string | undefined> {
  switch (change.kind) {
    case "set-variable": return { kind: change.kind, variable_id: change.variableId, value: change.value };
    case "set-mode": return { kind: change.kind, mode_id: change.modeId };
    case "set-profile": return { kind: change.kind, profile_id: change.profileId };
  }
}
export function bridgeFromSession(storage: Storage = window.sessionStorage): StudioBridge | null {
  const nonce = storage.getItem(SESSION_KEY); return nonce && /^[a-f0-9]{64}$/i.test(nonce) ? new StudioBridge(nonce) : null;
}
