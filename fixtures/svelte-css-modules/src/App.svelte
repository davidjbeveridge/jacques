<script lang="ts">
  import { onMount } from 'svelte';
  import AccountSummary from './lib/AccountSummary.svelte';
  import BehaviorBoundary from './lib/BehaviorBoundary.svelte';

  let hydrated = $state(false);
  let count = $state(0);
  let toggled = $state(false);
  let childEvents = $state(0);

  onMount(() => {
    hydrated = true;
    globalThis.__JACQUES_SVELTE_VITE_SSR_HYDRATED__ = true;
  });
</script>

<main data-jacques-render="server" data-jacques-hydrated={hydrated ? 'true' : 'false'}>
  <h1>JACQUES Svelte/Vite fixture</h1>
  <button
    type="button"
    data-jacques-hydrated={hydrated ? 'true' : 'false'}
    onclick={() => count += 1}
  >
    Hydration counter: {count}
  </button>
  <section data-jacques-behavior-probe>
    <AccountSummary />
    <button
      aria-pressed={toggled ? 'true' : 'false'}
      aria-label="Toggle controlled state"
      data-jacques-controlled-toggle
      onclick={() => toggled = !toggled}
      type="button"
    >
      Controlled: {toggled ? 'on' : 'off'}
    </button>
    <input data-jacques-uncontrolled-input value="seed" />
    <BehaviorBoundary onChildEvent={() => childEvents += 1}>
      <span data-jacques-slot-content>Shared slot content</span>
    </BehaviorBoundary>
    <div data-jacques-controlled-status role="status" aria-live="polite" aria-atomic="true">
      Controlled state: {toggled ? 'on' : 'off'}
    </div>
    <output data-jacques-event-count>Child events: {childEvents}</output>
  </section>
</main>
