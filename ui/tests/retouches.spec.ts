// Retouches apres le test de la v0.1.93 (cahier 2026-12-14) : un test par demande de l'utilisateur.
import { expect, test, type Locator, type Page } from '@playwright/test';

const T0 = new Date('2026-12-04T10:00:00Z');
async function ouvrir(page: Page, query = ''): Promise<void> {
  await page.clock.install({ time: T0 });
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.clock.pauseAt(new Date(T0.getTime() + 60_000));
}
const scene = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const ligne = (page: Page, nom: string) => page.locator('#calques > li', { has: page.locator('.calque-bouton', { hasText: nom }) });
const nomBouton = (page: Page, nom: string) => ligne(page, nom).locator('.calque-bouton');
const fini = (page: Page) => page.evaluate(async () => { await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
/** Teinte d'une couleur serialisee (rgb() ou color(srgb ...)) : les trois canaux sur 255. */
const canaux = (s: string): number[] => {
  const m = s.match(/(?:rgba?\(|color\(srgb )\s*([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)/)!;
  const k = s.startsWith('color(') ? 255 : 1;
  return [m[1]!, m[2]!, m[3]!].map((v) => Math.round(parseFloat(v) * k));
};
const proche = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]!) <= 2);
const ACCENT = [169, 139, 255];
const DANGER = [255, 68, 51];

// ---- 1. Calques : aucun defilement quand tout tient --------------------------------------------------------------
for (const [w, h] of [[1440, 900], [2560, 1080], [3440, 1440]] as const) {
  for (const deplie of [false, true]) {
    test(`1. calques ${w} x ${h}${deplie ? ' Webcam depliee' : ''} : quand tout tient, scrollHeight = clientHeight et la molette ne defile pas`, async ({ page }, info) => {
      await page.setViewportSize({ width: w, height: h });
      await ouvrir(page);
      await scene(page, 'Jeu + Webcam').click();
      if (deplie) await nomBouton(page, 'Webcam').click();
      await fini(page);
      const m = await page.locator('#calques').evaluate((ul) => {
        const kids = [...ul.children] as HTMLElement[];
        // Le premier élément est le titre « Toutes les scènes », qui porte une marge au-dessus ; la liste a aussi un retrait en bas : tous deux comptent dans la hauteur de défilement.
        const naturel = kids[kids.length - 1]!.getBoundingClientRect().bottom - kids[0]!.getBoundingClientRect().top + parseFloat(getComputedStyle(kids[0]!).marginTop) + parseFloat(getComputedStyle(ul).paddingBottom);
        return { sh: ul.scrollHeight, ch: ul.clientHeight, sw: ul.scrollWidth, cw: ul.clientWidth, naturel, barre: (ul as HTMLElement).offsetWidth - ul.clientWidth };
      });
      expect(m.barre, 'aucun ascenseur visible').toBe(0);
      expect(m.sw, 'aucun debordement horizontal').toBe(m.cw);
      const page_ = await page.evaluate(() => ({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth, sh: document.documentElement.scrollHeight, ch: document.documentElement.clientHeight }));
      expect(page_.sw).toBe(page_.cw);
      expect(page_.sh).toBe(page_.ch);
      if (m.naturel <= m.ch + 0.5) {
        expect(m.sh, 'tout tient : rien ne depasse de la hauteur de defilement').toBe(m.ch);
        const b = (await page.locator('#calques').boundingBox())!;
        await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
        await page.mouse.wheel(0, 120);
        await page.waitForTimeout(150);
        expect(await page.locator('#calques').evaluate((e) => e.scrollTop), 'la molette ne defile pas').toBe(0);
      } else {
        // Le contenu ne tient pas vraiment : le defilement reste possible, sans ascenseur visible.
        expect(m.sh).toBeGreaterThan(m.ch);
      }
      // Garde : aux tailles ou la liste a de la place (3440 x 1440), le cas « tout tient » est bien celui mesure.
      // Exception : en commandes tactiles (36 px) avec la Webcam depliee, la section « Raccourci » ajoutee sous « Scene » prend la place : le defilement reste alors possible (branche else ci-dessus).
      if (w === 3440 && !(deplie && info.project.name === 'main-ipad')) expect(m.naturel).toBeLessThanOrEqual(m.ch + 0.5);
    });
  }
}

// ---- 2. Selection identique pour chaque type de calque ----------------------------------------------------------------
for (const nomScene of ['Jeu + Webcam', 'Démarrage']) {
  test(`2. ${nomScene} : chaque ligne se selectionne et se surligne comme Tchat, une seule a la fois, le second clic la relache`, async ({ page }) => {
    await ouvrir(page, '?tchat=1');
    await scene(page, nomScene).click();
    await fini(page);
    const lignes = page.locator('#calques > li.calque');
    const n = await lignes.count();
    const rendu = (l: Locator) => l.evaluate((li) => {
      const c = getComputedStyle(li);
      const nom = getComputedStyle(li.querySelector('.calque-bouton')!);
      const ic = getComputedStyle(li.querySelector('.calque-icone')!);
      return { fond: c.backgroundColor, ombre: c.boxShadow, graisse: nom.fontWeight, icone: ic.color };
    });
    await nomBouton(page, 'Tchat').click();
    await fini(page);
    const ref = await rendu(ligne(page, 'Tchat'));
    expect(canaux(ref.icone)).toEqual(ACCENT);
    await nomBouton(page, 'Tchat').click();
    await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(0);
    const vus: string[] = [];
    for (let i = 0; i < n; i += 1) {
      const li = lignes.nth(i);
      const nom = (await li.locator('.calque-bouton .calque-nom, .calque-etiquette .calque-nom').first().textContent()) ?? '';
      vus.push(nom);
      const b = li.locator('button.calque-bouton');
      await expect(b, `${nom} : un bouton qui choisit la ligne`).toHaveCount(1);
      await b.click();
      await fini(page);
      await expect(page.locator('#calques > li[aria-current="true"]'), `${nom} : une seule ligne choisie`).toHaveCount(1);
      await expect(li).toHaveAttribute('aria-current', 'true');
      await expect(b).toHaveAttribute('aria-pressed', 'true');
      expect(await rendu(li), `${nom} : meme surlignage que Tchat`).toEqual(ref);
      // Un autre choix remplace le premier.
      const autre = lignes.nth((i + 1) % n).locator('button.calque-bouton');
      await autre.click();
      await fini(page);
      await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(1);
      await expect(li).not.toHaveAttribute('aria-current', 'true');
      await autre.click();
      await expect(page.locator('#calques > li[aria-current="true"]'), 'le second clic relache').toHaveCount(0);
      // Au clavier : Entree puis Espace.
      await b.focus();
      await page.keyboard.press('Enter');
      await expect(li).toHaveAttribute('aria-current', 'true');
      await page.keyboard.press('Space');
      await expect(li).not.toHaveAttribute('aria-current', 'true');
    }
    // Musique et Transition ont quitté la liste (section Scène) : les rangs fixes restent Tchat et Alerte de sub.
    for (const attendu of ['Tchat', 'Alerte de sub']) expect(vus).toContain(attendu);
    for (const absent of ['Musique', 'Transition']) expect(vus).not.toContain(absent);
  });
}

// ---- 3. Poignee sur chaque ligne sauf Fond, deplacement au clavier ------------------------------------------------------
test('3. plus de Monter ni Descendre ; une poignee sur chaque ligne d\'empilement sauf Fond ; fleches haut et bas sur la poignee', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Démarrage').click();
  await fini(page);
  await expect(page.locator('#outil-monter')).toHaveCount(0);
  await expect(page.locator('#outil-descendre')).toHaveCount(0);
  const empile = page.locator('#calques > li.calque-item');
  const n = await empile.count();
  expect(n).toBeGreaterThan(2);
  for (let i = 0; i < n; i += 1) {
    const li = empile.nth(i);
    const fond = await li.evaluate((e) => e.classList.contains('calque-background'));
    const p = li.locator('.calque-poignee');
    if (fond) { await expect(p, 'Fond : pas de poignee').toHaveCount(0); continue; }
    await expect(p).toHaveCount(1);
    await expect(p).toHaveAttribute('tabindex', '0');
    await expect(p).toHaveAttribute('role', 'button');
    expect(await p.getAttribute('aria-label')).toMatch(/^Déplacer /);
    const z = await p.evaluate((e) => { const c = getComputedStyle(e, '::before'); return [parseFloat(c.width), parseFloat(c.height)]; });
    expect(z[0]).toBeGreaterThanOrEqual(43.9);
    expect(z[1]).toBeGreaterThanOrEqual(43.9);
  }
  const ordre = () => page.locator('#calques > li.calque-item .calque-nom').allTextContents();
  const avant = await ordre();
  // Le premier rang ne monte pas ; le dernier (juste au-dessus du Fond) ne descend pas.
  const premier = empile.first().locator('.calque-poignee');
  await premier.focus();
  await page.keyboard.press('ArrowUp');
  expect(await ordre()).toEqual(avant);
  await page.keyboard.press('ArrowDown');
  await expect.poll(ordre).toEqual([avant[1], avant[0], ...avant.slice(2)]);
  // Le focus suit le calque deplace, sur sa poignee.
  await expect(page.locator('#calques > li.calque-item').nth(1).locator('.calque-poignee')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  await expect.poll(ordre).toEqual(avant);
  await expect(page.locator('#calques > li.calque-item').first().locator('.calque-poignee')).toBeFocused();
  // Jamais sous le Fond.
  const derniers = page.locator('#calques > li.calque-item:not(.calque-background)').last().locator('.calque-poignee');
  await derniers.focus();
  for (let k = 0; k < 4; k += 1) await page.keyboard.press('ArrowDown');
  const fin = await ordre();
  expect(fin.at(-1), 'le Fond reste tout en bas').toBe(avant.at(-1));
});

// ---- 4. Reglages de la webcam : section Video du volet de droite ---------------------------------------------------------------
const NOMS_IMAGE = ['Luminosité', 'Contraste', 'Balance des blancs', 'Teinte'];
const dernierReglage = async (page: Page) => (await page.evaluate(() => (window as unknown as { __mock: { calls: Array<{ cmd: string; args: unknown }> } }).__mock.calls.filter((c) => c.cmd === 'set_webcam_image').at(-1)?.args));

test('4. le volet de droite : Audio (le mixeur) puis Video (trois curseurs et Reinitialiser), toujours visibles ; la fiche de la Webcam ne garde que Miroir et Supprimer', async ({ page }) => {
  await ouvrir(page, '?scene=Jeu');
  const volet = page.locator('#console');
  await expect(volet.locator('h2')).toHaveText(['Audio', 'Vidéo', 'Webcam']);
  await expect(page.locator('#image-bouton')).toHaveCount(0);
  for (const nom of NOMS_IMAGE) {
    const c = volet.getByRole('slider', { name: nom, exact: true });
    await expect(c, `${nom} : visible sans calque Webcam`).toBeVisible();
    expect((await c.boundingBox())!.height).toBeGreaterThanOrEqual(43.9);
    await expect(volet.locator(`output[data-valeur="${nom}"]`)).toHaveText('0');
    // Libelle a gauche, curseur au milieu, valeur a droite, sur une seule ligne.
    const g = await volet.locator('.image-ligne', { has: page.getByRole('slider', { name: nom, exact: true }) }).evaluate((l) => {
      const q = (s: string) => l.querySelector(s)!.getBoundingClientRect();
      return { lib: q('label'), val: q('output'), cur: q('input'), ligne: l.getBoundingClientRect() };
    });
    expect(g.lib.x).toBeLessThan(g.cur.x);
    expect(g.cur.x).toBeGreaterThanOrEqual(g.lib.right - 0.5);
    expect(g.val.x).toBeGreaterThanOrEqual(g.cur.right - 0.5);
    expect(Math.abs((g.cur.top + g.cur.bottom) / 2 - (g.lib.top + g.lib.bottom) / 2)).toBeLessThanOrEqual(1);
  }
  await expect(volet.locator('#image-reinit')).toBeVisible();
  expect((await volet.locator('#image-reinit').boundingBox())!.height, 'Reinitialiser : hauteur d\'une commande de panneau (28 px a la souris, 36 au toucher)').toBeGreaterThanOrEqual(27.5);
  // Une valeur changee est appliquee et enregistree comme avant.
  await volet.getByRole('slider', { name: 'Luminosité', exact: true }).focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await page.clock.runFor(100);
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 2, contrast: 0, warmth: 0, tint: 0 });
  await volet.locator('#image-reinit').click();
  await page.clock.runFor(100);
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 0, tint: 0 });
  // La fiche : Miroir et Supprimer, rien d'autre.
  await scene(page, 'Jeu + Webcam').click();
  await nomBouton(page, 'Webcam').click();
  await fini(page);
  const fiche = page.locator('#calques');
  await expect(fiche.locator('#outil-miroir')).toBeVisible();
  await expect(fiche.locator('#outil-supprimer')).toBeVisible();
  await expect(fiche.locator('input[type="range"]')).toHaveCount(0);
  await expect(fiche.locator('#image-panneau')).toHaveCount(0);
  await expect(fiche.getByText('Image', { exact: true })).toHaveCount(0);
});

