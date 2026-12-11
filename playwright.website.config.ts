import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/e2e',
  testMatch: 'website.spec.ts',
  timeout: 30000,
  fullyParallel: true,
  use: { baseURL: 'http://127.0.0.1:4322/', headless: true, screenshot: 'only-on-failure' },
  webServer: {
    command: 'npm run build:website && npm run preview --workspace apps/website -- --port 4322',
    url: 'http://127.0.0.1:4322/',
    reuseExistingServer: false,
    env: { SITE_BASE_PATH: '/', SITE_URL: 'https://sysctrl.arjundineshmenon1.chatgpt.site', SITE_DOWNLOAD_ORIGIN: 'https://sysctrl.arjundineshmenon1.chatgpt.site/' },
    timeout: 120000,
  },
});
