<script lang="ts">
  import type { Snippet } from "svelte";
  let { children, onClick, disabled, tone, icon }: { children: Snippet; onClick?: () => void; disabled?: boolean; tone?: "amber" | "blue"; icon?: Snippet } = $props();
</script>

<button onclick={onClick} {disabled} data-tone={tone} class="setting-action">
  {@render icon?.()}{@render children()}
</button>
