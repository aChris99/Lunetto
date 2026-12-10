import { defineConfig } from 'vite';
import { fileURLToPath } from 'node:url';

// One HTML entry per native window. They share code under ui/src/shared.
const page = (name: string) => fileURLToPath(new URL(`./ui/${name}.html`, import.meta.url));

export default defineConfig({
  root: 'ui',
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    // Lowest-common-denominator targets for WebView2 (Windows) and WebKitGTK (Linux).
    target: process.env.TAURI_ENV_PLATFORM === 'windows' ? 'chrome105' : 'safari13',
    minify: process.env.TAURI_ENV_DEBUG ? false : 'esbuild',
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
    rollupOptions: {
      input: {
        player: page('player'),
        equalizer: page('equalizer'),
        playlist: page('playlist'),
      },
    },
  },
});
