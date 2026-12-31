// Paramètres > Sources : choix de l'écran diffusé, API simulée par `mockApi`.
import { expect, test } from '@playwright/test';

test("écran : automatique au départ, chaque choix part au backend, même pendant un direct", async ({ page }) => {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.locator('#direct').click();
  await expect(page.locator('#direct')).toHaveText('Arrêter le direct');
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#reglages-panneau #ecran-bouton');
  const options = page.locator('#ecran-menu [role="option"]');
  await expect(bouton).toHaveText('automatique');
  for (const [rang, id, nom] of [[1, 'ecran-pc', 'AW3423DW'], [2, 'ecran-tv', 'LG TV'], [0, null, 'automatique']] as const) {
    await bouton.click();
    await expect(options).toHaveText(['Automatique (écran principal)', 'AW3423DW', 'LG TV']);
    await options.nth(rang).click();
    await expect(bouton).toHaveText(nom);
    const envoi = await page.evaluate(() => (window as unknown as { __mock: { calls: { cmd: string; args: unknown }[] } }).__mock.calls.filter((c) => c.cmd === 'set_screen').at(-1));
    expect(envoi!.args).toEqual({ id });
    await bouton.click();
    await expect(options.nth(rang)).toHaveAttribute('aria-selected', 'true');
    await bouton.click();
    await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  }
});
