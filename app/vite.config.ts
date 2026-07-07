import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed dev port and no clearing of the screen so its
// own logs stay visible.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  // Tauri uses a modern WebKitGTK/WebView2 webview, so target esnext
  // everywhere. `build.target` covers production; `esbuild.target` and
  // `optimizeDeps` cover the dev server's transform + dependency
  // pre-bundle — without these, noVNC's top-level await fails in dev.
  esbuild: {
    target: "esnext",
  },
  optimizeDeps: {
    esbuildOptions: {
      target: "esnext",
    },
  },
  build: {
    target: "esnext",
    outDir: "dist",
  },
});
