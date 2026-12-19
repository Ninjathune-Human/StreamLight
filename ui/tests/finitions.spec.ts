// Finitions de la charte : avertissement jamais masqué, vrai titre « Calques », curseurs à libellé à gauche, code couleur en majuscules
// (spec du 19 décembre 2026 « finitions de la charte », section 6 : six tests, dont le cinquième vit dans charte.spec.ts).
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

const rangDe = (page: Page, classe: string) => page.locator(`#calques > li.${classe}`).first();

/** Attend la fin des transitions avant de mesurer. */
const calme = (page: Page): Promise<void> =>
  page.evaluate(async () => {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
  });

const boite = (l: Locator) => l.evaluate((e) => { const r = e.getBoundingClientRect(); return { x: r.left, droite: r.right, haut: r.top, bas: r.bottom, w: r.width, h: r.height, milieu: (r.top + r.bottom) / 2 }; });

// ---------------------------------------------------------------------------------------------------------------------
// 1. Un avertissement ne disparaît jamais

test('1. avertissement : « Reconnexion requise » garde son point à 1440 px (texte entier ou en infobulle et dans le nom accessible), et se lit en entier dans un panneau large', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page, '?alerte=reconnexion');
  await calme(page);
  const rang = rangDe(page, 'calque-alerte');
  const detail = rang.locator('.calque-ligne > .calque-detail');
  const lire = () => detail.evaluate((d) => {
    const point = d.querySelector('.calque-point');
    const texte = d.querySelector<HTMLElement>('.calque-resume-texte');
    const dr = d.getBoundingClientRect();
    const pr = point?.getBoundingClientRect();
    const tr = texte?.getBoundingClientRect();
    const c = getComputedStyle(d);
    return {
      pointVisible: !!point && !!pr && pr.width > 0 && pr.height > 0 && point.checkVisibility({ visibilityProperty: true }) && pr.right <= dr.right + 0.5 && pr.left >= dr.left - 0.5,
      detailVisible: c.visibility !== 'hidden' && c.display !== 'none' && dr.width > 0,
      texteVisible: !!texte && !!tr && tr.width > 0 && texte.checkVisibility({ visibilityProperty: true }),
      texteEntier: !!texte && !!tr && tr.width > 0 && d.scrollWidth <= d.clientWidth + 0.5,
      infobulle: (d as HTMLElement).title,
    };
  });
  const etroit = await lire();
  expect(etroit.detailVisible, 'le résumé de l\'Alerte n\'est jamais masqué').toBe(true);
  expect(etroit.pointVisible, 'le point d\'état est visible').toBe(true);
  if (!etroit.texteEntier) {
    // Réduit à son point : le texte passe en infobulle et reste dans le nom accessible du rang.
    expect(etroit.infobulle).toBe('Reconnexion requise');
    await expect(rang.locator('.calque-bouton')).toHaveAccessibleName(/reconnexion requise/i);
  }
  // Un panneau large : le texte est visible en entier, à côté de son point.
  await page.setViewportSize({ width: 2200, height: 1100 });
  await calme(page);
  const large = await lire();
  expect(large.pointVisible, 'panneau large : le point est visible').toBe(true);
  expect(large.texteVisible && large.texteEntier, 'panneau large : le texte est visible en entier').toBe(true);
  await expect(detail).toHaveText('Reconnexion requise');
});

// ---------------------------------------------------------------------------------------------------------------------
// 2. Les trois titres de section sont du même niveau

