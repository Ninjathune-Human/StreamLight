// Page WebGL d'outillage du theme Faisceau : le MEME corps de dessin que l'effet libobs (shaders/faisceau/corps.hlsli),
// avec quelques equivalents GLSL. Sert a produire les affiches, a verifier en CI Linux que le corps compile et dessine,
// et a produire la video d'apercu. Aucune ressource tierce.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

export function corps() {
  return readFileSync(join(racine, 'shaders', 'faisceau', 'corps.hlsli'), 'ascii');
}

// Texte de l'effet libobs complet : le corps remplace la ligne marquee, comme le fait le moteur.
export function effetComplet() {
  const effet = readFileSync(join(racine, 'shaders', 'faisceau', 'faisceau.effect'), 'ascii');
  return effet.replace('//@CORPS', corps());
}

const PRELUDE = `#version 300 es
precision highp float;
#define float2 vec2
#define float3 vec3
#define float4 vec4
#define lerp mix
#define frac fract
#define atan2 atan
#define saturate(x) clamp(x, 0.0, 1.0)
uniform vec2 u_res;
uniform float u_mode;
uniform float u_phase;
uniform float u_tighten;
uniform float u_sweep;
uniform float u_progress;
uniform float u_chain;
out vec4 sortie;
`;

const FIN = `
void main() {
  vec2 uv = vec2(gl_FragCoord.x / u_res.x, 1.0 - gl_FragCoord.y / u_res.y);
  sortie = fz_dessin(uv, u_res, u_mode, u_phase, u_tighten, u_sweep, u_progress, u_chain);
}
`;

export function fragment() {
  // L'attribut HLSL [loop] (boucle non deroulee, pour que D3DCompile reste rapide) n'existe pas en GLSL.
  return PRELUDE + corps().replace(/\[loop\]\s*/g, '') + FIN;
}

// Page autonome : window.faisceau.dessiner({ mode, phase, tighten, sweep, progress, largeur, hauteur, fond })
// dessine une image. `fond` (volet seulement) peint une scene factice sous le volet pour que l'image soit lisible.
export function page() {
  const frag = JSON.stringify(fragment());
  return `<!doctype html><html lang="fr"><meta charset="utf-8"><body style="margin:0;background:#000">
<canvas id="c" width="1920" height="1080"></canvas>
<canvas id="out" width="1920" height="1080"></canvas>
<script>
const FRAG = ${frag};
const VERT = '#version 300 es\\nin vec2 a; void main(){ gl_Position = vec4(a, 0.0, 1.0); }';
const c = document.getElementById('c');
const gl = c.getContext('webgl2', { preserveDrawingBuffer: true, alpha: true, premultipliedAlpha: false, antialias: false });
window.faisceau = { erreur: null, pret: false };
function compiler(type, src) {
  const s = gl.createShader(type);
  gl.shaderSource(s, src); gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s));
  return s;
}
try {
  if (!gl) throw new Error('WebGL2 indisponible');
  const prog = gl.createProgram();
  gl.attachShader(prog, compiler(gl.VERTEX_SHADER, VERT));
  gl.attachShader(prog, compiler(gl.FRAGMENT_SHADER, FRAG));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  gl.useProgram(prog);
  const buf = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, -1,1, 1,1]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, 'a');
  gl.enableVertexAttribArray(loc);
  gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const u = (n) => gl.getUniformLocation(prog, n);
  window.faisceau.dessiner = (o) => {
    const w = o.largeur || 1920, h = o.hauteur || 1080;
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    gl.viewport(0, 0, w, h);
    gl.uniform2f(u('u_res'), w, h);
    gl.uniform1f(u('u_mode'), o.mode);
    gl.uniform1f(u('u_phase'), o.phase || 0);
    gl.uniform1f(u('u_tighten'), o.tighten || 0);
    gl.uniform1f(u('u_sweep'), o.sweep === undefined ? -1 : o.sweep);
    gl.uniform1f(u('u_progress'), o.progress === undefined ? -1 : o.progress);
    gl.uniform1f(u('u_chain'), o.chain || 0);
    gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
    gl.disable(gl.BLEND);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  };
  // Composition d'apercu (video, captures) : fond, volet eventuel, puis textes d'exemple dessines par la page.
  // Les textes ne font pas partie du shader : dans StreamLight ce sont des calques du programme.
  const out = document.getElementById('out');
  const ctx = out.getContext('2d');
  const zone = (z, w, h) => [z[0] * w, z[1] * h, z[2] * w, z[3] * h];
  const texte = (t, z, w, h, couleur, poids) => {
    const [x, y, zw, zh] = zone(z, w, h);
    let taille = zh * 0.8;
    ctx.font = poids + ' ' + taille + 'px sans-serif';
    while (ctx.measureText(t).width > zw && taille > 8) { taille -= 2; ctx.font = poids + ' ' + taille + 'px sans-serif'; }
    ctx.fillStyle = couleur; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
    ctx.fillText(t, x + zw / 2, y + zh / 2);
  };
  window.faisceau.composer = (o) => {
    const w = o.largeur || 1920, h = o.hauteur || 1080;
    out.width = w; out.height = h;
    ctx.clearRect(0, 0, w, h);
    window.faisceau.dessiner({ ...o.fond, largeur: w, hauteur: h });
    ctx.drawImage(c, 0, 0);
    for (const t of (o.textes || [])) texte(t.texte, t.zone, w, h, t.couleur || '#f2efe9', t.poids || 600);
    // Voile de transition : un nombre (volet Faisceau, avancement 0..1) ou les entrees completes du shader.
    if (o.volet !== undefined && (typeof o.volet === 'object' || o.volet >= 0)) {
      window.faisceau.dessiner({ ...(typeof o.volet === 'object' ? o.volet : { mode: 3, progress: o.volet }), largeur: w, hauteur: h });
      ctx.drawImage(c, 0, 0);
    }
    if (o.legende) {
      ctx.font = Math.round(h * 0.022) + 'px sans-serif';
      ctx.fillStyle = 'rgba(242,239,233,0.7)'; ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
      ctx.fillText(o.legende, w / 2, h * 0.975);
    }
    return o.jpeg ? out.toDataURL('image/jpeg', o.jpeg).split(',')[1] : null;
  };
  window.faisceau.pret = true;
} catch (e) { window.faisceau.erreur = String(e.message || e); }
</script></body></html>`;
}