for (const [w, h] of [[1440, 900], [2560, 1080], [3440, 1440], [1024, 1366], [390, 844]] as const) {
  test(`4. volet de droite ${w} x ${h} : aucun debordement, Audio identique (colonnes, tailles) et Video entiere dans le volet`, async ({ page, hasTouch }) => {
    await page.setViewportSize({ width: w, height: h });
    await ouvrir(page, '?vocal=oui');
    await fini(page);
    const m = await page.locator('#console').evaluate((c) => {
      const r = c.getBoundingClientRect();
      const fils = [...c.querySelectorAll('.tranche:not([hidden]), .image-ligne, #image-reinit, h2')].map((e) => { const b = e.getBoundingClientRect(); return { x: b.x - r.x, w: b.width, right: b.right - r.right, bottom: b.bottom - r.bottom }; });
      return { sw: c.scrollWidth, cw: c.clientWidth, sh: c.scrollHeight, ch: c.clientHeight, fils, tranches: [...c.querySelectorAll('.tranche:not([hidden])')].map((t) => { const b = t.getBoundingClientRect(); return [Math.round(b.width), Math.round(b.height)]; }) };
    });
    expect(m.sw, 'aucun debordement horizontal du volet').toBe(m.cw);
    // Audio, Vidéo et Webcam demandent 1000 px de haut a la souris, 1070 au doigt : en dessous, le volet defile.
    if (h >= (hasTouch ? 1200 : 1080) || w < 1000) expect(m.sh, 'aucun debordement vertical du volet').toBeLessThanOrEqual(m.ch);
    for (const f of m.fils) {
      expect(f.right, 'dans le volet').toBeLessThanOrEqual(0.5);
      expect(f.x).toBeGreaterThanOrEqual(-0.5);
    }
    // Les tranches du mixeur gardent leur taille de la v0.1.93 (rangees : corps de 26 dvh borne a 144 - 216 px).
    for (const [tw, th] of m.tranches) { expect(tw).toBeGreaterThan(40); expect(th).toBeGreaterThan(200); }
    const page_ = await page.evaluate(() => ({ sw: document.documentElement.scrollWidth, cw: document.documentElement.clientWidth }));
    expect(page_.sw).toBe(page_.cw);
  });
}

