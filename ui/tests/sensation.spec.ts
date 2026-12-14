// Lot C (sensation et stabilite) : corrections en tete du lot, puis tests 1 (appui), 2 et 3 (menus), 4 (glisser des calques),
// 6 (tranches a largeur fixe), 7 (champs), 9 du cahier (C3 : fondu du depliage ; C9 : socle tactile rendu).
// Les tests 5 et 7 de la page de tchat sont dans sensation-tchat.spec.ts, le test 8 et les controles de feuille de style dans sensation-statique.spec.ts.
// Cahier : docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md. Projets main-desktop (souris) et main-ipad (tactile).
import { inflateSync } from 'node:zlib';
import { expect, test, type Locator, type Page } from '@playwright/test';

/** Decode un PNG 8 bits (RGB ou RGBA, sans entrelacement) : pixels RGBA. Suffit pour les captures de Playwright. */
function decoderPng(buf: Buffer): { w: number; h: number; px: Uint8Array } {
  let o = 8;
  let w = 0, h = 0, type = 0;
  const idat: Buffer[] = [];
  while (o < buf.length) {
    const len = buf.readUInt32BE(o);
    const nom = buf.toString('ascii', o + 4, o + 8);
    const d = buf.subarray(o + 8, o + 8 + len);
    if (nom === 'IHDR') { w = d.readUInt32BE(0); h = d.readUInt32BE(4); type = d[9]; }
    if (nom === 'IDAT') idat.push(d);
    o += 12 + len;
  }
  const bpp = type === 6 ? 4 : 3;
  const brut = inflateSync(Buffer.concat(idat));
  const px = new Uint8Array(w * h * 4);
  const ligne = w * bpp;
  let prev = new Uint8Array(ligne);
  for (let y = 0; y < h; y++) {
    const f = brut[y * (ligne + 1)];
    const cur = new Uint8Array(brut.subarray(y * (ligne + 1) + 1, (y + 1) * (ligne + 1)));
    for (let i = 0; i < ligne; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0;
      const b = prev[i];
      const c = i >= bpp ? prev[i - bpp] : 0;
      if (f === 1) cur[i] = (cur[i] + a) & 255;
      else if (f === 2) cur[i] = (cur[i] + b) & 255;
      else if (f === 3) cur[i] = (cur[i] + ((a + b) >> 1)) & 255;
      else if (f === 4) { const pp = a + b - c; const pa = Math.abs(pp - a), pb = Math.abs(pp - b), pc = Math.abs(pp - c); cur[i] = (cur[i] + (pa <= pb && pa <= pc ? a : pb <= pc ? b : c)) & 255; }
    }
    for (let x = 0; x < w; x++) { px[(y * w + x) * 4] = cur[x * bpp]; px[(y * w + x) * 4 + 1] = cur[x * bpp + 1]; px[(y * w + x) * 4 + 2] = cur[x * bpp + 2]; px[(y * w + x) * 4 + 3] = bpp === 4 ? cur[x * bpp + 3] : 255; }
    prev = cur;
  }
  return { w, h, px };
}

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const scene = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const ligneDe = (page: Page, nom: string | RegExp) => page.locator('#calques > li', { has: page.locator('.calque-bouton', { hasText: nom }) });
const tactile = (page: Page) => page.evaluate(() => matchMedia('(pointer: coarse)').matches);

// ---- Corrections en tete du lot C -----------------------------------------------------------------------------

