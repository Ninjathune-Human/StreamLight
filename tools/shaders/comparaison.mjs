// Video de comparaison du theme Faisceau (version sable) : la reference (canvas 2D, a gauche) et le shader WebGL
// (a droite), 1280x720, 30 images/s : debut (20 s), transition, pause (24 s), transition, fin (16 s), transition,
// puis la transition au ralenti (x3). Les textes de la reference sont supprimes (ce sont des calques dans StreamLight).
//   node tools/shaders/comparaison.mjs <fichier.mp4> [--pas 1]     (--pas 2 : une image sur deux, pour un essai rapide)
// Prerequis : cd ui && npm ci && npx playwright install chromium ; ffmpeg dans le PATH.
import { spawnSync } from 'node:child_process';
import { mkdirSync, writeFileSync, rmSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { page } from './faisceau/page.mjs';
import { lancer } from './navigateur.mjs';

const args = process.argv.slice(2);
const sortie = args[0];
if (!sortie) { console.error('Usage : node tools/shaders/comparaison.mjs <fichier.mp4> [--pas 1]'); process.exit(2); }
const pas = Number(args.includes('--pas') ? args[args.indexOf('--pas') + 1] : 1);
const FPS = 30;

const { navigateur, p } = await lancer(1280, 720);
await p.setContent(page());
if (await p.evaluate(() => window.faisceau.erreur)) throw new Error(await p.evaluate(() => window.faisceau.erreur));
const r = await navigateur.newPage({ viewport: { width: 1280, height: 720 } });
await r.goto(new URL('./faisceau/reference/reference.html', import.meta.url).href);
await r.evaluate(() => { window.texte = () => {}; });

// Meme montage que le film de la reference (PLAN et TRANS de reference.html).
const PLAN = [['debut', 20], ['T', 1.2], ['pause', 24], ['T', 1.2], ['finA', 16], ['T', 1.2], ['ralenti', 3.6]];
const TRANS = { 1: [['debut', 20], ['pause', 0]], 3: [['pause', 24], ['finA', 0]], 5: [['finA', 16], ['debut', 0]], 6: [['debut', 12], ['pause', 0]] };
const MODE = { debut: 0, pause: 1, finA: 2 };
const duree = PLAN.reduce((s, x) => s + x[1], 0);

function etat(t) {
  let t0 = 0, i = 0;
  while (i < PLAN.length - 1 && t >= t0 + PLAN[i][1]) { t0 += PLAN[i][1]; i++; }
  const [nom] = PLAN[i], u = t - t0;
  if (nom === 'T' || nom === 'ralenti') {
    const q = Math.min(nom === 'ralenti' ? u / 3 : u, 1.2);
    const [[ea, ta], [eb, tb]] = TRANS[i];
    return q < 0.57 ? { mode: MODE[ea], phase: ta + q, volet: q / 1.2 } : { mode: MODE[eb], phase: tb + (q - 0.57), volet: q / 1.2 };
  }
  return { mode: MODE[nom], phase: u };
}

const dossier = mkdtempSync(join(tmpdir(), 'faisceau-cmp-'));
mkdirSync(join(dossier, 'a')); mkdirSync(join(dossier, 'b'));
let n = 0;
for (let i = 0; i < Math.round(duree * FPS); i += pas) {
  const t = i / FPS;
  const e = etat(t);
  const a = await r.evaluate(([t, f]) => { window.film(t, f); return document.getElementById('c').toDataURL('image/jpeg', 0.9).split(',')[1]; }, [t, i]);
  const b = await p.evaluate((o) => window.faisceau.composer({ fond: { mode: o.mode, phase: o.phase }, volet: o.volet, largeur: 1280, hauteur: 720, jpeg: 0.9 }), e);
  const k = String(n++).padStart(5, '0');
  writeFileSync(join(dossier, 'a', `${k}.jpg`), Buffer.from(a, 'base64'));
  writeFileSync(join(dossier, 'b', `${k}.jpg`), Buffer.from(b, 'base64'));
}
await navigateur.close();
const fps = FPS / pas;
const ff = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(fps), '-i', join(dossier, 'a', '%05d.jpg'), '-framerate', String(fps), '-i', join(dossier, 'b', '%05d.jpg'),
  '-filter_complex', '[0:v]scale=640:360[g];[1:v]scale=640:360[d];[g][d]hstack=inputs=2,pad=1280:720:0:180:black,fps=30,format=yuv420p[v]',
  '-map', '[v]', '-c:v', 'libx264', '-preset', 'medium', '-crf', '20', '-movflags', '+faststart', '-an', sortie], { stdio: 'inherit' });
rmSync(dossier, { recursive: true, force: true });
if (ff.status !== 0) throw new Error('ffmpeg ' + ff.status);
console.log(`${n} images par cote, ${(n / fps).toFixed(1)} s -> ${sortie}`);
