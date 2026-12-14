// Lot C (sensation et stabilite), page de tchat : C5 (feuille de moderation : transitions, geste bas d'ecran, carte centree), C8 (champ a 16 px),
// C9 (socle tactile) et C10 (deux theme-color). Projet ipad-portrait (834 px, tactile) ; les tests de bas d'ecran passent a 390 px.
import { expect, test, type Page } from '@playwright/test';
import { MockBackend, msg } from './mock-backend';

let be: MockBackend;
test.beforeEach(async () => { be = new MockBackend(); await be.start(); });
test.afterEach(async () => { await be.stop(); });

async function ouvrir(page: Page, largeur?: number): Promise<void> {
  if (largeur) await page.setViewportSize({ width: largeur, height: largeur < 700 ? 844 : 1194 });
  await page.route('https://static-cdn.jtvnw.net/**', (r) => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="56" height="56"/>' }));
  await page.goto(be.url());
  await expect(page.locator('#etat')).toContainText('Connecté');
  be.push(msg('alice', 'Salut tout le monde'));
  be.push(msg('bob', 'GG pour la partie'));
  await expect(page.locator('.m')).toHaveCount(2);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const fond = (page: Page) => page.locator('#feuille-fond');
const ty = (page: Page) => page.locator('#feuille').evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42);
const hauteur = (page: Page) => page.locator('#feuille').evaluate((e) => e.getBoundingClientRect().height);

/** Ouvre la feuille et attend que l'entree soit finie (feuille en place, fond opaque). */
async function ouvrirFeuille(page: Page): Promise<void> {
  await page.locator('.m').first().click({ button: 'right' });
  await expect(fond(page)).toBeVisible();
  await expect.poll(() => ty(page), { timeout: 3000 }).toBe(0);
  await expect.poll(() => fond(page).evaluate((e) => getComputedStyle(e).opacity)).toBe('1');
  // Garde de 400 ms apres l'ouverture (le doigt encore pose ne referme pas).
  await page.waitForTimeout(450);
}
const centre = async (page: Page, sel: string) => { const b = (await page.locator(sel).boundingBox())!; return { x: b.x + b.width / 2, y: b.y + b.height / 2 }; };

test('feuille : entree puis fermeture immediate, par transition, sans saut (positions et fond releves image par image)', async ({ page }) => {
  await ouvrir(page, 390);
  const r = await page.evaluate(async () => {
    const f = document.getElementById('feuille')!;
    const fd = document.getElementById('feuille-fond')!;
    const row = document.querySelector<HTMLElement>('.m')!;
    const lire = () => ({ y: new DOMMatrixReadOnly(getComputedStyle(f).transform).m42, o: parseFloat(getComputedStyle(fd).opacity), d: getComputedStyle(fd).display });
    const image = () => new Promise<void>((res) => requestAnimationFrame(() => res()));
    row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    const duree = getComputedStyle(f).transitionDuration;
    const courbe = getComputedStyle(f).transitionTimingFunction;
    const t0 = performance.now();
    const entree: Array<ReturnType<typeof lire>> = [];
    while (performance.now() - t0 < 50) { entree.push(lire()); await image(); }
    const auClic = lire();
    const H = f.getBoundingClientRect().height;
    // Releves synchrones, dans la meme tache, juste avant et juste apres l'ordre de fermeture : un saut s'y verrait.
    const avant = lire();
    // Echap (la garde de 400 ms ne concerne que le clic sur le fond).
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    const apres = lire();
    const logique = fd.hidden;
    const dureeSortie = getComputedStyle(f).transitionDuration;
    const sortie: Array<ReturnType<typeof lire>> = [];
    for (let i = 0; i < 60; i++) { await image(); const v = lire(); sortie.push(v); if (v.d === 'none') break; }
    return { duree, courbe, dureeSortie, entree, auClic, H, logique, sortie, avant, apres };
  });
  expect(r.duree.split(',').map((x: string) => x.trim()), 'entree : 400 ms').toEqual(['0.4s', '0.4s']);
  expect(r.dureeSortie.split(',').map((x: string) => x.trim()), 'sortie : 300 ms').toEqual(['0.3s', '0.3s']);
  expect(r.courbe.split('), ').every((c: string) => c.replace(/\)?$/, ')') === 'cubic-bezier(0.32, 0.72, 0, 1)')).toBe(true);
  expect(r.logique, 'l\'etat logique change a l\'ordre de fermeture').toBe(true);
  expect(r.auClic.y, 'en cours d\'entree').toBeGreaterThan(0);
  expect(r.auClic.y).toBeLessThan(r.H);
  // Entree : la feuille monte (y decroit), le fond monte.
  for (let i = 1; i < r.entree.length; i++) { expect(r.entree[i].y).toBeLessThanOrEqual(r.entree[i - 1].y + 0.5); expect(r.entree[i].o).toBeGreaterThanOrEqual(r.entree[i - 1].o - 0.01); }
  // Sortie : continuite depuis la position courante, puis descente reguliere, fond qui s'efface.
  expect(Math.abs(r.apres.y - r.avant.y), 'releve synchrone de la position avant et apres l\'ordre de fermeture').toBeLessThan(0.5);
  expect(Math.abs(r.apres.o - r.avant.o), 'releve synchrone du fond').toBeLessThan(0.02);
  const visibles = r.sortie.filter((v) => v.d !== 'none');
  const ys = visibles.map((v) => v.y);
  expect(ys[0]).toBeGreaterThanOrEqual(r.avant.y - 0.5);
  for (let i = 1; i < ys.length; i++) expect(ys[i], `image ${i}`).toBeGreaterThanOrEqual(ys[i - 1] - 0.5);
  const os = visibles.map((v) => v.o);
  for (let i = 1; i < os.length; i++) expect(os[i]).toBeLessThanOrEqual(os[i - 1] + 0.01);
  expect(r.sortie[r.sortie.length - 1].d).toBe('none');
});

