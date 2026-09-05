import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  build: {
    sourcemap: false,
    cssCodeSplit: false,
    rollupOptions: {
      output: {
        entryFileNames: "assets/uis-studio.js",
        chunkFileNames: "assets/uis-studio.js",
        assetFileNames: (asset) => asset.name?.endsWith(".css") ? "assets/uis-studio.css" : "assets/[name][extname]",
        inlineDynamicImports: true,
      },
    },
  },
});
