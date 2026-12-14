import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { fileURLToPath, URL } from 'node:url';

// Gebaut wird nach dist/; das Rust-Programm bettet den Ordner ein und liefert ihn aus.
export default defineConfig({
  base: '/',
  plugins: [svelte(), tailwindcss()],
  resolve: {
    alias: { $lib: fileURLToPath(new URL('./src/lib', import.meta.url)) },
  },
  server: {
    // Entwicklung: API und Farben kommen vom lokal laufenden Programm.
    proxy: Object.fromEntries(
      ['/api', '/thema.css', '/verwaltung/api'].map((p) => [p, { target: process.env.NEWSLETTER_DEV_BACKEND ?? 'http://127.0.0.1:8080' }]),
    ),
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // Zwei Einstiege: die Seiten für Leser (index.html) und die Verwalter-Oberfläche (verwaltung.html).
    rollupOptions: {
      input: {
        index: fileURLToPath(new URL('./index.html', import.meta.url)),
        verwaltung: fileURLToPath(new URL('./verwaltung.html', import.meta.url)),
      },
    },
  },
});
