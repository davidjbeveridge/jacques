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
    globalThis.__UIS_SVELTE_VITE_SSR_HYDRATED__ = true;
  });
</script>

<main data-uis-render="server" data-uis-hydrated={hydrated ? 'true' : 'false'}>
  <h1>UIS Svelte/Vite fixture</h1>
  <button
    type="button"
    data-uis-hydrated={hydrated ? 'true' : 'false'}
    onclick={() => count += 1}
  >
    Hydration counter: {count}
  </button>
  <section data-uis-behavior-probe>
    <AccountSummary />
    <button
      aria-pressed={toggled ? 'true' : 'false'}
      aria-label="Toggle controlled state"
      data-uis-controlled-toggle
      onclick={() => toggled = !toggled}
      type="button"
    >
      Controlled: {toggled ? 'on' : 'off'}
    </button>
    <input data-uis-uncontrolled-input value="seed" />
    <BehaviorBoundary onChildEvent={() => childEvents += 1}>
      <span data-uis-slot-content>Shared slot content</span>
    </BehaviorBoundary>
    <div data-uis-controlled-status role="status" aria-live="polite" aria-atomic="true">
      Controlled state: {toggled ? 'on' : 'off'}
    </div>
    <output data-uis-event-count>Child events: {childEvents}</output>
  </section>
</main>