// ---- 5. Curseurs de la Webcam reduits d'environ 40 % --------------------------------------------------------------------------
test('5. curseurs de la Video : capuchon et piste a 0,6 fois la v0.1.93 (22 x 40 et 4 px), zone de prise de 44 px, mixeur inchange', async ({ page }) => {
  await ouvrir(page);
  const m = await page.evaluate(() => {
    const thumb = (sel: string) => {
      const e = document.querySelector(sel)!;
      const regles: CSSStyleRule[] = [];
      for (const f of document.styleSheets) for (const r of f.cssRules) if (r instanceof CSSStyleRule && /::-webkit-slider-thumb/.test(r.selectorText) && r.selectorText.split(',').some((x) => e.matches(x.trim().replace(/::-webkit-slider-thumb$/, '')))) regles.push(r);
      const c = getComputedStyle(e);
      return { w: regles[0]!.style.width, h: regles[0]!.style.height, l: c.getPropertyValue('--capuchon-l').trim(), taille: c.backgroundSize, haut: (e as HTMLElement).getBoundingClientRect().height };
    };
    return { image: thumb('#image-brightness'), mixeur: thumb('#vol-mic') };
  });
  expect(m.image.w).toBe('13px');
  expect(m.image.l, 'longueur du capuchon (22 x 40 x 0,6, arrondi)').toBe('24px');
  expect(m.image.taille).toBe('100% 2.4px');
  expect(m.image.haut, 'zone de prise').toBeGreaterThanOrEqual(44);
  expect(m.mixeur.l).toBe('40px');
  expect(m.mixeur.h).toBe('22px');
  expect(m.mixeur.taille).toBe('4px 100%');
});