test('feuille : tiree de 50 % puis lachee elle se ferme ; le fond suit sa position ; le suivi est 1:1 sans transition pendant le contact', async ({ page }) => {
  await ouvrir(page, 390);
  await ouvrirFeuille(page);
  const H = await hauteur(page);
  const c = await centre(page, '#feuille-prise');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  const cible = H * 0.5;
  for (let i = 1; i <= 10; i++) { await page.mouse.move(c.x, c.y + (cible * i) / 10); await page.waitForTimeout(16); }
  await page.waitForTimeout(250);
  expect(await ty(page), 'suivi 1:1').toBeCloseTo(cible, 0);
  const op = Number(await fond(page).evaluate((e) => getComputedStyle(e).opacity));
  expect(op, 'le fond derive de la position (1 - 50 %)').toBeGreaterThan(0.4);
  expect(op).toBeLessThan(0.6);
  const trans = await page.locator('#feuille').evaluate((e) => getComputedStyle(e).transitionDuration);
  expect(trans, 'aucune transition pendant le contact').toMatch(/^0s/);
  await page.mouse.up();
  await expect(fond(page)).toBeHidden({ timeout: 3000 });
});

test('feuille : une vitesse de 0,11 px/ms ferme meme sous 40 %', async ({ page }) => {
  await ouvrir(page, 390);
  await ouvrirFeuille(page);
  const c = await centre(page, '#feuille-prise');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  // 60 px (moins de 40 % de la hauteur) en 100 ms : 0,6 px/ms.
  for (let i = 1; i <= 5; i++) { await page.mouse.move(c.x, c.y + 12 * i); await page.waitForTimeout(20); }
  await page.mouse.up();
  await expect(fond(page)).toBeHidden({ timeout: 3000 });
});

test('feuille : tiree de 10 % lentement puis lachee elle revient en place, fond opaque, styles ecrits retires', async ({ page }) => {
  await ouvrir(page, 390);
  await ouvrirFeuille(page);
  const H = await hauteur(page);
  const c = await centre(page, '#feuille-prise');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  for (let i = 1; i <= 8; i++) { await page.mouse.move(c.x, c.y + (H * 0.1 * i) / 8); await page.waitForTimeout(120); }
  await page.waitForTimeout(300);
  expect(await ty(page)).toBeCloseTo(H * 0.1, 0);
  await page.mouse.up();
  await expect.poll(() => ty(page), { timeout: 2000 }).toBe(0);
  expect(await fond(page).evaluate((e) => (e as HTMLElement).hidden), 'toujours ouverte').toBe(false);
  await expect.poll(() => fond(page).evaluate((e) => getComputedStyle(e).opacity)).toBe('1');
  expect(await page.locator('#feuille').evaluate((e) => (e as HTMLElement).style.transform + (e as HTMLElement).style.transition)).toBe('');
  expect(await fond(page).evaluate((e) => (e as HTMLElement).style.opacity)).toBe('');
});

