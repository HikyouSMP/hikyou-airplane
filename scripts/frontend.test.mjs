import { expect, test } from "bun:test";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { resolveUpdate } from "../src/lib/state.ts";
import { css } from "../src/lib/dom.ts";
import { javaRuntimeState, managedJavaName } from "../src/features/java/javaRuntimes.ts";
import { withSmartProfileDisplay } from "../src/features/profiles/latestReleasePlus.ts";

const root = resolve(import.meta.dirname, "..");

test("smart profile display preserve the backend's completed target while newer versions exist", () => {
  const latest = { id: "smart:latest-plus", smartKey: "latest-plus", mcVersion: "1.21", loader: "auto", resolved: { mcVersion: "1.21", loader: "fabric", loaderVersion: "0.16" } };
  const snapshot = { id: "smart:snapshot-plus", smartKey: "snapshot-plus", mcVersion: "24w32a", loader: "auto", resolved: { mcVersion: "24w32a", loader: "fabric", loaderVersion: "0.16" } };
  expect(withSmartProfileDisplay(snapshot, { latest: { snapshot: "25w01a" } }).mcVersion).toBe("24w32a");
  expect(withSmartProfileDisplay(latest, { latest: { release: "1.22" } }).mcVersion).toBe("1.21");
});

test("Java status distinguishes defaults, excluded installations, cleanup and errors", () => {
  expect(javaRuntimeState({ selected: true, legacy: false, error: null })).toBe("default");
  expect(javaRuntimeState({ selected: false, legacy: true, error: null })).toBe("excluded");
  expect(javaRuntimeState({ selected: false, legacy: false, error: null })).toBe("cleanup");
  for (const legacy of [true, false]) {
    expect(javaRuntimeState({ selected: false, legacy, error: "missing binary" })).toBe("invalid");
  }
});

test("managed Zulu uses its product name without relabeling other vendors", () => {
  expect(managedJavaName({ directory: "zulu-21", vendor: "Azul Systems, Inc." })).toBe("Azul Zulu");
  expect(managedJavaName({ directory: "zulu-21", vendor: "Unknown" })).toBe("Unknown");
  expect(managedJavaName({ directory: "liberica-nik-21", vendor: "BellSoft" })).toBe("BellSoft");
});

test("frontend has no React runtime or JSX source", () => {
  const manifest = JSON.parse(readFileSync(resolve(root, "package.json"), "utf8"));
  const dependencies = { ...manifest.dependencies, ...manifest.devDependencies };
  for (const name of ["react", "react-dom", "react-i18next", "lucide-react", "framer-motion", "@vitejs/plugin-react", "@types/react", "@types/react-dom"]) {
    expect(dependencies[name]).toBeUndefined();
  }
  for (const entry of readdirSync(resolve(root, "src"), { recursive: true })) {
    expect(String(entry).endsWith(".tsx")).toBe(false);
    if (!/\.(?:ts|svelte)$/.test(String(entry))) continue;
    const source = readFileSync(resolve(root, "src", String(entry)), "utf8");
    expect(source).not.toMatch(/(?:from\s+|import\s*\(|require\s*\()["'](?:react(?:-dom|-i18next)?|lucide-react|framer-motion)(?:\/[^"']*)?["']/);
  }
});

test("state updates preserve value and functional update contracts", () => {
  expect(resolveUpdate(2, 5)).toBe(5);
  expect(resolveUpdate(2, (previous) => previous + 3)).toBe(5);
  const original = { enabled: false };
  expect(resolveUpdate(original, (previous) => ({ ...previous, enabled: true }))).toEqual({ enabled: true });
  expect(original.enabled).toBe(false);
});

test("retired skin and screenshot managers have no frontend entry or dependency", () => {
  const manifest = JSON.parse(readFileSync(resolve(root, "package.json"), "utf8"));
  expect(manifest.dependencies.skinview3d).toBeUndefined();
  expect(manifest.dependencies.three).toBeUndefined();
  for (const file of [
    "src/components/AppearanceView.svelte",
    "src/components/AppearancePlayerPreview.svelte",
    "src/components/ScreenshotGalleryApp.svelte",
    "src/components/ScreenshotImage.svelte",
    "src/hooks/useScreenshotGallery.svelte.ts",
  ]) expect(existsSync(resolve(root, file))).toBe(false);
  const entry = readFileSync(resolve(root, "src/main.ts"), "utf8");
  expect(entry).not.toMatch(/screenshots|Appearance/);
});

test("inline styles keep CSS units and custom properties", () => {
  expect(css({ width: 12, opacity: 0.5, marginTop: 0, "--offset": 3, display: undefined }))
    .toBe("width:12px;opacity:0.5;margin-top:0;--offset:3");
});
