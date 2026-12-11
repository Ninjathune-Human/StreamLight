// Contrôle une alerte livrée, sur le fichier ENCODÉ : node tools/alertes/verifier.mjs alertes/<id>
// Manifeste, dimensions, cadence, durée, piste audio, couche alpha, alpha plein sur tout le rectangle du cartouche aux
// deux moments où StreamLight pose et retire le pseudo (le mur de 0,45 à 0,80 s, le nuage de 5,72 à 6,00 s), première
// et dernière images entièrement transparentes, poids.
import { readFileSync, statSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join } from 'node:path';

const dossier = process.argv[2];
if (!dossier) { console.error('Usage : node tools/alertes/verifier.mjs alertes/<id>'); process.exit(2); }
let echecs = 0;
const note = (ok, texte) => { console.log(`${ok ? 'ok  ' : 'ECHEC'} ${texte}`); if (!ok) echecs++; };
const m = JSON.parse(readFileSync(join(dossier, 'alerte.json'), 'utf8'));
const video = join(dossier, m.video), L = 1920, H = 1080, FPS = 60, MAX = 2 * 1024 * 1024, RETARD_S = 0.28;
const ECHELLE = L / m.grid.w;
note(m.schema === 1 && /^[a-z0-9-]{1,40}$/.test(m.id) && dossier.replace(/\/$/, '').endsWith('/' + m.id), `manifeste : schéma 1, identifiant « ${m.id} » égal au nom du dossier`);
note(ECHELLE === 8 && m.grid.h * ECHELLE === H, `grille de ${m.grid.w} x ${m.grid.h} gros pixels de ${ECHELLE} pixels`);
note(m.name_on_ms > 0 && m.name_on_ms < m.name_off_ms && m.name_off_ms < m.duration_ms, `pseudo posé à ${m.name_on_ms} ms, retiré à ${m.name_off_ms} ms, fin à ${m.duration_ms} ms`);
// Le mur couvre le cartouche de 0,40 à 0,817 s, le nuage de 5,65 à 6,05 s : la pose et le retrait tolèrent 0,28 s de retard au démarrage.
note(m.name_on_ms / 1000 - RETARD_S >= 0.40 && m.name_on_ms / 1000 <= 0.817, 'pose du pseudo cachée par le mur, même avec 0,28 s de retard');
note(m.name_off_ms / 1000 - RETARD_S >= 5.65 && m.name_off_ms / 1000 <= 6.05, 'retrait du pseudo caché par le nuage, même avec 0,28 s de retard');
const sonde = JSON.parse(spawnSync('ffprobe', ['-v', 'error', '-count_frames', '-show_entries',
  'stream=codec_type,codec_name,width,height,r_frame_rate,nb_read_frames,duration,channels,sample_rate:stream_tags=alpha_mode', '-of', 'json', video], { encoding: 'utf8' }).stdout).streams;
const v = sonde.find((s) => s.codec_type === 'video'), a = sonde.find((s) => s.codec_type === 'audio');
const attendu = Math.round(FPS * m.duration_ms / 1000);
note(v?.codec_name === 'vp9' && v.width === L && v.height === H, `vp9, ${v?.width} x ${v?.height}`);
note(v?.r_frame_rate === `${FPS}/1`, `${v?.r_frame_rate} images par seconde`);
note(Number(v?.nb_read_frames) === attendu, `${v?.nb_read_frames} images (attendu ${attendu})`);
note(v?.tags?.alpha_mode === '1', 'couche alpha déclarée');
note(a?.codec_name === 'opus' && Number(a.channels) >= 1, `piste audio ${a?.codec_name ?? 'absente'}, ${a?.channels} canaux`);
// Le conteneur WebM ne donne pas la durée de la piste : on la décode (mono, 48 kHz) et on en mesure aussi le niveau.
const pcm = spawnSync('ffmpeg', ['-v', 'error', '-i', video, '-vn', '-f', 's16le', '-ac', '1', '-ar', '48000', '-'], { maxBuffer: 1 << 28 }).stdout;
const duree = pcm.length / 2 / 48000; let crete = 0;
for (let i = 0; i + 1 < pcm.length; i += 2) crete = Math.max(crete, Math.abs(pcm.readInt16LE(i)));
note(Math.abs(duree - m.duration_ms / 1000) <= 0.1, `piste audio de ${duree.toFixed(2)} s (attendu ${(m.duration_ms / 1000).toFixed(2)} s)`);
note(crete > 3000, `piste audio audible (crête ${crete} sur 32767)`);
// Alpha (décodage par libvpx, qui lit la couche alpha) : images du rectangle du cartouche à pleine résolution.
const rx = m.rect.x * ECHELLE, ry = m.rect.y * ECHELLE, rw = m.rect.w * ECHELLE, rh = m.rect.h * ECHELLE;
const fenetres = [[Math.ceil(0.45 * FPS), Math.floor(0.80 * FPS)], [Math.ceil(5.72 * FPS), Math.floor(6.00 * FPS)]];
const filtre = fenetres.map(([x, y]) => `between(n,${x},${y})`).join('+');
const extrait = spawnSync('ffmpeg', ['-v', 'error', '-c:v', 'libvpx-vp9', '-i', video, '-vf', `select='${filtre}',alphaextract,crop=${rw}:${rh}:${rx}:${ry}`,
  '-fps_mode', 'passthrough', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], { maxBuffer: 1 << 29 }).stdout;
const taille = rw * rh, nSel = fenetres.reduce((s, [x, y]) => s + y - x + 1, 0);
note(extrait.length === nSel * taille, `${extrait.length / taille} images du rectangle lues (attendu ${nSel})`);
let min = 255; for (let i = 0; i < extrait.length; i++) if (extrait[i] < min) min = extrait[i];
note(min >= 250, `alpha plein sur tout le rectangle du cartouche (minimum ${min}, au moins 250) de 0,45 à 0,80 s et de 5,72 à 6,00 s`);
// Première et dernière images : entièrement transparentes (pleine résolution).
const bords = spawnSync('ffmpeg', ['-v', 'error', '-c:v', 'libvpx-vp9', '-i', video, '-vf', `select='eq(n,0)+eq(n,${attendu - 1})',alphaextract`,
  '-fps_mode', 'passthrough', '-f', 'rawvideo', '-pix_fmt', 'gray', '-'], { maxBuffer: 1 << 28 }).stdout;
const plein = L * H; let maxBord = 0; for (let i = 0; i < bords.length; i++) if (bords[i] > maxBord) maxBord = bords[i];
note(bords.length === 2 * plein && maxBord <= 4, `première et dernière images entièrement transparentes (maximum ${maxBord})`);
const poids = statSync(video).size;
note(poids <= MAX, `${(poids / 1048576).toFixed(2)} Mo (maximum 2 Mo)`);
note(statSync(join(dossier, m.poster)).size > 0, 'affiche présente');
console.log(echecs ? `${echecs} contrôle(s) en échec` : 'alerte conforme');
process.exit(echecs ? 1 : 0);
