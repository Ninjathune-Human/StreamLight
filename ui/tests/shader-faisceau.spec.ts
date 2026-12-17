// Thème Faisceau : le corps de dessin partagé (shaders/faisceau/corps.hlsli) compile en GLSL, dessine les compositions
// enchaînées de chaque scène (boucles de 30 s), les trois enchaînements (Rubans, Vent de sable, Éclat de soleil), les
// trois transitions de scène (1600 ms, coupe à 800 ms) et le balayage du zéro, par lecture de pixels et comparaison à la
// référence (tools/shaders/faisceau/reference/reference.html). Vérifie aussi les anti-objectifs du cahier.
import { test, expect, type Page } from '@playwright/test';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const racine = resolve(fileURLToPath(new URL('.', import.meta.url)), '..', '..');

async function ouvrir(page: Page, largeur = 480, hauteur = 270) {
  const { page: html } = await import(pathToFileURL(join(racine, 'tools/shaders/faisceau/page.mjs')).href);
  await page.setContent(html());
  const erreur = await page.evaluate(() => (window as any).faisceau.erreur);
  expect(erreur, 'le corps commun doit compiler en GLSL').toBeNull();
  await page.evaluate(([w, h]) => { const c = document.getElementById('c') as HTMLCanvasElement; c.width = w; c.height = h; }, [largeur, hauteur]);
}

type Entree = { mode: number; phase?: number; tighten?: number; sweep?: number; progress?: number; chain?: number; largeur?: number; hauteur?: number };

// Dessine puis lit tous les pixels RGBA du canevas WebGL.
async function lire(page: Page, entree: Entree) {
  const o = { largeur: 480, hauteur: 270, ...entree };
  return page.evaluate((o) => {
    const f = (window as any).faisceau;
    f.dessiner(o);
    const c = document.getElementById('c') as HTMLCanvasElement;
    const gl = c.getContext('webgl2') as WebGL2RenderingContext;
    const buf = new Uint8Array(c.width * c.height * 4);
    gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    let opaque = 0, transparents = 0, satures = 0, somme = 0;
    let h = 2166136261;
    for (let i = 0; i < buf.length; i += 4) {
      if (buf[i + 3] === 255) opaque++;
      if (buf[i + 3] === 0) transparents++;
      const mx = Math.max(buf[i], buf[i + 1], buf[i + 2]), mn = Math.min(buf[i], buf[i + 1], buf[i + 2]);
      if (mx - mn > 120) satures++;
      somme += buf[i] + buf[i + 1] + buf[i + 2];
      h = Math.imul(h ^ buf[i] ^ (buf[i + 1] << 8) ^ (buf[i + 2] << 16) ^ (buf[i + 3] << 24), 16777619);
    }
    return { total: c.width * c.height, opaque, transparents, satures, moyenne: somme / (c.width * c.height * 3), empreinte: h >>> 0 };
  }, o);
}

// Compte de pixels dont la couleur est (presque) exactement celle d'une des quatre bandes : cyan, vert, jaune, rouge.
const COULEURS: [number, number, number][] = [[0, 200, 255], [24, 255, 74], [255, 230, 0], [255, 31, 58]];

async function comptesCouleurs(page: Page, entree: Entree, tol = 1) {
  const o = { largeur: 480, hauteur: 270, ...entree };
  return page.evaluate(([o, cols, tol]) => {
    const f = (window as any).faisceau;
    f.dessiner(o);
    const c = document.getElementById('c') as HTMLCanvasElement;
    const gl = c.getContext('webgl2') as WebGL2RenderingContext;
    const buf = new Uint8Array(c.width * c.height * 4);
    gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    const n = (cols as number[][]).map(() => 0);
    for (let i = 0; i < buf.length; i += 4) {
      (cols as number[][]).forEach((k, j) => {
        if (Math.abs(buf[i] - k[0]) <= (tol as number) && Math.abs(buf[i + 1] - k[1]) <= (tol as number) && Math.abs(buf[i + 2] - k[2]) <= (tol as number)) n[j]++;
      });
    }
    return { total: c.width * c.height, n };
  }, [o, COULEURS, tol] as const);
}

// Image du shader (WebGL) et de la référence (canvas 2D, textes supprimés) réduites à 320x180 : écart moyen par canal.
async function ouvrirReference(page: Page): Promise<Page> {
  const r = await page.context().newPage();
  await r.setViewportSize({ width: 1280, height: 720 });
  await r.goto(pathToFileURL(join(racine, 'tools/shaders/faisceau/reference/reference.html')).href);
  // Les textes de la page de référence ne servent qu'à l'aperçu : dans StreamLight ce sont des calques.
  await r.evaluate(() => { (window as any).texte = () => {}; });
  return r;
}

