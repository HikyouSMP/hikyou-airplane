<script module lang="ts">
  import { SvelteMap } from "svelte/reactivity";
  const bases=new SvelteMap<string,string>();
  function savedBase(id:string){
    const stored=bases.get(id)??localStorage.getItem("map-base:"+id);
    return stored && /^-?\d{1,8},-?\d{1,8}$/.test(stored)?stored:"";
  }
  let queue = Promise.resolve();
  const terrain=new Map<string,{value:import("../api").ServerMap;at:number}>();
  function remember(id:string,value:import("../api").ServerMap){
    terrain.delete(id);
    terrain.set(id,{value,at:Date.now()});
    if(terrain.size>16)terrain.delete(Array.from(terrain.keys())[0]);
  }
</script>

<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { Map as MapIcon, RefreshCw } from "../../../icons";
  import { onMount } from "svelte";
  import { createTranslation } from "../../../lib/i18n.svelte";
  import { serverMap, type Marker, type ServerMap, type ServerState } from "../api";
  import { terrainScan } from "./terrainScan";
  import { project } from "./mapMarker";
  import MapMarkerGlyph from "./MapMarkerGlyph.svelte";

  let { id, myName, hostedHere, state: serverState, detailed = false, markers=[],colors={} }: { myName?:string; id: string; hostedHere: boolean; state?: ServerState; detailed?: boolean; markers?:Marker[];colors?:Record<string,number[]> } = $props();
  const { t } = createTranslation();
  const mine=$derived(serverState==="running" && myName ? markers.find(p=>p.name.toLowerCase()===myName?.toLowerCase()):undefined);
  const base=$derived(hostedHere?savedBase(id):"");
  const cacheKey=$derived(id+":"+base);
  function setBase(marker?:Marker){
    const value=marker?Math.floor(marker.x)+","+Math.floor(marker.z):"";
    if(value)localStorage.setItem("map-base:"+id,value);
    else localStorage.removeItem("map-base:"+id);
    bases.set(id,value);
  }
  let frame: HTMLDivElement;
  let hover = $state<{name:string;x:number;y:number}|null>(null);
  let labelWidth = $state(0);
  function locatePlayer(event: PointerEvent){
    const player = event.target instanceof Element ? event.target.closest("g[data-player]") : null;
    const name = player?.getAttribute("data-player");
    if(!player || !name){hover=null;return}
    const bounds=frame.getBoundingClientRect(), glyph=player.getBoundingClientRect();
    hover={name,x:glyph.left+glyph.width/2-bounds.left,y:glyph.top-bounds.top};
  }
  let canvas = $state<HTMLCanvasElement>();
  let visible = $state(false);
  let map = $state.raw<ServerMap | null>(null);
  let failure = $state("");
  let checked = $state(false);
  $effect.pre(()=>{
    map = hostedHere ? (terrain.get(cacheKey)?.value ?? null) : null;
    checked = false;
    failure = "";
  });

  onMount(() => {
    const observer = new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; });
    observer.observe(frame);
    return () => observer.disconnect();
  });

  $effect(() => {
    if (!hostedHere || !visible || (serverState !== "running" && serverState !== "stopped")) return;
    const serverId = id, key=cacheKey, center=base?base.split(",").map(Number):undefined;
    let current = true;
    let pending = false;
    function refresh() {
      if (pending) return;
      pending = true;
      queue = queue.then(async () => {
        if (!current) return;
        try {
          const cached=terrain.get(key);
          if(cached&&Date.now()-cached.at<15000){map=cached.value;checked=true;return}
          const next = await serverMap(serverId,center);
          if (next && (next.width !== 64 || next.height !== 48 || next.colors.length !== 3072)) {
            throw new Error("map_dimensions_invalid");
          }
          if (current) {
            if(next){remember(key,next);map=next}
            failure = !next && map ? "map_temporarily_unavailable" : "";
            checked = true;
          }
        } catch (error) {
          if (current) { checked = true; failure = String(error); }
        } finally {
          pending = false;
        }
      });
    }
    refresh();
    const timer = setInterval(()=>{
      const age = Date.now() - (terrain.get(key)?.at ?? 0);
      if (failure || !map || (serverState === "running" && age >= 45000)) refresh();
    },15000);
    return () => { current = false; clearInterval(timer); };
  });

  $effect(() => {
    if (!canvas || !map) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const image = ctx.createImageData(map.width, map.height);
    map.colors.forEach((rgb, i) => {
      image.data.set([rgb >> 16 & 255, rgb >> 8 & 255, rgb & 255, rgb ? 255 : 0], i * 4);
    });
    ctx.putImageData(image, 0, 0);
  });
