// Ligne « Forme », poignées en fente, cadre du calque choisi, arrondi doux des commandes
// (spec du 19 décembre 2026 « forme, poignées, arrondis », section 5 : quatre tests).
// Fenêtre principale à la souris (1440 x 900) et au toucher (iPad). L'API est simulée par `mockApi`.
import { expect, test, type Locator, type Page } from '@playwright/test';

let consoleErrors: string[];

test.beforeEach(async ({ page }) => {
  consoleErrors = [];
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text());
  });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
});

test.afterEach(() => {
  expect(consoleErrors, 'erreurs de console').toEqual([]);
});

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

const tactile = (page: Page): Promise<boolean> => page.evaluate(() => matchMedia('(pointer: coarse)').matches);
const rangDe = (page: Page, classe: string) => page.locator(`#calques > li.${classe}`).first();

/** Attend la fin des transitions avant de mesurer. */
const calme = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
  });

/** Déplie le calque Texte de la scène de démarrage. */
async function deplierTexte(page: Page): Promise<Locator> {
  await rangDe(page, 'calque-text').locator('.calque-bouton').click();
  const panneau = page.locator('#calques > li.calque-text[data-ouvert="true"] > .calque-panneau');
  await expect(panneau).toBeVisible();
  await expect(page.locator('#texte-couleur-hex')).toBeVisible();
  await calme(page);
  return panneau;
}

// ---------------------------------------------------------------------------------------------------------------------
// 1. Ligne « Forme »

const COMMANDES_FORME = ['#texte-taille', '#texte-gras', '#texte-alignement', '#texte-couleur-hex'] as const;

/** Rectangle de chaque commande de la ligne « Forme » (la boîte qui porte le fond), dans l'ordre de la ligne. */
const rangeeForme = (page: Page) => page.evaluate((sels) => sels.map((s) => {
  const e = document.querySelector<HTMLElement>(s)!;
  const boite = s === '#texte-gras' ? e.parentElement! : s === '#texte-couleur-hex' ? e.closest<HTMLElement>('.champ-couleur')! : s === '#texte-taille' ? e.closest<HTMLElement>('label')! : e;
  const r = boite.getBoundingClientRect();
  return { sel: s, x: r.left, droite: r.right, y: (r.top + r.bottom) / 2 };
}), [...COMMANDES_FORME]);

test('1. ligne « Forme » : un seul libellé ; taille, G I S, alignement et couleur dans cet ordre, sur une ligne dans un panneau large, à la ligne sans libellé dans un panneau étroit', async ({ page }) => {
  await page.setViewportSize({ width: 1900, height: 1000 });
  await open(page);
  const panneau = await deplierTexte(page);
  const large = await page.evaluate(() => innerWidth >= 960);
  const pas = (await tactile(page)) ? 44 : 36;
  // Libellés : Texte, Police, Forme ; ni « Taille » ni « Alignement » (ni « Style », ni « Couleur »).
  const libelles = (await panneau.locator('.reglage-lib:visible').allTextContents()).map((t) => t.trim());
  expect(libelles).toEqual(['Texte', 'Police', 'Forme']);
  for (const mot of ['Taille', 'Alignement', 'Style', 'Couleur']) await expect(panneau.getByText(mot, { exact: true })).toHaveCount(0);
  // Les commandes gardent un nom accessible et une infobulle.
  await expect(page.locator('#texte-taille')).toHaveAccessibleName('Taille du texte');
  expect(((await page.locator('#texte-taille').getAttribute('title')) ?? '').length, 'infobulle du champ de taille').toBeGreaterThan(0);
  for (const sel of ['#texte-gras', '#texte-alignement', '#texte-couleur-hex']) {
    const e = sel === '#texte-gras' ? page.locator(sel).locator('xpath=..') : page.locator(sel);
    expect(((await e.getAttribute('aria-label')) ?? '').trim().length, `${sel} : nom accessible`).toBeGreaterThan(0);
    expect(((await e.getAttribute('title')) ?? '').trim().length, `${sel} : infobulle`).toBeGreaterThan(0);
  }
  // Un seul rang de réglage pour les quatre commandes, sous le libellé « Forme ».
  const ligne = await page.evaluate((sels) => sels.map((s) => document.querySelector(s)!.closest('.reglage')?.querySelector('.reglage-lib')?.textContent?.trim()), [...COMMANDES_FORME]);
  expect(ligne, 'les quatre commandes sont dans la ligne « Forme »').toEqual(['Forme', 'Forme', 'Forme', 'Forme']);

  // Panneau étroit (souris) : retour à la ligne dans la colonne des commandes, sans libellé, au pas de 36 px (44 au toucher), dans l'ordre.
  if (large) {
    await page.setViewportSize({ width: 1440, height: 900 });
    await calme(page);
    const etroit = await rangeeForme(page);
    const rangs = [...new Set(etroit.map((c) => Math.round(c.y)))].sort((a, b) => a - b);
    expect(rangs.length, 'panneau étroit : la ligne passe à la ligne').toBeGreaterThanOrEqual(2);
    for (let i = 1; i < rangs.length; i += 1) expect(rangs[i]! - rangs[i - 1]!, `pas de ${pas} px entre deux rangées`).toBeCloseTo(pas, 0);
    for (let i = 1; i < etroit.length; i += 1) {
      const a = etroit[i - 1]!, b = etroit[i]!;
      expect(b.y > a.y + 4 || b.x >= a.droite, `${b.sel} après ${a.sel}`).toBe(true);
    }
    expect(await panneau.locator('.reglage-lib:visible').count(), 'aucun libellé de plus sur la rangée suivante').toBe(3);
    // Panneau large : séparateur déplacé jusqu'à environ 760 px.
    await page.setViewportSize({ width: 1900, height: 1000 });
    await calme(page);
    const sep = page.locator('#separateur');
    await sep.focus();
    for (let i = 0; i < 20 && (await panneau.evaluate((e) => e.getBoundingClientRect().width)) < 740; i += 1) await page.keyboard.press('ArrowRight');
    await calme(page);
    expect(await panneau.evaluate((e) => e.getBoundingClientRect().width), 'panneau d\'environ 760 px').toBeGreaterThanOrEqual(740);
  }
  const rangee = await rangeeForme(page);
  for (let i = 1; i < rangee.length; i += 1) {
    expect(Math.abs(rangee[i]!.y - rangee[0]!.y), `${rangee[i]!.sel} sur la même ligne que la taille`).toBeLessThanOrEqual(1);
    expect(rangee[i]!.x, `${rangee[i]!.sel} à droite de ${rangee[i - 1]!.sel}`).toBeGreaterThan(rangee[i - 1]!.droite);
    expect(rangee[i]!.x - rangee[i - 1]!.droite, 'écart de 8 px').toBeCloseTo(8, 0);
  }
});

