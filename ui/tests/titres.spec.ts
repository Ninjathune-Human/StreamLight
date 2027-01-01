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
  // Depuis que « Scène » et « Raccourci » défilent avec la liste, le panneau déplié est visible sans défiler : on part d'une position défilée.
  await page.locator('#calques').evaluate((l) => { l.scrollTop = 60; });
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

// ---------------------------------------------------------------------------------------------------------------------
// Écarts entre sections, retrait de « Détacher », messages d'alerte en bas du volet (spec « espacement, Détacher, avis »)

const AVIS_LONG = 'Le micro et la sortie Vocal sont absents : branchez-les ou choisissez un autre appareil dans Paramètres, puis relancez la détection. Ce message est volontairement long pour tenir sur plusieurs lignes dans la largeur du volet Audio et Vidéo.';

test('4. aucun filet avant « Scène » ; 24 px avant chacun des trois titres de section', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await calme(page);
  const m = await page.evaluate(() => {
    const haut = (s: string) => document.querySelector(s)!.getBoundingClientRect().top;
    const bas = (s: string) => document.querySelector(s)!.getBoundingClientRect().bottom;
    const reglages = getComputedStyle(document.querySelector('#scene-reglages')!);
    const ajouter = getComputedStyle(document.querySelector('#ajouter')!);
    return {
      filetReglages: reglages.borderBlockStartWidth,
      filetAjouter: ajouter.borderBlockEndWidth,
      hr: document.querySelectorAll('.calques-zone hr, .calques-zone [role="separator"]').length,
      avantToutes: haut('#communs-titre') - bas('#fiche-entete'),
      avantCalques: haut('#calques-titre') - bas('#calques > li.calque-alerte'),
      avantScene: haut('#scene-titre') - bas('#ajouter-bouton'),
    };
  });
  expect(m.filetReglages, 'plus de filet au-dessus de la section Scène').toBe('0px');
  expect(m.filetAjouter).toBe('0px');
  expect(m.hr).toBe(0);
  expect(m.avantToutes, 'écart avant « Toutes les scènes »').toBeCloseTo(24, 0);
  expect(m.avantCalques, 'écart avant « Calques »').toBeCloseTo(24, 0);
  expect(m.avantScene, 'écart avant « Scène »').toBeCloseTo(24, 0);
});

test('5. aucun bouton « Détacher » ni « Rattacher » ; l\'en-tête du Résultat ne contient que son titre', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await expect(page.locator('#resultat-detacher')).toHaveCount(0);
  await expect(page.getByRole('button', { name: /détacher|rattacher/i })).toHaveCount(0);
  const entete = page.locator('#vue-resultat > .vue-entete');
  await expect(entete.locator('> *')).toHaveCount(1);
  await expect(entete.locator('> h2')).toHaveText('Résultat');
  await expect(entete.locator('button')).toHaveCount(0);
});

