<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Profile } from "../../types";
  import ProfileConfigPanel from "./ProfileConfigPanel.svelte";
  let { inline=false, onManage, onPlay, profile, globalDefaults, onClose, onSave, onDelete }: {
    onManage?:()=>void;inline?:boolean;onPlay?:()=>Promise<void>;
    profile: Profile; globalDefaults: { memoryMb: number; windowW: number; windowH: number }; onClose: () => void;
    onSave: (id: string, changes: { name: string; memoryMb: number | null; windowW: number | null; windowH: number | null }) => void | Promise<void>;
    onDelete: (profileId: string) => void;
  } = $props();
  async function openFolder() {
    await invoke<Record<string, string>>("get_launcher_paths").then((paths) => {
      const baseDir = profile.kind === "smart" ? String(paths.smart_profiles ?? "") : String(paths.profiles ?? "");
      const folderName = profile.kind === "smart" ? profile.smartKey : profile.id;
      if (!baseDir || !folderName) throw new Error("profile_directory_unavailable");
      const separator = baseDir.includes("\\") ? "\\" : "/";
      const profileFolder = [baseDir, folderName, ".minecraft"].join(separator);
      return invoke("open_folder", { path: profileFolder });
    });
  }
</script>

<ProfileConfigPanel {inline} {onManage} {onPlay} {profile} {globalDefaults} {onClose} {onSave} {onDelete} onOpenFolder={openFolder} />