test('feuille : resistance vers le haut (la feuille suit mais bien moins que le doigt)', async ({ page }) => {
  await ouvrir(page, 390);
  await ouvrirFeuille(page);
  const c = await centre(page, '#feuille-prise');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  for (let i = 1; i <= 8; i++) { await page.mouse.move(c.x, c.y - 25 * i); await page.waitForTimeout(16); }
  await page.waitForTimeout(100);
  const haut = await ty(page);
  expect(haut, 'monte un peu').toBeLessThan(0);
  expect(Math.abs(haut), 'resiste').toBeLessThan(200 * 0.8);
  await page.mouse.up();
  await expect.poll(() => ty(page), { timeout: 2000 }).toBe(0);
});

test('feuille : un appui sur un bouton ne la deplace jamais ; touch-action: none sur la seule zone de prise', async ({ page }) => {
  await ouvrir(page, 390);
  await ouvrirFeuille(page);
  const ta = await page.evaluate(() => {
    const g = (s: string) => getComputedStyle(document.querySelector(s)!).touchAction;
    return { prise: g('#feuille-prise'), feuille: g('#feuille'), fond: g('#feuille-fond'), boutons: ['#act-bannir', '#act-moderateur', '#act-masquer', '#act-fermer'].map(g), resultat: g('#feuille-resultat') };
  });
  expect(ta.prise).toBe('none');
  expect(ta.feuille).not.toBe('none');
  expect(ta.fond).not.toBe('none');
  expect(ta.resultat).not.toBe('none');
  for (const b of ta.boutons) expect(b).toBe('manipulation');
  for (const id of ['#act-bannir', '#act-moderateur', '#act-masquer', '#act-fermer']) {
    const c = await centre(page, id);
    await page.mouse.move(c.x, c.y);
    await page.mouse.down();
    for (let i = 1; i <= 8; i++) { await page.mouse.move(c.x, c.y + 40 * i); await page.waitForTimeout(16); }
    expect(await ty(page), `${id} : la feuille ne bouge pas`).toBe(0);
    // Relache dans la feuille, hors du bouton : ni clic sur le bouton, ni clic sur le fond.
    const r = await centre(page, '#feuille-resultat');
    await page.mouse.move(r.x, r.y);
    await page.mouse.up();
    expect(await fond(page).evaluate((e) => (e as HTMLElement).hidden), `${id} : toujours ouverte`).toBe(false);
  }
});

test('feuille : en carte centree (834 px) fondu et agrandissement de .97 a 1, pas de geste, pas de poignee', async ({ page }) => {
  await ouvrir(page);
  const r = await page.evaluate(async () => {
    const f = document.getElementById('feuille')!;
    const row = document.querySelector<HTMLElement>('.m')!;
    const image = () => new Promise<void>((res) => requestAnimationFrame(() => res()));
    row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    await image();
    const m = new DOMMatrixReadOnly(getComputedStyle(f).transform);
    const v = { a: m.a, y: m.m42, o: parseFloat(getComputedStyle(f).opacity) };
    await new Promise((res) => setTimeout(res, 600));
    const fin = new DOMMatrixReadOnly(getComputedStyle(f).transform);
    return { debut: v, fin: { a: fin.a, y: fin.m42, o: parseFloat(getComputedStyle(f).opacity) }, poignee: getComputedStyle(document.querySelector('.feuille-poignee')!).display };
  });
  expect(r.debut.a, 'agrandissement depuis .97').toBeLessThan(1);
  expect(r.debut.a).toBeGreaterThanOrEqual(0.97 - 1e-6);
  expect(r.debut.y, 'pas de glissement vertical').toBe(0);
  expect(r.debut.o, 'fondu').toBeLessThan(1);
  expect(r.fin).toEqual({ a: 1, y: 0, o: 1 });
  expect(r.poignee, 'pas de poignee en carte').toBe('none');
  await page.waitForTimeout(450);
  const c = await centre(page, '.feuille-tete');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  for (let i = 1; i <= 8; i++) { await page.mouse.move(c.x, c.y + 40 * i); await page.waitForTimeout(16); }
  expect(await ty(page), 'aucun geste en carte').toBe(0);
  await page.mouse.up();
  expect(await fond(page).evaluate((e) => (e as HTMLElement).hidden)).toBe(false);
  // Fermeture par le fond, par Echap, par le bouton : conservees.
  await page.keyboard.press('Escape');
  await expect(fond(page)).toBeHidden();
});

