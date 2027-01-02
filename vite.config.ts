import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// Pages: capture overlay (index.html), settings, recording bar, recording frame,
// video picker, quick-access launcher and alert dialog.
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
        launcher: fileURLToPath(new URL("./launcher.html", import.meta.url)),
        alert: fileURLToPath(new URL("./alert.html", import.meta.url)),
        recgrip: fileURLToPath(new URL("./recgrip.html", import.meta.url)),
        webcam: fileURLToPath(new URL("./webcam.html", import.meta.url)),
        webcamctl: fileURLToPath(new URL("./webcamctl.html", import.meta.url)),
        recboard: fileURLToPath(new URL("./recboard.html", import.meta.url)),
        recshield: fileURLToPath(new URL("./recshield.html", import.meta.url)),
        rectools: fileURLToPath(new URL("./rectools.html", import.meta.url)),
        countdown: fileURLToPath(new URL("./countdown.html", import.meta.url)),
        picker: fileURLToPath(new URL("./picker.html", import.meta.url)),
      },
    },
  },
});
