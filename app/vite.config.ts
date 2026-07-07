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
  build: {
    // Tauri uses a modern WebKitGTK/WebView2 webview — target esnext so
    // features like top-level await (used by noVNC) pass through.
    target: "esnext",
    outDir: "dist",
  },
});