test('correction 1 : le capuchon du curseur d\'Image est tourne d\'un quart de tour (22 de large, 40 de haut, bande de prise verticale), centre sur la piste', async ({ page }) => {
  await open(page);
  await scene(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await ligneDe(page, 'Webcam').locator('#image-bouton').click();
  await expect(page.locator('#image-panneau')).toBeVisible();
  // Les regles : largeur 22, hauteur 40, degrade de gauche a droite, memes jetons que le mixeur.
  const regle = await page.evaluate(() => {
    const out: Array<{ sel: string; w: string; h: string; fond: string; ombre: string; rayon: string; marge: string }> = [];
    for (const f of document.styleSheets) {
      for (const r of f.cssRules) {
        if (r instanceof CSSStyleRule && /image-curseur::-webkit-slider-thumb/.test(r.selectorText)) {
          out.push({ sel: r.selectorText, w: r.style.width, h: r.style.height, fond: r.style.background || r.style.backgroundImage, ombre: r.style.boxShadow, rayon: r.style.borderRadius, marge: r.style.marginBlockStart || r.style.marginTop });
        }
      }
    }
    return out;
  });
  const propre = regle.filter((r) => !/fader/.test(r.sel));
  expect(propre.length, 'une regle de capuchon propre a Image').toBe(1);
  expect(propre[0].w).toBe('22px');
  expect(propre[0].h).toMatch(/^(40px|var\(--capuchon-l\))$/);
  expect(propre[0].fond).toContain('to right');
  expect(propre[0].fond).toContain('var(--capuchon)');
  expect(propre[0].fond).toContain('var(--capuchon-ombre)');
  expect(propre[0].fond).toContain('var(--capuchon-2)');
  expect(propre[0].ombre).toContain('var(--creux)');
  // Le rendu : on lit les pixels du curseur au milieu de sa course (valeur 0 sur -100..100).
  const curseur = page.locator('#image-contrast');
  await curseur.evaluate((e: HTMLInputElement) => { e.value = '0'; e.dispatchEvent(new Event('input', { bubbles: true })); });
  await page.mouse.move(0, 0);
  // Le fondu de bord de la liste attenue le bas du curseur sur la capture : on le coupe pour mesurer le capuchon (il n'a aucun effet sur sa geometrie).
  await page.locator('#calques').evaluate((e) => { (e as HTMLElement).style.setProperty('-webkit-mask-image', 'none'); (e as HTMLElement).style.setProperty('mask-image', 'none'); });
  await curseur.scrollIntoViewIfNeeded();
  const b = (await curseur.boundingBox())!;
  const dpr = await page.evaluate(() => devicePixelRatio);
  const { w, h, px } = decoderPng(await page.screenshot({ clip: { x: b.x, y: b.y, width: b.width, height: b.height }, animations: 'disabled' }));
  let x0 = 1e9, x1 = -1, y0 = 1e9, y1 = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = (y * w + x) * 4;
    // Le haut et le bas du capuchon sont clairs (#f4f5f6 et #c9ccd1) ; la bande centrale est sombre mais encadree de clair.
    if (px[i] > 170 && px[i + 1] > 170 && px[i + 2] > 170) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
  }
  // Les mesures de la capture sont en pixels de l'ecran : on les ramene en pixels CSS.
  const m = { x0: x0 / dpr, x1: (x1 + 1) / dpr - 1, y0: y0 / dpr, y1: (y1 + 1) / dpr - 1, w: w / dpr, h: h / dpr };
  const largeur = m.x1 - m.x0 + 1;
  const hauteur = m.y1 - m.y0 + 1;
  expect(largeur, `capuchon de 22 de large (mesure ${largeur})`).toBeGreaterThanOrEqual(21);
  expect(largeur).toBeLessThanOrEqual(23);
  expect(hauteur, `capuchon de 40 de haut (mesure ${hauteur})`).toBeGreaterThanOrEqual(39);
  expect(hauteur).toBeLessThanOrEqual(41);
  // Centre sur la piste : milieu vertical du capuchon = milieu du curseur, a un pixel pres ; milieu horizontal = milieu de la course.
  expect(Math.abs((m.y0 + m.y1) / 2 - m.h / 2), 'centre sur la piste').toBeLessThanOrEqual(1.5);
  expect(Math.abs((m.x0 + m.x1) / 2 - m.w / 2), 'au milieu de la course').toBeLessThanOrEqual(2);
});

