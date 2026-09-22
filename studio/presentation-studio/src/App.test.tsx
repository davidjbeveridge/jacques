import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";

const nonce = "a".repeat(64);
const payload = {
  schemaVersion: "jacques-studio-bootstrap/v1",
  preview: { activeMode: "light", activeProfile: "workstation", overrides: [], resolvedValues: { "color.action.primary": "#0a7f7a" }, canUndo: false, canRedo: false, hasChanges: false, diagnostics: { diagnostics: [] } },
  registry: { id: "test-system", version: "0.1.0", modes: [{ id: "light" }, { id: "dark" }] }, profiles: ["workstation", "compact"], variables: [{ id: "color.action.primary", type: "color", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: [] }],
  presentationInspection: { schemaVersion: "jacques-presentation-inspection/v1", present: true, valid: true, registry: { id: "test-system", version: "0.1.0", defaultMode: "light", modes: [{ id: "light", extends: null }, { id: "dark", extends: null }] }, variables: [{ id: "color.action.primary", type: "color", editable: true, allowedModes: ["light", "dark"], allowedScopes: [], constraints: [], affects: [] }], resolvedDefaultValues: { "color.action.primary": "#0a7f7a" }, diagnostics: { diagnostics: [] } },
};
afterEach(() => { cleanup(); vi.unstubAllGlobals(); sessionStorage.clear(); history.replaceState(null, "", "/"); });

