// Unification des commandes et des réglages de scène : grille des rangs, épingles, résumés, bouton d'ajout, section Scène,
// barre du haut, menu Paramètres et panneau Texte (spec du 18 décembre 2026, section 6). L'API est simulée par `mockApi`.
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

const lastSaved = async (page: Page) => (await calls(page, 'save_scene')).at(-1)!.args.scene as {
  name: string;
  transition?: string;
  items: { visible?: boolean; kind: { type: string; text?: string; file?: string; theme?: string } }[];
};

const sceneBtn = (page: Page, name: string) => page.locator(`#scenes .scene-btn[data-scene="${name}"]`);
const rangs = (page: Page) => page.locator('#calques > li');
const rangDe = (page: Page, classe: string) => page.locator(`#calques > li.${classe}`);

/** Abscisse (gauche) d'un élément, dans la fenêtre. */
/** Attend la fin des transitions (un menu qui s'ouvre grandit de .97 à 1) avant de mesurer. */
const calme = (page: Page): Promise<void> =>
  page.evaluate(async () => { await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
const gauche = (l: Locator): Promise<number> => l.evaluate((e) => e.getBoundingClientRect().left);

/** La hauteur d'un bouton de la variante normale : celle de `--h` (36 px à la souris, 44 px au doigt). */
const hauteurNormale = (page: Page): Promise<number> =>
  page.evaluate(() => {
    const d = document.createElement('div');
    d.style.blockSize = 'var(--h)';
    d.style.position = 'absolute';
    document.body.append(d);
    const h = d.getBoundingClientRect().height;
    d.remove();
    return h;
  });

// 1. Grille : le nom, la bascule et le chevron sont aux mêmes abscisses sur tous les rangs ; le chevron est le dernier élément.
for (const scene of ['Démarrage', 'Jeu + Webcam']) {
  test(`grille des rangs (${scene}) : nom, bascule et chevron alignés d'un rang à l'autre, chevron en dernier`, async ({ page }) => {
    await open(page);
    await sceneBtn(page, scene).click();
    await expect(rangs(page).first()).toBeVisible();
    const n = await rangs(page).count();
    expect(n).toBeGreaterThanOrEqual(4);
    const mesures = await rangs(page).evaluateAll((lis) => lis.map((li) => {
      const rang = li.querySelector<HTMLElement>(':scope > .calque-ligne')!;
      const x = (s: string) => rang.querySelector<HTMLElement>(s)?.getBoundingClientRect().left ?? NaN;
      const dernier = rang.lastElementChild as HTMLElement;
      const droites = [...rang.children].map((c) => (c as HTMLElement).getBoundingClientRect().right);
      return {
        cle: (li as HTMLElement).dataset.cle,
        nom: x('.calque-nom'),
        bascule: x(':scope > .calque-interrupteur'),
        chevron: x(':scope > .calque-chevron'),
        dernierEstChevron: dernier.classList.contains('calque-chevron'),
        chevronAGauche: dernier.getBoundingClientRect().right >= Math.max(...droites) - 0.5,
      };
    }));
    for (const m of mesures) {
      expect(m.dernierEstChevron, `${m.cle} : le chevron est le dernier élément`).toBe(true);
      expect(m.chevronAGauche, `${m.cle} : le chevron est le plus à droite`).toBe(true);
      expect(Math.abs(m.nom - mesures[0]!.nom), `${m.cle} : abscisse du nom`).toBeLessThanOrEqual(0.5);
      expect(Math.abs(m.bascule - mesures[0]!.bascule), `${m.cle} : abscisse de la bascule`).toBeLessThanOrEqual(0.5);
      expect(Math.abs(m.chevron - mesures[0]!.chevron), `${m.cle} : abscisse du chevron`).toBeLessThanOrEqual(0.5);
    }
    // Ordre de lecture : bascule puis chevron.
    expect(mesures[0]!.bascule).toBeLessThan(mesures[0]!.chevron);
  });
}

// 2. Épingles et poignées.
test('épingles : Tchat, Alerte de sub et Fond sont épinglés (image, non focalisable) ; les autres calques ont leur poignée', async ({ page }) => {
  await open(page);
  const attendus: [string, string][] = [['calque-tchat', 'Épinglé au premier plan'], ['calque-alerte', 'Épinglé au premier plan'], ['calque-background', 'Épinglé au fond']];
  for (const [classe, libelle] of attendus) {
    const rang = rangDe(page, classe);
    const epingle = rang.locator('.calque-ligne > .calque-epingle');
    await expect(epingle, classe).toHaveCount(1);
    await expect(epingle).toHaveAttribute('role', 'img');
    await expect(epingle).toHaveAttribute('aria-label', libelle);
    expect(await epingle.evaluate((e) => (e as HTMLElement).tabIndex), `${classe} : épingle non focalisable`).toBe(-1);
    await expect(rang.locator('.calque-poignee')).toHaveCount(0);
  }
  for (const classe of ['calque-text', 'calque-countdown']) {
    const rang = rangDe(page, classe).first();
    await expect(rang.locator('.calque-poignee')).toHaveCount(1);
    await expect(rang.locator('.calque-epingle')).toHaveCount(0);
  }
  // Épingle et poignée occupent la même colonne.
  const x = await rangs(page).evaluateAll((lis) => lis.map((li) => li.querySelector<HTMLElement>(':scope > .calque-ligne > :first-child')!.getBoundingClientRect().left));
  for (const v of x) expect(Math.abs(v - x[0]!)).toBeLessThanOrEqual(0.5);
  // L'ordre : Tchat, Alerte en tête, Fond en dernier.
  const cles = await rangs(page).evaluateAll((lis) => lis.map((li) => (li as HTMLElement).dataset.cle));
  expect(cles.slice(0, 2)).toEqual(['tchat', 'alerte']);
  expect(cles.at(-1)).toBe(`i0`);
});

// 3. Plus aucune pastille sur un rang.
test('rangs : aucune pastille ; les seules commandes sont la poignée, le nom, la bascule et le chevron', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  for (const scene of ['Démarrage', 'Jeu + Webcam', 'Pause']) {
    await sceneBtn(page, scene).click();
    await expect(page.locator('#calques .calque-ligne .pastille-bouton')).toHaveCount(0);
    await expect(page.locator('#calques .calque-ligne .ancre')).toHaveCount(0);
    await expect(page.locator('#calques .calque-ligne .ancre-pastille')).toHaveCount(0);
    const boutons = await rangs(page).evaluateAll((lis) => lis.map((li) => li.querySelectorAll(':scope > .calque-ligne button').length));
    for (const b of boutons) expect(b).toBe(2); // le bouton du nom et la bascule
  }
  // Les actions de l'alerte sont dans son panneau (replié), pas sur le rang.
  await expect(page.locator('#alerte-reconnecter')).toBeHidden();
  await expect(page.locator('#alerte-tester')).toBeHidden();
});

// 4. Résumés en lecture seule.
test('résumés : Tchat, Alerte (trois états), Texte, Compte à rebours, Fond et Webcam', async ({ page }) => {
  await open(page);
  const detail = (classe: string) => rangDe(page, classe).first().locator('.calque-ligne > .calque-detail');
  await expect(detail('calque-tchat')).toHaveText('Toutes les scènes');
  await expect(detail('calque-alerte')).toHaveText('Toutes les scènes');
  await expect(detail('calque-countdown')).toHaveText('5 min');
  await expect(detail('calque-background')).toHaveText('Nocturne');
  // Texte : police et taille, mis à jour par le panneau.
  await rangDe(page, 'calque-text').first().locator('.calque-bouton').click();
  await page.locator('#texte-taille').fill('72');
  await page.locator('#texte-taille').press('Enter');
  await page.locator('#texte-taille').blur();
  await expect(detail('calque-text')).toHaveText('Segoe UI · 72 px');
  // Le résumé n'est pas une commande.
  expect(await detail('calque-text').evaluate((e) => e.tagName)).toBe('SPAN');
  // Compte à rebours : la durée choisie dans le panneau.
  await rangDe(page, 'calque-countdown').first().locator('.calque-bouton').click();
  await page.locator('.pastille-duree').click();
  await page.locator('.duree-menu [data-minutes="10"]').click();
  await expect(detail('calque-countdown')).toHaveText('10 min');
  // Webcam : « Miroir » seulement quand le miroir est actif.
  await sceneBtn(page, 'Jeu + Webcam').click();
  await expect(detail('calque-webcam')).toHaveText('');
  await rangDe(page, 'calque-webcam').locator('.calque-bouton').click();
  await page.locator('#outil-miroir').click();
  await expect(detail('calque-webcam')).toHaveText('Miroir');
  await expect(detail('calque-screen')).toHaveText('');
});

test('résumés : Alerte de sub « Reconnexion requise » (point d\'alerte) et « Non installée »', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  const detail = page.locator('#calques > li.calque-alerte .calque-ligne > .calque-detail');
  await expect(detail).toHaveText('Reconnexion requise');
  await expect(detail.locator('.calque-point')).toHaveCount(1);
  const warn = await page.evaluate(() => {
    const d = document.createElement('span');
    d.style.color = 'var(--warn)';
    document.body.append(d);
    const c = getComputedStyle(d).color;
    d.remove();
    return c;
  });
  expect(await detail.evaluate((e) => getComputedStyle(e).color)).toBe(warn);
  expect(await detail.locator('.calque-point').evaluate((e) => getComputedStyle(e).backgroundColor)).toBe(warn);
  await page.goto('/?alerte=absente');
  await expect(page.locator('#calques > li.calque-alerte .calque-ligne > .calque-detail')).toHaveText('Non installée');
});

