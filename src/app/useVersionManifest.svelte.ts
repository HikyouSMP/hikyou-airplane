import { onMount } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import type { VersionManifest } from "../types";

export function useVersionManifest() {
    let manifest = $state.raw<VersionManifest | null>(null);
    let loading = $state(true);
    let active = false;
    let sequence = 0;
    let automatic = false;
    let manual: Promise<boolean> | undefined;

    async function read(mode: "initial" | "automatic" | "manual") {
        const request = ++sequence;
        const next = mode === "initial"
            ? await invoke<VersionManifest>("get_version_manifest")
            : await invoke<VersionManifest>("refresh_version_manifest", { automatic: mode === "automatic" });
        if (!active || sequence !== request) return false;
        if (manifest && JSON.stringify(manifest) === JSON.stringify(next)) return false;
        manifest = next;
        return true;
    }

    async function check() {
        if (!active || automatic || loading) return;
        automatic = true;
        try {
            await read("automatic");
        } catch {
            if (active) console.warn("Version check unavailable; keeping the last known releases.");
        } finally {
            automatic = false;
        }
    }

    function refresh() {
        if (manual) return manual;
        if (!active) return Promise.reject(new Error("Version list is closed"));
        loading = true;
        manual = read("manual").finally(() => {
            manual = undefined;
            if (active) loading = false;
        });
        return manual;
    }

    onMount(() => {
        active = true;
        // The backend checks disk freshness; this does not force an hourly download.
        const timer = setInterval(check, 60 * 60 * 1000);
        void read("initial").then(applied => {
            if (!active || manual) return;
            loading = false;
            if (applied) void check();
        }).catch(error => {
            if (active && !manual) loading = false;
            console.error("manifest:", error);
        });
        return () => {
            active = false;
            clearInterval(timer);
        };
    });

    return { refresh, get manifest() { return manifest; }, get loading() { return loading; } };
}
