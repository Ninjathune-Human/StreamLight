// Trois sections de réglages, paires de réglages, champs en creux, filets plus marqués, bouton de profil « Session Stream »
// (spec du 19 décembre 2026 « trois sections et champs », section 5 : huit tests). Fenêtre principale à la souris (1440 x 900)
// et au toucher (iPad). L'API est simulée par `mockApi`.
import { expect, test, type Locator, type Page } from '@playwright/test';

interface Call { cmd: string; args: any }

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

const calls = (page: Page, cmd: string): Promise<Call[]> =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: Call[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);

interface Enregistree { name: string; items: { visible?: boolean; kind: { type: string; theme?: string } }[] }
/** La dernière scène enregistrée, une fois qu'elle vérifie `ok` (l'enregistrement part après le geste). */
async function enregistree(page: Page, ok: (s: Enregistree) => boolean): Promise<Enregistree> {
  await expect.poll(async () => {
    const tous = await calls(page, 'save_scene');
    const s = tous.at(-1)?.args.scene as Enregistree | undefined;
    return s !== undefined && ok(s);
  }, { message: 'la scène est enregistrée' }).toBe(true);
  return (await calls(page, 'save_scene')).at(-1)!.args.scene as Enregistree;
}

const sceneBtn = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const rangDe = (page: Page, classe: string) => page.locator(`#calques > li.${classe}`).first();
const gauche = (l: Locator): Promise<number> => l.evaluate((e) => e.getBoundingClientRect().left);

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
// 1. Trois sections

test('1. trois titres de section dans l\'ordre ; Tchat et Alerte sans poignée dans la première, une poignée sur chaque calque, le Fond n\'est plus un rang', async ({ page }) => {
  await open(page);
  const titres = page.locator('.calques-zone h3');
  expect((await titres.allTextContents()).map((t) => t.trim())).toEqual(['Toutes les scènes', 'Calques', 'Scène']);
  await expect(titres).toHaveCount(3);
  // L'ordre du document : titre 1, Tchat, Alerte, titre 2, les calques, titre 3 (la section Scène).
  const ordre = await page.evaluate(() => {
    const h = [...document.querySelectorAll<HTMLElement>('.calques-zone h3')];
    const apres = (a: Element, b: Element) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
    const chat = document.querySelector('#calques > li.calque-tchat')!;
    const alerte = document.querySelector('#calques > li.calque-alerte')!;
    const calques = [...document.querySelectorAll('#calques > li.calque-item')];
    return {
      premiere: apres(h[0]!, chat.querySelector('.calque-ligne')!) && apres(chat, alerte) && apres(alerte.querySelector('.calque-ligne')!, h[1]!),
      deuxieme: calques.length > 0 && calques.every((li) => apres(h[1]!, li) && apres(li, h[2]!)),
      n: calques.length,
    };
  });
  expect(ordre.premiere, 'Tchat et Alerte sont entre le premier et le deuxième titre').toBe(true);
  expect(ordre.deuxieme, 'les calques sont entre le deuxième et le troisième titre').toBe(true);
  expect(ordre.n).toBe(3);
  for (const classe of ['calque-tchat', 'calque-alerte']) await expect(rangDe(page, classe).locator('.calque-poignee'), classe).toHaveCount(0);
  for (const li of await page.locator('#calques > li.calque-item').all()) await expect(li.locator('.calque-poignee')).toHaveCount(1);
  // Le Fond n'est plus un rang : ni dans la liste, ni sur Jeu + Webcam ; il est dans la section Scène, avant la musique et la transition.
  await expect(page.locator('#calques > li.calque-background')).toHaveCount(0);
  await expect(page.locator('#calques > li.calque')).toHaveCount(5);
  const scene = page.locator('#scene-reglages');
  await expect(scene.locator('h3')).toHaveText('Scène');
  const y = async (sel: string) => (await page.locator(sel).evaluate((e) => e.getBoundingClientRect().top));
  await expect(scene.locator('#theme-bouton')).toBeVisible();
  expect(await y('#theme-bouton')).toBeLessThan(await y('#musique-bouton'));
  expect(await y('#musique-bouton')).toBeLessThan(await y('#transition-bouton'));
  await expect(scene.locator('#theme-lib')).toHaveText('Fond');
  // Sans aucun calque, la section « Calques » ne montre que le bouton « Ajouter un calque ».
  await sceneBtn(page, 'Jeu').click();
  await rangDe(page, 'calque-screen').locator('.calque-bouton').click();
  await page.locator('#outil-supprimer').click();
  await expect(page.locator('#calques > li.calque-item')).toHaveCount(0);
  await expect(titres.nth(1)).toHaveText('Calques');
  await expect(titres.nth(1)).toBeVisible();
  await expect(page.locator('#ajouter-bouton')).toBeVisible();
  expect(await page.locator('#ajouter-bouton').evaluate((e) => e.getBoundingClientRect().top)).toBeGreaterThan(await titres.nth(1).evaluate((e) => e.getBoundingClientRect().bottom));
});

