<script setup>
import styles from './BehaviorFrame.module.css';

defineEmits(['action']);
</script>

<template>
  <section :class="styles.frame" data-uis-behavior-frame>
    <div><slot /></div>
    <button type="button" data-uis-child-action @click="$emit('action')">Child action</button>
  </section>
</template>
