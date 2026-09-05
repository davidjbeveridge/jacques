import { defineConfig } from 'vite';

export default defineConfig({
  build: { rollupOptions: { input: 'ssr.html' } },
});
