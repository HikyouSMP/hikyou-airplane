import { untrack } from 'svelte';
import { createSetter, resolveUpdate, type Setter } from '../../../lib/state';
import { invoke } from "@tauri-apps/api/core";
import type { LauncherSettings, StoredAuth } from "../../../types";
export function useAuth(updateSettings: (patch: (p: LauncherSettings) => LauncherSettings) => void) {
    let savedAuth = $state<StoredAuth | null>(null);
    let authLoaded = $state(false);
    let loadFailed = $state(false);
    let revision = 0;
    const setSavedAuth: Setter<StoredAuth | null> = update => untrack(() => {
        revision++;
        loadFailed = false;
        savedAuth = resolveUpdate(savedAuth, update);
        authLoaded = true;
    });
    const setAuthLoaded = createSetter(() => authLoaded, value => { authLoaded = value; });
    const loadSavedAuth = () => {
        const request = ++revision;
        setAuthLoaded(false);
        loadFailed = false;
        return invoke<StoredAuth | null>("get_saved_auth")
            .then((auth) => {
            if (request !== revision) return;
            savedAuth = auth;
            if (!auth) return;
            updateSettings((settings) => {
                const exists = settings.accounts.some((x) => x.uuid === auth.uuid);
                if (exists)
                    return settings;
                return {
                    ...settings,
                    accounts: [auth, ...settings.accounts],
                    activeAccountUuid: settings.activeAccountUuid ?? auth.uuid ?? null,
                };
            });
        })
            .catch(() => {
                if (request !== revision) return;
                savedAuth = null;
                loadFailed = true;
            })
            .finally(() => { if (request === revision) setAuthLoaded(true); });
    };
    return {
        get loadFailed() { return loadFailed; },
        get savedAuth() {
            return savedAuth;
        },
        get setSavedAuth() {
            return setSavedAuth;
        },
        get authLoaded() {
            return authLoaded;
        },
        get loadSavedAuth() {
            return loadSavedAuth;
        }
    };
}
