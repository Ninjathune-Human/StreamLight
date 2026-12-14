// Lot B (composants), tests du cahier : 1 interrupteur, 2 choix de Parametres, 3 surfaces flottantes, 4 curseurs, 5 Monter et Descendre,
// plus l'ajout au lot B (titre « StreamLight » de l'en-tete iPhone). Cahier : docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md.
// Projets main-desktop (souris) et main-ipad (tactile) ; le test 1 ouvre lui-meme un contexte a la souris et un au toucher.
import { devices as appareils, expect, test, type Page } from '@playwright/test';

const { defaultBrowserType: _ignore1, ...IPAD } = appareils['iPad Pro 11'];
const { defaultBrowserType: _ignore2, ...BUREAU } = appareils['Desktop Chrome'];
import { MockBackend, msg } from './mock-backend';

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const scene = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const ligneDe = (page: Page, nom: string | RegExp) => page.locator('#calques > li', { has: page.locator('.calque-bouton', { hasText: nom }) });
const tactile = (page: Page) => page.evaluate(() => matchMedia('(pointer: coarse)').matches);

// ---- 1. Interrupteur -------------------------------------------------------------------------------------------

interface MesureInterrupteur {
  piste: { w: number; h: number; rayon: string; fond: string; ombre: string; transition: string };
  bouton: { w: number; h: number; x: number; y: number; rayon: string; fond: string; transition: string; translation: string };
  zone: { w: number; h: number };
  attendu: { off: string; on: string; boutonOff: string; boutonOn: string };
}

/** Mesure un interrupteur dans la page : etat eteint puis allume (les couleurs sont lues sur les elements, les attendus sur les jetons). */
async function mesurerInterrupteur(page: Page, sel: { racine: string; piste: string; bouton: string; surBouton: boolean }, jetonBoutonOn: string): Promise<{ off: MesureInterrupteur; on: MesureInterrupteur }> {
  const lire = (etat: 'off' | 'on') =>
    page.evaluate(
      ({ s, etat, jetonBoutonOn }) => {
        const racine = document.querySelector<HTMLElement>(s.racine)!;
        const piste = racine.querySelector<HTMLElement>(s.piste)!;
        const cible = s.bouton ? piste.querySelector<HTMLElement>(s.bouton) ?? piste : piste;
        const surBouton = s.surBouton;
        // Le bouton rond est soit un element, soit le pseudo-element ::after de la piste.
        const bouton = surBouton ? getComputedStyle(piste, '::after') : getComputedStyle(cible);
        const pc = getComputedStyle(piste);
        const sonde = (jeton: string, prop: 'backgroundColor' = 'backgroundColor') => {
          const d = document.createElement('div');
          d.style.background = `var(${jeton})`;
          document.body.append(d);
          const v = getComputedStyle(d)[prop];
          d.remove();
          return v;
        };
        const pr = piste.getBoundingClientRect();
        const rr = racine.getBoundingClientRect();
        const avant = getComputedStyle(racine, '::before');
        const hAvant = parseFloat(avant.height);
        return {
          piste: { w: pr.width, h: pr.height, rayon: pc.borderTopLeftRadius, fond: pc.backgroundColor, ombre: pc.boxShadow, transition: `${pc.transitionProperty} | ${pc.transitionDuration} | ${pc.transitionTimingFunction}` },
          bouton: {
            w: parseFloat(bouton.width), h: parseFloat(bouton.height), x: parseFloat(bouton.left), y: parseFloat(bouton.top), rayon: bouton.borderTopLeftRadius, fond: bouton.backgroundColor,
            transition: `${bouton.transitionProperty} | ${bouton.transitionDuration} | ${bouton.transitionTimingFunction}`, translation: bouton.translate,
          },
          zone: { w: rr.width, h: Number.isFinite(hAvant) ? Math.max(rr.height, hAvant) : rr.height },
          attendu: { off: sonde('--line'), on: sonde('--accent'), boutonOff: sonde('--text-2'), boutonOn: sonde(jetonBoutonOn) },
          etat,
        };
      },
      { s: sel, etat, jetonBoutonOn },
    ) as Promise<MesureInterrupteur>;
  // Point de depart eteint : un interrupteur deja allume est d'abord eteint.
  if ((await page.locator(sel.racine).getAttribute('aria-checked')) === 'true') {
    await page.locator(sel.racine).click();
    await page.waitForTimeout(400);
  }
  const off = await lire('off');
  await page.locator(sel.racine).click();
  await page.waitForTimeout(400);
  const on = await lire('on');
  return { off, on };
}

