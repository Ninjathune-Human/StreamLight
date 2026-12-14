import { mkdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test, type Locator, type Page } from '@playwright/test';
import { backoffDelay } from '../src/chat/net';
import { MockBackend, msg, type ChatMsg } from './mock-backend';

const here = dirname(fileURLToPath(import.meta.url));
const shots = resolve(here, '../screenshots/chat');

type Pointer = 'touch' | 'pen' | 'mouse';

let be: MockBackend;
let violations: string[];
let consoleErrors: string[];

test.beforeEach(async ({ page }) => {
  be = new MockBackend();
  await be.start();
  violations = [];
  consoleErrors = [];
  // Seules les images du CDN Twitch sont autorisées ; on les simule par un SVG selon l'URL.
  await page.route('https://static-cdn.jtvnw.net/**', (route) => {
    const url = route.request().url();
    let h = 0;
    for (const c of url) h = (h * 31 + c.charCodeAt(0)) % 360;
    const body = `<svg xmlns="http://www.w3.org/2000/svg" width="56" height="56"><rect width="56" height="56" rx="14" fill="hsl(${h} 45% 55%)"/></svg>`;
    return route.fulfill({ contentType: 'image/svg+xml', body });
  });
  page.on('console', (m) => {
    if (m.type() === 'error') consoleErrors.push(m.text());
  });
  page.on('pageerror', (e) => consoleErrors.push(String(e)));
  await page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => {
      ((window as unknown as { __csp: string[] }).__csp ??= []).push(
        `${e.violatedDirective} ${e.blockedURI}`,
      );
    });
  });
});

test.afterEach(async ({ page }) => {
  const v = await page.evaluate(() => (window as unknown as { __csp?: string[] }).__csp ?? []).catch(() => []);
  violations.push(...v);
  await be.stop();
});

async function connect(page: Page): Promise<void> {
  await page.goto(be.url());
  await expect(page.locator('#etat')).toContainText('Connecté');
  await expect.poll(() => be.socketCount).toBeGreaterThan(0);
  // Le catalogue de badges est demandé à chaque ouverture : la page est prête.
  await expect.poll(() => be.badgeRequests).toBeGreaterThan(0);
}

async function pushAll(page: Page, list: ChatMsg[]): Promise<void> {
  for (const m of list) be.push(m);
  await expect(page.locator('.m')).toHaveCount(Math.min(list.length, 500));
}

function row(page: Page, text: string): Locator {
  return page.locator('.m', { hasText: text }).first();
}

async function center(l: Locator): Promise<{ x: number; y: number }> {
  const b = await l.boundingBox();
  if (!b) throw new Error('élément invisible');
  return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
}

/** Appui bref ou long avec le type de pointeur demandé (événements réels via CDP). */
async function press(page: Page, target: Locator, type: Pointer, holdMs = 0, until?: () => Promise<boolean>): Promise<void> {
  const { x, y } = await center(target);
  // Maintient l'appui le temps demandé, puis tant que `until` n'est pas vrai (3 s au plus).
  const hold = async (): Promise<void> => {
    if (holdMs) await page.waitForTimeout(holdMs);
    if (until) {
      for (let i = 0; i < 30 && !(await until()); i++) await page.waitForTimeout(100);
    }
  };
  if (type === 'touch') {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    await hold();
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await cdp.detach();
  } else if (type === 'pen') {
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseMoved', x, y, pointerType: 'pen' });
    await cdp.send('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', buttons: 1, clickCount: 1, pointerType: 'pen' });
    await hold();
    await cdp.send('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', buttons: 0, clickCount: 1, pointerType: 'pen' });
    await cdp.detach();
  } else {
    await page.mouse.move(x, y);
    await page.mouse.down();
    await hold();
    await page.mouse.up();
  }
}

/** Attend que la boîte de l'élément soit identique sur deux mesures espacées (mise en page, images, polices terminées). */
async function stableBox(page: Page, l: Locator): Promise<void> {
  let prev = '';
  for (let i = 0; i < 50; i++) {
    const b = await l.boundingBox();
    const cur = b ? [b.x, b.y, b.width, b.height].map((v) => v.toFixed(1)).join() : '';
    if (cur && cur === prev) return;
    prev = cur;
    await page.waitForTimeout(100);
  }
}

/**
 * Appui long : position stable avant l'appui, appui maintenu jusqu'à l'ouverture de la feuille (la minuterie de la
 * page peut être retardée sous charge, un délai fixe ne prouve rien), jusqu'à 3 essais.
 */
async function longPress(page: Page, target: Locator, type: Pointer): Promise<void> {
  for (let attempt = 0; attempt < 3; attempt++) {
    await stableBox(page, target);
    await press(page, target, type, 600, () => sheet(page).isVisible());
    if (await sheet(page).isVisible()) return;
  }
}