describe("Presentation Studio bridge", () => {
  it("filters and selects variables, then dispatches an allowed preview payload", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const variables = [
      { id: "color.action.primary", domain: "action", label: "Primary action", type: "color", editable: true, allowedModes: ["light"], allowedScopes: ["web"], constraints: [], affects: ["Button"] },
      { id: "layout.gap", domain: "layout", label: "Layout gap", type: "length", editable: true, allowedModes: ["light"], allowedScopes: ["web"], constraints: [{ kind: "minimum", value: 4 }, { kind: "maximum", value: 24 }, { kind: "step", value: 4 }, { kind: "unit", value: "px" }], affects: ["Stack"] },
    ];
    const bootstrap = JSON.parse(JSON.stringify(payload));
    bootstrap.variables = variables; bootstrap.presentationInspection.variables = variables;
    bootstrap.preview.resolvedValues = { "color.action.primary": "#0a7f7a", "layout.gap": "8px" };
    bootstrap.presentationInspection.resolvedDefaultValues = bootstrap.preview.resolvedValues;
    const changed = { ...bootstrap.preview, resolvedValues: { ...bootstrap.preview.resolvedValues, "layout.gap": "12px" }, hasChanges: true, canUndo: true };
    const fetchMock = vi.fn().mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 })).mockResolvedValueOnce(new Response(JSON.stringify({ after: changed }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    await user.selectOptions(screen.getByRole("combobox", { name: "Filter variables by domain" }), "layout");
    await user.click(screen.getByRole("button", { name: /Layout gap/ }));
    const field = screen.getByRole("textbox", { name: "VALUE" }) as HTMLInputElement;
    expect(field.value).toBe("8px");
    await user.clear(field); await user.type(field, "12px"); fireEvent.blur(field);
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
    expect(JSON.parse(fetchMock.mock.calls[1][1].body)).toEqual({ kind: "set-variable", variable_id: "layout.gap", value: "12px" });
    expect(screen.getByText("Stack")).toBeTruthy(); expect(screen.getByText("web")).toBeTruthy();
  });

  it("normalizes documented legacy types for editors and clears the inspector when no filtered variable remains", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const variables = [
      { id: "layout.gap", domain: "layout", label: "Layout gap", type: "dimension", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [{ kind: "minimum", value: 4 }, { kind: "unit", value: "px" }], affects: [] },
      { id: "typography.body.family", domain: "typography", label: "Body family", type: "fontFamily", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [], affects: [] },
      { id: "typography.body.size", domain: "typography", label: "Body size", type: "fontSize", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [], affects: [] },
      { id: "future.value", domain: "environment", label: "Future value", type: "gradient", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [], affects: [] },
    ];
    const bootstrap = JSON.parse(JSON.stringify(payload)); bootstrap.variables = variables; bootstrap.presentationInspection.variables = variables;
    bootstrap.preview.resolvedValues = { "layout.gap": "8px", "typography.body.family": "Inter, sans-serif", "typography.body.size": "16px", "future.value": "x" };
    bootstrap.presentationInspection.resolvedDefaultValues = bootstrap.preview.resolvedValues;
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(bootstrap), { status: 200 })));
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");

    await user.click(screen.getByRole("button", { name: /Layout gap/ }));
    expect((screen.getByRole("textbox", { name: "VALUE" }) as HTMLInputElement).value).toBe("8px");
    await user.click(screen.getByRole("button", { name: /Body family/ }));
    expect((screen.getByRole("textbox", { name: "VALUE" }) as HTMLInputElement).value).toBe("Inter, sans-serif");
    await user.click(screen.getByRole("button", { name: /Body size/ }));
    expect(screen.getByRole("alert").textContent).toMatch(/fontSize variable kind/);
    await user.click(screen.getByRole("button", { name: /Future value/ }));
    expect(screen.getByRole("alert").textContent).toMatch(/gradient variable kind/);

    await user.type(screen.getByRole("textbox", { name: "Search variables" }), "no-match");
    await waitFor(() => expect(screen.getByText("No variables match this filter.")).toBeTruthy());
    expect(screen.getByRole("heading", { name: "No variable selected" })).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: "VALUE" })).toBeNull();
  });

  it("shows local constraint errors and refuses to edit locked or unknown variable kinds", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const variables = [
      { id: "layout.gap", domain: "layout", label: "Layout gap", type: "length", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [{ kind: "minimum", value: 4 }, { kind: "unit", value: "px" }], affects: [] },
      { id: "brand.locked", domain: "brand-mapping", label: "Locked brand", type: "boolean", editable: false, allowedModes: ["light"], allowedScopes: [], constraints: [], affects: [] },
      { id: "future.value", domain: "environment", label: "Future value", type: "gradient", editable: true, allowedModes: ["light"], allowedScopes: [], constraints: [], affects: [] },
    ];
    const bootstrap = JSON.parse(JSON.stringify(payload)); bootstrap.variables = variables; bootstrap.presentationInspection.variables = variables;
    bootstrap.preview.resolvedValues = { "layout.gap": "8px", "brand.locked": "true", "future.value": "x" }; bootstrap.presentationInspection.resolvedDefaultValues = bootstrap.preview.resolvedValues;
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(bootstrap), { status: 200 })));
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: /Layout gap/ }));
    const gap = screen.getByRole("textbox", { name: "VALUE" }); await user.clear(gap); await user.type(gap, "3px");
    expect(gap.getAttribute("aria-invalid")).toBe("true"); expect(screen.getByText("Use 4 or more.")).toBeTruthy();
    await user.click(screen.getByRole("button", { name: /Locked brand/ }));
    expect(screen.getByRole("combobox", { name: "VALUE" })).toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: /Future value/ }));
    expect(screen.getByRole("alert").textContent).toMatch(/gradient variable kind/);
  });

  it("uses the explicit demo only when requested", () => {
    history.replaceState(null, "", "/#jacques-demo=1");
    const fetchMock = vi.fn(); vi.stubGlobal("fetch", fetchMock);
    render(() => <App />);
    expect(screen.getByText("Local demo — changes affect this preview only.")).toBeTruthy();
    expect(fetchMock).not.toHaveBeenCalled();
    expect(location.hash).toBe("");
  });

  it("boots with the nonce header and removes it from the URL", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify(payload), { status: 200 })); vi.stubGlobal("fetch", fetchMock);
    render(() => <App />);
    await screen.findByText("test-system");
    expect(fetchMock).toHaveBeenCalledWith("/api/studio/bootstrap", expect.objectContaining({ headers: expect.objectContaining({ "X-JACQUES-Nonce": nonce }) }));
    expect(location.hash).toBe(""); expect(sessionStorage.getItem("jacques.studio.nonce")).toBe(nonce);
    expect(document.body.textContent).not.toContain(nonce);
  });

  it("rejects unsupported inspection domains and constraints", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    for (const mutation of [
      (invalid: any) => { invalid.presentationInspection.variables[0].domain = "unrecognized-domain"; },
      (invalid: any) => { invalid.presentationInspection.variables[0].constraints = [{ kind: "arbitrary", value: "unsupported" }]; },
    ]) {
      const invalid = JSON.parse(JSON.stringify(payload)); mutation(invalid);
      vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(invalid), { status: 200 })));
      render(() => <App />);
      await waitFor(() => expect(screen.getByRole("status").textContent).toMatch(/unsupported response/));
      cleanup();
      vi.unstubAllGlobals();
    }
  });

  it("keeps the last accepted state on a rejected apply", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const fetchMock = vi.fn().mockResolvedValueOnce(new Response(JSON.stringify(payload), { status: 200 })).mockResolvedValueOnce(new Response("refused", { status: 422 })); vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    const field = screen.getByRole("textbox", { name: "VALUE" }); await user.clear(field); await user.type(field, "#5b2c6f"); fireEvent.blur(field);
    await waitFor(() => expect(screen.getByRole("status").textContent).toMatch(/was refused/));
    expect((field as HTMLInputElement).value).toBe("#0a7f7a");
    expect(screen.getByText("No preview changes")).toBeTruthy();
  });

  it("clears an expired nonce without rendering it", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const fetchMock = vi.fn().mockResolvedValueOnce(new Response(JSON.stringify(payload), { status: 200 })).mockResolvedValueOnce(new Response("unauthorized", { status: 401 })); vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    const field = screen.getByRole("textbox", { name: "VALUE" }); await user.clear(field); await user.type(field, "#5b2c6f"); fireEvent.blur(field);
    await waitFor(() => expect(sessionStorage.getItem("jacques.studio.nonce")).toBeNull());
    expect(document.body.textContent).not.toContain(nonce);
  });

  it("clears an expired nonce when bootstrap is unauthorized", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response("unauthorized", { status: 401 })));
    render(() => <App />);
    await waitFor(() => expect(sessionStorage.getItem("jacques.studio.nonce")).toBeNull());
    expect(screen.getByRole("status").textContent).toMatch(/no longer authorized/);
    expect(document.body.textContent).not.toContain(nonce);
  });

  it("keeps explicit demo preview edits reversible", async () => {
    history.replaceState(null, "", "/#jacques-demo=1"); const user = userEvent.setup(); render(() => <App />);
    const field = screen.getByRole("textbox", { name: "VALUE" }); await user.clear(field); await user.type(field, "#5b2c6f"); fireEvent.blur(field);
    await user.click(screen.getByRole("button", { name: "Undo preview change" })); expect((field as HTMLInputElement).value).toBe("#0a7f7a");
    await user.click(screen.getByRole("button", { name: "Redo preview change" })); expect((field as HTMLInputElement).value).toBe("#5b2c6f");
    await user.click(screen.getByRole("button", { name: /Reset/ })); expect((field as HTMLInputElement).value).toBe("#0a7f7a");
  });

  it("closes the bridged review dialog with Escape", async () => {
    history.replaceState(null, "", "/#jacques-demo=1");
    const user = userEvent.setup(); render(() => <App />);
    const field = screen.getByRole("textbox", { name: "VALUE" }); await user.clear(field); await user.type(field, "#5b2c6f"); fireEvent.blur(field);
    const trigger = screen.getAllByRole("button", { name: /Review changes/ })[0]!;
    await user.click(trigger);
    expect(screen.getByRole("dialog", { name: /Preview change ready for review/ })).toBeTruthy();
    const returnToPreview = screen.getByRole("button", { name: "Return to preview" });
    await waitFor(() => expect(document.activeElement).toBe(returnToPreview));
    await user.keyboard("{Tab}");
    expect(document.activeElement).toBe(returnToPreview);
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog", { name: /Preview change ready for review/ })).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(trigger));
  });

  it("marks an invalid color semantically and clears it on Escape recovery", async () => {
    history.replaceState(null, "", "/#jacques-demo=1");
    const user = userEvent.setup(); render(() => <App />);
    const field = screen.getByRole("textbox", { name: "VALUE" }) as HTMLInputElement;
    await user.clear(field); await user.type(field, "not-a-color");
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByText("Use a six-digit hexadecimal color.")).toBeTruthy();
    await user.keyboard("{Escape}");
    expect(field.value).toBe("#0a7f7a");
    expect(field.getAttribute("aria-invalid")).toBeNull();
  });

  it("disables review until an accepted preview change exists", () => {
    history.replaceState(null, "", "/#jacques-demo=1"); render(() => <App />);
    for (const button of screen.getAllByRole("button", { name: /Review changes/ })) expect(button).toHaveProperty("disabled", true);
    expect(screen.queryByRole("dialog", { name: /Preview change ready for review/ })).toBeNull();
  });

  it("keeps demo review disabled for a selected mode and after returning to the opening mode", async () => {
    history.replaceState(null, "", "/#jacques-demo=1"); const user = userEvent.setup(); render(() => <App />);
    const reviewButton = () => screen.getAllByRole("button", { name: /Review changes/ })[0]!;
    await user.click(screen.getByRole("button", { name: "light" })); expect(reviewButton()).toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: "dark" })); expect(reviewButton()).not.toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: "light" })); expect(reviewButton()).toHaveProperty("disabled", true);
  });

  it("sends bounded mode, undo, redo, and reset operations", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const withHistory = { ...payload, preview: { ...payload.preview, canUndo: true, canRedo: true } };
    const fetchMock = vi.fn().mockResolvedValue(new Response(JSON.stringify(withHistory), { status: 200 })); vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "dark" })); await user.click(screen.getByRole("button", { name: "Undo preview change" })); await user.click(screen.getByRole("button", { name: "Redo preview change" })); await user.click(screen.getByRole("button", { name: /Reset/ }));
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(5));
    expect(fetchMock.mock.calls.slice(1).map(([url]) => url)).toEqual(["/api/preview/apply", "/api/preview/undo", "/api/preview/redo", "/api/preview/reset"]);
    expect(JSON.parse(fetchMock.mock.calls[1][1].body)).toEqual({ kind: "set-mode", mode_id: "dark" });
  });

  it("uses server-owned hasChanges to permit review after a bridged mode change", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const changed = { ...payload.preview, activeMode: "dark", hasChanges: true, canUndo: true };
    const fetchMock = vi.fn().mockResolvedValueOnce(new Response(JSON.stringify(payload), { status: 200 })).mockResolvedValueOnce(new Response(JSON.stringify({ after: changed }), { status: 200 })); vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "dark" }));
    await waitFor(() => expect(screen.getAllByRole("button", { name: /Review changes/ })[0]).not.toHaveProperty("disabled", true));
    await user.click(screen.getAllByRole("button", { name: /Review changes/ })[0]!);
    expect(screen.getByRole("dialog", { name: /Preview change ready for review/ })).toBeTruthy();
  });

  it("applies only an explicit launch-bound reviewed design confirmation", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedDesign = {
      schemaVersion: "jacques-reviewed-design-change/v1",
      planId: "sha256:reviewed-plan",
      targetPath: "DESIGN.md",
      beforeDigest: "sha256:before",
      afterDigest: "sha256:after",
      reviewStatus: "accepted",
    };
    const bootstrap = { ...payload, reviewedDesign };
    const applied = {
      schemaVersion: "jacques-reviewed-design-apply/v1",
      outcome: "changed",
      summary: reviewedDesign,
      restartRequired: true,
    };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(applied), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply reviewed change" }));
    expect(screen.getByRole("dialog", { name: /Replace DESIGN.md/ })).toBeTruthy();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("button", { name: "Replace DESIGN.md" }));
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
    expect(fetchMock.mock.calls[1][0]).toBe("/api/reviewed-design/apply");
    expect(JSON.parse(fetchMock.mock.calls[1][1].body)).toEqual({
      schemaVersion: "jacques-reviewed-design-apply/v1",
      confirmation: {
        planId: "sha256:reviewed-plan",
        targetPath: "DESIGN.md",
        beforeDigest: "sha256:before",
        afterDigest: "sha256:after",
      },
    });
    expect(screen.getByRole("status").textContent).toMatch(/Restart Studio/);
  });

  it("applies only an explicit accepted presentation registry source change", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1",
      planId: "sha256:registry-plan",
      targetPath: "presentation-registry.yaml",
      variableId: "color.action.primary",
      mode: "light",
      beforeDigest: "sha256:before-registry",
      afterDigest: "sha256:after-registry",
      beforeValue: "#0a7f7a",
      afterValue: "#5b2c6f",
      reviewStatus: "accepted",
    };
    const bootstrap = { ...payload, reviewedPresentationRegistry };
    const applied = {
      schemaVersion: "jacques-reviewed-presentation-registry-apply/v1",
      outcome: "changed",
      summary: reviewedPresentationRegistry,
      restartRequired: true,
    };
    const matching = {
      schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1",
      eligible: true,
    };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(matching), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(applied), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    expect(screen.getByRole("dialog", { name: /Apply color.action.primary in light/ })).toBeTruthy();
    expect(screen.getByText(/does not save a preview/)).toBeTruthy();
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(2));
    expect(fetchMock.mock.calls[1][0]).toBe("/api/reviewed-presentation-registry/preview-match");
    await user.click(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)!);
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(3));
    expect(fetchMock.mock.calls[2][0]).toBe("/api/reviewed-presentation-registry/apply");
    expect(JSON.parse(fetchMock.mock.calls[2][1].body)).toEqual({
      schemaVersion: "jacques-reviewed-presentation-registry-apply/v1",
      confirmation: {
        planId: "sha256:registry-plan",
        targetPath: "presentation-registry.yaml",
        variableId: "color.action.primary",
        mode: "light",
        beforeDigest: "sha256:before-registry",
        afterDigest: "sha256:after-registry",
      },
    });
    expect(screen.getByRole("status").textContent).toMatch(/Presentation registry source change applied/);
  });

  it("clears stale registry readiness after the daemon refuses source apply", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "light", beforeDigest: "sha256:before-registry", afterDigest: "sha256:after-registry", beforeValue: "#0a7f7a", afterValue: "#5b2c6f", reviewStatus: "accepted",
    };
    const matching = { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: true };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify({ ...payload, reviewedPresentationRegistry }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(matching), { status: 200 }))
      .mockResolvedValueOnce(new Response("refused", { status: 409 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    await screen.findByText("The current local preview exactly matches the accepted source change.");
    await user.click(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)!);
    await waitFor(() => expect(screen.getByRole("status").textContent).toMatch(/was refused/));
    expect(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)).toHaveProperty("disabled", true);
  });

  it("requires a fresh exact preview match and can preview the accepted value without writing source", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "dark", beforeDigest: "sha256:before-registry", afterDigest: "sha256:after-registry", beforeValue: "#0a7f7a", afterValue: "#5b2c6f", reviewStatus: "accepted",
    };
    const bootstrap = { ...payload, preview: { ...payload.preview, activeProfile: undefined }, reviewedPresentationRegistry };
    const ineligible = { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: false, reason: "preview-override-mismatch" };
    const eligible = { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: true };
    const changedMode = { ...payload.preview, activeMode: "dark", activeProfile: undefined, hasChanges: true, canUndo: true };
    const changedPreview = { ...changedMode, overrides: [{ modeId: "dark", variableId: "color.action.primary", value: "#5b2c6f" }], resolvedValues: { "color.action.primary": "#5b2c6f" } };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(ineligible), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ after: changedMode }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ after: changedPreview }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(eligible), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    await screen.findByText("Preview the accepted value before applying the source change.");
    expect(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)).toHaveProperty("disabled", true);
    await user.click(screen.getByRole("button", { name: "Preview accepted value" }));
    await waitFor(() => expect(fetchMock).toHaveBeenCalledTimes(5));
    expect(fetchMock.mock.calls.slice(2).map(([url]) => url)).toEqual(["/api/preview/apply", "/api/preview/apply", "/api/reviewed-presentation-registry/preview-match"]);
    expect(JSON.parse(fetchMock.mock.calls[2][1].body)).toEqual({ kind: "set-mode", mode_id: "dark" });
    expect(JSON.parse(fetchMock.mock.calls[3][1].body)).toEqual({ kind: "set-variable", variable_id: "color.action.primary", value: "#5b2c6f" });
    await screen.findByText("The current local preview exactly matches the accepted source change.");
    expect(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)).not.toHaveProperty("disabled", true);
    expect(fetchMock.mock.calls.map(([url]) => url)).not.toContain("/api/reviewed-presentation-registry/apply");
  });

  it("refreshes the snapshot when previewing an accepted value changes mode before the value is refused", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "dark", beforeDigest: "sha256:before-registry", afterDigest: "sha256:after-registry", beforeValue: "#0a7f7a", afterValue: "#5b2c6f", reviewStatus: "accepted",
    };
    const bootstrap = { ...payload, preview: { ...payload.preview, activeProfile: undefined }, reviewedPresentationRegistry };
    const ineligible = { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: false, reason: "preview-override-mismatch" };
    const changedMode = { ...bootstrap.preview, activeMode: "dark", hasChanges: true, canUndo: true };
    const refreshed = { ...bootstrap, preview: changedMode };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(ineligible), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ after: changedMode }), { status: 200 }))
      .mockResolvedValueOnce(new Response("refused", { status: 422 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(refreshed), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup(); render(() => <App />); await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    await screen.findByText("Preview the accepted value before applying the source change.");
    await user.click(screen.getByRole("button", { name: "Preview accepted value" }));
    await screen.findByText(/Studio refreshed the local preview/);
    expect(fetchMock.mock.calls.map(([url]) => url)).toEqual([
      "/api/studio/bootstrap", "/api/reviewed-presentation-registry/preview-match", "/api/preview/apply", "/api/preview/apply", "/api/studio/bootstrap",
    ]);
    expect(screen.getByRole("button", { name: "dark" }).className).toMatch(/is-selected/);
  });

  it("does not overwrite unrelated preview state while preparing an accepted source change", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "light", beforeDigest: "sha256:before-registry", afterDigest: "sha256:after-registry", beforeValue: "#0a7f7a", afterValue: "#5b2c6f", reviewStatus: "accepted",
    };
    const bootstrap = { ...payload, reviewedPresentationRegistry };
    const ineligible = { schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: false, reason: "preview-profile-active" };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify(bootstrap), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify(ineligible), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    await screen.findByText("Clear the preview profile or reset it, then preview the accepted value.");
    await user.click(screen.getByRole("button", { name: "Preview accepted value" }));
    expect(screen.getByRole("status").textContent).toMatch(/reset unrelated changes/);
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it("rejects a malformed registry preview-match response", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const reviewedPresentationRegistry = {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "light", beforeDigest: "sha256:before-registry", afterDigest: "sha256:after-registry", beforeValue: "#0a7f7a", afterValue: "#5b2c6f", reviewStatus: "accepted",
    };
    const fetchMock = vi.fn()
      .mockResolvedValueOnce(new Response(JSON.stringify({ ...payload, reviewedPresentationRegistry }), { status: 200 }))
      .mockResolvedValueOnce(new Response(JSON.stringify({ schemaVersion: "jacques-reviewed-presentation-registry-preview-match/v1", eligible: true, reason: "preview-mode-mismatch" }), { status: 200 }));
    vi.stubGlobal("fetch", fetchMock);
    const user = userEvent.setup();
    render(() => <App />);
    await screen.findByText("test-system");
    await user.click(screen.getByRole("button", { name: "Apply registry source change" }));
    await waitFor(() => expect(screen.getByRole("status").textContent).toMatch(/unsupported response/));
    expect(screen.getAllByRole("button", { name: "Apply registry source change" }).at(-1)).toHaveProperty("disabled", true);
  });

  it("rejects malformed accepted presentation registry metadata", async () => {
    history.replaceState(null, "", `/#jacques-nonce=${nonce}`);
    const invalid = { ...payload, reviewedPresentationRegistry: {
      schemaVersion: "jacques-reviewed-presentation-registry-change/v1", planId: "sha256:registry-plan", targetPath: "presentation-registry.yaml", variableId: "color.action.primary", mode: "light", beforeDigest: "sha256:before", afterDigest: "sha256:after", beforeValue: "#0a7f7a", reviewStatus: "accepted",
    } };
    vi.stubGlobal("fetch", vi.fn().mockResolvedValue(new Response(JSON.stringify(invalid), { status: 200 })));
    render(() => <App />);
    await waitFor(() => expect(screen.getByRole("status").textContent).toMatch(/unsupported response/));
  });
});
