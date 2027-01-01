// Section Vidéo du volet de droite : sortie vidéo (définition, images par seconde, débit, encodage, luminosité HDR), API simulée par `mockApi`.
import { expect, test, type Page } from '@playwright/test';

const derniers = (page: Page, cmd: string) =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: { cmd: string; args: unknown }[] } }).__mock.calls.filter((x) => x.cmd === c).map((x) => x.args), cmd);

async function ouvrir(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
}

const segment = (page: Page, groupe: string, nom: string) => page.getByRole('radiogroup', { name: groupe }).getByRole('radio', { name: nom, exact: true });

test('encodage : Qualité au départ, trois choix avec leur infobulle, et chaque choix part au backend', async ({ page }) => {
  await ouvrir(page);
  await expect(segment(page, 'Encodage', 'Qualité')).toHaveAttribute('aria-checked', 'true');
  for (const [id, nom, aide] of [['p4', 'Performance P4', 'Encodeur moins chargé'], ['p3', 'Performance P3', 'Encodeur le moins chargé'], ['qualite', 'Qualité', 'Image la plus fine']] as const) {
    const s = segment(page, 'Encodage', nom);
    await expect(s).toHaveAttribute('title', new RegExp(aide));
    await s.click();
    await expect(s).toHaveAttribute('aria-checked', 'true');
    expect((await derniers(page, 'set_encoding')).at(-1)).toEqual({ encoding: id });
  }
});

test('sortie vidéo : 1080p, 60 images et 6 000 kb/s au départ ; chaque réglage part au backend avec les autres', async ({ page }) => {
  await ouvrir(page);
  await expect(segment(page, 'Définition', '1080p')).toHaveAttribute('aria-checked', 'true');
  await expect(segment(page, 'Images par seconde', '60')).toHaveAttribute('aria-checked', 'true');
  const debit = page.getByRole('slider', { name: 'Débit, kb/s' });
  await expect(debit).toHaveValue('6000');
  await segment(page, 'Définition', '720p').click();
  await segment(page, 'Images par seconde', '60').focus();
  await page.keyboard.press('ArrowLeft');
  await debit.focus();
  await page.keyboard.press('ArrowLeft');
  const hdr = page.getByRole('slider', { name: 'Luminosité HDR' });
  await hdr.focus();
  await page.keyboard.press('ArrowRight');
  const dernier = async () => (await derniers(page, 'set_video_output')).at(-1);
  await expect.poll(dernier).toEqual({ video: { height: 720, fps: 30, bitrateKbps: 5500, hdrBrightness: 1 } });
  await debit.dblclick();
  await expect.poll(dernier).toEqual({ video: { height: 720, fps: 30, bitrateKbps: 6000, hdrBrightness: 1 } });
  await expect(segment(page, 'Définition', '720p')).toHaveAttribute('aria-checked', 'true');
});

test('sortie vidéo : pendant un direct, tout est verrouillé sauf la luminosité HDR, sans rien déplacer', async ({ page }) => {
  await ouvrir(page);
  const avant = await page.locator('#video-panneau').boundingBox();
  await page.locator('#direct').click();
  await expect(page.locator('#direct')).toHaveText('Arrêter le direct');
  await expect(page.locator('#video-verrou')).toBeVisible();
  expect(await page.locator('#video-panneau').boundingBox()).toEqual(avant);
  for (const [groupe, nom] of [['Format', '21:9'], ['Définition', '720p'], ['Images par seconde', '30'], ['Encodage', 'Performance P4']] as const) {
    await expect(segment(page, groupe, nom)).toHaveAttribute('aria-disabled', 'true');
    await segment(page, groupe, nom).click({ force: true });
  }
  await expect(page.getByRole('slider', { name: 'Débit, kb/s' })).toBeDisabled();
  for (const cmd of ['set_output_format', 'set_encoding', 'set_video_output']) expect(await derniers(page, cmd)).toHaveLength(0);
  await page.getByRole('slider', { name: 'Luminosité HDR' }).focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await derniers(page, 'set_video_output')).at(-1)).toEqual({ video: { height: 1080, fps: 60, bitrateKbps: 6000, hdrBrightness: 1 } });
});