async function watchPointerType(page: Page): Promise<void> {
  await page.evaluate(() => {
    const w = window as unknown as { __pt: string[] };
    w.__pt = [];
    document.addEventListener('pointerdown', (e) => w.__pt.push(e.pointerType), true);
  });
}

const sheet = (page: Page) => page.getByRole('dialog');
/** Attend la fin des animations de l'élément (état observable, sans délai fixe). */
async function settled(l: Locator): Promise<void> {
  await l.evaluate((e) => Promise.all(e.getAnimations({ subtree: true }).map((a) => a.finished)).then(() => undefined));
}

const btn = (page: Page, name: string) => page.getByRole('button', { name, exact: true });

// ---------------------------------------------------------------------------

test('affiche badges et emotes', async ({ page }) => {
  be.badges = { 'moderator/1': 'https://static-cdn.jtvnw.net/badges/v1/mod/2' };
  await connect(page);
  be.push(
    msg('alice', 'bonjour Kappa ça va', {
      badges: [
        { set_id: 'moderator', id: '1', info: '' },
        { set_id: 'inconnu', id: '9', info: '' },
      ],
      fragments: [
        { Text: 'bonjour ' },
        { Emote: { id: '25', name: 'Kappa' } },
        { Text: ' ça va' },
      ],
    }),
  );
  const r = row(page, 'bonjour');
  await expect(r).toBeVisible();
  const badge = r.locator('img.badge');
  await expect(badge).toHaveCount(1);
  await expect(badge).toHaveAttribute('src', 'https://static-cdn.jtvnw.net/badges/v1/mod/2');
  // Badge inconnu : repli sur une initiale en texte.
  await expect(r.locator('.badge-texte')).toHaveText('I');
  const emote = r.locator('img.emote');
  await expect(emote).toHaveAttribute('alt', 'Kappa');
  await expect(emote).toHaveAttribute('src', 'https://static-cdn.jtvnw.net/emoticons/v2/25/static/dark/2.0');
  await expect.poll(() => emote.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0);
  await expect(r).toContainText('bonjour');
  await expect(r).toContainText('ça va');
  expect(violations).toEqual([]);
});

test('un identifiant d\'emote invalide reste du texte', async ({ page }) => {
  await connect(page);
  be.push(msg('bob', 'x', { fragments: [{ Emote: { id: '../evil', name: 'Piege' } }] }));
  const r = row(page, 'Piege');
  await expect(r.locator('img')).toHaveCount(0);
});

test('un appui long (tactile) ouvre la feuille Bannir / Modérateur / Masquer @paysage', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut tout le monde')]);
  await watchPointerType(page);
  await press(page, row(page, 'salut'), 'touch', 150);
  await expect(sheet(page)).toHaveCount(0);
  await longPress(page, row(page, 'salut'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await expect(btn(page, 'Bannir')).toBeVisible();
  await expect(btn(page, 'Modérateur')).toBeVisible();
  await expect(btn(page, 'Masquer')).toBeVisible();
  expect(await page.evaluate(() => (window as unknown as { __pt: string[] }).__pt)).toEqual(['touch', 'touch']);
});

test('le défilement tactile n\'ouvre pas la feuille', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut tout le monde')]);
  const { x, y } = await center(row(page, 'salut'));
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y + 60 }] });
  await page.waitForTimeout(800);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await expect(sheet(page)).toHaveCount(0);
});

for (const type of ['touch', 'pen', 'mouse'] as const) {
  test(`Masquer fonctionne au pointeur ${type}`, async ({ page }) => {
    await connect(page);
    await pushAll(page, [msg('alice', 'un'), msg('bob', 'deux'), msg('alice', 'trois')]);
    await watchPointerType(page);
    await longPress(page, row(page, 'un'), type);
    await expect(sheet(page)).toBeVisible();
    await press(page, btn(page, 'Masquer'), type);
    await expect.poll(() => be.actions('hide_user')).toEqual([{ action: 'hide_user', login: 'alice' }]);
    await expect(sheet(page)).toContainText('masqué');
    await expect(page.locator('.m')).toHaveCount(1);
    await expect(row(page, 'deux')).toBeVisible();
    const seen = await page.evaluate(() => (window as unknown as { __pt: string[] }).__pt);
    expect(new Set(seen)).toEqual(new Set([type]));
  });
}

test('le clic droit à la souris ouvre aussi la feuille', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await row(page, 'salut').click({ button: 'right' });
  await expect(sheet(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(sheet(page)).toHaveCount(0);
});

test('le clavier ouvre la feuille depuis un message', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await row(page, 'salut').focus();
  await page.keyboard.press('Enter');
  await expect(sheet(page)).toBeVisible();
});

