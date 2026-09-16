import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  build: {
    sourcemap: false,
    cssCodeSplit: false,
    rollupOptions: {
      output: {
        entryFileNames: "assets/jaques-studio.js",
        chunkFileNames: "assets/jaques-studio.js",
        assetFileNames: (asset) => asset.name?.endsWith(".css") ? "assets/jaques-studio.css" : "assets/[name][extname]",
        inlineDynamicImports: true,
      },
    },
  },
});
