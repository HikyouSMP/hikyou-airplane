// Fictional sample data for the lab. No real players, skins or worlds.
import { DEPTH, HEIGHT, WIDTH, type Storefront } from "../../src/storefront/render";

export interface Person {
  id: string;
  name: string;
  /** Skin colours: hair, skin, shirt, pants, shoes. */
  colors: { hair: string; skin: string; shirt: string; pants: string; shoes: string };
}

export interface Session { when: string; who: string[]; length: string }

export interface SampleGroup {
  id: string;
  name: string;
  world: string;
  version: string;
  members: string[];
  present: string[];
  place: Storefront;
  sessions: Session[];
}

export const PEOPLE: Record<string, Person> = {
  me: { id: "me", name: "あなた", colors: { hair: "#2b2320", skin: "#d9a882", shirt: "#3a5a8c", pants: "#2c3140", shoes: "#4a4a4a" } },
  yu: { id: "yu", name: "ゆう", colors: { hair: "#6b4226", skin: "#e2b493", shirt: "#c8553d", pants: "#33394a", shoes: "#5a3b28" } },
  sora: { id: "sora", name: "そら", colors: { hair: "#e8d7a0", skin: "#f0c8a8", shirt: "#5fa6d9", pants: "#e9e6dd", shoes: "#7a7a7a" } },
  kaito: { id: "kaito", name: "かいと", colors: { hair: "#1d1d22", skin: "#c99572", shirt: "#3f7a3c", pants: "#4a3a2a", shoes: "#2a2a2a" } },
  mio: { id: "mio", name: "みお", colors: { hair: "#a8456a", skin: "#f2cdb4", shirt: "#ecece6", pants: "#7a4aa8", shoes: "#e690ad" } },
  ren: { id: "ren", name: "れん", colors: { hair: "#3c2a1e", skin: "#b07a55", shirt: "#e4c04a", pants: "#26282b", shoes: "#96503f" } },
  hina: { id: "hina", name: "ひな", colors: { hair: "#d98a3a", skin: "#f3d2b8", shirt: "#2f8f96", pants: "#5d6163", shoes: "#ecece6" } },
};

class Builder {
  palette: string[] = [];
  blocks = new Array<number>(WIDTH * HEIGHT * DEPTH).fill(0);
  set(x: number, y: number, z: number, block: string | null) {
    if (x < 0 || x >= WIDTH || y < 0 || y >= HEIGHT || z < 0 || z >= DEPTH) return;
    let slot = 0;
    if (block) {
      slot = this.palette.indexOf(block) + 1;
      if (slot === 0) { this.palette.push(block); slot = this.palette.length; }
    }
    this.blocks[(y * DEPTH + z) * WIDTH + x] = slot;
  }
  fill(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, block: string | null) {
    for (let y = y0; y <= y1; y++) for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) this.set(x, y, z, block);
  }
  ring(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, block: string) {
    for (let y = y0; y <= y1; y++) for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) {
      if (x === x0 || x === x1 || z === z0 || z === z1) this.set(x, y, z, block);
    }
  }
  blob(cx: number, cy: number, cz: number, r: number, block: string) {
    for (let y = cy - r; y <= cy + r; y++) for (let z = cz - r; z <= cz + r; z++) for (let x = cx - r; x <= cx + r; x++) {
      const d = (x - cx) ** 2 + ((y - cy) * 1.3) ** 2 + (z - cz) ** 2;
      if (d <= r * r + 0.5) this.set(x, y, z, block);
    }
  }
  done(entrance: [number, number, number]): Storefront {
    return { format: "hikyou-storefront/0", origin: "showcase", size: [WIDTH, HEIGHT, DEPTH], front: "south", entrance, palette: this.palette, blocks: this.blocks };
  }
}

