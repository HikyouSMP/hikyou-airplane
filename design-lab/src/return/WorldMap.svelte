<script lang="ts">
  import { onMount } from "svelte";
  let canvas: HTMLCanvasElement;

  function texture(x: number, y: number, salt = 0) {
    const n = Math.imul(x + salt, 198491317) ^ Math.imul(y + 41, 6542989);
    return ((n ^ n >>> 13) >>> 0) % 101 / 100;
  }

  function river(y: number) { return 107 + 24 * Math.sin(y * .027) + 7 * Math.cos(y * .052); }

  onMount(() => {
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const woods = ["#455b43", "#4f6649", "#556f4e", "#637754", "#5c6f4d"];
    const fields = ["#899576", "#919d7e", "#829172", "#879675", "#95a183"];
    const deep = ["#397487", "#3c788b", "#427e8f", "#3d7b8f"];
    const beach = ["#a7a384", "#b1ab8f", "#a49e81", "#aaa78c"];
    for (let y = 0; y < canvas.height; y++) {
      for (let x = 0; x < canvas.width; x++) {
        const d = Math.abs(x - river(y));
        const width = 17 + 4 * Math.sin(y * .071);
        const tree = Math.sin(x * .054) + Math.cos(y * .052 + x * .023) + .3 * Math.sin((x + y) * .31);
        const tile = d < width ? deep : d < width + 3 ? beach : tree > .52 ? woods : fields;
        ctx.fillStyle = tile[Math.min(tile.length - 1, Math.floor(texture(x, y, 2) * tile.length))];
        ctx.fillRect(x, y, 1, 1);
      }
    }
    // A single landmark anchors both the invite and later visits.
    ctx.strokeStyle = "#c0ad84";
    ctx.lineWidth = 3;
    ctx.beginPath(); ctx.moveTo(35, 119); ctx.lineTo(61, 117); ctx.lineTo(76, 99); ctx.lineTo(156, 99); ctx.lineTo(176, 80); ctx.lineTo(210, 72); ctx.stroke();
    const crossing = Math.round(river(99));
    ctx.fillStyle = "#70543e"; ctx.fillRect(crossing - 23, 94, 46, 11);
    ctx.fillStyle = "#ae865d"; ctx.fillRect(crossing - 23, 96, 46, 7);
    for (let x = crossing - 21; x < crossing + 22; x += 3) { ctx.fillStyle = "#876647"; ctx.fillRect(x, 96, 1, 7); }
    for (const [x, y, w, h] of [[152, 70, 9, 13], [177, 93, 14, 9], [195, 59, 13, 8], [44, 123, 11, 8], [61, 131, 8, 11]]) {
      ctx.fillStyle = "#554639"; ctx.fillRect(x + 2, y + 3, w, h);
      ctx.fillStyle = "#a36d53"; ctx.fillRect(x, y, w, h);
      ctx.fillStyle = "#ca9170"; ctx.fillRect(x + 1, y + 1, w - 2, Math.floor(h / 2));
    }
  });
</script>

<canvas bind:this={canvas} width="224" height="144" aria-label="林を流れる川と、村に続く木の橋"></canvas>

<style>
  canvas { display:block; width:100%; height:100%; object-fit:cover; image-rendering:pixelated; }
</style>
