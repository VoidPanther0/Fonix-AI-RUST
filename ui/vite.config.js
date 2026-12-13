import { defineConfig } from "vite";
import { fileURLToPath } from "node:url";

// Compiled JSX imports `react/jsx-runtime`; map it to the bundle's own React runtime (single React copy,
// no `react` npm package).
const jsxShim = fileURLToPath(new URL("./src/jsx-runtime-shim.js", import.meta.url));

export default defineConfig({
  // The UI lives in `ui/`; Tauri loads the build from `../dist` relative to src-tauri.
  root: fileURLToPath(new URL(".", import.meta.url)),
  base: "./",
  server: { port: 5173, strictPort: true, open: false },
  build: {
    outDir: fileURLToPath(new URL("../dist", import.meta.url)),
    emptyOutDir: true,
    target: "esnext",
    chunkSizeWarningLimit: 6000,
  },
  worker: { format: "es" },
  esbuild: { jsx: "automatic", jsxDev: false },
  resolve: {
    alias: [{ find: /^react\/jsx(-dev)?-runtime$/, replacement: jsxShim }],
  },
});
