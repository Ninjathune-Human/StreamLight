// Lance Chromium avec WebGL logiciel (SwiftShader) : fonctionne sans carte graphique, comme en CI Linux.
import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const racine = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');

export const ARGS_WEBGL = ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'];
const fourni = '/opt/pw-browsers/chromium-1243/chrome-linux64/chrome';

export async function lancer(largeur, hauteur) {
  const executablePath = process.env.PW_CHROMIUM_PATH ?? (existsSync(fourni) ? fourni : undefined);
  const navigateur = await chromium.launch({ executablePath, args: ARGS_WEBGL });
  const p = await navigateur.newPage({ viewport: { width: largeur, height: hauteur } });
  return { navigateur, p };
}
