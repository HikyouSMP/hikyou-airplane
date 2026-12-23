import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { projectRoot } from "./build-privacy.mjs";
import { runTauri } from "./tauri.mjs";

const acquire = async () => async () => {};
const dev = (args, options, signal, run) => run(process.execPath, args, options, signal);

test("dev starts Tauri without a sidecar build and preserves target arguments", async () => {
  for (const args of [["dev"], ["dev", "-t", "aarch64-pc-windows-msvc"], ["dev", "--target=x86_64-pc-windows-msvc"]]) {
    let calls = 0;
    expect(await runTauri(args, { acquire, dev, run: async (_, commandArgs) => {
      calls++;
      expect(commandArgs.slice(1)).toEqual(args);
      return 0;
    } })).toBe(0);
    expect(calls).toBe(1);
  }
});

test("CLI failure releases the owned session", async () => {
  let released = 0;
  expect(await runTauri(["dev"], {
    acquire: async () => async () => { released++; }, dev,
    run: async () => 7,
  })).toBe(7);
  expect(released).toBe(1);
});

test("help bypasses the session and preserves CLI exit status", async () => {
  for (const args of [["dev", "--help"], ["info"], ["build", "--help"]]) {
    expect(await runTauri(args, { acquire: () => { throw new Error("not a build"); },
      run: async (_, commandArgs) => {
        expect(commandArgs.slice(1)).toEqual(args);
        return args.includes("--help") ? 0 : 3;
      },
    })).toBe(args.includes("--help") ? 0 : 3);
  }
});

test("development and packaging do not require or distribute .NET", () => {
  const config = JSON.parse(readFileSync(resolve(projectRoot, "src-tauri/tauri.conf.json"), "utf8"));
  expect(config.build.beforeDevCommand).toBe("bun run dev");
  expect(config.build.beforeBuildCommand).toBe("bun run build");
  expect(config.build.beforeBundleCommand).toBe("bun scripts/check-bundle-inputs.mjs");
  const windows = JSON.parse(readFileSync(resolve(projectRoot, "src-tauri/tauri.windows.conf.json"), "utf8"));
  expect(windows.bundle.externalBin).toEqual([]);
  expect(windows.bundle.resources).toEqual([]);
  for (const workflow of ["check.yml", "release.yml"]) {
    const text = readFileSync(resolve(projectRoot, ".github/workflows", workflow), "utf8");
    expect(text).not.toContain("setup-dotnet");
    expect(text).not.toContain("prepare:auth-broker");
  }
});

test("unsafe existing-profile Modpack import has no IPC entry", () => {
  const commands = readFileSync(resolve(projectRoot, "src-tauri/app_commands.rs"), "utf8");
  expect(commands).not.toContain("install_modrinth_modpack");
  expect(commands).toContain("install_modpack_as_profile");
  expect(commands).toContain("restore_retired_profile");
});

test("retired command UI and filename-based Mod mutations are not exposed by IPC", () => {
  const registry = readFileSync(resolve(projectRoot, "src-tauri/app_commands.rs"), "utf8");
  const commands = new Set(Array.from(registry.matchAll(/::(\w+)\s*\[/g), match => match[1]));
  expect(commands.has("set_profile_mod_choice")).toBe(true);
  for (const name of [
    "clear_api_cache", "get_cache_stats", "apply_log_window_backdrop", "open_crash_report_issue",
    "prepare_smart_profile", "ensure_log_inspector_enabled_cmd",
    "get_default_shortcut", "suspend_shortcut", "register_shortcut", "copy_profile_options",
    "get_profile_mods", "get_profile_mod_requests", "remove_requested_mod",
    "remove_profile_mod", "toggle_profile_mod", "backfill_mod_metadata",
  ]) expect(commands.has(name)).toBe(false);
});
