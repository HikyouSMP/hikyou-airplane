<script lang="ts">
  import ManagementWorkspace from "./ManagementWorkspace.svelte";
  import { createTranslation } from "../../lib/i18n.svelte";
  import type { AuthTokenDebugState, DebugInfo, DownloadProgress, GamePhase, LauncherSettings, Profile, SecurityMeasurement, StoredAuth } from "../../types";
  import { DebugRow, DebugSection } from "../../components/ui/ui.ts";
  import DebugLaunchMetrics, { formatMs, SLOW_TOTAL_MS } from "./DebugLaunchMetrics.svelte";
  import DebugJavaRuntimes from "../java/DebugJavaRuntimes.svelte";
  let { debugInfo, settings, savedAuth, profiles, profileRunStates, onBack }: {
    debugInfo: DebugInfo | null;
    settings: LauncherSettings;
    savedAuth: StoredAuth | null;
    profiles: Profile[];
    profileRunStates: Record<string, { phase: GamePhase; dlProgress: DownloadProgress | null }>;
    onBack: () => void;
  } = $props();
  const { t } = createTranslation();
  let expanded = $state(false);
  const sections = ["runtime", "sessions", "security"] as const;
  let section = $state("runtime");
  const storageBackend = $derived(debugInfo?.storageBackend ?? "");
  const storageDiagnostics = $derived(debugInfo?.storageDiagnostics);
  const usesPlatformCrypto = $derived(storageDiagnostics?.provider === "Microsoft Platform Crypto Provider");
  const verifiedPlatformCrypto = $derived(usesPlatformCrypto && storageDiagnostics?.hardwareBacking.status === "verified");
  const usesHardwareBackedStorage = $derived(verifiedPlatformCrypto || storageBackend.includes("Enclave") || storageBackend.includes("Keychain"));

  function storageMeasurementEntries(diagnostics: NonNullable<DebugInfo["storageDiagnostics"]>): Array<[string, SecurityMeasurement]> {
    return [
      ["hardwareBacking", diagnostics.hardwareBacking],
      ["keyScope", diagnostics.keyScope],
      ["exportPolicy", diagnostics.exportPolicy],
      ["userPresence", diagnostics.userPresence],
      ["pcrBinding", diagnostics.pcrBinding],
      ["accessControl", diagnostics.accessControl],
    ];
  }
  function tokenStateLabel(state: AuthTokenDebugState | undefined, translate: (key: string) => string) {
    if (!state) return translate("common.fetching");
    if (!state.available) return translate("debug.token_not_available");
    if (state.managed_by_os) return translate("debug.token_os_broker");
    return state.persisted ? translate("debug.token_encrypted_persistent") : translate("debug.token_transient_only");
  }
</script>