// ---------------------------------------------------------------------------------------------------------------------
// 2. Poignées des séparateurs : la « Fente »

for (const echelle of [1, 2]) {
  test.describe(`échelle ${echelle}`, () => {
    test.use({ deviceScaleFactor: echelle });
    test(`2. séparateurs à l'échelle ${echelle} : la pilule de 33 x 5 est centrée sur le filet d'un pixel entier, qui s'arrête à 3 px d'elle`, async ({ page }) => {
      await page.setViewportSize({ width: 1440, height: 900 });
      await open(page);
      test.skip(!(await page.evaluate(() => innerWidth >= 960)), 'les séparateurs n\'existent pas en dessous de 960 px de large (iPad en portrait)');
      expect(await page.evaluate(() => devicePixelRatio)).toBe(echelle);
      for (const [id, vertical] of [['#separateur', true], ['#separateur-h', false]] as const) {
        const m = await page.locator(id).evaluate((hote) => {
          const h = hote.getBoundingClientRect();
          const p = hote.querySelector('span')!.getBoundingClientRect();
          const f = getComputedStyle(hote, '::after');
          const ps = getComputedStyle(hote.querySelector('span')!);
          return {
            hx: h.left, hy: h.top, pw: p.width, ph: p.height, px: p.left - h.left, py: p.top - h.top,
            fx: parseFloat(f.left), fy: parseFloat(f.top), fw: parseFloat(f.width), fh: parseFloat(f.height),
            halo: ps.boxShadow, fond: getComputedStyle(document.body).backgroundColor,
          };
        });
        const nom = vertical ? 'vertical' : 'horizontal';
        // Dimensions de la pilule.
        expect(m.pw, `${nom} : largeur de la pilule`).toBeCloseTo(vertical ? 5 : 33, 1);
        expect(m.ph, `${nom} : hauteur de la pilule`).toBeCloseTo(vertical ? 33 : 5, 1);
        // Le filet : 1 px, posé sur un pixel entier (dans le repère du séparateur).
        const epaisseur = vertical ? m.fw : m.fh;
        const debut = vertical ? m.fx : m.fy;
        expect(epaisseur, `${nom} : épaisseur du filet`).toBeCloseTo(1, 2);
        expect(Number.isInteger(debut), `${nom} : le filet commence à ${debut} px, un pixel entier`).toBe(true);
        // Centres confondus, sur l'axe de l'épaisseur, à 0,25 px près.
        const centreFilet = debut + epaisseur / 2;
        const centrePilule = (vertical ? m.px + m.pw / 2 : m.py + m.ph / 2);
        expect(Math.abs(centreFilet - centrePilule), `${nom} : centre du filet (${centreFilet}) et de la pilule (${centrePilule})`).toBeLessThanOrEqual(0.25);
        // La pilule tombe elle aussi sur des pixels entiers dans l'épaisseur, pour un bord net.
        expect(Number.isInteger(vertical ? m.px : m.py), `${nom} : la pilule commence sur un pixel entier`).toBe(true);
        // Filet interrompu : un liseré de 3 px de la couleur du fond autour de la pilule.
        expect(m.halo, `${nom} : liseré de 3 px`).toContain('0px 0px 0px 3px');
        expect(m.halo.replace(/\s*0px 0px 0px 3px.*/, '').trim(), `${nom} : liseré de la couleur du fond`).toBe(m.fond);
      }
      // Survol : la pilule passe en accent, le filet en accent à 50 %.
      const accent = await page.evaluate(() => {
        const a = document.createElement('div'); a.style.cssText = 'background: var(--accent); color: color-mix(in srgb, var(--accent) 50%, transparent)'; document.body.append(a);
        const s = getComputedStyle(a); const r = { pilule: s.backgroundColor, filet: s.color }; a.remove(); return r;
      });
      if (await page.evaluate(() => matchMedia('(hover: hover) and (pointer: fine)').matches)) {
        for (const id of ['#separateur', '#separateur-h']) {
          const b = (await page.locator(id).boundingBox())!;
          await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
          await calme(page);
          const c = await page.locator(id).evaluate((h) => ({ pilule: getComputedStyle(h.querySelector('span')!).backgroundColor, filet: getComputedStyle(h, '::after').backgroundColor }));
          expect(c.pilule, `${id} survolé : pilule en accent`).toBe(accent.pilule);
          expect(c.filet, `${id} survolé : filet en accent à 50 %`).toBe(accent.filet);
        }
      }
    });
  });
}

