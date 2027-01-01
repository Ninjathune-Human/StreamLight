// Fenêtre principale (tâche 11b) : l'API est simulée par `mockApi` (window.__mock), page servie en statique.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test, type Locator, type Page } from '@playwright/test';

const here = dirname(fileURLToPath(import.meta.url));
const shots = resolve(here, '../screenshots/main');

type Pointer = 'touch' | 'pen' | 'mouse';
interface Call { cmd: string; args: any }
interface Box { x: number; y: number; width: number; height: number }

const SCENES = ['Démarrage', 'Jeu', 'Jeu + Webcam', 'Webcam', 'Pause', 'Fin'];

let violations: string[];
let consoleErrors: string[];

test.beforeEach(async ({ page }) => {
  violations = [];
  consoleErrors = [];
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text());
  });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
  // Une requête interrompue par un rechargement de la page (ERR_ABORTED) n'est pas une erreur de l'application.
  page.on('requestfailed', (r) => {
    if (r.failure()?.errorText !== 'net::ERR_ABORTED') consoleErrors.push(`requête échouée ${r.url()}`);
  });
  await page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => {
      ((window as unknown as { __csp: string[] }).__csp ??= []).push(`${e.violatedDirective} ${e.blockedURI}`);
    });
  });
});

test.afterEach(async ({ page }) => {
  const v = await page.evaluate(() => (window as unknown as { __csp?: string[] }).__csp ?? []).catch(() => []);
  violations.push(...v);
  expect(violations, 'violations de la politique CSP').toEqual([]);
  expect(consoleErrors, 'erreurs de console').toEqual([]);
});

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Ajoute un calque par le menu du bouton « Ajouter un calque ». */
async function ajouterCalque(page: Page, quoi: 'ecran' | 'webcam' | 'texte' | 'chrono' | 'fond'): Promise<void> {
  await page.locator('#ajouter-bouton').click();
  await page.locator(`#ajouter-${quoi}`).click();
}

/** Lot A : les teintes composees par color-mix() se serialisent en color(srgb ...) : on les relit en rgba() arrondi (memes valeurs). */
const sRGB = (s: string): string => s.replace(/color\(srgb ([\d.]+) ([\d.]+) ([\d.]+)(?: \/ ([\d.]+))?\)/g, (_m, r: string, g: string, b: string, a?: string) => {
  const n = (v: string) => Math.round(parseFloat(v) * 255);
  return a === undefined ? `rgb(${n(r)}, ${n(g)}, ${n(b)})` : `rgba(${n(r)}, ${n(g)}, ${n(b)}, ${parseFloat(a)})`;
});

const calls = (page: Page, cmd?: string): Promise<Call[]> =>
  page.evaluate((c) => {
    const all = (window as unknown as { __mock: { calls: Call[] } }).__mock.calls;
    return c ? all.filter((x) => x.cmd === c) : all.slice();
  }, cmd);

const lastSaved = async (page: Page) => (await calls(page, 'save_scene')).at(-1)!.args.scene as {
  name: string;
  transition?: string;
  items: { kind: { type: string; text?: string; durationSecs?: number }; transform: { x: number; y: number; w: number; h: number } }[];
};

const sceneBtn = (page: Page, name: string) => page.locator(`#scenes .scene-btn[data-scene="${name}"]`);
const sceneNames = (page: Page) => page.locator('#scenes .scene-btn').evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.scene ?? ''));
const frame = (page: Page) => page.locator('#cadre');
// Démarrage, Pause et Fin ont plusieurs textes : on prend le premier (le titre).
const item = (page: Page, kind: string) => page.locator(`#cadre .item[data-kind="${kind}"]`).first();
const direct = (page: Page) => page.locator('#direct');

const T0 = new Date('2026-12-04T10:00:00Z');
/** Horloge simulée puis figée : les minuteries n'avancent que par `page.clock.runFor`. */
async function openFrozen(page: Page, query = ''): Promise<void> {
  await page.clock.install({ time: T0 });
  await open(page, query);
  await page.clock.pauseAt(new Date(T0.getTime() + 60_000));
}

/** Zone de clic d'un bouton : le dessin (36 px à la souris) ou son ::before de 44 px, le plus grand. */
async function hit(l: Locator): Promise<{ width: number; height: number }> {
  const b = await box(l);
  const z = await l.evaluate((e) => {
    const c = getComputedStyle(e, '::before');
    return c.position === 'absolute' ? { width: parseFloat(c.width) || 0, height: parseFloat(c.height) || 0 } : { width: 0, height: 0 };
  });
  return { width: Math.max(b.width, z.width), height: Math.max(b.height, z.height) };
}

async function box(l: Locator): Promise<Box> {
  // La page peut dépasser la fenêtre (plan et résultat empilés en étroit) : on mesure l'élément à l'écran.
  await l.scrollIntoViewIfNeeded();
  const b = await l.boundingBox();
  if (!b) throw new Error('élément invisible');
  return b;
}

/** Position dans la page (indépendante du défilement), pour comparer des états successifs. */
const docBox = (l: Locator): Promise<Box> =>
  l.evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height };
  });

async function sceneBoxes(page: Page): Promise<Box[]> {
  // Le survol soulève une vignette de 3 px : le pointeur est écarté et la transition terminée avant de mesurer.
  await page.mouse.move(1, 1);
  await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
  // Positions dans le contenu de la bande : indépendantes de son défilement horizontal.
  return page.locator('#scenes .scene-btn').evaluateAll((els) => {
    const nav = document.getElementById('scenes')!.getBoundingClientRect();
    const sx = document.getElementById('scenes')!.scrollLeft;
    return els.map((e) => {
      const r = e.getBoundingClientRect();
      return { x: r.x - nav.x + sx, y: r.y + window.scrollY, width: r.width, height: r.height };
    });
  });
}

/** Attend la fin des animations (état observable, sans délai fixe). */
async function settled(l: Locator): Promise<void> {
  await l.evaluate((e) => Promise.all(e.getAnimations({ subtree: true }).map((a) => a.finished)).then(() => undefined));
}

/** Session de pointeur : événements réels (souris, tactile et stylet via CDP). */
async function pointer(page: Page, type: Pointer) {
  const cdp = type === 'mouse' ? null : await page.context().newCDPSession(page);
  let last = { x: 0, y: 0 };
  return {
    async down(x: number, y: number) {
      last = { x, y };
      if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
      else if (type === 'pen') {
        await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, pointerType: 'pen' });
        await cdp!.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'pen' });
      } else {
        await page.mouse.move(x, y);
        await page.mouse.down();
      }
    },
    async move(x: number, y: number, steps = 6) {
      const from = last;
      for (let i = 1; i <= steps; i++) {
        const px = from.x + ((x - from.x) * i) / steps;
        const py = from.y + ((y - from.y) * i) / steps;
        if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: px, y: py }] });
        else if (type === 'pen') await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: px, y: py, button: 'left', buttons: 1, pointerType: 'pen' });
        else await page.mouse.move(px, py);
      }
      last = { x, y };
    },
    async up() {
      if (type === 'touch') await cdp!.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      else if (type === 'pen') await cdp!.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x: last.x, y: last.y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'pen' });
      else await page.mouse.up();
    },
    async detach() {
      await cdp?.detach();
    },
  };
}

async function watchPointerType(page: Page): Promise<void> {
  await page.evaluate(() => {
    const w = window as unknown as { __pt: string[] };
    w.__pt = [];
    document.addEventListener('pointerdown', (e) => w.__pt.push(e.pointerType), true);
  });
}
const pointerTypes = (page: Page) => page.evaluate(() => (window as unknown as { __pt: string[] }).__pt);

/** Sélectionne un élément en touchant un point de lui qui n'est pas recouvert par un autre. */
async function selectItem(page: Page, kind: string): Promise<void> {
  const l = item(page, kind);
  const b = await box(l);
  await page.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  await expect(l).toHaveAttribute('data-selected', 'true');
}

async function audit44(page: Page, label: string): Promise<void> {
  // Un menu qui s'ouvre grandit de .97 a 1 (C2) : on mesure une fois les transitions terminees (sans attente d'image : certains tests figent l'horloge, ou requestAnimationFrame ne repart pas).
  await page.evaluate(async () => { await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
  const small = await page.evaluate(() => {
    const sel = 'button, input, textarea, select, a[href], [role="switch"], [role="button"], [tabindex]:not([tabindex="-1"])';
    const out: string[] = [];
    for (const el of document.querySelectorAll<HTMLElement>(sel)) {
      const r = el.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) continue;
      if (el.id === 'separateur') {
        // Séparateur de 12 px : la zone de toucher (::before) s'étend à 44 px.
        const b = getComputedStyle(el, '::before');
        if (parseFloat(b.width) < 43.9 || parseFloat(b.height) < 43.9) out.push(`SEPARATEUR zone ${b.width}x${b.height}`);
        continue;
      }
      if (el.classList.contains('calque-bouton')) {
        // Rang de 42 px à la souris : la zone de clic (::before) s'étend à 44 px.
        const b = getComputedStyle(el, '::before');
        if (r.height < 43.99 && parseFloat(b.height) < 43.9) out.push(`CALQUE zone ${b.height}`);
        continue;
      }
      if (el.matches('input, textarea') && el.closest('label.zone-champ')) {
        // Champ de saisie : sa zone de toucher de 44 px est le ::before du label qui l'enveloppe (charte des formes, section 3).
        const b = getComputedStyle(el.closest('label.zone-champ')!, '::before');
        if (parseFloat(b.height) < 43.9) out.push(`CHAMP zone ${b.height} ${el.id}`);
        continue;
      }
      if (el.classList.contains('segment')) {
        // Segment d'un groupe (24 x 32 px) : zone de 44 px de haut (::before) ; sa largeur reste celle du segment, pour ne jamais recouvrir son voisin.
        const b = getComputedStyle(el, '::before');
        if (parseFloat(b.height) < 43.9 || parseFloat(b.width) < r.width - 0.5) out.push(`SEGMENT zone ${b.width}x${b.height} ${el.id}`);
        continue;
      }
      if (el.classList.contains('item')) {
        // Contenu de l'aperçu : le dessin garde la géométrie du flux, la zone d'appui (::before) s'étend à 44 px.
        const b = getComputedStyle(el, '::before');
        if (parseFloat(b.width) < 43.9 || parseFloat(b.height) < 43.9) out.push(`ITEM zone d'appui ${b.width}x${b.height}`);
        continue;
      }
      if (el.classList.contains('btn') && r.width >= 35.99 && r.height >= 35.99) {
        // Pilule de 36 px à la souris : la zone de clic (::before) s'étend à 44 px.
        const b = getComputedStyle(el, '::before');
        if (r.height >= 43.99 && r.width >= 43.99) continue;
        if (parseFloat(b.width) < 43.9 || parseFloat(b.height) < 43.9) out.push(`BTN zone de clic ${b.width}x${b.height} ${el.id}`);
        continue;
      }
      if (r.width < 43.99 || r.height < 43.99) {
        // Interrupteur de 36 px, pastille de 28 px, pastille d'ajout de 32 px : la zone de clic (::before) s'étend à 44 px.
        const b = getComputedStyle(el, '::before');
        const z = b.position === 'absolute' ? { w: parseFloat(b.width) || 0, h: parseFloat(b.height) || 0 } : { w: 0, h: 0 };
        if (Math.max(r.width, z.w) >= 43.9 && Math.max(r.height, z.h) >= 43.9) continue;
        out.push(`${el.tagName}#${el.id}.${el.className} ${r.width}x${r.height}`);
      }
    }
    return out;
  });
  expect(small, label).toEqual([]);
}

// ---------------------------------------------------------------------------
// Chargement et scènes

test('affiche les six scènes par défaut ; le démarrage ne met aucune scène à l\'antenne', async ({ page }) => {
  await open(page);
  expect(await sceneNames(page)).toEqual(SCENES);
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  const cmds = (await calls(page)).map((c) => c.cmd);
  expect(cmds.indexOf('list_scenes')).toBeGreaterThanOrEqual(0);
  // La scène à l'antenne vient de get_status : apply_scene n'est appelé que sur action de l'utilisateur.
  expect(await calls(page, 'apply_scene')).toEqual([]);
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
});

test('la scène à l\'antenne indiquée par le backend est sélectionnée sans appeler apply_scene', async ({ page }) => {
  await open(page, '?scene=Fin');
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#cadre .item')).toHaveCount(3);
  expect(await calls(page, 'apply_scene')).toEqual([]);
  await open(page, '?scene=aucune');
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  expect(await calls(page, 'apply_scene')).toEqual([]);
});

test('la version de production hors fenêtre native affiche une erreur bloquante, sans mock', async ({ page }) => {
  await page.goto('/release/');
  await expect(page.getByRole('alert')).toContainText('Application non démarrée dans la fenêtre native');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(0);
  await expect(page.locator('#app')).toBeHidden();
  expect(await page.evaluate(() => '__mock' in window)).toBe(false);
});

test('choisir une scène change l\'aperçu et appelle apply_scene', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await expect(sceneBtn(page, 'Jeu + Webcam')).toHaveAttribute('aria-pressed', 'true');
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('#cadre .item')).toHaveCount(2);
  await expect(item(page, 'screen')).toContainText('Écran');
  await expect(item(page, 'webcam')).toContainText('Webcam');
  expect((await calls(page, 'apply_scene')).at(-1)!.args).toEqual({ name: 'Jeu + Webcam' });
});

test('barre de scènes au clavier : flèches, Début, Fin, Entrée', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Démarrage').focus();
  await page.keyboard.press('ArrowRight');
  await expect(sceneBtn(page, 'Jeu')).toBeFocused();
  await page.keyboard.press('End');
  await expect(sceneBtn(page, 'Fin')).toBeFocused();
  await page.keyboard.press('ArrowRight');
  await expect(sceneBtn(page, 'Démarrage')).toBeFocused();
  await page.keyboard.press('ArrowLeft');
  await expect(sceneBtn(page, 'Fin')).toBeFocused();
  await page.keyboard.press('Home');
  await expect(sceneBtn(page, 'Démarrage')).toBeFocused();
  // Les flèches ne changent pas la scène : seule Entrée ou Espace l'applique.
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  expect((await calls(page, 'apply_scene')).length).toBe(0);
  await page.keyboard.press('Enter');
  await expect(sceneBtn(page, 'Jeu + Webcam')).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Space');
  await expect(sceneBtn(page, 'Webcam')).toHaveAttribute('aria-pressed', 'true');
});

test('les boutons de scène gardent exactement leur place au repos, en édition et en direct @paysage', async ({ page }) => {
  await open(page);
  const idle = await sceneBoxes(page);
  const startBox = await docBox(direct(page));
  expect(idle).toHaveLength(6);
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');

  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'editing');
  expect(await sceneBoxes(page)).toEqual(idle);
  expect(await docBox(direct(page))).toEqual(startBox);

  await direct(page).click();
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'streaming');
  expect(await sceneBoxes(page)).toEqual(idle);
  expect(await docBox(direct(page))).toEqual(startBox);

  // En direct, avec un élément sélectionné ou non, après changement de scène.
  await sceneBtn(page, 'Fin').click();
  expect(await sceneBoxes(page)).toEqual(idle);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  expect(await sceneBoxes(page)).toEqual(idle);

  // Ouvrir les menus ne déplace rien non plus.
  await page.locator('#transition-bouton').click();
  await page.getByRole('button', { name: 'Paramètres' }).click();
  expect(await sceneBoxes(page)).toEqual(idle);
  expect(await docBox(direct(page))).toEqual(startBox);
});

test('la barre de scènes ne bouge pas quand la webcam est absente', async ({ page }) => {
  await open(page);
  const present = await sceneBoxes(page);
  await open(page, '?webcam=0');
  expect(await sceneBoxes(page)).toEqual(present);
});

test('hors direct, le compte à rebours du plan affiche la durée entière, figée (05:00)', async ({ page }) => {
  await openFrozen(page);
  const cd = item(page, 'countdown');
  await expect(cd).toHaveText('05:00');
  await page.clock.runFor(10_000);
  await expect(cd).toHaveText('05:00');
  // Pause aussi : même durée par défaut.
  await sceneBtn(page, 'Pause').click();
  await expect(item(page, 'countdown')).toHaveText('05:00');
});

// ---------------------------------------------------------------------------
// Aperçu : glisser et redimensionner

for (const type of ['mouse', 'touch', 'pen'] as const) {
  test(`glisser un élément avec ${type} : suit le pointeur au pixel près puis se dépose @paysage`, async ({ page }) => {
    await open(page);
    await sceneBtn(page, 'Jeu + Webcam').click();
    const cam = item(page, 'webcam');
    const f = await box(frame(page));
    const b0 = await box(cam);
    await watchPointerType(page);
    const p = await pointer(page, type);
    const sx = b0.x + b0.width / 2;
    const sy = b0.y + b0.height / 2;
    // Déplacement hors de toute ligne d'aimantation : -0,1 en x, -0,1 en y.
    const dx = -0.1 * f.width;
    const dy = -0.1 * f.height;
    await p.down(sx, sy);
    await p.move(sx + dx, sy + dy);
    // En cours de glissement : l'élément est soulevé et suit le pointeur à 1 px près, sans aimantation.
    await expect(cam).toHaveAttribute('data-leve', 'true');
    // Les évènements de pointeur tactiles sont alignés sur l'image : on attend le dernier déplacement.
    await expect.poll(async () => Math.abs((await box(cam)).x - (b0.x + dx))).toBeLessThanOrEqual(1);
    await expect.poll(async () => Math.abs((await box(cam)).y - (b0.y + dy))).toBeLessThanOrEqual(1);
    await p.up();
    await p.detach();
    await expect(cam).not.toHaveAttribute('data-leve', 'true');
    expect((await pointerTypes(page))[0]).toBe(type);
    const saved = (await lastSaved(page)).items[1]!;
    expect(saved.kind.type).toBe('Webcam');
    expect(saved.transform.x).toBeCloseTo(0.72 - 0.1, 2);
    expect(saved.transform.y).toBeCloseTo(0.7 - 0.1, 2);
    expect(saved.transform.w).toBeCloseTo(0.26, 9);
    expect(saved.transform.h).toBeCloseTo(0.26, 9);
    // Le rendu final correspond à la valeur enregistrée.
    await settled(cam);
    const fin = await box(cam);
    expect(Math.abs(fin.x - (f.x + saved.transform.x * f.width))).toBeLessThanOrEqual(1);
    expect(Math.abs(fin.y - (f.y + saved.transform.y * f.height))).toBeLessThanOrEqual(1);
  });

  test(`glisser hors du cadre avec ${type} : le résultat reste dans le cadre`, async ({ page }) => {
    await open(page);
    await sceneBtn(page, 'Jeu + Webcam').click();
    const f = await box(frame(page));
    const b0 = await box(item(page, 'webcam'));
    const p = await pointer(page, type);
    await p.down(b0.x + b0.width / 2, b0.y + b0.height / 2);
    await p.move(f.x + f.width + 200, f.y + f.height + 200);
    await p.up();
    await p.detach();
    const t = (await lastSaved(page)).items[1]!.transform;
    expect(t.x + t.w).toBeLessThanOrEqual(1 + 1e-9);
    expect(t.y + t.h).toBeLessThanOrEqual(1 + 1e-9);
    expect(t.x + t.w).toBeCloseTo(1, 6);
    expect(t.y + t.h).toBeCloseTo(1, 6);
    const p2 = await pointer(page, type);
    const b1 = await box(item(page, 'webcam'));
    await p2.down(b1.x + b1.width / 2, b1.y + b1.height / 2);
    await p2.move(f.x - 300, f.y - 300);
    await p2.up();
    await p2.detach();
    const t2 = (await lastSaved(page)).items[1]!.transform;
    expect(t2.x).toBeCloseTo(0, 6);
    expect(t2.y).toBeCloseTo(0, 6);
    expect(t2.w).toBeCloseTo(0.26, 9);
  });

  test(`redimensionner avec ${type} par la poignée sud-est puis nord-ouest, borné au cadre`, async ({ page }) => {
    await open(page);
    await sceneBtn(page, 'Jeu + Webcam').click();
    await selectItem(page, 'webcam');
    const f = await box(frame(page));
    const cam = item(page, 'webcam');
    const se = cam.locator('.poignee[data-handle="se"]');
    const hb = await box(se);
    const p = await pointer(page, type);
    await p.down(hb.x + hb.width / 2, hb.y + hb.height / 2);
    await p.move(hb.x + hb.width / 2 - 0.08 * f.width, hb.y + hb.height / 2 - 0.08 * f.height);
    await p.up();
    let t = (await lastSaved(page)).items[1]!.transform;
    expect(t.x).toBeCloseTo(0.72, 3);
    expect(t.y).toBeCloseTo(0.7, 3);
    expect(t.w).toBeCloseTo(0.26 - 0.08, 2);
    expect(t.h).toBeCloseTo(0.26 - 0.08, 2);
    // Nord-ouest tiré très loin hors du cadre : le bord opposé reste, le coin se cale sur le cadre.
    const nw = cam.locator('.poignee[data-handle="nw"]');
    const nb = await box(nw);
    await p.down(nb.x + nb.width / 2, nb.y + nb.height / 2);
    await p.move(f.x - 400, f.y - 400);
    await p.up();
    await p.detach();
    const t2 = (await lastSaved(page)).items[1]!.transform;
    expect(t2.x).toBeCloseTo(0, 6);
    expect(t2.y).toBeCloseTo(0, 6);
    expect(t2.x + t2.w).toBeCloseTo(t.x + t.w, 6);
    expect(t2.y + t2.h).toBeCloseTo(t.y + t.h, 6);
  });
}

test('les huit poignées existent avec une zone d\'appui d\'au moins 44 px, et l\'élément ne défile pas au toucher', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  const cam = item(page, 'webcam');
  const hs = cam.locator('.poignee');
  await expect(hs).toHaveCount(8);
  for (const h of await hs.all()) {
    const b = await box(h);
    expect(b.width).toBeGreaterThanOrEqual(44);
    expect(b.height).toBeGreaterThanOrEqual(44);
    expect(await h.evaluate((e) => getComputedStyle(e).touchAction)).toBe('none');
  }
  expect(await cam.evaluate((e) => getComputedStyle(e).touchAction)).toBe('none');
  // Les poignées ne sont visibles que sur l'élément sélectionné.
  await expect(item(page, 'screen').locator('.poignee')).toHaveCount(0);
});

test('aimantation : guides visibles pendant le glissement, calage au dépôt', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const f = await box(frame(page));
  const cam = item(page, 'webcam');
  const b0 = await box(cam);
  const p = await pointer(page, 'mouse');
  const cx = b0.x + b0.width / 2;
  const cy = b0.y + b0.height / 2;
  // Le centre de l'élément visé à 3 px à droite du milieu du cadre.
  const targetCx = f.x + f.width / 2 + 3;
  await p.down(cx, cy);
  await p.move(targetCx, cy - 0.1 * f.height);
  await expect(page.locator('#cadre .guide[data-axe="x"]:not([hidden])')).toHaveCount(1);
  await expect.poll(async () => { const m = await box(cam); return Math.abs(m.x + m.width / 2 - targetCx); }).toBeLessThanOrEqual(1);
  await p.up();
  await p.detach();
  await expect(page.locator('#cadre .guide:not([hidden])')).toHaveCount(0);
  const t = (await lastSaved(page)).items[1]!.transform;
  expect(t.x + t.w / 2).toBeCloseTo(0.5, 9);
  // Hors de portée : pas de guide.
  const p2 = await pointer(page, 'mouse');
  const b1 = await box(cam);
  await p2.down(b1.x + b1.width / 2, b1.y + b1.height / 2);
  await p2.move(b1.x + b1.width / 2 - 0.2 * f.width, b1.y + b1.height / 2 - 0.05 * f.height);
  await expect(page.locator('#cadre .guide:not([hidden])')).toHaveCount(0);
  await p2.up();
  await p2.detach();
});

test('le clavier déplace l\'élément sélectionné (flèches : 1 %, Maj : 5 %) et borne au cadre', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const cam = item(page, 'webcam');
  await cam.focus();
  await page.keyboard.press('Enter');
  await expect(cam).toHaveAttribute('data-selected', 'true');
  await page.keyboard.press('ArrowLeft');
  let t = (await lastSaved(page)).items[1]!.transform;
  expect(t.x).toBeCloseTo(0.71, 9);
  await page.keyboard.press('Shift+ArrowUp');
  t = (await lastSaved(page)).items[1]!.transform;
  expect(t.y).toBeCloseTo(0.65, 9);
  for (let i = 0; i < 3; i++) await page.keyboard.press('Shift+ArrowRight');
  t = (await lastSaved(page)).items[1]!.transform;
  expect(t.x + t.w).toBeCloseTo(1, 9);
});

test('toucher un espace vide de l\'aperçu : le Fond plein cadre est sélectionné sans poignée ; Échap désélectionne', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'editing');
  const f = await box(frame(page));
  // Coin bas gauche : loin des poignées du titre (elles sortent de l'élément quand il est petit).
  await page.mouse.click(f.x + 6, f.y + f.height - 6);
  await expect(item(page, 'background')).toHaveAttribute('data-selected', 'true');
  await expect(item(page, 'background').locator('.poignee')).toHaveCount(0);
  await expect(item(page, 'text')).not.toHaveAttribute('data-selected', 'true');
  await page.keyboard.press('Escape');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
});

test('ajouter un texte dans la scène courante, le sélectionner, l\'enregistrer', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await ajouterCalque(page, 'texte');
  await expect(page.locator('#cadre .item')).toHaveCount(2);
  const txt = item(page, 'text');
  await expect(txt).toHaveText('Texte');
  await expect(txt).toHaveAttribute('data-selected', 'true');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'editing');
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Jeu');
  expect(saved.items).toHaveLength(2);
  expect(saved.items[1]!.kind).toEqual({ type: 'Text', text: 'Texte' });
  // Les autres scènes ne sont pas touchées.
  await sceneBtn(page, 'Fin').click();
  await expect(page.locator('#cadre .item')).toHaveCount(3);
});

test('ajouter un compte à rebours : 5 minutes par défaut', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await ajouterCalque(page, 'chrono');
  const cd = item(page, 'countdown');
  await expect(cd).toHaveText(/^0[45]:\d\d$/);
  const saved = await lastSaved(page);
  const k = saved.items[1]!.kind;
  expect(k.type).toBe('Countdown');
  expect(k.durationSecs).toBe(300);
  // La durée se règle en un seul endroit : la pastille de la ligne (plus de champ de durée).
  await expect(page.locator('#outil-champ')).toBeHidden();
  await expect(page.locator('#calques .pastille-duree')).toHaveText('5 min');
});

test('modifier la durée du compte à rebours : un seul endroit, la pastille de la ligne, en minutes (la durée est enregistrée, pas une échéance)', async ({ page }) => {
  await open(page);
  await selectItem(page, 'countdown');
  await expect(page.locator('#outil-champ')).toBeHidden();
  await expect(page.getByText('Durée en minutes')).toHaveCount(0);
  const pastille = page.locator('#calques .pastille-duree');
  await expect(pastille).toHaveAccessibleName('Durée du compte à rebours : 5 min');
  await pastille.click();
  await page.locator('.duree-menu [data-minutes="15"]').click();
  const k = (await lastSaved(page)).items.find((i) => i.kind.type === 'Countdown')!.kind;
  expect(k.durationSecs).toBe(900);
  await expect(item(page, 'countdown')).toHaveText('15:00');
  await expect(pastille).toHaveText('15 min');
});

test('éditer un texte : saisie immédiate dans l\'aperçu, enregistrée à la validation', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  const champ = page.locator('#outil-champ');
  await expect(champ).toHaveAccessibleName('Texte');
  await expect(champ).toHaveValue("Merci d'avoir regardé");
  await champ.fill('À bientôt');
  await expect(item(page, 'text')).toHaveText('À bientôt');
  await champ.press('Enter');
  expect((await lastSaved(page)).items.find((i) => i.kind.type === 'Text')!.kind).toEqual({ type: 'Text', text: 'À bientôt' });
});

test('supprimer : bouton de la ligne dépliée, touches Suppr et Retour arrière', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Démarrage').click();
  await expect(page.locator('#cadre .item')).toHaveCount(4);
  await selectItem(page, 'text');
  await page.getByRole('button', { name: 'Supprimer' }).click();
  await expect(page.locator('#cadre .item')).toHaveCount(3);
  expect((await lastSaved(page)).items).toHaveLength(3);
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
  await selectItem(page, 'countdown');
  await page.keyboard.press('Delete');
  await expect(page.locator('#cadre .item')).toHaveCount(2);
  await selectItem(page, 'text');
  await page.keyboard.press('Delete');
  // Le Fond peut aussi être supprimé (la migration ne le remet jamais une fois la version à jour).
  await selectItem(page, 'background');
  await page.keyboard.press('Delete');
  await expect(page.locator('#cadre .item')).toHaveCount(0);
  await ajouterCalque(page, 'texte');
  await expect(item(page, 'text')).toBeVisible();
  await page.locator('#cadre').focus();
  await item(page, 'text').focus();
  await page.keyboard.press('Backspace');
  await expect(page.locator('#cadre .item')).toHaveCount(0);
});

test('Suppr et Retour arrière dans le champ de saisie n\'effacent pas l\'élément', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  const champ = page.locator('#outil-champ');
  await champ.focus();
  await page.keyboard.press('Backspace');
  await page.keyboard.press('Delete');
  await expect(page.locator('#cadre .item')).toHaveCount(3);
  await expect(champ).toHaveValue("Merci d'avoir regardé".slice(0, -1));
});

test('un texte contenant du HTML reste du texte (XSS)', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  const payload = '<img src=x onerror="window.__xss=1"><script>window.__xss=2</script>';
  await page.locator('#outil-champ').fill(payload);
  await page.locator('#outil-champ').press('Enter');
  const txt = item(page, 'text');
  await expect(txt).toHaveText(payload);
  await expect(txt.locator('img, script')).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __xss?: number }).__xss)).toBeUndefined();
  // Aussi dans le nom accessible et après rechargement de la scène.
  await sceneBtn(page, 'Jeu').click();
  await sceneBtn(page, 'Fin').click();
  await expect(item(page, 'text')).toHaveText(payload);
  await expect(page.locator('#cadre .texte img, #cadre script')).toHaveCount(0);
});

test('un texte très long passe sur plusieurs lignes dans la largeur de son cadre, sans changer la taille des lettres', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  const txt = item(page, 'text');
  const before = await box(txt);
  await selectItem(page, 'text');
  // La taille est réglée dans le menu Texte : le texte ne rétrécit plus pour tenir sur une ligne, il passe sur plusieurs lignes.
  await page.locator('#texte-taille').fill('40');
  await page.locator('#texte-taille').press('Enter');
  await expect(txt).toHaveAttribute('data-taille', '40');
  const taille = await txt.getAttribute('data-taille');
  await page.locator('#outil-champ').fill('Mot'.repeat(60) + ' ' + 'phrase très longue '.repeat(10));
  await expect(txt).toHaveAttribute('data-lignes', /^([2-9]|\d\d)/);
  const after = await box(txt);
  // La largeur du cadre ne bouge pas, la hauteur suit le texte, et la taille des lettres reste celle d'avant.
  expect(after.width).toBe(before.width);
  expect(after.height).toBeGreaterThan(before.height);
  expect(await txt.getAttribute('data-taille')).toBe(taille);
  const contenu = txt.locator('.item-contenu');
  expect(await contenu.evaluate((e) => getComputedStyle(e).overflow)).toBe('hidden');
  const inner = await contenu.evaluate((e) => ({ sw: e.scrollWidth, cw: e.clientWidth }));
  expect(inner.sw).toBeLessThanOrEqual(inner.cw + 1);
});

// ---------------------------------------------------------------------------
// Mixeur : console à tranches (reprise Régie, lot R1)

const setLevels = (page: Page, l: { available: boolean; mic: number; desktop: number; music?: number; voice?: number; voiceAvailable?: boolean }) =>
  page.evaluate((v) => (window as unknown as { __mock: { setLevels(l: object): void } }).__mock.setLevels(v), l);
const barres = (page: Page, canal: 'mic' | 'bureau') => page.locator(`#niveau-${canal} .vu-barre`);
const clipDe = (page: Page, canal: 'mic' | 'bureau', i: number) => barres(page, canal).nth(i).locator('.vu-allume').evaluate((e) => (e as HTMLElement).style.clipPath);

test('le mixeur a deux tranches côte à côte (Micro, Jeu), chacune avec un curseur vertical de 0 à 100 qui transmet le volume par l\'API', async ({ page }) => {
  await open(page);
  // Les trois curseurs d'Image sont maintenant dans la section Vidéo du même volet : on compte ceux du mixeur.
  const sliders = page.locator('.mixeur input[type="range"]:visible');
  await expect(sliders).toHaveCount(2);
  const tranches = page.locator('#console .tranche:visible');
  await expect(tranches).toHaveCount(2);
  const a = await docBox(tranches.nth(0));
  const b = await docBox(tranches.nth(1));
  expect(Math.abs(a.y - b.y)).toBeLessThanOrEqual(1);
  expect(b.x).toBeGreaterThan(a.x + a.width - 1);
  const mic = page.getByLabel('Micro', { exact: true });
  const bureau = page.getByLabel('Jeu', { exact: true });
  for (const s of [mic, bureau]) {
    await expect(s).toHaveAttribute('min', '0');
    await expect(s).toHaveAttribute('max', '100');
    await expect(s).toHaveAttribute('aria-orientation', 'vertical');
    const g = await docBox(s);
    expect(g.width).toBeGreaterThanOrEqual(43.9);
    expect(g.height).toBeGreaterThan(g.width * 2);
  }
  // Valeurs initiales lues par get_volume.
  await expect(mic).toHaveValue('80');
  await expect(page.locator('#vol-mic-val')).toHaveText('80');
  await expect(bureau).toHaveValue('60');
  await mic.fill('35');
  await expect(page.locator('#vol-mic-val')).toHaveText('35');
  await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Mic', v: 0.35 });
  // Clavier : flèche haut = plus fort, flèche bas = moins fort, Fin et Origine aux extrémités.
  await bureau.focus();
  await page.keyboard.press('ArrowUp');
  await expect(page.locator('#vol-bureau-val')).toHaveText('61');
  await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Desktop', v: 0.61 });
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await expect(page.locator('#vol-bureau-val')).toHaveText('59');
  await page.keyboard.press('End');
  await expect(page.locator('#vol-bureau-val')).toHaveText('100');
  await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Desktop', v: 1 });
  await page.keyboard.press('Home');
  await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Desktop', v: 0 });
});

for (const type of ['mouse', 'touch', 'pen'] as const) {
  test(`un glissement rapide du curseur vertical (${type}) n'inonde pas l'API mais envoie la valeur finale`, async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await open(page);
    const mic = page.getByLabel('Micro', { exact: true });
    const g = await docBox(mic);
    const p = await pointer(page, type);
    const t0 = Date.now();
    // Du bas vers le haut : le volume monte jusqu'au maximum.
    await p.down(g.x + g.width / 2, g.y + g.height - 6);
    await p.move(g.x + g.width / 2, g.y + 6, 40);
    await p.up();
    await p.detach();
    const elapsed = Date.now() - t0;
    const v = Number(await mic.inputValue());
    expect(v).toBeGreaterThan(90);
    await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Mic', v: v / 100 });
    const sent = (await calls(page, 'set_volume')).length;
    expect(sent).toBeLessThanOrEqual(2 * Math.ceil(elapsed / 50) + 3);
    expect(sent).toBeLessThanOrEqual(45);
  });
}

test('mixeur : deux barres segmentées par tranche, alimentées par la même valeur, graduation, crête en dB et signal absent', async ({ page }) => {
  await open(page);
  const niveauMic = page.locator('#niveau-mic');
  await expect(niveauMic).toBeVisible();
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow'))).toBe(-30);
  await expect.poll(async () => Number(await page.locator('#niveau-bureau').getAttribute('aria-valuenow'))).toBe(-45);
  await expect(niveauMic).toHaveAttribute('role', 'meter');
  await expect(niveauMic).toHaveAttribute('aria-valuemin', '-60');
  await expect(niveauMic).toHaveAttribute('aria-valuemax', '0');
  // Deux barres, même valeur : la même découpe.
  for (const canal of ['mic', 'bureau'] as const) {
    await expect(barres(page, canal)).toHaveCount(2);
    expect(await clipDe(page, canal, 0)).toBe(await clipDe(page, canal, 1));
    for (const i of [0, 1]) {
      const w = await docBox(barres(page, canal).nth(i));
      expect(w.width).toBe(9);
      expect(w.height).toBeGreaterThan(100);
    }
  }
  await setLevels(page, { available: true, mic: 0.8, desktop: 0.1 });
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow'))).toBe(-12);
  expect(await clipDe(page, 'mic', 0)).toMatch(/inset\(20%/);
  expect(await clipDe(page, 'mic', 1)).toMatch(/inset\(20%/);
  // Graduation 0, 6, 12, 24, 48 et crête chiffrée.
  await expect(page.locator('#console .tranche-echelle > span')).toHaveText(['0', '6', '12', '24', '48']);
  await expect(page.locator('#niveau-mic-db')).toHaveText('-12 dB');
  // Le repère de crête se pose à la hauteur du niveau maximal et la valeur de crête tient quand le niveau retombe.
  const pic = barres(page, 'mic').nth(0).locator('.vu-pic');
  await expect(pic).toBeVisible();
  await setLevels(page, { available: true, mic: 0.2, desktop: 0.1 });
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow'))).toBeLessThan(-12);
  await expect(page.locator('#niveau-mic-db')).toHaveText('-12 dB');
  // Moteur sans mesure : barres éteintes et « pas de signal ».
  await setLevels(page, { available: false, mic: 0, desktop: 0 });
  await expect(niveauMic).toHaveAttribute('data-absent', 'true');
  await expect(page.locator('#niveau-mic-db')).toHaveText('pas de signal');
  await expect.poll(() => clipDe(page, 'mic', 0), { timeout: 6000 }).toMatch(/inset\(100%/);
  await expect(niveauMic).toBeVisible();
  await expect(page.locator('#muet-mic')).toBeVisible();
  await setLevels(page, { available: true, mic: 0.5, desktop: 0.25 });
  await expect(niveauMic).toHaveAttribute('data-absent', 'false');
});

test('mixeur : la coupure dit son état (On ou Off), rouge quand le son est coupé, lue sur le moteur', async ({ page }) => {
  await open(page);
  for (const [id, nom] of [['muet-mic', 'Micro'], ['muet-bureau', 'Jeu']] as const) {
    const b = page.locator(`#${id}`);
    expect((await hit(b)).height).toBeGreaterThanOrEqual(43.9);
    await expect(b).toHaveText('On');
    await expect(b).toHaveAttribute('aria-pressed', 'false');
    expect(nom.length).toBeGreaterThan(0);
  }
  const muetMic = page.locator('#muet-mic');
  const niveauMic = page.locator('#niveau-mic');
  await muetMic.click();
  await expect(muetMic).toHaveAttribute('aria-pressed', 'true');
  await expect(muetMic).toHaveText('Off');
  await page.mouse.move(1, 1);
  await expect(muetMic).toHaveCSS('background-color', 'rgb(255, 68, 51)');
  expect((await calls(page, 'set_muted')).at(-1)!.args).toEqual({ channel: 'Mic', muted: true });
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow')), { timeout: 6000 }).toBe(-60);
  await expect(page.locator('#muet-bureau')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('#muet-bureau')).toHaveText('On');
  await muetMic.click();
  await expect(muetMic).toHaveAttribute('aria-pressed', 'false');
  await expect(muetMic).toHaveText('On');
  await expect(muetMic).not.toHaveCSS('background-color', 'rgb(255, 68, 51)');
  expect((await calls(page, 'set_muted')).at(-1)!.args).toEqual({ channel: 'Mic', muted: false });
});

test('mixeur : le niveau monte tout de suite et retombe lentement, la crête est tenue puis relâchée', async ({ page }) => {
  await open(page);
  const niveauMic = page.locator('#niveau-mic');
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow'))).toBe(-30);
  await setLevels(page, { available: true, mic: 1, desktop: 0.25 });
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow')), { timeout: 2000 }).toBe(0);
  await expect(page.locator('#niveau-mic-db')).toHaveText('0 dB');
  await setLevels(page, { available: true, mic: 0, desktop: 0.25 });
  // Descente lente : 0,67 par seconde, donc encore audible au bout de 200 ms.
  await page.waitForTimeout(200);
  expect(Number(await niveauMic.getAttribute('aria-valuenow'))).toBeGreaterThan(-45);
  await expect.poll(async () => Number(await niveauMic.getAttribute('aria-valuenow')), { timeout: 4000 }).toBe(-60);
  // La crête, tenue 0,9 s puis relâchée de 0,25 par seconde, n'est pas encore à zéro peu après.
  await expect(page.locator('#niveau-mic-db')).not.toHaveText('silence');
});

// ---------------------------------------------------------------------------
// Direct

test('le bouton de direct garde sa boîte ; l\'arrêt demande une confirmation armée', async ({ page }) => {
  await openFrozen(page);
  const b0 = await box(direct(page));
  await expect(direct(page)).toHaveText('Démarrer le direct');
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'streaming');
  expect((await calls(page, 'start_stream')).length).toBe(1);
  expect(await box(direct(page))).toEqual(b0);
  // Double appui : le premier arme, le second (dans les 600 ms) est ignoré.
  await direct(page).dblclick();
  await expect(direct(page)).toHaveText("Confirmer l'arrêt");
  expect((await calls(page, 'stop_stream')).length).toBe(0);
  expect(await box(direct(page))).toEqual(b0);
  await expect(direct(page)).toHaveAttribute('aria-disabled', 'true');
  // Après le délai d'armement, le bouton répond.
  await page.clock.runFor(650);
  await expect(direct(page)).not.toHaveAttribute('aria-disabled', 'true');
  await direct(page).click();
  await expect(direct(page)).toHaveText('Démarrer le direct');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
  expect((await calls(page, 'stop_stream')).length).toBe(1);
  expect(await box(direct(page))).toEqual(b0);
});

test('la confirmation d\'arrêt s\'annule seule après 8 s', async ({ page }) => {
  await openFrozen(page);
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  expect((await calls(page, 'start_stream')).length).toBe(1);
  await direct(page).click();
  await expect(direct(page)).toHaveText("Confirmer l'arrêt");
  await page.clock.runFor(500);
  await direct(page).click({ force: true });
  expect((await calls(page, 'stop_stream')).length).toBe(0);
  await page.clock.runFor(8100);
  await expect(direct(page)).toHaveText('Arrêter le direct');
  expect((await calls(page, 'stop_stream')).length).toBe(0);
  expect(await direct(page).getAttribute('aria-disabled')).toBeNull();
});

test('une erreur du backend est annoncée sans bloquer l\'interface', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const m = (window as unknown as { __mock: { startStream: () => Promise<void> } }).__mock;
    m.startStream = () => Promise.reject(new Error('Twitch refuse'));
  });
  await direct(page).click();
  await expect(page.getByRole('alert')).toContainText('Twitch refuse');
  await expect(direct(page)).toHaveText('Démarrer le direct');
  await expect(direct(page)).not.toHaveAttribute('aria-busy', 'true');
});

// ---------------------------------------------------------------------------
// Durée et état du flux (visibles sans clic)

const fluxStat = (page: Page, k: string) => page.locator(`#flux [data-stat="${k}"]`);

test('ON AIR, durée et état du flux : durée du direct dans la barre du haut et état du flux sous la vidéo, sans aucun clic', async ({ page }) => {
  await open(page);
  // Hors antenne : durée à zéro, état « Hors antenne », mesures sans faux zéro.
  await expect(page.locator('#duree')).toHaveAttribute('role', 'timer');
  await expect(page.locator('#duree-valeur')).toHaveText('00:00:00');
  await expect(page.locator('#flux-etat')).toHaveText('Hors antenne');
  await expect(page.locator('#flux')).toBeVisible();
  await expect(fluxStat(page, 'bitrate')).toHaveText('-');
  await expect(page.getByRole('button', { name: 'Statistiques' })).toHaveCount(0);
  await expect(page.locator('#stats-panneau')).toHaveCount(0);
  const hors = (await calls(page, 'get_stats')).length;
  await page.waitForTimeout(1600);
  expect((await calls(page, 'get_stats')).length).toBe(hors);
  // En direct : mesures, durée qui avance.
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await expect(page.locator('#flux-etat')).toHaveText('Flux stable');
  await expect(fluxStat(page, 'bitrate')).toHaveText(/^6\s?000$/);
  await expect(fluxStat(page, 'dropped')).toHaveText('3');
  await expect(fluxStat(page, 'viewers')).toHaveText('42');
  await expect(fluxStat(page, 'fps')).toHaveText('60');
  await expect(fluxStat(page, 'cpu')).toHaveText('18 %');
  await expect(fluxStat(page, 'gpu')).toHaveText('32 %');
  await expect(page.locator('#duree-valeur')).toHaveText(/^00:00:0\d$/);
  await expect(page.locator('#duree-valeur')).toHaveText(/^00:00:0[1-9]$/, { timeout: 5000 });
  await expect(page.locator('#flux-courbe polyline')).toHaveAttribute('points', /\d,\d/, { timeout: 5000 });
  // Arrêt : retour à l'état de repos, plus de sondage.
  await direct(page).click();
  await expect(direct(page)).toHaveText("Confirmer l'arrêt");
  await expect(direct(page)).not.toHaveAttribute('aria-disabled', 'true', { timeout: 3000 });
  await direct(page).click();
  await expect(page.locator('#flux-etat')).toHaveText('Hors antenne', { timeout: 5000 });
  await expect(page.locator('#duree-valeur')).toHaveText('00:00:00');
  await expect(fluxStat(page, 'bitrate')).toHaveText('-');
  await page.waitForTimeout(400);
  const n = (await calls(page, 'get_stats')).length;
  await page.waitForTimeout(1600);
  expect((await calls(page, 'get_stats')).length).toBe(n);
});

for (const [w, h] of [[390, 844], [820, 1180], [1000, 740], [1440, 900], [2560, 1080]] as const) {
  test(`ON AIR, durée et état du flux : à ${w} px, tout le contenu tient dans sa boîte, en direct comme au repos`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page);
    const tient = () => page.locator('#flux').evaluate((e) => ({ h: e.scrollHeight <= e.clientHeight + 0.5, w: e.scrollWidth <= e.clientWidth + 0.5 }));
    expect(await tient()).toEqual({ h: true, w: true });
    const repos = await docBox(page.locator('#flux'));
    await direct(page).click();
    await expect(page.locator('#flux-etat')).toHaveText('Flux stable');
    for (const k of ['fps', 'cpu', 'gpu']) await expect(page.locator(`#flux [data-opt="${k}"]`)).toBeVisible();
    expect(await tient()).toEqual({ h: true, w: true });
    // Aucun décalage de mise en page entre le repos et le direct.
    expect(await docBox(page.locator('#flux'))).toEqual(repos);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  });
}

test('ON AIR, durée et état du flux : spectateurs inconnus : « inconnu », jamais un faux 0', async ({ page }) => {
  await open(page, '?viewers=null');
  await direct(page).click();
  await expect(fluxStat(page, 'viewers')).toHaveText('inconnu');
  await expect(fluxStat(page, 'bitrate')).toHaveText(/^6\s?000$/);
});

test('ON AIR, durée et état du flux : images perdues en ambre, puis débit nul en rouge, chacun avec son libellé', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const m = (window as unknown as MockHandle).__mock;
    const base = m.getStats as () => Promise<{ viewers: number | null; uptimeSecs: number; engine: Record<string, number | null> }>;
    let n = 0;
    m.getStats = async () => {
      const s = await base.call(m);
      n += 1;
      return { ...s, engine: { ...s.engine, bitrateKbps: n < 4 ? 6000 : 0, droppedFrames: n < 4 ? n : 4 } };
    };
  });
  await direct(page).click();
  await expect(page.locator('#flux-etat')).toHaveText('Images perdues', { timeout: 6000 });
  await expect(page.locator('#flux-etat-zone')).toHaveAttribute('data-etat', 'pertes');
  expect(await page.locator('#flux-etat-zone .flux-pastille').evaluate((e) => getComputedStyle(e).backgroundColor)).toBe('rgb(255, 194, 71)');
  await expect(page.locator('#flux-etat')).toHaveText('Débit nul', { timeout: 14000 });
  await expect(page.locator('#flux-etat-zone')).toHaveAttribute('data-etat', 'debit-nul');
  expect(await page.locator('#flux-etat-zone .flux-pastille').evaluate((e) => getComputedStyle(e).backgroundColor)).toBe('rgb(255, 68, 51)');
});

// ---------------------------------------------------------------------------
// Webcam absente, connexion

test('webcam absente : état explicite dans l\'aperçu, avertissement discret sur les scènes concernées, scènes sélectionnables', async ({ page }) => {
  await open(page, '?webcam=0');
  await expect(sceneBtn(page, 'Jeu + Webcam').locator('.avert')).toHaveCount(1);
  await expect(sceneBtn(page, 'Webcam').locator('.avert')).toHaveCount(1);
  for (const n of ['Démarrage', 'Jeu', 'Fin']) await expect(sceneBtn(page, n).locator('.avert')).toHaveCount(0);
  await expect(sceneBtn(page, 'Webcam')).toHaveAccessibleName(/webcam absente/i);
  await sceneBtn(page, 'Webcam').click();
  await expect(sceneBtn(page, 'Webcam')).toHaveAttribute('aria-pressed', 'true');
  const cam = item(page, 'webcam');
  await expect(cam).toContainText('Webcam absente');
  await expect(cam).toHaveAttribute('data-absente', 'true');
  expect((await calls(page, 'apply_scene')).at(-1)!.args).toEqual({ name: 'Webcam' });
});

test('webcam présente : pas d\'avertissement, image simulée étiquetée', async ({ page }) => {
  await open(page);
  await expect(page.locator('.avert')).toHaveCount(0);
  await sceneBtn(page, 'Webcam').click();
  await expect(item(page, 'webcam')).not.toContainText('absente');
  await expect(item(page, 'webcam')).toContainText('Webcam');
});

test('la webcam branchée à chaud met l\'aperçu à jour', async ({ page }) => {
  await openFrozen(page, '?webcam=0');
  await sceneBtn(page, 'Webcam').click();
  await expect(item(page, 'webcam')).toContainText('Webcam absente');
  await page.evaluate(() => (window as unknown as { __mock: { setWebcamPresent(v: boolean): void } }).__mock.setWebcamPresent(true));
  await page.clock.runFor(4000);
  await expect(item(page, 'webcam')).not.toContainText('absente');
  await expect(page.locator('.avert')).toHaveCount(0);
});

test('connecté : aucun bouton de connexion', async ({ page }) => {
  await open(page);
  await expect(page.getByRole('button', { name: 'Se connecter à Twitch' })).toHaveCount(0);
  await expect(page.locator('#twitch-etat')).toHaveText('Session Stream');
});

test('non connecté : un seul parcours, code et lien affichés, puis connecté', async ({ page }) => {
  await openFrozen(page, '?login=0');
  const bouton = page.getByRole('button', { name: 'Se connecter à Twitch' });
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#connexion-panneau')).toBeHidden();
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  const lien = page.locator('#connexion-lien');
  await expect(lien).toHaveText('twitch.tv/activate');
  await expect(lien).toHaveAttribute('href', 'https://www.twitch.tv/activate');
  await expect(lien).toHaveAttribute('rel', /noopener/);
  await expect(page.locator('#connexion-etat')).toHaveText('En attente de validation…');
  expect((await calls(page, 'login_start')).length).toBe(1);
  await page.clock.runFor(2100);
  expect((await calls(page, 'login_poll')).length).toBe(1);
  await page.clock.runFor(2100);
  await expect(page.locator('#twitch-etat')).toHaveText('Session Stream');
  await expect(page.locator('#connexion-panneau')).toBeHidden();
  await expect(page.getByRole('button', { name: 'Se connecter à Twitch' })).toHaveCount(0);
  const n = (await calls(page, 'login_poll')).length;
  await page.clock.runFor(6000);
  expect((await calls(page, 'login_poll')).length).toBe(n);
});

test('fermer le panneau de connexion arrête le sondage', async ({ page }) => {
  await openFrozen(page, '?login=0');
  const bouton = page.getByRole('button', { name: 'Se connecter à Twitch' });
  await bouton.click();
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  const n = (await calls(page, 'login_poll')).length;
  await page.clock.runFor(10000);
  expect((await calls(page, 'login_poll')).length).toBe(n);
  // Rouvrir redemande un code.
  await bouton.click();
  expect((await calls(page, 'login_start')).length).toBe(2);
});

// ---------------------------------------------------------------------------
// Qualité transverse

test('chaque cible interactive fait au moins 44 px dans tous les états @paysage', async ({ page }) => {
  await open(page, '?login=0');
  await audit44(page, 'repos');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  await audit44(page, 'élément sélectionné');
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  await audit44(page, 'texte sélectionné');
  await page.locator('#transition-bouton').click();
  await audit44(page, 'menu de pastille');
  await page.keyboard.press('Escape');
  await audit44(page, 'ligne dépliée et barre d\'ajout');
  await page.getByRole('button', { name: 'Paramètres' }).click();
  await audit44(page, 'paramètres');
  await page.getByRole('button', { name: 'Se connecter à Twitch' }).click();
  await audit44(page, 'connexion');
  await direct(page).click();
  await direct(page).click();
  await audit44(page, 'confirmation d\'arrêt');
});

test('menus : un seul menu ouvert à la fois ; la touche Échap ferme et rend le focus', async ({ page }) => {
  await open(page, '?login=0');
  const ajouter = page.locator('#transition-bouton');
  const connexion = page.getByRole('button', { name: 'Se connecter à Twitch' });
  await ajouter.click();
  await connexion.click();
  await expect(ajouter).toHaveAttribute('aria-expanded', 'false');
  await expect(connexion).toHaveAttribute('aria-expanded', 'true');
  await page.keyboard.press('Escape');
  await expect(connexion).toHaveAttribute('aria-expanded', 'false');
  await expect(connexion).toBeFocused();
});

test('contrôles nommés et en français, focus visible', async ({ page }) => {
  await open(page);
  const unnamed = await page.evaluate(() => {
    const out: string[] = [];
    for (const el of document.querySelectorAll<HTMLElement>('button, input, [role="button"], a[href]')) {
      const r = el.getBoundingClientRect();
      if (!r.width) continue;
      const name = el.getAttribute('aria-label') || el.getAttribute('aria-labelledby') || (el as HTMLInputElement).labels?.[0]?.textContent?.trim() || el.textContent?.trim();
      if (!name) out.push(`${el.tagName}#${el.id}`);
    }
    return out;
  });
  expect(unnamed).toEqual([]);
  await sceneBtn(page, 'Jeu').focus();
  await page.keyboard.press('Tab');
  const outline = await page.evaluate(() => getComputedStyle(document.activeElement!).outlineStyle);
  expect(outline).not.toBe('none');
});

test('largeur iPhone : aucun défilement horizontal, cibles de 44 px', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, '?login=0');
  const ov = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov).toBeLessThanOrEqual(0);
  await audit44(page, 'iPhone');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  await audit44(page, 'iPhone, sélection');
  const f = await box(frame(page));
  expect(f.width).toBeGreaterThan(250);
  expect(Math.abs(f.width / f.height - 16 / 9)).toBeLessThan(0.02);
  // Toutes les scènes restent atteignables (la barre défile ou se replie, rien n'est coupé).
  for (const name of SCENES) {
    await sceneBtn(page, name).scrollIntoViewIfNeeded();
    await expect(sceneBtn(page, name)).toBeVisible();
  }
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/iphone-selection.png`, fullPage: true });
});

test('aucun appel réseau : la page ne charge que ses propres fichiers', async ({ page }) => {
  const hosts = new Set<string>();
  page.on('request', (r) => {
    const u = new URL(r.url());
    if (u.protocol.startsWith('http')) hosts.add(u.host);
  });
  await open(page);
  expect([...hosts]).toEqual(['127.0.0.1:4391']);
  const csp = await page.locator('meta[http-equiv="Content-Security-Policy"]').getAttribute('content');
  expect(csp).toContain("default-src 'self'");
  expect(csp).not.toMatch(/unsafe-eval|unsafe-inline/);
  expect(csp).not.toMatch(/https?:\/\/(?!ipc\.localhost)/);
});

test('captures pour le critique de design @paysage', async ({ page }, info) => {
  mkdirSync(shots, { recursive: true });
  const tag = info.project.name;
  const snap = (name: string) => page.screenshot({ path: `${shots}/${tag}-${name}.png` });
  await open(page);
  await snap('repos');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  await snap('edition');
  await page.locator('#transition-bouton').click();
  await settled(page.locator('#transition-bouton'));
  await snap('menu-pastille');
  await page.keyboard.press('Escape');
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await expect(page.locator('#duree-valeur')).toHaveText(/^00:00:\d\d$/);
  await expect(page.locator('#flux-etat')).toHaveText('Flux stable');
  // Le bandeau porte maintenant le point de la durée, qui pulse sans fin : on attend seulement les animations finies.
  await page.locator('#on-air').evaluate((e) => Promise.all(e.getAnimations({ subtree: true }).filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished)).then(() => undefined));
  await expect(page.locator('#flux-courbe polyline')).toHaveAttribute('points', /\d,\d/, { timeout: 5000 });
  await snap('direct-flux');
  await direct(page).click();
  await snap('direct-arret-arme');
  await page.reload();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await open(page, '?webcam=0&login=0');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await page.getByRole('button', { name: 'Se connecter à Twitch' }).click();
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  await snap('webcam-absente-connexion');
});

// ---------------------------------------------------------------------------
// Corrections de la revue : gestes, mode de production, sauvegarde du texte, direct

test('double appui sur Démarrer pendant une commande lente : un seul start_stream', async ({ page }) => {
  await open(page, '?latence=500');
  await direct(page).dblclick();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  expect((await calls(page, 'start_stream')).length).toBe(1);
  await expect(direct(page)).not.toHaveAttribute('aria-busy', 'true');
});

test('une commande qui ne répond pas est abandonnée après 15 s et libère le bouton', async ({ page }) => {
  await openFrozen(page);
  await page.evaluate(() => {
    (window as unknown as { __mock: { startStream: () => Promise<void> } }).__mock.startStream = () => new Promise(() => undefined);
  });
  await direct(page).click();
  await expect(direct(page)).toHaveAttribute('aria-busy', 'true');
  await page.clock.runFor(15_100);
  await expect(page.getByRole('alert')).toContainText('trop de temps');
  await expect(direct(page)).not.toHaveAttribute('aria-busy', 'true');
  await expect(direct(page)).toHaveText('Démarrer le direct');
});

test('une réponse get_status périmée ne rebascule pas le bouton', async ({ page }) => {
  await openFrozen(page);
  await page.evaluate(() => {
    const w = window as unknown as { __mock: { getStatus: () => Promise<unknown> }; __release?: () => void };
    const orig = w.__mock.getStatus.bind(w.__mock);
    w.__mock.getStatus = () => {
      const snapshot = orig(); // état au moment de la demande : pas en direct
      return new Promise((resolve) => {
        w.__release = () => void snapshot.then(resolve);
      });
    };
  });
  await page.clock.runFor(2100); // un sondage part et reste en attente
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await page.evaluate(() => (window as unknown as { __release: () => void }).__release());
  await page.clock.runFor(100);
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'streaming');
});

test('backend injoignable : l\'erreur n\'est annoncée qu\'une fois, pas à chaque sondage', async ({ page }) => {
  await openFrozen(page);
  await page.evaluate(() => {
    (window as unknown as { __mock: { getStatus: () => Promise<unknown> } }).__mock.getStatus = () => Promise.reject(new Error('Moteur injoignable'));
  });
  await page.clock.runFor(2100);
  await expect(page.getByRole('alert')).toContainText('Moteur injoignable');
  await page.clock.runFor(7000); // l'annonce disparaît seule, les sondages échouent toujours
  await expect(page.locator('#alerte')).toBeHidden();
  await page.clock.runFor(6000);
  await expect(page.locator('#alerte')).toBeHidden();
});

test('changer de scène (par le clavier, même chemin que le deuxième doigt) pendant un glissement tactile abandonne le geste sans rien enregistrer', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const cam = item(page, 'webcam');
  const f = await box(frame(page));
  const b0 = await box(cam);
  const p = await pointer(page, 'touch');
  await p.down(b0.x + b0.width / 2, b0.y + b0.height / 2);
  await p.move(b0.x + b0.width / 2 - 0.1 * f.width, b0.y + b0.height / 2 - 0.1 * f.height);
  await expect(cam).toHaveAttribute('data-leve', 'true');
  // Le toucher multipoint CDP n'étant pas fiable, la scène est choisie au clavier : même chemin (chooseScene) qu'un second doigt.
  await sceneBtn(page, 'Fin').focus();
  await page.keyboard.press('Enter');
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  await p.move(b0.x + 40, b0.y + 40);
  await p.up();
  await p.detach();
  expect(await calls(page, 'save_scene')).toEqual([]);
  // Les gestes suivants fonctionnent (le geste périmé ne bloque plus rien) et visent la bonne scène.
  const txt = item(page, 'text');
  const t0 = await box(txt);
  const m = await pointer(page, 'mouse');
  await m.down(t0.x + t0.width / 2, t0.y + t0.height / 2);
  await m.move(t0.x + t0.width / 2, t0.y + t0.height / 2 + 0.1 * f.height);
  await m.up();
  await m.detach();
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Fin');
  expect(saved.items).toHaveLength(3);
});

test('pointercancel pendant un glissement : l\'élément revient et rien n\'est enregistré', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const cam = item(page, 'webcam');
  const f = await box(frame(page));
  const b0 = await box(cam);
  const cdp = await page.context().newCDPSession(page);
  const x = b0.x + b0.width / 2;
  const y = b0.y + b0.height / 2;
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  for (let i = 1; i <= 4; i++) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x - i * 0.03 * f.width, y: y - i * 0.03 * f.height }] });
  }
  await expect(cam).toHaveAttribute('data-leve', 'true');
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] });
  await cdp.detach();
  await expect(cam).not.toHaveAttribute('data-leve', 'true');
  expect(await box(cam)).toEqual(b0);
  expect(await calls(page, 'save_scene')).toEqual([]);
  await expect(page.locator('#cadre .guide')).toHaveCount(0);
  // Un nouveau glissement fonctionne.
  const m = await pointer(page, 'mouse');
  await m.down(x, y);
  await m.move(x - 0.1 * f.width, y - 0.1 * f.height);
  await m.up();
  await m.detach();
  expect((await calls(page, 'save_scene')).length).toBe(1);
});

test('supprimer l\'élément pendant son glissement : pas d\'écriture périmée, gestes suivants possibles', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const cam = item(page, 'webcam');
  const f = await box(frame(page));
  const b0 = await box(cam);
  const m = await pointer(page, 'mouse');
  await m.down(b0.x + b0.width / 2, b0.y + b0.height / 2);
  await m.move(b0.x + b0.width / 2 - 0.1 * f.width, b0.y + b0.height / 2);
  await expect(cam).toHaveAttribute('data-leve', 'true');
  await page.keyboard.press('Delete');
  await expect(page.locator('#cadre .item')).toHaveCount(1);
  await m.move(b0.x, b0.y);
  await m.up();
  await m.detach();
  const saves = await calls(page, 'save_scene');
  expect(saves).toHaveLength(1);
  expect((saves[0]!.args.scene as { items: unknown[] }).items).toHaveLength(1);
  await selectItem(page, 'screen');
});

test('un texte modifié est enregistré quand la sélection change, sans Entrée', async ({ page }) => {
  await open(page);
  await selectItem(page, 'text');
  await page.locator('#outil-champ').fill('Nouveau titre');
  // Appui sur un autre élément : le texte en attente part avant le changement de sélection.
  const cd = await box(item(page, 'countdown'));
  await page.mouse.click(cd.x + cd.width / 2, cd.y + cd.height - 6);
  await expect(item(page, 'countdown')).toHaveAttribute('data-selected', 'true');
  await expect.poll(async () => (await calls(page, 'save_scene')).some((c) => (c.args.scene.items as { kind: { text?: string } }[]).some((i) => i.kind.text === 'Nouveau titre'))).toBe(true);
  // Même chose en changeant de scène (le texte est touché près de son bord haut : l'élément sélectionné garde ses poignées).
  const tb = await box(item(page, 'text'));
  await page.mouse.click(tb.x + tb.width / 2, tb.y + 4);
  await expect(item(page, 'text')).toHaveAttribute('data-selected', 'true');
  await page.locator('#outil-champ').fill('Encore un titre');
  await sceneBtn(page, 'Jeu').click();
  await expect.poll(async () => (await calls(page, 'save_scene')).some((c) => c.args.scene.name === 'Démarrage' && (c.args.scene.items as { kind: { text?: string } }[]).some((i) => i.kind.text === 'Encore un titre'))).toBe(true);
  await sceneBtn(page, 'Démarrage').click();
  await expect(item(page, 'text')).toHaveText('Encore un titre');
});

test('petit élément : les huit poignées sortent de l\'élément et son corps reste saisissable', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  const f = await box(frame(page));
  const txt = item(page, 'text');
  const e = await box(txt.locator('.poignee[data-handle="e"]'));
  const m = await pointer(page, 'mouse');
  await m.down(e.x + e.width / 2, e.y + e.height / 2);
  await m.move(e.x + e.width / 2 - 0.72 * f.width, e.y + e.height / 2);
  await m.up();
  const t = (await lastSaved(page)).items.find((i) => i.kind.type === 'Text')!.transform;
  expect(t.w).toBeCloseTo(0.08, 1);
  await expect(txt).toHaveAttribute('data-petit', 'true');
  const b = await box(txt);
  for (const h of await txt.locator('.poignee').all()) {
    const hb = await box(h);
    expect(hb.width).toBeGreaterThanOrEqual(44);
    expect(hb.height).toBeGreaterThanOrEqual(44);
    // Aucune poignée ne recouvre le centre de l'élément.
    const covers = hb.x < b.x + b.width / 2 && hb.x + hb.width > b.x + b.width / 2 && hb.y < b.y + b.height / 2 && hb.y + hb.height > b.y + b.height / 2;
    expect(covers).toBe(false);
  }
  const hit = await page.evaluate(([x, y]) => document.elementFromPoint(x!, y!)?.classList.contains('poignee') ?? null, [b.x + b.width / 2, b.y + b.height / 2]);
  expect(hit).toBe(false);
  // Le corps se déplace.
  await m.down(b.x + b.width / 2, b.y + b.height / 2);
  await m.move(b.x + b.width / 2 + 0.1 * f.width, b.y + b.height / 2 + 0.1 * f.height);
  await m.up();
  await m.detach();
  const t2 = (await lastSaved(page)).items.find((i) => i.kind.type === 'Text')!.transform;
  expect(t2.x).toBeGreaterThan(t.x + 0.05);
  expect(t2.w).toBeCloseTo(t.w, 9);
});

test('désélectionner : Échap n\'importe où, ou toucher le tapis autour du cadre', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  // Un élément plein cadre recouvre tout l'aperçu : on le sélectionne, puis on touche à côté.
  await selectItem(page, 'screen');
  const f = await box(frame(page));
  await page.mouse.click(f.x - 28, f.y + f.height / 2);
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
  await selectItem(page, 'screen');
  await page.keyboard.press('Escape');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
  // Échap depuis un autre contrôle.
  await selectItem(page, 'screen');
  await page.getByLabel('Micro', { exact: true }).focus();
  await page.keyboard.press('Escape');
  await expect(page.locator('#app')).toHaveAttribute('data-mode', 'idle');
});

test('get_status en échec au démarrage : les scènes se chargent, l\'état est rattrapé sans seconde alerte', async ({ page }) => {
  await page.clock.install({ time: T0 });
  await open(page, '?statutEchec=1&scene=Fin&webcam=0');
  await expect(page.getByRole('alert')).toContainText('État indisponible');
  await page.clock.pauseAt(new Date((await page.evaluate(() => Date.now())) + 1000));
  // La barre est construite et les scènes sont sélectionnables.
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  // Le sondage suivant a réussi : scène à l'antenne, webcam absente appliquées, sans nouvelle annonce.
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  await expect(sceneBtn(page, 'Webcam').locator('.avert')).toHaveCount(1);
  await sceneBtn(page, 'Jeu').click();
  await expect(sceneBtn(page, 'Jeu')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).at(-1)!.args).toEqual({ name: 'Jeu' });
  await page.clock.runFor(7000);
  await expect(page.locator('#alerte')).toBeHidden();
  await page.clock.runFor(6000);
  await expect(page.locator('#alerte')).toBeHidden();
  expect((await calls(page, 'get_status')).length).toBeGreaterThan(2);
});

// ---------------------------------------------------------------------------
// Assemblage (tâche 12b) : section iPad, avertissement, premier lancement, erreurs du backend

const PAIRING_URL = 'http://192.168.1.20:7878/?t=0123456789abcdef0123456789abcdef';

type MockHandle = { __mock: Record<string, (...a: unknown[]) => unknown> };

const reglagesBouton = (page: Page) => page.getByRole('button', { name: 'Paramètres', exact: true });

test('Paramètres : le panneau porte le jumelage iPad : encoche, adresse sélectionnable, code QR, un seul bouton de copie', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await open(page);
  const bouton = reglagesBouton(page);
  const notch = bouton.locator('.encoche');
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#reglages-panneau')).toBeHidden();
  expect(await notch.evaluate((e) => getComputedStyle(e).rotate)).toMatch(/^(none|0deg)$/);
  // Chargé à la demande : rien n'est demandé tant que le panneau est fermé.
  expect(await calls(page, 'chat_pairing')).toHaveLength(0);
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  await settled(bouton);
  expect(await notch.evaluate((e) => getComputedStyle(e).rotate)).toBe('180deg');
  expect(await calls(page, 'chat_pairing')).toHaveLength(1);

  const url = page.locator('#ipad-url');
  await expect(url).toHaveText(PAIRING_URL);
  expect(await url.evaluate((e) => getComputedStyle(e).userSelect)).toBe('all');
  const qr = page.locator('#ipad-qr');
  await expect(qr).toBeVisible();
  await expect(qr).toHaveAttribute('alt', /Code QR/);
  expect(await qr.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0)).toBe(true);
  expect((await qr.getAttribute('src'))!.startsWith('data:image/svg+xml')).toBe(true);
  // Dans le bloc iPad : un seul bouton, copier l'adresse.
  await expect(page.locator('.reglage-ipad button')).toHaveCount(1);
  await audit44(page, 'panneau Paramètres ouvert');

  await page.getByRole('button', { name: 'Copier l\'adresse' }).click();
  await expect(page.locator('#ipad-etat')).toHaveText('Adresse copiée.');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(PAIRING_URL);

  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#reglages-panneau')).toBeHidden();
  await bouton.click();
  expect(await calls(page, 'chat_pairing')).toHaveLength(2);
});

test('Paramètres : un seul bouton, dans la barre du haut à gauche de Direct, plus de bouton iPad ni Statistiques', async ({ page }) => {
  await open(page);
  await expect(reglagesBouton(page)).toHaveCount(1);
  await expect(page.locator('#ipad-bouton')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'iPad', exact: true })).toHaveCount(0);
  await expect(page.getByRole('button', { name: /Statistiques/ })).toHaveCount(0);
  await expect(page.locator('.entete #reglages-bouton')).toHaveCount(1);
  await expect(page.locator('#reglages-bouton .encoche')).toHaveCount(1);
  const place = async () => {
    const b = await docBox(reglagesBouton(page));
    const d = await docBox(direct(page));
    const h = await docBox(page.locator('.entete'));
    return { b, d, h };
  };
  // Même place, en haut à gauche de Direct, au repos, en édition et en direct, tant que la barre tient sur une ligne.
  for (const largeur of [1440, 1024]) {
    await page.setViewportSize({ width: largeur, height: 900 });
    const rest = await place();
    expect(rest.b.x + rest.b.width, `${largeur} : à gauche de Direct`).toBeLessThanOrEqual(rest.d.x + 1);
    expect(Math.abs(rest.b.y + rest.b.height / 2 - (rest.d.y + rest.d.height / 2)), `${largeur} : même ligne`).toBeLessThanOrEqual(2);
    expect(rest.b.y + rest.b.height).toBeLessThanOrEqual(rest.h.y + rest.h.height + 1);
    const durees = await docBox(page.locator('#duree'));
    expect(durees.x + durees.width, `${largeur} : après la durée`).toBeLessThanOrEqual(rest.b.x + 1);
  }
  await page.setViewportSize({ width: 1440, height: 900 });
  const rest = await docBox(reglagesBouton(page));
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  expect(await docBox(reglagesBouton(page))).toEqual(rest);
  await page.keyboard.press('Escape');
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  expect(await docBox(reglagesBouton(page))).toEqual(rest);
  // Fenêtre étroite (iPad portrait, iPhone) : toujours dans la barre du haut, sur sa seconde ligne, à gauche de la durée.
  for (const largeur of [820, 390]) {
    await page.setViewportSize({ width: largeur, height: 900 });
    const etroit = await place();
    const durees = await docBox(page.locator('#duree'));
    expect(etroit.b.y, `${largeur} : sous Direct`).toBeGreaterThanOrEqual(etroit.d.y + etroit.d.height - 1);
    expect(etroit.b.y + etroit.b.height, `${largeur} : dans la barre`).toBeLessThanOrEqual(etroit.h.y + etroit.h.height + 1);
    expect(etroit.b.x).toBeGreaterThanOrEqual(0);
    expect(etroit.b.x + etroit.b.width).toBeLessThanOrEqual(largeur);
    expect(etroit.b.x + etroit.b.width, `${largeur} : à gauche de la durée`).toBeLessThanOrEqual(durees.x + 1);
  }
});

test('Paramètres : le panneau regroupe Caméra, Micro, Couper le micro en Pause et iPad ; Échap le ferme et rend le focus au bouton', async ({ page }) => {
  await open(page);
  const bouton = reglagesBouton(page);
  await bouton.click();
  const panneau = page.locator('#reglages-panneau');
  await expect(panneau).toBeVisible();
  await expect(panneau).toHaveClass(/popover/);
  expect(await panneau.evaluate((e) => getComputedStyle(e, '::before').clipPath)).toContain('polygon');
  for (const sel of ['#camera-bouton', '#micro-bouton', '#pause-muet', '#ipad-qr', '#ipad-url', '#ipad-copier']) {
    await expect(panneau.locator(sel), sel).toBeVisible();
  }
  await expect(panneau.getByText('Caméra', { exact: true })).toBeVisible();
  await expect(panneau.getByText('Micro', { exact: true })).toBeVisible();
  await expect(panneau.getByText('Couper le micro', { exact: true })).toBeVisible();
  await expect(panneau.getByText('iPad', { exact: true })).toBeVisible();
  // Le panneau tient dans la fenêtre.
  const b = await box(panneau);
  const vp = page.viewportSize()!;
  expect(b.x).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width).toBeLessThanOrEqual(vp.width + 1);
  expect(b.y + b.height).toBeLessThanOrEqual(vp.height + 1);
  // Ouvrir le choix de la caméra ne ferme pas le panneau ; Échap ferme d'abord le choix, puis le panneau.
  await settled(bouton);
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-parametres.png` });
  await page.locator('#camera-bouton').click();
  await expect(page.locator('#camera-menu')).toBeVisible();
  await expect(page.locator('#camera-menu')).toContainText('Automatique');
  const cm = await box(page.locator('#camera-menu'));
  expect(cm.y).toBeGreaterThanOrEqual(0);
  expect(cm.x).toBeGreaterThanOrEqual(0);
  expect(cm.x + cm.width).toBeLessThanOrEqual(vp.width + 1);
  await expect(panneau).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#camera-menu')).toBeHidden();
  await expect(panneau).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(panneau).toBeHidden();
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(bouton).toBeFocused();
  // Un clic en dehors le ferme aussi.
  await bouton.click();
  await expect(panneau).toBeVisible();
  await page.locator('.titre').click();
  await expect(panneau).toBeHidden();
});

test('Paramètres : le panneau ouvert masque la vidéo native qu\'il recouvre, puis la rétablit', async ({ page }) => {
  await open(page);
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
  await reglagesBouton(page).click();
  const p = await box(page.locator('#reglages-panneau'));
  const v = await box(page.locator('#resultat-cadre'));
  const recouvre = p.x < v.x + v.width && p.x + p.width > v.x && p.y < v.y + v.height && p.y + p.height > v.y;
  if (recouvre) await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(false);
  await page.keyboard.press('Escape');
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
});

test('la section iPad sans connexion Twitch annonce l\'erreur du backend en français, sans adresse ni code QR', async ({ page }) => {
  await open(page, '?ipad=erreur');
  await reglagesBouton(page).click();
  await expect(page.locator('#ipad-etat')).toContainText('Connexion à Twitch nécessaire');
  await expect(page.locator('#ipad-etat')).toContainText('Fermez puis rouvrez ce panneau pour réessayer.');
  await expect(page.locator('#ipad-detail')).toBeHidden();
  await expect(page.locator('#ipad-qr')).toBeHidden();
});

test('le code QR hostile n\'exécute rien : ni script, ni attribut on*, ni ressource distante', async ({ page }) => {
  const requested: string[] = [];
  page.on('request', (r) => {
    if (/evil\.example/.test(r.url())) requested.push(r.url());
  });
  await open(page);
  await page.evaluate(() => {
    const m = (window as unknown as MockHandle).__mock;
    m.chatPairing = async () => ({
      url: 'http://192.168.1.20:7878/?t=abc',
      qrSvg:
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="60" height="60" viewBox="0 0 60 60" onload="window.__pwned=1">' +
        '<script>window.__pwned=2</script>' +
        '<path d="M0 0h60v60H0z" fill="#fff" onclick="window.__pwned=3" style="background:url(http://evil.example/s.png)"/>' +
        '<path d="M6 6h18v18H6z" fill="#000" onmouseover="window.__pwned=4"/>' +
        '<image href="http://evil.example/i.png" width="10" height="10"/>' +
        '<a xlink:href="javascript:window.__pwned=5"><rect width="5" height="5" fill="url(http://evil.example/p)"/></a>' +
        '<foreignObject width="60" height="60"><div xmlns="http://www.w3.org/1999/xhtml"><img src="x" onerror="window.__pwned=6"/></div></foreignObject>' +
        '</svg>',
    });
  });
  await reglagesBouton(page).click();
  const qr = page.locator('#ipad-qr');
  await expect(qr).toBeVisible();
  expect(await qr.evaluate((i: HTMLImageElement) => i.complete && i.naturalWidth > 0)).toBe(true);
  const src = decodeURIComponent((await qr.getAttribute('src'))!);
  for (const bad of ['script', 'onload', 'onclick', 'onmouseover', 'onerror', 'foreignObject', '<image', 'evil.example', 'javascript', 'href', '<a ', 'style']) {
    expect(src, bad).not.toContain(bad);
  }
  expect(src).toContain('<path');
  // Rien dans la page elle-même : aucun script, aucun <svg> inséré dans le document.
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
  // Les attributs on* sont retirés avant l'analyse ; si l'un d'eux échappait, la CSP (script-src-attr) le bloquerait
  // et le signalerait. Aucun autre rapport n'est admis.
  const reports = await page.evaluate(() => {
    const w = window as unknown as { __csp?: string[] };
    const r = w.__csp ?? [];
    w.__csp = [];
    return r;
  });
  expect(reports.every((r) => r === 'script-src-attr inline')).toBe(true);
  expect(await page.locator('#ipad-panneau svg').count()).toBe(0);
  expect(await page.locator('#ipad-panneau script').count()).toBe(0);
  await page.waitForTimeout(300);
  expect(requested).toEqual([]);
});

test('un code QR qui n\'est pas un SVG, ou trop gros, est écarté : l\'adresse reste utilisable', async ({ page }) => {
  await open(page);
  for (const qrSvg of [
    '<div onclick="window.__pwned=1">pas un svg</div>',
    '<svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0"></svg',
    '<!DOCTYPE svg [<!ENTITY a "bbbb">]><svg xmlns="http://www.w3.org/2000/svg"><path d="M0 0h1v1H0z"/></svg>',
    '<svg xmlns="http://www.w3.org/1999/xhtml"></svg>',
    `<svg xmlns="http://www.w3.org/2000/svg">${'<path d="M0 0h1v1H0z"/>'.repeat(10_000)}</svg>`,
    '',
  ]) {
    await page.evaluate((svg) => {
      (window as unknown as MockHandle).__mock.chatPairing = async () => ({ url: 'http://192.168.1.20:7878/?t=abc', qrSvg: svg });
    }, qrSvg);
    await reglagesBouton(page).click();
    await expect(page.locator('#ipad-url')).toHaveText('http://192.168.1.20:7878/?t=abc');
    await expect(page.locator('#ipad-qr')).toBeHidden();
    await expect(page.locator('#ipad-etat')).toContainText('code QR');
    await reglagesBouton(page).click();
  }
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
});

test('une adresse de jumelage qui n\'est pas http est refusée', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    (window as unknown as MockHandle).__mock.chatPairing = async () => ({ url: 'javascript:alert(1)', qrSvg: '' });
  });
  await reglagesBouton(page).click();
  await expect(page.locator('#ipad-etat')).toHaveText('Le tchat a renvoyé une adresse inattendue.');
  await expect(page.locator('#ipad-detail')).toBeHidden();
});

test('un texte du backend contenant du HTML reste du texte (adresse, avertissement, erreur)', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    const m = (window as unknown as MockHandle).__mock;
    m.chatPairing = async () => ({ url: 'http://192.168.1.20:7878/?t=<img src=x onerror=window.__pwned=1>', qrSvg: '' });
    m.getStatus = async () => ({ streaming: false, webcamPresent: true, loggedIn: true, currentScene: 'Démarrage', warning: '<img src=x onerror=window.__pwned=2>' });
  });
  await reglagesBouton(page).click();
  await expect(page.locator('#ipad-url')).toContainText('<img src=x');
  await expect(page.locator('#avis-texte')).toContainText('<img src=x', { timeout: 5000 });
  expect(await page.locator('#ipad-panneau img[src="x"], #avis img').count()).toBe(0);
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
});

test('l\'avertissement du backend est un bandeau sobre, fermé par un seul bouton, sans revenir tant qu\'il ne change pas', async ({ page }) => {
  await open(page, '?avertissement=1');
  const avis = page.locator('#avis');
  await expect(avis).toBeVisible();
  await expect(avis).toHaveAttribute('role', 'status');
  await expect(page.locator('#avis-texte')).toHaveText('Version de développement : le moteur est simulé, rien n\'est diffusé.');
  await expect(avis.locator('button')).toHaveCount(1);
  const bouton = page.getByRole('button', { name: 'Masquer' });
  expect((await hit(bouton)).height).toBeGreaterThanOrEqual(44);
  await audit44(page, 'avertissement');
  await bouton.click();
  await expect(avis).toBeHidden();
  // Les sondages suivants (toutes les 2 s) ne le ramènent pas.
  const n = (await calls(page, 'get_status')).length;
  await expect.poll(async () => (await calls(page, 'get_status')).length, { timeout: 8000 }).toBeGreaterThan(n + 1);
  await expect(avis).toBeHidden();
  // Un texte différent le montre de nouveau.
  await page.evaluate(() => {
    (window as unknown as MockHandle).__mock.getStatus = async () => ({ streaming: false, webcamPresent: true, loggedIn: true, currentScene: 'Démarrage', warning: 'Autre avertissement.' });
  });
  await expect(avis).toBeVisible({ timeout: 5000 });
  await expect(page.locator('#avis-texte')).toHaveText('Autre avertissement.');
});

test('sans avertissement, aucun bandeau', async ({ page }) => {
  await open(page);
  await expect(page.locator('#avis')).toBeHidden();
});

test('premier lancement : deux champs et un bouton, rien n\'est demandé au backend avant l\'enregistrement', async ({ page }) => {
  await page.goto('/?config=0');
  const section = page.locator('#config');
  await expect(section).toBeVisible();
  await expect(section.getByRole('heading', { name: 'Première configuration' })).toBeVisible();
  await expect(section.locator('input')).toHaveCount(2);
  await expect(section.locator('button:visible')).toHaveCount(1);
  await expect(page.getByLabel('Identifiant client Twitch')).toBeFocused();
  await expect(page.locator('#regie')).toBeHidden();
  await expect(direct(page)).toBeHidden();
  await audit44(page, 'premier lancement');
  const sent = (await calls(page)).map((c) => c.cmd);
  expect(sent).toEqual(['get_config']);

  // Champ vide : l'erreur du backend s'affiche dans le formulaire, qui reste ouvert.
  await page.getByRole('button', { name: 'Enregistrer et continuer' }).click();
  await expect(page.locator('#config-erreur')).toHaveText('L\'identifiant client Twitch est obligatoire.');
  await expect(section).toBeVisible();
  await page.getByLabel('Identifiant client Twitch').fill('  abc123XYZ ');
  await page.getByRole('button', { name: 'Enregistrer et continuer' }).click();
  await expect(page.locator('#config-erreur')).toHaveText('Le nom de la chaîne Twitch est obligatoire.');
  await page.getByLabel('Nom de la chaîne').fill('MonCanal');
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-premier-lancement.png` });
  // Entrée valide le formulaire.
  await page.getByLabel('Nom de la chaîne').press('Enter');
  await expect(section).toBeHidden();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await expect(page.locator('#regie')).toBeVisible();
  await expect(direct(page)).toBeVisible();
  const order = (await calls(page)).map((c) => c.cmd);
  expect(order.indexOf('set_config')).toBeGreaterThan(order.indexOf('get_config'));
  expect(order.indexOf('list_scenes')).toBeGreaterThan(order.indexOf('set_config'));
  expect(order.indexOf('get_volume')).toBeGreaterThan(order.indexOf('set_config'));
  const set = (await calls(page, 'set_config'))[2]!;
  expect(set.args).toEqual({ clientId: 'abc123XYZ', channelLogin: 'MonCanal' });
});

test('menu Twitch : modifier l\'identifiant, changement d\'identifiant coupe la connexion, même identifiant la garde', async ({ page }) => {
  await open(page);
  const etat = page.locator('#twitch-etat');
  await expect(etat).toHaveText('Session Stream');
  await etat.click();
  const menu = page.locator('#twitch-menu');
  await expect(menu).toBeVisible();
  // « Nouveau profil » et « Modifier l'identifiant », le crayon et le menu du profil actif, et le choix de sa catégorie.
  await expect(menu.getByRole('button')).toHaveCount(5);
  await menu.getByRole('button', { name: 'Modifier l\'identifiant' }).click();
  const section = page.locator('#config');
  await expect(section.getByRole('heading', { name: 'Modifier l\'identifiant' })).toBeVisible();
  await expect(page.getByLabel('Identifiant client Twitch')).toHaveValue('abc123');
  await expect(page.getByLabel('Nom de la chaîne')).toHaveValue('moncanal');
  await expect(page.locator('#config-annuler')).toBeVisible();
  await expect(direct(page)).toBeHidden();

  // Annuler : rien n'est envoyé, l'écran principal revient.
  await page.locator('#config-annuler').click();
  await expect(section).toBeHidden();
  await expect(direct(page)).toBeVisible();
  expect((await calls(page, 'update_config')).length).toBe(0);

  // Même identifiant, autre chaîne : enregistré, la connexion est gardée.
  await etat.click();
  await page.locator('#modifier-id').click();
  await page.getByLabel('Nom de la chaîne').fill('AutreCanal');
  await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
  await expect(section).toBeHidden();
  expect((await calls(page, 'update_config')).at(-1)!.args).toEqual({ clientId: 'abc123', channelLogin: 'AutreCanal' });
  await expect(etat).toBeVisible();
  await expect(page.locator('#connexion-bouton')).toBeHidden();

  // Autre identifiant : la connexion est coupée, le bouton de connexion revient.
  await etat.click();
  await page.locator('#modifier-id').click();
  await page.getByLabel('Identifiant client Twitch').fill('  nouveau789 ');
  await page.getByLabel('Identifiant client Twitch').press('Enter');
  await expect(section).toBeHidden();
  expect((await calls(page, 'update_config')).at(-1)!.args).toEqual({ clientId: 'nouveau789', channelLogin: 'autrecanal' });
  await expect(page.locator('#connexion-bouton')).toBeVisible({ timeout: 10_000 });
  await expect(etat).toBeHidden();
  // L'entrée reste disponible depuis le panneau de connexion, et le formulaire reprend les valeurs enregistrées.
  await page.locator('#connexion-bouton').click();
  await page.locator('#modifier-id-connexion').click();
  await expect(page.getByLabel('Identifiant client Twitch')).toHaveValue('nouveau789');
  await expect(page.getByLabel('Nom de la chaîne')).toHaveValue('autrecanal');
  await audit44(page, 'modifier l\'identifiant');
});

test('modifier l\'identifiant pendant un direct : refusé, le message reste dans le formulaire', async ({ page }) => {
  await open(page);
  await direct(page).click();
  await expect(page.locator('#direct-texte')).toHaveText('Arrêter le direct');
  await page.locator('#twitch-etat').click();
  await page.locator('#modifier-id').click();
  await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
  await expect(page.locator('#config-erreur')).toHaveText('Arrêtez le direct avant de modifier l\'identifiant ou la chaîne.');
  await expect(page.locator('#config')).toBeVisible();
});

test('déjà configuré : le formulaire n\'apparaît pas et les scènes se chargent tout de suite', async ({ page }) => {
  await open(page);
  await expect(page.locator('#config')).toBeHidden();
  expect((await calls(page, 'set_config')).length).toBe(0);
  expect((await calls(page, 'get_config')).length).toBe(1);
});

test('un avertissement de configuration (fichier illisible) s\'affiche dans le formulaire', async ({ page }) => {
  await page.goto('/?config=0&configavert=1');
  await expect(page.locator('#config')).toBeVisible();
  await expect(page.locator('#config-erreur')).toBeVisible();
  await expect(page.locator('#config-erreur')).toContainText('illisible');
});

test('un refus apply_scene du backend (objet { code, message } de Tauri) est annoncé en français et la scène à l\'antenne est reprise', async ({ page }) => {
  await open(page);
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  await page.evaluate(() => {
    const m = (window as unknown as MockHandle).__mock;
    // Rejet brut, tel que Tauri le rend : un objet, pas une Error.
    m.applyScene = () => Promise.reject({ code: 'webcam_absente', message: 'Aucune webcam n\'est disponible : branchez la caméra ou choisissez une scène sans webcam.' });
  });
  await sceneBtn(page, 'Webcam').click();
  await expect(page.getByRole('alert').filter({ hasText: 'Aucune webcam' })).toBeVisible();
  await expect(page.locator('#alerte')).not.toContainText('object');
  // Le backend n'a pas changé de scène : l'interface revient sur celle qui est à l'antenne.
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  await expect(sceneBtn(page, 'Webcam')).toHaveAttribute('aria-pressed', 'false');
  await expect(item(page, 'countdown')).toBeVisible();
});

test('un rejet en objet sans message donne un texte lisible, jamais [object Object]', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    (window as unknown as MockHandle).__mock.startStream = () => Promise.reject({ code: 'twitch' });
  });
  await direct(page).click();
  await expect(page.locator('#alerte')).toHaveText('Une erreur est survenue');
});

test('captures de l\'assemblage @paysage', async ({ page }, info) => {
  mkdirSync(shots, { recursive: true });
  const tag = info.project.name;
  await open(page, '?avertissement=1');
  await expect(page.locator('#avis')).toBeVisible();
  await reglagesBouton(page).click();
  await expect(page.locator('#ipad-qr')).toBeVisible();
  await settled(reglagesBouton(page));
  await page.screenshot({ path: `${shots}/${tag}-ipad-avertissement.png` });
});

test('set_config sans réponse après 15 s : la configuration est relue et l\'application continue si elle est enregistrée', async ({ page }) => {
  await page.clock.install({ time: T0 });
  await page.goto('/?config=0');
  await expect(page.locator('#config')).toBeVisible();
  await page.clock.pauseAt(new Date(T0.getTime() + 60_000));
  // L'enregistrement a bien lieu, mais la réponse ne revient jamais.
  await page.evaluate(() => {
    const m = (window as unknown as { __mock: { setConfig: (a: string, b: string) => Promise<void> } }).__mock;
    const orig = m.setConfig.bind(m);
    m.setConfig = async (a, b) => {
      await orig(a, b);
      return new Promise<void>(() => undefined);
    };
  });
  await page.getByLabel('Identifiant client Twitch').fill('abc123');
  await page.getByLabel('Nom de la chaîne').fill('moncanal');
  await page.getByRole('button', { name: 'Enregistrer et continuer' }).click();
  await expect(page.locator('#config-valider')).toHaveAttribute('aria-busy', 'true');
  await page.clock.runFor(15_100);
  await expect(page.locator('#config')).toBeHidden();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  const order = (await calls(page)).map((c) => c.cmd);
  expect(order.filter((c) => c === 'set_config')).toHaveLength(1);
  expect(order.lastIndexOf('get_config')).toBeGreaterThan(order.indexOf('set_config'));
});

test('set_config sans réponse et toujours non configuré : l\'erreur est affichée, le formulaire reste ouvert', async ({ page }) => {
  await page.clock.install({ time: T0 });
  await page.goto('/?config=0');
  await expect(page.locator('#config')).toBeVisible();
  await page.clock.pauseAt(new Date(T0.getTime() + 60_000));
  await page.evaluate(() => {
    (window as unknown as { __mock: { setConfig: () => Promise<void> } }).__mock.setConfig = () => new Promise<void>(() => undefined);
  });
  await page.getByLabel('Identifiant client Twitch').fill('abc123');
  await page.getByLabel('Nom de la chaîne').fill('moncanal');
  await page.getByRole('button', { name: 'Enregistrer et continuer' }).click();
  await page.clock.runFor(15_100);
  await expect(page.locator('#config-erreur')).toContainText('trop de temps');
  await expect(page.locator('#config')).toBeVisible();
  await expect(page.locator('#config-valider')).not.toHaveAttribute('aria-busy', 'true');
});

// ---- fermeture pendant le direct

const requestClose = (page: Page) =>
  page.evaluate(() => (window as unknown as { __mock: { requestClose: () => void } }).__mock.requestClose());

test('fermer pendant le direct : confirmation armée 600 ms, Rester la ferme sans rien arrêter', async ({ page }) => {
  await openFrozen(page);
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await requestClose(page);
  const dialog = page.getByRole('alertdialog');
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText('Le direct est en cours. Arrêter le direct et quitter ?');
  const confirmer = page.getByRole('button', { name: 'Arrêter et quitter' });
  const rester = page.getByRole('button', { name: 'Rester' });
  await expect(rester).toBeFocused();
  // Délai d'armement : un appui immédiat est ignoré.
  await expect(confirmer).toHaveAttribute('aria-disabled', 'true');
  await confirmer.click({ force: true });
  expect((await calls(page, 'stop_stream')).length).toBe(0);
  expect((await calls(page, 'quit_after_stop')).length).toBe(0);
  await rester.click();
  await expect(dialog).toBeHidden();
  expect((await calls(page, 'stop_stream')).length).toBe(0);
  expect((await calls(page, 'quit_after_stop')).length).toBe(0);
  await expect(direct(page)).toHaveText('Arrêter le direct');
});

test('fermer pendant le direct : après 600 ms, Arrêter et quitter arrête puis quitte, dans cet ordre', async ({ page }) => {
  await openFrozen(page);
  await direct(page).click();
  await requestClose(page);
  const confirmer = page.getByRole('button', { name: 'Arrêter et quitter' });
  await page.clock.runFor(700);
  await expect(confirmer).not.toHaveAttribute('aria-disabled', 'true');
  await audit44(page, 'fermeture pendant le direct');
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-fermeture-direct.png` });
  await confirmer.click();
  await expect.poll(async () => (await calls(page, 'quit_after_stop')).length).toBe(1);
  const order = (await calls(page)).map((c) => c.cmd);
  expect(order.indexOf('stop_stream')).toBeGreaterThan(order.indexOf('start_stream'));
  expect(order.indexOf('quit_after_stop')).toBeGreaterThan(order.indexOf('stop_stream'));
});

test('la confirmation de fermeture s\'annule seule après 8 s', async ({ page }) => {
  await openFrozen(page);
  await direct(page).click();
  await requestClose(page);
  await expect(page.getByRole('alertdialog')).toBeVisible();
  await page.clock.runFor(8_100);
  await expect(page.getByRole('alertdialog')).toBeHidden();
  expect((await calls(page, 'quit_after_stop')).length).toBe(0);
});

// ---------------------------------------------------------------------------
// Passe de design 1 : menu Ajouter, en-tête iPhone, poignées tactiles

async function insideViewport(page: Page, l: Locator, label: string): Promise<void> {
  const b = await box(l);
  const vp = page.viewportSize()!;
  expect(b.x, `${label} : bord gauche`).toBeGreaterThanOrEqual(0);
  expect(b.y, `${label} : bord haut`).toBeGreaterThanOrEqual(0);
  expect(b.x + b.width, `${label} : bord droit`).toBeLessThanOrEqual(vp.width);
  expect(b.y + b.height, `${label} : bord bas`).toBeLessThanOrEqual(vp.height);
}

test('menu de pastille : encoche, panneau entièrement dans la fenêtre, entrées cliquables, curseurs libres', async ({ page }) => {
  await open(page);
  const bouton = page.locator('#transition-bouton');
  await bouton.click();
  const menu = page.locator('#transition-menu');
  await expect(menu).toBeVisible();
  await settled(bouton);
  await insideViewport(page, menu, 'menu de la transition');
  // Encoche : triangle porté par le panneau, ancré au bouton.
  const notch = await menu.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { content: b.content, clip: b.clipPath, w: parseFloat(b.width), h: parseFloat(b.height) };
  });
  expect(notch.content).not.toBe('none');
  expect(notch.clip).toContain('polygon');
  expect(notch.w).toBeGreaterThan(0);
  expect(notch.h).toBeGreaterThan(0);
  // Le panneau s'ouvre sous le bouton (sur lui s'il manque de place), encoche vers le bouton, et ne recouvre ni le Résultat ni la console.
  const m = await docBox(menu);
  const bb = await docBox(bouton);
  const sens = await menu.getAttribute('data-sens');
  if (sens === 'bas') expect(m.y).toBeGreaterThanOrEqual(bb.y + bb.height);
  else expect(m.y + m.height).toBeLessThanOrEqual(bb.y);
  for (const autre of ['#resultat-cadre', '#vol-mic']) {
    const o = await docBox(page.locator(autre));
    const overlap = m.x < o.x + o.width && o.x < m.x + m.width && m.y < o.y + o.height && o.y < m.y + m.height;
    expect(overlap, `le panneau recouvre ${autre}`).toBe(false);
  }
  const pos = await menu.evaluate((e) => ({ top: parseFloat(getComputedStyle(e, '::before').top), bottom: parseFloat(getComputedStyle(e, '::before').bottom) }));
  if (sens === 'bas') expect(pos.top).toBeLessThan(0);
  else expect(pos.bottom).toBeLessThan(0);
  // Entrées entièrement visibles (texte non coupé) et cliquables.
  const entrees = menu.locator('.btn:visible');
  await expect(entrees).toHaveCount(11); // Aucune, Tuiles, Briques, Faisceau, Glissement, Rubans, Vent de sable, Éclat de soleil, Éclipse, Mirage, Arcade Remix
  for (const e of await entrees.all()) {
    await insideViewport(page, e, 'entrée du menu');
    const fits = await e.evaluate((el) => el.scrollWidth <= el.clientWidth + 1);
    expect(fits, 'texte coupé').toBe(true);
    expect((await hit(e)).height).toBeGreaterThanOrEqual(44);
  }
  // Capture avec le menu ouvert, avant d'ajouter quoi que ce soit.
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-menu-pastille-encoche.png` });
  await ajouterCalque(page, 'chrono');
  await expect(page.locator('#cadre .item[data-kind="countdown"]')).toHaveCount(2);
});

test('en-tête iPhone : titre, état Twitch et direct sur une ligne, direct à la même place dans tous les modes', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  const titre = await box(page.locator('.titre'));
  const twitch = await box(page.locator('#twitch-etat'));
  const d = await box(direct(page));
  // Une seule ligne : mêmes centres verticaux, ordre titre, état, direct.
  for (const b of [titre, twitch]) expect(Math.abs(b.y + b.height / 2 - (d.y + d.height / 2))).toBeLessThanOrEqual(2);
  expect(titre.x + titre.width).toBeLessThanOrEqual(twitch.x + 1);
  expect(twitch.x + twitch.width).toBeLessThanOrEqual(d.x + 1);
  expect(titre.height).toBeLessThan(40);
  expect(d.x + d.width).toBeLessThanOrEqual(390);
  expect(d.width).toBeLessThan(250);
  // Mêmes bords droit et haut que sur PC et iPad : le bouton ferme la ligne à droite.
  expect(Math.round(390 - (d.x + d.width))).toBe(12);
  // L'état Twitch se réduit à une pastille et son encoche (texte masqué) : il ouvre le menu du compte.
  expect(twitch.width).toBeLessThanOrEqual(64);
  await expect(page.locator('#connexion-bouton')).toBeHidden();

  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  expect(await box(direct(page))).toEqual(d);
  await direct(page).click();
  expect(await box(direct(page))).toEqual(d);
  await direct(page).click();
  await expect(direct(page)).toHaveAttribute('data-etat', 'arme');
  expect(await box(direct(page))).toEqual(d);
  expect(await box(page.locator('.titre'))).toEqual(titre);
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/iphone-entete.png`, clip: { x: 0, y: 0, width: 390, height: 140 } });
});

test('en-tête iPhone non connecté : le bouton de connexion garde la place de l\'état, sur la même ligne', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, '?login=0');
  const c = await box(page.locator('#connexion-bouton'));
  const d = await box(direct(page));
  expect(Math.abs(c.y + c.height / 2 - (d.y + d.height / 2))).toBeLessThanOrEqual(2);
  expect(c.x + c.width).toBeLessThanOrEqual(d.x + 1);
  expect(c.width).toBeGreaterThanOrEqual(44);
  expect(c.width).toBeLessThanOrEqual(80);
  const ov = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov).toBeLessThanOrEqual(0);
  await expect(page.getByRole('button', { name: 'Se connecter à Twitch' })).toBeVisible();
});

test('poignées iPhone : petit élément, quatre coins seuls à égale distance, zone de toucher de 44 px dans l\'aperçu', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  const cam = item(page, 'webcam');
  await expect(cam).toHaveAttribute('data-petit', 'true');
  const hs = cam.locator('.poignee');
  await expect(hs).toHaveCount(8);
  const zone = await box(page.locator('#scene-zone'));
  const body = await box(cam);
  const dist: Record<string, number[]> = {};
  for (const h of await hs.all()) {
    const name = (await h.getAttribute('data-handle'))!;
    if (name.length === 1) {
      await expect(h, `${name} : poignée de milieu masquée`).toBeHidden();
      continue;
    }
    await expect(h).toBeVisible();
    const b = await box(h);
    const touch = await h.evaluate((e) => {
      const s = getComputedStyle(e, '::before');
      return { w: parseFloat(s.width), h: parseFloat(s.height) };
    });
    expect(touch.w, `${name} : zone de toucher`).toBeGreaterThanOrEqual(43.9);
    expect(touch.h, `${name} : zone de toucher`).toBeGreaterThanOrEqual(43.9);
    expect(b.width).toBeLessThanOrEqual(32.1);
    const cx = b.x + b.width / 2;
    const cy = b.y + b.height / 2;
    expect(cx - 22, `${name} : bord gauche`).toBeGreaterThanOrEqual(Math.max(0, zone.x) - 0.5);
    expect(cy - 22, `${name} : bord haut`).toBeGreaterThanOrEqual(zone.y - 0.5);
    expect(cx + 22, `${name} : bord droit`).toBeLessThanOrEqual(Math.min(390, zone.x + zone.width) + 0.5);
    expect(cy + 22, `${name} : bord bas`).toBeLessThanOrEqual(zone.y + zone.height + 0.5);
    // Distance du centre de la poignée au coin de l'élément, en valeur absolue sur chaque axe.
    const cornerX = name.endsWith('e') ? body.x + body.width : body.x;
    const cornerY = name.startsWith('s') ? body.y + body.height : body.y;
    dist[name] = [Math.round(Math.abs(cx - cornerX)), Math.round(Math.abs(cy - cornerY))];
  }
  expect(Object.keys(dist).sort()).toEqual(['ne', 'nw', 'se', 'sw']);
  const all = Object.values(dist);
  for (const d of all) expect(d).toEqual(all[0]);
  // Le corps de l'élément n'est recouvert par aucune poignée : le déplacement reste possible.
  const hit = await page.evaluate(([x, y]) => (document.elementFromPoint(x!, y!) as HTMLElement | null)?.closest('.item')?.getAttribute('data-kind'), [body.x + body.width / 2, body.y + body.height / 2]);
  expect(hit).toBe('webcam');
});

test('ligne dépliée : le réglage et Supprimer tiennent dans la ligne à 390 px, sans débordement', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await selectItem(page, 'webcam');
  // Le Plan n'a plus de menu Ajouter dans son en-tête ; Miroir et Supprimer sont dans la ligne dépliée, sous son nom (les curseurs d'Image sont dans le volet de droite).
  await expect(page.locator('#vue-plan .vue-entete button')).toHaveCount(0);
  const ligne = page.locator('#calques > li[data-ouvert="true"]');
  const l = await docBox(ligne);
  const nom = await docBox(ligne.locator('.calque-ligne'));
  const supprimer = await docBox(page.locator('#outil-supprimer'));
  const miroir = await docBox(page.locator('#outil-miroir'));
  const cy = (b: Box) => b.y + b.height / 2;
  expect(supprimer.y).toBeGreaterThanOrEqual(nom.y + nom.height - 1);
  // Les commandes passent à la ligne si besoin, toutes dans la ligne dépliée (Monter et Descendre sont supprimés : la poignée suffit).
  for (const b of [miroir, supprimer]) {
    expect(b.x).toBeGreaterThanOrEqual(l.x - 1);
    expect(b.x + b.width).toBeLessThanOrEqual(l.x + l.width + 1);
    expect(b.y + b.height).toBeLessThanOrEqual(l.y + l.height + 1);
  }
  expect(supprimer.x + supprimer.width).toBeLessThanOrEqual(l.x + l.width);
  expect(supprimer.x + supprimer.width).toBeLessThanOrEqual(390);
  const ov = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov).toBeLessThanOrEqual(0);
  // Un élément texte ajoute son champ : tout reste dans la ligne et dans la fenêtre.
  await ajouterCalque(page, 'texte');
  const champ = await docBox(page.locator('#outil-champ'));
  const supprimer2 = await docBox(page.locator('#outil-supprimer'));
  expect(champ.width).toBeGreaterThan(40);
  const ov2 = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov2).toBeLessThanOrEqual(0);
  expect(supprimer2.x + supprimer2.width).toBeLessThanOrEqual(390);
  expect(champ.x + champ.width).toBeLessThanOrEqual(390);
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/iphone-rangee-outils.png` });
});

test('l\'encoche du panneau de connexion Twitch existe, alignée sur le bord droit du bouton', async ({ page }) => {
  await open(page, '?login=0');
  const bouton = page.getByRole('button', { name: 'Se connecter à Twitch' });
  await bouton.click();
  const panneau = page.locator('#connexion-panneau');
  await expect(panneau).toBeVisible();
  await settled(bouton);
  const n = await panneau.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { content: b.content, clip: b.clipPath, w: parseFloat(b.width), h: parseFloat(b.height), end: b.insetInlineEnd, top: b.insetBlockStart };
  });
  expect(n.content).not.toBe('none');
  expect(n.clip).toContain('polygon');
  expect(n.w).toBeGreaterThan(0);
  expect(n.h).toBeGreaterThan(0);
  expect(n.end).toBe('22px');
  expect(n.top).toBe('-6px');
  // Le panneau et le bouton partagent le bord droit : l'encoche pointe vers le bouton.
  const p = await box(panneau);
  const b = await box(bouton);
  expect(Math.abs(p.x + p.width - (b.x + b.width))).toBeLessThanOrEqual(1);
  await insideViewport(page, panneau, 'panneau Twitch');
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-connexion-encoche.png` });
});

test('le compte à rebours n\'est dessiné qu\'une fois dans l\'aperçu', async ({ page }) => {
  await open(page);
  const chrono = item(page, 'countdown');
  await expect(chrono).toHaveCount(1);
  await expect(chrono).toHaveText(/^0[0-5]:\d\d$/);
  // Un seul nœud porte le texte : ni doublon de sélection, ni second élément superposé.
  const nodes = await page.locator('#cadre').evaluate((c) => [...c.querySelectorAll('*')].filter((e) => /^\d\d:\d\d$/.test(e.textContent ?? '') && e.children.length === 0).length);
  expect(nodes).toBe(1);
  await chrono.click();
  await expect(chrono).toHaveCount(1);
  const nodes2 = await page.locator('#cadre').evaluate((c) => [...c.querySelectorAll('*')].filter((e) => /^\d\d:\d\d$/.test(e.textContent ?? '') && e.children.length === 0).length);
  expect(nodes2).toBe(1);
});

test('menu de pastille sur iPhone : dans la fenêtre, collé à son bouton, sans déborder', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  const bouton = page.locator('#transition-bouton');
  await bouton.evaluate((e) => e.scrollIntoView({ block: 'start' }));
  await bouton.click();
  const menu = page.locator('#transition-menu');
  await expect(menu).toBeVisible();
  await settled(bouton);
  await insideViewport(page, menu, 'menu de la transition iPhone');
  const m = await docBox(menu);
  const bb = await docBox(bouton);
  if ((await menu.getAttribute('data-sens')) === 'bas') expect(m.y).toBeGreaterThanOrEqual(bb.y + bb.height);
  else expect(m.y + m.height).toBeLessThanOrEqual(bb.y);
  const ov = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov).toBeLessThanOrEqual(0);
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/iphone-menu-pastille.png` });
});

test('ON AIR, durée et état du flux : mesures du moteur indisponibles : images par seconde, processeur et carte graphique absents, jamais un faux 0', async ({ page }) => {
  await open(page, '?mesures=nd');
  await direct(page).click();
  await expect(fluxStat(page, 'bitrate')).toHaveText(/^6\s?000$/);
  for (const k of ['fps', 'cpu', 'gpu']) await expect(page.locator(`#flux [data-opt="${k}"]`)).toBeHidden();
  await expect(page.locator('#flux')).not.toContainText('indisponible');
  await expect(page.locator('#flux')).not.toContainText('0 %');
});

test('le backend sans scène courante : cliquer la scène affichée l\'applique au moteur', async ({ page }) => {
  await open(page, '?scene=aucune');
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).length).toBe(0);
  await sceneBtn(page, 'Démarrage').click();
  await expect.poll(async () => (await calls(page, 'apply_scene')).length).toBe(1);
  expect((await calls(page, 'apply_scene'))[0]!.args).toEqual({ name: 'Démarrage' });
  // Une fois la scène connue du backend, recliquer la scène affichée ne renvoie rien.
  await sceneBtn(page, 'Démarrage').click();
  await page.waitForTimeout(300);
  expect((await calls(page, 'apply_scene')).length).toBe(1);
});

test('webcam : choix de la caméra dans le menu Paramètres, avec encoche, et choix enregistré', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  // Le choix de la caméra ne vit que dans Paramètres, jamais dans le panneau de l'élément.
  await selectItem(page, 'webcam');
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#camera-bouton');
  await expect(bouton).toBeVisible();
  await expect(page.locator('#reglages-panneau #camera-bouton')).toHaveCount(1);
  await expect(page.locator('#camera-bouton')).toHaveCount(1);
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await bouton.click();
  const menu = page.locator('#camera-menu');
  await expect(menu).toBeVisible();
  const options = menu.locator('[role="option"]');
  await expect(options).toHaveText(['Automatique (caméra physique)', 'Elgato Facecam', 'Facecam corrigée (Caméra virtuelle Windows)']);
  await expect(options.first()).toHaveAttribute('aria-selected', 'true');
  // Encoche du menu : triangle dessiné au-dessus du bord, comme les autres menus.
  expect(await menu.evaluate((e) => getComputedStyle(e, '::before').clipPath)).toContain('polygon');
  await options.nth(2).click();
  await expect(menu).toBeHidden();
  expect((await calls(page, 'set_webcam')).at(-1)!.args).toEqual({ name: 'Facecam corrigée (Caméra virtuelle Windows)' });
  await expect(bouton).toContainText('Facecam corrigée (Caméra virtuelle Windows)');
  // Rouvert, le choix est coché ; « Automatique » le retire.
  await bouton.click();
  await expect(options.nth(2)).toHaveAttribute('aria-selected', 'true');
  await options.first().click();
  expect((await calls(page, 'set_webcam')).at(-1)!.args).toEqual({ name: null });
  await expect(bouton).toContainText('automatique');
});

test('mixeur : choix du micro dans Paramètres, avec encoche', async ({ page }) => {
  await open(page);
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#micro-bouton');
  await expect(bouton).toContainText('automatique');
  await bouton.click();
  const menu = page.locator('#micro-menu');
  await expect(menu).toBeVisible();
  const options = menu.locator('[role="option"]');
  await expect(options).toHaveText(['Automatique (micro par défaut)', 'Microphone (Realtek Audio)', 'Microphone (NVIDIA Broadcast)']);
  expect(await menu.evaluate((e) => getComputedStyle(e, '::before').clipPath)).toContain('polygon');
  const m = await box(menu);
  const vp = page.viewportSize()!;
  expect(m.x).toBeGreaterThanOrEqual(0);
  expect(m.x + m.width).toBeLessThanOrEqual(vp.width + 1);
  await options.nth(2).click();
  await expect(menu).toBeHidden();
  expect((await calls(page, 'set_microphone')).at(-1)!.args).toEqual({ name: 'Microphone (NVIDIA Broadcast)' });
  await expect(bouton).toContainText('NVIDIA Broadcast');
  await bouton.click();
  await expect(options.nth(2)).toHaveAttribute('aria-selected', 'true');
  await options.first().click();
  expect((await calls(page, 'set_microphone')).at(-1)!.args).toEqual({ name: null });
});

test('Paramètres : un seul menu regroupe caméra et micro, au même endroit', async ({ page }) => {
  await open(page);
  const bouton = page.locator('#reglages-bouton');
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#reglages-panneau')).toBeHidden();
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-expanded', 'true');
  const panneau = page.locator('#reglages-panneau');
  await expect(panneau).toBeVisible();
  for (const id of ['camera-bouton', 'micro-bouton']) {
    await expect(panneau.locator(`#${id}`)).toBeVisible();
    expect((await hit(panneau.locator(`#${id}`))).height).toBeGreaterThanOrEqual(43.9);
  }
  // Plus de bouton Statistiques : l'état du flux est affiché sous la vidéo.
  await expect(page.locator('#stats-panneau')).toHaveCount(0);
  // L'aperçu image est supprimé : plus de bascule « Aperçu » ni de bouton « Ouvrir ».
  await expect(page.locator('#apercu-bascule, #apercu-fenetre, #apercu-etat')).toHaveCount(0);
  await expect(page.locator('img.apercu')).toHaveCount(0);
  await expect(page.locator('#niveau-mic ~ #micro-bouton')).toHaveCount(0);
  await expect(page.locator('#reglages-panneau #niveau-mic, #reglages-panneau #vol-mic')).toHaveCount(0);
  // Le mixeur reste visible hors du menu.
  await expect(page.locator('#vol-mic')).toBeVisible();
  await expect(page.locator('#muet-mic')).toBeVisible();
  await expect(page.locator('#niveau-mic')).toBeVisible();
  await bouton.click();
  await expect(panneau).toBeHidden();
});

const onAir = (page: Page) => docBox(page.locator('#on-air'));

test('ON AIR : grisé au repos, rouge et lumineux en direct, de retour au gris à l\'arrêt', async ({ page }) => {
  await open(page);
  const onAir = page.locator('#on-air');
  await expect(onAir).toBeVisible();
  await expect(onAir.locator('.on-air-texte')).toHaveText('ON AIR');
  await expect(onAir).toHaveAttribute('role', 'status');
  await expect(onAir).toHaveAttribute('aria-label', 'Hors antenne');
  await expect(onAir).toHaveAttribute('data-actif', 'false');
  const repos = await onAir.evaluate((e) => ({ c: getComputedStyle(e).color, s: getComputedStyle(e).boxShadow, h: e.getBoundingClientRect().height, y: e.getBoundingClientRect().y }));
  expect(repos.s).not.toContain('rgba(226, 60, 50, 0.45)');
  await direct(page).click();
  await expect(onAir).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  await expect(onAir).toHaveAttribute('aria-label', 'En direct');
  // Le bandeau change de couleur par une transition de 0,25 s : attendre sa couleur finale avant de la lire.
  await expect(onAir).toHaveCSS('background-color', 'rgb(255, 68, 51)');
  const live = await onAir.evaluate((e) => ({ c: getComputedStyle(e).color, s: getComputedStyle(e).boxShadow, h: e.getBoundingClientRect().height, y: e.getBoundingClientRect().y }));
  expect(live.c).not.toBe(repos.c);
  expect(live.s).not.toBe(repos.s);
  // Aucun décalage de mise en page entre les deux états.
  expect(live.h).toBe(repos.h);
  expect(live.y).toBe(repos.y);
  // L'arrêt demande une confirmation armée : premier appui, délai d'armement, second appui.
  await direct(page).click();
  await expect(direct(page)).toHaveText("Confirmer l'arrêt");
  await expect(onAir).toHaveAttribute('data-actif', 'true');
  await expect(direct(page)).not.toHaveAttribute('aria-disabled', 'true', { timeout: 3000 });
  await direct(page).click();
  await expect(onAir).toHaveAttribute('data-actif', 'false', { timeout: 5000 });
  await expect(onAir).toHaveAttribute('aria-label', 'Hors antenne');
});

test('ON AIR : bandeau plat collé au-dessus de la vidéo Résultat, de sa largeur, 48 px, plus aucun badge « En direct » sur le Plan', async ({ page }) => {
  await open(page);
  const onAir = page.locator('#on-air');
  const geo = async () => {
    const b = await docBox(onAir);
    const c = await docBox(page.locator('#resultat-cadre'));
    return { b, c };
  };
  const { b, c } = await geo();
  expect(Math.abs(b.width - c.width)).toBeLessThanOrEqual(1);
  expect(Math.abs(b.x - c.x)).toBeLessThanOrEqual(1);
  expect(Math.abs(b.y + b.height - c.y)).toBeLessThanOrEqual(1);
  expect(b.height).toBe(48);
  // Le fond a une transition : attendre la couleur de repos avant de lire le style calculé.
  await expect(onAir).toHaveCSS('background-color', 'rgb(46, 49, 54)');
  const style = await onAir.evaluate((e) => { const s = getComputedStyle(e); return { taille: parseFloat(s.fontSize), graisse: s.fontWeight, etirement: s.fontStretch, fond: s.backgroundColor }; });
  expect(style.taille).toBe(20);
  expect(style.graisse).toBe('800');
  expect(style.etirement).toBe('125%');
  expect(style.fond).toBe('rgb(46, 49, 54)');
  await expect(page.locator('#badge-direct')).toHaveCount(0);
  await expect(page.locator('#scene-zone')).not.toContainText('En direct');
  await direct(page).click();
  await expect(onAir).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  await expect(onAir).toHaveAttribute('aria-label', 'En direct');
  await expect(onAir).toHaveCSS('background-color', 'rgb(255, 68, 51)');
  await expect(page.locator('#scene-zone')).not.toContainText('En direct');
  // Même place dans les deux états.
  const live = await geo();
  expect(live.b).toEqual(b);
  expect(live.c).toEqual(c);
  // Dans la fenêtre, jamais de débordement horizontal.
  expect(live.b.x).toBeGreaterThanOrEqual(0);
  expect(live.b.x + live.b.width).toBeLessThanOrEqual(page.viewportSize()!.width);
});

test('ON AIR : aucun recouvrement avec le rectangle de la vidéo envoyé au moteur', async ({ page }) => {
  await open(page);
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
  const dpr = await page.evaluate(() => window.devicePixelRatio);
  const f = (await frameCalls(page)).at(-1)!;
  const b = await onAir(page);
  const frameTop = f.y / dpr;
  expect(b.y + b.height).toBeLessThanOrEqual(frameTop + 1.01);
  // Le bandeau est entièrement hors du rectangle de la vidéo native.
  const dedans = b.x < (f.x + f.width) / dpr && b.x + b.width > f.x / dpr && b.y < (f.y + f.height) / dpr - 1 && b.y + b.height > frameTop + 1;
  expect(dedans).toBe(false);
});

test('miroir de la webcam : bascule du panneau de l\'élément, désactivée par défaut, enregistrée', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  const miroir = page.locator('#outil-miroir');
  // Seule la webcam propose le miroir.
  await selectItem(page, 'screen');
  await expect(miroir).toBeHidden();
  await selectItem(page, 'webcam');
  await expect(miroir).toBeVisible();
  await expect(miroir).toHaveAccessibleName('Miroir');
  await expect(miroir).toHaveAttribute('role', 'switch');
  await expect(miroir).toHaveAttribute('aria-checked', 'false');
  expect((await hit(miroir)).height).toBeGreaterThanOrEqual(43.9);
  await miroir.click();
  await expect(miroir).toHaveAttribute('aria-checked', 'true');
  const dernier = async () => {
    const c = (await calls(page, 'save_scene')).at(-1)!.args as { scene: { items: Array<{ kind: { type: string }; mirror?: boolean }> } };
    return c.scene.items.map((i) => [i.kind.type, i.mirror === true]);
  };
  await expect.poll(dernier).toEqual([['Screen', false], ['Webcam', true]]);
  // L'option tient à l'élément : reselectionné, le bouton garde son état.
  await selectItem(page, 'screen');
  await selectItem(page, 'webcam');
  await expect(miroir).toHaveAttribute('aria-checked', 'true');
  await miroir.click();
  await expect(miroir).toHaveAttribute('aria-checked', 'false');
  await expect.poll(dernier).toEqual([['Screen', false], ['Webcam', false]]);
});

// ---------------------------------------------------------------------------
// Cadre « Résultat » : affichage libobs natif intégré à la fenêtre

const frameCalls = async (page: Page) => (await calls(page, 'set_result_frame')).map((c) => c.args as { x: number; y: number; width: number; height: number; visible: boolean });

test('Résultat : côte à côte avec le plan en large (plus large que le plan), au-dessus du plan en étroit, 16:9 conservé', async ({ page }) => {
  await page.setViewportSize({ width: 1400, height: 900 });
  await open(page);
  const plan = await docBox(page.locator('#cadre'));
  const res = await docBox(page.locator('#resultat-cadre'));
  expect(res.x).toBeGreaterThan(plan.x + plan.width - 1);
  for (const b of [plan, res]) expect(Math.abs(b.width / b.height - 16 / 9)).toBeLessThan(0.03);
  expect(res.width).toBeGreaterThan(plan.width);
  await page.setViewportSize({ width: 800, height: 1100 });
  const plan2 = await docBox(page.locator('#cadre'));
  const res2 = await docBox(page.locator('#resultat-cadre'));
  expect(plan2.y).toBeGreaterThan(res2.y + res2.height - 1);
  for (const b of [plan2, res2]) expect(Math.abs(b.width / b.height - 16 / 9)).toBeLessThan(0.03);
  // Titres lisibles pour les deux vues.
  await expect(page.getByRole('heading', { name: 'Plan' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Résultat' })).toBeVisible();
});

// ---------------------------------------------------------------------------
// Séparateur Plan / Résultat (reprise Régie, lot R1)

const SPLIT_VP = { width: 1280, height: 800 };
const colonnes = async (page: Page) => {
  const plan = await docBox(page.locator('#vue-plan'));
  const res = await docBox(page.locator('#vue-resultat'));
  return { plan: plan.width, res: res.width, part: plan.width / (plan.width + res.width) };
};
const centre = (b: Box) => ({ x: b.x + b.width / 2, y: b.y + b.height / 2 });

for (const type of ['mouse', 'touch', 'pen'] as const) {
  test(`séparateur : glisser de 200 px avec ${type} élargit le Plan d'environ 200 px et le Résultat se resserre @paysage`, async ({ page }) => {
    await page.setViewportSize(SPLIT_VP);
    await open(page);
    const avant = await colonnes(page);
    const c = centre(await docBox(page.locator('#separateur')));
    const p = await pointer(page, type);
    await p.down(c.x, c.y);
    await p.move(c.x + 200, c.y);
    await p.up();
    await p.detach();
    const apres = await colonnes(page);
    expect(Math.abs(apres.plan - avant.plan - 200)).toBeLessThanOrEqual(4);
    expect(Math.abs(apres.res - (avant.res - 200))).toBeLessThanOrEqual(4);
  });
}

test('séparateur : bornes, glisser très loin à gauche ou à droite ne dépasse pas 0,24 et 0,7', async ({ page }) => {
  await page.setViewportSize(SPLIT_VP);
  await open(page);
  const c = centre(await docBox(page.locator('#separateur')));
  const p = await pointer(page, 'mouse');
  await p.down(c.x, c.y);
  await p.move(5, c.y);
  await p.up();
  expect((await colonnes(page)).part).toBeCloseTo(0.24, 2);
  const c2 = centre(await docBox(page.locator('#separateur')));
  await p.down(c2.x, c2.y);
  await p.move(SPLIT_VP.width - 5, c2.y);
  await p.up();
  await p.detach();
  expect((await colonnes(page)).part).toBeCloseTo(0.7, 2);
});

test('séparateur : flèches au clavier (2 % par appui), double-clic pour des parts égales, position gardée après rechargement', async ({ page }) => {
  await page.setViewportSize(SPLIT_VP);
  await open(page);
  const sep = page.locator('#separateur');
  expect(await sep.evaluate((e) => e.tagName)).toBe('BUTTON');
  await expect(sep).toHaveAttribute('aria-label', 'Redimensionner le plan et le résultat. Double-clic : parts égales');
  expect((await colonnes(page)).part).toBeCloseTo(0.36, 2);
  await sep.focus();
  await page.keyboard.press('ArrowRight');
  expect((await colonnes(page)).part).toBeCloseTo(0.38, 2);
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowLeft');
  expect((await colonnes(page)).part).toBeCloseTo(0.38, 2);
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  expect((await colonnes(page)).part).toBeCloseTo(0.34, 2);
  await sep.dblclick();
  const egales = await colonnes(page);
  expect(Math.abs(egales.plan - egales.res)).toBeLessThanOrEqual(2);
  await page.reload();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  const relu = await colonnes(page);
  expect(Math.abs(relu.plan - relu.res)).toBeLessThanOrEqual(2);
  // Une position glissée est aussi gardée.
  const c = centre(await docBox(page.locator('#separateur')));
  const p = await pointer(page, 'mouse');
  await p.down(c.x, c.y);
  await p.move(c.x - 150, c.y);
  await p.up();
  await p.detach();
  const glisse = await colonnes(page);
  await page.reload();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  expect(Math.abs((await colonnes(page)).part - glisse.part)).toBeLessThan(0.004);
});

for (const [nom, init] of [
  ['texte', "localStorage.setItem('streamlight.split', 'abc')"],
  ['NaN', "localStorage.setItem('streamlight.split', 'NaN')"],
  ['hors bornes', "localStorage.setItem('streamlight.split', '7')"],
  ['stockage qui lève', "Storage.prototype.getItem = () => { throw new Error('indisponible'); }; Storage.prototype.setItem = () => { throw new Error('plein'); }"],
] as const) {
  test(`séparateur : valeur enregistrée invalide (${nom}), retour à 0,36 ou aux bornes sans erreur`, async ({ page }) => {
    await page.setViewportSize(SPLIT_VP);
    await page.addInitScript(init);
    await open(page);
    const part = (await colonnes(page)).part;
    expect(part).toBeGreaterThanOrEqual(0.239);
    expect(part).toBeLessThanOrEqual(0.701);
    if (nom !== 'hors bornes') expect(part).toBeCloseTo(0.36, 2);
    // Le séparateur reste utilisable, même si rien ne peut être enregistré.
    await page.locator('#separateur').focus();
    await page.keyboard.press('ArrowRight');
    expect((await colonnes(page)).part).toBeGreaterThan(part - 0.001);
  });
}

test('séparateur : la zone de toucher fait 44 px et touch-action est désactivé', async ({ page }) => {
  await page.setViewportSize(SPLIT_VP);
  await open(page);
  const sep = page.locator('#separateur');
  const z = await sep.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { w: parseFloat(b.width), h: parseFloat(b.height), ta: getComputedStyle(e).touchAction };
  });
  expect(z.w).toBeGreaterThanOrEqual(43.9);
  expect(z.h).toBeGreaterThanOrEqual(43.9);
  expect(z.ta).toBe('none');
  await expect(sep).toBeVisible();
  await page.setViewportSize({ width: 820, height: 1180 });
  await expect(sep).toBeHidden();
});

test.describe('séparateur : rectangle du Résultat envoyé en pixels physiques', () => {
  for (const dsf of [1, 1.5, 1.25]) {
    test.describe(`échelle ${dsf}`, () => {
      test.use({ deviceScaleFactor: dsf });
      test(`après un glisser, le dernier set_result_frame vaut le rectangle du cadre multiplié par ${dsf}`, async ({ page }) => {
        await page.setViewportSize(SPLIT_VP);
        await open(page);
        await expect.poll(async () => (await frameCalls(page)).length).toBeGreaterThan(0);
        const c = centre(await docBox(page.locator('#separateur')));
        const p = await pointer(page, 'mouse');
        await p.down(c.x, c.y);
        await p.move(c.x + 137, c.y);
        await p.up();
        await p.detach();
        await page.waitForTimeout(500);
        const dpr = await page.evaluate(() => window.devicePixelRatio);
        expect(dpr).toBe(dsf);
        const f = (await frameCalls(page)).at(-1)!;
        const r = await page.locator('#resultat-cadre').evaluate((e) => {
          const b = e.getBoundingClientRect();
          return { x: b.left, y: b.top, right: b.right, bottom: b.bottom };
        });
        expect(Math.abs(f.x - Math.round(r.x * dpr))).toBeLessThanOrEqual(1);
        expect(Math.abs(f.y - Math.round(r.y * dpr))).toBeLessThanOrEqual(1);
        expect(Math.abs(f.x + f.width - Math.round(r.right * dpr))).toBeLessThanOrEqual(1);
        expect(Math.abs(f.y + f.height - Math.round(r.bottom * dpr))).toBeLessThanOrEqual(1);
        expect(f.visible).toBe(true);
      });
    });
  }
});

// ---------------------------------------------------------------------------
// Bande de scènes en vignettes (reprise Régie, lot R1)

test('scènes : chaque scène est un moniteur (témoin, image au rapport de la sortie, socle avec touche et nom), coins de 10 px (--r-rang), même taille pour toutes', async ({ page }) => {
  await open(page);
  const boutons = page.locator('#scenes button.scene-btn');
  await expect(boutons).toHaveCount(6);
  const premier = await docBox(sceneBtn(page, 'Démarrage'));
  expect(premier.width, 'largeur entre 168 et 226 px').toBeGreaterThanOrEqual(167.5);
  expect(premier.width).toBeLessThanOrEqual(226.5);
  for (const [i, nom] of SCENES.entries()) {
    const b = sceneBtn(page, nom);
    const box = await docBox(b);
    expect(Math.abs(box.width - premier.width), 'même largeur').toBeLessThanOrEqual(0.5);
    expect(Math.abs(box.height - premier.height), 'même hauteur').toBeLessThanOrEqual(0.5);
    const v = await docBox(b.locator('.vignette'));
    const num = await docBox(b.locator('.scene-numero'));
    expect(v.y, "l'image commence au bord du moniteur (pas de témoin)").toBeCloseTo(box.y, 0);
    expect(v.x).toBeCloseTo(box.x, 0);
    expect(Math.abs(v.width / v.height - 16 / 9)).toBeLessThan(0.03);
    expect(num.width, 'touche de 22 px').toBeCloseTo(22, 0);
    expect(num.height).toBeCloseTo(22, 0);
    expect(num.y, "socle sous l'image").toBeGreaterThanOrEqual(v.y + v.height - 0.5);
    await expect(b.locator('.scene-numero')).toHaveText(String(i + 1));
    await expect(b.locator('.scene-nom')).toHaveText(nom);
    await expect(b).toHaveAccessibleName(nom);
    await expect(b).toHaveAttribute('aria-keyshortcuts', String(i + 1));
    expect(box.height).toBeGreaterThanOrEqual(44);
  }
  const st = await sceneBtn(page, 'Jeu').evaluate((e) => {
    const c = getComputedStyle(e), n = getComputedStyle(e.querySelector('.scene-nom')!), k = getComputedStyle(e.querySelector('.scene-numero')!);
    return { rayon: parseFloat(c.borderTopLeftRadius), fond: c.backgroundColor, rogne: c.overflow, nom: n.fontSize, graisse: n.fontWeight, touche: k.borderTopLeftRadius, toucheFond: k.backgroundColor, chiffres: k.fontVariantNumeric };
  });
  expect(st.rayon).toBe(10);
  expect(st.fond).toBe('rgb(26, 27, 29)');
  expect(st.rogne).toBe('hidden');
  expect(st.nom).toBe('14px');
  expect(st.graisse, 'nom d\'une scène non choisie : 500 (le nom de la scène choisie est à 650)').toBe('500');
  expect(st.touche).toBe('6px');
  expect(st.toucheFond).toBe('rgb(46, 49, 54)');
  expect(st.chiffres).toContain('tabular-nums');
  await expect(sceneBtn(page, 'Démarrage').locator('img.vignette-affiche')).toHaveAttribute('src', /^data:image\/png;base64,/);
  await expect(sceneBtn(page, 'Jeu').locator('img.vignette-affiche')).toHaveCount(0);
  await expect(sceneBtn(page, 'Jeu').locator('.bloc[data-type="screen"]')).toHaveCount(1);
  await expect(sceneBtn(page, 'Jeu + Webcam').locator('.bloc')).toHaveCount(2);
  await expect(sceneBtn(page, 'Jeu + Webcam').locator('.bloc[data-type="webcam"]')).toHaveCount(1);
  await expect(sceneBtn(page, 'Démarrage').locator('.bloc[data-type="text"]')).toHaveCount(2);
  // Scènes sans fond : trame de points (#1c1e21, points #34383d au pas de 12 px) ; avec fond : pas de trame.
  const trame = await sceneBtn(page, 'Jeu').locator('.vignette').evaluate((e) => ({ fond: getComputedStyle(e).backgroundColor, img: getComputedStyle(e).backgroundImage, pas: getComputedStyle(e).backgroundSize }));
  expect(trame.fond).toBe('rgb(28, 30, 33)');
  expect(trame.img).toContain('radial-gradient');
  expect(trame.img).toContain('rgb(52, 56, 61)');
  expect(trame.pas).toBe('12px 12px');
  expect(await sceneBtn(page, 'Démarrage').locator('.vignette').evaluate((e) => getComputedStyle(e).backgroundImage)).toBe('none');
});

test('scènes : la scène choisie est violette hors direct et rouge en direct (contour de 2 px, halo, touche à chiffre blanc, nom éclairci en gras, pictogrammes), elle seule, sans changement de boîte', async ({ page }) => {
  await open(page);
  const ROUGE = 'rgb(255, 68, 51)';
  // Retouche v0.1.93 (point 7) : hors direct la scène choisie est violette (--accent), en direct rouge antenne ; même géométrie.
  const VIOLET = 'rgb(169, 139, 255)';
  const lis = (nom: string) => sceneBtn(page, nom).evaluate((e) => { const c = getComputedStyle(e, '::after'); return `${c.borderTopColor} ${c.borderTopWidth} ${c.borderLeftWidth} ${c.borderRightWidth} ${c.borderBottomWidth}`; });
  const touche = (nom: string) => sceneBtn(page, nom).locator('.scene-numero').evaluate((e) => ({ fond: getComputedStyle(e).backgroundColor, texte: getComputedStyle(e).color }));
  const texte = (nom: string) => sceneBtn(page, nom).locator('.scene-nom').evaluate((e) => getComputedStyle(e).color);
  const poids = (nom: string) => sceneBtn(page, nom).locator('.scene-nom').evaluate((e) => Number(getComputedStyle(e).fontWeight));
  const opaque = (nom: string) => sceneBtn(page, nom).locator('.vignette-affiche').evaluate((e) => Number(getComputedStyle(e).opacity));
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('#scenes .scene-btn[aria-pressed="true"]')).toHaveCount(1);
  const boites = async () => Promise.all(SCENES.map(async (n) => { const b = await docBox(sceneBtn(page, n)); return [b.width, b.height]; }));
  const avant = await boites();
  expect(await lis('Démarrage')).toContain(VIOLET);
  expect(await lis('Démarrage')).toBe(`${VIOLET} 2px 2px 2px 2px`);
  expect(sRGB(await sceneBtn(page, 'Démarrage').evaluate((e) => getComputedStyle(e).boxShadow))).toContain('rgba(169, 139, 255, 0.35)');
  expect(await touche('Démarrage')).toEqual({ fond: VIOLET, texte: 'rgb(21, 13, 43)' });
  expect(await texte('Démarrage')).toBe(VIOLET);
  expect(await poids('Démarrage')).toBeGreaterThan(await poids('Jeu'));
  expect(await opaque('Démarrage')).toBe(1);
  expect(await sceneBtn(page, 'Démarrage').locator('.scene-pictos').evaluate((e) => getComputedStyle(e).color)).toBe(VIOLET);
  for (const autre of ['Jeu', 'Pause']) {
    expect(await lis(autre)).not.toContain(VIOLET);
    expect(await sceneBtn(page, autre).evaluate((e) => getComputedStyle(e).boxShadow)).toBe('none');
    expect((await touche(autre)).fond).not.toBe(VIOLET);
    expect(await texte(autre)).not.toBe(VIOLET);
  }
  expect(await opaque('Pause')).toBeCloseTo(0.72, 2);
  await expect(page.locator('#scenes .scene-point')).toHaveCount(0);
  await sceneBtn(page, 'Jeu').click();
  await expect.poll(() => lis('Jeu')).toContain(VIOLET);
  expect((await touche('Jeu')).fond).toBe(VIOLET);
  expect(await texte('Jeu')).toBe(VIOLET);
  expect(await lis('Démarrage')).not.toContain(VIOLET);
  await direct(page).click();
  await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  await expect(sceneBtn(page, 'Jeu')).toHaveAttribute('data-antenne', 'true');
  expect(await lis('Jeu')).toContain(ROUGE);
  expect(await texte('Jeu')).toBe('rgb(255, 79, 62)');
  await expect(page.locator('#scenes .scene-point')).toHaveCount(0);
  await expect(page.locator('#scenes .scene-btn[aria-pressed="true"]')).toHaveCount(1);
  expect(await boites()).toEqual(avant);
});

test('scènes : le nom rouge de la scène choisie reste lisible sur son fond (contraste 4,5:1 au moins)', async ({ page }) => {
  await open(page);
  const rapport = await sceneBtn(page, 'Démarrage').locator('.scene-nom').evaluate((e) => {
    const lum = (rgb: number[]) => {
      const [r, g, b] = rgb.map((v) => { const c = v / 255; return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const parse = (c: string) => (c.match(/[\d.]+/g) ?? []).map(Number);
    let fond = [0, 0, 0];
    for (let n: Element | null = e; n; n = n.parentElement) {
      const c = parse(getComputedStyle(n).backgroundColor);
      if (c.length >= 3 && (c[3] ?? 1) > 0.99) { fond = c; break; }
    }
    const t = parse(getComputedStyle(e).color);
    const [hi, lo] = [lum(t), lum(fond)].sort((x, y) => y - x);
    return { texte: getComputedStyle(e).color, ratio: (hi + 0.05) / (lo + 0.05) };
  });
  expect(rapport.ratio, `contraste de ${rapport.texte} (teinte de texte dédiée : le rouge antenne seul ferait 4,48:1)`).toBeGreaterThanOrEqual(4.5);
});

test("scènes : l'état violet (focus clavier et survol) suit l'arrondi du moniteur, sans le déformer ni le déplacer, et ne remplace pas le rouge", async ({ page }) => {
  await open(page);
  const repos = await docBox(sceneBtn(page, 'Jeu'));
  await page.keyboard.press('Tab');
  await sceneBtn(page, 'Jeu').focus();
  await expect(sceneBtn(page, 'Jeu')).toBeFocused();
  const etat = await sceneBtn(page, 'Jeu').evaluate((e) => {
    const c = getComputedStyle(e), a = getComputedStyle(e, '::after');
    return { rayon: c.borderTopLeftRadius, rayonTrace: a.borderTopLeftRadius, couleur: a.borderTopColor, largeur: a.borderTopWidth, outline: c.outlineStyle };
  });
  expect(etat.couleur).toBe('rgb(169, 139, 255)');
  expect(etat.largeur).toBe('2px');
  expect(etat.rayon).toBe('10px');
  expect(etat.rayonTrace).toBe('10px');
  expect(etat.outline, 'un seul tracé, pas de contour en plus').toBe('none');
  const focus = await docBox(sceneBtn(page, 'Jeu'));
  for (const k of ['x', 'y', 'width', 'height'] as const) expect(focus[k], `moniteur ${k}`).toBeCloseTo(repos[k], 1);
  // Le rouge antenne ne se remplace pas : on le vérifie en direct (hors direct la scène choisie est elle-même violette).
  await direct(page).click();
  await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
  await page.keyboard.press('Tab'); // le clic a remis la modalité au pointeur : le focus doit redevenir celui du clavier
  await sceneBtn(page, 'Démarrage').focus();
  const both = await sceneBtn(page, 'Démarrage').evaluate((e) => ({ ombre: getComputedStyle(e, '::after').borderTopColor, trait: getComputedStyle(e).outlineColor }));
  expect(both.ombre).toContain('rgb(255, 68, 51)');
  expect(both.trait).toBe('rgb(169, 139, 255)');
  await sceneBtn(page, 'Démarrage').evaluate((e) => (e as HTMLElement).blur());
  expect(await sceneBtn(page, 'Démarrage').evaluate((e) => getComputedStyle(e).outlineStyle)).toBe('none');
  if (!(await page.evaluate(() => matchMedia('(hover: hover)').matches))) return; // pas de survol au doigt
  await sceneBtn(page, 'Pause').hover();
  const survol = await sceneBtn(page, 'Pause').evaluate((e) => ({ ombre: getComputedStyle(e, '::after').borderTopColor, img: getComputedStyle(e.querySelector('.vignette-affiche')!).opacity }));
  expect(survol.ombre).toContain('rgb(169, 139, 255)');
  expect(Number(survol.img)).toBe(1);
  const apres = await docBox(sceneBtn(page, 'Pause'));
  expect(Math.abs(apres.width - repos.width)).toBeLessThanOrEqual(0.5);
});

test('scènes : les pictogrammes du socle disent le contenu (compte à rebours, tchat quand il est affiché) et ne sont jamais tronqués', async ({ page }) => {
  await open(page);
  const pictos = (nom: string) => sceneBtn(page, nom).locator('.scene-pictos [data-picto]').evaluateAll((l) => l.map((e) => (e as HTMLElement).dataset.picto));
  expect(await pictos('Démarrage')).toEqual(['chrono']);
  expect(await pictos('Jeu')).toEqual([]);
  await sceneBtn(page, 'Jeu').click();
  await ajouterCalque(page, 'chrono');
  await expect.poll(() => pictos('Jeu')).toEqual(['chrono']);
  await page.locator('#outil-supprimer').click();
  await expect.poll(() => pictos('Jeu')).toEqual([]);
  await bascule(page).click();
  for (const n of SCENES) expect((await pictos(n)).at(-1)).toBe('tchat');
  await bascule(page).click();
  for (const n of SCENES) expect(await pictos(n)).not.toContain('tchat');
  await bascule(page).click();
  const p = await sceneBtn(page, 'Démarrage').locator('.scene-pictos svg').first().evaluate((e) => ({ w: e.getBoundingClientRect().width, h: e.getBoundingClientRect().height }));
  expect(p).toEqual({ w: 14, h: 14 });
  const entier = await sceneBtn(page, 'Démarrage').locator('.scene-pictos').evaluate((e) => e.scrollWidth <= e.clientWidth + 0.5 && getComputedStyle(e).flexShrink === '0');
  expect(entier).toBe(true);
});

test('scènes : la touche 2 choisit la deuxième scène hors champ de saisie, rien dans un champ ni avec un modificateur', async ({ page }) => {
  await open(page);
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('2');
  await expect(sceneBtn(page, 'Jeu')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).at(-1)!.args).toEqual({ name: 'Jeu' });
  await page.keyboard.press('6');
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  // Au-delà du nombre de scènes : rien ne change.
  const n = (await calls(page, 'apply_scene')).length;
  await page.keyboard.press('9');
  await page.keyboard.press('0');
  await page.waitForTimeout(150);
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).length).toBe(n);
  // Avec un modificateur : ignoré.
  await page.keyboard.press('Control+2');
  await page.waitForTimeout(150);
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  // Dans un champ de saisie : la touche s'écrit, la scène ne change pas.
  await sceneBtn(page, 'Démarrage').click();
  await selectItem(page, 'text');
  await page.locator('#outil-champ').focus();
  const avant = (await calls(page, 'apply_scene')).length;
  await page.keyboard.press('2');
  await page.waitForTimeout(150);
  await expect(sceneBtn(page, 'Démarrage')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).length).toBe(avant);
  expect(await page.locator('#outil-champ').inputValue()).toContain('2');
});

test('scènes : la vignette est une miniature fidèle du Plan : textes réels, pictogrammes écran et webcam, filet intérieur, aucune barre grise', async ({ page }) => {
  await open(page);
  // Démarrage : le vrai titre, le vrai sous-titre et « 05:00 », en blanc Archivo 600, sans fond de barre.
  const demarrage = sceneBtn(page, 'Démarrage');
  const blocsTexte = demarrage.locator('.bloc[data-type="text"], .bloc[data-type="countdown"]');
  await expect(blocsTexte).toHaveCount(3);
  await expect(demarrage.locator('.vignette')).toContainText('Le direct commence bientôt');
  await expect(demarrage.locator('.vignette')).toContainText('Bienvenue');
  await expect(demarrage.locator('.bloc[data-type="countdown"]')).toHaveText('05:00');
  for (const b of await blocsTexte.all()) {
    const st = await b.evaluate((e) => {
      const t = e.querySelector('.bloc-texte') as HTMLElement;
      const c = getComputedStyle(t);
      return { couleur: c.color, graisse: c.fontWeight, famille: c.fontFamily, fond: getComputedStyle(e).backgroundColor, ombre: getComputedStyle(e).boxShadow, deborde: t.scrollWidth > t.clientWidth + 1 || t.scrollHeight > t.clientHeight + 1 };
    });
    expect(st.couleur).toBe('rgb(255, 255, 255)');
    expect(st.graisse).toBe('650');
    expect(st.famille).toContain('Archivo');
    expect(st.fond).toBe('rgba(0, 0, 0, 0)');
    expect(st.ombre).toBe('none');
  }
  // Le texte est coupé à sa boîte, jamais au-delà de la vignette.
  const vig = await docBox(demarrage.locator('.vignette'));
  for (const b of await blocsTexte.all()) {
    const r = await docBox(b);
    expect(r.x).toBeGreaterThanOrEqual(vig.x - 0.5);
    expect(r.x + r.width).toBeLessThanOrEqual(vig.x + vig.width + 0.5);
  }
  expect(await demarrage.locator('.vignette').evaluate((e) => e.querySelectorAll('[aria-hidden="true"]').length >= 0 && e.getAttribute('aria-hidden'))).toBe('true');
  // Jeu : pavé #2e3136 avec un moniteur au trait.
  const ecran = sceneBtn(page, 'Jeu').locator('.bloc[data-type="screen"]');
  await expect(ecran.locator('svg')).toHaveCount(1);
  expect(sRGB(await ecran.evaluate((e) => getComputedStyle(e).backgroundColor))).toBe('rgba(46, 49, 54, 0.72)');
  const traitEcran = await ecran.locator('svg').evaluate((s) => {
    const forme = s.querySelector('rect, path')!;
    const c = getComputedStyle(forme);
    return { fill: c.fill, stroke: c.stroke, w: c.strokeWidth };
  });
  expect(traitEcran).toEqual({ fill: 'none', stroke: 'rgb(138, 145, 153)', w: '1.5px' });
  // Pictogramme centré dans le bloc.
  const be = await docBox(ecran);
  const se = await docBox(ecran.locator('svg'));
  expect(Math.abs(be.x + be.width / 2 - (se.x + se.width / 2))).toBeLessThanOrEqual(1);
  expect(Math.abs(be.y + be.height / 2 - (se.y + se.height / 2))).toBeLessThanOrEqual(1);
  // Webcam, seule ou avec l'écran : pavé violet translucide, contour intérieur, personne au trait.
  for (const nom of ['Webcam', 'Jeu + Webcam']) {
    const cam = sceneBtn(page, nom).locator('.bloc[data-type="webcam"]');
    await expect(cam.locator('svg')).toHaveCount(1);
    const st = await cam.evaluate((e) => ({ fond: getComputedStyle(e).backgroundColor, ombre: getComputedStyle(e).boxShadow }));
    expect(sRGB(st.fond)).toBe('rgba(169, 139, 255, 0.16)');
    // Plein cadre (scène Webcam) : le contour est celui de la vignette ; en médaillon, le bloc garde son liseré intérieur.
    if (nom === 'Webcam') expect(st.ombre).toBe('none');
    else {
      expect(st.ombre).toContain('rgb(169, 139, 255)');
      expect(st.ombre).toContain('inset');
    }
    const trait = await cam.locator('svg').evaluate((s) => {
      const c = getComputedStyle(s.querySelector('circle, path')!);
      return { fill: c.fill, stroke: c.stroke };
    });
    expect(trait).toEqual({ fill: 'none', stroke: 'rgb(169, 139, 255)' });
    const bc = await docBox(cam);
    const sc = await docBox(cam.locator('svg'));
    expect(Math.abs(bc.x + bc.width / 2 - (sc.x + sc.width / 2))).toBeLessThanOrEqual(1);
    expect(Math.abs(bc.y + bc.height / 2 - (sc.y + sc.height / 2))).toBeLessThanOrEqual(1);
  }
  // Filet intérieur de 1 px sur toutes les vignettes.
  for (const nom of ['Démarrage', 'Jeu', 'Jeu + Webcam', 'Webcam', 'Pause', 'Fin']) {
    const filet = await sceneBtn(page, nom).evaluate((e) => { const c = getComputedStyle(e, '::after'); return [c.borderTopWidth, c.borderRightWidth, c.borderBottomWidth, c.borderLeftWidth, c.borderTopStyle]; });
    expect(filet, nom).toEqual(nom === 'Démarrage' ? ['2px', '2px', '2px', '2px', 'solid'] : ['1px', '1px', '1px', '1px', 'solid']);
    expect(Math.abs((await docBox(sceneBtn(page, nom).locator('.vignette'))).width - ((await docBox(sceneBtn(page, nom))).width))).toBeLessThanOrEqual(0.5);
  }
  // Le Fond garde son affiche, non assombrie.
  const affiche = sceneBtn(page, 'Démarrage').locator('img.vignette-affiche');
  expect(await affiche.evaluate((e) => ({ f: getComputedStyle(e).filter, o: getComputedStyle(e).opacity }))).toEqual({ f: 'none', o: '1' });
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-vignettes.png`, clip: { x: 0, y: (await docBox(sceneBtn(page, 'Démarrage'))).y - 10, width: Math.min(page.viewportSize()!.width, 1100), height: 150 } });
});

test('scènes : un titre contenant du HTML reste du texte dans la vignette', async ({ page }) => {
  await open(page);
  await page.evaluate(() => {
    (window as unknown as { __pwned?: number }).__pwned = 0;
  });
  await sceneBtn(page, 'Fin').click();
  await selectItem(page, 'text');
  const champ = page.locator('#outil-champ');
  await champ.fill('<img src=x onerror=window.__pwned=1>');
  await champ.press('Enter');
  const vig = sceneBtn(page, 'Fin').locator('.vignette');
  await expect(vig).toContainText('<img src=x onerror=window.__pwned=1>');
  expect(await vig.locator('img:not(.vignette-affiche)').count()).toBe(0);
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBe(0);
});

test('scènes : douze scènes défilent dans la bande avec accroche, moniteurs toujours de 168 px au moins, nom de 60 caractères coupé par des points de suspension', async ({ page }) => {
  await page.goto('/?scenes=12');
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(12);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  const nav = await page.locator('#scenes').evaluate((e) => ({ defile: e.scrollWidth > e.clientWidth, accroche: getComputedStyle(e).scrollSnapType }));
  expect(nav.defile).toBe(true);
  expect(nav.accroche).toContain('x');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  for (const b of await page.locator('#scenes .scene-btn').all()) {
    expect(Math.abs((await docBox(b)).width - 168)).toBeLessThanOrEqual(0.5);
  }
  const long = page.locator('#scenes .scene-btn').last();
  const nom = (await sceneNames(page)).at(-1)!;
  expect(nom).toHaveLength(60);
  const coupe = await long.locator('.scene-nom').evaluate((e) => ({ trop: e.scrollWidth > e.clientWidth, points: getComputedStyle(e).textOverflow, ws: getComputedStyle(e).whiteSpace }));
  expect(coupe).toEqual({ trop: true, points: 'ellipsis', ws: 'nowrap' });
  await expect(page.locator('#scenes .scene-btn').nth(8).locator('.scene-numero')).toHaveText('9');
  await expect(page.locator('#scenes .scene-btn').nth(9).locator('.scene-numero')).toHaveCount(0);
  await expect(page.locator('#scenes .scene-btn').nth(9)).not.toHaveAttribute('aria-keyshortcuts', /.+/);
  await page.locator('body').click({ position: { x: 5, y: 300 } });
  await page.keyboard.press('9');
  await expect(page.locator('#scenes .scene-btn').nth(8)).toHaveAttribute('aria-pressed', 'true');
});

test("scènes : de l'iPhone au grand écran la bande ne déborde pas la page, les moniteurs gardent leur rang et une largeur de 168 à 226 px", async ({ page }) => {
  await open(page);
  for (const [w, h] of [[390, 844], [820, 1180], [1180, 820], [1440, 900], [2560, 1080]] as const) {
    await page.setViewportSize({ width: w, height: h });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `page ${w}`).toBe(true);
    const bs = await page.locator('#scenes .scene-btn').evaluateAll((l) => l.map((e) => { const r = e.getBoundingClientRect(); return [r.x, r.width, r.height] as number[]; }));
    for (const [x, lw, hh] of bs) {
      expect(lw, `largeur à ${w}`).toBeGreaterThanOrEqual(167.5);
      expect(lw, `largeur max à ${w}`).toBeLessThanOrEqual(226.5);
      expect(hh).toBeGreaterThanOrEqual(44);
      expect(x).toBeGreaterThanOrEqual(0);
    }
    for (let i = 1; i < bs.length; i++) expect(bs[i]![0], `rang à ${w}`).toBeGreaterThan(bs[i - 1]![0]!);
    const nav = await page.locator('#scenes').evaluate((e) => ({ s: e.scrollWidth, c: e.clientWidth }));
    // La bande occupe la colonne du Résultat : elle ne tient sans défiler que dans une colonne de 1068 px au moins.
    if (w >= 2560) expect(nav.s, `pas de défilement à ${w}`).toBeLessThanOrEqual(nav.c + 1);
  }
});

test('scènes : captures de la bande (PC, iPad portrait et paysage, iPhone)', async ({ page }) => {
  await open(page);
  for (const [nom, w, h] of [['pc', 1440, 900], ['ipad-portrait', 820, 1180], ['ipad-paysage', 1180, 820], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.locator('#scenes').screenshot({ path: `${shots}/bande-scenes-${nom}.png` });
  }
});

test('scènes : l\'avertissement de webcam absente reste visible sur sa vignette', async ({ page }) => {
  await open(page, '?webcam=0');
  const b = sceneBtn(page, 'Jeu + Webcam');
  const mark = b.locator('.avert');
  await expect(mark).toHaveCount(1);
  await expect(mark).toBeVisible();
  const m = await docBox(mark);
  const v = await docBox(b.locator('.vignette'));
  expect(m.x).toBeGreaterThanOrEqual(v.x);
  expect(m.x + m.width).toBeLessThanOrEqual(v.x + v.width + 0.5);
  expect(m.y).toBeGreaterThanOrEqual(v.y);
  expect(m.y + m.height).toBeLessThanOrEqual(v.y + v.height + 0.5);
});

test('scènes : la vignette de la scène choisie suit les modifications du Plan', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await expect(sceneBtn(page, 'Jeu').locator('.bloc')).toHaveCount(1);
  await ajouterCalque(page, 'chrono');
  await expect(sceneBtn(page, 'Jeu').locator('.bloc')).toHaveCount(2);
  await expect(sceneBtn(page, 'Jeu').locator('.bloc[data-type="countdown"]')).toHaveCount(1);
  await page.locator('#outil-supprimer').click();
  await expect(sceneBtn(page, 'Jeu').locator('.bloc')).toHaveCount(1);
});

// ---------------------------------------------------------------------------
// Calques et réglage de l'élément (reprise Régie, lot R1)

const rang = (page: Page, i: number) => page.locator('#calques > li.calque-item').nth(i);

test('calques : un rang par élément, le plus haut de l\'empilement en premier, avec son icône, son libellé et sa pastille', async ({ page }) => {
  await open(page);
  const rangs = page.locator('#calques > li.calque-item');
  await expect(rangs).toHaveCount(3);
  // Le texte du résumé suit la police et la taille ; la taille du second texte est ajustée au cadre, elle varie d'un pixel selon les polices de la machine.
  const lignes = await rangs.evaluateAll((els) => els.map((e) => [e.querySelector('.calque-bouton')!.textContent, (e.querySelector('.calque-detail')?.textContent ?? null)?.replace(/^(Segoe UI · )(?:11[3-6]) px$/, '$1~114 px') ?? null]));
  expect(lignes).toEqual([['Bienvenue', 'Segoe UI · 90 px'], ['Compte à rebours', '5 min'], ['Le direct commence bientôt', 'Segoe UI · ~114 px']]);
  await expect(rang(page, 0).locator('.calque-bouton')).toHaveAccessibleName('Texte : Bienvenue');
  await expect(rangs.locator('.calque-icone svg')).toHaveCount(3);
  await sceneBtn(page, 'Jeu + Webcam').click();
  const l2 = await page.locator('#calques > li.calque-item').evaluateAll((els) => els.map((e) => [e.querySelector('.calque-bouton')!.textContent, e.querySelector('.calque-detail')?.textContent ?? null]));
  expect(l2).toEqual([['Webcam', ''], ['Écran', '']]);
  // Les lignes de calque : le nom (qui déplie) et l'interrupteur afficher / masquer ; les fixes ont aussi leur pastille.
  await expect(page.locator('#calques > li.calque-item button')).toHaveCount(4);
  await expect(page.locator('#calques .calque-interrupteur')).toHaveCount(5); // Tchat, Alerte de sub, Webcam, Écran, Son du jeu
});

test('calques : cliquer un rang sélectionne l\'élément du Plan et inversement, Échap désélectionne', async ({ page }) => {
  await open(page);
  // Rang -> Plan : le deuxième rang (haut en bas) est le compte à rebours, indice 2.
  await rang(page, 1).locator('.calque-bouton').click();
  await expect(rang(page, 1)).toHaveAttribute('aria-current', 'true');
  await expect(page.locator('#cadre .item[data-kind="countdown"]')).toHaveAttribute('data-selected', 'true');
  await expect(rang(page, 0)).not.toHaveAttribute('aria-current', 'true');
  expect(await page.locator('#calques > li[aria-current="true"]').count()).toBe(1);
  // Plan -> rang.
  await page.keyboard.press('Escape');
  await selectItem(page, 'text');
  await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(1);
  await expect(page.locator('#calques > li[aria-current="true"] .calque-nom')).toHaveText(/Le direct commence/);
  // Échap désélectionne partout.
  await page.keyboard.press('Escape');
  await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(0);
  await expect(page.locator('#cadre .item[data-selected="true"]')).toHaveCount(0);
  // Rang sélectionné : fond et contour d'accent.
  await rang(page, 2).locator('.calque-bouton').click();
  await expect.poll(async () => sRGB(await rang(page, 2).evaluate((e) => getComputedStyle(e).backgroundColor))).toBe('rgba(169, 139, 255, 0.14)');
  await expect.poll(async () => sRGB(await rang(page, 2).evaluate((e) => getComputedStyle(e).boxShadow))).toMatch(/rgba\(169, 139, 255, 0\.5\) 0px 0px 0px 1.5px inset/);
  // Le focus clavier reste sur le rang cliqué.
  await expect(rang(page, 2).locator('.calque-bouton')).toBeFocused();
});

test('calques : le clavier sélectionne un rang (Entrée) et Suppr supprime l\'élément sélectionné', async ({ page }) => {
  await open(page);
  await rang(page, 0).locator('.calque-bouton').focus();
  await page.keyboard.press('Enter');
  await expect(rang(page, 0)).toHaveAttribute('aria-current', 'true');
  await expect(page.locator('#cadre .item[data-selected="true"]')).toHaveCount(1);
  await page.keyboard.press('Delete');
  await expect(page.locator('#cadre .item')).toHaveCount(3);
  await expect(page.locator('#calques > li.calque-item')).toHaveCount(2);
  expect((await lastSaved(page)).items).toHaveLength(3);
});

test('calques : le réglage de l\'élément est dans sa ligne dépliée, sous son nom, quel que soit l\'élément', async ({ page }) => {
  await open(page);
  for (const i of [0, 1, 2]) {
    await rang(page, i).locator('.calque-bouton').click();
    const ligne = await docBox(rang(page, i).locator('.calque-ligne'));
    const r = await docBox(page.locator('#outils-actif'));
    expect(r.y).toBeGreaterThanOrEqual(ligne.y + ligne.height - 1);
    expect(await rang(page, i).locator('#outils-actif').count()).toBe(1);
  }
  // Le texte se règle là : champ, puis le rang suit la saisie.
  await rang(page, 0).locator('.calque-bouton').click();
  await page.locator('#outil-champ').fill('Salut');
  await expect(rang(page, 0).locator('.calque-bouton')).toHaveText('Salut');
  await expect(page.locator('#outil-champ')).toBeFocused();
  // Un compte à rebours : les minutes se règlent par la pastille de la ligne (plus de champ), qui suit.
  await rang(page, 1).locator('.calque-bouton').click();
  await expect(page.locator('#outil-champ')).toBeHidden();
  await rang(page, 1).locator('.pastille-duree').click();
  await page.locator('.duree-menu [data-minutes="10"]').click();
  await expect(rang(page, 1).locator('.calque-detail')).toHaveText('10 min');
  // Le Fond n'est plus un rang : son menu est dans la section Scène, sans rien déplier.
  await expect(page.locator('#scene-reglages #theme-bouton')).toBeVisible();
  // Webcam : Miroir.
  await sceneBtn(page, 'Jeu + Webcam').click();
  await rang(page, 0).locator('.calque-bouton').click();
  await expect(page.locator('#outil-miroir')).toBeVisible();
});

test('calques : rang de 36 px à la souris et 44 px au toucher, zone de clic de 44 px au moins', async ({ page }, info) => {
  await open(page);
  const attendu = info.project.name === 'main-desktop' ? 36 : 44;
  for (const li of await page.locator('#calques > li.calque').all()) {
    const b = await docBox(li.locator('.calque-ligne'));
    expect(b.height).toBe(attendu);
    expect((await hit(li.locator('.calque-bouton'))).height).toBeGreaterThanOrEqual(43.9);
  }
});

// ---------------------------------------------------------------------------
// Structure pleine fenêtre (reprise Régie, lot R1)

test('structure : à 2560 x 1080 la vidéo Résultat dépasse 1100 px et la page ne défile pas en largeur', async ({ page }) => {
  await page.setViewportSize({ width: 2560, height: 1080 });
  await open(page);
  expect((await box(page.locator('#resultat-cadre'))).width).toBeGreaterThanOrEqual(1100);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  expect(await page.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight)).toBe(true);
});

for (const [w, h] of [[1440, 900], [1280, 600], [3440, 1440]] as const) {
  test(`structure : à ${w} x ${h} le Résultat et la bande de scènes tiennent dans la fenêtre sans défilement`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page);
    const res = await box(page.locator('#resultat-cadre'));
    const scenes = await box(page.locator('#scenes'));
    expect(res.y + res.height).toBeLessThanOrEqual(h + 0.5);
    expect(scenes.y + scenes.height).toBeLessThanOrEqual(h + 0.5);
    expect(res.x + res.width).toBeLessThanOrEqual(w + 0.5);
    expect(await page.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight)).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    // La bande est sous la vidéo : à 600 px de haut il reste moins de place pour elle.
    expect(res.width).toBeGreaterThan(180);
  });
}

test('Plan : étiquettes en casse normale, Archivo 500, 12 px, sans interlettrage', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  const etiquettes = page.locator('#cadre .etiquette');
  await expect(etiquettes).toHaveText(['Écran', 'Webcam']);
  for (const e of await etiquettes.all()) {
    const st = await e.evaluate((el) => { const c = getComputedStyle(el); return { t: c.textTransform, l: c.letterSpacing, w: c.fontWeight, s: c.fontSize, f: c.fontFamily }; });
    expect(st.t).toBe('none');
    expect(st.l).toBe('normal');
    expect(st.w).toBe('500');
    expect(st.s).toBe('12px');
    expect(st.f).toContain('Archivo');
  }
});

test('Plan : Calques juste sous le cadre, puis la barre d\'ajout ; le vide va en bas de la colonne', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  const zone = await docBox(page.locator('#scene-zone'));
  const calques = await docBox(page.locator('#calques'));
  const bloc = await docBox(page.locator('.calques-zone'));
  expect(calques.y - (zone.y + zone.height)).toBeGreaterThanOrEqual(0);
  expect(calques.y - (zone.y + zone.height)).toBeLessThan(24 + 56 + 44); // l'en-tête de la fiche (44 px) et, sous le titre Calques, sa légende sur deux lignes au plus sont entre le cadre et la liste
  expect(bloc.y - (zone.y + zone.height)).toBeLessThan(12.5);
  // La barre d'ajout suit la liste, sans vide entre les deux.
  const ajout = await docBox(page.locator('#ajouter'));
  expect(ajout.y - (calques.y + calques.height)).toBeLessThan(40);
  // Rien ne déborde de la colonne, la page ne défile pas.
  const vue = await docBox(page.locator('#vue-plan'));
  expect(ajout.y + ajout.height).toBeLessThanOrEqual(vue.y + vue.height + 1);
  expect(await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)).toBeLessThanOrEqual(0);
});

test('Plan : avec douze éléments c\'est la liste des calques qui défile, pas la page', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  for (let i = 0; i < 8; i += 1) {
    await ajouterCalque(page, 'texte');
  }
  // Douze éléments dont le Fond, qui n'est plus un rang : onze rangs de calques.
  await expect(page.locator('#calques .calque:not(.calque-tchat):not(.calque-alerte)')).toHaveCount(11);
  expect(await page.evaluate(() => document.documentElement.scrollHeight - window.innerHeight)).toBeLessThanOrEqual(0);
  const liste = page.locator('#calques');
  expect(await liste.evaluate((e) => e.scrollHeight > e.clientHeight)).toBe(true);
  // « Ajouter un calque » défile avec la liste (spec « Scène et Raccourci défilent ») : on l'atteint en bas de la liste, sans que la page défile.
  await liste.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  const vue = await docBox(page.locator('#vue-plan'));
  const ajout = await docBox(page.locator('#ajouter'));
  expect(ajout.y + ajout.height).toBeLessThanOrEqual(vue.y + vue.height + 1);
  const zone = await docBox(page.locator('#scene-zone'));
  const calques = await docBox(liste);
  expect(calques.y - (zone.y + zone.height)).toBeLessThan(24 + 56 + 44); // l'en-tête de la fiche (44 px) et la légende des calques (sur sa propre ligne) sont entre le cadre et la liste
});

test('mixeur : les boutons On et Off ne portent que leur libellé (la colonne de 70 px ne loge pas une icône en plus)', async ({ page }) => {
  await open(page);
  for (const id of ['muet-mic', 'muet-bureau']) {
    await expect(page.locator(`#${id} svg`)).toHaveCount(0);
    await expect(page.locator(`#${id}`)).toHaveText('On');
  }
});

test('structure : iPad portrait, ordre vertical Résultat, Scènes, Mixeur, Plan', async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
  await open(page);
  const y = (sel: string) => page.locator(sel).evaluate((e) => e.getBoundingClientRect().top + window.scrollY);
  const ys = [await y('#vue-resultat'), await y('#scenes'), await y('#console'), await y('#vue-plan')];
  expect(ys).toEqual([...ys].sort((a, b) => a - b));
  expect(new Set(ys.map((v) => Math.round(v))).size).toBe(4);
});

for (const [w, h] of [[1440, 900], [820, 1180], [390, 844]] as const) {
  test(`structure : à ${w} px, l'ajout est en bas de la fiche du Plan et Démarrer le direct reste à droite de la barre du haut`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page);
    await expect(page.locator('#vue-plan .calques-zone #ajouter')).toHaveCount(1);
    await expect(page.locator('#vue-plan .vue-entete .btn')).toHaveCount(0);
    const d = await box(page.locator('#direct'));
    const barre = await box(page.locator('.entete'));
    expect(d.x + d.width).toBeGreaterThan(barre.x + barre.width - 40);
    expect(d.y).toBeLessThan(barre.y + barre.height);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  });
}

test('Résultat : le rectangle est signalé en pixels physiques et suit la taille et le défilement', async ({ page }) => {
  await open(page);
  await expect.poll(async () => (await frameCalls(page)).length).toBeGreaterThan(0);
  const dpr = await page.evaluate(() => window.devicePixelRatio);
  const check = async () => {
    const f = (await frameCalls(page)).at(-1)!;
    const b = (await page.locator('#resultat-cadre').boundingBox())!;
    expect(Math.abs(f.x - Math.round(b.x * dpr))).toBeLessThanOrEqual(1);
    expect(Math.abs(f.y - Math.round(b.y * dpr))).toBeLessThanOrEqual(1);
    expect(Math.abs(f.width - Math.round(b.width * dpr))).toBeLessThanOrEqual(1);
    expect(Math.abs(f.height - Math.round(b.height * dpr))).toBeLessThanOrEqual(1);
    expect(f.visible).toBe(true);
  };
  await expect.poll(async () => {
    const f = (await frameCalls(page)).at(-1)!;
    return f.visible && f.width > 0;
  }).toBe(true);
  await check();
  // Redimensionnement de la fenêtre : un nouveau rectangle part, sans attendre.
  const n = (await frameCalls(page)).length;
  await page.setViewportSize({ width: 1250, height: 860 });
  await expect.poll(async () => (await frameCalls(page)).length).toBeGreaterThan(n);
  await page.waitForTimeout(400);
  await check();
  // Défilement : le rectangle bouge avec la page, puis revient.
  await page.setViewportSize({ width: 800, height: 500 });
  await page.waitForTimeout(400);
  const avant = (await frameCalls(page)).at(-1)!;
  await page.evaluate(() => window.scrollBy(0, 120));
  await expect.poll(async () => (await frameCalls(page)).at(-1)!.y).toBeLessThan(avant.y);
  // Entièrement hors de la zone visible : masqué.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await page.evaluate(() => window.scrollTo(0, 0));
  await expect.poll(async () => (await frameCalls(page)).at(-1)!.y).toBe(avant.y);
});

test('Résultat : masqué tant qu\'un menu ou une boîte de dialogue recouvre le cadre, rétabli ensuite', async ({ page }) => {
  await open(page);
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
  await page.evaluate(() => {
    const d = document.createElement('div');
    d.id = 'boite-test';
    d.setAttribute('role', 'dialog');
    d.style.cssText = 'position:fixed;inset:0;background:rgba(0,0,0,.4);z-index:50';
    document.body.append(d);
  });
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(false);
  await page.evaluate(() => document.getElementById('boite-test')!.remove());
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
  // Une boîte qui ne touche pas le cadre ne le masque pas.
  await page.evaluate(() => {
    const d = document.createElement('div');
    d.id = 'boite-loin';
    d.setAttribute('role', 'dialog');
    d.style.cssText = 'position:fixed;inset-block-end:0;inset-inline-start:0;inline-size:10px;block-size:10px';
    document.body.append(d);
  });
  await page.waitForTimeout(500);
  expect((await frameCalls(page)).at(-1)!.visible).toBe(true);
});

test('le Résultat est toujours dans la fenêtre principale : une fenêtre détachée annoncée par le backend est refermée et le cadre repart', async ({ page }) => {
  await open(page);
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
  expect((await calls(page, 'close_preview_window')).length).toBe(0);
  await page.evaluate(() => void (window as unknown as { __mock: { openPreviewWindow(): Promise<void> } }).__mock.openPreviewWindow());
  await expect.poll(async () => (await calls(page, 'close_preview_window')).length, { timeout: 9000 }).toBe(1);
  await expect(page.locator('#resultat-etat')).toHaveText('');
  await expect.poll(async () => (await frameCalls(page)).at(-1)?.visible).toBe(true);
});

// ---------------------------------------------------------------------------
// Scènes animées : Fond, menu Thème, Pause

test('la scène Pause existe avant Fin, avec fond, titre, sous-titre, « Retour dans » et compte à rebours de 5 minutes', async ({ page }) => {
  await open(page);
  const names = await sceneNames(page);
  expect(names.indexOf('Pause')).toBe(names.indexOf('Fin') - 1);
  await sceneBtn(page, 'Pause').click();
  await expect(page.locator('#cadre .item')).toHaveCount(5);
  await expect(item(page, 'background')).toHaveCount(1);
  await expect(item(page, 'countdown')).toHaveText('05:00');
  await expect(page.locator('#cadre .item[data-kind="text"]').nth(2)).toHaveText('Retour dans');
  expect(await calls(page, 'apply_scene')).toEqual([{ cmd: 'apply_scene', args: { name: 'Pause' } }]);
});

test('le Fond est plein cadre, au plus bas, sans poignée ni déplacement ; son affiche est en fond discret', async ({ page }) => {
  await open(page);
  const fond = item(page, 'background');
  const f = await box(frame(page));
  const b = await box(fond);
  expect(Math.abs(b.width - f.width)).toBeLessThan(2);
  expect(Math.abs(b.height - f.height)).toBeLessThan(2);
  await expect(fond.locator('img.fond-affiche')).toHaveCount(1);
  expect(await fond.locator('img.fond-affiche').evaluate((i) => Number(getComputedStyle(i).opacity))).toBeLessThan(0.6);
  expect(await page.locator('#cadre .item').first().getAttribute('data-kind')).toBe('background');
  // Un glissement ne le déplace pas et n'enregistre rien.
  await page.mouse.move(f.x + 6, f.y + f.height - 6);
  await page.mouse.down();
  await page.mouse.move(f.x + 100, f.y + f.height - 80, { steps: 5 });
  await page.mouse.up();
  expect(await calls(page, 'save_scene')).toEqual([]);
  await expect(fond).toHaveAttribute('data-selected', 'true');
  await expect(fond.locator('.poignee')).toHaveCount(0);
  // Les flèches du clavier ne le bougent pas non plus.
  await fond.focus();
  await page.keyboard.press('ArrowRight');
  expect(await calls(page, 'save_scene')).toEqual([]);
});

test('menu Thème du Fond : encoche, une ligne par thème avec affiche, un clic choisit et enregistre', async ({ page }) => {
  await open(page);
  // Le menu du thème est dans la section Scène, toujours visible ; une scène sans Fond y lit « Aucun ».
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#theme-bouton')).toHaveCount(1);
  await expect(page.locator('#theme-bouton')).toBeVisible();
  await expect(page.locator('#theme-bouton')).toContainText('Aucun');
  await sceneBtn(page, 'Démarrage').click();
  const bouton = page.locator('#theme-bouton');
  await expect(bouton).toBeVisible();
  await expect(page.locator('#outil-champ')).toBeHidden();
  await expect(bouton).toContainText('Nocturne');
  await bouton.click();
  const menu = page.locator('#theme-menu');
  await expect(menu).toBeVisible();
  await settled(bouton);
  await insideViewport(page, menu, 'menu Thème');
  const notch = await menu.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { content: b.content, clip: b.clipPath, w: parseFloat(b.width) };
  });
  expect(notch.content).not.toBe('none');
  expect(notch.clip).toContain('polygon');
  const lignes = menu.locator('.theme-ligne');
  await expect(lignes).toHaveCount(2);
  await expect(lignes.first().locator('img.theme-affiche')).toHaveCount(1);
  await expect(menu.locator('[aria-selected="true"]')).toContainText('Nocturne');
  for (const l of await lignes.all()) expect((await hit(l)).height).toBeGreaterThanOrEqual(44);
  // Un clic choisit le thème, referme le menu et enregistre la scène.
  await menu.locator('[data-theme="aurore"]').click();
  await expect(menu).toBeHidden();
  await expect(bouton).toContainText('Aurore');
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Démarrage');
  expect(saved.items[0]!.kind).toEqual({ type: 'Background', theme: 'aurore', clip: 'starting' });
  // Les autres scènes gardent leur thème.
  await sceneBtn(page, 'Pause').click();
  await expect(bouton).toContainText('Nocturne');
});

async function selectBackground(page: Page): Promise<void> {
  const f = await box(frame(page));
  await page.mouse.click(f.x + 6, f.y + f.height - 6);
  await expect(page.locator('#theme-bouton')).toBeVisible();
}

test('menu Thème : « Importer… » est la dernière ligne, sous un filet, cible de 44 px', async ({ page }) => {
  await open(page);
  await selectBackground(page);
  await page.locator('#theme-bouton').click();
  const menu = page.locator('#theme-menu');
  await settled(page.locator('#theme-bouton'));
  const importer = menu.locator('#theme-importer');
  await expect(importer).toHaveText('Importer…');
  await expect(menu.locator('hr.filet')).toHaveCount(1);
  expect((await hit(importer)).height).toBeGreaterThanOrEqual(44);
  const order = await menu.evaluate((e) => [...e.children].map((c) => c.tagName + (c.id ? '#' + c.id : '')));
  expect(order.slice(-2)).toEqual(['HR', 'BUTTON#theme-importer']);
  await insideViewport(page, menu, 'menu Thème');
});

test('import de fond réussi : chargement sans changer la largeur, thème appliqué et enregistré, menu refermé', async ({ page }) => {
  await open(page, '?latence=400');
  await selectBackground(page);
  const bouton = page.locator('#theme-bouton');
  await bouton.click();
  await settled(bouton);
  const importer = page.locator('#theme-importer');
  const avant = (await box(importer)).width;
  await importer.click();
  await expect(importer).toHaveAttribute('aria-busy', 'true');
  expect(Math.abs((await box(importer)).width - avant)).toBeLessThan(1);
  await expect(page.locator('#theme-menu')).toBeHidden();
  await expect(bouton).toContainText('Arcade');
  expect(await calls(page, 'import_background')).toEqual([{ cmd: 'import_background', args: { path: 'C:\\Fonds\\arcade.zip' } }]);
  const saved = await lastSaved(page);
  expect(saved.items[0]!.kind).toEqual({ type: 'Background', theme: 'arcade', clip: 'starting' });
  // Le thème importé est proposé au prochain affichage du menu.
  await bouton.click();
  await expect(page.locator('#theme-menu [data-theme="arcade"]')).toHaveCount(1);
  await expect(page.locator('#alerte')).toBeHidden();
});

test('import de fond refusé : le message s\'affiche, le thème ne change pas', async ({ page }) => {
  await open(page, '?import=refus');
  await selectBackground(page);
  const bouton = page.locator('#theme-bouton');
  await bouton.click();
  await page.locator('#theme-importer').click();
  await expect(page.locator('#alerte')).toContainText('Pack refusé');
  await expect(bouton).toContainText('Nocturne');
  await expect(page.locator('#theme-importer')).not.toHaveAttribute('aria-busy', 'true');
});

test('import de fond annulé : ni message ni changement, le menu reste ouvert', async ({ page }) => {
  await open(page, '?import=annule');
  await selectBackground(page);
  const bouton = page.locator('#theme-bouton');
  await bouton.click();
  await page.locator('#theme-importer').click();
  await expect(page.locator('#theme-importer')).not.toHaveAttribute('aria-busy', 'true');
  expect(await calls(page, 'import_background')).toEqual([]);
  await expect(page.locator('#alerte')).toBeHidden();
  await expect(bouton).toContainText('Nocturne');
  await expect(page.locator('#theme-menu')).toBeVisible();
});

// ---------------------------------------------------------------------------
// Mise à jour de l'application

const majLigne = (page: Page) => page.locator('#maj-ligne');

test('mise à jour : rien n\'est proposé quand l\'application est à jour, la recherche à la main dit « à jour »', async ({ page }) => {
  await open(page, '?maj=jour&latence=300');
  await expect(page.locator('#maj-point')).toBeHidden();
  await page.locator('#reglages-bouton').click();
  await expect(majLigne(page)).toBeHidden();
  const chercher = page.locator('#maj-chercher');
  await expect(chercher).toHaveText('Rechercher une mise à jour');
  expect((await hit(chercher)).height).toBeGreaterThanOrEqual(44);
  await expect(page.locator('#maj-resultat')).toBeHidden();
  await chercher.click();
  await expect(chercher).toHaveAttribute('aria-busy', 'true');
  await expect(page.locator('#maj-resultat')).toHaveText('StreamLight est à jour (v0.1.21).');
  await expect(chercher).not.toHaveAttribute('aria-busy', 'true');
  expect(await calls(page, 'check_update')).toHaveLength(1);
  await expect(majLigne(page)).toBeHidden();
});

test('mise à jour : recherche impossible sans réseau, et recherche qui trouve une version', async ({ page }) => {
  await open(page, '?maj=hors');
  await page.locator('#reglages-bouton').click();
  await page.locator('#maj-chercher').click();
  await expect(page.locator('#maj-resultat')).toHaveText('Recherche impossible : vérifiez la connexion à Internet.');
  await expect(page.locator('#alerte')).toBeHidden();
  await expect(page.locator('#maj-point')).toBeHidden();
});

test('mise à jour : une version trouvée à la main apparaît en tête du menu avec le point', async ({ page }) => {
  await open(page, '?maj=nouvelle');
  await page.locator('#reglages-bouton').click();
  await expect(majLigne(page)).toBeHidden();
  await page.locator('#maj-chercher').click();
  await expect(page.locator('#maj-resultat')).toHaveText('Mise à jour disponible : v0.1.22.');
  await expect(majLigne(page)).toBeVisible();
  await expect(page.locator('#maj-point')).toBeVisible();
});

test('mise à jour : point sur Paramètres et ligne en tête du menu, 44 px, un clic lance l\'installation sans changer de place', async ({ page }) => {
  await open(page, '?maj=disponible');
  await expect(page.locator('#maj-point')).toBeVisible();
  await expect(page.locator('#reglages-bouton')).toHaveAccessibleName(/Paramètres.*mise à jour/);
  await page.locator('#reglages-bouton').click();
  const ligne = majLigne(page);
  await expect(ligne).toHaveText('Mettre à jour vers v0.1.22');
  const premier = await page.locator('#reglages-panneau').evaluate((e) => (e.firstElementChild as HTMLElement).id);
  expect(premier).toBe('maj-ligne');
  expect((await hit(ligne)).height).toBeGreaterThanOrEqual(44);
  await insideViewport(page, page.locator('#reglages-panneau'), 'menu Paramètres');
  const avant = await box(ligne);
  await ligne.click();
  expect(await calls(page, 'install_update')).toHaveLength(1);
  await expect(ligne).toHaveText(/Téléchargement… 40 %|Installation…/);
  await expect(ligne).toHaveText('Installation…', { timeout: 5000 });
  const apres = await box(ligne);
  expect(Math.abs(apres.y - avant.y)).toBeLessThan(1);
  expect(Math.abs(apres.x - avant.x)).toBeLessThan(1);
});

test('mise à jour : pendant un direct la ligne est inactive et le dit', async ({ page }) => {
  await open(page, '?maj=disponible');
  await page.locator('#reglages-bouton').click();
  const avant = await box(majLigne(page));
  await page.locator('#reglages-bouton').click();
  await direct(page).click();
  await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true');
  await page.locator('#reglages-bouton').click();
  const ligne = majLigne(page);
  await expect(ligne).toHaveText('Mise à jour vers v0.1.22 après le direct', { timeout: 6000 });
  await expect(ligne).toHaveAttribute('aria-disabled', 'true');
  const apres = await box(ligne);
  expect(Math.abs(apres.y - avant.y)).toBeLessThan(1);
  await ligne.click({ force: true });
  expect(await calls(page, 'install_update')).toEqual([]);
});

test('mise à jour : un échec d\'installation affiche son message et la ligne redevient utilisable', async ({ page }) => {
  await open(page, '?maj=echec');
  await page.locator('#reglages-bouton').click();
  await majLigne(page).click();
  await expect(page.locator('#alerte')).toContainText('empreinte', { timeout: 6000 });
  await expect(majLigne(page)).toHaveText('Mettre à jour vers v0.1.22');
  await expect(majLigne(page)).not.toHaveAttribute('aria-disabled', 'true');
});

test('mise à jour : au premier démarrage de la nouvelle version, l\'installation est annoncée une seule fois', async ({ page }) => {
  await open(page, '?maj=installee');
  await expect(page.locator('#avis-texte')).toHaveText('Mise à jour vers v0.1.22 installée.');
  await expect(page.locator('#avis')).toBeVisible();
  await page.locator('#avis-fermer').click();
  await expect(page.locator('#avis')).toBeHidden();
  await page.waitForTimeout(1200);
  await expect(page.locator('#avis')).toBeHidden();
});

test('Paramètres : « Couper le micro en Pause » est désactivé par défaut, se règle et s\'enregistre', async ({ page }) => {
  await open(page);
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#pause-muet');
  await expect(bouton).toBeVisible();
  await expect(bouton).toHaveAttribute('aria-checked', 'false');
  expect((await hit(bouton)).height).toBeGreaterThanOrEqual(44);
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-checked', 'true');
  expect(await calls(page, 'set_pause_mute')).toEqual([{ cmd: 'set_pause_mute', args: { enabled: true } }]);
  await bouton.click();
  await expect(bouton).toHaveAttribute('aria-checked', 'false');
  expect((await calls(page, 'set_pause_mute')).at(-1)!.args).toEqual({ enabled: false });
});

// ---------------------------------------------------------------------------
// Régie R1, tâche 1 : jetons, Archivo, bouton

test('habillage : Archivo, sombre seul, bouton de 28 px à la souris et 36 px au toucher (--h-compact, charte des formes)', async ({ page }, info) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await open(page);
  const body = await page.evaluate(() => ({
    famille: getComputedStyle(document.body).fontFamily,
    fond: getComputedStyle(document.body).backgroundColor,
    police: document.fonts.check('600 16px Archivo'),
    schema: getComputedStyle(document.documentElement).colorScheme,
    familles: ['h1', 'h2', '.btn'].map((q) => getComputedStyle(document.querySelector(q)!).fontFamily),
  }));
  expect(body.famille.startsWith('Archivo')).toBe(true);
  expect(body.police).toBe(true);
  expect(body.fond).toBe('rgb(35, 37, 40)');
  expect(body.schema).toBe('dark');
  for (const f of body.familles) expect(f).not.toMatch(/Fraunces|Inter/);
  const h = (await box(page.locator('#fiche-renommer'))).height;
  expect(h).toBe(info.project.name === 'main-desktop' ? 28 : 36);
});

// ---------------------------------------------------------------------------
// Musique des scènes d'attente

async function ajouterMusique(page: Page, indice: number): Promise<void> {
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-fichier]').nth(indice).click();
}


test('musique : la ligne Musique des calques ouvre le choix du fichier du dossier et en pose un, sans boîte dans le Plan', async ({ page }) => {
  await open(page);
  const avant = await page.locator('#cadre .item').count();
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  // La pastille de la ligne porte le fichier : rien ne se déplie pour le choisir.
  await expect(page.locator('#outils-actif')).toBeHidden();
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await page.locator('#musique-bouton').click();
  const menu = page.locator('#musique-menu');
  await expect(menu.locator('[role="option"]')).toHaveText(['Aucune', 'Attente douce.mp3', 'Ambiance.ogg', 'Générique de fin.wav']);
  await expect(menu.getByRole('button', { name: 'Ajouter des musiques…' })).toBeVisible();
  await insideViewport(page, menu, 'menu des musiques');
  for (const f of await menu.locator('.btn').all()) expect((await hit(f)).height).toBeGreaterThanOrEqual(44);
  await menu.locator('[data-fichier="Ambiance.ogg"]').click();
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Démarrage');
  expect(saved.items.at(-1)!.kind).toEqual({ type: 'Music', file: 'Ambiance.ogg' });
  await expect(page.locator('#cadre .item')).toHaveCount(avant);
  await expect(page.locator('#cadre .item[data-kind="music"]')).toHaveCount(0);
  await expect(page.locator('#musique-nom')).toHaveText('Ambiance.ogg');
  // Musique n'est plus une ligne des calques : c'est un réglage de la section Scène, sans interrupteur ni chevron.
  await expect(page.locator('#calques > li').filter({ hasText: /^Musique/ })).toHaveCount(0);
  await expect(page.locator('#scene-reglages #musique-bouton')).toBeVisible();
  await expect(page.locator('#outils-actif')).toBeHidden();
});

test('musique : le réglage est un menu du fichier avec encoche, le choix est enregistré ; « Aucune » retire la musique', async ({ page }) => {
  await open(page);
  await ajouterMusique(page, 0);
  const bouton = page.locator('#musique-bouton');
  await expect(bouton).toContainText('Attente douce.mp3');
  await expect(bouton).toHaveAttribute('aria-expanded', 'false');
  await bouton.click();
  const menu = page.locator('#musique-menu');
  await expect(menu).toBeVisible();
  await settled(bouton);
  await insideViewport(page, menu, 'menu du fichier de musique');
  const notch = await menu.evaluate((e) => {
    const b = getComputedStyle(e, '::before');
    return { content: b.content, clip: b.clipPath, w: parseFloat(b.width), h: parseFloat(b.height) };
  });
  expect(notch.content).not.toBe('none');
  expect(notch.clip).toContain('polygon');
  expect(notch.w).toBeGreaterThan(0);
  expect(notch.h).toBeGreaterThan(0);
  await expect(menu.locator('[role="option"]')).toHaveText(['Aucune', 'Attente douce.mp3', 'Ambiance.ogg', 'Générique de fin.wav']);
  await expect(menu.locator('[role="option"][aria-selected="true"]')).toHaveText('Attente douce.mp3');
  await menu.locator('.btn', { hasText: 'Générique de fin.wav' }).click();
  await expect(menu).toBeHidden();
  await expect(bouton).toContainText('Générique de fin.wav');
  await expect(page.locator('#musique-nom')).toHaveText('Générique de fin.wav');
  const saved = await lastSaved(page);
  expect(saved.items.filter((i) => i.kind.type === 'Music').map((i) => i.kind)).toEqual([{ type: 'Music', file: 'Générique de fin.wav' }]);
  // « Aucune » (la ligne ne se déplie pas, il n'y a plus de Supprimer) : la musique disparaît de la scène et des Calques.
  await bouton.click();
  await page.locator('#musique-menu [data-aucune]').click();
  await expect(page.locator('#calques > li .calque-detail', { hasText: 'Générique de fin.wav' })).toHaveCount(0);
  expect((await lastSaved(page)).items.some((i) => i.kind.type === 'Music')).toBe(false);
});

test('musique : « Ajouter des musiques… » ajoute les fichiers choisis à la liste, qui reste ouverte, et rouvre le même dossier la fois suivante', async ({ page }) => {
  await open(page, '?musiques=aucune');
  await page.locator('#musique-bouton').click();
  const menu = page.locator('#musique-menu');
  await expect(menu.locator('[data-fichier]')).toHaveCount(0);
  const ajouter = menu.getByRole('button', { name: 'Ajouter des musiques…' });
  expect((await hit(ajouter)).height).toBeGreaterThanOrEqual(44);
  await ajouter.click();
  await expect(menu.locator('[data-fichier]')).toHaveText(['Choubidou wha.mp3', 'Lofi.ogg']);
  await expect(menu).toBeVisible();
  await insideViewport(page, menu, 'menu des musiques');
  expect((await calls(page, 'add_music')).map((c) => c.args)).toEqual([{ paths: ['D:\\Sons\\Choubidou wha.mp3', 'D:\\Sons\\Lofi.ogg'] }]);
  await ajouter.click();
  await expect.poll(async () => (await calls(page, 'pick_music_files')).map((c) => c.args)).toEqual([{ dossier: null }, { dossier: 'D:\\Sons' }]);
  await menu.locator('[data-fichier="Lofi.ogg"]').click();
  await expect(page.locator('#musique-nom')).toHaveText('Lofi.ogg');
});

test('musique : sélecteur annulé, rien ne change ; fichier refusé, le message s\'affiche et les autres sont dans la liste', async ({ page }) => {
  await open(page, '?import=annule');
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-ajouter').click();
  await expect(page.locator('#musique-menu [data-fichier]')).toHaveCount(3);
  expect(await calls(page, 'add_music')).toHaveLength(0);
  await open(page, '?import=refus');
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-ajouter').click();
  await expect(page.locator('#alerte')).toContainText('gros.wav');
  await expect(page.locator('#musique-menu [data-fichier]')).toHaveCount(5);
});

test('musique : la croix retire un fichier de la liste, et de la scène qui le joue ; un fichier d\'une autre scène est refusé avec son nom', async ({ page }) => {
  await open(page, '?scene=Pause');
  await ajouterMusique(page, 0);
  await page.locator('#musique-bouton').click();
  const menu = page.locator('#musique-menu');
  const croix = menu.locator('[data-retirer="Ambiance.ogg"]');
  expect((await hit(croix)).height).toBeGreaterThanOrEqual(44);
  await croix.click();
  await expect(menu.locator('[data-fichier]')).toHaveText(['Attente douce.mp3', 'Générique de fin.wav']);
  await expect(page.locator('#musique-nom')).toHaveText('Attente douce.mp3');
  await menu.locator('[data-retirer="Attente douce.mp3"]').click();
  await expect(menu.locator('[data-fichier]')).toHaveText(['Générique de fin.wav']);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(sceneBtn(page, 'Pause').locator('.vignette-musique')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await ajouterMusique(page, 0);
  await sceneBtn(page, 'Fin').click();
  await page.locator('#musique-bouton').click();
  await menu.locator('[data-retirer]').click();
  await expect(page.locator('#alerte')).toContainText('Pause');
  await expect(menu.locator('[data-fichier]')).toHaveCount(1);
});

test('musique : la barre d\'ajout n\'a pas d\'entrée Musique ; « Aucune » retire la musique et garde le réglage, à la même place sur toutes les scènes', async ({ page }) => {
  await open(page);
  await expect(page.locator('#ajouter').getByRole('button', { name: 'Musique' })).toHaveCount(0);
  const places: number[] = [];
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(page.locator('#musique-bouton'), `${nom} : réglage Musique`).toBeVisible();
    await expect(page.locator('#musique-nom')).toHaveText(nom === 'Démarrage' ? /.+/ : 'Aucune');
    places.push(Math.round((await docBox(page.locator('#musique-bouton'))).y - (await docBox(page.locator('#scene-reglages'))).y));
  }
  expect(new Set(places).size, 'même place dans la section Scène, dans toutes les scènes').toBe(1);
  await ajouterMusique(page, 0);
  await expect(page.locator('#tranche-musique')).toBeVisible();
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-aucune]').click();
  expect((await lastSaved(page)).items.some((i) => i.kind.type === 'Music')).toBe(false);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(page.locator('#tranche-musique')).toBeHidden();
});

test('musique : la vignette de la scène montre une petite note de musique au trait dans un coin, sans bloc ajouté', async ({ page }) => {
  await open(page);
  const vig = sceneBtn(page, 'Démarrage').locator('.vignette');
  const blocs = await vig.locator('.bloc').count();
  await expect(vig.locator('.vignette-musique')).toHaveCount(0);
  await ajouterMusique(page, 0);
  const note = vig.locator('.vignette-musique');
  await expect(note).toHaveCount(1);
  await expect(vig.locator('.bloc')).toHaveCount(blocs);
  const v = await docBox(vig);
  const n = await docBox(note);
  expect(n.width).toBeGreaterThan(8);
  expect(n.width).toBeLessThan(v.width / 4);
  // Dans le coin bas gauche, entièrement dans la vignette.
  expect(n.x).toBeGreaterThanOrEqual(v.x);
  expect(n.y + n.height).toBeLessThanOrEqual(v.y + v.height + 0.5);
  expect(n.x + n.width / 2).toBeLessThan(v.x + v.width / 3);
  expect(n.y + n.height / 2).toBeGreaterThan(v.y + (v.height * 2) / 3);
  // Dessin au trait : formes sans remplissage, contour visible.
  const trait = await note.locator('svg > *').evaluateAll((els) => els.map((e) => ({ fill: getComputedStyle(e).fill, stroke: getComputedStyle(e).stroke })));
  expect(trait.length).toBeGreaterThan(0);
  for (const t of trait) {
    expect(t.fill).toBe('none');
    expect(t.stroke).not.toBe('none');
  }
  await expect(sceneBtn(page, 'Jeu').locator('.vignette-musique')).toHaveCount(0);
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-aucune]').click();
  await expect(vig.locator('.vignette-musique')).toHaveCount(0);
});

test('musique : la tranche Musique n\'apparaît que si une scène contient une musique, sans déplacer Micro ni Jeu, et les trois tranches tiennent dans la console', async ({ page }) => {
  await open(page);
  const tranche = page.locator('#tranche-musique');
  await expect(tranche).toBeHidden();
  const mic = page.locator('#console .tranche[data-canal="Mic"]');
  const jeu = page.locator('#console .tranche[data-canal="Desktop"]');
  const micAvant = await docBox(mic);
  const jeuAvant = await docBox(jeu);
  await ajouterMusique(page, 0);
  await expect(tranche).toBeVisible();
  const micApres = await docBox(mic);
  const jeuApres = await docBox(jeu);
  for (const k of ['x', 'y', 'width', 'height'] as const) {
    expect(micApres[k], `Micro ${k}`).toBeCloseTo(micAvant[k], 0);
    expect(jeuApres[k], `Jeu ${k}`).toBeCloseTo(jeuAvant[k], 0);
  }
  // Trois tranches côte à côte, entièrement dans la console, sans défilement horizontal.
  const musique = await docBox(tranche);
  const consoleBox = await docBox(page.locator('#console'));
  expect(Math.abs(musique.y - micApres.y)).toBeLessThanOrEqual(1);
  expect(musique.x).toBeGreaterThan(jeuApres.x + jeuApres.width - 1);
  expect(musique.x + musique.width).toBeLessThanOrEqual(consoleBox.x + consoleBox.width + 0.5);
  expect(await page.locator('#console').evaluate((e) => e.scrollWidth <= e.clientWidth + 1)).toBe(true);
  // Chaque tranche : curseur, bouton et vumètre entièrement dans sa colonne ; textes non coupés au-delà de leur boîte.
  for (const t of [mic, jeu, tranche]) {
    const b = await docBox(t);
    for (const sel of ['.fader', '.vu', '.btn-muet', '.valeur']) {
      const c = await docBox(t.locator(sel));
      expect(c.x, `${sel} bord gauche`).toBeGreaterThanOrEqual(b.x - 0.5);
      expect(c.x + c.width, `${sel} bord droit`).toBeLessThanOrEqual(b.x + b.width + 0.5);
    }
  }
  // Graduation en dB une seule fois, à gauche des tranches.
  await expect(page.locator('#console .tranche-echelle')).toHaveCount(1);
  await expect(page.locator('#console .tranche-graduation')).toHaveCount(0);
  const echelle = await docBox(page.locator('#console .tranche-echelle'));
  expect(echelle.x + echelle.width).toBeLessThanOrEqual(micApres.x + 1);
  // Même hauteur de corps pour les trois tranches : la graduation est alignée sur chacune.
  const hauteurs = await page.locator('#console .tranche:visible .tranche-corps').evaluateAll((els) => els.map((e) => Math.round(e.getBoundingClientRect().height)));
  expect(new Set(hauteurs).size).toBe(1);
  expect(Math.round((await docBox(page.locator('#console .tranche-echelle'))).height)).toBe(hauteurs[0]);
  mkdirSync(shots, { recursive: true });
  await page.locator('#console').screenshot({ path: `${shots}/${test.info().project.name}-mixeur-trois-tranches.png` });
  await audit44(page, 'mixeur à trois tranches');
  // Supprimer la seule musique : la tranche disparaît.
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-aucune]').click();
  await expect(tranche).toBeHidden();
});

test('musique : la tranche a son curseur, sa coupure et son vumètre ; sans musique à l\'antenne, niveaux à zéro et pas de signal', async ({ page }) => {
  await open(page);
  await ajouterMusique(page, 0);
  const curseur = page.locator('#vol-musique');
  await expect(curseur).toHaveAttribute('aria-orientation', 'vertical');
  await expect(curseur).toHaveValue('100');
  await expect(page.locator('#vol-musique-val')).toHaveText('100');
  await curseur.fill('40');
  await expect(page.locator('#vol-musique-val')).toHaveText('40');
  await expect.poll(async () => (await calls(page, 'set_volume')).at(-1)?.args).toEqual({ channel: 'Music', v: 0.4 });
  // Vumètre : mêmes composants que les autres tranches, valeur lue sur le moteur.
  const niveau = page.locator('#niveau-musique');
  await expect(niveau).toHaveAttribute('role', 'meter');
  await expect(page.locator('#niveau-musique .vu-barre')).toHaveCount(2);
  await expect.poll(async () => Number(await niveau.getAttribute('aria-valuenow'))).toBe(-36);
  await expect(page.locator('#niveau-musique-db')).toHaveText('-36 dB');
  // Coupure : On ou Off, transmise au moteur.
  const muet = page.locator('#muet-musique');
  expect((await hit(muet)).height).toBeGreaterThanOrEqual(43.9);
  await expect(muet).toHaveText('On');
  await muet.click();
  await expect(muet).toHaveAttribute('aria-pressed', 'true');
  await expect(muet).toHaveText('Off');
  expect((await calls(page, 'set_muted')).at(-1)!.args).toEqual({ channel: 'Music', muted: true });
  await expect.poll(async () => Number(await niveau.getAttribute('aria-valuenow')), { timeout: 6000 }).toBe(-60);
  await muet.click();
  await expect(muet).toHaveText('On');
  // Les autres canaux ne sont pas touchés par la musique.
  await expect(page.locator('#muet-mic')).toHaveAttribute('aria-pressed', 'false');
  await expect(page.locator('#vol-mic')).toHaveValue('80');
  // Une scène sans musique à l'antenne : « pas de signal », barres éteintes ; la tranche reste (une autre scène a une musique).
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#niveau-musique-db')).toHaveText('pas de signal');
  await expect(niveau).toHaveAttribute('data-absent', 'true');
  await expect(page.locator('#tranche-musique')).toBeVisible();
  await sceneBtn(page, 'Démarrage').click();
  await expect(niveau).toHaveAttribute('data-absent', 'false');
});

test('musique : un scenes.json existant sans musique ne montre aucune tranche ni aucune note', async ({ page }) => {
  await open(page);
  await expect(page.locator('#tranche-musique')).toBeHidden();
  await expect(page.locator('#console .tranche:visible')).toHaveCount(2);
  await expect(page.locator('.vignette-musique')).toHaveCount(0);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
});

// ---------------------------------------------------------------------------
// Tchat à l'antenne (bouton, boîte commune dans le Plan, rang dans les calques)

const bascule = (page: Page) => page.locator('#calques > li.calque-tchat .calque-interrupteur');
const boite = (page: Page) => page.locator('#cadre .tchat-boite');
const rangTchat = (page: Page) => page.locator('#calques > li.calque-tchat');
const chatCalls = (page: Page) => calls(page, 'set_chat_layer');
type Layer = { shown: boolean; x: number; y: number; w: number; h: number };

test('tchat : l\'interrupteur de la ligne Tchat bascule Afficher / Masquer, sans bouton dans le Résultat', async ({ page }) => {
  await open(page);
  await expect(bascule(page)).toHaveAttribute('role', 'switch');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  await expect(bascule(page)).toHaveAccessibleName('Afficher le tchat');
  await expect(page.locator('#vue-resultat .vue-entete button')).toHaveCount(0);
  const largeurMasque = (await docBox(bascule(page))).width;
  await bascule(page).click();
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  expect((await docBox(bascule(page))).width).toBe(largeurMasque);
  expect(((await chatCalls(page)).at(-1)!.args as { layer: Layer }).layer).toMatchObject({ shown: true, x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
  await bascule(page).click();
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  expect(((await chatCalls(page)).at(-1)!.args as { layer: Layer }).layer.shown).toBe(false);
  expect((await hit(bascule(page))).height).toBeGreaterThanOrEqual(43.9);
});

test('tchat : masqué, rien dans le Plan et la ligne Tchat est là, éteinte ; affiché, la boîte apparaît', async ({ page }) => {
  await open(page);
  await expect(boite(page)).toHaveCount(0);
  await expect(rangTchat(page)).toHaveCount(1);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  await bascule(page).click();
  await expect(boite(page)).toBeVisible();
  const g = await boite(page).evaluate((e) => [e.style.left, e.style.top, e.style.width, e.style.height]);
  expect(g).toEqual(['2%', '52%', '26%', '44%']);
  await expect(rangTchat(page)).toHaveCount(1);
  await expect(page.locator('#calques > li.calque').first()).toHaveClass(/calque-tchat/);
  await expect(rangTchat(page).locator('.calque-bouton')).toHaveText('Tchat');
  await expect(rangTchat(page).locator('.calque-detail')).toHaveCount(0);
  // Toujours au-dessus des éléments de la scène.
  const z = await page.evaluate(() => {
    const b = document.querySelector('#cadre .tchat-boite') as HTMLElement;
    const zs = [...document.querySelectorAll<HTMLElement>('#cadre .item')].map((e) => Number(getComputedStyle(e).zIndex) || 0);
    return [Number(getComputedStyle(b).zIndex) || 0, Math.max(...zs)];
  });
  expect(z[0]).toBeGreaterThan(z[1]!);
  // Pas dans les vignettes.
  await expect(page.locator('#scenes .tchat-boite, #scenes [data-kind="tchat"]')).toHaveCount(0);
});

test('tchat : affiché au démarrage quand l\'état enregistré le dit, et même géométrie dans chaque scène', async ({ page }) => {
  await open(page, '?tchat=1');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  await expect(boite(page)).toBeVisible();
  const avant = await boite(page).evaluate((e) => e.getAttribute('style'));
  await sceneBtn(page, 'Jeu').click();
  await expect(boite(page)).toBeVisible();
  expect(await boite(page).evaluate((e) => e.getAttribute('style'))).toBe(avant);
  await sceneBtn(page, 'Pause').click();
  expect(await boite(page).evaluate((e) => e.getAttribute('style'))).toBe(avant);
  // Les rangs ordinaires restent ceux de la scène, sous « Tchat ».
  await expect(page.locator('#calques > li:not(.calque-tchat)')).not.toHaveCount(0);
});

test('tchat : glisser la boîte l\'enregistre une seule fois, à la fin du geste, pour toutes les scènes', async ({ page }) => {
  await open(page, '?tchat=1');
  const avant = (await chatCalls(page)).length;
  const b = await box(boite(page));
  const cx = b.x + b.width / 2;
  const cy = b.y + b.height / 2;
  await page.mouse.move(cx, cy);
  await page.mouse.down();
  await page.mouse.move(cx + 40, cy - 30, { steps: 5 });
  await page.mouse.move(cx + 80, cy - 60, { steps: 5 });
  expect((await chatCalls(page)).length, 'rien n\'est enregistré pendant le geste').toBe(avant);
  await page.mouse.up();
  const apres = await chatCalls(page);
  expect(apres.length).toBe(avant + 1);
  const l = (apres.at(-1)!.args as { layer: Layer }).layer;
  expect(l.shown).toBe(true);
  expect(l.x).toBeGreaterThan(0.02);
  expect(l.y).toBeLessThan(0.52);
  expect(l.w).toBeCloseTo(0.26, 5);
  // La nouvelle place vaut pour la scène suivante.
  await sceneBtn(page, 'Jeu').click();
  const g = await boite(page).evaluate((e) => parseFloat(e.style.left) / 100);
  expect(g).toBeCloseTo(l.x, 3);
});

test('tchat : une poignée redimensionne la boîte et la boîte reste dans le cadre', async ({ page }) => {
  await open(page, '?tchat=1');
  await boite(page).click();
  const se = boite(page).locator('.poignee[data-handle="se"]');
  const p = await box(se);
  await page.mouse.move(p.x + p.width / 2, p.y + p.height / 2);
  await page.mouse.down();
  await page.mouse.move(p.x + 400, p.y + 400, { steps: 6 });
  await page.mouse.up();
  const l = ((await chatCalls(page)).at(-1)!.args as { layer: Layer }).layer;
  expect(l.w).toBeGreaterThan(0.26);
  expect(l.x + l.w).toBeLessThanOrEqual(1 + 1e-9);
  expect(l.y + l.h).toBeLessThanOrEqual(1 + 1e-9);
});

test('tchat : le rang se sélectionne, aucun Supprimer, et Suppr ne retire pas la boîte', async ({ page }) => {
  await open(page, '?tchat=1');
  await rangTchat(page).locator('.calque-bouton').click();
  await expect(rangTchat(page)).toHaveAttribute('aria-current', 'true');
  await expect(boite(page)).toHaveAttribute('data-selected', 'true');
  // Le tchat n'a ni réglage ni Supprimer : sa ligne ne se déplie pas.
  await expect(page.locator('#outil-supprimer')).toBeHidden();
  await expect(page.locator('#outils-actif')).toBeHidden();
  const avant = (await calls(page, 'save_scene')).length;
  await page.keyboard.press('Delete');
  await expect(boite(page)).toBeVisible();
  expect((await calls(page, 'save_scene')).length).toBe(avant);
  // Sélectionner un élément du Plan désélectionne le tchat, et inversement.
  await selectItem(page, 'text');
  await expect(boite(page)).toHaveAttribute('data-selected', 'false');
  await expect(rangTchat(page)).not.toHaveAttribute('aria-current', 'true');
  await page.keyboard.press('Escape');
  await expect(page.locator('#cadre .item[data-selected="true"]')).toHaveCount(0);
});

test('tchat : masquer le tchat retire la boîte et désélectionne la ligne, qui reste là', async ({ page }) => {
  await open(page, '?tchat=1');
  await rangTchat(page).locator('.calque-bouton').click();
  await bascule(page).click();
  await expect(boite(page)).toHaveCount(0);
  await expect(rangTchat(page)).toHaveCount(1);
  await expect(rangTchat(page)).not.toHaveAttribute('aria-current', 'true');
  await expect(page.locator('#outil-supprimer')).toBeHidden();
});

// ---------------------------------------------------------------- glisser une scène vers le Stream Deck

const scenePressed = (page: Page) => page.locator('#scenes .scene-btn[aria-pressed="true"]').getAttribute('data-scene');

/** Un point hors de la bande des scènes, à `gap` px de son bord, resté dans la fenêtre. */
async function outsideStrip(page: Page, gap: number): Promise<{ x: number; y: number }> {
  const strip = await page.locator('#scenes').evaluate((e) => {
    const r = e.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  });
  const vp = page.viewportSize()!;
  const cx = strip.x + strip.width / 2;
  if (strip.y - gap >= 0) return { x: cx, y: strip.y - gap };
  if (strip.y + strip.height + gap <= vp.height) return { x: cx, y: strip.y + strip.height + gap };
  throw new Error('aucun point hors de la bande dans la fenêtre');
}

test('glisser : une vignette tirée hors de la bande lance le glisser natif du fichier raccourci de la scène, avec son icône', async ({ page }) => {
  await open(page);
  const jeu = sceneBtn(page, 'Jeu');
  const b = await box(jeu);
  const dehors = await outsideStrip(page, 40);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(dehors.x, dehors.y, { steps: 6 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  const drag = (await calls(page, 'start_drag'))[0]!.args as { item: string[]; icon: string };
  expect(drag.item).toEqual(['C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\Jeu.url']);
  expect(drag.icon).toMatch(/^data:image\/png;base64,[A-Za-z0-9+/=]{100,}$/);
  // Le fichier est demandé pour la bonne scène, et l'icône (la vignette en PNG) est enregistrée pour elle avant le glisser.
  expect((await calls(page, 'scene_shortcut')).map((c) => c.args)).toEqual([{ id: 'jeu' }]);
  const icones = await calls(page, 'set_scene_icon');
  expect(icones.map((c) => (c.args as { id: string }).id)).toEqual(['jeu']);
  expect((icones[0]!.args as { png: string }).png).toMatch(/^[A-Za-z0-9+/=]{100,}$/);
  const ordre = (await calls(page)).map((c) => c.cmd).filter((c) => ['set_scene_icon', 'scene_shortcut', 'start_drag'].includes(c));
  expect(ordre.at(-1)).toBe('start_drag');
  // Tirer n'est pas choisir : la scène à l'antenne ne change pas.
  expect(await calls(page, 'apply_scene')).toEqual([]);
  expect(await scenePressed(page)).toBe('Démarrage');
});

test('glisser : l\'icône est un PNG carré de 256 pixels', async ({ page }) => {
  await open(page);
  const b = await box(sceneBtn(page, 'Pause'));
  const dehors = await outsideStrip(page, 40);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(dehors.x, dehors.y, { steps: 4 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  const png = (await calls(page, 'set_scene_icon'))[0]!.args as { png: string };
  const taille = await page.evaluate(
    (data) =>
      new Promise<{ w: number; h: number }>((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve({ w: img.naturalWidth, h: img.naturalHeight });
        img.onerror = () => reject(new Error('PNG illisible'));
        img.src = `data:image/png;base64,${data}`;
      }),
    png.png,
  );
  expect(taille).toEqual({ w: 256, h: 256 });
});

test('glisser : un clic sans mouvement montre toujours la scène et ne lance aucun glisser', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await expect(sceneBtn(page, 'Jeu')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).map((c) => c.args)).toEqual([{ name: 'Jeu' }]);
  expect(await calls(page, 'start_drag')).toEqual([]);
  expect(await calls(page, 'scene_shortcut')).toEqual([]);
});

test('glisser : un déplacement qui reste dans la bande, ou qui dépasse à peine son bord, ne fait rien', async ({ page }) => {
  await open(page);
  const a = await box(sceneBtn(page, 'Jeu'));
  const c = await box(sceneBtn(page, 'Webcam'));
  // Jusqu'à une autre vignette, dans la bande.
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(c.x + c.width / 2, c.y + c.height / 2, { steps: 8 });
  await page.mouse.up();
  // Quelques pixels au-delà du bord : un geste hésitant n'est pas un glisser.
  const presque = await outsideStrip(page, 3);
  await page.mouse.move(a.x + a.width / 2, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(presque.x, presque.y, { steps: 4 });
  await page.mouse.up();
  expect(await calls(page, 'start_drag')).toEqual([]);
  expect(await calls(page, 'scene_shortcut')).toEqual([]);
  expect(await calls(page, 'apply_scene')).toEqual([]);
  expect(await scenePressed(page)).toBe('Démarrage');
});

test('glisser : un glisser lancé ne se relance pas à chaque mouvement', async ({ page }) => {
  await open(page);
  const b = await box(sceneBtn(page, 'Fin'));
  const dehors = await outsideStrip(page, 40);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(dehors.x, dehors.y, { steps: 5 });
  await page.mouse.move(dehors.x + 30, dehors.y, { steps: 5 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  expect(await calls(page, 'start_drag')).toHaveLength(1);
});

test('glisser : la ligne « Ouvrir le dossier des raccourcis » est toujours au même endroit du menu Paramètres', async ({ page }) => {
  const rangees = async (query: string) => {
    await open(page, query);
    await page.locator('#reglages-bouton').click();
    const menu = page.locator('#reglages-panneau');
    await expect(menu).toBeVisible();
    return menu.locator('dl > div > dt').allTextContents();
  };
  const sansMaj = await rangees('');
  expect(sansMaj).toEqual(['Écran', 'Caméra', 'Micro', 'Vocal', 'Format', 'Encodage', 'En pause', 'Stream Deck', 'iPad', 'Version 0.1.21']);
  expect(await rangees('?maj=disponible')).toEqual(sansMaj);
  const bouton = page.getByRole('button', { name: 'Ouvrir le dossier des raccourcis' });
  await expect(bouton).toBeVisible();
  expect((await hit(bouton)).height).toBeGreaterThanOrEqual(44);
  await insideViewport(page, page.locator('#reglages-panneau'), 'menu Paramètres');
  await bouton.click();
  expect(await calls(page, 'open_shortcuts_folder')).toHaveLength(1);
});

test('adresse reçue : une adresse de scène connue change la scène affichée, comme un clic sur la vignette', async ({ page }) => {
  await open(page);
  expect(await scenePressed(page)).toBe('Démarrage');
  await page.evaluate(() => (window as unknown as { __mock: { receiveSceneUrl(u: string): void } }).__mock.receiveSceneUrl('streamlight://scene/pause'));
  await expect(sceneBtn(page, 'Pause')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).map((c) => c.args)).toEqual([{ name: 'Pause' }]);
  expect(await calls(page, 'take_scene_request')).not.toHaveLength(0);
});

test('adresse reçue : une scène inconnue ou une adresse mal formée ne change rien et n\'affiche aucune erreur', async ({ page }) => {
  await open(page);
  for (const url of ['streamlight://scene/n-existe-pas', 'streamlight://scene/', 'streamlight://autre/jeu', 'streamlight://scene/Jeu']) {
    await page.evaluate((u) => (window as unknown as { __mock: { receiveSceneUrl(u: string): void } }).__mock.receiveSceneUrl(u), url);
  }
  await expect.poll(async () => (await calls(page, 'take_scene_request')).length).toBeGreaterThanOrEqual(1);
  expect(await calls(page, 'apply_scene')).toEqual([]);
  expect(await scenePressed(page)).toBe('Démarrage');
  await expect(page.locator('#avis')).toBeHidden();
});

test('adresse reçue : application fermée, la scène demandée au lancement est montrée dès l\'ouverture', async ({ page }) => {
  await open(page, '?demande=fin');
  await expect(sceneBtn(page, 'Fin')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).map((c) => c.args)).toEqual([{ name: 'Fin' }]);
});


// Retouches de la Régie : boutons On / Off du mixeur
test('mixeur : les boutons On / Off ont la géométrie des boutons, la même typographie et ne débordent ni dans un état ni dans l\'autre', async ({ page }) => {
  await open(page);
  await ajouterMusique(page, 0);
  await expect(page.locator('#tranche-musique')).toBeVisible();
  const ref = await page.locator('#fiche-renommer').evaluate((e) => {
    const c = getComputedStyle(e);
    return { famille: c.fontFamily, taille: c.fontSize, graisse: c.fontWeight, etirement: c.fontStretch, variation: c.fontVariationSettings };
  });
  for (const [id, nom] of [['muet-mic', 'Micro'], ['muet-bureau', 'Jeu'], ['muet-musique', 'Musique']] as const) {
    const b = page.locator(`#${id}`);
    const largeurs: number[] = [];
    for (const [etat, libelle] of [['false', 'On'], ['true', 'Off']] as const) {
      if ((await b.getAttribute('aria-pressed')) !== etat) await b.click();
      await expect(b).toHaveAttribute('aria-pressed', etat);
      await expect(b).toHaveText(libelle);
      const m = await b.evaluate((e) => {
        const c = getComputedStyle(e), s = e.querySelector('span')!;
        const r = e.getBoundingClientRect(), t = s.getBoundingClientRect();
        return {
          debord: e.scrollWidth - e.clientWidth, debordTexte: s.scrollWidth - s.clientWidth,
          largeur: r.width, margeTexte: r.right - t.right, margeDebut: t.left - r.left,
          famille: c.fontFamily, taille: c.fontSize, graisse: c.fontWeight, etirement: c.fontStretch, variation: c.fontVariationSettings, hauteur: parseFloat(c.height),
          rayon: parseFloat(c.borderTopLeftRadius),
        };
      });
      expect(m.debord, `${nom} ${libelle} déborde`).toBeLessThanOrEqual(0);
      expect(m.debordTexte, `${nom} ${libelle} texte coupé`).toBeLessThanOrEqual(0);
      expect(m.margeTexte, `${nom} ${libelle} marge côté texte`).toBeGreaterThanOrEqual(8);
      expect(m.margeDebut, `${nom} ${libelle} marge côté début`).toBeGreaterThanOrEqual(8);
      expect(Math.abs(m.margeDebut - m.margeTexte), `${nom} ${libelle} texte centré`).toBeLessThanOrEqual(1);
      expect(m.rayon, `${nom} arrondi doux (0,28 x hauteur)`).toBeCloseTo(Math.round(0.28 * m.hauteur), 0);
      expect({ famille: m.famille, taille: m.taille, graisse: m.graisse, etirement: m.etirement, variation: m.variation }, `${nom} typographie`)
        .toEqual(ref);
      expect((await hit(b)).height, `${nom} cible tactile`).toBeGreaterThanOrEqual(44);
      largeurs.push(m.largeur);
    }
    expect(largeurs[1], `${nom} : même largeur On et Off`).toBeCloseTo(largeurs[0], 1);
    const colonne = await docBox(page.locator(`#console .tranche:has(#${id})`));
    const bb = await docBox(b);
    expect(bb.x).toBeGreaterThanOrEqual(colonne.x - 0.5);
    expect(bb.x + bb.width).toBeLessThanOrEqual(colonne.x + colonne.width + 0.5);
  }
  const mm = await Promise.all(['muet-mic', 'muet-bureau', 'muet-musique'].map((id) => docBox(page.locator(`#${id}`))));
  expect(mm[1].width).toBeCloseTo(mm[0].width, 1);
  expect(mm[2].width).toBeCloseTo(mm[0].width, 1);
  expect(await page.locator('#console').evaluate((e) => e.scrollWidth <= e.clientWidth + 1)).toBe(true);
});

// Retouches de la Régie : musique sur les six scènes livrées (la ligne Musique des calques)
test('musique : chacune des six scènes livrées reçoit une musique par sa ligne des calques, avec sa tranche, puis la retire sans toucher aux autres', async ({ page }) => {
  await open(page);
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(sceneBtn(page, nom)).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('#musique-nom'), `${nom} : Aucune avant l'ajout`).toHaveText(nom === 'Démarrage' ? /.+/ : 'Aucune');
    if (nom !== 'Démarrage') await ajouterMusique(page, 0);
    if (nom !== 'Démarrage') {
      const saved = await lastSaved(page);
      expect(saved.name).toBe(nom);
      expect(saved.items.filter((i) => i.kind.type === 'Music'), `${nom} : une seule musique`).toHaveLength(1);
    }
    await expect(sceneBtn(page, nom).locator('.vignette-musique')).toHaveCount(nom === 'Démarrage' ? 0 : 1);
  }
  await sceneBtn(page, 'Démarrage').click();
  await ajouterMusique(page, 0);
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(sceneBtn(page, nom).locator('.vignette-musique'), `${nom} : note sur la vignette`).toHaveCount(1);
    await expect(page.locator('#musique-nom'), `${nom} : fichier affiché`).not.toHaveText('Aucune');
    await expect(page.locator('#tranche-musique')).toBeVisible();
  }
  await sceneBtn(page, 'Pause').click();
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-aucune]').click();
  await expect(sceneBtn(page, 'Pause').locator('.vignette-musique')).toHaveCount(0);
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(sceneBtn(page, 'Fin').locator('.vignette-musique')).toHaveCount(1);
});

test('vignettes : un bloc plein cadre n\'a ni liseré ni rayon propres, un bloc en médaillon garde son liseré, concentrique à la vignette', async ({ page }) => {
  await open(page);
  const plein = sceneBtn(page, 'Webcam').locator('.bloc[data-type="webcam"]');
  const st = await plein.evaluate((e) => {
    const c = getComputedStyle(e), v = getComputedStyle(e.parentElement!);
    return { ombre: c.boxShadow, bord: c.borderTopWidth, rayon: c.borderTopLeftRadius, rayonVignette: v.borderTopLeftRadius, rogne: v.overflow };
  });
  expect(st.ombre).toBe('none');
  expect(st.bord).toBe('0px');
  expect(st.rayon).toBe('0px');
  expect(st.rogne).toBe('hidden');
  expect(st.rayonVignette, 'la vignette prend le rayon de la carte sur ses coins communs (--r-rang)').toBe('10px');
  const med = sceneBtn(page, 'Jeu + Webcam').locator('.bloc[data-type="webcam"]');
  const m = await med.evaluate((e) => ({ ombre: getComputedStyle(e).boxShadow, rayon: parseFloat(getComputedStyle(e).borderTopLeftRadius) }));
  expect(m.ombre).not.toBe('none');
  expect(m.rayon, 'miniature fidèle du Plan : angles vifs (charte des formes)').toBe(0);
  const jeu = await sceneBtn(page, 'Jeu').locator('.bloc[data-type="screen"]').evaluate((e) => ({ ombre: getComputedStyle(e).boxShadow, rayon: getComputedStyle(e).borderTopLeftRadius }));
  expect(jeu.rayon).toBe('0px');
});

// Retouches de la Régie 2 : la vidéo du Résultat reste centrée et aussi grande que possible
for (const [w, h] of [[1440, 900], [1280, 600], [2560, 1080]] as const) {
  test(`résultat : à ${w} x ${h}, pour plusieurs positions du séparateur, la vidéo est centrée et aussi grande que la place libre le permet`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page);
    for (const x of [5, w / 2, w - 5]) {
      const c = centre(await docBox(page.locator('#separateur')));
      const p = await pointer(page, 'mouse');
      await p.down(c.x, c.y);
      await p.move(x, c.y);
      await p.up();
      await p.detach();
      await settled(page.locator('#resultat-cadre'));
      const zone = await docBox(page.locator('.moniteur-zone'));
      const cadre = await docBox(page.locator('#resultat-cadre'));
      const onair = await docBox(page.locator('#on-air'));
      const flux = await docBox(page.locator('#flux'));
      const gauche = cadre.x - zone.x;
      const droite = zone.x + zone.width - (cadre.x + cadre.width);
      expect(Math.abs(gauche - droite), `marges égales (séparateur vers ${x})`).toBeLessThanOrEqual(1);
      expect(Math.abs(cadre.width / cadre.height - 16 / 9)).toBeLessThan(0.02);
      const libreH = zone.height - onair.height - flux.height;
      const limiteLargeur = Math.abs(cadre.width - zone.width) <= 1;
      const limiteHauteur = Math.abs(cadre.height - libreH) <= 1.5;
      expect(limiteLargeur || limiteHauteur, `une dimension atteint la place libre (séparateur vers ${x})`).toBe(true);
      expect(Math.abs(onair.width - cadre.width), 'ON AIR à la largeur du cadre').toBeLessThanOrEqual(1);
      expect(Math.abs(flux.width - cadre.width), 'ligne d\'état à la largeur du cadre').toBeLessThanOrEqual(1);
      expect(Math.abs(flux.x - cadre.x), 'ligne d\'état alignée').toBeLessThanOrEqual(1);
      const vue = await docBox(page.locator('#vue-resultat'));
      expect(cadre.y + cadre.height + flux.height, 'la vidéo et sa ligne d\'état restent dans leur volet').toBeLessThanOrEqual(vue.y + vue.height + 1);
      expect(cadre.x).toBeGreaterThanOrEqual(vue.x - 0.5);
      expect(cadre.x + cadre.width).toBeLessThanOrEqual(vue.x + vue.width + 0.5);
    }
  });
}

// Son du jeu : coupé ou non par chaque scène (section Scène, sous « Musique »)

test('son du jeu : actif par défaut, coupé par scène, enregistré avec elle et visible dans le mixeur', async ({ page }) => {
  await open(page);
  const son = page.getByRole('switch', { name: 'Son du jeu' });
  await expect(son).toBeChecked();
  await expect(page.locator('#muet-bureau')).toHaveText('On');
  expect((await hit(son)).height).toBeGreaterThanOrEqual(43.9);
  const m = await docBox(page.locator('#musique-bouton'));
  const s = await docBox(son);
  const t = await docBox(page.locator('#transition-bouton'));
  expect(Math.abs(s.x - m.x), 'même abscisse que les autres réglages').toBeLessThanOrEqual(1);
  expect(s.y).toBeGreaterThan(m.y);
  expect(s.y).toBeLessThan(t.y);
  await son.click();
  await expect(son).not.toBeChecked();
  expect(await lastSaved(page)).toMatchObject({ name: 'Démarrage', gameMuted: true });
  await expect(page.locator('#muet-bureau')).toHaveText('Off');
  await sceneBtn(page, 'Jeu').click();
  await expect(son).toBeChecked();
  await expect(page.locator('#muet-bureau')).toHaveText('On');
  await sceneBtn(page, 'Démarrage').click();
  await expect(son).not.toBeChecked();
  await son.click();
  expect('gameMuted' in (await lastSaved(page))).toBe(false);
});

// Transitions : une par scène, jouée à l'arrivée (réglage « Transition » de la section Scène, sous « Musique »)

test('transition : le réglage Transition est toujours là, juste sous Musique, à la même place dans les six scènes, avec Aucune par défaut', async ({ page }) => {
  await open(page);
  const places: number[] = [];
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(page.locator('#transition-bouton'), `${nom} : réglage Transition`).toBeVisible();
    await expect(page.locator('#transition-nom')).toHaveText('Aucune');
    const m = await docBox(page.locator('#musique-bouton'));
    const t = await docBox(page.locator('#transition-bouton'));
    expect(t.y, `${nom} : sous Musique`).toBeGreaterThan(m.y + m.height - 1);
    places.push(Math.round(t.y - (await docBox(page.locator('#scene-reglages'))).y));
  }
  expect(new Set(places).size, 'même place dans la section Scène, dans toutes les scènes').toBe(1);
  expect((await hit(page.locator('#transition-bouton'))).height).toBeGreaterThanOrEqual(43.9);
});

test('transition : la pastille de la ligne propose Aucune, Tuiles, Briques ; le choix est enregistré avec la scène et relu', async ({ page }) => {
  await open(page);
  await expect(page.locator('#outils-actif')).toBeHidden();
  await expect(page.locator('#transition-nom')).toHaveText('Aucune');
  await page.locator('#transition-bouton').click();
  const menu = page.locator('#transition-menu');
  await expect(menu.locator('[role="option"]')).toHaveText(['Aucune', 'Tuiles', 'Briques', 'Faisceau', 'Glissement', 'Rubans', 'Vent de sable', 'Éclat de soleil', 'Éclipse', 'Mirage', 'Arcade Remix']);
  await insideViewport(page, menu, 'menu des transitions');
  for (const f of await menu.locator('.btn').all()) expect((await hit(f)).height).toBeGreaterThanOrEqual(44);
  await menu.locator('[data-transition="briques"]').click();
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Démarrage');
  expect(saved.transition).toBe('briques');
  await expect(page.locator('#transition-nom')).toHaveText('Briques');
  await expect(page.locator('#transition-bouton')).toContainText('Briques');
  // Relue : une autre scène garde la sienne (Aucune), et en revenant on retrouve Briques.
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#transition-nom')).toHaveText('Aucune');
  await sceneBtn(page, 'Démarrage').click();
  await expect(page.locator('#transition-nom')).toHaveText('Briques');
  // « Aucune » retire le champ du fichier enregistré.
  await page.locator('#transition-bouton').click();
  await page.locator('#transition-menu [data-transition=""]').click();
  const sans = await lastSaved(page);
  expect('transition' in sans).toBe(false);
  await expect(page.locator('#transition-nom')).toHaveText('Aucune');
});

test('transition : Faisceau et Glissement se choisissent dans le menu et sont enregistrés avec la scène', async ({ page }) => {
  await open(page);
  for (const [id, nom] of [['faisceau', 'Faisceau'], ['glissement', 'Glissement']] as const) {
    await page.locator('#transition-bouton').click();
    await page.locator(`#transition-menu [data-transition="${id}"]`).click();
    const saved = await lastSaved(page);
    expect(saved.name).toBe('Démarrage');
    expect(saved.transition).toBe(id);
    await expect(page.locator('#transition-nom')).toHaveText(nom);
    await expect(page.locator('#transition-bouton')).toContainText(nom);
  }
  // Relue : une autre scène garde la sienne (Aucune), et en revenant on retrouve Glissement.
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#transition-nom')).toHaveText('Aucune');
  await sceneBtn(page, 'Démarrage').click();
  await expect(page.locator('#transition-nom')).toHaveText('Glissement');
});

test('transition : une scène peut avoir Tuiles et une autre Briques, sans toucher à la musique ni aux éléments', async ({ page }) => {
  await open(page);
  const avant = await page.locator('#cadre .item').count();
  await page.locator('#transition-bouton').click();
  await page.locator('#transition-menu [data-transition="tuiles"]').click();
  await sceneBtn(page, 'Jeu').click();
  await page.locator('#transition-bouton').click();
  await page.locator('#transition-menu [data-transition="briques"]').click();
  const saved = await lastSaved(page);
  expect(saved.name).toBe('Jeu');
  expect(saved.transition).toBe('briques');
  await sceneBtn(page, 'Démarrage').click();
  await expect(page.locator('#transition-nom')).toHaveText('Tuiles');
  await expect(page.locator('#cadre .item')).toHaveCount(avant);
  await expect(page.locator('#musique-nom')).not.toHaveText('Tuiles');
});

// Format de la sortie vidéo : 4/3, 16/9 (défaut), 21/9
const FORMATS: Array<[string, number]> = [['4:3', 1440 / 1080], ['16:9', 1920 / 1080], ['21:9', 2560 / 1080]];

async function choisirFormat(page: Page, id: string): Promise<void> {
  // Le panneau qui se ferme reste affiche le temps de son fondu (C2) : l'etat logique est aria-expanded.
  if ((await page.locator('#reglages-bouton').getAttribute('aria-expanded')) !== 'true') await page.locator('#reglages-bouton').click();
  await page.locator('#format-bouton').click();
  await page.locator(`#format-menu [data-format="${id}"]`).click();
  await page.keyboard.press('Escape');
}

test('format : la ligne Format de Paramètres propose 4:3, 16:9, 21:9 avec encoche, 16:9 coché au départ, et le choix part au backend', async ({ page }) => {
  await open(page);
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#format-bouton');
  await expect(page.locator('#reglages-panneau #format-bouton')).toHaveCount(1);
  await expect(bouton).toContainText('16:9');
  expect((await hit(bouton)).height).toBeGreaterThanOrEqual(44);
  await bouton.click();
  const menu = page.locator('#format-menu');
  await insideViewport(page, menu, 'menu du format');
  await expect(menu.locator('[role="option"]')).toHaveText(['4:3', '16:9', '21:9']);
  await expect(menu.locator('[data-format="16:9"]')).toHaveAttribute('aria-selected', 'true');
  expect(await menu.evaluate((e) => getComputedStyle(e, '::before').clipPath)).toContain('polygon');
  for (const f of await menu.locator('.btn').all()) expect((await hit(f)).height).toBeGreaterThanOrEqual(44);
  await menu.locator('[data-format="21:9"]').click();
  expect((await calls(page, 'set_output_format')).at(-1)!.args).toEqual({ format: '21:9' });
  await expect(bouton).toContainText('21:9');
  await bouton.click();
  await expect(menu.locator('[data-format="21:9"]')).toHaveAttribute('aria-selected', 'true');
});

test('format : le Plan, les vignettes et le cadre du Résultat prennent le rapport de chaque format, sans débordement', async ({ page }) => {
  await open(page);
  for (const [id, ratio] of FORMATS) {
    await choisirFormat(page, id);
    for (const [nom, l] of [['Plan', page.locator('#cadre')], ['vignette', page.locator('#scenes .vignette').first()], ['Résultat', page.locator('#resultat-cadre')]] as const) {
      await expect(l, `${id} : ${nom}`).toBeVisible();
      const b = await docBox(l);
      expect(b.width / b.height, `${id} : rapport du ${nom}`).toBeCloseTo(ratio, 1);
    }
    const defile = await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth + 1);
    expect(defile, `${id} : pas de défilement horizontal`).toBe(false);
  }
});

test('format : la ligne reste à sa place quel que soit le format, et le changement garde la mise en page des scènes', async ({ page }) => {
  await open(page);
  await page.locator('#reglages-bouton').click();
  await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((x) => x.effect?.getComputedTiming().iterations !== Infinity).map((x) => x.finished.catch(() => undefined))); });
  const avant = await docBox(page.locator('#format-bouton'));
  const blocs = await page.locator('#cadre .item').evaluateAll((els) => els.map((e) => (e as HTMLElement).style.cssText));
  await page.keyboard.press('Escape');
  for (const [id] of FORMATS) {
    await choisirFormat(page, id);
    await page.locator('#reglages-bouton').click();
    await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((x) => x.effect?.getComputedTiming().iterations !== Infinity).map((x) => x.finished.catch(() => undefined))); });
    const b = await docBox(page.locator('#format-bouton'));
    expect(Math.abs(b.x - avant.x) + Math.abs(b.y - avant.y), `${id} : même place`).toBeLessThanOrEqual(2);
    await page.keyboard.press('Escape');
    // Les positions sont des fractions du cadre : elles ne changent pas avec le format.
    expect(await page.locator('#cadre .item').evaluateAll((els) => els.map((e) => (e as HTMLElement).style.cssText))).toEqual(blocs);
  }
});

test('format : pendant un direct la ligne est visible mais inactive et dit pourquoi, sans appel au backend', async ({ page }) => {
  await open(page);
  await direct(page).click();
  await expect(direct(page)).toHaveText('Arrêter le direct');
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#format-bouton');
  await expect(bouton).toBeVisible();
  await expect(bouton).toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#format-raison')).toBeVisible();
  await expect(page.locator('#format-raison')).toContainText('direct');
  await bouton.click({ force: true });
  await expect(page.locator('#format-menu')).toBeHidden();
  expect(await calls(page, 'set_output_format')).toHaveLength(0);
  // Le direct arrêté, la ligne redevient active et la raison disparaît.
  await page.keyboard.press('Escape');
  await direct(page).click();
  await direct(page).click();
  await expect(direct(page)).toHaveText('Démarrer le direct');
  await page.locator('#reglages-bouton').click();
  await expect(bouton).not.toHaveAttribute('aria-disabled', 'true');
  await expect(page.locator('#format-raison')).toBeHidden();
});

// Image de la webcam : luminosité, contraste, balance des blancs. Retouches v0.1.93 (demande du 14 décembre) : les trois curseurs sont dans la
// section « Vidéo » du volet de droite (réglage unique, toujours visible), plus dans la fiche de la Webcam ni sous une rubrique « Image ».
const curseur = (page: Page, nom: string) => page.locator('#image-panneau').getByRole('slider', { name: nom });
const IMAGE_CURSEURS = ['Luminosité', 'Contraste', 'Balance des blancs', 'Teinte'];

const dernierReglage = async (page: Page) => (await calls(page, 'set_webcam_image')).at(-1)?.args;

test('image webcam : la fiche de la Webcam ne garde que Miroir et Supprimer, les curseurs sont dans la section Vidéo du volet de droite', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  await selectItem(page, 'webcam');
  await expect(page.locator('#image-bouton')).toHaveCount(0);
  await expect(page.locator('#calques input[type="range"]')).toHaveCount(0);
  await expect(page.locator('#calques #outil-miroir')).toBeVisible();
  await expect(page.locator('#calques #outil-supprimer')).toBeVisible();
  // Visibles avec ou sans calque Webcam choisi, à la même place.
  const volet = await docBox(page.locator('#console'));
  const avant = await docBox(page.locator('#image-panneau'));
  await sceneBtn(page, 'Jeu').click();
  await expect(page.locator('#image-panneau')).toBeVisible();
  const apres = await docBox(page.locator('#image-panneau'));
  expect([apres.x, apres.y, apres.width, apres.height]).toEqual([avant.x, avant.y, avant.width, avant.height]);
  expect(avant.x).toBeGreaterThanOrEqual(volet.x);
  expect(avant.x + avant.width).toBeLessThanOrEqual(volet.x + volet.width + 0.5);
});

test('image webcam : trois curseurs avec leur valeur dans la section Vidéo, au clavier, double clic et Réinitialiser', async ({ page }) => {
  await open(page, '?scene=Webcam');
  const panneau = page.locator('#image-panneau');
  expect(await panneau.evaluate((e) => getComputedStyle(e).position)).toBe('static');
  for (const nom of IMAGE_CURSEURS) {
    const c = curseur(page, nom);
    await expect(c, nom).toBeVisible();
    await expect(c).toHaveValue('0');
    expect((await hit(c)).height, `${nom} : cible`).toBeGreaterThanOrEqual(43.9);
    await expect(panneau.locator(`[data-valeur="${nom}"]`)).toHaveText('0');
  }
  // Clavier : une flèche, un pas ; l'effet part au backend avec les trois valeurs.
  const lum = curseur(page, 'Luminosité');
  await lum.focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(panneau.locator('[data-valeur="Luminosité"]')).toHaveText('2');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 2, contrast: 0, warmth: 0, tint: 0 });
  const bal = curseur(page, 'Balance des blancs');
  await bal.focus();
  await page.keyboard.press('End');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 2, contrast: 0, warmth: 100, tint: 0 });
  await curseur(page, 'Contraste').focus();
  await page.keyboard.press('Home');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 2, contrast: -100, warmth: 100, tint: 0 });
  // Double clic : retour au neutre de ce seul curseur.
  await bal.dblclick();
  await expect(bal).toHaveValue('0');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 2, contrast: -100, warmth: 0, tint: 0 });
  // Réinitialiser : tout à zéro.
  const reinit = panneau.getByRole('button', { name: 'Réinitialiser' });
  expect((await hit(reinit)).height).toBeGreaterThanOrEqual(43.9);
  await reinit.click();
  for (const nom of IMAGE_CURSEURS) await expect(curseur(page, nom)).toHaveValue('0');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 0, warmth: 0, tint: 0 });
});

test('image webcam : le réglage suit la caméra choisie et ne touche ni la scène ni le miroir', async ({ page }) => {
  await open(page, '?scene=Webcam');
  const sauvegardes = (await calls(page, 'save_scene')).length;
  await curseur(page, 'Contraste').focus();
  for (let i = 0; i < 5; i++) await page.keyboard.press('ArrowRight');
  await expect.poll(() => dernierReglage(page)).toEqual({ brightness: 0, contrast: 5, warmth: 0, tint: 0 });
  // Une autre caméra a ses propres réglages (neutres) ; revenir à la première les retrouve.
  await page.locator('#reglages-bouton').click();
  await page.locator('#camera-bouton').click();
  await page.locator('#camera-menu [data-camera="Elgato Facecam"]').click();
  await page.keyboard.press('Escape');
  await expect(curseur(page, 'Contraste')).toHaveValue('0');
  await page.locator('#reglages-bouton').click();
  await page.locator('#camera-bouton').click();
  await page.locator('#camera-menu [role="option"]').first().click();
  await page.keyboard.press('Escape');
  await expect(curseur(page, 'Contraste')).toHaveValue('5');
  // Aucune scène réenregistrée par ces réglages.
  expect((await calls(page, 'save_scene')).length).toBe(sauvegardes);
});

test('image webcam : la section Vidéo reste dans le volet de droite sans défilement horizontal, quelle que soit la sélection', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  const volet = await docBox(page.locator('#console'));
  for (const kind of ['webcam', 'screen']) {
    await selectItem(page, kind);
    const p = await docBox(page.locator('#image-panneau'));
    expect(p.x).toBeGreaterThanOrEqual(volet.x);
    expect(p.x + p.width).toBeLessThanOrEqual(volet.x + volet.width);
    await expect(page.locator('#image-panneau')).toBeVisible();
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth > document.documentElement.clientWidth + 1)).toBe(false);
});


// ---------------------------------------------------------------------------
// Contour des moniteurs de scène : un seul tracé, régulier sur les quatre côtés et aux quatre coins, à toutes les échelles

interface Masque { w: number; h: number; ep: { g: number; d: number; h: number; b: number }; sym: { horizontale: number; verticale: number } }

/**
 * Mesure, dans une capture PNG, le contour du moniteur : couverture de chaque pixel (0 à 1) entre la couleur du fond
 * et celle du contour ; épaisseur = somme des couvertures le long de la médiane de chaque côté (les pixels adoucis par
 * un bord qui tombe entre deux pixels d'écran comptent pour leur part) ; symétrie par miroir, à un pixel près.
 */
async function mesurerContour(page: Page, png: Buffer, mode: 'rouge' | 'gris', bande: number): Promise<Masque> {
  return page.evaluate(async ({ b64, mode, bande }) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.width;
    c.height = img.height;
    const g = c.getContext('2d')!;
    g.drawImage(img, 0, 0);
    const d = g.getImageData(0, 0, c.width, c.height).data;
    const w = c.width, h = c.height;
    const couv = (x: number, y: number) => {
      const i = (y * w + x) * 4;
      const v = mode === 'rouge' ? (d[i]! - d[i + 1]!) / 187 : (d[i + 1]! - 44) / 15;
      return Math.min(1, Math.max(0, v));
    };
    const somme = (x: number, y: number, dx: number, dy: number) => {
      let n = 0;
      for (let k = 0; k < bande; k += 1) {
        const xx = x + dx * k, yy = y + dy * k;
        if (xx < 0 || yy < 0 || xx >= w || yy >= h) break;
        const v = couv(xx, yy);
        if (v > 0.25) n += v;
      }
      return n;
    };
    const dansBande = (x: number, y: number) => x < bande || y < bande || x >= w - bande || y >= h - bande;
    const voisin = (x: number, y: number) => {
      for (let dy = -1; dy <= 1; dy += 1) for (let dx = -1; dx <= 1; dx += 1) {
        const xx = x + dx, yy = y + dy;
        if (xx >= 0 && yy >= 0 && xx < w && yy < h && couv(xx, yy) > 0.25) return true;
      }
      return false;
    };
    let horizontale = 0, verticale = 0;
    for (let y = 0; y < h; y += 1) for (let x = 0; x < w; x += 1) {
      if (!dansBande(x, y) || couv(x, y) <= 0.5) continue;
      if (!voisin(w - 1 - x, y)) horizontale += 1;
      if (!voisin(x, h - 1 - y)) verticale += 1;
    }
    const r = (v: number) => Math.round(v * 100) / 100;
    return { w, h, ep: { g: r(somme(0, Math.floor(h / 2), 1, 0)), d: r(somme(w - 1, Math.floor(h / 2), -1, 0)), h: r(somme(Math.floor(w / 2), 0, 0, 1)), b: r(somme(Math.floor(w / 2), h - 1, 0, -1)) }, sym: { horizontale, verticale } };
  }, { b64: png.toString('base64'), mode, bande });
}

for (const dsf of [1, 1.25, 1.5, 2]) {
  test.describe(`contour des moniteurs à l'échelle ${dsf}`, () => {
    test.use({ deviceScaleFactor: dsf });
    test(`contour : même épaisseur sur les quatre côtés, quatre coins identiques, au repos et sur la scène choisie, échelle ${dsf}`, async ({ page }, info) => {
      test.skip(info.project.name !== 'main-desktop', 'mesure faite au bureau');
      // Les moniteurs sont dans la colonne du Résultat, dont la position vient d'une répartition en fractions : 1448 x 902 px les posent sur un pixel entier (comme l'ancienne bande, calée à 28 px du bord).
      await page.setViewportSize({ width: 1448, height: 902 });
      await open(page);
      // Retouche v0.1.93 (point 7) : la scène choisie est rouge en direct (violette hors direct, même géométrie) : on mesure en direct.
      await direct(page).click();
      await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
      await page.mouse.move(2, 2);
      // La capture déborde du moniteur de 4 px CSS : la fenêtre de mesure couvre cette marge et le contour.
      const bande = Math.ceil(7 * dsf);
      const capturer = async (nom: string) => {
        const b = await docBox(sceneBtn(page, nom));
        return page.screenshot({ clip: { x: b.x - 4, y: b.y - 4, width: b.width + 8, height: b.height + 8 }, scale: 'device' });
      };
      // Scène choisie : rouge antenne 2 px.
      const choisie = await capturer('Démarrage');
      const r = await mesurerContour(page, choisie, 'rouge', bande);
      const e = r.ep;
      const tous = [e.g, e.d, e.h, e.b];
      const exact = dsf === 1 || dsf === 2;
      expect(Math.max(...tous) - Math.min(...tous), `épaisseurs ${JSON.stringify(e)}`).toBeLessThanOrEqual(exact ? 0 : 1);
      // Épaisseur de 2 px CSS, à un pixel d'écran près aux échelles fractionnaires.
      for (const v of tous) expect(Math.abs(v - 2 * dsf), `épaisseur choisie ${JSON.stringify(e)}`).toBeLessThanOrEqual(exact ? 0.01 : 1);
      expect(r.sym.horizontale, 'coins gauche et droit identiques').toBeLessThanOrEqual(dsf === 1 || dsf === 2 ? 0 : 6);
      expect(r.sym.verticale, 'coins haut et bas identiques').toBeLessThanOrEqual(dsf === 1 || dsf === 2 ? 0 : 6);
      // Au repos : filet gris de 1 px (le moniteur « Jeu » a un fond sombre uni).
      const repos = await capturer('Jeu');
      const f = await mesurerContour(page, repos, 'gris', Math.ceil(5.5 * dsf));
      const t = [f.ep.g, f.ep.d, f.ep.h, f.ep.b];
      expect(Math.max(...t) - Math.min(...t), `épaisseurs au repos ${JSON.stringify(f.ep)}`).toBeLessThanOrEqual(exact ? 0 : 1);
      for (const v of t) expect(Math.abs(v - dsf), `épaisseur au repos ${JSON.stringify(f.ep)}`).toBeLessThanOrEqual(exact ? 0.01 : 1);
      expect(f.sym.horizontale).toBeLessThanOrEqual(dsf === 1 || dsf === 2 ? 0 : 6);
      expect(f.sym.verticale).toBeLessThanOrEqual(dsf === 1 || dsf === 2 ? 0 : 6);
      console.log(`CONTOUR dsf=${dsf} choisie=${JSON.stringify(e)} sym=${JSON.stringify(r.sym)} repos=${JSON.stringify(f.ep)} sym=${JSON.stringify(f.sym)}`);
    });

    test(`contour : halo rouge complet sur les quatre côtés de la première et de la dernière scène choisie, échelle ${dsf}`, async ({ page }, info) => {
      test.skip(info.project.name !== 'main-desktop', 'mesure faite au bureau');
      await open(page);
      await direct(page).click();
      await expect(page.locator('#on-air')).toHaveAttribute('data-actif', 'true', { timeout: 5000 });
      for (const nom of ['Démarrage', 'Fin']) {
        await sceneBtn(page, nom).click();
        await expect(sceneBtn(page, nom)).toHaveAttribute('aria-pressed', 'true');
        await sceneBtn(page, nom).scrollIntoViewIfNeeded();
        await page.mouse.move(2, 2);
        await page.waitForTimeout(150);
        const b = await docBox(sceneBtn(page, nom));
        const marge = 14;
        const clip = { x: b.x - marge, y: b.y - marge, width: b.width + 2 * marge, height: b.height + 2 * marge };
        const png = await page.screenshot({ clip, scale: 'device' });
        const cotes = await page.evaluate(async ({ b64, marge, dsf }) => {
          const img = new Image();
          img.src = `data:image/png;base64,${b64}`;
          await img.decode();
          const c = document.createElement('canvas');
          c.width = img.width;
          c.height = img.height;
          const g = c.getContext('2d')!;
          g.drawImage(img, 0, 0);
          const px = (x: number, y: number) => g.getImageData(Math.round(x), Math.round(y), 1, 1).data;
          const w = img.width, h = img.height, m = marge * dsf, d = 6 * dsf;
          const pts: Record<string, number[]> = {
            haut: [w / 2, m - d - 1], bas: [w / 2, h - m + d], gauche: [m - d - 1, h / 2], droite: [w - m + d, h / 2],
          };
          const out: Record<string, number> = {};
          for (const [k, [x, y]] of Object.entries(pts)) { const p = px(x!, y!); out[k] = p[0]! - p[1]!; }
          return out;
        }, { b64: png.toString('base64'), marge, dsf });
        for (const [cote, delta] of Object.entries(cotes)) expect(delta, `halo ${cote} de ${nom} (rouge moins vert)`).toBeGreaterThanOrEqual(4);
      }
    });
  });
}

test('contour : captures de la bande et agrandissement du coin haut gauche du moniteur choisi', async ({ page }, info) => {
  test.skip(info.project.name !== 'main-desktop', 'captures faites au bureau');
  await open(page);
  await page.mouse.move(2, 2);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  const png = await sceneBtn(page, 'Démarrage').screenshot({ scale: 'device' });
  const dataUrl = await page.evaluate(async (b64) => {
    const img = new Image();
    img.src = `data:image/png;base64,${b64}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = 16 * 8;
    c.height = 16 * 8;
    const g = c.getContext('2d')!;
    g.imageSmoothingEnabled = false;
    g.drawImage(img, 0, 0, 16, 16, 0, 0, 128, 128);
    return c.toDataURL('image/png');
  }, png.toString('base64'));
  writeFileSync(`${shots}/bande-scenes-coin.png`, Buffer.from(dataUrl.split(',')[1]!, 'base64'));
});

// ---------------------------------------------------------------------------
// Fiche de scène (tranche 1) : en-tête (renommer, dupliquer, supprimer), interrupteur de chaque calque, Écran et Webcam ajoutables

const entete = (page: Page) => page.locator('#fiche-entete');
const ouvrirMenuScene = async (page: Page) => {
  await page.locator('#fiche-menu-bouton').click();
  await expect(page.locator('#fiche-menu')).toBeVisible();
};

test('fiche de scène : l\'en-tête porte la touche, le nom, un crayon et un menu à encoche, à la même place dans les six scènes @paysage', async ({ page }) => {
  await open(page);
  const titre = page.locator('#calques-titre');
  let repere: { dx: number; dy: number; w: number } | null = null;
  for (const [i, nom] of SCENES.entries()) {
    await sceneBtn(page, nom).click();
    await expect(page.locator('#fiche-nom')).toHaveText(nom);
    await expect(entete(page).locator('.fiche-touche')).toHaveText(String(i + 1));
    const e = await docBox(entete(page));
    const t = await docBox(titre);
    const cur = { dx: Math.round(e.x - t.x), dy: Math.round(e.y - t.y), w: Math.round(e.width) };
    repere ??= cur;
    expect(cur, `même place pour ${nom}`).toEqual(repere);
    for (const id of ['#fiche-renommer', '#fiche-menu-bouton']) {
      const h = await hit(page.locator(id));
      expect(h.width, id).toBeGreaterThanOrEqual(43.9);
      expect(h.height, id).toBeGreaterThanOrEqual(43.9);
    }
    await expect(page.locator('#fiche-renommer')).toHaveAccessibleName('Renommer la scène');
    await expect(page.locator('#fiche-menu-bouton')).toHaveAccessibleName('Options de la scène');
    expect(await page.locator('#fiche-menu-bouton .encoche').count()).toBe(1);
  }
  const vp = page.viewportSize()!;
  const e = await docBox(entete(page));
  expect(e.x + e.width).toBeLessThanOrEqual(vp.width);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
});

test('fiche de scène : renommer sur place garde l\'identifiant, la scène à l\'antenne et son rang ; Échap annule ; un nom pris est refusé', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  const id = (await page.evaluate(() => (window as unknown as { __mock: { scenes: () => { id: string; name: string }[] } }).__mock.scenes().find((s) => s.name === 'Jeu')!.id));
  await page.locator('#fiche-renommer').click();
  const champ = page.locator('#fiche-champ');
  await expect(champ).toBeFocused();
  await expect(champ).toHaveValue('Jeu');
  await page.keyboard.press('Escape');
  await expect(champ).toBeHidden();
  await expect(page.locator('#fiche-nom')).toHaveText('Jeu');
  expect(await calls(page, 'save_scene')).toHaveLength(0);
  // Un nom déjà pris : refusé, le nom reste, un message.
  await page.locator('#fiche-renommer').click();
  await champ.fill('Pause');
  await page.keyboard.press('Enter');
  await expect(page.locator('#alerte')).toBeVisible();
  await expect(page.locator('#fiche-nom')).toHaveText('Jeu');
  expect(await calls(page, 'save_scene')).toHaveLength(0);
  // Un nouveau nom : enregistré avec le même identifiant, même rang, toujours choisie.
  await page.locator('#fiche-renommer').click();
  await champ.fill('  Course  ');
  await page.keyboard.press('Enter');
  await expect(page.locator('#fiche-nom')).toHaveText('Course');
  const saved = (await calls(page, 'save_scene')).at(-1)!.args.scene as { id: string; name: string };
  expect(saved.name).toBe('Course');
  expect(saved.id).toBe(id);
  expect(await sceneNames(page)).toEqual(['Démarrage', 'Course', 'Jeu + Webcam', 'Webcam', 'Pause', 'Fin']);
  await expect(sceneBtn(page, 'Course')).toHaveAttribute('aria-pressed', 'true');
  await expect(sceneBtn(page, 'Course').locator('.scene-nom')).toHaveText('Course');
  // Un nom vide : refusé.
  await page.locator('#fiche-renommer').click();
  await champ.fill('   ');
  await page.keyboard.press('Enter');
  await expect(page.locator('#fiche-nom')).toHaveText('Course');
});

test('fiche de scène : dupliquer crée une scène au même contenu, à la fin, sans identifiant (le backend en donne un), et l\'affiche', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Pause').click();
  await ouvrirMenuScene(page);
  await page.locator('#fiche-dupliquer').click();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(7);
  expect((await sceneNames(page)).at(-1)).toBe('Pause (copie)');
  await expect(sceneBtn(page, 'Pause (copie)')).toHaveAttribute('aria-pressed', 'true');
  const saved = (await calls(page, 'save_scene')).at(-1)!.args.scene as { id?: string; name: string; items: unknown[] };
  expect(saved.name).toBe('Pause (copie)');
  expect(saved.id ?? '').toBe('');
  const pause = await page.evaluate(() => (window as unknown as { __mock: { scenes: () => { name: string; items: unknown[] }[] } }).__mock.scenes().find((s) => s.name === 'Pause')!.items);
  expect(saved.items).toEqual(pause);
  // La même scène dupliquée une deuxième fois : nom suivant.
  await sceneBtn(page, 'Pause').click();
  await ouvrirMenuScene(page);
  await page.locator('#fiche-dupliquer').click();
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(8);
  expect((await sceneNames(page)).at(-1)).toBe('Pause (copie 2)');
  // Le menu se referme, la vignette de la copie existe.
  await expect(page.locator('#fiche-menu')).toBeHidden();
  expect(await sceneBtn(page, 'Pause (copie 2)').locator('.vignette .bloc').count()).toBeGreaterThan(0);
});

test('fiche de scène : supprimer demande une confirmation armée, affiche la voisine d\'abord, et la dernière scène ne se supprime pas', async ({ page }) => {
  await open(page);
  await sceneBtn(page, 'Jeu').click();
  await ouvrirMenuScene(page);
  const sup = page.locator('#fiche-supprimer');
  await expect(sup).toBeVisible();
  expect((await hit(sup)).height).toBeGreaterThanOrEqual(43.9);
  await sup.click();
  // Armé : le libellé change, un clic aussitôt ne supprime rien.
  await expect(sup).toContainText('Confirmer');
  await sup.click();
  expect(await calls(page, 'delete_scene')).toHaveLength(0);
  await page.waitForTimeout(700);
  await sup.click();
  await expect.poll(async () => (await calls(page, 'delete_scene')).length).toBe(1);
  expect((await calls(page, 'delete_scene'))[0]!.args).toEqual({ name: 'Jeu' });
  expect(await sceneNames(page)).toEqual(['Démarrage', 'Jeu + Webcam', 'Webcam', 'Pause', 'Fin']);
  await expect(sceneBtn(page, 'Jeu + Webcam')).toHaveAttribute('aria-pressed', 'true');
  // Échap désarme sans supprimer.
  await ouvrirMenuScene(page);
  await sup.click();
  await expect(sup).toContainText('Confirmer');
  await page.keyboard.press('Escape');
  await ouvrirMenuScene(page);
  await expect(sup).not.toContainText('Confirmer');
  await page.keyboard.press('Escape');
  expect(await calls(page, 'delete_scene')).toHaveLength(1);
  // Jusqu'à la dernière : la suppression est refusée (action grisée, dite).
  for (const n of ['Démarrage', 'Webcam', 'Pause', 'Fin']) {
    await sceneBtn(page, n).click();
    await ouvrirMenuScene(page);
    await sup.click();
    await page.waitForTimeout(700);
    await sup.click();
    await expect(sceneBtn(page, n)).toHaveCount(0);
  }
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(1);
  await ouvrirMenuScene(page);
  await expect(sup).toBeDisabled();
  await expect(page.locator('#fiche-menu')).toContainText('dernière scène');
});

test('fiche de scène : chaque calque a un interrupteur afficher / masquer, enregistré avec la scène, qui n\'enlève rien et ne change pas la sélection', async ({ page }) => {
  await open(page, '?scene=Pause');
  const lignes = page.locator('#calques > li.calque[data-index]:not(.calque-musique)');
  const n = await lignes.count();
  expect(n).toBeGreaterThanOrEqual(4);
  for (let i = 0; i < n; i++) {
    const sw = lignes.nth(i).locator('.calque-interrupteur');
    await expect(sw).toHaveAttribute('role', 'switch');
    await expect(sw).toHaveAttribute('aria-checked', 'true');
    expect((await hit(sw)).width).toBeGreaterThanOrEqual(43.9);
    expect((await hit(sw)).height).toBeGreaterThanOrEqual(43.9);
  }
  // Ni le tchat, ni la transition n'en ont.
  await expect(page.locator('#calques > li.calque-transition .calque-interrupteur')).toHaveCount(0);
  const premier = lignes.first();
  const indice = Number(await premier.getAttribute('data-index'));
  const avant = (await lastSavedOrScene(page)).items.length;
  const textes = page.locator('#cadre .item');
  const nItems = await textes.count();
  await premier.locator('.calque-interrupteur').click();
  await expect(premier.locator('.calque-interrupteur')).toHaveAttribute('aria-checked', 'false');
  await expect(premier).toHaveAttribute('data-masque', 'true');
  await expect(page.locator(`#cadre .item[data-index="${indice}"]`)).toHaveAttribute('data-masque', 'true');
  expect(await textes.count()).toBe(nItems);
  const saved = await lastSaved(page) as unknown as { items: { visible?: boolean }[] };
  expect(saved.items).toHaveLength(avant);
  expect(saved.items[indice]!.visible).toBe(false);
  expect(saved.items.filter((_, k) => k !== indice).every((i) => i.visible === undefined)).toBe(true);
  // La sélection n'a pas changé (aucun rang n'est devenu courant par ce clic).
  await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(0);
  // Réafficher : le champ disparaît du fichier.
  await premier.locator('.calque-interrupteur').click();
  await expect(premier.locator('.calque-interrupteur')).toHaveAttribute('aria-checked', 'true');
  await expect(premier).not.toHaveAttribute('data-masque', 'true');
  expect(((await lastSaved(page)) as unknown as { items: { visible?: boolean }[] }).items[indice]!.visible).toBeUndefined();
});

async function lastSavedOrScene(page: Page) {
  return page.evaluate(() => {
    const m = (window as unknown as { __mock: { scenes: () => { name: string; items: unknown[] }[] } }).__mock;
    return m.scenes().find((s) => s.name === 'Pause')!;
  });
}

test('fiche de scène : un calque masqué disparaît de la vignette et de ses pictogrammes ; le fond masqué laisse la trame', async ({ page }) => {
  await open(page, '?scene=Pause');
  const vig = sceneBtn(page, 'Pause');
  expect(await vig.locator('.bloc[data-type="countdown"]').count()).toBe(1);
  await expect(vig.locator('[data-picto="chrono"]')).toHaveCount(1);
  const chrono = page.locator('#calques > li.calque[data-index]', { hasText: '5 min' });
  await chrono.locator('.calque-interrupteur').click();
  await expect(vig.locator('.bloc[data-type="countdown"]')).toHaveCount(0);
  await expect(vig.locator('[data-picto="chrono"]')).toHaveCount(0);
  // Le Fond n'a plus de bascule : « Aucun » le retire, et la vignette laisse la trame.
  await page.locator('#theme-bouton').click();
  await page.locator('#theme-menu [data-aucun]').click();
  await expect(vig.locator('img.vignette-affiche')).toHaveCount(0);
  await expect(vig.locator('.vignette')).toHaveClass(/vignette-trame/);
  // Un Fond masqué (scène enregistrée avant le retrait de sa bascule) laisse la trame, comme une scène sans Fond.
  await open(page, '?fondMasque=1');
  await expect(sceneBtn(page, 'Démarrage').locator('img.vignette-affiche')).toHaveCount(0);
  await expect(sceneBtn(page, 'Démarrage').locator('.vignette')).toHaveClass(/vignette-trame/);
});

test('fiche de scène : Écran et Webcam s\'ajoutent à toute scène, une seule fois chacun', async ({ page }) => {
  await open(page, '?scene=Pause');
  // Les options du menu « Ajouter un calque » : désactivées (aria-disabled) quand le calque existe déjà dans la scène.
  const libre = async (id: string) => (await page.locator(id).getAttribute('aria-disabled')) !== 'true';
  await page.locator('#ajouter-bouton').click();
  expect(await libre('#ajouter-ecran')).toBe(true);
  expect(await libre('#ajouter-webcam')).toBe(true);
  await page.locator('#ajouter-ecran').click();
  let saved = await lastSaved(page);
  expect(saved.items.at(-1)!.kind.type).toBe('Screen');
  await page.locator('#ajouter-bouton').click();
  expect(await libre('#ajouter-ecran')).toBe(false);
  await page.locator('#ajouter-webcam').click();
  saved = await lastSaved(page);
  expect(saved.items.at(-1)!.kind.type).toBe('Webcam');
  expect(saved.items.at(-1)!.transform.w).toBeLessThan(1);
  await page.locator('#ajouter-bouton').click();
  expect(await libre('#ajouter-webcam')).toBe(false);
  await page.keyboard.press('Escape');
  // La scène Jeu a déjà un Écran : l'option est désactivée, Webcam possible.
  await sceneBtn(page, 'Jeu').click();
  await page.locator('#ajouter-bouton').click();
  expect(await libre('#ajouter-ecran')).toBe(false);
  expect(await libre('#ajouter-webcam')).toBe(true);
});

test('fiche de scène : l\'Avatar s\'ajoute une seule fois, à sa ligne, avec son bloc dans la vignette', async ({ page }) => {
  await open(page, '?scene=Pause');
  const libre = async () => (await page.locator('#ajouter-avatar').getAttribute('aria-disabled')) !== 'true';
  await page.locator('#ajouter-bouton').click();
  expect(await libre()).toBe(true);
  await page.locator('#ajouter-avatar').click();
  const saved = await lastSaved(page);
  const avatar = saved.items.at(-1)!;
  expect(avatar.kind).toEqual({ type: 'Avatar' });
  expect(avatar.transform).toEqual({ x: 0.6, y: 0.4, w: 0.4, h: 0.6 });
  await expect(page.locator('#calques > li.calque[data-index]', { hasText: 'Avatar' })).toHaveCount(1);
  await expect(sceneBtn(page, 'Pause').locator('.bloc[data-type="avatar"]')).toHaveCount(1);
  await page.locator('#ajouter-bouton').click();
  expect(await libre()).toBe(false);
});

test('fiche de scène : captures de l\'en-tête, des interrupteurs et du menu (PC, iPad portrait et paysage, iPhone)', async ({ page }) => {
  await open(page, '?scene=Pause');
  for (const [nom, w, h] of [['pc', 1440, 900], ['ipad-portrait', 820, 1180], ['ipad-paysage', 1180, 820], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.screenshot({ path: `${shots}/fiche-scene-repliee-${nom}.png`, fullPage: true });
    // Menu d'un bouton de la section Scène ouvert (thème du fond), page entière.
    await page.locator('#theme-bouton').click();
    await expect(page.locator('#theme-menu')).toBeVisible();
    await settled(page.locator('.calques-zone'));
    await page.screenshot({ path: `${shots}/fiche-scene-menu-${nom}.png`, fullPage: true });
    await page.keyboard.press('Escape');
    await expect(page.locator('#theme-menu')).toBeHidden();
    await page.locator('#fiche-menu-bouton').click();
    await expect(page.locator('#fiche-menu')).toBeVisible();
    await page.screenshot({ path: `${shots}/fiche-scene-menu-scene-${nom}.png` });
    await page.keyboard.press('Escape');
    await expect(page.locator('#fiche-menu')).toBeHidden();
  }
});

// ---------------------------------------------------------------------------
// Fiche de scène (tranche 2a) : lignes qui se déplient sur place, pastilles, ajout en bas, tchat et musique en interrupteur

const lignes = (page: Page) => page.locator('#calques > li.calque');
const ligneDe = (page: Page, nom: string | RegExp) => page.locator('#calques > li', { has: page.locator('.calque-bouton', { hasText: nom }) });
const ajoutBarre = (page: Page) => page.locator('#ajouter');

test('fiche dépliable : plus de rangée d\'outils, de menu Ajouter dans l\'en-tête ni de bouton Tchat dans le Résultat', async ({ page }) => {
  await open(page);
  await expect(page.locator('.outils')).toHaveCount(0);
  await expect(page.locator('#outils-aide')).toHaveCount(0);
  // Pas de menu Ajouter dans l'en-tête de la fiche : le bouton « Ajouter un calque » est sous la liste.
  await expect(page.locator('#fiche-entete #ajouter-bouton')).toHaveCount(0);
  await expect(page.locator('#fiche-entete #ajouter-menu')).toHaveCount(0);
  await expect(page.locator('#tchat-bascule')).toHaveCount(0);
  await expect(page.getByRole('button', { name: /Afficher le tchat|Masquer le tchat/ })).toHaveCount(0);
});

test('fiche dépliable : Tchat et Alerte de sub sont les deux premières lignes, épinglées au premier plan, à la même place et à la même hauteur dans les six scènes ; Musique et Transition sont dans la section Scène @paysage', async ({ page }, info) => {
  await open(page);
  const hauteur = info.project.name === 'main-desktop' ? 36 : 44;
  let repere: number[] | null = null;
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(page.locator('#fiche-nom')).toHaveText(nom);
    await expect(lignes(page).nth(0)).toHaveClass(/calque-tchat/);
    await expect(lignes(page).nth(1)).toHaveClass(/calque-alerte/);
    await expect(page.locator('#calques > li.calque-musique, #calques > li.calque-transition')).toHaveCount(0);
    const titre = await docBox(page.locator('#fiche-entete'));
    const ys: number[] = [];
    for (let i = 0; i < 2; i++) {
      const b = await docBox(lignes(page).nth(i));
      ys.push(Math.round(b.y - titre.y));
      expect(b.height, `${nom} : ligne ${i}`).toBe(hauteur);
    }
    const m = await docBox(page.locator('#musique-bouton'));
    const t = await docBox(page.locator('#transition-bouton'));
    const sect = await docBox(page.locator('#scene-reglages'));
    ys.push(Math.round(m.y - sect.y), Math.round(t.y - sect.y));
    repere ??= ys;
    expect(ys, `${nom} : mêmes places`).toEqual(repere);
    // Chaque ligne a son icône, son nom et un interrupteur.
    for (let i = 0; i < 2; i++) {
      await expect(lignes(page).nth(i).locator('.calque-icone svg')).toHaveCount(1);
      await expect(lignes(page).nth(i).locator('.calque-interrupteur')).toHaveCount(1);
    }
  }
});

test('fiche dépliable : une seule ligne dépliée à la fois, avec un chevron qui tourne, dans les deux sens avec la sélection du Plan', async ({ page }) => {
  await open(page);
  const bouton = (nom: string) => ligneDe(page, nom).locator('.calque-bouton');
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
  await expect(bouton('Compte à rebours')).toHaveAttribute('aria-expanded', 'false');
  const hauteurRepliee = (await docBox(ligneDe(page, 'Compte à rebours').locator('.calque-ligne'))).height;
  await bouton('Compte à rebours').click();
  await expect(bouton('Compte à rebours')).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('#cadre .item[data-kind="countdown"]')).toHaveAttribute('data-selected', 'true');
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(1);
  // Le chevron a tourné et la ligne garde sa hauteur ; le liseré d'accent entoure la ligne dépliée.
  await settled(ligneDe(page, 'Compte à rebours'));
  expect(await ligneDe(page, 'Compte à rebours').locator('.calque-chevron .encoche').evaluate((e) => getComputedStyle(e).rotate)).toBe('180deg');
  expect((await docBox(ligneDe(page, 'Compte à rebours').locator('.calque-ligne'))).height).toBe(hauteurRepliee);
  await expect.poll(async () => sRGB(await ligneDe(page, 'Compte à rebours').evaluate((e) => getComputedStyle(e).boxShadow))).toMatch(/rgba\(169, 139, 255, 0\.5\) 0px 0px 0px 1.5px inset/);
  // Les réglages sont dans la ligne dépliée, sous son nom.
  const l = ligneDe(page, 'Compte à rebours');
  await expect(l.locator('#outil-supprimer')).toBeVisible();
  const nom = await docBox(l.locator('.calque-ligne'));
  const supprimer = await docBox(l.locator('#outil-supprimer'));
  expect(supprimer.y).toBeGreaterThanOrEqual(nom.y + nom.height - 1);
  // Choisir une autre ligne replie la première : une seule à la fois.
  await bouton('Bienvenue').click();
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(1);
  await expect(bouton('Compte à rebours')).toHaveAttribute('aria-expanded', 'false');
  await expect(ligneDe(page, 'Bienvenue').locator('#outil-supprimer')).toBeVisible();
  // Du Plan vers la liste.
  await page.keyboard.press('Escape');
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
  await selectItem(page, 'countdown');
  await expect(ligneDe(page, 'Compte à rebours')).toHaveAttribute('data-ouvert', 'true');
  await expect(bouton('Compte à rebours')).toHaveAttribute('aria-expanded', 'true');
  // Un second appui sur la ligne dépliée la replie et désélectionne.
  await bouton('Compte à rebours').click();
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
  await expect(page.locator('#cadre .item[data-selected="true"]')).toHaveCount(0);
  // Le panneau n'est jamais dupliqué.
  await expect(page.locator('#outils-actif')).toHaveCount(1);
  await expect(page.locator('#outil-champ')).toHaveCount(1);
});

test('fiche dépliable : chaque type de calque déplie ses propres réglages, sans doublon', async ({ page }) => {
  await open(page);
  const ouvre = async (nom: string | RegExp) => {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    return ligneDe(page, nom);
  };
  // Texte : le champ et Supprimer.
  let l = await ouvre('Bienvenue');
  await expect(l.locator('#outil-champ')).toBeVisible();
  await expect(l.locator('#outil-champ')).toHaveValue('Bienvenue');
  await expect(l.locator('#outil-supprimer')).toBeVisible();
  await expect(l.locator('#outil-miroir')).toBeHidden();
  await expect(l.locator('#image-bouton')).toHaveCount(0);
  // Compte à rebours : les minutes.
  l = await ouvre('Compte à rebours');
  await expect(l.locator('#outil-champ')).toBeHidden();
  await expect(l.locator('.pastille-duree')).toHaveText('5 min');
  // Webcam : Miroir et Supprimer ; plus de rubrique Image (les trois curseurs sont dans la section Vidéo du volet de droite).
  await sceneBtn(page, 'Jeu + Webcam').click();
  l = await ouvre('Webcam');
  await expect(l.locator('#outil-miroir')).toBeVisible();
  await expect(l.locator('#image-bouton')).toHaveCount(0);
  await expect(l.locator('#outil-supprimer')).toBeVisible();
  await expect(page.locator('#console #image-panneau input[type="range"]')).toHaveCount(4);
  await expect(l.locator('input[type="range"]')).toHaveCount(0);
  // Écran : Supprimer seulement.
  await sceneBtn(page, 'Jeu').click();
  l = await ouvre('Écran');
  await expect(l.locator('#outil-supprimer')).toBeVisible();
  await expect(l.locator('#outil-champ')).toBeHidden();
});

test('fiche dépliable : Musique et Transition se règlent sans rien déplier ; le thème du Fond et la durée se règlent dans le panneau de leur ligne', async ({ page }) => {
  await open(page);
  // Transition : Aucune, Tuiles, Briques.
  await page.locator('#transition-bouton').click();
  await expect(page.locator('#transition-menu')).toBeVisible();
  await page.locator('#transition-menu [data-transition="briques"]').click();
  await expect(page.locator('#transition-nom')).toHaveText('Briques');
  expect((await lastSaved(page)).transition).toBe('briques');
  // Musique : un fichier du dossier.
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-fichier]').first().click();
  await expect(page.locator('#musique-nom')).not.toHaveText('Aucune');
  expect((await lastSaved(page)).items.some((i) => i.kind.type === 'Music')).toBe(true);
  // Aucune ligne n'a été dépliée pour autant.
  await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
  await expect(page.locator('#calques > li[aria-current="true"]')).toHaveCount(0);
  // Thème du fond : dans la section Scène.
  await page.locator('#theme-bouton').click();
  await expect(page.locator('#theme-menu')).toBeVisible();
  await page.locator('#theme-menu [data-theme]').nth(1).click();
  await expect(page.locator('#theme-nom')).not.toHaveText('Nocturne');
  // Durée du compte à rebours : dans le panneau de sa ligne.
  await ligneDe(page, 'Compte à rebours').locator('.calque-bouton').click();
  await ligneDe(page, 'Compte à rebours').locator('.pastille-duree').click();
  await page.locator('.duree-menu [data-minutes="10"]').click();
  await expect(ligneDe(page, 'Compte à rebours').locator('.calque-detail')).toHaveText('10 min');
  const saved = await lastSaved(page);
  expect(saved.items.find((i) => i.kind.type === 'Countdown')!.kind.durationSecs).toBe(600);
  // Chaque menu porte une encoche et une zone de 44 px.
  for (const id of ['#transition-bouton', '#musique-bouton', '#theme-bouton']) {
    await expect(page.locator(`${id} > .encoche`)).toHaveCount(1);
    expect((await hit(page.locator(id))).height).toBeGreaterThanOrEqual(43.9);
  }
});

test('fiche dépliable : un menu de pastille reste dans la fenêtre, avec son encoche, et se ferme avec Échap, sans rien désélectionner', async ({ page }) => {
  await open(page);
  const vp = page.viewportSize()!;
  for (const [bouton, menu] of [['#transition-bouton', '#transition-menu'], ['#musique-bouton', '#musique-menu'], ['#theme-bouton', '#theme-menu']] as const) {
    await page.locator(bouton).click();
    await expect(page.locator(menu)).toBeVisible();
    const p = await docBox(page.locator(menu));
    expect(p.x, menu).toBeGreaterThanOrEqual(0);
    expect(p.x + p.width, menu).toBeLessThanOrEqual(vp.width);
    expect(p.y, menu).toBeGreaterThanOrEqual(0);
    expect(p.y + p.height, menu).toBeLessThanOrEqual(await page.evaluate(() => document.documentElement.scrollHeight));
    await expect(page.locator(menu)).toHaveAttribute('data-sens', /bas|haut/);
    await page.keyboard.press('Escape');
    await expect(page.locator(menu)).toBeHidden();
  }
});

test('fiche dépliable : la ligne Tchat porte l\'interrupteur du tchat (plus de bouton dans le Résultat) et reste à sa place', async ({ page }) => {
  await open(page);
  const tchat = lignes(page).nth(0);
  await expect(tchat.locator('.calque-detail')).toHaveCount(0);
  const sw = tchat.locator('.calque-interrupteur');
  await expect(sw).toHaveAttribute('aria-checked', 'false');
  const avant = await docBox(tchat);
  await sw.click();
  await expect(sw).toHaveAttribute('aria-checked', 'true');
  await expect(page.locator('#cadre .tchat-boite')).toHaveCount(1);
  expect((await chatCalls(page)).at(-1)!.args.layer.shown).toBe(true);
  expect(await docBox(tchat)).toEqual(avant);
  await expect(sceneBtn(page, 'Jeu').locator('[data-picto="tchat"]')).toHaveCount(1);
  // Cliquer le nom sélectionne la boîte du Plan, et inversement.
  await tchat.locator('.calque-bouton').click();
  await expect(page.locator('#cadre .tchat-boite')).toHaveAttribute('data-selected', 'true');
  await expect(tchat).toHaveAttribute('aria-current', 'true');
  await sw.click();
  await expect(sw).toHaveAttribute('aria-checked', 'false');
  await expect(page.locator('#cadre .tchat-boite')).toHaveCount(0);
  await expect(tchat).not.toHaveAttribute('aria-current', 'true');
  expect((await chatCalls(page)).at(-1)!.args.layer.shown).toBe(false);
});

test('fiche dépliable : la musique d\'une scène se choisit dans la section Scène, sans interrupteur ; une musique masquée s\'affiche « Aucune » et se rend visible en choisissant un fichier', async ({ page }) => {
  await open(page, '?scene=Jeu&musiqueMasquee=1');
  await expect(page.locator('#musique-nom')).toHaveText('Aucune');
  await expect(page.locator('#scene-reglages .calque-interrupteur:not(#son-jeu)')).toHaveCount(0);
  await page.locator('#musique-bouton').click();
  await page.locator('#musique-menu [data-fichier="Ambiance.ogg"]').click();
  await expect(page.locator('#musique-nom')).toHaveText('Ambiance.ogg');
  const saved = await lastSaved(page) as unknown as { items: { kind: { type: string }; visible?: boolean }[] };
  expect(saved.items.find((i) => i.kind.type === 'Music')!.visible).not.toBe(false);
});

test('fiche dépliable : l\'ajout est en bas de la liste, en un seul bouton et un menu ; Fond n\'y est plus proposé (il se choisit dans la section Scène) ; le calque ajouté se déplie', async ({ page }) => {
  await open(page, '?scene=Pause');
  // La barre d'ajout est le premier bloc de fin de la liste qui défile : elle vient après le dernier rang de calque (spec « Scène et Raccourci défilent »).
  const bas = await docBox(ajoutBarre(page));
  const dernier = await docBox(page.locator('#calques > li.calque-item').last());
  expect(bas.y).toBeGreaterThanOrEqual(dernier.y + dernier.height - 1);
  await expect(ajoutBarre(page).locator('button:visible')).toHaveText(['Ajouter un calque']);
  await ajoutBarre(page).locator('#ajouter-bouton').click();
  const menu = page.locator('#ajouter-menu');
  await expect(menu.getByRole('menuitem')).toHaveCount(5);
  // Le Fond n'est plus une option de ce menu : il se choisit dans la section Scène.
  await expect(page.locator('#ajouter-fond')).toHaveCount(0);
  for (const b of await menu.getByRole('menuitem').all()) expect((await hit(b)).height).toBeGreaterThanOrEqual(43.9);
  await page.keyboard.press('Escape');
  // Texte : le calque est ajouté, sélectionné et déplié, avec son champ.
  const avant = (await lastSaved(page).catch(() => null))?.items.length ?? (await lastSavedOrScene(page)).items.length;
  await ajouterCalque(page, 'texte');
  const saved = await lastSaved(page);
  expect(saved.items).toHaveLength(avant + 1);
  expect(saved.items.at(-1)!.kind.type).toBe('Text');
  await expect(page.locator('#calques > li[data-ouvert="true"] #outil-champ')).toBeVisible();
  // Écran, Webcam : une fois chacun (l'option est grisée ensuite).
  await ajouterCalque(page, 'ecran');
  await ajoutBarre(page).locator('#ajouter-bouton').click();
  await expect(page.locator('#ajouter-ecran')).toHaveAttribute('aria-disabled', 'true');
  await page.keyboard.press('Escape');
  await ajouterCalque(page, 'webcam');
  await ajoutBarre(page).locator('#ajouter-bouton').click();
  await expect(page.locator('#ajouter-webcam')).toHaveAttribute('aria-disabled', 'true');
  await page.keyboard.press('Escape');
  // Compte à rebours.
  await ajouterCalque(page, 'chrono');
  expect((await lastSaved(page)).items.at(-1)!.kind.type).toBe('Countdown');
  // Le Fond se retire et se rajoute par son menu de la section Scène, jamais par le menu Ajouter.
  await page.locator('#theme-bouton').click();
  await page.locator('#theme-menu [data-aucun]').click();
  expect((await lastSaved(page)).items.some((i) => i.kind.type === 'Background')).toBe(false);
  await page.locator('#theme-bouton').click();
  await page.locator('#theme-menu [data-theme]').first().click();
  expect((await lastSaved(page)).items[0]!.kind.type).toBe('Background');
  await ajoutBarre(page).locator('#ajouter-bouton').click();
  await expect(page.locator('#ajouter-fond')).toHaveCount(0);
});

test('fiche dépliable : la barre d\'ajout garde la même hauteur avec ou sans Fond', async ({ page }) => {
  await open(page);
  const hauteurs = new Set<number>();
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    hauteurs.add(Math.round((await docBox(ajoutBarre(page))).height));
  }
  expect(hauteurs.size).toBe(1);
});

test('fiche dépliable : aucun débordement à la largeur minimale, ligne dépliée et menu ouvert', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await expect(page.locator('#image-panneau')).toBeVisible();
  const p = await docBox(page.locator('#image-panneau'));
  expect(p.x).toBeGreaterThanOrEqual(0);
  expect(p.x + p.width).toBeLessThanOrEqual(390);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.keyboard.press('Escape');
  for (const l of await lignes(page).all()) {
    const b = await docBox(l);
    expect(b.x + b.width).toBeLessThanOrEqual(390);
  }
});

test('fiche dépliable : captures de la fiche dépliée (PC, iPad portrait et paysage, iPhone)', async ({ page }) => {
  await open(page);
  for (const [nom, w, h] of [['pc', 1440, 900], ['ipad-portrait', 820, 1180], ['ipad-paysage', 1180, 820], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await sceneBtn(page, 'Jeu + Webcam').click();
    await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
    await expect(page.locator('#image-panneau')).toBeVisible();
    await settled(page.locator('.calques-zone'));
    await page.screenshot({ path: `${shots}/fiche-scene-depliee-image-${nom}.png`, fullPage: true });
    await page.keyboard.press('Escape');
    await sceneBtn(page, 'Pause').click();
    await ligneDe(page, 'Compte à rebours').locator('.calque-bouton').click();
    await settled(page.locator('.calques-zone'));
    await page.screenshot({ path: `${shots}/fiche-scene-depliee-${nom}.png`, fullPage: true });
    await page.keyboard.press('Escape');
  }
});

// ---------------------------------------------------------------------------
// Fiche de scène (tranche 2b) : réordonnancement des calques, au glisser (souris, doigt, stylet) et au clavier

/** Noms des lignes de calque (hors Tchat, Musique, Transition), de haut en bas. */
const ordreCalques = (page: Page) => page.locator('#calques > li.calque-item .calque-nom').allTextContents();
const poignee = (page: Page, nom: string | RegExp) => ligneDe(page, nom).locator('.calque-poignee');
const PAUSE_ORDRE = ['Compte à rebours', 'Retour dans', 'Je reviens dans quelques minutes', 'Pause'];

/** Ordre d'empilement enregistré, du plus bas au plus haut. */
const empilement = async (page: Page) => (await lastSaved(page)).items.map((i) => (i.kind.type === 'Text' ? i.kind.text! : i.kind.type));

test('réordonner : les flèches haut et bas sur la poignée changent l\'empilement, gardent le focus sur la poignée (Monter et Descendre sont supprimés) @paysage', async ({ page }) => {
  await open(page, '?scene=Pause');
  expect(await ordreCalques(page)).toEqual(PAUSE_ORDRE);
  await expect(page.locator('#outil-monter')).toHaveCount(0);
  await expect(page.locator('#outil-descendre')).toHaveCount(0);
  const p = poignee(page, 'Retour dans');
  await expect(p).toHaveAccessibleName(/^Déplacer « Retour dans »/);
  expect((await hit(p)).height).toBeGreaterThanOrEqual(43.9);
  await p.focus();
  await page.keyboard.press('ArrowUp');
  expect(await ordreCalques(page)).toEqual(['Retour dans', 'Compte à rebours', 'Je reviens dans quelques minutes', 'Pause']);
  expect(await empilement(page)).toEqual(['Background', 'Pause', 'Je reviens dans quelques minutes', 'Countdown', 'Retour dans']);
  // Le focus suit le calque, sur sa poignée ; au sommet, une flèche haut ne change rien.
  await expect(poignee(page, 'Retour dans')).toBeFocused();
  await page.keyboard.press('ArrowUp');
  expect(await ordreCalques(page)).toEqual(['Retour dans', 'Compte à rebours', 'Je reviens dans quelques minutes', 'Pause']);
  // Le Plan suit : la boîte du texte est au-dessus de celle du compte à rebours.
  const z = await page.evaluate(() => [...document.querySelectorAll<HTMLElement>('#cadre .item')].map((e) => e.dataset.kind));
  expect(z.indexOf('countdown')).toBeLessThan(z.lastIndexOf('text'));
  // Jusqu'au Fond : la dernière place est juste au-dessus de lui.
  for (let i = 0; i < 6; i++) await page.keyboard.press('ArrowDown');
  expect(await ordreCalques(page)).toEqual(['Compte à rebours', 'Je reviens dans quelques minutes', 'Pause', 'Retour dans']);
  expect((await empilement(page))[0]).toBe('Background');
  await expect(poignee(page, 'Retour dans')).toBeFocused();
  // Les lignes fixes n'ont pas de poignée (le Fond n'a plus de ligne : toujours au fond, il se règle dans la section Scène).
  for (const c of ['calque-tchat', 'calque-alerte', 'calque-musique', 'calque-transition']) await expect(page.locator(`#calques > li.${c} .calque-poignee`)).toHaveCount(0);
});

test('réordonner : la vignette et le fichier de la scène suivent, et un fichier relu garde l\'ordre', async ({ page }) => {
  await open(page, '?scene=Pause');
  await poignee(page, 'Pause').focus();
  await page.keyboard.press('ArrowUp');
  expect(await empilement(page)).toEqual(['Background', 'Je reviens dans quelques minutes', 'Pause', 'Retour dans', 'Countdown']);
  const mock = await page.evaluate(() => (window as unknown as { __mock: { scenes: () => { name: string; items: { kind: { text?: string; type: string } }[] }[] } }).__mock.scenes().find((s) => s.name === 'Pause')!.items.map((i) => i.kind.text ?? i.kind.type));
  expect(mock).toEqual(['Background', 'Je reviens dans quelques minutes', 'Pause', 'Retour dans', 'Countdown']);
  // Autre scène puis retour : l'ordre est celui de la scène.
  await sceneBtn(page, 'Jeu').click();
  await sceneBtn(page, 'Pause').click();
  expect(await ordreCalques(page)).toEqual(['Compte à rebours', 'Retour dans', 'Pause', 'Je reviens dans quelques minutes']);
});

for (const type of ['mouse', 'touch', 'pen'] as const) {
  test(`réordonner : glisser la poignée à ${type === 'mouse' ? 'la souris' : type === 'touch' ? 'doigt' : 'stylet'} soulève la ligne, qui suit le pointeur au pixel près, les autres s'écartent, elle se cale à la dépose`, async ({ page }) => {
    await open(page, '?scene=Pause');
    const l = ligneDe(page, 'Compte à rebours');
    const g = await box(l.locator('.calque-poignee'));
    const ligneH = (await docBox(l)).height;
    const p = await pointer(page, type);
    const x = g.x + g.width / 2;
    const y = g.y + g.height / 2;
    await p.down(x, y);
    await p.move(x, y + ligneH * 1.2, 8);
    // La ligne est soulevée et suit le pointeur exactement ; la voisine a glissé d'une ligne vers le haut.
    await expect(l).toHaveAttribute('data-leve', 'true');
    // La ligne rejoint le pointeur à la prochaine image : on attend qu'elle l'ait rejointe (une machine chargée peut avoir une image de retard).
    await expect.poll(async () => Math.abs((await l.evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42)) - ligneH * 1.2), { message: 'suit le pointeur au pixel près' }).toBeLessThan(0.6);
    const voisine = ligneDe(page, 'Retour dans');
    await expect.poll(() => voisine.evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42), { message: 'la voisine s\'écarte' }).toBeCloseTo(-ligneH, 0);
    const suivante = ligneDe(page, 'Je reviens dans quelques minutes');
    await expect.poll(() => suivante.evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42)).toBeCloseTo(0, 0);
    expect((await calls(page, 'save_scene')).length, 'rien n\'est enregistré pendant le geste').toBe(0);
    await p.up();
    await p.detach?.();
    // Elle se cale : plus aucun décalage, nouvel ordre enregistré une seule fois.
    await expect(l).not.toHaveAttribute('data-leve', 'true');
    await expect.poll(() => ordreCalques(page)).toEqual(['Retour dans', 'Compte à rebours', 'Je reviens dans quelques minutes', 'Pause']);
    await expect.poll(async () => (await calls(page, 'save_scene')).length).toBe(1);
    expect(await empilement(page)).toEqual(['Background', 'Pause', 'Je reviens dans quelques minutes', 'Countdown', 'Retour dans']);
    for (const li of await page.locator('#calques > li').all()) expect(await li.evaluate((e) => getComputedStyle(e).transform)).toBe('none');
    // Un glisser ne sélectionne ni ne déplie rien.
    await expect(page.locator('#calques > li[data-ouvert="true"]')).toHaveCount(0);
  });
}

test('réordonner : on ne passe ni sous le Fond ni sur les lignes fixes ; Échap annule le glisser sans rien enregistrer', async ({ page }) => {
  await open(page, '?scene=Pause');
  const l = ligneDe(page, 'Pause');
  const g = await box(l.locator('.calque-poignee'));
  const ligneH = (await docBox(l)).height;
  // Hauteur de la liste au moment de la prise (c'est celle que la formule de resistance utilise).
  const hListe = await page.locator('#calques').evaluate((e) => e.getBoundingClientRect().height);
  const p = await pointer(page, 'mouse');
  await p.down(g.x + g.width / 2, g.y + g.height / 2);
  // Très loin vers le bas : la ligne ne dépasse pas le bas de la dernière place (juste au-dessus du Fond).
  await p.move(g.x + g.width / 2, g.y + ligneH * 6, 6);
  const dyBas = await l.evaluate((e) => new DOMMatrixReadOnly(getComputedStyle(e).transform).m42);
  // Lot C (C4) : au-dela de la derniere place la ligne resiste (formule du cahier) au lieu de buter ; elle suit le doigt de bien moins qu'il n'a deplace.
  const d = ligneH * 6;
  expect(dyBas).toBeGreaterThan(0);
  // La valeur exacte de la resistance est verifiee dans sensation.spec.ts (le doigt peut ici sortir de la fenetre) : on ne garde que le sens.
  expect(dyBas, 'la ligne suit le doigt de bien moins qu\'il n\'a deplace').toBeLessThan(d - 20);
  // Très loin vers le haut : pas au-dessus des lignes fixes.
  await p.move(g.x + g.width / 2, g.y - ligneH * 9, 6);
  const haut = await l.evaluate((e) => e.getBoundingClientRect().top);
  const liste = await docBox(page.locator('#calques > li.calque-alerte'));
  // Lot C (C4) : au-dela de la premiere place la ligne resiste aussi ; elle ne depasse la borne que du deplacement amorti (borne : sa propre place la plus haute).
  const dHaut = ligneH * 6; // 9 lignes de doigt moins les 3 lignes qui separent Pause de la premiere place
  const maxAmorti = (dHaut * hListe * 0.55) / (hListe + 0.55 * dHaut);
  expect(haut + (await page.evaluate(() => window.scrollY))).toBeGreaterThanOrEqual(liste.y + liste.height - 1 - maxAmorti - 8); // 8 px de tolerance : la hauteur de la liste bouge de quelques pixels pendant le geste
  await page.keyboard.press('Escape');
  await p.up();
  expect(await ordreCalques(page)).toEqual(PAUSE_ORDRE);
  expect((await calls(page, 'save_scene')).length).toBe(0);
  for (const li of await page.locator('#calques > li').all()) expect(await li.evaluate((e) => getComputedStyle(e).transform)).toBe('none');
});

test('réordonner : la poignée garde le défilement de la liste libre au doigt ; seule elle retient le geste', async ({ page }) => {
  await open(page, '?scene=Pause');
  const l = ligneDe(page, 'Pause');
  const ta = (sel: string) => l.locator(sel).evaluate((e) => getComputedStyle(e).touchAction);
  expect(await ta('.calque-poignee')).toBe('none');
  expect(await ta('.calque-bouton')).not.toBe('none');
  expect(await page.locator('#calques').evaluate((e) => getComputedStyle(e).touchAction)).not.toBe('none');
  expect((await hit(l.locator('.calque-poignee'))).height).toBeGreaterThanOrEqual(43.9);
  expect((await hit(l.locator('.calque-poignee'))).width).toBeGreaterThanOrEqual(43.9);
});

test('réordonner : avec la préférence de mouvement réduit les lignes ne glissent plus en douceur, le geste marche pareil', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await open(page, '?scene=Pause');
  for (const li of await page.locator('#calques > li.calque-item').all()) {
    expect(await li.evaluate((e) => getComputedStyle(e).transitionDuration)).toBe('0s');
  }
  const l = ligneDe(page, 'Compte à rebours');
  const g = await box(l.locator('.calque-poignee'));
  const ligneH = (await docBox(l)).height;
  const p = await pointer(page, 'mouse');
  await p.down(g.x + g.width / 2, g.y + g.height / 2);
  await p.move(g.x + g.width / 2, g.y + g.height / 2 + ligneH * 1.2, 6);
  await p.up();
  await expect.poll(() => ordreCalques(page)).toEqual(['Retour dans', 'Compte à rebours', 'Je reviens dans quelques minutes', 'Pause']);
  expect((await empilement(page)).at(-1)).toBe('Retour dans');
});

test('réordonner : glisser une ligne dépliée garde son réglage avec elle et la sélection du Plan', async ({ page }) => {
  await open(page, '?scene=Pause');
  const l = ligneDe(page, 'Compte à rebours');
  await l.locator('.calque-bouton').click();
  const g = await box(l.locator('.calque-poignee'));
  const ligneH = (await docBox(l.locator('.calque-ligne'))).height;
  const p = await pointer(page, 'mouse');
  await p.down(g.x + g.width / 2, g.y + g.height / 2);
  await p.move(g.x + g.width / 2, g.y + g.height / 2 + ligneH * 3.2, 8);
  await p.up();
  await expect.poll(() => ordreCalques(page)).toEqual(['Retour dans', 'Je reviens dans quelques minutes', 'Pause', 'Compte à rebours']);
  await expect(ligneDe(page, 'Compte à rebours')).toHaveAttribute('data-ouvert', 'true');
  await expect(ligneDe(page, 'Compte à rebours').locator('#outil-supprimer')).toBeVisible();
  await expect(ligneDe(page, 'Compte à rebours').locator('.pastille-duree')).toHaveText('5 min');
  await expect(page.locator('#cadre .item[data-kind="countdown"]')).toHaveAttribute('data-selected', 'true');
  expect(await empilement(page)).toEqual(['Background', 'Countdown', 'Pause', 'Je reviens dans quelques minutes', 'Retour dans']);
});

test('réordonner : captures de la fiche pendant un glisser (PC, iPad portrait et paysage, iPhone)', async ({ page }) => {
  await open(page, '?scene=Pause');
  for (const [nom, w, h] of [['pc', 1440, 900], ['ipad-portrait', 820, 1180], ['ipad-paysage', 1180, 820], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const l = ligneDe(page, 'Retour dans');
    await l.scrollIntoViewIfNeeded();
    const g = await box(l.locator('.calque-poignee'));
    const ligneH = (await docBox(l)).height;
    const p = await pointer(page, 'mouse');
    await p.down(g.x + g.width / 2, g.y + g.height / 2);
    await p.move(g.x + g.width / 2, g.y + g.height / 2 + ligneH * 1.1, 6);
    await settled(page.locator('.calques-zone'));
    await page.locator('.calques-zone').screenshot({ path: `${shots}/fiche-scene-glisser-${nom}.png` });
    await page.keyboard.press('Escape');
    await p.up();
    expect(await ordreCalques(page)).toEqual(PAUSE_ORDRE);
  }
});

// ---------------------------------------------------------------------------
// Retouche de la fiche : grille unique, densité, pastilles, gabarit de la ligne dépliée, rien ne déborde, défilement à fondu

const hauteurLigne = (info: { project: { name: string } }) => (info.project.name === 'main-desktop' ? 36 : 44);
const hauteurPastille = (info: { project: { name: string } }) => (info.project.name === 'main-desktop' ? 28 : 36);
const croise = (a: Box, b: Box) => a.x < b.x + b.width - 0.5 && b.x < a.x + a.width - 0.5 && a.y < b.y + b.height - 0.5 && b.y < a.y + a.height - 0.5;

test('retouche de la fiche : mêmes abscisses, au pixel, des interrupteurs, des chevrons et du bord droit des pastilles sur toutes les lignes des six scènes @paysage', async ({ page }) => {
  await open(page);
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(page.locator('#fiche-nom')).toHaveText(nom);
    const m = await page.evaluate(() => {
      const x = (e: Element, droite = false) => { const r = e.getBoundingClientRect(); return Math.round((droite ? r.right : r.left) * 100) / 100; };
      const lis = [...document.querySelectorAll('#calques > li.calque')];
      return {
        // Tchat et Alerte (communs à toutes les scènes) n'ont plus de poignée ni d'épingle : seules les poignées des calques sont comparées.
        poignee: lis.map((li) => li.querySelector('.calque-poignee')).filter((e) => e !== null).map((e) => x(e!)),
        icone: lis.map((li) => x(li.querySelector('.calque-icone')!)),
        interrupteur: lis.map((li) => x(li.querySelector('.calque-interrupteur, .calque-interrupteur-vide')!)),
        chevron: lis.flatMap((li) => [...li.querySelectorAll('.calque-chevron')].map((e) => x(e))),
        interrupteurDroite: lis.map((li) => x(li.querySelector('.calque-interrupteur')!, true)),
        nom: lis.map((li) => x(li.querySelector('.calque-bouton')!)),
      };
    });
    for (const [cle, valeurs] of Object.entries(m)) {
      expect(new Set(valeurs).size, `${nom} : ${cle} aligné (${valeurs.join(', ')})`).toBe(1);
    }
    expect(m.chevron.length, `${nom} : des chevrons`).toBeGreaterThan(0);
  }
});

test('retouche de la fiche : la hauteur d\'une ligne repliée est constante dans tous les états (36 px au pointeur fin, 44 px au pointeur grossier)', async ({ page }, info) => {
  await open(page, '?scene=Pause');
  const h = hauteurLigne(info);
  const mesure = async (etat: string) => {
    const hs = await page.locator('#calques > li.calque > .calque-ligne').evaluateAll((es) => es.map((e) => e.getBoundingClientRect().height));
    expect(new Set(hs.map((v) => Math.round(v * 100) / 100)), `${etat} : ${hs.join(', ')}`).toEqual(new Set([h]));
  };
  await mesure('tout replié');
  for (const nom of ['Compte à rebours', 'Retour dans']) {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    await mesure(`${nom} déplié`);
  }
  await page.locator('#theme-bouton').click();
  await mesure('menu du thème ouvert');
  await page.keyboard.press('Escape');
  await ajouterCalque(page, 'texte');
  await mesure('texte ajouté');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await mesure('Webcam dépliée');
});

test('retouche de la fiche : les boutons compacts des panneaux font 28 px (36 px au pointeur grossier) avec au moins 4 px d\'air, sans jamais se toucher ni mordre sur une ligne voisine', async ({ page }, info) => {
  await open(page, '?scene=Pause');
  const hp = hauteurPastille(info);
  let n = 0;
  for (const nom of ['Compte à rebours', 'Retour dans', 'Alerte de sub']) {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    const panneau = ligneDe(page, nom).locator('.calque-panneau');
    await expect(panneau).toBeVisible();
    await settled(panneau);
    const boutons = panneau.locator('.btn-compact:visible');
    const k = await boutons.count();
    const bs: Box[] = [];
    for (let i = 0; i < k; i++) {
      const p = boutons.nth(i);
      const b = await docBox(p);
      expect(b.height, `${nom} : hauteur du bouton`).toBe(hp);
      const rayon = await p.evaluate((e) => parseFloat(getComputedStyle(e).borderTopLeftRadius));
      expect(rayon, 'arrondi doux (0,28 x hauteur)').toBeCloseTo(Math.round(0.28 * hp), 0);
      for (const l of await page.locator('#calques > li.calque > .calque-ligne').all()) {
        expect(croise(b, await docBox(l)), `${nom} : bouton et ligne voisine`).toBe(false);
      }
      bs.push(b);
      n++;
    }
    for (let i = 0; i < bs.length; i++) for (let j = i + 1; j < bs.length; j++) expect(croise(bs[i]!, bs[j]!), `${nom} : boutons ${i} et ${j}`).toBe(false);
  }
  expect(n).toBeGreaterThanOrEqual(4);
});

test('retouche de la fiche : la rangée d\'actions est la dernière, à la même place pour chaque type (Supprimer à droite ; Monter et Descendre sont supprimés)', async ({ page }) => {
  const releve = async () => page.evaluate(() => {
    const li = document.querySelector<HTMLElement>('#calques > li[data-ouvert="true"]')!;
    const r = li.getBoundingClientRect();
    const s = document.getElementById('outil-supprimer')!.getBoundingClientRect();
    return {
      supprimer: Math.round(r.right - s.right),
      bas: Math.round(r.bottom - s.bottom),
      dernier: [...document.querySelectorAll('#calques > li[data-ouvert="true"] .outils-actif > *')].filter((e) => !(e as HTMLElement).hidden).at(-1)?.classList.contains('actions-ligne'),
      couleur: getComputedStyle(document.getElementById('outil-supprimer')!).color,
      fleches: document.querySelectorAll('#outil-monter, #outil-descendre').length,
    };
  });
  const releves: Awaited<ReturnType<typeof releve>>[] = [];
  await open(page, '?scene=Pause');
  for (const nom of ['Compte à rebours', 'Retour dans']) {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    releves.push(await releve());
  }
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  releves.push(await releve());
  await sceneBtn(page, 'Jeu').click();
  await ligneDe(page, 'Écran').locator('.calque-bouton').click();
  releves.push(await releve());
  for (const r of releves) {
    expect(r.dernier, 'la rangée d\'actions est la dernière').toBe(true);
    expect(r.fleches, 'plus de Monter ni Descendre').toBe(0);
    expect(r.couleur).toBe(releves[0]!.couleur);
  }
  const { couleur, ...geo } = releves[0]!;
  for (const r of releves) expect({ ...r, couleur: undefined }).toEqual({ ...geo, couleur: undefined });
  expect(couleur).not.toBe('rgb(236, 238, 240)');
});

test('retouche de la fiche : le compte à rebours déplié n\'a pas de champ de durée, le texte a son champ sur toute la colonne des réglages, Miroir est un interrupteur', async ({ page }) => {
  await open(page, '?scene=Pause');
  await ligneDe(page, 'Compte à rebours').locator('.calque-bouton').click();
  await expect(page.locator('#outil-champ')).toBeHidden();
  await expect(page.locator('#outil-label')).toBeHidden();
  await expect(page.getByText('Durée en minutes')).toHaveCount(0);
  await expect(ligneDe(page, 'Compte à rebours').locator('.pastille-duree')).toHaveText('5 min');
  await ligneDe(page, 'Retour dans').locator('.calque-bouton').click();
  const champ = await docBox(page.locator('#outil-champ'));
  const panneau = await docBox(page.locator('#calques > li[data-ouvert="true"] .calque-panneau'));
  // Le champ prend toute la colonne à droite de l'étiquette (88 px, le panneau commence à l'abscisse du nom du calque) : il suit le panneau.
  expect(champ.width).toBeGreaterThan(panneau.width - 170);
  expect(champ.x + champ.width).toBeGreaterThan(panneau.x + panneau.width - 20);
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  const miroir = page.locator('#outil-miroir');
  await expect(miroir).toHaveAttribute('role', 'switch');
  await expect(miroir).toHaveAttribute('aria-checked', 'false');
  await miroir.click();
  await expect(miroir).toHaveAttribute('aria-checked', 'true');
  expect((await lastSaved(page)).items.some((i) => (i as { mirror?: boolean }).mirror === true)).toBe(true);
});

test('retouche de la fiche : les trois curseurs d\'Image sont dans la section Vidéo du volet de droite, dans le flux, sans panneau flottant (plus de rubrique Image dans la fiche)', async ({ page }) => {
  await open(page, '?scene=Jeu%20%2B%20Webcam');
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await expect(page.locator('#image-bouton')).toHaveCount(0);
  await expect(page.locator('#image-panneau')).toBeVisible();
  await expect(page.locator('#image-panneau')).not.toHaveClass(/popover/);
  await expect(page.locator('#image-panneau')).toHaveCSS('position', 'static');
  const volet = await docBox(page.locator('#console'));
  for (const cle of ['brightness', 'contrast', 'warmth', 'tint']) {
    const c = await docBox(page.locator(`#image-${cle}`));
    expect(c.x).toBeGreaterThanOrEqual(volet.x - 0.5);
    expect(c.x + c.width).toBeLessThanOrEqual(volet.x + volet.width + 0.5);
    expect(await page.locator(`#image-panneau output[data-cle="${cle}"]`).evaluate((e) => getComputedStyle(e).fontVariantNumeric)).toContain('tabular-nums');
  }
  // Le comportement des curseurs est inchangé.
  await page.locator('#image-brightness').focus();
  await page.keyboard.press('ArrowRight');
  await expect.poll(async () => (await calls(page, 'set_webcam_image')).length).toBeGreaterThan(0);
});

test('retouche de la fiche : rien de la fiche ne sort du volet Plan ni ne recouvre la bande des scènes, le séparateur ou le Résultat (chaque type déplié, Image ouverte, chaque menu de pastille)', async ({ page }) => {
  await open(page, '?scene=Pause');
  const verifier = async (etat: string) => {
    const r = await page.evaluate(() => {
      const rect = (e: Element) => { const b = e.getBoundingClientRect(); return { x: b.x, y: b.y, w: b.width, h: b.height }; };
      const volet = rect(document.getElementById('vue-plan')!);
      const liste = rect(document.getElementById('calques')!);
      const interdits = ['scenes', 'separateur', 'vue-resultat'].map((id) => [id, rect(document.getElementById(id)!)] as const);
      const dedans = (b: ReturnType<typeof rect>, c: ReturnType<typeof rect>) => b.x >= c.x - 0.5 && b.y >= c.y - 0.5 && b.x + b.w <= c.x + c.w + 0.5 && b.y + b.h <= c.y + c.h + 0.5;
      const coupe = (a: ReturnType<typeof rect>, c: ReturnType<typeof rect>) => a.x < c.x + c.w - 0.5 && c.x < a.x + a.w - 0.5 && a.y < c.y + c.h - 0.5 && c.y < a.y + a.h - 0.5;
      const fautes: string[] = [];
      const cibles = [...document.querySelectorAll('.calques-zone, #calques, #ajouter, #ajouter > *, #fiche-entete, .popover:not([hidden]), #calques > li[data-ouvert="true"] *')].filter((e) => !(e as HTMLElement).closest('[hidden]'));
      for (const e of cibles) {
        const b = rect(e);
        if (b.w === 0 || b.h === 0) continue;
        const nom = (e.id ? '#' + e.id : typeof e.className === 'string' ? e.className.split(' ')[0] : '') || e.tagName;
        if (e.closest('#calques')) {
          // Ce que la liste en montre : l'élément est coupé par elle (défilement), jamais visible hors d'elle.
          const x0 = Math.max(b.x, liste.x), y0 = Math.max(b.y, liste.y), x1 = Math.min(b.x + b.w, liste.x + liste.w), y1 = Math.min(b.y + b.h, liste.y + liste.h);
          if (x1 <= x0 || y1 <= y0) continue;
          if (b.x < liste.x - 0.5 || b.x + b.w > liste.x + liste.w + 0.5) fautes.push(`${nom} déborde de la liste en largeur`);
          b.x = x0; b.y = y0; b.w = x1 - x0; b.h = y1 - y0;
        }
        if (!dedans(b, volet)) fautes.push(`${nom} sort du volet`);
        for (const [id, c] of interdits) if (coupe(b, c)) fautes.push(`${nom} coupe #${id}`);
      }
      const ouvert = document.querySelector<HTMLElement>('#calques > li[data-ouvert="true"]');
      if (ouvert) {
        const o = rect(ouvert);
        // Entièrement visible quand la liste a la place, sinon son haut (le nom) est en vue et le reste défile.
        if (o.h <= liste.h && !dedans(o, liste)) fautes.push('ligne dépliée pas entièrement visible');
        if (o.h > liste.h && (o.y < liste.y - 0.5 || o.y > liste.y + liste.h)) fautes.push('haut de la ligne dépliée hors de vue');
      }
      return fautes;
    });
    expect(r, etat).toEqual([]);
  };
  await verifier('repliée');
  for (const nom of ['Compte à rebours', 'Retour dans']) {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    await verifier(`${nom} déplié`);
  }
  // Chaque menu de pastille, avec la ligne de sa pastille dépliée ou repliée.
  for (const [id, ligne] of [['#theme-bouton', ''], ['#musique-bouton', ''], ['#transition-bouton', ''], ['.pastille-duree', 'Compte à rebours']] as const) {
    const ouverte = page.locator('#calques > li[data-ouvert="true"] .calque-bouton');
    if (await ouverte.count()) await ouverte.click();
    if (ligne) await ligneDe(page, ligne).locator('.calque-bouton').click();
    await page.locator(id).first().click();
    await expect(page.locator('.popover:not([hidden])')).toHaveCount(1);
    await verifier(`menu ${id} (${ligne || 'lignes repliées'})`);
    await page.keyboard.press('Escape');
  }
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await verifier('Webcam dépliée');
  await sceneBtn(page, 'Jeu').click();
  await ligneDe(page, 'Écran').locator('.calque-bouton').click();
  await verifier('Écran déplié');
});

test('retouche de la fiche : à 390 px rien ne sort du volet, menus compris, et la ligne dépliée est entièrement visible après ouverture', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, '?scene=Pause');
  const visible = async (nom: string) => {
    const l = await page.evaluate((n) => {
      const li = [...document.querySelectorAll<HTMLElement>('#calques > li')].find((e) => e.querySelector('.calque-bouton')?.textContent?.includes(n))!;
      const a = li.getBoundingClientRect();
      const b = document.getElementById('calques')!.getBoundingClientRect();
      return { haut: a.top - b.top, bas: b.bottom - a.bottom, gauche: a.left, droite: 390 - a.right };
    }, nom);
    expect(l.haut, `${nom} : haut visible`).toBeGreaterThanOrEqual(-0.5);
    expect(l.bas, `${nom} : bas visible`).toBeGreaterThanOrEqual(-0.5);
    expect(l.gauche).toBeGreaterThanOrEqual(-0.5);
    expect(l.droite).toBeGreaterThanOrEqual(-0.5);
  };
  for (const nom of ['Compte à rebours', 'Retour dans']) {
    await ligneDe(page, nom).locator('.calque-bouton').click();
    await visible(nom);
  }
  await sceneBtn(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await visible('Webcam');
  expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});

test('retouche de la fiche : la liste défile sous l\'en-tête fixe avec un fondu de 16 px, visible seulement quand du contenu est caché de ce côté', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 640 });
  await open(page, '?scene=Pause');
  const liste = page.locator('#calques');
  const etat = () => liste.evaluate((e) => ({ haut: (e as HTMLElement).dataset.fonduHaut, bas: (e as HTMLElement).dataset.fonduBas, masque: getComputedStyle(e).maskImage || getComputedStyle(e).webkitMaskImage, defile: e.scrollHeight > e.clientHeight }));
  for (let i = 0; i < 6; i++) await ajouterCalque(page, 'texte');
  await expect.poll(async () => (await etat()).defile).toBe(true);
  await liste.evaluate((e) => { e.scrollTop = 0; });
  await expect.poll(async () => { const s = await etat(); return `${s.haut}/${s.bas}`; }).toBe('false/true');
  let s = await etat();
  expect(s.masque).toContain('linear-gradient');
  await liste.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await expect.poll(async () => { const t = await etat(); return `${t.haut}/${t.bas}`; }).toBe('true/false');
  await liste.evaluate((e) => { e.scrollTop = 40; });
  await expect.poll(async () => { const t = await etat(); return `${t.haut}/${t.bas}`; }).toBe('true/true');
  // L'en-tête de la fiche ne bouge pas quand la liste défile.
  const y0 = (await docBox(page.locator('#fiche-entete'))).y;
  await liste.evaluate((e) => { e.scrollTop = 0; });
  expect((await docBox(page.locator('#fiche-entete'))).y).toBe(y0);
  await liste.evaluate((e) => { e.scrollTop = 40; });
  expect((await etat()).masque).toContain('16px');
});

// ---------------------------------------------------------------------------------------------
// Tranche Vocal : une quatrième tranche pour la sortie Windows où jouent les voix des coéquipiers.

const vocalTranche = (page: Page) => page.locator('#console .tranche[data-canal="Voice"]');

test('vocal : sans sortie choisie, aucune tranche Vocal ; la ligne Vocal de Paramètres propose « Aucun » puis les sorties, sans « Par défaut »', async ({ page }) => {
  await open(page);
  await expect(vocalTranche(page)).toBeHidden();
  await expect(page.locator('#console .tranche[data-canal]:visible')).toHaveCount(2);
  await page.locator('#reglages-bouton').click();
  const bouton = page.locator('#vocal-bouton');
  await expect(bouton).toContainText('Aucun');
  expect((await hit(bouton)).height).toBeGreaterThanOrEqual(44);
  await bouton.click();
  const menu = page.locator('#vocal-menu');
  await expect(menu).toBeVisible();
  const options = menu.locator('[role="option"]');
  await expect(options).toHaveText(['Aucun', 'Haut-parleurs (Realtek Audio)', 'Haut-parleurs (2- JBL Quantum 600 Game)', 'Casque pour téléphone (2- JBL Quantum 600 Chat)']);
  await expect(options.filter({ hasText: /défaut/i })).toHaveCount(0);
  await insideViewport(page, menu, 'menu Vocal');
  await options.nth(3).click();
  await expect(menu).toBeHidden();
  expect((await calls(page, 'set_voice_output')).at(-1)!.args).toEqual({ name: 'Casque pour téléphone (2- JBL Quantum 600 Chat)' });
  await expect(bouton).toContainText('Casque pour téléphone');
  await expect(vocalTranche(page)).toBeVisible();
  await bouton.click();
  await expect(options.nth(3)).toHaveAttribute('aria-selected', 'true');
  await options.first().click();
  expect((await calls(page, 'set_voice_output')).at(-1)!.args).toEqual({ name: null });
  await expect(vocalTranche(page)).toBeHidden();
  mkdirSync(shots, { recursive: true });
});

test('vocal : l\'ordre des tranches est Micro, Jeu, Vocal, Musique ; Micro et Jeu ne bougent pas quand Vocal apparaît', async ({ page }) => {
  await open(page);
  const mic = page.locator('#console .tranche[data-canal="Mic"]');
  const jeu = page.locator('#console .tranche[data-canal="Desktop"]');
  const avant = [await docBox(mic), await docBox(jeu)];
  await page.locator('#reglages-bouton').click();
  await page.locator('#vocal-bouton').click();
  await page.locator('#vocal-menu [role="option"]').nth(3).click();
  await expect(vocalTranche(page)).toBeVisible();
  await ajouterMusique(page, 0);
  await expect(page.locator('#tranche-musique')).toBeVisible();
  const ordre = await page.locator('#console .tranche[data-canal]:visible').evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.canal));
  expect(ordre).toEqual(['Mic', 'Desktop', 'Voice', 'Music']);
  const xs = await page.locator('#console .tranche:visible').evaluateAll((els) => els.map((e) => e.getBoundingClientRect().x));
  expect([...xs].sort((a, b) => a - b)).toEqual(xs);
  const apres = [await docBox(mic), await docBox(jeu)];
  expect(apres[0]!.y).toBeCloseTo(avant[0]!.y, 0);
  expect(apres[1]!.y).toBeCloseTo(avant[1]!.y, 0);
  await expect(vocalTranche(page).locator('label')).toHaveText('Vocal');
  await expect(vocalTranche(page).locator('.btn-muet')).toHaveAccessibleName('Vocal : activé');
});

test('vocal : même vumètre, même curseur et même bouton On/Off que les autres, qui parlent au moteur', async ({ page }) => {
  await open(page, '?vocal=oui');
  const t = vocalTranche(page);
  await expect(t).toBeVisible();
  await expect(t.locator('.vu')).toHaveCount(1);
  await expect(t.locator('.fader')).toHaveCount(1);
  const muet = t.locator('.btn-muet');
  await expect(muet).toHaveText('On');
  expect((await hit(muet)).height).toBeGreaterThanOrEqual(44);
  await muet.click();
  await expect(muet).toHaveText('Off');
  expect((await calls(page, 'set_muted')).at(-1)!.args).toEqual({ channel: 'Voice', muted: true });
  // Couper le vocal ne touche pas aux autres tranches.
  await expect(page.locator('#muet-mic')).toHaveText('On');
  await expect(page.locator('#muet-bureau')).toHaveText('On');
  await t.locator('.fader').fill('40');
  await expect.poll(async () => (await calls(page, 'set_volume')).some((c) => (c.args as { channel: string }).channel === 'Voice')).toBe(true);
  // Même typographie que le Jeu.
  const police = (loc: Locator) => loc.evaluate((e) => { const c = getComputedStyle(e); return `${c.fontFamily}|${c.fontSize}|${c.fontWeight}`; });
  expect(await police(t.locator('label'))).toBe(await police(page.locator('#console .tranche[data-canal="Desktop"] label')));
  expect(await police(t.locator('.btn-muet'))).toBe(await police(page.locator('#muet-bureau')));
  await setLevels(page, { available: true, mic: 0.5, desktop: 0.1, voice: 0.8 });
  await expect(t.locator('.vu')).toHaveAttribute('data-absent', 'false');
  await expect(page.locator('#niveau-bureau')).toHaveAttribute('data-absent', 'false');
});

test('vocal : sortie choisie mais absente (casque éteint), la tranche reste avec « pas de signal »', async ({ page }) => {
  await open(page, '?vocal=oui');
  await setLevels(page, { available: true, mic: 0.5, desktop: 0.1, voice: 0, voiceAvailable: false });
  await expect(vocalTranche(page)).toBeVisible();
  await expect(vocalTranche(page).locator('.vu')).toHaveAttribute('data-absent', 'true');
  await expect(vocalTranche(page).locator('.tranche-db')).toHaveText('pas de signal');
  await setLevels(page, { available: true, mic: 0.5, desktop: 0.1, voice: 0.6, voiceAvailable: true });
  await expect(vocalTranche(page).locator('.vu')).toHaveAttribute('data-absent', 'false');
});

/** Capuchon et vumètre de chaque tranche visible : rectangles disjoints (même tranche et tranche voisine, 6 px d'air au moins), libellés dans la console. */
async function auditTranches(page: Page, label: string): Promise<void> {
  const r = await page.evaluate(() => {
    const con = document.querySelector('#console')!.getBoundingClientRect();
    return [...document.querySelectorAll<HTMLElement>('#console .tranche')].filter((t) => !t.hidden).map((t) => {
      const vu = t.querySelector('.vu')!.getBoundingClientRect();
      const f = t.querySelector<HTMLElement>('.fader')!;
      const fr = f.getBoundingClientRect();
      const l = parseFloat(getComputedStyle(f).getPropertyValue('--capuchon-l'));
      const cx = fr.x + fr.width / 2;
      const lab = t.querySelector('label')!.getBoundingClientRect();
      const db = t.querySelector('.tranche-db')!.getBoundingClientRect();
      return { canal: t.dataset.canal, vu: [vu.x, vu.x + vu.width], cap: [cx - l / 2, cx + l / 2], prise: fr.width, lab: [lab.x, lab.x + lab.width], db: [db.x, db.x + db.width], con: [con.x, con.x + con.width] };
    });
  });
  for (const [i, t] of r.entries()) {
    expect(t.cap[0]! - t.vu[1]!, `${label} ${t.canal} : air entre le vumètre et le capuchon`).toBeGreaterThanOrEqual(5.5);
    expect(t.prise, `${label} ${t.canal} : zone de prise`).toBeGreaterThanOrEqual(43.9);
    const suivante = r[i + 1];
    if (suivante) expect(suivante.vu[0]! - t.cap[1]!, `${label} ${t.canal} : air entre le capuchon et le vumètre voisin`).toBeGreaterThanOrEqual(5.5);
    expect(t.lab[0]!, `${label} ${t.canal} : libellé, bord gauche`).toBeGreaterThanOrEqual(t.con[0]!);
    expect(t.lab[1]!, `${label} ${t.canal} : libellé, bord droit`).toBeLessThanOrEqual(t.con[1]! - 4);
    expect(t.db[1]!, `${label} ${t.canal} : niveau en dB, bord droit`).toBeLessThanOrEqual(t.con[1]! - 4);
  }
}

test('vocal : capuchons et vumètres disjoints pour deux, trois et quatre tranches, libellés dans la console, rien ne déborde (PC, iPad, iPhone), captures', async ({ page }) => {
  for (const [nom, w, h] of [['pc', 0, 0], ['iphone', 390, 844]] as const) {
    if (w > 0) await page.setViewportSize({ width: w, height: h });
    await open(page);
    await auditTranches(page, `${nom}, deux tranches`);
    await open(page, '?vocal=oui');
    await auditTranches(page, `${nom}, trois tranches (Vocal)`);
    await ajouterMusique(page, 0);
    await expect(page.locator('#tranche-musique')).toBeVisible();
    await expect(vocalTranche(page)).toBeVisible();
    await expect(page.locator('#console .tranches')).toHaveAttribute('data-colonnes', '4');
    await auditTranches(page, `${nom}, quatre tranches`);
    const consoleBox = await docBox(page.locator('#console'));
    expect(await page.locator('#console').evaluate((e) => e.scrollWidth <= e.clientWidth + 1), `${nom} : pas de défilement horizontal`).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
    for (const t of await page.locator('#console .tranche:visible').all()) {
      const b = await docBox(t);
      expect(b.x + b.width, `${nom} : tranche dans la console`).toBeLessThanOrEqual(consoleBox.x + consoleBox.width + 0.5);
      for (const sel of ['.vu', '.btn-muet', '.valeur', 'label', '.tranche-db']) {
        const c = await docBox(t.locator(sel).first());
        expect(c.x, `${nom} ${sel} gauche`).toBeGreaterThanOrEqual(b.x - 0.5);
        expect(c.x + c.width, `${nom} ${sel} droite`).toBeLessThanOrEqual(b.x + b.width + 0.5);
      }
      // Le libellé On/Off tient dans le bouton.
      const muet = t.locator('.btn-muet');
      await muet.click();
      expect(await muet.evaluate((e) => e.scrollWidth <= e.clientWidth + 1), `${nom} : Off dans le bouton`).toBe(true);
      await muet.click();
    }
    await audit44(page, `${nom}, quatre tranches`);
    mkdirSync(shots, { recursive: true });
    await page.locator('#console').screenshot({ path: `${shots}/${test.info().project.name}-mixeur-quatre-tranches-${nom}.png` });
  }
});

test('vocal : les noms réels des sorties tiennent dans Paramètres sur une ligne avec ellipse, la liste les rend en entier, sans débordement du panneau (PC, iPad, iPhone)', async ({ page }) => {
  const long = 'Casque pour téléphone (2- JBL Quantum 600 Chat)';
  for (const [nom, w, h] of [['pc', 0, 0], ['iphone', 390, 844]] as const) {
    if (w > 0) await page.setViewportSize({ width: w, height: h });
    await open(page, '?vocal=oui');
    await page.locator('#reglages-bouton').click();
    const panneau = page.locator('#reglages-panneau');
    const p = await docBox(panneau);
    const bouton = page.locator('#vocal-bouton');
    const bb = await docBox(bouton);
    expect(bb.x, `${nom} : bouton, bord gauche`).toBeGreaterThanOrEqual(p.x - 0.5);
    expect(bb.x + bb.width, `${nom} : bouton, bord droit`).toBeLessThanOrEqual(p.x + p.width + 0.5);
    // Une seule ligne, chevron à l'intérieur du bouton.
    const nomBox = await docBox(page.locator('#vocal-nom'));
    expect(nomBox.height, `${nom} : une seule ligne`).toBeLessThan(26);
    const chev = await docBox(bouton.locator('.encoche'));
    expect(chev.x + chev.width).toBeLessThanOrEqual(bb.x + bb.width + 0.5);
    expect(nomBox.x + nomBox.width).toBeLessThanOrEqual(chev.x + 0.5);
    // Les lignes Caméra, Micro et Vocal restent dans le panneau (leur contenu ne le déborde pas).
    for (const id of ['camera-bouton', 'micro-bouton', 'vocal-bouton']) {
      const bx = await docBox(page.locator(`#${id}`));
      expect(bx.x, `${nom} : ${id} à gauche`).toBeGreaterThanOrEqual(p.x - 0.5);
      expect(bx.x + bx.width, `${nom} : ${id} à droite`).toBeLessThanOrEqual(p.x + p.width + 0.5);
    }
    expect(await panneau.evaluate((e) => [...e.querySelectorAll<HTMLElement>('#camera-bouton, #micro-bouton, #vocal-bouton, #camera-nom, #micro-nom, #vocal-nom')].every((n) => n.scrollWidth <= n.clientWidth + 1 || getComputedStyle(n).textOverflow === 'ellipsis')), `${nom} : noms avec ellipse`).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
    // Liste dépliée : le nom complet est lisible (retour à la ligne permis), aligné à gauche, dans la fenêtre.
    await bouton.click();
    const menu = page.locator('#vocal-menu');
    const option = menu.locator('[role="option"]', { hasText: 'Casque pour téléphone' });
    await expect(option.locator('span')).toHaveText(long);
    expect(await option.locator('span').evaluate((e) => e.scrollWidth <= e.clientWidth + 1), `${nom} : nom entier dans la liste`).toBe(true);
    // Le menu grandit de .97 a 1 a l'ouverture (C2) : mesure apres la fin de la transition.
    await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((x) => x.effect?.getComputedTiming().iterations !== Infinity).map((x) => x.finished.catch(() => undefined))); });
    const mb = await docBox(menu);
    expect(mb.x).toBeGreaterThanOrEqual(-0.5);
    expect(mb.x + mb.width).toBeLessThanOrEqual(page.viewportSize()!.width + 0.5);
    const note = await docBox(menu.locator('.menu-note'));
    const sp = await docBox(option.locator('span'));
    const decal = await menu.locator('.menu-note').evaluate((e) => parseFloat(getComputedStyle(e).paddingLeft));
    expect(Math.abs(note.x + decal - sp.x), `${nom} : note alignée à gauche sur les libellés`).toBeLessThanOrEqual(1.5);
    expect(await menu.locator('.menu-note').evaluate((e) => getComputedStyle(e).textAlign)).toMatch(/start|left/);
    await expect(menu.locator('.menu-note')).toHaveText('Sortie Windows où jouent les voix de vos coéquipiers. Ne choisissez pas la sortie par défaut de Windows, le jeu serait doublé.');
    expect(await menu.evaluate((e) => e.scrollWidth <= e.clientWidth + 1)).toBe(true);
    await insideViewport(page, menu, `${nom} : menu Vocal`);
    // La ligne Micro (même composant) : mêmes garanties avec un nom long.
    await page.keyboard.press('Escape');
    const micro = page.locator('#micro-bouton');
    const mic = await docBox(micro);
    expect(mic.x + mic.width).toBeLessThanOrEqual(p.x + p.width + 0.5);
  }
});

test('vocal : la ligne Vocal de Paramètres, ouverte sur son menu, tient dans la fenêtre (captures)', async ({ page }) => {
  await open(page, '?vocal=oui');
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#vocal-bouton')).toContainText('Casque pour téléphone');
  await insideViewport(page, page.locator('#reglages-panneau'), 'Paramètres avec la ligne Vocal');
  await page.locator('#vocal-bouton').click();
  await expect(page.locator('#vocal-menu .menu-note')).toContainText('sortie par défaut');
  await insideViewport(page, page.locator('#vocal-menu'), 'menu Vocal');
  mkdirSync(shots, { recursive: true });
  await page.screenshot({ path: `${shots}/${test.info().project.name}-parametres-vocal.png`, fullPage: true });
});

// ---------------------------------------------------------------------------------------------
// Profils de stream Twitch : panneau de la pastille (spec 2026-12-10-profils-stream-design.md)

const panneauProfils = (page: Page) => page.locator('#twitch-menu');
const pastilleTwitch = (page: Page) => page.locator('#twitch-etat');
const ouvrirProfils = async (page: Page, query = '?profils=trois'): Promise<void> => {
  await open(page, query);
  await pastilleTwitch(page).click();
  await expect(panneauProfils(page)).toBeVisible();
};
const titreProfil = (page: Page) => page.locator('#pf-titre');
const etatProfil = (page: Page) => page.locator('#pf-etat-texte');
const tagsProfil = (page: Page) => page.locator('#pf-tags-liste .pf-tag-texte');
const dernierAppel = async (page: Page, cmd: string) => (await calls(page, cmd)).at(-1)?.args;

test('profils : au départ, « Mon profil » est actif et la pastille sans catégorie dit « Session Stream »', async ({ page }) => {
  await open(page);
  await expect(pastilleTwitch(page)).toHaveText('Session Stream');
  await expect(pastilleTwitch(page)).toHaveAttribute('data-profil', 'oui');
  await pastilleTwitch(page).click();
  await expect(page.locator('#pf-edition')).toBeVisible();
  await expect(page.locator('#pf-liste .pf-profil')).toHaveCount(1);
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Mon profil');
  await expect(panneauProfils(page).getByText('Twitch connecté')).toBeVisible();
  await expect(page.locator('#modifier-id')).toBeVisible();
});

async function clipPanneau(page: Page): Promise<{ x: number; y: number; width: number; height: number }> {
  const b = await box(panneauProfils(page));
  const vp = page.viewportSize()!;
  // La recherche de catégorie déborde du panneau : la capture la contient.
  const menu = page.locator('#pf-cat-menu');
  const bas = (await menu.isVisible()) ? Math.max(b.y + b.height, (await box(menu)).y + (await box(menu)).height) : b.y + b.height;
  return { x: Math.max(0, b.x - 14), y: 0, width: Math.min(vp.width, b.width + 28), height: Math.min(vp.height, bas + 14) };
}

test('profils : la pastille porte « Session Stream » et la catégorie du profil actif, les quatre gestes se sauvent et partent à Twitch', async ({ page }) => {
  await ouvrirProfils(page);
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"]')).toHaveCount(3);
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('ARC Raiders');
  // 1. Appeler un profil : un clic, le profil devient actif et part.
  await page.getByRole('radio', { name: 'WoW' }).click();
  expect(await dernierAppel(page, 'select_profile')).toEqual({ id: 'p2' });
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · World of Warcraft');
  await expect(titreProfil(page)).toHaveValue('Donjons de la saison');
  await expect(etatProfil(page)).toHaveText(/^Envoyé à Twitch à \d{2}:\d{2}$/);
  // 2. Titre : Entrée envoie sans retour à la ligne ; compteur ; saisie bloquée à 140.
  await titreProfil(page).fill('Nouveau titre');
  await expect(page.locator('#pf-titre-compte')).toHaveText('13 / 140');
  await titreProfil(page).press('Enter');
  expect(await dernierAppel(page, 'set_profile_title')).toEqual({ title: 'Nouveau titre' });
  await expect(titreProfil(page)).toHaveValue('Nouveau titre');
  await titreProfil(page).fill('x'.repeat(200));
  await expect(page.locator('#pf-titre-compte')).toHaveText('140 / 140');
  expect([...(await titreProfil(page).inputValue())].length).toBe(140);
  // L'envoi part aussi à la perte du focus, et une seule fois.
  const avant = (await calls(page, 'set_profile_title')).length;
  await titreProfil(page).fill('Titre quitté');
  await page.locator('#pf-nouveau').focus();
  await expect.poll(async () => (await calls(page, 'set_profile_title')).length).toBe(avant + 1);
  expect(await dernierAppel(page, 'set_profile_title')).toEqual({ title: 'Titre quitté' });
  // Sans modification, perdre le focus n'envoie rien.
  await titreProfil(page).focus();
  await page.locator('#pf-nouveau').focus();
  expect((await calls(page, 'set_profile_title')).length).toBe(avant + 1);
});

test('profils : le titre garde une ligne par saut collé et grandit avec le texte', async ({ page }) => {
  await ouvrirProfils(page);
  const t = titreProfil(page);
  const court = (await box(t)).height;
  expect(court).toBeGreaterThanOrEqual(64);
  await t.fill('mot '.repeat(35).trim());
  const long = (await box(t)).height;
  expect(long).toBeGreaterThan(court);
  await t.evaluate((e) => {
    const a = e as HTMLTextAreaElement;
    a.value = 'a\nb\r\nc';
    a.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await expect(t).toHaveValue('a b c');
});

test('profils : recherche de catégorie après 250 ms, huit résultats au plus, clavier, choix enregistré', async ({ page }) => {
  await ouvrirProfils(page, '?profils=trois&latence=500');
  await page.locator('#pf-cat').click();
  const champ = page.locator('#pf-cat-champ');
  await expect(champ).toBeFocused();
  await expect(page.locator('#pf-cat-menu')).toBeVisible();
  await champ.pressSequentially('wo', { delay: 40 });
  // Rien ne part avant la pause de 250 ms, puis une seule requête ; l'attente est annoncée.
  expect((await calls(page, 'search_categories')).length).toBe(0);
  await expect(page.locator('#pf-cat-etat')).toHaveText('Recherche…');
  await expect.poll(async () => (await calls(page, 'search_categories')).length).toBe(1);
  expect(await dernierAppel(page, 'search_categories')).toEqual({ query: 'wo' });
  const options = page.locator('#pf-cat-liste [role="option"]');
  await expect(options).toHaveCount(8);
  await expect(page.locator('#pf-cat-etat')).toBeHidden();
  // Clavier : flèche bas, Entrée.
  await expect(options.first()).toHaveAttribute('aria-selected', 'true');
  await champ.press('ArrowDown');
  await expect(options.nth(1)).toHaveAttribute('aria-selected', 'true');
  await expect(champ).toHaveAttribute('aria-activedescendant', 'pf-cat-opt-1');
  await champ.press('Enter');
  expect(await dernierAppel(page, 'set_profile_category')).toEqual({ category: { id: '4', name: 'World of Tanks', boxArtUrl: '' } });
  await expect(page.locator('#pf-cat-nom')).toHaveText('World of Tanks');
  await expect(page.locator('#pf-cat-menu')).toBeHidden();
  await expect(page.locator('#pf-cat')).toBeFocused();
  await expect(page.locator('#pf-cat-jaq')).toHaveText('WT');
});

test('profils : « Aucune catégorie » quand la recherche ne trouve rien, Échap ferme la recherche puis le panneau', async ({ page }) => {
  await ouvrirProfils(page);
  await page.locator('#pf-cat').click();
  await page.locator('#pf-cat-champ').fill('zzzz');
  await expect(page.locator('#pf-cat-etat')).toHaveText('Aucune catégorie');
  await expect(page.locator('#pf-cat-liste [role="option"]')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(page.locator('#pf-cat-menu')).toBeHidden();
  await expect(panneauProfils(page)).toBeVisible();
  await expect(page.locator('#pf-cat')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(panneauProfils(page)).toBeHidden();
  expect((await calls(page, 'set_profile_category')).length).toBe(0);
});

test('profils : tags, Entrée, virgule ou espace valident, caractères refusés non insérés, doublons ignorés, dix au plus', async ({ page }) => {
  await ouvrirProfils(page);
  await expect(tagsProfil(page)).toHaveText(['Français', 'FPS', 'Extraction', 'Coop']);
  await expect(page.locator('#pf-tags-compte')).toHaveText('4 / 10');
  const champ = page.locator('#pf-tag-champ');
  await champ.click();
  await champ.pressSequentially('Duo#!');
  await expect(champ).toHaveValue('Duo');
  await champ.press('Enter');
  expect(await dernierAppel(page, 'set_profile_tags')).toEqual({ tags: ['Français', 'FPS', 'Extraction', 'Coop', 'Duo'] });
  await champ.pressSequentially('Solo ');
  await expect(tagsProfil(page)).toHaveCount(6);
  await champ.pressSequentially('Nuit,');
  await expect(tagsProfil(page)).toHaveCount(7);
  await expect(champ).toHaveValue('');
  // Doublon sans tenir compte de la casse : ignoré.
  const n = (await calls(page, 'set_profile_tags')).length;
  await champ.pressSequentially('fps');
  await champ.press('Enter');
  await expect(tagsProfil(page)).toHaveCount(7);
  expect((await calls(page, 'set_profile_tags')).length).toBe(n);
  // 25 caractères au plus.
  await champ.pressSequentially('a'.repeat(40));
  await expect(champ).toHaveValue('a'.repeat(25));
  await champ.press('Enter');
  await expect(tagsProfil(page)).toHaveCount(8);
  // Dix tags : le champ disparaît ; retirer un tag le ramène.
  await champ.pressSequentially('un');
  await champ.press('Enter');
  await champ.pressSequentially('deux');
  await champ.press('Enter');
  await expect(tagsProfil(page)).toHaveCount(10);
  await expect(page.locator('#pf-tags-compte')).toHaveText('10 / 10');
  await expect(champ).toBeHidden();
  await page.getByRole('button', { name: 'Retirer le tag Coop' }).click();
  await expect(tagsProfil(page)).toHaveCount(9);
  await expect(champ).toBeVisible();
  expect((await dernierAppel(page, 'set_profile_tags')).tags).not.toContain('Coop');
});

test('profils : renommer sur place, dupliquer, suppression du profil actif refusée, nouveau profil en renommage', async ({ page }) => {
  await ouvrirProfils(page);
  // Renommer sur place (comme une scène) : Entrée valide, Échap annule.
  await page.getByRole('button', { name: 'Renommer le profil' }).click();
  const champ = page.getByRole('textbox', { name: 'Nom du profil' });
  await expect(champ).toBeFocused();
  await champ.fill('Raids');
  await champ.press('Escape');
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('ARC Raiders');
  await page.getByRole('button', { name: 'Renommer le profil' }).click();
  await page.getByRole('textbox', { name: 'Nom du profil' }).fill('Raids');
  await page.getByRole('textbox', { name: 'Nom du profil' }).press('Enter');
  expect(await dernierAppel(page, 'rename_profile')).toEqual({ id: 'p1', name: 'Raids' });
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Raids');
  // Un nom déjà pris est refusé avec un message, le nom reste.
  await page.getByRole('button', { name: 'Renommer le profil' }).click();
  await page.getByRole('textbox', { name: 'Nom du profil' }).fill('wow');
  await page.getByRole('textbox', { name: 'Nom du profil' }).press('Enter');
  await expect(page.locator('#alerte')).toContainText('s\'appelle déjà');
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Raids');
  // Dupliquer : « <nom> copie », pas active.
  await page.getByRole('button', { name: 'Options du profil Raids', exact: true }).click();
  await expect(page.locator('#pf-menu')).toBeVisible();
  await page.getByRole('button', { name: 'Dupliquer' }).click();
  await expect(page.getByRole('radio', { name: 'Raids copie' })).toHaveAttribute('aria-checked', 'false');
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Raids');
  // Le profil actif ne se supprime pas : bouton désactivé, rien n'est demandé.
  await page.getByRole('button', { name: 'Options du profil Raids', exact: true }).click();
  await expect(page.locator('#pf-supprimer')).toHaveAttribute('aria-disabled', 'true');
  expect((await calls(page, 'delete_profile')).length).toBe(0);
  await page.keyboard.press('Escape');
  // Nouveau profil : « Nouveau profil » en renommage, actif, « Titre requis » tant que le titre est vide.
  await page.locator('#pf-nouveau').click();
  await expect(page.getByRole('textbox', { name: 'Nom du profil' })).toHaveValue('Nouveau profil');
  await expect(page.getByRole('textbox', { name: 'Nom du profil' })).toBeFocused();
  await page.getByRole('textbox', { name: 'Nom du profil' }).press('Enter');
  await expect(pastilleTwitch(page)).toHaveText('Session Stream');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Nouveau profil');
  await expect(etatProfil(page)).toHaveText('Titre requis');
  await expect(titreProfil(page)).toHaveValue('');
});

test('profils : le menu « … » se ferme au clic dehors et à Échap, sans fermer le panneau', async ({ page }) => {
  await ouvrirProfils(page);
  await page.getByRole('button', { name: 'Options du profil ARC Raiders', exact: true }).click();
  await expect(page.locator('#pf-menu')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#pf-menu')).toBeHidden();
  await expect(panneauProfils(page)).toBeVisible();
  await page.getByRole('button', { name: 'Options du profil ARC Raiders', exact: true }).click();
  await page.locator('#pf-titre-compte').click();
  await expect(page.locator('#pf-menu')).toBeHidden();
  await expect(panneauProfils(page)).toBeVisible();
});

test('profils : la ligne d\'état dit pourquoi l\'envoi a échoué, en clair', async ({ page }) => {
  await ouvrirProfils(page, '?profils=trois&envoi=hors');
  await expect(page.locator('#pf-etat')).toHaveAttribute('aria-live', 'polite');
  await titreProfil(page).fill('Autre');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toHaveText('Non envoyé : Twitch injoignable.');
  await expect(page.locator('#pf-reconnecter')).toBeHidden();
  await open(page, '?profils=trois&envoi=refus');
  await pastilleTwitch(page).click();
  await titreProfil(page).fill('Autre');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toContainText('Non envoyé : tag refusé par Twitch');
  if (test.info().project.name === 'main-desktop') {
    await page.waitForTimeout(400);
    await page.screenshot({ path: `${shots}/pc-profils-erreur.png`, clip: await clipPanneau(page) });
  }
});

test('profils : « Reconnexion requise » propose « Se reconnecter », qui lance la connexion existante puis renvoie le profil', async ({ page }) => {
  await ouvrirProfils(page, '?profils=trois&envoi=reconnexion');
  await titreProfil(page).fill('Autre');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toHaveText('Reconnexion requise');
  const bouton = page.getByRole('button', { name: 'Se reconnecter' });
  await expect(bouton).toBeVisible();
  await bouton.click();
  await expect(panneauProfils(page)).toBeHidden();
  await expect(page.locator('#connexion-panneau')).toBeVisible();
  await expect(page.locator('#connexion-code')).toHaveText('ABCD-EFGH');
  expect((await calls(page, 'login_start')).length).toBe(1);
  // La connexion aboutit : la pastille revient et le profil est renvoyé.
  await expect(pastilleTwitch(page)).toBeVisible({ timeout: 15_000 });
  await expect(page.locator('#connexion-bouton')).toBeHidden();
  await expect.poll(async () => (await calls(page, 'send_profile')).length).toBe(1);
  await pastilleTwitch(page).click();
  await expect(etatProfil(page)).toHaveText(/^Envoyé à Twitch à \d{2}:\d{2}$/);
});

test('profils : fermer le panneau pendant la reconnexion rend la pastille', async ({ page }) => {
  await ouvrirProfils(page, '?profils=trois&envoi=reconnexion&latence=0');
  await titreProfil(page).fill('Autre');
  await titreProfil(page).press('Enter');
  await page.getByRole('button', { name: 'Se reconnecter' }).click();
  await expect(page.locator('#connexion-panneau')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('#connexion-panneau')).toBeHidden();
  await expect(pastilleTwitch(page)).toBeVisible();
});

test('profils : la liste, le titre, la catégorie et les tags sont rangés sur une grille (rangs 36 / 44 px, pastilles 28 / 36 px)', async ({ page }, info) => {
  await ouvrirProfils(page);
  const rang = hauteurLigne(info);
  for (const r of await page.locator('#pf-liste .pf-profil').all()) expect((await box(r)).height).toBe(rang);
  expect((await box(page.locator('#pf-nouveau'))).height).toBe(rang);
  for (const t of await page.locator('#pf-tags .pf-tag').all()) expect((await box(t)).height).toBe(hauteurPastille(info));
  expect((await box(page.locator('#pf-tag-champ'))).height).toBe(hauteurPastille(info));
  // Mêmes bords gauche et droit pour le titre, la catégorie et les rangs : une seule colonne.
  const colonne = await box(page.locator('#pf-titre'));
  for (const l of [page.locator('#pf-cat'), page.locator('#pf-liste .pf-profil').first()]) {
    const b = await box(l);
    expect(Math.abs(b.x - colonne.x)).toBeLessThanOrEqual(0.5);
    expect(Math.abs(b.x + b.width - (colonne.x + colonne.width))).toBeLessThanOrEqual(0.5);
  }
  // Crayon et « … » ont la même taille et le même centre vertical que le rang.
  const crayon = await box(page.getByRole('button', { name: 'Renommer le profil' }));
  const points = await box(page.getByRole('button', { name: 'Options du profil ARC Raiders', exact: true }));
  const ligne = await box(page.locator('#pf-liste .pf-profil').first());
  expect(crayon.width).toBe(points.width);
  expect(Math.abs(crayon.y + crayon.height / 2 - (ligne.y + ligne.height / 2))).toBeLessThanOrEqual(0.5);
  expect(Math.abs(points.y + points.height / 2 - (ligne.y + ligne.height / 2))).toBeLessThanOrEqual(0.5);
  expect(points.x + points.width).toBeLessThanOrEqual(ligne.x + ligne.width);
  // Zones de clic de 44 px.
  for (const l of [page.getByRole('button', { name: 'Renommer le profil' }), page.getByRole('button', { name: 'Options du profil ARC Raiders', exact: true }), page.locator('#pf-nouveau'), page.locator('#modifier-id'), page.locator('#pf-cat')]) {
    expect((await hit(l)).height).toBeGreaterThanOrEqual(44);
  }
});

for (const [nom, largeur, hauteur] of [['pc', 1440, 900], ['ipad', 820, 1180], ['iphone', 390, 844]] as const) {
  test(`profils : panneau entièrement dans la fenêtre à ${largeur} px, aucun débordement avec un nom long et dix tags de 25 caractères (${nom})`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: hauteur });
    await ouvrirProfils(page, '?profils=long');
    const p = panneauProfils(page);
    await insideViewport(page, p, 'panneau');
    expect(await p.evaluate((e) => e.scrollWidth <= e.clientWidth + 0.5)).toBe(true);
    const pb = await box(p);
    expect(pb.width).toBeLessThanOrEqual(384.5);
    // Aucun élément ne dépasse le panneau, à droite comme à gauche.
    const sorties = await p.evaluate((e) => {
      const r = e.getBoundingClientRect();
      const out: string[] = [];
      for (const c of e.querySelectorAll<HTMLElement>('*')) {
        const b = c.getBoundingClientRect();
        if (b.width === 0 || b.height === 0) continue;
        if (b.left < r.left - 0.5 || b.right > r.right + 0.5) out.push(`${c.className || c.tagName} ${Math.round(b.left)}-${Math.round(b.right)} / ${Math.round(r.left)}-${Math.round(r.right)}`);
      }
      return out;
    });
    expect(sorties).toEqual([]);
    await expect(page.locator('#pf-tags .pf-tag')).toHaveCount(10);
    // La pastille de l'en-tête coupe le nom par une ellipse sans élargir l'en-tête.
    const nom = await page.locator('#twitch-nom').evaluate((e) => ({ plein: e.scrollWidth > e.clientWidth, ellipse: getComputedStyle(e).textOverflow }));
    expect(nom.ellipse).toBe('ellipsis');
    if (largeur > 640) expect(nom.plein).toBe(true);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
    // La recherche de catégorie reste, elle aussi, dans la fenêtre.
    await page.locator('#pf-cat').click();
    await page.locator('#pf-cat-champ').fill('wo');
    await expect(page.locator('#pf-cat-liste [role="option"]')).toHaveCount(8);
    await insideViewport(page, page.locator('#pf-cat-menu'), 'recherche de catégorie');
  });
}

test('profils : la flèche du panneau vise la pastille, à droite sur PC et iPad, sous elle sur iPhone', async ({ page }) => {
  for (const largeur of [1440, 820, 390]) {
    await page.setViewportSize({ width: largeur, height: 900 });
    await ouvrirProfils(page);
    const pastille = await box(pastilleTwitch(page));
    const fleche = await panneauProfils(page).evaluate((e) => {
      const r = e.getBoundingClientRect();
      const c = getComputedStyle(e, '::before');
      const g = c.insetInlineStart !== 'auto' && c.left !== 'auto' ? parseFloat(c.left) : r.width - parseFloat(c.right) - parseFloat(c.width);
      return { x: r.x + g + parseFloat(c.width) / 2 };
    });
    expect(fleche.x, `flèche à ${largeur}`).toBeGreaterThanOrEqual(pastille.x - 1);
    expect(fleche.x, `flèche à ${largeur}`).toBeLessThanOrEqual(pastille.x + pastille.width + 1);
    await pastilleTwitch(page).click();
  }
});

test('en-tête iPhone : le point vert de la pastille ne recouvre jamais le titre « StreamLight », même avec un profil', async ({ page }) => {
  for (const [largeur, query] of [[390, ''], [390, '?profils=long'], [375, '?profils=long'], [360, '?profils=trois']] as const) {
    await page.setViewportSize({ width: largeur, height: 844 });
    await open(page, query);
    const titre = await box(page.locator('.titre'));
    const point = await box(page.locator('#twitch-etat .pastille'));
    const direct = await box(page.locator('#direct'));
    const texte = await page.locator('.titre').evaluate((e) => {
      const r = document.createRange();
      r.selectNodeContents(e);
      const b = r.getBoundingClientRect();
      return { droite: b.right, plein: e.scrollWidth > e.clientWidth };
    });
    expect(texte.droite, `${largeur} px : le texte du titre finit avant le point`).toBeLessThanOrEqual(point.x - 4);
    expect(titre.x + titre.width, `${largeur} px : la boîte du titre finit avant la pastille`).toBeLessThanOrEqual((await box(pastilleTwitch(page))).x + 1);
    expect(point.x + point.width).toBeLessThanOrEqual(direct.x);
    // Le nom du profil n'est pas affiché à cette largeur : point et encoche seuls.
    expect((await box(pastilleTwitch(page))).width).toBeLessThanOrEqual(64);
  }
});

test('profils : captures du panneau (repos, menu d\'actions, recherche de catégorie) au PC et à l\'iPhone', async ({ page }, info) => {
  test.skip(info.project.name !== 'main-desktop', 'captures faites au bureau');
  mkdirSync(shots, { recursive: true });
  for (const [nom, largeur, hauteur] of [['pc', 1440, 900], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: largeur, height: hauteur });
    await ouvrirProfils(page);
    await page.waitForTimeout(400); // fin de la rotation de l'encoche
    await page.screenshot({ path: `${shots}/${nom}-profils-repos.png` });
    await page.getByRole('button', { name: 'Options du profil ARC Raiders', exact: true }).click();
    await page.screenshot({ path: `${shots}/${nom}-profils-actions.png`, clip: await clipPanneau(page) });
    await page.keyboard.press('Escape');
    await page.locator('#pf-cat').click();
    await page.locator('#pf-cat-champ').fill('world');
    await expect(page.locator('#pf-cat-liste [role="option"]')).toHaveCount(5);
    await page.screenshot({ path: `${shots}/${nom}-profils-categorie.png`, clip: await clipPanneau(page) });
  }
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, '?profils=trois&envoi=hors');
  await pastilleTwitch(page).click();
  await titreProfil(page).fill('Autre titre');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toContainText('Non envoyé');
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/iphone-profils-erreur.png`, clip: await clipPanneau(page) });
});

test('profils : un nouveau profil reprend les réglages actuels de la chaîne, sans rien renvoyer', async ({ page }) => {
  await ouvrirProfils(page, '?profils=trois&chaine=oui');
  await page.locator('#pf-nouveau').click();
  await page.getByRole('textbox', { name: 'Nom du profil' }).press('Enter');
  await expect(pastilleTwitch(page)).toHaveText('Session Stream · ARC Raiders');
  await expect(page.locator('#pf-liste [role="radio"][aria-checked="true"]')).toHaveText('Nouveau profil');
  await expect(titreProfil(page)).toHaveValue('En direct sur la chaîne');
  await expect(page.locator('#pf-cat-nom')).toHaveText('ARC Raiders');
  await expect(tagsProfil(page)).toHaveText(['Français', 'FPS']);
  await expect(etatProfil(page)).toHaveText('');
  expect((await calls(page, 'set_profile_title')).length).toBe(0);
});

test('profils : la pastille de la ligne d\'état est sur la première ligne du texte, les lignes suivantes dans la colonne du texte', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await ouvrirProfils(page, '?profils=trois&envoi=refus');
  await titreProfil(page).fill('Autre');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toContainText('Non envoyé : tag refusé');
  const m = await page.evaluate(() => {
    const point = document.querySelector<HTMLElement>('#pf-etat > .pastille')!.getBoundingClientRect();
    const texte = document.getElementById('pf-etat-texte')!;
    const r = document.createRange();
    r.selectNodeContents(texte);
    const lignes = [...r.getClientRects()];
    const t = texte.getBoundingClientRect();
    return { point: { top: point.top, bottom: point.bottom, right: point.right }, premiere: { top: lignes[0]!.top, bottom: lignes[0]!.bottom }, nb: new Set(lignes.map((l) => Math.round(l.top))).size, texteGauche: t.left };
  });
  expect(m.nb, 'le message tient sur deux lignes').toBeGreaterThanOrEqual(2);
  expect(m.point.top).toBeGreaterThanOrEqual(m.premiere.top - 0.5);
  expect(m.point.bottom).toBeLessThanOrEqual(m.premiere.bottom + 0.5);
  expect(m.texteGauche).toBeGreaterThanOrEqual(m.point.right + 4);
  // « Envoi… » et « Envoyé » suivent la même règle : la pastille ne passe jamais sous le texte.
  await open(page, '?profils=trois');
  await pastilleTwitch(page).click();
  await titreProfil(page).fill('Autre bis');
  await titreProfil(page).press('Enter');
  await expect(etatProfil(page)).toHaveText(/^Envoyé à Twitch/);
  const meme = await page.evaluate(() => {
    const point = document.querySelector<HTMLElement>('#pf-etat > .pastille')!.getBoundingClientRect();
    const t = document.getElementById('pf-etat-texte')!.getBoundingClientRect();
    return { point: point.top + point.height / 2, centre: t.top + t.height / 2, droite: point.right, gauche: t.left };
  });
  expect(Math.abs(meme.point - meme.centre)).toBeLessThanOrEqual(1.5);
  expect(meme.gauche).toBeGreaterThanOrEqual(meme.droite + 4);
});

// ---------------------------------------------------------------------------------------------
// Alerte de sub : une ligne sous Tchat dans la fiche de la scène, « Tester » et un interrupteur

const ligneAlerte = (page: Page) => page.locator('#calques > li.calque-alerte');
const testerAlerte = (page: Page) => page.locator('#alerte-tester');
/** Déplie la ligne Alerte de sub : « Tester l'alerte » et « Reconnecter Twitch » sont dans son panneau. */
async function deplierAlerte(page: Page): Promise<void> {
  const b = ligneAlerte(page).locator('.calque-bouton');
  if ((await b.getAttribute('aria-expanded')) !== 'true') await b.click();
  await expect(testerAlerte(page)).toBeVisible();
}
const interrupteurAlerte = (page: Page) => ligneAlerte(page).locator('.calque-interrupteur');

test('alerte de sub : la ligne est juste sous Tchat, au même rang dans les six scènes, sans poignée ni épingle, avec son icône, son nom, « Tester l\'alerte » dans son panneau et un interrupteur actif', async ({ page }) => {
  await open(page);
  const rangs: number[] = [];
  for (const nom of SCENES) {
    await sceneBtn(page, nom).click();
    await expect(ligneAlerte(page), `${nom} : ligne Alerte de sub`).toHaveCount(1);
    expect(await ligneAlerte(page).evaluate((li) => li.previousElementSibling?.classList.contains('calque-tchat')), `${nom} : sous Tchat`).toBe(true);
    await expect(ligneAlerte(page).locator('.calque-nom')).toHaveText('Alerte de sub');
    await expect(ligneAlerte(page).locator('.calque-icone svg')).toHaveCount(1);
    await expect(ligneAlerte(page).locator('.calque-epingle')).toHaveCount(0);
    await expect(testerAlerte(page)).toBeHidden();
    await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'true');
    await expect(ligneAlerte(page).locator('.calque-poignee')).toHaveCount(0);
    rangs.push(await ligneAlerte(page).evaluate((li) => [...li.parentElement!.children].indexOf(li)));
  }
  expect(new Set(rangs).size, 'même rang dans toutes les scènes').toBe(1);
  await deplierAlerte(page);
  await expect(testerAlerte(page)).toHaveText("Tester l'alerte");
});

test('alerte de sub : même grille que Tchat (icône, nom, résumé, interrupteur au pixel), hauteurs, cibles de 44 px', async ({ page }, info) => {
  await open(page);
  const m = await page.evaluate(() => {
    const x = (e: Element, droite = false) => { const r = e.getBoundingClientRect(); return Math.round((droite ? r.right : r.left) * 100) / 100; };
    const de = (cls: string) => document.querySelector(`#calques > li.${cls}`)!;
    const cote = (li: Element) => ({
      icone: x(li.querySelector('.calque-icone')!),
      nom: x(li.querySelector('.calque-bouton')!),
      detail: li.querySelector('.calque-detail') ? x(li.querySelector('.calque-detail')!, true) : null,
      interrupteur: x(li.querySelector('.calque-interrupteur')!),
      chevron: li.querySelector('.calque-chevron') ? x(li.querySelector('.calque-chevron')!) : null,
      hauteur: li.querySelector('.calque-ligne')!.getBoundingClientRect().height,
    });
    return { alerte: cote(de('calque-alerte')), tchat: cote(de('calque-tchat')) };
  });
  expect({ ...m.alerte, chevron: null }).toEqual({ ...m.tchat, chevron: null });
  expect(m.alerte.hauteur).toBe(hauteurLigne(info));
  await deplierAlerte(page);
  const bouton = await docBox(testerAlerte(page));
  expect(bouton.height).toBe(hauteurPastille(info));
  expect((await hit(testerAlerte(page))).height).toBeGreaterThanOrEqual(43.9);
  expect((await hit(interrupteurAlerte(page))).height).toBeGreaterThanOrEqual(44);
  expect((await hit(interrupteurAlerte(page))).width).toBeGreaterThanOrEqual(44);
});

for (const [nom, largeur, hauteur] of [['PC', 1440, 900], ['iPad', 834, 1194], ['iPhone', 390, 844], ['iPhone étroit', 360, 740]] as const) {
  test(`alerte de sub : rien ne déborde de la ligne ni de la fiche (${nom})`, async ({ page }) => {
    await page.setViewportSize({ width: largeur, height: hauteur });
    await open(page);
    const m = await page.evaluate(() => {
      const li = document.querySelector('#calques > li.calque-alerte')!;
      const ligne = li.querySelector('.calque-ligne')!.getBoundingClientRect();
      const liste = document.getElementById('calques')!;
      const enfants = [...li.querySelectorAll('.calque-ligne > *')].map((e) => e.getBoundingClientRect());
      return {
        debordeLigne: li.querySelector('.calque-ligne')!.scrollWidth > li.querySelector('.calque-ligne')!.clientWidth + 1,
        debordeListe: liste.scrollWidth > liste.clientWidth + 1,
        page: document.documentElement.scrollWidth > window.innerWidth + 1,
        horsLigne: enfants.some((r) => r.left < ligne.left - 0.5 || r.right > ligne.right + 0.5),
        nom: (li.querySelector('.calque-nom') as HTMLElement).scrollWidth > (li.querySelector('.calque-nom') as HTMLElement).clientWidth + 1,
      };
    });
    expect(m, `${nom} : ${JSON.stringify(m)}`).toEqual({ debordeLigne: false, debordeListe: false, page: false, horsLigne: false, nom: false });
    await deplierAlerte(page);
    expect(await testerAlerte(page).isVisible()).toBe(true);
  });
}

test('alerte de sub : « Tester » joue l\'alerte une seule fois par appui, quelle que soit la façon de l\'appuyer', async ({ page }) => {
  await open(page);
  expect(await calls(page, 'test_sub_alert')).toHaveLength(0);
  await deplierAlerte(page);
  await testerAlerte(page).click();
  await expect.poll(async () => (await calls(page, 'test_sub_alert')).length).toBe(1);
  await testerAlerte(page).focus();
  await page.keyboard.press('Enter');
  await expect.poll(async () => (await calls(page, 'test_sub_alert')).length).toBe(2);
  await page.keyboard.press('Space');
  await expect.poll(async () => (await calls(page, 'test_sub_alert')).length).toBe(3);
  // Aucune erreur affichée, et le bouton reste à sa place.
  await expect(page.locator('#alerte')).toBeHidden();
  await expect(testerAlerte(page)).toHaveText("Tester l'alerte");
});

test('alerte de sub : l\'interrupteur coupe l\'alerte (enregistré), grise la ligne et rend « Tester » inactif ; le rallumer rétablit tout', async ({ page }) => {
  await open(page);
  await deplierAlerte(page);
  await interrupteurAlerte(page).click();
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'false');
  expect((await calls(page, 'set_sub_alert')).map((c) => c.args)).toEqual([{ enabled: false }]);
  await expect(ligneAlerte(page)).toHaveAttribute('data-masque', 'true');
  await expect(testerAlerte(page)).toHaveAttribute('aria-disabled', 'true');
  await testerAlerte(page).click({ force: true });
  expect(await calls(page, 'test_sub_alert')).toHaveLength(0);
  // Le réglage vaut pour toutes les scènes et reste après un changement de scène.
  await sceneBtn(page, 'Jeu').click();
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'false');
  await interrupteurAlerte(page).click();
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'true');
  expect((await calls(page, 'set_sub_alert')).map((c) => c.args)).toEqual([{ enabled: false }, { enabled: true }]);
  await deplierAlerte(page);
  await expect(testerAlerte(page)).not.toHaveAttribute('aria-disabled', 'true');
  await testerAlerte(page).click();
  await expect.poll(async () => (await calls(page, 'test_sub_alert')).length).toBe(1);
});

test('alerte de sub : coupée au démarrage elle est lue coupée ; non installée, « Tester » et l\'interrupteur sont inactifs', async ({ page }) => {
  await open(page, '?alerte=coupee');
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'false');
  await deplierAlerte(page);
  await expect(testerAlerte(page)).toHaveAttribute('aria-disabled', 'true');
  await page.goto('/?alerte=absente');
  await deplierAlerte(page);
  await expect(testerAlerte(page)).toHaveAttribute('aria-disabled', 'true');
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-disabled', 'true');
  await interrupteurAlerte(page).click({ force: true });
  expect(await calls(page, 'set_sub_alert')).toHaveLength(0);
});

const reconnecterAlerte = (page: Page) => page.locator('#alerte-reconnecter');

async function geometrieAlerte(page: Page) {
  return page.evaluate(() => {
    const li = document.querySelector('#calques > li.calque-alerte')!;
    const ligne = li.querySelector('.calque-ligne')!;
    const r = (e: Element | null) => (e ? e.getBoundingClientRect() : null);
    const nom = li.querySelector('.calque-nom') as HTMLElement;
    const lg = ligne.getBoundingClientRect();
    const tester = r(document.getElementById('alerte-tester'))!;
    const reco = r(document.getElementById('alerte-reconnecter'));
    const panneau = r(li.querySelector('.calque-panneau'))!;
    return {
      texte: nom.textContent,
      ligneH: lg.height,
      interrupteurX: li.querySelector('.calque-interrupteur')!.getBoundingClientRect().x,
      tester: { x: tester.x, y: tester.y, w: tester.width, h: tester.height, r: tester.right },
      reco: reco && reco.width > 0 ? { x: reco.x, y: reco.y, w: reco.width, h: reco.height, r: reco.right } : null,
      panneauR: panneau.right,
      nomCoupe: nom.scrollWidth > nom.clientWidth + 1,
      deborde: ligne.scrollWidth > ligne.clientWidth + 1,
      horsLigne: [...ligne.children].some((e) => e.getBoundingClientRect().right > lg.right + 0.5 || e.getBoundingClientRect().left < lg.left - 0.5),
    };
  });
}

for (const [nom, largeur, hauteur] of [['PC', 1440, 960], ['iPad', 834, 1194], ['iPhone', 390, 844], ['iPhone étroit', 360, 740]] as const) {
  test(`alerte de sub : Reconnecter Twitch s'ajoute au panneau sans rien bouger ni déborder (${nom})`, async ({ page }, info) => {
    await page.setViewportSize({ width: largeur, height: hauteur });
    await open(page);
    await deplierAlerte(page);
    const sans = await geometrieAlerte(page);
    await page.goto('/?alerte=reconnexion');
    await expect(ligneAlerte(page)).toHaveAttribute('data-etat', 'reconnexion-requise');
    await expect(ligneAlerte(page).locator('.calque-detail')).toHaveText('Reconnexion requise');
    await deplierAlerte(page);
    await expect(reconnecterAlerte(page)).toBeVisible();
    await expect(reconnecterAlerte(page)).toHaveText('Reconnecter Twitch');
    const avec = await geometrieAlerte(page);
    expect(sans.texte).toBe('Alerte de sub');
    expect(avec.texte).toBe('Alerte de sub');
    // La ligne ne bouge pas et « Tester l'alerte » garde sa place.
    expect(avec.ligneH).toBe(sans.ligneH);
    expect(Math.abs(avec.interrupteurX - sans.interrupteurX), nom).toBeLessThanOrEqual(0.5);
    expect(Math.abs(avec.tester.x - sans.tester.x), nom).toBeLessThanOrEqual(0.5);
    expect(Math.abs(avec.tester.y - sans.tester.y), nom).toBeLessThanOrEqual(0.5);
    expect(avec.nomCoupe, `${nom} : nom coupé`).toBe(false);
    expect(avec.deborde || avec.horsLigne, `${nom} : débordement`).toBe(false);
    // Les deux boutons ne se touchent pas, tiennent dans le panneau et ont la même hauteur.
    const reco = avec.reco!;
    const t = avec.tester;
    const separes = reco.r <= t.x + 0.5 || t.r <= reco.x + 0.5 || reco.y >= t.y + t.h - 0.5 || t.y >= reco.y + reco.h - 0.5;
    expect(separes, `${nom} : boutons séparés`).toBe(true);
    expect(reco.r).toBeLessThanOrEqual(avec.panneauR + 0.5);
    expect(reco.h).toBe(t.h);
    expect(reco.h).toBe(hauteurPastille(info));
    await expect(reconnecterAlerte(page)).toHaveAccessibleName(/Reconnecter Twitch/);
  });
}

test('alerte de sub : au toucher, la zone de clic de Reconnecter fait 44 px sans recouvrir Tester', async ({ page }, info) => {
  test.skip(info.project.name !== 'main-ipad', 'zone tactile : projet iPad');
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, '?alerte=reconnexion');
  await deplierAlerte(page);
  const z = await hit(reconnecterAlerte(page));
  expect(z.height).toBeGreaterThanOrEqual(43.9);
  const b = await docBox(reconnecterAlerte(page));
  const t = await docBox(testerAlerte(page));
  const separes = b.x + b.width <= t.x + 0.5 || t.x + t.width <= b.x + 0.5 || b.y >= t.y + t.height - 0.5 || t.y >= b.y + b.height - 0.5;
  expect(separes).toBe(true);
});

test('alerte de sub : Reconnecter rouvre la connexion Twitch et disparaît une fois reconnecté, sans toucher au reste', async ({ page }) => {
  await open(page, '?alerte=reconnexion');
  const li = ligneAlerte(page);
  await expect(li.locator('.calque-nom')).toHaveText('Alerte de sub');
  await expect(interrupteurAlerte(page)).toHaveAttribute('aria-checked', 'true');
  await deplierAlerte(page);
  await testerAlerte(page).click();
  await expect.poll(async () => (await calls(page, 'test_sub_alert')).length).toBe(1);
  await reconnecterAlerte(page).click();
  await expect.poll(async () => (await calls(page, 'login_start')).length).toBe(1);
  // Le code est validé : l'état se relit au sondage suivant et la pastille disparaît.
  await expect(reconnecterAlerte(page)).toHaveCount(0, { timeout: 10000 });
  await expect(li).not.toHaveAttribute('data-etat', /.+/);
  await expect(li.locator('.calque-nom')).toHaveText('Alerte de sub');
});

test('alerte de sub : sans besoin de reconnexion, pas de pastille Reconnecter ; le nom est un bouton qui choisit la ligne comme Tchat (retouche v0.1.93, point 2)', async ({ page }) => {
  await open(page);
  const li = ligneAlerte(page);
  await expect(li.locator('.calque-nom')).toHaveText('Alerte de sub');
  await expect(li).not.toHaveAttribute('data-etat', /.+/);
  expect(await li.locator('button.calque-bouton').count()).toBe(1);
  expect(await reconnecterAlerte(page).count()).toBe(0);
});

test('alerte de sub : captures de la ligne sur PC et sur iPhone', async ({ page }, info) => {
  mkdirSync(shots, { recursive: true });
  const tag = info.project.name;
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await page.locator('.calques-zone').screenshot({ path: `${shots}/alerte-sub-pc-${tag}.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(ligneAlerte(page)).toBeVisible();
  await page.locator('.calques-zone').screenshot({ path: `${shots}/alerte-sub-iphone-${tag}.png` });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/?alerte=reconnexion');
  await deplierAlerte(page);
  await expect(reconnecterAlerte(page)).toBeVisible();
  await page.locator('.calques-zone').screenshot({ path: `${shots}/alerte-sub-reconnexion-pc-${tag}.png` });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(reconnecterAlerte(page)).toBeVisible();
  await page.locator('.calques-zone').screenshot({ path: `${shots}/alerte-sub-reconnexion-iphone-${tag}.png` });
});

// ---------------------------------------------------------------- retouches après test : textes longs, ascenseurs, On / Off

const NOM_LONG_FICHIER = 'Full[120] A Emulation 1.wav';

/** Un texte contenu dans sa forme : son rectangle est dans celui de la forme, et s'il est coupé, c'est par une ellipse. */
async function texteDansForme(page: Page, texteSel: string, formeSel: string): Promise<{ n: number; defauts: string[] }> {
  return page.evaluate(([t, f]) => {
    const defauts: string[] = [];
    const els = [...document.querySelectorAll<HTMLElement>(t!)].filter((e) => !e.closest('[hidden]') && e.getBoundingClientRect().width > 0);
    for (const e of els) {
      const forme = e.closest<HTMLElement>(f!);
      if (!forme) { defauts.push(`${t} : pas de forme ${f}`); continue; }
      const r = e.getBoundingClientRect();
      const s = forme.getBoundingClientRect();
      const nom = `${t} « ${(e.textContent ?? '').trim().slice(0, 30)} »`;
      if (r.left < s.left - 0.75 || r.right > s.right + 0.75 || r.top < s.top - 0.75 || r.bottom > s.bottom + 0.75) defauts.push(`${nom} sort de sa forme`);
      const cs = getComputedStyle(e);
      // Charte des formes : un résumé qui ne tient pas n'est pas affiché (data-coupe) plutôt que coupé par une ellipse.
      if (e.scrollWidth > e.clientWidth + 1 && !(cs.overflowX !== 'visible' && cs.textOverflow === 'ellipsis') && !(e instanceof HTMLElement && e.dataset.coupe === 'true' && cs.visibility === 'hidden')) defauts.push(`${nom} déborde sans ellipse`);
      // Pas de chevauchement avec le frère suivant ou précédent.
      for (const v of [e.previousElementSibling, e.nextElementSibling]) {
        if (!(v instanceof HTMLElement) || v.hidden || getComputedStyle(v).position === 'absolute') continue;
        const q = v.getBoundingClientRect();
        if (q.width > 0 && q.height > 0 && r.left < q.right - 1 && r.right > q.left + 1 && r.top < q.bottom - 1 && r.bottom > q.top + 1) defauts.push(`${nom} chevauche ${v.tagName}.${String(v.className).slice(0, 20)}`);
      }
    }
    return { n: els.length, defauts };
  }, [texteSel, formeSel] as const);
}

const TAILLES_TEXTES = [['PC', 1440, 900], ['iPad', 834, 1194], ['iPhone', 390, 844]] as const;

for (const [nom, w, h] of TAILLES_TEXTES) {
  test(`textes longs : les pastilles, noms et lignes des calques et de la bande restent dans leur forme (${nom})`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page, '?long=1&vocal=oui');
    // Musique et fond importé : noms très longs choisis dans leurs menus.
    await page.locator('#musique-bouton').click();
    await page.locator('#musique-menu').getByText(NOM_LONG_FICHIER).first().click();
    await page.locator('#theme-bouton').click();
    await page.locator('#theme-menu [data-theme="long"]').dispatchEvent('click');
    // Nom de scène long, dans la bande et dans l'en-tête de la fiche.
    await page.locator('#fiche-renommer').click();
    await page.locator('#fiche-champ').fill('Une scène au nom vraiment très long pour la bande et la fiche');
    await page.keyboard.press('Enter');
    // Texte de calque long.
    await ajouterCalque(page, 'texte');
    await page.locator('#outil-champ').fill('Un texte de calque vraiment très long, qui ne tient jamais dans la ligne du calque');
    await page.locator('#outil-champ').dispatchEvent('input');
    // Le nom complet reste lisible : title de la pastille Musique.
    await expect(page.locator('#musique-bouton')).toHaveAttribute('title', NOM_LONG_FICHIER);
    const verifs: Array<[string, string]> = [
      ['#musique-nom', '#musique-bouton'],
      ['#theme-nom', '#theme-bouton'],
      ['#transition-nom', '#transition-bouton'],
      ['.calque-panneau .btn-menu-nom', '.btn-menu'],
      ['.calque-detail', '.calque-ligne'],
      ['.calque-nom', '.calque-ligne'],
      ['.scene-nom', '.scene-btn'],
      ['#fiche-nom', '#fiche-entete'],
    ];
    const defauts: string[] = [];
    for (const [t, f] of verifs) {
      const r = await texteDansForme(page, t, f).catch(() => ({ n: -1, defauts: [`${t} : forme ${f} introuvable`] }));
      defauts.push(...r.defauts);
    }
    expect(defauts, nom).toEqual([]);
    // Et la pastille Musique garde son encoche visible à droite du texte.
    const enc = await page.evaluate(() => {
      const b = document.getElementById('musique-bouton')!.getBoundingClientRect();
      const e = document.querySelector('#musique-bouton > .encoche')!.getBoundingClientRect();
      const n = document.getElementById('musique-nom')!.getBoundingClientRect();
      return { dedans: e.right <= b.right + 0.5 && e.left >= b.left - 0.5, apres: e.left >= n.right - 0.5, largeur: b.width };
    });
    expect(enc.dedans && enc.apres, nom).toBe(true);
    expect(enc.largeur).toBeLessThanOrEqual(17 * 16 + 1);
  });

  test(`textes longs : profils, catégorie, tags, paramètres et mixeur restent dans leur forme (${nom})`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page, '?long=1&vocal=oui&profils=long');
    await pastilleTwitch(page).click();
    await expect(panneauProfils(page)).toBeVisible();
    const verifs: Array<[string, string]> = [
      ['.pf-nom', '.pf-profil'],
      ['.pf-cat-nom', '.pf-cat'],
      ['.pf-tag-texte', '.pf-tag'],
      ['.etat-nom', '#twitch-etat'],
    ];
    const defauts: string[] = [];
    for (const [t, f] of verifs) defauts.push(...(await texteDansForme(page, t, f)).defauts);
    // Résultats de recherche de catégorie.
    await page.locator('#pf-cat').click();
    await page.locator('#pf-cat-champ').fill('tom');
    await expect(page.locator('.pf-cat-opt').first()).toBeVisible();
    defauts.push(...(await texteDansForme(page, '.pf-cat-opt .pf-cat-nom', '.pf-cat-opt')).defauts);
    expect(defauts, nom).toEqual([]);
    await page.keyboard.press('Escape');
    await page.keyboard.press('Escape');
    await page.locator('#reglages-bouton').click({ force: true });
    // Paramètres : micro et vocal à noms longs.
    await expect(page.locator('#reglages-panneau')).toBeVisible();
    await page.locator('#micro-bouton').click();
    await page.locator('#micro-menu [role="option"], #micro-menu .btn').first().click().catch(() => undefined);
    const p = await Promise.all([
      texteDansForme(page, '#micro-nom', '#micro-bouton'),
      texteDansForme(page, '#vocal-nom', '#vocal-bouton'),
      texteDansForme(page, '#format-nom', '#format-bouton'),
      texteDansForme(page, '#camera-nom', '#camera-bouton'),
    ]);
    expect(p.flatMap((r) => r.defauts), nom).toEqual([]);
    // Lignes de Paramètres : aucun débordement horizontal du panneau.
    const deb = await page.evaluate(() => { const e = document.getElementById('reglages-panneau')!; return e.scrollWidth > e.clientWidth + 1; });
    expect(deb, `${nom} : panneau des paramètres`).toBe(false);
    // Mixeur : libellés et valeurs dans leur colonne.
    const mix = await Promise.all([
      texteDansForme(page, '.tranche-entete label', '.tranche-entete'),
      texteDansForme(page, '.tranche-db', '.tranche-entete'),
      texteDansForme(page, '.tranche-pied .valeur', '.tranche-pied'),
    ]);
    expect(mix.flatMap((r) => r.defauts), nom).toEqual([]);
  });
}

// Ascenseurs : le panneau des profils et la liste des calques défilent sans barre visible.
for (const [nom, w, h] of [['PC', 1440, 900], ['iPhone', 390, 844]] as const) {
  test(`ascenseurs : le panneau des profils (3 profils, 10 tags) n'a aucun débordement ni défilement quand il tient (${nom})`, async ({ page }, info) => {
    await page.setViewportSize({ width: w, height: h });
    await ouvrirProfils(page, '?profils=trois');
    // Trois profils et dix tags.
    for (let i = 0; i < 6; i++) {
      await page.locator('#pf-tag-champ').fill(`Tag${i}abcdefghijklmnopqrs`.slice(0, 25));
      await page.keyboard.press('Enter');
    }
    await expect(tagsProfil(page)).toHaveCount(10);
    const m = await page.evaluate(() => {
      const d = document.getElementById('pf-defile')!;
      const p = d.closest('.pf-panneau') as HTMLElement;
      return { sh: d.scrollHeight, ch: d.clientHeight, mx: getComputedStyle(d).maxHeight, dx: d.scrollWidth - d.clientWidth, dy: d.scrollHeight - d.clientHeight, px: p.scrollWidth - p.clientWidth, py: p.scrollHeight - p.clientHeight, barre: getComputedStyle(d).scrollbarWidth };
    });
    expect(m.dx, JSON.stringify(m)).toBeLessThanOrEqual(0);
    expect(m.px, JSON.stringify(m)).toBeLessThanOrEqual(0);
    // Sur un écran court le contenu peut dépasser la fenêtre : le panneau défile alors, sans ascenseur (test suivant).
    if (w >= 1440 && info.project.name === 'main-desktop') expect(m.dy, JSON.stringify(m)).toBeLessThanOrEqual(0);
    expect(m.py, JSON.stringify(m)).toBeLessThanOrEqual(0);
    expect(m.barre).toBe('none');
    expect(m.barre).toBe('none');
  });
}

test('ascenseurs : fenêtre basse, le panneau des profils défile sans barre visible, avec un fondu de bord', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 520 });
  await ouvrirProfils(page, '?profils=long');
  const d = page.locator('#pf-defile');
  const m = await d.evaluate((e) => ({ dy: e.scrollHeight - e.clientHeight, barre: getComputedStyle(e).scrollbarWidth, webkit: getComputedStyle(e, '::-webkit-scrollbar').display, dx: e.scrollWidth - e.clientWidth, voile: getComputedStyle(e.closest('.pf-panneau')!.querySelector('.pf-voile-bas')!).opacity }));
  expect(m.dy).toBeGreaterThan(0);
  expect(m.barre).toBe('none');
  expect(m.dx).toBeLessThanOrEqual(0);
  await expect.poll(() => d.evaluate((e) => getComputedStyle(e.closest('.pf-panneau')!.querySelector('.pf-voile-bas')!).opacity)).toBe('1');
  // Fondu seulement du côté où du contenu est caché : bas au départ, puis haut après défilement.
  await expect(d).toHaveAttribute('data-fondu-bas', 'true');
  await expect(d).toHaveAttribute('data-fondu-haut', 'false');
  await d.evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await expect(d).toHaveAttribute('data-fondu-haut', 'true');
  await expect(d).toHaveAttribute('data-fondu-bas', 'false');
  // La molette défile toujours.
  await d.evaluate((e) => { e.scrollTop = 0; });
  await d.hover();
  await page.mouse.wheel(0, 200);
  await expect.poll(() => d.evaluate((e) => e.scrollTop)).toBeGreaterThan(0);
});

test('ascenseurs : la liste des calques défile sans barre visible (fenêtre basse) et garde son fondu', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 700 });
  await open(page);
  await expect(page.locator('#calques')).toBeVisible();
  const l = page.locator('#calques');
  const m = await l.evaluate((e: HTMLElement) => ({ dy: e.scrollHeight - e.clientHeight, barre: getComputedStyle(e).scrollbarWidth, webkit: getComputedStyle(e, '::-webkit-scrollbar').display, larg: e.offsetWidth - e.clientWidth }));
  expect(m.dy).toBeGreaterThan(0);
  expect(m.barre).toBe('none');
  expect(m.larg).toBe(0);
  await expect(l).toHaveAttribute('data-fondu-bas', 'true');
  await l.hover();
  await page.mouse.wheel(0, 150);
  await expect.poll(() => l.evaluate((e) => e.scrollTop)).toBeGreaterThan(0);
});

// Mixeur : On / Off.
const BOUTONS_MUET = ['#muet-mic', '#muet-bureau', '#muet-vocal', '#muet-musique'];

function luminance(hex: string): number {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!;
}
const rgbVersHex = (rgb: string): string => '#' + (rgb.match(/\d+/g) ?? []).slice(0, 3).map((n) => Number(n).toString(16).padStart(2, '0')).join('');
const contraste = (a: string, b: string): number => { const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p); return (x! + 0.05) / (y! + 0.05); };

for (const [nom, w, h] of TAILLES_TEXTES) {
  test(`mixeur : On / Off, même largeur et même place dans les deux états, contraste et halo (${nom})`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page, '?vocal=oui');
    await ajouterMusique(page, 0);
    await expect(page.locator('#tranche-musique')).toBeVisible();
    await expect(page.locator('#tranche-vocal')).toBeVisible();
    await page.waitForTimeout(300);
    for (const sel of BOUTONS_MUET) await expect(page.locator(sel)).toHaveText('On');
    const avant = await Promise.all(BOUTONS_MUET.map((s) => docBox(page.locator(s))));
    // Deux tranches coupées : Off, aria-pressed vrai, libellé explicite.
    for (const sel of ['#muet-bureau', '#muet-musique']) await page.locator(sel).click();
    for (const sel of ['#muet-bureau', '#muet-musique']) {
      await expect(page.locator(sel)).toHaveText('Off');
      await expect(page.locator(sel)).toHaveAttribute('aria-pressed', 'true');
    }
    await expect(page.locator('#muet-mic')).toHaveAccessibleName('Micro : activé');
    await expect(page.locator('#muet-bureau')).toHaveAccessibleName('Jeu : coupé');
    await expect(page.locator('#muet-vocal')).toHaveAccessibleName('Vocal : activé');
    await expect(page.locator('#muet-musique')).toHaveAccessibleName('Musique : coupé');
    const apres = await Promise.all(BOUTONS_MUET.map((s) => docBox(page.locator(s))));
    // Aucun saut : même position, même taille.
    for (let i = 0; i < avant.length; i++) {
      for (const k of ['x', 'y', 'width', 'height'] as const) expect(Math.abs(apres[i]![k] - avant[i]![k]), `${BOUTONS_MUET[i]} ${k}`).toBeLessThanOrEqual(0.5);
    }
    // Largeur égale dans les deux états (déjà vérifiée ci-dessus par bouton) et entre On et Off d'une même tranche.
    const styles = await page.evaluate((sels) => {
      // Les couleurs calculées peuvent être en oklab : on les ramène en rgb par un canevas.
      const rgb = (css: string): string => { const cv = document.createElement('canvas'); cv.width = cv.height = 1; const x = cv.getContext('2d')!; x.fillStyle = '#000'; x.fillStyle = css; x.fillRect(0, 0, 1, 1); const d = x.getImageData(0, 0, 1, 1).data; return `rgb(${d[0]}, ${d[1]}, ${d[2]})`; };
      return sels.map((s) => { const b = document.querySelector<HTMLElement>(s)!; const c = getComputedStyle(b); const m = c.boxShadow.match(/(rgba?|oklab|oklch|color)\([^)]*\)/); return { fond: rgb(c.backgroundColor), texte: rgb(c.color), ombre: c.boxShadow, teinteOmbre: m ? rgb(m[0]) : 'rgb(0, 0, 0)' }; });
    }, BOUTONS_MUET);
    const [on, off] = [styles[0]!, styles[1]!];
    expect(contraste(rgbVersHex(on.fond), rgbVersHex(on.texte)), 'contraste On').toBeGreaterThanOrEqual(4.5);
    expect(contraste(rgbVersHex(off.fond), rgbVersHex(off.texte)), 'contraste Off').toBeGreaterThanOrEqual(4.5);
    // Halo : une ombre non nulle de la teinte du fond (vert pour On, rouge pour Off).
    expect(on.ombre).not.toBe('none');
    expect(off.ombre).not.toBe('none');
    const [onG, offR] = [rgbVersHex(on.fond), rgbVersHex(off.fond)];
    const vert = (hex: string) => parseInt(hex.slice(3, 5), 16) > parseInt(hex.slice(1, 3), 16) && parseInt(hex.slice(3, 5), 16) > parseInt(hex.slice(5, 7), 16);
    const rouge = (hex: string) => parseInt(hex.slice(1, 3), 16) > parseInt(hex.slice(3, 5), 16) && parseInt(hex.slice(1, 3), 16) > parseInt(hex.slice(5, 7), 16);
    expect(vert(onG), `On vert : ${onG}`).toBe(true);
    expect(rouge(offR), `Off rouge : ${offR}`).toBe(true);
    const [oo, fo] = [rgbVersHex(on.teinteOmbre), rgbVersHex(off.teinteOmbre)];
    expect(vert(oo), `halo On : ${on.ombre}`).toBe(true);
    expect(rouge(fo), `halo Off : ${off.ombre}`).toBe(true);
    // Le halo reste dans la console : aucun rognage par un overflow (pas de bouton coupé) et le curseur n'est pas recouvert.
    const halo = await page.evaluate(() => {
      // Aucun ancêtre qui rogne (overflow) ne coupe le halo de 12 px.
      return [...document.querySelectorAll<HTMLElement>('.btn-muet')].map((b) => {
        const r = b.getBoundingClientRect();
        for (let a = b.parentElement; a && a !== document.documentElement; a = a.parentElement) {
          const cs = getComputedStyle(a);
          if (cs.overflowX === 'visible' && cs.overflowY === 'visible') continue;
          const q = a.getBoundingClientRect();
          if (r.left - 12 < q.left - 0.5 || r.right + 12 > q.right + 0.5 || r.top - 12 < q.top - 0.5 || r.bottom + 12 > q.bottom + 0.5) return `${a.tagName}.${String(a.className).slice(0, 20)} rogne`;
        }
        return '';
      });
    });
    expect(halo, nom).toEqual(['', '', '', '']);
  });
}

test('mixeur : à 2, 3 et 4 tranches les boutons On / Off gardent leur largeur et leur hauteur', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  const mesures: Array<{ n: number; w: number; h: number }> = [];
  for (const [q, musique] of [['?musiques=aucune', false], ['', false], ['?vocal=oui', true]] as const) {
    await open(page, q);
    if (musique) await ajouterMusique(page, 0);
    const n = await page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.tranche')].filter((t) => t.getBoundingClientRect().width > 0).length);
    const b = await docBox(page.locator('#muet-mic'));
    mesures.push({ n, w: Math.round(b.width), h: Math.round(b.height) });
  }
  expect(new Set(mesures.map((m) => m.n)).size, JSON.stringify(mesures)).toBeGreaterThan(1);
  expect(new Set(mesures.map((m) => m.h)).size, JSON.stringify(mesures)).toBe(1);
});

test('captures : panneau des profils, ligne Musique à nom long, mixeur à quatre tranches', async ({ page }, info) => {
  mkdirSync(shots, { recursive: true });
  const tag = info.project.name;
  for (const [nom, w, h] of [['pc', 1440, 900], ['iphone', 390, 844]] as const) {
    await page.setViewportSize({ width: w, height: h });
    await ouvrirProfils(page, '?profils=trois');
    await panneauProfils(page).screenshot({ path: `${shots}/retouche-profils-${nom}-${tag}.png` });
    await open(page, '?long=1&vocal=oui');
    await page.locator('#musique-bouton').click();
    await page.locator('#musique-menu').getByText(NOM_LONG_FICHIER).first().click();
    await page.locator('.calques-zone').screenshot({ path: `${shots}/retouche-musique-${nom}-${tag}.png` });
    for (const sel of ['#muet-bureau', '#muet-musique']) await page.locator(sel).click();
    await page.locator('.mixeur').screenshot({ path: `${shots}/retouche-mixeur-${nom}-${tag}.png` });
  }
});
