import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { dirname, join, normalize } from "node:path";
import test from "node:test";
import { parse } from "svelte/compiler";
import { parseSync } from "vite";

// Test fixtures must not make a retired screen look like a shipping dependency.
function dependencies(file) {
  const source = readFileSync(file, "utf8");
  const component = file.endsWith(".svelte") ? parse(source, { modern: true }) : null;
  const scripts = component
    ? [component.module, component.instance].filter(Boolean)
        .map(script => source.slice(script.content.start, script.content.end))
    : [source];
  return scripts.flatMap(script => {
    const { program, errors } = parseSync(`${file}.ts`, script);
    assert.deepEqual(errors, [], `${file}: cannot parse`);
    return specifiers(program);
  });
}

// Every import form counts, including type-only and dynamic ones.
function specifiers(node) {
  if (Array.isArray(node)) return node.flatMap(specifiers);
  if (!node || typeof node !== "object") return [];
  const own = /^(Import|Export|TSImportType)/.test(node.type ?? "")
    ? [node.source, node.argument, node.argument?.literal]
        .map(source => source?.value).filter(value => typeof value === "string")
    : [];
  return [...own, ...Object.values(node).flatMap(specifiers)];
}

test("each frontend module belongs to a shipping window", () => {
  const files = new Set(readdirSync("src", { recursive: true, withFileTypes: true })
    .filter(entry => entry.isFile() && /\.(ts|svelte)$/.test(entry.name) && !entry.name.endsWith(".d.ts"))
    .map(entry => normalize(join(entry.parentPath, entry.name))));
  const all = new Set(files);
  function visit(file) {
    if (!files.delete(file)) return;
    for (const spec of dependencies(file)) {
      if (spec === "@tauri-apps/api/event") {
        assert.equal(file, join("src", "lib", "eventScope.ts"),
          `${file}: use eventScope so late registrations cannot outlive the screen`);
      }
      if (!spec.startsWith(".")) continue;
      const base = join(dirname(file), spec);
      const target = [base, base + ".ts", join(base, "index.ts")].find(path => all.has(path));
      if (target) visit(target);
    }
  }
  visit(join("src", "main.ts"));
  assert.deepEqual([...files].sort(), [], "Unreachable sources: move fixtures to tests or connect the real entry");
});
