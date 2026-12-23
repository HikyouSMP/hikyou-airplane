import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { resolve } from "node:path";
import { projectRoot } from "./build-privacy.mjs";
import { runTauri } from "./tauri.mjs";

// Stage only the approved binary. No pairing material belongs in an installer.
const [file, expected, mode] = process.argv.slice(2);
if (process.platform !== "win32" || process.arch !== "x64" || process.env.CARGO_BUILD_TARGET) {
  throw new Error("Relay packaging requires a native x64 Windows build");
}
if (!file || !/^[a-f0-9]{64}$/i.test(expected ?? "") || (mode && mode !== "--check")) {
  throw new Error("Usage: bun run build:relay <relay.exe> <approved SHA256> [--check]");
}
const digest = path => createHash("sha256").update(readFileSync(path)).digest("hex");
const pin = expected.toLowerCase();
if (digest(file) !== pin) throw new Error("Unexpected Relay binary");
const bin = resolve(projectRoot, "src-tauri/binaries");
mkdirSync(bin, {recursive:true});
const staged = resolve(bin, "hikyou-relay-x86_64-pc-windows-msvc.exe");
copyFileSync(file, staged);
if (digest(staged) !== pin) throw new Error("Relay staging failed");
process.env.HIKYOU_BUNDLED_RELAY_SHA256 = pin;
const args = ["build", "--config", "src-tauri/tauri.relay.conf.json"];
if (mode === "--check") args.push("--debug", "--no-bundle");
process.exitCode = await runTauri(args);
