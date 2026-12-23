import { eventScope } from "../../../lib/eventScope";
import { GameLog, crashSummary } from "./gameLog";
import { type Setter, type Ref } from '../../../lib/state';
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import i18n from "../../../i18n";
import type { DebugInfo, DownloadProgress, GamePhase, SmartProfileStatus, } from "../../../types";
type ProfileRunStates = Record<string, {
    phase: GamePhase;
    dlProgress: DownloadProgress | null;
}>;
interface UseGameEventsParams {
    activeProfileId: string | null;
    launchingProfileIdRef: Ref<string | null>;
    launchStartedAtRef: Ref<Map<string, number>>;
    setProfileRunStates: Setter<ProfileRunStates>;
    setGameError: Setter<string | undefined>;
    setDebugInfo: Setter<DebugInfo | null>;
}
export function useGameEvents(params: UseGameEventsParams) {
    $effect(() => {
        const events = eventScope();
        const logs = new Map<string, GameLog>();

        void events.on<{
            version_id: string;
            profile_id: string;
        }>("game://launching", (event) => {
            const profileId = event.payload.profile_id;
            logs.set(profileId, new GameLog());
            params.setDebugInfo((prev) => prev
                ? {
                    ...prev,
                    gameMilestones: (prev.gameMilestones ?? []).filter((milestone) => milestone.profileId !== profileId),
                }
                : prev);
            params.setProfileRunStates((prev) => ({
                ...prev,
                [profileId]: { phase: "launching", dlProgress: null },
            }));
        });

        void events.on<{
            profile_id: string;
            java_path: string;
            java_version: number;
            java_dist: string;
            use_zgc: boolean;
            jvm_policy?: DebugInfo["jvmPolicy"];
            memory_max_mb: number;
            jvm_args: string[];
            mojang_logging_config: string | null;
            freetype_libraries: string[];
            jvm_flags_override?: string | null;
            jvm_tuning_mode?: "smooth" | "performance_lab" | null;
            jdk_override?: string | null;
        }>("debug://java-info", (event) => {
            params.setDebugInfo((prev) => ({
                launcherPaths: {},
                ...prev,
                javaPath: event.payload.java_path,
                javaVersion: `Java ${event.payload.java_version} — ${event.payload.java_dist}`,
                memoryMb: event.payload.memory_max_mb,
                useZgc: event.payload.use_zgc ?? false,
                jvmPolicy: event.payload.jvm_policy ?? null,
                jvmArgs: event.payload.jvm_args,
                mojangLoggingConfig: event.payload.mojang_logging_config,
                freetypeLibraries: event.payload.freetype_libraries,
                lastProfileId: event.payload.profile_id,
                jvmFlagsOverride: event.payload.jvm_flags_override ?? null,
                jvmTuningMode: event.payload.jvm_tuning_mode ?? "smooth",
                jdkOverride: event.payload.jdk_override ?? null,
            }));
        });

        void events.on<{
            profile_id: string;
            line: string;
        }>("game://log", (event) => {
            const profileId = event.payload.profile_id;
            const log = logs.get(profileId);
            const milestone = log?.append(event.payload.line);
            if (!milestone) return;
            const startedAt = params.launchStartedAtRef.current.get(profileId);
            if (!startedAt)
                return;
            params.setDebugInfo((prev) => {
                const next = [
                    ...(prev?.gameMilestones ?? []),
                    {
                        profileId,
                        name: milestone,
                        elapsedMs: Date.now() - startedAt,
                        line: event.payload.line,
                    },
                ].slice(-12);
                return {
                    ...(prev ?? {
                        javaPath: "",
                        javaVersion: "",
                        launcherPaths: {},
                    }),
                    gameMilestones: next,
                };
            });
        });

        void events.on<{
            profile_id: string;
            version_id: string;
            total_pre_spawn_ms: number;
            java_spawn_ms: number;
            stages: Array<{
                name: string;
                ms: number;
            }>;
        }>("debug://launch-metrics", (event) => {
            const launchMetrics = {
                profileId: event.payload.profile_id,
                versionId: event.payload.version_id,
                createdAt: Math.floor(Date.now() / 1000),
                totalPreSpawnMs: event.payload.total_pre_spawn_ms,
                javaSpawnMs: event.payload.java_spawn_ms,
                stages: event.payload.stages,
            };
            invoke("record_launch_metrics", { metrics: launchMetrics }).catch((error) => {
                console.error("Failed to record launch metrics", error);
            });
            invoke<SmartProfileStatus[]>("get_smart_profile_statuses")
                .then((smartProfileStatuses) => events.active && params.setDebugInfo((prev) => ({
                ...(prev ?? {
                    javaPath: "",
                    javaVersion: "",
                    launcherPaths: {},
                }),
                smartProfileStatuses,
            })))
                .catch(() => {
                    if (events.active) params.setDebugInfo(prev => prev ? { ...prev, smartProfileStatuses: undefined } : prev);
                    console.warn("Smart profile status refresh failed.");
                });
            params.setDebugInfo((prev) => {
                const history = [
                    launchMetrics,
                    ...(prev?.launchMetricHistory ?? []).filter((item) => item.profileId !== launchMetrics.profileId),
                ].slice(0, 10);
                return {
                    ...(prev ?? {
                        javaPath: "",
                        javaVersion: "",
                        launcherPaths: {},
                    }),
                    launchMetrics,
                    launchMetricHistory: history,
                };
            });
        });

        void events.on<{
            exit_code: number | null;
            profile_id?: string;
            stopped?: boolean;
        }>("game://exit", async (event) => {
            const profileId = event.payload.profile_id;
            if (!profileId) {
                logs.clear();
                params.launchStartedAtRef.current.clear();
                params.setProfileRunStates({});
                return;
            }
            params.setProfileRunStates((prev) => {
                const next = { ...prev };
                delete next[profileId];
                return next;
            });
            const log = logs.get(profileId);
            logs.delete(profileId);
            if (event.payload.exit_code === 0 || event.payload.stopped) {
                params.launchStartedAtRef.current.delete(profileId);
                return;
            }
            const startedAt = params.launchStartedAtRef.current.get(profileId);
            const current = () => events.active && params.launchStartedAtRef.current.get(profileId) === startedAt;
            try {
                const summary = await crashSummary(profileId, startedAt, log);
                if (!current()) return;
                params.setGameError(summary);
                const window = getCurrentWindow();
                try {
                    await window.show();
                    if (current()) await window.setFocus();
                } catch {
                    console.warn("The launcher could not be brought forward.");
                }
            } catch {
                if (current()) params.setGameError(i18n.t("crash_feedback.launch_failed"));
                console.warn("Minecraft crash analysis was unavailable.");
            } finally {
                if (current()) params.launchStartedAtRef.current.delete(profileId);
            }
        });

        void events.on<DownloadProgress & {
            profile_id?: string;
        }>("download://progress", (event) => {
            const profileId = event.payload.profile_id ??
                params.launchingProfileIdRef.current ?? params.activeProfileId ??
                "__global";
            params.setProfileRunStates((prev) => ({
                ...prev,
                [profileId]: { phase: "downloading", dlProgress: event.payload },
            }));
        });
        return events.dispose;
    });
}
