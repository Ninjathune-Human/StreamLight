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

function desktop() {
  const { defaultBrowserType: _ignored, ...device } = devices['Desktop Chrome'];
  return {
    ...device,
    browserName: 'chromium' as const,
    viewport: { width: 1440, height: 900 },
    colorScheme: 'light' as const,
    locale: 'fr-FR',
    launchOptions: { executablePath },
  };
}

// WebGL logiciel (SwiftShader) pour la page d'outillage du shader du thème Faisceau.
function shader() {
  const { defaultBrowserType: _ignored, ...device } = devices['Desktop Chrome'];
  return {
    ...device,
    browserName: 'chromium' as const,
    viewport: { width: 1280, height: 720 },
    launchOptions: { executablePath, args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] },
  };
}

// Fenêtre principale : construite puis servie en statique (mock de l'API, aucun Tauri).
const MAIN_PORT = 4391;

export default defineConfig({
  testDir: './tests',
  fullyParallel: true,
  forbidOnly: true,
  retries: 0,
  workers: 4,
  reporter: [['list']],
  outputDir: './test-results',
  use: { trace: 'off', baseURL: `http://127.0.0.1:${MAIN_PORT}` },
  webServer: {
    // Construction avec mock (tests), puis construction de production dans dist/release (test du refus hors fenêtre native).
    command: 'node build-main.mjs --mock && node build-main.mjs --out dist/release && node serve-main.mjs',
    url: `http://127.0.0.1:${MAIN_PORT}/`,
    // Réutilise un serveur déjà lancé : deux exécutions simultanées (ou chat.spec.ts seul) ne se heurtent pas sur le port.
    reuseExistingServer: true,
    timeout: 60_000,
    env: { MAIN_PORT: String(MAIN_PORT) },
  },
  projects: [
    // Page de tchat (tâche 11a)
    { name: 'ipad-portrait', testMatch: /chat\.spec\.ts/, use: ipad('iPad Pro 11') },
    { name: 'ipad-paysage', testMatch: /chat\.spec\.ts/, use: ipad('iPad Pro 11 landscape'), grep: /@paysage/ },
    // Fenêtre principale (tâche 11b)
    { name: 'main-desktop', testMatch: /(^|\/)(main|fondations|composants|sensation|retouches|tchat-taille|faisceau-ui|texte-style|disposition|unification|charte|sections|finitions|forme|titres|raccourcis|defilement|profils-complets|encodage|ecran)\.spec\.ts$/, use: desktop() },
    { name: 'main-ipad', testMatch: /(^|\/)(main|fondations|composants|sensation|retouches|tchat-taille|faisceau-ui|texte-style|disposition|unification|charte|sections|finitions|forme|titres|raccourcis|defilement|profils-complets|encodage|ecran)\.spec\.ts$/, use: ipad('iPad Pro 11') },
    { name: 'main-ipad-paysage', testMatch: /(^|\/)main\.spec\.ts$/, use: ipad('iPad Pro 11 landscape'), grep: /@paysage/ },
    // Shader du thème Faisceau (page WebGL d'outillage, sans serveur)
    { name: 'shader', testMatch: /shader-faisceau\.spec\.ts$/, use: shader() },
    // Logique pure
    { name: 'unit', testMatch: /(unit-main|fondations-statique|sensation-statique)\.spec\.ts/ },
  ],
});
