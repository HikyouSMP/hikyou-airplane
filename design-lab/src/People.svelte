<script lang="ts">
  // A row of people in the chosen style. `absent` people are drawn dim (only used by the "always" presence option).
  import Figure from "./Figure.svelte";
  import { PEOPLE } from "./samples";

  let { ids, absent = [], style, px = 2, gap = 6 }: {
    ids: string[]; absent?: string[]; style: string; px?: number; gap?: number;
  } = $props();

  const all = $derived([...ids.map((id) => ({ id, away: false })), ...absent.map((id) => ({ id, away: true }))]);
</script>

<span class="row {style}" style:gap="{gap}px">
  {#each all as { id, away } (id)}
    {@const person = PEOPLE[id]}
    {#if person}
      <span class="who" class:away title={person.name}>
        {#if style === "side" || style === "back"}
          <Figure {person} view={style} {px} dim={away} />
        {:else if style === "swatch"}
          <span class="swatch" style:height="{px * 16}px" style:width="{px * 4}px" aria-label={person.name}>
            <span style:background={person.colors.hair}></span>
            <span style:background={person.colors.shirt}></span>
            <span style:background={person.colors.pants}></span>
          </span>
        {:else}
          <span class="name" style:font-size="{Math.max(11, px * 6)}px">{person.name}</span>
        {/if}
      </span>
    {/if}
  {/each}
</span>

<style>
  .row { display: inline-flex; align-items: flex-end; flex-wrap: wrap; }
  .who { display: inline-flex; animation: arrive var(--dur) var(--ease) both; }
  .away { opacity: .35; }
  .swatch { display: inline-flex; flex-direction: column; border-radius: 2px; overflow: hidden; }
  .swatch span { flex: 1; }
  .name { color: var(--text-1); font-weight: 500; white-space: nowrap; }
  .away .name { color: var(--text-3); }
  @keyframes arrive { from { opacity: 0; transform: translateY(4px); } to { opacity: 1; transform: none; } }
</style>
