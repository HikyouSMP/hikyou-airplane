<script lang="ts">
  // A Minecraft-proportioned body drawn from skin colours, never facing the viewer.
  // side: profile facing right (no eye is drawn). back: seen from behind, like the game's third-person camera.
  import type { Person } from "./samples";

  let { person, view, px = 2, dim = false }: { person: Person; view: "side" | "back"; px?: number; dim?: boolean } = $props();

  type Rect = [number, number, number, number, string];

  function darker(hex: string, f: number): string {
    const n = parseInt(hex.slice(1), 16);
    const c = (v: number) => Math.round(v * f).toString(16).padStart(2, "0");
    return `#${c((n >> 16) & 255)}${c((n >> 8) & 255)}${c(n & 255)}`;
  }

  const rects = $derived.by((): Rect[] => {
    const { hair, skin, shirt, pants, shoes } = person.colors;
    if (view === "back") {
      // 16 x 32 units. Light comes from the upper left, so right-hand columns are a little darker.
      return [
        [4, 0, 8, 8, hair], [10, 0, 2, 8, darker(hair, 0.86)],
        [4, 8, 8, 12, shirt], [10, 8, 2, 12, darker(shirt, 0.88)],
        [0, 8, 4, 4, darker(shirt, 0.94)], [0, 12, 4, 8, darker(skin, 0.92)],
        [12, 8, 4, 4, darker(shirt, 0.8)], [12, 12, 4, 8, darker(skin, 0.8)],
        [4, 20, 4, 9, pants], [8, 20, 4, 9, darker(pants, 0.84)],
        [4, 29, 4, 3, shoes], [8, 29, 4, 3, darker(shoes, 0.84)],
      ];
    }
    // 8 x 32 units, facing right.
    return [
      [0, 0, 8, 2, hair], [0, 2, 3, 6, hair], [3, 2, 5, 6, skin], [7, 2, 1, 1, hair],
      [2, 8, 4, 4, shirt], [2, 12, 4, 8, skin], [5, 8, 1, 12, darker(shirt, 0.82)],
      [2, 20, 4, 9, pants], [5, 20, 1, 9, darker(pants, 0.84)],
      [2, 29, 5, 3, shoes],
    ];
  });
  const width = $derived(view === "back" ? 16 : 8);
</script>

<svg
  class:dim
  width={width * px}
  height={32 * px}
  viewBox="0 0 {width} 32"
  shape-rendering="crispEdges"
  role="img"
  aria-label={person.name}
>
  {#each rects as [x, y, w, h, fill], i (i)}<rect {x} {y} width={w} height={h} {fill} />{/each}
</svg>

<style>
  svg { display: block; transition: opacity var(--dur) var(--ease), filter var(--dur) var(--ease); }
  .dim { opacity: .28; filter: saturate(.2); }
</style>
