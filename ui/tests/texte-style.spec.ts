// Menu « Texte » : réglages de taille, police, gras, italique, souligné, couleur et alignement, communs aux textes et aux
// comptes à rebours ; le Plan montre l'image que le moteur dessine (commande `render_text`), la largeur du cadre fixe les
// retours à la ligne sans changer la taille, et la hauteur suit le texte.
import { expect, test, type Locator, type Page } from '@playwright/test';

interface Call { cmd: string; args: any }
interface Box { x: number; y: number; width: number; height: number }
type Style = { size?: number; font?: string; bold?: boolean; italic?: boolean; underline?: boolean; color?: string; align?: string };

let consoleErrors: string[];
test.beforeEach(async ({ page }) => {
  consoleErrors = [];
  page.on('console', (m) => { if (m.type() === 'error') consoleErrors.push(m.text()); });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
});
test.afterEach(() => { expect(consoleErrors, 'erreurs de console').toEqual([]); });

async function open(page: Page): Promise<void> {
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.locator('#scenes .scene-btn[data-scene="Démarrage"]').click();
}

const calls = (page: Page, cmd: string): Promise<Call[]> =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: Call[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);
const lastSaved = async (page: Page) => (await calls(page, 'save_scene')).at(-1)!.args.scene as {
  items: { kind: { type: string; text?: string; style?: Style }; transform: { x: number; y: number; w: number; h: number } }[];
};
const styleOf = async (page: Page, type: string, nth = 0): Promise<Style | undefined> =>
  (await lastSaved(page)).items.filter((i) => i.kind.type === type)[nth]!.kind.style;
const lastRender = async (page: Page) => (await calls(page, 'render_text')).at(-1)!.args.request as { text: string; style: Style; w: number; h: number };

const item = (page: Page, kind: string, nth = 0) => page.locator(`#cadre .item[data-kind="${kind}"]`).nth(nth);
async function box(l: Locator): Promise<Box> {
  await l.scrollIntoViewIfNeeded();
  const b = await l.boundingBox();
  if (!b) throw new Error('élément invisible');
  return b;
}
async function select(page: Page, kind: string, nth = 0): Promise<Locator> {
  const l = item(page, kind, nth);
  const b = await box(l);
  await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  await expect(l).toHaveAttribute('data-selected', 'true');
  await expect(page.locator('#reglages-texte')).toBeVisible();
  return l;
}
const fond = (l: Locator) => l.locator('.texte-image').evaluate((e) => (e as HTMLElement).style.backgroundImage);

