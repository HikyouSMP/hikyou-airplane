import { randomUUID } from "node:crypto";
import type { Plugin } from "vite";
import { createRoom, type Action, type AdminAction, type Move, type Seat } from "./model.ts";

const actions = new Set<Action>(["enter", "cancel", "leave", "quit", "evict", "fail-wake", "disconnect", "reconnect"]);
const admin = new Set<AdminAction>(["allow", "unallow", "ban", "unban", "kick", "op", "deop"]);
const moves = new Set<Move>(["north", "west", "south", "east"]);
const idPattern = /^[a-zA-Z0-9-]{1,48}$/;

export function returnLab(): Plugin {
  const rooms = new Map<string, { model: ReturnType<typeof createRoom>; invitation: string; epoch: string }>();
  return {
    name: "return-lab",
    configureServer(vite) {
      vite.middlewares.use("/__return", (request, response) => {
        const respond = (code: number, value: unknown) => {
          response.statusCode = code;
          response.setHeader("Content-Type", "application/json; charset=utf-8");
          response.setHeader("Cache-Control", "no-store");
          response.end(JSON.stringify(value));
        };
        if (request.method !== "GET" && request.method !== "POST") return respond(405, { error: "method" });
        if (request.headers["sec-fetch-site"] && request.headers["sec-fetch-site"] !== "same-origin") return respond(403, { error: "origin" });
        if (request.method === "POST" && request.headers.origin !== `http://${request.headers.host}`) return respond(403, { error: "origin" });
        const params = new URL(request.url ?? "/", "http://localhost").searchParams;
        const room = params.get("room") ?? "";
        if (!idPattern.test(room)) return respond(400, { error: "room" });
        const seat: Seat = params.get("seat") === "guest" ? "guest" : "host";
        let entry = rooms.get(room);
        if (!entry) {
          if (rooms.size >= 64) return respond(503, { error: "lab_full" });
          entry = { model: createRoom(), invitation: randomUUID(), epoch: randomUUID() };
          rooms.set(room, entry);
        }
        const invited = params.get("invite") === entry.invitation;
        const now = performance.now();
        const view = () => ({ ...entry.model.read(seat, now, invited), epoch: entry.epoch });
        if (request.method === "GET") return respond(200, view());
        const action = params.get("action");
        if (action === "invite" && seat === "host") {
          return entry.model.invite(now) ? respond(200, { invite: entry.invitation }) : respond(409, { error: "closed" });
        }
        if (action === "reset" && seat === "host") {
          rooms.delete(room);
          return respond(200, { reset: true });
        }
        if (action && admin.has(action as AdminAction)) {
          return entry.model.moderate(seat, action as AdminAction) ? respond(200, view()) : respond(403, { error: "management_denied" });
        }
        if (action && moves.has(action as Move)) {
          return entry.model.move(seat, action as Move) ? respond(200, view()) : respond(409, { error: "not_in_world" });
        }
        if (!action || !actions.has(action as Action)) return respond(400, { error: "action" });
        entry.model.act(seat, action as Action, now, invited);
        respond(200, view());
      });
    },
  };
}