// ---------------------------------------------------------------------------------------------------------------------
// 2. Textes et pictogrammes retirés

test('2. aucun pictogramme d\'épingle, aucune des deux légendes, aucun « Toutes les scènes » hors du titre de section', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  for (const scene of ['Démarrage', 'Jeu + Webcam']) {
    await sceneBtn(page, scene).click();
    await expect(page.locator('.calque-epingle')).toHaveCount(0);
    await expect(page.locator('[aria-label*="pingl" i], [title*="pingl" i]')).toHaveCount(0);
    await expect(page.getByText('Du premier plan au fond')).toHaveCount(0);
    await expect(page.getByText('calques épinglés')).toHaveCount(0);
    await expect(page.getByText('Ce qui n\'est pas un calque')).toHaveCount(0);
    await expect(page.locator('.rubrique-legende')).toHaveCount(0);
    // « Toutes les scènes » : le titre de section, et rien d'autre (ni texte, ni nom accessible, ni infobulle).
    const occurrences = await page.evaluate(() => {
      const re = /toutes les scènes/i;
      const sortie: string[] = [];
      for (const e of document.body.querySelectorAll<HTMLElement>('*')) {
        const propre = [...e.childNodes].filter((n) => n.nodeType === Node.TEXT_NODE).map((n) => n.textContent ?? '').join('');
        if (re.test(propre)) sortie.push(`${e.tagName.toLowerCase()} : texte`);
        for (const a of ['aria-label', 'title']) if (re.test(e.getAttribute(a) ?? '')) sortie.push(`${e.tagName.toLowerCase()}#${e.id} : ${a}`);
      }
      return sortie;
    });
    expect(occurrences, scene).toEqual(['h3 : texte']);
  }
  // L'Alerte garde son état quand il y a quelque chose à dire ; Tchat et l'Alerte en règle n'ont aucun résumé.
  await expect(rangDe(page, 'calque-alerte').locator('.calque-detail')).toHaveText('Reconnexion requise');
  await expect(rangDe(page, 'calque-tchat').locator('.calque-detail')).toHaveCount(0);
  await page.goto('/');
  await expect(rangDe(page, 'calque-alerte').locator('.calque-detail')).toHaveCount(0);
  await page.goto('/?alerte=absente');
  await expect(rangDe(page, 'calque-alerte').locator('.calque-detail')).toHaveText('Non installée');
});

// ---------------------------------------------------------------------------------------------------------------------
// 3. Alignement des rangs

test('3. les icônes et les noms des rangs de « Toutes les scènes » ont les mêmes abscisses que ceux des calques', async ({ page }) => {
  await open(page);
  const x = async (classe: string) => ({
    icone: await gauche(rangDe(page, classe).locator('.calque-ligne > .calque-icone')),
    nom: await gauche(rangDe(page, classe).locator('.calque-ligne .calque-nom')),
  });
  const reference = await x('calque-text');
  for (const classe of ['calque-tchat', 'calque-alerte', 'calque-countdown']) {
    const m = await x(classe);
    expect(Math.abs(m.icone - reference.icone), `${classe} : icône`).toBeLessThanOrEqual(0.5);
    expect(Math.abs(m.nom - reference.nom), `${classe} : nom`).toBeLessThanOrEqual(0.5);
  }
  // La colonne de la poignée reste vide : l'icône n'est pas collée au bord du rang.
  const rang = await rangDe(page, 'calque-tchat').locator('.calque-ligne').evaluate((e) => e.getBoundingClientRect().left);
  expect(reference.icone - rang).toBeGreaterThan(20);
});

