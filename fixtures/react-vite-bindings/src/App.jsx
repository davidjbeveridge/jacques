import React from 'react';
import { BehaviorFrame } from './BehaviorFrame';
import styles from './App.module.css';

export function App() {
  const [controlled, setControlled] = React.useState(false);
  const [childEvents, setChildEvents] = React.useState(0);

  return (
    <main className={styles.surface} data-jaques-render="server">
      <h1 className={styles.title}>JAQUES binding fixture</h1>
      <HydrationProbe />
      <section data-jaques-behavior-probe>
        <button
          type="button"
          data-jaques-controlled-toggle
          aria-label="Toggle controlled state"
          aria-pressed={controlled}
          onClick={() => setControlled((current) => !current)}
        >
          Controlled: {controlled ? 'on' : 'off'}
        </button>
        <input data-jaques-uncontrolled-input defaultValue="seed" aria-label="Uncontrolled value" />
        <BehaviorFrame onAction={() => setChildEvents((current) => current + 1)}>
          <span data-jaques-slot-content>Shared slot content</span>
        </BehaviorFrame>
        <div
          data-jaques-controlled-status
          role="status"
          aria-live="polite"
          aria-atomic="true"
        >
          Controlled state: {controlled ? 'on' : 'off'}
        </div>
        <output data-jaques-event-count>Child events: {childEvents}</output>
      </section>
    </main>
  );
}

function HydrationProbe() {
  const [hydrated, setHydrated] = React.useState(false);
  const [count, setCount] = React.useState(0);

  React.useEffect(() => {
    setHydrated(true);
    globalThis.__JAQUES_REACT_VITE_SSR_HYDRATED__ = true;
  }, []);

  return (
    <button
      type="button"
      data-jaques-hydrated={hydrated ? 'true' : 'false'}
      onClick={() => setCount((current) => current + 1)}
    >
      Hydration counter: {count}
    </button>
  );
}
