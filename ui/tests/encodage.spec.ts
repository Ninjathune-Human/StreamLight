// Paramètres > Diffusion : choix Qualité, Performance P4 ou Performance P3 de l'encodage (spec 2026-12-24), API simulée par `mockApi`.
import { expect, test, type Page } from '@playwright/test';

const calls = (page: Page) =>
  page.evaluate(() => (window as unknown as { __mock: { calls: { cmd: string; args: unknown }[] } }).__mock.calls.filter((c) => c.cmd === 'set_encoding'));

async function ouvrirReglages(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.locator('#reglages-bouton').click();
}

const CHOIX = [
  ['p4', 'Performance P4', 'Encodeur moins chargé et moins de latence, image très légèrement moins fine.'],
  ['p3', 'Performance P3', 'Encodeur le moins chargé, image un peu moins fine.'],
  ['qualite', 'Qualité', 'Image la plus fine, encodeur plus chargé.'],
] as const;

test('encodage : Qualité au départ, trois entrées avec leur infobulle, et chaque choix part au backend', async ({ page }) => {
  await ouvrirReglages(page);
  const bouton = page.locator('#reglages-panneau #encodage-bouton');
  await expect(bouton).toContainText('Qualité');
  await bouton.click();
  const menu = page.locator('#encodage-menu');
  await expect(menu.locator('[role="option"]')).toHaveText(['Qualité', 'Performance P4', 'Performance P3']);
  await expect(menu.locator('[data-encodage="qualite"]')).toHaveAttribute('aria-selected', 'true');
  for (const [id, , aide] of CHOIX) await expect(menu.locator(`[data-encodage="${id}"]`)).toHaveAttribute('title', aide);
  await page.keyboard.press('Escape');
  if ((await page.locator('#reglages-bouton').getAttribute('aria-expanded')) !== 'true') await page.locator('#reglages-bouton').click();
  for (const [id, nom] of CHOIX) {
    await bouton.click();
    await menu.locator(`[data-encodage="${id}"]`).click();
    expect((await calls(page)).at(-1)!.args).toEqual({ encoding: id });
    await expect(bouton).toHaveText(nom);
    await bouton.click();
    await expect(menu.locator(`[data-encodage="${id}"]`)).toHaveAttribute('aria-selected', 'true');
    await bouton.click();
    await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  }
});

test('encodage : pendant un direct la ligne est inactive et dit pourquoi, sans appel au backend', async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.locator('#direct').click();
  await expect(page.locator('#direct')).toHaveText('Arrêter le direct');
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#encodage-bouton');
  await expect(bouton).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#encodage-raison')).toHaveText("Impossible pendant un direct : arrêtez-le d'abord.");
  await bouton.click({ force: true });
  await expect(page.locator('#encodage-menu')).toBeHidden();
  expect(await calls(page)).toHaveLength(0);
});