</script>

<div class="frame" bind:this={frame}>
  {#if map}
    <canvas bind:this={canvas} width={map.width} height={map.height} aria-label={t("groups.map_saved")}></canvas>
    {#if markers.length && serverState === "running"}
      <svg class="markers" viewBox={`0 0 ${map.width} ${map.height}`} aria-label={t("groups.members")} role="img"
        onpointerover={locatePlayer} onpointerout={()=>hover=null} onpointerleave={()=>hover=null}>
        {#each markers as p (p.name.toLowerCase())}
          {const pos=$derived(project(map,p))}
          {#if pos}<MapMarkerGlyph activityTexture={p.activity==="trading"?map.trading_texture:p.activity==="crafting"?map.crafting_texture:null} name={p.name} position={pos} texture={pos.distant?map.off_limits_texture??map.off_map_texture:pos.outside?map.off_map_texture:map.player_texture} color={colors[p.name.toLowerCase()]}/>{/if}
        {/each}
      </svg>
      {#if hover && markers.some(p=>p.name===hover?.name)}
        <span class="player-label" aria-hidden="true" bind:offsetWidth={labelWidth}
          style:left={`clamp(4px, ${hover.x-labelWidth/2}px, 100% - ${labelWidth+4}px)`}
          style:top={`${hover.y<40?hover.y+32:hover.y-36}px`}>{hover.name}{#if markers.find(p=>p.name===hover?.name)?.activity} · {t("groups."+markers.find(p=>p.name===hover?.name)?.activity)}{/if}</span>
      {/if}
    {/if}
  {:else if !failure}
    {const label = $derived(t(hostedHere && !checked && (serverState === "running" || serverState === "stopped") ? "groups.map_loading" : "groups.map_missing"))}
    {#if hostedHere && !checked && serverState}
      <div class="survey" role="status" aria-label={t("groups.map_loading")}>
        {#if visible}<canvas width="640" height="480" {@attach fromAction(terrainScan)} aria-hidden="true"></canvas>{/if}
      </div>
    {:else}
      <span class="empty" aria-label={label} role="img"><MapIcon size={22} aria-hidden="true" />{#if detailed}<small>{label}</small>{/if}</span>
    {/if}
  {/if}
  {#if failure}<span class={["warning", { "overlay": Boolean(map) }]}  role="status" title={t(map?"groups.map_stale":"groups.map_error")}><RefreshCw size={14}/>{#if !map}{t("groups.map_error")}{/if}</span>{/if}
</div>

{#if hostedHere && detailed && (base || mine)}
  <div class="base-controls">
    {#if mine}
      <button class="text-action" onclick={()=>mine && setBase(mine)}>{t("groups.map_base")}</button>
    {/if}
    {#if base}<button class="text-action" onclick={()=>setBase()}>{t("groups.map_spawn")}</button>{/if}
  </div>
{/if}
<style>
  .base-controls{display:flex;flex-wrap:wrap;gap:8px;justify-content:center}
  .frame { width: min(100%, var(--map-width, 104px)); aspect-ratio: 4/3; position: relative; display: grid; place-items: center; background: var(--ink-3); overflow: hidden; border-radius: 5px; }
  .frame:has(canvas){overflow:visible}
  canvas { width: 100%; height: auto; image-rendering: pixelated;border-radius:inherit }
  .markers {position:absolute;inset:0;width:100%;height:100%;fill:#fff9d1;stroke:#27352b;stroke-width:.35;overflow:visible}
  .player-label{position:absolute;pointer-events:none;max-width:calc(100% - 8px);white-space:nowrap;overflow:hidden;text-overflow:ellipsis;
    padding:4px 10px;border-radius:8px;background:var(--ink-1);color:var(--text-1);font:var(--meta);line-height:20px;box-shadow:var(--elevation-8)}
  @media(prefers-reduced-motion:no-preference){
    .player-label{animation:label-in var(--feedback) var(--ease-out)}
    @keyframes label-in{from{opacity:0;transform:translateY(2px)}}
  }
  .empty { display: grid; place-items: center; gap: 8px; color: var(--text-2); }
  .survey{position:absolute;inset:0;border-radius:inherit}
  .survey canvas{display:block;image-rendering:auto}
  .warning { padding: 3px 6px; text-align: center; color: var(--warn); font-size:var(--size-compact); overflow-wrap: anywhere; }
  .warning{display:flex;align-items:center;gap:8px;justify-content:center;flex-wrap:wrap}
  .warning.overlay { position: absolute; right:8px;top:8px;padding:6px;border-radius:50%;background:var(--ink-1);color:var(--text-2) }
</style>
