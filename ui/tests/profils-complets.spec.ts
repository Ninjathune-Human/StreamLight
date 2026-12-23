// Profils complets : choisir un profil Session Stream applique ses scènes, sa webcam et ses réglages (mock, sans Tauri).
import { expect, test, type Locator, type Page } from '@playwright/test';

let erreurs: string[];

test.beforeEach(({ page }) => {
  erreurs = [];
  page.on('console', (m) => {
    if (m.type() === 'error') erreurs.push(m.text());
  });
  page.on('pageerror', (e) => erreurs.push(String(e)));
});

test.afterEach(() => {
  expect(erreurs, 'erreurs de console').toEqual([]);
});

async function ouvrir(page: Page, query = '?profils=trois'): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn').first()).toBeVisible();
}

/** Souris sur PC, doigt sur iPad. */
async function toucher(l: Locator): Promise<void> {
  if (test.info().project.use.hasTouch) await l.tap();
  else await l.click();
}

const panneau = (page: Page) => page.locator('#twitch-menu');
const profil = (page: Page, nom: string) => page.locator('#pf-liste').getByRole('radio', { name: nom, exact: true });
const carte = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const luminosite = (page: Page) => page.locator('#image-brightness');
const appels = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: { cmd: string; args: any }[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);

const points = (page: Page, nom: string) => page.getByRole('button', { name: `Options du profil ${nom}`, exact: true });
const noms = (page: Page) => page.locator('#pf-liste [role="radio"]');
const scenes = (page: Page) => page.locator('#scenes .scene-nom').allTextContents();

/** Supprimer en deux temps : la confirmation n'est prise qu'après le délai de lecture. */
async function supprimer(page: Page): Promise<void> {
  const sup = page.locator('#pf-supprimer');
  await expect(sup).not.toHaveAttribute('aria-disabled', 'true');
  await toucher(sup);
  await expect(sup).toHaveText('Confirmer la suppression');
  await page.waitForTimeout(700);
  await toucher(sup);
}

async function ouvrirPanneau(page: Page): Promise<void> {
  await toucher(page.locator('#twitch-etat'));
  await expect(panneau(page)).toBeVisible();
}

test('choisir_un_profil_change_les_scenes_et_la_webcam', async ({ page }) => {
  await ouvrir(page);
  await expect(carte(page, 'Raid')).toHaveCount(0);
  await expect(luminosite(page)).toHaveValue('0');
  await ouvrirPanneau(page);
  await toucher(profil(page, 'WoW'));
  await expect(carte(page, 'Raid')).toHaveCount(1);
  await expect(luminosite(page)).toHaveValue('20');
  await expect(profil(page, 'WoW')).toHaveAttribute('aria-checked', 'true');
  await expect(panneau(page)).not.toHaveAttribute('aria-busy', 'true');
  await toucher(profil(page, 'ARC Raiders'));
  await expect(carte(page, 'Raid')).toHaveCount(0);
  await expect(luminosite(page)).toHaveValue('0');
});

test('une_retouche_en_attente_reste_dans_le_profil_quitte', async ({ page }) => {
  await ouvrir(page);
  await expect(page.locator('#pf-liste [role="radio"]')).toHaveCount(3);
  // Envoi de l'image limité en cadence : le second réglage est encore en attente quand l'autre profil est choisi, dans la même tâche.
  await page.evaluate(async () => {
    const c = document.getElementById('image-brightness') as HTMLInputElement;
    const regler = (v: string) => {
      c.value = v;
      c.dispatchEvent(new Event('input', { bubbles: true }));
    };
    regler('10');
    await new Promise((r) => setTimeout(r, 10));
    regler('55');
    document.getElementById('twitch-etat')!.click();
    document.querySelectorAll<HTMLElement>('#pf-liste .pf-radio')[1]!.click();
  });
  await expect(luminosite(page)).toHaveValue('20');
  await toucher(profil(page, 'ARC Raiders'));
  await expect(luminosite(page)).toHaveValue('55');
});

test('nouveau_profil_hors_direct_repart_des_scenes_livrees', async ({ page }) => {
  await ouvrir(page);
  await ouvrirPanneau(page);
  await toucher(profil(page, 'WoW'));
  await expect(carte(page, 'Raid')).toHaveCount(1);
  await toucher(page.locator('#pf-nouveau'));
  await expect(carte(page, 'Raid')).toHaveCount(0);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await expect(luminosite(page)).toHaveValue('0');
  await expect(profil(page, 'WoW')).toHaveAttribute('aria-checked', 'false');
});

