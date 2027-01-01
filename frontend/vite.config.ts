import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath, URL } from 'node:url';

// Builds into dist/; the Rust program embeds the folder and serves it.
export default defineConfig({
  base: '/',
  plugins: [svelte(), tailwindcss()],
  resolve: {
    alias: { $lib: fileURLToPath(new URL('./src/lib', import.meta.url)) },
  },
  server: {
    // Development: API and colours come from the locally running program.
    proxy: Object.fromEntries(
      ['/api', '/theme.css', '/admin/api'].map((p) => [p, { target: process.env.NEWSLETTER_DEV_BACKEND ?? 'http://127.0.0.1:8080' }]),
    ),
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // Two entry points: the pages for readers (index.html) and the administration interface (verwaltung.html).
    rollupOptions: {
      input: {
        index: fileURLToPath(new URL('./index.html', import.meta.url)),
        verwaltung: fileURLToPath(new URL('./verwaltung.html', import.meta.url)),
      },
    },
  },
});
