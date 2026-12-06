// Fabrique les icônes de raccourcis (carrés arrondis 144 x 144, PNG) et une planche de contrôle.
// Usage, depuis la racine du dépôt : node tools/themes/icones.mjs [dossier de sortie]   (défaut : themes/raccourcis)
import { createRequire } from 'node:module';
import { readFileSync, mkdirSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');
const sortie = process.argv[2] ?? join(racine, 'themes', 'raccourcis');
mkdirSync(sortie, { recursive: true });

// Pictogrammes au trait dans une grille de 48 x 48, tracés à la main (originaux).
const G = {
  demarrer: '<circle cx="24" cy="24" r="4.5" fill="currentColor" stroke="none"/><path d="M13.5 13.5a15 15 0 0 0 0 21M34.5 13.5a15 15 0 0 1 0 21M8.5 8.5a22 22 0 0 0 0 31M39.5 8.5a22 22 0 0 1 0 31"/>',
  arreter: '<rect x="14" y="14" width="20" height="20" rx="3"/>',
  'scene-demarrage': '<path d="M14 36V12l22 12z"/><path d="M9 40h30"/>',
  'scene-jeu': '<rect x="7" y="13" width="34" height="22" rx="3"/><path d="M15 24h8M19 20v8"/><circle cx="31" cy="22" r="1.4" fill="currentColor" stroke="none"/><circle cx="35" cy="26" r="1.4" fill="currentColor" stroke="none"/>',
  'scene-jeu-webcam': '<rect x="6" y="11" width="36" height="25" rx="3"/><circle cx="33" cy="29" r="6.5" fill="#15151d"/><circle cx="33" cy="29" r="2" fill="currentColor" stroke="none"/><path d="M18 42h12"/>',
  'scene-webcam': '<circle cx="24" cy="21" r="12"/><circle cx="24" cy="21" r="4.5"/><path d="M17 42h14M24 33v9"/>',
  'scene-pause': '<path d="M17 13v22M31 13v22"/>',
  'scene-fin': '<rect x="10" y="10" width="28" height="28" rx="3"/><path d="M18 24h12"/>',
  micro: '<rect x="18" y="8" width="12" height="22" rx="6"/><path d="M12 24a12 12 0 0 0 24 0M24 36v6M18 42h12"/>',
};
const LISTE = [
  ['demarrer', 'Démarrer', true], ['arreter', 'Arrêter', true],
  ['scene-demarrage', 'Démarrage'], ['scene-jeu', 'Jeu'], ['scene-jeu-webcam', 'Jeu + Webcam'], ['scene-webcam', 'Webcam'],
  ['scene-pause', 'Pause'], ['scene-fin', 'Fin'], ['micro', 'Micro'],
];

const police = (paquet, fichier) =>
  readFileSync(join(racine, 'ui', 'node_modules', '@fontsource', paquet, 'files', fichier)).toString('base64');
const css = `
@font-face { font-family: Inter; font-weight: 600; src: url(data:font/woff2;base64,${police('inter', 'inter-latin-600-normal.woff2')}) format("woff2"); }
html, body { margin: 0; background: transparent; }
.i { position: relative; width: 144px; height: 144px; border-radius: 32px; overflow: hidden; box-sizing: border-box;
  background: radial-gradient(120px 100px at 78% 18%, rgba(125,70,255,.30), transparent 70%), radial-gradient(100px 80px at 12% 100%, rgba(90,215,230,.10), transparent 70%), #101016;
  border: 1.5px solid rgba(255,255,255,.14); color: #efeee9; font-family: Inter, sans-serif; }
.i.live { color: #c9b4ff; border-color: rgba(155,107,255,.55); }
.i svg { position: absolute; left: 36px; top: 20px; width: 72px; height: 72px; fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
.i b { position: absolute; left: 0; right: 0; bottom: 14px; text-align: center; font-weight: 600; font-size: 16px; letter-spacing: .01em; color: rgba(239,238,233,.86); }
`;
const icone = ([id, nom, direct]) => `<div class="i${direct ? ' live' : ''}" id="${id}"><svg viewBox="0 0 48 48">${G[id]}</svg><b>${nom}</b></div>`;

const exe = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const nav = await chromium.launch({ executablePath: process.env.PW_CHROMIUM_PATH ?? (existsSync(exe) ? exe : undefined) });
const page = await nav.newPage({ viewport: { width: 640, height: 480 }, deviceScaleFactor: 1 });
await page.setContent(`<style>${css}</style><body style="display:flex;flex-wrap:wrap;gap:16px;width:600px;padding:20px">${LISTE.map(icone).join('')}</body>`);
await page.evaluate(() => document.fonts.ready);
for (const [id] of LISTE) await page.locator('#' + id).screenshot({ path: join(sortie, `${id}.png`), omitBackground: true });

// Planche de contrôle (non livrée dans l'installateur) : les neuf icônes sur le fond du thème, à l'échelle 2.
const p2 = await nav.newPage({ viewport: { width: 1000, height: 560 }, deviceScaleFactor: 2 });
await p2.setContent(`<style>${css} body{margin:0;background:#0d0d11;display:grid;grid-template-columns:repeat(5,144px);gap:28px;padding:48px;justify-content:center;width:1000px;box-sizing:border-box}</style><body>${LISTE.map(icone).join('')}</body>`);
await p2.evaluate(() => document.fonts.ready);
await p2.screenshot({ path: join('/tmp', 'planche-raccourcis.png') });
await nav.close();
console.log('icônes écrites dans', sortie);