test('2. titres de section : même abscisse, même taille, même graisse, aucun dans un rang, mêmes écarts avec leur liste et avec la section précédente', async ({ page }) => {
  await open(page);
  await calme(page);
  const titres = page.locator('.calques-zone h3');
  await expect(titres).toHaveCount(4);
  expect((await titres.allTextContents()).map((t) => t.trim())).toEqual(['Toutes les scènes', 'Calques', 'Scène', 'Raccourci']);
  const m = await titres.evaluateAll((hs) => hs.map((h) => {
    const c = getComputedStyle(h);
    const r = h.getBoundingClientRect();
    return { x: r.left, taille: c.fontSize, graisse: c.fontWeight, famille: c.fontFamily, etirement: c.fontStretch, dansRang: h.closest('li.calque') !== null, haut: r.top, bas: r.bottom };
  }));
  for (const t of m) {
    expect(t.dansRang, 'aucun titre n\'est descendant d\'un rang').toBe(false);
    expect(t.x, 'même abscisse').toBeCloseTo(m[0]!.x, 1);
    expect(t.taille).toBe(m[0]!.taille);
    expect(t.graisse).toBe(m[0]!.graisse);
    expect(t.famille).toBe(m[0]!.famille);
    expect(t.etirement).toBe(m[0]!.etirement);
  }
  // Écart entre un titre et le premier élément de sa liste : le même pour les trois sections.
  const hautDe = (sel: string) => page.locator(sel).first().evaluate((e) => e.getBoundingClientRect().top);
  const bas = (sel: string) => page.locator(sel).first().evaluate((e) => e.getBoundingClientRect().bottom);
  const liste = [await hautDe('#calques > li.calque-tchat'), await hautDe('#calques > li.calque-item'), await hautDe('#scene-reglages .scene-reglage')];
  const apres = liste.map((y, i) => y - m[i]!.bas);
  expect(apres[1]!, 'titre « Calques » : écart avec sa liste').toBeCloseTo(apres[0]!, 0);
  expect(apres[2]!, 'titre « Scène » : écart avec sa liste').toBeCloseTo(apres[0]!, 0);
  // Écart entre la section précédente et le titre : « Calques » après l'Alerte, « Scène » après le bouton « Ajouter un calque ».
  const avant = [m[1]!.haut - (await bas('#calques > li.calque-alerte')), m[2]!.haut - (await bas('#ajouter-bouton'))];
  expect(avant[1]!, 'titre « Scène » : écart avec la section précédente').toBeCloseTo(avant[0]!, 0);
  // Plus aucune marge réservée dans un rang : la hauteur du rang Alerte est celle d'un rang.
  const hAlerte = (await boite(rangDe(page, 'calque-alerte'))).h;
  const hTchat = (await boite(rangDe(page, 'calque-tchat'))).h;
  expect(hAlerte, 'le rang Alerte ne réserve aucune place pour un titre').toBeCloseTo(hTchat, 0);
  expect(await rangDe(page, 'calque-alerte').evaluate((e) => getComputedStyle(e).marginBottom)).toBe('0px');
});

// ---------------------------------------------------------------------------------------------------------------------
// 3. Curseurs du volet Vidéo

test('3. volet Vidéo : libellé, curseur et valeur sur une ligne ; colonnes communes aux quatre curseurs, valeurs alignées à droite, même centre vertical', async ({ page }) => {
  await open(page);
  await expect(page.locator('#image-panneau')).toBeVisible();
  await calme(page);
  const lignes = page.locator('#image-panneau .image-ligne');
  await expect(lignes).toHaveCount(4);
  const mesures = [];
  for (const l of await lignes.all()) {
    mesures.push({
      libelle: await boite(l.locator('label')),
      curseur: await boite(l.locator('input[type="range"]')),
      valeur: await boite(l.locator('output')),
      alignement: await l.locator('output').evaluate((o) => getComputedStyle(o).textAlign),
      chiffres: await l.locator('output').evaluate((o) => getComputedStyle(o).fontVariantNumeric),
    });
  }
  const [premier] = mesures;
  for (const [i, m] of mesures.entries()) {
    expect(m.libelle.x, `ligne ${i} : libellés à la même abscisse`).toBeCloseTo(premier!.libelle.x, 1);
    expect(m.curseur.x, `ligne ${i} : curseurs à la même abscisse`).toBeCloseTo(premier!.curseur.x, 1);
    expect(m.curseur.w, `ligne ${i} : curseurs de même largeur`).toBeCloseTo(premier!.curseur.w, 1);
    expect(m.valeur.droite, `ligne ${i} : valeurs alignées à droite`).toBeCloseTo(premier!.valeur.droite, 1);
    expect(['right', 'end'], `ligne ${i} : texte de la valeur à droite`).toContain(m.alignement);
    expect(m.chiffres, `ligne ${i} : chiffres tabulaires`).toContain('tabular-nums');
    // Une seule ligne : libellé à gauche du curseur, lui-même à gauche de la valeur.
    expect(m.libelle.droite, `ligne ${i} : le libellé finit avant le curseur`).toBeLessThanOrEqual(m.curseur.x + 0.5);
    expect(m.curseur.droite, `ligne ${i} : le curseur finit avant la valeur`).toBeLessThanOrEqual(m.valeur.x + 0.5);
    expect(Math.abs(m.libelle.milieu - m.curseur.milieu), `ligne ${i} : libellé et curseur au même centre`).toBeLessThanOrEqual(1);
    expect(Math.abs(m.valeur.milieu - m.curseur.milieu), `ligne ${i} : valeur et curseur au même centre`).toBeLessThanOrEqual(1);
  }
  // Pas de 36 px entre les lignes (28 + 8), et « Réinitialiser » reste dessous.
  for (let i = 1; i < mesures.length; i += 1) expect(mesures[i]!.curseur.milieu - mesures[i - 1]!.curseur.milieu, 'pas entre deux lignes').toBeCloseTo((await page.evaluate(() => matchMedia('(pointer: coarse)').matches)) ? 44 : 36, 0);
  const reinit = await boite(page.locator('#image-reinit'));
  expect(reinit.haut).toBeGreaterThanOrEqual(mesures.at(-1)!.valeur.bas - 8);
  // La colonne des libellés a la largeur du plus long : « Balance des blancs » tient sans être coupée.
  for (const l of await lignes.all()) expect(await l.locator('label').evaluate((e) => e.scrollWidth <= e.clientWidth + 0.5)).toBe(true);
  // Mêmes identifiants et mêmes noms accessibles.
  for (const [cle, nom] of [['brightness', 'Luminosité'], ['contrast', 'Contraste'], ['warmth', 'Balance des blancs'], ['tint', 'Teinte']] as const) {
    await expect(page.locator(`#image-${cle}`)).toHaveAccessibleName(nom);
  }
});

