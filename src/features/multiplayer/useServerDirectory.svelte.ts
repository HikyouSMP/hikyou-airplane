import { onMount } from "svelte";
import { eventScope } from "../../lib/eventScope";
import { listGroups, listServers, type Group, type ListedServer, type ServerState } from "./api";
import { serverRows } from "./worldPresentation";

type Server = Omit<Extract<ListedServer, { status: "ok" }>, "players">;
type Failure = Extract<ListedServer, { status: "unreadable" }>;

export function useServerDirectory() {
  let groups = $state<Group[]>([]);
  let servers = $state<Record<string, Server>>({});
  let players = $state<Record<string, string[]>>({});
  let unreadable = $state<Failure[]>([]);
  let loaded = $state(false);
  let loadError = $state("");
  let syncError = $state("");
  let order = $state<string[]>([]);
  let sequence = 0;
  let syncing = false;
  let disposed = false;
  const stateAt = new Map<string, number>();
  const presenceAt = new Map<string, number>();

  function updateGroup(group: Group) {
    const index = groups.findIndex(item => item.id === group.id);
    if (index < 0) groups.push(group);
    else groups[index] = group;
  }

  function presence(id: string, names: string[], revision: number) {
    if ((presenceAt.get(id) ?? 0) > revision) return;
    presenceAt.set(id, revision);
    const previous = players[id];
    if (previous?.length !== names.length || names.some((name, i) => previous[i] !== name)) {
      players[id] = names;
    }
  }

  function state(id: string, value: ServerState, revision: number) {
    if ((stateAt.get(id) ?? 0) > revision) return;
    stateAt.set(id, revision);
    if (servers[id]) servers[id].state = value;
    if (value === "stopped") presence(id, [], revision);
  }

  // An event for A must not invalidate B. Track state and presence separately:
  // a late poll must neither resurrect a stopped roster nor erase a new join.
  function merge(listed: ListedServer[], revision: number, full: boolean) {
    const ids = new Set<string>();
    for (const item of listed) {
      if (item.status !== "ok") continue;
      const id = item.manifest.id;
      ids.add(id);
      if (full) servers[id] = { status: item.status, manifest: item.manifest, address: item.address, state: servers[id]?.state ?? item.state };
      if (!servers[id]) continue;
      state(id, item.state, revision);
      if (servers[id].state !== "stopped") presence(id, item.players, revision);
    }
    if (!full) return;
    unreadable = listed.filter((item): item is Failure => item.status === "unreadable");
    for (const id of Object.keys(servers)) {
      if (ids.has(id)) continue;
      delete servers[id];
      delete players[id];
      stateAt.delete(id);
      presenceAt.delete(id);
    }
    if (!order.length) {
      const rows = serverRows(groups);
      const open = ({ world }: (typeof rows)[number]) =>
        world.hostedHere && servers[world.id]?.state === "running";
      order = [...rows.filter(open), ...rows.filter(row => !open(row))].map(row => row.world.id);
    }
  }

  let latestFull = 0;
  async function refresh() {
    const revision = ++sequence;
    latestFull = revision;
    try {
      const [next, listed] = await Promise.all([listGroups(), listServers()]);
      if (disposed || revision !== latestFull) return;
      groups = next;
      merge(listed, revision, true);
      loadError = syncError = "";
      loaded = true;
    } catch (error) {
      if (!disposed && revision === latestFull) loadError = String(error);
    }
  }

  async function reconcile() {
    if (disposed || syncing || document.hidden) return;
    const revision = ++sequence;
    syncing = true;
    try {
      const listed = await listServers();
      if (disposed || revision < latestFull) return;
      merge(listed, revision, false);
      syncError = "";
    } catch (error) {
      if (!disposed && revision >= latestFull) syncError = String(error);
    } finally {
      syncing = false;
    }
  }

  onMount(() => {
    const events = eventScope();
    void events.on<{ id: string; state: ServerState }>("hosted-server://state", ({ payload }) => {
      state(payload.id, payload.state, ++sequence);
      if (payload.state === "running" || payload.state === "stopped") void refresh();
    });
    void events.on<{ id: string; players: string[] }>("hosted-server://presence", ({ payload }) => {
      presence(payload.id, payload.players, ++sequence);
    });
    void refresh();
    const timer = setInterval(reconcile, 4000);
    document.addEventListener("visibilitychange", reconcile);
    return () => {
      disposed = true;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", reconcile);
      events.dispose();
    };
  });

  return {
    refresh, reconcile, updateGroup,
    get groups() { return groups; },
    get servers() { return servers; },
    get players() { return players; },
    get unreadable() { return unreadable; },
    get loaded() { return loaded; },
    get loadError() { return loadError; },
    get syncError() { return syncError; },
    get order() { return order; },
  };
}
