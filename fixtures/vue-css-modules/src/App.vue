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
  globalThis.__UIS_VUE_VITE_SSR_HYDRATED__ = true;
});
</script>

<template>
  <main data-uis-render="server" :data-uis-hydrated="hydrated">
    <h1>UIS Vue/Vite fixture</h1>
    <AccountSummary />
    <button type="button" :data-uis-hydrated="hydrated" @click="counter += 1">
      Hydration counter: {{ counter }}
    </button>
    <section data-uis-behavior-probe>
      <button
        type="button"
        data-uis-controlled-toggle
        aria-label="Toggle controlled state"
        :aria-pressed="controlled"
        @click="controlled = !controlled"
      >
        Controlled: {{ controlled ? 'on' : 'off' }}
      </button>
      <input data-uis-uncontrolled-input value="seed" aria-label="Uncontrolled value" />
      <BehaviorFrame @action="childEvents += 1">
        <span data-uis-slot-content>Shared slot content</span>
      </BehaviorFrame>
      <div
        data-uis-controlled-status
        role="status"
        aria-live="polite"
        aria-atomic="true"
      >Controlled state: {{ controlled ? 'on' : 'off' }}</div>
      <output data-uis-event-count>Child events: {{ childEvents }}</output>
    </section>
  </main>
</template>
