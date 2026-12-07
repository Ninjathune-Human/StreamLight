// Fabrique les boucles vidéo d'un thème : une page HTML dessine chaque image, Chromium la capture, ffmpeg l'encode.
// Usage, depuis la racine du dépôt :
//   node tools/themes/generer.mjs nocturne                 écrit themes/nocturne/ (fonds, affiches, theme.json)
//   node tools/themes/generer.mjs nocturne --apercu        écrit aussi des aperçus avec textes dans /tmp/<theme>-apercu/
//   node tools/themes/generer.mjs nocturne --images 60     n'encode que 60 images par écran (essai rapide)
//   node tools/themes/generer.mjs nocturne --ecran starting  ne refait que cet écran
// Prérequis : cd ui && npm ci && npx playwright install chromium ; ffmpeg dans le PATH.
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, mkdirSync, copyFileSync, existsSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');

const args = process.argv.slice(2);
const theme = args[0];
if (!theme) { console.error('Usage : node tools/themes/generer.mjs <theme> [--apercu] [--images N]'); process.exit(2); }
const apercu = args.includes('--apercu');
const iImages = args.indexOf('--images');
const limite = iImages >= 0 ? Number(args[iImages + 1]) : null;
const iEcran = args.indexOf('--ecran');
const seul = iEcran >= 0 ? args[iEcran + 1] : null;

const source = join(racine, 'tools', 'themes', theme);
const manifeste = JSON.parse(readFileSync(join(source, 'theme.json'), 'utf8'));
const sortie = join(racine, 'themes', theme);
const sortieApercu = `/tmp/${theme}-apercu`;
mkdirSync(sortie, { recursive: true });
if (apercu) mkdirSync(sortieApercu, { recursive: true });

const police = (paquet, fichier) =>
  readFileSync(join(racine, 'ui', 'node_modules', '@fontsource', paquet, 'files', fichier)).toString('base64');
const face = (famille, poids, paquet, fichier) =>
  `@font-face { font-family: "${famille}"; font-weight: ${poids}; src: url(data:font/woff2;base64,${police(paquet, fichier)}) format("woff2"); }`;
const polices = [
  face('Fraunces', 600, 'fraunces', 'fraunces-latin-600-normal.woff2'),
  face('Inter', 400, 'inter', 'inter-latin-400-normal.woff2'),
  face('Inter', 600, 'inter', 'inter-latin-600-normal.woff2'),
].join('\n');
const html = readFileSync(join(source, 'page.html'), 'utf8').replace('/*POLICES*/', polices);

const { fps, duration_s: duree } = manifeste;
// Aplats : images intermédiaires sans perte (clé "intermediaire": "png" du manifeste), sinon JPEG.
const sansPerte = manifeste.intermediaire === 'png';

function encoder(fichier, crf) {
  const ff = spawn('ffmpeg', [
    '-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(fps), '-c:v', sansPerte ? 'png' : 'mjpeg', '-i', '-',
    '-c:v', 'libx264', '-preset', 'slow', '-crf', String(crf), '-pix_fmt', 'yuv420p', '-profile:v', 'high',
    '-g', String(fps * 2), '-bf', '2', '-movflags', '+faststart', '-an', fichier,
  ], { stdio: ['pipe', 'inherit', 'inherit'] });
  const fini = new Promise((ok, ko) => ff.on('close', (c) => (c === 0 ? ok() : ko(new Error('ffmpeg ' + c)))));
  return { ff, fini };
}

// PW_CHROMIUM_PATH indique un autre Chromium, comme dans tools/make-banner.mjs.
const fourni = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';
const executablePath = process.env.PW_CHROMIUM_PATH ?? (existsSync(fourni) ? fourni : undefined);
const nav = await chromium.launch({ executablePath });
const page = await nav.newPage({ viewport: { width: 1920, height: 1080 } });
await page.setContent(html);
await page.evaluate(() => window.pret);

// La durée d'un écran peut être fixée dans le manifeste ("duration_s" de la scène), sinon c'est celle du thème.
async function boucle(ecran, avecTextes, fichier, crf, total) {
  const { ff, fini } = encoder(fichier, crf);
  const debut = Date.now();
  for (let i = 0; i < total; i++) {
    const url = await page.evaluate(([t, e, x, f]) => { window.rendu(t, e, x); return window.image(f, 0.97); }, [i / fps, ecran, avecTextes, sansPerte ? 'image/png' : 'image/jpeg']);
    const tampon = Buffer.from(url.slice(url.indexOf(',') + 1), 'base64');
    if (!ff.stdin.write(tampon)) await new Promise((r) => ff.stdin.once('drain', r));
    if (i % 100 === 99) console.log(`${ecran}${avecTextes ? ' (aperçu)' : ''} : ${i + 1}/${total} images, ${Math.round((Date.now() - debut) / 1000)} s`);
  }
  ff.stdin.end();
  await fini;
}

for (const [ecran, f] of Object.entries(manifeste.scenes)) {
  if (seul && seul !== ecran) continue;
  const crf = f.crf ?? manifeste.crf ?? 18, total = limite ?? fps * (f.duration_s ?? duree);
  await boucle(ecran, false, join(sortie, f.video), crf, total);
  // Affiche : une image fixe de la boucle, à 3 s, réduite pour le sélecteur.
  await page.evaluate(([e]) => window.rendu(3, e, false), [ecran]);
  const jpg = Buffer.from((await page.evaluate(() => window.image('image/jpeg', 0.9))).split(',')[1], 'base64');
  const brut = join('/tmp', `${theme}-${ecran}-affiche.jpg`);
  writeFileSync(brut, jpg);
  spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', brut, '-vf', 'scale=960:540:flags=lanczos', '-q:v', '3', join(sortie, f.poster)], { stdio: 'inherit' });
  if (apercu) await boucle(ecran, true, join(sortieApercu, `apercu-${f.video}`), crf, total);
}
copyFileSync(join(source, 'theme.json'), join(sortie, 'theme.json'));
await nav.close();
console.log('terminé :', sortie);