{#snippet measurementRow(label: string, measurement: SecurityMeasurement)}
  <DebugRow k={label} v={t(`debug.storage_status_${measurement.status}`)}
    highlight={measurement.status === "verified" || measurement.status === "enabled"}
    warn={measurement.status === "warning" || measurement.status === "unavailable"} />
{/snippet}

<ManagementWorkspace title="Debug" sections={sections.map(id => ({id,label:t(`debug.tab_${id}`)}))} active={section} onSelect={id=>section=id} {onBack}>
      {#if section === "runtime"}
      <DebugSection title={t("debug.section_java")}>
        <DebugRow k={t("debug.java_dist")} v={debugInfo?.javaVersion ?? t("debug.java_not_installed")} />
        <DebugRow k={t("debug.java_path")} v={debugInfo?.javaPath ?? "—"} mono />
        <DebugRow k={t("debug.java_memory")} v={debugInfo?.memoryMb ? `${debugInfo.memoryMb} MB` : t("debug.java_memory_val", { mb: settings.game.memoryMb })} />
        <DebugRow k={t("debug.java_last_profile")} v={debugInfo?.lastProfileId ?? t("debug.java_last_profile_pending")} />
        {#if debugInfo?.mojangLoggingConfig !== undefined}
          <DebugRow k={t("debug.mojang_logging_config")} v={debugInfo.mojangLoggingConfig ?? t("debug.mojang_logging_not_declared")} mono />
          <DebugRow k={t("debug.freetype_classpath")} v={debugInfo.freetypeLibraries?.join(", ") || t("debug.freetype_classpath_empty")} mono />
        {/if}
        <DebugRow k={t("debug.jvm_tuning")} v={debugInfo?.jvmTuningMode === "performance_lab" ? t("debug.jvm_tuning_lab") : t("debug.jvm_tuning_smooth")} />
        {#if debugInfo?.jvmPolicy}
          <DebugRow k={t("debug.jvm_collector")} v={t(`debug.collector_${debugInfo.jvmPolicy.collector}`)} />
          <DebugRow k={t("debug.jvm_initial_heap")} v={`${debugInfo.jvmPolicy.initial_heap_mb} MB`} />
          <DebugRow k={t("debug.jvm_policy_reason")} v={t(`debug.jvm_policy_reason_${debugInfo.jvmPolicy.reason}`)} />
          {#if debugInfo.jvmPolicy.fallback}<DebugRow k={t("debug.jvm_fallback")} v={t("debug.jvm_fallback_active")} warn />{/if}
        {:else if debugInfo}
          <DebugRow k={t("debug.jvm_collector")} v={debugInfo.useZgc ? t("debug.zgc_mode") : t("debug.g1gc_mode")} />
        {/if}
        {#if debugInfo?.jvmArgs?.length}
          <details class="mt-1">
            <summary class="meta text-t3 cursor-pointer select-none py-0.75 list-none">{t("debug.jvm_flags_count", { count: debugInfo.jvmArgs.length })}</summary>
            <div class="mt-1.5 flex flex-col gap-0.5">
              {#each debugInfo.jvmArgs as arg}<span class="code">{arg}</span>{/each}
            </div>
          </details>
        {/if}
      </DebugSection>
      <DebugJavaRuntimes memoryMb={settings.game.memoryMb || 2048} />
      {:else if section === "sessions"}
      <DebugSection title={t("debug.section_launch_metrics")}>
        {#if debugInfo?.launchMetrics}<DebugLaunchMetrics metrics={debugInfo.launchMetrics} />
        {:else}<span class="meta text-t3">{t("debug.launch_metrics_pending")}</span>{/if}
      </DebugSection>
      <DebugSection title={t("debug.section_game_milestones")}>
        {#if debugInfo?.gameMilestones?.length}
          <div class="debug-milestone-strip">{#each debugInfo.gameMilestones as milestone}
            <div class="debug-milestone"><span>{t(`debug.milestone_${milestone.name}`, { defaultValue: milestone.name })}</span><b>{formatMs(milestone.elapsedMs)}</b></div>
          {/each}</div>
        {:else}<span class="meta text-t3">{t("debug.game_milestones_pending")}</span>{/if}
      </DebugSection>
      <DebugSection title={t("debug.section_launch_history")}>
        {#if debugInfo?.launchMetricHistory?.length}
          {const history = $derived(debugInfo.launchMetricHistory)}
          {#each history.slice(0, expanded ? history.length : 3) as item}
            <div class="recent">
              <span title={item.profileId}>{profiles.find(p=>p.id===item.profileId)?.name ?? item.profileId}
                {#if item.createdAt}<time datetime={new Date(item.createdAt*1000).toISOString()}>{new Date(item.createdAt*1000).toLocaleString()}</time>{/if}
              </span>
              <b class={{ "slow": item.totalPreSpawnMs >= SLOW_TOTAL_MS }}>{formatMs(item.totalPreSpawnMs)}</b>
            </div>
          {/each}
          {#if history.length > 3}
            <button class="text-action" aria-expanded={expanded} onclick={()=>expanded=!expanded}>{t(expanded ? "debug.less" : "debug.more")}</button>
          {/if}
        {:else}<span class="meta text-t3">{t("debug.launch_history_pending")}</span>{/if}
      </DebugSection>
      <DebugSection title={t("debug.section_paths")}>
        {#if debugInfo?.launcherPaths}
          <div class="folders">
            {#each Object.entries(debugInfo.launcherPaths) as [key, value] (key)}
              <DebugRow k={key} v={String(value)} mono openable />
            {/each}
          </div>
        {:else}<span class="meta text-t3">{t("debug.loading")}</span>{/if}
      </DebugSection>
      <DebugSection title={t("debug.section_profiles")}>
        {#if Object.keys(profileRunStates).length === 0}<span class="meta text-t3">{t("debug.no_running_profiles")}</span>
        {:else}
          {#each Object.entries(profileRunStates) as [profileId, state] (profileId)}
            {const profile = $derived(profiles.find((item) => item.id === profileId))}
            <div class="mb-1.5">
              <DebugRow k={t("debug.profile_id")} v={profileId} mono />
              <DebugRow k={t("debug.profile_name")} v={profile?.name ?? t("debug.profile_name_unknown")} />
              <DebugRow k={t("debug.profile_phase")} v={state.phase} highlight={state.phase === "running"} warn={state.phase === "downloading"} />
              {#if state.dlProgress}<DebugRow k={t("debug.profile_progress")} v={`${state.dlProgress.completed} / ${state.dlProgress.total} (${state.dlProgress.phase})`} />{/if}
            </div>
          {/each}
        {/if}
      </DebugSection>
      {:else if section === "security"}
      <DebugSection title={t("debug.section_auth")}>
        <DebugRow k={t("debug.auth_username")} v={savedAuth?.username ?? t("debug.auth_not_logged_in")} />
        <DebugRow k="UUID" v={savedAuth?.uuid ?? "—"} mono />
        <DebugRow k={t("debug.auth_token_expiry")} v={savedAuth?.expires_at ? new Date(savedAuth.expires_at * 1000).toLocaleString() : "—"} />
        <DebugRow k={t("debug.token_minecraft_access")} v={tokenStateLabel(debugInfo?.authTokens?.minecraft_access, t)} highlight={debugInfo?.authTokens?.minecraft_access.available ?? false} />
        <DebugRow k={t("debug.token_microsoft_refresh")} v={tokenStateLabel(debugInfo?.authTokens?.microsoft_refresh, t)} highlight={debugInfo?.authTokens?.microsoft_refresh.available ?? false} />
        <DebugRow k={t("debug.token_microsoft_access")} v={t("debug.token_transient_only")} />
        <DebugRow k={t("debug.token_xbox_user")} v={t("debug.token_transient_only")} />
        <DebugRow k={t("debug.token_xsts")} v={t("debug.token_transient_only")} />
      </DebugSection>
      <DebugSection title={t("debug.section_secure_storage")}>
        <DebugRow k={t("debug.storage_backend")} v={debugInfo?.storageBackend ?? t("common.fetching")} highlight={usesHardwareBackedStorage} warn={usesPlatformCrypto && !verifiedPlatformCrypto} />
        {#if storageDiagnostics}
          {@render measurementRow(t("debug.storage_hardware_backing"), storageDiagnostics.hardwareBacking)}
          {@render measurementRow(t("debug.storage_key_scope"), storageDiagnostics.keyScope)}
          {@render measurementRow(t("debug.storage_export_policy"), storageDiagnostics.exportPolicy)}
          {@render measurementRow(t("debug.storage_user_presence"), storageDiagnostics.userPresence)}
          {@render measurementRow(t("debug.storage_pcr_binding"), storageDiagnostics.pcrBinding)}
          {@render measurementRow(t("debug.storage_access_control"), storageDiagnostics.accessControl)}
          <details class="mt-1">
            <summary class="meta text-t3 cursor-pointer select-none py-0.75 list-none">{t("debug.storage_measurement_evidence")}</summary>
            <div class="mt-1.5 flex flex-col gap-1 meta leading-[1.55] text-t3">{#each storageMeasurementEntries(storageDiagnostics) as [name, item]}
              <div><span class="text-t2">{name}</span>: {item.detail} {item.evidence}</div>
            {/each}</div>
          </details>
        {/if}
        {#if debugInfo?.storageBackend}
          <div class={["mt-1.5 mb-0.5 px-2 py-1.25 rounded-md meta leading-normal",
            verifiedPlatformCrypto ? "highlight" : "warning"]}>
            {storageDiagnostics?.sessionOnly ? t("common.session_only") : verifiedPlatformCrypto ? t("debug.tpm_protection") : t("debug.tpm_unverified")}
          </div>
        {/if}
      </DebugSection>
      {/if}
</ManagementWorkspace>
<style>
  .recent{display:flex;align-items:center;gap:12px;min-height:48px;font:var(--body)}
  .recent span{overflow-wrap:anywhere}
  .recent{padding-block:8px}
  time{display:block;font:var(--meta);color:var(--text-2);font-variant-numeric:tabular-nums}
  b{margin-left:auto;font:var(--code);white-space:nowrap}
  .slow{color:var(--warn)}
  .folders{display:grid;align-items:start;grid-template-columns:repeat(auto-fit,minmax(min(100%,244px),1fr));gap:8px 16px}
</style>
