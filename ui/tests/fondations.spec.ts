// Lot A (fondations), tests mesures dans le rendu de la fenetre principale : 7 (icones), 8 (hauteurs), 9 (concentricite).
// Cahier : docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md. Souris (main-desktop) et tactile (main-ipad).
import { expect, test, type Page } from '@playwright/test';

async function open(page: Page, query = ''): Promise<void> {
  await page.goto('/' + query);
  await expect(page.locator('#scenes .scene-btn')).toHaveCount(6);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

const tactile = (page: Page) => page.evaluate(() => matchMedia('(pointer: coarse)').matches);
const scene = (page: Page, nom: string) => page.locator(`#scenes .scene-btn[data-scene="${nom}"]`);
const ligneDe = (page: Page, nom: string | RegExp) => page.locator('#calques > li', { has: page.locator('.calque-bouton', { hasText: nom }) });

/** Etats de l'ecran qui montrent le plus de composants : chacun est passe au crible par les tests 7 et 8. */
async function etats(page: Page, visite: () => Promise<void>): Promise<void> {
  await open(page, '?profils=trois&vocal=oui&alerte=reconnexion');
  await visite();
  // Fiche de scene : Webcam depliee (ses curseurs Image sont dans la section Video du volet de droite, visibles dans tous les etats).
  await scene(page, 'Jeu + Webcam').click();
  await ligneDe(page, 'Webcam').locator('.calque-bouton').click();
  await expect(page.locator('#image-panneau')).toBeVisible();
  await visite();
  await page.keyboard.press('Escape');
  // Fiche de scene : menu de la scene, puis Parametres (avec Vocal).
  await page.locator('#fiche-menu-bouton').click();
  await expect(page.locator('#fiche-menu')).toBeVisible();
  await visite();
  await page.keyboard.press('Escape');
  await page.locator('#reglages-bouton').click();
  await expect(page.locator('#reglages-panneau')).toBeVisible();
  await visite();
  await page.keyboard.press('Escape');
  // Panneau des profils : edition ouverte, menu du profil, choix de la categorie.
  await page.locator('#twitch-etat').click();
  await expect(page.locator('#twitch-menu')).toBeVisible();
  await visite();
  await page.keyboard.press('Escape');
  // Direct a l'antenne (etat du flux).
  await page.locator('#direct').click();
  await expect(page.locator('#flux-etat')).toHaveText('Flux stable');
  await visite();
}

// Exceptions du cahier (A5) : le logo, les illustrations de vignette et les glyphes pleins. Le logo n'est pas un <svg> de la page.
const HORS_ICONES = ['.bloc > svg', '.vignette-musique > svg', '.calque-poignee > svg', '.flux-courbe'];

test('7. toutes les icones d\'interface ont la meme boite de vue (0 0 20 20) et un trait rendu de 1,6 px', async ({ page }) => {
  const fautes = new Set<string>();
  let vues = 0;
  const visite = async () => {
    const r = await page.evaluate((hors) => {
      const sorties: string[] = [];
      let n = 0;
      for (const svg of document.querySelectorAll('svg')) {
        if (hors.some((s) => svg.matches(s))) continue;
        n += 1;
        const nom = `${svg.parentElement?.id || svg.parentElement?.className || svg.parentElement?.tagName} > svg.${svg.getAttribute('class') ?? ''}`;
        if (svg.getAttribute('viewBox') !== '0 0 20 20') sorties.push(`${nom} : viewBox ${svg.getAttribute('viewBox')}`);
        const largeur = svg.getBoundingClientRect().width;
        if (largeur === 0) continue;
        for (const f of svg.querySelectorAll('path, circle, rect, line, polyline')) {
          const c = getComputedStyle(f);
          if (c.stroke === 'none') continue;
          const ep = parseFloat(c.strokeWidth) * (c.vectorEffect === 'non-scaling-stroke' ? 1 : largeur / 20);
          if (Math.abs(ep - 1.6) > 0.01) sorties.push(`${nom} : trait rendu ${ep.toFixed(2)} px`);
          if (c.strokeLinecap !== 'round' || c.strokeLinejoin !== 'round') sorties.push(`${nom} : extremites ${c.strokeLinecap} / jonctions ${c.strokeLinejoin}`);
        }
      }
      return { sorties, n };
    }, HORS_ICONES);
    vues += r.n;
    for (const s of r.sorties) fautes.add(s);
  };
  await etats(page, visite);
  expect(vues, 'des icones ont bien ete examinees').toBeGreaterThan(40);
  expect([...fautes]).toEqual([]);
});

test('8. hauteurs des boutons, pastilles, lignes et options : 28 ou 36 a la souris, 36 ou 44 au tactile', async ({ page }) => {
  // Hors palier (cahier A6) : le bouton de categorie qui contient une jaquette (52), le champ de titre sur plusieurs lignes,
  // les en-tetes et bandeaux de structure : ils ne figurent simplement pas dans la liste ci-dessous. Le test du cahier mesure
  // « boutons, pastilles, lignes et options » : les champs de saisie (.champ) n'y sont pas, leur zone de clic de 44 px ne pouvant
  // pas venir d'un pseudo-element (test existant « chaque cible interactive fait au moins 44 px »).
  // Retouche v0.1.93 (point 6) : la touche On/Off (.btn-muet) mesure 0,80 x 36 et 0,80 x 44 (29 et 35), hors palier par demande de l'utilisateur.
  const COMMANDES = ['.btn:not(.btn-muet)', '.pf-tag', '.pf-croix', '.pf-profil', '.pf-cat-opt', '.calque-ligne', '.flux-etat', '.pf-rech', '.pf-tag-champ'];
  const coarse = await tactile(page);
  const permis = coarse ? [36, 44] : [28, 36];
  const fautes = new Set<string>();
  let vus = 0;
  const visite = async () => {
    // Menus et panneaux grandissent de .97 a 1 a l'ouverture (C2) : mesure apres la fin des transitions.
    await page.evaluate(async () => { await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); await Promise.all(document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined))); });
    const mesures = await page.evaluate((sels) => {
      const out: { nom: string; h: number }[] = [];
      for (const e of document.querySelectorAll<HTMLElement>(sels.join(','))) {
        const b = e.getBoundingClientRect();
        if (b.height === 0 || b.width === 0) continue;
        out.push({ nom: `${e.id ? '#' + e.id : ''}.${String(e.className).replace(/\s+/g, '.')}`, h: b.height });
      }
      return out;
    }, COMMANDES);
    vus += mesures.length;
    for (const m of mesures) if (!permis.some((p) => Math.abs(m.h - p) < 0.6)) fautes.add(`${m.nom} : ${m.h.toFixed(1)} px`);
  };
  await etats(page, visite);
  // Choix de la categorie (liste des resultats) : options du menu.
  await open(page, '?profils=trois');
  await page.locator('#twitch-etat').click();
  await page.locator('#pf-liste .pf-radio').first().click();
  await page.locator('#pf-cat').click();
  await expect(page.locator('#pf-cat-menu')).toBeVisible();
  await page.locator('#pf-cat-champ').fill('wo');
  await expect(page.locator('#pf-cat-liste .pf-cat-opt').first()).toBeVisible();
  await visite();
  expect(vus, 'des commandes ont bien ete mesurees').toBeGreaterThan(60);
  expect([...fautes]).toEqual([]);
});