test('le menu Texte propose taille, police, gras, italique, souligné, couleur et alignement, pour un texte comme pour un compte à rebours', async ({ page }) => {
  await open(page);
  for (const kind of ['text', 'countdown']) {
    await select(page, kind);
    const taille = page.locator('#texte-taille');
    await expect(taille).toBeVisible();
    await expect(taille).toHaveAttribute('min', '8');
    await expect(taille).toHaveAttribute('max', '400');
    await expect(page.locator('#texte-police-bouton')).toBeVisible();
    // Un menu qui se déplie porte un chevron.
    await expect(page.locator('#texte-police-bouton .encoche')).toHaveCount(1);
    await expect(page.locator('#texte-police-bouton')).toHaveAttribute('aria-expanded', 'false');
    for (const id of ['texte-gras', 'texte-italique', 'texte-souligne']) await expect(page.locator(`#${id}`)).toHaveAttribute('aria-pressed', /true|false/);
    await expect(page.locator('#texte-gras')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#texte-couleur')).toBeVisible();
    await expect(page.locator('#texte-couleur-hex')).toBeVisible();
    await expect(page.locator('#texte-alignement [data-align]')).toHaveCount(3);
    await expect(page.locator('#texte-alignement [data-align="center"]')).toHaveAttribute('aria-checked', 'true');
  }
  // Pas de réglage de texte pour un fond.
  await page.locator('#scenes .scene-btn[data-scene="Jeu"]').click();
  await select(page, 'screen').catch(() => undefined);
  await expect(page.locator('#reglages-texte')).toBeHidden();
});

test('chaque réglage est enregistré avec la scène et relu au retour', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  const taille = page.locator('#texte-taille');
  await taille.fill('120');
  await taille.press('Enter');
  await expect.poll(async () => (await styleOf(page, 'Text'))?.size).toBe(120);

  await page.locator('#texte-gras').click();
  await page.locator('#texte-italique').click();
  await page.locator('#texte-souligne').click();
  await page.locator('#texte-alignement [data-align="left"]').click();
  await page.locator('#texte-couleur-hex').fill('#ff8800');
  await page.locator('#texte-couleur-hex').press('Enter');
  await page.locator('#texte-police-bouton').click();
  await page.locator('#texte-police-menu [data-font="Georgia"]').click();

  await expect.poll(async () => styleOf(page, 'Text')).toEqual({ size: 120, font: 'Georgia', bold: false, italic: true, underline: true, color: '#ff8800', align: 'left' });
  // Le moteur reçoit le même style que celui qui est enregistré.
  await expect.poll(async () => (await lastRender(page)).style).toEqual({ size: 120, font: 'Georgia', bold: false, italic: true, underline: true, color: '#ff8800', align: 'left' });

  // Changer de scène puis revenir : les champs montrent ce qui est enregistré.
  await page.locator('#scenes .scene-btn[data-scene="Jeu"]').click();
  await page.locator('#scenes .scene-btn[data-scene="Démarrage"]').click();
  await select(page, 'text');
  await expect(page.locator('#texte-taille')).toHaveValue('120');
  await expect(page.locator('#texte-police-bouton')).toContainText('Georgia');
  await expect(page.locator('#texte-gras')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('#texte-italique')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#texte-souligne')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#texte-couleur-hex')).toHaveValue('#ff8800');
  await expect(page.locator('#texte-alignement [data-align="left"]')).toHaveAttribute('aria-checked', 'true');
});

test('le compte à rebours reçoit les mêmes réglages', async ({ page }) => {
  await open(page);
  await select(page, 'countdown');
  await page.locator('#texte-taille').fill('200');
  await page.locator('#texte-taille').press('Enter');
  await page.locator('#texte-italique').click();
  await expect.poll(async () => styleOf(page, 'Countdown')).toMatchObject({ size: 200, italic: true });
  const r = await lastRender(page);
  expect(r.text).toMatch(/^\d\d:\d\d$/);
  expect(r.style.size).toBe(200);
});

test('la liste des polices se filtre, chaque nom est écrit dans sa police et le choix se fait au clavier', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  await page.locator('#texte-police-bouton').click();
  await expect(page.locator('#texte-police-bouton')).toHaveAttribute('aria-expanded', 'true');
  const options = page.locator('#texte-police-menu [role="option"]');
  await expect(options.first()).toBeVisible();
  expect(await options.count()).toBeGreaterThan(3);
  const georgia = page.locator('#texte-police-menu [data-font="Georgia"]');
  expect(await georgia.evaluate((e) => getComputedStyle(e.querySelector('span')!).fontFamily)).toContain('Georgia');
  await page.locator('#texte-police-filtre').fill('cour');
  await expect(options).toHaveCount(1);
  await expect(options.first()).toHaveAttribute('data-font', 'Courier New');
  await page.keyboard.press('Escape');
  await expect(page.locator('#texte-police-menu')).toBeHidden();
  await expect(page.locator('#texte-police-bouton')).toBeFocused();
});

test('élargir ou rétrécir le cadre ne change pas la taille du texte : seul le nombre de lignes change', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  await page.locator('#texte-taille').fill('90');
  await page.locator('#texte-taille').press('Enter');
  await expect.poll(async () => (await styleOf(page, 'Text'))?.size).toBe(90);
  const l = item(page, 'text');
  await expect.poll(async () => (await lastRender(page)).style.size).toBe(90);
  const avant = (await lastSaved(page)).items.find((i) => i.kind.type === 'Text')!.transform;
  const hAvant = (await box(l)).height;

  // Poignée est : on réduit la largeur de moitié.
  const f = await box(page.locator('#cadre'));
  const e = await box(l.locator('.poignee[data-handle="e"]'));
  await page.mouse.move(e.x + e.width / 2, e.y + e.height / 2);
  await page.mouse.down();
  await page.mouse.move(e.x + e.width / 2 - 0.25 * f.width, e.y + e.height / 2, { steps: 8 });
  await page.mouse.up();
  const apres = (await lastSaved(page)).items.find((i) => i.kind.type === 'Text')!.transform;
  expect(apres.w).toBeLessThan(avant.w - 0.2);
  const r = await lastRender(page);
  expect(r.style.size).toBe(90);
  expect(r.w).toBeCloseTo(apres.w, 2);
  expect((await styleOf(page, 'Text'))?.size).toBe(90);
  // Plus étroit : plus de lignes, donc un cadre plus haut.
  await expect.poll(async () => (await box(l)).height).toBeGreaterThan(hAvant * 1.5);
  await expect(l).toHaveAttribute('data-lignes', /^[2-9]/);
});