test('résumé du Fond : le nom du thème, puis l\'enchaînement pour Faisceau', async ({ page }) => {
  await open(page, '?faisceau=1');
  const detail = rangDe(page, 'calque-background').locator('.calque-ligne > .calque-detail');
  await rangDe(page, 'calque-background').locator('.calque-bouton').click();
  await page.locator('#theme-bouton').click();
  await page.locator('#theme-menu [data-theme="faisceau"]').click();
  await expect(detail).toHaveText('Faisceau · Rubans');
});

// 5. Alerte de sub dépliable.
test('alerte de sub : la ligne se déplie et « Tester l\'alerte » est dans son panneau', async ({ page }) => {
  await open(page);
  const rang = rangDe(page, 'calque-alerte');
  await expect(rang).toHaveAttribute('data-depliable', 'true');
  await expect(rang.locator('.calque-bouton')).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#alerte-tester')).toBeHidden();
  await rang.locator('.calque-bouton').click();
  await expect(rang.locator('.calque-bouton')).toHaveAttribute('aria-expanded', 'true');
  const tester = rang.locator('.calque-panneau #alerte-tester');
  await expect(tester).toBeVisible();
  await expect(tester).toHaveText('Tester l\'alerte');
  await expect(page.locator('#alerte-reconnecter')).toHaveCount(0);
  await tester.click();
  expect((await calls(page, 'test_sub_alert')).length).toBe(1);
});

