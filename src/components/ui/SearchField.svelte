<script lang="ts">
  import {Search,X} from "../../icons";
  import {createTranslation} from "../../lib/i18n.svelte";
  const {t}=createTranslation();
  let {label,value=$bindable(""),field=$bindable(),anchor=$bindable(),oninput,onkeydown,popup,open=false}:{
    label:string;value:string;field?:HTMLInputElement;anchor?:HTMLDivElement;
    oninput:()=>void;onkeydown?:(event:KeyboardEvent)=>void;popup?:string;open?:boolean;
  }=$props();
  function clear(){
    value="";
    oninput();
    field?.focus();
  }
</script>
<div bind:this={anchor} class="search-field">
  <Search size={20}/>
  <div class="line">
    <input type="search" bind:this={field} bind:value {oninput} {onkeydown} aria-label={label}
      role={popup?"combobox":undefined} aria-controls={popup} aria-haspopup={popup?"dialog":undefined}
      aria-expanded={popup?open:undefined}/>
    {#if !value}<span aria-hidden="true">{label}</span>{/if}
  </div>
  {#if value}<button class="clear" type="button" aria-label={t("common.close")} onpointerdown={e=>e.preventDefault()} onclick={clear}><X size={18}/></button>{/if}
</div>
<style>
  .search-field{display:flex;align-items:center;gap:var(--space-3);height:var(--action-height);padding:0 var(--space-2) 0 var(--space-4);min-width:0;border-radius:24px;color:var(--text-2);background:var(--ink-3);transition:background-color var(--feedback)}
  .search-field:focus-within{background:var(--ink-4)}
  .line{position:relative;flex:1;min-width:0;font:inherit}
  .line input{display:block;box-sizing:border-box;width:100%;height:var(--hit);padding:0 var(--space-1);border:0;outline:0;background:none;color:var(--text-1);font:inherit;caret-color:currentColor}
  input::-webkit-search-cancel-button,input::-webkit-search-decoration{appearance:none}
  span{position:absolute;inset-inline:6px 4px;top:50%;transform:translateY(-50%);pointer-events:none;user-select:none;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
  .clear{flex:none;display:grid;place-items:center;height:var(--hit);width:var(--hit);border:0;border-radius:50%;background:none;color:inherit;cursor:pointer;padding:0}
  .clear:hover{background:var(--hover-layer)}
</style>
