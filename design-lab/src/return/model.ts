export type Seat = "host" | "guest";
export type Client = "cold" | "parked" | "evicted";
type Stage = "outside" | "entering" | "inside" | "unavailable";
export type Action = "enter" | "cancel" | "leave" | "quit" | "evict" | "fail-wake" | "disconnect" | "reconnect";
export type AdminAction = "allow" | "unallow" | "ban" | "unban" | "kick" | "op" | "deop";
export type Move = "north" | "west" | "south" | "east";

interface Player {
  client: Client;
  stage: Stage;
  saved: boolean;
  attempts: number;
  pending: number;
  failWake: boolean;
}

const HOST_WAKE = 850;
const CLIENT_RESUME = 280;
const CLIENT_COLD = 1850;
const ARRIVAL = 300;

export function createRoom() {
  const player = (): Player => ({ client: "cold", stage: "outside", saved: false, attempts: 0, pending: 0, failWake: false });
  const players = { host: player(), guest: player() };
  players.host.saved = true;
  let hostDevice = true;
  let world: "closed" | "opening" | "open" = "closed";
  let allowed = false;
  let banned = false;
  let operator = false;
  const points = { host: { name: "ゆう", x: -7, z: 24, yaw: -90 }, guest: { name: "そら", x: 10, z: 26, yaw: 90 } };
  let openAt = 0;
  let revision = 0;

  function advance(now: number) {
    if (world === "opening" && now >= openAt) { world = "open"; revision++; }
    for (const [seat, p] of Object.entries(players)) {
      if (p.stage !== "entering") continue;
      if (!hostDevice || (seat === "guest" && (!allowed || banned))) {
        p.stage = "unavailable";
        p.pending = 0;
        revision++;
      } else if (p.client === "parked" && p.failWake && now >= p.pending) {
        p.failWake = false;
        p.client = "evicted";
        p.pending = now + CLIENT_COLD;
        revision++;
      } else if (world === "open" && now >= Math.max(openAt, p.pending) + ARRIVAL) {
        p.stage = "inside";
        p.saved = true;
        revision++;
      }
    }
  }

  function act(seat: Seat, action: Action, now: number, invited = false) {
    advance(now);
    const p = players[seat];
    if (action === "enter") {
      if (p.stage === "entering" || p.stage === "inside") return;
      if (seat === "guest" && (!allowed || banned || (!invited && !p.saved))) return;
      if (!hostDevice || (seat === "guest" && world === "closed")) {
        p.stage = "unavailable";
      } else {
        if (world === "closed") { world = "opening"; openAt = now + HOST_WAKE; }
        p.stage = "entering";
        p.pending = now + (p.client === "parked" ? CLIENT_RESUME : CLIENT_COLD);
        p.attempts++;
      }
    } else if (action === "cancel" && p.stage === "entering") {
      p.stage = "outside";
      p.pending = 0;
    } else if (action === "leave" && p.stage === "inside") {
      p.stage = "outside";
      p.client = "parked";
    } else if (action === "quit") {
      p.stage = "outside";
      p.client = "cold";
      p.pending = 0;
      p.failWake = false;
    } else if (action === "evict" && p.client === "parked" && p.stage !== "inside") {
      p.client = "evicted";
      p.failWake = false;
      if (p.stage === "entering") p.pending = Math.max(p.pending, now + CLIENT_COLD);
    } else if (action === "fail-wake" && p.client === "parked" && p.stage === "outside") {
      p.failWake = !p.failWake;
    } else if (action === "disconnect" || action === "reconnect") {
      if (seat !== "host") return;
      hostDevice = action === "reconnect";
      if (!hostDevice) {
        world = "closed";
        for (const user of Object.values(players)) {
          if (user.stage === "inside" || user.stage === "entering") {
            user.stage = "unavailable";
            user.pending = 0;
          }
        }
      }
    } else return;
    revision++;
  }

  function moderate(seat: Seat, action: AdminAction) {
    if (seat !== "host") return false;
    switch (action) {
      case "allow": allowed = true; break;
      case "unallow": allowed = false; break;
      case "ban": banned = true; break;
      case "unban": banned = false; break;
      case "op": operator = true; break;
      case "deop": operator = false; break;
      case "kick": if (players.guest.stage !== "inside") return false; break;
    }
    if (["unallow", "ban", "kick"].includes(action)) {
      if (players.guest.stage === "inside" || players.guest.stage === "entering") players.guest.stage = "outside";
      players.guest.pending = 0;
    }
    revision++;
    return true;
  }

  function move(seat: Seat, direction: Move) {
    if (players[seat].stage !== "inside") return false;
    const [dx, dz, yaw] = { north: [0, -3, 180], west: [-3, 0, 90], south: [0, 3, 0], east: [3, 0, -90] }[direction];
    const point = points[seat];
    point.x = Math.max(-160, Math.min(160, point.x + dx));
    point.z = Math.max(-120, Math.min(120, point.z + dz));
    point.yaw = yaw;
    revision++;
    return true;
  }

  function invite(now: number) {
    advance(now);
    if (!hostDevice || world !== "open" || banned) return false;
    allowed = true;
    revision++;
    return true;
  }

  function read(seat: Seat, now: number, invited = false) {
    advance(now);
    const p = players[seat];
    const known = seat === "host" || p.saved || (allowed && invited && !banned);
    const admitted = seat === "host" || (known && allowed && !banned);
    const present = admitted ? (["host", "guest"] as const).filter((other) => players[other].stage === "inside") : [];
    return {
      revision, world: admitted ? world : "closed" as const, known, admitted,
      hostDevice: admitted && hostDevice, guestSaved: p.saved, stage: p.stage,
      client: p.client, attempts: p.attempts, playerReady: now >= p.pending, failWake: p.failWake,
      canInvite: seat === "host" && world === "open" && hostDevice,
      present, markers: present.map((other) => ({ ...points[other] })),
      access: seat === "host" ? { allowed, banned, operator, online: players.guest.stage === "inside" } : null,
    };
  }
  return { act, invite, read, moderate, move };
}

export type View = ReturnType<ReturnType<typeof createRoom>["read"]>;