test('alerte de sub : « Reconnecter Twitch » est dans le panneau quand la reconnexion est requise', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  const rang = rangDe(page, 'calque-alerte');
  await rang.locator('.calque-bouton').click();
  await expect(rang.locator('.calque-panneau #alerte-reconnecter')).toBeVisible();
  await expect(rang.locator('.calque-panneau #alerte-reconnecter')).toHaveText('Reconnecter Twitch');
  await expect(rang.locator('.calque-panneau #alerte-tester')).toBeVisible();
});

// 6. Un seul bouton Ajouter un calque.
test('ajouter : un seul bouton, un menu de cinq options, les calques présents désactivés, choisir Texte ajoute un texte', async ({ page }) => {
  await open(page);
  await expect(page.locator('#ajouter > button')).toHaveCount(1);
  const bouton = page.locator('#ajouter-bouton');
  await expect(bouton).toHaveText(/Ajouter un calque/);
  await expect(bouton.locator('.encoche')).toHaveCount(1);
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  const menu = page.locator('#couche-menus [role="menu"]');
  await expect(menu).toBeVisible();
  const ids = await menu.locator('[role="menuitem"]').evaluateAll((els) => els.map((e) => e.id));
  expect(ids).toEqual(['ajouter-ecran', 'ajouter-webcam', 'ajouter-texte', 'ajouter-chrono', 'ajouter-fond']);
  // Démarrage : un Fond, ni Écran ni Webcam.
  await expect(page.locator('#ajouter-fond')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#ajouter-fond')).toContainText('déjà dans la scène');
  await expect(page.locator('#ajouter-ecran')).not.toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#ajouter-webcam')).not.toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#ajouter-texte')).not.toHaveAttribute('aria-disabled', 'true');
  // Un choix désactivé ne fait rien et laisse le menu ouvert.
  const avant = await rangs(page).count();
  await page.locator('#ajouter-fond').click({ force: true });
  await expect(rangs(page)).toHaveCount(avant);
  // Échap ferme le menu et rend le focus à son bouton.
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await expect(bouton).toBeFocused();
  // Texte : ajoute un calque texte, ferme le menu.
  await bouton.click();
  await page.locator('#ajouter-texte').click();
  await expect(menu).toBeHidden();
  await expect(rangs(page)).toHaveCount(avant + 1);
  await expect(page.locator('#calques > li.calque-text')).toHaveCount(3);
  expect((await lastSaved(page)).items.filter((i) => i.kind.type === 'Text')).toHaveLength(3);
  // Jeu + Webcam : Écran et Webcam sont déjà là, Fond ne l'est pas.
  await sceneBtn(page, 'Jeu + Webcam').click();
  await bouton.click();
  await expect(page.locator('#ajouter-ecran')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#ajouter-webcam')).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#ajouter-ecran')).toContainText('déjà dans la scène');
  await expect(page.locator('#ajouter-fond')).not.toHaveAttribute('aria-disabled', 'true');
});

// 7. Section Scène : Musique et Transition.
test('section Scène : Musique et Transition sont des menus, sans bascule ; « Aucune » retire la musique', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#calques > li.calque-musique, #calques > li.calque-transition')).toHaveCount(0);
  const section = page.locator('#scene-reglages');
  await expect(section.locator('h3')).toHaveText('Scène');
  await expect(section).toContainText('Ce qui n\'est pas un calque.');
  await expect(section.locator('#musique-bouton')).toBeVisible();
  await expect(section.locator('#transition-bouton')).toBeVisible();
  await expect(section.locator('[role="switch"]')).toHaveCount(0);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(page.locator('#musique-bouton .encoche')).toHaveCount(1);
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-fichier]').first().click();
  const fichier = (await lastSaved(page)).items.find((i) => i.kind.type === 'Music')!.kind.file!;
  await expect(page.locator('#musique-nom')).toHaveText(fichier);
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-aucune]').click();
  expect((await lastSaved(page)).items.some((i) => i.kind.type === 'Music')).toBe(false);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  // Transition : un menu, « Aucune » comprise.
  await page.locator('#transition-bouton').click();
  await expect(page.locator('#transition-menu [data-transition=""]')).toHaveCount(1);
  await page.locator('#transition-menu [data-transition="tuiles"]').click();
  await expect(page.locator('#transition-nom')).toHaveText('Tuiles');
  expect((await lastSaved(page)).transition).toBe('tuiles');
});

