<script setup lang="ts">
import { onMounted, ref } from 'vue';
import AccountSummary from './components/AccountSummary.vue';
import BehaviorFrame from './components/BehaviorFrame.vue';

const hydrated = ref(false);
const counter = ref(0);
const controlled = ref(false);
const childEvents = ref(0);

onMounted(() => {
  hydrated.value = true;
  globalThis.__JACQUES_VUE_VITE_SSR_HYDRATED__ = true;
});
</script>

<template>
  <main data-jacques-render="server" :data-jacques-hydrated="hydrated">
    <h1>JACQUES Vue/Vite fixture</h1>
    <AccountSummary />
    <button type="button" :data-jacques-hydrated="hydrated" @click="counter += 1">
      Hydration counter: {{ counter }}
    </button>
    <section data-jacques-behavior-probe>
      <button
        type="button"
        data-jacques-controlled-toggle
        aria-label="Toggle controlled state"
        :aria-pressed="controlled"
        @click="controlled = !controlled"
      >
        Controlled: {{ controlled ? 'on' : 'off' }}
      </button>
      <input data-jacques-uncontrolled-input value="seed" aria-label="Uncontrolled value" />
      <BehaviorFrame @action="childEvents += 1">
        <span data-jacques-slot-content>Shared slot content</span>
      </BehaviorFrame>
      <div
        data-jacques-controlled-status
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >Controlled state: {{ controlled ? 'on' : 'off' }}</div>
      <output data-jacques-event-count>Child events: {{ childEvents }}</output>
    </section>
  </main>
</template>