test('Bannir demande une confirmation puis affiche le résultat', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await settled(sheet(page));
  const bannir = btn(page, 'Bannir');
  const before = await bannir.boundingBox();
  await bannir.click();
  expect(be.actions('ban')).toEqual([]);
  const confirm = btn(page, 'Confirmer le bannissement');
  await expect(confirm).toBeVisible();
  // Même place : la commande ne bouge pas.
  expect(await confirm.boundingBox()).toEqual(before);
  await confirm.click();
  await expect.poll(() => be.actions('ban')).toEqual([{ action: 'ban', user_id: 'uid-alice', reason: '' }]);
  await expect(sheet(page).getByRole('status')).toHaveText('Utilisateur banni');
});

test('une erreur de bannissement est affichée', async ({ page }) => {
  await connect(page);
  be.responder = (f) => (f.action === 'ban' ? { ok: false, error: 'Autorisation Twitch refusée' } : { ok: true });
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await btn(page, 'Bannir').click();
  await btn(page, 'Confirmer le bannissement').click();
  await expect(sheet(page).getByRole('status')).toHaveText('Autorisation Twitch refusée');
});

test('Modérateur envoie l\'action mod', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await btn(page, 'Modérateur').click();
  await expect.poll(() => be.actions('mod')).toEqual([{ action: 'mod', user_id: 'uid-alice' }]);
  await expect(sheet(page).getByRole('status')).toHaveText('Modérateur ajouté');
});

