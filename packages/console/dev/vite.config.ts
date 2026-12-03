// The playground: `pnpm --filter @openmoat/console dev` serves dev/index.html, which runs
// ConsoleApp on createSampleData() in either mode, to compare with the design boards.
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  root: new URL('.', import.meta.url).pathname,
  plugins: [react()],
  server: { host: '127.0.0.1' },
});
