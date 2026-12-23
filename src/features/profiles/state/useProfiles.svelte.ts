import { createSetter } from '../../../lib/state';
import { invoke } from "@tauri-apps/api/core";
import { eventScope } from "../../../lib/eventScope";
import type { Profile } from "../../../types";
export function sortProfiles(profiles: Profile[]) {
    return [...profiles].sort((a, b) => {
        const aSmart = a.kind === "smart";
        const bSmart = b.kind === "smart";
        if (aSmart || bSmart) {
            if (aSmart && bSmart) {
                const order = ["smart:latest-plus", "smart:snapshot-plus"];
                return order.indexOf(a.id) - order.indexOf(b.id);
            }
            return aSmart ? -1 : 1;
        }
        if (!a.lastLaunchedAt && !b.lastLaunchedAt)
            return 0;
        if (!a.lastLaunchedAt)
            return 1;
        if (!b.lastLaunchedAt)
            return -1;
        return b.lastLaunchedAt.localeCompare(a.lastLaunchedAt);
    });
}
export function useProfiles() {
    let profiles = $state<Profile[]>([]);
    const setProfiles = createSetter(() => profiles, value => { profiles = value; });
    const refreshProfiles = async () => {
        const loaded = await invoke<Profile[]>("list_profiles");
        const sorted = sortProfiles(loaded);
        setProfiles(sorted);
        return sorted;
    };
    $effect(() => {
        const events = eventScope();
        void events.on<{ profileId: string; resolved: NonNullable<Profile["resolved"]> }>("mods://prepared", ({ payload }) => {
            setProfiles(previous => previous.map(profile => profile.id === payload.profileId ? { ...profile, resolved: payload.resolved } : profile));
        });
        return events.dispose;
    });
    return {
        get profiles() {
            return profiles;
        },
        setProfiles,
        get refreshProfiles() {
            return refreshProfiles;
        }
    };
}
