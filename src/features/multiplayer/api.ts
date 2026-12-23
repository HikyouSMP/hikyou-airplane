// v2 MVP: typed wrappers for groups, hosted servers and invites. The backend validates everything.
import { invoke } from "@tauri-apps/api/core";

export type Role = "owner" | "manager" | "member";
export interface Member { name: string; uuid: string | null; role: Role }
export interface World {
  id: string; name: string; mcVersion: string; hostedHere: boolean;
  address: string | null; clientProfileId: string | null;
  clientTemplateRevision?: string;
  lastSelectedAt?: string;
}
export interface Group { id: string; name: string; createdAt: string; members: Member[]; worlds: World[] }

export type ServerState = "stopped" | "preparing" | "starting" | "running" | "stopping";
export interface ServerManifest {
  id: string; groupId: string; name: string; mcVersion: string; paperBuild: number;
  javaMajor: number; port?: number; memoryMb: number;
  plugins: { project: string; version: string; fileName: string }[];
}
export type ListedServer =
  | { status: "ok"; manifest: ServerManifest; address: string; state: ServerState; players: string[] }
  | { status: "unreadable"; id: string; reason: string };
export interface HostedEntry { clientRelease?:string|null; mcVersion: string; address: string; updateWarning: string | null; }

export interface Invite {
  format: string;
  group: { id: string; name: string };
  world: { id: string; name: string; mcVersion: string; address: string | null };
  inviter: { name: string; uuid: string | null } | null;
  members: { name: string; uuid: string | null }[];
  issuedAt: string;
}
export interface InviteLink { id: string; url: string; invite: Invite }

export const listGroups = () => invoke<Group[]>("list_groups");
export const createGroup = (name: string) => invoke<Group>("create_group", { name });
export const setWorldProfile = (groupId: string, worldId: string, profileId: string, mcVersion: string, revision:string) =>
  invoke<Group>("set_group_world_profile", { groupId, worldId, profileId, mcVersion, revision });
export const createHostedWorld = (groupId: string, name: string, memoryMb: number, eulaAccepted: boolean) =>
  invoke<Group>("create_hosted_world", { groupId, name, memoryMb, eulaAccepted });
export const listServers = () => invoke<ListedServer[]>("list_hosted_servers");
export interface ServerMap { width: number; height: number; colors: number[]; center_x:number; center_z:number; step:number; player_texture?:string|null; off_map_texture?:string|null; off_limits_texture?:string|null; crafting_texture?:string|null; trading_texture?:string|null }
export interface Marker {activity?:"crafting"|"trading";name:string; x:number; z:number; yaw?:number | null}
export interface Activity { events:{time:string; kind:"chat"|"advancement"|"death"; player:string; text:string;japanese_title?:string}[]; markers:Marker[]; marker_error:boolean; saved_positions?:boolean }
export const hostedActivity = (serverId:string) => invoke<Activity>("get_hosted_activity",{serverId});
export const serverMap = (serverId: string,center?:number[]) => invoke<ServerMap | null>("get_hosted_server_map", { serverId,center });
export const openHostedEntry = (serverId: string, allowStart: boolean) => invoke<HostedEntry>("open_hosted_entry", { serverId, allowStart });
export const stopServer = (serverId: string) => invoke<void>("stop_hosted_server", { serverId });
export const serverLog = (serverId: string) => invoke<string[]>("get_hosted_server_log", { serverId });
export const createInvite = (groupId: string, worldId: string) =>
  invoke<InviteLink>("create_invite", { groupId, worldId });
export const playerSkin = (uuid: string) => invoke<string | null>("get_player_skin", { uuid });

/** Client mods every new Hikyou client starts with (toggleable). Modrinth project IDs. */
