import { defineConfig } from "vite";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

const host = process.env.TAURI_DEV_HOST;
const require = createRequire(import.meta.url);

// https://vite.dev/config/
export default defineConfig(async () => ({
  plugins: [svelte(), tailwindcss(), {
    name: "bundled-font-licenses",
    generateBundle() {
      for (const font of ["google-sans-flex", "google-sans-code", "noto-sans-jp"]) {
        this.emitFile({
          type: "asset",
          fileName: `licenses/${font}.txt`,
          source: readFileSync(require.resolve(`@fontsource-variable/${font}/LICENSE`)),
        });
      }
    },
  }],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // Keep cold startup independent of crawling the lazy Svelte window graph.
  // Other dependencies shipped as ESM can be served directly.
  optimizeDeps: {
    noDiscovery: true,
    include: [
      "svelte",
      "svelte/internal/client",
      "svelte/internal/disclose-version",
      "@tauri-apps/api/core",
      "@tauri-apps/api/app",
      "@tauri-apps/api/window",
      "@tauri-apps/api/event",
      "i18next",
    ],
  },
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    ws: host
      ? {
          protocol: "ws",
          host,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: true,
        manualChunks(id: string) {
          if (!id.includes("node_modules")) return undefined;
          if (id.includes("node_modules/svelte/") || id.includes("node_modules\\svelte\\")) return "svelte";
          if (id.includes("@lucide/svelte")) return "icons";
          if (id.includes("i18next")) {
            return "i18n";
          }
          return "vendor";
        },
      },
    },
  },
}));
