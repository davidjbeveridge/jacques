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
    globalThis.__JAQUES_SVELTE_VITE_SSR_HYDRATED__ = true;
  });
</script>

<main data-jaques-render="server" data-jaques-hydrated={hydrated ? 'true' : 'false'}>
  <h1>JAQUES Svelte/Vite fixture</h1>
  <button
    type="button"
    data-jaques-hydrated={hydrated ? 'true' : 'false'}
    onclick={() => count += 1}
  >
    Hydration counter: {count}
  </button>
  <section data-jaques-behavior-probe>
    <AccountSummary />
    <button
      aria-pressed={toggled ? 'true' : 'false'}
      aria-label="Toggle controlled state"
      data-jaques-controlled-toggle
      onclick={() => toggled = !toggled}
      type="button"
    >
      Controlled: {toggled ? 'on' : 'off'}
    </button>
    <input data-jaques-uncontrolled-input value="seed" />
    <BehaviorBoundary onChildEvent={() => childEvents += 1}>
      <span data-jaques-slot-content>Shared slot content</span>
    </BehaviorBoundary>
    <div data-jaques-controlled-status role="status" aria-live="polite" aria-atomic="true">
      Controlled state: {toggled ? 'on' : 'off'}
    </div>
    <output data-jaques-event-count>Child events: {childEvents}</output>
  </section>
</main>
