// Fabrique les affiches du theme Faisceau et de la transition Faisceau avec la page WebGL (meme corps que l'effet libobs).
//   node tools/shaders/generer.mjs            ecrit themes/faisceau/{starting,pause,ending}.jpg et transitions/faisceau/poster.png
// Prerequis : cd ui && npm ci && npx playwright install chromium. Aucun ffmpeg necessaire.
import { createRequire } from 'node:module';
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { page } from './faisceau/page.mjs';
import { lancer } from './navigateur.mjs';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const { navigateur, p } = await lancer(1920, 1080);
await p.setContent(page());
if (await p.evaluate(() => window.faisceau.erreur)) throw new Error(await p.evaluate(() => window.faisceau.erreur));
await p.evaluate(() => { document.body.style.background = '#0d0e12'; });
const sortieTheme = join(racine, 'themes', 'faisceau'), sortieTrans = join(racine, 'transitions', 'faisceau');
mkdirSync(sortieTheme, { recursive: true });
mkdirSync(sortieTrans, { recursive: true });
// Instants choisis pour que le ruban soit bien visible sur l'affiche (debut : le cyan s'est detache, pause : le cercle,
// fin : l'escalier).
const affiches = { starting: { mode: 0, phase: 9.5 }, pause: { mode: 1, phase: 12 }, ending: { mode: 2, phase: 10 } };
for (const [nom, o] of Object.entries(affiches)) {
  await p.evaluate((o) => window.faisceau.dessiner(o), o);
  await p.locator('#c').screenshot({ path: join(sortieTheme, `${nom}.jpg`), type: 'jpeg', quality: 90 });
}
await p.evaluate(() => window.faisceau.dessiner({ mode: 3, progress: 0.4 / 1.2 }));
await p.locator('#c').screenshot({ path: join(sortieTrans, 'poster.png'), type: 'png' });
await navigateur.close();
console.log('affiches ecrites');
