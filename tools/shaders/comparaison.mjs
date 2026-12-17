// Video de comparaison du theme Faisceau : la reference (canvas 2D, a gauche) et le shader WebGL (a droite), 1280x720,
// 30 images/s : les trois scenes (debut, pause, fin ; un enchainement different chacune), les trois transitions de scene,
// le volet Faisceau et le balayage du zero. Les textes de la reference sont supprimes (calques dans StreamLight).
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

// Meme montage que le film de la reference (PLAN de reference.html) : les trois scenes (une par enchainement), les trois
// transitions de scene, le volet Faisceau, puis le balayage du zero. Le film du shader est reconstruit instant par instant.
const PLAN = [
  ['debut', 12, 'rubans'], ['TS', 1.6, 'rubans'], ['pause', 12, 'sable'], ['TS', 1.6, 'sable'],
  ['fin', 12, 'lumiere'], ['TS', 1.6, 'lumiere'], ['debut', 6, 'rubans'], ['T', 1.2], ['pause', 4, 'sable'], ['Z', 3, 'rubans'],
];
const MODE = { debut: 0, pause: 1, fin: 2 }, CH = { rubans: 0, sable: 1, lumiere: 2 }, MODE_TS = { rubans: 4, sable: 5, lumiere: 6 };
const duree = PLAN.reduce((s, x) => s + x[1], 0);

// Entrees du shader a l'instant t : le fond, puis le voile (transition) dessine par-dessus.
function etat(t) {
  let t0 = 0, i = 0;
  while (i < PLAN.length - 1 && t >= t0 + PLAN[i][1]) { t0 += PLAN[i][1]; i++; }
  const [nom, d, style] = PLAN[i], u = t - t0;
  if (nom === 'TS' || nom === 'T') {
    const [ea, da, sa] = PLAN[i - 1], [eb, , sb] = PLAN[i + 1];
    const q = u / d, coupe = nom === 'T' ? 0.57 / 1.2 : 0.5;
    const fond = q < coupe ? { mode: MODE[ea], phase: da + u, chain: CH[sa] } : { mode: MODE[eb], phase: (q - coupe) * d, chain: CH[sb] };
    return { fond, volet: nom === 'T' ? { mode: 3, progress: q } : { mode: MODE_TS[style], progress: q, phase: t } };
  }
  if (nom === 'Z') return { fond: { mode: 0, phase: 20 + u, chain: CH[style], sweep: (u - 1) / 1.2 } };
  return { fond: { mode: MODE[nom], phase: u, chain: CH[style] } };
}

const dossier = mkdtempSync(join(tmpdir(), 'faisceau-cmp-'));
mkdirSync(join(dossier, 'a')); mkdirSync(join(dossier, 'b'));
let n = 0;
for (let i = 0; i < Math.round(duree * FPS); i += pas) {
  const t = i / FPS;
  const e = etat(t);
  const a = await r.evaluate(([t, f]) => { window.film(t, f); return document.getElementById('c').toDataURL('image/jpeg', 0.9).split(',')[1]; }, [t, i]);
  const b = await p.evaluate((o) => window.faisceau.composer({ ...o, largeur: 1280, hauteur: 720, jpeg: 0.9 }), e);
  const k = String(n++).padStart(5, '0');
  writeFileSync(join(dossier, 'a', `${k}.jpg`), Buffer.from(a, 'base64'));
  writeFileSync(join(dossier, 'b', `${k}.jpg`), Buffer.from(b, 'base64'));
}
await navigateur.close();
const fps = FPS / pas;
const ff = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', String(fps), '-i', join(dossier, 'a', '%05d.jpg'), '-framerate', String(fps), '-i', join(dossier, 'b', '%05d.jpg'),
  '-filter_complex', '[0:v]scale=640:360[g];[1:v]scale=640:360[d];[g][d]hstack=inputs=2,pad=1280:720:0:180:black,fps=30,format=yuv420p[v]',
  '-map', '[v]', '-c:v', 'libx264', '-preset', 'veryfast', '-crf', '20', '-movflags', '+faststart', '-an', sortie], { stdio: 'inherit' });
rmSync(dossier, { recursive: true, force: true });
if (ff.status !== 0) throw new Error('ffmpeg ' + ff.status);
console.log(`${n} images par cote, ${(n / fps).toFixed(1)} s -> ${sortie}`);
