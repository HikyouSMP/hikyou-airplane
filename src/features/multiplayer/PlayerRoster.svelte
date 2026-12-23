<script lang="ts">
  import { fromAction } from "svelte/attachments";

  import {invoke} from "@tauri-apps/api/core";
  import {slidingSelection} from "../../components/ui/slidingSelection";
  import Plus from "@lucide/svelte/icons/plus";
  import Ellipsis from "@lucide/svelte/icons/ellipsis";
  import Toggle from "../../components/ui/Switch.svelte";
  import SlideEdges from "../../components/ui/SlideEdges.svelte";
  import Crown from "@lucide/svelte/icons/crown";
  import Face from "./Face.svelte";
  import {createTranslation} from "../../lib/i18n.svelte";
  const {t}=createTranslation();
  let strip=$state<HTMLDivElement>();
  type Player={uuid:string|null;name:string;op:boolean;allowed:boolean;banned:boolean};
  let {id,online,running,send,sending}:{id:string;online:string[];running:boolean;send:(command:string)=>Promise<boolean>;sending:boolean}=$props();
  let records=$state<Player[]>([]), failure=$state(""), selected=$state(""), guest=$state(""), pending=$state("");
  type Visit={name:string;uuid:string;last_played:number};
  let visits=$state<Visit[]>([]), historyError=$state(""), all=$state(false), access=$state(false);
  let now=$state(Date.now());
  const day=86400000;
  const past=$derived(visits.filter(v=>!online.some(n=>n.toLowerCase()===v.name.toLowerCase())));
  const sessions=$derived.by(()=>{
    const names=new Set(online.map(n=>n.toLowerCase()));
    return past.filter(v=>{
      const key=v.name.toLowerCase();
      if(now-v.last_played>=7*day||names.has(key))return false;
      names.add(key);return true;
    });
  });
  function ago(time:number){
    const calendarDay=(d:Date)=>Date.UTC(d.getFullYear(),d.getMonth(),d.getDate())/day;
    const days=Math.max(0,calendarDay(new Date(now))-calendarDay(new Date(time)));
    return t(days===0?"groups.today":days===1?"groups.yesterday":"groups.days_ago",{days});
  }
  $effect(()=>{
    const serverId=id;
    void running;
    void online.join(",");
    let active=true;
    const timer=setInterval(()=>now=Date.now(),60000);
    const debounce=setTimeout(async()=>{
      try{
        const result=await invoke<{visits:Visit[];skipped:number}>("hosted_history",{serverId});
        if(active){now=Date.now();visits=result.visits;historyError=result.skipped?t("groups.skipped_visits",{count:result.skipped}):""}
      }catch(e){if(active)historyError=String(e)}
    },300);
    return ()=>{active=false;clearInterval(timer);clearTimeout(debounce)};
  });
  const roster=$derived.by(()=>{
    const entries=new Map(records.map(p=>[p.name.toLowerCase(),p]));
    for(const name of online)if(!entries.has(name.toLowerCase()))entries.set(name.toLowerCase(),{name,uuid:null,op:false,allowed:false,banned:false});

    return [...online.map(name=>entries.get(name.toLowerCase())),...sessions.map(v=>{
      const existing=entries.get(v.name.toLowerCase());
      return existing??{...v,op:false,allowed:false,banned:false};
    })].filter((p):p is Player=>!!p);
  });
  let saved=$state(false);
  const prefix=$props.id();
  function place(menu:HTMLElement,trigger:HTMLButtonElement){
    const rect=trigger.getBoundingClientRect();
    const left=rect.left-menu.offsetWidth-8;
    menu.style.left=Math.max(8,left>=8?left:Math.min(innerWidth-menu.offsetWidth-8,rect.right+8))+"px";
    menu.style.top=Math.max(8,Math.min(rect.top,innerHeight-menu.offsetHeight-8))+"px";
  }
  let refresh=$state(0), whitelist=$state<boolean|null>(null);
  let expected=$state<boolean|null>(null), deadline=0;
  $effect(()=>{
    const serverId=id, active=running;
    if(!active){pending="";expected=null}
    void refresh;
    let current=true, timer:ReturnType<typeof setTimeout>;
    async function poll(){
      try{
        const next=await invoke<{players:Player[];saved:boolean;whitelist:boolean|null}>("hosted_roster",{serverId});
        if(current){
          records=next.players;saved=next.saved;failure="";
          if(next.whitelist===expected||Date.now()>=deadline)expected=null;
          whitelist=next.whitelist;
        }
      }catch(e){if(current){failure=String(e);records=[];whitelist=null;pending=""}}
      if(current&&active)timer=setTimeout(poll,expected!==null&&Date.now()<deadline?160:1800);
    }
    void poll();
    return ()=>{current=false;clearTimeout(timer)};
  });
  let reason=$state(""), failed=$state(false);
  let confirmation=$state<HTMLDialogElement>();
  const verb=$derived(pending.split(" ")[0]);
  const withReason=$derived(verb==="kick"||verb==="ban");
  const target=$derived(pending.split(" ").pop()??"");
  const label=(action:string)=>t("groups.action_"+action.replace(/ /g,"_"));
  const action=$derived(verb==="whitelist"?pending.split(" ").slice(0,2).join(" "):verb);
  $effect(()=>{
    if(pending && confirmation){
      reason="";failed=false;
      confirmation.showModal();
    }
  });
  async function execute(){
    if(!running||sending||!pending)return;
    const line="minecraft:"+pending+(withReason&&reason.trim()?" "+reason.trim():"");
    if(new TextEncoder().encode(line).length>256||/[\r\n]/.test(line)){failed=true;return}
    if(await send(line)){
      if(pending==="whitelist on"||pending==="whitelist off"){
        expected=pending==="whitelist on";
        deadline=Date.now()+2400;
      }
      pending="";guest="";selected="";refresh++;
    }else failed=true;
  }
