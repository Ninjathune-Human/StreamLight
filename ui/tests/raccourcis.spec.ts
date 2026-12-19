// Raccourci clavier global de chaque scène (spec 2026-12-19) : section « Raccourci » sous « Scène », champ de saisie,
// refus, effacement, suspension des raccourcis globaux pendant la saisie. L'API est simulée par `mockApi`.
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { TOUCHES_NOMMEES, lire, libelleCombinaison, normaliser } from '../src/main/raccourci';

const here = dirname(fileURLToPath(import.meta.url));

interface Box { x: number; y: number; width: number; height: number }
interface Call { cmd: string; args: any }

let consoleErrors: string[];
test.beforeEach(({ page }) => {
  consoleErrors = [];
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text());
  });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
});
test.afterEach(() => {
  expect(consoleErrors, 'erreurs de console').toEqual([]);
});

async function ouvrir(page: Page, query = ''): Promise<void> {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const scene = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const champ = (page: Page) => page.locator('#raccourci-bouton');
const etat = (page: Page) => page.locator('#raccourci-etat');
const effacer = (page: Page) => page.locator('#raccourci-effacer');
const calls = (page: Page, cmd: string): Promise<Call[]> =>
  page.evaluate((c) => (window as unknown as { __mock: { calls: Call[] } }).__mock.calls.filter((x) => x.cmd === c), cmd);
const scenesMock = (page: Page) =>
  page.evaluate(() => (window as unknown as { __mock: { scenes(): { name: string; shortcut?: string }[] } }).__mock.scenes());
const docBox = (l: Locator): Promise<Box> =>
  l.evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height };
  });

/** Ouvre la saisie (clic), tape la combinaison, attend la fin de la saisie. */
async function saisir(page: Page, combinaison: string): Promise<void> {
  await champ(page).click();
  await expect(champ(page)).toHaveAttribute('data-saisie', 'true');
  await page.keyboard.press(combinaison);
  await expect(champ(page)).not.toHaveAttribute('data-saisie', 'true');
}
const enregistre = async (page: Page) => (await calls(page, 'save_scene')).at(-1)?.args.scene;

// ---------------------------------------------------------------------------------------------------------------------
// Logique pure

test.describe('logique pure du raccourci', () => {
  test('une combinaison valide est enregistrée sous sa forme canonique', () => {
    expect(lire(true, true, false, false, 'Digit1')).toEqual({ valeur: 'Ctrl+Alt+Digit1' });
    expect(lire(true, true, true, false, 'KeyQ')).toEqual({ valeur: 'Ctrl+Alt+Shift+KeyQ' });
    expect(lire(false, false, true, false, 'F5')).toEqual({ valeur: 'Shift+F5' });
    expect(normaliser('shift+ctrl+digit1')).toBe('Ctrl+Shift+Digit1');
    expect(normaliser('Alt+Tab')).toBeNull();
    expect(normaliser('')).toBeNull();
  });

  test('une touche seule est acceptée, sans Ctrl, Alt ni Maj', () => {
    for (const code of ['KeyA', 'Digit1', 'F5', 'Space', 'Numpad1', 'F13', 'F24']) {
      expect(lire(false, false, false, false, code), code).toEqual({ valeur: code });
    }
    expect(normaliser('keya')).toBe('KeyA');
    expect(lire(false, false, false, false, 'IntlBackslash')).toEqual({ refus: 'Touche non prise en charge' });
  });

  test('la touche Windows et les combinaisons réservées sont refusées', () => {
    expect(lire(true, false, false, true, 'KeyA')).toEqual({ refus: 'Combinaison réservée par Windows' });
    for (const [c, a, s, code] of [[false, true, false, 'Tab'], [false, true, false, 'F4'], [false, true, false, 'Escape'], [true, false, false, 'Escape'], [false, true, false, 'Space'], [true, false, true, 'Escape']] as const) {
      expect(lire(c, a, s, false, code), `${c} ${a} ${s} ${code}`).toEqual({ refus: 'Combinaison réservée par Windows' });
    }
    expect(lire(true, true, false, false, 'Tab')).toEqual({ valeur: 'Ctrl+Alt+Tab' });
    expect(lire(true, false, false, false, 'IntlBackslash')).toEqual({ refus: 'Touche non prise en charge' });
  });

  test('les touches prises en charge sont exactement celles de crates/core/src/shortcut.rs', () => {
    const rust = readFileSync(resolve(here, '../../crates/core/src/shortcut.rs'), 'utf8');
    const bloc = /const NAMED: &\[&str\] = &\[([\s\S]*?)\];/.exec(rust)![1]!;
    const noms = [...bloc.matchAll(/"([A-Za-z]+)"/g)].map((m) => m[1]!).sort();
    expect([...TOUCHES_NOMMEES].sort()).toEqual(noms);
  });

  test('l\'affichage suit l\'ordre Ctrl, Alt, Maj puis la touche, avec les noms de la disposition', () => {
    const qwerty = (c: string) => (c.startsWith('Key') ? c.slice(3) : c.startsWith('Digit') ? c.slice(5) : c);
    expect(libelleCombinaison('Ctrl+Alt+Digit1', qwerty)).toBe('Ctrl + Alt + 1');
    expect(libelleCombinaison('Ctrl+Alt+Shift+KeyQ', (c) => (c === 'KeyQ' ? 'A' : c))).toBe('Ctrl + Alt + Maj + A');
    expect(libelleCombinaison('F13', qwerty)).toBe('F13');
  });
});