test('9. concentricite des menus : rayon de l\'option = rayon du menu moins la marge', async ({ page }) => {
  const fautes: string[] = [];
  let menusVus = 0;
  const verifier = async (menu: string, nom: string) => {
    const r = await page.evaluate((sel) => {
      const m = document.querySelector<HTMLElement>(sel);
      if (!m) return null;
      const c = getComputedStyle(m);
      const mb = m.getBoundingClientRect();
      const rayon = parseFloat(c.borderTopLeftRadius);
      const options = [...m.querySelectorAll<HTMLElement>('.btn, .pf-cat-opt')].filter((o) => o.getBoundingClientRect().width > 0 && !o.matches('.pf-ico'));
      return {
        rayon,
        options: options.map((o) => {
          const ob = o.getBoundingClientRect();
          return { nom: `${o.id ? '#' + o.id : '.' + String(o.className).replace(/\s+/g, '.')}`, marge: ob.left - mb.left - parseFloat(c.borderLeftWidth), rayon: parseFloat(getComputedStyle(o).borderTopLeftRadius) };
        }),
      };
    }, menu);
    expect(r, `${nom} : menu present`).not.toBeNull();
    expect(r!.options.length, `${nom} : des options`).toBeGreaterThan(0);
    menusVus += 1;
    for (const o of r!.options) {
      if (Math.abs(o.rayon - (r!.rayon - o.marge)) > 0.6) fautes.push(`${nom} ${o.nom} : rayon ${o.rayon}, menu ${r!.rayon} - marge ${o.marge}`);
    }
  };
  await open(page, '?profils=trois&vocal=oui');
  // Menu de la scene.
  await page.locator('#fiche-menu-bouton').click();
  await verifier('#fiche-menu', 'menu de la scene');
  await page.keyboard.press('Escape');
  // Parametres : Camera, Micro, Vocal, Format.
  await page.locator('#reglages-bouton').click();
  for (const id of ['camera', 'micro', 'vocal', 'format']) {
    await page.locator(`#${id}-bouton`).click();
    await expect(page.locator(`#${id}-menu`)).toBeVisible();
    await verifier(`#${id}-menu`, `menu ${id}`);
    await page.locator(`#${id}-bouton`).click();
  }
  await page.keyboard.press('Escape');
  // Section Scene (Transition, Musique) et panneau du Fond (Theme, visible une fois la ligne depliee).
  await scene(page, 'Pause').click();
  await page.locator('#calques > li.calque-background .calque-bouton').click();
  for (const id of ['transition', 'musique', 'theme']) {
    await page.locator(`#${id}-bouton`).click();
    await expect(page.locator(`#${id}-menu`)).toBeVisible();
    await verifier(`#${id}-menu`, `menu ${id}`);
    await page.keyboard.press('Escape');
  }
  // Panneau des profils : menu du profil et liste des categories.
  await page.locator('#twitch-etat').click();
  await page.locator('#pf-liste .pf-radio').first().click();
  await page.locator('#pf-liste .pf-ico[aria-haspopup], #pf-liste [aria-controls="pf-menu"]').first().click();
  await expect(page.locator('#pf-menu')).toBeVisible();
  await verifier('#pf-menu', 'menu du profil');
  await page.keyboard.press('Escape');
  await page.locator('#pf-cat').click();
  await expect(page.locator('#pf-cat-menu')).toBeVisible();
  await page.locator('#pf-cat-champ').fill('wo');
  await expect(page.locator('#pf-cat-liste .pf-cat-opt').first()).toBeVisible();
  await verifier('#pf-cat-menu', 'liste des categories');
  expect(menusVus).toBeGreaterThanOrEqual(10);
  expect(fautes).toEqual([]);
});
