<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { untrack } from "svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { Plus, Check, ArrowLeft } from "../../icons";
  import SearchField from "../../components/ui/SearchField.svelte";
  import Lock from "@lucide/svelte/icons/lock";
  import Trash2 from "@lucide/svelte/icons/trash-2";
  import Toggle from "../../components/ui/Switch.svelte";
  import ProgressRing from "../../components/ui/ProgressRing.svelte";
  import ModIcon from "./ModIcon.svelte";
  import ModFailureDetails from "./ModFailureDetails.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import { useModTemplate } from "./state/useModTemplate.svelte";
  import { folderLabel, type TemplateEntry } from "./model/modTemplate";
  import type { ModSearchResult } from "../../types";
  import { anchoredPanel } from "../../components/ui/anchoredPanel";
  import { fabricDefaults, requiredVia } from "./model/clientDefaults";

  let { onClose, shared:model=useModTemplate() }: { onClose?:()=>void; shared?:ReturnType<typeof useModTemplate> }=$props();
  const {t}=createTranslation();
  const popupId=$props.id();
  let anchor=$state<HTMLDivElement>();
  let field=$state<HTMLInputElement>();
  let popup:HTMLDivElement;
  let query=$state("");
  let open=$state(false), loading=$state(false), failed=$state(false);
  let results=$state<ModSearchResult[]>([]);
  let categories=$state<Record<string,string[]>>({});
  let disabledRows=$state<TemplateEntry[]>([]);
  let request=0;
  const entries=$derived(model.snapshot?.entries??[]);
  const folders=$derived(model.snapshot?.folders??[]);
  const revision=$derived(model.snapshot?.revision);
  const defaults=$derived(fabricDefaults(entries));
  let reviewing=$state<string>();
  async function restoreDefaults(){
    if(!revision || reviewing!==revision || model.busy)return;
    await model.save(defaults.next,folders);
    reviewing=undefined;
    if(!model.failure){
      disabledRows=[];
      query="";
    }
  }
  const needle=$derived(query.trim().toLowerCase());
  const enabled=(id:string)=>id===requiredVia?.projectId||entries.some(e=>e.projectId===id && (!e.loaders || e.loaders.includes("fabric")));
  const rows=$derived([...entries.filter(e=>enabled(e.projectId)),...disabledRows.filter(e=>!enabled(e.projectId))].sort((a,b)=>a.name.localeCompare(b.name,"en",{sensitivity:"base"})||a.projectId.localeCompare(b.projectId)));
  const projects=$derived(rows.map(row=>row.projectId).join(","));
  const visible=$derived(rows.filter(e=>e.name.toLowerCase().includes(needle)||e.projectId.toLowerCase()===needle));
  const priority=["optimization","utility","library","performance","adventure","decoration","equipment","food","magic","management","minigame","mobs","social","storage","technology","transportation","worldgen"];
  function label(entry:TemplateEntry){
    if(entry.folderId)return folderLabel(folders,entry.folderId);
    const tags=categories[entry.projectId];
    const tag=priority.find(k=>Array.isArray(tags)&&tags.includes(k));
    if(!tag)return t("mod_template.other");
    if(tag==="optimization"||tag==="performance")return t("mod_template.performance");
    if(tag==="utility")return t("mod_template.utility");
    return tag[0].toUpperCase()+tag.slice(1);
  }
  const sections=$derived.by(()=>{
    const groups=new Map<string,TemplateEntry[]>();
    for(const entry of visible){
      if(entry.projectId===requiredVia?.projectId)continue;
      const name=label(entry);
      const bucket=groups.get(name)??[];
      bucket.push(entry);
      groups.set(name,bucket);
    }
    return [...groups].sort(([a],[b])=>a.localeCompare(b));
  });
  $effect(()=>{
    if(!projects)return;
    let current=true;
    void untrack(()=>invoke<Record<string,string[]>>("client_categories")).then(value=>{
      if(current)categories={...categories,...value};
    }).catch(()=>{ /* Labels are optional; the local list remains usable offline. */ });
    return ()=>{current=false};
  });

  async function toggle(entry:TemplateEntry,on:boolean){
    if(model.busy)return;
    const old=entries.find(e=>e.projectId===entry.projectId);
    const others=entries.filter(e=>e.projectId!==entry.projectId);
    if(!on)disabledRows=[...disabledRows.filter(e=>e.projectId!==entry.projectId),entry];
    if(on){
      const loaders=old?.loaders?[...new Set([...old.loaders,"fabric"])]:entry.loaders;
      await model.save([...others,{...(old??entry),loaders}],folders);
    }else{
      const remaining=old?.loaders?.filter(l=>l!=="fabric")??["forge","quilt","neoforge"];
      if(remaining.length)others.push({...entry,loaders:remaining});
      await model.save(others,folders);
    }
  }

  async function remove(entry:TemplateEntry){
    if(model.busy)return;
    if(enabled(entry.projectId))await toggle(entry,false);
    if(!model.failure)disabledRows=disabledRows.filter(row=>row.projectId!==entry.projectId);
  }

  function close(){
    ++request;
    if(popup.matches(":popover-open"))popup.hidePopover();
    open=false;
  }
  function clear(){
    close();
    query="";
    field?.focus();
  }
  async function search(){
    if(!anchor||!needle||requiredVia?.name.toLowerCase().includes(needle)||visible.length||loading||open||!model.snapshot)return;
    const id=++request;
    results=[];failed=false;loading=true;
    popup.style.width=anchor.getBoundingClientRect().width+"px";
    popup.showPopover();
    try{
      const hits=await invoke<ModSearchResult[]>("search_modrinth",{query:query.trim(),loader:"fabric",mcVersion:""});
      if(request===id)results=hits;
    }catch{if(request===id)failed=true}
    finally{if(request===id)loading=false}
  }
  async function add(mod:ModSearchResult){
    await toggle({projectId:mod.project_id,name:mod.title,iconUrl:mod.icon_url??null,loaders:["fabric"],folderId:null},true);
    if(model.failure){close();return}
    clear();
  }
  function step(direction:number){
    const choices=[...popup.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
    const at=choices.findIndex(b=>b===document.activeElement);
    if(at+direction<0)field?.focus();else choices[at+direction]?.focus();
  }
  function key(event:KeyboardEvent){
    if(event.isComposing)return;
    if(event.key==="Escape"&&open){event.preventDefault();close();field?.focus()}
    if(event.key==="Enter"&&event.target===field){event.preventDefault();void search()}
    if(open&&(event.key==="ArrowDown"||event.key==="ArrowUp")){
      event.preventDefault();step(event.key==="ArrowDown"?1:-1);
    }
  }
</script>

<section class="template-editor">
  {#if onClose}<header><button class="tool" title={t("common.back")} onclick={onClose}><ArrowLeft size={18}/></button><h2>{t("mod_template.title")}</h2></header>{/if}
  {#if model.failure}<div role="alert">{t("mod_template.failed")} <button class="text-action" onclick={()=>model.load()}>{t("common.retry")}</button><ModFailureDetails failures={[model.failure]}/></div>{/if}
  {#if model.snapshot?.migrationRequired && model.snapshot.legacyEntries.length}
    <p>{t("mod_template.legacy")} <button class="text-action" disabled={model.busy} onclick={()=>model.save(model.snapshot?.legacyEntries??[],[])}>{t("mod_template.copy_legacy")}</button></p>
  {/if}
  {#if revision}
    {#if reviewing===revision}
      <div class="preset">
        <p>{t("mod_template.preview_defaults",{total:defaults.total,added:defaults.added})}</p>
        {#if defaults.removed.length}<p>{t("mod_template.remove_defaults",{names:defaults.removed.join(", ")})}</p>{/if}
        <div class="modal-actions">
          <button class="modal-btn" disabled={model.busy} onclick={()=>reviewing=undefined}>{t("common.cancel")}</button>
          <button class="modal-btn primary" disabled={model.busy} onclick={restoreDefaults}>{t("mod_template.apply_defaults")}</button>
        </div>
      </div>
    {:else}
      <button class="text-action restore" disabled={model.busy || !(defaults.added || defaults.removed.length)} onclick={()=>reviewing=revision}>{t("mod_template.restore_defaults")}</button>
    {/if}
  {/if}
  <SearchField label={t("mod_template.filter_local")} bind:anchor bind:field bind:value={query}
    oninput={close} onkeydown={key} popup={popupId} {open}/>
  <div id={popupId} bind:this={popup} popover="auto" role="dialog" tabindex="-1" aria-label={t("mod_template.discover")}
    class="suggestions sb" data-below="true" {@attach fromAction(anchoredPanel, () => ()=>anchor)} onkeydown={key}
    onbeforetoggle={event=>{open=event.newState==="open";if(!open){request++;loading=false}}}>
    <h3>{t("mod_template.discover")}</h3>
    {#if loading}<div role="status"><ProgressRing/>{t("common.fetching")}</div>
    {:else if failed}<p role="alert">{t("mod_template.search_failed")}</p>
    {:else}
      {#each results as mod(mod.project_id)}
        <button class="template-result" disabled={model.busy||enabled(mod.project_id)} onclick={()=>add(mod)}>
          <ModIcon name={mod.title} url={mod.icon_url} projectId={mod.project_id} size={32}/>
          <span>{mod.title}<small>{mod.description}</small></span>
          {#if enabled(mod.project_id)}<Check size={18}/>{:else}<Plus size={20}/>{/if}
        </button>
      {:else}<p>{t("mod_template.no_results")}</p>{/each}
    {/if}
  </div>
  {#if !model.snapshot && !model.failure}<ProgressRing/>
  {:else if needle && !visible.length && !requiredVia?.name.toLowerCase().includes(needle)}
    <p role="status">{t("mod_template.enter_search")}</p>
  {:else}
    {#each sections as [name,items] (name)}
      <section class="category">
        <h3>{name}</h3>
        {#each items as entry(entry.projectId)}
          <div class="template-row">
            <ModIcon name={entry.name} url={entry.iconUrl} projectId={entry.projectId} size={32}/>
            <span>{entry.name}</span>
            <button class="tool" title={t("common.delete")} aria-label={`${t("common.delete")}: ${entry.name}`} onclick={()=>remove(entry)}><Trash2 size={18}/></button>
            <Toggle checked={enabled(entry.projectId)} label={entry.name} onchange={on=>toggle(entry,on)}/>
          </div>
        {/each}
      </section>
    {/each}
    {#if requiredVia && requiredVia.name.toLowerCase().includes(needle)}
      <div class="template-row">
        <ModIcon name={requiredVia.name} url={requiredVia.iconUrl} projectId={requiredVia.projectId} size={32}/>
        <span>{requiredVia.name}</span>
        <Lock size={18}/>
      </div>
    {/if}
  {/if}
</section>

<style>
  .restore{justify-self:end}
  .preset{display:grid;gap:12px;overflow-wrap:anywhere}
  .template-editor{display:grid;gap:var(--space-4);grid-template-columns:minmax(0,1fr);min-width:0;color:var(--text-1);font:var(--body)}
  header,.template-row,.template-result,[role=status]{display:flex;align-items:center;gap:var(--space-3)}
  h2{font:var(--title)}
  h3,p,[role=status]{font:var(--meta);color:var(--text-2);padding:8px 16px;margin:0}
  h3{font:var(--label);color:var(--text-2)}
  .tool{display:grid;place-items:center;width:40px;height:40px;border-radius:50%;flex:none}
  .template-row,.template-result{min-height:var(--row-min);padding:8px 16px;text-align:left;width:100%;font:var(--body);color:var(--text-1)}
  span{flex:1;min-width:0;overflow-wrap:anywhere}
  small{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--text-2);font:var(--meta)}
  .suggestions{position:fixed;inset:auto;margin:0;overflow:auto;border:none;border-radius:16px;padding:8px;background:var(--ink-3);color:var(--text-1);box-shadow:var(--elevation-8)}
  .template-result{border-radius:12px}
  .tool:hover,.template-result:enabled:is(:hover,:focus-visible){background:var(--hover-layer)}
  @media(prefers-reduced-motion:no-preference){.suggestions:popover-open{animation:hk-arrive var(--enter) var(--ease-out)}}
</style>