test('correction 2 : la ligne de calque garde la meme marge a droite de l\'interrupteur a la souris et au toucher, sans reduire l\'interrupteur ni sa zone de 44 x 44', async ({ page }) => {
  await open(page, '?scene=Pause');
  const fin = await ligneDe(page, 'Compte à rebours').evaluate((li) => {
    const ligne = li.querySelector<HTMLElement>('.calque-ligne')!;
    const piste = li.querySelector<HTMLElement>('.calque-interrupteur .interrupteur-piste')!;
    const bouton = li.querySelector<HTMLElement>('.calque-interrupteur')!;
    const l = ligne.getBoundingClientRect();
    const p = piste.getBoundingClientRect();
    const z = bouton.getBoundingClientRect();
    const avant = getComputedStyle(bouton, '::before');
    return { marge: l.right - p.right, piste: [p.width, p.height], zone: [Math.max(z.width, 0), Math.max(z.height, parseFloat(avant.height) || 0)], coarse: matchMedia('(pointer: coarse)').matches };
  });
  expect(fin.marge, `marge a droite (${fin.coarse ? 'tactile' : 'souris'})`).toBeCloseTo(5, 0);
  expect(fin.piste).toEqual(fin.coarse ? [48, 28] : [34, 20]);
  expect(fin.zone[0]).toBeGreaterThanOrEqual(44);
  expect(fin.zone[1]).toBeGreaterThanOrEqual(44);
});

// ---- 1. Retour d'appui ------------------------------------------------------------------------------------------

/** Lit l'echelle et les fonds de l'element, de sa ligne et du bouton rond de l'interrupteur. */
const lireAppui = (cible: Locator) =>
  cible.evaluate((e) => {
    const c = getComputedStyle(e);
    const ligne = e.closest<HTMLElement>('.calque-ligne, .pf-profil');
    const piste = e.querySelector<HTMLElement>('.interrupteur-piste');
    return {
      echelle: c.scale,
      fond: c.backgroundColor,
      fondLigne: ligne ? getComputedStyle(ligne).backgroundColor : '',
      bouton: piste ? getComputedStyle(piste, '::after').scale : '',
    };
  });

/** Appuie (souris enfoncee sur l'element), lit l'etat, relache. */
async function appuyer(page: Page, cible: Locator): Promise<{ repos: Awaited<ReturnType<typeof lireAppui>>; actif: Awaited<ReturnType<typeof lireAppui>> }> {
  await cible.scrollIntoViewIfNeeded();
  const b = (await cible.boundingBox())!;
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.waitForTimeout(250);
  const repos = await lireAppui(cible);
  await page.mouse.down();
  await page.waitForTimeout(250);
  const actif = await lireAppui(cible);
  await page.mouse.up();
  return { repos, actif };
}