for (const pointeur of ['souris', 'toucher'] as const) {
  test(`1. interrupteur (${pointeur}) : memes dimensions, rayon, couleurs par jeton et transition dans l'application et sur la page de tchat`, async ({ browser }, info) => {
    test.skip(info.project.name !== 'main-desktop', 'ce test ouvre ses propres contextes, une seule fois');
    const base = 'http://127.0.0.1:4391';
    const profil = pointeur === 'toucher' ? { ...IPAD, colorScheme: 'dark' as const } : { ...BUREAU, viewport: { width: 1440, height: 900 }, colorScheme: 'dark' as const };
    // Application : l'interrupteur de la ligne Webcam (afficher / masquer), eteint puis allume.
    const ctxApp = await browser.newContext({ ...profil, locale: 'fr-FR' });
    const app = await ctxApp.newPage();
    await app.goto(base + '/');
    await expect(app.locator('#scenes .scene-btn')).toHaveCount(6);
    await app.evaluate(() => document.fonts.ready.then(() => undefined));
    await scene(app, 'Jeu + Webcam').click();
    // Ligne Webcam de « Jeu + Webcam » : la cinquieme (Tchat, Alerte de sub, Musique, Transition, puis Webcam).
    await expect(app.locator('#calques > li:nth-child(5) .calque-bouton')).toHaveText('Webcam');
    const racineApp = '#calques > li:nth-child(5) .calque-ligne > .calque-interrupteur';
    const a = await mesurerInterrupteur(app, { racine: racineApp, piste: '.interrupteur-piste', bouton: '', surBouton: true }, '--blanc');
    expect(await app.locator(racineApp).getAttribute('aria-checked')).toBe('true');
    // Page de tchat (meme pointeur), options ouvertes.
    const be = new MockBackend();
    await be.start();
    const ctxChat = await browser.newContext({ ...profil, locale: 'fr-FR' });
    const chat = await ctxChat.newPage();
    await chat.route('https://static-cdn.jtvnw.net/**', (r) => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="56" height="56"/>' }));
    await chat.goto(be.url());
    await expect(chat.locator('#etat')).toContainText('Connecté');
    be.push(msg('alice', 'Salut'));
    await expect(chat.locator('.m')).toHaveCount(1);
    await chat.locator('#options-bouton').click();
    const c = await mesurerInterrupteur(chat, { racine: '#bots-interrupteur', piste: '.piste', bouton: '.bouton-piste', surBouton: false }, '--on-accent');

    const grand = pointeur === 'toucher';
    const dims = grand ? { w: 48, h: 28, b: 24, dx: 20 } : { w: 34, h: 20, b: 16, dx: 14 };
    for (const [nom, m] of [['application', a], ['tchat', c]] as const) {
      // Eteint : piste en pilule de la taille du cahier, bouton rond a 2 px du bord, jetons du cahier.
      expect(m.off.piste.w, `${nom} piste largeur`).toBe(dims.w);
      expect(m.off.piste.h, `${nom} piste hauteur`).toBe(dims.h);
      expect(m.off.piste.rayon, `${nom} piste rayon`).toBe('999px');
      expect(m.off.piste.fond, `${nom} piste eteinte`).toBe(m.off.attendu.off);
      expect(m.off.piste.ombre, `${nom} sans anneau`).toBe('none');
      expect(m.off.bouton.w, `${nom} bouton largeur`).toBe(dims.b);
      expect(m.off.bouton.h, `${nom} bouton hauteur`).toBe(dims.b);
      expect(m.off.bouton.rayon, `${nom} bouton rond`).toBe('50%');
      expect(m.off.bouton.fond, `${nom} bouton eteint`).toBe(m.off.attendu.boutonOff);
      expect(m.off.bouton.x, `${nom} bouton a 2 px du bord`).toBe(2);
      expect(m.off.bouton.y, `${nom} bouton a 2 px du haut`).toBe(2);
      // Allume : piste d'accent, bouton deplace de (largeur - bouton - 4) px.
      expect(m.on.piste.fond, `${nom} piste allumee`).toBe(m.on.attendu.on);
      expect(m.on.bouton.fond, `${nom} bouton allume`).toBe(m.on.attendu.boutonOn);
      expect(m.on.bouton.translation, `${nom} deplacement`).toBe(`${dims.dx}px`);
      // Zone de clic d'au moins 44 x 44.
      expect(m.off.zone.w, `${nom} zone de clic, largeur`).toBeGreaterThanOrEqual(44);
      expect(m.off.zone.h, `${nom} zone de clic, hauteur`).toBeGreaterThanOrEqual(44);
    }
    // Meme transition des deux cotes : piste en fond, bouton en deplacement et fond, duree --dur-etat, courbe --ease-out.
    expect(c.off.piste.transition).toBe(a.off.piste.transition);
    expect(c.off.bouton.transition).toBe(a.off.bouton.transition);
    expect(a.off.bouton.transition).toMatch(/^translate, background-color, scale \| 0\.15s, 0\.15s, 0\.1s \| cubic-bezier\(0\.23, 1, 0\.32, 1\)/);
    await ctxApp.close();
    await ctxChat.close();
    await be.stop();
  });
}

// ---- 2. Choix de Parametres -------------------------------------------------------------------------------------

test('2. Parametres : Camera, Micro et Vocal ont la meme hauteur, le meme rayon et la meme structure ; un nom long reste dans sa pastille et se lit dans title', async ({ page }) => {
  await open(page, '?vocal=oui&long=1');
  await page.locator('#reglages-bouton').click();
  const lire = (id: string) =>
    page.evaluate((id) => {
      const b = document.getElementById(`${id}-bouton`)!;
      const c = getComputedStyle(b);
      const nom = document.getElementById(`${id}-nom`)!;
      const r = b.getBoundingClientRect();
      const n = nom.getBoundingClientRect();
      const colonne = b.closest('dd')!.getBoundingClientRect();
      return {
        h: r.height, rayon: c.borderTopLeftRadius, variante: b.dataset.variant, classes: [...b.classList].sort().join(' '),
        enfants: [...b.children].map((e) => e.tagName.toLowerCase() + (e.classList.contains('encoche') ? '.encoche' : '')).join(' '),
        police: c.fontSize, ombre: c.boxShadow, nom: nom.textContent, title: b.title, ellipse: getComputedStyle(nom).textOverflow,
        dedans: r.left >= colonne.left - 0.5 && r.right <= colonne.right + 0.5 && n.right <= r.right + 0.5 && n.left >= r.left - 0.5,
        coupe: nom.scrollWidth > nom.clientWidth, encoche: !!b.querySelector('.encoche'), placeY: r.top,
      };
    }, id);
  const compact = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--h-compact')) || (matchMedia('(pointer: coarse)').matches ? 36 : 28));
  // Noms longs : micro (mock long=1), sortie vocale et camera choisis par le menu.
  await page.locator('#micro-bouton').click();
  await page.locator('#micro-menu [role="option"]', { hasText: 'périphérique virtuel au nom très long' }).click();
  await page.locator('#vocal-bouton').click();
  await page.locator('#vocal-menu [role="option"]', { hasText: 'Casque pour téléphone' }).click();
  await page.locator('#camera-bouton').click();
  await page.locator('#camera-menu [role="option"]', { hasText: 'Caméra virtuelle Windows' }).click();
  const m = { camera: await lire('camera'), micro: await lire('micro'), vocal: await lire('vocal') };
  for (const [id, v] of Object.entries(m)) {
    expect(v.h, `${id} : hauteur --h-compact`).toBeCloseTo(compact, 0);
    expect(v.dedans, `${id} : le nom reste dans la pastille`).toBe(true);
    expect(v.encoche, `${id} : encoche`).toBe(true);
    expect(v.ellipse, `${id} : ellipse`).toBe('ellipsis');
    expect(v.title, `${id} : nom complet dans title`).toBe(v.nom);
    expect(v.coupe, `${id} : un nom long est coupe par l'ellipse`).toBe(true);
  }
  for (const k of ['h', 'rayon', 'variante', 'classes', 'enfants', 'police', 'ombre', 'ellipse'] as const) {
    expect(m.micro[k], `micro = camera (${k})`).toEqual(m.camera[k]);
    expect(m.vocal[k], `vocal = camera (${k})`).toEqual(m.camera[k]);
  }
  // L'encoche pivote a l'ouverture, et la commande garde sa place (meme ordre dans la liste).
  await page.locator('#camera-bouton').click();
  await expect(page.locator('#camera-menu')).toBeVisible();
  await page.waitForTimeout(350);
  const rot = await page.locator('#camera-bouton .encoche').evaluate((e) => getComputedStyle(e).rotate);
  expect(rot).toBe('180deg');
  const ordre = await page.locator('.reglages-liste > div > dt').allTextContents();
  expect(ordre.slice(0, 4)).toEqual(['Caméra', 'Micro', 'Vocal', 'Format']);
});

// ---- 3. Surface flottante ---------------------------------------------------------------------------------------

test('3. surfaces flottantes : fond, filet, ombre et rayon identiques sur chaque menu ouvert ; marge de 4 px et options de rayon 8 pour un menu d\'options, 16 px pour un panneau', async ({ page }) => {
  const vus: string[] = [];
  const lire = async (sel: string, nom: string, genre: 'options' | 'panneau') => {
    const r = await page.evaluate(async (sel) => {
      // Un menu qui s'ouvre grandit de .97 a 1 (C2) : on lit les hauteurs une fois la transition terminee.
      await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); 
      await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
      const m = document.querySelector<HTMLElement>(sel)!;
      const c = getComputedStyle(m);
      const sonde = (jeton: string) => { const d = document.createElement('div'); d.style.background = `var(${jeton})`; document.body.append(d); const v = getComputedStyle(d).backgroundColor; d.remove(); return v; };
      const h = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--h')) || 0;
      const options = [...m.querySelectorAll<HTMLElement>(':scope > .btn, :scope .pf-cat-opt')].filter((o) => o.getBoundingClientRect().width > 0 && !o.matches('.pf-ico'));
      return {
        fond: c.backgroundColor, surface: sonde('--surface'), ombre: c.boxShadow, rayon: c.borderTopLeftRadius, gap: c.rowGap,
        padding: [c.paddingTop, c.paddingRight, c.paddingBottom, c.paddingLeft],
        options: options.map((o) => ({ h: o.getBoundingClientRect().height, rayon: getComputedStyle(o).borderTopLeftRadius })),
        hJeton: h,
      };
    }, sel);
    vus.push(nom);
    expect(r.fond, `${nom} : fond --surface`).toBe(r.surface);
    expect(r.rayon, `${nom} : rayon --r-3`).toBe('12px');
    if (genre === 'options') {
      expect(r.padding, `${nom} : marge de 4 px`).toEqual(['4px', '4px', '4px', '4px']);
      expect(r.gap, `${nom} : ecart de 2 px`).toBe('2px');
      expect(r.options.length, `${nom} : des options`).toBeGreaterThan(0);
      for (const o of r.options) {
        expect(o.rayon, `${nom} : options de rayon --r-2`).toBe('8px');
      }
    } else {
      expect(r.padding.slice(0, 2), `${nom} : marge de 16 px en haut et a droite`).toEqual(['16px', '16px']);
      expect(r.padding[3], `${nom} : marge de 16 px a gauche`).toBe('16px');
    }
    return r;
  };
  const hauteurOptions = async (sel: string) => (await lire(sel, sel, 'options')).options.map((o) => o.h);
  const reference: { ombre?: string } = {};
  const memeOmbre = (nom: string, ombre: string) => {
    reference.ombre ??= ombre;
    expect(ombre, `${nom} : meme ombre que les autres surfaces`).toBe(reference.ombre);
  };
  await open(page, '?profils=trois&vocal=oui&long=1');
  const h = await page.evaluate(() => (matchMedia('(pointer: coarse)').matches ? 44 : 36));
  // Menu de la scene, puis Parametres (panneau) et ses quatre menus.
  await page.locator('#fiche-menu-bouton').click();
  for (const o of await hauteurOptions('#fiche-menu')) expect(o, 'menu de la scene : hauteur --h').toBe(h);
  memeOmbre('fiche', (await lire('#fiche-menu', 'menu de la scene', 'options')).ombre);
  await page.keyboard.press('Escape');
  await page.locator('#reglages-bouton').click();
  memeOmbre('parametres', (await lire('#reglages-panneau', 'panneau Parametres', 'panneau')).ombre);
  for (const id of ['camera', 'micro', 'vocal', 'format']) {
    await page.locator(`#${id}-bouton`).click();
    await expect(page.locator(`#${id}-menu`)).toBeVisible();
    const r = await lire(`#${id}-menu`, `menu ${id}`, 'options');
    for (const o of r.options) expect(o.h, `menu ${id} : hauteur --h`).toBe(h);
    memeOmbre(id, r.ombre);
    await page.locator(`#${id}-bouton`).click();
  }
  await page.keyboard.press('Escape');
  // Pastilles des calques.
  await scene(page, 'Pause').click();
  for (const id of ['transition', 'musique', 'theme']) {
    await page.locator(`#${id}-bouton`).click();
    await expect(page.locator(`#${id}-menu`)).toBeVisible();
    const r = await lire(`#${id}-menu`, `menu ${id}`, 'options');
    for (const o of r.options) expect(o.h, `menu ${id} : hauteur --h`).toBe(h);
    memeOmbre(id, r.ombre);
    await page.keyboard.press('Escape');
  }
  // Panneau des profils, menu du profil, liste des categories.
  await page.locator('#twitch-etat').click();
  memeOmbre('profils', (await lire('#twitch-menu', 'panneau des profils', 'panneau')).ombre);
  await page.locator('#pf-liste .pf-radio').first().click();
  await page.locator('#pf-liste [aria-controls="pf-menu"]').first().click();
  await expect(page.locator('#pf-menu')).toBeVisible();
  const pm = await lire('#pf-menu', 'menu du profil', 'options');
  for (const o of pm.options) expect(o.h, 'menu du profil : hauteur --h').toBe(h);
  memeOmbre('pf-menu', pm.ombre);
  await page.keyboard.press('Escape');
  await page.locator('#pf-cat').click();
  await page.locator('#pf-cat-champ').fill('wo');
  await expect(page.locator('#pf-cat-liste .pf-cat-opt').first()).toBeVisible();
  const cat = await lire('#pf-cat-menu', 'liste des categories', 'options');
  for (const o of cat.options) expect(o.h, 'categories : hauteur --h').toBe(h);
  memeOmbre('categories', cat.ombre);
  expect(vus.length).toBeGreaterThanOrEqual(11);
});

