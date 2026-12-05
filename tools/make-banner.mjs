// Fabrique banner.png (1280x320) avec le Chromium de Playwright.
// Usage, depuis la racine du dépôt : node tools/make-banner.mjs
// Prérequis : cd ui && npm ci && npx playwright install chromium
// Le rendu dépend des polices installées (Georgia ou une serif de repli) : relancer sur une autre machine peut décaler légèrement les lettres.
import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');

const html = `<!doctype html><html lang="fr"><meta charset="utf-8"><style>
  html, body { margin: 0; width: 1280px; height: 320px; overflow: hidden; }
  body { background: #121211; color: #ecebe7; font-family: Georgia, "Iowan Old Style", serif; position: relative; }
  .titre { position: absolute; left: 88px; top: 92px; font-size: 96px; letter-spacing: -1px; line-height: 1; }
  .sous { position: absolute; left: 92px; top: 214px; font: 28px/1.3 system-ui, "Segoe UI", sans-serif; color: rgba(236,235,231,.72); }
  .cadre { position: absolute; border: 2px solid rgba(236,235,231,.28); border-radius: 14px; background: #1a1a19; }
  .a { left: 780px; top: 36px; width: 400px; height: 225px; }
  .b { left: 828px; top: 72px; width: 400px; height: 225px; opacity: .55; }
  .c { left: 1040px; top: 180px; width: 120px; height: 68px; background: #e4dccb; border-color: #e4dccb; }
  .point { position: absolute; left: 800px; top: 56px; width: 14px; height: 14px; border-radius: 50%; background: #e4dccb; }
</style><body>
  <div class="cadre b"></div><div class="cadre a"></div><div class="cadre c"></div><div class="point"></div>
  <div class="titre">StreamLight</div>
  <div class="sous">Un studio de diffusion Twitch, sobre et rapide.</div>
</body></html>`;

// PW_CHROMIUM_PATH indique un autre Chromium, comme dans ui/playwright.config.ts.
const fourni = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const executablePath = process.env.PW_CHROMIUM_PATH ?? (existsSync(fourni) ? fourni : undefined);
const navigateur = await chromium.launch({ executablePath });
const page = await navigateur.newPage({ viewport: { width: 1280, height: 320 } });
await page.setContent(html);
await page.screenshot({ path: join(racine, 'banner.png'), clip: { x: 0, y: 0, width: 1280, height: 320 } });
await navigateur.close();
console.log('banner.png écrit');
