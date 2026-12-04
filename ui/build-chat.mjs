// Construit la page de tchat en un seul fichier autonome :
//   src/chat/*.ts + chat.css + polices (woff2 en base64) -> crates/chat-server/src/page.html
// et la politique de sécurité (empreintes des blocs en ligne) -> crates/chat-server/src/page.csp.
// `--check` reconstruit en mémoire et échoue si les fichiers versionnés diffèrent.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build, transform } from 'esbuild';

const root = dirname(fileURLToPath(import.meta.url));
const src = resolve(root, 'src/chat');
const outDir = resolve(root, '../crates/chat-server/src');
const outHtml = resolve(outDir, 'page.html');
const outCsp = resolve(outDir, 'page.csp');

// Polices : Inter (texte, 400 et 500) et Fraunces (titres, 400), sous-ensemble latin, licence OFL-1.1.
const fonts = [
  { family: 'Inter', weight: 400, pkg: '@fontsource/inter', file: 'inter-latin-400-normal.woff2' },
  { family: 'Inter', weight: 500, pkg: '@fontsource/inter', file: 'inter-latin-500-normal.woff2' },
  { family: 'Fraunces', weight: 400, pkg: '@fontsource/fraunces', file: 'fraunces-latin-400-normal.woff2' },
];

function fontFaces() {
  return fonts
    .map((f) => {
      const data = readFileSync(resolve(root, 'node_modules', f.pkg, 'files', f.file)).toString('base64');
      return `@font-face{font-family:${f.family};font-style:normal;font-weight:${f.weight};font-display:block;src:url(data:font/woff2;base64,${data}) format("woff2")}`;
    })
    .join('\n');
}

async function compose() {
  const js = await build({
    entryPoints: [resolve(src, 'main.ts')],
    bundle: true,
    write: false,
    outdir: resolve(root, '.build'),
    format: 'iife',
    target: ['safari15', 'chrome100'],
    minify: true,
    legalComments: 'none',
    charset: 'utf8',
    logLevel: 'silent',
  });
  const script = js.outputFiles[0].text.trim();
  const cssSource = readFileSync(resolve(src, 'chat.css'), 'utf8').replace('/*__FONTS__*/', fontFaces());
  const css = (await transform(cssSource, { loader: 'css', minify: true, charset: 'utf8', target: ['safari15', 'chrome100'] })).code.trim();
  if (/<\/(script|style)/i.test(script) || /<\/(script|style)/i.test(css) || script.includes('<!--')) {
    throw new Error('le contenu en ligne casserait le document HTML');
  }
  const template = readFileSync(resolve(src, 'index.html'), 'utf8');
  const html = template.replace('/*__CSS__*/', () => css).replace('/*__JS__*/', () => script);
  const sha = (s) => `'sha256-${createHash('sha256').update(s, 'utf8').digest('base64')}'`;
  const csp = [
    "default-src 'none'",
    `script-src ${sha(script)}`,
    `style-src ${sha(css)}`,
    'img-src https://static-cdn.jtvnw.net data:',
    'font-src data:',
    "connect-src 'self'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join('; ');
  return { html, csp };
}

const { html, csp } = await compose();
if (process.argv.includes('--check')) {
  const same = readFileSync(outHtml, 'utf8') === html && readFileSync(outCsp, 'utf8') === csp;
  if (!same) {
    console.error('page.html ou page.csp ne correspond pas aux sources : lancer `npm run build:chat`');
    process.exit(1);
  }
  console.log('page.html et page.csp à jour');
} else {
  writeFileSync(outHtml, html);
  writeFileSync(outCsp, csp);
  console.log(`page.html : ${html.length} octets`);
}