test('section Scène : une musique masquée s\'affiche « Aucune » ; choisir un fichier l\'enregistre et la rend visible', async ({ page }) => {
  await open(page, '?musiqueMasquee=1');
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-fichier="Attente douce.mp3"]').click();
  const musique = (await lastSaved(page)).items.find((i) => i.kind.type === 'Music')!;
  expect(musique.kind.file).toBe('Attente douce.mp3');
  expect(musique.visible).not.toBe(false);
  await expect(page.locator('#musique-nom')).toHaveText('Attente douce.mp3');
  expect((await lastSaved(page)).items.filter((i) => i.kind.type === 'Music')).toHaveLength(1);
});

// 8. Barre du haut.
test('barre du haut : profil, Paramètres et Démarrer le direct ont la même hauteur normale ; Paramètres ouvert : chevron tourné et contour d\'accent', async ({ page }) => {
  await open(page);
  const h = await hauteurNormale(page);
  for (const id of ['#twitch-etat', '#reglages-bouton', '#direct']) {
    await expect(page.locator(id), id).toBeVisible();
    const b = await page.locator(id).boundingBox();
    expect(b!.height, id).toBeCloseTo(h, 0);
  }
  await expect(page.locator('#twitch-etat')).toHaveAttribute('data-variant', 'secondaire');
  await expect(page.locator('#twitch-etat > .encoche')).toHaveCount(1);
  await expect(page.locator('#reglages-bouton')).toHaveAttribute('data-variant', 'secondaire');
  // Le bouton de connexion (sans compte) a la même hauteur.
  await page.goto('/?login=0');
  await expect(page.locator('#connexion-bouton')).toBeVisible();
  expect((await page.locator('#connexion-bouton').boundingBox())!.height).toBeCloseTo(h, 0);
  await expect(page.locator('#connexion-bouton')).toHaveAttribute('data-variant', 'secondaire');
  // Paramètres ouvert.
  const bouton = page.locator('#reglages-bouton');
  const encoche = bouton.locator('> .encoche');
  expect(await encoche.evaluate((e) => getComputedStyle(e).rotate)).not.toBe('180deg');
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  await expect.poll(() => encoche.evaluate((e) => getComputedStyle(e).rotate)).toBe('180deg');
  await expect.poll(() => bouton.evaluate((e) => getComputedStyle(e).boxShadow)).toMatch(/rgb\(169, 139, 255\).*inset/);
});

