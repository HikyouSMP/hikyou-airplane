<script lang="ts">
  import { getContext } from "svelte";
  let { min, max, step, value, label, disabled=false, onChange, scale=1, unit="" }: {
    scale?:number;unit?:string;
    label?:string; disabled?:boolean; min:number; max:number; step:number; value:number; onChange:(value:number)=>void;
  } = $props();
  const contextLabel = getContext<(() => string) | undefined>("hikyou-settings-label");
  const progress = $derived(max > min ? Math.max(0, Math.min(1,(value-min)/(max-min))) : 0);
</script>

<div class="numeric">
  <input class="field" type="number" min={min/scale} max={max/scale} step={step/scale} value={value/scale} {disabled}
    aria-label={(label ?? contextLabel?.() ?? "")+" "+unit}
    onkeydown={e=>{if(e.key==="Enter"){e.preventDefault();e.currentTarget.blur()}}}
    onchange={e=>{const field=e.currentTarget;
      if(field.validity.valid && Number.isFinite(field.valueAsNumber))onChange(field.valueAsNumber*scale);
      else {field.reportValidity();field.value=String(value/scale)}
    }}/>
  {unit}
<div class="slider" style:--position={`${progress*100}%`}>
<input type="range" {min} {max} {step} {value} {disabled} aria-label={label ?? contextLabel?.()}
  oninput={event=>onChange(event.currentTarget.valueAsNumber)} />

</div>
</div>
<style>
  .numeric{display:flex;align-items:center;gap:8px;flex-wrap:wrap;font:var(--meta)}
  .numeric .field{width:80px;padding:0 8px;text-align:center;font-variant-numeric:tabular-nums}
  .slider{position:relative;display:grid;align-items:center;isolation:isolate;width:clamp(152px,22vw,240px);max-width:100%}
  .slider::before{
    content:"";position:absolute;z-index:-1;inset-inline:10px;height:8px;border-radius:4px;
    background:linear-gradient(to right,var(--accent) var(--position),var(--ink-4) var(--position));
  }
  input[type=range]{appearance:none;width:100%;height:var(--control-height);cursor:pointer;border:0;margin:0;padding:0;background:transparent;border-radius:var(--control-radius)}
  input::-webkit-slider-thumb{
    appearance:none;width:20px;height:20px;border-radius:50%;background:var(--accent-ink);
    border:5px solid var(--accent);transition:box-shadow var(--feedback),transform var(--feedback);
  }
  input:enabled:hover::-webkit-slider-thumb{transform:scale(1.12)}
  input:active::-webkit-slider-thumb{transform:scale(1.08)}
  .slider:has(:disabled){opacity:.5}
  @media(forced-colors:active){input,input::-webkit-slider-thumb{appearance:auto}}
</style>
