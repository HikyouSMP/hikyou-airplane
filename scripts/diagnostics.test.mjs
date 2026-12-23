import { expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

test("application diagnostics stay enabled", () => {
  const violations = [];
  for (const root of ["src", "src-tauri/src", "src-tauri/crates"]) {
    for (const name of readdirSync(root, { recursive: true })) {
      if (!/\.(rs|ts|svelte)$/.test(name)) continue;
      const file = join(root, name);
      const source = readFileSync(file, "utf8");
      const suppressed = /#!?\[\s*(?:allow|expect)\s*\(|svelte-ignore|@ts-(?:ignore|nocheck)/;
      const emptyHandler = /\.catch\(\s*\(\s*\)\s*=>\s*\{\s*\}\s*\)/;
      if (suppressed.test(source) || emptyHandler.test(source)) violations.push(file);
    }
  }
  expect(violations).toEqual([]);
  for (const file of ["tsconfig.json", "tsconfig.node.json"]) {
    expect(readFileSync(file, "utf8")).not.toMatch(/"skipLibCheck"\s*:\s*true/);
  }
  expect(readFileSync("vite.config.ts", "utf8")).not.toMatch(/pluginTimings\s*:\s*false/);
});