test('les trois commandes gardent leur place d\'un message à l\'autre', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut'), msg('bob', 'coucou')]);
  const pos = async () => [await btn(page, 'Bannir').boundingBox(), await btn(page, 'Modérateur').boundingBox(), await btn(page, 'Masquer').boundingBox()];
  await longPress(page, row(page, 'salut'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await settled(sheet(page));
  const a = await pos();
  await btn(page, 'Fermer').click();
  await longPress(page, row(page, 'coucou'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await settled(sheet(page));
  expect(await pos()).toEqual(a);
});

test('l\'interrupteur de bots envoie hide_bots et mémorise son état', async ({ page }) => {
  await connect(page);
  // Une page neuve ne touche pas au réglage de l'application PC.
  await page.waitForTimeout(300);
  expect(be.actions('hide_bots')).toEqual([]);
  await btn(page, 'Options').click();
  const sw = page.getByRole('switch', { name: 'Masquer les bots' });
  await expect(sw).toHaveAttribute('aria-checked', 'false');
  await sw.click();
  await expect(sw).toHaveAttribute('aria-checked', 'true');
  await expect.poll(() => be.actions('hide_bots')).toEqual([{ action: 'hide_bots', hide: true }]);
  // Après rechargement, le choix mémorisé est renvoyé à la connexion et l'interrupteur le montre.
  await page.reload();
  await expect(page.locator('#etat')).toContainText('Connecté');
  await expect.poll(() => be.actions('hide_bots').length).toBe(2);
  expect(be.actions('hide_bots').at(-1)).toEqual({ action: 'hide_bots', hide: true });
  await btn(page, 'Options').click();
  const sw2 = page.getByRole('switch', { name: 'Masquer les bots' });
  await expect(sw2).toHaveAttribute('aria-checked', 'true');
  await sw2.click();
  await expect.poll(() => be.actions('hide_bots').at(-1)).toEqual({ action: 'hide_bots', hide: false });
});

test('après un choix, hide_bots est renvoyé à chaque reconnexion', async ({ page }) => {
  await connect(page);
  await btn(page, 'Options').click();
  await page.getByRole('switch', { name: 'Masquer les bots' }).click();
  await expect.poll(() => be.actions('hide_bots').length).toBe(1);
  be.closeAll();
  await expect(page.locator('#etat')).toContainText('Reconnexion');
  await expect(page.locator('#etat')).toContainText('Connecté', { timeout: 10_000 });
  await expect.poll(() => be.actions('hide_bots').length).toBe(2);
  be.closeAll();
  await expect(page.locator('#etat')).toContainText('Reconnexion');
  await expect(page.locator('#etat')).toContainText('Connecté', { timeout: 10_000 });
  await expect.poll(() => be.actions('hide_bots').length).toBe(3);
  expect(be.actions('hide_bots').every((f) => f.hide === true)).toBe(true);
});

for (const type of ['touch', 'pen', 'mouse'] as const) {
  test(`l'interrupteur de bots fonctionne au pointeur ${type}`, async ({ page }) => {
    await connect(page);
    await press(page, btn(page, 'Options'), type);
    await expect(btn(page, 'Options')).toHaveAttribute('aria-expanded', 'true');
    await press(page, page.getByRole('switch', { name: 'Masquer les bots' }), type);
    await expect.poll(() => be.actions('hide_bots').at(-1)).toEqual({ action: 'hide_bots', hide: true });
  });
}

test('le menu Options a une encoche qui change d\'état @paysage', async ({ page }) => {
  await connect(page);
  const b = btn(page, 'Options');
  const notch = b.locator('.encoche');
  await expect(notch).toBeVisible();
  await expect(b).toHaveAttribute('aria-expanded', 'false');
  await expect(page.locator('#options-panneau')).toBeHidden();
  const closed = await notch.evaluate((e) => getComputedStyle(e).rotate);
  await b.click();
  await expect(b).toHaveAttribute('aria-expanded', 'true');
  await expect(page.locator('#options-panneau')).toBeVisible();
  await expect.poll(() => notch.evaluate((e) => getComputedStyle(e).rotate)).not.toBe(closed);
  await b.click();
  await expect(b).toHaveAttribute('aria-expanded', 'false');
  await expect.poll(() => notch.evaluate((e) => getComputedStyle(e).rotate)).toBe(closed);
});

test('la commande Options garde sa place quand le menu se déplie', async ({ page }) => {
  await connect(page);
  const before = await btn(page, 'Options').boundingBox();
  await btn(page, 'Options').click();
  expect(await btn(page, 'Options').boundingBox()).toEqual(before);
});

test('chaque cible interactive fait au moins 44 px @paysage', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut'), msg('bob', 'coucou')]);
  const audit = async (label: string) => {
    // La feuille grandit de .97 a 1 a l'ouverture (C5) : on mesure une fois les transitions terminees.
    await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
    const small = await page.evaluate(() => {
      const sel = 'button, input, textarea, select, a[href], [role="switch"], [tabindex]:not([tabindex="-1"])';
      const out: string[] = [];
      for (const el of document.querySelectorAll<HTMLElement>(sel)) {
        const r = el.getBoundingClientRect();
        if (r.width === 0 || r.height === 0) continue;
        if (r.width < 44 || r.height < 44) {
          out.push(`${el.tagName}#${el.id}.${el.className} ${r.width}x${r.height}`);
        }
      }
      return out;
    });
    expect(small, label).toEqual([]);
  };
  await audit('repos');
  await btn(page, 'Options').click();
  await audit('options ouvertes');
  await btn(page, 'Options').click();
  await page.locator('#saisie').fill('x'.repeat(12));
  await audit('saisie');
  await longPress(page, row(page, 'salut'), 'touch');
  await audit('feuille');
  await btn(page, 'Bannir').click();
  await audit('confirmation');
});

test('XSS : le texte du tchat n\'est jamais interprété comme HTML', async ({ page }) => {
  await connect(page);
  const evil = '<img src=x onerror="window.__xss=1"><b>gras</b><script>window.__xss=2</script>';
  be.push(
    msg('<i>eve</i>', evil, {
      display_name: '<img src=x onerror="window.__xss=3">',
      fragments: [
        { Text: evil },
        { Mention: { login: 'x', text: '@<u>x</u>' } },
        { Emote: { id: '25', name: '"><img src=x onerror=window.__xss=4>' } },
      ],
    }),
  );
  const r = page.locator('.m').first();
  await expect(r).toContainText(evil);
  await expect(r).toContainText('@<u>x</u>');
  expect(await r.locator('b, script, u, i').count()).toBe(0);
  // Les seules images sont l'emote (alt = nom).
  await expect(r.locator('img')).toHaveCount(1);
  await expect(r.locator('img')).toHaveAttribute('alt', '"><img src=x onerror=window.__xss=4>');
  await page.waitForTimeout(200);
  expect(await page.evaluate(() => (window as unknown as { __xss?: number }).__xss)).toBeUndefined();
});

test('un texte sans espace passe à la ligne sans déborder', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'a'.repeat(400)), msg('bob', 'https://exemple.test/' + 'b'.repeat(300))]);
  const dims = await page.evaluate(() => ({
    doc: document.documentElement.scrollWidth,
    win: window.innerWidth,
    list: (() => { const l = document.getElementById('fil')!; return [l.scrollWidth, l.clientWidth]; })(),
    rows: [...document.querySelectorAll('.m')].map((m) => m.getBoundingClientRect().right),
  }));
  expect(dims.doc).toBeLessThanOrEqual(dims.win);
  expect(dims.list[0]).toBeLessThanOrEqual(dims.list[1]);
  for (const r of dims.rows) expect(r).toBeLessThanOrEqual(dims.win);
});

test('reconnexion automatique après une coupure', async ({ page }) => {
  await connect(page);
  expect(be.connections).toBe(1);
  be.closeAll();
  await expect(page.locator('#etat')).toContainText('Reconnexion');
  await expect(page.locator('#etat')).toContainText('Connecté', { timeout: 10_000 });
  expect(be.connections).toBe(2);
  be.push(msg('alice', 'de retour'));
  await expect(row(page, 'de retour')).toBeVisible();
  // Le catalogue de badges est relu à chaque connexion.
  await expect.poll(() => be.badgeRequests).toBeGreaterThanOrEqual(2);
});

