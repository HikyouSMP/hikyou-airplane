<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { slidingSelection } from "../../components/ui/slidingSelection";
  import { onMount, type Snippet } from "svelte";
  import { X, Settings, Play, FolderOpen, SlidersHorizontal, History, Lock, Square } from "../../icons";
  import Monitor from "@lucide/svelte/icons/monitor";
  import { createTranslation } from "../../lib/i18n.svelte";
  const icons:Record<string,typeof Settings> = {client:Monitor,game:Play,java:Square,launcher:Settings,advanced:SlidersHorizontal,runtime:Monitor,sessions:History,security:Lock,paths:FolderOpen};
  let { title, sections, active, onSelect, onBack, children }: {
    title: string; sections: {id: string; label: string}[]; active: string;
    onSelect: (id: string) => void; onBack: () => void; children: Snippet;
  } = $props();
  const { t } = createTranslation();
  let modal:HTMLDialogElement;
  let closing = $state(false);
  let outside = false;
  onMount(()=>{
    const trigger=document.activeElement;
    modal.showModal();
    return ()=>{
      modal.close();
      if(trigger instanceof HTMLElement && trigger.isConnected) trigger.focus({preventScroll:true});
    };
  });
  function close(){
    if(closing)return;
    closing=true;
    if(matchMedia("(prefers-reduced-motion: reduce)").matches) {onBack();return;}
    modal.getAnimations().forEach(animation=>animation.cancel());
    const animation=modal.animate([{opacity:1,transform:"none"},{opacity:0,transform:"translateY(-8px) scale(.985)"}],
      {duration:150,easing:"cubic-bezier(.4,0,1,1)",fill:"forwards"});
    animation.onfinish=()=>{if(modal.isConnected)onBack()};
  }
</script>

<dialog class={["workspace", { "closing": closing }]}  bind:this={modal} aria-label={title}
  oncancel={event=>{event.preventDefault();close()}}
  onkeydown={event=>{if(event.key==="Escape") event.stopPropagation()}}
  onpointerdown={event=>outside=event.target===modal && event.button===0}
  onpointerup={event=>{if(outside && event.target===modal)close();outside=false}}>
  <div class="panel">
    <header>
      <h1>{title}</h1>
      <button type="button" class="close-dialog" onclick={close} title={t("common.close")} aria-label={t("common.close")}><X size={24}/></button>
    </header>
    <div class="columns">
      <nav aria-label={title} {@attach fromAction(slidingSelection, () => active)}>
        <span class="selection" aria-hidden="true"></span>
        {#each sections as item (item.id)}
          {const Icon = $derived(icons[item.id] ?? Settings)}
          <button aria-current={active===item.id?"page":undefined} onclick={()=>onSelect(item.id)}>
            <Icon size={20} aria-hidden="true"/>{item.label}
          </button>
        {/each}
      </nav>
      {#key active}
        <section class="content" aria-label={sections.find(item=>item.id===active)?.label}>
          {@render children()}
        </section>
      {/key}
    </div>
  </div>
</dialog>
<style>
  .workspace{position:fixed;inset:0;margin:auto;width:min(920px,calc(100vw - 64px));height:min(704px,calc(100dvh - 80px));max-width:none;max-height:none;border:0;padding:0;border-radius:var(--dialog-radius);overflow:hidden;background:var(--ink-1);color:var(--text-1);font:var(--body);box-shadow:var(--elevation-8);transform-origin:90% 0}
  .workspace[open]{animation:expand var(--enter) var(--ease-out)}
  .workspace::backdrop{background:var(--scrim);animation:dim var(--enter) var(--ease-out)}
  .workspace.closing::backdrop{animation:clear var(--exit) forwards}
  @keyframes clear{to{background:transparent}}
  @keyframes swap{from{opacity:.84;transform:translateY(5px)}}
  @keyframes expand{from{opacity:0;transform:translateY(-12px) scale(.97)}}
  @keyframes dim{from{background:transparent}}
  .panel{height:100%;display:flex;flex-direction:column}
  header{display:flex;align-items:center;justify-content:space-between;padding:0 16px 0 32px;min-height:var(--bar)}
  h1{font:var(--title);margin:0}
  button{background:transparent;color:inherit;border:0;border-radius:28px;cursor:pointer;display:flex;align-items:center;gap:16px}
  .close-dialog{justify-content:center;width:44px;height:44px;color:var(--text-2)}
  .columns{display:grid;grid-template-columns:clamp(192px,25%,232px) minmax(0,1fr);flex:1;min-height:0;padding:0 8px 8px}
  nav{padding:0 8px 0 0;overflow:auto}
  nav button{font:var(--label);text-align:left;width:100%;min-height:52px;padding:12px 20px;color:var(--text-2);margin-bottom:4px}
  nav :global(svg){flex:none}
  nav [aria-current]{color:var(--text-1)}
  .content{min-width:0;overflow:auto;display:flex;flex-direction:column;gap:12px;overscroll-behavior:contain;animation:swap var(--feedback) var(--ease-out)}
  .content > :global(*){flex:none;min-width:0}
  @media(max-width:839px){
    .workspace{width:calc(100vw - 24px);height:calc(100dvh - 24px)}
    .columns{display:flex;flex-direction:column}
    header{min-height:56px;padding-left:20px}
    nav{display:flex;overflow-x:auto;flex:none;gap:4px;padding:0 4px 4px}
    nav button{padding:8px 12px;min-height:40px;width:auto;white-space:nowrap;gap:8px}
  }
</style>
