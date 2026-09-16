<script setup>
import styles from './BehaviorFrame.module.css';

defineEmits(['action']);
</script>

<template>
  <section :class="styles.frame" data-jaques-behavior-frame>
    <div><slot /></div>
    <button type="button" data-jaques-child-action @click="$emit('action')">Child action</button>
  </section>
</template>