// ---------------------------------------------------------------------------------------------------------------------
// 4. Le Fond dans la section Scène

test('4. Fond : le menu de la section Scène affiche le thème ; « Aucun » le retire ; choisir un thème sans Fond l\'ajoute ; un Fond masqué s\'affiche « Aucun »', async ({ page }) => {
  await open(page, '?faisceau=1');
  const bouton = page.locator('#scene-reglages #theme-bouton');
  const nom = page.locator('#theme-nom');
  await expect(bouton).toBeVisible();
  await expect(nom).toHaveText('Nocturne');
  await expect(bouton.locator('.encoche')).toHaveCount(1);
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  // Le menu : « Aucun » en tête, puis les thèmes ; le thème actuel est coché.
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  const menu = page.locator('#theme-menu');
  await expect(menu).toBeVisible();
  await expect(menu.locator('[role="option"]').first()).toHaveText('Aucun');
  await expect(menu.locator('[data-aucun]')).toHaveCount(1);
  await expect(menu.locator('[data-aucun]')).toHaveAttribute('aria-selected', 'false');
  await expect(menu.locator('[data-theme="nocturne"]')).toHaveAttribute('aria-selected', 'true');
  // Faisceau : le nom du thème, puis « · enchaînement ».
  await menu.locator('[data-theme="faisceau"]').click();
  await expect(nom).toHaveText('Faisceau · Rubans');
  // « Aucun » retire le Fond de la scène, du Plan et de la liste.
  await bouton.click();
  await menu.locator('[data-aucun]').click();
  await expect(nom).toHaveText('Aucun');
  const sans = await enregistree(page, (s) => !s.items.some((i) => i.kind.type === 'Background'));
  expect(sans.name).toBe('Démarrage');
  await expect(page.locator('#cadre .item[data-kind="background"]')).toHaveCount(0);
  await expect(page.locator('#calques > li.calque')).toHaveCount(5);
  // Sans Fond, « Aucun » est coché ; choisir un thème l'ajoute, tout en bas de la pile, puis l'applique.
  await bouton.click();
  await expect(menu.locator('[data-aucun]')).toHaveAttribute('aria-selected', 'true');
  await menu.locator('[data-theme="aurore"]').click();
  await expect(nom).toHaveText('Aurore');
  const avec = await enregistree(page, (s) => s.items.some((i) => i.kind.type === 'Background'));
  expect(avec.items[0]!.kind).toMatchObject({ type: 'Background', theme: 'aurore' });
  expect(avec.items[0]!.visible).not.toBe(false);
  expect(avec.items).toHaveLength(4);
  await expect(page.locator('#cadre .item[data-kind="background"]')).toHaveCount(1);
  // Une scène qui n'a jamais eu de Fond : « Aucun » à l'ouverture, et le choix d'un thème en ajoute un.
  await sceneBtn(page, 'Jeu').click();
  await expect(nom).toHaveText('Aucun');
  await bouton.click();
  await menu.locator('[data-theme="nocturne"]').click();
  await expect(nom).toHaveText('Nocturne');
  const jeu = await enregistree(page, (s) => s.name === 'Jeu' && s.items.some((i) => i.kind.type === 'Background'));
  expect(jeu.items.map((i) => i.kind.type)).toEqual(['Background', 'Screen']);
  // L'ajout ne change pas ce qui est déplié.
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
});

test('4 bis. un Fond masqué (scène ancienne) s\'affiche « Aucun » ; choisir un thème le rend visible, « Aucun » le retire', async ({ page }) => {
  await open(page, '?fondMasque=1');
  const bouton = page.locator('#theme-bouton');
  const menu = page.locator('#theme-menu');
  await expect(page.locator('#theme-nom')).toHaveText('Aucun');
  await bouton.click();
  await expect(menu.locator('[data-aucun]')).toHaveAttribute('aria-selected', 'true');
  await menu.locator('[data-theme="aurore"]').click();
  await expect(page.locator('#theme-nom')).toHaveText('Aurore');
  const visible = await enregistree(page, (s) => s.items.some((i) => i.kind.type === 'Background' && i.visible !== false));
  const fonds = visible.items.filter((i) => i.kind.type === 'Background');
  expect(fonds).toHaveLength(1);
  expect(fonds[0]!.kind.theme).toBe('aurore');
  await expect(page.locator('#cadre .item[data-kind="background"]')).not.toHaveAttribute('data-masque', 'true');
  await bouton.click();
  await menu.locator('[data-aucun]').click();
  await enregistree(page, (s) => !s.items.some((i) => i.kind.type === 'Background'));
  await expect(page.locator('#theme-nom')).toHaveText('Aucun');
});

