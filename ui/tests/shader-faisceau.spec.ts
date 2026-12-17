// Thème Faisceau : le corps de dessin partagé (shaders/faisceau/corps.hlsli) compile en GLSL, dessine une image non
// vide pour chaque écran, et le volet couvre toute l'image à la coupe (570 ms sur 1200 ms), par lecture de pixels.
// Vérifie aussi les anti-objectifs du cahier : aucun vocabulaire du jeu de référence, aucune ressource tierce.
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

type Entree = { mode: number; phase?: number; tighten?: number; sweep?: number; progress?: number; largeur?: number; hauteur?: number };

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

test.describe('corps commun du thème Faisceau', () => {
  for (const [nom, mode] of [['démarrage', 0], ['pause', 1], ['fin', 2]] as const) {
    test(`écran ${nom} : image opaque, non vide, avec du ruban`, async ({ page }) => {
      await ouvrir(page);
      const r = await lire(page, { mode, phase: 9, largeur: 480, hauteur: 270 });
      expect(r.opaque).toBe(r.total);
      expect(r.moyenne).toBeGreaterThan(8);
      expect(r.moyenne).toBeLessThan(120);
      expect(r.satures, 'le ruban de quatre couleurs est visible').toBeGreaterThan(r.total * 0.01);
    });
  }

  test('le ruban se dessine après le départ du cycle : au tout début, il ne reste que le décor', async ({ page }) => {
    await ouvrir(page);
    for (const mode of [0, 1, 2]) {
      const r = await lire(page, { mode, phase: 0 });
      expect(r.satures, `mode ${mode} à la phase 0`).toBeLessThan(r.total * 0.002);
    }
  });

  test('chaque bande se dessine seule : vert, jaune, rouge, puis le cyan en dernier (démarrage)', async ({ page }) => {
    await ouvrir(page);
    // Instants : le vert part à 0,3 s, le jaune 0,32 s après, le rouge 0,64 s après ; le cyan à 4,9 s.
    const a = await comptesCouleurs(page, { mode: 0, phase: 0.8 }, 30);
    expect(a.n[1], 'le vert est déjà tracé').toBeGreaterThan(30);
    expect(a.n[3], 'le rouge n\'a pas encore démarré').toBe(0);
    expect(a.n[0], 'pas de cyan avant 4,9 s').toBe(0);
    const b = await comptesCouleurs(page, { mode: 0, phase: 3.5 }, 30);
    for (const j of [1, 2, 3]) expect(b.n[j], `bande ${j} tracée à 3,5 s`).toBeGreaterThan(200);
    expect(b.n[0], 'toujours pas de cyan à 3,5 s').toBe(0);
    const c = await comptesCouleurs(page, { mode: 0, phase: 7 }, 30);
    expect(c.n[0], 'le cyan se dessine depuis l\'autre extrémité').toBeGreaterThan(200);
    const d = await comptesCouleurs(page, { mode: 0, phase: 10 }, 30);
    expect(d.n[0], 'le cyan est entièrement tracé à 10 s').toBeGreaterThan(c.n[0]);
  });

  test('couleurs strictes des quatre bandes : cyan, vert, jaune, rouge exacts, sans néon', async ({ page }) => {
    await ouvrir(page);
    // Volet juste avant la coupe : les quatre bandes géantes sont pleines, sans éclair ni brume.
    const v = await comptesCouleurs(page, { mode: 3, progress: 0.4 / 1.2 });
    for (let j = 0; j < 4; j++) expect(v.n[j], `couleur ${j} exacte dans le volet`).toBeGreaterThan(v.total * 0.03);
    // Pause : les quatre bandes sont visibles et gardent leur couleur exacte hors brume.
    const p = await comptesCouleurs(page, { mode: 1, phase: 12 });
    for (let j = 0; j < 4; j++) expect(p.n[j], `couleur ${j} exacte dans la pause`).toBeGreaterThan(p.total * 0.002);
  });

  test('déterminisme et boucles sans raccord : 20 s, 24 s et 16 s', async ({ page }) => {
    await ouvrir(page);
    for (const [mode, periode] of [[0, 20], [1, 24], [2, 16]] as const) {
      const a = await lire(page, { mode, phase: 7.3 });
      const b = await lire(page, { mode, phase: 7.3 });
      const c = await lire(page, { mode, phase: 7.3 + periode });
      const d = await lire(page, { mode, phase: 7.3 + 240 });
      expect(b.empreinte, 'deux dessins identiques').toBe(a.empreinte);
      // Un tour de période plus tard : même image (aux arrondis flottants près, hors raccord visible).
      expect(Math.abs(c.moyenne - a.moyenne), `période de ${periode} s`).toBeLessThan(0.1);
      expect(Math.abs(c.satures - a.satures)).toBeLessThan(a.total * 0.002);
      expect(Math.abs(d.moyenne - a.moyenne), 'boucle de la phase (240 s)').toBeLessThan(0.1);
      const e = await lire(page, { mode, phase: 8.1 });
      expect(e.empreinte, 'le temps fait bouger l\'image').not.toBe(a.empreinte);
    }
  });

  test('raccord de boucle : le ruban est absent au point de bouclage (fin de cycle et début de cycle)', async ({ page }) => {
    await ouvrir(page);
    for (const [mode, periode] of [[0, 20], [1, 24], [2, 16]] as const) {
      const fin = await lire(page, { mode, phase: periode - 0.02 });
      const debut = await lire(page, { mode, phase: 0.02 });
      expect(fin.satures, `fin de cycle, mode ${mode}`).toBeLessThan(fin.total * 0.002);
      expect(debut.satures, `début de cycle, mode ${mode}`).toBeLessThan(debut.total * 0.002);
      expect(Math.abs(fin.moyenne - debut.moyenne)).toBeLessThan(1.5);
    }
  });

  test('le compte à rebours : tighten intensifie le vent et pousse la caméra, sweep passe une seule fois', async ({ page }) => {
    await ouvrir(page);
    const normal = await lire(page, { mode: 0, phase: 9, tighten: 0 });
    const serre = await lire(page, { mode: 0, phase: 9, tighten: 1 });
    expect(serre.empreinte).not.toBe(normal.empreinte);
    expect(serre.moyenne, 'plus de grains de sable').toBeGreaterThan(normal.moyenne);
    expect(serre.satures, 'la caméra pousse de 6 % vers le ruban').toBeGreaterThan(normal.satures * 1.03);
    const demi = await lire(page, { mode: 0, phase: 9, tighten: 0.5 });
    expect(demi.satures).toBeGreaterThan(normal.satures);
    expect(demi.satures).toBeLessThan(serre.satures);
    const sans = await lire(page, { mode: 0, phase: 0, sweep: -1 });
    const balaye = await lire(page, { mode: 0, phase: 0, sweep: 0.4 });
    expect(balaye.satures, 'les bandes géantes recouvrent l\'écran').toBeGreaterThan(sans.satures + balaye.total * 0.3);
    const fini = await lire(page, { mode: 0, phase: 0, sweep: 1 });
    expect(fini.satures, 'le passage a quitté l\'écran').toBeLessThanOrEqual(sans.satures + balaye.total * 0.001);
  });

  test('le corps reste bon marché : aucune boucle de plus de 8 tours', async () => {
    const corps = readFileSync(join(racine, 'shaders/faisceau/corps.hlsli'), 'ascii');
    const boucles = [...corps.matchAll(/for \(int \w+ = (-?\d+); \w+ < (\d+);/g)];
    expect(boucles.length).toBeGreaterThan(3);
    for (const b of boucles) expect(Number(b[2]) - Number(b[1]), b[0]).toBeLessThanOrEqual(8);
  });
});

test.describe('ressemblance avec la référence validée (images réduites à 320x180)', () => {
  test.setTimeout(180_000);
  const ECRANS = [
    ['debut', 0, [2, 9, 18]], ['pause', 1, [4, 12, 22]], ['finA', 2, [3, 10, 15]],
  ] as const;
  for (const [nom, mode, temps] of ECRANS) {
    for (const t of temps) {
      test(`écran ${nom} à ${t} s`, async ({ page }) => {
        await ouvrir(page, 1280, 720);
        const ref = await ouvrirReference(page);
        const a = await ref.evaluate(([e, t, f, src]) => {
          (window as any).scene(e, t, '', f);
          return eval(src)(document.getElementById('c'));
        }, [nom, t, Math.round(t * 30), PETIT] as const);
        const b = await page.evaluate(([o, src]) => {
          (window as any).faisceau.dessiner(o);
          return eval(src)(document.getElementById('c'));
        }, [{ mode, phase: t, largeur: 1280, hauteur: 720 }, PETIT] as const);
        expect(ecart(a as number[], b as number[]), `écart moyen par canal, ${nom} à ${t} s`).toBeLessThan(6);
      });
    }
  }
  for (const t of [0.3, 0.57, 0.9]) {
    test(`transition à ${t} s (bandes géantes sur fond gris)`, async ({ page }) => {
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
      expect(ecart(a as number[], b as number[]), `écart moyen par canal, transition à ${t} s`).toBeLessThan(4);
    });
  }
});

test.describe('volet de transition Faisceau', () => {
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
    // Le volet entre et sort : bandes partielles, le reste de l'image transparent.
    for (const ms of [100, 250, 1000, 1100]) {
      const r = await lire(page, { mode: 3, progress: ms / 1200 });
      expect(r.opaque, `à ${ms} ms l'image est en partie couverte`).toBeGreaterThan(r.total * 0.02);
      expect(r.opaque, `à ${ms} ms l'image n'est pas totalement couverte`).toBeLessThan(r.total * 0.98);
      // Avant l'impact (430 ms) tout ce qui n'est pas une bande est transparent ; ensuite un voile de poussière s'y ajoute.
      if (ms < 430) expect(r.transparents, `à ${ms} ms une partie de l'image reste transparente`).toBeGreaterThan(r.total * 0.02);
    }
    // Fin : les bandes sont sorties, il ne reste qu'un voile de poussière presque invisible.
    const fin = await lire(page, { mode: 3, progress: 0.9999 });
    expect(fin.opaque).toBe(0);
  });
});