test('appui : chaque famille pressable repond des l\'appui (echelle .97, teinte de fond ou bouton rond a .92) et rien ne bouge pour un element desactive', async ({ page }) => {
  await open(page, '?profils=trois');
  // Boutons, pastilles, touches : echelle .97.
  const r1 = await appuyer(page, page.locator('#reglages-bouton'));
  expect(r1.repos.echelle).toBe('none');
  expect(r1.actif.echelle, 'bouton').toBe('0.97');
  await page.keyboard.press('Escape');
  const r2 = await appuyer(page, page.locator('#muet-mic'));
  expect(r2.actif.echelle, 'touche On / Off').toBe('0.97');
  await appuyer(page, scene(page, 'Jeu'));
  const r3 = await appuyer(page, scene(page, 'Pause'));
  expect(r3.repos.echelle).toBe('none');
  expect(r3.actif.echelle, 'tuile de scene').toBe('0.97');
  // Pastille de la ligne (menu a encoche) : echelle .97 ; puis option du menu : teinte, sans echelle.
  await ligneDe(page, 'Compte à rebours').locator('.calque-bouton').click();
  const pastille = page.locator('.calque-ligne .pastille-bouton').first();
  const r4 = await appuyer(page, pastille);
  expect(r4.actif.echelle, 'pastille').toBe('0.97');
  await page.keyboard.press('Escape');
  // Ligne de calque : teinte de fond, pas d'echelle.
  const r5 = await appuyer(page, ligneDe(page, 'Retour dans').locator('.calque-bouton'));
  expect(r5.actif.echelle, 'ligne de calque : pas d\'echelle').toBe('none');
  expect(r5.actif.fondLigne, 'ligne de calque : teinte').not.toBe(r5.repos.fondLigne);
  // Interrupteur : le bouton rond passe a .92.
  const r6 = await appuyer(page, ligneDe(page, 'Pause').locator('.calque-interrupteur'));
  expect(r6.repos.bouton).toBe('none');
  expect(r6.actif.bouton, 'interrupteur').toBe('0.92');
  // Option de menu : teinte, sans echelle.
  await scene(page, 'Jeu + Webcam').click();
  await page.locator('#transition-bouton').click();
  await expect(page.locator('#transition-menu')).toBeVisible();
  const option = page.locator('#transition-menu .btn').first();
  await page.waitForTimeout(300);
  const r7 = await appuyer(page, option);
  expect(r7.actif.echelle, 'option de menu : pas d\'echelle').toBe('none');
  expect(r7.actif.fond, 'option de menu : teinte').not.toBe(r7.repos.fond);
  // Profil et tag (panneau des profils).
  await open(page, '?profils=trois');
  await page.locator('#twitch-etat').click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  await page.waitForTimeout(300);
  // Tag : la croix (echelle .97), mesuree avant tout autre appui dans le panneau.
  const croix = page.locator('.pf-croix').first();
  await expect(croix).toBeVisible();
  const r9 = await appuyer(page, croix);
  expect(r9.actif.echelle, 'tag').toBe('0.97');
  // Profil : teinte de fond de la ligne, pas d'echelle.
  await open(page, '?profils=trois');
  await page.locator('#twitch-etat').click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  await page.waitForTimeout(300);
  const profil = page.locator('.pf-profil[data-actif="false"] .pf-radio').first();
  const r8 = await appuyer(page, profil);
  expect(r8.actif.echelle, 'profil : pas d\'echelle').toBe('none');
  expect(r8.actif.fondLigne, 'profil : teinte').not.toBe(r8.repos.fondLigne);
});

test('appui : un element desactive ne repond pas (bouton desactive, aria-disabled, interrupteur desactive)', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    document.querySelector('#reglages-bouton')!.setAttribute('disabled', '');
    document.querySelector('#muet-mic')!.setAttribute('aria-disabled', 'true');
  });
  const a = await appuyer(page, page.locator('#reglages-bouton'));
  expect(a.actif.echelle, 'bouton desactive').toBe(a.repos.echelle);
  const b = await appuyer(page, page.locator('#muet-mic'));
  expect(b.actif.echelle, 'aria-disabled').toBe('none');
  await scene(page, 'Jeu + Webcam').click();
  await page.evaluate(() => document.querySelector('.calque-interrupteur')!.setAttribute('aria-disabled', 'true'));
  const c = await appuyer(page, page.locator('.calque-interrupteur').first());
  expect(c.actif.bouton, 'interrupteur desactive').toBe('none');
});

test('appui : sous reduire les animations la teinte reste et l\'echelle disparait', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, '?scene=Pause');
  const a = await appuyer(page, page.locator('#reglages-bouton'));
  expect(a.actif.echelle).toBe('none');
  await page.keyboard.press('Escape');
  const s = await appuyer(page, scene(page, 'Jeu'));
  expect(s.actif.echelle).toBe('none');
  await scene(page, 'Pause').click();
  const l = await appuyer(page, ligneDe(page, 'Retour dans').locator('.calque-bouton'));
  expect(l.actif.fondLigne, 'la teinte reste').not.toBe(l.repos.fondLigne);
  const i = await appuyer(page, ligneDe(page, 'Pause').locator('.calque-interrupteur'));
  expect(i.actif.bouton, 'bouton rond sans echelle').toBe('none');
});

// ---- 2 et 3. Menus ---------------------------------------------------------------------------------------------

const MENUS = [
  { nom: 'Parametres', bouton: '#reglages-bouton', panneau: '#reglages-panneau', prealable: async (_p: Page) => undefined },
  { nom: 'pastille de la ligne', bouton: '#transition-bouton', panneau: '#transition-menu', prealable: async (p: Page) => { await scene(p, 'Jeu + Webcam').click(); } },
];

