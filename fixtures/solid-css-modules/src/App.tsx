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
    globalThis.__UIS_SOLID_VITE_SSR_HYDRATED__ = true;
  });

  return (
    <main data-uis-render="server" data-uis-hydrated={hydrated() ? 'true' : 'false'}>
      <h1>UIS Solid/Vite fixture</h1>
      <button
        type="button"
        data-uis-hydrated={hydrated() ? 'true' : 'false'}
        onClick={() => setCount((current) => current + 1)}
      >
        Hydration counter: {count()}
      </button>
      <section data-uis-behavior-probe>
        <AccountSummary />
        <button
          aria-pressed={toggled() ? 'true' : 'false'}
          aria-label="Toggle controlled state"
          data-uis-controlled-toggle
          onClick={() => setToggled((current) => !current)}
          type="button"
        >
          Controlled: {toggled() ? 'on' : 'off'}
        </button>
        <input data-uis-uncontrolled-input defaultValue="seed" />
        <BehaviorBoundary onChildEvent={() => setChildEvents((current) => current + 1)}>
          <span data-uis-slot-content>Shared slot content</span>
        </BehaviorBoundary>
        <div data-uis-controlled-status role="status" aria-live="polite" aria-atomic="true">
          Controlled state: {toggled() ? 'on' : 'off'}
        </div>
        <output data-uis-event-count>Child events: {childEvents()}</output>
      </section>
    </main>
  );
}