// ---- 6. Touche On/Off a 0,85 x la largeur et 0,80 x la hauteur ----------------------------------------------------------------
test('6. touche On/Off : 0,85 de la largeur de la v0.1.93 et la hauteur d\'une commande de panneau (28 / 36), texte, halo et largeur egale inchanges', async ({ page, isMobile, hasTouch }) => {
  await ouvrir(page, '?vocal=oui');
  const lire = () => page.locator('.btn-muet').evaluateAll((bs) => bs.map((b) => {
    const r = b.getBoundingClientRect();
    const pied = b.parentElement!.getBoundingClientRect();
    const cs = getComputedStyle(b);
    const z = getComputedStyle(b, '::before');
    return { w: r.width, h: r.height, pied: pied.width, fs: cs.fontSize, ombre: cs.boxShadow, zw: parseFloat(z.width), zh: parseFloat(z.height), id: b.id };
  }));
  const on = (await lire()).filter((b) => b.w > 0);
  const tactile = isMobile || hasTouch;
  for (const b of on) {
    expect(Math.abs(b.w - 0.85 * b.pied), `${b.id} largeur`).toBeLessThanOrEqual(0.5);
    expect(Math.abs(b.h - (tactile ? 36 : 28)), `${b.id} hauteur (--h-compact : ${tactile ? 36 : 28})`).toBeLessThanOrEqual(0.5);
    expect(b.fs, 'texte inchange').toBe('14px');
    expect(b.zw).toBeGreaterThanOrEqual(43.9);
    expect(b.zh).toBeGreaterThanOrEqual(43.9);
    expect(b.ombre, 'halo conserve').not.toBe('none');
  }
  const [mic] = on;
  // Off : meme largeur, halo rouge.
  await page.locator('#muet-mic').click();
  await expect(page.locator('#muet-mic')).toHaveText('Off');
  await fini(page);
  const off = await lire();
  expect(off[0]!.w).toBe(mic!.w);
  expect(off[0]!.h).toBe(mic!.h);
  expect(off[0]!.fs).toBe('14px');
  expect(off[0]!.ombre).not.toBe(mic!.ombre);
});

