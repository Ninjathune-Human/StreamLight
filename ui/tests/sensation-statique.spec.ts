// Lot C (sensation et stabilite), controles statiques des deux feuilles de style : test 8 du cahier (aucun :hover hors d'une requete hover: hover),
// C9 (socle tactile : une seule regle de base par page), C5 (jetons de la feuille de moderation), C2 (aucun @keyframes pour les menus), C8 (champs a 16 px au toucher).
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';

const here = dirname(fileURLToPath(import.meta.url));
const FEUILLES = {
  'main.css': readFileSync(resolve(here, '../src/main/main.css'), 'utf8'),
  'chat.css': readFileSync(resolve(here, '../src/chat/chat.css'), 'utf8'),
};

interface Decl { sel: string; prop: string; val: string; ctx: string[] }

function analyser(css: string): Decl[] {
  const src = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const out: Decl[] = [];
  const pile: string[] = [];
  let tampon = '';
  const decl = () => {
    const t = tampon.trim();
    tampon = '';
    if (!t) return;
    const i = t.indexOf(':');
    if (i < 0) return;
    const blocs = pile.filter((h) => !h.startsWith('@'));
    out.push({ sel: blocs[blocs.length - 1] ?? '', prop: t.slice(0, i).trim(), val: t.slice(i + 1).trim(), ctx: pile.filter((h) => h.startsWith('@')) });
  };
  let prof = 0;
  for (const c of src) {
    if (c === '(') prof += 1;
    if (c === ')') prof -= 1;
    if (c === '{' && prof === 0) { pile.push(tampon.trim()); tampon = ''; continue; }
    if (c === '}' && prof === 0) { decl(); pile.pop(); continue; }
    if (c === ';' && prof === 0) { decl(); continue; }
    tampon += c;
  }
  return out;
}
const decls = (nom: keyof typeof FEUILLES) => analyser(FEUILLES[nom]);
const enRacine = (d: Decl) => d.sel === ':root';

for (const nom of Object.keys(FEUILLES) as (keyof typeof FEUILLES)[]) {
  test.describe(nom, () => {
    test('8. aucun :hover hors d\'une requete hover: hover', () => {
      const fautes = decls(nom)
        .filter((d) => /:hover/.test(d.sel))
        .filter((d) => !d.ctx.some((c) => /^@media[^{]*\(hover:\s*hover\)/.test(c)))
        .map((d) => `${d.ctx.join(' ')} ${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('aucune courbe cubic-bezier hors :root (les courbes sont des jetons)', () => {
      const fautes = decls(nom).filter((d) => !enRacine(d) && /cubic-bezier\(/.test(d.val)).map((d) => `${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('socle tactile (C9) : une seule regle de base pour la surbrillance, text-size-adjust et manipulation ; user-select: none seulement sur les commandes et les gestes', () => {
      const d = decls(nom);
      const unique = (prop: string, motif: RegExp = /./) => d.filter((x) => x.prop === prop && motif.test(x.val) && !enRacine(x));
      expect(unique('-webkit-tap-highlight-color').map((x) => x.sel), 'surbrillance du toucher : une seule regle').toHaveLength(1);
      expect(unique('-webkit-text-size-adjust').map((x) => x.sel), '-webkit-text-size-adjust : une seule regle').toHaveLength(1);
      expect(unique('touch-action', /^manipulation$/).map((x) => x.sel), 'touch-action: manipulation : une seule regle').toHaveLength(1);
      const base = unique('touch-action', /^manipulation$/)[0];
      expect(base.sel, 'la regle des commandes vise les boutons').toMatch(/\bbutton\b/);
      // Seuls les gestes gardent un touch-action propre.
      const propres = unique('touch-action', /^(?!manipulation$)/).map((x) => `${x.sel}: ${x.val}`);
      for (const p of propres) expect(p, 'touch-action propre a un geste').toMatch(/none|pan-y/);
      // user-select: none : le socle et les gestes nommes, rien d'autre.
      const permis = nom === 'main.css' ? /(\.cadre|\.calque-poignee)\b/ : /(\.m\b)/;
      const fautes = unique('user-select', /^none$/).map((x) => x.sel).filter((s) => !/\bbutton\b/.test(s) && !permis.test(s));
      expect(fautes, 'user-select: none hors socle et gestes').toEqual([]);
    });

    test('champs (C8) : une regle ramene input, textarea et select a 16 px (--t-5) au toucher', () => {
      const r = decls(nom).filter((d) => d.prop === 'font-size' && /\binput\b/.test(d.sel) && /\btextarea\b/.test(d.sel) && /\bselect\b/.test(d.sel) && d.ctx.some((c) => /\(pointer:\s*coarse\)/.test(c)));
      expect(r).toHaveLength(1);
      expect(r[0].val.replace(/\s*!important/, '')).toBe('var(--t-5)');
    });

    test('mouvement (C2, C5) : pas d\'@keyframes hors boucles (chargement, pouls) ; les menus et la feuille passent par des transitions', () => {
      const noms = [...FEUILLES[nom].matchAll(/@keyframes\s+([\w-]+)/g)].map((m) => m[1]);
      for (const n of noms) expect(['tour', 'pouls', 'pulse'], `@keyframes ${n}`).toContain(n);
    });
  });
}

test('feuille de moderation (C5) : la courbe .32, .72, 0, 1 et les durees de 400 et 300 ms sont des jetons nommes de chat.css', () => {
  const racine = Object.fromEntries(decls('chat.css').filter(enRacine).map((d) => [d.prop, d.val.replace(/\s+/g, ' ')]));
  expect(racine['--ease-feuille']).toBe('cubic-bezier(.32, .72, 0, 1)');
  expect(racine['--dur-feuille-entree']).toBe('.4s');
  expect(racine['--dur-feuille-sortie']).toBe('.3s');
  // Les regles de la feuille les utilisent, par jeton.
  const util = decls('chat.css').filter((d) => /^transition/.test(d.prop) && /feuille/.test(d.sel));
  expect(util.some((d) => /var\(--ease-feuille\)/.test(d.val) && /var\(--dur-feuille-entree\)/.test(d.val))).toBe(true);
  expect(util.some((d) => /var\(--ease-feuille\)/.test(d.val) && /var\(--dur-feuille-sortie\)/.test(d.val))).toBe(true);
});

test('menus (C2) : un menu masque porte pointer-events: none et une transition de display discrete (allow-discrete) en --dur-appui, ouvert il passe par --dur-etat', () => {
  const d = decls('main.css');
  const ferme = d.filter((x) => /\.popover\[hidden\]/.test(x.sel) && x.prop === 'transition');
  const ouvert = d.filter((x) => /^\.popover\b[^\[]*$/.test(x.sel.split(',')[0].trim()) && x.prop === 'transition');
  expect(ferme.some((x) => /var\(--dur-appui\)/.test(x.val) && /allow-discrete/.test(x.val)), 'fermeture').toBe(true);
  expect(ouvert.some((x) => /var\(--dur-etat\)/.test(x.val) && /allow-discrete/.test(x.val)), 'ouverture').toBe(true);
  expect(d.some((x) => /\.popover\[hidden\]/.test(x.sel) && x.prop === 'pointer-events' && x.val === 'none')).toBe(true);
});