// ---------------------------------------------------------------------------------------------------------------------
// 5. Menu Ajouter

test('5. le menu « Ajouter un calque » propose quatre options : Écran, Webcam, Texte, Compte à rebours, sans Fond', async ({ page }) => {
  await open(page);
  await page.locator('#ajouter-bouton').click();
  const menu = page.locator('#couche-menus [role="menu"]');
  await expect(menu).toBeVisible();
  const options = menu.locator('[role="menuitem"]');
  await expect(options).toHaveCount(4);
  expect(await options.evaluateAll((els) => els.map((e) => e.id))).toEqual(['ajouter-ecran', 'ajouter-webcam', 'ajouter-texte', 'ajouter-chrono']);
  expect((await options.allTextContents()).map((t) => t.replace(/\s+/g, ' ').trim().replace(/ déjà dans la scène$/, ''))).toEqual(['Écran', 'Webcam', 'Texte', 'Compte à rebours']);
  await expect(page.locator('#ajouter-fond')).toHaveCount(0);
});

// ---------------------------------------------------------------------------------------------------------------------
// 6. Paires de réglages du panneau Texte

test('6. panneau Texte : Taille et G I S sur une ligne, Alignement et la couleur sur une autre ; pas de libellé « Style » ni « Couleur » ; G I S et couleur ont un nom accessible', async ({ page }) => {
  await open(page);
  const panneau = await deplierTexte(page);
  const boite = async (sel: string) => page.locator(sel).evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.left, droite: r.right, haut: r.top, bas: r.bottom, milieu: (r.top + r.bottom) / 2 };
  });
  const taille = await boite('#texte-taille');
  const gis = await boite('#texte-gras');
  const groupeGis = await page.locator('#texte-gras').evaluate((e) => { const r = e.parentElement!.getBoundingClientRect(); return { x: r.left, droite: r.right, milieu: (r.top + r.bottom) / 2 }; });
  const alignement = await boite('#texte-alignement');
  const couleur = await page.locator('#texte-couleur-hex').evaluate((e) => { const r = e.closest('.champ-couleur')!.getBoundingClientRect(); return { x: r.left, droite: r.right, haut: r.top, bas: r.bottom, milieu: (r.top + r.bottom) / 2 }; });
  const champTaille = await page.locator('#texte-taille').evaluate((e) => { const r = (e.closest('label') ?? e).getBoundingClientRect(); return { droite: r.right }; });
  const police = await boite('#texte-police-bouton');
  // Même ligne : mêmes milieux (à 1 px près) ; le second à droite du premier, à 8 px.
  expect(Math.abs(taille.milieu - groupeGis.milieu), 'Taille et G I S : même ligne').toBeLessThanOrEqual(1);
  expect(groupeGis.x, 'G I S à droite de Taille').toBeGreaterThan(champTaille.droite);
  expect(Math.abs(groupeGis.x - champTaille.droite - 8), 'écart de 8 px entre Taille et G I S').toBeLessThanOrEqual(1);
  expect(Math.abs(alignement.milieu - couleur.milieu), 'Alignement et couleur : même ligne').toBeLessThanOrEqual(1);
  expect(couleur.x, 'la couleur à droite d\'Alignement').toBeGreaterThan(alignement.droite);
  expect(Math.abs(couleur.x - alignement.droite - 8), 'écart de 8 px entre Alignement et la couleur').toBeLessThanOrEqual(1);
  // Les deux lignes sont distinctes, et Police a sa propre ligne.
  expect(alignement.milieu - taille.milieu, 'deux lignes distinctes').toBeGreaterThanOrEqual(28);
  expect(taille.milieu - police.milieu, 'Police sur sa ligne').toBeGreaterThanOrEqual(28);
  // Libellés : Texte, Police, Taille, Alignement ; « Style » et « Couleur » disparaissent.
  const libelles = (await panneau.locator('.reglage-lib:visible').allTextContents()).map((t) => t.trim());
  expect(libelles).toEqual(['Texte', 'Police', 'Taille', 'Alignement']);
  for (const mot of ['Style', 'Couleur']) await expect(panneau.getByText(mot, { exact: true })).toHaveCount(0);
  // Chaque libellé est à gauche de sa commande ; la seconde commande n'a pas de libellé, mais un nom accessible et une infobulle.
  const groupe = page.locator('#texte-gras').locator('xpath=..');
  await expect(groupe).toHaveAttribute('role', 'group');
  expect(((await groupe.getAttribute('aria-label')) ?? '').trim().length, 'nom accessible du groupe G I S').toBeGreaterThan(0);
  expect(((await groupe.getAttribute('title')) ?? '').trim().length, 'infobulle du groupe G I S').toBeGreaterThan(0);
  const champ = page.locator('#texte-couleur-hex');
  expect(((await champ.getAttribute('aria-label')) ?? '').trim().length, 'nom accessible du champ couleur').toBeGreaterThan(0);
  expect(((await champ.getAttribute('title')) ?? '').trim().length, 'infobulle du champ couleur').toBeGreaterThan(0);
  await expect(page.getByRole('group', { name: await groupe.getAttribute('aria-label') ?? '' })).toBeVisible();
  await expect(page.getByRole('textbox', { name: await champ.getAttribute('aria-label') ?? '', exact: true })).toBeVisible();
  // Le champ couleur prend la largeur de son contenu (pastille et code), pas une largeur fixe.
  expect(couleur.droite - couleur.x, 'largeur du champ couleur').toBeLessThan(120);
  // Les boutons G I S gardent leurs identifiants et leur état.
  await expect(page.locator('#texte-gras')).toHaveAttribute('aria-pressed', /true|false/);
  await expect(page.locator('#texte-italique')).toHaveAttribute('aria-label', 'Italique');
  await expect(page.locator('#texte-souligne')).toHaveAttribute('aria-label', 'Souligné');
  void gis;
});

