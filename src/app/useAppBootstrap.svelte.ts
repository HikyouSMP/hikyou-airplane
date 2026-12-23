import { onMount } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import i18n from "../i18n";
import { mergeSettings } from "../features/management/state/useSettings.svelte";
import type { LauncherSettings } from "../types";
interface UseAppBootstrapParams {
    applyLoadedSettings: (settings: LauncherSettings) => void;
    markSettingsLoaded: (error?: unknown) => void;
    loadSavedAuth: () => void;
    refreshProfiles: () => Promise<unknown>;
}
export function useAppBootstrap(params: UseAppBootstrapParams) {
    onMount(() => {
        let active = true;
        async function initialize() {
            try {
                const settings = await invoke<LauncherSettings>("get_settings");
                if (!active) return;
                const merged = mergeSettings(settings);
                params.applyLoadedSettings(merged);
                if (merged.ui?.locale && merged.ui.locale !== i18n.language) {
                    i18n.changeLanguage(merged.ui.locale).catch(() => console.warn("Could not restore display language."));
                }
            } catch (error) {
                if (active) params.markSettingsLoaded(error);
            }
            if (active) params.loadSavedAuth();
        }
        void initialize();
        params.refreshProfiles().catch(console.error);
        return () => { active = false; };
    });
}