test('en_direct_les_autres_profils_sont_desactives', async ({ page }) => {
  await ouvrir(page);
  await toucher(page.locator('#direct'));
  await expect(page.locator('#direct')).toHaveAttribute('data-etat', 'direct');
  await ouvrirPanneau(page);
  for (const nom of ['WoW', 'Just Chatting']) {
    await expect(profil(page, nom)).toHaveAttribute('aria-disabled', 'true');
    await expect(profil(page, nom)).toHaveAttribute('title', 'Changement de profil hors direct');
  }
  await expect(profil(page, 'ARC Raiders')).not.toHaveAttribute('aria-disabled', 'true');
  // Playwright juge un bouton aria-disabled non actionnable : on force l'appui, comme le ferait un doigt.
  if (test.info().project.use.hasTouch) await profil(page, 'WoW').tap({ force: true });
  else await profil(page, 'WoW').click({ force: true });
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
  expect(await appels(page, 'select_profile')).toHaveLength(0);
  await expect(page.locator('#pf-titre')).toBeEditable();
  await page.locator('#pf-titre').fill('Titre en direct');
  await page.locator('#pf-titre').press('Enter');
  await expect.poll(async () => (await appels(page, 'set_profile_title')).at(-1)?.args).toEqual({ title: 'Titre en direct' });
  // « Nouveau profil » en direct : créé, pas activé, renommage sur la nouvelle ligne.
  await toucher(page.locator('#pf-nouveau'));
  await expect(page.getByRole('textbox', { name: 'Nom du profil' })).toHaveValue('Nouveau profil');
  await page.getByRole('textbox', { name: 'Nom du profil' }).press('Enter');
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
  await expect(profil(page, 'Nouveau profil')).toHaveAttribute('aria-disabled', 'true');
});

test('pendant_le_demarrage_du_direct_les_autres_profils_sont_desactives', async ({ page }) => {
  // Démarrage retardé au-delà du délai des attentes : le direct n'est pas encore là, le profil à l'antenne ne change
  // pourtant déjà plus.
  await ouvrir(page, '?profils=trois&latence=8000');
  await toucher(page.locator('#direct'));
  await expect(page.locator('#direct')).toHaveAttribute('aria-busy', 'true');
  await ouvrirPanneau(page);
  for (const nom of ['WoW', 'Just Chatting']) {
    await expect(profil(page, nom)).toHaveAttribute('aria-disabled', 'true');
    await expect(profil(page, nom)).toHaveAttribute('title', 'Changement de profil hors direct');
  }
  await expect(profil(page, 'ARC Raiders')).not.toHaveAttribute('aria-disabled', 'true');
  // Toujours pendant le démarrage.
  await expect(page.locator('#direct')).toHaveAttribute('aria-busy', 'true');
  await expect(page.locator('#direct')).toHaveAttribute('data-etat', 'repos');
  expect(await appels(page, 'select_profile')).toHaveLength(0);
});

test('en_direct_le_mock_refuse_meme_le_profil_actif_comme_le_coeur', async ({ page }) => {
  await ouvrir(page);
  await toucher(page.locator('#direct'));
  await expect(page.locator('#direct')).toHaveAttribute('data-etat', 'direct');
  const code = await page.evaluate(() =>
    (window as unknown as { __mock: { selectProfile(id: string): Promise<unknown> } }).__mock
      .selectProfile('p1')
      .then(() => 'accepté', (e: { code?: string }) => e.code),
  );
  expect(code).toBe('profil_en_direct');
});

test('supprimer_est_desactive_pour_le_profil_actif', async ({ page }) => {
  await ouvrir(page);
  await ouvrirPanneau(page);
  await toucher(points(page, 'ARC Raiders'));
  const sup = page.locator('#pf-supprimer');
  await expect(sup).toHaveAttribute('aria-disabled', 'true');
  await expect(sup).toHaveAttribute('title', 'Choisis un autre profil avant de supprimer celui-ci');
  if (test.info().project.use.hasTouch) await sup.tap({ force: true });
  else await sup.click({ force: true });
  await expect(sup).toHaveText('Supprimer');
  await expect(page.locator('#pf-menu')).toBeVisible();
  expect(await appels(page, 'delete_profile')).toHaveLength(0);
});

test('pas_d_etat_aucun_profil', async ({ page }) => {
  await ouvrir(page, '');
  await ouvrirPanneau(page);
  await expect(page.locator('#pf-liste [role="radio"]')).toHaveCount(1);
  await expect(profil(page, 'Mon profil')).toHaveAttribute('aria-checked', 'true');
  await expect(page.locator('#pf-edition')).toBeVisible();
  await expect(page.locator('#pf-vide')).toHaveCount(0);
});

