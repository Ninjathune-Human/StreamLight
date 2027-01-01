// Disposition de l'écran principal (lot du 2026-12-18) : bande des scènes sous le Résultat, séparateur Plan / réglages,
// minuteur dans le bandeau ON AIR, espace entre Audio et Vidéo, curseur Teinte. L'API est simulée par `mockApi`.
import { expect, test, type Locator, type Page } from '@playwright/test';

type Pointer = 'touch' | 'pen' | 'mouse';
interface Box { x: number; y: number; width: number; height: number }
interface Call { cmd: string; args: any }

let consoleErrors: string[];
test.beforeEach(({ page }) => {
  consoleErrors = [];
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text());
  });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
});
test.afterEach(() => {
  expect(consoleErrors, 'erreurs de console').toEqual([]);
});

const PC = { width: 1280, height: 800 };
const LARGE = { width: 2560, height: 1080 };

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const docBox = (l: Locator): Promise<Box> =>
  l.evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height };
  });
const centre = (b: Box) => ({ x: b.x + b.width / 2, y: b.y + b.height / 2 });
const calls = (page: Page, cmd: string): Promise<Call[]> =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: Call[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);
const dernierReglage = async (page: Page) => (await calls(page, 'set_webcam_image')).at(-1)?.args;
const curseur = (page: Page, nom: string) => page.locator('#image-panneau').getByRole('slider', { name: nom });

/** Session de pointeur : événements réels (souris, tactile et stylet via CDP). */
async function pointer(page: Page, type: Pointer) {
  const cdp = type === 'mouse' ? null : await page.context().newCDPSession(page);
  let last = { x: 0, y: 0 };
  return {
    async down(x: number, y: number) {
      last = { x, y };
      if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      else if (type === 'pen') {
        await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, pointerType: 'pen' });
        await cdp!.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'pen' });
      } else {
        await page.mouse.move(x, y);
        await page.mouse.down();
      }
    },
    async move(x: number, y: number, steps = 6) {
      const from = last;
      for (let i = 1; i <= steps; i++) {
        const px = from.x + ((x - from.x) * i) / steps;
        const py = from.y + ((y - from.y) * i) / steps;
        if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: px, y: py }] });
        else if (type === 'pen') await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: px, y: py, button: 'left', buttons: 1, pointerType: 'pen' });
        else await page.mouse.move(px, py);
      }
      last = { x, y };
    },
    async up() {
      if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      else if (type === 'pen') await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: last.x, y: last.y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'pen' });
      else await page.mouse.up();
    },
    async detach() {
      await cdp?.detach();
    },
  };
}


// ---- 1. Bande des scènes sous le Résultat ----------------------------------------------------------------------------

for (const vp of [PC, LARGE, { width: 820, height: 1180 }]) {
  test(`bande des scènes ${vp.width} x ${vp.height} : dans la colonne du Résultat, sous sa ligne d'état, sur sa largeur`, async ({ page }) => {
    await page.setViewportSize(vp);
    await open(page);
    const nav = await docBox(page.locator('#scenes'));
    const flux = await docBox(page.locator('#flux'));
    const res = await docBox(page.locator('#vue-resultat'));
    expect(await page.locator('#scenes').evaluate((e) => e.parentElement!.id), 'enfant de la vue Résultat').toBe('vue-resultat');
    expect(nav.y, 'sous la ligne d\'état').toBeGreaterThanOrEqual(flux.y + flux.height - 9);
    expect(nav.x).toBeGreaterThanOrEqual(res.x - 1);
    expect(nav.x + nav.width).toBeLessThanOrEqual(res.x + res.width + 1);
    expect(nav.width, 'sur la largeur de la colonne').toBeGreaterThan(res.width - 2 * 30);
    if (vp.width >= 960) {
      const win = await page.evaluate(() => window.innerHeight);
      const plan = await docBox(page.locator('#vue-plan'));
      // Le bas de la colonne de gauche n'est plus pris par la bande : le Plan et les réglages vont jusqu'en bas.
      expect(plan.y + plan.height).toBeGreaterThanOrEqual(win - 2);
      expect(plan.x + plan.width, 'la bande n\'est pas sous le Plan').toBeLessThanOrEqual(nav.x);
    }
    // Six vignettes gardent leur taille d'origine (moins de 176 px : elles défilent, elles ne rétrécissent pas).
    const l = await page.locator('#scenes .scene-btn').evaluateAll((els) => els.map((e) => e.getBoundingClientRect().width));
    for (const w of l) expect(w).toBeGreaterThanOrEqual(167.9);
    expect(await page.locator('#scenes').evaluate((e) => getComputedStyle(e).overflowX)).toBe('auto');
  });
}

