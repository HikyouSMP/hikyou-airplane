<script lang="ts">
  import type { Snippet } from "svelte";
  let { label, children, actions }: { label?: string; children: Snippet; actions?: Snippet } = $props();
</script>

<div class="management-group">
  {#if label || actions}
  <div class="group-title flex flex-wrap items-center justify-between gap-2 mb-3">
    {#if label}<h3>{label}</h3>{/if}
    {@render actions?.()}
  </div>
  {/if}
  <div>{@render children()}</div>
</div>
