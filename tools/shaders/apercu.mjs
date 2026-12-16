// Video d'apercu du theme Faisceau (version sable), rendue par la page WebGL (le meme corps que l'effet libobs) : les
// trois ecrans (environ 12 s chacun, compte a rebours simule sur l'ecran de demarrage) puis deux transitions.
//   node tools/shaders/apercu.mjs <fichier.mp4> [--captures <dossier>] [--largeur 1280]
// Prerequis : cd ui && npm ci && npx playwright install chromium ; ffmpeg dans le PATH.
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { page } from './faisceau/page.mjs';
import { entreesCompte, avancementVolet } from './faisceau/entrees.mjs';
import { lancer } from './navigateur.mjs';

const args = process.argv.slice(2);
const sortie = args[0];
if (!sortie) { console.error('Usage : node tools/shaders/apercu.mjs <fichier.mp4> [--captures <dossier>] [--largeur 1280]'); process.exit(2); }
const arg = (nom, defaut) => { const i = args.indexOf(nom); return i >= 0 ? args[i + 1] : defaut; };
const dossierCaptures = arg('--captures', null);
const L = Number(arg('--largeur', 1280)), H = Math.round(L * 9 / 16), FPS = 30;

const { navigateur, p } = await lancer(L, H);
await p.setContent(page());
if (await p.evaluate(() => window.faisceau.erreur)) throw new Error(await p.evaluate(() => window.faisceau.erreur));

const ZONES = { titre: [0.10, 0.12, 0.80, 0.16], centre: [0.30, 0.42, 0.40, 0.16], sous: [0.15, 0.64, 0.70, 0.10], pauseSous: [0.15, 0.30, 0.70, 0.08], pauseRetour: [0.35, 0.40, 0.30, 0.06], pauseCompte: [0.30, 0.47, 0.40, 0.16] };
const mmss = (s) => { const n = Math.max(0, Math.ceil(s)); return String(Math.floor(n / 60)).padStart(2, '0') + ':' + String(n % 60).padStart(2, '0'); };
const ACCENT = '#f77f00';

// Etat d'un ecran a un instant : entrees du shader et textes d'exemple.
const DUREE_COMPTE = 11; // compte a rebours simule de l'ecran de demarrage : zero a 11 s
function ecran(nom, t) {
  if (nom === 'starting') {
    const e = entreesCompte(DUREE_COMPTE, t);
    return {
      fond: { mode: 0, phase: t, tighten: e.tighten, sweep: e.sweep },
      textes: [
        { texte: 'Le direct commence bientôt', zone: ZONES.titre, poids: 700 },
        { texte: mmss(DUREE_COMPTE - t), zone: ZONES.centre, poids: 700, couleur: e.sweep >= 0 || DUREE_COMPTE - t <= 10 ? ACCENT : '#f2efe9' },
        { texte: 'Bienvenue', zone: ZONES.sous },
      ],
      legende: 'Démarrage : compte à rebours simulé de 11 s (vent et caméra qui poussent dans les 10 dernières secondes, bandes géantes au zéro)',
    };
  }
  if (nom === 'pause') {
    return { fond: { mode: 1, phase: t }, textes: [
      { texte: 'Pause', zone: ZONES.titre, poids: 700 },
      { texte: 'Je reviens dans quelques minutes', zone: ZONES.pauseSous },
      { texte: 'Retour dans', zone: ZONES.pauseRetour },
      { texte: '05:00', zone: ZONES.pauseCompte, poids: 700 },
    ], legende: 'Pause : le ruban dessine un cercle et se recoupe' };
  }
  return { fond: { mode: 2, phase: t }, textes: [
    { texte: 'Merci d\'avoir regardé', zone: ZONES.titre, poids: 700 },
    { texte: 'À bientôt pour le prochain direct', zone: ZONES.sous },
  ], legende: 'Fin : le ruban descend en escalier puis s\'efface' };
}

const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'mjpeg', '-i', '-',
  '-c:v', 'libx264', '-preset', 'medium', '-crf', '18', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', '-an', sortie], { stdio: ['pipe', 'inherit', 'inherit'] });
const fini = new Promise((ok, ko) => ff.on('close', (c) => (c === 0 ? ok() : ko(new Error('ffmpeg ' + c)))));
let images = 0;
async function image(o) {
  const b64 = await p.evaluate((o) => window.faisceau.composer(o), { ...o, largeur: L, hauteur: H, jpeg: 0.92 });
  if (!ff.stdin.write(Buffer.from(b64, 'base64'))) await new Promise((r) => ff.stdin.once('drain', r));
  images++;
}

// Trois ecrans de 12 s (le demarrage dure 13 s pour montrer le balayage et la reprise de la boucle).
for (const [nom, duree] of [['starting', 13], ['pause', 12], ['ending', 12]]) {
  for (let i = 0; i < duree * FPS; i++) await image(ecran(nom, i / FPS));
}
// Deux transitions : demarrage vers pause, pause vers fin. 0,6 s avant, 1,2 s de volet, 0,6 s apres ; la scene change a 570 ms.
for (const [de, vers, phaseDe, phaseVers] of [['starting', 'pause', 14, 3], ['pause', 'ending', 20, 4]]) {
  for (let i = -Math.round(0.6 * FPS); i < Math.round(1.8 * FPS); i++) {
    const ms = i * 1000 / FPS;
    const scene = ms < 570 ? ecran(de, phaseDe + Math.max(ms, -600) / 1000) : ecran(vers, phaseVers + (ms - 570) / 1000);
    if (de === 'starting' && ms < 570) { scene.fond = { mode: 0, phase: phaseDe + ms / 1000 }; scene.textes[1].texte = '00:00'; }
    await image({ ...scene, volet: avancementVolet(ms), legende: `Transition Faisceau : ${de === 'starting' ? 'démarrage vers pause' : 'pause vers fin'} (1200 ms, coupe à 570 ms)` });
  }
}
ff.stdin.end();
await fini;
console.log(`${images} images, ${(images / FPS).toFixed(1)} s, ${L}x${H}`);

if (dossierCaptures) {
  mkdirSync(dossierCaptures, { recursive: true });
  await p.setViewportSize({ width: 1920, height: 1080 });
  const captures = [['Faisceau demarrage', 'starting', 9], ['Faisceau pause', 'pause', 12], ['Faisceau fin', 'ending', 10]];
  for (const [nom, e, t] of captures) {
    const o = ecran(e, t);
    // Demarrage : capture hors des 10 dernieres secondes pour montrer le ruban au repos.
    const b64 = await p.evaluate((o) => window.faisceau.composer(o), { ...o, legende: undefined, largeur: 1920, hauteur: 1080, jpeg: 0.92 });
    writeFileSync(`${dossierCaptures}/${nom}.jpg`, Buffer.from(b64, 'base64'));
  }
  console.log('captures ecrites dans ' + dossierCaptures);
}
await navigateur.close();