// 9. Menu Paramètres.
test('Paramètres : quatre rubriques, réglages alignés dans une colonne fixe, « Couper le micro » est une bascule', async ({ page }) => {
  await open(page);
  await page.locator('#reglages-bouton').click();
  const panneau = page.locator('#reglages-panneau');
  await expect(panneau).toBeVisible();
  const titres = await panneau.locator('.reglages-titre').allTextContents();
  expect(titres).toEqual(['Sources', 'Diffusion', 'Appareils', 'Application']);
  await expect(panneau.locator('.reglages-rub')).toHaveCount(4);
  await expect(page.locator('#ipad-qr')).toBeVisible();
  await calme(page);
  const ids = ['#camera-bouton', '#micro-bouton', '#vocal-bouton', '#format-bouton', '#pause-muet', '#raccourcis-dossier', '#ipad-qr', '#maj-chercher'];
  const xs: number[] = [];
  for (const id of ids) xs.push(await gauche(page.locator(id)));
  for (const [i, x] of xs.entries()) expect(Math.abs(x - xs[0]!), ids[i]).toBeLessThanOrEqual(0.5);
  // Les menus occupent toute la colonne des commandes : panneau de 26 rem, retrait de 16 px, libellés de 120 px et écart de 12 px (charte des formes, section 7).
  const rem = await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  for (const id of ['#camera-bouton', '#micro-bouton', '#vocal-bouton', '#format-bouton']) {
    const b = await page.locator(id).boundingBox();
    expect(b!.width, id).toBeCloseTo(26 * rem - 2 * 16 - 120 - 12, 0);
  }
  expect((await page.locator('#ipad-qr').boundingBox())!.width).toBeGreaterThanOrEqual(111.5);
  // Bascule : rôle, état, appel.
  const muet = page.locator('#pause-muet');
  await expect(muet).toHaveAttribute('role', 'switch');
  await expect(muet).toHaveAttribute('aria-checked', 'false');
  await expect(panneau).toContainText('Couper le micro');
  await muet.click();
  await expect(muet).toHaveAttribute('aria-checked', 'true');
  expect((await calls(page, 'set_pause_mute')).at(-1)!.args).toMatchObject({ enabled: true });
  await muet.click();
  await expect(muet).toHaveAttribute('aria-checked', 'false');
  expect((await calls(page, 'set_pause_mute')).at(-1)!.args).toMatchObject({ enabled: false });
});

// 10. Panneau Texte.
test('panneau Texte : un réglage par ligne, dans l\'ordre Texte, Police, Taille, Style, Alignement, Couleur (charte des formes, section 5)', async ({ page }) => {
  await open(page);
  await rangDe(page, 'calque-text').first().locator('.calque-bouton').click();
  const panneau = page.locator('#calques > li.calque-text[data-ouvert="true"] > .calque-panneau');
  await expect(panneau).toBeVisible();
  const centreY = async (sel: string) => {
    const b = (await panneau.locator(sel).boundingBox())!;
    return b.y + b.height / 2;
  };
  const [champ, police, taille, gras, align, couleur, supprimer] = [
    await centreY('#outil-champ'), await centreY('#texte-police-bouton'), await centreY('#texte-taille'),
    await centreY('#texte-gras'), await centreY('#texte-alignement [data-align="center"]'), await centreY('#texte-couleur-hex'), await centreY('#outil-supprimer'),
  ];
  const ordre = [champ, police, taille, gras, align, couleur, supprimer];
  for (let i = 1; i < ordre.length; i += 1) expect(ordre[i]! - ordre[i - 1]!, `ligne ${i} sous la précédente`).toBeGreaterThan(25);
  await expect(page.locator('#outil-supprimer')).toHaveText('Supprimer le calque');
  // Le champ « Texte » prend toute la colonne des commandes.
  const p = (await panneau.boundingBox())!;
  const c = (await panneau.locator('#outil-champ').boundingBox())!;
  expect(c.width).toBeGreaterThan(p.width * 0.5);
});
