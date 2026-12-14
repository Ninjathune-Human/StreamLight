// Lot A (fondations), page de tchat : test 10 (Archivo), et icones / hauteurs de la page (tests 7 et 8, partie tchat).
import { expect, test } from '@playwright/test';
import { MockBackend, msg } from './mock-backend';

let be: MockBackend;
test.beforeEach(async () => { be = new MockBackend(); await be.start(); });
test.afterEach(async () => { await be.stop(); });

async function ouvrir(page: import('@playwright/test').Page): Promise<void> {
  await page.route('https://static-cdn.jtvnw.net/**', (r) => r.fulfill({ contentType: 'image/svg+xml', body: '<svg xmlns="http://www.w3.org/2000/svg" width="56" height="56"/>' }));
  await page.goto(be.url());
  await expect(page.locator('#etat')).toContainText('Connecté');
  be.push(msg('alice', 'Salut'));
  await expect(page.locator('.m')).toHaveCount(1);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

test('10. la page de tchat rend son texte en Archivo (document.fonts.check), titres en 650, plus de serif ni d\'Inter', async ({ page }) => {
  await ouvrir(page);
  const r = await page.evaluate(async () => {
    await document.fonts.load('650 28px Archivo');
    const t = getComputedStyle(document.querySelector('.titre')!);
    const corps = getComputedStyle(document.body);
    return {
      archivo: document.fonts.check('16px Archivo') && document.fonts.check('650 28px Archivo'),
      familles: [...document.fonts].map((f) => `${f.family}:${f.status}`),
      titre: { famille: t.fontFamily, graisse: t.fontWeight },
      corps: corps.fontFamily,
      inter: document.fonts.check('16px Inter') && [...document.fonts].some((f) => f.family.replace(/"/g, '') === 'Inter'),
      fraunces: [...document.fonts].some((f) => f.family.replace(/"/g, '') === 'Fraunces'),
    };
  });
  expect(r.archivo, JSON.stringify(r.familles)).toBe(true);
  expect(r.familles.some((f) => f.startsWith('Archivo:loaded'))).toBe(true);
  expect(r.titre.famille).toMatch(/^"?Archivo"?,/);
  expect(r.titre.graisse).toBe('650');
  expect(r.corps).toMatch(/^"?Archivo"?,/);
  expect(r.inter).toBe(false);
  expect(r.fraunces).toBe(false);
});

test('7 et 8 (tchat). icones en 20 x 20 au trait de 1,6 px ; boutons, lignes et champ de la page a 36 ou 44 px selon le pointeur', async ({ page }) => {
  await ouvrir(page);
  await page.locator('#options-bouton').click();
  const coarse = await page.evaluate(() => matchMedia('(pointer: coarse)').matches);
  const permis = coarse ? [36, 44] : [28, 36];
  const r = await page.evaluate(() => {
    const fautes: string[] = [];
    for (const svg of document.querySelectorAll('svg')) {
      if (svg.getAttribute('viewBox') !== '0 0 20 20') fautes.push(`viewBox ${svg.getAttribute('viewBox')}`);
      const largeur = svg.getBoundingClientRect().width;
      for (const f of svg.querySelectorAll('path, circle, rect')) {
        const c = getComputedStyle(f);
        if (c.stroke === 'none' || largeur === 0) continue;
        const ep = parseFloat(c.strokeWidth) * (c.vectorEffect === 'non-scaling-stroke' ? 1 : largeur / 20);
        if (Math.abs(ep - 1.6) > 0.01) fautes.push(`trait rendu ${ep.toFixed(2)}`);
      }
    }
    const hauteurs = [...document.querySelectorAll<HTMLElement>('.btn, #saisie, .interrupteur')]
      .map((e) => ({ nom: `${e.id ? '#' + e.id : '.' + e.className}`, h: e.getBoundingClientRect().height }))
      .filter((m) => m.h > 0);
    return { fautes, hauteurs, nIcones: document.querySelectorAll('svg').length };
  });
  expect(r.nIcones).toBeGreaterThan(0);
  expect(r.fautes).toEqual([]);
  const hors = r.hauteurs.filter((m) => !permis.some((p) => Math.abs(m.h - p) < 0.6)).map((m) => `${m.nom} ${m.h}`);
  expect(hors).toEqual([]);
});