test('feuille : sous reduire les animations, fondu seul (rien ne glisse), le geste reste', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await ouvrir(page, 390);
  const r = await page.evaluate(async () => {
    const f = document.getElementById('feuille')!;
    const fd = document.getElementById('feuille-fond')!;
    const row = document.querySelector<HTMLElement>('.m')!;
    const image = () => new Promise<void>((res) => requestAnimationFrame(() => res()));
    row.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    const ys: number[] = [];
    const os: number[] = [];
    for (let i = 0; i < 10; i++) { await image(); ys.push(new DOMMatrixReadOnly(getComputedStyle(f).transform).m42); os.push(parseFloat(getComputedStyle(fd).opacity)); }
    return { ys, os };
  });
  expect(new Set(r.ys), 'aucun glissement').toEqual(new Set([0]));
  expect(Math.min(...r.os), 'fondu').toBeLessThan(1);
  await expect.poll(() => fond(page).evaluate((e) => getComputedStyle(e).opacity)).toBe('1');
  await page.waitForTimeout(450);
  const H = await hauteur(page);
  const c = await centre(page, '#feuille-prise');
  await page.mouse.move(c.x, c.y);
  await page.mouse.down();
  for (let i = 1; i <= 10; i++) { await page.mouse.move(c.x, c.y + (H * 0.5 * i) / 10); await page.waitForTimeout(16); }
  await page.waitForTimeout(250);
  expect(await ty(page), 'le geste suit toujours le doigt').toBeCloseTo(H * 0.5, 0);
  await page.mouse.up();
  await expect(fond(page)).toBeHidden({ timeout: 3000 });
});

// ---- C8, C9, C10 -----------------------------------------------------------------------------------------------

test('champs : le champ de message de la page de tchat est a 16 px calcules au toucher', async ({ page }) => {
  await ouvrir(page);
  expect(await page.evaluate(() => matchMedia('(pointer: coarse)').matches)).toBe(true);
  for (const s of ['#saisie']) expect(await page.locator(s).evaluate((e) => getComputedStyle(e).fontSize)).toBe('16px');
  const viewport = await page.locator('meta[name="viewport"]').getAttribute('content');
  expect(viewport).not.toMatch(/user-scalable\s*=\s*(no|0)|maximum-scale/);
});

test('socle tactile : la page de tchat pose surbrillance supprimee, text-size-adjust et manipulation sur les commandes seulement', async ({ page }) => {
  await ouvrir(page);
  const r = await page.evaluate(() => {
    const lire = (s: string) => { const c = getComputedStyle(document.querySelector(s)!); return { ta: c.touchAction, us: c.userSelect, hl: c.getPropertyValue('-webkit-tap-highlight-color') }; };
    return { btn: lire('#envoyer'), opt: lire('#options-bouton'), fil: lire('#fil'), tsa: getComputedStyle(document.body).getPropertyValue('-webkit-text-size-adjust') || (getComputedStyle(document.body) as unknown as { textSizeAdjust: string }).textSizeAdjust, titre: lire('.titre') };
  });
  for (const v of [r.btn, r.opt]) {
    expect(v.ta).toBe('manipulation');
    expect(v.us).toBe('none');
    expect(v.hl).toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
  }
  expect(r.fil.ta, 'le fil garde son geste').toBe('pan-y');
  expect(r.titre.us, 'le texte courant reste selectionnable').not.toBe('none');
  expect(r.tsa).toBe('100%');
});

test('couleur de barre : deux theme-color, un par apparence, a la couleur du haut de la page', async ({ page }) => {
  await ouvrir(page);
  const metas = await page.evaluate(() => [...document.querySelectorAll('meta[name="theme-color"]')].map((m) => ({ c: m.getAttribute('content')!, media: m.getAttribute('media') })));
  expect(metas).toHaveLength(2);
  const hexVersRgb = (h: string) => { const n = parseInt(h.slice(1), 16); return `rgb(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255})`; };
  for (const [schema, media] of [['light', 'light'], ['dark', 'dark']] as const) {
    const m = metas.find((x) => x.media?.includes(`prefers-color-scheme: ${media}`));
    expect(m, `theme-color ${schema}`).toBeDefined();
    await page.emulateMedia({ colorScheme: schema });
    const haut = await page.evaluate(() => {
      const e = document.querySelector('.entete')!;
      const fondEntete = getComputedStyle(e).backgroundColor;
      return fondEntete === 'rgba(0, 0, 0, 0)' ? getComputedStyle(document.body).backgroundColor : fondEntete;
    });
    expect(hexVersRgb(m!.c), `theme-color ${schema} = couleur du haut de la page`).toBe(haut);
  }
});
