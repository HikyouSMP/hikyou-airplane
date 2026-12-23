<script lang="ts">
  import Face from "../../../src/features/multiplayer/Face.svelte";
  import type { Member } from "../../../src/features/multiplayer/api";
  // Members' faces stacked on each other, like a group chat's automatic icon.
  let { members, live = false }: { members: Member[]; live?: boolean } = $props();
  const layout = $derived(
    members.length <= 1 ? [{ x: 2, y: 2, s: 40 }]
    : members.length === 2 ? [{ x: 1, y: 1, s: 27 }, { x: 16, y: 16, s: 27 }]
    : [{ x: 0, y: 4, s: 24 }, { x: 20, y: 0, s: 24 }, { x: 10, y: 20, s: 24 }],
  );
</script>

<span class="icon">
  {#each layout as spot, i (i)}
    {@const member = members[i]}
    {#if member}
      <span class="spot" style:left="{spot.x}px" style:top="{spot.y}px"><Face name={member.name} uuid={member.uuid} size={spot.s} ring /></span>
    {/if}
  {/each}
  {#if live}<span class="live" aria-hidden="true"></span>{/if}
</span>

<style>
  .icon { --ring: var(--ink-0); position: relative; display: block; width: 44px; height: 44px; }
  .spot { position: absolute; display: block; line-height: 0; }
  .live { position: absolute; right: -3px; bottom: -3px; width: 12px; height: 12px; border-radius: 50%; background: var(--accent); box-shadow: 0 0 0 3px var(--ink-0); }
</style>