// ---------------------------------------------------------------------------------------------------------------------
// Section et champ

test('la section « Raccourci » vient après « Scène », même titre, 24 px avant', async ({ page }) => {
  await ouvrir(page);
  await expect(page.locator('#raccourci-titre')).toHaveText('Raccourci');
  const m = await page.evaluate(() => {
    const haut = (s: string) => document.querySelector(s)!.getBoundingClientRect().top;
    const bas = (s: string) => document.querySelector(s)!.getBoundingClientRect().bottom;
    const st = (s: string) => {
      const c = getComputedStyle(document.querySelector(s)!);
      return { balise: document.querySelector(s)!.tagName, taille: c.fontSize, graisse: c.fontWeight, couleur: c.color, espace: c.letterSpacing, etirement: c.fontStretch, x: document.querySelector(s)!.getBoundingClientRect().left };
    };
    const section = document.querySelector('#raccourci-section')!;
    return {
      apres: !!(document.querySelector('#scene-reglages')!.compareDocumentPosition(section) & Node.DOCUMENT_POSITION_FOLLOWING),
      freres: section.parentElement === document.querySelector('#scene-reglages')!.parentElement,
      ecart: haut('#raccourci-titre') - bas('#scene-reglages'),
      titre: st('#raccourci-titre'),
      titreScene: st('#scene-titre'),
      filet: getComputedStyle(section).borderBlockStartWidth,
      hr: section.querySelectorAll('hr, [role="separator"]').length,
    };
  });
  expect(m.apres).toBe(true);
  expect(m.freres, 'sous la section Scène, dans la même colonne').toBe(true);
  expect(m.ecart, '24 px avant le titre').toBeCloseTo(24, 0);
  expect(m.titre).toEqual(m.titreScene);
  expect(m.filet).toBe('0px');
  expect(m.hr).toBe(0);
});

test('une ligne « Touche » : icône, libellé, champ aligné sur la colonne des menus', async ({ page }) => {
  await ouvrir(page);
  await expect(page.locator('#raccourci-lib')).toHaveText('Touche');
  await expect(page.locator('#raccourci-section .scene-reglage > .calque-icone svg')).toHaveCount(1);
  const [c, fond, trans, lib, libFond, icone, iconeFond] = await Promise.all([
    docBox(champ(page)), docBox(page.locator('#theme-bouton')), docBox(page.locator('#transition-bouton')),
    docBox(page.locator('#raccourci-lib')), docBox(page.locator('#theme-lib')),
    docBox(page.locator('#raccourci-section .scene-reglage > .calque-icone')), docBox(page.locator('#scene-reglages .scene-reglage > .calque-icone').first()),
  ]);
  expect(c.x, 'bord gauche du champ = celui des menus').toBeCloseTo(fond.x, 0);
  expect(c.width, 'même largeur que les menus').toBeCloseTo(fond.width, 0);
  expect(c.x + c.width).toBeCloseTo(trans.x + trans.width, 0);
  expect(lib.x, 'libellé dans la colonne des libellés').toBeCloseTo(libFond.x, 0);
  expect(icone.x).toBeCloseTo(iconeFond.x, 0);
  expect(c.height).toBeCloseTo(fond.height, 0);
});

