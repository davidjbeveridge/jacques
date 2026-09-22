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
      data-jacques-token="color.action.primary"
      data-jacques-variant="default"
      data-jacques-state="ready"
    >
      <h1>JACQUES Tauri React fixture</h1>
      <p>Deterministic Vite frontend fixture.</p>
      <section
        className={styles.behaviorFrame}
        data-jacques-behavior-frame
        data-jacques-frame-border="2px"
        aria-label="Scoped frame, 2 pixel border"
      >
        <button
          id="jacques-tauri-controlled-toggle"
          type="button"
          data-jacques-controlled-toggle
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
          id="jacques-tauri-uncontrolled-input"
          data-jacques-uncontrolled-input
          ref={uncontrolledInputRef}
          defaultValue="seed"
          aria-label="Uncontrolled value"
        />
        <ChildAction onAction={() => setChildEvents((current) => current + 1)} />
        <span data-jacques-slot-content>Shared slot content</span>
        <output
          data-jacques-controlled-status
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          <span>Controlled state: {controlled ? 'on' : 'off'}</span>
        </output>
        <output data-jacques-event-count>Child events: {childEvents}</output>
      </section>
      <button
        id="jacques-tauri-webview-activate"
        type="button"
        aria-label="Activate Tauri bridge"
        onClick={activateNativeBridge}
      >
        Activate Tauri bridge
      </button>
      <p id="jacques-tauri-webview-status" aria-live="polite">
        Bridge status: {bridgeStatus}
      </p>
    </main>
  );
}

function ChildAction({ onAction }) {
  return (
    <button type="button" id="jacques-tauri-child-action" data-jacques-child-action onClick={onAction}>
      Child action
    </button>
  );
}
