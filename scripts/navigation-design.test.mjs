import { test } from "bun:test";
import assert from "node:assert/strict";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { parse } from "svelte/compiler";

const css = readFileSync("src/navigation.css", "utf8");
test("shared controls do not import feature implementations", () => {
  const root = resolve("src/components/ui");
  for (const file of readdirSync(root, {recursive: true})) {
    if (!/\.(ts|svelte)$/.test(file)) continue;
    const source = readFileSync(resolve(root, file), "utf8");
    assert.doesNotMatch(source, /(?:from\s*|import\s*\(?\s*)["'][^"']*\/features\//, file);
  }
});
test("launcher-wide controls do not reintroduce retired implementations",()=>{
  const files = readdirSync("src",{recursive:true}).filter(file=>/\.(css|svelte|ts)$/.test(file));
  for(const file of files){
    const source=readFileSync(resolve("src",file),"utf8");
    assert.doesNotMatch(source,/text-\[\d+px\]|font-size:\s*\d+(?:\.\d+)?px|fontSize:\s*\d+|--size-undefined/,file);
    assert.doesNotMatch(source,/\b(?:btn-phys|log-dropdown[\w-]*|LogDropdown|AccountDropdown)\b/,file);
    assert.doesNotMatch(source,/<select\b|\b(?:pcp-|ProfileConfigNumberInput|StorefrontLab)|\bfont\s*:\s*(?:\d+\s+)?\d+(?:\.\d+)?px/,file);
    const motions = Array.from(source.matchAll(/@keyframes\s+([\w-]+)/g),match=>match[1]);
    assert.equal(new Set(motions).size,motions.length,"Duplicate animation name in "+file);
    if(!file.endsWith("MaterialSlider.svelte")){
      assert.doesNotMatch(source,/<input\b[^>]*type=["']range["']/,file);
    }
  }
  const root=readFileSync("src/index.css","utf8");
  assert.match(root,/@import ".\/controls.css"/);
  for(const [,alias] of readFileSync("src/theme.ts","utf8").matchAll(/var\((--color-[\w-]+)\)/g)){
    assert.ok(root.includes(alias+":"),alias);
  }
});
const rules = [
  ["legacy controls", /\b(?:btn-phys|log-dropdown[\w-]*|settings-dropdown-wrap|LogDropdown)\b/],
  ["fixed local type", /\btext-(?:xs|\[\d+(?:px|rem)\])|font-size\s*:\s*\d/],
  ["local paint", /(?:#[\da-f]{6,8}\b|\brgba?\()/i],
  ["unmanaged select", /<select\b/],
];

function violations(source) {
  return rules.filter(([,pattern])=>pattern.test(source)).map(([name])=>name);
}

test("management components use shared roles, including nested imports", () => {
  const visited = new Set();
  function visit(file) {
    if (visited.has(file)) return;
    visited.add(file);
    const source = readFileSync(file,"utf8");
    assert.deepEqual(violations(source),[],file);
    if(file!==resolve("src/components/ui/MaterialSlider.svelte")){
      assert.doesNotMatch(source,/<input\b[^>]*type=["'](?:range|checkbox)["']/,file);
    }
    const tree = parse(source,{modern:true});
    for (const node of tree.instance?.content.body ?? []) {
      if(node.type !== "ImportDeclaration" || !node.source.value.startsWith(".")) continue;
      const target = resolve(dirname(file),node.source.value);
      if(target.endsWith(".svelte") && existsSync(target)) visit(target);
      if(target.endsWith("ui.ts")) {
        for(const spec of node.specifiers){
          if(spec.type==="ImportSpecifier") visit(resolve(dirname(target),spec.imported.name+".svelte"));
        }
      }
    }
  }
  for(const root of ["SettingsView","DebugView"]) visit(resolve("src/features/management/"+root+".svelte"));
  for(const child of ["SettingSelect","MaterialSlider","DebugJavaRuntimes","JavaRuntimeRow","SRow"]){
    assert.ok(visited.has(resolve((child.includes("Java")?"src/features/java/":"src/components/ui/")+child+".svelte")),child);
  }
  const shared=readFileSync("src/controls.css","utf8");
  assert.deepEqual(violations(shared),[]);
  assert.match(shared,/--control-height:\s*44px/);
  const global = readFileSync("src/index.css","utf8");
  assert.doesNotMatch(global,/\.(?:settings-dropdown-wrap|material-slider|settings-sub|toggle-track)\b/);
  assert.doesNotMatch(global,/outline:\s*none\s*!important/);
});

test("design guard rejects an old control even inside a new category", () => {
  assert.equal(violations('<select class="settings-dropdown-wrap text-[11px]" style="background:rgba(0,0,0,.2)">').length,4);
});
const roles = new Map([...css.matchAll(/--([\w-]+):#([0-9a-f]{6});/g)].map(([,key,value]) => [key,value]));
function luminance(name) {
  const color = roles.get(name);
  assert.ok(color, name);
  return color.match(/../g).reduce((sum, part, index) => {
    const c = parseInt(part, 16) / 255;
    return sum + [0.2126,0.7152,0.0722][index] * (c <= .04045 ? c / 12.92 : ((c + .055) / 1.055) ** 2.4);
  }, 0);
}

test("desktop roles retain contrast and surface order", () => {
  const surfaces = Array.from({length:5}, (_,i)=>"ink-"+i);
  const pairs = [["accent","accent-ink"],["text-1","accent-soft"],["danger","danger-soft"]];
  for (const [i, surface] of surfaces.entries()) {
    if (i) assert.ok(luminance(surface) > luminance(surfaces[i-1]));
    for (const label of ["text-1","text-2","text-3","accent","danger","warn"]) pairs.push([label,surface]);
  }
  for (const [light,dark] of pairs) {
    assert.ok((luminance(light)+.05)/(luminance(dark)+.05)>=4.5, light+" on "+dark);
  }
});

test("search surfaces share editing, caret and clear behavior",()=>{
  for(const path of ["src/features/multiplayer/GroupsShell.svelte","src/features/mods/ModTemplatePanel.svelte"]){
    const source=readFileSync(path,"utf8");
    assert.match(source,/<SearchField\b/);
    assert.doesNotMatch(source,/<input\b[^>]*type=["']search["']/);
  }
});
