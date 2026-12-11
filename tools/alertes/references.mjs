// Tire de la page de référence les images du cartouche (pseudo de 9, 14 et 25 caractères) que les tests de
// `studio_core::alert` comparent au dessin de StreamLight : une ligne par rangée de gros pixels, une lettre par couleur
// (N nuit, V filet violet, J pseudo, O ombre, C mention). Usage : node tools/alertes/references.mjs
import { createRequire } from 'node:module';
import { writeFileSync, mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const ici = dirname(fileURLToPath(import.meta.url)), racine = join(ici, '..', '..');
const require = createRequire(join(racine, 'ui', 'package.json'));
const { chromium } = require('@playwright/test');
const cas = [['NINJA_X42', 'NOUVEAU SUB'], ['PIXELPANDA_420', 'RESUB 12 MOIS'], ['LE_GRAND_BLEU_DES_SUBS_25', '10 SUBS OFFERTS']];
const navigateur = await chromium.launch({ executablePath: process.env.PW_CHROMIUM_PATH || undefined });
const page = await navigateur.newPage();
await page.goto('file://' + join(ici, 'page.html'));
const dossier = join(racine, 'crates', 'core', 'tests', 'data');
mkdirSync(dossier, { recursive: true });
for (const [nom, ligne] of cas) {
  const lignes = await page.evaluate(([n, l]) => {
    const g = document.getElementById('c').getContext('2d');
    g.clearRect(0, 0, 240, 135);
    cartouche(n, l);
    const d = g.getImageData(30, 40, 180, 45).data, lettres = { '17102b': 'N', '8a3dff': 'V', 'ffe83a': 'J', 'ff7a1a': 'O', '29e6ff': 'C' }, rangs = [];
    for (let y = 0; y < 45; y++) {
      let r = '';
      for (let x = 0; x < 180; x++) {
        const i = (y * 180 + x) * 4, hex = [d[i], d[i + 1], d[i + 2]].map((v) => v.toString(16).padStart(2, '0')).join('');
        if (d[i + 3] !== 255 || !lettres[hex]) throw new Error(`pixel inattendu ${x},${y} : ${hex}/${d[i + 3]}`);
        r += lettres[hex];
      }
      rangs.push(r);
    }
    return rangs;
  }, [nom, ligne]);
  writeFileSync(join(dossier, `cartouche-${nom.length}.txt`), `${nom}\n${ligne}\n${lignes.join('\n')}\n`);
  console.log(`cartouche-${nom.length}.txt : ${nom} / ${ligne}`);
}
await navigateur.close();
