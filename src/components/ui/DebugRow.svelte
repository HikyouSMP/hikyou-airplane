<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { createTranslation } from "../../lib/i18n.svelte";
  const { t } = createTranslation();
  let { k, v, mono, highlight, warn, openable }: { k: string; v: string; mono?: boolean; highlight?: boolean; warn?: boolean; openable?: boolean } = $props();
  let failure = $state("");
  let pending = $state(false);
  async function run() {
    if(pending) return;
    pending = true;
    failure = "";
    try {
      await invoke("open_folder",{path:v});
    } catch {
      failure=t("debug.folder_failed");
    } finally {
      pending = false;
    }
  }
</script>

<div class={["debug-row", { "management-row": !openable, "path": openable }]}>
  {#if openable}
    <button type="button" class="location" disabled={pending || !v}
      title={t("debug.open_path")+"\n"+v} onclick={()=>run()}>
      <span>{k}</span><small>{v}</small><small class="open">{t("debug.open_path")}</small>
    </button>
  {:else}
  <span class="text-t2 w-[30%] shrink-0 break-words">{k}</span>
  <span class={["value", { "mono": mono, "highlight": highlight, "warn": warn }]}>{v || "—"}</span>
  {/if}
  {#if failure}<span role="alert">{failure}</span>{/if}
</div>
<style>
  .value{min-width:0;flex:1;overflow-wrap:anywhere}
  .mono{font:var(--code)}
  .highlight{color:var(--accent)}
  .warn{color:var(--warn)}
  .path{display:flex;align-items:center;min-width:0;flex-wrap:wrap;gap:4px}
  .location{display:grid;flex:1;min-width:0;gap:4px;text-align:left;border-radius:12px;cursor:pointer;font:var(--label);padding:12px;background:var(--ink-3)}
  .location span{overflow-wrap:anywhere;user-select:none}
  small{font:var(--code);color:var(--text-2);white-space:nowrap;text-overflow:ellipsis;overflow:hidden}
  .location{grid-template-columns:minmax(0,1fr) auto;transition:background var(--feedback)}
  .location small:not(.open){grid-column:1/-1}
  .open{grid-area:1/2;font:var(--meta);opacity:0;transform:translateY(3px);transition:opacity var(--feedback),transform var(--enter) var(--ease-out)}
  .location:is(:hover,:focus-visible) .open{opacity:1;transform:none}
  button:enabled:hover{background:var(--ink-4)}
  [role=alert]{color:var(--danger);flex-basis:100%}
  span{user-select:text}
</style>