test('bande des scènes : une scène se choisit toujours (clic et clavier), à la même place avant et pendant un direct', async ({ page }) => {
  await page.setViewportSize(PC);
  await open(page);
  const avant = await docBox(page.locator('#scenes'));
  await page.locator('#scenes .scene-btn[data-scene="Pause"]').click();
  await expect(page.locator('#scenes .scene-btn[data-scene="Pause"]')).toHaveAttribute('aria-pressed', 'true');
  await page.locator('#direct').click();
  await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  expect(await docBox(page.locator('#scenes'))).toEqual(avant);
});

// ---- 2. Séparateur horizontal Plan / réglages ------------------------------------------------------------------------

const hauteurs = async (page: Page) => {
  const plan = await docBox(page.locator('#scene-zone'));
  const calques = await docBox(page.locator('.calques-zone'));
  return { plan: plan.height, calques: calques.height, calquesY: calques.y };
};

test('séparateur Plan / réglages : un bouton entre la vue Plan et les calques, avec son libellé, au même style que le séparateur vertical', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await open(page);
  const sep = page.locator('#separateur-h');
  expect(await sep.evaluate((e) => e.tagName)).toBe('BUTTON');
  await expect(sep).toHaveAttribute('aria-label', /Redimensionner le plan et les réglages de la scène/);
  const s = await docBox(sep);
  const zone = await docBox(page.locator('#scene-zone'));
  const calques = await docBox(page.locator('.calques-zone'));
  expect(Math.abs(s.y - (zone.y + zone.height))).toBeLessThanOrEqual(1);
  expect(Math.abs(calques.y - (s.y + s.height))).toBeLessThanOrEqual(1);
  const v = await docBox(page.locator('#separateur'));
  expect(Math.abs(s.height - v.width), 'même épaisseur visible que le séparateur vertical').toBeLessThanOrEqual(0.5);
  const z = await sep.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { h: parseFloat(b.height), ta: getComputedStyle(e).touchAction, cur: getComputedStyle(e).cursor };
  });
  expect(z.h, 'zone de toucher de 44 px').toBeGreaterThanOrEqual(43.9);
  expect(z.ta).toBe('none');
  expect(z.cur).toBe('row-resize');
  // La vue Plan garde le rapport d'image du canevas.
  const cadre = await docBox(page.locator('#cadre'));
  expect(Math.abs(cadre.width / cadre.height - 16 / 9)).toBeLessThan(0.02);
});

const partie = (page: Page) => page.evaluate(() => document.getElementById('vue-plan')!.style.getPropertyValue('--plan-part'));
async function glisser(page: Page, type: Pointer, dy: number): Promise<void> {
  const c = centre(await docBox(page.locator('#separateur-h')));
  const p = await pointer(page, type);
  await p.down(c.x, c.y);
  await p.move(c.x, c.y + dy);
  await p.up();
  await p.detach();
}

test('séparateur Plan / réglages : au départ, la zone du Plan épouse son cadre et tout le reste de la hauteur va aux réglages de la scène', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await open(page);
  expect(await partie(page)).toBe('0.5');
  const zone = await docBox(page.locator('#scene-zone'));
  const cadre = await docBox(page.locator('#cadre'));
  expect(zone.height - cadre.height, 'seules les marges des poignées').toBeLessThanOrEqual(60);
  const calques = await docBox(page.locator('.calques-zone'));
  const plan = await docBox(page.locator('#vue-plan'));
  expect(calques.y + calques.height).toBeLessThanOrEqual(plan.y + plan.height);
  expect(calques.y).toBeGreaterThan(zone.y + zone.height - 1);
});

for (const type of ['mouse', 'touch', 'pen'] as const) {
  test(`séparateur Plan / réglages : glisser de 100 px avec ${type} déplace la limite de 100 px, vers le haut comme vers le bas`, async ({ page }) => {
    await page.setViewportSize(LARGE);
    await open(page);
    const depart = await hauteurs(page);
    await glisser(page, type, -120);
    const haut = await hauteurs(page);
    expect(Math.abs(depart.plan - haut.plan - 120)).toBeLessThanOrEqual(4);
    expect(Math.abs(haut.calquesY - (depart.calquesY - 120))).toBeLessThanOrEqual(4);
    await glisser(page, type, 100);
    const bas = await hauteurs(page);
    expect(Math.abs(bas.plan - haut.plan - 100)).toBeLessThanOrEqual(4);
    expect(Math.abs(bas.calquesY - haut.calquesY - 100), 'les réglages de la scène commencent 100 px plus bas').toBeLessThanOrEqual(4);
    expect(bas.calques, 'et se resserrent d\'autant au plus').toBeLessThan(haut.calques + 1);
    // Le cadre du Plan reste au format 16/9 dans la hauteur donnée.
    const cadre = await docBox(page.locator('#cadre'));
    expect(Math.abs(cadre.width / cadre.height - 16 / 9)).toBeLessThan(0.02);
    const zone = await docBox(page.locator('#scene-zone'));
    expect(cadre.y + cadre.height).toBeLessThanOrEqual(zone.y + zone.height + 0.5);
  });
}

