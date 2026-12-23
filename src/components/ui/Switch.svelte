<script lang="ts">
  // A switch for settings that take effect immediately (no separate Save step).
  let { checked, disabled = false, busy=false, label, onchange }: {
    checked: boolean; disabled?: boolean; busy?:boolean; label: string; onchange: (next: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  class="toggle"
  role="switch"
  aria-checked={checked}
  aria-busy={busy}
  aria-label={label}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="knob" aria-hidden="true"></span>
</button>

<style>
  .toggle{position:relative;flex:none;width:48px;height:40px;padding:0;cursor:pointer;background:transparent;border:none;border-radius:16px}
  .toggle::before,.knob{content:"";position:absolute;border-radius:20px;transition:background-color var(--feedback),transform var(--enter) var(--ease-out)}
  .toggle::before{inset:6px 0;background:var(--ink-4);box-shadow:inset 0 0 0 1px var(--text-3)}
  .knob{top:10px;left:4px;width:20px;height:20px;background:var(--text-2)}
  .toggle[aria-checked=true]::before{background:var(--accent);box-shadow:none}
  .toggle[aria-checked=true] .knob{transform:translateX(20px);background:var(--accent-ink)}
  .toggle:enabled:hover .knob{scale:1.1}
  .toggle:enabled:active .knob{scale:.94}
  .knob{transition:scale var(--feedback),transform var(--enter) var(--ease-out),background-color var(--feedback)}
  .toggle:disabled{opacity:.4;cursor:default}
  .toggle[aria-busy=true]{opacity:1;cursor:progress}
  .toggle[aria-busy=true] .knob{transform:translateX(10px) scale(.75);background:var(--text-1)}
</style>