test('au départ le champ affiche « Aucun » en gris, sans bouton Effacer', async ({ page }) => {
  await ouvrir(page);
  await expect(champ(page)).toHaveValue('Aucun');
  await expect(effacer(page)).toBeHidden();
  await expect(etat(page)).toBeHidden();
  const [couleur, ref] = await page.evaluate(() => [getComputedStyle(document.querySelector('#raccourci-bouton')!).color, getComputedStyle(document.documentElement).getPropertyValue('--text-3')] as const);
  const probe = await page.evaluate((c) => { const d = document.createElement('i'); d.style.color = c; document.body.append(d); const v = getComputedStyle(d).color; d.remove(); return v; }, ref.trim());
  expect(couleur).toBe(probe);
});

test('Ctrl + Alt + 1 est affiché pendant la saisie puis enregistré avec la scène', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await champ(page).click();
  await expect(champ(page)).toHaveAttribute('data-saisie', 'true');
  await expect(champ(page)).toHaveValue(/Appuie sur une combinaison/);
  await page.keyboard.down('Control');
  await page.keyboard.down('Alt');
  await expect(champ(page), 'les touches s\'affichent en direct').toHaveValue(/Ctrl \+ Alt/);
  await page.keyboard.down('Digit1');
  await expect(champ(page)).toHaveValue(/Ctrl \+ Alt \+ 1/);
  await page.keyboard.up('Digit1');
  await expect(champ(page)).not.toHaveAttribute('data-saisie', 'true');
  await page.keyboard.up('Alt');
  await page.keyboard.up('Control');
  await expect(champ(page)).toHaveValue('Ctrl + Alt + 1');
  await expect.poll(async () => (await enregistre(page))?.shortcut).toBe('Ctrl+Alt+Digit1');
  expect((await enregistre(page)).name).toBe('Jeu');
  expect((await scenesMock(page)).find((s) => s.name === 'Jeu')?.shortcut).toBe('Ctrl+Alt+Digit1');
  await expect(effacer(page)).toBeVisible();
  await expect(etat(page)).toBeHidden();
  // Chaque scène a le sien : Démarrage n'en a pas.
  await scene(page, 'Démarrage').click();
  await expect(champ(page)).toHaveValue('Aucun');
  await scene(page, 'Jeu').click();
  await expect(champ(page)).toHaveValue('Ctrl + Alt + 1');
});

test('Échap annule la saisie et rend la valeur précédente', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit1');
  const n = (await calls(page, 'save_scene')).length;
  await champ(page).click();
  await expect(champ(page)).toHaveAttribute('data-saisie', 'true');
  await page.keyboard.press('Escape');
  await expect(champ(page)).not.toHaveAttribute('data-saisie', 'true');
  await expect(champ(page)).toHaveValue('Ctrl + Alt + 1');
  expect((await calls(page, 'save_scene')).length, 'rien n\'est enregistré').toBe(n);
  await expect(etat(page)).toBeHidden();
});

test('Retour arrière ou Suppr seuls effacent ; le bouton Effacer aussi', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit1');
  await champ(page).click();
  await page.keyboard.press('Backspace');
  await expect(champ(page)).toHaveValue('Aucun');
  expect((await enregistre(page)).shortcut).toBeUndefined();
  await saisir(page, 'Control+Alt+Digit1');
  await champ(page).click();
  await page.keyboard.press('Delete');
  await expect(champ(page)).toHaveValue('Aucun');
  await saisir(page, 'Alt+KeyW');
  await expect(effacer(page)).toBeVisible();
  await expect(effacer(page)).toHaveAccessibleName('Effacer le raccourci');
  await effacer(page).click();
  await expect(champ(page)).toHaveValue('Aucun');
  await expect(effacer(page)).toBeHidden();
  expect((await scenesMock(page)).find((s) => s.name === 'Jeu')?.shortcut).toBeUndefined();
});

