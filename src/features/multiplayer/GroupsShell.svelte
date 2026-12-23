<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import GameErrorBanner from "../launch/GameErrorBanner.svelte";
  import ProgressRing from "../../components/ui/ProgressRing.svelte";
  import {slidingSelection} from "../../components/ui/slidingSelection";
  import { useServerDirectory } from "./useServerDirectory.svelte";
  import { useWorldEntry } from "./useWorldEntry.svelte";
  import { eventScope } from "../../lib/eventScope";
  import {invoke} from "@tauri-apps/api/core";
  import { tick, onMount } from "svelte";
  import { ArrowLeft, Check, Bug, Play, Plus, Settings } from "../../icons";
  import SearchField from "../../components/ui/SearchField.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { DownloadProgress, GamePhase, Profile } from "../../types";
  import House from "@lucide/svelte/icons/house";
  import logo from "../../../src-tauri/icons/32x32.png";
  import Menu from "@lucide/svelte/icons/menu";
  import Users from "@lucide/svelte/icons/users-round";
  import Contact from "@lucide/svelte/icons/contact";
  import UserRound from "@lucide/svelte/icons/user-round";
  import Face from "./Face.svelte";
  import GroupView from "./GroupView.svelte";
  import MeView from "../profiles/MeView.svelte";
  import CreateServer from "./CreateServer.svelte";
  import LocalPreview from "./LocalPreview.svelte";
  import { serverRows, worldAction, worldStatus } from "./worldPresentation";
  import {
    createGroup, createHostedWorld,
    type Group, type World, type InviteLink,
  } from "./api";

  let {
    profilePanel, accountOpen=false, onAccount, me, profiles, runStates, releases, gameError, debugVisible,
    onClearGameError, onLogin, onCreateProfile, onLaunch, onStop, onOpenSettings, onOpenDebug, onRequestAdvanced, advancedEnabled,
  }: {
    profilePanel?:import("svelte").Snippet<[Profile,()=>void]>;
    accountOpen?:boolean;
    onAccount?: () => void;
    me: { name: string; uuid: string | null } | null;
    profiles: Profile[];
    runStates: Record<string, { phase: GamePhase; dlProgress: DownloadProgress | null }>;
    releases: string[];
    gameError: string | undefined;
    debugVisible: boolean;
    onClearGameError: () => void;
    onLogin: () => void;
    onCreateProfile: (mcVersion: string, loader: "fabric", name?: string, revision?:string) => Promise<Profile | null>;
    onLaunch: (profile: Profile, quickPlay?: string,retryJoin?:()=>Promise<void>, hostedId?:string) => Promise<void>;
    onStop: (profileId: string) => Promise<void>;
    onOpenSettings: () => void;
    onOpenDebug: () => void;
    onRequestAdvanced: () => void;
    advancedEnabled: boolean;
  } = $props();
  const { t } = createTranslation();

  const directory = useServerDirectory();
  const { refresh, updateGroup } = directory;
  const groups = $derived(directory.groups);
  const servers = $derived(directory.servers);
  const players = $derived(directory.players);
  const unreadable = $derived(directory.unreadable);
  const loaded = $derived(directory.loaded);
  const loadError = $derived(directory.loadError);
  const syncError = $derived(directory.syncError);
  let selected = $state<"servers" | "me" | "details">("servers");
  let active = $state<{ groupId: string; worldId: string } | null>(null);
  let creationGroup: { name: string; id: string } | null = null;
  let createDialog:HTMLDivElement;
  let draft=$state(false);
  function dismissCreate(){
    if(!creating)createDialog.hidePopover();
  }
  let creating = $state(false), creationError=$state("");
  const rows = $derived(serverRows(groups));
  let previewId = $state("");
  let restoreId = "new-world";
  const homeRows = $derived.by(() => {
    const order = new Map(directory.order.map((id, index) => [id, index]));
    return [...rows].sort((a, b) => (order.get(a.world.id) ?? order.size) - (order.get(b.world.id) ?? order.size));
  });
  function owns(group: Group) {
    const compact = (id?: string | null) => id?.replace(/-/g, "").toLowerCase();
    const uuid = compact(me?.uuid);
    return Boolean(uuid && group.members.some((m) => m.role === "owner" && compact(m.uuid) === uuid));
  }
  const target = $derived(rows.find(({ group, world }) => group.id === active?.groupId && world.id === active.worldId));
  const groupProfiles = $derived(new Set(groups.flatMap(({ worlds }) => worlds.map(({ clientProfileId }) => clientProfileId))));
  async function createServer(name: string, groupId: string, memoryMb: number) {
    if (creating) return;
    creating = true;
    try {
      if (!groupId) {
        if (creationGroup?.name !== name) {
          const group = await createGroup(name);
          creationGroup = { name, id: group.id };
        }
        groupId = creationGroup.id;
      }
      const existing = groups.find((group) => group.id === groupId)?.worlds ?? [];
      const updated = await createHostedWorld(groupId, name, memoryMb, true);
      const added = updated.worlds.find(({ id }) => !existing.some((world) => world.id === id));
      updateGroup(updated);
      creationGroup = null;
      if(createDialog.matches(":popover-open"))createDialog.hidePopover();
      if (added) { section="teams"; live=false; query=""; previewId=added.id; details(groupId, added.id); }
      else selected = "servers";
      await refresh();
    } catch(error) {
      if(!createDialog.matches(":popover-open")) {creationError=String(error);}
      throw error;
    } finally {
      creating = false;
    }
  }

  function details(groupId: string, worldId: string) {
    restoreId = `world-menu-${worldId}`;
    active = { groupId, worldId };
    selected = "details";
  }

  async function backHome() {
    selected = "servers";
    await tick();
    (document.getElementById(restoreId) ?? document.getElementById("new-world"))?.focus();
  }

  let brandClicks = $state(0);
  let resetClicks: ReturnType<typeof setTimeout>;
  $effect(()=>()=>clearTimeout(resetClicks));
  let lastBrandClick = -Infinity;
  function goHome(){
    navigate("home");
    if(advancedEnabled)return;
    clearTimeout(resetClicks);
    resetClicks=setTimeout(()=>brandClicks=0,1500);
    const now = performance.now();
    brandClicks = now - lastBrandClick <= 1500 ? brandClicks + 1 : 1;
    lastBrandClick = now;
    if(brandClicks === 7){
      brandClicks = 0;
      onRequestAdvanced();
    }
  }

  function animateTool(event: MouseEvent, kind: "settings" | "debug" | "create"){
    if(matchMedia("(prefers-reduced-motion: reduce)").matches)return;
    const svg=(event.currentTarget as HTMLButtonElement).querySelector("svg");
    if(!svg)return;
    const move=(el:SVGElement,frames:Keyframe[],duration=320)=>{
      el.getAnimations().forEach(a=>a.cancel());
      el.animate(frames,{duration,easing:"cubic-bezier(.22,.75,.22,1)"});
    };
    if(kind==="settings" || kind==="create"){
      const angle=kind==="settings"?60:(draft||closingFromTrigger?-90:90);
      move(svg,[{transform:"rotate(0deg)"},{transform:"rotate("+angle+"deg)"}],390);
    }else if(kind==="debug"){
      for(const path of svg.querySelectorAll("path")){
        const d=path.getAttribute("d");
        const bend=d==="M14.12 3.88 16 2"?"M14.12 3.88 16.9 2.8":d==="m8 2 1.88 1.88"?"m7.1 2.8 2.78 1.08":null;
        if(bend)move(path,[d,bend,d].map(line=>({d:'path("'+line+'")'})),370);
      }
      move(svg,[{transform:"scale(1)"},{transform:"scale(1.14,.84)",offset:.18},{transform:"translateY(-5px) scale(.94,1.1)",offset:.5},{transform:"scale(1.06,.95)",offset:.8},{transform:"scale(1)"}],440);
    }
  }
  let closingFromTrigger=false;
  function createNew() {
    if (closingFromTrigger || createDialog.matches(':popover-open')) {
      closingFromTrigger=false;
      if(draft)dismissCreate();
      return;
    }
    creationError="";
    restoreId = "new-world";
    draft=true;
    void tick().then(()=>{
      if(createDialog.matches(":popover-open"))return;
      const button=document.getElementById("new-world");
      createDialog.showPopover();
      createDialog.querySelector("input")?.focus();
      if (!button) return;
      function place(){
        const rect=button?.getBoundingClientRect();
        if(!rect)return;
        const x=rect.right+8+createDialog.offsetWidth<=innerWidth ? rect.right+8 : rect.left;
        createDialog.style.margin="0";
        createDialog.style.left=Math.max(8,Math.min(x,innerWidth-createDialog.offsetWidth-8))+"px";
        const top=Math.max(8,Math.min(rect.top,innerHeight-480));
        createDialog.style.top=top+"px";
        createDialog.style.maxHeight=(innerHeight-top-12)+"px";
      }
      place();
      const observer=new ResizeObserver(place);
      observer.observe(button);
      window.addEventListener("resize",place);
      createDialog.addEventListener("beforetoggle",()=>{
        // Keep the content mounted until the native top-layer exit finishes.
        requestAnimationFrame(async ()=>{
          await Promise.allSettled(createDialog.getAnimations().map(a=>a.finished));
          if(!createDialog.matches(":popover-open"))draft=false;
        });
        observer.disconnect();
        window.removeEventListener("resize",place);
      },{once:true});
    });
  }

  const entry = useWorldEntry({
    directory, t,
    get account() { return me?.uuid || me?.name || null; },
    get runStates() { return runStates; },
    select(id) { previewId = id; },
    login: () => onLogin(),
    create: (...args) => onCreateProfile(...args),
    cancelClient: (id)=>onStop(id),
    launch: (...args) => onLaunch(...args),
  });
  const { join, stop, playStatus, joinError, entryNotice } = entry;
  const playingWorld = $derived(entry.playingWorld);
  let section = $state<"home" | "teams" | "friends" | "personal">("home");
  const destinations = [
    {id:"home", icon:House}, {id:"teams", icon:Users}, {id:"friends", icon:Contact}, {id:"personal", icon:UserRound}
  ] as const;
  let expanded = $state(true);
  let query = $state("");
  onMount(()=>{
    const events=eventScope();
    async function receive(){
      const link=await invoke<string|null>("take_browser_invitation");
      if(link && events.active){
        navigate("home");
        query=link;
      }
    }
    // Listen first, then collect a link that arrived before this screen existed.
    void events.on("airplane://invitation",()=>void receive())
      .then(()=>{if(events.active)return receive()});
    return events.dispose;
  });
  let guest=$state(false);
  let invite=$state<InviteLink>();
  let inviteError=$state("");
  let accepting=$state(false);
  const isLink=$derived(/^https:\/\/hikyou\.net\/(invite|i)\//.test(query.trim()));
  onMount(()=>{void invoke<boolean>("relay_guest_configured").then(value=>guest=value).catch(()=>guest=false)});
  $effect(()=>{
    const link=query.trim();
    invite=undefined;
    inviteError="";
    if(!isLink)return;
    let active=true;
    void invoke<InviteLink>("preview_invite",{link}).then(result=>{
      if(active)invite=result;
    }).catch(()=>{if(active)inviteError=t("groups.invalid_invitation")});
    return ()=>{active=false};
  });

  async function accept(link:InviteLink){
    if(accepting || !guest || link.url!==query.trim())return;
    if(!me){onLogin();return}
    accepting=true;
    try{
      const group=await invoke<Group>("accept_invite",{link:link.url});
      updateGroup(group);
      const world=group.worlds.find(w=>w.id===link.invite.world.id);
      if(!world || world.hostedHere || world.address)throw new Error("invite_world_conflict");
      if(query.trim()!==link.url)return;
      navigate("home");
      previewId=world.id;
      compactDetail=true;
      await join(group,world);
    }catch{inviteError=t("groups.invalid_invitation")}
    finally{accepting=false}
  }
  let live = $state(false);
  let member = $state("");
  let compactDetail = $state(false);
  const keyOf = (m: {uuid:string|null;name:string}) => (m.uuid || m.name).replace(/-/g,"").toLowerCase();
  const friends = $derived([...new Map(groups.flatMap(g => g.members)
    .filter(m => !me || keyOf(m) !== keyOf(me)).map(m => [keyOf(m), m])).values()]);
  const dates = $derived(new Map(profiles.map(p => [p.id, Date.parse(p.lastLaunchedAt ?? "") || 0])));
  function launched(world:World) { return world.lastSelectedAt ? Date.parse(world.lastSelectedAt) : dates.get(world.clientProfileId ?? "") ?? 0; }
  const recent = $derived([...homeRows].sort((a,b) => launched(b.world)-launched(a.world)));
  const searchable = $derived((section === "home" ? recent : rows).map(({ group, world }) => ({
    group, world,
    terms: [world.name, group.name, ...group.members.map(m => m.name), ...(players[world.id] ?? [])]
      .map(text => text.toLowerCase()),
  })));
  const filtered = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const selected = member || (friends[0] && keyOf(friends[0]));
    return searchable.filter(({group,world,terms}) =>
      (!live || servers[world.id]?.state === "running") &&
      (section !== "friends" || group.members.some(m => keyOf(m) === selected)) &&
      (!needle || terms.some(term => term.includes(needle))));
  });
  const current = $derived(filtered.find(r => r.world.id === previewId) ?? filtered[0]);
  function navigate(id: typeof section) {
    section = id; selected = id === "personal" ? "me" : "servers";
    query = ""; live = false; compactDetail = false;
  }
