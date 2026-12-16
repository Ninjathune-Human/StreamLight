// Taille du texte du tchat et touche Stream Deck du tchat (cahier 2026-12-15 et son ajout de 06:39).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { TCHAT_REQUEST_EVENT, createMockApi, tauriApi, type TauriGlobal } from '../src/main/api';

interface Call { cmd: string; args: any }
const here = new URL('.', import.meta.url).pathname;

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}
const calls = (page: Page, cmd?: string): Promise<Call[]> =>
  page.evaluate((c) => {
    const all = (window as unknown as { __mock: { calls: Call[] } }).__mock.calls;
    return c ? all.filter((x) => x.cmd === c) : all.slice();
  }, cmd);
const receive = (page: Page, url: string) =>
  page.evaluate((u) => (window as unknown as { __mock: { receiveSceneUrl(u: string): void } }).__mock.receiveSceneUrl(u), url);
const rangTchat = (page: Page) => page.locator('#calques > li.calque-tchat');
const nomTchat = (page: Page) => rangTchat(page).locator('.calque-bouton');
const bascule = (page: Page) => rangTchat(page).locator('.calque-interrupteur');
const curseur = (page: Page) => rangTchat(page).locator('input[type="range"]');
const chatCalls = (page: Page) => calls(page, 'set_chat_layer');
const lastLayer = async (page: Page) => ((await chatCalls(page)).at(-1)?.args.layer ?? {}) as { shown: boolean; x: number; y: number; w: number; h: number; textScale?: number };
const docBox = (l: Locator) => l.evaluate((e) => { const r = e.getBoundingClientRect(); return { x: r.x + window.scrollX, y: r.y + window.scrollY, width: r.width, height: r.height }; });

// ---- Taille du texte -----------------------------------------------------------------------------------------

test('taille : la ligne Tchat choisie se déplie et montre « Taille du texte », un curseur de 75 à 200 par pas de 5 à 100 %', async ({ page }) => {
  await open(page, '?tchat=1');
  await expect(rangTchat(page)).toHaveAttribute('data-depliable', 'true');
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'false');
  await expect(nomTchat(page)).toHaveAttribute('aria-expanded', 'false');
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'true');
  await expect(nomTchat(page)).toHaveAttribute('aria-expanded', 'true');
  const ligne = rangTchat(page).locator('.calque-panneau .image-ligne');
  await expect(ligne).toHaveCount(1);
  await expect(ligne.locator('label')).toHaveText('Taille du texte');
  await expect(ligne.locator('output')).toHaveText('100 %');
  await expect(curseur(page)).toHaveAttribute('min', '75');
  await expect(curseur(page)).toHaveAttribute('max', '200');
  await expect(curseur(page)).toHaveAttribute('step', '5');
  await expect(curseur(page)).toHaveValue('100');
  await expect(curseur(page)).toHaveAccessibleName('Taille du texte');
  // Le dessin de la section Vidéo : libellé à gauche, valeur à droite, curseur pleine largeur dessous.
  const l = await docBox(ligne.locator('label'));
  const o = await docBox(ligne.locator('output'));
  const c = await docBox(curseur(page));
  const p = await docBox(ligne);
  expect(l.x).toBeLessThan(o.x);
  expect(Math.abs(l.y - o.y)).toBeLessThan(8);
  expect(c.y).toBeGreaterThanOrEqual(l.y + l.height - 1);
  expect(c.width).toBeGreaterThanOrEqual(p.width - 1);
  expect(c.height).toBeGreaterThanOrEqual(43.9);
  // Choisir de nouveau la ligne la replie.
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'false');
  await expect(page.locator('#outils-actif')).toBeHidden();
});

test('taille : la ligne garde sa place, son interrupteur et sa règle (on ne la choisit que si le tchat est affiché)', async ({ page }) => {
  await open(page);
  await expect(page.locator('#calques > li').first()).toHaveClass(/calque-tchat/);
  const avant = await docBox(bascule(page));
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'false');
  await expect(rangTchat(page).locator('.calque-panneau')).toBeHidden();
  await bascule(page).click();
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'false');
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'true');
  const apres = await docBox(bascule(page));
  expect(apres.x).toBe(avant.x);
  expect(apres.width).toBe(avant.width);
  // Masquer le tchat replie la ligne.
  await bascule(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'false');
});