</script>
<aside>
  <nav class="modes" {@attach fromAction(slidingSelection, () => access?"allowed":"members")} aria-label={t("groups.player_actions")}>
    <span class="selection" aria-hidden="true"></span>
    <button aria-pressed={!access} onclick={()=>{access=false;pending=""}}>{t("groups.members")} · {online.length}</button>
    <button aria-pressed={access} onclick={()=>{access=true;pending=""}}>Whitelist</button>
  </nav>
  <div class="viewport">
  <div class={["strip", { "access": access }]}  bind:this={strip}>
  {#each [false,true] as allowed}
  <div class="page" inert={allowed!==access} aria-hidden={allowed!==access}>
  {#if historyError && !allowed}<p role="alert">{historyError}</p>{/if}
  {#if failure}<p role="alert">{failure}</p>{/if}
  {#if allowed && !failure}<div class="access-panel"><div class="whitelist"><strong>Whitelist{#if saved && whitelist!==null}<small>{t("groups.saved_whitelist")}</small>{/if}</strong>
      {#if whitelist!==null}
        <Toggle label="Whitelist" checked={whitelist} busy={expected!==null} disabled={sending||!running||expected!==null} onchange={value=>{pending="whitelist "+(value?"on":"off");selected=""}}/>
      {:else}<small role="status">{t("groups.unknown_whitelist")}</small>{/if}
    </div>
    <form onsubmit={e=>{e.preventDefault();if(running)pending="whitelist add "+guest}}>
      <input class="field" maxlength="16" required pattern={"[A-Za-z0-9_]{1,16}"} placeholder={t("groups.player_target")} aria-label={t("groups.player_target")} bind:value={guest} oninput={()=>{pending="";selected=""}}/>
      <button class="add" aria-label={t("groups.add_allowed")} title={t("groups.add_allowed")} disabled={!running||sending||!guest}><Plus size={20}/></button>
    </form></div>{/if}
  {#each (allowed?records.filter(p=>p.allowed||p.op||p.banned):roster) as person,i (person.name)}
    {#if !allowed && i===online.length}<h3>{t("groups.recent_players")}</h3>{/if}
    {const visit=$derived(sessions.find(v=>v.name===person.name))}
    {const here=$derived(online.includes(person.name))}
    <div class="person">
      <Face name={person.name} uuid={person.uuid??visit?.uuid} serverId={id} size={32}/>
      <span title={person.name}>{person.name}<small>{here?t("groups.online"):visit&&!allowed?ago(visit.last_played):person.banned?"Ban":person.allowed?"Whitelist":t("groups.offline")}</small></span>
      {#if person.op}<Crown size={18} aria-label="OP" color="var(--warn)"/>{/if}
      <button class="more" title={t("groups.player_actions")} aria-label={t("groups.player_actions")+": "+person.name}
        disabled={!!failure||sending} aria-expanded={selected===person.name}
        popovertarget={prefix+String(allowed)+person.name} onclick={()=>pending=""}><Ellipsis size={20}/></button>
    </div>
    {#if !failure && allowed===access}
      <div class="actions" popover="auto" id={prefix+String(allowed)+person.name}
        ontoggle={e=>{
          const menu=e.currentTarget;
          if(menu.matches(":popover-open")){
            const trigger=menu.previousElementSibling?.querySelector("button");
            if(trigger){selected=person.name;place(menu,trigger);menu.querySelector("button")?.focus()}
          }else if(selected===person.name)selected="";
        }}>
        {#if !running}<small>{t("groups.offline_actions")}</small>{/if}
        {#each (person.banned?["pardon"]:[person.op?"deop":"op",...(here?["kick"]:[]),"ban",person.allowed?"whitelist remove":"whitelist add"]) as verb}
          <button class="text-action" disabled={!running||sending} onclick={e=>{e.currentTarget.parentElement?.hidePopover();pending=verb+" "+person.name}}>{label(verb)}</button>
        {/each}
      </div>
    {/if}
  {/each}
  {#if !allowed}<div>
    <button class="text-action" aria-expanded={all} onclick={()=>all=!all}>{t(all?"groups.hide_history":"groups.all_history")}</button>
    {#if all}
      {#each visits as v(v.uuid)}
        <div class="visit">{v.name}<small>{ago(v.last_played)}</small></div>
      {:else}<small>{t("groups.no_visits")}</small>{/each}
    {/if}
    </div>{/if}
  </div>
  {/each}
  </div>
  <SlideEdges {strip}/>
  </div>
  {#if running && !failure}
    {#if pending}
      <dialog class="confirm" bind:this={confirmation} aria-labelledby={prefix+"action"}
        oncancel={e=>{e.preventDefault();if(!sending)pending=""}}>
        <h2 id={prefix+"action"}>{label(action)}</h2>
        {#if action==="whitelist off"}<p>{t("groups.disable_warning")}</p>
        {:else if action!=="whitelist on"}<p>{t("groups.player_target")} · <strong>{target}</strong></p>{/if}
        {#if withReason}
          <p>{t(verb==="ban"?"groups.ban_effect":"groups.kick_effect")}</p>
          <label>{t("groups.reason")}<input class="field" maxlength="72" bind:value={reason} disabled={sending}/></label>
        {/if}
        {#if failed}<p role="alert">{t("groups.action_failed")}</p>{/if}
        <footer>
          <button class="text-action" disabled={sending} onclick={()=>pending=""}>{t("common.cancel")}</button>
          <button class="primary" disabled={sending} onclick={execute}>{label(action)}</button>
        </footer>
      </dialog>
    {/if}
  {/if}
</aside>
<style>
  aside{min-width:0;max-height:max(300px,calc(100dvh - 220px));padding:4px;display:flex;flex-direction:column}
  .modes,.visit{display:flex;align-items:center;justify-content:space-between;gap:4px;margin:0 0 12px}
  .modes button{flex:1;padding:8px;border-radius:20px;font:var(--label);min-height:40px}
  .modes button[aria-pressed=true]{color:var(--text-1);box-shadow:none}
  h3{font:var(--meta);margin:16px 0 8px;color:var(--text-2)}
  .actions small{max-width:180px;padding:8px}
  .actions button:disabled{opacity:.54;cursor:default}
  .person,form,footer{display:flex;align-items:center;gap:12px}
  form{gap:8px;margin-top:8px}
  .add{flex:none;display:grid;place-items:center;border-radius:50%;width:40px;height:40px;color:var(--accent);background:var(--accent-soft)}
  .add:disabled{opacity:.5}
  .actions{position:fixed;inset:auto;margin:0;border:0;border-radius:16px;min-width:172px;padding:8px;background:var(--ink-3);color:var(--text-1);box-shadow:var(--elevation-8)}
  .actions:popover-open{display:grid}
  .actions button{justify-content:flex-start;min-height:40px;padding-inline:16px;text-decoration:none;text-align:left;border-radius:8px}
  .actions button:hover{background:var(--ink-4)}
  .confirm{width:min(408px,90vw);padding:24px;margin:auto;border:none;border-radius:24px;background:var(--ink-2);color:var(--text-1);box-shadow:var(--elevation-8)}
  .confirm[open]{display:grid;gap:16px;animation:hk-arrive var(--enter) var(--ease-out)}
  .confirm::backdrop{background:var(--scrim)}
  .confirm h2{font:var(--title)}
  .confirm p{font:var(--body);color:var(--text-2);margin:0}
  .confirm strong{color:var(--text-1);font:var(--label)}
  .confirm label{display:grid;gap:8px;font:var(--meta);color:var(--text-2)}
  .confirm input{font:var(--body);color:var(--text-1)}
  footer{justify-content:flex-end}
  .person{width:100%;padding:8px;border-radius:12px;text-align:left;font:var(--label)}
  .more{display:grid;place-items:center;width:36px;height:36px;border-radius:50%;flex:none}
  .more:hover:enabled,.more[aria-expanded=true]{background:var(--ink-3)}
  .modes{flex:none}
  .viewport{position:relative;overflow:clip;min-height:0;display:flex}
  .strip{display:flex;min-width:100%;width:100%;gap:16px}
  .strip.access{transform:translateX(calc(-100% - 16px))}
  .page{flex:0 0 100%;min-width:0;overflow-y:auto;overflow-x:hidden;scrollbar-gutter:stable;padding:0 4px 8px}
  .page[inert]{opacity:0}
  @media(prefers-reduced-motion:no-preference){
    .strip{transition:transform 380ms cubic-bezier(.22,.68,.18,1)}
    .page{transition:opacity 380ms cubic-bezier(.22,.68,.18,1)}
  }
  .access-panel{display:grid;grid-template-columns:minmax(0,1fr);gap:12px;padding:8px 4px 12px}
  .whitelist{display:flex;align-items:center;justify-content:space-between;gap:8px}
  .whitelist strong{min-width:0;overflow-wrap:anywhere}
  .modes :global(.selection){transition:transform 380ms cubic-bezier(.22,.68,.18,1)}
  .person span{flex:1;min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  small{display:block;font:var(--meta);color:var(--text-2)}
  input{flex:1;min-width:0;box-sizing:border-box}
  p{overflow-wrap:anywhere;flex-basis:100%}

</style>