// ---------------------------------------------------------------------------------------------------------------------
// 7. Champs en creux, filets de 1,5 px

test('7. champs, groupes et champ couleur en creux (--surface-2) ; filet intérieur de 1,5 px en --line-2 sur champs, groupes, menus déroulants et boutons secondaires', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  const jetons = await page.evaluate(() => {
    const lire = (propriete: 'backgroundColor' | 'color', v: string) => {
      const d = document.createElement('div');
      d.style[propriete] = `var(${v})`;
      document.body.append(d);
      const c = getComputedStyle(d)[propriete];
      d.remove();
      return c;
    };
    return { creux: lire('backgroundColor', '--surface-2'), relief: lire('backgroundColor', '--surface'), filet: lire('color', '--line-2') };
  });
  const mesurer = (l: Locator) => l.evaluate((e) => {
    const c = getComputedStyle(e);
    return { fond: c.backgroundColor, ombre: c.boxShadow, bordure: c.borderTopWidth };
  });
  const filetMarque = (ombre: string): boolean => {
    // Une ombre intérieure « couleur 0 0 0 1.5px inset », et rien d'autre que d'éventuelles ombres portées ailleurs.
    const m = /(rgba?\([^)]*\))\s+0px\s+0px\s+0px\s+1\.5px\s+inset/.exec(ombre);
    return m !== null && m[1] === jetons.filet;
  };
  await deplierTexte(page);
  const creux: [string, Locator][] = [
    ['champ Texte', page.locator('#outil-champ')],
    ['champ Taille', page.locator('#texte-taille')],
    ['groupe G I S', page.locator('#texte-gras').locator('xpath=..')],
    ['groupe Alignement', page.locator('#texte-alignement')],
    ['champ couleur', page.locator('#texte-couleur-hex').locator('xpath=ancestor::*[contains(@class,"champ-couleur")][1]')],
  ];
  const ecarts: string[] = [];
  for (const [nom, l] of creux) {
    const m = await mesurer(l);
    if (m.fond !== jetons.creux) ecarts.push(`${nom} : fond ${m.fond}, attendu --surface-2 ${jetons.creux}`);
    if (!filetMarque(m.ombre)) ecarts.push(`${nom} : filet « ${m.ombre} », attendu 1,5 px en --line-2 ${jetons.filet}`);
  }
  // Menus déroulants et boutons secondaires : en relief (--surface), même filet.
  const relief: [string, Locator][] = [
    ['menu Police', page.locator('#texte-police-bouton')],
    ['menu Fond', page.locator('#theme-bouton')],
    ['menu Musique', page.locator('#musique-bouton')],
    ['menu Transition', page.locator('#transition-bouton')],
    ['Ajouter un calque', page.locator('#ajouter-bouton')],
    ['Paramètres', page.locator('#reglages-bouton')],
  ];
  for (const [nom, l] of relief) {
    const m = await mesurer(l);
    if (m.fond !== jetons.relief) ecarts.push(`${nom} : fond ${m.fond}, attendu --surface ${jetons.relief}`);
    if (!filetMarque(m.ombre)) ecarts.push(`${nom} : filet « ${m.ombre} »`);
  }
  await rangDe(page, 'calque-alerte').locator('.calque-bouton').click();
  const tester = await mesurer(page.locator('#alerte-tester'));
  if (!filetMarque(tester.ombre)) ecarts.push(`Tester l'alerte : filet « ${tester.ombre} »`);
  // Menu ouvert : le même filet de 1,5 px, en accent.
  await page.locator('#musique-bouton').click();
  await expect(page.locator('#musique-menu')).toBeVisible();
  await calme(page);
  const accent = await page.evaluate(() => {
    const d = document.createElement('div');
    d.style.color = 'var(--accent)';
    document.body.append(d);
    const c = getComputedStyle(d).color;
    d.remove();
    return c;
  });
  const ouvert = (await mesurer(page.locator('#musique-bouton'))).ombre;
  if (!ouvert.includes(accent) || !/1\.5px\s+inset/.test(ouvert)) ecarts.push(`menu ouvert : « ${ouvert} », attendu 1,5 px en accent ${accent}`);
  expect(ecarts, ecarts.join('\n')).toEqual([]);
});

