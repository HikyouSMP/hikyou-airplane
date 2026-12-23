<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { eventScope } from "../../lib/eventScope";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { Check, Play, Square, Copy, Link2, X } from "../../icons";
  import {openHostedEntry} from "./api";
  import { createTranslation } from "../../lib/i18n.svelte";
  import { createInvite, serverLog, type Group, type ServerState, type World } from "./api";
  import { serverErrorText, worldAction, worldStatus } from "./worldPresentation";
  import PlayerRoster from "./PlayerRoster.svelte";
  import {anchoredPanel} from "../../components/ui/anchoredPanel";


  let { group, world, servers, players, status, blocked, owner, joined, joinError, entryNotice, onJoin, onStop, cancelable, onCancel }: {
    joined:boolean;
    cancelable:boolean;
    onCancel:(world:World)=>void;
    group: Group;
    world: World;
    servers: Partial<Record<string, { state: ServerState }>>;
    players: Record<string, string[]>;
    status: string;
    blocked: boolean;
    owner: boolean;
    joinError: Record<string, string>;
    entryNotice?: string;
    onJoin: (world: World, viaRelay?: boolean) => void;
    onStop: (world: World) => void;
  } = $props();
  import Toggle from "../../components/ui/Switch.svelte";
  import { relayListening } from "./relayListening.svelte";
  const translation = createTranslation();
  const { t } = translation;
  let shareNames=$state(false);
  let relayEnabled=$state(false);
  let guestEnabled=$state(false);
  onMount(()=>{void invoke<boolean>("relay_guest_configured").then(value=>guestEnabled=value).catch(()=>guestEnabled=false)});
  onMount(()=>{void invoke<boolean>("relay_configured").then(value=>relayEnabled=value).catch(()=>relayEnabled=false)});
  const shareId=$props.id();
  const planId=shareId+"-fabric";
  let planTrigger=$state<HTMLButtonElement>();
  let plan=$state<{minecraft:string;missing:string[]}|null>(null);
  let planFailure=$state(false);
  let planSequence=0;
  async function inspectFabric(id:string){
    const request=++planSequence;
    plan=null;
    planFailure=false;
    try{
      const result=await invoke<{minecraft:string;missing:string[]}>("fabric_migration_plan",{serverId:id});
      if(request===planSequence && world.id===id)plan=result;
    } catch {
      if(request===planSequence && world.id===id)planFailure=true;
    }
  }
  let starting=$state(false);
  async function start(){
    if(starting)return;
    starting=true;sendError="";
    try{await openHostedEntry(world.id,true)}
    catch(e){if(String(e)!=="server_start_cancelled")sendError=serverErrorText(e,t)}
    finally{starting=false}
  }

  let invite = $state<{ worldId: string; url: string; name:string; from:string; uuid?:string; sprite?:string } | null>(null);
  const shareUrl=$derived.by(()=>{
    if(!invite)return "";
    const url=new URL(invite.url);
    url.searchParams.set("lang",translation.language?.startsWith("ja")?"ja":"en");
    if(shareNames){
      url.searchParams.set("world",invite.name);
      if(invite.from)url.searchParams.set("from",invite.from);
    }
    if(invite.sprite)url.searchParams.set("skin",invite.sprite);
    return url.href;
  });
  let loadingSkin=$state(false);
  async function toggleSkin(enabled:boolean){
    const target=invite;
    if(!target?.uuid || loadingSkin)return;
    copied=false;
    inviteError="";
    if(!enabled){target.sprite=undefined;return}
    loadingSkin=true;
    try{
      const sprite=await invoke<string>("invite_skin",{inviterId:target.uuid});
      if(invite===target)target.sprite=sprite;
    }catch{inviteError=t("groups.ticket_skin_failed")}
    finally{loadingSkin=false}
  }
  let inviteError = $state("");
  let linkTrigger=$state<HTMLButtonElement>();
  let revealed = $state(false);
  let invitePending = $state<string | null>(null);
  let inviteSequence = 0;
  let copied = $state(false);

  function copyConsole(node:HTMLPreElement){
    node.tabIndex=0;
    const copy=(event:KeyboardEvent)=>{
      if(!(event.ctrlKey||event.metaKey)||event.key.toLowerCase()!=="a"||!lines.length)return;
      event.preventDefault();
      const selection=window.getSelection();
      selection?.selectAllChildren(node);
      void navigator.clipboard.writeText(lines.join("\n")).catch(()=>{inviteError=t("groups.copy_failed")});
    };
    node.addEventListener("keydown",copy);
    return {destroy(){node.removeEventListener("keydown",copy)}};
  }
  let lines = $state<string[]>([]);
  let logError = $state("");
  let logSequence = 0;
  let output=$state<HTMLPreElement>();
  let follow=true;
  $effect(()=>{
    if(stateOf(world)!=="running" || !output)return;
    follow=true;
    const frame=requestAnimationFrame(()=>{if(output) output.scrollTop=output.scrollHeight});
    return ()=>cancelAnimationFrame(frame);
  });
  let editor=$state<HTMLInputElement>();
  let posting=$state(false);
  let serial=$state(0);
  let line=$state(""), sending=$state(false), sendError=$state("");
  $effect(()=>{
    void lines;
    if(output && follow) output.scrollTop=output.scrollHeight;
  });
  async function submitLine(){
    const input=line.trim();
    editor?.focus();
    if(posting || !input || input==="/")return;
    const draft=line;
    posting=true;
    try {
      if(await dispatch(input.startsWith("/")?input.slice(1):"say "+input) && line===draft)line="";
    } finally { posting=false }
  }
  async function send(command:string){
    if(sending || !command.trim())return false;
    sending=true;
    try{return await dispatch(command)}finally{sending=false}
  }
  async function dispatch(command:string){
    sendError="";
    try{
      await invoke("send_hosted_command",{serverId:world.id,line:command.trim()});
      return true;
    }catch(error){sendError=String(error);return false}
  }

  onMount(() => {
    if(!owner||!world.hostedHere)return;
    void loadConsole(world);
    const events = eventScope();
    void events.on<{ id: string; line: string }>("hosted-server://log", (event) => {
      if (event.payload.id === world.id) {serial++; lines = [...lines.slice(-299), event.payload.line];}
    });
    return events.dispose;
  });

  async function loadConsole(world: World) {
    const sequence = ++logSequence;
    const initial=serial; follow=true; lines = []; logError = "";
    try {
      const recent = await serverLog(world.id);
      if (sequence === logSequence) {
        const added=lines.slice(Math.max(0,lines.length-(serial-initial)));
        let overlap=Math.min(added.length,recent.length);
        while(overlap && !added.slice(0,overlap).every((v,i)=>v===recent[recent.length-overlap+i]))overlap--;
        lines = [...recent,...added.slice(overlap)].slice(-300);
      }
    } catch (error) {
      if (sequence === logSequence) logError = String(error);
    }
  }

  async function makeInvite(world: World) {
    if (invitePending) return;
    const sequence = ++inviteSequence;
    invitePending = world.id;
    inviteError = ""; copied = false;
    try {
      const link = await createInvite(group.id, world.id);
      if (sequence === inviteSequence) invite = { worldId: world.id, url: link.url, name:link.invite.world.name, uuid:link.invite.inviter?.uuid??undefined, from:link.invite.inviter?.name??"" };
    } catch (error) {
      if (sequence === inviteSequence) inviteError = serverErrorText(error, t);
    } finally {
      if (sequence === inviteSequence) invitePending = null;
    }
  }

  $effect(()=>{
    if(world.hostedHere && servers[world.id]?.state!=="running"){
      inviteSequence++;
      invitePending=null;invite=null;revealed=false;
    }
  });

  async function copy() {
    if(!invite)await makeInvite(world);
    if (!invite) return;
    inviteError="";
    try { await navigator.clipboard.writeText(shareUrl); copied = true; setTimeout(() => (copied = false), 1600); }
    catch { copied = false; inviteError = t("groups.copy_failed"); }
  }

  function stateOf(world: World) {
    return world.hostedHere ? servers[world.id]?.state ?? "unavailable" : "remote";
  }
  const activity = $derived(worldStatus(world, servers[world.id]?.state, players[world.id] ?? [], t("groups.player_name_separator")));
