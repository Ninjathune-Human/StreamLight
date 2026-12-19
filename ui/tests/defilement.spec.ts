// « Scène » et « Raccourci » défilent avec la liste, guillemets insécables (spec du 19 décembre 2026, scene-et-raccourci-defilent).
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

async function open(page: Page, taille?: { width: number; height: number }): Promise<void> {
  if (taille) await page.setViewportSize(taille);
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

const calme = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
  });

const haut = (page: Page, sel: string): Promise<number> => page.locator(sel).first().evaluate((e) => e.getBoundingClientRect().top);

test('1. à 1440 x 900, les trois calques de « Démarrage » et « Ajouter un calque » sont entièrement visibles sans défiler', async ({ page }) => {
  await open(page, { width: 1440, height: 900 });
  await expect(page.locator('#calques > li.calque-item')).toHaveCount(3);
  const m = await page.evaluate(() => {
    const liste = document.querySelector<HTMLElement>('#calques')!;
    const lr = liste.getBoundingClientRect();
    const dedans = (e: Element) => {
      const r = e.getBoundingClientRect();
      return r.top >= lr.top - 0.5 && r.bottom <= lr.bottom + 0.5;
    };
    return {
      defilement: liste.scrollTop,
      rangs: [...liste.querySelectorAll('.calque-item')].map(dedans),
      ajouter: dedans(document.querySelector('#ajouter-bouton')!),
    };
  });
  expect(m.defilement).toBe(0);
  expect(m.rangs).toEqual([true, true, true]);
  expect(m.ajouter, '« Ajouter un calque » entièrement visible').toBe(true);
});

test('2. un seul conteneur défile : « Touche » et « Toutes les scènes » s\'atteignent, « Scène » suit la liste pixel pour pixel', async ({ page }) => {
  await open(page, { width: 1440, height: 640 });
  const liste = page.locator('#calques');
  expect(await liste.evaluate((l) => l.scrollHeight > l.clientHeight), 'la zone déborde : elle défile').toBe(true);
  // En haut : « Toutes les scènes » visible, pas de fondu haut.
  await liste.evaluate((l) => { l.scrollTop = 0; });
  await calme(page);
  await expect(liste).toHaveAttribute('data-fondu-haut', 'false');
  await expect(liste).toHaveAttribute('data-fondu-bas', 'true');
  const vu = (sel: string) => page.evaluate((s) => {
    const lr = document.querySelector('#calques')!.getBoundingClientRect();
    const r = document.querySelector(s)!.getBoundingClientRect();
    return r.top >= lr.top - 0.5 && r.bottom <= lr.bottom + 0.5;
  }, sel);
  expect(await vu('#communs-titre')).toBe(true);
  // Le titre « Scène » et la ligne Tchat se déplacent du même nombre de pixels.
  const avant = { scene: await haut(page, '#scene-titre'), tchat: await haut(page, '#calques > li.calque-tchat') };
  await liste.evaluate((l) => { l.scrollTop = 40; });
  await calme(page);
  const apres = { scene: await haut(page, '#scene-titre'), tchat: await haut(page, '#calques > li.calque-tchat') };
  expect(avant.tchat - apres.tchat, 'la liste a défilé').toBeGreaterThan(0);
  expect(apres.scene - avant.scene).toBeCloseTo(apres.tchat - avant.tchat, 0);
  // En bas : « Touche » entièrement visible, pas de fondu bas.
  await liste.evaluate((l) => { l.scrollTop = l.scrollHeight; });
  await calme(page);
  await expect(liste).toHaveAttribute('data-fondu-bas', 'false');
  await expect(liste).toHaveAttribute('data-fondu-haut', 'true');
  expect(await vu('#raccourci-bouton'), '« Touche » visible').toBe(true);
  expect(await vu('#raccourci-titre')).toBe(true);
  // Rien d'autre ne défile : la page et la zone englobante restent en place.
  const autres = await page.evaluate(() => {
    const z = document.querySelector<HTMLElement>('.calques-zone')!;
    return { zone: z.scrollTop, page: document.scrollingElement!.scrollTop, debordeZone: z.scrollHeight > z.clientHeight + 1 };
  });
  expect(autres).toEqual({ zone: 0, page: 0, debordeZone: false });
});

