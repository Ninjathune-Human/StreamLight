// Charte des formes : rayons, hauteurs, zones de toucher, groupes de boutons, libellés, résumés, Paramètres et poignées
// (spec du 19 décembre 2026, section 9 : neuf tests). Fenêtre principale à la souris (1440 x 900) et au toucher (iPad).
// L'API est simulée par `mockApi`.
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

/** Attend la fin des transitions (un menu qui s'ouvre grandit de .97 à 1, un panneau apparaît en fondu) avant de mesurer. */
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
// 1. Inventaire des rayons

/** Mesure, dans la page, tout élément visible qui dessine un fond, un filet ou une ombre, et rend les rayons hors charte. */
async function ecartsDeRayon(page: Page, etat: string): Promise<string[]> {
  await calme(page);
  return page.evaluate((etat) => {
    const sortie = new Set<string>();
    const nom = (e: Element) => `${e.tagName.toLowerCase()}${e.id ? '#' + e.id : ''}${typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().replace(/\s+/g, '.') : ''}`;
    // Zone de texte de plusieurs lignes : le rayon d'un champ d'une ligne (8 px à la souris, 10 au toucher).
    const champ = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--h-compact'));
    const PILULES = '.interrupteur-piste, .calque-interrupteur, .interrupteur-ligne, .calque-poignee, .texte-couleur, .vu-barre, .fader, .image-curseur, .separateur > span, .separateur-h > span, .avis, .alerte';
    const opaque = (c: string) => !(c === 'transparent' || /rgba\(.*,\s*0\)$/.test(c));
    for (const e of document.body.querySelectorAll<HTMLElement>('*')) {
      const r = e.getBoundingClientRect();
      if (r.width < 1 || r.height < 1) continue;
      if (!e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
      const c = getComputedStyle(e);
      const fond = opaque(c.backgroundColor) || c.backgroundImage !== 'none';
      const ombre = c.boxShadow !== 'none';
      const filet = ['Top', 'Right', 'Bottom', 'Left'].some((s) => parseFloat(c[`border${s}Width` as 'borderTopWidth']) > 0 && c[`border${s}Style` as 'borderTopStyle'] !== 'none' && opaque(c[`border${s}Color` as 'borderTopColor']));
      if (!fond && !ombre && !filet) continue;
      // Rayons effectifs des quatre coins : la réduction proportionnelle du rendu (CSS Backgrounds, 5.5) s'applique aux rayons déclarés.
      const brut = (['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'] as const).map((k) => c[`border${k}Radius` as 'borderTopLeftRadius']);
      if (brut.every((v) => v === '50%')) continue;
      const px = brut.map((v) => {
        const [h, vert = h] = v.split(' ');
        return h === vert ? (h!.endsWith('%') ? NaN : parseFloat(h!)) : NaN;
      });
      if (px.some((v) => Number.isNaN(v))) {
        sortie.add(`${etat} : ${nom(e)} : rayon elliptique ou en pourcentage « ${brut.join(' / ')} »`);
        continue;
      }
      const [tl, tr, br, bl] = px as [number, number, number, number];
      const f = Math.min(1, r.width / (tl + tr || Infinity), r.width / (bl + br || Infinity), r.height / (tl + bl || Infinity), r.height / (tr + br || Infinity));
      const effectifs = [tl, tr, br, bl].map((v) => v * f);
      const moitie = Math.min(r.width, r.height) / 2;
      const segment = e.parentElement?.classList.contains('groupe') === true;
      const jaquette = e.classList.contains('pf-jaq') && e.closest('.pf-cat') !== null;
      const zoneDeTexte = e.tagName === 'TEXTAREA';
      // Arrondi doux : toute commande a un rayon de 0,28 x sa hauteur (arrondi au pixel) ; seuls bascules, curseurs, vumètres, poignées
      // et bandeaux gardent la pilule (moitié de la hauteur). Un segment est concentrique à son groupe (rayon du groupe moins 2 px).
      const pilule = e.matches(PILULES);
      const doux = Math.round(0.28 * r.height);
      const douxGroupe = segment ? Math.round(0.28 * e.parentElement!.getBoundingClientRect().height) - 2 : NaN;
      for (const v of effectifs) {
        const permis = [0, 6, 10, 16].some((p) => Math.abs(v - p) <= 0.5)
          || (pilule && Math.abs(v - moitie) <= 0.5)
          || Math.abs(v - doux) <= 0.5
          || (zoneDeTexte && Math.abs(v - Math.round(0.28 * champ)) <= 0.5)
          || (segment && Math.abs(v - douxGroupe) <= 0.5)
          || (jaquette && Math.abs(v - 4) <= 0.5);
        if (!permis) sortie.add(`${etat} : ${nom(e)} (${Math.round(r.width)} x ${Math.round(r.height)}) : rayon ${v.toFixed(1)} px, hors de 0, 6, 10, 16, de 0,28 x la hauteur (${doux}) et, pour une bascule, un curseur, un vumètre ou une poignée, de la moitié de la hauteur (${moitie.toFixed(1)})`);
      }
    }
    return [...sortie];
  }, etat);
}

test('1. inventaire des rayons : chaque forme visible a un rayon de la charte, dans les six états de la spec', async ({ page }) => {
  const ecarts: string[] = [];
  const noter = async (etat: string) => ecarts.push(...(await ecartsDeRayon(page, etat)));
  await open(page, '?profils=trois&vocal=oui');
  await noter('défaut');
  // Calque Texte déplié.
  await open(page);
  await deplierTexte(page);
  await noter('calque Texte déplié');
  await page.locator('#texte-police-bouton').click();
  await expect(page.locator('#texte-police-menu')).toBeVisible();
  await noter('menu des polices');
  // Paramètres ouvert.
  await open(page);
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#reglages-panneau')).toBeVisible();
  await expect(page.locator('#ipad-qr')).toBeVisible();
  await noter('Paramètres ouvert');
  await page.locator('#camera-bouton').click();
  await expect(page.locator('#camera-menu')).toBeVisible();
  await noter('Paramètres, menu de la caméra');
  // Menu Ajouter.
  await open(page);
  await page.locator('#ajouter-bouton').click();
  await expect(page.locator('#ajouter-menu')).toBeVisible();
  await noter('menu Ajouter');
  // Menu du thème.
  await open(page);
  await page.locator('#theme-bouton').click();
  await expect(page.locator('#theme-menu')).toBeVisible();
  await noter('menu du thème');
  // Menu des profils : liste, puis un profil ouvert (titre, catégorie, tags) et le choix de la catégorie.
  await open(page, '?profils=trois&vocal=oui');
  await page.locator('#twitch-etat').click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  await noter('menu des profils');
  await page.locator('#pf-liste .pf-radio').first().click();
  await expect(page.locator('#pf-edition')).toBeVisible();
  await noter('menu des profils, profil ouvert');
  await page.locator('#pf-cat').click();
  await expect(page.locator('#pf-cat-menu')).toBeVisible();
  await page.locator('#pf-cat-champ').fill('wo');
  await expect(page.locator('#pf-cat-liste .pf-cat-opt').first()).toBeVisible();
  await noter('menu des profils, choix de la catégorie');
  // Panneau de connexion Twitch ouvert (code affiché) et ligne « Mise à jour disponible » en tête de Paramètres.
  await open(page, '?login=0&maj=disponible');
  await page.locator('#connexion-bouton').click();
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  await noter('panneau de connexion');
  await page.keyboard.press('Escape');
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#maj-ligne')).toBeVisible();
  await noter('ligne de mise à jour');
  expect(ecarts, `rayons hors charte (${ecarts.length}) :\n${ecarts.join('\n')}\n`).toEqual([]);
});

// ---------------------------------------------------------------------------------------------------------------------
// 2. Une seule courbure par champ

test('2. une seule courbure par champ : boîte visible de 28 px (36 au toucher), rayon doux de 0,28 x hauteur, aucune bordure', async ({ page }) => {
  await open(page);
  const h = (await tactile(page)) ? 36 : 28;
  const verifier = async (sel: string) => {
    await calme(page);
    const m = await page.locator(sel).evaluate((e) => {
      const c = getComputedStyle(e);
      const r = e.getBoundingClientRect();
      return {
        h: r.height,
        bordures: ['Top', 'Right', 'Bottom', 'Left'].map((s) => parseFloat(c[`border${s}Width` as 'borderTopWidth'])),
        rayons: (['TopLeft', 'TopRight', 'BottomRight', 'BottomLeft'] as const).map((k) => c[`border${k}Radius` as 'borderTopLeftRadius']),
        hBoite: (e.closest('.champ-couleur') ?? e).getBoundingClientRect().height,
      };
    });
    expect(m.h, `${sel} : hauteur de la boîte visible`).toBeCloseTo(h, 0);
    expect(m.hBoite, `${sel} : hauteur de la boîte qui porte le fond`).toBeCloseTo(h, 0);
    expect(m.bordures, `${sel} : aucune bordure, visible ou transparente`).toEqual([0, 0, 0, 0]);
    for (const r of m.rayons) {
      expect(parseFloat(r), `${sel} : rayon effectif ${r}`).toBeCloseTo(Math.round(0.28 * m.h), 0);
      expect(r, `${sel} : un rayon unique`).toBe(m.rayons[0]);
    }
  };
  await deplierTexte(page);
  for (const sel of ['#outil-champ', '#texte-taille', '#texte-couleur-hex']) await verifier(sel);
  await page.locator('#fiche-renommer').click();
  await expect(page.locator('#fiche-champ')).toBeVisible();
  await verifier('#fiche-champ');
  await page.keyboard.press('Escape');
  await page.locator('#texte-police-bouton').click();
  await expect(page.locator('#texte-police-filtre')).toBeVisible();
  await verifier('#texte-police-filtre');
});

// ---------------------------------------------------------------------------------------------------------------------
// 3. Zone de toucher

test('3. zone de toucher : un appui juste au-dessus d\'un champ du panneau Texte le focalise (champ enveloppé dans un label)', async ({ page }) => {
  await open(page);
  const coarse = await tactile(page);
  await deplierTexte(page);
  // La zone fait 44 px de haut pour une boîte de 28 px (36 au toucher) : 8 px de part et d'autre (4 au toucher).
  const decalage = coarse ? 3 : 6;
  for (const sel of ['#outil-champ', '#texte-taille', '#texte-couleur-hex']) {
    const champ = page.locator(sel);
    const enveloppe = await champ.evaluate((e) => e.closest('label') !== null);
    expect(enveloppe, `${sel} : enveloppé dans un label`).toBe(true);
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    await expect(champ).not.toBeFocused();
    const b = (await champ.boundingBox())!;
    await page.mouse.click(b.x + Math.min(b.width / 2, 40), b.y - decalage);
    await expect(champ, `${sel} : un appui à ${decalage} px au-dessus focalise le champ`).toBeFocused();
    // La zone est invisible : un pseudo-élément du label, jamais une bordure.
    const zone = await champ.evaluate((e) => {
      const l = e.closest('label')!;
      const z = getComputedStyle(l, '::before');
      return { haut: parseFloat(z.height), fond: z.backgroundColor, ombre: z.boxShadow, bord: z.borderTopWidth };
    });
    expect(zone.haut, `${sel} : zone de 44 px`).toBeGreaterThanOrEqual(43.9);
    expect(zone.fond === 'rgba(0, 0, 0, 0)' && zone.ombre === 'none' && parseFloat(zone.bord) === 0, `${sel} : zone invisible`).toBe(true);
  }
});

// ---------------------------------------------------------------------------------------------------------------------
// 4. Hauteurs

test('4. hauteurs : 28 px (36 au toucher) pour toute commande de panneau, de volet et de menu ; 36 px (44) dans la barre du haut', async ({ page }) => {
  const coarse = await tactile(page);
  const compact = coarse ? 36 : 28;
  const barre = coarse ? 44 : 36;
  const ecarts: string[] = [];
  const mesurer = async (etat: string) => {
    await calme(page);
    const m = await page.evaluate(() => {
      const nom = (e: Element) => `${e.tagName.toLowerCase()}${e.id ? '#' + e.id : ''}${typeof e.className === 'string' && e.className.trim() ? '.' + e.className.trim().replace(/\s+/g, '.') : ''}`;
      // Rangs et options : élément de liste ou de menu, à la hauteur d'un rang (36 ou 44), hors du compte des commandes.
      const RANG = '.calque-ligne, .pf-profil, .scene-btn, .pf-radio, .pf-cat-opt, .pf-cat, .pf-nouveau, .popover:not(.popover-droite) .btn, .popover [role="option"], .pf-menu > .btn, .separateur, .separateur-h, .groupe, .tranche-echelle, .pf-rech';
      const panneaux: { n: string; h: number }[] = [];
      const entete: { n: string; h: number }[] = [];
      for (const e of document.body.querySelectorAll<HTMLElement>('button, [role="switch"], input[type="text"], input[type="search"], input[type="number"], label.pf-rech')) {
        const r = e.getBoundingClientRect();
        if (r.width < 1 || r.height < 1 || !e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
        if (e.closest('.entete') && !e.closest('.popover')) { entete.push({ n: nom(e), h: r.height }); continue; }
        if (!e.matches('.pf-rech') && (e.matches(RANG) || e.closest(RANG))) continue;
        panneaux.push({ n: nom(e), h: r.height });
      }
      return { panneaux, entete };
    });
    for (const p of m.panneaux) if (Math.abs(p.h - compact) > 0.6) ecarts.push(`${etat} : ${p.n} mesure ${p.h.toFixed(1)} px, attendu ${compact}`);
    for (const p of m.entete) if (Math.abs(p.h - barre) > 0.6) ecarts.push(`${etat} (barre du haut) : ${p.n} mesure ${p.h.toFixed(1)} px, attendu ${barre}`);
    return m.panneaux.length + m.entete.length;
  };
  let vus = 0;
  await open(page, '?profils=trois&vocal=oui&alerte=reconnexion');
  vus += await mesurer('défaut');
  // Fiche de scène : crayon et menu « … » ; boutons On du mixeur, Détacher.
  expect((await page.locator('#fiche-renommer').boundingBox())!.height, 'crayon').toBeCloseTo(compact, 0);
  expect((await page.locator('#fiche-menu-bouton').boundingBox())!.height, '« … »').toBeCloseTo(compact, 0);
  expect((await page.locator('#resultat-detacher').boundingBox())!.height, 'Détacher').toBeCloseTo(compact, 0);
  for (const id of ['#muet-mic', '#muet-bureau']) expect((await page.locator(id).boundingBox())!.height, `On ${id}`).toBeCloseTo(compact, 0);
  await page.locator('#twitch-etat').click();
  await page.locator('#pf-liste .pf-radio').first().click();
  await expect(page.locator('#pf-edition')).toBeVisible();
  vus += await mesurer('panneau des profils');
  await page.keyboard.press('Escape');
  await deplierTexte(page);
  vus += await mesurer('calque Texte déplié');
  await page.locator('#texte-police-bouton').click();
  vus += await mesurer('menu des polices');
  await page.keyboard.press('Escape');
  await rangDe(page, 'calque-alerte').locator('.calque-bouton').click();
  await expect(page.locator('#alerte-reconnecter')).toBeVisible();
  vus += await mesurer('calque Alerte de sub déplié');
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#reglages-panneau')).toBeVisible();
  vus += await mesurer('Paramètres');
  await page.keyboard.press('Escape');
  await page.locator('#fiche-menu-bouton').click();
  vus += await mesurer('menu de la scène');
  await page.keyboard.press('Escape');
  await page.locator('#theme-bouton').click();
  await expect(page.locator('#theme-menu')).toBeVisible();
  vus += await mesurer('menu du Fond, volet');
  await page.keyboard.press('Escape');
  await open(page, '?login=0&maj=disponible');
  await page.locator('#connexion-bouton').click();
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  vus += await mesurer('panneau de connexion');
  await page.keyboard.press('Escape');
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#maj-ligne')).toBeVisible();
  vus += await mesurer('ligne de mise à jour');
  expect((await page.locator('#maj-ligne').boundingBox())!.height, 'ligne de mise à jour').toBeCloseTo(compact, 0);
  expect(vus, 'des commandes ont bien été mesurées').toBeGreaterThan(40);
  expect(ecarts, ecarts.join('\n')).toEqual([]);
});

// ---------------------------------------------------------------------------------------------------------------------
// 5. Groupes de boutons

test('5. groupes : Style et Alignement sont un groupe à coins doux de 28 px (36) qui porte des segments de 24 px (32) à 2 px du bord', async ({ page }) => {
  await open(page);
  const coarse = await tactile(page);
  await deplierTexte(page);
  const hGroupe = coarse ? 36 : 28;
  const hSegment = hGroupe - 4;
  for (const [nom, conteneur] of [['Style', '#texte-gras'], ['Alignement', '#texte-alignement [data-align="left"]']] as const) {
    const m = await page.locator(conteneur).evaluate((premier) => {
      const g = premier.parentElement!;
      const gr = g.getBoundingClientRect();
      const gc = getComputedStyle(g);
      const sonde = (jeton: string) => { const d = document.createElement('div'); d.style.background = `var(${jeton})`; document.body.append(d); const v = getComputedStyle(d).backgroundColor; d.remove(); return v; };
      return {
        classe: g.className,
        h: gr.height,
        rayon: parseFloat(gc.borderTopLeftRadius),
        fond: gc.backgroundColor, surface2: sonde('--surface-2'),
        ombre: gc.boxShadow,
        bordures: ['Top', 'Right', 'Bottom', 'Left'].map((s) => parseFloat(gc[`border${s}Width` as 'borderTopWidth'])),
        segments: [...g.children].map((s) => {
          const r = s.getBoundingClientRect();
          const c = getComputedStyle(s);
          return {
            h: r.height, w: r.width, haut: r.top - gr.top, bas: gr.bottom - r.bottom, gauche: r.left - gr.left, droite: gr.right - r.right,
            rayon: Math.min(parseFloat(c.borderTopLeftRadius), r.height / 2), fond: c.backgroundColor,
            actif: s.getAttribute('aria-pressed') === 'true' || s.getAttribute('aria-checked') === 'true', couleur: c.color,
          };
        }),
        accent: sonde('--accent'), surAccent: (() => { const d = document.createElement('div'); d.style.color = 'var(--on-accent)'; document.body.append(d); const v = getComputedStyle(d).color; d.remove(); return v; })(),
      };
    });
    expect(m.classe, `${nom} : un groupe`).toContain('groupe');
    expect(m.h, `${nom} : hauteur du groupe`).toBeCloseTo(hGroupe, 0);
    expect(m.rayon, `${nom} : arrondi doux (0,28 x hauteur)`).toBeCloseTo(Math.round(0.28 * m.h), 0);
    expect(m.fond, `${nom} : fond --surface-2`).toBe(m.surface2);
    expect(m.ombre, `${nom} : filet de 1 px`).toMatch(/inset/);
    expect(m.bordures, `${nom} : aucune bordure`).toEqual([0, 0, 0, 0]);
    expect(m.segments.length, `${nom} : segments`).toBe(3);
    for (const [i, s] of m.segments.entries()) {
      expect(s.h, `${nom} ${i} : hauteur du segment`).toBeCloseTo(hSegment, 0);
      expect(s.w, `${nom} ${i} : largeur du segment`).toBeGreaterThanOrEqual(31.5);
      expect(s.haut, `${nom} ${i} : écart haut`).toBeCloseTo(2, 0);
      expect(s.bas, `${nom} ${i} : écart bas`).toBeCloseTo(2, 0);
      expect(s.rayon, `${nom} ${i} : segment concentrique (rayon du groupe moins l'écart)`).toBeCloseTo(m.rayon - 2, 0);
      if (i === 0) expect(s.gauche, `${nom} : écart à gauche`).toBeCloseTo(2, 0);
      if (i === m.segments.length - 1) expect(s.droite, `${nom} : écart à droite`).toBeCloseTo(2, 0);
      if (s.actif) {
        expect(s.fond, `${nom} ${i} : segment actif en accent`).toBe(m.accent);
        expect(s.couleur, `${nom} ${i} : texte du segment actif`).toBe(m.surAccent);
      } else {
        expect(s.fond, `${nom} ${i} : segment inactif sans fond`).toBe('rgba(0, 0, 0, 0)');
      }
    }
  }
  // Mêmes identifiants, rôles et états.
  await expect(page.locator('#texte-gras')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#texte-alignement')).toHaveAttribute('role', 'radiogroup');
  await expect(page.locator('#texte-alignement [role="radio"]')).toHaveCount(3);
});

// ---------------------------------------------------------------------------------------------------------------------
// 6. Libellés

test('6. libellés : une ligne par réglage (Texte, Police, Forme), libellé à gauche dans une colonne fixe, commandes alignées, « Supprimer le calque » sur les libellés', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  await deplierTexte(page);
  const panneau = page.locator('#calques > li.calque-text[data-ouvert="true"]');
  const lignes = await panneau.locator('.reglage:visible').evaluateAll((rows) => rows.map((r) => {
    const lib = r.querySelector<HTMLElement>('.reglage-lib')!.getBoundingClientRect();
    const boite = [...r.children].find((c) => !c.classList.contains('reglage-lib'))!;
    const cmd = boite.getBoundingClientRect();
    // Ligne « Forme » : les commandes passent à la ligne si la place manque ; le libellé se lit sur la première rangée.
    const premiere = (boite.classList.contains('reglage-paire') ? boite.firstElementChild! : boite).getBoundingClientRect();
    return { nom: r.querySelector('.reglage-lib')!.textContent!, libGauche: lib.left, libDroite: lib.right, libY: lib.top + lib.height / 2, cmdGauche: cmd.left, cmdDroite: cmd.right, cmdY: premiere.top + premiere.height / 2 };
  }));
  expect(lignes.map((l) => l.nom)).toEqual(['Texte', 'Police', 'Forme']);
  const nomX = await panneau.locator('.calque-nom').first().evaluate((e) => e.getBoundingClientRect().left);
  const rang = (await panneau.boundingBox())!;
  for (const l of lignes) {
    expect(l.libDroite, `${l.nom} : le libellé est à gauche de sa commande`).toBeLessThanOrEqual(l.cmdGauche + 0.5);
    expect(Math.abs(l.libY - l.cmdY), `${l.nom} : libellé et commande sur la même ligne`).toBeLessThanOrEqual(2);
    expect(Math.abs(l.libGauche - lignes[0]!.libGauche), `${l.nom} : abscisse des libellés`).toBeLessThanOrEqual(0.5);
    expect(Math.abs(l.cmdGauche - lignes[0]!.cmdGauche), `${l.nom} : abscisse des commandes`).toBeLessThanOrEqual(0.5);
    expect(l.cmdGauche - l.libGauche, `${l.nom} : colonne de libellés de 88 px au moins`).toBeGreaterThanOrEqual(88);
    expect(l.cmdDroite, `${l.nom} : les commandes finissent à 8 px du bord droit du rang`).toBeLessThanOrEqual(rang.x + rang.width - 8 + 0.5);
  }
  expect(Math.abs(lignes[0]!.libGauche - nomX), 'la colonne des libellés commence à l\'abscisse du nom du calque').toBeLessThanOrEqual(1);
  // La police remplit la colonne des commandes, jusqu'à 8 px du bord du rang.
  const police = lignes.find((l) => l.nom === 'Police')!;
  expect(Math.abs(police.cmdDroite - (rang.x + rang.width - 8)), 'Police : jusqu\'au bord de la colonne').toBeLessThanOrEqual(0.5);
  // Police et Forme : jamais sur la même ligne.
  const y = (n: string) => lignes.find((l) => l.nom === n)!.libY;
  expect(Math.abs(y('Police') - y('Forme')), 'Police et Forme sur deux lignes').toBeGreaterThanOrEqual(30);
  // Pas de 36 px (44 au toucher : commande de 36 + 8) entre deux réglages consécutifs.
  for (let i = 1; i < lignes.length; i += 1) expect(lignes[i]!.libY - lignes[i - 1]!.libY, `pas entre ${lignes[i - 1]!.nom} et ${lignes[i]!.nom}`).toBeCloseTo((await tactile(page)) ? 44 : 36, 0);
  // Plus aucun libellé au-dessus d'une commande.
  for (const l of lignes) expect(Math.abs(l.libY - l.cmdY), `${l.nom} : pas de libellé au-dessus`).toBeLessThan(4);
  // « Supprimer le calque » : le texte du bouton discret commence à l'abscisse des libellés.
  const supprimer = await page.locator('#outil-supprimer > span').evaluate((e) => e.getBoundingClientRect().left);
  expect(Math.abs(supprimer - lignes[0]!.libGauche), 'Supprimer le calque : texte aligné sur les libellés').toBeLessThanOrEqual(1);
  // Une action sans libellé (Tester l'alerte, Reconnecter) se place dans la colonne des commandes.
  const delta = lignes[0]!.cmdGauche - nomX;
  await rangDe(page, 'calque-alerte').locator('.calque-bouton').click();
  await expect(page.locator('#alerte-reconnecter')).toBeVisible();
  await calme(page);
  const alerteNom = await rangDe(page, 'calque-alerte').locator('.calque-nom').evaluate((e) => e.getBoundingClientRect().left);
  for (const id of ['#alerte-tester', '#alerte-reconnecter']) {
    const x = await page.locator(id).evaluate((e) => e.getBoundingClientRect().left);
    expect(Math.abs(x - alerteNom - delta), `${id} : dans la colonne des commandes`).toBeLessThanOrEqual(0.5);
  }
  const ya = await page.locator('#alerte-tester').evaluate((e) => e.getBoundingClientRect().top);
  const yb = await page.locator('#alerte-reconnecter').evaluate((e) => e.getBoundingClientRect().top);
  expect(Math.abs(yb - ya), 'une action par ligne').toBeGreaterThanOrEqual(28);
  // Section Scène : les menus finissent à la même abscisse que les commandes des panneaux de calques.
  const finMenu = await page.locator('#musique-bouton').evaluate((e) => e.getBoundingClientRect().right);
  expect(Math.abs(finMenu - (rang.x + rang.width - 8)), 'section Scène : fin des menus').toBeLessThanOrEqual(0.5);
});

// ---------------------------------------------------------------------------------------------------------------------
// 7. Résumés

test('7. résumés : le nom passe avant le résumé ; un résumé qui ne tient pas n\'est pas affiché ; aucun n\'est coupé par une ellipse', async ({ page }) => {
  await open(page);
  const resume = (classe: string) => rangDe(page, classe).locator('.calque-ligne > .calque-detail');
  const affiche = (l: Locator) => l.evaluate((d) => {
    const c = getComputedStyle(d);
    const r = d.getBoundingClientRect();
    return { visible: c.visibility !== 'hidden' && c.display !== 'none' && r.width > 0, coupe: d.scrollWidth > d.clientWidth + 0.5, ellipse: c.textOverflow === 'ellipsis', texte: d.textContent };
  });
  // « Alerte de sub » et Tchat, en règle : aucun résumé.
  await expect(resume('calque-alerte')).toHaveCount(0);
  await expect(resume('calque-tchat')).toHaveCount(0);
  // Un calque texte au nom long : pas de résumé, le nom prend la place.
  await rangDe(page, 'calque-text').locator('.calque-bouton').click();
  await page.locator('#outil-champ').fill('Un nom de calque texte vraiment très long, qui ne tient pas sur une ligne de la liste');
  await calme(page);
  const long = await affiche(resume('calque-text'));
  expect(long.visible, 'nom long : aucun résumé').toBe(false);
  // Le résumé reste lisible dans le panneau déplié : la police et la taille y sont.
  await expect(page.locator('#texte-police-nom')).not.toHaveText('');
  await expect(page.locator('#texte-taille')).not.toHaveValue('');
  // Aucun résumé coupé par une ellipse, dans toutes les scènes et à toutes les largeurs.
  const origine = page.viewportSize()!;
  for (const scene of ['Démarrage', 'Jeu + Webcam', 'Pause', 'Fin']) {
    await page.locator(`#scenes .scene-btn[data-scene="${scene}"]`).click();
    await expect(page.locator('#calques > li').first()).toBeVisible();
    for (const largeur of [1440, 1100, 700]) {
      await page.setViewportSize({ width: largeur, height: origine.height });
      await calme(page);
      const tous = await page.locator('#calques .calque-ligne > .calque-detail').evaluateAll((ds) => ds.map((d) => {
        const c = getComputedStyle(d);
        const r = d.getBoundingClientRect();
        return { texte: d.textContent, visible: c.visibility !== 'hidden' && c.display !== 'none' && r.width > 0, coupe: d.scrollWidth > d.clientWidth + 0.5, ellipse: c.textOverflow === 'ellipsis' };
      }));
      for (const d of tous) {
        if (!d.visible) continue;
        expect(d.coupe, `${scene} à ${largeur} px : « ${d.texte} » coupé`).toBe(false);
        expect(d.ellipse, `${scene} à ${largeur} px : « ${d.texte} » porte une ellipse`).toBe(false);
      }
    }
  }
  await page.setViewportSize(origine);
});

// ---------------------------------------------------------------------------------------------------------------------
// 8. Paramètres

test('8. Paramètres : libellés de 120 px, adresse de l\'iPad sur une ligne, aucun bouton ne dépasse la colonne des commandes', async ({ page }) => {
  await open(page);
  const coarse = await tactile(page);
  await page.locator('#reglages-bouton').click();
  const panneau = page.locator('#reglages-panneau');
  await expect(panneau).toBeVisible();
  await expect(page.locator('#ipad-qr')).toBeVisible();
  await calme(page);
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const pb = (await panneau.boundingBox())!;
  expect(pb.width, 'panneau de 26 rem').toBeCloseTo(26 * rem, 0);
  const p = await panneau.evaluate((e) => { const c = getComputedStyle(e); return { rayon: parseFloat(c.borderTopLeftRadius), retrait: [c.paddingTop, c.paddingRight, c.paddingBottom, c.paddingLeft] }; });
  expect(p.rayon, 'rayon des surfaces').toBe(16);
  expect(p.retrait, 'retrait de 16 px').toEqual(['16px', '16px', '16px', '16px']);
  const lignes = await panneau.locator('.reglages-liste > div').evaluateAll((rows) => rows.map((r) => {
    const dt = r.querySelector('dt')!.getBoundingClientRect();
    const dd = r.querySelector('dd')!;
    const ddr = dd.getBoundingClientRect();
    return {
      nom: r.querySelector('dt')!.textContent!, dtL: dt.left, dtW: dt.width, ddL: ddr.left, ddR: ddr.right, ddW: ddr.width,
      debordent: [...dd.querySelectorAll<HTMLElement>('button, img')].filter((b) => b.getBoundingClientRect().width > 0 && b.getBoundingClientRect().right > ddr.right + 0.5).map((b) => b.id || b.className),
    };
  }));
  expect(lignes.length).toBeGreaterThanOrEqual(7);
  for (const l of lignes) {
    expect(l.dtW, `${l.nom} : colonne des libellés`).toBeCloseTo(120, 0);
    expect(Math.abs(l.ddL - lignes[0]!.ddL), `${l.nom} : abscisse des commandes`).toBeLessThanOrEqual(0.5);
    expect(Math.abs(l.ddR - lignes[0]!.ddR), `${l.nom} : fin de la colonne des commandes`).toBeLessThanOrEqual(0.5);
    expect(l.debordent, `${l.nom} : aucun bouton ne dépasse la colonne`).toEqual([]);
  }
  expect(lignes[0]!.ddR, 'la colonne finit au retrait de 16 px').toBeLessThanOrEqual(pb.x + pb.width - 16 + 0.5);
  // Les menus occupent toute la colonne des commandes.
  for (const id of ['#camera-bouton', '#micro-bouton', '#format-bouton']) {
    const b = (await page.locator(id).boundingBox())!;
    expect(b.width, `${id} : toute la colonne`).toBeCloseTo(lignes[0]!.ddW, 0);
    expect(b.height, `${id} : hauteur de commande`).toBeCloseTo(coarse ? 36 : 28, 0);
  }
  // iPad : QR de 112 px (rayon 6), adresse sur une ligne coupée par une ellipse, « Copier l'adresse » dessous ; « iPad » au niveau du haut du QR.
  const qr = (await page.locator('#ipad-qr').boundingBox())!;
  const url = page.locator('#ipad-url');
  const ub = (await url.boundingBox())!;
  const cb = (await page.locator('#ipad-copier').boundingBox())!;
  expect(qr.width).toBeCloseTo(112, 0);
  expect(await page.locator('#ipad-qr').evaluate((e) => parseFloat(getComputedStyle(e).borderTopLeftRadius))).toBe(6);
  expect(ub.y, 'l\'adresse est sous le QR').toBeGreaterThanOrEqual(qr.y + qr.height);
  expect(cb.y, '« Copier l\'adresse » est sous l\'adresse').toBeGreaterThanOrEqual(ub.y + ub.height);
  expect(Math.abs(qr.x - lignes[0]!.ddL), 'le QR commence la colonne').toBeLessThanOrEqual(0.5);
  expect(Math.abs(cb.x - lignes[0]!.ddL), '« Copier l\'adresse » commence la colonne').toBeLessThanOrEqual(0.5);
  const ligneUrl = await url.evaluate((e) => { const c = getComputedStyle(e); return { h: e.getBoundingClientRect().height, lh: parseFloat(c.lineHeight), nowrap: c.whiteSpace, ellipse: c.textOverflow, titre: (e as HTMLElement).title, texte: e.textContent }; });
  expect(ligneUrl.h, 'adresse sur une ligne').toBeLessThanOrEqual(ligneUrl.lh * 1.2);
  expect(ligneUrl.nowrap).toBe('nowrap');
  expect(ligneUrl.ellipse).toBe('ellipsis');
  expect(ligneUrl.titre, 'titre au survol : l\'adresse complète').toBe(ligneUrl.texte);
  const dtIpad = await panneau.locator('.reglage-ipad > dt').evaluate((e) => e.getBoundingClientRect().top);
  expect(Math.abs(dtIpad - qr.y), '« iPad » s\'aligne sur le haut du QR').toBeLessThanOrEqual(1);
});

// ---------------------------------------------------------------------------------------------------------------------
// 9. Poignées des séparateurs

test('9. poignées des séparateurs : 33 x 5 (horizontal) et 5 x 33 (vertical), pilule, --line-2', async ({ page }) => {
  await open(page);
  const large = await page.evaluate(() => innerWidth >= 960);
  test.skip(!large, 'les séparateurs n\'existent pas en dessous de 960 px de large (iPad en portrait)');
  const lire = (sel: string) => page.locator(sel).evaluate((e) => {
    const r = e.getBoundingClientRect();
    const c = getComputedStyle(e);
    const d = document.createElement('div'); d.style.background = 'var(--line-2)'; document.body.append(d);
    const attendu = getComputedStyle(d).backgroundColor; d.remove();
    return { w: r.width, h: r.height, rayon: Math.min(parseFloat(c.borderTopLeftRadius), Math.min(r.width, r.height) / 2), fond: c.backgroundColor, attendu };
  });
  const v = await lire('#separateur > span');
  expect(v.w).toBeCloseTo(5, 0);
  expect(v.h).toBeCloseTo(33, 0);
  expect(v.rayon, 'pilule').toBeCloseTo(2.5, 0);
  expect(v.fond).toBe(v.attendu);
  const h = await lire('#separateur-h > span');
  expect(h.w).toBeCloseTo(33, 0);
  expect(h.h).toBeCloseTo(5, 0);
  expect(h.rayon, 'pilule').toBeCloseTo(2.5, 0);
  expect(h.fond).toBe(h.attendu);
});