test('un ancien texte sans taille reçoit sa taille avant tout redimensionnement : elle ne bouge plus ensuite', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  const l = item(page, 'text');
  const tailleAffichee = Number(await page.locator('#texte-taille').inputValue());
  expect(tailleAffichee).toBeGreaterThanOrEqual(8);
  const f = await box(page.locator('#cadre'));
  const e = await box(l.locator('.poignee[data-handle="w"]'));
  await page.mouse.move(e.x + e.width / 2, e.y + e.height / 2);
  await page.mouse.down();
  await page.mouse.move(e.x + e.width / 2 + 0.2 * f.width, e.y + e.height / 2, { steps: 8 });
  await page.mouse.up();
  expect((await styleOf(page, 'Text'))?.size).toBe(tailleAffichee);
  for (const c of (await calls(page, 'render_text')).slice(-3)) expect(c.args.request.style.size).toBe(tailleAffichee);
});

test('le Plan montre exactement l\'image rendue par le moteur, et la hauteur du cadre suit le texte', async ({ page }) => {
  await open(page);
  const l = await select(page, 'text');
  await page.locator('#texte-taille').fill('64');
  await page.locator('#texte-taille').press('Enter');
  await expect.poll(async () => (await lastRender(page)).style.size).toBe(64);
  const req = await lastRender(page);
  const attendu = await page.evaluate((r) => (window as unknown as { __mock: { renderText(q: unknown): Promise<{ png: string; height: number }> } }).__mock.renderText(r), req);
  await expect.poll(() => fond(l)).toContain(attendu.png);
  const cadre = await box(page.locator('#cadre'));
  const b = await box(l);
  // 1080 px de canevas = hauteur du cadre : la hauteur de l'élément est celle de l'image.
  expect(b.height / cadre.height).toBeCloseTo(attendu.height / 1080, 2);
  // Le texte accessible reste du texte.
  await expect(l).toHaveText('Le direct commence bientôt');
  // Le nom accessible est un texte, jamais du HTML.
  await expect(l.locator('.texte-image')).toHaveAttribute('aria-hidden', 'true');
});

test('la taille se borne de 8 à 400 et une saisie invalide rend la dernière valeur', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  const taille = page.locator('#texte-taille');
  await taille.fill('9999');
  await taille.press('Enter');
  await expect(taille).toHaveValue('400');
  await expect.poll(async () => (await styleOf(page, 'Text'))?.size).toBe(400);
  await taille.fill('2');
  await taille.press('Enter');
  await expect(taille).toHaveValue('8');
  await taille.fill('');
  await taille.press('Enter');
  await expect(taille).toHaveValue('8');
});

test('une couleur invalide est refusée, une zone vide rend la couleur du thème', async ({ page }) => {
  await open(page);
  await select(page, 'text');
  const hex = page.locator('#texte-couleur-hex');
  await hex.fill('#00aaff');
  await hex.press('Enter');
  await expect.poll(async () => (await styleOf(page, 'Text'))?.color).toBe('#00aaff');
  await hex.fill('rouge');
  await hex.press('Enter');
  await expect(hex).toHaveValue('#00aaff');
  await hex.fill('');
  await hex.press('Enter');
  await expect.poll(async () => (await styleOf(page, 'Text'))?.color).toBeUndefined();
  await expect(hex).toHaveValue('#f2efe9');
});
