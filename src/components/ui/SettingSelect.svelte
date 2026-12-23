<script lang="ts">
  import { fromAction } from "svelte/attachments";
  import { Check, ChevronDown } from "../../icons";
  import { anchoredPanel } from "./anchoredPanel";
  let {value,options,onChange,label,disabled=false,below=false}:{
    value:string; options:{value:string;label:string}[]; onChange:(v:string)=>void;
    below?:boolean;label:string; disabled?:boolean;
  }=$props();
  const id=$props.id();
  let trigger:HTMLButtonElement;
  let panel:HTMLDivElement;
  const selected=$derived(options.find(item=>item.value===value));
  function move(event:KeyboardEvent) {
    const buttons=Array.from(panel.querySelectorAll("button"));
    const i=buttons.findIndex(b=>b===document.activeElement);
    const next:Record<string,number>={ArrowDown:i+1,ArrowUp:i-1,Home:0,End:buttons.length-1};
    if(event.key==="Tab"){panel.hidePopover();trigger.focus();return}
    if(!Object.prototype.hasOwnProperty.call(next,event.key))return;
    event.preventDefault();
    buttons[(next[event.key]+buttons.length)%buttons.length]?.focus();
  }
</script>

<button type="button" class="field picker" popovertarget={id} {disabled} bind:this={trigger}
  aria-label={label + ": " + (selected?.label ?? value)} aria-haspopup="menu"
  onkeydown={event=>{if(event.key==="ArrowDown" || event.key==="ArrowUp"){event.preventDefault();panel.showPopover()}}}>
  {selected?.label ?? value}<ChevronDown size={18}/>
</button>
<div {id} data-below={below} popover="auto" role="menu" tabindex="-1" aria-label={label} bind:this={panel} {@attach fromAction(anchoredPanel, () => ()=>trigger)}
  onkeydown={move}
  ontoggle={()=>{if(panel.matches(":popover-open"))panel.querySelector<HTMLButtonElement>('[aria-checked=true]')?.focus()}}>
  {#each options as item (item.value)}
    <button type="button" role="menuitemradio" aria-checked={item.value===value}
      onclick={()=>{panel.hidePopover();trigger.focus();if(item.value!==value)onChange(item.value)}}>
      {item.label}{#if item.value===value}<Check size={18}/>{/if}
    </button>
  {/each}
</div>
<style>
  button{display:flex;align-items:center;justify-content:space-between;gap:16px;cursor:pointer;user-select:none}
  .picker.field{min-width:min(160px,100%);max-width:100%;white-space:normal;overflow-wrap:anywhere;text-align:left}
  button :global(svg){flex:none}
  div{position:fixed;inset:auto;margin:0;padding:4px;border:0;border-radius:16px;min-width:180px;max-width:calc(100vw - 16px);background:var(--ink-3);color:var(--text-1);box-shadow:var(--elevation-8);overflow:auto;user-select:none}
  div:popover-open{animation:show-menu 100ms var(--ease-out)}
  @keyframes show-menu{from{opacity:0}}
  div button{overflow-wrap:anywhere;font:var(--body);text-align:left;min-height:var(--control-height);width:100%;border-radius:var(--control-radius);padding:8px 16px}
  div button:hover,div button[aria-checked=true]{background:var(--ink-4)}
  div button:focus-visible{outline-offset:-2px}
</style>
