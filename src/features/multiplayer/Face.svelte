<script lang="ts">
  import { identities, normalize, skinFor, decodedSkin, rememberDecoded, discardSkin } from "./playerSkins";
  import empty from "./head-empty.png?inline";
  let { name, uuid = null, serverId, size = 32, interactive=false, ring = false }: { name: string; uuid?: string | null; serverId?:string; size?: number; interactive?:boolean; ring?: boolean } = $props();
  const identity=$derived(uuid?normalize(uuid):"");
  let resolvedId=$state("");
  const current=$derived(identity||resolvedId);
  let loaded=$state("");
  const source=$derived(current?decodedSkin(current)??null:null);
  let pending=$state<{id:string;url:string}|null>(null);
  const ready=$derived(!!source||!!current&&loaded===current);
  $effect(() => {
    if(identity){resolvedId="";return}
    const server=serverId,key=name.toLowerCase();
    resolvedId="";
    if(!server)return;
    let active = true;
    let timer:ReturnType<typeof setTimeout>;
    async function load(retry:boolean){
      const resolved=server&&(await identities(server))[key];
      if(!active)return;
      if(!resolved){
        if(retry)timer=setTimeout(()=>void load(false),2600);
        return;
      }
      resolvedId=normalize(resolved);
    }
    void load(true);
    return () => { active = false;clearTimeout(timer); };
  });
  $effect(()=>{
    const id=current;
    if(!id||decodedSkin(id))return;
    let active=true;
    void skinFor(id).then(url=>{if(active&&url)pending={id,url}});
    return ()=>{active=false};
  });
  function show(id:string,url:string){
    if(id!==current)return;
    rememberDecoded(id, url);
    loaded=id;
  }
</script>

<span class={["face", { "ring": ring, "interactive": interactive }]}   style:--head-size="{size}px" style:width="{size}px" style:height="{size}px" title={name}>
  <span class={["placeholder", { "ready": ready, "fresh": !source&&ready }]} aria-hidden="true">
    <img class="fallback" src={empty} alt="" /><span class="initial">{name.slice(0, 1).toUpperCase()}</span>
  </span>
  {#if source}
    <img src={source} class="skin ready" alt={name}/>
  {:else if pending && pending.id===current}
    {const image=$derived(pending)}
    <img src={image.url}   class={["skin", { "ready": ready, "fresh": ready }]} alt={name} onload={()=>show(image.id,image.url)} onerror={()=>{discardSkin(image.id);pending=null;loaded=""}}/>
  {/if}
</span>
<style>
  .face { display:inline-grid;place-items:center;flex:none;position:relative;font-size:calc(var(--head-size) * .4); }
  .face{transition:transform var(--travel) var(--rebound)}
  .skin{position:absolute;inset:0;opacity:0}
  .skin.ready{opacity:1}
  .placeholder{position:absolute;inset:0;pointer-events:none}
  .placeholder.ready{opacity:0}
  @media(prefers-reduced-motion:no-preference){
    .skin.fresh{animation:skin-in var(--image-fade) var(--ease-out)}
    .placeholder.fresh{animation:skin-out var(--image-fade) var(--ease-out)}
    @keyframes skin-in{from{opacity:0}to{opacity:1}}
    @keyframes skin-out{from{opacity:1}to{opacity:0}}
  }
  @media(hover:hover) and (prefers-reduced-motion:no-preference){
    .face:not(.interactive):hover{transform:translateY(-3px)}
    .interactive{transform:translateZ(0);backface-visibility:hidden}
  }
  img { width:100%;height:100%;object-fit:contain;image-rendering:pixelated }
  img.fallback{position:absolute;inset:0;margin:auto;width:75%;height:75%}
  .initial{position:absolute;inset:2px 16% 0 0;display:grid;place-items:center;font-size:.82em;font-weight:600;color:var(--text-1);line-height:1;pointer-events:none}
  .ring {filter:drop-shadow(0 1px 2px var(--ink-0))}
</style>