test('6. un message d\'alerte s\'affiche en bas du volet Audio et Vidéo sans rien déplacer, et son long texte va à la ligne', async ({ page, hasTouch }) => {
  await page.setViewportSize({ width: 1440, height: hasTouch ? 1000 : 900 });
  await open(page);
  await calme(page);
  const rects = () => page.evaluate(() => {
    const r = (e: Element) => { const b = e.getBoundingClientRect(); return [b.left, b.top, b.width, b.height].map((v) => Math.round(v * 10) / 10); };
    return {
      plan: r(document.querySelector('#vue-plan')!),
      resultat: r(document.querySelector('#vue-resultat')!),
      reglages: r(document.querySelector('#scene-reglages')!),
      cartes: [...document.querySelectorAll('#scenes .scene-btn')].map(r),
      volet: r(document.querySelector('#console')!),
      video: r(document.querySelector('#console .video')!),
    };
  });
  const avant = await rects();
  await page.evaluate((w) => {
    (window as unknown as { __mock: { getStatus: () => Promise<unknown> } }).__mock.getStatus = async () => ({ streaming: false, webcamPresent: true, loggedIn: true, currentScene: 'Démarrage', warning: w });
  }, AVIS_LONG);
  await expect(page.locator('#avis')).toBeVisible({ timeout: 6000 });
  await calme(page);
  const apres = await rects();
  expect(apres, 'rien ne bouge ni ne change de taille').toEqual(avant);
  const g = await page.evaluate(() => {
    const volet = document.querySelector('#console')!;
    const vr = volet.getBoundingClientRect();
    const avis = document.querySelector('#avis')!;
    const ar = avis.getBoundingClientRect();
    const video = document.querySelector('#console .video')!.getBoundingClientRect();
    const texte = document.querySelector('#avis-texte')!.getBoundingClientRect();
    const bas = document.querySelector('#avis')!.getBoundingClientRect().bottom;
    const bouton = document.querySelector('#avis-fermer')!.getBoundingClientRect();
    const etiquette = document.querySelector('#avis-fermer > span')!.getBoundingClientRect();
    const cs = getComputedStyle(volet);
    return {
      dansVolet: volet.contains(avis),
      sousVideo: ar.top >= video.bottom - 0.5,
      ecartBas: vr.bottom - ar.bottom,
      retrait: parseFloat(cs.paddingBottom) + parseFloat(cs.borderBottomWidth) + parseFloat(getComputedStyle(volet).marginBottom) * 0,
      droiteDansVolet: ar.right <= vr.right + 0.5 && ar.left >= vr.left - 0.5,
      lignes: Math.round(document.querySelector('#avis-texte')!.scrollHeight / parseFloat(getComputedStyle(document.querySelector('#avis-texte')!).lineHeight)),
      boutonSousTexte: bouton.top >= texte.bottom - 0.5 && bouton.bottom <= bas + 0.5,
      alignement: Math.abs(etiquette.left - texte.left),
      rayon: getComputedStyle(avis).borderTopLeftRadius,
      boutonH: bouton.height,
      scrollW: volet.scrollWidth - volet.clientWidth,
    };
  });
  expect(g.dansVolet, 'le bandeau est dans le volet Audio et Vidéo').toBe(true);
  expect(g.sousVideo, 'sous la section Vidéo').toBe(true);
  expect(Math.abs(g.ecartBas - g.retrait), 'son bas touche le bas du volet, au retrait près').toBeLessThanOrEqual(1);
  expect(g.droiteDansVolet, 'il ne dépasse pas du volet').toBe(true);
  expect(g.scrollW, 'le volet ne s\'élargit pas').toBeLessThanOrEqual(0);
  expect(g.lignes, 'le message long va à la ligne').toBeGreaterThan(2);
  expect(g.boutonSousTexte, 'le bouton est sous le texte').toBe(true);
  expect(g.alignement, 'le texte du bouton s\'aligne sur celui du message').toBeLessThanOrEqual(1.5);
  expect(g.rayon).toBe('10px');
});

// Finitions du bandeau d'alerte : fondu quand le texte déborde, « Masquer » aligné sur le texte du message.

async function montrerAvis(page: Page, texte: string): Promise<void> {
  await page.evaluate((w) => {
    (window as unknown as { __mock: { getStatus: () => Promise<unknown> } }).__mock.getStatus = async () => ({ streaming: false, webcamPresent: true, loggedIn: true, currentScene: 'Démarrage', warning: w });
  }, texte);
  await expect(page.locator('#avis-texte')).toHaveText(texte, { timeout: 6000 });
  await calme(page);
}

const fondu = (page: Page): Promise<string> =>
  page.evaluate(() => {
    const s = getComputedStyle(document.querySelector('#avis-texte')!, '::after');
    return s.content === 'none' ? 'absent' : s.opacity;
  });

