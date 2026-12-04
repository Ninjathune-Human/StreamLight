import { existsSync } from 'node:fs';
import { defineConfig, devices } from '@playwright/test';

// WebKit n'est pas téléchargeable dans ce bac à sable : on émule l'iPad avec Chromium.
// PW_CHROMIUM_PATH permet d'indiquer un autre Chromium.
const bundled = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const executablePath =
  process.env.PW_CHROMIUM_PATH ?? (existsSync(bundled) ? bundled : undefined);

function ipad(name: 'iPad Pro 11' | 'iPad Pro 11 landscape') {
  const { defaultBrowserType: _ignored, ...device } = devices[name];
  return {
    ...device,
    browserName: 'chromium' as const,
    colorScheme: 'dark' as const,
    locale: 'fr-FR',
    launchOptions: { executablePath },
  };
}

export default defineConfig({
  testDir: './tests',
  fullyParallel: true,
  forbidOnly: true,
  retries: 0,
  workers: 4,
  reporter: [['list']],
  outputDir: './test-results',
  use: { trace: 'off' },
  projects: [
    { name: 'ipad-portrait', use: ipad('iPad Pro 11') },
    { name: 'ipad-paysage', use: ipad('iPad Pro 11 landscape'), grep: /@paysage/ },
  ],
});
