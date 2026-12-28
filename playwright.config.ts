import { defineConfig } from '@playwright/test'
export default defineConfig({
  testDir: './tests/e2e',
  forbidOnly: !!process.env.CI,
  workers: 1,
  timeout: process.env.CI ? 30000 : 15000,
  use: {
    locale: 'zh-CN',
    baseURL: 'http://127.0.0.1:1420',
    viewport: { width: 1280, height: 820 },
    trace: 'retain-on-failure',
    launchOptions: { executablePath: process.env.UMI_CHROMIUM },
  },
  webServer: { command: 'npm run dev', url: 'http://127.0.0.1:1420', reuseExistingServer: false },
})
