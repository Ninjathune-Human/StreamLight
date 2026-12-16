// Outil de generation : approche les chemins de Bezier du dessin de reference par des suites de droites et d'arcs
// de cercle (x0, y0, cap, longueur, courbure), ecrites ensuite en dur dans shaders/faisceau/corps.hlsli.
//   node tools/shaders/faisceau/ajuster.mjs
// Les distances au chemin sont ainsi analytiques dans le shader (aucune boucle sur des echantillons).
const lerp = (a, b, t) => a + (b - a) * t;
const clamp = (v, a, b) => Math.max(a, Math.min(b, v));
const smooth = (t) => t * t * (3 - 2 * t);

function bez(p0, p1, p2, p3, N = 400) {
  const out = [];
  for (let i = 0; i <= N; i++) {
    const u = i / N, v = 1 - u;
    out.push([0, 1].map((k) => v * v * v * p0[k] + 3 * v * v * u * p1[k] + 3 * v * u * u * p2[k] + u * u * u * p3[k]));
  }
  return out;
}
function reechantillonner(pts, pas) {
  const cum = [0];
  for (let i = 1; i < pts.length; i++) cum.push(cum[i - 1] + Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]));
  const L = cum[cum.length - 1], out = []; let j = 0;
  for (let d = 0; d <= L; d += pas) {
    while (cum[j + 1] < d) j++;
    const f = (d - cum[j]) / ((cum[j + 1] - cum[j]) || 1);
    out.push([lerp(pts[j][0], pts[j + 1][0], f), lerp(pts[j][1], pts[j + 1][1], f)]);
  }
  return out;
}
const debut = [bez([-320, 1240], [380, 1060], [760, 930], [1120, 760]), bez([1120, 760], [1480, 590], [1580, 330], [2260, -260])];
const centre = reechantillonner([...debut[0], ...debut[1].slice(1)], 6);
const n = centre.length - 1;

function normales(c) {
  return c.map((p, i) => { const a = c[Math.max(0, i - 1)], b = c[Math.min(c.length - 1, i + 1)]; const tx = b[0] - a[0], ty = b[1] - a[1], l = Math.hypot(tx, ty) || 1; return [-ty / l, tx / l]; });
}
// Bande bleue (voie 0) du debut : suit la voie jusqu'a 40 %, puis tourne de -0,75 rad entre 40 et 62 %.
function bleu() {
  const nr = normales(centre).map((q, i) => {
    const a = centre[Math.max(0, i - 2)], b = centre[Math.min(n, i + 2)];
    const nx = -(b[1] - a[1]), ny = b[0] - a[0], l = Math.hypot(nx, ny) || 1; return [nx / l, ny / l];
  });
  const lane = centre.map((p, i) => [p[0] + nr[i][0] * -102, p[1] + nr[i][1] * -102]);
  const i0 = Math.round(0.4 * n), i1 = Math.round(0.62 * n);
  const c = lane.slice(0, i0 + 1); let p = lane[i0].slice();
  for (let i = i0 + 1; i <= n; i++) {
    const a = lane[i - 1], b = lane[i];
    const th = Math.atan2(b[1] - a[1], b[0] - a[0]) + -0.75 * smooth(clamp((i - i0) / (i1 - i0), 0, 1));
    const st = Math.hypot(b[0] - a[0], b[1] - a[1]);
    p = [p[0] + Math.cos(th) * st, p[1] + Math.sin(th) * st]; c.push(p);
  }
  return c;
}