test('jeton périmé après relance de l\'application PC : message clair, la boucle de reconnexion s\'arrête', async ({ page }) => {
  await connect(page);
  // L'application PC est relancée : nouveau jeton, l'ancienne page reçoit 401 partout.
  be.validToken = 'ffffffffffffffffffffffffffffffff';
  be.closeAll();
  await expect(page.locator('#etat')).toContainText('Rescannez le code sur l\'ordinateur', { timeout: 15_000 });
  await expect(page.locator('#etat')).toHaveAttribute('data-state', 'refusee');
  // Plus aucune tentative : le compteur ne bouge plus.
  const n = be.wsAttempts;
  expect(n).toBeGreaterThanOrEqual(3);
  await page.waitForTimeout(2500);
  expect(be.wsAttempts).toBe(n);
  await expect(page.locator('#etat')).toContainText('Rescannez');
});

test('une coupure ordinaire ne déclenche pas le message de jeton périmé', async ({ page }) => {
  await connect(page);
  be.refuseUpgrades = true;
  be.closeAll();
  // Jeton valide mais mises à niveau refusées : le test HTTP répond 200, la page continue d'essayer.
  await expect.poll(() => be.wsAttempts, { timeout: 15_000 }).toBeGreaterThanOrEqual(4);
  await expect(page.locator('#etat')).not.toContainText('Rescannez');
  be.refuseUpgrades = false;
  await expect(page.locator('#etat')).toContainText('Connecté', { timeout: 15_000 });
});

test('sans jeton, la page affiche une erreur claire en français', async ({ page }) => {
  await page.goto(`${be.origin}/?notoken=1`);
  const err = page.locator('#erreur-jeton');
  await expect(err).toBeVisible();
  await expect(err).toContainText('Jeton manquant');
  await expect(err).toContainText('code QR');
  expect(be.connections).toBe(0);
  expect(be.badgeRequests).toBe(0);
});

test('envoi : Entrée et bouton Envoyer, vidage et compteur', async ({ page }) => {
  await connect(page);
  const input = page.locator('#saisie');
  const counter = page.locator('#compteur');
  await expect(counter).toHaveText('0/500');
  await input.fill('bonjour à tous');
  await expect(counter).toHaveText('14/500');
  await input.press('Enter');
  await expect.poll(() => be.actions('send')).toEqual([{ action: 'send', text: 'bonjour à tous' }]);
  await expect(input).toHaveValue('');
  await input.fill('deux');
  await btn(page, 'Envoyer').click();
  await expect.poll(() => be.actions('send').length).toBe(2);
});

test('envoi : l\'erreur du serveur est affichée et le texte conservé', async ({ page }) => {
  await connect(page);
  be.responder = (f) => (f.action === 'send' ? { ok: false, error: 'Le message est vide' } : { ok: true });
  const input = page.locator('#saisie');
  await input.fill('essai');
  await btn(page, 'Envoyer').click();
  await expect(page.getByRole('alert')).toHaveText('Le message est vide');
  await expect(input).toHaveValue('essai');
  // L'erreur disparaît dès qu'on retape.
  await input.fill('essai 2');
  await expect(page.getByRole('alert')).toHaveText('');
});

test('envoi : au-delà de 500 caractères le compteur alerte et l\'envoi est bloqué', async ({ page }) => {
  await connect(page);
  const input = page.locator('#saisie');
  await input.fill('é'.repeat(501));
  await expect(page.locator('#compteur')).toHaveText('501/500');
  await expect(page.locator('#compteur')).toHaveAttribute('data-exces', 'true');
  await expect(btn(page, 'Envoyer')).toHaveAttribute('aria-disabled', 'true');
  await btn(page, 'Envoyer').click({ force: true });
  await input.press('Enter');
  await page.waitForTimeout(200);
  expect(be.actions('send')).toEqual([]);
  await input.fill('é'.repeat(500));
  await expect(btn(page, 'Envoyer')).not.toHaveAttribute('aria-disabled', 'true');
});

test('le saisie utilise au moins 16 px (pas de zoom iOS)', async ({ page }) => {
  await connect(page);
  const fs = await page.locator('#saisie').evaluate((e) => parseFloat(getComputedStyle(e).fontSize));
  expect(fs).toBeGreaterThanOrEqual(16);
});

test('plafond de 500 messages dans le DOM', async ({ page }) => {
  await connect(page);
  for (let i = 1; i <= 520; i++) be.push(msg('alice', `numero-${i}-fin`));
  await expect(row(page, 'numero-520-fin')).toBeAttached();
  await expect(page.locator('.m')).toHaveCount(500);
  await expect(page.locator('.m').first()).toContainText('numero-21-fin');
});

