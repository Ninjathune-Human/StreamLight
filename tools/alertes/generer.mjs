// Fabrique les alertes : la page HTML de référence dessine chaque image sur la grille de 240 x 135 gros pixels, sur fond
// transparent (couche vidéo seule, sans le cartouche) ; Chromium la capture, ffmpeg l'agrandit au plus proche voisin
// jusqu'à 1920 x 1080 et l'encode en WebM VP9 avec couche alpha, avec la bande son (son.py, Opus).
// Usage, depuis la racine du dépôt :  node tools/alertes/generer.mjs            (toutes)
//                                     node tools/alertes/generer.mjs sub        (une seule)
// Prérequis : cd ui && npm ci && npx playwright install chromium ; ffmpeg avec libvpx-vp9 et libopus ; python3 et numpy.
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, mkdirSync, mkdtempSync, rmSync } from 'node:fs';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { tmpdir } from 'node:os';

const ici = dirname(fileURLToPath(import.meta.url)), racine = join(ici, '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');
const catalogue = JSON.parse(readFileSync(join(ici, 'alertes.json'), 'utf8'));
const voulues = process.argv.slice(2);

const navigateur = await chromium.launch({ executablePath: process.env.PW_CHROMIUM_PATH || undefined });
const page = await navigateur.newPage({ viewport: { width: 1920, height: 1080 } });
page.on('pageerror', (e) => { console.error(String(e)); process.exitCode = 1; });
await page.goto('file://' + join(ici, 'page.html'));
// Couche vidéo seule : fond transparent, ni cartouche ni pseudo.
const png = async (t) => Buffer.from((await page.evaluate((a) => { window.rendu(a, false); return window.image(); }, t)).split(',')[1], 'base64');
// Affiche : la page entière (fond, cartouche, pseudo d'exemple) agrandie en 1920 x 1080.
const affiche = async (t) => Buffer.from((await page.evaluate((a) => {
  window.rendu(a, true);
  const grand = document.createElement('canvas'); grand.width = 1920; grand.height = 1080;
  const c = grand.getContext('2d'); c.imageSmoothingEnabled = false; c.drawImage(document.getElementById('c'), 0, 0, 1920, 1080);
  return grand.toDataURL('image/png');
}, t)).split(',')[1], 'base64');

for (const al of catalogue.filter((x) => !voulues.length || voulues.includes(x.id))) {
  const sortie = join(racine, 'alertes', al.id), total = Math.round(al.fps * al.duration_ms / 1000);
  mkdirSync(sortie, { recursive: true });
  const tmp = mkdtempSync(join(tmpdir(), 'alerte-')), wav = join(tmp, 'son.wav');
  const son = spawnSync('python3', [join(ici, 'son.py'), wav], { stdio: ['ignore', 'inherit', 'inherit'] });
  if (son.status !== 0) { console.error(`${al.id} : le son n'a pas pu être synthétisé`); process.exit(1); }
  const ffmpeg = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(al.fps), '-c:v', 'png', '-i', '-', '-i', wav,
    '-vf', `scale=${al.grid.w * 8}:${al.grid.h * 8}:flags=neighbor,format=yuva420p`,
    '-c:v', 'libvpx-vp9', '-pix_fmt', 'yuva420p', '-b:v', '0', '-crf', String(al.crf ?? 30), '-row-mt', '1', '-auto-alt-ref', '0',
    '-c:a', 'libopus', '-b:a', '96k', '-t', String(al.duration_ms / 1000), join(sortie, 'alerte.webm')], { stdio: ['pipe', 'inherit', 'inherit'] });
  for (let f = 0; f < total; f++) if (!ffmpeg.stdin.write(await png(f / al.fps))) await new Promise((r) => ffmpeg.stdin.once('drain', r));
  ffmpeg.stdin.end();
  const code = await new Promise((r) => ffmpeg.on('close', r));
  rmSync(tmp, { recursive: true, force: true });
  if (code !== 0) { console.error(`${al.id} : ffmpeg a échoué (${code})`); process.exit(1); }
  writeFileSync(join(sortie, 'poster.png'), await affiche(al.poster_ms / 1000));
  writeFileSync(join(sortie, 'alerte.json'), JSON.stringify({
    schema: 1, id: al.id, name: al.name, duration_ms: al.duration_ms, name_on_ms: al.name_on_ms, name_off_ms: al.name_off_ms,
    grid: al.grid, rect: al.rect, video: 'alerte.webm', poster: 'poster.png',
  }, null, 2) + '\n');
  console.log(`${al.id} : ${total} images`);
}
await navigateur.close();