</script>

<div class={["shell", { "collapsed": !expanded }]}>
  <header>
    <button class="tool" aria-controls="destinations" aria-expanded={expanded} aria-label={t("groups.tools")} onclick={()=>expanded=!expanded}><Menu size={22}/></button>

    <button class="brand" disabled={creating} onclick={goHome} title={t("groups.home")}>
      <img src={logo} width="32" height="32" alt=""/><strong>Hikyou</strong><span>Airplane</span>
    </button>
    {#if brandClicks>=3 && !advancedEnabled}
      <span role="status" class="session-notice progress" data-advanced-progress>{t("advanced_confirm.remaining",{count:7-brandClicks})}</span>
    {/if}
    <div class="utilities">
      {#if debugVisible}<button class="tool" onclick={event=>{animateTool(event,"debug");onOpenDebug()}} aria-label="Debug" title="Debug"><Bug size={20}/></button>{/if}
      <button class="tool" onclick={event=>{animateTool(event,"settings");onOpenSettings()}} title={t("common.settings")} aria-label={t("common.settings")}><Settings size={20}/></button>
      {#if me}
        <button class="user" aria-expanded={accountOpen} aria-label={me.name} onclick={onAccount ?? onLogin}><Face interactive name={me.name} uuid={me.uuid} size={48}/></button>
      {:else}<button onclick={onLogin}>{t("groups.sign_in")}</button>{/if}
    </div>
  </header>
  <nav id="destinations" aria-label={t("groups.rail")} {@attach fromAction(slidingSelection, () => section)}>
    <span class="selection" aria-hidden="true"></span>

      <button id="new-world" title={t("groups.create_server")} aria-label={t("groups.create_server")} onpointerdown={()=>closingFromTrigger=createDialog.matches(':popover-open')} onpointercancel={()=>closingFromTrigger=false} onclick={event=>{animateTool(event,"create");createNew()}} disabled={!loaded || Boolean(loadError)}><Plus size={22}/><span>{t("groups.create_server")}</span></button>
    {#each destinations as item}
      <button data-tab={item.id} disabled={creating} title={t("groups."+item.id)} aria-label={t("groups."+item.id)} aria-current={section === item.id ? "page" : undefined} onclick={()=>navigate(item.id)}><item.icon size={22}/><span>{t("groups."+item.id)}</span></button>
    {/each}
  </nav>
  <div popover="auto" class="creation" bind:this={createDialog} role="region" aria-label={t("groups.create_server")}>
    {#if draft}<div class="draft"><CreateServer groups={groups.filter(owns)} signedIn={Boolean(me)} {onLogin} onCreate={createServer} onCancel={dismissCreate} /></div>{/if}
  </div>
  <main class="place">
    {#if gameError}
      <GameErrorBanner error={gameError} onClose={onClearGameError} />
    {/if}
    {#if creationError}<p role="alert" class="notice">{creationError}</p>{/if}
    {#if syncError}<p class="notice" role="alert">{syncError}</p>{/if}
    {#if loadError}<p class="notice" role="alert">{t("groups.err_load", { reason: loadError })} <button class="link" onclick={refresh}>{t("common.retry")}</button></p>{/if}
    {#each unreadable as broken (broken.id)}<p class="notice">{t("groups.err_server_unreadable", { id: broken.id.slice(0, 8), reason: broken.reason })}</p>{/each}

    {#if selected === "me"}
      <MeView {profilePanel} {me} profiles={profiles.filter(p => !p.mainRevision && !groupProfiles.has(p.id))} {runStates} {releases} {onLogin} {onCreateProfile} onLaunch={(profile) => onLaunch(profile)} {onStop} />
    {:else if selected === "details" && target}
      <div class="back"><button class="tool" aria-label={t("groups.back_to_servers")} title={t("groups.back_to_servers")} onclick={backHome}><ArrowLeft size={22}/></button></div>
      {#key target.group.id + "/" + target.world.id}
        <GroupView
          joined={players[target.world.id]?.some(name=>name.toLowerCase()===me?.name.toLowerCase())??false}
          group={target.group}
          world={target.world}
          {servers}
          {players}
          status={playStatus(target.world)}
          blocked={Boolean(loadError)}
          owner={owns(target.group)}
          {joinError}
          entryNotice={entryNotice[target.world.id]}
          onJoin={(world, viaRelay) => target && join(target.group, world, viaRelay)}
          cancelable={entry.canCancel(target.world)}
          onCancel={entry.cancel}
          onStop={stop}
        />
      {/key}
    {:else}
      <div class={["panes", { "opened": compactDetail && !!current }]}>
        <section class="list">
          <div class="list-heading">
            <h1>{t("groups."+section)}</h1>

          </div>
          <div class="search"><SearchField label={t("groups.find")} bind:value={query} oninput={()=>compactDetail=false}/></div>
          {#if section !== "friends"}
            <button class="live-only" role="switch" aria-checked={live} aria-label={t("groups.running_only")} onclick={()=>live=!live}>
              {t("groups.running_label")}<span aria-hidden="true"><i><Check size={13}/></i></span>
            </button>
          {/if}
          {#if section === "friends"}
            <h3>{t("groups.shared")}</h3>
            <div class="filters">
              {#each friends as person,i}
                <button aria-pressed={member ? member===keyOf(person) : i===0} onclick={()=>member=keyOf(person)}>{person.name}</button>
              {/each}
            </div>
          {/if}
          <div class={{ "results": !!query.trim() }}>
          {#if isLink}
            {#if inviteError}<p role="alert">{inviteError}</p>
            {:else if invite}
              {const link=$derived(invite)}
              <h3>{link.invite.group.name}</h3>
              <div class="invitation">
                <strong>{link.invite.world.name}</strong>
                <span>Minecraft {link.invite.world.mcVersion} · Relay</span>
                {#if guest}
                  <button class="primary" disabled={accepting || !!loadError || !loaded} onclick={()=>accept(link)}>{t("groups.join")}</button>
                {:else}<p>{t("groups.relay_setup")}</p>{/if}
              </div>
            {/if}
          {:else if query.trim()}<h3>{t("groups.results")}</h3>{/if}
          {#each (isLink?[]:filtered) as {group,world}, i (group.id + "/" + world.id)}
            {const state = $derived(servers[world.id]?.state)}
            {const online = $derived(world.hostedHere && state==="running" && !loadError)}
            {const present = $derived(online ? players[world.id] ?? [] : [])}
            {const info = $derived(worldStatus(world,state,present,t("groups.player_name_separator")))}
            {const description = $derived(loadError ? t("groups.state_unavailable") : t("groups."+info.key,info.values))}
            {const progress = $derived(playStatus(world))}
            {#if !query.trim() && section==="home" && (!i || !!launched(filtered[i-1].world)!==!!launched(world))}
              <h3>{t(launched(world)?"groups.recent":"groups.saved")}</h3>
            {:else if !query.trim() && section==="teams" && filtered[i-1]?.group.id!==group.id}
              <h3>{group.name}</h3>
            {/if}
            <div class="server-row">
              <button class="server-details" aria-pressed={current?.world.id===world.id}
                onclick={()=>{previewId=world.id;compactDetail=true}}>
                <span class="server-copy"><strong>{world.name}</strong>
                  {#if online}<span class="lamp" title={t("groups.state_running")} aria-hidden="true"></span>{/if}
                </span>
                <span class="row-meta">
                  <span class="summary">
                    <small>{group.name}</small>
                    {#if !online}<small>{description}</small>{:else if progress && !present.length}<small>{progress}</small>{/if}
                  </span>
                  {#if present.length}
                    <span class="participants" title={present.join(t("groups.player_name_separator"))}>
                      <span class="sr-only">{description}</span>
                      {#each present.slice(0,3) as name (name.toLowerCase())}
                        {const person = $derived(group.members.find(m=>m.name.toLowerCase()===name.toLowerCase()))}
                        <span aria-hidden="true"><Face {name} uuid={person?.uuid} serverId={owns(group)?world.id:undefined} size={28}/></span>
                      {/each}
                      {#if present.length>3}<small aria-hidden="true">+{present.length-3}</small>{/if}
                    </span>
                  {/if}
                </span>
              </button>
            </div>
          {:else}
            {#if !loadError && !isLink}<p>{t(!loaded?"groups.loading_servers":!rows.length?"groups.empty_servers":"groups.nothing")}</p>{/if}
          {/each}
          </div>
        </section>
        {#if current}
          {const {world,group} = $derived(current)}
          {const state = $derived(servers[world.id]?.state)}
          {const action = $derived(state==="stopped" && me && !owns(group) ? null : worldAction(world,state,guest))}
          {const status = $derived(playStatus(world))}
          {const gameRunning=$derived((!playingWorld || playingWorld===world.id) && !!world.clientProfileId && runStates[world.clientProfileId]?.phase==="running")}
          {const joined=$derived(state==="running" && me && players[world.id]?.some(name=>name.toLowerCase()===me.name.toLowerCase()))}
          <section class="detail">
            <div class="heading">
              <button class="return" aria-label={t("groups.back_to_servers")} onclick={()=>compactDetail=false}><ArrowLeft size={20}/></button>
              <div><h2>{world.name}</h2><small>{group.name} · Minecraft {world.mcVersion}</small></div>
              {#if section==="teams"}
                <button id={"world-menu-"+world.id} class="manage" aria-label={t("groups.world_details")} title={t("groups.world_details")} onclick={()=>details(group.id,world.id)}><Settings size={20}/></button>
              {/if}
            </div>
            <div class="body">
              {#key world.id}
                <aside class="peek"><LocalPreview myName={me?.name} {world} owner={owns(group)} {state}/></aside>
              {/key}
            </div>
            <footer>
              <div class="feedback">
              {#if status && !joined && !gameRunning}<p role="status">{status}</p>{/if}
              {#if !gameError && joinError[world.id]}
                <GameErrorBanner error={joinError[world.id]} onClose={() => joinError[world.id] = ""} />
              {/if}
              {#if entryNotice[world.id]}<p role="status">{entryNotice[world.id]}</p>{/if}
              </div>
              {#if joined || gameRunning}<span class="joined-state" role="status">{t(joined?"groups.joined":"groups.game_open")}</span>{:else if entry.canCancel(world)}
              <button class="cancel-launch" onclick={()=>entry.cancel(world)}>{t("common.cancel")}</button>
              {:else}
              <button class="play" disabled={ !action || !!status || !!loadError || !!syncError} onclick={()=>join(group,world)}>
                {#if status}<ProgressRing/>{t("groups.join_preparing")}{:else}<Play size={18} fill="currentColor"/>{t(!action?"groups.state_unavailable":action==="open"?"groups.open_and_play":"groups.join")}{/if}
              </button>
              {/if}
            </footer>
          </section>
        {/if}
      </div>
    {/if}
  </main>
</div>
<style>
  .shell{height:100%;display:grid;grid-template-columns:var(--rail) minmax(0,1fr);grid-template-rows:var(--bar) minmax(0,1fr);flex:1;min-height:0;background:var(--ink-1);color:var(--text-1);font-size:var(--size-meta)}
  header,button,.heading,.filters{display:flex;align-items:center;gap:12px}
  header{grid-column:1/-1;padding:0 16px;position:relative}
  .brand{font:400 var(--size-brand)/28px var(--type-ui);gap:5px;white-space:nowrap;min-height:48px}
  .brand strong{font-weight:700;margin-left:6px}
  .brand span{color:var(--text-2);font-weight:350}
  button{background:none;color:inherit;cursor:pointer;min-height:40px;justify-content:center;border:0;border-radius:24px;padding:0 12px;transition:box-shadow var(--feedback),background-color var(--feedback),transform var(--feedback) var(--ease-out)}
  button:disabled{opacity:.55;cursor:default}
  .invitation{display:grid;justify-items:start;gap:var(--space-3);padding:var(--space-4);overflow-wrap:anywhere}
  .invitation span{color:var(--text-2);font:var(--meta)}
  .search{font:var(--meta);margin:0 4px 4px}
  .results{min-width:0}
  .results h3{margin:12px 8px 8px}
  .utilities{margin-left:auto;display:flex;gap:4px;align-items:center;flex:none}
  .tool,.user{width:40px;height:40px;padding:0;flex:none}
  .user{width:48px;height:48px;border-radius:8px}
  button.user{isolation:isolate;contain:layout;transform:translateZ(0);transform-origin:50% 76%;transition:transform 360ms var(--rebound)}
  @media(hover:hover) and (prefers-reduced-motion:no-preference){
    button.user:hover:enabled{transform:translate3d(0,-3px,0)}
    button.user[aria-expanded=true]:enabled{transform:translate3d(0,1px,0);transition-duration:240ms}
    button.user:active:enabled{transform:translate3d(0,3px,0);transition:transform 100ms var(--ease-out)}
  }
  @media(min-width:760px){
    .shell{transition:grid-template-columns var(--travel) var(--ease-out)}
    .shell.collapsed{grid-template-columns:80px minmax(0,1fr)}
    nav{min-width:0;overflow:hidden;background:var(--ink-1);z-index:3;width:var(--rail);transition:width var(--travel) var(--ease-out),box-shadow var(--enter)}
    .collapsed nav{width:80px}
    nav button{flex:none;white-space:nowrap}
    nav button :global(svg){flex:none;transform-origin:center}
    nav button span{transition:opacity var(--feedback)}
    nav :global(.selection){transition-property:transform}
    .collapsed nav:not(:hover):not(:has(:focus-visible)) button span{opacity:0}
    .collapsed nav:is(:hover,:has(:focus-visible)){width:var(--rail);box-shadow:var(--elevation-8)}
    .collapsed nav #new-world{max-width:100%;margin-left:0}
    .collapsed nav button{flex-direction:row;justify-content:flex-start;padding-inline:18px;gap:12px}
    .tool :global(svg){transition:transform var(--enter) var(--ease-out)}
  }
  nav{padding:12px;display:flex;gap:4px;flex-direction:column}
  nav button{justify-content:flex-start;min-height:var(--rail-item);font:var(--label);padding-inline:20px}
  nav button[aria-current]{color:var(--text-1)}
  .filters [aria-pressed=true]{background:var(--accent-soft);color:var(--text-1)}
  #new-world{background:var(--ink-3);align-self:flex-start;min-height:52px;border-radius:16px;margin:4px 0 24px 4px;white-space:nowrap}
  #new-world:active{background:var(--ink-4)}
  main{min-height:0;overflow:auto;margin:0 12px 12px 0;background:var(--ink-2);border-radius:16px;display:flex;flex-direction:column}
  .back{padding:8px 16px}
  .notice{padding:24px}
  .session-notice.progress{width:fit-content;padding:12px 20px;pointer-events:none;font-variant-numeric:tabular-nums}
  .creation{position:fixed;inset:auto;box-shadow:var(--elevation-8);margin:0;border:0;width:min(432px,94vw);max-height:90vh;overflow:auto;border-radius:16px;padding:0;background:var(--ink-2);color:var(--text-1)}
  .draft{padding:20px}
  .creation{scrollbar-gutter:stable}
  .creation{opacity:0;transform:translateY(-6px);pointer-events:none;
    transition:opacity var(--exit),transform var(--exit) var(--ease-out),
      display var(--exit) allow-discrete,overlay var(--exit) allow-discrete}
  .creation:popover-open{opacity:1;transform:none;pointer-events:auto;transition-duration:var(--enter)}
  @starting-style{.creation:popover-open{opacity:0;transform:translateY(-6px)}}
  nav button{white-space:nowrap;flex-shrink:0}
  nav button :global(svg){flex:none}
  .panes{display:grid;grid-template-columns:clamp(280px,36%,400px) minmax(0,1fr);flex:1;min-height:0}
  .list{overflow:auto;padding:24px 16px}
  .list{scrollbar-width:thin}
  .list-heading h1,.heading h2{font:var(--title)}
  .server-row{animation:hk-arrive var(--enter) var(--ease-out)}
  .back{animation:hk-reveal var(--enter) var(--ease-out)}
  h1,h2,h3,p{margin:0;overflow-wrap:anywhere}
  h1{font-size:var(--size-brand);margin:0}
  .list-heading{display:flex;align-items:center;justify-content:space-between;margin:0 8px 16px;min-height:40px}
  button.live-only,button.live-only:hover:enabled{margin:4px 8px 4px auto;gap:8px;padding:0;min-height:32px;font:var(--meta);color:var(--text-1);background:transparent}
  .live-only span{display:flex;align-items:center;width:40px;height:24px;padding:3px;background:var(--ink-4);border-radius:12px;transition:background var(--feedback)}
  .live-only i{display:grid;place-items:center;width:18px;height:18px;background:var(--text-2);border-radius:50%;transition:transform var(--enter) var(--ease-out),background var(--feedback)}
  .live-only i :global(svg){opacity:0;transition:opacity var(--feedback)}
  .live-only[aria-checked=true] span{background:var(--accent)}
  .live-only[aria-checked=true] i{transform:translateX(16px);background:var(--accent-ink);color:var(--accent)}
  .live-only[aria-checked=true] i :global(svg){opacity:1}
  .live-only:hover span{filter:brightness(1.12)}
  h2{font-size:var(--size-title);line-height:32px}
  h3,small,.list p{color:var(--text-2);font-size:var(--size-meta)}
  h3,.list p{margin:16px 8px 8px}
  .filters{flex-wrap:wrap;gap:8px;margin:0 8px 12px}
  .filters button{background:var(--ink-3);min-height:32px;font-size:var(--size-meta)}
  .server-details{width:100%;border-radius:8px;flex-direction:column;align-items:stretch;gap:4px;text-align:left;padding:12px 16px;min-height:92px}
  .server-details[aria-pressed=true]{background:var(--ink-4)}
  .lamp{width:8px;height:8px;border-radius:50%;background:var(--accent);box-shadow:0 0 0 4px rgb(131 223 175 / 10%);flex:none;margin-right:4px}
  .server-copy,.row-meta{display:flex;justify-content:space-between;align-items:center;gap:8px;overflow-wrap:anywhere}
  .row-meta{align-items:flex-end;min-height:40px}
  .summary{display:grid;min-width:0}
  .participants{display:flex;align-items:center;gap:4px;flex:none}
  .participants > [aria-hidden]{display:flex;animation:hk-reveal var(--enter) var(--ease-out)}
  .server-copy strong{font:var(--heading)}
  .row-meta small{font:var(--meta)}
  .summary small+small{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
  .detail{display:flex;flex-direction:column;min-width:0;min-height:0;background:var(--ink-0);border-radius:16px}
  .heading{padding:20px 24px;border-bottom:1px solid var(--line)}
  .manage{margin-left:auto}
  .body{flex:1;min-height:0;padding:clamp(8px,2vh,24px) 24px;container-type:size}
  .peek{height:100%;min-width:0;animation:preview-in var(--enter) var(--ease-out)}
  @keyframes preview-in{from{opacity:.75;transform:translateY(6px)}}
  footer{padding:16px 24px;display:flex;align-items:center;gap:12px;flex-wrap:wrap;border-top:1px solid var(--line)}
  [role=alert],.notice{color:var(--danger);overflow-wrap:anywhere}
  .feedback{flex:1;min-width:0;overflow-wrap:anywhere;font-size:var(--size-meta)}
  .cancel-launch{background:transparent;color:var(--text-2);min-height:var(--action-height);padding-inline:16px;margin-left:auto}
  .cancel-launch:hover{background:var(--hover-layer);color:var(--text-1)}
  .play{background:var(--accent);color:var(--accent-ink);width:min(176px,100%);flex:none;min-height:var(--action-height);font-weight:600;padding:0 24px;margin-left:auto}
  .play:disabled{opacity:1;background:var(--ink-3);color:var(--text-1)}
  .play:hover:enabled{background:color-mix(in srgb,var(--accent),white 12%)}
  .return{display:none}
  @media(min-width:1240px){
    .panes{grid-template-columns:360px minmax(0,1fr)}
    .body{padding-inline:32px}
  }
  @media(max-width:1040px){
    .shell{grid-template-columns:112px minmax(0,1fr)}
    nav{width:112px}
    nav button{flex-direction:column;gap:4px;justify-content:center;font-size:var(--size-compact);padding:8px 0}
    #new-world{align-self:center;justify-content:center;margin-left:0;width:52px;padding:0}
    .collapsed nav #new-world{align-self:flex-start}
    .collapsed nav:is(:hover,:has(:focus-visible)) #new-world{width:auto;padding-inline:16px}
    .collapsed nav:is(:hover,:has(:focus-visible)) #new-world span{display:inline}
    #new-world span{display:none}
  }
  @media(max-width:759px){
    .shell{grid-template-columns:100%;grid-template-rows:var(--bar) minmax(0,1fr) auto}
    main{grid-row:2;margin:0 8px}
    .collapsed nav button span{display:none}
    .brand{font-size:var(--size-heading)}
    nav{width:100%;flex-direction:row;justify-content:space-evenly;align-items:center;padding:4px}
    nav button{flex:1}
    #new-world{order:1;margin:0;max-width:48px;height:48px}
    .panes{grid-template-columns:100%}
    .opened .list,.panes:not(.opened) .detail{display:none}
    .return{display:flex}
    .heading,.body,footer{padding:12px}
    .search{min-width:0}
  }
</style>
