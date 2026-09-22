import { For, Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";
import { StudioBridge, StudioBridgeError, bridgeFromSession, consumeLaunchFragment } from "./bridge";
import { demoBootstrap } from "./data";
import styles from "./styles.module.css";
import type { PresentationConstraint, PreviewChange, PreviewSnapshot, ReviewedDesignChangeApplyResponse, ReviewedPresentationRegistryChangeApplyResponse, ReviewedPresentationRegistryPreviewMatch, StudioBootstrap, StudioVariable } from "./types";

const HEX = /^#[0-9a-fA-F]{6}$/;
const EDITOR_KINDS = new Set(["color", "number", "length", "enum", "boolean", "duration", "font-family", "icon-role"]);
/** Legacy registry spellings accepted by the Rust core, normalized only for UI dispatch. */
const LEGACY_TYPE_ALIASES: Record<string, string> = {
  dimension: "length",
  fontFamily: "font-family",
  fontSize: "font-size",
  fontWeight: "font-weight",
  lineHeight: "line-height",
  iconRole: "icon-role",
};
const cx = (...names: Array<string | false | undefined>) => names.filter(Boolean).map((name) => styles[name as string]).join(" ");
const Icon = (props: { name: string }) => <span class={styles.icon} aria-hidden="true">{{ undo: "↶", redo: "↷", reset: "↺", caret: "⌄", check: "✓", arrow: "↗" }[props.name] ?? "•"}</span>;

function editorType(item: StudioVariable) { return LEGACY_TYPE_ALIASES[item.type] ?? item.type; }
function enumValues(item: StudioVariable) { return item.constraints.find((constraint) => constraint.kind === "enum-values")?.values ?? []; }
function numericConstraint(item: StudioVariable, kind: "minimum" | "maximum" | "step") { return item.constraints.find((constraint): constraint is Extract<PresentationConstraint, { kind: typeof kind }> => constraint.kind === kind)?.value; }
function unitConstraint(item: StudioVariable) { return item.constraints.find((constraint): constraint is Extract<PresentationConstraint, { kind: "unit" }> => constraint.kind === "unit")?.value; }
function numericValue(value: string) { return Number(value.replace(/[a-z%]+$/i, "")); }
function constraintError(item: StudioVariable | undefined, value: string): string | undefined {
  if (!item) return "Select a variable.";
  const type = editorType(item);
  if (!EDITOR_KINDS.has(type)) return `This Studio version cannot safely edit the ${item.type} variable kind.`;
  if (type === "color" && !HEX.test(value)) return "Use a six-digit hexadecimal color.";
  if (type === "boolean" && value !== "true" && value !== "false") return "Choose true or false.";
  if ((type === "font-family" || type === "icon-role") && !value.trim()) return "A value is required.";
  const values = enumValues(item);
  if (values.length && !values.includes(value)) return `Choose one of: ${values.join(", ")}.`;
  if (type === "number" || type === "length" || type === "duration") {
    const unit = unitConstraint(item);
    if (unit && !value.endsWith(unit)) return `Use the ${unit} unit.`;
    const number = numericValue(value);
    if (!Number.isFinite(number)) return "Enter a finite number.";
    const minimum = numericConstraint(item, "minimum"); const maximum = numericConstraint(item, "maximum"); const step = numericConstraint(item, "step");
    if (minimum !== undefined && number < minimum) return `Use ${minimum} or more.`;
    if (maximum !== undefined && number > maximum) return `Use ${maximum} or less.`;
    if (step !== undefined && minimum !== undefined && Math.abs((number - minimum) / step - Math.round((number - minimum) / step)) > 1e-8) return `Use increments of ${step}.`;
  }
  return undefined;
}
function constraintLabel(constraint: PresentationConstraint) {
  switch (constraint.kind) {
    case "minimum": return `Minimum ${constraint.value}`;
    case "maximum": return `Maximum ${constraint.value}`;
    case "step": return `Step ${constraint.value}`;
    case "unit": return `Unit ${constraint.value}`;
    case "enum-values": return `Allowed values: ${constraint.values.join(", ")}`;
    case "references": return `References: ${constraint.ids.join(", ")}`;
    case "modes": return `Modes: ${constraint.allowed.join(", ")}`;
    case "profiles": return `Profiles: ${constraint.allowed.join(", ")}`;
    case "contrast": return `Contrast ${constraint.minimumRatio}:1 against ${constraint.background}`;
  }
}

function registryPreviewMatchMessage(match: ReviewedPresentationRegistryPreviewMatch): string {
  if (match.eligible) return "The current local preview exactly matches the accepted source change.";
  switch (match.reason) {
    case "review-not-accepted": return "This source plan is no longer accepted. Refresh Studio before applying it.";
    case "preview-mode-mismatch": return "Set the preview to the plan’s mode, then preview the accepted value.";
    case "preview-profile-active": return "Clear the preview profile or reset it, then preview the accepted value.";
    case "preview-override-count-mismatch": return "Reset unrelated preview changes, then preview the accepted value.";
    case "preview-override-mismatch":
    case "preview-resolution-mismatch": return "Preview the accepted value before applying the source change.";
    default: return "The current local preview does not exactly match the accepted source change.";
  }
}

export function App() {
  const [boot, setBoot] = createSignal<StudioBootstrap>();
  const [snapshot, setSnapshot] = createSignal<PreviewSnapshot>();
  const [bridge, setBridge] = createSignal<StudioBridge>();
  const [isDemo, setIsDemo] = createSignal(false);
  const [notice, setNotice] = createSignal("Connecting to local preview…");
  const [selected, setSelected] = createSignal("");
  const [search, setSearch] = createSignal("");
  const [domainFilter, setDomainFilter] = createSignal("all");
  const [draft, setDraft] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [review, setReview] = createSignal(false);
  const [repositoryReview, setRepositoryReview] = createSignal(false);
  const [repositoryBusy, setRepositoryBusy] = createSignal(false);
  const [repositoryResult, setRepositoryResult] = createSignal<ReviewedDesignChangeApplyResponse>();
  const [registryReview, setRegistryReview] = createSignal(false);
  const [registryBusy, setRegistryBusy] = createSignal(false);
  const [registryResult, setRegistryResult] = createSignal<ReviewedPresentationRegistryChangeApplyResponse>();
  const [registryPreviewMatch, setRegistryPreviewMatch] = createSignal<ReviewedPresentationRegistryPreviewMatch>();
  const [registryMatchBusy, setRegistryMatchBusy] = createSignal(false);
  const [demoUndo, setDemoUndo] = createSignal<PreviewSnapshot[]>([]);
  const [demoRedo, setDemoRedo] = createSignal<PreviewSnapshot[]>([]);
  let reviewDialog: HTMLElement | undefined;
  let returnToPreview: HTMLButtonElement | undefined;
  let reviewTrigger: HTMLButtonElement | undefined;
  let repositoryDialog: HTMLElement | undefined;
  let returnToRepository: HTMLButtonElement | undefined;
  let repositoryTrigger: HTMLButtonElement | undefined;
  let registryDialog: HTMLElement | undefined;
  let returnToRegistry: HTMLButtonElement | undefined;
  let registryTrigger: HTMLButtonElement | undefined;
  let registryMatchGeneration = 0;

  const registry = createMemo(() => boot()?.registry);
  const profiles = createMemo(() => boot()?.profiles ?? []);
  const domains = createMemo(() => [...new Set((boot()?.variables ?? []).flatMap((item) => item.domain ? [item.domain] : []))].sort());
  const filteredVariables = createMemo(() => {
    const query = search().trim().toLowerCase(); const domain = domainFilter();
    return (boot()?.variables ?? []).filter((item) => (domain === "all" || item.domain === domain)
      && (!query || [item.id, item.label, item.description, item.type, item.domain].filter(Boolean).join(" ").toLowerCase().includes(query)));
  });
  const variable = createMemo<StudioVariable | undefined>(() => filteredVariables().find((item) => item.id === selected()));
  const resolved = createMemo(() => variable() ? snapshot()?.resolvedValues[variable()!.id] ?? "" : "");
  const hasChanges = createMemo(() => snapshot()?.hasChanges === true);
  const draftError = createMemo(() => constraintError(variable(), draft()));
  const valid = createMemo(() => !draftError());
  const reviewedDesign = createMemo(() => isDemo() ? undefined : boot()?.reviewedDesign);
  const reviewedPresentationRegistry = createMemo(() => isDemo() ? undefined : boot()?.reviewedPresentationRegistry);
  const controlsBusy = createMemo(() => busy() || repositoryBusy() || registryBusy() || registryMatchBusy());
  const registryDialogBusy = createMemo(() => registryBusy() || registryMatchBusy());

  createEffect(() => {
    if (variable()) {
      setSelected(variable()!.id);
      setDraft(resolved());
    }
  });

  createEffect(() => {
    const visible = filteredVariables();
    if (!visible.some((item) => item.id === selected())) setSelected(visible[0]?.id ?? "");
  });

  const closeReview = () => {
    setReview(false);
    queueMicrotask(() => reviewTrigger?.focus());
  };

  const closeRepositoryReview = () => {
    setRepositoryReview(false);
    queueMicrotask(() => repositoryTrigger?.focus());
  };

  const closeRegistryReview = () => {
    setRegistryReview(false);
    queueMicrotask(() => registryTrigger?.focus());
  };

  const invalidateRegistryPreviewMatch = () => {
    registryMatchGeneration += 1;
    setRegistryPreviewMatch(undefined);
    setRegistryMatchBusy(false);
  };

  async function refreshRegistryPreviewMatch() {
    const client = bridge();
    if (!client || !reviewedPresentationRegistry()) return;
    const generation = ++registryMatchGeneration;
    setRegistryPreviewMatch(undefined);
    setRegistryMatchBusy(true);
    try {
      const match = await client.reviewedPresentationRegistryPreviewMatch();
      if (generation === registryMatchGeneration) setRegistryPreviewMatch(match);
    } catch (error) {
      if (generation === registryMatchGeneration) {
        if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
        setNotice(error instanceof StudioBridgeError ? error.message : "The local preview service is unavailable. Your last accepted preview is still shown.");
      }
    } finally {
      if (generation === registryMatchGeneration) setRegistryMatchBusy(false);
    }
  }

  createEffect(() => {
    if (!review()) return;

    queueMicrotask(() => returnToPreview?.focus());
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.preventDefault();
        closeReview();
        return;
      }
      if (event.key !== "Tab" || !reviewDialog) return;

      const focusable = Array.from(reviewDialog.querySelectorAll<HTMLElement>(
        "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
      ));
      if (!focusable.length) return;

      const first = focusable[0]!;
      const last = focusable.at(-1)!;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", close);
    onCleanup(() => window.removeEventListener("keydown", close));
  });

  createEffect(() => {
    if (!registryReview()) return;

    queueMicrotask(() => returnToRegistry?.focus());
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !registryDialogBusy()) {
        event.preventDefault();
        closeRegistryReview();
        return;
      }
      if (event.key !== "Tab" || !registryDialog) return;
      const focusable = Array.from(registryDialog.querySelectorAll<HTMLElement>(
        "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
      ));
      if (!focusable.length) return;
      const first = focusable[0]!;
      const last = focusable.at(-1)!;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", close);
    onCleanup(() => window.removeEventListener("keydown", close));
  });

  createEffect(() => {
    if (!repositoryReview()) return;

    queueMicrotask(() => returnToRepository?.focus());
    const close = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !repositoryBusy()) {
        event.preventDefault();
        closeRepositoryReview();
        return;
      }
      if (event.key !== "Tab" || !repositoryDialog) return;

      const focusable = Array.from(repositoryDialog.querySelectorAll<HTMLElement>(
        "button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])",
      ));
      if (!focusable.length) return;

      const first = focusable[0]!;
      const last = focusable.at(-1)!;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    window.addEventListener("keydown", close);
    onCleanup(() => window.removeEventListener("keydown", close));
  });

  onMount(async () => {
    const launch = consumeLaunchFragment();
    if (launch.demo) {
      setIsDemo(true);
      setBoot(demoBootstrap);
      setSnapshot(demoBootstrap.preview);
      setNotice("Local demo — changes affect this preview only.");
      return;
    }

    const client = bridgeFromSession();
    if (!client) {
      setNotice("No local preview session was provided. Start JACQUES or open an explicit demo.");
      return;
    }

    setBridge(client);
    try {
      const data = await client.bootstrap();
      setBoot(data);
      setSnapshot(data.preview);
      setNotice("Local preview session connected. Changes are nonpersistent.");
    } catch (error) {
      if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
      setNotice(error instanceof StudioBridgeError ? error.message : "The local preview service is unavailable.");
    }
  });

  function acceptDemo(next: PreviewSnapshot) {
    const current = snapshot();
    if (!current) return;
    const initial = demoBootstrap.preview;
    const changed = next.activeMode !== initial.activeMode
      || next.activeProfile !== initial.activeProfile
      || JSON.stringify(next.resolvedValues) !== JSON.stringify(initial.resolvedValues)
      || next.overrides.length !== initial.overrides.length;
    setDemoUndo((items) => [...items, current]);
    setDemoRedo([]);
    setSnapshot({ ...next, canUndo: true, canRedo: false, hasChanges: changed });
    setNotice("Local demo — changes affect this preview only.");
  }

  async function run(change: PreviewChange | "undo" | "redo" | "reset") {
    invalidateRegistryPreviewMatch();
    if (isDemo()) {
      const current = snapshot();
      if (!current) return;
      if (change === "undo") {
        const previous = demoUndo().at(-1);
        if (!previous) return;
        setDemoUndo((items) => items.slice(0, -1));
        setDemoRedo((items) => [current, ...items]);
        setSnapshot({ ...previous, canUndo: demoUndo().length > 1, canRedo: true });
        setDraft(variable() ? previous.resolvedValues[variable()!.id] ?? "" : "");
        return;
      }
      if (change === "redo") {
        const next = demoRedo()[0];
        if (!next) return;
        setDemoRedo((items) => items.slice(1));
        setDemoUndo((items) => [...items, current]);
        setSnapshot({ ...next, canUndo: true, canRedo: demoRedo().length > 1 });
        setDraft(variable() ? next.resolvedValues[variable()!.id] ?? "" : "");
        return;
      }
      if (change === "reset") {
        setDemoUndo([]);
        setDemoRedo([]);
        setSnapshot(demoBootstrap.preview);
        setDraft(demoBootstrap.preview.resolvedValues[selected()] ?? "");
        return;
      }
      const next = change.kind === "set-variable"
        ? {
          ...current,
          resolvedValues: { ...current.resolvedValues, [change.variableId]: change.value },
          overrides: [...current.overrides, { modeId: current.activeMode, ...(current.activeProfile ? { profileId: current.activeProfile } : {}), variableId: change.variableId, value: change.value }],
        }
        : change.kind === "set-mode"
          ? { ...current, activeMode: change.modeId }
          : { ...current, ...(change.profileId ? { activeProfile: change.profileId } : {}) };
      acceptDemo(next);
      return;
    }

    const client = bridge();
    if (!client || controlsBusy()) return;
    setBusy(true);
    setNotice("Updating local preview…");
    try {
      const next = change === "undo"
        ? await client.undo()
        : change === "redo"
          ? await client.redo()
          : change === "reset"
            ? await client.reset()
            : await client.apply(change);
      setSnapshot(next);
      setDraft(variable() ? next.resolvedValues[variable()!.id] ?? "" : "");
      setNotice("Local preview updated. Changes are nonpersistent.");
    } catch (error) {
      setDraft(resolved());
      if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
      setNotice(error instanceof StudioBridgeError ? error.message : "The local preview service is unavailable. Your last accepted preview is still shown.");
    } finally {
      setBusy(false);
    }
  }

  const apply = () => {
    const item = variable();
    if (item && item.editable && valid() && draft() !== resolved()) void run({ kind: "set-variable", variableId: item.id, value: draft() });
  };

  const inputProps = () => ({
    id: "value", "aria-describedby": "value-help", "aria-invalid": valid() ? undefined : "true" as const,
    value: draft(), disabled: !variable()?.editable || controlsBusy(),
    onInput: (event: InputEvent & { currentTarget: HTMLInputElement | HTMLSelectElement }) => setDraft(event.currentTarget.value),
    onBlur: apply,
    onKeyDown: (event: KeyboardEvent & { currentTarget: HTMLElement }) => {
      if (event.key === "Enter") event.currentTarget.blur();
      if (event.key === "Escape") { setDraft(resolved()); event.currentTarget.blur(); }
    },
  });

  const openReview = (event: MouseEvent) => {
    if (snapshot() && hasChanges()) {
      reviewTrigger = event.currentTarget as HTMLButtonElement;
      setReview(true);
    }
  };

  const openRepositoryReview = (event: MouseEvent) => {
    if (reviewedDesign() && !repositoryBusy()) {
      repositoryTrigger = event.currentTarget as HTMLButtonElement;
      setRepositoryResult(undefined);
      setRepositoryReview(true);
    }
  };

  const openRegistryReview = (event: MouseEvent) => {
    if (reviewedPresentationRegistry() && !registryBusy()) {
      registryTrigger = event.currentTarget as HTMLButtonElement;
      setRegistryResult(undefined);
      setRegistryReview(true);
      void refreshRegistryPreviewMatch();
    }
  };

  async function applyReviewedDesign() {
    const client = bridge();
    const summary = reviewedDesign();
    if (!client || !summary || repositoryBusy()) return;
    setRepositoryBusy(true);
    setNotice("Applying the accepted reviewed repository change…");
    try {
      const result = await client.applyReviewedDesign(summary);
      setRepositoryResult(result);
      if (result.outcome === "changed") {
        setNotice("Reviewed repository change applied. Restart Studio before making more preview changes.");
      } else if (result.outcome === "unchanged") {
        setNotice("The reviewed repository change was already applied. No repository bytes changed.");
      } else if (result.outcome === "changed-unverified") {
        setNotice("The repository replacement may have completed, but verification was incomplete. Restart Studio and inspect the target.");
      } else {
        setNotice("The reviewed repository change was refused. No repository change was confirmed.");
      }
    } catch (error) {
      if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
      setNotice(error instanceof StudioBridgeError ? error.message : "The reviewed repository change was refused. No repository change was confirmed.");
    } finally {
      setRepositoryBusy(false);
    }
  }

  async function applyReviewedPresentationRegistry() {
    const client = bridge();
    const summary = reviewedPresentationRegistry();
    if (!client || !summary || registryDialogBusy() || registryPreviewMatch()?.eligible !== true) return;
    setRegistryBusy(true);
    setNotice("Applying the accepted presentation registry source change…");
    try {
      const result = await client.applyReviewedPresentationRegistry(summary);
      setRegistryResult(result);
      if (result.outcome === "changed") {
        setNotice("Presentation registry source change applied. Restart Studio before making more preview changes.");
      } else if (result.outcome === "unchanged") {
        setNotice("The accepted presentation registry source change was already applied. No repository bytes changed.");
      } else if (result.outcome === "changed-unverified") {
        setNotice("The presentation registry source change may have completed, but verification was incomplete. Restart Studio and inspect the target.");
      } else {
        setNotice("The presentation registry source change was refused. No repository change was confirmed.");
      }
    } catch (error) {
      invalidateRegistryPreviewMatch();
      if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
      setNotice(error instanceof StudioBridgeError ? error.message : "The presentation registry source change was refused. No repository change was confirmed.");
    } finally {
      setRegistryBusy(false);
    }
  }

  async function previewAcceptedRegistryValue() {
    const client = bridge();
    const summary = reviewedPresentationRegistry();
    if (!client || !summary || registryDialogBusy()) return;
    const current = snapshot();
    if (!current) return;
    const canReplaceCurrentValue = !current.activeProfile
      && (current.overrides.length === 0 || (current.overrides.length === 1
        && current.overrides[0]?.modeId === summary.mode
        && !current.overrides[0]?.profileId
        && current.overrides[0]?.variableId === summary.variableId));
    if (!canReplaceCurrentValue) {
      setNotice("Return to the preview, reset unrelated changes, then preview the accepted value.");
      return;
    }
    invalidateRegistryPreviewMatch();
    setRegistryBusy(true);
    setNotice("Updating the local preview to the accepted registry value…");
    let updated = false;
    let partiallyUpdated = false;
    try {
      let next = current;
      if (next.activeMode !== summary.mode) {
        next = await client.apply({ kind: "set-mode", modeId: summary.mode });
        partiallyUpdated = true;
      }
      next = await client.apply({ kind: "set-variable", variableId: summary.variableId, value: summary.afterValue });
      setSnapshot(next);
      updated = true;
      setNotice("Local preview updated. Checking whether it exactly matches the accepted source change…");
    } catch (error) {
      if (error instanceof StudioBridgeError && error.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
      if (partiallyUpdated) {
        try {
          const refreshed = await client.bootstrap();
          setBoot(refreshed);
          setSnapshot(refreshed.preview);
          setDraft(variable() ? refreshed.preview.resolvedValues[variable()!.id] ?? "" : "");
          setNotice("The accepted value was refused after the preview mode changed. Studio refreshed the local preview.");
        } catch (refreshError) {
          if (refreshError instanceof StudioBridgeError && refreshError.status === 401) sessionStorage.removeItem("jacques.studio.nonce");
          setNotice("The accepted value was refused after the preview mode changed, and Studio could not refresh the local preview. Restart Studio before making more preview changes.");
        }
      } else {
        setNotice(error instanceof StudioBridgeError ? error.message : "The local preview service is unavailable. Your last accepted preview is still shown.");
      }
    } finally {
      setRegistryBusy(false);
    }
    if (updated) await refreshRegistryPreviewMatch();
  }

  return <div class={styles["studio-shell"]} style={{ "--action-color": HEX.test(resolved()) ? resolved() : "#0a7f7a" }}>
    <header class={styles.topbar}>
      <div class={styles["topbar-start"]}>
        <div class={styles["studio-logo"]}>U</div>
        <div class={styles["product-name"]}>Presentation Studio</div>
        <span class={styles["workspace-switcher"]}>{registry()?.id ?? "No session"}</span>
      </div>
      <div class={styles["topbar-actions"]}>
        <For each={registry()?.modes ?? []}>{(mode) => <button class={cx("toolbar-button", mode.id === snapshot()?.activeMode && "is-selected")} disabled={controlsBusy()} type="button" onClick={() => void run({ kind: "set-mode", modeId: mode.id })}>{mode.id}</button>}</For>
        <button class={styles["toolbar-button"]} disabled={controlsBusy() || !profiles().length} type="button" onClick={() => {
          const list = profiles();
          const next = list[(list.indexOf(snapshot()?.activeProfile ?? "") + 1) % list.length];
          if (next) void run({ kind: "set-profile", profileId: next });
        }}>{snapshot()?.activeProfile ?? "Default"}<Icon name="caret" /></button>
        <button class={styles["icon-button"]} disabled={!snapshot()?.canUndo || controlsBusy()} aria-label="Undo preview change" onClick={() => void run("undo")}><Icon name="undo" /></button>
        <button class={styles["icon-button"]} disabled={!snapshot()?.canRedo || controlsBusy()} aria-label="Redo preview change" onClick={() => void run("redo")}><Icon name="redo" /></button>
        <button class={styles["toolbar-button"]} disabled={(!snapshot()?.canUndo && !snapshot()?.canRedo) || controlsBusy()} onClick={() => void run("reset")}><Icon name="reset" /> Reset</button>
        <button class={styles["review-button"]} type="button" disabled={!snapshot() || !hasChanges() || controlsBusy()} onClick={openReview}>Review changes</button>
        <Show when={reviewedDesign()}><button class={styles["toolbar-button"]} type="button" disabled={controlsBusy()} onClick={openRepositoryReview}>Apply reviewed change</button></Show>
        <Show when={reviewedPresentationRegistry()}><button class={styles["toolbar-button"]} type="button" disabled={controlsBusy()} onClick={openRegistryReview}>Apply registry source change</button></Show>
      </div>
    </header>

    <main class={styles["studio-workspace"]}>
      <aside class={styles["domain-rail"]} aria-label="Presentation variables">
        <div class={styles["rail-header"]}>
          <span class={styles.eyebrow}>VARIABLES</span>
          <strong>{filteredVariables().length} shown</strong>
        </div>
        <label class={styles["domain-search"]}>
          <span aria-hidden="true">⌕</span>
          <input aria-label="Search variables" value={search()} onInput={(event) => setSearch(event.currentTarget.value)} placeholder="Search variables" />
        </label>
        <label class={styles["rail-filter"]}>Domain
          <select aria-label="Filter variables by domain" value={domainFilter()} onChange={(event) => setDomainFilter(event.currentTarget.value)}>
            <option value="all">All domains</option>
            <For each={domains()}>{(domain) => <option value={domain}>{domain}</option>}</For>
          </select>
        </label>
        <div class={styles["variable-list"]} role="list">
          <For each={filteredVariables()}>{(item) => <button class={cx("variable-row", item.id === variable()?.id && "is-active")} type="button" onClick={() => setSelected(item.id)}>
            <strong>{item.label ?? item.id}</strong><span>{item.domain ?? "unclassified"} · {item.type}</span>
          </button>}</For>
          <Show when={!filteredVariables().length}><p class={styles["empty-variables"]}>No variables match this filter.</p></Show>
        </div>
      </aside>
      <section class={styles["inspector-pane"]}>
        <Show when={variable()} fallback={<div class={styles["pane-heading"]}><div><span class={styles.eyebrow}>PRESENTATION VARIABLE</span><h1>No variable selected</h1></div></div>}>
          {(item) => <>
            <div class={styles["pane-heading"]}>
              <div><span class={styles.eyebrow}>PRESENTATION VARIABLE</span><h1>{item().label ?? item().id}</h1></div>
              <span class={styles["locked-chip"]}>{item().editable ? "Preview editable" : "Registry-owned"}</span>
            </div>
            <p class={styles["variable-description"]}>{item().description ?? "No description was provided by the local preview service."}</p>
            <label class={styles["section-label"]} for="value">VALUE</label>
            <Show when={EDITOR_KINDS.has(editorType(item()))} fallback={<p id="value-help" class={cx("field-help", "error-text")} role="alert">This Studio version cannot safely edit the {item().type} variable kind. The daemon remains the authority.</p>}>
              <div class={cx("color-input", !valid() && "has-error")}>
                <Show when={editorType(item()) === "enum" || editorType(item()) === "boolean" || (editorType(item()) === "icon-role" && enumValues(item()).length)} fallback={<input {...inputProps()} type={editorType(item()) === "number" ? "number" : "text"} /> }>
                  <select {...inputProps()}>{editorType(item()) === "boolean" ? <><option value="true">true</option><option value="false">false</option></> : <For each={enumValues(item())}>{(value) => <option value={value}>{value}</option>}</For>}</select>
                </Show>
                <Show when={valid()}><Icon name="check" /></Show>
              </div>
              <p id="value-help" class={cx("field-help", !valid() && "error-text")} role={valid() ? undefined : "alert"}>{valid() ? (item().editable ? "Enter commits a nonpersistent local preview. The daemon validates every change." : "This registry-owned variable is locked for preview edits.") : draftError()}</p>
            </Show>
            <dl class={styles["variable-details"]}>
              <div><dt>Variable</dt><dd><code>{item().id}</code></dd></div>
              <div><dt>Allowed modes</dt><dd>{item().allowedModes.join(", ") || "None declared"}</dd></div>
              <div><dt>Allowed scopes</dt><dd>{item().allowedScopes.join(", ") || "None declared"}</dd></div>
              <div><dt>Affects</dt><dd>{item().affects.join(", ") || "No affected components declared"}</dd></div>
              <div><dt>Provenance</dt><dd>{item().editable ? "Preview override (daemon-authorized)" : "Registry-owned; preview locked"}</dd></div>
            </dl>
            <Show when={item().constraints.length}><section class={styles["constraints-section"]}><div class={styles["section-heading"]}><span>CONSTRAINTS</span><span>Daemon authoritative</span></div><ul class={styles["constraint-list"]}><For each={item().constraints}>{(constraint) => <li><span class={styles["constraint-status"]}>✓</span><span>{constraintLabel(constraint)}</span></li>}</For></ul></section></Show>
          </>}
        </Show>
      </section>

      <section class={styles["preview-pane"]}>
        <div class={styles["preview-toolbar"]}>
          <div><span class={styles.eyebrow}>COMPONENT PREVIEW</span><h2>Resolved preview</h2></div>
          <span class={styles["preview-state"]}>{isDemo() ? "EXPLICIT DEMO" : "LOCAL SESSION"}</span>
        </div>
        <div class={cx("preview-canvas", snapshot()?.activeMode === "dark" && "is-dark")}>
          <div class={styles["hero-module"]}><div class={styles["module-copy"]}><h3>Review your interface update</h3><p>Changes remain local to this preview.</p><button class={styles["primary-preview"]}>Continue <Icon name="arrow" /></button></div></div>
        </div>
      </section>

      <aside class={styles["provenance-pane"]}>
        <span class={styles.eyebrow}>SESSION</span>
        <h2>Preview state</h2>
        <p role="status">{notice()}</p>
        <p>Preview changes: {hasChanges() ? "pending" : "none"}</p>
        <p>Reviewed repository change: {reviewedDesign() ? "accepted plan available" : "not configured"}</p>
        <p>Reviewed registry source change: {reviewedPresentationRegistry() ? "accepted plan available" : "not configured"}</p>
        <p>Saved source change: {repositoryResult()?.outcome === "changed" || registryResult()?.outcome === "changed" ? "Yes — restart Studio" : repositoryResult()?.outcome === "changed-unverified" || registryResult()?.outcome === "changed-unverified" ? "Unverified — inspect target" : "No."}</p>
      </aside>
    </main>

    <section class={styles["change-tray"]}>
      <div class={styles["tray-content"]}>
        <div><span class={styles.eyebrow}>CHANGE SET</span><strong>{hasChanges() ? "Preview changes pending" : "No preview changes"}</strong></div>
        <button class={styles["tray-action"]} type="button" disabled={!snapshot() || !hasChanges()} onClick={openReview}>Review changes <Icon name="arrow" /></button>
      </div>
    </section>

    <Show when={review() && snapshot() && hasChanges()}>
      <div class={styles["modal-backdrop"]} role="presentation" onMouseDown={closeReview}>
        <section ref={reviewDialog} class={styles["review-modal"]} role="dialog" aria-modal="true" aria-labelledby="review-heading" onMouseDown={(event) => event.stopPropagation()}>
          <span class={styles.eyebrow}>REVIEW PACKET</span>
          <h2 id="review-heading">Preview change ready for review</h2>
          <p>This local preview is nonpersistent. Repository application remains a separate, audited operation.</p>
          <div class={styles["modal-actions"]}>
            <button ref={returnToPreview} class={styles["toolbar-button"]} onClick={closeReview}>Return to preview</button>
            <button class={styles["review-button"]} disabled>Repository apply unavailable</button>
          </div>
        </section>
      </div>
    </Show>

    <Show when={repositoryReview() && reviewedDesign()}>
      {(summary) => <div class={styles["modal-backdrop"]} role="presentation" onMouseDown={() => !repositoryBusy() && closeRepositoryReview()}>
        <section ref={repositoryDialog} class={styles["review-modal"]} role="dialog" aria-modal="true" aria-labelledby="repository-review-heading" onMouseDown={(event) => event.stopPropagation()}>
          <span class={styles.eyebrow}>REVIEWED REPOSITORY CHANGE</span>
          <h2 id="repository-review-heading">Replace {summary().targetPath}</h2>
          <p>This applies one already-accepted reviewed plan. It does not convert your current preview changes and does not create a Git commit.</p>
          <dl class={styles["packet-summary"]}>
            <div><dt>Review status</dt><dd>{summary().reviewStatus}</dd></div>
            <div><dt>Before digest</dt><dd><code>{summary().beforeDigest}</code></dd></div>
            <div><dt>After digest</dt><dd><code>{summary().afterDigest}</code></dd></div>
          </dl>
          <Show when={repositoryResult()}>{(result) => <p>{result().outcome === "changed" ? "Repository replacement completed. Restart Studio before more preview changes." : result().outcome === "unchanged" ? "The reviewed replacement was already present. No repository bytes changed." : result().outcome === "changed-unverified" ? "Replacement may have completed, but verification was incomplete. Restart Studio and inspect the target." : "The reviewed replacement was refused."}</p>}</Show>
          <div class={styles["modal-actions"]}>
            <button ref={returnToRepository} class={styles["toolbar-button"]} disabled={repositoryBusy()} onClick={closeRepositoryReview}>Return to preview</button>
            <button class={styles["review-button"]} disabled={repositoryBusy() || repositoryResult()?.restartRequired === true} onClick={() => void applyReviewedDesign()}>Replace {summary().targetPath}</button>
          </div>
        </section>
      </div>}
    </Show>

    <Show when={registryReview() && reviewedPresentationRegistry()}>
      {(summary) => <div class={styles["modal-backdrop"]} role="presentation" onMouseDown={() => !registryDialogBusy() && closeRegistryReview()}>
        <section ref={registryDialog} class={styles["review-modal"]} role="dialog" aria-modal="true" aria-labelledby="registry-review-heading" onMouseDown={(event) => event.stopPropagation()}>
          <span class={styles.eyebrow}>REVIEWED REGISTRY SOURCE CHANGE</span>
          <h2 id="registry-review-heading">Apply {summary().variableId} in {summary().mode}</h2>
          <p>This applies one accepted source change to the presentation registry. It is separate from the local preview and does not save a preview.</p>
          <p>An accepted source plan can apply only when the current local preview exactly matches it. Applying this action rechecks that condition.</p>
          <dl class={styles["packet-summary"]}>
            <div><dt>Target</dt><dd><code>{summary().targetPath}</code></dd></div>
            <div><dt>Value</dt><dd><code>{summary().beforeValue}</code> → <code>{summary().afterValue}</code></dd></div>
            <div><dt>Review status</dt><dd>{summary().reviewStatus}</dd></div>
            <div><dt>Before digest</dt><dd><code>{summary().beforeDigest}</code></dd></div>
            <div><dt>After digest</dt><dd><code>{summary().afterDigest}</code></dd></div>
          </dl>
          <Show when={registryMatchBusy()}><p aria-live="polite">Checking the current local preview…</p></Show>
          <Show when={!registryMatchBusy() && registryPreviewMatch()}>{(match) => <p aria-live="polite">{registryPreviewMatchMessage(match())}</p>}</Show>
          <Show when={registryResult()}>{(result) => <p>{result().outcome === "changed" ? "Registry source change completed. Restart Studio before more preview changes." : result().outcome === "unchanged" ? "The accepted registry source change was already present. No repository bytes changed." : result().outcome === "changed-unverified" ? "Registry source change may have completed, but verification was incomplete. Restart Studio and inspect the target." : "The registry source change was refused."}</p>}</Show>
          <div class={styles["modal-actions"]}>
            <button ref={returnToRegistry} class={styles["toolbar-button"]} disabled={registryDialogBusy()} onClick={closeRegistryReview}>Return to preview</button>
            <button class={styles["toolbar-button"]} disabled={registryDialogBusy()} onClick={() => void previewAcceptedRegistryValue()}>Preview accepted value</button>
            <button class={styles["review-button"]} disabled={registryDialogBusy() || registryPreviewMatch()?.eligible !== true || registryResult()?.restartRequired === true} onClick={() => void applyReviewedPresentationRegistry()}>Apply registry source change</button>
          </div>
        </section>
      </div>}
    </Show>
  </div>;
}
