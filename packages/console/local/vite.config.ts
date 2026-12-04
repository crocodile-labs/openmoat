// The local console's build: local/index.html as a whole page in dist-local/, which
// `openmoat-api`'s build.rs embeds in the binary (ADR-157). Nothing is inlined as a
// `data:` address and no source map is written: the page's Content Security Policy
// loads fonts, images and scripts from its own origin only, and the binary carries
// only what the browser needs.
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const root = new URL('.', import.meta.url).pathname;

export default defineConfig({
  root,
  base: '/',
  plugins: [react()],
  build: {
    outDir: new URL('../dist-local', import.meta.url).pathname,
    emptyOutDir: true,
    sourcemap: false,
    assetsInlineLimit: 0,
    modulePreload: { polyfill: false },
  },
});
