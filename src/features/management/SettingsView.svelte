<script module lang="ts">
import type { LauncherSettings } from "../../types";
export type UpdateSettings = (
  patch: (settings: LauncherSettings) => LauncherSettings,
) => void;
</script>
<script lang="ts">
import ManagementWorkspace from "./ManagementWorkspace.svelte";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { createTranslation } from "../../lib/i18n.svelte";
import SettingSelect from "../../components/ui/SettingSelect.svelte";
import MaterialSlider from "../../components/ui/MaterialSlider.svelte";
import NumberInput from "../../components/ui/NumberInput.svelte";
import JavaRuntimeSettings from "../java/JavaRuntimeSettings.svelte";
import ClientSettings from "../mods/ClientSettings.svelte";
import {useModTemplate} from "../mods/state/useModTemplate.svelte";
import {inventoryFor} from "../java/javaInventoryCache";
import { SBtn, SGroup, SRow, Toggle } from "../../components/ui/ui.ts";

let {
  settings,
  updateSettings,
  manifestLoading,
  onBack,
  onRefreshManifest,
}: {
  settings: LauncherSettings;
  updateSettings: UpdateSettings;
  manifestLoading: boolean;
  onBack: () => void;
  onRefreshManifest: () => Promise<boolean> | void;
} = $props();
const translation = createTranslation();
const { t, i18n } = translation;
const labModules = $derived([
    {
      key: "lowLatencyGc",
      label: t("settings.jvm_lab_low_latency_gc"),
    },
    {
      key: "aggressiveJit",
      label: t("settings.jvm_lab_aggressive_jit"),
    },
    {
      key: "codeCache",
      label: t("settings.jvm_lab_code_cache"),
    },
    {
      key: "g1Client",
      label: t("settings.jvm_lab_g1_client"),
    },
  ] as const);

