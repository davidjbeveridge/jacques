<script setup>
import styles from './BehaviorFrame.module.css';

defineEmits(['action']);
</script>

<template>
  <section :class="styles.frame" data-jacques-behavior-frame>
    <div><slot /></div>
    <button type="button" data-jacques-child-action @click="$emit('action')">Child action</button>
  </section>
</template>