test('3. aucune section n\'est un conteneur qui défile', async ({ page }) => {
  await open(page, { width: 1440, height: 900 });
  const fautifs = await page.evaluate(() => {
    const out: string[] = [];
    for (const racine of ['#ajouter', '#scene-reglages', '#raccourci-section']) {
      const r = document.querySelector(racine)!;
      for (const e of [r, ...r.querySelectorAll('div, section, p, li, label, span')]) {
        const o = getComputedStyle(e).overflowY;
        if (o === 'auto' || o === 'scroll') out.push(`${racine} ${e.tagName}.${e.className}: ${o}`);
      }
    }
    return out;
  });
  expect(fautifs).toEqual([]);
  // Les trois blocs sont les derniers éléments de la liste qui défile, dans l'ordre.
  const fin = await page.evaluate(() => [...document.querySelectorAll('#calques > li')].slice(-3).map((e) => e.id));
  expect(fin).toEqual(['ajouter', 'scene-reglages', 'raccourci-section']);
});

test('4. glisser un calque vers le bas de la zone le met en dernier calque, jamais après « Ajouter » ni dans les sections', async ({ page }) => {
  await open(page, { width: 1440, height: 900 });
  const noms = () => page.locator('#calques > li.calque-item .calque-nom').allTextContents();
  const avant = await noms();
  expect(avant).toHaveLength(3);
  const p = await page.locator('#calques > li.calque-item .calque-poignee').first().boundingBox();
  const bas = await page.locator('#raccourci-bouton').boundingBox();
  expect(p && bas).toBeTruthy();
  await page.mouse.move(p!.x + p!.width / 2, p!.y + p!.height / 2);
  await page.mouse.down();
  for (let k = 1; k <= 12; k += 1) await page.mouse.move(p!.x + p!.width / 2, p!.y + p!.height / 2 + ((bas!.y + bas!.height - p!.y) * k) / 12);
  await page.mouse.up();
  await expect.poll(noms).toEqual([avant[1], avant[2], avant[0]]);
  const fin = await page.evaluate(() => [...document.querySelectorAll('#calques > li')].slice(-3).map((e) => e.id));
  expect(fin).toEqual(['ajouter', 'scene-reglages', 'raccourci-section']);
  // Les flèches des poignées n'enjambent pas non plus ces blocs.
  const derniere = page.locator('#calques > li.calque-item .calque-poignee').last();
  await derniere.focus();
  await page.keyboard.press('ArrowDown');
  await expect.poll(noms).toEqual([avant[1], avant[2], avant[0]]);
  expect(await page.evaluate(() => [...document.querySelectorAll('#calques > li')].slice(-3).map((e) => e.id))).toEqual(['ajouter', 'scene-reglages', 'raccourci-section']);
});

test('5. le refus « sert déjà à » garde des espaces insécables, le guillemet ouvrant reste avec le nom', async ({ page }) => {
  await open(page, { width: 1440, height: 900 });
  const champ = page.locator('#raccourci-bouton');
  const saisir = async (combinaison: string) => {
    await champ.click();
    await expect(champ).toHaveAttribute('data-saisie', 'true');
    await page.keyboard.press(combinaison);
    await expect(champ).not.toHaveAttribute('data-saisie', 'true');
  };
  await page.locator('#scenes .scene-btn[data-scene="Démarrage"]').click();
  await saisir('Control+Alt+Digit1');
  await page.locator('#scenes .scene-btn[data-scene="Pause"]').click();
  await saisir('Control+Alt+Digit1');
  const etat = page.locator('#raccourci-etat');
  await expect(etat).toBeVisible();
  const texte = (await etat.textContent()) ?? '';
  expect(texte).toContain('«\u00a0Démarrage\u00a0»');
  // Le guillemet ouvrant et la première lettre du nom sont sur la même ligne, comme le nom et le guillemet fermant.
  const lignes = await etat.evaluate((e) => {
    const noeud = e.querySelector('span')!.lastChild!;
    const t = noeud.textContent!;
    const i = t.indexOf('«');
    const top = (a: number) => { const r = document.createRange(); r.setStart(noeud, a); r.setEnd(noeud, a + 1); return Math.round(r.getBoundingClientRect().top); };
    return { ouvrant: top(i), nom: top(i + 2), fermant: top(t.indexOf('»')) };
  });
  expect(lignes.ouvrant).toBe(lignes.nom);
  expect(lignes.fermant).toBe(lignes.nom);
});
