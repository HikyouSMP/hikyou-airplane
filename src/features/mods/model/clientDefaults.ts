import preset from "../../../../src-tauri/src/core/client_defaults.json";
import type { TemplateEntry } from "./modTemplate";

export const requiredVia = preset.find(mod => mod.projectId === "rIC2XJV4");
export function fabricDefaults(entries: TemplateEntry[]) {
  const pending = new Map(preset.map(mod => [mod.projectId, mod]));
  const next: TemplateEntry[] = [];
  const removed: string[] = [];
  let added = 0;
  for (const entry of entries) {
    const fabric = !entry.loaders || entry.loaders.includes("fabric");
    if (pending.delete(entry.projectId)) {
      if (!fabric) added++;
      next.push(fabric ? entry : {...entry, loaders:[...(entry.loaders ?? []), "fabric"]});
    } else if (!fabric) {
      next.push(entry);
    } else {
      removed.push(entry.name);
      const loaders = entry.loaders?.filter(id => id !== "fabric") ?? ["forge","quilt","neoforge"];
      if (loaders.length) next.push({...entry, loaders});
    }
  }
  for (const mod of pending.values()) next.push({...mod, folderId:null});
  return {next, added:added + pending.size, removed, total:preset.length};
}