let refreshResult=$state("");
let refreshFailed=$state(false);
async function refreshList(){
  refreshResult="";refreshFailed=false;
  try {
    const changed=await onRefreshManifest();
    if(changed!==undefined) refreshResult=t(changed?"settings.list_updated":"settings.no_changes");
  } catch(e){refreshFailed=true;refreshResult=String(e)}
}
const template=useModTemplate();
let section = $state("client");
$effect(()=>{
  const memory=settings.game.memoryMb;
  const timer=setTimeout(()=>void inventoryFor(memory).catch(()=>console.warn("Java inventory prefetch unavailable")),180);
  return ()=>clearTimeout(timer);
});
let languageError = $state("");
let languagePending = $state(false);
const sections = $derived([
  {id:"client", label:t("groups.client_setup")},
  {id:"game", label:t("settings.game_group")},
  {id:"java", label:"Java"},
  {id:"launcher", label:t("settings.launcher_group")},
  ...(settings.advanced.enabled ? [{id:"advanced",label:t("settings.advanced_group")}] : [])
]);
const active = $derived(sections.some(s => s.id === section) ? section : "client");
</script>
<ManagementWorkspace title={t("settings.title")} {sections} {active} onSelect={id => section=id} {onBack}>
      {#if active === "client"}
        <ClientSettings model={template}/>
      {:else if active === "game"}
        <SGroup>
          <SRow
            label={t("settings.memory_label")}
            sub={t("settings.memory_sub", { mb: settings.game.memoryMb })}
          >
            <div class="flex items-center gap-2">
              <MaterialSlider scale={1024} unit="GiB"
                min={512}
                max={16384}
                step={512}
                value={settings.game.memoryMb}
                onChange={(value) =>
                  updateSettings((state) => ({
                    ...state,
                    game: { ...state.game, memoryMb: value },
                  }))
                }
              />
            </div>
          </SRow>
          <SRow
            label={t("settings.launch_after_create_label")}
            sub={t("settings.launch_after_create_sub")}
          >
            <Toggle
              on={settings.game.launchAfterCreate !== false}
              onToggle={() =>
                updateSettings((state) => ({
                  ...state,
                  game: {
                    ...state.game,
                    launchAfterCreate: !(state.game.launchAfterCreate !== false),
                  },
                }))
              }
            />
          </SRow>
          <SRow
            label={t("settings.latest_plus_label")}
            sub={t("settings.latest_plus_sub")}
          >
            <Toggle
              on={settings.game.latestReleasePlus !== false}
              onToggle={() =>
                updateSettings((state) => ({
                  ...state,
                  game: {
                    ...state.game,
                    latestReleasePlus: !(state.game.latestReleasePlus !== false),
                  },
                }))
              }
            />
          </SRow>
          <SRow
            label={t("settings.snapshot_plus_label")}
            sub={t("settings.snapshot_plus_sub")}
          >
            <Toggle
              on={settings.game.snapshotPlus === true}
              onToggle={() =>
                updateSettings((state) => ({
                  ...state,
                  game: {
                    ...state.game,
                    snapshotPlus: state.game.snapshotPlus !== true,
                  },
                }))
              }
            />
          </SRow>
          <SRow
            label={t("settings.latest_plus_mode_label")}
            sub={t("settings.latest_plus_mode_sub")}
          >
            <div>
              <SettingSelect label={t("settings.latest_plus_mode_label")}
                value={settings.game.latestReleasePlusMode ?? "balanced"}
                options={[
                  { value: "fast", label: t("settings.latest_plus_fast") },
                  { value: "balanced", label: t("settings.latest_plus_balanced") },
                  { value: "strict", label: t("settings.latest_plus_strict") },
                ]}
                onChange={(mode) =>
                  updateSettings((state) => ({
                    ...state,
                    game: {
                      ...state.game,
                      latestReleasePlusMode: mode as "fast" | "balanced" | "strict",
                    },
                  }))
                }
              />
            </div>
          </SRow>
          <SRow
            label={t("settings.window_size_label")}
            sub={t("settings.window_size_sub")}
          >
            <div class="flex items-center gap-1">
              <NumberInput
                label={t("settings.width")}
                min={640}
                max={3840}
                step={8}
                value={settings.game.windowW ?? 854}
                onCommit={(value) =>
                  updateSettings((state) => ({
                    ...state,
                    game: { ...state.game, windowW: value },
                  }))
                }
                className="field text-center"
              />
              <span class="meta">×</span>
              <NumberInput
                label={t("settings.height")}
                min={480}
                max={2160}
                step={8}
                value={settings.game.windowH ?? 480}
                onCommit={(value) =>
                  updateSettings((state) => ({
                    ...state,
                    game: { ...state.game, windowH: value },
                  }))
                }
                className="field text-center"
              />
            </div>
          </SRow>
          <SRow
            label={t("settings.refresh_version_label")}
            sub={t("settings.refresh_version_sub")}
            last
          >
            <SBtn onClick={refreshList} disabled={manifestLoading}>
              {manifestLoading ? t("common.updating") : t("common.update")}
            </SBtn>
          </SRow>
          {#if refreshResult}<p class="operation-result" role={refreshFailed?"alert":"status"}>{refreshResult}</p>{/if}
        </SGroup>

      {:else if active === "java"}
        <JavaRuntimeSettings overrides={settings.game.javaOverrides ?? {}} memoryMb={settings.game.memoryMb}
          legacyPath={settings.advanced.enabled ? settings.advanced.jdkOverride : undefined}
          onChange={(major, path) => updateSettings((state) => {
            const javaOverrides = { ...state.game.javaOverrides };
            javaOverrides[major] = path;
            return { ...state, game: { ...state.game, javaOverrides } };
          })}
          onClearLegacy={() => updateSettings((state) => ({ ...state, advanced: { ...state.advanced, jdkOverride: "" } }))} />


      {:else if active === "launcher"}
        <SGroup label={t("settings.language_label")}>
          <SRow
            label={t("settings.language_label")}
            sub={t("settings.language_sub")}
            last
          >
            <div>
              <SettingSelect label={t("settings.language_label")} disabled={languagePending}
                value={translation.language?.startsWith("ja") ? "ja" : "en"}
                options={[
                  { value: "en", label: "English" },
                  { value: "ja", label: "日本語" },
                ]}
                onChange={async (lang) => {
                  if (languagePending) return;
                  languagePending = true;
                  languageError = "";
                  try {
                    await i18n.changeLanguage(lang);
                  } catch {
                    languageError = t("common.language_failed");
                    return;
                  } finally {
                    languagePending = false;
                  }
                  updateSettings((state) => ({
                    ...state,
                    ui: { ...state.ui, locale: lang },
                  }));
                  try {
                    const log = await WebviewWindow.getByLabel("game-log");
                    await log?.emit("log://language-changed", lang);
                  } catch {
                    languageError = t("common.log_language_failed");
                  }
                }}
              />
            </div>
          </SRow>
          {#if languageError}<p role="alert" class="text-danger">{languageError}</p>{/if}
        </SGroup>

        <SGroup label={t("settings.launcher_group")}>
          <SRow
            label={t("settings.keep_visible_label")}
            sub={t("settings.keep_visible_sub")}
            last
          >
            <Toggle
              on={settings.advanced.keepLauncherVisible ?? false}
              onToggle={() =>
                updateSettings((state) => ({
                  ...state,
                  advanced: {
                    ...state.advanced,
                    keepLauncherVisible: !state.advanced.keepLauncherVisible,
                  },
                }))
              }
            />
          </SRow>
        </SGroup>

        {:else if settings.advanced?.enabled === true}
          <SGroup>
            <SRow
              label={t("settings.jvm_tuning_label")}
              sub={t("settings.jvm_tuning_sub")}
            >
              <div>
                <SettingSelect label={t("settings.jvm_tuning_label")}
                  value={settings.advanced.jvmTuningMode ?? "smooth"}
                  options={[
                    {
                      value: "smooth",
                      label: t("settings.jvm_tuning_smooth"),
                    },
                    {
                      value: "performance_lab",
                      label: t("settings.jvm_tuning_lab"),
                    },
                  ]}
                  onChange={(mode) =>
                    updateSettings((state) => ({
                      ...state,
                      advanced: {
                        ...state.advanced,
                        jvmTuningMode: mode as "smooth" | "performance_lab",
                      },
                    }))
                  }
                />
              </div>
            </SRow>
            {#if settings.advanced.jvmTuningMode === "performance_lab"}
              <SRow
                label={t("settings.jvm_lab_modules_label")}
                sub={t("settings.jvm_lab_modules_sub")}
              >
                <div class="flex max-w-[310px] flex-wrap justify-end gap-1.5">
                  {#each labModules as module (module.key)}
                    {const enabled = $derived(settings.advanced.jvmTuningModules?.[module.key] ?? true)}
                      <button
                        type="button"
                        class="choice-chip" aria-pressed={enabled}
                        onclick={() =>
                          updateSettings((state) => ({
                            ...state,
                            advanced: {
                              ...state.advanced,
                              jvmTuningModules: {
                                ...state.advanced.jvmTuningModules,
                                [module.key]:
                                  !state.advanced.jvmTuningModules[module.key],
                              },
                            },
                          }))
                        }
                      >
                        {module.label}
                      </button>
                  {/each}
                </div>
              </SRow>
            {/if}
            <SRow
              label={t("settings.jvm_flags_label")}
              sub={t("settings.jvm_flags_sub")}
            >
              <input
                type="text"
                value={settings.advanced.jvmFlagsOverride ?? ""}
                oninput={(event) =>
                  updateSettings((state) => ({
                    ...state,
                    advanced: {
                      ...state.advanced,
                      jvmFlagsOverride: event.currentTarget.value,
                    },
                  }))
                }
                placeholder="-XX:+UseZGC -Xmx4G"
                class="field" aria-label={t("settings.jvm_flags_label")}
              />
            </SRow>
            <SRow
              label={t("settings.max_downloads_label")}
              sub={t("settings.max_downloads_sub")}
            >
              <div class="flex items-center gap-1.5">
                <MaterialSlider
                  min={1}
                  max={16}
                  step={1}
                  value={settings.advanced.maxConcurrentDownloads ?? 4}
                  onChange={(value) =>
                    updateSettings((state) => ({
                      ...state,
                      advanced: {
                        ...state.advanced,
                        maxConcurrentDownloads: value,
                      },
                    }))
                  }
                />
              </div>
            </SRow>
            <SRow
              label={t("settings.keep_open_label")}
              sub={t("settings.keep_open_sub")}
            >
              <Toggle
                on={settings.advanced.keepGameOpen ?? false}
                onToggle={() =>
                  updateSettings((state) => ({
                    ...state,
                    advanced: {
                      ...state.advanced,
                      keepGameOpen: !state.advanced.keepGameOpen,
                    },
                  }))
                }
              />
            </SRow>
            <SRow
              label={t("settings.debug_visible_label")}
              sub={t("settings.debug_visible_sub")}
            >
              <Toggle
                on={settings.advanced.debugVisible ?? false}
                onToggle={() =>
                  updateSettings((state) => ({
                    ...state,
                    advanced: {
                      ...state.advanced,
                      debugVisible: !state.advanced.debugVisible,
                    },
                  }))
                }
              />
            </SRow>
            <SRow
              label={t("settings.log_inspector_label")}
              sub={t("settings.log_inspector_sub")}
            >
              <Toggle
                on={settings.advanced.logInspectorEnabled ?? false}
                onToggle={() =>
                  updateSettings((state) => ({
                    ...state,
                    advanced: {
                      ...state.advanced,
                      logInspectorEnabled: !state.advanced.logInspectorEnabled,
                    },
                  }))
                }
              />
            </SRow>
            <SRow
              label={t("settings.disable_advanced_label")}
              sub={t("settings.disable_advanced_sub")}
              last
            >
              <button
                class="setting-action"
                onclick={() =>
                  updateSettings((state) => ({
                    ...state,
                    advanced: { ...state.advanced, enabled: false },
                  }))
                }
              >
                {t("common.disable")}
              </button>
            </SRow>
          </SGroup>
        {/if}
</ManagementWorkspace>
