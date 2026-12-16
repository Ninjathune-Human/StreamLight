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

  test('le ruban entre et sort : hors de la boucle visible, il ne reste que le décor', async ({ page }) => {
    await ouvrir(page);
    // Phase 0 : la tête n'est pas encore entrée (démarrage, fin) ; la pause garde son ruban qui circule.
    for (const mode of [0, 2]) {
      const r = await lire(page, { mode, phase: 0 });
      // Restent seulement le soulignement et la pastille de quatre couleurs, bien moins que le ruban.
      expect(r.satures, `mode ${mode} à la phase 0`).toBeLessThan(r.total * 0.02);
    }
  });

  test('déterminisme et boucles sans raccord : 24 s, 30 s et 15 s', async ({ page }) => {
    await ouvrir(page);
    for (const [mode, periode] of [[0, 24], [1, 30], [2, 15]] as const) {
      const a = await lire(page, { mode, phase: 7.3 });
      const b = await lire(page, { mode, phase: 7.3 });
      const c = await lire(page, { mode, phase: 7.3 + periode });
      expect(b.empreinte, 'deux dessins identiques').toBe(a.empreinte);
      // Un tour de période plus tard : même image (aux arrondis flottants près, hors raccord visible).
      expect(Math.abs(c.moyenne - a.moyenne), `période de ${periode} s`).toBeLessThan(0.05);
      expect(Math.abs(c.satures - a.satures)).toBeLessThan(a.total * 0.001);
      const e = await lire(page, { mode, phase: 8.1 });
      expect(e.empreinte, 'le temps fait bouger l\'image').not.toBe(a.empreinte);
    }
  });

  test('le resserrement réduit le ruban et le balayage dessine un mur de bandes', async ({ page }) => {
    await ouvrir(page);
    const normal = await lire(page, { mode: 0, phase: 11, tighten: 0 });
    const serre = await lire(page, { mode: 0, phase: 11, tighten: 1 });
    expect(serre.satures).toBeLessThan(normal.satures * 0.8);
    expect(serre.satures).toBeGreaterThan(normal.satures * 0.3);
    const sans = await lire(page, { mode: 0, phase: 0, sweep: -1 });
    const balaye = await lire(page, { mode: 0, phase: 0, sweep: 0.5 });
    expect(balaye.satures).toBeGreaterThan(sans.satures + balaye.total * 0.05);
    const fini = await lire(page, { mode: 0, phase: 0, sweep: 1 });
    expect(fini.satures, 'le balayage a quitté l\'écran').toBeLessThanOrEqual(sans.satures + balaye.total * 0.001);
    const debut = await lire(page, { mode: 0, phase: 0, sweep: 0 });
    expect(debut.satures, 'pas de mur avant le départ').toBeLessThanOrEqual(sans.satures + balaye.total * 0.001);
  });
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

  test('transparent au départ et à la fin, partiel entre les deux', async ({ page }) => {
    await ouvrir(page);
    const zero = await lire(page, { mode: 3, progress: 0 });
    expect(zero.transparents).toBe(zero.total);
    const fin = await lire(page, { mode: 3, progress: 0.9999 });
    expect(fin.transparents).toBeGreaterThan(fin.total * 0.99);
    const hors = await lire(page, { mode: 3, progress: -1 });
    expect(hors.transparents).toBe(hors.total);
    for (const ms of [250, 800]) {
      const r = await lire(page, { mode: 3, progress: ms / 1200 });
      expect(r.opaque, `à ${ms} ms l'image n'est ni vide ni totalement couverte`).toBeGreaterThan(r.total * 0.05);
      expect(r.opaque).toBeLessThan(r.total * 0.98);
    }
  });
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
