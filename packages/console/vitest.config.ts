// The tests: jsdom, Testing Library, fast-check. Times are formatted in UTC so the
// expected strings hold on every machine.
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

process.env['TZ'] = 'UTC';

export default defineConfig({
  plugins: [react()],
  test: {
    environment: 'jsdom',
    include: ['test/**/*.test.{ts,tsx}'],
    setupFiles: ['test/setup.ts'],
    restoreMocks: true,
    testTimeout: 15000,
  },
});