test('séparateur Plan / réglages : bornes (0,3 et 0,75), flèches du clavier, double clic, position gardée après rechargement', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await open(page);
  const sep = page.locator('#separateur-h');
  await glisser(page, 'mouse', -2000);
  expect(await partie(page)).toBe('0.3');
  expect(await page.evaluate(() => document.getElementById('scene-zone')!.getBoundingClientRect().height)).toBeLessThan(400);
  await glisser(page, 'mouse', 2000);
  expect(await partie(page)).toBe('0.75');
  // Double clic : retour à la position par défaut, enregistrée aussi.
  await sep.dblclick();
  expect(await partie(page)).toBe('0.5');
  expect(await page.evaluate(() => localStorage.getItem('streamlight.splitH'))).toBe('0.5');
  // Clavier : 2 % par appui à partir de la position vue ; bas = plus de Plan.
  await glisser(page, 'mouse', -2000);
  await sep.focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  expect(await partie(page)).toBe('0.34');
  await page.keyboard.press('ArrowUp');
  expect(await partie(page)).toBe('0.32');
  // Position gardée, retrouvée au lancement.
  await page.reload();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  expect(await partie(page)).toBe('0.32');
  expect(await page.evaluate(() => localStorage.getItem('streamlight.splitH'))).toBe('0.32');
  await sep.dblclick();
  expect(await partie(page)).toBe('0.5');
});

test('séparateur Plan / réglages : une valeur enregistrée invalide revient à la position par défaut, sans erreur', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await page.addInitScript("localStorage.setItem('streamlight.splitH', 'abc')");
  await open(page);
  expect(await partie(page)).toBe('0.5');
  await page.locator('#separateur-h').focus();
  await page.keyboard.press('ArrowUp');
  expect(Number(await partie(page))).toBeLessThan(0.5);
});

test('séparateur Plan / réglages : absent en fenêtre étroite (une seule colonne)', async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
  await open(page);
  await expect(page.locator('#separateur-h')).toBeHidden();
});

// ---- 3. Minuteur dans le bandeau ON AIR ------------------------------------------------------------------------------

for (const vp of [PC, LARGE, { width: 820, height: 1180 }]) {
  test(`minuteur ${vp.width} x ${vp.height} : dans le bandeau ON AIR, juste après « ON AIR », sur la même ligne, plus dans la barre du haut`, async ({ page }) => {
    await page.setViewportSize(vp);
    await open(page);
    await expect(page.locator('.entete #duree')).toHaveCount(0);
    await expect(page.locator('#duree')).toHaveCount(1);
    await expect(page.locator('#on-air #duree')).toHaveCount(1);
    await expect(page.locator('#duree')).toHaveAttribute('role', 'timer');
    await expect(page.locator('#duree-valeur')).toHaveText('00:00:00');
    const texte = await docBox(page.locator('#on-air .on-air-texte'));
    const duree = await docBox(page.locator('#duree'));
    const bandeau = await docBox(page.locator('#on-air'));
    expect(duree.x, 'après « ON AIR »').toBeGreaterThanOrEqual(texte.x + texte.width);
    expect(duree.x - (texte.x + texte.width), 'tout près').toBeLessThanOrEqual(48);
    expect(Math.abs(duree.y + duree.height / 2 - (texte.y + texte.height / 2)), 'même ligne').toBeLessThanOrEqual(3);
    expect(duree.x + duree.width).toBeLessThanOrEqual(bandeau.x + bandeau.width);
    expect(await page.locator('#duree-valeur').evaluate((e) => getComputedStyle(e).fontVariantNumeric)).toContain('tabular-nums');
  });
}