// ---- 4. Curseurs ------------------------------------------------------------------------------------------------

test('4. curseurs : le capuchon et la piste de l\'Image de la webcam sont ceux du mixeur ; les fleches du clavier changent toujours la valeur', async ({ page }) => {
  await open(page);
  await scene(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await ligneDe(page, 'Webcam').locator('#image-bouton').click();
  await expect(page.locator('#image-panneau')).toBeVisible();
  // Chromium ne resout pas le style calcule d'un pseudo-element de curseur : le capuchon se verifie par ses regles (une seule regle
  // pour le mixeur et pour Image) et par la largeur --capuchon-l qui s'y applique, la piste par le style calcule de l'element.
  const lire = (sel: string) =>
    page.locator(sel).evaluate((e) => {
      const c = getComputedStyle(e);
      const regles: Array<{ sel: string; w: string; h: string; fond: string; rayon: string; ombre: string }> = [];
      for (const f of document.styleSheets) {
        for (const r of f.cssRules) {
          if (r instanceof CSSStyleRule && /::-webkit-slider-thumb/.test(r.selectorText)) {
            regles.push({ sel: r.selectorText, w: r.style.width, h: r.style.height, fond: r.style.background || r.style.backgroundImage, rayon: r.style.borderRadius, ombre: r.style.boxShadow });
          }
        }
      }
      const propre = regles.filter((r) => r.sel.split(',').some((x) => e.matches(x.trim().replace(/::-webkit-slider-thumb$/, ''))));
      return {
        type: (e as HTMLInputElement).type,
        capuchon: c.getPropertyValue('--capuchon-l').trim(),
        regles: propre.map(({ sel: _s, ...r }) => r),
        piste: { fond: c.backgroundImage, rayon: c.borderTopLeftRadius },
        apparence: c.appearance,
      };
    });
  const mixeur = await lire('#vol-mic');
  const image = await lire('#image-brightness');
  expect(image.type).toBe('range');
  expect(image.apparence, 'curseur natif sans apparence systeme').toBe(mixeur.apparence);
  expect(mixeur.regles.length, 'une regle de capuchon').toBeGreaterThan(0);
  expect(mixeur.regles.length, 'une seule regle de capuchon pour le mixeur').toBe(1);
  // Correction en tete du lot C : le capuchon d'Image est celui du mixeur tourne d'un quart de tour (22 de large sur 40 de haut, bande de prise verticale),
  // avec les memes jetons (fond, ombre, rayon) ; la regle d'Image n'est donc plus la regle du mixeur mais son pendant.
  expect(image.regles.length, 'une regle de capuchon pour Image').toBe(1);
  const [rm] = mixeur.regles;
  const [ri] = image.regles;
  expect(rm.fond, 'le capuchon porte le degrade du mixeur').toContain('linear-gradient');
  expect(ri.fond, 'le capuchon d\'Image porte le meme degrade, tourne').toBe(rm.fond.replace('linear-gradient(', 'linear-gradient(to right,'));
  expect(ri.ombre, 'meme ombre').toBe(rm.ombre);
  expect(ri.rayon, 'meme rayon').toBe(rm.rayon);
  expect(image.capuchon, 'meme longueur de capuchon').toBe(mixeur.capuchon);
  expect(image.capuchon).toBe('40px');
  expect(rm.h).toBe('22px');
  expect(ri.w, 'largeur 22 sur le curseur horizontal').toBe('22px');
  expect(ri.h, 'hauteur 40 sur le curseur horizontal').toBe('var(--capuchon-l)');
  expect(image.piste, 'meme piste').toEqual(mixeur.piste);
  // Anneau de focus : le meme que celui du curseur du mixeur.
  await page.keyboard.press('Shift');
  const anneau = (sel: string) => page.locator(sel).evaluate((e) => { (e as HTMLElement).focus(); const c = getComputedStyle(e); return `${c.outlineWidth} ${c.outlineStyle} ${c.outlineColor} ${c.outlineOffset}`; });
  expect(await anneau('#image-brightness')).toBe(await anneau('#vol-mic'));
  // Clavier : les fleches changent la valeur, Debut et Fin vont aux bornes.
  const c = page.locator('#image-contrast');
  await c.focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(c).toHaveValue('2');
  await page.keyboard.press('ArrowLeft');
  await expect(c).toHaveValue('1');
  await page.keyboard.press('End');
  await expect(c).toHaveValue('100');
  await page.keyboard.press('Home');
  await expect(c).toHaveValue('-100');
  // Le capuchon est centre sur la piste (verticalement) et la zone de prise reste de 44 px.
  const b = await c.boundingBox();
  expect(b!.height).toBeGreaterThanOrEqual(44);
});

// ---- 5. Monter et Descendre -------------------------------------------------------------------------------------

test('5. Monter et Descendre : fleches droites (trait et pointe), plus le chevron de l\'encoche ; etat eteint aux extremites conserve', async ({ page }) => {
  await open(page);
  await scene(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  const forme = (sel: string) =>
    page.locator(sel).evaluate((e) => {
      const p = e.querySelector('svg path')!;
      const b = (p as SVGGraphicsElement).getBBox();
      return { d: p.getAttribute('d')!, w: b.width, h: b.height, viewBox: e.querySelector('svg')!.getAttribute('viewBox') };
    });
  const encoche = await page.locator('#reglages-bouton .encoche path').getAttribute('d');
  const monter = await forme('#outil-monter');
  const descendre = await forme('#outil-descendre');
  for (const [nom, f] of [['Monter', monter], ['Descendre', descendre]] as const) {
    expect(f.viewBox, `${nom} : meme boite que les icones`).toBe('0 0 20 20');
    expect(f.d, `${nom} : plus le trace de l'encoche`).not.toBe(encoche);
    expect(f.d, `${nom} : plus un chevron`).not.toMatch(/^M5 (8l5 5 5-5|12l5-5 5 5)$/);
    expect(f.d, `${nom} : un trait vertical`).toMatch(/[Vv]/);
    expect(f.h, `${nom} : plus haute que large (trait et pointe)`).toBeGreaterThan(f.w);
  }
  // Deux fleches opposees : Monter pointe vers le haut, Descendre vers le bas.
  expect(monter.d).not.toBe(descendre.d);
  // Extremites : la ligne du haut ne peut pas monter, celle du bas ne peut pas descendre.
  await expect(page.locator('#outil-monter')).toBeDisabled();
  await expect(page.locator('#outil-descendre')).toBeEnabled();
  await ligneDe(page, 'Écran').locator('.calque-bouton').click();
  await expect(page.locator('#outil-monter')).toBeEnabled();
  await expect(page.locator('#outil-descendre')).toBeDisabled();
});

// ---- Ajout au lot B : le titre de l'en-tete iPhone -----------------------------------------------------------------

test('titre « StreamLight » de l\'en-tete iPhone (390 x 844) : il tient dans sa boite, sans changer de taille ni deplacer les commandes voisines', async ({ page }, info) => {
  test.skip(info.project.name !== 'main-desktop', 'la largeur de l\'iPhone est imposee par le test');
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  const lire = () =>
    page.evaluate(() => {
      const t = document.querySelector<HTMLElement>('.titre')!;
      const r = t.getBoundingClientRect();
      const voisin = document.querySelector('.ancre-twitch')!.getBoundingClientRect();
      const direct = document.querySelector('#direct')!.getBoundingClientRect();
      return { scroll: t.scrollWidth, client: t.clientWidth, droite: r.right, voisin: voisin.left, taille: getComputedStyle(t).fontSize, directX: direct.left, directR: direct.right, twitchX: voisin.left };
    });
  const m = await lire();
  expect(m.scroll, 'le texte tient dans la boite du titre').toBeLessThanOrEqual(m.client);
  expect(m.taille, 'taille inchangee').toBe('16px');
  expect(m.droite, 'la boite ne touche pas le voisin').toBeLessThan(m.voisin);
  // Les commandes voisines gardent leur place du lot A (mesuree avant : Twitch a 128, Direct de 202 a 378).
  expect(m.twitchX).toBe(128);
  expect(m.directX).toBe(202);
  expect(m.directR).toBe(378);
});
