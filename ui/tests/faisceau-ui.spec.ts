// Thème Faisceau dans la fenêtre principale : réglage « Enchaînement » du menu Thème et trois nouvelles transitions de scène.
import { readdirSync, readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';

interface Call { cmd: string; args: any }

const calls = (page: Page, cmd: string): Promise<Call[]> =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: Call[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Ouvre le menu Thème, dans la section Scène. */
async function ouvrirMenuTheme(page: Page): Promise<void> {
  await expect(page.locator('#theme-bouton')).toBeVisible();
  await page.locator('#theme-bouton').click();
  await expect(page.locator('#theme-menu')).toBeVisible();
}

test('transitions de scène : Rubans, Vent de sable et Éclat de soleil se choisissent et sont enregistrés avec la scène', async ({ page }) => {
  await open(page);
  for (const [id, nom] of [['rubans', 'Rubans'], ['sable', 'Vent de sable'], ['lumiere', 'Éclat de soleil']] as const) {
    await page.locator('#transition-bouton').click();
    const entree = page.locator(`#transition-menu [data-transition="${id}"]`);
    await expect(entree).toHaveText(nom);
    await entree.click();
    const saved = (await calls(page, 'save_scene')).at(-1)!.args.scene as { transition?: string };
    expect(saved.transition).toBe(id);
    await expect(page.locator('#transition-bouton')).toContainText(nom);
  }
  // Elles viennent après Glissement, dans cet ordre.
  await page.locator('#transition-bouton').click();
  const ids = await page.locator('#transition-menu [data-transition]').evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.transition));
  expect(ids.slice(4, 8)).toEqual(['glissement', 'rubans', 'sable', 'lumiere']);
});

test('transitions de scène : chaque transition livrée du dépôt est proposée dans le menu, sous le nom de son manifeste', async ({ page }) => {
  await open(page);
  await page.locator('#transition-bouton').click();
  const dossier = new URL('../../transitions/', import.meta.url);
  for (const id of readdirSync(dossier)) {
    const nom = JSON.parse(readFileSync(new URL(`${id}/transition.json`, dossier), 'utf8')).name.fr as string;
    await expect(page.locator(`#transition-menu [data-transition="${id}"]`), id).toHaveText(nom);
  }
});

test('menu Thème : « Enchaînement » n\'apparaît que pour Faisceau, au même endroit, entre les thèmes et « Importer… »', async ({ page }) => {
  await open(page, '?faisceau=1');
  await ouvrirMenuTheme(page);
  const menu = page.locator('#theme-menu');
  // Thème de départ (Nocturne) : aucun réglage d'enchaînement.
  await expect(menu.locator('#theme-enchainement')).toHaveCount(0);
  await menu.locator('[data-theme="faisceau"]').click();
  await expect(menu).toBeHidden();
  await page.locator('#theme-bouton').click();
  const groupe = menu.locator('#theme-enchainement');
  await expect(groupe).toBeVisible();
  await expect(groupe.locator('[data-chain]')).toHaveText(['Rubans', 'Vent de sable', 'Éclat de soleil']);
  // Même place : juste avant le filet, lui-même avant « Importer… » (dernière ligne).
  const ordre = await menu.evaluate((e) => [...e.children].map((c) => c.tagName + (c.id ? '#' + c.id : '')));
  expect(ordre.slice(-3)).toEqual(['DIV#theme-enchainement', 'HR', 'BUTTON#theme-importer']);
  // Retour à un autre thème : le réglage disparaît.
  await menu.locator('[data-theme="nocturne"]').click();
  await page.locator('#theme-bouton').click();
  await expect(menu.locator('#theme-enchainement')).toHaveCount(0);
});

test('menu Thème : Rubans est coché par défaut ; un clic enregistre le choix, referme le menu, et il est relu', async ({ page }) => {
  await open(page, '?faisceau=1');
  await ouvrirMenuTheme(page);
  const menu = page.locator('#theme-menu');
  await menu.locator('[data-theme="faisceau"]').click();
  await page.locator('#theme-bouton').click();
  const choix = menu.locator('[data-chain]');
  await expect(menu.locator('[data-chain][aria-checked="true"]')).toHaveCount(1);
  await expect(menu.locator('[data-chain="rubans"]')).toHaveAttribute('aria-checked', 'true');
  // Cible d'au moins 44 px (la zone de toucher compte, comme pour les autres lignes de menu).
  for (const c of await choix.all()) {
    const h = await c.evaluate((e) => {
      const z = getComputedStyle(e, '::before');
      return Math.max(e.getBoundingClientRect().height, z.position === 'absolute' ? parseFloat(z.height) || 0 : 0);
    });
    expect(h).toBeGreaterThanOrEqual(43.9);
  }
  await menu.locator('[data-chain="sable"]').click();
  await expect(menu).toBeHidden();
  expect((await calls(page, 'set_theme_chain')).map((c) => c.args)).toEqual([{ chain: 'sable' }]);
  // Rouvert : le choix courant est marqué.
  await page.locator('#theme-bouton').click();
  await expect(menu.locator('[data-chain="sable"]')).toHaveAttribute('aria-checked', 'true');
  await expect(menu.locator('[data-chain="rubans"]')).toHaveAttribute('aria-checked', 'false');
  await menu.locator('[data-chain="lumiere"]').click();
  expect((await calls(page, 'set_theme_chain')).map((c) => c.args)).toEqual([{ chain: 'sable' }, { chain: 'lumiere' }]);
});

test('menu Thème : un enchaînement déjà enregistré est relu au départ', async ({ page }) => {
  await open(page, '?faisceau=1&enchainement=lumiere');
  await ouvrirMenuTheme(page);
  const menu = page.locator('#theme-menu');
  await menu.locator('[data-theme="faisceau"]').click();
  await page.locator('#theme-bouton').click();
  await expect(menu.locator('[data-chain="lumiere"]')).toHaveAttribute('aria-checked', 'true');
});
