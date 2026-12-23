<script lang="ts">
  import { createTranslation } from '../../lib/i18n.svelte';
  import type { TemplatePreview } from './model/modTemplate';
  import ModalBackdrop from '../../components/ui/ModalBackdrop.svelte';
  import { onMount, untrack } from 'svelte';
  let { review, answer }: { review: { preview: TemplatePreview; mcVersion: string; loader: string; mainClient?:boolean }; answer: (ids: string[] | null) => void } = $props();
  const { t } = createTranslation();
  const available = $derived(review.preview.items.filter(i=>i.status==='available'));
  const skipped = $derived(review.preview.items.filter(i=>i.status!=='available'));
  let selected = $state<string[]>(untrack(()=>available.map(i=>i.projectId)));
  const all = $derived(selected.length===available.length);
  let dialog: HTMLDivElement;
  onMount(() => { const previous=document.activeElement; dialog.focus(); return()=>{if(previous instanceof HTMLElement && previous.isConnected)previous.focus();}; });
  function keydown(event:KeyboardEvent){
    if(event.key==='Escape'){event.stopPropagation();answer(null);}
    if(event.key==='Tab'){
      const controls=Array.from(dialog.querySelectorAll<HTMLElement>('button:not(:disabled),input:not(:disabled),summary'));
      const first=controls[0],last=controls[controls.length-1];
      if(event.shiftKey && (document.activeElement===first||document.activeElement===dialog)){event.preventDefault();last?.focus();}
      else if(!event.shiftKey && document.activeElement===last){event.preventDefault();first?.focus();}
    }
  }
</script>
<div class="fixed inset-0 z-[200] flex items-center justify-center" role="presentation">
  <ModalBackdrop fixed onClick={()=>answer(null)}/>
  <div bind:this={dialog} role="dialog" aria-modal="true" aria-label={t('mod_template.creation_title')} tabindex="-1" class="dialog-surface modal-card template-creation" onkeydown={keydown}>
    <header>
      <h2 class="modal-title">{t('mod_template.creation_title')}</h2>
      <p>Minecraft {review.mcVersion} · <span>{review.loader}</span></p>
    </header>
    {#if available.length}
      <div class="selection-status">
        <strong aria-live="polite">{t('mod_template.creation_summary',{selected:selected.length,total:available.length})}</strong>
        <button class="text-action" onclick={()=>selected=all?[]:available.map(i=>i.projectId)}>
          {t(all?'mod_template.clear_all':'mod_template.select_all')}
        </button>
      </div>
    {/if}
    <div class="choices sb">
      {#each available as item(item.projectId)}
        <label><input type="checkbox" bind:group={selected} value={item.projectId}/>{item.name}</label>
      {/each}
      {#if skipped.length}
        <details open={!available.length}>
          <summary>{t('mod_template.skipped',{total:skipped.length})}</summary>
          <p>{t('mod_template.no_release',{version:review.mcVersion,loader:review.loader})}</p>
          <ul>{#each skipped as item(item.projectId)}<li>{item.name}</li>{/each}</ul>
        </details>
      {/if}
    </div>
    <footer>
      <p>{t(review.mainClient?'mod_template.multiplayer_scope':'mod_template.creation_scope')}</p>
      <div class="modal-actions">
        <button class="text-action" onclick={()=>answer(null)}>{t('common.cancel')}</button>
        <button class="modal-btn primary" disabled={review.mainClient && available.length>0 && !selected.length} onclick={()=>answer(selected)}>
          {selected.length?t('mod_template.use_available',{total:selected.length}):t('mod_template.without')}
        </button>
      </div>
    </footer>
  </div>
</div>

<style>
  .template-creation{width:min(504px,calc(100vw - 32px));display:flex;flex-direction:column;gap:12px;max-height:min(680px,calc(100dvh - 32px));font:var(--body)}
  h2.modal-title{margin:0 0 4px;font:var(--title)}
  p{margin:0;color:var(--text-2);font:var(--meta)}
  header span{text-transform:capitalize}
  .selection-status{display:flex;align-items:center;justify-content:space-between;gap:8px;font:var(--label)}
  .choices{min-height:80px;overflow:auto;overscroll-behavior:contain;scrollbar-gutter:stable}
  label{display:flex;align-items:center;gap:16px;min-height:44px;padding:8px 12px;border-radius:8px;cursor:pointer;overflow-wrap:anywhere}
  label:hover,label:focus-within{background:var(--hover-layer)}
  input{flex:none}
  details{background:var(--ink-3);border-radius:12px;margin-top:8px;color:var(--text-2);font:var(--meta)}
  summary{padding:12px 16px;cursor:pointer;color:var(--text-1);font:var(--label)}
  details p{padding:0 16px}
  ul{padding:0 20px 12px 36px;margin:8px 0;overflow-wrap:anywhere}
  li{padding-block:4px}
  footer{display:grid;gap:16px;padding-top:8px}
  .modal-actions{align-items:center;gap:20px}
</style>
