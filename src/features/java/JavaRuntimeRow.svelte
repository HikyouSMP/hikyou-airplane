<script lang="ts">
  import ProgressRing from "../../components/ui/ProgressRing.svelte";
  import { onDestroy, tick, untrack } from "svelte";
  import SettingSelect from "../../components/ui/SettingSelect.svelte";
  import { FolderOpen } from "../../icons";
  import { invoke } from "@tauri-apps/api/core";
  import { createTranslation } from "../../lib/i18n.svelte";
  import { managedJavaName, type JavaInstallation, type JavaRuntimeChoice } from "./javaRuntimes";
  let { major, override, managed, legacyPath, onChange }: {
    major: number; override?: string; managed?: JavaInstallation; legacyPath?: string;
    onChange: (major: number, path: string) => void;
  } = $props();
  const { t } = createTranslation();
  let editing = $state(false);
  let draft = $state("");
  let busy = $state(false);
  let browsing = $state(false);
  let pending = Promise.resolve();
  let error = $state("");
  let choice = $state<JavaRuntimeChoice | null>(null);
  let input = $state<HTMLInputElement>();
  let active = true;
  onDestroy(() => { active = false; });
  const savedPath = $derived(override ?? legacyPath ?? "");
  const usingLegacy = $derived(override === undefined && !!legacyPath);
  $effect(() => { const path = savedPath; untrack(() => { draft = path; error = ""; if (choice?.path !== path) choice = null; }); });
  const dirty = $derived(draft.trim() !== savedPath);
  function reset() { editing = false; draft = ""; error = ""; choice = null; onChange(major, ""); }
  function commit() { if (!busy) pending = select(false); }
  async function select(browse: boolean) {
    if (busy) return;
    if (!browse && !dirty) return;
    if (!browse && !draft.trim()) { reset(); return; }
    busy = true;
    browsing = browse;
    error = "";
    try {
      await tick();
      const result = browse
        ? await invoke<JavaRuntimeChoice | null>("pick_java_runtime", { major })
        : await invoke<JavaRuntimeChoice>("validate_java_runtime", { major, path: draft.trim() });
      // A blur-triggered save must also finish when navigating out of Settings.
      if (result && (active || !browse)) onChange(major, result.path);
      if (active && result) { choice = result; draft = result.path; }
    } catch (reason) { if (active) error = String(reason); }
    finally {
      if (active) {
        busy = false;
        browsing = false;
        if (browse) { await tick(); if (active) input?.focus(); }
      }
    }
  }
</script>

<section class="java-choice-row" aria-label={`Java ${major}`} aria-busy={busy} data-testid={`java-choice-${major}`} data-native-dialog-open={busy ? "" : undefined}>
  <div class="heading">
    <strong>Java {major}</strong>
    <span>
      {#if override}{choice ? `${choice.vendor} · ${choice.javaVersion}` : t("settings.java_custom")}
      {:else if usingLegacy}{t("settings.java_legacy_override")}
      {:else if managed}{managedJavaName(managed)} · {managed.javaVersion}
      {:else}Azul Zulu · {t("settings.java_on_demand")}{/if}
    </span>
  </div>
  <SettingSelect label={t("settings.java_choice",{major})} disabled={busy}
    value={editing || savedPath ? "custom" : "auto"}
    options={[{value:"auto",label:t("settings.java_automatic")},{value:"custom",label:t("settings.java_custom")}]}
    onChange={async value=>{
      if(value==="auto"){reset();return}
      editing=true;
      await tick();
      input?.focus();
    }} />
  {#if editing || savedPath}
    <div class="java-choice-controls">
      <input class="field"
        bind:this={input} aria-label={t("settings.java_location", { major })} value={draft} disabled={busy}
        placeholder={t("settings.java_path_placeholder")}
        title={t("settings.java_custom_detail")}
        oninput={(event) => { draft = event.currentTarget.value; error = ""; }}
        onblur={commit}
        onkeydown={(event) => {
          if (event.key === "Enter") { event.preventDefault(); commit(); }
          if (event.key === "Escape" && dirty) { event.preventDefault(); event.stopPropagation(); draft = savedPath; error = ""; }
        }} />
      <button type="button" class="java-choice-action" disabled={browsing} onclick={async () => { await pending; if (active) void select(true); }}
        aria-label={t("settings.java_browse", { major })} title={t("settings.java_browse", { major })}>
        {#if browsing}<ProgressRing size={17}/>{:else}<FolderOpen size={17} />{/if}
      </button>
    </div>
    {#if error}<p role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  .java-choice-row{display:flex;align-items:center;flex-wrap:wrap;justify-content:space-between;gap:12px;padding:12px 0;min-height:76px}
  .heading{display:grid;gap:4px;flex:1 1 160px;overflow-wrap:anywhere;color:var(--text-2);font:var(--meta)}
  strong{font:var(--body);color:var(--text-1)}
  .java-choice-controls{display:grid;flex-basis:100%;grid-template-columns:minmax(0,1fr) 44px;gap:8px;animation:hk-reveal var(--enter) var(--ease-out)}
  input{width:100%;font:var(--code)}
  .java-choice-action{height:44px;display:grid;place-items:center;color:var(--text-2);border-radius:50%;cursor:pointer}
  .java-choice-action:hover:not(:disabled){background:var(--ink-4)}
  [role=alert]{font:var(--meta);color:var(--danger);overflow-wrap:anywhere}
</style>
