// Tables de geometrie des sept compositions du theme Faisceau, produites a partir de la reference
// (tools/shaders/faisceau/reference/reference.html) : chaque bande est ajustee en une droite, un arc de cercle
// puis une droite (l'un ou l'autre pouvant etre absent), ce qui permet au shader de calculer la distance en forme
// fermee, sans echantillons. Les bandes sont rangees par couleur (0 cyan, 1 vert, 2 jaune, 3 rouge).
//   node tools/shaders/faisceau/geometrie.mjs              affiche le texte HLSL des tables
//   node tools/shaders/faisceau/geometrie.mjs --ecrire     le remplace dans shaders/faisceau/corps.hlsli
//   node tools/shaders/faisceau/geometrie.mjs --verifier   echoue si corps.hlsli ne contient pas ces tables
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { lancer } from '../navigateur.mjs';

const ici = dirname(fileURLToPath(import.meta.url));
const racine = join(ici, '..', '..', '..');
export const ORDRE = ['logo', 'ouverture', 'confluence', 'epingle', 'eventail', 'partage', 'perspective'];
const DEBUT = '// DEBUT TABLES (genere par tools/shaders/faisceau/geometrie.mjs, ne pas modifier a la main)';
const FIN = '// FIN TABLES';

const norm = (a) => { while (a > Math.PI) a -= 2 * Math.PI; while (a < -Math.PI) a += 2 * Math.PI; return a; };

// Ajuste une polyligne en droite + arc + droite. Retourne { x0, y0, th0, L1, phi, r, L2, erreur }.
export function ajuster(pts, seuil = 1e-4) {
  const n = pts.length;
  const cap = []; for (let i = 0; i < n - 1; i++) cap.push(Math.atan2(pts[i + 1][1] - pts[i][1], pts[i + 1][0] - pts[i][0]));
  const vir = (i) => (i >= 1 && i <= n - 2 ? norm(cap[i] - cap[i - 1]) : 0);
  let a = -1, b = -1;
  for (let i = 1; i <= n - 2; i++) if (Math.abs(vir(i)) > seuil) { if (a < 0) a = i; b = i; }
  const dist = (p, q) => Math.hypot(q[0] - p[0], q[1] - p[1]);
  let res;
  if (a < 0) {
    res = { x0: pts[0][0], y0: pts[0][1], th0: cap[0], L1: dist(pts[0], pts[n - 1]), phi: 0, r: 1, L2: 0 };
  } else {
    // arc : points a..b ; le tour d'arc est la somme des virages, rayon par le cercle des trois points
    let phi = 0; for (let i = a; i <= b; i++) phi += vir(i);
    const A = pts[a], B = pts[b], M = pts[Math.round((a + b) / 2)];
    const d = 2 * (A[0] * (M[1] - B[1]) + M[0] * (B[1] - A[1]) + B[0] * (A[1] - M[1]));
    const ux = ((A[0] ** 2 + A[1] ** 2) * (M[1] - B[1]) + (M[0] ** 2 + M[1] ** 2) * (B[1] - A[1]) + (B[0] ** 2 + B[1] ** 2) * (A[1] - M[1])) / d;
    const uy = ((A[0] ** 2 + A[1] ** 2) * (B[0] - M[0]) + (M[0] ** 2 + M[1] ** 2) * (A[0] - B[0]) + (B[0] ** 2 + B[1] ** 2) * (M[0] - A[0])) / d;
    const r = Math.hypot(A[0] - ux, A[1] - uy);
    const th0 = a >= 1 ? cap[a - 1] : cap[0];
    res = { x0: pts[0][0], y0: pts[0][1], th0, L1: dist(pts[0], A), phi, r, L2: dist(B, pts[n - 1]) };
  }
  res.erreur = erreurAjustement(pts, res);
  return res;
}

// Point de la bande ajustee a l'abscisse curviligne s.
export function pointDe(l, s) {
  let { x0, y0, th0 } = l;
  if (s <= l.L1) return [x0 + Math.cos(th0) * s, y0 + Math.sin(th0) * s];
  x0 += Math.cos(th0) * l.L1; y0 += Math.sin(th0) * l.L1;
  const sg = Math.sign(l.phi), arc = Math.abs(l.phi) * l.r;
  const t = Math.min(s - l.L1, arc), cx = x0 + l.r * Math.cos(th0 + sg * Math.PI / 2), cy = y0 + l.r * Math.sin(th0 + sg * Math.PI / 2);
  const ang = th0 - sg * Math.PI / 2 + sg * t / l.r;
  const px = cx + l.r * Math.cos(ang), py = cy + l.r * Math.sin(ang);
  if (s <= l.L1 + arc) return [px, py];
  const th1 = th0 + l.phi, u = s - l.L1 - arc;
  return [px + Math.cos(th1) * u, py + Math.sin(th1) * u];
}

function erreurAjustement(pts, l) {
  const total = l.L1 + Math.abs(l.phi) * l.r + l.L2;
  const ech = []; for (let s = 0; s <= total; s += total / 40000) ech.push(pointDe(l, s));
  let pire = 0;
  for (const p of pts) { let m = 1e18; for (const q of ech) m = Math.min(m, Math.hypot(p[0] - q[0], p[1] - q[1])); pire = Math.max(pire, m); }
  return pire;
}