test('attente_pendant_le_changement', async ({ page }) => {
  await ouvrir(page, '?profils=trois&latence=600');
  await ouvrirPanneau(page);
  await toucher(profil(page, 'WoW'));
  await expect(panneau(page)).toHaveAttribute('aria-busy', 'true');
  await toucher(profil(page, 'Just Chatting'));
  await expect(panneau(page)).not.toHaveAttribute('aria-busy', 'true');
  await expect(profil(page, 'WoW')).toHaveAttribute('aria-checked', 'true');
  await expect(carte(page, 'Raid')).toHaveCount(1);
  expect((await appels(page, 'select_profile')).map((a) => a.args)).toEqual([{ id: 'p2' }]);
});

test('supprimer_un_profil_non_actif_depuis_sa_ligne', async ({ page }) => {
  await ouvrir(page);
  const avant = await scenes(page);
  await ouvrirPanneau(page);
  await expect(points(page, 'Just Chatting')).toHaveAttribute('title', 'Options du profil Just Chatting');
  await toucher(points(page, 'Just Chatting'));
  await supprimer(page);
  await expect(noms(page)).toHaveText(['ARC Raiders', 'WoW']);
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
  expect(await scenes(page)).toEqual(avant);
  expect((await appels(page, 'delete_profile')).map((a) => a.args)).toEqual([{ id: 'p3' }]);
  expect(await appels(page, 'select_profile')).toHaveLength(0);
});

test('dupliquer_un_profil_non_actif_depuis_sa_ligne', async ({ page }) => {
  await ouvrir(page);
  await ouvrirPanneau(page);
  await toucher(points(page, 'WoW'));
  await toucher(page.locator('#pf-dupliquer'));
  await expect(profil(page, 'WoW copie')).toHaveAttribute('aria-checked', 'false');
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
  expect((await appels(page, 'duplicate_profile')).map((a) => a.args)).toEqual([{ id: 'p2' }]);
});

test('ouvrir_le_menu_d_une_ligne_ne_change_pas_de_profil', async ({ page }) => {
  await ouvrir(page);
  await ouvrirPanneau(page);
  for (const nom of ['ARC Raiders', 'WoW', 'Just Chatting']) await expect(points(page, nom)).toBeVisible();
  // Lues au même instant : le panneau s'ouvre avec une animation.
  const colonnes = await page.locator('#pf-liste [aria-controls="pf-menu"]').evaluateAll((l) => l.map((e) => Math.round(e.getBoundingClientRect().x)));
  expect(colonnes, 'même colonne sur toutes les lignes').toEqual([colonnes[0], colonnes[0], colonnes[0]]);
  await toucher(points(page, 'WoW'));
  await expect(page.locator('#pf-menu')).toBeVisible();
  await expect(points(page, 'WoW')).toHaveAttribute('aria-expanded', 'true');
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
  expect(await appels(page, 'select_profile')).toHaveLength(0);
  // Échap ferme le menu seul et rend le focus au bouton de la ligne.
  await page.keyboard.press('Escape');
  await expect(page.locator('#pf-menu')).toBeHidden();
  await expect(points(page, 'WoW')).toBeFocused();
  await expect(panneau(page)).toBeVisible();
  // Un seul menu à la fois ; une suppression armée sur une ligne ne se reporte pas sur une autre.
  await toucher(points(page, 'Just Chatting'));
  await toucher(page.locator('#pf-supprimer'));
  await expect(page.locator('#pf-supprimer')).toHaveText('Confirmer la suppression');
  await toucher(points(page, 'ARC Raiders'));
  await expect(page.locator('#pf-menu')).toBeVisible();
  await expect(page.locator('#pf-liste [aria-controls="pf-menu"][aria-expanded="true"]')).toHaveCount(1);
  await expect(page.locator('#pf-supprimer')).toHaveText('Supprimer');
  await expect(page.locator('#pf-supprimer')).toHaveAttribute('aria-disabled', 'true');
  // Appui à l'extérieur.
  await toucher(page.locator('#pf-titre-compte'));
  await expect(page.locator('#pf-menu')).toBeHidden();
  expect(await appels(page, 'delete_profile')).toHaveLength(0);
});

test('en_direct_dupliquer_et_supprimer_un_profil_non_actif_restent_permis', async ({ page }) => {
  await ouvrir(page);
  await toucher(page.locator('#direct'));
  await expect(page.locator('#direct')).toHaveAttribute('data-etat', 'direct');
  await ouvrirPanneau(page);
  await toucher(points(page, 'WoW'));
  await toucher(page.locator('#pf-dupliquer'));
  await expect(profil(page, 'WoW copie')).toHaveCount(1);
  await toucher(points(page, 'WoW'));
  await supprimer(page);
  // Comme dans le cœur, la copie s'ajoute en fin de liste.
  await expect(noms(page)).toHaveText(['ARC Raiders', 'Just Chatting', 'WoW copie']);
  await expect(profil(page, 'ARC Raiders')).toHaveAttribute('aria-checked', 'true');
});
