import type { StudioBootstrap } from "./types";

/** Explicit local-only demo, selected only by #jacques-demo=1. */
export const demoBootstrap: StudioBootstrap = {
  schemaVersion: "jacques-studio-bootstrap/v1",
  preview: { activeMode: "light", activeProfile: "workstation", overrides: [], resolvedValues: { "color.action.primary": "#0a7f7a", "layout.gap": "8px", "typography.body.family": "Inter, sans-serif", "control.density": "comfortable" }, canUndo: false, canRedo: false, hasChanges: false, diagnostics: { diagnostics: [] } },
  registry: { id: "demo-jacques", version: "0.1.0", modes: [{ id: "light" }, { id: "dark" }] },
  presentationInspection: { schemaVersion: "jacques-presentation-inspection/v1", present: true, valid: true, registry: { id: "demo-jacques", version: "0.1.0", defaultMode: "light", modes: [{ id: "light", extends: null }, { id: "dark", extends: null }] }, variables: [
    { id: "color.action.primary", type: "color", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: [] },
    { id: "layout.gap", type: "dimension", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [{ kind: "minimum", value: 4 }, { kind: "maximum", value: 32 }, { kind: "step", value: 4 }, { kind: "unit", value: "px" }], affects: [] },
    { id: "typography.body.family", type: "fontFamily", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: [] },
    { id: "control.density", type: "enum", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [{ kind: "enum-values", values: ["comfortable", "compact"] }], affects: [] },
  ], resolvedDefaultValues: { "color.action.primary": "#0a7f7a", "layout.gap": "8px", "typography.body.family": "Inter, sans-serif", "control.density": "comfortable" }, diagnostics: { diagnostics: [] } },
  profiles: ["workstation", "compact"],
  variables: [
    { id: "color.action.primary", domain: "action", label: "Primary action", description: "Primary action color for buttons and key interactive elements.", type: "color", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: ["Button", "Link", "IconButton"] },
    { id: "layout.gap", domain: "layout", label: "Layout gap", description: "Shared spacing between adjacent layout elements.", type: "dimension", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [{ kind: "minimum", value: 4 }, { kind: "maximum", value: 32 }, { kind: "step", value: 4 }, { kind: "unit", value: "px" }], affects: ["Stack", "Grid"] },
    { id: "typography.body.family", domain: "typography", label: "Body font family", description: "Font stack used for product body content.", type: "fontFamily", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: ["Body", "Field"] },
    { id: "control.density", domain: "control", label: "Control density", description: "Default spacing density for controls.", type: "enum", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [{ kind: "enum-values", values: ["comfortable", "compact"] }], affects: ["Button", "Field", "Menu"] },
  ],
};
