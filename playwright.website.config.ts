import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  testMatch: 'website.spec.ts',
  timeout: 30000,
  fullyParallel: true,
  use: { baseURL: 'http://127.0.0.1:4322/SysCtrl/', headless: true, screenshot: 'only-on-failure' },
  webServer: {
    command: 'npm run build:website && npm run preview --workspace website -- --port 4322',
    url: 'http://127.0.0.1:4322/SysCtrl/',
    reuseExistingServer: false,
    env: { SITE_BASE_PATH: '/SysCtrl/', SITE_URL: 'https://arjundineshmenon.github.io' },
    timeout: 120000,
  },
});
