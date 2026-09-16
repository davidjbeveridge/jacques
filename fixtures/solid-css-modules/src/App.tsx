import { createSignal, onMount } from 'solid-js';

import { AccountSummary } from './components/AccountSummary';
import { BehaviorBoundary } from './components/BehaviorBoundary';

export function App() {
  const [hydrated, setHydrated] = createSignal(false);
  const [count, setCount] = createSignal(0);
  const [toggled, setToggled] = createSignal(false);
  const [childEvents, setChildEvents] = createSignal(0);

  onMount(() => {
    setHydrated(true);
    globalThis.__JAQUES_SOLID_VITE_SSR_HYDRATED__ = true;
  });

  return (
    <main data-jaques-render="server" data-jaques-hydrated={hydrated() ? 'true' : 'false'}>
      <h1>JAQUES Solid/Vite fixture</h1>
      <button
        type="button"
        data-jaques-hydrated={hydrated() ? 'true' : 'false'}
        onClick={() => setCount((current) => current + 1)}
      >
        Hydration counter: {count()}
      </button>
      <section data-jaques-behavior-probe>
        <AccountSummary />
        <button
          aria-pressed={toggled() ? 'true' : 'false'}
          aria-label="Toggle controlled state"
          data-jaques-controlled-toggle
          onClick={() => setToggled((current) => !current)}
          type="button"
        >
          Controlled: {toggled() ? 'on' : 'off'}
        </button>
        <input data-jaques-uncontrolled-input defaultValue="seed" />
        <BehaviorBoundary onChildEvent={() => setChildEvents((current) => current + 1)}>
          <span data-jaques-slot-content>Shared slot content</span>
        </BehaviorBoundary>
        <div data-jaques-controlled-status role="status" aria-live="polite" aria-atomic="true">
          Controlled state: {toggled() ? 'on' : 'off'}
        </div>
        <output data-jaques-event-count>Child events: {childEvents()}</output>
      </section>
    </main>
  );
}