for (const m of MENUS) {
  test(`menu (${m.nom}) : ouverture puis second clic a 50 ms, le menu finit ferme, l'opacite ne saute pas, la page reste cliquable pendant la fermeture`, async ({ page }) => {
    await open(page);
    await m.prealable(page);
    const r = await page.evaluate(async ({ bouton, panneau }) => {
      const b = document.querySelector<HTMLElement>(bouton)!;
      const p = document.querySelector<HTMLElement>(panneau)!;
      const lire = () => {
        const c = getComputedStyle(p);
        return { o: parseFloat(c.opacity), d: c.display, pe: c.pointerEvents, s: c.scale };
      };
      const attendre = (ms: number) => new Promise<void>((res) => setTimeout(res, ms));
      const image = () => new Promise<number>((res) => requestAnimationFrame(res));
      const avant: Array<{ t: number; o: number }> = [];
      const apres: Array<{ t: number; o: number; d: string; pe: string; dessous: boolean; hidden: boolean }> = [];
      b.click();
      const t0 = performance.now();
      // Le second clic arrive a 50 ms ou, si une image tarde, a la premiere image ou l'ouverture est en cours.
      while (performance.now() - t0 < 50 || !(lire().o > 0 && lire().o < 1)) { avant.push({ t: performance.now() - t0, o: lire().o }); await image(); if (performance.now() - t0 > 400) break; }
      const auClic = lire();
      const tClic = performance.now() - t0;
      const rect = p.getBoundingClientRect();
      // Releves synchrones, dans la meme tache : juste avant et juste apres le second clic. Un saut (reprise depuis 0 ou 1) s'y verrait.
      const oAvant = lire().o;
      b.click();
      const oApres = lire().o;
      const logique = { hidden: p.hasAttribute('hidden'), expanded: b.getAttribute('aria-expanded') };
      for (let i = 0; i < 40; i++) {
        await image();
        const v = lire();
        const cible = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
        apres.push({ t: performance.now() - t0, o: v.o, d: v.d, pe: v.pe, dessous: cible === null || !p.contains(cible), hidden: p.hasAttribute('hidden') });
        if (v.d === 'none') break;
      }
      await attendre(50);
      return { avant, auClic, tClic, oAvant, oApres, logique, apres, fin: lire(), finHidden: p.hasAttribute('hidden'), finExpanded: b.getAttribute('aria-expanded') };
    }, { bouton: m.bouton, panneau: m.panneau });
    expect(r.logique, 'l\'etat logique change au clic').toEqual({ hidden: true, expanded: 'false' });
    expect(r.auClic.o, 'le second clic tombe en cours d\'ouverture').toBeGreaterThan(0);
    expect(r.auClic.o).toBeLessThan(1);
    expect(r.apres.length).toBeGreaterThanOrEqual(1);
    // Pas de saut : apres le clic, l'opacite continue depuis sa valeur courante et ne remonte pas.
    const suite = r.apres.map((f) => f.o);
    expect(Math.abs(r.oApres - r.oAvant), `releve synchrone avant (${r.oAvant}) et apres (${r.oApres}) le second clic`).toBeLessThan(0.02);
    expect(suite[0]).toBeLessThanOrEqual(r.oAvant + 0.02);
    for (let i = 1; i < suite.length; i++) expect(suite[i], `image ${i}`).toBeLessThanOrEqual(suite[i - 1] + 0.02);
    // Ouverture sans a-coup avant le clic : l'opacite ne redescend pas.
    for (let i = 1; i < r.avant.length; i++) expect(r.avant[i].o).toBeGreaterThanOrEqual(r.avant[i - 1].o - 0.02);
    // Aucun clic capte : le menu qui se ferme ne prend plus d'evenement des la premiere image, et la cible dessous est atteinte.
    for (const f of r.apres) {
      expect(f.pe, 'pointer-events').toBe('none');
      expect(f.dessous, 'l\'element sous le menu recoit le clic').toBe(true);
      expect(f.hidden).toBe(true);
    }
    expect(r.fin.d).toBe('none');
    expect(r.finHidden).toBe(true);
    expect(r.finExpanded).toBe('false');
  });

  test(`menu (${m.nom}) : un vrai clic sur la page, donne pendant la fermeture, atteint l'element qui est sous le menu`, async ({ page }) => {
    await open(page);
    await m.prealable(page);
    await page.locator(m.bouton).click();
    await expect(page.locator(m.panneau)).toBeVisible();
    await page.waitForTimeout(300);
    const p = await page.evaluate(({ panneau }) => {
      const e = document.querySelector<HTMLElement>(panneau)!;
      const r = e.getBoundingClientRect();
      const w = window as unknown as { recu?: { dansMenu: boolean; tag: string } };
      document.addEventListener('click', (ev) => { w.recu = { dansMenu: e.contains(ev.target as Node), tag: (ev.target as HTMLElement).tagName }; }, true);
      return { x: r.left + r.width / 2, y: r.top + 8 };
    }, { panneau: m.panneau });
    // Le menu se ferme (clic sur son bouton) et, tout de suite apres, un vrai clic arrive sur un point du menu.
    await page.evaluate((s) => document.querySelector<HTMLElement>(s)!.click(), m.bouton);
    await page.mouse.click(p.x, p.y);
    const recu = await page.evaluate(() => (window as unknown as { recu?: { dansMenu: boolean; tag: string } }).recu);
    expect(recu, 'le clic a ete recu').toBeDefined();
    expect(recu!.dansMenu, 'le menu qui se ferme ne capte plus le clic').toBe(false);
  });

  test(`menu (${m.nom}) : ouvert au clavier il s'affiche a l'image suivante, sans transition ; a la souris il s'anime`, async ({ page }) => {
    await open(page);
    await m.prealable(page);
    const sonde = (cle: string) => page.evaluate(({ panneau, cle }) => {
      const p = document.querySelector<HTMLElement>(panneau)!;
      const w = window as unknown as Record<string, unknown>;
      new MutationObserver((_l, ob) => {
        if (p.hasAttribute('hidden')) return;
        ob.disconnect();
        requestAnimationFrame(() => { w[cle] = { o: parseFloat(getComputedStyle(p).opacity), anims: p.getAnimations().length, d: getComputedStyle(p).display, s: getComputedStyle(p).scale }; });
      }).observe(p, { attributes: true, attributeFilter: ['hidden'] });
    }, { panneau: m.panneau, cle });
    // Clavier : Entree sur le bouton.
    await sonde('clavier');
    await page.locator(m.bouton).focus();
    await page.keyboard.press('Enter');
    await expect.poll(() => page.evaluate(() => (window as unknown as { clavier?: unknown }).clavier !== undefined)).toBe(true);
    const k = await page.evaluate(() => (window as unknown as { clavier: { o: number; anims: number; d: string; s: string } }).clavier);
    expect(k.d).not.toBe('none');
    expect(k.o, 'visible a l\'image suivante').toBe(1);
    expect(k.anims, 'aucune animation').toBe(0);
    await page.keyboard.press('Escape');
    await expect(page.locator(m.panneau)).toBeHidden();
    // Souris : le meme menu s'anime.
    await sonde('souris');
    await page.locator(m.bouton).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as { souris?: unknown }).souris !== undefined)).toBe(true);
    const s = await page.evaluate(() => (window as unknown as { souris: { o: number; anims: number } }).souris);
    expect(s.anims, 'ouverture animee a la souris').toBeGreaterThan(0);
    expect(s.o).toBeLessThan(1);
  });

  test(`menu (${m.nom}) : sous reduire les animations, fondu seul (pas d'agrandissement)`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await open(page);
    await m.prealable(page);
    await page.evaluate((sel) => {
      const p = document.querySelector<HTMLElement>(sel)!;
      const w = window as unknown as Record<string, unknown>;
      new MutationObserver((_l, ob) => {
        if (p.hasAttribute('hidden')) return;
        ob.disconnect();
        const echelles: string[] = [];
        const ops: number[] = [];
        let n = 0;
        const tour = () => { echelles.push(getComputedStyle(p).scale); ops.push(parseFloat(getComputedStyle(p).opacity)); if (++n < 12) requestAnimationFrame(tour); else w.reduit = { echelles, ops, anims: p.getAnimations().map((a) => (a as CSSTransition).transitionProperty) }; };
        requestAnimationFrame(tour);
      }).observe(p, { attributes: true, attributeFilter: ['hidden'] });
    }, m.panneau);
    await page.locator(m.bouton).click();
    await expect.poll(() => page.evaluate(() => (window as unknown as { reduit?: unknown }).reduit !== undefined)).toBe(true);
    const r = await page.evaluate(() => (window as unknown as { reduit: { echelles: string[]; ops: number[]; anims: string[] } }).reduit);
    expect(new Set(r.echelles), 'aucun agrandissement').toEqual(new Set(['none']));
    expect(Math.min(...r.ops), 'le fondu reste').toBeLessThan(1);
    expect(r.anims.every((a) => a === 'opacity' || a === 'display')).toBe(true);
  });
}

