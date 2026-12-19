import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const root = fileURLToPath(new URL("../..", import.meta.url));

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    // monaco-editor's package exports don't expose its CSS; the slim entry (src/monacoSlim.ts) imports its sources.
    alias: {
      "monaco-vs": fileURLToPath(new URL("../../node_modules/monaco-editor/esm/vs", import.meta.url)),
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      // stream-charts' internals (its plots' hooks and helpers), for the plots in src/stream-charts-next/, written
      // as plots of the library so they can move into it. The compiled files, so there's one copy of each module
      // (and of its React contexts) with the library's public entry.
      "@stream-charts-internal": fileURLToPath(new URL("../../node_modules/stream-charts/dist/app/charts", import.meta.url)),
    },
  },
  // Tauri serves the built files from disk; relative paths work there and under spikes-server alike.
  base: "./",
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // Example networks are bundled from test-data/ at the repository root.
    fs: { allow: [root] },
  },
  build: { outDir: "dist", chunkSizeWarningLimit: 6000 },
});
