// Design Lab: a separate, dev-only page for trying UI candidates before they reach the product.
// Run with `bun run lab`. Nothing here is part of the launcher build.
import { defineConfig, type Plugin } from "vite";
import { appendFile, mkdir, readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import { svelte } from "@sveltejs/vite-plugin-svelte";

const here = dirname(fileURLToPath(import.meta.url));
const picksFile = join(here, "rounds", "picks.jsonl");
const MAX_BODY = 32 * 1024;

type Pick = { round: number; choices: Record<string, string>; notes: Record<string, string>; overall: string; scenario: string | null };

function isStringRecord(value: unknown, maxKeys: number, maxLen: number): value is Record<string, string> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const entries = Object.entries(value);
  return entries.length <= maxKeys && entries.every(([k, v]) => k.length <= 40 && typeof v === "string" && v.length <= maxLen);
}

function parsePick(raw: string): Pick | null {
  let value: unknown;
  try { value = JSON.parse(raw); } catch { return null; }
  if (typeof value !== "object" || value === null) return null;
  const v = value as Record<string, unknown>;
  if (typeof v.round !== "number" || !Number.isInteger(v.round) || v.round < 1) return null;
  if (!isStringRecord(v.choices, 32, 40) || !isStringRecord(v.notes, 32, 2000)) return null;
  if (typeof v.overall !== "string" || v.overall.length > 4000) return null;
  if (v.scenario !== null && typeof v.scenario !== "string") return null;
  return { round: v.round, choices: v.choices, notes: v.notes, overall: v.overall, scenario: v.scenario as string | null };
}

/** Saves the designer's picks as JSON lines in design-lab/rounds so the next round can read them. */
function picks(): Plugin {
  return {
    name: "design-lab-picks",
    configureServer(server) {
      server.middlewares.use("/__lab/picks", (req, res) => {
        const reply = (status: number, body: unknown) => {
          res.statusCode = status;
          res.setHeader("content-type", "application/json; charset=utf-8");
          res.end(JSON.stringify(body));
        };
        if (req.method === "GET") {
          readFile(picksFile, "utf8").then(
            (text) => {
              const lines = text.split("\n").filter(Boolean).slice(-30);
              const parsed: unknown[] = [];
              for (const line of lines) { try { parsed.push(JSON.parse(line)); } catch { parsed.push({ unreadable: true }); } }
              reply(200, parsed.reverse());
            },
            (error: NodeJS.ErrnoException) => error.code === "ENOENT" ? reply(200, []) : reply(500, { error: "unreadable" }),
          );
          return;
        }
        if (req.method !== "POST") { reply(405, { error: "method" }); return; }
        let body = "";
        let tooLarge = false;
        req.on("data", (chunk: Buffer) => {
          body += chunk.toString("utf8");
          if (body.length > MAX_BODY) { tooLarge = true; req.destroy(); }
        });
        req.on("end", () => {
          if (tooLarge) { reply(413, { error: "too_large" }); return; }
          const pick = parsePick(body);
          if (!pick) { reply(400, { error: "invalid" }); return; }
          const line = JSON.stringify({ savedAt: new Date().toISOString(), ...pick }) + "\n";
          mkdir(dirname(picksFile), { recursive: true })
            .then(() => appendFile(picksFile, line, "utf8"))
            .then(() => reply(200, { ok: true }), () => reply(500, { error: "write_failed" }));
        });
      });
    },
  };
}

export default defineConfig({
  root: here,
  plugins: [svelte({ configFile: join(here, "..", "svelte.config.js") }), picks()],
  clearScreen: false,
  server: { port: 1430, strictPort: true, host: "127.0.0.1" },
});