// ---- C3. Depliage d'une ligne de calque --------------------------------------------------------------------------

test('depliage d\'une ligne : le contenu apparait en fondu, la hauteur n\'est pas animee, un re-dessin n\'en refait pas un', async ({ page }) => {
  await open(page);
  await scene(page, 'Jeu + Webcam').click();
  const r = await page.evaluate(async () => {
    const bouton = document.querySelector<HTMLElement>('#calques > li .calque-bouton[aria-expanded]')!;
    const li = bouton.closest('li')!;
    const panneau = li.querySelector<HTMLElement>(':scope > .calque-panneau')!;
    const image = () => new Promise<number>((res) => requestAnimationFrame(res));
    bouton.click();
    const ops: number[] = [];
    const hs: number[] = [];
    const props = new Set<string>();
    for (let i = 0; i < 14; i++) {
      await image();
      ops.push(parseFloat(getComputedStyle(panneau).opacity));
      hs.push(panneau.getBoundingClientRect().height);
      for (const a of panneau.getAnimations()) props.add((a as CSSTransition).transitionProperty);
    }
    await new Promise((res) => setTimeout(res, 300));
    return { ops, hs, props: [...props], fin: parseFloat(getComputedStyle(panneau).opacity) };
  });
  expect(r.ops[0], 'part de 0 a l\'ouverture').toBeLessThan(1);
  expect(r.fin).toBe(1);
  expect([...r.props].every((p) => p === 'opacity'), `seule l'opacite est animee (${r.props})`).toBe(true);
  expect(Math.max(...r.hs) - Math.min(...r.hs), 'la hauteur ne bouge pas pendant le fondu').toBeLessThanOrEqual(0.5);
});

