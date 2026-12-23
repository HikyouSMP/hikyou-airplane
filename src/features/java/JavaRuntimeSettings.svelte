<script lang="ts">
  import ProgressRing from "../../components/ui/ProgressRing.svelte";
  import { onDestroy } from "svelte";
  import { useJavaInventory } from "./useJavaInventory.svelte";
  import { RefreshCw } from "../../icons";
  import { invoke } from "@tauri-apps/api/core";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { JavaManualCheck } from "./javaRuntimes";
  import JavaRuntimeRow from "./JavaRuntimeRow.svelte";
  import SGroup from "../../components/ui/SGroup.svelte";
  let { overrides, memoryMb, legacyPath, onChange, onClearLegacy }: {
    overrides: Record<string, string>; memoryMb: number; legacyPath?: string;
    onChange: (major: number, path: string) => void; onClearLegacy: () => void;
  } = $props();
  const { t } = createTranslation();
  let checking = $state(false);
  const monitor = useJavaInventory(() => memoryMb, () => checking);
  const inventory = $derived(monitor.inventory);
  const error = $derived(monitor.error);
  let updates=$state<string[]>([]);
  let outcome = $state<"done" | "deferred" | "empty" | null>(null);
  let failures = $state<string[]>([]);
  let active = true;
  let requestId = 0;
  onDestroy(() => { active = false; });
  async function checkUpdates() {
    if (checking) return;
    checking = true;
    updates=[];
    outcome = null;
    failures = [];
    const id = ++requestId;
    try {
      const result = await invoke<JavaManualCheck>("check_java_updates");
      if (!active || id !== requestId) return;
      const previous=inventory;
      if(previous)updates=result.status.installations.filter(j=>j.selected && !j.legacy &&
        !previous.installations.some(p=>p.selected && p.major===j.major && p.javaVersion===j.javaVersion && p.directory===j.directory))
        .map(j=>"Java "+j.major+" · "+j.javaVersion);
      monitor.publish(result.status);
      failures = result.failures;
      outcome = result.checked === 0 ? "empty" : result.status.checks.some(check => check.deferred && result.status.installations.some(runtime => runtime.major === check.major && !runtime.legacy)) ? "deferred" : "done";
    } catch (reason) { if (active && id === requestId) failures = [String(reason)]; }
    finally { if (active && id === requestId) checking = false; }
  }
</script>

<SGroup label={t("settings.java_group")}>
  {#snippet actions()}
    <button type="button" class="text-action" onclick={checkUpdates} disabled={checking} data-testid="java-check-updates">
      {#if checking}<ProgressRing size={18}/>{:else}<RefreshCw size={18} />{/if}
      {t(checking ? "settings.java_checking_updates" : "settings.java_check_updates")}
    </button>
  {/snippet}
  <div data-testid="java-settings">
    {#if failures.length}<p role="alert" class="operation-result">{failures.join("; ")}</p>
    {:else if outcome}<p role="status" class="operation-result">{outcome==="done" && !updates.length?t("settings.no_changes"):t(`settings.java_check_${outcome}`)}</p>{/if}
    {#if updates.length}<p class="operation-result" role="status">{t("settings.java_changed")} {updates.join(", ")}</p>{/if}
    {#if legacyPath}
      <div class="p-3 meta text-warning break-all">
        <p>{t("settings.java_legacy_override")}: {legacyPath}</p>
        <button type="button" class="mt-2 text-t1 underline" onclick={onClearLegacy}>{t("settings.java_clear_legacy")}</button>
      </div>
    {/if}
    {#if error}<p role="alert" class="p-3 meta text-error break-words">{error}</p>{/if}
    {#if !inventory && !error}
      <div style="min-height:288px;display:grid;place-items:center" role="status" aria-label={t("common.fetching")}><ProgressRing/></div>
    {:else}
    {#each [25, 21, 17, 8] as major (major)}
      {const managed = $derived(inventory?.installations.find((runtime) => runtime.major === major && runtime.selected))}
      <JavaRuntimeRow {major} override={overrides[major]} {managed} {onChange} {legacyPath} />
    {/each}
    {/if}
  </div>
</SGroup>
