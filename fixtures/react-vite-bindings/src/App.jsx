import React from 'react';
import { BehaviorFrame } from './BehaviorFrame';
import styles from './App.module.css';

export function App() {
  const [controlled, setControlled] = React.useState(false);
  const [childEvents, setChildEvents] = React.useState(0);

  return (
    <main className={styles.surface} data-jacques-render="server">
      <h1 className={styles.title}>JACQUES binding fixture</h1>
      <HydrationProbe />
      <section data-jacques-behavior-probe>
        <button
          type="button"
          data-jacques-controlled-toggle
          aria-label="Toggle controlled state"
          aria-pressed={controlled}
          onClick={() => setControlled((current) => !current)}
        >
          Controlled: {controlled ? 'on' : 'off'}
        </button>
        <input data-jacques-uncontrolled-input defaultValue="seed" aria-label="Uncontrolled value" />
        <BehaviorFrame onAction={() => setChildEvents((current) => current + 1)}>
          <span data-jacques-slot-content>Shared slot content</span>
        </BehaviorFrame>
        <div
          data-jacques-controlled-status
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          Controlled state: {controlled ? 'on' : 'off'}
        </div>
        <output data-jacques-event-count>Child events: {childEvents}</output>
      </section>
    </main>
  );
}

function HydrationProbe() {
  const [hydrated, setHydrated] = React.useState(false);
  const [count, setCount] = React.useState(0);

  React.useEffect(() => {
    setHydrated(true);
    globalThis.__JACQUES_REACT_VITE_SSR_HYDRATED__ = true;
  }, []);

  return (
    <button
      type="button"
      data-jacques-hydrated={hydrated ? 'true' : 'false'}
      onClick={() => setCount((current) => current + 1)}
    >
      Hydration counter: {count}
    </button>
  );
}
