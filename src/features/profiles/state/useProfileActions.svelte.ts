import { type Setter, type Ref } from '../../../lib/state';
import { invoke } from "@tauri-apps/api/core";
import type { DownloadProgress, GamePhase, LauncherSettings, LoaderType, Profile, StoredAuth, } from "../../../types";
import { sortProfiles } from "./useProfiles.svelte";
import { isSmartProfile } from "../latestReleasePlus";
import { useProfileCreation } from "./useProfileCreation.svelte";
type ProfileRunStates = Record<string, {
    phase: GamePhase;
    dlProgress: DownloadProgress | null;
}>;
interface UpdateProfileChanges {
    name: string;
    memoryMb: number | null;
    windowW: number | null;
    windowH: number | null;
}
interface UseProfileActionsParams {
    onSetupRequired: (id: string) => void;
    savedAuth: StoredAuth | null;
    handleWebviewLogin: () => void | Promise<void>;
    setProfiles: Setter<Profile[]>;
    setActiveProfileId: Setter<string | null>;
    settings: LauncherSettings;
    profileRunStates: ProfileRunStates;
    setProfileRunStates: Setter<ProfileRunStates>;
    setGameError: Setter<string | undefined>;
    launchingProfileIdRef: Ref<string | null>;
    launchStartedAtRef: Ref<Map<string, number>>;
}
export function useProfileActions(params: UseProfileActionsParams) {

    let reviewProfile = $state<Profile|null>(null);
    let resume: (()=>Promise<void>) | undefined;
    const creation = useProfileCreation(profile => {
        params.setProfiles(previous => [profile, ...previous]);
        params.setActiveProfileId(profile.id);
    }, params.setGameError);
    const attempts = new Map<string, AbortController>();
    const handleLaunchGame = async (targetProfile: Profile, options?: { hostedId?:string; quickPlay?: string; retryJoin?:()=>Promise<void> }):Promise<void> => {
        if (!params.savedAuth) {
            await params.handleWebviewLogin();
            return;
        }
        const profileKey = targetProfile.id;
        if (attempts.has(profileKey)) {
            return;
        }
        const currentPhase = params.profileRunStates[profileKey]?.phase;
        if (currentPhase === "running" ||
            currentPhase === "launching" ||
            currentPhase === "downloading") {
            return;
        }
        const attempt = new AbortController();
        attempts.set(profileKey, attempt);
        params.launchingProfileIdRef.current = profileKey;
        params.launchStartedAtRef.current.set(profileKey, Date.now());
        params.setProfileRunStates((prev) => ({
            ...prev,
            [profileKey]: { phase: "downloading", dlProgress: null },
        }));
        try {
            const resolvedDynamic = isSmartProfile(targetProfile) ? targetProfile.resolved : null;
            if (attempt.signal.aborted)
                throw new Error("__launch_cancelled__");
            const version = resolvedDynamic?.mcVersion ||
                targetProfile.mcVersion;
            const targetLoader = (resolvedDynamic?.loader as LoaderType | undefined) ||
                (targetProfile.loader as LoaderType | undefined) || "vanilla";
            const loaderVersion = resolvedDynamic?.loaderVersion ||
                targetProfile.loaderVersion ||
                null;
            const memoryMb = targetProfile.memoryMb || params.settings.game.memoryMb || 2048;
            params.setGameError(undefined);
            const advanced = params.settings.advanced;
            const request = {
                version,
                memoryMb,
                loaderType: targetLoader,
                loaderVersion,
                profileId: profileKey,
                eventProfileId: profileKey,
                windowWidth: targetProfile.windowW ?? params.settings.game.windowW ?? 854,
                windowHeight: targetProfile.windowH ?? params.settings.game.windowH ?? 480,
                jvmFlagsOverride: advanced?.enabled && advanced.jvmFlagsOverride
                    ? advanced.jvmFlagsOverride
                    : null,
                jvmTuningMode: advanced?.enabled && advanced.jvmTuningMode
                    ? advanced.jvmTuningMode
                    : "smooth",
                jvmTuningModules: advanced?.enabled && advanced.jvmTuningMode === "performance_lab"
                    ? Object.entries(advanced.jvmTuningModules ?? {})
                        .filter(([, enabled]) => enabled)
                        .map(([key]) => key)
                        .join(",")
                    : null,
                jdkOverride: advanced?.enabled && advanced.jdkOverride
                    ? advanced.jdkOverride
                    : null,
                javaOverrides: params.settings.game.javaOverrides ?? {},
                maxConcurrentDownloads: advanced?.maxConcurrentDownloads ?? 16,
                hostedServerId: options?.hostedId ?? null,
                quickPlayMultiplayer: options?.quickPlay ?? null,
            };
            await invoke("launch_game", { request });
            if (attempt.signal.aborted) {
                await invoke("stop_game", { profileId: profileKey });
                throw new Error("__launch_cancelled__");
            }
            params.setProfiles((prev) => {
                const updated = prev.map((item) => item.id === targetProfile.id
                    ? {
                        ...item,
                        lastLaunchedAt: new Date().toISOString(),
                    }
                    : item);
                return sortProfiles(updated);
            });
            params.setProfileRunStates((prev) => prev[profileKey] ? {
                ...prev,
                [profileKey]: { phase: "running", dlProgress: null },
            } : prev);
            if (!options?.quickPlay && !params.settings.advanced?.keepGameOpen &&
                !params.settings.advanced?.keepLauncherVisible) {
                await invoke("hide_main_window", { reason: "game_launched" }).catch(console.error);
            }
        }
        catch (error) {
            params.launchStartedAtRef.current.delete(profileKey);
            params.setProfileRunStates((prev) => {
                const next = { ...prev };
                delete next[profileKey];
                return next;
            });
            if (!String(error).includes("__launch_cancelled__")) {
                if(String(error).includes("mod_decision_required:")){
                    reviewProfile=targetProfile;
                    resume=options?.quickPlay?options.retryJoin:()=>handleLaunchGame(targetProfile);
                    params.setGameError(undefined);
                    return;
                }
                if (options?.quickPlay) throw error;
                if(String(error).includes('plus_play_setup_required')){params.onSetupRequired(profileKey);params.setGameError(undefined);}
                else params.setGameError(String(error));
            }
        }
        finally {
            if (params.launchingProfileIdRef.current === profileKey) {
                params.launchingProfileIdRef.current = null;
            }
            attempts.delete(profileKey);
        }
    };
    const handleStopGame = async (profileId: string) => {
        attempts.get(profileId)?.abort();
        try {
            await invoke("stop_game", { profileId });
            params.setProfileRunStates((previous) => {
                const next = { ...previous };
                delete next[profileId];
                return next;
            });
        }
        catch (error) {
            params.setGameError(String(error));
        }
    };
    const handleUpdateProfileFull = async (id: string, changes: UpdateProfileChanges) => {

        const updated = await invoke<Profile>("update_profile", {
            id,
            name: changes.name.trim() || undefined,
            memoryMb: changes.memoryMb ?? 0,
            windowW: changes.windowW ?? 0,
            windowH: changes.windowH ?? 0,
        });
        params.setProfiles((prev) => prev.map((profile) => (profile.id === id ? updated : profile)));
    };
    return {
        get reviewProfile(){return reviewProfile;},
        closeReview(){reviewProfile=null;resume=undefined;},
        async resumeReview(){
            const run=resume;
            reviewProfile=null;
            resume=undefined;
            await run?.();
        },
        get creationReview() { return creation.review; },
        answerCreation: creation.finish,
        handleCreateProfile: creation.create,
        get handleLaunchGame() {
            return handleLaunchGame;
        },
        get handleStopGame() {
            return handleStopGame;
        },
        get handleUpdateProfileFull() {
            return handleUpdateProfileFull;
        }
    };
}
