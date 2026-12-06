// Fabrique banner.png (1280x320) avec le Chromium de Playwright.
// Usage, depuis la racine du dépôt : node tools/make-banner.mjs
// Prérequis : cd ui && npm ci && npx playwright install chromium
// Les polices Fraunces et Inter (SIL OFL 1.1) sont lues dans ui/node_modules/@fontsource et incorporées : le rendu ne dépend plus des polices du système.
import { createRequire } from 'node:module';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');

const police = (paquet, fichier) =>
  readFileSync(join(racine, 'ui', 'node_modules', '@fontsource', paquet, 'files', fichier)).toString('base64');
const face = (famille, poids, style, paquet, fichier) =>
  `@font-face { font-family: "${famille}"; font-weight: ${poids}; font-style: ${style}; src: url(data:font/woff2;base64,${police(paquet, fichier)}) format("woff2"); }`;

// Dix-huit barres de mixeur, de gauche à droite : hauteur en pourcentage, allumées jusqu'à la barre 13.
const hauteurs = [30, 46, 62, 54, 72, 86, 64, 78, 92, 70, 58, 74, 52, 40, 34, 28, 22, 18];
const barres = hauteurs.map((h, i) => `<i class="${i < 13 ? 'on' : ''}" style="height:${h}%"></i>`).join('');

