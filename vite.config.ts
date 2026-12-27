import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Pages: capture overlay (index.html), settings, recording bar, recording frame and video picker.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: "es2022",
    outDir: "dist",
    emptyOutDir: true,
    rollupOptions: {
      input: {
        overlay: fileURLToPath(new URL("./index.html", import.meta.url)),
        settings: fileURLToPath(new URL("./settings.html", import.meta.url)),
        recbar: fileURLToPath(new URL("./recbar.html", import.meta.url)),
        recframe: fileURLToPath(new URL("./recframe.html", import.meta.url)),
        picker: fileURLToPath(new URL("./picker.html", import.meta.url)),
      },
    },
  },
});