test('minuteur : le bandeau est plus grand qu\'avant (hauteur et texte), identique hors antenne et en direct, et le minuteur compte pendant le direct', async ({ page }) => {
  await page.setViewportSize(PC);
  await open(page);
  const bandeau = page.locator('#on-air');
  const mesure = () => bandeau.evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { h: r.height, y: r.y, taille: parseFloat(getComputedStyle(e).fontSize), tailleDuree: parseFloat(getComputedStyle(document.getElementById('duree')!).fontSize) };
  });
  const repos = await mesure();
  expect(repos.h).toBeGreaterThan(34);
  expect(repos.taille).toBeGreaterThan(16);
  expect(repos.tailleDuree).toBeGreaterThanOrEqual(repos.taille - 1);
  const dureeRepos = await docBox(page.locator('#duree'));
  await page.locator('#direct').click();
  await expect(bandeau).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  await expect(page.locator('#duree')).toHaveAttribute('data-actif', 'true');
  expect(await mesure()).toEqual(repos);
  // La durée ne bouge pas quand les chiffres changent (largeur tabulaire).
  await expect(page.locator('#duree-valeur')).toHaveText(/^00:00:0[1-9]$/, { timeout: 5000 });
  const dureeLive = await docBox(page.locator('#duree'));
  expect(Math.abs(dureeLive.x - dureeRepos.x)).toBeLessThanOrEqual(1);
  expect(Math.abs(dureeLive.width - dureeRepos.width)).toBeLessThanOrEqual(1);
});

// ---- 4. Espace entre Audio et Vidéo ----------------------------------------------------------------------------------

test('volet de droite : un net espace sépare la section Audio de la section Vidéo (écart de gouttière, celui qui sépare les autres groupes)', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await open(page);
  const mixeur = await docBox(page.locator('.mixeur'));
  const video = await docBox(page.locator('.video').first());
  const gouttiere = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--gouttiere')));
  expect(gouttiere).toBeGreaterThan(0);
  expect(video.y - (mixeur.y + mixeur.height), 'écart entre les deux sections').toBeGreaterThanOrEqual(gouttiere - 0.5);
  await page.setViewportSize({ width: 390, height: 844 });
  const m2 = await docBox(page.locator('.mixeur'));
  const v2 = await docBox(page.locator('.video').first());
  expect(v2.y - (m2.y + m2.height)).toBeGreaterThanOrEqual(gouttiere - 0.5);
});

// ---- 5. Teinte --------------------------------------------------------------------------------------------------------

test('image webcam : le curseur Teinte (-100 à 100) est sous la Balance des blancs, avec valeur, clavier, double clic et Réinitialiser', async ({ page }) => {
  await page.setViewportSize(LARGE);
  await open(page, '?scene=Webcam');
  const panneau = page.locator('#image-panneau');
  const noms = await panneau.getByRole('slider').evaluateAll((els) => els.map((e) => e.getAttribute('aria-label')));
  expect(noms).toEqual(['Luminosité', 'Contraste', 'Balance des blancs', 'Teinte']);
  const bal = await docBox(curseur(page, 'Balance des blancs'));
  const teinte = curseur(page, 'Teinte');
  const t = await docBox(teinte);
  // Les zones de toucher de 44 px de deux lignes voisines (pas de 36 px) se recouvrent de 8 px : « sous » se lit sur le centre du curseur.
  expect(t.y + t.height / 2).toBeGreaterThan(bal.y + bal.height / 2 + 8);
  await expect(teinte).toHaveAttribute('min', '-100');
  await expect(teinte).toHaveAttribute('max', '100');
  await expect(teinte).toHaveValue('0');
  await expect(panneau.locator('[data-valeur="Teinte"]')).toHaveText('0');
  expect((await teinte.boundingBox())!.height).toBeGreaterThanOrEqual(43.9);
  await teinte.focus();
  await page.keyboard.press('End');
  await expect(panneau.locator('[data-valeur="Teinte"]')).toHaveText('100');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 0, tint: 100 });
  await page.keyboard.press('Home');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 0, tint: -100 });
  // Les deux axes se règlent ensemble, sans se gêner.
  await curseur(page, 'Balance des blancs').focus();
  await page.keyboard.press('End');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 100, tint: -100 });
  // Double clic : retour au neutre de ce seul curseur.
  await teinte.dblclick();
  await expect(teinte).toHaveValue('0');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 100, tint: 0 });
  await teinte.focus();
  await page.keyboard.press('ArrowRight');
  await panneau.getByRole('button', { name: 'Réinitialiser' }).click();
  for (const nom of ['Luminosité', 'Contraste', 'Balance des blancs', 'Teinte']) await expect(curseur(page, nom)).toHaveValue('0');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 0, tint: 0 });
});