const html = `<!doctype html><html lang="fr"><meta charset="utf-8"><style>
  ${face('Fraunces', 600, 'normal', 'fraunces', 'fraunces-latin-600-normal.woff2')}
  ${face('Fraunces', 600, 'italic', 'fraunces', 'fraunces-latin-600-italic.woff2')}
  ${face('Inter', 400, 'normal', 'inter', 'inter-latin-400-normal.woff2')}
  ${face('Inter', 600, 'normal', 'inter', 'inter-latin-600-normal.woff2')}
  :root { --violet: #9b6bff; --cyan: #5ad7e6; --texte: #efeee9; --sourd: rgba(239,238,233,.66); }
  html, body { margin: 0; width: 1280px; height: 320px; overflow: hidden; }
  body { position: relative; background: #0d0d11; color: var(--texte); font-family: Inter, sans-serif; }
  /* Lueur violette derrière la scène, filet cyan très discret en bas à gauche */
  .lueur { position: absolute; inset: 0; background:
    radial-gradient(520px 300px at 985px 150px, rgba(125, 70, 255, .34), transparent 70%),
    radial-gradient(420px 220px at 90px 330px, rgba(90, 215, 230, .10), transparent 70%); }
  /* Quadrillage fin, estompé vers les bords */
  .grille { position: absolute; inset: 0;
    background-image: linear-gradient(rgba(255,255,255,.035) 1px, transparent 1px), linear-gradient(90deg, rgba(255,255,255,.035) 1px, transparent 1px);
    background-size: 32px 32px;
    -webkit-mask-image: radial-gradient(ellipse 760px 260px at 940px 160px, #000 20%, transparent 100%); }
  .marque { position: absolute; left: 88px; top: 62px; display: flex; align-items: center; gap: 12px;
    font-weight: 600; font-size: 14px; letter-spacing: .3em; color: var(--violet); }
  .marque::before { content: ""; width: 28px; height: 2px; background: var(--violet); border-radius: 2px; }
  .titre { position: absolute; left: 84px; top: 92px; font: 600 104px/1 Fraunces, serif; letter-spacing: -2px; }
  .titre em { font-style: italic; background: linear-gradient(100deg, #b79bff 0%, var(--cyan) 100%);
    -webkit-background-clip: text; background-clip: text; color: transparent; padding-right: 6px; }
  .sous { position: absolute; left: 90px; top: 218px; font-size: 25px; line-height: 1.3; color: var(--sourd); }
  .sous2 { position: absolute; left: 90px; top: 256px; font-size: 17px; letter-spacing: .02em; color: rgba(239,238,233,.4); }

  .cadre { position: absolute; border-radius: 16px; box-sizing: border-box; }
  .fond { left: 846px; top: 76px; width: 380px; height: 214px; border: 1.5px solid rgba(255,255,255,.10); background: rgba(255,255,255,.025); }
  .scene { left: 790px; top: 38px; width: 400px; height: 225px; border: 1.5px solid rgba(255,255,255,.22);
    background: linear-gradient(160deg, #1b1b24 0%, #121217 100%);
    box-shadow: 0 0 0 1px rgba(155,107,255,.18), 0 18px 60px rgba(125,70,255,.30); overflow: hidden; }
  /* Coins de viseur */
  .coin { position: absolute; width: 20px; height: 20px; border: 2px solid var(--cyan); opacity: .85; }
  .coin.hg { left: 14px; top: 14px; border-right: 0; border-bottom: 0; border-top-left-radius: 6px; }
  .coin.hd { right: 14px; top: 14px; border-left: 0; border-bottom: 0; border-top-right-radius: 6px; }
  .coin.bg { left: 14px; bottom: 14px; border-right: 0; border-top: 0; border-bottom-left-radius: 6px; }
  .coin.bd { right: 14px; bottom: 14px; border-left: 0; border-top: 0; border-bottom-right-radius: 6px; }
  .live { position: absolute; left: 44px; top: 28px; display: flex; align-items: center; gap: 8px; padding: 5px 12px 5px 10px;
    border-radius: 999px; background: rgba(0,0,0,.45); border: 1px solid rgba(255,255,255,.16);
    font-weight: 600; font-size: 12px; letter-spacing: .16em; }
  .live::before { content: ""; width: 8px; height: 8px; border-radius: 50%; background: #ff4d5e; box-shadow: 0 0 10px #ff4d5e; }
  /* Silhouette de jeu : deux plans en diagonale */
  .relief { position: absolute; left: 0; right: 0; bottom: 0; height: 96px;
    background: linear-gradient(180deg, transparent, rgba(155,107,255,.10)); }
  .relief::before { content: ""; position: absolute; left: 0; right: 0; bottom: 0; height: 100%;
    background: linear-gradient(172deg, transparent 52%, rgba(155,107,255,.20) 53%, rgba(155,107,255,.06) 100%); }
  .cam { position: absolute; right: 30px; bottom: 30px; width: 112px; height: 64px; border-radius: 12px;
    background: linear-gradient(135deg, #e9e2d3, #cfc6b4); box-shadow: 0 8px 24px rgba(0,0,0,.45); }
  .cam::after { content: ""; position: absolute; left: 50%; top: 50%; width: 22px; height: 22px; margin: -11px 0 0 -11px;
    border-radius: 50%; border: 2px solid rgba(13,13,17,.55); }
  .mixeur { position: absolute; left: 44px; bottom: 30px; width: 150px; height: 44px; display: flex; align-items: flex-end; gap: 4px; }
  .mixeur i { flex: 1; border-radius: 2px; background: rgba(255,255,255,.14); }
  .mixeur i.on { background: linear-gradient(180deg, var(--cyan), var(--violet)); }
</style><body>
  <div class="lueur"></div><div class="grille"></div>
  <div class="marque">STUDIO TWITCH</div>
  <div class="titre">Stream<em>Light</em></div>
  <div class="sous">Un studio de diffusion, sobre et rapide.</div>
  <div class="sous2">A lightweight Twitch studio for Windows</div>
  <div class="cadre fond"></div>
  <div class="cadre scene">
    <div class="relief"></div>
    <div class="coin hg"></div><div class="coin hd"></div><div class="coin bg"></div><div class="coin bd"></div>
    <div class="live">LIVE</div>
    <div class="mixeur">${barres}</div>
    <div class="cam"></div>
  </div>
</body></html>`;

// PW_CHROMIUM_PATH indique un autre Chromium, comme dans ui/playwright.config.ts.
const fourni = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const executablePath = process.env.PW_CHROMIUM_PATH ?? (existsSync(fourni) ? fourni : undefined);
const navigateur = await chromium.launch({ executablePath });
const page = await navigateur.newPage({ viewport: { width: 1280, height: 320 } });
await page.setContent(html);
await page.evaluate(() => document.fonts.ready);
await page.screenshot({ path: join(racine, 'banner.png'), clip: { x: 0, y: 0, width: 1280, height: 320 } });
await navigateur.close();
console.log('banner.png écrit');
