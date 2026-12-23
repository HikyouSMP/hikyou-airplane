<script lang="ts">
  import {onMount,untrack} from "svelte";
  import {createTranslation} from "../../lib/i18n.svelte";
  import {Play,X,FolderOpen} from "../../icons";
  import type {Profile} from "../../types";
  import Toggle from "../../components/ui/Switch.svelte";
  let {profile,globalDefaults,onSave,onClose,onOpenFolder,onDelete,inline=false,onManage,onPlay}:{
    profile:Profile;globalDefaults:{memoryMb:number;windowW:number;windowH:number};
    onSave:(id:string,changes:{name:string;memoryMb:number|null;windowW:number|null;windowH:number|null})=>void|Promise<void>;
    onClose:()=>void;onOpenFolder:()=>Promise<void>;onDelete:(id:string)=>void;
    onManage?:()=>void;inline?:boolean;onPlay?:()=>Promise<void>;
  }=$props();
  const {t}=createTranslation();
  let name=$state(""),memory=$state(0),width=$state(0),height=$state(0);
  let useMemory=$state(true),useWindow=$state(true),busy=$state(false),error=$state("");
  let modal=$state<HTMLDialogElement>(),form:HTMLFormElement;
  $effect(()=>{
    profile.id;
    untrack(()=>{
      name=profile.name;memory=profile.memoryMb??globalDefaults.memoryMb;
      width=profile.windowW??globalDefaults.windowW;height=profile.windowH??globalDefaults.windowH;
      useMemory=profile.memoryMb==null;useWindow=profile.windowW==null&&profile.windowH==null;
      error="";
    });
  });
  onMount(()=>{if(!inline)modal?.showModal()});
  const dirty=$derived(name!==profile.name || (useMemory?null:memory)!==(profile.memoryMb??null) ||
    (useWindow?null:width)!==(profile.windowW??null) || (useWindow?null:height)!==(profile.windowH??null));
  async function perform(action:()=>void|Promise<void>){
    if(busy)return;
    busy=true;error="";
    try{await action()}catch(e){error=String(e)}finally{busy=false}
  }
  function save(){
    if(!form.reportValidity()||!name.trim())return;
    void perform(async()=>{
      await onSave(profile.id,{name:name.trim(),memoryMb:useMemory?null:memory,windowW:useWindow?null:width,windowH:useWindow?null:height});
      if(!inline)onClose();
    });
  }
</script>
{#snippet editor()}
  <form bind:this={form} onsubmit={e=>{e.preventDefault();save()}}>
    <header><h2>{t("profile.edit_settings")}</h2>
      <button type="button" class="text-action" disabled={busy} aria-label={t("common.close")} onclick={onClose}><X size={20}/></button>
    </header>
    <fieldset disabled={busy}>
      <label>{t("profile_config.name_label")}<input type="text" class="field" bind:value={name} required/></label>
      <section>
        <strong>{t("profile_config.memory_label")}</strong>
        <div>{t("groups.defaults")} · {globalDefaults.memoryMb} MB<Toggle label={t("profile_config.memory_label")} checked={useMemory} onchange={v=>useMemory=v}/></div>
        {#if !useMemory}<label>MB<input class="field" type="number" required min="512" max="65536" bind:value={memory}/></label>{/if}
      </section>
      <section>
        <strong>{t("profile_config.window_size_label")}</strong>
        <div>{t("groups.defaults")} · {globalDefaults.windowW} × {globalDefaults.windowH}<Toggle label={t("profile_config.window_size_label")} checked={useWindow} onchange={v=>useWindow=v}/></div>
        {#if !useWindow}<div><input class="field" type="number" aria-label="Width" required min="320" max="7680" bind:value={width}/>×<input class="field" type="number" aria-label="Height" required min="240" max="4320" bind:value={height}/></div>{/if}
      </section>
      {#if error}<p role="alert" class="operation-result">{error}</p>{/if}
      {#if onManage}
        <button type="button" class="text-action" onclick={onManage}>{t("library.manage")}</button>
      {/if}
      <footer>
        <button type="button" class="text-action" onclick={()=>{onClose();onDelete(profile.id)}}>{t("profile.retire_action")}</button>
        <button type="button" class="ghost" title={t("common.folder")} aria-label={t("common.folder")} onclick={()=>perform(onOpenFolder)}><FolderOpen size={18}/></button>
        {#if onPlay && !dirty}
          <button type="button" class="primary" onclick={()=>onPlay&&perform(onPlay)}><Play size={18}/>{t("groups.play")}</button>
        {:else}<button class="primary" disabled={!name.trim()}>{t("common.save")}</button>{/if}
      </footer>
    </fieldset>
  </form>
{/snippet}
{#if inline}{@render editor()}{:else}
  <dialog bind:this={modal} aria-label={t("profile_config.name_label")} oncancel={e=>{e.preventDefault();if(!busy)onClose()}}>{@render editor()}</dialog>
{/if}
<style>
  dialog{margin:auto 16px auto auto;width:min(440px,92vw);border:0;padding:0;background:var(--ink-2);color:var(--text-1);border-radius:var(--pane-radius)}
  dialog::backdrop{background:var(--scrim)}
  form,fieldset,section,label{display:grid;gap:12px;min-width:0}
  form{padding:20px;background:var(--ink-1);border-radius:var(--pane-radius);font:var(--meta)}
  header,footer,div{display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px}
  h2{font:var(--heading)}
  strong{font:var(--label)}
  section{border-top:1px solid var(--line-2);padding-block:16px 4px}
  div,label{color:var(--text-2)}
  input.field[type=text]{font:var(--body);width:100%}
</style>