// ---- 4. Glisser d'un calque au-dela de la borne -------------------------------------------------------------------

test('resistance du glisser : 120 px au-dela de la derniere place, la ligne depasse de moins de 120 px et de plus de 0 (formule du cahier), puis revient', async ({ page }) => {
  await open(page, '?scene=Pause');
  const l = ligneDe(page, 'Pause');
  const poignee = l.locator('.calque-poignee');
  await poignee.scrollIntoViewIfNeeded();
  const g = (await poignee.boundingBox())!;
  const hListe = await page.locator('#calques').evaluate((e) => e.getBoundingClientRect().height);
  const x = g.x + g.width / 2;
  const y = g.y + g.height / 2;
  await page.mouse.move(x, y);
  await page.mouse.down();
  // Pause est la derniere place mobile : la borne est 0, 120 px de plus est 120 px au-dela.
  await page.mouse.move(x, y + 60, { steps: 6 });
  await page.mouse.move(x, y + 120, { steps: 6 });
  const dy = () => l.evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42);
  await expect.poll(async () => (await dy()) > 0).toBe(true);
  const depasse = await dy();
  expect(depasse, 'plus de 0').toBeGreaterThan(0);
  expect(depasse, 'moins de 120').toBeLessThan(120);
  const attendu = (120 * hListe * 0.55) / (hListe + 0.55 * 120);
  expect(Math.abs(depasse - attendu), `formule du cahier : ${attendu.toFixed(1)}`).toBeLessThan(1.5);
  await page.mouse.up();
  await expect.poll(async () => await l.evaluate((e) => getComputedStyle(e).transform)).toBe('none');
  await expect(l).not.toHaveAttribute('data-leve', 'true');
});

