<script lang="ts">
  import type { Snippet } from "svelte";
  let { title, children }: { title: string; children: Snippet } = $props();
</script>

<div class="management-group">
  <h3>{title}</h3>
  <div class="flex flex-col">{@render children()}</div>
</div>