test.describe('volet Faisceau : aucune lisière au premier et au dernier instant', () => {
  const formats = [['16/9', 480, 270], ['4/3', 360, 270], ['21/9', 630, 270], ['32/9', 960, 270]] as const;
  for (const [nom, l, h] of formats) {
    test(`volet entièrement transparent à 0 et 1200 ms, ${nom}`, async ({ page }) => {
      await ouvrir(page, l, h);
      for (const ms of [0, 1200]) {
        const alphaMax = await page.evaluate(([o]) => {
          const f = (window as any).faisceau; f.dessiner(o);
          const c = document.getElementById('c') as HTMLCanvasElement;
          const gl = c.getContext('webgl2') as WebGL2RenderingContext;
          const buf = new Uint8Array(c.width * c.height * 4);
          gl.readPixels(0, 0, c.width, c.height, gl.RGBA, gl.UNSIGNED_BYTE, buf);
          let m = 0;
          for (let i = 3; i < buf.length; i += 4) m = Math.max(m, buf[i]);
          return m;
        }, [{ mode: 3, progress: ms / 1200, largeur: l, hauteur: h }] as const);
        // À 1200 ms il ne reste qu'un voile de poussière (alpha de quelques unités) ; une bande donnerait 255.
        expect(alphaMax, `aucune bande visible à ${ms} ms, ${nom}`).toBeLessThanOrEqual(8);
      }
    });

    test(`passage des bandes au zéro : écran inchangé à 0 et à 1, ${nom}`, async ({ page }) => {
      await ouvrir(page, l, h);
      for (const mode of [0, 1]) {
        const sans = await lire(page, { mode, phase: 9, sweep: -1, largeur: l, hauteur: h });
        for (const sweep of [0, 1]) {
          const r = await lire(page, { mode, phase: 9, sweep, largeur: l, hauteur: h });
          expect(r.empreinte, `mode ${mode}, sweep ${sweep} : aucune bande à l'écran, ${nom}`).toBe(sans.empreinte);
        }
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
    const dossiers = ['shaders', 'themes/faisceau', 'transitions/faisceau', 'tools/shaders'].map((d) => join(racine, d));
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
    for (const f of fichiers(join(racine, 'transitions/faisceau'))) expect(f).toMatch(/(transition\.json|poster\.png)$/);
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
    const v = spawnSync('node', ['tools/transitions/verifier.mjs', 'transitions/faisceau'], { cwd: racine, encoding: 'utf8' });
    expect(v.status, v.stdout + v.stderr).toBe(0);
  });
});
