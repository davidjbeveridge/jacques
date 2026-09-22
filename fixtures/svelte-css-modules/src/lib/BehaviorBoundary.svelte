<script lang="ts">
  let { onChildEvent, children } = $props<{
    onChildEvent: () => void;
    children: import('svelte').Snippet;
  }>();
</script>

<section data-jacques-slot-boundary>
  <div>{@render children()}</div>
  <button data-jacques-child-action onclick={onChildEvent} type="button">Child event</button>
</section>
