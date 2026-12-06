// Contrôle un dossier de thème avant livraison. Code de sortie 1 au moindre défaut.
// Usage : node tools/themes/verifier.mjs themes/nocturne
import { readFileSync, existsSync, statSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const dossier = process.argv[2];
if (!dossier) { console.error('Usage : node tools/themes/verifier.mjs <dossier du thème>'); process.exit(2); }

const MAX_FICHIER = 8 * 1024 * 1024;
const MAX_RACCORD = 1.5;      // l'écart dernière image / première image ne doit pas dépasser 1,5 fois l'écart moyen entre deux images voisines
const defauts = [];
const note = (ok, msg) => { console.log(`${ok ? 'ok   ' : 'ECHEC'} ${msg}`); if (!ok) defauts.push(msg); };

let m;
try { m = JSON.parse(readFileSync(join(dossier, 'theme.json'), 'utf8')); } catch (e) { console.error('theme.json illisible :', e.message); process.exit(1); }
note(m.schema === 1, 'schema 1');
note(/^[a-z0-9-]+$/.test(m.id ?? ''), `identifiant "${m.id}"`);
note(Number.isInteger(m.fps) && m.fps > 0 && Number.isInteger(m.duration_s) && m.duration_s > 0, `fps ${m.fps}, durée ${m.duration_s} s`);
note(typeof m.name?.fr === 'string' && typeof m.name?.en === 'string', 'noms fr et en');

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
  note(Number(sonde.nb_read_frames) === m.fps * m.duration_s, `${ecran} : ${sonde.nb_read_frames} images (attendu ${m.fps * m.duration_s})`);

  // Raccord de boucle : toutes les images en gris 480 x 270, écart moyen absolu entre images voisines et entre la dernière et la première.
  const L = 480, Ha = 270, taillePlan = L * Ha;
  const brut = spawnSync('ffmpeg', ['-v', 'error', '-i', video, '-vf', `scale=${L}:${Ha},format=gray`, '-f', 'rawvideo', '-'],
    { maxBuffer: 1 << 30 }).stdout;
  const nb = Math.floor(brut.length / taillePlan);
  const ecart = (a, b) => { let s = 0; const oa = a * taillePlan, ob = b * taillePlan; for (let i = 0; i < taillePlan; i++) s += Math.abs(brut[oa + i] - brut[ob + i]); return s / taillePlan; };
  let somme = 0; for (let i = 1; i < nb; i++) somme += ecart(i - 1, i);
  const moyen = somme / (nb - 1), raccord = ecart(nb - 1, 0);
  note(raccord <= MAX_RACCORD * moyen, `${ecran} : raccord ${raccord.toFixed(3)} pour un écart moyen de ${moyen.toFixed(3)}`);
}
note(total <= 45 * 1048576, `ensemble : ${(total / 1048576).toFixed(2)} Mo (max 45)`);

if (defauts.length) { console.error(`\n${defauts.length} défaut(s).`); process.exit(1); }
console.log('\nThème conforme.');
