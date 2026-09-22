export interface PreviewOverride {
  modeId: string;
  profileId?: string;
  variableId: string;
  value: string;
}

export interface PreviewSnapshot {
  activeMode: string;
  activeProfile?: string;
  overrides: PreviewOverride[];
  resolvedValues: Record<string, string>;
  canUndo: boolean;
  canRedo: boolean;
  hasChanges: boolean;
  diagnostics: unknown;
}

export type PresentationDomain =
  | "brand-mapping" | "canvas" | "surface" | "text" | "typography" | "layout"
  | "action" | "control" | "field" | "navigation" | "panel" | "table"
  | "status" | "overlay" | "motion" | "focus" | "data-visualization" | "environment";

export type PresentationUnit = "px" | "rem" | "em" | "percent" | "ms" | "s" | "deg";

/** The finite, serialized constraint union owned by the Rust core. */
export type PresentationConstraint =
  | { kind: "minimum"; value: number }
  | { kind: "maximum"; value: number }
  | { kind: "step"; value: number }
  | { kind: "unit"; value: PresentationUnit }
  | { kind: "enum-values"; values: string[] }
  | { kind: "references"; ids: string[] }
  | { kind: "modes"; allowed: string[] }
  | { kind: "profiles"; allowed: string[] }
  | { kind: "contrast"; foreground: string; background: string; minimumRatio: number };

export interface StudioVariable {
  id: string;
  type: string;
  domain?: PresentationDomain;
  label?: string;
  description?: string;
  editable: boolean;
  allowedModes: string[];
  allowedScopes: string[];
  constraints: PresentationConstraint[];
  affects: string[];
}

export interface StudioRegistry {
  id: string;
  version: string;
  modes: Array<{ id: string; extends?: string }>;
}

/** The shared read-only semantic projection emitted by the Rust core. */
export interface PresentationInspectionMode {
  id: string;
  extends: string | null;
}

export interface PresentationInspectionRegistry {
  id: string;
  version: string;
  defaultMode: string;
  modes: PresentationInspectionMode[];
}

export interface PresentationInspectionVariable {
  id: string;
  type: string;
  domain?: PresentationDomain;
  label?: string;
  description?: string;
  editable: boolean;
  allowedModes: string[];
  allowedScopes: string[];
  constraints: PresentationConstraint[];
  affects: string[];
}

export interface PresentationInspection {
  schemaVersion: "jacques-presentation-inspection/v1";
  present: boolean;
  valid: boolean;
  registry: PresentationInspectionRegistry | null;
  variables: PresentationInspectionVariable[];
  resolvedDefaultValues: Record<string, string>;
  diagnostics: unknown;
}

/** Content-free metadata for one daemon-launch-bound reviewed DESIGN.md replacement. */
export interface ReviewedDesignChangeSummary {
  schemaVersion: "jacques-reviewed-design-change/v1";
  planId: string;
  targetPath: string;
  beforeDigest: string;
  afterDigest: string;
  reviewStatus: "accepted";
}

export type ReviewedDesignChangeApplyOutcome = "changed" | "unchanged" | "changed-unverified" | "refused";

/** Safe result from applying a reviewed design replacement; it never contains proposed bytes. */
export interface ReviewedDesignChangeApplyResponse {
  schemaVersion: "jacques-reviewed-design-apply/v1";
  outcome: ReviewedDesignChangeApplyOutcome;
  summary: ReviewedDesignChangeSummary;
  restartRequired: boolean;
  reason?: string;
}

/** Content-free metadata for one daemon-launch-bound accepted registry value change. */
export interface ReviewedPresentationRegistryChangeSummary {
  schemaVersion: "jacques-reviewed-presentation-registry-change/v1";
  planId: string;
  targetPath: string;
  variableId: string;
  mode: string;
  beforeDigest: string;
  afterDigest: string;
  beforeValue: string;
  afterValue: string;
  reviewStatus: "accepted";
}

/** Safe result from applying one accepted registry value change. */
export interface ReviewedPresentationRegistryChangeApplyResponse {
  schemaVersion: "jacques-reviewed-presentation-registry-apply/v1";
  outcome: ReviewedDesignChangeApplyOutcome;
  summary: ReviewedPresentationRegistryChangeSummary;
  restartRequired: boolean;
  reason?: string;
}

export type ReviewedPresentationRegistryPreviewMismatchReason =
  | "review-not-accepted"
  | "preview-mode-mismatch"
  | "preview-profile-active"
  | "preview-override-count-mismatch"
  | "preview-override-mismatch"
  | "preview-resolution-mismatch";

/** Whether the current local preview is exactly the accepted registry change. */
export type ReviewedPresentationRegistryPreviewMatch =
  | { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1"; eligible: true }
  | { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1"; eligible: false; reason: ReviewedPresentationRegistryPreviewMismatchReason };

export interface StudioBootstrap {
  schemaVersion: "jacques-studio-bootstrap/v1";
  preview: PreviewSnapshot;
  registry: StudioRegistry;
  presentationInspection: PresentationInspection;
  profiles: string[];
  variables: StudioVariable[];
  reviewedDesign?: ReviewedDesignChangeSummary;
  reviewedPresentationRegistry?: ReviewedPresentationRegistryChangeSummary;
}

export type PreviewChange =
  | { kind: "set-variable"; variableId: string; value: string }
  | { kind: "set-mode"; modeId: string }
  | { kind: "set-profile"; profileId?: string };
