<script lang="ts">
  import { useJavaInventory } from "./useJavaInventory.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import DebugSection from "../../components/ui/DebugSection.svelte";
  import { javaRuntimeState, managedJavaName } from "./javaRuntimes";
  let { memoryMb }: { memoryMb: number } = $props();
  const monitor = useJavaInventory(() => memoryMb);
  const inventory = $derived(monitor.inventory);
  const error = $derived(monitor.error);
  const groups = $derived.by(() => {
    if (!inventory) return [];
    const { installations, checks } = inventory;
    const majors = new Set([...installations.map((runtime) => runtime.major), ...checks.map((check) => check.major)]);
    return [...majors].sort((a, b) => b - a).map((major) => ({
      major,
      installations: installations.filter((runtime) => runtime.major === major),
      check: checks.find((check) => check.major === major),
    }));
  });
  const translation = createTranslation();
  const { t } = translation;
  const time = (seconds: number | null) => seconds === null ? t("debug.java_not_checked") : new Date(seconds * 1000).toLocaleString(translation.language);
</script>

<DebugSection title={t("debug.section_java_inventory")}>
  {#if error}<p role="alert" class="meta text-error break-words">{error}</p>{/if}
  {#if inventory}
    <div data-testid="java-inventory" class="flex flex-col gap-3">
      {#each groups as group (group.major)}
        <section aria-label={`Java ${group.major}`} data-testid="java-runtime-group" data-java-major={group.major} class="java-runtime-group min-w-0">
          <div class="min-w-0">
          {#each group.installations as runtime (runtime.directory)}
            {const state = $derived(javaRuntimeState(runtime))}
            <div data-testid="java-installation" data-state={state} class="java-installation min-w-0 mb-2">
              <div class="java-version flex flex-wrap items-baseline gap-x-3 gap-y-1 meta">
                <span class="text-t1 body font-medium">Java {runtime.major}</span>
                <span class="text-t2 break-all">{runtime.javaVersion}</span>
                <span class="java-status" data-state={state} title={t(`debug.java_${state}_detail`)}>
                  {t(state === "invalid" ? "debug.java_invalid" : state === "excluded" ? "debug.java_legacy" : state === "default" ? "debug.java_selected" : "debug.java_retained")}
                </span>
              </div>
              <div class="mt-1 meta">
                <span class="java-source text-t3 break-all min-w-0">{managedJavaName(runtime)} · {runtime.directory}</span>
              </div>
              {#if runtime.error}<p class="meta text-warning mt-1 break-words">{runtime.error}</p>{/if}
            </div>
          {:else}
            <div class="flex flex-wrap items-baseline gap-x-3 gap-y-1 meta mb-1">
              <span class="text-t1 body font-medium">Java {group.major}</span>
              <span class="java-status" data-state="excluded">{t("debug.java_not_installed")}</span>
            </div>
          {/each}
          </div>
          {#if group.check}
            {const check = $derived(group.check)}
            <div data-testid="java-update-check" class="meta text-t2 leading-relaxed min-w-0">
              <dl class="java-check-times">
                <dt>{t("debug.java_last_checked")}</dt><dd>{time(check.lastCheckedAt)}</dd>
                {#if !check.checking && check.nextCheckAt}<dt>{t("debug.java_next_check")}</dt><dd>{time(check.nextCheckAt)}</dd>{/if}
              </dl>
              {#if check.checking}<span class="java-status mt-1" role="status">{t("debug.java_checking")}</span>
              {:else}
                {#if check.deferred}<span class="java-status mt-1" role="status">{t("debug.java_update_deferred")}</span>{/if}
                {#if check.lastError}<p class="text-warning break-words" role="status">{check.lastError}</p>{/if}
              {/if}
              {#if check.cleanupError}<p class="text-warning break-words" role="status">{check.cleanupError}</p>{/if}
            </div>
          {/if}
        </section>
      {:else}<span class="meta text-t3">{t("debug.java_not_installed")}</span>{/each}
    </div>
  {:else if !error}<span class="meta text-t3">{t("common.fetching")}</span>{/if}
</DebugSection>

<style>
  [data-testid=java-inventory]{container-type:inline-size}
  .java-runtime-group{display:grid;gap:8px 20px;padding:8px 0;font:var(--meta)}
  .java-runtime-group+.java-runtime-group{border-top:1px solid var(--line-2);padding-top:20px}
  .java-check-times{display:grid;grid-template-columns:auto 1fr;gap:4px 12px}
  dt{color:var(--text-3)}
  dd{overflow-wrap:anywhere;font-variant-numeric:tabular-nums}
  .java-status{font:var(--meta);color:var(--text-2);overflow-wrap:anywhere}
  .java-status[data-state=invalid]{color:var(--warn)}
  @container(min-width:540px){
    .java-runtime-group{grid-template-columns:minmax(0,1fr) minmax(260px,1fr)}
    dd{text-align:right}
  }
</style>