// ---- 7. Champs de saisie ---------------------------------------------------------------------------------------------

test('champs : 16 px calcules au toucher pour chaque champ de l\'application, la taille de l\'echelle a la souris', async ({ page }) => {
  await open(page, '?profils=trois');
  const coarse = await tactile(page);
  // Fiche : champ du nom de la scene ; profils : titre, tag, recherche de categorie ; calque Texte : libelle.
  await scene(page, 'Pause').click();
  await page.locator('#fiche-renommer').click();
  const sondeTout = () => page.evaluate(() => [...document.querySelectorAll<HTMLElement>('input, textarea, select')]
    .filter((e) => e.getClientRects().length > 0 && !['range', 'checkbox', 'radio', 'hidden'].includes((e as HTMLInputElement).type))
    .map((e) => ({ id: e.id || e.className, taille: parseFloat(getComputedStyle(e).fontSize) })));
  const fiche = await sondeTout();
  await page.keyboard.press('Escape');
  await page.locator('#twitch-etat').click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  const profils = await sondeTout();
  const champs = [...fiche, ...profils];
  expect(champs.length, 'des champs sont mesures').toBeGreaterThanOrEqual(3);
  const echelle = [11, 12, 13, 14, 16, 20, 28];
  for (const c of champs) {
    if (coarse) expect(c.taille, `${c.id} au toucher`).toBe(16);
    else expect(echelle, `${c.id} a la souris`).toContain(c.taille);
  }
  if (!coarse) expect(champs.some((c) => c.taille !== 16), 'a la souris, la taille de l\'echelle reste en vigueur').toBe(true);
  // Jamais de blocage du zoom.
  const viewport = await page.locator('meta[name="viewport"]').getAttribute('content');
  expect(viewport).not.toMatch(/user-scalable\s*=\s*(no|0)|maximum-scale/);
});

// ---- 9. Socle tactile, rendu ----------------------------------------------------------------------------------------

test('socle tactile : surbrillance supprimee, text-size-adjust a 100 %, manipulation et texte non selectionnable sur les commandes seulement ; les gestes gardent leur touch-action', async ({ page }) => {
  await open(page, '?scene=Pause');
  const r = await page.evaluate(() => {
    const c = (sel: string) => { const e = document.querySelector(sel)!; return getComputedStyle(e); };
    const lire = (sel: string) => { const s = c(sel); return { ta: s.touchAction, us: s.userSelect, hl: s.getPropertyValue('-webkit-tap-highlight-color') }; };
    return {
      commandes: ['#reglages-bouton', '#muet-mic', '#scenes .scene-btn', '.calque-interrupteur', '.calque-bouton'].map((s) => [s, lire(s)] as const),
      corps: { ...lire('.calques-zone'), tsa: getComputedStyle(document.body).getPropertyValue('-webkit-text-size-adjust') || (getComputedStyle(document.body) as unknown as { textSizeAdjust: string }).textSizeAdjust },
      gestes: { fader: lire('.fader').ta, poignee: lire('.calque-poignee').ta, item: lire('.item').ta },
    };
  });
  for (const [s, v] of r.commandes) {
    expect(v.ta, `${s} : touch-action`).toBe('manipulation');
    expect(v.us, `${s} : texte non selectionnable`).toBe('none');
    expect(v.hl, `${s} : surbrillance`).toMatch(/rgba\(0, 0, 0, 0\)|transparent/);
  }
  expect(r.corps.us, 'le texte courant reste selectionnable').not.toBe('none');
  expect(r.corps.tsa).toBe('100%');
  expect(r.gestes).toEqual({ fader: 'none', poignee: 'none', item: 'none' });
});
