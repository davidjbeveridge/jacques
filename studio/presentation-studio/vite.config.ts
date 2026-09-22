import { defineConfig } from "vite";
import solid from "vite-plugin-solid";

export default defineConfig({
  plugins: [solid()],
  build: {
    sourcemap: false,
    cssCodeSplit: false,
    rollupOptions: {
      output: {
        entryFileNames: "assets/jacques-studio.js",
        chunkFileNames: "assets/jacques-studio.js",
        assetFileNames: (asset) => asset.name?.endsWith(".css") ? "assets/jacques-studio.css" : "assets/[name][extname]",
        inlineDynamicImports: true,
      },
    },
  },
});