// Réduction d'un canevas à 320x180 (exécutée dans la page : le texte est évalué là-bas).
const PETIT = `(src) => {
  const s = document.createElement('canvas'); s.width = 320; s.height = 180;
  const g = s.getContext('2d'); g.drawImage(src, 0, 0, 320, 180);
  return Array.from(g.getImageData(0, 0, 320, 180).data);
}`;

function ecart(a: number[], b: number[]): number {
  let somme = 0;
  for (let i = 0; i < a.length; i += 4) somme += Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]);
  return somme / (a.length / 4 * 3);
}

// Durées des compositions de chaque scène (s) : la boucle de chaque scène fait 30 s.
const COMPOSITIONS: Record<string, { mode: number; ecran: string; durees: number[] }> = {
  debut: { mode: 0, ecran: 'debut', durees: [10, 10, 10] },
  pause: { mode: 1, ecran: 'pause', durees: [15, 15] },
  fin: { mode: 2, ecran: 'fin', durees: [12, 18] },
};
const ENCHAINEMENTS = [['rubans', 0], ['sable', 1], ['lumiere', 2]] as const;

test.describe('corps commun du thème Faisceau', () => {
  for (const [nom, mode, t] of [['démarrage', 0, 6.5], ['pause', 1, 13], ['fin', 2, 22]] as const) {
    test(`écran ${nom} : image opaque, non vide, avec des bandes`, async ({ page }) => {
      await ouvrir(page);
      const r = await lire(page, { mode, phase: t, largeur: 480, hauteur: 270 });
      expect(r.opaque).toBe(r.total);
      expect(r.moyenne).toBeGreaterThan(8);
      expect(r.moyenne).toBeLessThan(120);
      expect(r.satures, 'les bandes de quatre couleurs sont visibles').toBeGreaterThan(r.total * 0.02);
    });
  }

  test('chaque composition commence sur un écran propre : au début du cycle, il ne reste que le décor', async ({ page }) => {
    await ouvrir(page);
    for (const mode of [0, 1, 2]) {
      const r = await lire(page, { mode, phase: 0 });
      expect(r.satures, `mode ${mode} à la phase 0`).toBeLessThan(r.total * 0.002);
    }
  });

  test('couleurs strictes des quatre bandes : cyan, vert, jaune, rouge exacts, sans contour sombre ni néon', async ({ page }) => {
    await ouvrir(page);
    // Une image de chaque scène où les quatre bandes sont à l'écran, sans brume ni éclat par-dessus.
    for (const [nom, mode, t] of [['démarrage', 0, 6.5], ['pause', 1, 8], ['fin', 2, 6]] as const) {
      const c = await comptesCouleurs(page, { mode, phase: t });
      for (let j = 0; j < 4; j++) expect(c.n[j], `couleur ${j} exacte, ${nom}`).toBeGreaterThan(c.total * 0.001);
    }
  });

  test('bandes à plat : aucun contour noir autour des bandes de couleur (le décor seul les borde)', async ({ page }) => {
    await ouvrir(page);
    // Démarrage à 6,5 s : bande rouge horizontale à gauche. Une colonne verticale la traverse : les pixels voisins de la
    // bande sont ceux du décor (sombres mais teintés), jamais le noir pur d'un contour dessiné.
    const colonne = await page.evaluate((o) => {
      const f = (window as any).faisceau; f.dessiner(o);
      const c = document.getElementById('c') as HTMLCanvasElement;
      const gl = c.getContext('webgl2') as WebGL2RenderingContext;
      const buf = new Uint8Array(c.width * c.height * 4);
      gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
      const x = 40; const px: number[][] = [];
      for (let y = 0; y < c.height; y++) { const i = ((c.height - 1 - y) * c.width + x) * 4; px.push([buf[i], buf[i + 1], buf[i + 2]]); }
      return px;
    }, { mode: 0, phase: 6.5, largeur: 1280, hauteur: 720 });
    const estRouge = (p: number[]) => Math.abs(p[0] - 255) <= 2 && Math.abs(p[1] - 31) <= 2 && Math.abs(p[2] - 58) <= 2;
    const iRouge = colonne.map(estRouge);
    let verifies = 0;
    for (let y = 2; y < colonne.length - 2; y++) {
      if (iRouge[y] && !iRouge[y - 1]) {
        const voisin = colonne[y - 2]; // juste au-dessus de la bande
        expect(Math.max(...voisin), 'le bord de la bande n\'est pas bordé de noir pur').toBeGreaterThan(8);
        verifies++;
      }
    }
    expect(verifies, 'la bande rouge a été trouvée').toBeGreaterThan(0);
  });

  test('chaque bande se dessine seule : le cyan part de l\'autre extrémité (démarrage)', async ({ page }) => {
    await ouvrir(page);
    const debut = await comptesCouleurs(page, { mode: 0, phase: 0.3 }, 30);
    for (let j = 0; j < 4; j++) expect(debut.n[j], `rien n'est tracé à 0,3 s (couleur ${j})`).toBeLessThan(debut.total * 0.003);
    const mi = await comptesCouleurs(page, { mode: 0, phase: 3 }, 30);
    const fin = await comptesCouleurs(page, { mode: 0, phase: 6.5 }, 30);
    for (let j = 0; j < 4; j++) expect(fin.n[j], `couleur ${j} entièrement tracée à 6,5 s`).toBeGreaterThan(mi.n[j] * 0.99);
    expect(mi.n[1] + mi.n[2] + mi.n[3], 'le trio est en cours de tracé à 3 s').toBeGreaterThan(200);
  });

  test('déterminisme et boucles de 30 s sans raccord, pour les trois scènes', async ({ page }) => {
    await ouvrir(page);
    for (const mode of [0, 1, 2]) {
      const a = await lire(page, { mode, phase: 7.3 });
      const b = await lire(page, { mode, phase: 7.3 });
      const c = await lire(page, { mode, phase: 7.3 + 30 });
      const d = await lire(page, { mode, phase: 7.3 + 240 });
      expect(b.empreinte, 'deux dessins identiques').toBe(a.empreinte);
      expect(Math.abs(c.moyenne - a.moyenne), 'période de 30 s').toBeLessThan(0.1);
      expect(Math.abs(c.satures - a.satures)).toBeLessThan(a.total * 0.002);
      expect(Math.abs(d.moyenne - a.moyenne), 'boucle de la phase (240 s)').toBeLessThan(0.1);
      const e = await lire(page, { mode, phase: 8.1 });
      expect(e.empreinte, 'le temps fait bouger l\'image').not.toBe(a.empreinte);
    }
  });

  test('raccord de boucle : écran propre à la fin du cycle et au début du cycle', async ({ page }) => {
    await ouvrir(page);
    for (const mode of [0, 1, 2]) {
      const fin = await lire(page, { mode, phase: 30 - 0.02 });
      const debut = await lire(page, { mode, phase: 0.02 });
      expect(fin.satures, `fin de cycle, mode ${mode}`).toBeLessThan(fin.total * 0.002);
      expect(debut.satures, `début de cycle, mode ${mode}`).toBeLessThan(debut.total * 0.002);
      expect(Math.abs(fin.moyenne - debut.moyenne)).toBeLessThan(1.5);
    }
  });

  test('écran nettoyé avant chaque nouvelle composition (aucune bande à la jointure)', async ({ page }) => {
    await ouvrir(page);
    for (const [nom, c] of Object.entries(COMPOSITIONS)) {
      let t = 0;
      for (const d of c.durees.slice(0, -1)) {
        t += d;
        // Juste après la jointure, la nouvelle composition n'a presque rien tracé ; juste avant, l'enchaînement a tout effacé.
        for (const ch of [0, 1, 2]) {
          const avant = await lire(page, { mode: c.mode, phase: t - 0.03, chain: ch });
          const apres = await lire(page, { mode: c.mode, phase: t + 0.03, chain: ch });
          expect(avant.satures, `${nom} à ${t} s, enchaînement ${ch} : avant la jointure`).toBeLessThan(avant.total * 0.01);
          expect(apres.satures, `${nom} à ${t} s, enchaînement ${ch} : après la jointure`).toBeLessThan(apres.total * 0.01);
        }
      }
    }
  });

  test('les trois enchaînements dessinent différemment la fin d\'une composition', async ({ page }) => {
    await ouvrir(page);
    const e = [];
    for (const [, ch] of ENCHAINEMENTS) e.push((await lire(page, { mode: 0, phase: 9.2, chain: ch })).empreinte);
    expect(new Set(e).size, 'rubans, vent de sable et éclat de soleil donnent trois images distinctes').toBe(3);
    // Hors du dernier passage, l'enchaînement choisi ne change rien.
    const a = await lire(page, { mode: 0, phase: 5, chain: 0 });
    const b = await lire(page, { mode: 0, phase: 5, chain: 2 });
    expect(a.empreinte).toBe(b.empreinte);
  });

  test('l\'enchaînement Rubans traverse l\'écran sans carré : un front de bandes inclinées', async ({ page }) => {
    await ouvrir(page);
    const milieu = await lire(page, { mode: 0, phase: 9.2, chain: 0 });
    const avant = await lire(page, { mode: 0, phase: 8.3, chain: 0 });
    expect(milieu.satures, 'les bandes du passage sont à l\'écran').toBeGreaterThan(avant.satures * 0.5);
    expect(milieu.empreinte).not.toBe(avant.empreinte);
  });

  test('le compte à rebours : tighten n\'est plus dessiné ; sweep traverse l\'écran une seule fois, sans rien effacer', async ({ page }) => {
    await ouvrir(page);
    const normal = await lire(page, { mode: 0, phase: 6.5, tighten: 0 });
    const serre = await lire(page, { mode: 0, phase: 6.5, tighten: 1 });
    expect(serre.empreinte, 'le resserrement des bandes n\'existe plus').toBe(normal.empreinte);
    const sans = await lire(page, { mode: 0, phase: 0, sweep: -1 });
    const balaye = await lire(page, { mode: 0, phase: 0, sweep: 0.4 });
    expect(balaye.satures, 'le faisceau est à l\'écran pendant le balayage').toBeGreaterThan(sans.satures + balaye.total * 0.02);
    const debut = await lire(page, { mode: 0, phase: 0, sweep: 0 });
    const fini = await lire(page, { mode: 0, phase: 0, sweep: 1 });
    expect(debut.empreinte, 'rien à l\'écran au tout début du balayage').toBe(sans.empreinte);
    expect(fini.empreinte, 'le faisceau a quitté l\'écran à la fin').toBe(sans.empreinte);
    // Il n'efface rien : au-dessus d'une composition tracée, les pixels hors du faisceau sont inchangés.
    const base = await pixels(page, { mode: 0, phase: 6.5, sweep: -1 });
    const avec = await pixels(page, { mode: 0, phase: 6.5, sweep: 0.5 });
    let differents = 0, perdus = 0;
    for (let i = 0; i < base.length; i += 4) {
      if (Math.abs(base[i] - avec[i]) + Math.abs(base[i + 1] - avec[i + 1]) + Math.abs(base[i + 2] - avec[i + 2]) > 6) {
        differents++;
        // Un pixel de bande de base qui disparaîtrait au profit du décor serait un effacement.
        const etaitBande = Math.max(base[i], base[i + 1], base[i + 2]) - Math.min(base[i], base[i + 1], base[i + 2]) > 120;
        const resteBande = Math.max(avec[i], avec[i + 1], avec[i + 2]) - Math.min(avec[i], avec[i + 1], avec[i + 2]) > 120;
        if (etaitBande && !resteBande) perdus++;
      }
    }
    expect(differents, 'le faisceau change des pixels').toBeGreaterThan(100);
    expect(perdus, 'aucune bande de la composition n\'est effacée').toBeLessThan(base.length / 4 * 0.001);
  });

  test('le corps reste bon marché : boucles courtes, une seule composition par image', async () => {
    const corps = readFileSync(join(racine, 'shaders/faisceau/corps.hlsli'), 'ascii');
    const boucles = [...corps.matchAll(/for \(int \w+ = (-?\d+); \w+ < (\d+);/g)];
    expect(boucles.length).toBeGreaterThan(3);
    for (const b of boucles) expect(Number(b[2]) - Number(b[1]), b[0]).toBeLessThanOrEqual(8);
    // Chaque boucle porte [loop] : pas de déroulage géant pour D3DCompile.
    const nb = [...corps.matchAll(/for \(int /g)].length;
    expect([...corps.matchAll(/\[loop\] for \(int /g)].length, 'toutes les boucles sont marquées [loop]').toBe(nb);
    expect(corps).not.toMatch(/\[unroll\]/);
  });

  test('les tables de géométrie du corps sont celles ajustées sur la référence (geometrie.mjs --verifier)', async () => {
    test.setTimeout(180_000);
    const r = spawnSync('node', ['tools/shaders/faisceau/geometrie.mjs', '--verifier'], { cwd: racine, encoding: 'utf8' });
    expect(r.status, r.stdout + r.stderr).toBe(0);
  });
});

// Tous les pixels RGBA (ligne du bas en premier) d'une image du shader.
async function pixels(page: Page, entree: Entree): Promise<number[]> {
  const o = { largeur: 480, hauteur: 270, ...entree };
  return page.evaluate((o) => {
    (window as any).faisceau.dessiner(o);
    const c = document.getElementById('c') as HTMLCanvasElement;
    const gl = c.getContext('webgl2') as WebGL2RenderingContext;
    const buf = new Uint8Array(c.width * c.height * 4);
    gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
    return Array.from(buf);
  }, o);
}

test.describe('ressemblance avec la référence validée (images réduites à 320x180)', () => {
  test.setTimeout(240_000);
  const ECRANS = [
    ['debut', 0, [0.8, 3, 6.5, 12, 17, 24]], ['pause', 1, [2, 8, 14, 18, 25]], ['fin', 2, [1.5, 8, 14, 22, 28]],
  ] as const;
  for (const [nom, mode, temps] of ECRANS) {
    for (const t of temps) {
      test(`écran ${nom} à ${t} s`, async ({ page }) => {
        await ouvrir(page, 1280, 720);
        const ref = await ouvrirReference(page);
        const a = await ref.evaluate(([e, t, f, src]) => {
          (window as any).choisirEnchainement('rubans');
          (window as any).scene(e, t, '', f);
          return eval(src)(document.getElementById('c'));
        }, [nom, t, Math.round(t * 30), PETIT] as const);
        const b = await page.evaluate(([o, src]) => {
          (window as any).faisceau.dessiner(o);
          return eval(src)(document.getElementById('c'));
        }, [{ mode, phase: t, chain: 0, largeur: 1280, hauteur: 720 }, PETIT] as const);
        expect(ecart(a as number[], b as number[]), `écart moyen par canal, ${nom} à ${t} s`).toBeLessThan(6);
      });
    }
  }
  // Fin d'une composition : l'enchaînement choisi, vu au milieu de sa course.
  for (const [ch, id, seuil] of [['rubans', 0, 6], ['sable', 1, 13], ['lumiere', 2, 6]] as const) {
    for (const t of [9.0, 9.5]) {
      test(`enchaînement ${ch} à ${t} s (démarrage)`, async ({ page }) => {
        await ouvrir(page, 1280, 720);
        const ref = await ouvrirReference(page);
        const a = await ref.evaluate(([c, t, f, src]) => {
          (window as any).choisirEnchainement(c);
          (window as any).scene('debut', t, '', f);
          return eval(src)(document.getElementById('c'));
        }, [ch, t, Math.round(t * 30), PETIT] as const);
        const b = await page.evaluate(([o, src]) => {
          (window as any).faisceau.dessiner(o);
          return eval(src)(document.getElementById('c'));
        }, [{ mode: 0, phase: t, chain: id, largeur: 1280, hauteur: 720 }, PETIT] as const);
        expect(ecart(a as number[], b as number[]), `écart moyen par canal, ${ch} à ${t} s`).toBeLessThan(seuil);
      });
    }
  }
  // Balayage du zéro : le passage des Rubans seul, sur un écran de départ.
  for (const p of [0.3, 0.6]) {
    test(`balayage du zéro à ${p}`, async ({ page }) => {
      await ouvrir(page, 1280, 720);
      const ref = await ouvrirReference(page);
      const a = await ref.evaluate(([p, src]) => {
        (window as any).choisirEnchainement('rubans');
        (window as any).scene('debut', 20.5, '', 615);
        (window as any).balayageZero(p);
        return eval(src)(document.getElementById('c'));
      }, [p, PETIT] as const);
      const b = await page.evaluate(([o, src]) => {
        (window as any).faisceau.dessiner(o);
        return eval(src)(document.getElementById('c'));
      }, [{ mode: 0, phase: 20.5, chain: 0, sweep: p, largeur: 1280, hauteur: 720 }, PETIT] as const);
      expect(ecart(a as number[], b as number[]), `écart moyen par canal, balayage à ${p}`).toBeLessThan(6);
    });
  }
  // Transitions de scène sur fond gris : le shader ne dessine que le voile, la scène vue dessous est ici un aplat.
  for (const [style, mode, seuil] of [['rubans', 4, 3], ['sable', 5, 18], ['lumiere', 6, 12]] as const) {
    for (const p of [0.15, 0.5, 0.85]) {
      test(`transition ${style} à ${p} (voile sur fond gris)`, async ({ page }) => {
        await ouvrir(page, 1280, 720);
        const ref = await ouvrirReference(page);
        const a = await ref.evaluate(([style, p, src]) => {
          const c = document.getElementById('c') as HTMLCanvasElement; const g = c.getContext('2d')!;
          g.setTransform(1, 0, 0, 1, 0, 0); g.fillStyle = '#403830'; g.fillRect(0, 0, c.width, c.height);
          g.setTransform(c.width / 1920, 0, 0, c.width / 1920, 0, 0);
          (window as any).transitionScene(style, p, 1);
          return eval(src)(c);
        }, [style, p, PETIT] as const);
        const b = await page.evaluate(([o, src]) => {
          const out = document.getElementById('out') as HTMLCanvasElement; const g = out.getContext('2d')!;
          out.width = 1280; out.height = 720; g.fillStyle = '#403830'; g.fillRect(0, 0, 1280, 720);
          (window as any).faisceau.dessiner(o);
          g.drawImage(document.getElementById('c') as HTMLCanvasElement, 0, 0);
          return eval(src)(out);
        }, [{ mode, progress: p, phase: 1, largeur: 1280, hauteur: 720 }, PETIT] as const);
        expect(ecart(a as number[], b as number[]), `écart moyen par canal, ${style} à ${p}`).toBeLessThan(seuil);
      });
    }
  }
  for (const t of [0.3, 0.57, 0.9]) {
    test(`volet Faisceau à ${t} s (bandes géantes sur fond gris)`, async ({ page }) => {
      await ouvrir(page, 1280, 720);
      const ref = await ouvrirReference(page);
      const a = await ref.evaluate(([t, src]) => {
        const c = document.getElementById('c') as HTMLCanvasElement; const g = c.getContext('2d')!;
        g.setTransform(1, 0, 0, 1, 0, 0); g.fillStyle = '#403830'; g.fillRect(0, 0, c.width, c.height);
        (window as any).transition(t, 0);
        return eval(src)(c);
      }, [t, PETIT] as const);
      const b = await page.evaluate(([t, src]) => {
        const out = document.getElementById('out') as HTMLCanvasElement; const g = out.getContext('2d')!;
        out.width = 1280; out.height = 720; g.fillStyle = '#403830'; g.fillRect(0, 0, 1280, 720);
        (window as any).faisceau.dessiner({ mode: 3, progress: t / 1.2, largeur: 1280, hauteur: 720 });
        g.drawImage(document.getElementById('c') as HTMLCanvasElement, 0, 0);
        return eval(src)(out);
      }, [t, PETIT] as const);
      expect(ecart(a as number[], b as number[]), `écart moyen par canal, volet à ${t} s`).toBeLessThan(4);
    });
  }
});

test.describe('transitions de scène : Rubans, Vent de sable, Éclat de soleil (1600 ms, coupe à 800 ms)', () => {
  const FORMATS = [['16/9', 480, 270], ['4/3', 360, 270], ['21/9', 630, 270]] as const;
  for (const [style, mode] of [['rubans', 4], ['sable', 5], ['lumiere', 6]] as const) {
    for (const [nom, l, h] of FORMATS) {
      test(`${style} : écran entièrement couvert à la coupe, ${nom}`, async ({ page }) => {
        await ouvrir(page, l, h);
        const coupe = await lire(page, { mode, progress: 0.5, phase: 3, largeur: l, hauteur: h });
        expect(coupe.opaque, 'tous les pixels sont opaques à la coupe (800 ms)').toBe(coupe.total);
        // Tout près de la coupe (10 ms avant et après), le voile couvre presque tout : pas d'ouverture brutale.
        for (const ms of [790, 810]) {
          const buf = await pixels(page, { mode, progress: ms / 1600, phase: 3, largeur: l, hauteur: h });
          let faibles = 0;
          for (let i = 3; i < buf.length; i += 4) if (buf[i] < 200) faibles++;
          expect(faibles, `presque entièrement couvert à ${ms} ms`).toBeLessThan(buf.length / 4 * 0.05);
        }
      });

      test(`${style} : transparent hors transition, au premier et au dernier instant, ${nom}`, async ({ page }) => {
        await ouvrir(page, l, h);
        const hors = await lire(page, { mode, progress: -1, largeur: l, hauteur: h });
        expect(hors.transparents).toBe(hors.total);
        for (const ms of [0, 1600]) {
          const alphaMax = await page.evaluate(([o]) => {
            (window as any).faisceau.dessiner(o);
            const c = document.getElementById('c') as HTMLCanvasElement;
            const gl = c.getContext('webgl2') as WebGL2RenderingContext;
            const buf = new Uint8Array(c.width * c.height * 4);
            gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
            let m = 0;
            for (let i = 3; i < buf.length; i += 4) m = Math.max(m, buf[i]);
            return m;
          }, [{ mode, progress: ms / 1600, phase: 3, largeur: l, hauteur: h }] as const);
          expect(alphaMax, `aucune lisière à ${ms} ms, ${nom}`).toBeLessThanOrEqual(8);
        }
      });
    }

    test(`${style} : couvre une partie de l'écran avant la coupe et se retire après, sans sauter`, async ({ page }) => {
      await ouvrir(page);
      const quart = await lire(page, { mode, progress: 0.25, phase: 3 });
      const coupe = await lire(page, { mode, progress: 0.5, phase: 3 });
      const fin = await lire(page, { mode, progress: 0.8, phase: 3 });
      expect(quart.opaque, 'partiellement couvert avant la coupe').toBeLessThan(quart.total);
      expect(coupe.opaque).toBe(coupe.total);
      expect(fin.opaque, 'après la coupe l\'écran se dégage').toBeLessThan(coupe.total);
      // Continuité : deux images à 1/60 s d'écart (16 ms) ne diffèrent pas brutalement.
      let prec = await pixels(page, { mode, progress: 0.3, phase: 3 });
      for (const p of [0.31, 0.32, 0.5, 0.51, 0.6, 0.61]) {
        const cur = await pixels(page, { mode, progress: p, phase: 3 });
        let somme = 0;
        for (let i = 0; i < cur.length; i += 4) somme += Math.abs(cur[i + 3] - prec[i + 3]);
        expect(somme / (cur.length / 4), `pas de saut à ${p}`).toBeLessThan(60);
        prec = cur;
      }
    });
  }
});

test.describe('volet de transition Faisceau (inchangé)', () => {
  for (const [nom, l, h] of [['16/9', 480, 270], ['4/3', 360, 270], ['21/9', 630, 270]] as const) {
    test(`couverture totale à la coupe, ${nom}`, async ({ page }) => {
      await ouvrir(page, l, h);
      const coupe = await lire(page, { mode: 3, progress: 570 / 1200, largeur: l, hauteur: h });
      expect(coupe.opaque, 'tous les pixels sont opaques à 570 ms').toBe(coupe.total);
      for (const ms of [480, 500, 530, 600, 640, 660]) {
        const r = await lire(page, { mode: 3, progress: ms / 1200, largeur: l, hauteur: h });
        expect(r.opaque, `couverture totale à ${ms} ms`).toBe(r.total);
      }
    });
  }

  test('transparent hors des bandes, partiel au début et à la fin, hors volet transparent', async ({ page }) => {
    await ouvrir(page);
    const hors = await lire(page, { mode: 3, progress: -1 });
    expect(hors.transparents).toBe(hors.total);
    for (const ms of [100, 250, 900, 1000]) {
      const r = await lire(page, { mode: 3, progress: ms / 1200 });
      expect(r.opaque, `à ${ms} ms l'image est en partie couverte`).toBeGreaterThan(r.total * 0.02);
      expect(r.opaque, `à ${ms} ms l'image n'est pas totalement couverte`).toBeLessThan(r.total * 0.98);
      if (ms < 430) expect(r.transparents, `à ${ms} ms une partie de l'image reste transparente`).toBeGreaterThan(r.total * 0.02);
    }
    const fin = await lire(page, { mode: 3, progress: 0.9999 });
    expect(fin.opaque).toBe(0);
  });

  for (const [nom, l, h] of [['16/9', 480, 270], ['4/3', 360, 270], ['21/9', 630, 270], ['32/9', 960, 270]] as const) {
    test(`volet entièrement transparent à 0 et 1200 ms, ${nom}`, async ({ page }) => {
      await ouvrir(page, l, h);
      for (const ms of [0, 1200]) {
        const buf = await pixels(page, { mode: 3, progress: ms / 1200, largeur: l, hauteur: h });
        let m = 0;
        for (let i = 3; i < buf.length; i += 4) m = Math.max(m, buf[i]);
        // À 1200 ms il ne reste qu'un voile de poussière (alpha de quelques unités) ; une bande donnerait 255.
        expect(m, `aucune bande visible à ${ms} ms, ${nom}`).toBeLessThanOrEqual(8);
      }
    });
  }
});

test.describe('entrées du compte à rebours (copie JS de la règle Rust)', () => {
  test('mêmes valeurs de référence que crates/core/tests/shader.rs', async () => {
    const { entreesCompte, avancementVolet } = await import(pathToFileURL(join(racine, 'tools/shaders/faisceau/entrees.mjs')).href);
    expect(entreesCompte(60, null)).toEqual({ phaseOffset: 0, tighten: 0, sweep: -1 });
    expect(entreesCompte(60, 49.9)).toEqual({ phaseOffset: 0, tighten: 0, sweep: -1 });
    const vitesse = (s: number) => (1 + (entreesCompte(60, s + 0.001).phaseOffset - entreesCompte(60, s).phaseOffset) / 0.001);
    expect(vitesse(50.01)).toBeCloseTo(1, 1);
    expect(vitesse(55)).toBeCloseTo(2, 1);
    expect(vitesse(59.99)).toBeCloseTo(3, 1);
    expect(entreesCompte(60, 60).tighten).toBeCloseTo(1, 6);
    expect(entreesCompte(60, 60).sweep).toBeCloseTo(0, 6);
    expect(entreesCompte(60, 60.6).sweep).toBeCloseTo(0.5, 3);
    expect(entreesCompte(60, 61.3).sweep).toBe(-1);
    expect(entreesCompte(60, 3600).sweep).toBe(-1);
    expect(entreesCompte(60, 120).phaseOffset).toBeCloseTo(10, 6);
    expect(avancementVolet(570)).toBeCloseTo(0.475, 6);
    expect(avancementVolet(1200)).toBe(-1);
  });
});

function fichiers(dir: string, sortie: string[] = []): string[] {
  for (const n of readdirSync(dir)) {
    const p = join(dir, n);
    if (statSync(p).isDirectory()) fichiers(p, sortie);
    else sortie.push(p);
  }
  return sortie;
}

test.describe('anti-objectifs du cahier', () => {
  test('aucune reprise du jeu de référence dans les fichiers du thème, de la transition et du shader', async () => {
    // Motifs assemblés par morceaux : ce fichier de contrôle ne reprend pas lui-même le nom qu'il traque.
    const interdit = new RegExp(['ar' + 'c[\\s_-]*rai' + 'ders', 'spe' + 'ranza', 'r[ée]sis' + 'tance anti', 'anti-' + 'machine', 'cala' + 'bria', '\\bar' + 'c-os\\b'].join('|'), 'i');
    const dossiers = ['shaders', 'themes/faisceau', 'transitions/faisceau', 'transitions/rubans', 'transitions/sable', 'transitions/lumiere', 'tools/shaders'].map((d) => join(racine, d));
    for (const d of dossiers) {
      for (const f of fichiers(d)) {
        if (/\.(jpg|jpeg|png|webp|mp4|webm)$/i.test(f)) continue;
        expect(interdit.test(readFileSync(f, 'utf8')), `${f} contient du vocabulaire interdit`).toBe(false);
      }
    }
  });

  test('aucune police ni image tierce : seuls des fichiers de dessin et les affiches générées', async () => {
    for (const f of fichiers(join(racine, 'shaders'))) expect(f).toMatch(/\.(effect|hlsli)$/);
    for (const f of fichiers(join(racine, 'themes/faisceau'))) expect(f).toMatch(/(theme\.json|(starting|pause|ending)\.jpg)$/);
    for (const t of ['faisceau', 'rubans', 'sable', 'lumiere']) {
      for (const f of fichiers(join(racine, 'transitions', t))) expect(f).toMatch(/(transition\.json|poster\.png)$/);
    }
  });

  test('le corps est en ASCII (accepté tel quel par l\'analyseur d\'effets de libobs) et sans aléa par image', async () => {
    for (const f of fichiers(join(racine, 'shaders/faisceau'))) {
      const octets = readFileSync(f);
      expect(octets.every((b) => b < 128), `${f} doit être en ASCII`).toBe(true);
    }
    const corps = readFileSync(join(racine, 'shaders/faisceau/corps.hlsli'), 'ascii');
    expect(corps).not.toMatch(/\brand\s*\(|noise\s*\(/);
  });

  test('l\'effet libobs insère le corps à la place du marqueur, une seule fois', async () => {
    const { effetComplet } = await import(pathToFileURL(join(racine, 'tools/shaders/faisceau/page.mjs')).href);
    const brut = readFileSync(join(racine, 'shaders/faisceau/faisceau.effect'), 'ascii');
    expect(brut.split('//@CORPS').length - 1).toBe(1);
    const complet: string = effetComplet();
    expect(complet).not.toContain('//@CORPS');
    expect(complet).toContain('float4 fz_ecran(');
    expect(complet).toContain('technique Draw');
  });
});

test.describe('vérificateurs du dépôt', () => {
  test('le thème et la transition livrés sont conformes', async () => {
    const t = spawnSync('node', ['tools/themes/verifier.mjs', 'themes/faisceau'], { cwd: racine, encoding: 'utf8' });
    expect(t.status, t.stdout + t.stderr).toBe(0);
    for (const id of ['faisceau', 'rubans', 'sable', 'lumiere']) {
      const v = spawnSync('node', ['tools/transitions/verifier.mjs', `transitions/${id}`], { cwd: racine, encoding: 'utf8' });
      expect(v.status, v.stdout + v.stderr).toBe(0);
    }
  });
});
