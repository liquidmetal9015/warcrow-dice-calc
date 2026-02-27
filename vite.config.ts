import { defineConfig } from 'vite';
import wasm from 'vite-plugin-wasm';
import topLevelAwait from 'vite-plugin-top-level-await';

export default defineConfig({
  root: '.',
  base: process.env.NODE_ENV === 'production' ? '/warcrow-dice-calc/' : '/',
  appType: 'spa',
  plugins: [
    wasm(),
    topLevelAwait()
  ],
  worker: {
    format: 'es'
  },
  server: { port: 5173 },
  build: {
    outDir: 'dist',
    sourcemap: true,
    emptyOutDir: true
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: [],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html']
    }
  }
});