test('taille : une valeur changée appelle set_chat_layer avec la boîte et la taille, et se retrouve au rechargement', async ({ page }) => {
  await open(page, '?tchat=1');
  await nomTchat(page).click();
  await curseur(page).fill('150');
  await expect(rangTchat(page).locator('output')).toHaveText('150 %');
  await expect.poll(async () => (await lastLayer(page)).textScale).toBe(150);
  expect(await lastLayer(page)).toMatchObject({ shown: true, x: 0.02, y: 0.52, w: 0.26, h: 0.44, textScale: 150 });
  // Au clavier : un pas de 5.
  await curseur(page).focus();
  await page.keyboard.press('ArrowRight');
  await expect(rangTchat(page).locator('output')).toHaveText('155 %');
  await expect.poll(async () => (await lastLayer(page)).textScale).toBe(155);
  // Les bornes.
  await curseur(page).fill('10');
  await expect(curseur(page)).toHaveValue('75');
  await curseur(page).fill('999');
  await expect(curseur(page)).toHaveValue('200');
  await expect.poll(async () => (await lastLayer(page)).textScale).toBe(200);
  // Une autre action sur la ligne n'efface pas la taille : l'interrupteur renvoie la même.
  await bascule(page).click();
  expect((await lastLayer(page)).textScale).toBe(200);
  expect((await lastLayer(page)).shown).toBe(false);
  // Rechargement : la taille enregistrée est relue (le mock la reçoit par l'adresse, comme le fichier tchat.json).
  await open(page, '?tchat=1&taille=150');
  await nomTchat(page).click();
  await expect(curseur(page)).toHaveValue('150');
  await expect(rangTchat(page).locator('output')).toHaveText('150 %');
  await open(page, '?tchat=1&taille=9999');
  await nomTchat(page).click();
  await expect(curseur(page)).toHaveValue('200');
  await open(page, '?tchat=1&taille=abc');
  await nomTchat(page).click();
  await expect(curseur(page)).toHaveValue('100');
});

test('taille : glisser la boîte du tchat ou le masquer garde la taille choisie', async ({ page }) => {
  await open(page, '?tchat=1&taille=130');
  await nomTchat(page).click();
  await expect(curseur(page)).toHaveValue('130');
  await bascule(page).click();
  await bascule(page).click();
  expect((await lastLayer(page)).textScale).toBe(130);
});

for (const [nom, w, h] of [['PC 1440 x 900', 1440, 900], ['PC 2560 x 1080', 2560, 1080], ['iPad', 1024, 1366], ['iPhone', 390, 844]] as const) {
  test(`taille : ${nom}, la fiche dépliée ne déborde pas et la zone de prise du curseur fait au moins 44 px`, async ({ page }) => {
    await page.setViewportSize({ width: w, height: h });
    await open(page, '?tchat=1');
    await nomTchat(page).click();
    await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'true');
    const m = await page.evaluate(() => {
      const li = document.querySelector('#calques > li.calque-tchat') as HTMLElement;
      const ul = document.getElementById('calques')!;
      const c = li.querySelector('input[type="range"]')!.getBoundingClientRect();
      const r = li.getBoundingClientRect();
      return { sw: ul.scrollWidth, cw: ul.clientWidth, dw: document.documentElement.scrollWidth, vw: document.documentElement.clientWidth, cl: c.left, cr: c.right, rl: r.left, rr: r.right, ch: c.height, cwid: c.width };
    });
    expect(m.sw).toBe(m.cw);
    expect(m.dw).toBe(m.vw);
    expect(m.cl).toBeGreaterThanOrEqual(m.rl - 0.5);
    expect(m.cr).toBeLessThanOrEqual(m.rr + 0.5);
    expect(m.ch).toBeGreaterThanOrEqual(43.9);
    expect(m.cwid).toBeGreaterThan(100);
    // Le curseur se manipule jusqu'au bout au pointeur : cliquer sur son extrémité droite donne 200.
    const b = (await curseur(page).boundingBox())!;
    await page.mouse.click(b.x + b.width - 2, b.y + b.height / 2);
    await expect(curseur(page)).toHaveValue('200');
  });
}

