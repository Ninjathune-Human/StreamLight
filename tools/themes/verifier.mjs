// Contrôle un dossier de thème avant livraison. Code de sortie 1 au moindre défaut.
// Usage : node tools/themes/verifier.mjs themes/nocturne
import { readFileSync, existsSync, statSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const dossier = process.argv[2];
if (!dossier) { console.error('Usage : node tools/themes/verifier.mjs <dossier du thème>'); process.exit(2); }

const MAX_FICHIER = 8 * 1024 * 1024;
const MARGE_RACCORD = 1.1;    // l'écart dernière image / première image ne doit pas dépasser de plus de 10 % le plus fort écart entre deux images voisines de la boucle
const defauts = [];
const note = (ok, msg) => { console.log(`${ok ? 'ok   ' : 'ECHEC'} ${msg}`); if (!ok) defauts.push(msg); };

let m;
try { m = JSON.parse(readFileSync(join(dossier, 'theme.json'), 'utf8')); } catch (e) { console.error('theme.json illisible :', e.message); process.exit(1); }
note(m.schema === 1, 'schema 1');
note(/^[a-z0-9-]+$/.test(m.id ?? ''), `identifiant "${m.id}"`);
if (m.render !== 'shader') note(Number.isInteger(m.fps) && m.fps > 0 && Number.isInteger(m.duration_s) && m.duration_s > 0, `fps ${m.fps}, durée ${m.duration_s} s`);
note(typeof m.name?.fr === 'string' && typeof m.name?.en === 'string', 'noms fr et en');

// Theme dessine par un shader : pas de video ; l'effet (shaders/<effet>/) et les affiches doivent exister.
if (m.render === 'shader') {
  note(/^[a-z0-9-]{1,64}$/.test(m.effect ?? ''), `effet "${m.effect}"`);
  const racineDepot = join(dossier, '..', '..');
  for (const f of ['faisceau.effect', 'corps.hlsli']) {
    note(existsSync(join(racineDepot, 'shaders', m.effect ?? '?', f)), `shaders/${m.effect}/${f} present`);
  }
  note(/^#[0-9a-fA-F]{6}$/.test(m.text_color ?? '') && /^#[0-9a-fA-F]{6}$/.test(m.accent ?? ''), 'couleur de texte et accent');
  let poids = 0;
  for (const ecran of ['starting', 'pause', 'ending']) {
    const f = m.scenes?.[ecran];
    note(f !== undefined && f.video === undefined && typeof f.poster === 'string', `${ecran} : une affiche, aucune video`);
    if (f?.poster && existsSync(join(dossier, f.poster))) {
      const t = statSync(join(dossier, f.poster)).size; poids += t;
      note(t > 0 && t <= MAX_FICHIER, `${ecran} : affiche ${(t / 1048576).toFixed(2)} Mo (max 8)`);
    } else note(false, `${ecran} : affiche absente`);
  }
  if (defauts.length) { console.error(`\n${defauts.length} defaut(s).`); process.exit(1); }
  console.log('\nTheme shader conforme.');
  process.exit(0);
}

let total = 0;
for (const [ecran, f] of Object.entries(m.scenes ?? {})) {
  const video = join(dossier, f.video), affiche = join(dossier, f.poster);
  note(existsSync(video) && existsSync(affiche), `${ecran} : fichiers présents`);
  if (!existsSync(video)) continue;
  const taille = statSync(video).size; total += taille;
  note(taille <= MAX_FICHIER, `${ecran} : ${(taille / 1048576).toFixed(2)} Mo (max 8)`);

  const sonde = JSON.parse(spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-count_frames',
    '-show_entries', 'stream=codec_name,width,height,r_frame_rate,nb_read_frames', '-of', 'json', video], { encoding: 'utf8' }).stdout).streams[0];
  const [n, d] = sonde.r_frame_rate.split('/').map(Number);
  note(sonde.codec_name === 'h264', `${ecran} : codec ${sonde.codec_name}`);
  note(sonde.width === 1920 && sonde.height === 1080, `${ecran} : ${sonde.width} x ${sonde.height}`);
  note(n / d === m.fps, `${ecran} : ${n / d} images par seconde`);
  const attendu = m.fps * (f.duration_s ?? m.duration_s);   // durée propre à l'écran si le manifeste la donne
  note(Number(sonde.nb_read_frames) === attendu, `${ecran} : ${sonde.nb_read_frames} images (attendu ${attendu})`);

  // Raccord de boucle : toutes les images en gris 480 x 270. Le codec fait varier l'écart d'une image à l'autre (images d'ancrage, images B) :
  // le raccord dernière image / première image doit rester dans l'étendue des écarts de la boucle elle-même, en moyenne et en part de pixels changés.
  const L = 480, Ha = 270, taillePlan = L * Ha;
  const brut = spawnSync('ffmpeg', ['-v', 'error', '-i', video, '-vf', `scale=${L}:${Ha},format=gray`, '-f', 'rawvideo', '-'],
    { maxBuffer: 1 << 30 }).stdout;
  const nb = Math.floor(brut.length / taillePlan);
  const ecart = (a, b) => { let s = 0, c = 0; const oa = a * taillePlan, ob = b * taillePlan;
    for (let i = 0; i < taillePlan; i++) { const d = Math.abs(brut[oa + i] - brut[ob + i]); s += d; if (d > 6) c++; }
    return { moyen: s / taillePlan, part: c / taillePlan * 100 }; };
  let maxMoyen = 0, maxPart = 0;
  for (let i = 1; i < nb; i++) { const e = ecart(i - 1, i); maxMoyen = Math.max(maxMoyen, e.moyen); maxPart = Math.max(maxPart, e.part); }
  const r = ecart(nb - 1, 0);
  note(r.moyen <= MARGE_RACCORD * maxMoyen && r.part <= MARGE_RACCORD * maxPart + 0.05,
    `${ecran} : raccord ${r.moyen.toFixed(3)} (${r.part.toFixed(2)} % de pixels changés), plus fort écart interne ${maxMoyen.toFixed(3)} (${maxPart.toFixed(2)} %)`);
}
note(total <= 45 * 1048576, `ensemble : ${(total / 1048576).toFixed(2)} Mo (max 45)`);

if (defauts.length) { console.error(`\n${defauts.length} défaut(s).`); process.exit(1); }
console.log('\nThème conforme.');
