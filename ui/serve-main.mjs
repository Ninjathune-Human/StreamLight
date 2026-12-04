// Sert ui/dist/main en statique (aperçu `npm run dev:main` et tests Playwright).
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { dirname, extname, normalize, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const mainRoot = resolve(here, 'dist/main');
// /release/ sert la construction de production (test du refus hors fenêtre native).
const releaseRoot = resolve(here, 'dist/release');
const port = Number(process.env.MAIN_PORT ?? 4392);
const types = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.woff2': 'font/woff2', '.json': 'application/json' };

createServer(async (req, res) => {
  let path = decodeURIComponent(new URL(req.url ?? '/', 'http://x').pathname);
  let root = mainRoot;
  if (path === '/release' || path.startsWith('/release/')) {
    root = releaseRoot;
    path = path.slice('/release'.length) || '/';
  }
  const file = normalize(resolve(root, '.' + (path.endsWith('/') ? path + 'index.html' : path)));
  if (file !== root && !file.startsWith(root + sep)) {
    res.writeHead(403).end();
    return;
  }
  try {
    const body = await readFile(file);
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'cache-control': 'no-store' }).end(body);
  } catch {
    res.writeHead(404).end('introuvable');
  }
}).listen(port, '127.0.0.1', () => console.log(`fenêtre principale : http://127.0.0.1:${port}/`));
