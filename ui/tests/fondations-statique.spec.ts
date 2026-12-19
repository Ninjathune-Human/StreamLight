// Lot A (fondations), tests statiques 1 a 6 : analyse des deux feuilles de style (main.css, chat.css).
// Cahier : docs/superpowers/specs/2026-12-13-audit-ui-ux-design.md. Les listes d'exceptions sont ecrites en clair ici,
// elles sont celles du cahier et ne s'elargissent pas.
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

/** Analyse minimale : declarations avec leur selecteur et la chaine des regles @ qui les contiennent. */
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
const sansFontFace = (d: Decl) => !d.ctx.some((c) => c.startsWith('@font-face'));
/** Decoupe une valeur CSS sur un separateur, hors parentheses. */
function decouper(v: string, sep: RegExp): string[] {
  const parts: string[] = [];
  let prof = 0;
  let cur = '';
  for (const c of v) {
    if (c === '(') prof += 1;
    if (c === ')') prof -= 1;
    if (prof === 0 && sep.test(c)) { if (cur) parts.push(cur); cur = ''; continue; }
    cur += c;
  }
  if (cur) parts.push(cur);
  return parts;
}

for (const nom of Object.keys(FEUILLES) as (keyof typeof FEUILLES)[]) {
  test.describe(`A (${nom})`, () => {
    test('1. aucune couleur litterale hors :root (hors valeurs de mask)', () => {
      // Exception du cahier : mask et -webkit-mask, ou le noir est un masque et non une couleur.
      const MASQUES = ['mask', '-webkit-mask', 'mask-image', '-webkit-mask-image'];
      const fautes = decls(nom)
        .filter((d) => !enRacine(d) && sansFontFace(d) && !MASQUES.includes(d.prop))
        .filter((d) => /#[0-9a-f]{3,8}\b|\brgba?\(|\bhsla?\(/i.test(d.val))
        .map((d) => `${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('2. tout border-radius vaut 0, 50 %, inherit ou un jeton --r-* (ou --btn-r)', () => {
      // main.css suit la charte des formes (pilule, 50 %, --r-surface, --r-rang, --r-objet, --r-cmd, 0 et valeurs concentriques calculées) ; chat.css garde les jetons --r-1 à --r-4.
      const OK = nom === 'main.css'
        ? /^(0|50%|inherit|var\(--(r-surface|r-rang|r-objet|r-pilule|r-cmd|btn-r)\)|calc\(var\(--(r-rang|r-cmd|h-compact)\) ?(\/ 2|- [0-9]+px|\/ 2 - [0-9]+px)\))$/
        : /^(0|50%|inherit|var\(--(r-[1-4]|r-pilule|btn-r)\))$/;
      const fautes = decls(nom)
        .filter((d) => /radius$/.test(d.prop) && !d.prop.startsWith('--'))
        .filter((d) => decouper(d.val, /\s/).some((v) => !OK.test(v)))
        .map((d) => `${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('3. toute taille de texte est un jeton --t-* (hors exceptions nommees)', () => {
      // Exceptions du cahier : font-size: 0 (libelle masque) ; textes dessines dans une vignette ou sur la toile
      // (tailles en clamp() et en unites de conteneur) ; lettres de jaquette ; inherit transmet un jeton deja pose.
      const JETON = /^var\(--t-[1-7]\)$/;
      const TOILE = ['.bloc-texte', '.bloc[data-type="text"] .bloc-texte', '.texte', '.chrono'];
      const JAQUETTE = /(^|\s)\.pf-jaq\b/;
      const taille = (d: Decl): string | null => {
        if (d.prop === 'font-size') return d.val.replace(/\s*!important$/, '');
        if (d.prop !== 'font' || d.val === 'inherit') return null;
        const parts = decouper(d.val, /\s/);
        const avecLigne = parts.find((p) => decouper(p, /\//).length === 2);
        if (avecLigne) return decouper(avecLigne, /\//)[0];
        return parts.find((p) => /^(clamp\(|var\(--t-|[\d.]+(rem|px|em))/.test(p)) ?? null;
      };
      const fautes = decls(nom)
        .filter((d) => !d.prop.startsWith('--') && sansFontFace(d))
        .map((d) => ({ d, t: taille(d) }))
        .filter(({ t }) => t !== null && t !== 'inherit' && t !== '0' && !JETON.test(t))
        .filter(({ d, t }) => !(TOILE.includes(d.sel) && /^clamp\(.*(cqh|cqw)/.test(t!)) && !JAQUETTE.test(d.sel))
        .map(({ d }) => `${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('4. toute graisse vaut 400, 500 ou 650 (hors enseigne ON AIR)', () => {
      // Exception du cahier : l'enseigne ON AIR (graisse 800, largeur 125 %).
      const poids = (d: Decl): string | null => {
        if (d.prop === 'font-weight') return d.val;
        if (d.prop !== 'font' || d.val === 'inherit') return null;
        const p = decouper(d.val, /\s/)[0];
        return /^\d+$/.test(p) ? p : null;
      };
      const fautes = decls(nom)
        .filter((d) => !d.prop.startsWith('--') && sansFontFace(d))
        .map((d) => ({ d, p: poids(d) }))
        .filter(({ p }) => p !== null && !['400', '500', '650'].includes(p) && p !== 'inherit')
        .filter(({ d, p }) => !(d.sel === '.on-air' && p === '800'))
        .map(({ d }) => `${d.sel} { ${d.prop}: ${d.val} }`);
      expect(fautes).toEqual([]);
    });

    test('5. toute transition utilise --dur-* et --ease-*, jamais all ni ease-in', () => {
      const fautes: string[] = [];
      for (const d of decls(nom)) {
        const val = d.val.replace(/\s*!important/, '');
        if (!/^transition/.test(d.prop) || val === 'none') continue;
        for (const part of decouper(val, /,/)) {
          const p = part.trim();
          // Exception du cahier (lot C, C5) : la courbe et les durees de la feuille de moderation ont leurs jetons nommes (--ease-feuille, --dur-feuille-entree, --dur-feuille-sortie).
          const ok = /var\(--dur-(appui|etat|surface|feuille-entree|feuille-sortie)\)/.test(p) && /var\(--ease-(out|in-out|feuille)\)/.test(p) && !/(^|\s)all(\s|$)/.test(p) && !/\bease-in\b(?!-out)/.test(p.replace(/var\(--ease-in-out\)/g, ''));
          if (!ok) fautes.push(`${d.sel} { ${d.prop}: ${d.val} } -> ${p}`);
        }
      }
      expect(fautes).toEqual([]);
    });
  });
}

test('6. les jetons d\'echelle (rayons, texte, mouvement, hauteurs) sont identiques dans main.css et chat.css', () => {
  // Les rayons de main.css suivent la charte des formes (--r-surface, --r-rang, --r-objet) ; chat.css garde --r-1 à --r-4 : seule --r-pilule est commune.
  const ECHELLE = /^--(r-pilule|t-[1-7]|dur-(appui|etat|surface)|ease-(out|in-out)|h|h-compact)$/;
  const jetons = (nom: keyof typeof FEUILLES) => {
    const m: Record<string, string> = {};
    for (const d of decls(nom)) if (enRacine(d) && ECHELLE.test(d.prop)) m[`${d.ctx.join(' ')} ${d.prop}`.trim()] = d.val.replace(/\s+/g, ' ');
    return m;
  };
  const a = jetons('main.css');
  const b = jetons('chat.css');
  const attendus = ['--r-pilule', '--t-1', '--t-2', '--t-3', '--t-4', '--t-5', '--t-6', '--t-7', '--dur-appui', '--dur-etat', '--dur-surface', '--ease-out', '--ease-in-out', '--h', '--h-compact'];
  for (const j of attendus) expect(Object.keys(a), `main.css definit ${j}`).toContain(j);
  expect(Object.keys(a).filter((k) => k.startsWith('@media')), 'surcharges tactiles de --h et --h-compact').toHaveLength(2);
  expect(b).toEqual(a);
  for (const j of ['--r-surface', '--r-rang', '--r-objet']) expect(decls('main.css').some((d) => enRacine(d) && d.prop === j), `main.css definit ${j}`).toBe(true);
  for (const j of ['--r-1', '--r-2', '--r-3', '--r-4']) expect(decls('main.css').some((d) => enRacine(d) && d.prop === j), `main.css ne definit plus ${j}`).toBe(false);
});

test('A3. les jetons de couleur du cahier existent dans le :root de main.css', () => {
  const racine = new Set(decls('main.css').filter(enRacine).map((d) => d.prop));
  for (const j of ['--text-3', '--line-2', '--blanc', '--creux', '--capuchon', '--capuchon-2', '--capuchon-ombre', '--danger-clair', '--ombre-flottante', '--ombre-levee']) {
    expect(racine.has(j), j).toBe(true);
  }
  const chat = new Set(decls('chat.css').filter(enRacine).map((d) => d.prop));
  expect(chat.has('--serif'), 'plus de police serif dans la page de tchat').toBe(false);
});

test('A5. aucune grille 24 dans les sources de l\'interface (tout est en 20 x 20, hors illustrations et glyphes pleins)', () => {
  const sources = ['../src/main/index.html', '../src/chat/index.html', '../src/main/profils.ts', '../src/main/main.ts', '../src/chat/main.ts']
    .map((f) => ({ f, s: readFileSync(resolve(here, f), 'utf8') }));
  const fautes = sources.flatMap(({ f, s }) => (s.match(/0 0 24 24/g) ?? []).map(() => f));
  expect(fautes).toEqual([]);
  // Une seule regle pose l'epaisseur du trait des icones : aucun stroke-width par attribut dans les sources.
  for (const { f, s } of sources) expect(/stroke-width\s*=/.test(s) || /setAttribute\('stroke-width'/.test(s), `${f} : pas d'epaisseur par attribut`).toBe(false);
});
