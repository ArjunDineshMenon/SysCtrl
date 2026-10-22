import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  timeout: 30000,
  use: { baseURL: 'http://127.0.0.1:1421', headless: true, screenshot: 'only-on-failure' },
  webServer: {
    // Exercise the shipped bundle, with no cold development transforms inside
    // the first test and no accidental reuse of a developer's app server.
    command: 'npm run build:ui && npm exec vite preview -- --host 127.0.0.1 --port 1421 --strictPort',
    url: 'http://127.0.0.1:1421',
    reuseExistingServer: false,
    timeout: 120000,
  },
});