test('7. un message qui déborde s\'efface en fondu vers le bas, le fondu disparaît en fin de défilement et pour un message court', async ({ page, hasTouch }) => {
  // Hauteur où il reste deux à trois lignes au bandeau sous Audio, Vidéo et Webcam (commandes plus hautes au doigt).
  const juste = hasTouch ? 1290 : 1185;
  await page.setViewportSize({ width: 1440, height: juste });
  await open(page);
  await montrerAvis(page, AVIS_LONG);
  const d = await page.evaluate(() => {
    const t = document.querySelector('#avis-texte')!;
    return { deborde: t.scrollHeight - t.clientHeight };
  });
  expect(d.deborde, 'le message long déborde').toBeGreaterThan(4);
  expect(await fondu(page), 'fondu visible quand il reste du texte en dessous').toBe('1');
  await page.locator('#avis-texte').evaluate((t) => { t.scrollTop = t.scrollHeight; });
  await expect.poll(() => fondu(page), { message: 'plus de fondu en fin de défilement' }).toBe('0');
  await page.locator('#avis-texte').evaluate((t) => { t.scrollTop = 0; });
  await expect.poll(() => fondu(page), { message: 'le fondu revient en remontant' }).toBe('1');
  await page.setViewportSize({ width: 1440, height: 1700 });
  await expect.poll(() => fondu(page), { message: 'pas de fondu quand tout tient' }).toBe('0');
  await page.setViewportSize({ width: 1440, height: 700 });
  await expect.poll(() => page.evaluate(() => {
    const t = document.querySelector('#avis-texte')!;
    return Math.abs(t.clientHeight - parseFloat(getComputedStyle(t).lineHeight)) <= 0.5;
  }), { message: 'au plus petit, le bandeau montre une ligne entière' }).toBe(true);
  expect(await fondu(page), 'la seule ligne visible reste nette').toBe('0');
  await page.setViewportSize({ width: 1440, height: juste });
  await montrerAvis(page, 'Micro absent.');
  expect(await fondu(page), 'pas de fondu pour un message court').toBe('0');
});

test('8. le triangle reste à gauche du message ; les lignes et « Masquer » commencent au même bord que le texte', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 1700 });
  await open(page);
  await montrerAvis(page, AVIS_LONG);
  const g = await page.evaluate(() => {
    const p = document.querySelector('#avis-texte')!;
    const range = document.createRange();
    range.selectNodeContents(p);
    const lignes = [...range.getClientRects()].filter((r) => r.width > 1);
    const gauches = [...new Set(lignes.map((r) => Math.round(r.left)))];
    const etiquette = document.querySelector('#avis-fermer > span')!.getBoundingClientRect();
    const avis = document.querySelector('#avis')!.getBoundingClientRect();
    const tri = getComputedStyle(document.querySelector('#avis')!, '::before');
    const triGauche = avis.left + parseFloat(tri.left);
    return {
      nbLignes: new Set(lignes.map((r) => Math.round(r.top))).size,
      gauches,
      etiquette: etiquette.left,
      triangle: tri.content !== 'none' && tri.width === '10px',
      triDroite: triGauche + 10,
      triGauche,
      avisGauche: avis.left,
      triCentre: avis.top + parseFloat(tri.top) + 5,
      ligne1Centre: lignes[0] ? lignes[0].top + lignes[0].height / 2 : 0,
    };
  });
  expect(g.nbLignes, 'le message tient sur plusieurs lignes').toBeGreaterThan(2);
  expect(g.gauches.length, 'toutes les lignes commencent au même bord').toBe(1);
  expect(Math.abs(g.etiquette - g.gauches[0]!), '« Masquer » commence au bord du texte, pas du triangle').toBeLessThanOrEqual(1);
  expect(g.triangle, 'le triangle est dessiné par le bandeau').toBe(true);
  expect(g.gauches[0]! - g.triDroite, '10 px entre le triangle et le texte').toBeCloseTo(10, 0);
  expect(g.triGauche - g.avisGauche, 'le triangle est à 12 px du bord du bandeau').toBeCloseTo(12, 0);
  expect(Math.abs(g.triCentre - g.ligne1Centre), 'le triangle est centré sur la première ligne').toBeLessThanOrEqual(1);
});