// ---------------------------------------------------------------------------------------------------------------------
// 3. Cadre du calque choisi

test('3. rang choisi : filet intérieur de 1,5 px, même couleur qu\'avant', async ({ page }) => {
  await open(page);
  const rang = rangDe(page, 'calque-text');
  await rang.locator('.calque-bouton').click();
  await expect(rang).toHaveAttribute('aria-current', 'true');
  await calme(page);
  const attendu = await page.evaluate(() => {
    const a = document.createElement('div'); a.style.boxShadow = 'inset 0 0 0 1.5px color-mix(in srgb, var(--accent) 50%, transparent)'; document.body.append(a);
    const v = getComputedStyle(a).boxShadow; a.remove(); return v;
  });
  const reel = await rang.evaluate((e) => getComputedStyle(e).boxShadow);
  expect(reel).toBe(attendu);
  expect(reel).toContain('1.5px');
});

// ---------------------------------------------------------------------------------------------------------------------
// 4. Arrondi doux des commandes

test('4. arrondi doux : rayon = 0,28 x hauteur (8 à 28 px, 10 à 36, 12 à 44), segments concentriques, bascules en pilule', async ({ page }) => {
  await open(page);
  const coarse = await tactile(page);
  await deplierTexte(page);
  const mesure = (sel: string) => page.locator(sel).first().evaluate((e) => {
    const r = e.getBoundingClientRect();
    const c = getComputedStyle(e);
    return { h: r.height, rayons: (['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'] as const).map((k) => parseFloat(c[`border${k}Radius` as 'borderTopLeftRadius'])) };
  });
  const compact = coarse ? 36 : 28;
  const normal = coarse ? 44 : 36;
  const douxDe = (h: number) => Math.round(0.28 * h);
  const attendus: Array<[string, string, number]> = [
    ['bouton compact', '#outil-supprimer', compact],
    ['menu déroulant', '#texte-police-bouton', compact],
    ['champ', '#texte-taille', compact],
    ['groupe', '#texte-alignement', compact],
    ['champ couleur', '.champ-couleur', compact],
    ['bouton On du mixeur', '#muet-mic', compact],
    ['Démarrer le direct', '#direct', normal],
  ];
  for (const [nom, sel, h] of attendus) {
    const m = await mesure(sel);
    expect(m.h, `${nom} : hauteur`).toBeCloseTo(h, 0);
    for (const r of m.rayons) expect(r, `${nom} : rayon`).toBeCloseTo(douxDe(h), 0);
  }
  if (!coarse) {
    // Valeurs littérales de la spec à la souris.
    expect((await mesure('#outil-supprimer')).rayons[0]).toBeCloseTo(8, 0);
    expect((await mesure('#direct')).rayons[0]).toBeCloseTo(10, 0);
  } else {
    expect((await mesure('#direct')).rayons[0], 'un bouton de 44 px au toucher').toBeCloseTo(12, 0);
  }
  // Segments : concentriques au groupe (rayon du groupe moins l'écart de 2 px), soit 6 à la souris.
  const groupe = (await mesure('#texte-alignement')).rayons[0]!;
  for (const sel of ['#texte-gras', '#texte-alignement [data-align="center"]']) {
    const s = await mesure(sel);
    for (const r of s.rayons) expect(r, `segment ${sel}`).toBeCloseTo(groupe - 2, 0);
  }
  if (!coarse) expect((await mesure('#texte-gras')).rayons[0]).toBeCloseTo(6, 0);
  // Une bascule reste en pilule.
  const b = await mesure('.calque-ligne .interrupteur-piste');
  for (const r of b.rayons) expect(Math.min(r, b.h / 2), 'bascule : pilule').toBeCloseTo(b.h / 2, 0);
  // Les rangs gardent 10.
  expect((await mesure('#calques > li.calque-text')).rayons[0], 'un rang garde 10 px').toBeCloseTo(10, 0);
});
