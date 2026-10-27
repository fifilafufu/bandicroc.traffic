/// <reference types="vitest/config" />
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import { coreBridge } from "./scripts/vite-core-bridge.ts";

// Tauri expects a fixed dev-server port and the built UI in ../dist relative to src-tauri.
export default defineConfig({
  root: "ui",
  plugins: [react(), coreBridge()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
    // The UI root is ui/, but translations and profiles live in data/ at the project root.
    fs: { allow: [fileURLToPath(new URL(".", import.meta.url))] },
  },
  build: {
    outDir: "../dist",
    emptyOutDir: true,
    target: "es2022",
    // MapLibre + deck.gl make one ~2 MB chunk; fine for a desktop app that loads it from disk.
    chunkSizeWarningLimit: 3000,
  },
  test: {
    root: ".",
    include: ["ui/**/*.test.{ts,tsx}"],
  },
});
