import { playerSkin,serverLog } from "./api";
import {loginIds} from "./map/locatorColor";
import {invoke} from "@tauri-apps/api/core";
const lookups=new Map<string,{until:number;ids:Promise<Record<string,string>>}>();
export function identities(serverId:string){
  const cached=lookups.get(serverId);
  if(cached && cached.until>Date.now())return cached.ids;
  const ids=Promise.allSettled([serverLog(serverId),invoke<{players:{uuid:string|null;name:string}[]}>("hosted_roster",{serverId})]).then(([log,roster])=>{
    const entries=loginIds(log.status==="fulfilled"?log.value:[]);
    if(roster.status==="fulfilled")for(const person of roster.value.players){
      if(person.uuid)entries[person.name.toLowerCase()]??=person.uuid;
    }
    return entries;
  });
  if(lookups.size>=32)lookups.clear();
  lookups.set(serverId,{until:Date.now()+2500,ids});
  return ids;
}
// Share in-flight reads. Missing skins and transient errors may recover on a later visit.
const skins = new Map<string, Promise<string | null>>();
const decoded=new Map<string,string>();
export const normalize=(id:string)=>id.toLowerCase().replace(/-/g,"");
export function skinFor(uuid: string): Promise<string | null> {
  uuid=normalize(uuid);
  let pending = skins.get(uuid);
  if (!pending) {
    pending = playerSkin(uuid).then(url => {
      if (!url) skins.delete(uuid);
      return url;
    }).catch(() => {
      skins.delete(uuid);
      console.warn("Skin unavailable; using initials until next visit.");
      return null;
    });
    if(skins.size>=256){
      const oldest=skins.keys().next();
      if(!oldest.done){skins.delete(oldest.value);decoded.delete(oldest.value)}
    }
    skins.set(uuid, pending);
  }
  return pending;
}

export function decodedSkin(id: string) {
  return decoded.get(id);
}

export function rememberDecoded(id: string, url: string) {
  if (skins.has(id)) decoded.set(id, url);
}

export function discardSkin(id: string) {
  skins.delete(id);
  decoded.delete(id);
}