function village(): Storefront {
  const b = new Builder();
  b.fill(1, 0, 2, 14, 0, 14, "grass_block");
  b.ring(4, 1, 5, 11, 1, 11, "cobblestone");
  b.ring(4, 2, 5, 11, 4, 11, "oak_planks");
  for (const [x, z] of [[4, 5], [11, 5], [4, 11], [11, 11]]) b.fill(x, 1, z, x, 4, z, "oak_log");
  b.fill(7, 1, 11, 8, 3, 11, null);
  b.set(6, 3, 11, "glass"); b.set(9, 3, 11, "glass"); b.set(11, 3, 8, "glass");
  b.fill(3, 5, 4, 12, 5, 12, "spruce_planks");
  b.fill(4, 6, 5, 11, 6, 11, "spruce_planks");
  b.fill(5, 7, 6, 10, 7, 10, "spruce_planks");
  b.fill(6, 8, 7, 9, 8, 9, "spruce_planks");
  b.fill(9, 6, 6, 9, 9, 6, "bricks");
  b.set(10, 1, 13, "lantern");
  b.fill(2, 1, 3, 2, 3, 3, "oak_log");
  b.blob(2, 5, 3, 2, "oak_leaves");
  b.set(12, 1, 13, "poppy"); b.set(13, 1, 12, "dandelion");
  return b.done([7, 1, 11]);
}

function cherry(): Storefront {
  const b = new Builder();
  b.fill(3, 0, 3, 12, 0, 13, "grass_block");
  b.fill(4, 0, 12, 6, 0, 13, "water");
  b.fill(8, 1, 7, 8, 5, 7, "cherry_log");
  b.set(9, 5, 7, "cherry_log"); b.set(7, 5, 8, "cherry_log");
  b.blob(8, 7, 7, 3, "cherry_leaves");
  b.fill(9, 1, 11, 11, 1, 11, "cherry_stairs");
  b.set(12, 1, 12, "lantern");
  b.set(5, 1, 6, "pink_tulip"); b.set(10, 1, 5, "pink_tulip");
  return b.done([8, 1, 13]);
}

function tower(): Storefront {
  const b = new Builder();
  b.fill(3, 0, 3, 12, 0, 12, "sand");
  b.ring(6, 1, 6, 10, 11, 10, "smooth_sandstone");
  b.ring(6, 4, 6, 10, 4, 10, "orange_terracotta");
  b.ring(6, 8, 6, 10, 8, 10, "orange_terracotta");
  b.fill(8, 1, 10, 8, 2, 10, null);
  b.set(8, 6, 10, "glass"); b.set(10, 6, 8, "glass");
  b.ring(5, 12, 5, 11, 12, 11, "cut_sandstone");
  b.set(8, 13, 8, "torch");
  b.fill(4, 1, 11, 4, 3, 11, "cactus");
  return b.done([8, 1, 10]);
}

function cabin(): Storefront {
  const b = new Builder();
  b.fill(2, 0, 3, 13, 0, 14, "snow_block");
  b.ring(5, 1, 6, 10, 4, 10, "spruce_log");
  b.fill(7, 1, 10, 8, 2, 10, null);
  b.set(6, 3, 10, "glass"); b.set(9, 3, 10, "glass");
  b.fill(4, 5, 5, 11, 5, 11, "spruce_planks");
  b.fill(5, 6, 6, 10, 6, 10, "spruce_planks");
  b.fill(6, 7, 7, 9, 7, 9, "snow_block");
  b.set(8, 1, 13, "campfire");
  b.fill(12, 1, 5, 12, 2, 5, "spruce_log");
  b.blob(12, 4, 5, 1, "spruce_leaves");
  b.set(12, 6, 5, "snow_block");
  return b.done([7, 1, 10]);
}

export const GROUPS: SampleGroup[] = [
  {
    id: "village", name: "いつもの村", world: "いつもの村", version: "26.3",
    members: ["yu", "sora", "kaito", "me"], present: ["yu", "sora"], place: village(),
    sessions: [
      { when: "3日前", who: ["yu", "sora", "me"], length: "2時間" },
      { when: "先週の土曜", who: ["sora", "me"], length: "40分" },
      { when: "2週間前", who: ["yu", "kaito", "sora", "me"], length: "3時間" },
    ],
  },
  {
    id: "cherry", name: "桜の島", world: "桜の島", version: "26.3",
    members: ["mio", "me"], present: [], place: cherry(),
    sessions: [{ when: "昨日", who: ["mio", "me"], length: "1時間" }],
  },
  {
    id: "tower", name: "砂の塔", world: "砂の塔", version: "26.2",
    members: ["ren", "hina", "sora", "me"], present: ["ren"], place: tower(),
    sessions: [{ when: "今日", who: ["ren", "hina"], length: "30分" }],
  },
  {
    id: "cabin", name: "雪の小屋", world: "雪の小屋", version: "26.3",
    members: ["kaito", "me"], present: [], place: cabin(),
    sessions: [{ when: "先月", who: ["kaito", "me"], length: "5時間" }],
  },
];