test('une touche seule est enregistrée et affichée sans refus', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'KeyA');
  await expect(etat(page)).toBeHidden();
  await expect(champ(page)).toHaveValue('A');
  expect((await enregistre(page)).shortcut).toBe('KeyA');
  await saisir(page, 'F5');
  await expect(champ(page)).toHaveValue('F5');
  expect((await enregistre(page)).shortcut).toBe('F5');
});

test('une combinaison réservée par Windows est refusée', async ({ page }) => {
  await ouvrir(page);
  await saisir(page, 'Alt+Tab');
  await expect(etat(page)).toContainText('Combinaison réservée par Windows');
  expect(await calls(page, 'save_scene')).toHaveLength(0);
});

test('une combinaison prise par une autre scène est refusée avec le nom de cette scène', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit2');
  await scene(page, 'Pause').click();
  await saisir(page, 'Control+Alt+Digit2');
  await expect(etat(page)).toBeVisible();
  await expect(etat(page)).toContainText('Ctrl + Alt + 2 sert déjà à « Jeu »');
  await expect(champ(page)).toHaveValue('Aucun');
  expect((await scenesMock(page)).find((s) => s.name === 'Pause')?.shortcut).toBeUndefined();
  // Changer de scène ôte l'état.
  await scene(page, 'Jeu').click();
  await expect(etat(page)).toBeHidden();
  await expect(champ(page)).toHaveValue('Ctrl + Alt + 2');
});

test('F13 seule est acceptée', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Fin').click();
  await champ(page).click();
  // Playwright ne connaît pas F13 : la touche est envoyée telle quelle par le protocole du navigateur.
  const cdp = await page.context().newCDPSession(page);
  const touche = { code: 'F13', key: 'F13', windowsVirtualKeyCode: 124 };
  await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...touche });
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...touche });
  await expect(champ(page)).toHaveValue('F13');
  await expect.poll(async () => (await enregistre(page))?.shortcut).toBe('F13');
  await expect(etat(page)).toBeHidden();
});

