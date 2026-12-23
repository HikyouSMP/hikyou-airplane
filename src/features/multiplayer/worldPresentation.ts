import type { Group, ServerState, World } from "./api";

const admissionErrors: Record<string, string> = {
  relay_unavailable:"relay_failed",
  relay_start_failed:"relay_failed",
  relay_pipe_failed:"relay_failed",
  relay_failed:"relay_host_absent",
  relay_timeout:"relay_host_absent",
  relay_not_listening:"relay_share",
  relay_busy:"relay_busy",
  relay_denied:"relay_denied",
  relay_unanswered:"relay_unanswered",
  relay_guest_outdated:"relay_guest_outdated",
  relay_not_configured:"relay_setup",
  server_owner_required: "owner_required",
  server_admission_unconfirmed: "admission_unconfirmed",
  minecraft_identity_unavailable: "lookup_failed",
  minecraft_identity_invalid: "lookup_failed",
  server_whitelist_invalid: "whitelist_invalid",
  quick_play_not_supported: "quick_play_not_supported",
};

export function serverErrorText(error: unknown, translate: (key: string) => string) {
  const detail = error instanceof Error ? error.message : String(error);
  const key = admissionErrors[detail.split(":")[0]];
  return key ? translate("groups." + key) + " (" + detail + ")" : detail;
}

export function serverRows(groups: readonly Group[]) {
  return groups.flatMap((group) => group.worlds.map((world) => ({ group, world })));
}

export function worldStatus(
  world: Pick<World, "hostedHere" | "address">,
  state: ServerState | undefined,
  players: readonly string[],
  separator: string,
): { key: string; values?: Record<string, string | number> } {
  if (!world.hostedHere) return { key: world.address ? "state_remote" : "host_not_shared" };
  if (state !== "running" || !players.length) {
    return { key: state === "running" ? "state_local_open" : `state_${state ?? "unavailable"}` };
  }
  return {
    key: players.length > 3 ? "named_players_more" : "named_players",
    values: { names: players.slice(0, 3).join(separator), count: players.length - 3 },
  };
}

export function worldAction(
  world: Pick<World, "hostedHere" | "address">,
  localState: ServerState | undefined,
  paired=false,
): "join" | "open" | "local" | null {
  if (!world.hostedHere) return world.address || paired ? "join" : null;
  if (localState === "stopped") return "open";
  if (localState === "running") return "local";
  return null;
}

