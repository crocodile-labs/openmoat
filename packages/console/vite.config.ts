// The library build: dist/index.js (ES module, one chunk per lazy screen) and
// dist/console.css. React, React Router and TanStack Query stay outside the bundle: the
// host app provides them (peerDependencies), so there is one copy of each on a page.
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

const external = [
  'react',
  'react-dom',
  'react/jsx-runtime',
  'react-router',
  '@tanstack/react-query',
];

export default defineConfig({
  plugins: [react()],
  build: {
    lib: {
      entry: { index: 'src/index.ts', screens: 'src/screens.ts' },
      formats: ['es'],
      cssFileName: 'console',
    },
    sourcemap: true,
    emptyOutDir: true,
    rolldownOptions: {
      external: (id) => external.some((name) => id === name || id.startsWith(`${name}/`)),
    },
  },
});
