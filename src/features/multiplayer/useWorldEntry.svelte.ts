import { onDestroy } from "svelte";
import { invoke } from "@tauri-apps/api/core";
import type { GamePhase, Profile } from "../../types";
import type { ModTemplate } from "../mods/model/modTemplate";
import type { useServerDirectory } from "./useServerDirectory.svelte";
import { openHostedEntry, setWorldProfile, stopServer, type Group, type World, type HostedEntry } from "./api";
import { serverClient } from "./serverClient";
import { serverErrorText } from "./worldPresentation";

interface EntryOptions {
  directory: Pick<ReturnType<typeof useServerDirectory>, "groups" | "servers" | "refresh" | "reconcile" | "updateGroup" | "loadError">;
  t: (key: string) => string;
  account: string | null;
  runStates: Record<string, { phase: GamePhase }>;
  select: (id: string) => void;
  login: () => void;
  create: (version: string, loader: "fabric", name: string, revision: string) => Promise<Profile | null>;
  cancelClient: (id:string)=>Promise<void>;
  launch: (profile: Profile, address: string, retry: () => Promise<void>, hostedId?:string) => Promise<void>;
}

export function useWorldEntry(options: EntryOptions) {
  const { directory, t } = options;
  const status = $state<Record<string, string>>({});
  const joinError = $state<Record<string, string>>({});
  const entryNotice = $state<Record<string, string>>({});
  let playingWorld = $state<string | null>(null);
  const attempts = new Map<string, symbol>();
  const stopping = new Set<string>();
  let disposed = false;
  onDestroy(() => {
    disposed = true;
    attempts.clear();
  });

  function playStatus(world: World) {
    const pending = status[world.id] ?? "";
    if (playingWorld && world.id !== playingWorld) return pending;
    const phase = world.clientProfileId && options.runStates[world.clientProfileId]?.phase;
    if (phase === "running" && world.hostedHere && directory.servers[world.id]?.state !== "running") {
      return t("groups.game_open");
    }
    return phase === "running" || phase === "downloading" || phase === "launching"
      ? t(`groups.client_${phase}`) : pending;
  }

  async function profileFor(groupId: string, world: World, entry: HostedEntry | undefined, current: () => boolean) {
    const { revision } = await invoke<ModTemplate>("get_mod_template");
    if (!current()) return;
    const available = await invoke<Profile[]>("list_profiles");
    if (!current()) return;
    const paired=!world.hostedHere && !world.address;
    const latest=paired?await invoke<string|null>("relay_guest_release"):entry?.clientRelease;
    if (!current()) return;
    const { version, reusable } = serverClient(world, available, revision, latest ?? undefined,paired);
    if (!reusable) status[world.id] = t("groups.join_making_client");
    const profile = reusable ?? await options.create(version, "fabric", `Minecraft ${version}`, revision);
    if (!current()) return;
    if (!profile) throw new Error(t("groups.err_client"));
    const updated = await setWorldProfile(groupId, world.id, profile.id, world.mcVersion, revision);
    if (!current()) return;
    directory.updateGroup(updated);
    return profile;
  }

  function canCancel(world:World){
    const phase=world.clientProfileId && options.runStates[world.clientProfileId]?.phase;
    return !!status[world.id] || (playingWorld===world.id && (phase==="downloading"||phase==="launching"));
  }

  async function cancel(world:World){
    if(!canCancel(world))return;
    attempts.delete(world.id);
    const asking=status[world.id]===t("groups.relay_wait");
    delete status[world.id];
    if(asking)await invoke("cancel_relay_guest");
    if(playingWorld===world.id && world.clientProfileId){
      const phase=options.runStates[world.clientProfileId]?.phase;
      if(phase==="launching"||phase==="downloading")await options.cancelClient(world.clientProfileId);
    }
  }

  async function join(group: Group, world: World, viaRelay = false) {
    const { id } = world;
    if (disposed || Object.values(status).some(Boolean) || stopping.has(id) || playStatus(world) || directory.loadError) return;
    options.select(id);
    const account = options.account;
    if (!account) { options.login(); return; }

    // A deferred retry must still belong to this account, attempt and binding.
    const attempt = Symbol();
    attempts.clear();
    attempts.set(id, attempt);
    const current = () => attempts.get(id) === attempt && account === options.account;
    const lookup = () => directory.groups.find(item => item.id === group.id);
    status[id] = t("groups.join_preparing");
    joinError[id] = "";
    entryNotice[id] = "";
    try {
      let address = world.address;
      let mcVersion = world.mcVersion;
      let entry: HostedEntry | undefined;
      if (world.hostedHere) {
        const server = directory.servers[id];
        if (!server) throw new Error(t("groups.err_server_missing"));
        const opening = server.state === "stopped";
        status[id] = t(opening ? "groups.opening_for_play" : "groups.admission_check");
        entry = await openHostedEntry(id, opening);
        if (!current()) return;
        ({ address, mcVersion } = entry);
        if (entry.updateWarning) entryNotice[id] = t("groups.playing_installed_build");
        if (world.mcVersion !== mcVersion) await directory.refresh();
      }
      if (!current()) return;
      if (!address && world.hostedHere) throw new Error(t("groups.err_no_address"));
      const latest = lookup()?.worlds.find(item => item.id === id);
      if (!latest) throw new Error(t("groups.err_server_missing"));
      const profile = await profileFor(group.id, { ...latest, mcVersion }, entry, current);
      if (!current() || !profile) return;
      const phase=options.runStates[profile.id]?.phase;
      if(phase==="running"||phase==="launching"||phase==="downloading"){
        joinError[id]=t("groups.game_open");
        return;
      }
      if (viaRelay || !address) {
        status[id]=t("groups.relay_wait");
        address=await invoke<string>("connect_relay_guest",{serverId:id});
        if(!current())return;
      }
      status[id] = t("groups.join_launching");
      playingWorld = id;
      await options.launch(profile, address, async () => {
        const updated = lookup();
        const destination = updated?.worlds.find(item => item.id === id);
        if (current() && updated && destination?.clientProfileId === profile.id) await join(updated, destination, viaRelay);
      }, world.hostedHere && !viaRelay ? id : undefined);
      if (current()) await directory.refresh();
    } catch (error) {
      if (!current()) return;
      if (String(error) !== "server_start_cancelled") joinError[id] = serverErrorText(error, t);
      if (world.hostedHere) await directory.refresh();
    } finally {
      if (attempts.get(id) === attempt) delete status[id];
    }
  }

  async function stop({ id }: World) {
    if (disposed || stopping.has(id)) return;
    attempts.delete(id);
    delete status[id];
    delete entryNotice[id];
    delete joinError[id];
    stopping.add(id);
    try {
      await stopServer(id);
      if (!disposed) await directory.reconcile();
    } catch (error) {
      if (!disposed) joinError[id] = serverErrorText(error, t);
    } finally {
      stopping.delete(id);
    }
  }

  return { join, stop, canCancel, cancel, playStatus, joinError, entryNotice, get playingWorld() { return playingWorld; } };
}
