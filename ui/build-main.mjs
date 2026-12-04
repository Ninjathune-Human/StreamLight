// Construit la fenêtre principale dans dist/main/ : index.html, main.js, main.css et polices en fichiers.
//   src/main/*.ts -> main.js (esbuild, IIFE) ; main.css + polices woff2 ; index.html copié.
// Tauri sert le dossier tel quel. Échoue si un fichier manque ou si la politique CSP laisse passer une origine distante.
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build, transform } from 'esbuild';

const root = dirname(fileURLToPath(import.meta.url));
const src = resolve(root, 'src/main');
const out = resolve(root, 'dist/main');

// Mêmes polices que la page de tchat (DECISIONS.md, tâche 11a) : Inter 400 et 500, Fraunces 400, licence OFL-1.1.
const fonts = [
  { family: 'Inter', weight: 400, pkg: '@fontsource/inter', file: 'inter-latin-400-normal.woff2' },
  { family: 'Inter', weight: 500, pkg: '@fontsource/inter', file: 'inter-latin-500-normal.woff2' },
  { family: 'Fraunces', weight: 400, pkg: '@fontsource/fraunces', file: 'fraunces-latin-400-normal.woff2' },
];

const target = ['safari15', 'chrome100'];

rmSync(out, { recursive: true, force: true });
mkdirSync(resolve(out, 'fonts'), { recursive: true });

await build({
  entryPoints: [resolve(src, 'main.ts')],
  bundle: true,
  outfile: resolve(out, 'main.js'),
  format: 'iife',
  target,
  minify: true,
  legalComments: 'none',
  charset: 'utf8',
  logLevel: 'error',
});

const faces = fonts
  .map((f) => {
    copyFileSync(resolve(root, 'node_modules', f.pkg, 'files', f.file), resolve(out, 'fonts', f.file));
    return `@font-face{font-family:${f.family};font-style:normal;font-weight:${f.weight};font-display:block;src:url(fonts/${f.file}) format("woff2")}`;
  })
  .join('\n');
const css = (
  await transform(readFileSync(resolve(src, 'main.css'), 'utf8').replace('/*__FONTS__*/', faces), {
    loader: 'css', minify: true, charset: 'utf8', target,
  })
).code;
writeFileSync(resolve(out, 'main.css'), css);

const html = readFileSync(resolve(src, 'index.html'), 'utf8');
writeFileSync(resolve(out, 'index.html'), html);
copyFileSync(resolve(src, 'icon.svg'), resolve(out, 'icon.svg'));

// Contrôles : fichiers présents, CSP stricte.
for (const f of ['index.html', 'main.js', 'main.css', 'icon.svg', ...fonts.map((x) => `fonts/${x.file}`)]) {
  if (!existsSync(resolve(out, f))) throw new Error(`fichier manquant : dist/main/${f}`);
}
const csp = /<meta http-equiv="Content-Security-Policy" content="([^"]*)"/.exec(html)?.[1];
if (!csp) throw new Error('balise CSP absente de index.html');
if (!/default-src 'self'/.test(csp)) throw new Error("CSP : default-src 'self' attendu");
if (/unsafe-eval|unsafe-inline|\*/.test(csp)) throw new Error('CSP : unsafe-eval, unsafe-inline et jokers interdits');
const remote = csp.match(/https?:\/\/[^\s;]+/g)?.filter((u) => u !== 'http://ipc.localhost') ?? [];
if (remote.length) throw new Error(`CSP : origine distante interdite : ${remote.join(', ')}`);
if (/ style="/.test(html) || /<style/.test(html)) throw new Error('index.html : aucun style en ligne (la CSP les refuse)');
if (/@import|url\(\s*["']?(https?:)?\/\//.test(css)) throw new Error('main.css : aucune ressource distante');

console.log(`fenêtre principale construite dans dist/main (${(css.length / 1024).toFixed(1)} Ko de CSS)`);
