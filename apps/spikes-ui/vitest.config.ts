import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  resolve: {
    // As vite.config.ts: stream-charts' internals, for src/stream-charts-next/.
    alias: { "@stream-charts-internal": fileURLToPath(new URL("../../node_modules/stream-charts/dist/app/charts", import.meta.url)) },
  },
  test: { include: ["test/**/*.test.ts", "test/**/*.test.tsx"] },
});
