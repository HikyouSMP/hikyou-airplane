import type { Profile } from "../../types";
import type { World } from "./api";

// Invitations describe the server protocol, never the host's local client build.
export function serverClient(world:World, profiles:Profile[], revision:string, latest:string|undefined, paired=false){
  // The backend gates this release on Fabric Loader and ViaFabricPlus, not Paper plugins.
  const version = (world.hostedHere || paired) && latest && /^\d+(\.\d+)+$/.test(latest) &&
    latest.localeCompare(world.mcVersion,"en",{numeric:true})>0 ? latest : world.mcVersion;
  const reusable = revision.length>0
    ? profiles.find(p=>p.mainRevision?.startsWith(revision+":") && p.mcVersion===version && p.loader==="fabric")
    : undefined;
  return {version,reusable};
}