// ---- Touche Stream Deck du tchat --------------------------------------------------------------------------------

/** Un point hors du volet des calques, à `gap` px de son bord. */
async function dehorsDuVolet(page: Page, gap: number): Promise<{ x: number; y: number }> {
  // Le pointeur se pose sur la ligne (la page défile au besoin) : le point d'arrivée est lu juste après.
  await nomTchat(page).hover();
  const r = await page.locator('#calques').evaluate((e) => {
    const b = e.parentElement!.getBoundingClientRect();
    return { x: b.x, y: b.y, w: b.width, h: b.height };
  });
  const vp = page.viewportSize()!;
  if (r.x + r.w + gap < vp.width) return { x: r.x + r.w + gap, y: r.y + r.h / 2 };
  if (r.x - gap > 0) return { x: r.x - gap, y: r.y + r.h / 2 };
  if (r.y - gap > 0) return { x: r.x + r.w / 2, y: r.y - gap };
  return { x: r.x + r.w / 2, y: Math.min(vp.height - 1, r.y + r.h + gap) };
}

for (const affiche of [false, true]) {
  test(`touche : tirer la ligne Tchat hors du volet des calques (${affiche ? 'affiché' : 'masqué'}) crée Tchat.url puis lance le glisser natif`, async ({ page }) => {
    await open(page, affiche ? '?tchat=1' : '');
    const dehors = await dehorsDuVolet(page, 40);
    await page.mouse.down();
    await page.mouse.move(dehors.x, dehors.y, { steps: 6 });
    await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
    await page.mouse.up();
    const drag = (await calls(page, 'start_drag'))[0]!.args as { item: string[]; icon: string };
    expect(drag.item).toEqual(['C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\Tchat.url']);
    expect(drag.icon).toMatch(/^data:image\/png;base64,[A-Za-z0-9+/=]{100,}$/);
    expect((await calls(page, 'scene_shortcut')).map((c) => c.args)).toEqual([{ id: 'tchat' }]);
    const icones = await calls(page, 'set_scene_icon');
    expect(icones.map((c) => c.args.id)).toEqual(['tchat']);
    const ordre = (await calls(page)).map((c) => c.cmd).filter((c) => ['set_scene_icon', 'scene_shortcut', 'start_drag'].includes(c));
    expect(ordre.at(-1)).toBe('start_drag');
    // Tirer n'est ni choisir ni basculer : rien n'est enregistré, la scène et l'état du tchat sont inchangés.
    expect(await chatCalls(page)).toEqual([]);
    expect(await calls(page, 'apply_scene')).toEqual([]);
    await expect(bascule(page)).toHaveAttribute('aria-checked', String(affiche));
    // L'icône est un PNG carré de 256 pixels.
    const taille = await page.evaluate(
      (data) => new Promise<{ w: number; h: number }>((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve({ w: img.naturalWidth, h: img.naturalHeight });
        img.onerror = () => reject(new Error('PNG illisible'));
        img.src = `data:image/png;base64,${data}`;
      }),
      icones[0]!.args.png as string,
    );
    expect(taille).toEqual({ w: 256, h: 256 });
  });
}

