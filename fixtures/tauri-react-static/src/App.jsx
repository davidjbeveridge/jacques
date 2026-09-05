import { invoke } from '@tauri-apps/api/core';
import React, { useEffect, useRef, useState } from 'react';
import styles from './App.module.css';

export function App() {
  const [controlled, setControlled] = useState(false);
  const [childEvents, setChildEvents] = useState(0);
  const [bridgeStatus, setBridgeStatus] = useState('Ready for native bridge');
  const [hasToggledControlledState, setHasToggledControlledState] = useState(false);
  const uncontrolledInputRef = useRef(null);
  const inputRetentionProbeQueue = useRef(Promise.resolve());

  useEffect(() => {
    if (!hasToggledControlledState) return;

    const inputValue = uncontrolledInputRef.current?.value ?? '';
    inputRetentionProbeQueue.current = inputRetentionProbeQueue.current
      .then(() => new Promise((resolve) => window.setTimeout(resolve, 300)))
      .then(() => invoke('record_input_retention', { controlled, inputValue }))
      .catch((error) => {
        setBridgeStatus(`Input retention probe failed: ${String(error)}`);
      });
  }, [controlled, hasToggledControlledState]);

  async function activateNativeBridge() {
    setBridgeStatus('Requesting native bridge');
    try {
      const acknowledgement = await invoke('record_webview_action');
      setBridgeStatus(acknowledgement);
    } catch {
      setBridgeStatus('Native bridge request failed');
    }
  }

  return (
    <main
      className={styles.fixtureShell}
      data-uis-token="color.action.primary"
      data-uis-variant="default"
      data-uis-state="ready"
    >
      <h1>UIS Tauri React fixture</h1>
      <p>Deterministic Vite frontend fixture.</p>
      <section
        className={styles.behaviorFrame}
        data-uis-behavior-frame
        data-uis-frame-border="2px"
        aria-label="Scoped frame, 2 pixel border"
      >
        <button
          id="uis-tauri-controlled-toggle"
          type="button"
          data-uis-controlled-toggle
          aria-label="Toggle controlled state"
          aria-pressed={controlled}
          onClick={() => {
            setHasToggledControlledState(true);
            setControlled((current) => !current);
          }}
        >
          Controlled: {controlled ? 'on' : 'off'}
        </button>
        <input
          id="uis-tauri-uncontrolled-input"
          data-uis-uncontrolled-input
          ref={uncontrolledInputRef}
          defaultValue="seed"
          aria-label="Uncontrolled value"
        />
        <ChildAction onAction={() => setChildEvents((current) => current + 1)} />
        <span data-uis-slot-content>Shared slot content</span>
        <output
          data-uis-controlled-status
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          <span>Controlled state: {controlled ? 'on' : 'off'}</span>
        </output>
        <output data-uis-event-count>Child events: {childEvents}</output>
      </section>
      <button
        id="uis-tauri-webview-activate"
        type="button"
        aria-label="Activate Tauri bridge"
        onClick={activateNativeBridge}
      >
        Activate Tauri bridge
      </button>
      <p id="uis-tauri-webview-status" aria-live="polite">
        Bridge status: {bridgeStatus}
      </p>
    </main>
  );
}

function ChildAction({ onAction }) {
  return (
    <button type="button" id="uis-tauri-child-action" data-uis-child-action onClick={onAction}>
      Child action
    </button>
  );
}
