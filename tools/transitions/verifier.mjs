// Contrôle une transition livrée : node tools/transitions/verifier.mjs transitions/<id>
// Dimensions, cadence, durée, couche alpha, première et dernière images transparentes, écran entièrement opaque
// pendant au moins 200 ms autour de l'instant de coupe, poids.
import { readFileSync, statSync, existsSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const dossier = process.argv[2];
if (!dossier) { console.error('Usage : node tools/transitions/verifier.mjs transitions/<id>'); process.exit(2); }
let echecs = 0;
const note = (ok, texte) => { console.log(`${ok ? 'ok  ' : 'ECHEC'} ${texte}`); if (!ok) echecs++; };
const m = JSON.parse(readFileSync(join(dossier, 'transition.json'), 'utf8'));
const video = m.video ? join(dossier, m.video) : '', L = 1920, H = 1080, MARGE_MS = 100, MAX = 2 * 1024 * 1024;
note(m.schema === 1 && /^[a-z0-9-]{1,64}$/.test(m.id) && dossier.replace(/\/$/, '').endsWith('/' + m.id), `manifeste : schéma 1, identifiant « ${m.id} » égal au nom du dossier`);
note(m.cut_ms > MARGE_MS && m.cut_ms < m.duration_ms - MARGE_MS, `coupe à ${m.cut_ms} ms dans une durée de ${m.duration_ms} ms`);
if (m.render === 'shader') {
  // Transition dessinee par un shader : pas de video ; l'effet et l'affiche doivent exister, les temps sont ceux des autres.
  // Volet Faisceau : 1200 ms, coupe a 570 ms. Transitions de scene (Rubans, Vent de sable, Eclat de soleil) : 1600 ms, coupe a 800 ms.
  note((m.duration_ms === 1200 && m.cut_ms === 570) || (m.duration_ms === 1600 && m.cut_ms === 800), `duree ${m.duration_ms} ms et coupe a ${m.cut_ms} ms (1200/570 ou 1600/800)`);
  note(/^[a-z0-9-]{1,64}$/.test(m.effect ?? '') && m.video === undefined, `effet "${m.effect}", aucune video`);
  const racineDepot = join(dossier, '..', '..');
  for (const f of ['faisceau.effect', 'corps.hlsli']) note(existsSync(join(racineDepot, 'shaders', m.effect ?? '?', f)), `shaders/${m.effect}/${f} present`);
  note(existsSync(join(dossier, m.poster ?? '?')) && statSync(join(dossier, m.poster)).size > 0, 'affiche presente');
  console.log(echecs ? `${echecs} controle(s) en echec` : 'transition shader conforme');
  process.exit(echecs ? 1 : 0);
}
const sonde = JSON.parse(spawnSync('ffprobe', ['-v', 'error', '-count_frames', '-select_streams', 'v:0', '-show_entries',
  'stream=codec_name,width,height,r_frame_rate,nb_read_frames:stream_tags=alpha_mode', '-of', 'json', video], { encoding: 'utf8' }).stdout).streams[0];
const attendu = Math.round(m.fps * m.duration_ms / 1000);
note(sonde.codec_name === 'vp9' && sonde.width === L && sonde.height === H, `vp9, ${sonde.width} x ${sonde.height}`);
note(sonde.r_frame_rate === `${m.fps}/1`, `${sonde.r_frame_rate} images par seconde`);
note(Number(sonde.nb_read_frames) === attendu, `${sonde.nb_read_frames} images (attendu ${attendu})`);
note(sonde.tags?.alpha_mode === '1', 'couche alpha déclarée');
// Alpha de chaque image, réduit à 96 x 54 : minimum et maximum par image (décodage par libvpx, qui lit la couche alpha).
const l = 96, h = 54, brut = spawnSync('ffmpeg', ['-v', 'error', '-c:v', 'libvpx-vp9', '-i', video, '-vf', `alphaextract,scale=${l}:${h}:flags=area`, '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], { maxBuffer: 1 << 28 }).stdout;
const n = Math.floor(brut.length / (l * h)), bornes = [];
for (let f = 0; f < n; f++) { let mn = 255, mx = 0; for (let i = f * l * h; i < (f + 1) * l * h; i++) { const v = brut[i]; if (v < mn) mn = v; if (v > mx) mx = v; } bornes.push([mn, mx]); }
note(n === attendu, `${n} images lues avec leur couche alpha`);
note(n > 0 && bornes[0][1] <= 8 && bornes[n - 1][1] <= 8, 'première et dernière images transparentes');
const iCoupe = Math.round(m.cut_ms * m.fps / 1000), marge = Math.round(MARGE_MS * m.fps / 1000);
let opaque = n > 0; for (let f = iCoupe - marge; f <= iCoupe + marge; f++) if (!bornes[f] || bornes[f][0] < 247) opaque = false;
note(opaque, `écran entièrement opaque de ${m.cut_ms - MARGE_MS} à ${m.cut_ms + MARGE_MS} ms`);
const poids = statSync(video).size;
note(poids <= MAX, `${(poids / 1048576).toFixed(2)} Mo (maximum 2 Mo)`);
note(statSync(join(dossier, m.poster)).size > 0, 'affiche présente');
console.log(echecs ? `${echecs} contrôle(s) en échec` : 'transition conforme');
process.exit(echecs ? 1 : 0);