test('défilement : suit le bas, se fige quand on remonte, notch des nouveaux messages', async ({ page }) => {
  await connect(page);
  for (let i = 1; i <= 60; i++) be.push(msg('alice', `ligne-${i}-fin`));
  await expect(row(page, 'ligne-60-fin')).toBeAttached();
  const list = page.locator('#fil');
  const dist = () => list.evaluate((e) => e.scrollHeight - e.scrollTop - e.clientHeight);
  await expect.poll(dist).toBeLessThan(4);
  await expect(page.locator('#nouveaux')).toBeHidden();
  await list.evaluate((e) => { e.scrollTop = 0; });
  await expect.poll(dist).toBeGreaterThan(100);
  be.push(msg('bob', 'neuf-1-fin'));
  be.push(msg('bob', 'neuf-2-fin'));
  await expect(row(page, 'neuf-2-fin')).toBeAttached();
  expect(await list.evaluate((e) => e.scrollTop)).toBeLessThan(4);
  const nouveaux = page.locator('#nouveaux');
  await expect(nouveaux).toBeVisible();
  await expect(nouveaux).toContainText('2 nouveaux messages');
  await expect(nouveaux.locator('.encoche')).toBeVisible();
  await nouveaux.click();
  await expect.poll(dist).toBeLessThan(4);
  await expect(nouveaux).toBeHidden();
  be.push(msg('bob', 'suivi-fin'));
  await expect(row(page, 'suivi-fin')).toBeAttached();
  await expect.poll(dist).toBeLessThan(4);
});

test('singulier : « 1 nouveau message »', async ({ page }) => {
  await connect(page);
  for (let i = 1; i <= 40; i++) be.push(msg('alice', `ligne-${i}-fin`));
  await expect(row(page, 'ligne-40-fin')).toBeAttached();
  await page.locator('#fil').evaluate((e) => { e.scrollTop = 0; });
  await expect.poll(() => page.locator('#fil').evaluate((e) => e.scrollHeight - e.scrollTop - e.clientHeight)).toBeGreaterThan(100);
  be.push(msg('bob', 'seul-fin'));
  await expect(page.locator('#nouveaux')).toContainText('1 nouveau message');
});

test('politique de sécurité : aucune violation, en-tête présent, aucun appel externe', async ({ page }) => {
  const external: string[] = [];
  page.on('request', (r) => {
    const u = new URL(r.url());
    if (u.origin !== be.origin && u.hostname !== 'static-cdn.jtvnw.net' && u.protocol !== 'data:') external.push(r.url());
  });
  const resp = await page.goto(be.url());
  const csp = resp!.headers()['content-security-policy'];
  expect(csp).toContain("default-src 'none'");
  await expect(page.locator('#etat')).toContainText('Connecté');
  be.badges = { 'moderator/1': 'https://static-cdn.jtvnw.net/badges/v1/mod/2' };
  be.push(msg('alice', 'x', { badges: [{ set_id: 'moderator', id: '1', info: '' }], fragments: [{ Emote: { id: '25', name: 'Kappa' } }] }));
  await expect(page.locator('img.emote')).toHaveCount(1);
  await btn(page, 'Options').click();
  await longPress(page, page.locator('.m').first(), 'touch');
  await expect(sheet(page)).toBeVisible();
  expect(external).toEqual([]);
  expect(consoleErrors).toEqual([]);
  const v = await page.evaluate(() => (window as unknown as { __csp?: string[] }).__csp ?? []);
  expect(v).toEqual([]);
});

test('la page tient dans la fenêtre (zones sûres, viewport) @paysage', async ({ page }) => {
  await page.goto(be.url());
  const meta = await page.locator('meta[name=viewport]').getAttribute('content');
  expect(meta).toContain('viewport-fit=cover');
  expect(meta).not.toContain('maximum-scale');
  await expect(page.locator('html')).toHaveAttribute('lang', 'fr');
  const ov = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  expect(ov).toBeLessThanOrEqual(0);
  const ta = await page.locator('#fil').evaluate((e) => getComputedStyle(e).touchAction);
  expect(ta).toBe('pan-y');
});

