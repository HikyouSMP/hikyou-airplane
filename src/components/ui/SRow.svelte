<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { setContext, type Snippet } from "svelte";
  import { Info } from "../../icons";
  import { anchoredPanel } from "./anchoredPanel";
  let {label,sub,children}: {label:string;sub?:string;children:Snippet;last?:boolean}=$props();
  setContext("hikyou-settings-label",()=>label);
  const id=$props.id();
  let help=$state<HTMLButtonElement>();
</script>
<div class="row management-row" role="group" aria-label={label}>
  <div class="heading">
    <span>{label}</span>
    {#if sub}
      <button class="info" type="button" bind:this={help} popovertarget={id} aria-label={label} aria-describedby={id}><Info size={17}/></button>
      <div {id} popover="auto" class="tip" {@attach fromAction(anchoredPanel, () => ()=>help)}>{sub}</div>
    {/if}
  </div>
  <div class="control">{@render children()}</div>
</div>
<style>
  .row{position:relative;border-radius:12px}
  .heading{flex:1 1 164px;min-width:0;font:var(--body);overflow-wrap:anywhere}
  .info,.control{position:relative}
  .info{display:inline-grid;place-items:center;vertical-align:middle;width:32px;height:32px;border-radius:50%;color:var(--text-2);cursor:pointer}
  .info:hover,.heading:has(:popover-open) .info{background:var(--ink-4);color:var(--text-1)}
  .tip{position:fixed;inset:auto;margin:0;border:0;width:max-content;max-width:min(340px,calc(100vw - 24px));padding:12px 16px;border-radius:12px;background:var(--floating-surface);color:var(--text-1);font:var(--meta);box-shadow:var(--elevation-8);overflow-wrap:anywhere}
  .tip:popover-open{animation:hk-reveal var(--feedback) var(--ease-out)}
  .control{max-width:100%;margin-inline-start:auto}
  .control:has(:global(input[type=text])){flex:1 1 320px}
</style>