// ---------------------------------------------------------------------------------------------------------------------
// 8. Bouton de profil

test('8. bouton de profil : « Session Stream · » puis la catégorie du profil actif ; sans catégorie, « Session Stream »', async ({ page }) => {
  const bouton = page.locator('#twitch-etat');
  const texte = async () => ((await bouton.textContent()) ?? '').replace(/\s+/g, ' ').trim();
  // Sans profil : « Session Stream » seul.
  await open(page);
  expect(await texte()).toBe('Session Stream');
  // Un profil actif : sa catégorie, et plus son titre ni son nom.
  await open(page, '?profils=trois');
  expect(await texte()).toBe('Session Stream · ARC Raiders');
  await expect(bouton).not.toContainText('raids du soir');
  await bouton.click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  await page.locator('#pf-liste .pf-radio').nth(1).click();
  await expect.poll(texte).toBe('Session Stream · World of Warcraft');
  await page.locator('#pf-liste .pf-radio').nth(2).click();
  await expect.poll(texte).toBe('Session Stream · Just Chatting');
  // Le point d'état et le chevron ne changent pas.
  await expect(bouton.locator('.pastille')).toHaveCount(1);
  await expect(bouton.locator('> .encoche')).toHaveCount(1);
  // Un profil sans catégorie : « Session Stream » seul.
  await page.locator('#pf-nouveau').click();
  await expect(page.locator('#pf-cat')).toHaveAttribute('data-vide', 'true');
  await expect.poll(texte).toBe('Session Stream');
  // Un nom long est coupé par une ellipse.
  await open(page, '?profils=long');
  const nom = await page.locator('#twitch-nom').evaluate((e) => ({ texte: e.textContent, coupe: e.scrollWidth > e.clientWidth, ellipse: getComputedStyle(e).textOverflow }));
  expect(nom.texte).toMatch(/^Session Stream · Une catégorie/);
  expect(nom.ellipse).toBe('ellipsis');
  if (page.viewportSize()!.width > 640) expect(nom.coupe).toBe(true);
});