test('captures pour le critique de design @paysage', async ({ page }, info) => {
  mkdirSync(shots, { recursive: true });
  const tag = info.project.name;
  be.badges = {
    'broadcaster/1': 'https://static-cdn.jtvnw.net/badges/v1/broadcaster/2',
    'moderator/1': 'https://static-cdn.jtvnw.net/badges/v1/mod/2',
    'subscriber/12': 'https://static-cdn.jtvnw.net/badges/v1/sub/2',
  };
  await connect(page);
  const list: ChatMsg[] = [
    msg('claire_arch', 'Bonsoir à toutes et à tous, on commence dans cinq minutes', { display_name: 'Claire_Arch', badges: [{ set_id: 'broadcaster', id: '1', info: '' }] }),
    msg('marc', 'Le rendu de la coupe est superbe Kappa', { display_name: 'Marc', badges: [{ set_id: 'moderator', id: '1', info: '' }, { set_id: 'subscriber', id: '12', info: '12' }], fragments: [{ Text: 'Le rendu de la coupe est superbe ' }, { Emote: { id: '25', name: 'Kappa' } }] }),
    msg('noor', '@claire_arch tu peux zoomer sur la façade sud ?', { display_name: 'Noor', fragments: [{ Mention: { login: 'claire_arch', text: '@claire_arch' } }, { Text: ' tu peux zoomer sur la façade sud ?' }] }),
    msg('jules', 'Un message plus long pour vérifier le retour à la ligne : la lumière rasante sur le béton brut donne une impression de calme, et les ombres portées dessinent presque un second plan.', { display_name: 'Jules' }),
    msg('lea', 'PogChamp PogChamp', { display_name: 'Léa', badges: [{ set_id: 'subscriber', id: '12', info: '3' }], fragments: [{ Emote: { id: '305', name: 'PogChamp' } }, { Text: ' ' }, { Emote: { id: '305', name: 'PogChamp' } }] }),
    msg('sam', 'merci pour le stream', { display_name: 'Sam' }),
  ];
  for (const m of list) be.push(m);
  await expect(page.locator('.m')).toHaveCount(list.length);
  await expect(page.locator('img.emote').first()).toBeVisible();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${shots}/${tag}-messages.png` });
  await page.locator('#saisie').fill('Merci à tous pour votre présence');
  await page.screenshot({ path: `${shots}/${tag}-saisie.png` });
  await page.locator('#saisie').fill('');
  await btn(page, 'Options').click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${shots}/${tag}-options-ouvertes.png` });
  await btn(page, 'Options').click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${shots}/${tag}-options-repliees.png` });
  await longPress(page, row(page, 'rendu de la coupe'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/${tag}-feuille.png` });
  await btn(page, 'Bannir').click();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${shots}/${tag}-feuille-confirmation.png` });
  await btn(page, 'Fermer').click();
  for (let i = 1; i <= 40; i++) be.push(msg('sam', `ligne de remplissage numéro ${i}`, { display_name: 'Sam' }));
  await expect(row(page, 'numéro 40')).toBeAttached();
  await page.locator('#fil').evaluate((e) => { e.scrollTop = 0; });
  await expect.poll(() => page.locator('#fil').evaluate((e) => e.scrollHeight - e.scrollTop - e.clientHeight)).toBeGreaterThan(100);
  be.push(msg('noor', 'encore un message', { display_name: 'Noor' }));
  be.push(msg('noor', 'et un autre', { display_name: 'Noor' }));
  await expect(page.locator('#nouveaux')).toBeVisible();
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${shots}/${tag}-nouveaux-messages.png` });
});

// ---------------------------------------------------------------------------
// Garde-fous : confirmation du bannissement, requêtes uniques, cible figée
// ---------------------------------------------------------------------------

test('deux appuis rapides sur Bannir n\'envoient aucun bannissement', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await settled(sheet(page));
  const bannir = btn(page, 'Bannir');
  const before = await bannir.boundingBox();
  await bannir.dblclick();
  const confirm = btn(page, 'Confirmer le bannissement');
  await expect(confirm).toBeVisible();
  // Armé : visiblement inactif, même place, même taille.
  await expect(confirm).toHaveAttribute('aria-disabled', 'true');
  expect(await confirm.boundingBox()).toEqual(before);
  await confirm.click({ force: true });
  // Le délai de lecture s'achève : le bouton redevient actif, et aucun bannissement n'est parti.
  await expect(confirm).not.toHaveAttribute('aria-disabled', 'true');
  expect(be.actions('ban')).toEqual([]);
  expect(await confirm.boundingBox()).toEqual(before);
  // Un appui après le délai envoie exactement un bannissement.
  await confirm.click();
  await expect.poll(() => be.actions('ban').length).toBe(1);
  await expect(sheet(page).getByRole('status')).toHaveText('Utilisateur banni');
  expect(be.actions('ban').length).toBe(1);
});

test('la confirmation du bannissement s\'annule d\'elle-même après 8 s', async ({ page }) => {
  await connect(page);
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await btn(page, 'Bannir').click();
  await expect(btn(page, 'Confirmer le bannissement')).toBeVisible();
  await expect(btn(page, 'Bannir')).toBeVisible({ timeout: 12_000 });
  await expect(btn(page, 'Bannir')).not.toHaveAttribute('aria-disabled', 'true');
  expect(be.actions('ban')).toEqual([]);
});

test('deux Entrée, ou Entrée puis Envoyer, ne postent le message qu\'une fois', async ({ page }) => {
  await connect(page);
  be.replyDelayMs = 600;
  const input = page.locator('#saisie');
  await input.fill('un seul message');
  await input.press('Enter');
  await input.press('Enter');
  await btn(page, 'Envoyer').click({ force: true });
  await expect(input).toHaveValue('');
  await page.waitForTimeout(800);
  expect(be.actions('send')).toEqual([{ action: 'send', text: 'un seul message' }]);
});

