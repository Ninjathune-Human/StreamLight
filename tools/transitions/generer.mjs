// Fabrique les transitions entre scènes : une page HTML dessine chaque image sur fond transparent, Chromium la
// capture, ffmpeg l'encode en WebM VP9 avec couche alpha.
// Usage, depuis la racine du dépôt :  node tools/transitions/generer.mjs            (toutes)
//                                     node tools/transitions/generer.mjs briques    (une seule)
// Prérequis : cd ui && npm ci && npx playwright install chromium ; ffmpeg avec libvpx-vp9 dans le PATH.
import { createRequire } from 'node:module';
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const ici = dirname(fileURLToPath(import.meta.url)), racine = join(ici, '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');
const catalogue = JSON.parse(readFileSync(join(ici, 'transitions.json'), 'utf8'));
const voulues = process.argv.slice(2);

const navigateur = await chromium.launch({ executablePath: process.env.PW_CHROMIUM_PATH || undefined });
const page = await navigateur.newPage({ viewport: { width: 1920, height: 1080 } });
page.on('pageerror', (e) => { console.error(String(e)); process.exitCode = 1; });
await page.goto('file://' + join(ici, 'page.html'));
const png = async (t, nom) => Buffer.from((await page.evaluate(([a, b]) => { window.rendu(a, b); return window.image(); }, [t, nom])).split(',')[1], 'base64');

for (const tr of catalogue.filter((x) => !voulues.length || voulues.includes(x.id))) {
  const sortie = join(racine, 'transitions', tr.id), total = Math.round(tr.fps * tr.duration_ms / 1000);
  mkdirSync(sortie, { recursive: true });
  const ffmpeg = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(tr.fps), '-c:v', 'png', '-i', '-',
    '-c:v', 'libvpx-vp9', '-pix_fmt', 'yuva420p', '-b:v', '0', '-crf', String(tr.crf ?? 24), '-row-mt', '1', '-auto-alt-ref', '0', '-an',
    join(sortie, 'transition.webm')], { stdio: ['pipe', 'inherit', 'inherit'] });
  for (let f = 0; f < total; f++) if (!ffmpeg.stdin.write(await png(f / tr.fps, tr.id))) await new Promise((r) => ffmpeg.stdin.once('drain', r));
  ffmpeg.stdin.end();
  const code = await new Promise((r) => ffmpeg.on('close', r));
  if (code !== 0) { console.error(`${tr.id} : ffmpeg a échoué (${code})`); process.exit(1); }
  writeFileSync(join(sortie, 'poster.png'), await png(tr.poster_ms / 1000, tr.id));
  const { crf, poster_ms, ...manifeste } = tr;
  writeFileSync(join(sortie, 'transition.json'), JSON.stringify({ schema: 1, ...manifeste, video: 'transition.webm', poster: 'poster.png' }, null, 2) + '\n');
  console.log(`${tr.id} : ${total} images`);
}
await navigateur.close();
