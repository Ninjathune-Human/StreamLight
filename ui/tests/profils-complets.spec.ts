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

test('supprimer_est_desactive_pour_le_profil_actif', async ({ page }) => {
  await ouvrir(page);
  await ouvrirPanneau(page);
  await toucher(page.getByRole('button', { name: 'Options du profil' }));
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
