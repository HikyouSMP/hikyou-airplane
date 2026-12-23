import { expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";
import { resolve, join } from "node:path";

const root = resolve(import.meta.dirname, "..");
const read = path => readFileSync(join(root, path), "utf8");

test("Airplane uses its dedicated bundle, signing and installer identities", () => {
  const config = JSON.parse(read("src-tauri/tauri.conf.json"));
  expect(config.identifier).toBe("io.github.hikyousmp.hikyou-airplane");
  expect(config.productName).toBe("Hikyou Airplane");
  expect(config.bundle.windows.wix.upgradeCode).toBe("ca9fc195-6d18-4447-b746-112c84aa9dc7");
  expect(read("README.md")).toContain(config.identifier);
  expect(read("docs/runtime-boundaries.md")).toContain(config.identifier);
  const macos = read("src-tauri/src/auth/crypto/macos.rs");
  expect(macos).toContain('AIRPLANE_KEYCHAIN_ACCESS_GROUP');
  expect(macos).toContain('"io.github.hikyousmp.hikyou-airplane"');
});

test("public Markdown uses the current GitHub organization", () => {
  const files = ["README.md", "CONTRIBUTING.md", "SECURITY.md", "AGENTS.md"];
  const visit = directory => {
    for (const entry of readdirSync(join(root, directory), { withFileTypes: true })) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) visit(path);
      else if (entry.isFile() && entry.name.endsWith(".md")) files.push(path);
    }
  };
  visit("docs");
  for (const file of files) {
    expect(read(file).toLowerCase()).not.toContain("github.com/hikyou-smp/");
  }
});