test('pendant la saisie la touche 2 ne change pas de scène ; hors saisie elle la change toujours', async ({ page }) => {
  await ouvrir(page, '?scene=Démarrage');
  await expect(scene(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  await champ(page).click();
  await page.keyboard.press('Digit2');
  await expect(scene(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  await expect(scene(page, 'Jeu')).toHaveAttribute('aria-pressed', 'false');
  expect(await calls(page, 'apply_scene')).toHaveLength(0);
  await page.locator('#raccourci-titre').click();
  await page.keyboard.press('Digit2');
  await expect(scene(page, 'Jeu')).toHaveAttribute('aria-pressed', 'true');
});

test('les raccourcis globaux sont suspendus pendant la saisie et toujours rétablis', async ({ page }) => {
  await ouvrir(page);
  const suspensions = async () => (await calls(page, 'set_scene_shortcuts_suspended')).map((c) => c.args.suspended);
  await champ(page).click();
  await expect.poll(suspensions).toEqual([true]);
  await page.keyboard.press('Escape');
  await expect.poll(suspensions).toEqual([true, false]);
  // Quitter le champ annule aussi.
  await champ(page).click();
  await expect.poll(suspensions).toEqual([true, false, true]);
  await page.locator('#raccourci-titre').click();
  await expect(champ(page)).not.toHaveAttribute('data-saisie', 'true');
  await expect.poll(suspensions).toEqual([true, false, true, false]);
  // Une combinaison validée rétablit aussi.
  await saisir(page, 'Control+Alt+Digit3');
  await expect.poll(suspensions).toEqual([true, false, true, false, true, false]);
});

// Suspension des raccourcis globaux : une seule règle (fenêtre au premier plan ET focus dans un champ où l'on écrit).
async function simulerFocusFenetre(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const w = window as unknown as { __fenetreFocus: boolean };
    w.__fenetreFocus = true;
    document.hasFocus = () => w.__fenetreFocus;
  });
}
async function fenetre(page: Page, focus: boolean): Promise<void> {
  await page.evaluate((f) => {
    (window as unknown as { __fenetreFocus: boolean }).__fenetreFocus = f;
    window.dispatchEvent(new Event(f ? 'focus' : 'blur'));
  }, focus);
}
const suspensionsMock = async (page: Page) => (await calls(page, 'set_scene_shortcuts_suspended')).map((c) => c.args.suspended);

test('focus dans un champ texte : raccourcis suspendus, rétablis à la sortie du champ', async ({ page }) => {
  await simulerFocusFenetre(page);
  await ouvrir(page);
  expect(await suspensionsMock(page)).toEqual([]);
  await page.locator('#fiche-renommer').click();
  await expect(page.locator('#fiche-champ')).toBeFocused();
  await expect.poll(() => suspensionsMock(page)).toEqual([true]);
  // Taper dans le champ ne rappelle rien : l'état n'a pas changé.
  await page.keyboard.type('abc');
  await page.waitForTimeout(100);
  expect(await suspensionsMock(page)).toEqual([true]);
  await page.keyboard.press('Escape');
  await expect.poll(() => suspensionsMock(page)).toEqual([true, false]);
});

test('champ focalisé puis fenêtre qui perd le focus : rétablis ; au retour du focus : suspendus', async ({ page }) => {
  await simulerFocusFenetre(page);
  await ouvrir(page);
  await page.locator('#fiche-renommer').click();
  await expect.poll(() => suspensionsMock(page)).toEqual([true]);
  await fenetre(page, false);
  await expect.poll(() => suspensionsMock(page)).toEqual([true, false]);
  // Un second blur ne rappelle rien.
  await fenetre(page, false);
  await page.waitForTimeout(100);
  expect(await suspensionsMock(page)).toEqual([true, false]);
  await fenetre(page, true);
  await expect.poll(() => suspensionsMock(page)).toEqual([true, false, true]);
});

test('une case, un curseur ou un bouton focalisés ne suspendent rien', async ({ page }) => {
  await simulerFocusFenetre(page);
  await ouvrir(page);
  await page.locator('#vol-mic').focus();
  await scene(page, 'Jeu').focus();
  await page.locator('#vol-mic').press('ArrowRight');
  await page.waitForTimeout(150);
  expect(await suspensionsMock(page)).toEqual([]);
});

test('Entrée ouvre la saisie au clavier, le focus reste sur le champ', async ({ page }) => {
  await ouvrir(page);
  await champ(page).focus();
  await page.keyboard.press('Enter');
  await expect(champ(page)).toHaveAttribute('data-saisie', 'true');
  await expect(champ(page)).toBeFocused();
  await page.keyboard.press('Control+Shift+KeyK');
  await expect(champ(page)).toHaveValue('Ctrl + Maj + K');
  await expect(champ(page)).toBeFocused();
});

test('le raccourci s\'affiche avec la disposition du clavier (AZERTY) quand le navigateur la donne', async ({ page }) => {
  await page.addInitScript(() => {
    const carte = new Map<string, string>([['KeyQ', 'a'], ['KeyA', 'q'], ['KeyW', 'z'], ['KeyZ', 'w'], ['KeyM', ','], ['Semicolon', 'm']]);
    Object.defineProperty(navigator, 'keyboard', { configurable: true, value: { getLayoutMap: async () => carte, addEventListener: () => undefined } });
  });
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+KeyQ');
  await expect(champ(page)).toHaveValue('Ctrl + Alt + A');
  await saisir(page, 'Alt+Digit1');
  await expect(champ(page), 'les chiffres gardent leur chiffre').toHaveValue('Alt + 1');
  expect((await enregistre(page)).shortcut, 'enregistré par touche physique').toBe('Alt+Digit1');
});

test('sans carte de disposition, le repli affiche la touche telle que la frappe l\'a donnée', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'keyboard', { configurable: true, value: undefined });
  });
  await ouvrir(page);
  await champ(page).click();
  await page.keyboard.press('Control+KeyQ');
  await expect(champ(page)).toHaveValue('Ctrl + Q');
});

