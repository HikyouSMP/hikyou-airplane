<script lang="ts">
  // One group's mark in the rail. No square frames: the mark's own shape is the figure.
  import Place from "./Place.svelte";
  import type { SampleGroup } from "./samples";

  let { group, mark, lit }: { group: SampleGroup; mark: string; lit: boolean } = $props();

  // Stable pseudo-random star positions from the group id (constellation option).
  function seeded(id: string) {
    let h = 2166136261;
    for (const ch of id) h = Math.imul(h ^ ch.charCodeAt(0), 16777619);
    return () => { h = Math.imul(h ^ (h >>> 13), 1274126177); return ((h >>> 0) % 1000) / 1000; };
  }
  const stars = $derived.by(() => {
    const rnd = seeded(group.id);
    return group.members.map((id, i) => {
      const angle = (i / group.members.length) * Math.PI * 2 + rnd() * 1.2;
      const r = 8 + rnd() * 10;
      return { id, x: 24 + Math.cos(angle) * r, y: 24 + Math.sin(angle) * r, on: group.present.includes(id) };
    });
  });
</script>

{#if mark === "place"}
  <Place place={group.place} unit={1.55} glow={lit ? 1 : 0} />
{:else if mark === "word"}
  <span class="word" class:lit>{group.name.slice(0, 1)}</span>
{:else if mark === "lantern"}
  <span class="lantern" class:lit><span>{group.name.slice(0, 1)}</span></span>
{:else}
  <svg class="stars" width="48" height="48" viewBox="0 0 48 48" aria-hidden="true">
    <polyline points={stars.map((s) => `${s.x},${s.y}`).join(" ")} />
    {#each stars as s (s.id)}<circle cx={s.x} cy={s.y} r={s.on ? 3 : 2} class:on={s.on} />{/each}
  </svg>
{/if}

<style>
  .word { font-size: 26px; font-weight: 600; letter-spacing: -.02em; color: var(--text-2); line-height: 1; transition: color var(--dur) var(--ease); }
  .word.lit { color: var(--text-1); }
  .lantern {
    width: 40px; height: 40px; border-radius: 50%; display: grid; place-items: center;
    background: var(--raised-2); color: var(--text-3); font-size: 15px; font-weight: 600;
    transition: background var(--dur) var(--ease), box-shadow var(--dur) var(--ease), color var(--dur) var(--ease);
  }
  .lantern.lit { background: radial-gradient(circle at 50% 40%, #ffe2a8, #f0b062 70%); color: #3b2508; box-shadow: 0 0 22px 4px var(--glow); }
  .stars polyline { fill: none; stroke: var(--text-3); stroke-width: .6; opacity: .6; }
  .stars circle { fill: var(--text-3); transition: r var(--dur) var(--ease), fill var(--dur) var(--ease); }
  .stars circle.on { fill: var(--text-1); filter: drop-shadow(0 0 3px var(--text-1)); }
</style>
