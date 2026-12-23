import { invoke } from "@tauri-apps/api/core";
import type { LoaderType, LoaderVersion, Profile } from "../../../types";
import type { TemplatePreview } from "../../mods/model/modTemplate";

const loaders = {
    vanilla: { label: "Vanilla", command: null },
    fabric: { label: "Fabric", command: "get_fabric_versions" },
    quilt: { label: "Quilt", command: "get_quilt_versions" },
    neoforge: { label: "NeoForge", command: "get_neoforge_versions" },
    forge: { label: "Forge", command: "get_forge_versions" },
} satisfies Record<LoaderType, { label: string; command: string | null }>;

async function resolveLoader(loader: LoaderType, mcVersion: string) {
    const { command } = loaders[loader];
    if (!command) return null;
    const versions = await invoke<LoaderVersion[]>(command, { mcVersion });
    const selected = versions.find(version => version.stable) ?? versions[0];
    if (!selected?.version) throw new Error("No compatible loader release is available. Retry the version check.");
    return selected.version;
}

type Review = { preview: TemplatePreview; mcVersion: string; loader: LoaderType; mainClient: boolean };

export function useProfileCreation(created: (profile: Profile) => void, fail: (error: string) => void) {
    let pending = false;
    let disposed = false;
    let review = $state.raw<Review | null>(null);
    let answer: ((ids: string[] | null) => void) | undefined;

    function finish(ids: string[] | null) {
        review = null;
        answer?.(ids);
        answer = undefined;
    }

    $effect(() => () => {
        disposed = true;
        finish(null);
    });

    async function create(mcVersion: string, loader: LoaderType, name?: string, expectedRevision?: string) {
        // The review and its backend token belong to a single creation attempt.
        if (pending || disposed) return null;
        pending = true;
        try {
            const loaderVersion = await resolveLoader(loader, mcVersion);
            if (disposed) return null;
            const preview = await invoke<TemplatePreview>("preview_profile_mod_template", { mcVersion, loader });
            if (disposed) return null;
            const mainClient = expectedRevision !== undefined;
            if (mainClient && preview.revision !== expectedRevision) throw new Error("template_preview_changed");
            let projectIds = preview.items.filter(item => item.status === "available").map(item => item.projectId);
            if (preview.items.some(item => item.status === "unavailable")) {
                review = { preview, mcVersion, loader, mainClient };
                const selection = await new Promise<string[] | null>(resolve => { answer = resolve; });
                if (selection === null || disposed) return null;
                projectIds = selection;
            }
            const profile = await invoke<Profile>("create_profile", {
                name: name?.trim() || `${loaders[loader].label} ${mcVersion}`,
                ...(mainClient ? { mainClient } : {}),
                mcVersion, loader, loaderVersion,
                templatePreview: { revision: preview.revision, token: preview.token, projectIds },
            });
            if (!disposed) created(profile);
            return profile;
        } catch (error) {
            if (!disposed) fail(String(error));
            return null;
        } finally {
            pending = false;
        }
    }

    return { create, finish, get review() { return review; } };
}