// ---- 7. Scene active : violet hors direct, rouge en direct ------------------------------------------------------------------------
test('7. scene active : contour, halo, numero, nom et pictogrammes violets hors direct, rouges en direct, meme geometrie', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu + Webcam').click();
  await page.mouse.move(1, 1);
  await fini(page);
  const lire = () => scene(page, 'Jeu + Webcam').evaluate((b) => {
    const a = getComputedStyle(b, '::after');
    const cs = getComputedStyle(b);
    const col = (sel: string, p: 'color' | 'backgroundColor') => getComputedStyle(b.querySelector(sel)!)[p];
    return { contour: a.borderTopColor, epaisseur: a.borderTopWidth, ombre: cs.boxShadow, numeroFond: col('.scene-numero', 'backgroundColor'), nom: col('.scene-nom', 'color'), pictos: col('.scene-pictos', 'color'), w: b.getBoundingClientRect().width, h: b.getBoundingClientRect().height };
  });
  const hors = await lire();
  expect(canaux(hors.contour)).toEqual(ACCENT);
  expect(proche(canaux(hors.ombre), ACCENT), 'halo violet').toBe(true);
  expect(canaux(hors.numeroFond)).toEqual(ACCENT);
  expect(proche(canaux(hors.nom), ACCENT)).toBe(true);
  expect(proche(canaux(hors.pictos), ACCENT)).toBe(true);
  await page.locator('#direct').click();
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'streaming');
  await page.mouse.move(1, 1);
  await fini(page);
  const en = await lire();
  expect(canaux(en.contour)).toEqual(DANGER);
  expect(proche(canaux(en.ombre), DANGER), 'halo rouge').toBe(true);
  expect(canaux(en.numeroFond)).toEqual(DANGER);
  expect(en.epaisseur).toBe(hors.epaisseur);
  expect([en.w, en.h]).toEqual([hors.w, hors.h]);
  // L'enseigne ON AIR ne change pas.
  await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true');
});