</script>

<section class="group">
  <header class="head">
    <div class="title">
      <h1>{group.name}</h1>
    </div>

  </header>

  {#if world}
    {const state = $derived(stateOf(world))}
    {const action = $derived(worldAction(world, servers[world.id]?.state))}
    <div class="layout">
    <section class="world" aria-labelledby="active-world-name">
      <div class="server-title"><h2 id="active-world-name">{world.name}</h2>
        {#if owner && world.hostedHere && (state==="running" || state==="starting" || state==="preparing")}
          <button class="stop-server" title={t("groups.stop")} onclick={()=>onStop(world)}><Square size={12} fill="currentColor"/>{t("groups.stop")}</button>
        {:else if owner && world.hostedHere && state==="stopped"}
          <button class="secondary" disabled={starting || !!status} onclick={start}><Play size={16}/>{t("groups.start_only")}</button>
        {/if}
      </div>

      <p class="status" role="status">{#key state}<span class="change">{owner && state==="running" ? t("groups.state_running") : t(`groups.${activity.key}`, activity.values)}</span>{/key}</p>
      <div class="buttons">
        {#if (joined && state==="running") || status===t("groups.game_open") || status===t("groups.client_running")}
          <span class="joined-state" role="status">{joined?t("groups.joined"):status}</span>
        {:else if cancelable}
          <button class="ghost" onclick={()=>onCancel(world)}>{t("common.cancel")}</button>
        {:else if action || status}
          <button class="primary" disabled={blocked || Boolean(status) || !action} onclick={() => onJoin(world)}>
            {#key status}<span class="change">{status || (action === "open" ? t("groups.open_world") : action === "local" ? t("groups.play_here") : action === "join" ? t("groups.join") : t("groups.play"))}</span>{/key}
          </button>
        {/if}
        {#if owner && world.hostedHere && state==="stopped"}
          <button class="ghost" bind:this={planTrigger} popovertarget={planId}>{t("groups.fabric_check")}</button>
          <div popover="auto" {@attach fromAction(anchoredPanel, () => ()=>planTrigger)} data-below="true" class="panel" id={planId}
            onbeforetoggle={event=>{if(event.newState==="open")void inspectFabric(world.id);else planSequence++}}>
            <div class="panel-title">
              <strong>Fabric · Minecraft {plan?.minecraft??world.mcVersion}</strong>
              <button class="ghost" aria-label={t("common.close")} popovertarget={planId} popovertargetaction="hide"><X size={18}/></button>
            </div>
            <p role="status">{planFailure?t("groups.fabric_failed"):!plan?t("groups.fabric_wait"):plan.missing.length?t("groups.fabric_missing")+" "+plan.missing.join(", "):t("groups.fabric_available")}</p>
            <p class="status">{t("groups.fabric_preview")}</p>
          </div>
        {/if}
        {#if (state === "running" && owner) || (!world.hostedHere && world.address)}
          <div class="share">
            <button class="ghost" title={t("groups.invite_link")} disabled={!!invitePending || loadingSkin} onclick={copy}>
              {#if copied}<Check size={16}/>{t("groups.copied")}{:else}<Copy size={16}/>{t("groups.copy_link")}{/if}
            </button>
            <button class="ghost" type="button" disabled={!!invitePending} aria-expanded={revealed}
              bind:this={linkTrigger} popovertarget={shareId}><Link2 size={16}/>{t(revealed?"groups.hide_link":"groups.show_link")}</button>
            <div popover="auto" {@attach fromAction(anchoredPanel, () => ()=>linkTrigger)} data-below="true" class="panel" id={shareId} onbeforetoggle={e=>{
                revealed=e.newState==="open";
                if(revealed&&!invite)void makeInvite(world);
              }}>
              <div class="panel-title"><strong>{t("groups.invite_link")}</strong><button class="ghost" aria-label={t("common.close")} popovertarget={shareId} popovertargetaction="hide"><X size={18}/></button></div>
              {#if relayEnabled && owner && world.hostedHere && state==="running"}
                {#if relayListening.world===world.id}
                  {#if guestEnabled}<button class="ghost" disabled={blocked || Boolean(status)} onclick={()=>onJoin(world,true)}>{t("groups.relay_trial")}</button>{/if}
                  <button class="ghost" disabled={relayListening.stopping} onclick={()=>relayListening.stop()}>{t(relayListening.stopping?"groups.relay_stopping":"groups.relay_stop")}</button>
                {:else}
                  <button class="ghost" disabled={!!relayListening.world} onclick={()=>relayListening.listen(world.id)}>{t("groups.relay_listen")}</button>
                {/if}
              {/if}
              <div class="ticket-public"><span>{t("groups.ticket_public")}</span><Toggle label={t("groups.ticket_public")} checked={shareNames} onchange={value=>{shareNames=value;copied=false}}/></div>
              {#if invite?.uuid}
                <div class="ticket-public"><span>{t("groups.ticket_skin")}</span><Toggle label={t("groups.ticket_skin")} checked={!!invite.sprite} busy={loadingSkin} disabled={loadingSkin} onchange={toggleSkin}/></div>
              {/if}
              {#if revealed && invite}<input class="field" aria-label={t("groups.invite_link")} readonly value={shareUrl}/>{/if}
            </div>
          </div>
        {/if}
      </div>
      {#if joinError[world.id]}<p class="error" role="alert">{joinError[world.id]}</p>{/if}
      {#if entryNotice}<p class="status" role="status">{entryNotice}</p>{/if}
      {#if inviteError}<p class="error" role="alert">{inviteError}</p>{/if}
      {#if relayListening.failure(world.id)}<p class="error" role="alert">{serverErrorText(relayListening.failure(world.id),t)}</p>{/if}

      <p class={["hint", { "concealed": !((state==="running" && owner) || (!world.hostedHere && world.address)) }]}>{world.hostedHere?t(relayListening.world===world.id?"groups.relay_active":relayEnabled?"groups.relay_share":"groups.invite_no_relay"):t("groups.invite_ready")}</p>
      {#key world.id}
        <section class="management">
          <p class="hint">Minecraft {world.mcVersion}</p>
          {#if owner && world.hostedHere && state !== "unavailable"}
            <h3>{t("groups.console")}</h3>
            {#if sendError}<p class="error" role="alert">{sendError}</p>{/if}

              {#if logError}<p class="error" role="alert">{logError}</p>{:else}
                <div class={["terminal", { "live": state==="running" }]}>
                <pre {@attach fromAction(copyConsole)} class="console" bind:this={output} onscroll={e=>{const el=e.currentTarget;follow=el.scrollHeight-el.clientHeight-el.scrollTop<8}} aria-label={t("groups.console")}>{#each lines as entry,i (serial-lines.length+i)}<span class={{ fresh: serial-lines.length+i>=0 }}>{entry}</span>{:else}{t("groups.console_empty")}{/each}</pre>
                  <form class="composer" inert={state!=="running"} aria-hidden={state!=="running"} onsubmit={e=>{e.preventDefault();void submitLine()}}>
                    <input class="field" maxlength="242" bind:this={editor} bind:value={line} aria-label={t("groups.console")} placeholder={t("groups.console_hint")} autocomplete="off"/>
                    <button class="secondary" disabled={posting || !line.trim()}>{t(line.trimStart().startsWith("/")?"groups.execute":"groups.send")}</button>
                  </form>
                </div>
              {/if}
          {/if}
        </section>
      {/key}
    </section>
    {#if owner && world.hostedHere}
      <PlayerRoster id={world.id} online={players[world.id]??[]} running={state==="running"} {sending} {send}/>
    {:else}
      <aside><h3>{t("groups.members")}</h3>{#each group.members as m}<p>{m.name}</p>{/each}</aside>
    {/if}
    </div>
  {/if}
</section>

<style>
  .change { display: inline-block; }
  @media (prefers-reduced-motion: no-preference) {
    .change, .panel:popover-open { animation: arrive 160ms cubic-bezier(.2,0,0,1); }
    @keyframes arrive { from { opacity: .25; transform: translateY(2px); } }
  }
  .group {
    padding: 0 clamp(16px, 3%, 32px) 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 1320px;
    margin-inline: auto;
  }
  .head { display: flex; flex-wrap: wrap; align-items: flex-start; justify-content: space-between; gap: 12px; }
  .title { min-width: 0; }
  h1, h2, p { margin: 0; overflow-wrap: anywhere; }
  h1 { font-size:var(--size-heading); font-weight: 600; }
  .layout{display:grid;grid-template-columns:minmax(0,1fr) 304px;gap:32px;align-items:start}
  .group{width:100%;container-type:inline-size}
  .layout :global(aside){position:sticky;top:16px}
  @container(max-width:680px){.layout{grid-template-columns:minmax(0,1fr)}.layout :global(aside){position:static}}
  .world { display: flex; flex-direction: column; gap: 8px; min-width:0; }
  .world h2 { font:var(--title); }
  .status { color: var(--text-2); font-size:var(--size-label); }
  .hint { color: var(--text-2); font-size:var(--size-meta); line-height: 1.55; }

  .buttons { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .buttons { min-height:44px; }

  .share{display:flex;flex-wrap:wrap;gap:4px;white-space:nowrap}
  .group{flex:1;min-height:0}
  @container(min-width:681px){
    .layout{flex:1;min-height:0;grid-template-rows:minmax(0,1fr)}
    .layout .world{height:100%;min-height:0}
    .layout .management{display:flex;flex-direction:column;flex:1;min-height:0}
    .management h3{margin-block-end:0}
    .management .terminal{flex:1;min-height:164px}
    .terminal pre.console{position:absolute;inset:0;height:auto;margin:0}
    .layout :global(aside){max-height:100%}
  }
  .share button{justify-content:center;padding-inline:8px}
  .share>button.ghost{background:transparent;color:var(--text-2);font:var(--meta);gap:8px}
  .share>button.ghost:hover:enabled{background:var(--hover-layer);color:var(--text-1)}
  .server-title{display:flex;align-items:center;justify-content:space-between;gap:16px}
  .stop-server{display:flex;align-items:center;gap:8px;flex:none;height:36px;padding:0 16px;border-radius:20px;color:var(--text-2);background:var(--ink-3);font:var(--label);cursor:pointer;transition:color var(--feedback),background var(--feedback)}
  .stop-server:hover{background:var(--ink-4);color:var(--danger)}
  .ticket-public{display:flex;align-items:center;justify-content:space-between;gap:12px;margin:12px 0;font:var(--meta)}
  .panel{position:fixed;inset:auto;width:min(360px,90vw);border:0;border-radius:16px;padding:16px;margin:0;background:var(--ink-3);color:var(--text-1);box-shadow:var(--elevation-8)}
  .panel-title{display:flex;align-items:center;justify-content:space-between;margin-bottom:12px}
  .panel input{width:100%}
  @media(prefers-reduced-motion:no-preference){
    .group{animation:manage-in var(--enter) var(--ease-out)}
    @keyframes manage-in{from{opacity:.6;transform:translateY(10px)}}
  }

  .management { min-width:0; color: var(--text-2); font-size:var(--size-meta); }
  .management h3{font:var(--heading);margin-right:auto}
  .management > :not(summary) { margin-top: 8px; }
  .terminal{position:relative}
  .terminal pre.console{padding-bottom:100px;scroll-padding-bottom:100px}
  .composer{opacity:0;transform:translateY(10px);pointer-events:none}
  .terminal:not(.live) pre.console{padding-bottom:16px}
  .live .composer{opacity:1;transform:none;pointer-events:auto}
  @media(prefers-reduced-motion:no-preference){
    .composer{transition:transform 240ms var(--ease-out),opacity 155ms ease}

  }
  .concealed{visibility:hidden}
  .server-title{min-height:44px}
  .composer{position:absolute;inset:auto 20px 12px 12px;display:flex;align-items:center;padding:6px 8px;gap:4px;border-radius:28px;background:var(--ink-3);box-shadow:var(--elevation-8)}
  .composer input.field{flex:1;border-radius:22px;background:transparent}
  .console span{display:block;min-height:1lh}
  @media(prefers-reduced-motion:no-preference){
    .fresh{animation:line-in 140ms cubic-bezier(.22,.7,.28,1)}
    @keyframes line-in{from{opacity:.52;transform:translateY(3px)}}
  }
  .console { height:clamp(196px,calc(100dvh - 428px),560px); scrollbar-gutter:stable; overflow: auto; padding: 12px; border-radius: 8px; background: var(--ink-0); color: var(--text-1); font:var(--code); white-space: pre-wrap; overflow-wrap: anywhere; }
  .error { color: var(--danger); font-size:var(--size-meta); }

  .composer input.field:focus-visible{outline:none;box-shadow:none}
  .composer:focus-within{background:var(--ink-4)}

  button:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
</style>