test('« Pris par une autre application » reste affiché, la combinaison reste enregistrée', async ({ page }) => {
  await ouvrir(page, '?refusSysteme=jeu');
  await scene(page, 'Jeu').click();
  await expect(etat(page)).toBeHidden();
  await saisir(page, 'Control+Alt+Digit1');
  await expect(etat(page)).toBeVisible();
  await expect(etat(page)).toContainText('Pris par une autre application');
  await expect(champ(page)).toHaveValue('Ctrl + Alt + 1');
  await page.waitForTimeout(1200);
  await expect(etat(page)).toBeVisible();
  await scene(page, 'Pause').click();
  await expect(etat(page)).toBeHidden();
  await scene(page, 'Jeu').click();
  await expect(etat(page)).toContainText('Pris par une autre application');
});

test('dupliquer une scène ne copie pas son raccourci', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit1');
  await page.locator('#fiche-menu-bouton').click();
  await page.locator('#fiche-dupliquer').click();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(7);
  await expect(champ(page)).toHaveValue('Aucun');
  expect((await scenesMock(page)).filter((s) => s.shortcut === 'Ctrl+Alt+Digit1')).toHaveLength(1);
});

test('un refus du backend à l\'enregistrement est annoncé et le champ revient à sa valeur', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit1');
  // Une autre fenêtre a pris la combinaison entre-temps : le backend refuse, l'interface le dit sous le champ.
  await page.evaluate(() => {
    const m = (window as unknown as { __mock: { saveScene: (s: unknown) => Promise<void> } }).__mock;
    m.saveScene = async () => { throw Object.assign(new Error('Cette combinaison sert déjà à « Pause ».'), { code: 'raccourci_pris' }); };
  });
  await champ(page).click();
  await page.keyboard.press('Control+Alt+Digit4');
  await expect(etat(page)).toContainText('sert déjà');
});

// ---------------------------------------------------------------------------------------------------------------------
// Charte des formes

test('le champ et l\'état respectent la charte : 28 px, rayon 8, filet 1,5 px, creux --surface-2, 44 px au toucher', async ({ page }) => {
  await ouvrir(page);
  await scene(page, 'Jeu').click();
  await saisir(page, 'Control+Alt+Digit1');
  await page.locator('#raccourci-titre').click();
  const m = await page.evaluate(() => {
    const c = document.querySelector('#raccourci-bouton')!;
    const cs = getComputedStyle(c);
    const ref = getComputedStyle(document.querySelector('#fiche-champ')!);
    const zone = document.querySelector('#raccourci-bouton')!.closest('label.zone-champ')!;
    const zb = getComputedStyle(zone, '::before');
    const e = document.querySelector('#raccourci-effacer') as HTMLElement;
    const eb = getComputedStyle(e, '::before');
    const rect = c.getBoundingClientRect();
    const er = e.getBoundingClientRect();
    const fond = (el: Element) => { const d = document.createElement('i'); d.style.background = getComputedStyle(document.documentElement).getPropertyValue('--surface-2'); document.body.append(d); const v = getComputedStyle(d).backgroundColor; d.remove(); return v; };
    return {
      hauteur: rect.height, rayon: cs.borderTopLeftRadius, fond: cs.backgroundColor, fondAttendu: fond(c), filet: cs.boxShadow, filetRef: ref.boxShadow,
      bordure: cs.borderTopWidth, zone: zb.position, zoneH: parseFloat(zb.height), effacerH: er.height, effacerDansChamp: er.left >= rect.left && er.right <= rect.right + 0.5 && er.top >= rect.top - 0.5 && er.bottom <= rect.bottom + 0.5,
      effacerZone: parseFloat(eb.height), effacerOpacite: getComputedStyle(e).opacity, effacerVisibilite: getComputedStyle(e).visibility,
    };
  });
  const tactile = await page.evaluate(() => matchMedia('(pointer: coarse)').matches);
  // 28 px et rayon 8 à la souris ; 36 px et rayon 10 au doigt (--h-compact et --r-cmd de la charte).
  expect(m.hauteur).toBeCloseTo(tactile ? 36 : 28, 0);
  expect(m.rayon).toBe(tactile ? '10px' : '8px');
  expect(m.fond).toBe(m.fondAttendu);
  expect(m.filet).toBe(m.filetRef);
  expect(m.filet).toContain('1.5px');
  expect(m.bordure).toBe('0px');
  expect(m.zone).toBe('absolute');
  expect(m.zoneH, 'zone de toucher du champ').toBeGreaterThanOrEqual(43.9);
  expect(m.effacerZone, 'zone de toucher du bouton Effacer').toBeGreaterThanOrEqual(43.9);
  expect(m.effacerDansChamp).toBe(true);
  expect(m.effacerOpacite, 'jamais révélé au survol').toBe('1');
  expect(m.effacerVisibilite).toBe('visible');
});

