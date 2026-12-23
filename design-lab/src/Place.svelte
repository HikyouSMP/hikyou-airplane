<script lang="ts">
  // The world's place, drawn with the product's storefront renderer (no frame).
  // `glow` 0..1 cross-fades from unlit to lit, so lights can come on gradually.
  import { renderStorefront, type Storefront } from "../../src/storefront/render";

  let { place, unit, glow }: { place: Storefront; unit: number; glow: number } = $props();
  let dark = $state<HTMLCanvasElement>();
  let lit = $state<HTMLCanvasElement>();

  $effect(() => {
    if (dark) renderStorefront(dark, place, { unit, lit: false, people: 0 });
    if (lit) renderStorefront(lit, place, { unit, lit: true, people: 0 });
  });
</script>

<span class="place">
  <canvas bind:this={dark} aria-hidden="true"></canvas>
  <canvas bind:this={lit} class="lit" style:opacity={glow} aria-hidden="true"></canvas>
</span>

<style>
  .place { position: relative; display: inline-block; line-height: 0; }
  .lit { position: absolute; inset: 0; transition: opacity calc(var(--dur) * 2) var(--ease); }
</style>