// ---------------------------------------------------------------------------------------------------------------------
// 4. Curseur du panneau du Tchat

test('4. panneau du Tchat : « Taille » dans la colonne des libellés, curseur et valeur sur la même ligne', async ({ page }) => {
  await open(page, '?tchat=1');
  await rangDe(page, 'calque-tchat').locator('.calque-bouton').click();
  const panneau = rangDe(page, 'calque-tchat').locator('.calque-panneau');
  await expect(panneau).toBeVisible();
  await calme(page);
  const ligne = panneau.locator('.image-ligne');
  await expect(ligne).toHaveCount(1);
  await expect(ligne.locator('label')).toHaveText('Taille');
  await expect(ligne.locator('output')).toHaveText('100 %');
  await expect(page.locator('#tchat-taille')).toHaveAccessibleName('Taille du texte');
  const p = await panneau.evaluate((e) => { const r = e.getBoundingClientRect(); const c = getComputedStyle(e); return { gauche: r.left + parseFloat(c.paddingLeft), droite: e.querySelector('.image-panneau')!.getBoundingClientRect().right }; });
  const l = await boite(ligne.locator('label'));
  const c = await boite(page.locator('#tchat-taille'));
  const o = await boite(ligne.locator('output'));
  expect(l.x, 'le libellé commence la colonne des libellés').toBeCloseTo(p.gauche, 0);
  expect(c.x, 'le curseur commence après la colonne de 88 px et son écart de 8 px').toBeGreaterThanOrEqual(p.gauche + 88 + 8 - 0.5);
  expect(c.x, 'le curseur suit la colonne des libellés de près').toBeLessThanOrEqual(p.gauche + 88 + 8 + 0.5);
  expect(c.droite).toBeLessThanOrEqual(o.x + 0.5);
  expect(o.droite, 'la valeur finit au bord droit de la ligne').toBeCloseTo(p.droite, 0);
  expect(Math.abs(l.milieu - c.milieu), 'libellé et curseur au même centre').toBeLessThanOrEqual(1);
  expect(Math.abs(o.milieu - c.milieu), 'valeur et curseur au même centre').toBeLessThanOrEqual(1);
});

// ---------------------------------------------------------------------------------------------------------------------
// 6. Code couleur en majuscules

test('6. code couleur : affiché en majuscules (#F2EFE9 par défaut), saisie en minuscules affichée en majuscules', async ({ page }) => {
  await open(page);
  await rangDe(page, 'calque-text').locator('.calque-bouton').click();
  const hex = page.locator('#texte-couleur-hex');
  await expect(hex).toBeVisible();
  await expect(hex).toHaveValue('#F2EFE9');
  await hex.fill('#ff8800');
  await hex.press('Enter');
  await expect(hex).toHaveValue('#FF8800');
  await hex.fill('0a1b2c');
  await hex.press('Enter');
  await expect(hex).toHaveValue('#0A1B2C');
  await hex.fill('#abc');
  await hex.press('Enter');
  await expect(hex).toHaveValue('#AABBCC');
});