test('l\'état de refus : point et texte en --warn, rayons et alignement sur la colonne des menus', async ({ page }) => {
  await ouvrir(page);
  await saisir(page, 'Alt+Tab');
  const m = await page.evaluate(() => {
    const e = document.querySelector('#raccourci-etat')!;
    const warn = getComputedStyle(document.documentElement).getPropertyValue('--warn').trim();
    const sonde = (c: string) => { const d = document.createElement('i'); d.style.color = c; document.body.append(d); const v = getComputedStyle(d).color; d.remove(); return v; };
    const point = e.querySelector('.calque-point')!;
    const champ = document.querySelector('#raccourci-bouton')!.getBoundingClientRect();
    const r = e.querySelector('span')!.getBoundingClientRect();
    return {
      couleur: getComputedStyle(e).color, attendue: sonde(warn), point: getComputedStyle(point).backgroundColor, rayonPoint: getComputedStyle(point).borderTopLeftRadius,
      x: r.left, xChamp: champ.left, sous: r.top >= champ.bottom - 0.5, role: e.getAttribute('role'), hidden: (e as HTMLElement).hidden,
    };
  });
  expect(m.couleur).toBe(m.attendue);
  expect(m.point).toBe(m.attendue);
  expect(m.rayonPoint).toBe('50%');
  expect(m.x).toBeCloseTo(m.xChamp, 0);
  expect(m.sous).toBe(true);
  expect(m.role).toBe('status');
  expect(m.hidden).toBe(false);
});

test('la saisie ouverte prend le filet d\'accent', async ({ page }) => {
  await ouvrir(page);
  await champ(page).click();
  const m = await page.evaluate(() => {
    const sonde = document.createElement('i');
    sonde.style.boxShadow = 'var(--filet-ouvert)';
    document.body.append(sonde);
    const attendu = getComputedStyle(sonde).boxShadow;
    sonde.remove();
    return { champ: getComputedStyle(document.querySelector('#raccourci-bouton')!).boxShadow, attendu };
  });
  expect(m.champ).toBe(m.attendu);
  expect(m.champ).toContain('1.5px');
  await page.keyboard.press('Escape');
});

test('le toucher ouvre la saisie : zone de 44 px et champ de 36 px au doigt', async ({ browser }) => {
  const ctx = await browser.newContext({ hasTouch: true, viewport: { width: 1180, height: 820 } });
  const page = await ctx.newPage();
  await page.goto('/');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  const m = await page.evaluate(() => ({
    zone: parseFloat(getComputedStyle(document.querySelector('#raccourci-bouton')!.closest('label.zone-champ')!, '::before').height),
    hauteur: document.querySelector('#raccourci-bouton')!.getBoundingClientRect().height,
    menu: document.querySelector('#theme-bouton')!.getBoundingClientRect().height,
    tactile: matchMedia('(pointer: coarse)').matches,
  }));
  expect(m.zone).toBeGreaterThanOrEqual(43.9);
  expect(m.hauteur).toBeCloseTo(m.menu, 0);
  await champ(page).tap();
  await expect(champ(page)).toHaveAttribute('data-saisie', 'true');
  await page.keyboard.press('Escape');
  await expect(champ(page)).not.toHaveAttribute('data-saisie', 'true');
  await ctx.close();
});
