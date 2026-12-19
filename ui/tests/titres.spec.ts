// Les titres de section défilent avec leurs rangs (spec du 19 décembre 2026 « titres qui défilent » : trois tests).
// Fenêtre principale à la souris (1440 x 900) et au toucher (iPad). L'API est simulée par `mockApi`.
import { expect, test, type Page } from '@playwright/test';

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

async function open(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

const calme = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
  });

/** Déplie le calque Texte, puis fait défiler la liste jusqu'en bas. */
async function deplierEtDefiler(page: Page, cible: 'bas' | number): Promise<void> {
  if ((await page.locator('#calques > li.calque-text[data-ouvert="true"]').count()) === 0) await page.locator('#calques > li.calque-text .calque-bouton').first().click();
  await expect(page.locator('#calques > li.calque-text[data-ouvert="true"] > .calque-panneau')).toBeVisible();
  await calme(page);
  await page.locator('#calques').evaluate((l, c) => { l.scrollTop = c === 'bas' ? l.scrollHeight : c; }, cible);
  await calme(page);
}

const haut = (page: Page, sel: string): Promise<number> => page.locator(sel).first().evaluate((e) => e.getBoundingClientRect().top);

test('1. après un défilement de la liste, « Toutes les scènes » se déplace de la même distance que le rang Tchat', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await page.locator('#calques > li.calque-text .calque-bouton').first().click();
  await expect(page.locator('#calques > li.calque-text[data-ouvert="true"] > .calque-panneau')).toBeVisible();
  await calme(page);
  const avant = { titre: await haut(page, '#communs-titre'), tchat: await haut(page, '#calques > li.calque-tchat') };
  // Le dépliage a déjà fait défiler la liste jusqu'au panneau : on la défile de nouveau, vers le haut puis jusqu'à une autre position.
  const scroll = await page.locator('#calques').evaluate((l) => { const d = l.scrollTop; l.scrollTop = Math.max(0, d - 30); return l.scrollTop - d; });
  expect(scroll, 'la liste défile').not.toBe(0);
  await calme(page);
  const apres = { titre: await haut(page, '#communs-titre'), tchat: await haut(page, '#calques > li.calque-tchat') };
  expect(apres.tchat - avant.tchat, 'Tchat a défilé').toBeCloseTo(-scroll, 0);
  expect(apres.titre - avant.titre, 'le titre a défilé de la même distance que Tchat').toBeCloseTo(apres.tchat - avant.tchat, 0);
});

test('2. à 1440 x 900, Texte déplié et liste défilée : aucun rang sous « Toutes les scènes »', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  // Plusieurs positions de défilement, jusqu'en bas.
  for (const cible of [0, 20, 45, 70, 'bas'] as const) {
    await deplierEtDefiler(page, cible);
    const m = await page.evaluate(() => {
      const liste = document.querySelector<HTMLElement>('#calques')!;
      const lr = liste.getBoundingClientRect();
      const titre = document.querySelector<HTMLElement>('#communs-titre')!.getBoundingClientRect();
      const visible = (r: DOMRect) => r.bottom > lr.top + 0.5 && r.top < lr.bottom - 0.5;
      const rangs = [...liste.querySelectorAll<HTMLElement>(':scope > li.calque')].map((e) => ({ nom: e.className, r: e.getBoundingClientRect() }));
      return {
        titreVisible: visible(titre),
        chevauche: rangs.filter((x) => x.r.bottom > titre.top + 0.5 && x.r.top < titre.bottom - 0.5).map((x) => x.nom),
        titreHorsListe: titre.bottom <= lr.top + 0.5 || titre.top >= lr.bottom - 0.5,
        titreHorsFlux: !liste.contains(document.querySelector('#communs-titre')),
      };
    });
    expect(m.titreHorsFlux, 'le titre est dans la liste qui défile').toBe(false);
    expect(m.chevauche, 'aucun rang ne passe sous le titre').toEqual([]);
    // Le titre et son premier rang sortent ensemble : s'il est encore visible, Tchat l'est aussi (il le suit de 4 px).
    const tchatVisible = await page.evaluate(() => {
      const lr = document.querySelector('#calques')!.getBoundingClientRect();
      const r = document.querySelector('#calques > li.calque-tchat')!.getBoundingClientRect();
      return r.bottom > lr.top + 0.5 && r.top < lr.bottom - 0.5;
    });
    if (m.titreVisible) expect(tchatVisible, 'titre visible : son premier rang aussi').toBe(true);
    if (cible === 'bas') expect(m.titreVisible || m.titreHorsListe, 'titre visible, ou sorti de la liste').toBe(true);
  }
});

test('3. les deux titres de la liste ont le même élément, la même abscisse et le même style', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  const lire = (id: string) => page.locator(id).evaluate((h) => {
    const p = h.parentElement!;
    const c = getComputedStyle(h);
    const cp = getComputedStyle(p);
    return {
      balise: h.tagName, parent: p.tagName, classes: p.className, classeH: h.className,
      dansListe: p.parentElement?.id,
      x: h.getBoundingClientRect().left, taille: c.fontSize, graisse: c.fontWeight, couleur: c.color, casse: c.textTransform, espace: c.letterSpacing,
      margeBas: cp.marginBottom, margeHaut: cp.marginTop, padding: cp.padding,
    };
  });
  const a = await lire('#communs-titre');
  const b = await lire('#calques-titre');
  expect(a.balise).toBe('H3');
  expect(a.parent).toBe('LI');
  expect(a.dansListe).toBe('calques');
  const { margeHaut: _a, ...resteA } = a;
  const { margeHaut: _b, ...resteB } = b;
  expect(resteA).toEqual(resteB);
});