// Lit les bandes de la reference : { nom: { foyer, lanes: [lane par couleur], demi } }.
export async function lireReference() {
  const { navigateur, p } = await lancer(1280, 720);
  await p.goto(pathToFileURL(join(ici, 'reference', 'reference.html')).href);
  const brut = await p.evaluate(() => {
    const out = {};
    for (const [nom, c] of Object.entries(COMPOS)) {
      if (c.sol) continue;
      out[nom] = { foyer: c.foyer, lanes: c.lanes.map((l) => l.c) };
    }
    // Perspective : bandes au sol avant le reechantillonnage en profondeur (memes constantes que SOL dans la reference).
    const bg = 0.19, eg = bg / 0.744, X0 = 0.25, Z0 = 0.5, pas = 0.01;
    const bandes = [0, 1, 2, 3].map((k) => k === 3
      ? voie(X0, Z0, 90, off(k, eg), [[80, 0]], 0, pas)
      : voie(X0, Z0, 90, off(k, eg), [[1.6, -INCL], [80, 0]], 2.5, pas));
    const lanes = []; bandes.forEach((b, k) => { lanes[SOL.couleurs[k]] = b; });
    out.perspective = { foyer: [ROUTE.VX, ROUTE.VY], lanes, demi: bg / 2, Zs: 0.75, Zf: 60 };
    return out;
  });
  await navigateur.close();
  const res = {};
  for (const nom of ORDRE) {
    const c = brut[nom];
    res[nom] = { foyer: c.foyer, demi: c.demi ?? 29, lanes: c.lanes.map((pts) => ajuster(pts, nom === 'perspective' ? 1e-4 : 1e-4)) };
  }
  return res;
}

const f = (v, d = 4) => { const s = v.toFixed(d); return s === '-0.' + '0'.repeat(d) ? '0.' + '0'.repeat(d) : s; };

// Texte HLSL des tables : fz_laneA / fz_laneB (une bande par entree, cle = 4 * composition + couleur) et fz_foyer.
export function texteTables(ref) {
  const entrees = (nom) => ref[nom].lanes.map((l, k) => ({ cle: ORDRE.indexOf(nom) * 4 + k, nom, k, l }));
  const toutes = ORDRE.flatMap(entrees);
  const fonction = (nomFn, type, corps, repli) => {
    const l = [`${type} ${nomFn}(float key)`, '{'];
    toutes.forEach((e, i) => l.push(`    ${i ? 'else ' : ''}if (key < ${e.cle}.5) { return ${corps(e.l)}; } // ${e.nom} ${e.k}`));
    l.push(`    return ${repli};`, '}');
    return l.join('\n');
  };
  // Les bandes de la perspective sont en unites de sol (de l'ordre de l'unite) : plus de decimales.
  const dec = (l) => (l.L1 + l.L2 < 200 ? 6 : 3);
  const A = fonction('fz_laneA', 'float4', (l) => `float4(${f(l.x0, dec(l))}, ${f(l.y0, dec(l))}, ${f(l.th0, 6)}, ${f(l.L1, dec(l))})`, 'float4(0.0, 0.0, 0.0, 0.0)');
  const B = fonction('fz_laneB', 'float4', (l) => `float4(${f(l.phi, 6)}, ${f(l.r, dec(l))}, ${f(l.L2, dec(l))}, 0.0)`, 'float4(0.0, 1.0, 0.0, 0.0)');
  const foyers = ['float2 fz_foyer(float c)', '{'];
  ORDRE.forEach((nom, i) => foyers.push(`    ${i ? 'else ' : ''}if (c < ${i}.5) { return float2(${f(ref[nom].foyer[0], 2)}, ${f(ref[nom].foyer[1], 2)}); } // ${nom}`));
  foyers.push('    return float2(960.0, 540.0);', '}');
  return [DEBUT, A, '', B, '', foyers.join('\n'), FIN].join('\n');
}

export function remplacerDansCorps(corps, tables) {
  const i = corps.indexOf(DEBUT), j = corps.indexOf(FIN);
  if (i < 0 || j < 0) throw new Error('marqueurs des tables absents de corps.hlsli');
  return corps.slice(0, i) + tables + corps.slice(j + FIN.length);
}

if (process.argv[1] && process.argv[1].endsWith('geometrie.mjs')) {
  const ref = await lireReference();
  for (const nom of ORDRE) for (const [k, l] of ref[nom].lanes.entries()) {
    const ok = l.erreur < (nom === 'perspective' ? 0.005 : 0.5);
    console.error(`${nom} ${k} : ${f(l.L1, 1)} + arc ${f(l.phi * 180 / Math.PI, 2)} deg r ${f(l.r, 2)} + ${f(l.L2, 1)}  (ecart max ${f(l.erreur, 4)})${ok ? '' : '  <-- TROP GRAND'}`);
  }
  const tables = texteTables(ref);
  const chemin = join(racine, 'shaders', 'faisceau', 'corps.hlsli');
  if (process.argv.includes('--ecrire')) writeFileSync(chemin, remplacerDansCorps(readFileSync(chemin, 'ascii'), tables), 'ascii');
  else if (process.argv.includes('--verifier')) {
    if (remplacerDansCorps(readFileSync(chemin, 'ascii'), tables) !== readFileSync(chemin, 'ascii')) { console.error('corps.hlsli ne contient pas les tables de la reference'); process.exit(1); }
  } else console.log(tables);
}
