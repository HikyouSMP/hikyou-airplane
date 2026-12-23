<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import Trophy from "@lucide/svelte/icons/trophy";
  import HeartCrack from "@lucide/svelte/icons/heart-crack";
  import {invoke} from "@tauri-apps/api/core";
  import {locatorColor,loginColors} from "./map/locatorColor";
  import {serverLog} from "./api";
  import { onMount } from "svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import ServerMap from "./map/ServerMap.svelte";
  import { hostedActivity, type Activity, type ServerState, type World } from "./api";
  let {world,state:serverState,owner,myName}:{myName?:string;world:World; state?:ServerState; owner:boolean}=$props();
  const translation=createTranslation();
  const {t}=translation;
  function eventText(event:Activity["events"][number]){
    if(event.kind==="chat")return {before:"",after:" "+event.text};
    const line=translation.language.startsWith("ja") ? event.japanese_title??event.text : event.text;
    const index=line.indexOf(event.player);
    return index<0?{before:"",after:" "+line}:{before:line.slice(0,index),after:line.slice(index+event.player.length)};
  }
  let frame:HTMLElement, visible=$state(false), data=$state<Activity|null>(null), error=$state("");
  function followActivity(node:HTMLOListElement){
    let follow=true;
    const track=()=>{follow=node.scrollHeight-node.scrollTop-node.clientHeight<8};
    const scroll=()=>{if(follow)node.scrollTop=node.scrollHeight};
    const observer=new MutationObserver(scroll);
    observer.observe(node,{childList:true});
    const resize=new ResizeObserver(scroll);
    resize.observe(node);
    node.addEventListener("scroll",track);
    scroll();
    return {destroy(){resize.disconnect();observer.disconnect();node.removeEventListener("scroll",track)}};
  }
  let events=$state.raw<Activity["events"]>([]);
  let colors=$state.raw<Record<string,number[]>>(Object.create(null));
  const recent=$derived.by(()=>{
    const occurrences=new Map<string,number>();
    return events.map(entry=>{
      const signature=JSON.stringify(entry);
      const count=occurrences.get(signature)??0;
      occurrences.set(signature,count+1);
      return {entry,key:signature+":"+count};
    });
  });
  onMount(()=>{
    let intersecting=false;
    const sync=()=>{visible=intersecting && !document.hidden};
    const observer=new IntersectionObserver(([entry])=>{intersecting=entry.isIntersecting;sync()});
    observer.observe(frame); document.addEventListener("visibilitychange",sync);
    return ()=>{observer.disconnect(); document.removeEventListener("visibilitychange",sync)};
  });
  $effect(()=>{
    const id=world.id, live=serverState==="running";
    if (!visible || !owner || !world.hostedHere) return;
    let current=true, timer:ReturnType<typeof setTimeout>;
    let previousNames="",retryAt=0;
    async function updateColors(snapshot:Activity){
      const names=snapshot.markers.map(m=>m.name.toLowerCase()).sort().join(",");
      if(!names){previousNames="";return}
      if(previousNames===names && Date.now()<retryAt)return;
      previousNames=names;
      retryAt=Date.now()+15000;
      try{
        const {players}=await invoke<{players:{name:string;uuid:string|null}[]}>("hosted_roster",{serverId:id});
        if(!current||previousNames!==names)return;
        const next:Record<string,number[]>=Object.create(null);
        for(const player of players){
          const rgb=player.uuid && locatorColor(player.uuid);
          if(rgb)next[player.name.toLowerCase()]=rgb;
        }
        if(snapshot.markers.some(m=>!next[m.name.toLowerCase()])){
          Object.assign(next,loginColors(await serverLog(id)));
          if(!current||previousNames!==names)return;
        }
        colors=next;
        if(snapshot.markers.every(m=>next[m.name.toLowerCase()]))retryAt=Infinity;
      }catch{if(current)colors=Object.create(null)}
    }
    async function refresh() {
      try {
        const snapshot=await hostedActivity(id);
        if(current){
          const next=snapshot.events;
          if(JSON.stringify(next)!==JSON.stringify(events))events=next;
          data=snapshot;error="";
          void updateColors(snapshot);
        }
      }
      catch(e){if(current)error=String(e);}
      if(current && live) timer=setTimeout(refresh,650);
    }
    void refresh(); return ()=>{current=false;clearTimeout(timer)};
  });
</script>
<section bind:this={frame} class={{ "has-activity": owner && world.hostedHere }}>
  <ServerMap myName={data?.saved_positions ? undefined : myName} id={world.id} hostedHere={world.hostedHere} state={serverState} detailed {colors} markers={error?[]:data?.markers ?? []}/>
  {#if data?.saved_positions}
    <small>{t(data.markers.length ? "groups.saved_positions" : "groups.waiting_positions")}</small>
  {/if}
  {#if owner && world.hostedHere}
    <div class="activity">
    <h3>{t("groups.recent_activity")}</h3>
    {#if error}<p role="alert">{t("groups.activity_error")} ({error})</p>
    {:else if data}
      {#if data.marker_error}<p role="status">{t("groups.marker_error")}</p>{/if}
      <ol {@attach fromAction(followActivity)}>{#each recent as {entry,key} (key)}
        {const message=$derived(eventText(entry))}
        <li class={{ "death": entry.kind==="death" }}><time>{entry.time.slice(0,5)}</time><span>{#if entry.kind==="advancement"}<Trophy size={16} aria-hidden="true"/>{:else if entry.kind==="death"}
          <HeartCrack size={16} aria-hidden="true"/>
        {/if}{message.before}<strong>{entry.player}</strong>{message.after}</span></li>
      {:else}<li>{t("groups.activity_empty")}</li>{/each}</ol>
    {/if}
    </div>
  {/if}
</section>
<style>
  section {--map-width:min(100%, 84cqh, 56vh);height:100%;min-height:0;display:flex;flex-direction:column;align-items:center;gap:clamp(4px,2cqh,16px)}
  section.has-activity {--map-width:min(100%, 56vh, max(0px, 100cqh - 120px))}
  section :global(.frame){flex:none;min-height:0}
  .activity {flex:1;display:flex;flex-direction:column;min-height:0}
  @container (height < 320px){section.has-activity{--map-width:min(100%,46cqh)}}
  
  section .activity {width:100%}
  .activity {min-width:0}
  small{font:var(--meta);color:var(--text-2)}
  h3 {font-size:var(--size-label);margin:0 0 8px;font-weight:600}
  ol {list-style:none;padding:0;margin:0;flex:1;min-height:0;overflow:auto;scrollbar-gutter:stable;overflow-anchor:none}
  li,p {display:flex;gap:12px;align-items:baseline;padding-block:5px;font-size:var(--size-meta);line-height:1.55;overflow-wrap:anywhere}
  time {color:var(--text-2);font-size:var(--size-compact);font-variant-numeric:tabular-nums}
  li :global(svg){display:inline;vertical-align:middle;color:var(--warn);margin-right:8px}
  strong {font-weight:600}
  .death{color:var(--text-2)}
  .death :global(svg){color:var(--danger)}
  @media(prefers-reduced-motion:no-preference){li{animation:activity-in 150ms var(--ease-out)} @keyframes activity-in{from{opacity:0}}}

</style>
