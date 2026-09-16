<script lang="ts">
  let { onChildEvent, children } = $props<{
    onChildEvent: () => void;
    children: import('svelte').Snippet;
  }>();
</script>

<section data-jaques-slot-boundary>
  <div>{@render children()}</div>
  <button data-jaques-child-action onclick={onChildEvent} type="button">Child event</button>
</section>