test('touche : l\'icône de la touche est la bulle du tchat, pas un fond vide', async ({ page }) => {
  await open(page, '?tchat=1');
  const dehors = await dehorsDuVolet(page, 40);
  await page.mouse.down();
  await page.mouse.move(dehors.x, dehors.y, { steps: 4 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  const png = (await calls(page, 'set_scene_icon'))[0]!.args.png as string;
  const px = await page.evaluate(async (data) => {
    const img = new Image();
    img.src = `data:image/png;base64,${data}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = 256; c.height = 256;
    const g = c.getContext('2d')!;
    g.drawImage(img, 0, 0);
    const lire = (x: number, y: number) => [...g.getImageData(x, y, 1, 1).data];
    return { coin: lire(2, 2), centre: lire(128, 110) };
  }, png);
  expect(px.coin[3]).toBe(255);
  expect(px.centre).not.toEqual(px.coin);
});

test('touche : un clic ou un geste qui reste dans le volet, ou dépasse à peine son bord, ne lance rien', async ({ page }) => {
  await open(page, '?tchat=1');
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('aria-current', 'true');
  await nomTchat(page).click();
  const presque = await dehorsDuVolet(page, 3);
  await page.mouse.down();
  await page.mouse.move(presque.x, presque.y, { steps: 4 });
  await page.mouse.up();
  expect(await calls(page, 'start_drag')).toEqual([]);
  expect(await calls(page, 'scene_shortcut')).toEqual([]);
});

test('touche : un glisser lancé ne se relance pas à chaque mouvement', async ({ page }) => {
  await open(page, '?tchat=1');
  const dehors = await dehorsDuVolet(page, 40);
  await page.mouse.down();
  await page.mouse.move(dehors.x, dehors.y, { steps: 5 });
  await page.mouse.move(dehors.x, dehors.y + 20, { steps: 5 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  expect(await calls(page, 'start_drag')).toHaveLength(1);
});

test('touche : au doigt rien ne part (la liste défile), au stylet le glisser part', async ({ page }) => {
  await open(page, '?tchat=1');
  const dehors = await dehorsDuVolet(page, 40);
  const geste = (type: string) => nomTchat(page).evaluate((el, [t, x, y]) => {
    const r = el.getBoundingClientRect();
    const ev = (name: string, cx: number, cy: number, buttons: number) =>
      new PointerEvent(name, { pointerType: t as string, pointerId: 7, isPrimary: true, button: 0, buttons, clientX: cx, clientY: cy, bubbles: true, cancelable: true });
    el.dispatchEvent(ev('pointerdown', r.x + r.width / 2, r.y + r.height / 2, 1));
    document.dispatchEvent(ev('pointermove', x as number, y as number, 1));
    document.dispatchEvent(ev('pointerup', x as number, y as number, 0));
  }, [type, dehors.x, dehors.y]);
  await geste('touch');
  await page.waitForTimeout(300);
  expect(await calls(page, 'start_drag')).toEqual([]);
  expect(await calls(page, 'scene_shortcut')).toEqual([]);
  await geste('pen');
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
});

test('touche : le glisser d\'une vignette de scène marche toujours, avec son identifiant', async ({ page }) => {
  await open(page);
  const jeu = page.locator('#scenes .scene-btn[data-scene="Jeu"]');
  const b = (await jeu.boundingBox())!;
  const strip = (await page.locator('#scenes').boundingBox())!;
  const vp = page.viewportSize()!;
  const y = strip.y - 40 >= 0 ? strip.y - 40 : strip.y + strip.height + 40;
  expect(y).toBeLessThan(vp.height);
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + b.width / 2, y, { steps: 6 });
  await expect.poll(async () => (await calls(page, 'start_drag')).length).toBe(1);
  await page.mouse.up();
  expect((await calls(page, 'scene_shortcut')).map((c) => c.args)).toEqual([{ id: 'jeu' }]);
});

test('adresse du tchat reçue : elle bascule l\'interrupteur comme un clic (affiché vers masqué, puis l\'inverse)', async ({ page }) => {
  await open(page, '?tchat=1');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  await receive(page, 'streamlight://tchat');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  expect(await lastLayer(page)).toMatchObject({ shown: false, x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
  await expect(page.locator('#cadre .tchat-boite')).toHaveCount(0);
  await receive(page, 'streamlight://tchat/');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  expect((await lastLayer(page)).shown).toBe(true);
  await expect(page.locator('#cadre .tchat-boite')).toBeVisible();
  expect(await chatCalls(page)).toHaveLength(2);
  // Même enregistrement que le clic : mêmes arguments que ceux de l'interrupteur.
  const parAdresse = (await chatCalls(page)).at(-1)!.args;
  await bascule(page).click();
  await bascule(page).click();
  expect((await chatCalls(page)).at(-1)!.args).toEqual(parAdresse);
});

test('adresse du tchat reçue : masqué au départ, elle l\'affiche ; une adresse mal formée ne fait rien', async ({ page }) => {
  await open(page);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  for (const mal of ['streamlight://tchat/x', 'streamlight://Tchat', 'streamlight://tchats', 'streamlight://tchat?a=1', 'streamlight://scene/tchat', 'http://tchat']) await receive(page, mal);
  await page.waitForTimeout(150);
  expect(await chatCalls(page)).toEqual([]);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  await receive(page, 'STREAMLIGHT://tchat');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
});

test('adresse du tchat présente au lancement : elle ne bascule rien', async ({ page }) => {
  await open(page, '?demande=tchat');
  await page.waitForTimeout(250);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'false');
  expect(await chatCalls(page)).toEqual([]);
  expect(await calls(page, 'apply_scene')).toEqual([]);
  await open(page, '?tchat=1&demande=tchat');
  await page.waitForTimeout(250);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  expect(await chatCalls(page)).toEqual([]);
});

test('adresse du tchat reçue : une adresse de scène continue de choisir sa scène', async ({ page }) => {
  await open(page, '?tchat=1');
  await receive(page, 'streamlight://scene/pause');
  await expect(page.locator('#scenes .scene-btn[data-scene="Pause"]')).toHaveAttribute('aria-pressed', 'true');
  expect((await calls(page, 'apply_scene')).map((c) => c.args)).toEqual([{ name: 'Pause' }]);
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  expect(await chatCalls(page)).toEqual([]);
});

test('adresse du tchat reçue : la ligne dépliée reste dépliée quand le tchat est basculé deux fois', async ({ page }) => {
  await open(page, '?tchat=1');
  await receive(page, 'streamlight://tchat');
  await receive(page, 'streamlight://tchat');
  await expect(bascule(page)).toHaveAttribute('aria-checked', 'true');
  await nomTchat(page).click();
  await expect(rangTchat(page)).toHaveAttribute('data-ouvert', 'true');
});

// ---- Contrat avec l'enveloppe ------------------------------------------------------------------------------------

test('contrat : l\'événement du tchat est celui de src-tauri/src/lib.rs, et onChatRequest n\'écoute que lui', async () => {
  const lib = readFileSync(resolve(here, '../../src-tauri/src/lib.rs'), 'utf8');
  expect(lib).toContain(`TCHAT_REQUEST_EVENT: &str = "${TCHAT_REQUEST_EVENT}"`);
  expect(lib).toMatch(/chat_url_received\(&argv\)[\s\S]{0,120}emit\(TCHAT_REQUEST_EVENT/);
  const listeners: { name: string; cb: (e: unknown) => void }[] = [];
  const tauri = { core: { invoke: async () => null }, event: { listen: (name: string, cb: (e: unknown) => void) => { listeners.push({ name, cb }); return Promise.resolve(() => undefined); } } } as unknown as TauriGlobal;
  let n = 0;
  tauriApi(tauri).onChatRequest(() => (n += 1));
  await Promise.resolve();
  expect(listeners.map((l) => l.name)).toEqual([TCHAT_REQUEST_EVENT]);
  listeners[0]!.cb({ payload: null });
  expect(n).toBe(1);
});

test('contrat : set_chat_layer envoie la taille du texte, get_chat_layer la relit bornée', async () => {
  const sent: { cmd: string; args: any }[] = [];
  const tauri = { core: { invoke: async (cmd: string, args?: any) => { sent.push({ cmd, args }); return cmd === 'get_chat_layer' ? { shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4, textScale: 9999 } : null; } } } as unknown as TauriGlobal;
  const api = tauriApi(tauri);
  expect(await api.getChatLayer()).toEqual({ shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4, textScale: 200 });
  const anciens = tauriApi({ core: { invoke: async () => ({ shown: false, x: 0.02, y: 0.52, w: 0.26, h: 0.44 }) } } as unknown as TauriGlobal);
  expect((await anciens.getChatLayer()).textScale, 'un tchat.json ancien, sans le champ, se lit à 100').toBe(100);
  await api.setChatLayer({ shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4, textScale: 150 });
  expect(sent.at(-1)).toEqual({ cmd: 'set_chat_layer', args: { layer: { shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4, textScale: 150 } } });
  const m = createMockApi();
  expect((await m.getChatLayer()).textScale).toBe(100);
});
