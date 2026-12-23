import { invoke } from "@tauri-apps/api/core";
import i18n from "../../../i18n";
import type { DebugInfo, LauncherSettings, SecureStorageDiagnostics } from "../../../types";
import type { Setter } from "../../../lib/state";

interface JavaProbe {
    found: boolean;
    java_version: number | null;
    java_full_version: string | null;
    java_dist: string | null;
    java_path: string | null;
    use_zgc: boolean;
    memory_mb: number;
}

export function useDiagnostics(
    visible: () => boolean,
    settings: () => LauncherSettings,
    update: Setter<DebugInfo | null>,
) {
    function merge(patch: Partial<DebugInfo>) {
        update(previous => ({
            javaPath: "-", javaVersion: "-", launcherPaths: {}, ...previous, ...patch,
        }));
    }

    // Session-only storage affects the home screen even when Debug is closed.
    $effect(() => {
        let active = true;
        invoke<SecureStorageDiagnostics>("get_secure_storage_diagnostics")
            .then(storageDiagnostics => {
                if (active) merge({ storageDiagnostics, storageBackend: storageDiagnostics.backend });
            }).catch(console.error);
        return () => { active = false; };
    });

    $effect(() => {
        if (!visible()) return;
        let active = true;
        function read<K extends "smartProfileStatuses" | "launcherPaths" | "authTokens" | "launchMetricHistory">(
            key: K, command: string, args?: Record<string, unknown>,
        ) {
            invoke<DebugInfo[K]>(command, args).then(value => {
                if (active) merge({ [key]: value });
            }).catch(console.error);
        }
        read("smartProfileStatuses", "get_smart_profile_statuses");
        read("launcherPaths", "get_launcher_paths");
        read("authTokens", "get_auth_token_debug_status");
        read("launchMetricHistory", "get_launch_metric_history", { limit: 10 });
        return () => { active = false; };
    });

    $effect(() => {
        if (!visible()) return;
        const { game, advanced } = settings();
        const override = advanced?.enabled && advanced.jdkOverride ? advanced.jdkOverride : null;
        let active = true;
        invoke<JavaProbe>("get_java_debug_info", { memoryMb: game.memoryMb || 2048 })
            .then(info => {
                if (!active || (!info.found && !override)) return;
                // A launch event is stronger evidence than a probe of the defaults.
                update(previous => previous?.lastProfileId ? previous : {
                    launcherPaths: {}, ...previous,
                    javaPath: override ?? info.java_path ?? "-",
                    javaVersion: override ? i18n.t("debug.custom_jdk", { path: override })
                        : `Java ${info.java_full_version ?? info.java_version} - ${info.java_dist ?? "unknown"}`,
                    memoryMb: info.memory_mb,
                    useZgc: info.use_zgc,
                });
            }).catch(console.error);
        return () => { active = false; };
    });
}
