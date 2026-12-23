import { invoke } from "@tauri-apps/api/core";
import i18n from "../../../i18n";
import type { CrashAnalysis, ParsedCrash } from "../../../types";

const capacity = 2000;

export class GameLog {
    private lines: string[] = [];
    private cursor = 0;
    private milestones = new Set<string>();

    append(line: string) {
        this.lines[this.cursor] = line;
        this.cursor = (this.cursor + 1) % capacity;
        const name = classifyMilestone(line);
        if (!name || this.milestones.has(name)) return null;
        this.milestones.add(name);
        return name;
    }

    recent() {
        return this.lines.slice(this.cursor).concat(this.lines.slice(0, this.cursor));
    }
}

function classifyMilestone(line: string) {
    if (line.includes("Loading Minecraft")) return "loader_start";
    if (line.includes("Reloading ResourceManager")) return "resource_reload";
    if (line.includes("Loaded ") && line.includes(" recipes")) return "recipes_loaded";
    if (line.includes("Created:") && line.includes("textures/atlas")) return "atlas_created";
    if (line.includes("Stopping!")) return "normal_shutdown";
    return null;
}

export async function crashSummary(profileId: string, startedAt: number | undefined, log?: GameLog) {
    const lang = i18n.language?.startsWith("en") ? "en" : "ja";
    const report = await invoke<CrashAnalysis | null>("get_latest_crash_analysis", {
        profileId, lang, sinceMs: startedAt ?? null,
    });
    if (report) return report.parsed.diagnosis.summary;
    const logLines = log?.recent();
    if (!logLines?.length) return i18n.t("crash_feedback.launch_failed");
    const parsed = await invoke<ParsedCrash>("parse_crash_log", { logLines, lang });
    return parsed.diagnosis.summary;
}
