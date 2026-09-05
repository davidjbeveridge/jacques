<script lang="ts">
  let { onChildEvent, children } = $props<{
    onChildEvent: () => void;
    children: import('svelte').Snippet;
  }>();
</script>

<section data-uis-slot-boundary>
  <div>{@render children()}</div>
  <button data-uis-child-action onclick={onChildEvent} type="button">Child event</button>
</section>