test('deux appuis sur Modérateur n\'envoient qu\'une action et gardent le succès', async ({ page }) => {
  await connect(page);
  be.replyDelayMs = 500;
  let n = 0;
  be.responder = (f) => (f.action === 'mod' && ++n > 1 ? { ok: false, error: 'deuxième appel' } : { ok: true });
  await pushAll(page, [msg('alice', 'salut')]);
  await longPress(page, row(page, 'salut'), 'touch');
  await settled(sheet(page));
  await btn(page, 'Modérateur').dblclick();
  await expect(sheet(page).getByRole('status')).toHaveText('Modérateur ajouté');
  await page.waitForTimeout(800);
  expect(be.actions('mod').length).toBe(1);
  await expect(sheet(page).getByRole('status')).toHaveText('Modérateur ajouté');
});

test('Masquer ne retire jamais une autre ligne si la feuille a changé de message', async ({ page }) => {
  await connect(page);
  be.replyDelayMs = 2000;
  await pushAll(page, [msg('alice', 'ligne alice'), msg('bob', 'ligne bob')]);
  await longPress(page, row(page, 'ligne alice'), 'touch');
  await settled(sheet(page));
  await btn(page, 'Masquer').click();
  await btn(page, 'Fermer').click();
  await expect(sheet(page)).toHaveCount(0);
  await longPress(page, row(page, 'ligne bob'), 'touch');
  await expect(sheet(page)).toBeVisible();
  await expect(sheet(page)).toContainText('bob');
  await expect(page.locator('.m', { hasText: 'ligne alice' })).toHaveCount(0, { timeout: 5000 });
  await expect(row(page, 'ligne bob')).toBeVisible();
  // La feuille ouverte sur Bob n'affiche pas le résultat d'Alice.
  await expect(sheet(page).getByRole('status')).toHaveText('');
});

// ---------------------------------------------------------------------------
// Reconnexion, trames mal formées, envoi hors ligne
// ---------------------------------------------------------------------------

test('attente de reconnexion : 500 ms doublée, plafonnée à 8 s', () => {
  expect([0, 1, 2, 3, 4, 5, 6, 20].map(backoffDelay)).toEqual([500, 1000, 2000, 4000, 8000, 8000, 8000, 8000]);
});

test('l\'attente grandit quand la connexion retombe aussitôt', async ({ page }) => {
  be.closeOnAccept = true;
  await page.goto(be.url());
  await expect.poll(() => be.connectTimes.length, { timeout: 15_000 }).toBeGreaterThanOrEqual(4);
  const t = be.connectTimes;
  const gaps = [t[1] - t[0], t[2] - t[1], t[3] - t[2]];
  // Sans remise à zéro prématurée : ~500, ~1000, ~2000 ms.
  expect(gaps[1]).toBeGreaterThan(gaps[0] * 1.5);
  expect(gaps[2]).toBeGreaterThan(gaps[1] * 1.5);
});

test('les trames mal formées du serveur sont ignorées sans casser le fil', async ({ page }) => {
  await connect(page);
  for (const raw of ['pas du json', '[]', 'null', '42', '"texte"', '{}', '{"login":5}', '{"ok":"oui"}', '{"ok":true}', '{"ok":false,"error":"x"}']) {
    be.pushRaw(raw);
  }
  be.push(msg('alice', 'valide'));
  // Champs internes de travers : le message s'affiche au mieux, sans erreur.
  be.pushRaw('{"login":"zed","badges":"non","fragments":[1,null,{"Emote":null},{"Mention":3}]}');
  be.push(msg('bob', 'toujours là'));
  await expect(page.locator('.m')).toHaveCount(3);
  await expect(row(page, 'valide')).toBeVisible();
  await expect(row(page, 'toujours là')).toBeVisible();
  expect(consoleErrors).toEqual([]);
  // Les réponses parasites n'ont pas dérangé l'appariement des réponses : un envoi marche.
  await page.locator('#saisie').fill('ok');
  await btn(page, 'Envoyer').click();
  await expect(page.locator('#saisie')).toHaveValue('');
});

test('envoi hors connexion : message d\'erreur, rien n\'est envoyé', async ({ page }) => {
  await connect(page);
  be.refuseUpgrades = true;
  be.closeAll();
  await expect(page.locator('#etat')).toContainText('Reconnexion');
  const before = be.received.length;
  await page.locator('#saisie').fill('perdu');
  await btn(page, 'Envoyer').click();
  await expect(page.getByRole('alert')).toHaveText('Pas de connexion au serveur');
  await expect(page.locator('#saisie')).toHaveValue('perdu');
  expect(be.received.length).toBe(before);
  expect(be.actions('send')).toEqual([]);
});
