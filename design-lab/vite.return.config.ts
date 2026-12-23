import { fileURLToPath } from "node:url";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import { returnLab } from "./src/return/labServer.ts";

const here = fileURLToPath(new URL(".", import.meta.url));
const svelteConfig = fileURLToPath(new URL("../svelte.config.js", import.meta.url));

// Keep the two-person experiment separate from the old lab's write endpoint.
export default defineConfig({
  root: here,
  plugins: [svelte({ configFile: svelteConfig }), returnLab()],
  server: { host: "127.0.0.1", port: 1436, strictPort: true },
});