// Ajustement d'un morceau de points par une droite ou un arc.
function ajuster(pts, tol) {
  const m = pts.length, p0 = pts[0], pe = pts[m - 1];
  // droite
  const dx = pe[0] - p0[0], dy = pe[1] - p0[1], L = Math.hypot(dx, dy);
  let dmax = 0; for (const p of pts) dmax = Math.max(dmax, Math.abs((p[0] - p0[0]) * dy - (p[1] - p0[1]) * dx) / L);
  if (dmax < tol) return { x: p0[0], y: p0[1], th: Math.atan2(dy, dx), len: L, k: 0, err: dmax };
  // cercle (Kasa)
  let sx = 0, sy = 0; for (const p of pts) { sx += p[0]; sy += p[1]; } sx /= m; sy /= m;
  let suu = 0, suv = 0, svv = 0, suuu = 0, svvv = 0, suvv = 0, svuu = 0;
  for (const p of pts) { const u = p[0] - sx, v = p[1] - sy; suu += u * u; suv += u * v; svv += v * v; suuu += u * u * u; svvv += v * v * v; suvv += u * v * v; svuu += v * u * u; }
  const det = suu * svv - suv * suv;
  const uc = (0.5 * (suuu + suvv) * svv - 0.5 * (svvv + svuu) * suv) / det;
  const vc = (0.5 * (svvv + svuu) * suu - 0.5 * (suuu + suvv) * suv) / det;
  const cx = sx + uc, cy = sy + vc;
  let r = 0; for (const p of pts) r += Math.hypot(p[0] - cx, p[1] - cy); r /= m;
  let emax = 0; for (const p of pts) emax = Math.max(emax, Math.abs(Math.hypot(p[0] - cx, p[1] - cy) - r));
  const mid = pts[m >> 1];
  const cross = (mid[0] - p0[0]) * (pe[1] - mid[1]) - (mid[1] - p0[1]) * (pe[0] - mid[0]);
  const sg = cross > 0 ? 1 : -1, rs = sg * r;
  const a0 = Math.atan2(p0[1] - cy, p0[0] - cx), a1 = Math.atan2(pe[1] - cy, pe[0] - cx);
  let da = ((a1 - a0) * sg) % (2 * Math.PI); if (da < 0) da += 2 * Math.PI;
  const x0 = cx + r * Math.cos(a0), y0 = cy + r * Math.sin(a0);
  const nx = (cx - x0) / rs, ny = (cy - y0) / rs;
  return { x: x0, y: y0, th: Math.atan2(-nx, ny), len: da * r, k: 1 / rs, err: emax };
}
function decouper(pts, tol) {
  const segs = []; let i = 0;
  while (i < pts.length - 1) {
    let j = Math.min(pts.length - 1, i + 3), best = ajuster(pts.slice(i, j + 1), tol);
    while (j < pts.length - 1) {
      const t = ajuster(pts.slice(i, j + 2), tol);
      if (t.err >= tol) break; best = t; j++;
    }
    segs.push(best); i = j;
  }
  return segs;
}
// Position et cap au bout de la suite (marche).
function marche(segs) {
  let cum = 0; const out = [];
  for (const s of segs) { out.push({ ...s, s0: cum }); cum += s.len; }
  return { segs: out, total: cum };
}
function pointA(ch, d) {
  const s = ch.segs.find((q) => d <= q.s0 + q.len) || ch.segs[ch.segs.length - 1];
  const u = clamp(d - s.s0, 0, s.len);
  if (Math.abs(s.k) < 1e-9) return [s.x + Math.cos(s.th) * u, s.y + Math.sin(s.th) * u];
  const r = 1 / s.k, nx = -Math.sin(s.th), ny = Math.cos(s.th), cx = s.x + nx * r, cy = s.y + ny * r;
  const th = s.th + s.k * u; return [cx + r * Math.sin(th), cy - r * Math.cos(th)];
}
function evaluer(nom, pts, tol) {
  const segs = decouper(pts, tol), ch = marche(segs);
  let Lref = 0; for (let i = 1; i < pts.length; i++) Lref += Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]);
  // erreur de position a fraction egale (indice / n contre longueur cumulee / total)
  let emax = 0, emoy = 0;
  pts.forEach((p, i) => { const q = pointA(ch, ch.total * i / (pts.length - 1)); const e = Math.hypot(p[0] - q[0], p[1] - q[1]); emax = Math.max(emax, e); emoy += e; });
  console.log(`// ${nom} : ${segs.length} segments, longueur ${ch.total.toFixed(1)} (reference ${Lref.toFixed(1)}), ecart max ${emax.toFixed(2)} px, moyen ${(emoy / pts.length).toFixed(2)} px`);
  for (const s of ch.segs) console.log(`  [${s.x.toFixed(1)}, ${s.y.toFixed(1)}, ${s.th.toFixed(5)}, ${s.len.toFixed(1)}, ${s.k.toFixed(6)}]`);
  return ch;
}
evaluer('debut centre', centre, 0.7);
evaluer('debut bleu', bleu(), 0.7);
