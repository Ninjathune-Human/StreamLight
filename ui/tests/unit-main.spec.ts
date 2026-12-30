// Tests unitaires de la logique pure de la fenêtre principale (aucun navigateur).
import { initiales, nettoyerTag, tagAjoutable } from '../src/main/profils';
import { expect, test } from '@playwright/test';
import {
  MIN_SIZE,
  SNAP_PX,
  clampTransform,
  moveRect,
  resizeRect,
  snapMove,
  snapResize,
  type Handle,
} from '../src/main/geometry';
import { formatCountdown, formatDuration, minutesFromSeconds, parseMinutes, secondsFromMinutes } from '../src/main/clock';
import { initialState, reduce, currentScene, type State } from '../src/main/scenes';
import { courbe, etatFlux, type Mesure } from '../src/main/flux';
import { sceneDeTouche, vignetteDe } from '../src/main/vignette';
import { avancerVu, dbDe, etatVuInitial, type EtatVu } from '../src/main/vumetre';
import { SPLIT_CLE, SPLIT_DEFAUT, SPLIT_MAX, SPLIT_MIN, bornerSplit, ecrireSplit, lireSplit } from '../src/main/split';
import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { ApiError, CLOSE_REQUESTED_EVENT, SCENE_REQUEST_EVENT, createMockApi, errorCode, errorMessage, normalizeSubAlert, tauriApi, toError, type Scene, type TauriGlobal } from '../src/main/api';

const inside = (r: { x: number; y: number; w: number; h: number }) => {
  expect(r.w).toBeGreaterThanOrEqual(0);
  expect(r.h).toBeGreaterThanOrEqual(0);
  expect(r.x).toBeGreaterThanOrEqual(0);
  expect(r.y).toBeGreaterThanOrEqual(0);
  expect(r.x + r.w).toBeLessThanOrEqual(1 + 1e-9);
  expect(r.y + r.h).toBeLessThanOrEqual(1 + 1e-9);
};

test.describe('geometrie : regles de Transform::clamped', () => {
  test('un rectangle valide ne change pas', () => {
    expect(clampTransform({ x: 0.1, y: 0.2, w: 0.3, h: 0.4 })).toEqual({ x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
  });
  test('les tailles sont ramenees dans 0..1 puis la position pour que x+w <= 1', () => {
    expect(clampTransform({ x: 0.9, y: 0.9, w: 2, h: 0.5 })).toEqual({ x: 0, y: 0.5, w: 1, h: 0.5 });
    expect(clampTransform({ x: -3, y: 5, w: 0.2, h: -1 })).toEqual({ x: 0, y: 1, w: 0.2, h: 0 });
    expect(clampTransform({ x: 0.9, y: 0, w: 0.3, h: 0.1 })).toEqual({ x: 0.7, y: 0, w: 0.3, h: 0.1 });
  });
  test('les valeurs non finies deviennent 0 (jamais de NaN transmis au moteur)', () => {
    const r = clampTransform({ x: NaN, y: Infinity, w: NaN, h: 0.5 });
    for (const v of Object.values(r)) expect(Number.isFinite(v)).toBe(true);
    inside(r);
  });
  test('proprietes : toujours dans le cadre, idempotent', () => {
    let seed = 7;
    const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648) * 4 - 1.5;
    for (let i = 0; i < 500; i++) {
      const r = clampTransform({ x: rnd(), y: rnd(), w: rnd(), h: rnd() });
      inside(r);
      expect(clampTransform(r)).toEqual(r);
    }
  });
});

test.describe('geometrie : deplacement', () => {
  const start = { x: 0.72, y: 0.7, w: 0.26, h: 0.26 };
  test('deplace d\'un delta normalise', () => {
    const r = moveRect(start, -0.1, -0.2);
    expect(r.x).toBeCloseTo(0.62, 9);
    expect(r.y).toBeCloseTo(0.5, 9);
    expect(r.w).toBe(0.26);
  });
  test('reste dans le cadre quelle que soit la distance', () => {
    expect(moveRect(start, 5, 5)).toEqual({ x: 0.74, y: 0.74, w: 0.26, h: 0.26 });
    expect(moveRect(start, -5, -5)).toEqual({ x: 0, y: 0, w: 0.26, h: 0.26 });
  });
});

test.describe('geometrie : redimensionnement', () => {
  const start = { x: 0.4, y: 0.4, w: 0.2, h: 0.2 };
  const cases: [Handle, number, number, { x: number; y: number; w: number; h: number }][] = [
    ['e', 0.1, 0.5, { x: 0.4, y: 0.4, w: 0.3, h: 0.2 }],
    ['w', -0.1, 0.5, { x: 0.3, y: 0.4, w: 0.3, h: 0.2 }],
    ['s', 0.5, 0.1, { x: 0.4, y: 0.4, w: 0.2, h: 0.3 }],
    ['n', 0.5, -0.1, { x: 0.4, y: 0.3, w: 0.2, h: 0.3 }],
    ['se', 0.1, 0.1, { x: 0.4, y: 0.4, w: 0.3, h: 0.3 }],
    ['nw', -0.1, -0.1, { x: 0.3, y: 0.3, w: 0.3, h: 0.3 }],
    ['ne', 0.1, -0.1, { x: 0.4, y: 0.3, w: 0.3, h: 0.3 }],
    ['sw', -0.1, 0.1, { x: 0.3, y: 0.4, w: 0.3, h: 0.3 }],
  ];
  for (const [h, dx, dy, want] of cases) {
    test(`poignee ${h}`, () => {
      const r = resizeRect(start, h, dx, dy);
      expect(r.x).toBeCloseTo(want.x, 9);
      expect(r.y).toBeCloseTo(want.y, 9);
      expect(r.w).toBeCloseTo(want.w, 9);
      expect(r.h).toBeCloseTo(want.h, 9);
    });
  }
  test('ne sort jamais du cadre', () => {
    expect(resizeRect(start, 'se', 5, 5)).toEqual({ x: 0.4, y: 0.4, w: 0.6, h: 0.6 });
    const nw = resizeRect(start, 'nw', -5, -5);
    expect([nw.x, nw.y]).toEqual([0, 0]);
    expect(nw.w).toBeCloseTo(0.6, 9);
    expect(nw.h).toBeCloseTo(0.6, 9);
  });
  test('taille minimale, bord opposé fixe, sans inversion', () => {
    const r = resizeRect(start, 'e', -5, 0);
    expect(r.x).toBe(0.4);
    expect(r.w).toBeCloseTo(MIN_SIZE, 9);
    const l = resizeRect(start, 'w', 5, 0);
    expect(l.x + l.w).toBeCloseTo(0.6, 9);
    expect(l.w).toBeCloseTo(MIN_SIZE, 9);
  });
  test('proprietes : toujours dans le cadre', () => {
    let seed = 3;
    const rnd = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648) * 3 - 1.5;
    const hs: Handle[] = ['n', 'ne', 'e', 'se', 's', 'sw', 'w', 'nw'];
    for (let i = 0; i < 400; i++) {
      const r = resizeRect(start, hs[i % 8]!, rnd(), rnd());
      inside(r);
      expect(r.w).toBeGreaterThanOrEqual(MIN_SIZE - 1e-9);
      expect(r.h).toBeGreaterThanOrEqual(MIN_SIZE - 1e-9);
    }
  });
});

test.describe('geometrie : aimantation', () => {
  const tol = SNAP_PX / 800; // cadre de 800 px de large
  test('le seuil par defaut est de 8 px', () => expect(SNAP_PX).toBe(8));
  test('le centre se cale sur 0,5 dans le seuil', () => {
    const s = snapMove({ x: 0.5 - 0.1 + 0.005, y: 0.1, w: 0.2, h: 0.2 }, tol, tol);
    expect(s.rect.x + s.rect.w / 2).toBeCloseTo(0.5, 9);
    expect(s.guidesX).toEqual([0.5]);
  });
  test('un bord se cale sur le bord du cadre', () => {
    const s = snapMove({ x: 0.006, y: 0.3, w: 0.2, h: 0.2 }, tol, tol);
    expect(s.rect.x).toBe(0);
    expect(s.guidesX).toEqual([0]);
    const e = snapMove({ x: 0.794 - 0.0, y: 0.3, w: 0.2, h: 0.2 }, tol, tol);
    expect(e.rect.x + e.rect.w).toBeCloseTo(1, 9);
    expect(e.guidesX).toEqual([1]);
  });
  test('hors seuil rien ne bouge et aucun guide', () => {
    const r = { x: 0.2, y: 0.2, w: 0.2, h: 0.2 };
    const s = snapMove(r, tol, tol);
    expect(s.rect).toEqual(r);
    expect(s.guidesX).toEqual([]);
    expect(s.guidesY).toEqual([]);
  });
  test('juste au-dela du seuil : pas d\'aimantation', () => {
    const s = snapMove({ x: tol + 1e-6, y: 0.3, w: 0.2, h: 0.2 }, tol, tol);
    expect(s.rect.x).toBeCloseTo(tol + 1e-6, 9);
  });
  test('les deux axes sont independants', () => {
    const s = snapMove({ x: 0.004, y: 0.7 + 0.004, w: 0.2, h: 0.3 - 0.004 }, tol, tol);
    expect(s.rect.x).toBe(0);
    expect(s.guidesY).toEqual([1]);
    inside(s.rect);
  });
  test('le redimensionnement cale seulement les bords mobiles', () => {
    const s = snapResize({ x: 0.2, y: 0.2, w: 0.3 + 0.004, h: 0.2 }, 'e', tol, tol);
    expect(s.rect.x).toBe(0.2);
    expect(s.rect.x + s.rect.w).toBeCloseTo(0.5, 9);
    expect(s.guidesX).toEqual([0.5]);
    const n = snapResize({ x: 0.2, y: 0.003, w: 0.3, h: 0.3 }, 'e', tol, tol);
    expect(n.rect.y).toBe(0.003);
  });
  test('le redimensionnement cale sur le bord du cadre sans passer sous la taille minimale', () => {
    const s = snapResize({ x: 0.3, y: 0.3, w: 0.2, h: 0.2 }, 'w', 0.5, 0.5);
    expect(s.rect.w).toBeGreaterThanOrEqual(MIN_SIZE - 1e-9);
    inside(s.rect);
  });
});

test.describe('horloge', () => {
  test('MM:SS sous une heure, HH:MM:SS au-dela : la duree entiere, figee', () => {
    expect(formatCountdown(300)).toBe('05:00');
    expect(formatCountdown(59)).toBe('00:59');
    expect(formatCountdown(3599)).toBe('59:59');
    expect(formatCountdown(3600)).toBe('01:00:00');
    expect(formatCountdown(3725)).toBe('01:02:05');
  });
  test('les fractions de seconde sont arrondies au-dessus', () => {
    expect(formatCountdown(10.4)).toBe('00:11');
  });
  test('duree nulle, negative ou invalide : 00:00', () => {
    expect(formatCountdown(0)).toBe('00:00');
    expect(formatCountdown(-5)).toBe('00:00');
    expect(formatCountdown(Number.NaN)).toBe('00:00');
  });
  test('duree HH:MM:SS', () => {
    expect(formatDuration(0)).toBe('00:00:00');
    expect(formatDuration(3725)).toBe('01:02:05');
    expect(formatDuration(360000)).toBe('100:00:00');
    expect(formatDuration(-4)).toBe('00:00:00');
    expect(formatDuration(59.9)).toBe('00:00:59');
  });
  test('minutes : analyse, bornes, duree', () => {
    expect(parseMinutes('5')).toBe(5);
    expect(parseMinutes(' 12 ')).toBe(12);
    expect(parseMinutes('0')).toBeNull();
    expect(parseMinutes('-3')).toBeNull();
    expect(parseMinutes('abc')).toBeNull();
    expect(parseMinutes('')).toBeNull();
    expect(parseMinutes('1441')).toBeNull();
    expect(parseMinutes('1440')).toBe(1440);
    expect(parseMinutes('2,5')).toBeNull();
    expect(secondsFromMinutes(5)).toBe(300);
    expect(minutesFromSeconds(300)).toBe(5);
    expect(minutesFromSeconds(301)).toBe(6);
    expect(minutesFromSeconds(0)).toBe(5);
    expect(minutesFromSeconds(-10)).toBe(5);
  });
});

test.describe('reducteur de scenes', () => {
  const base: Scene[] = [
    { name: 'A', items: [{ kind: { type: 'Screen' }, transform: { x: 0, y: 0, w: 1, h: 1 } }] },
    { name: 'B', items: [] },
  ];
  const loaded = (): State => reduce(initialState(), { type: 'load', scenes: base });
  test('addBackground : un seul Fond par scène, tout en bas de l\'empilement, sélectionné', () => {
    let s = loaded();
    s = reduce(s, { type: 'addBackground' });
    const items = currentScene(s)!.items;
    expect(items).toHaveLength(2);
    expect(items[0]!.kind).toEqual({ type: 'Background', theme: 'nocturne', clip: 'pause' });
    expect(items[0]!.transform).toEqual({ x: 0, y: 0, w: 1, h: 1 });
    expect(items[1]!.kind.type).toBe('Screen');
    expect(s.selected).toBe(0);
    // Déjà un Fond : sans effet.
    expect(reduce(s, { type: 'addBackground' })).toBe(s);
    // Les autres scènes ne bougent pas.
    expect(s.scenes[1]).toBe(base[1]);
  });
  test('moveItem : change l\'empilement, suit la sélection, laisse le Fond au plus bas et la musique de côté', () => {
    const t = (n: string) => ({ kind: { type: 'Text' as const, text: n }, transform: { x: 0, y: 0, w: 1, h: 1 } });
    const fond = { kind: { type: 'Background' as const, theme: 'nocturne', clip: 'pause' }, transform: { x: 0, y: 0, w: 1, h: 1 } };
    const musique = { kind: { type: 'Music' as const, file: 'a.ogg' }, transform: { x: 0, y: 0, w: 1, h: 1 } };
    const scenes: Scene[] = [{ name: 'S', items: [fond, t('a'), musique, t('b'), t('c')] }];
    const noms = (s: State) => currentScene(s)!.items.map((i) => (i.kind.type === 'Text' ? i.kind.text : i.kind.type));
    let s = reduce(reduce(initialState(), { type: 'load', scenes }), { type: 'selectItem', index: 3 });
    // b (indice 3) prend la place de c (indice 4) : au-dessus de tout, la sélection le suit.
    s = reduce(s, { type: 'moveItem', index: 3, to: 4 });
    expect(noms(s)).toEqual(['Background', 'a', 'Music', 'c', 'b']);
    expect(s.selected).toBe(4);
    // Une autre ligne qui passe de part et d'autre de la sélection la décale.
    s = reduce(s, { type: 'moveItem', index: 1, to: 4 });
    expect(noms(s)).toEqual(['Background', 'Music', 'c', 'b', 'a']);
    expect(s.selected).toBe(3);
    s = reduce(s, { type: 'moveItem', index: 4, to: 1 });
    expect(noms(s)).toEqual(['Background', 'a', 'Music', 'c', 'b']);
    expect(s.selected).toBe(4);
    // Le Fond ne bouge pas, rien ne passe dessous, la musique n'est pas une ligne d'empilement.
    expect(reduce(s, { type: 'moveItem', index: 0, to: 2 })).toBe(s);
    expect(reduce(s, { type: 'moveItem', index: 3, to: 0 })).toBe(s);
    expect(reduce(s, { type: 'moveItem', index: 2, to: 4 })).toBe(s);
    // Hors limites, ou sur place : sans effet.
    expect(reduce(s, { type: 'moveItem', index: 3, to: 3 })).toBe(s);
    expect(reduce(s, { type: 'moveItem', index: 9, to: 1 })).toBe(s);
    expect(reduce(s, { type: 'moveItem', index: 3, to: 9 })).toBe(s);
    // Sans Fond, la ligne du bas peut aller à l'indice 0.
    const sans = reduce(reduce(initialState(), { type: 'load', scenes: [{ name: 'T', items: [t('x'), t('y')] }] }), { type: 'moveItem', index: 1, to: 0 });
    expect(currentScene(sans)!.items.map((i) => (i.kind.type === 'Text' ? i.kind.text : ''))).toEqual(['y', 'x']);
  });
  test('charge et choisit la premiere scene', () => {
    const s = loaded();
    expect(s.current).toBe('A');
    expect(s.selected).toBeNull();
    expect(currentScene(s)?.items).toHaveLength(1);
  });
  test('changer de scene efface la selection ; nom inconnu ignore', () => {
    let s = reduce(loaded(), { type: 'selectItem', index: 0 });
    expect(s.selected).toBe(0);
    s = reduce(s, { type: 'selectScene', name: 'B' });
    expect(s.current).toBe('B');
    expect(s.selected).toBeNull();
    expect(reduce(s, { type: 'selectScene', name: 'Z' })).toBe(s);
  });
  test('selection hors limites ignoree', () => {
    const s = loaded();
    expect(reduce(s, { type: 'selectItem', index: 4 })).toBe(s);
    expect(reduce(s, { type: 'selectItem', index: -1 })).toBe(s);
  });
  test('ajout d\'une musique : une seule par scene, selectionnee, sans boite utile ; setMusic change le fichier', () => {
    let s = reduce(loaded(), { type: 'addMusic', file: 'Attente.mp3' });
    expect(currentScene(s)?.items).toHaveLength(2);
    expect(s.selected).toBe(1);
    expect(currentScene(s)!.items[1]!.kind).toEqual({ type: 'Music', file: 'Attente.mp3' });
    // Une seconde musique est refusee : l'etat ne change pas.
    expect(reduce(s, { type: 'addMusic', file: 'Autre.ogg' })).toBe(s);
    s = reduce(s, { type: 'setMusic', index: 1, file: 'Autre.ogg' });
    expect(currentScene(s)!.items[1]!.kind).toEqual({ type: 'Music', file: 'Autre.ogg' });
    // removeMusic retire le fichier de toutes les scenes, et la selection avec lui.
    const sans = reduce(s, { type: 'removeMusic', file: 'Autre.ogg' });
    expect(sans.scenes.some((x) => x.items.some((i) => i.kind.type === 'Music'))).toBe(false);
    expect(sans.selected).toBeNull();
    // setMusic ne touche que les elements Musique ; le deplacement d'une musique est ignore.
    expect(reduce(s, { type: 'setMusic', index: 0, file: 'x.mp3' })).toBe(s);
    expect(reduce(s, { type: 'setTransform', index: 1, transform: { x: 0.2, y: 0.2, w: 0.3, h: 0.3 } })).toBe(s);
    expect(currentScene(reduce(s, { type: 'deleteItem', index: 1 }))?.items).toHaveLength(1);
  });
  test('ajout de texte et de compte a rebours : dans la scene courante, selectionnes, transform valide', () => {
    let s = reduce(loaded(), { type: 'addText' });
    expect(currentScene(s)?.items).toHaveLength(2);
    expect(s.selected).toBe(1);
    const it = currentScene(s)!.items[1]!;
    expect(it.kind).toEqual({ type: 'Text', text: 'Texte' });
    inside(it.transform);
    s = reduce(s, { type: 'addCountdown', durationSecs: 1234 });
    const c = currentScene(s)!.items[2]!;
    expect(c.kind).toEqual({ type: 'Countdown', durationSecs: 1234 });
    expect(s.selected).toBe(2);
    expect(s.scenes[1]!.items).toHaveLength(0);
  });
  test('le reducteur est pur : l\'etat precedent n\'est pas modifie', () => {
    const s = loaded();
    const snap = JSON.stringify(s);
    reduce(s, { type: 'addText' });
    reduce(s, { type: 'setTransform', index: 0, transform: { x: 0.5, y: 0.5, w: 0.1, h: 0.1 } });
    expect(JSON.stringify(s)).toBe(snap);
  });
  test('setTransform borne toujours le rectangle', () => {
    const s = reduce(loaded(), { type: 'setTransform', index: 0, transform: { x: 0.9, y: -4, w: 0.5, h: 3 } });
    expect(currentScene(s)!.items[0]!.transform).toEqual({ x: 0.5, y: 0, w: 0.5, h: 1 });
  });
  test('setText seulement sur un texte, longueur bornee', () => {
    let s = reduce(loaded(), { type: 'addText' });
    s = reduce(s, { type: 'setText', index: 1, text: 'Bonjour' });
    expect(currentScene(s)!.items[1]!.kind).toEqual({ type: 'Text', text: 'Bonjour' });
    const same = reduce(s, { type: 'setText', index: 0, text: 'x' });
    expect(same).toBe(s);
    s = reduce(s, { type: 'setText', index: 1, text: 'x'.repeat(500) });
    const k = currentScene(s)!.items[1]!.kind;
    expect(k.type === 'Text' && k.text.length).toBe(200);
  });
  test('setCountdown seulement sur un compte a rebours', () => {
    let s = reduce(loaded(), { type: 'addCountdown', durationSecs: 10 });
    s = reduce(s, { type: 'setCountdown', index: 1, durationSecs: 99 });
    expect(currentScene(s)!.items[1]!.kind).toEqual({ type: 'Countdown', durationSecs: 99 });
    expect(reduce(s, { type: 'setCountdown', index: 0, durationSecs: 1 })).toBe(s);
  });
  test('le fond ne se deplace pas ; son theme se change ; il reste au plus bas', () => {
    const fond: Scene[] = [{ name: 'A', items: [
      { kind: { type: 'Background', theme: 'nocturne', clip: 'starting' }, transform: { x: 0, y: 0, w: 1, h: 1 } },
      { kind: { type: 'Screen' }, transform: { x: 0, y: 0, w: 1, h: 1 } },
    ] }];
    let s = reduce(initialState(), { type: 'load', scenes: fond });
    expect(reduce(s, { type: 'setTransform', index: 0, transform: { x: 0.5, y: 0.5, w: 0.2, h: 0.2 } })).toBe(s);
    s = reduce(s, { type: 'setTheme', index: 0, theme: 'aurore' });
    expect(currentScene(s)!.items[0]!.kind).toEqual({ type: 'Background', theme: 'aurore', clip: 'starting' });
    expect(reduce(s, { type: 'setTheme', index: 1, theme: 'x' })).toBe(s);
    s = reduce(s, { type: 'addText' });
    expect(currentScene(s)!.items[0]!.kind.type).toBe('Background');
  });
  test('suppression : retire l\'element et efface la selection', () => {
    let s = reduce(loaded(), { type: 'addText' });
    s = reduce(s, { type: 'deleteItem', index: 1 });
    expect(currentScene(s)!.items).toHaveLength(1);
    expect(s.selected).toBeNull();
    expect(reduce(s, { type: 'deleteItem', index: 9 })).toBe(s);
  });
  test('supprimer un element avant l\'element selectionne conserve la selection sur le meme element', () => {
    let s = reduce(loaded(), { type: 'addText' });
    s = reduce(s, { type: 'addText' });
    expect(s.selected).toBe(2);
    s = reduce(s, { type: 'deleteItem', index: 0 });
    expect(s.selected).toBe(1);
  });
});

// ---------------------------------------------------------------------------------------------
// Contrat avec le backend Tauri (tâche 12b)

const here = dirname(fileURLToPath(import.meta.url));
const rustCommands = readFileSync(resolve(here, '../../src-tauri/src/commands.rs'), 'utf8');

const snakeToCamel = (s: string): string => s.replace(/_([a-z])/g, (_m, c: string) => c.toUpperCase());

/** Commandes déclarées dans commands.rs : nom -> clés d'arguments en camelCase (hors l'état `host`). */
function rustContract(): Map<string, string[]> {
  const handler = /generate_handler!\[([^\]]*)\]/.exec(rustCommands)?.[1] ?? '';
  // Tauri 2.8 refuse un argument générique dans le chemin de la macro (`nom::<R>`) : R est déduit du constructeur.
  if (handler.includes('::<')) throw new Error('generate_handler! : pas de turbofish');
  // `nom::<R>` : commande générique sur le moteur d'exécution.
  const names = handler.split(',').map((n) => n.trim().replace(/::<[^>]*>$/, '')).filter(Boolean);
  const out = new Map<string, string[]>();
  for (const name of names) {
    const sig = new RegExp(`async fn ${name}(?:<[^>]*>)?\\(([^)]*)\\)`).exec(rustCommands)?.[1];
    if (sig === undefined) throw new Error(`signature introuvable : ${name}`);
    // L'état `host` et le `AppHandle` injecté par Tauri ne sont pas des arguments de JavaScript.
    const rest = sig
      .replace(/^\s*host:\s*State<'_,\s*Arc<AppHost>>,?/, '')
      .replace(/\bapp:\s*tauri::AppHandle<R>,?/, '');
    const keys = [...rest.matchAll(/(\w+)\s*:\s*[A-Za-z]/g)].map((m) => snakeToCamel(m[1]!));
    out.set(name, keys);
  }
  return out;
}

/** Faux `window.__TAURI__.core.invoke` : journal des appels et réponses programmables. */
function fakeTauri(reply: (cmd: string, args?: Record<string, unknown>) => unknown = () => null) {
  const log: { cmd: string; args?: Record<string, unknown> }[] = [];
  const tauri: TauriGlobal = {
    core: {
      invoke: ((cmd: string, args?: Record<string, unknown>) => {
        log.push({ cmd, args });
        try {
          return Promise.resolve(reply(cmd, args));
        } catch (e) {
          return Promise.reject(e);
        }
      }) as TauriGlobal['core']['invoke'],
    },
  };
  return { tauri, log };
}

async function callEverything(api: ReturnType<typeof tauriApi>): Promise<void> {
  const scene: Scene = { name: 'Jeu', items: [] };
  await api.listScenes();
  await api.applyScene('Jeu');
  await api.saveScene(scene);
  await api.getVolume('Mic');
  await api.setVolume('Desktop', 0.5);
  await api.startStream();
  await api.stopStream();
  await api.getStats();
  await api.getStatus();
  await api.loginStart();
  await api.loginPoll();
  await api.chatPairing();
  await api.getConfig();
  await api.setConfig('abc', 'canal');
  await api.updateConfig('abc', 'canal');
  await api.setResultFrame({ x: 10, y: 20, width: 640, height: 360, visible: true });
  await api.listWebcams();
  await api.setWebcam('Elgato Facecam');
  await api.listMicrophones();
  await api.setMicrophone('Microphone (NVIDIA Broadcast)');
  await api.listVoiceOutputs();
  await api.setVoiceOutput('JBL QUANTUM600 CHAT');
  await api.setMuted('Mic', true);
  await api.getLevels();
  await api.listThemes();
  await api.listMusic();
  await api.addMusic(['C:\\a.mp3']);
  await api.removeMusic('a.mp3', 'jeu');
  await api.getChatLayer();
  await api.setChatLayer({ shown: true, x: 0.1, y: 0.2, w: 0.3, h: 0.4 });
  await api.getSubAlert();
  await api.setSubAlert(false);
  await api.testSubAlert();
  await api.getPauseMute();
  await api.setPauseMute(true);
  await api.openPreviewWindow();
  await api.closePreviewWindow();
  await api.quitAfterStop();
  await api.importBackground('C:\\Fonds\\arcade.zip');
  await api.getUpdate();
  await api.checkUpdate();
  await api.installUpdate();
  await api.sceneShortcut('jeu');
  await api.setSceneIcon('jeu', 'AAAA');
  await api.openShortcutsFolder();
  await api.setOutputFormat('21:9');
  await api.setWebcamImage(1, 2, 3, 4);
  await api.deleteScene('x');
  await api.takeSceneRequest();
  const categorie = { id: '1', name: 'ARC Raiders', boxArtUrl: '' };
  await api.listProfiles();
  await api.createProfile();
  await api.selectProfile('p1');
  await api.renameProfile('p1', 'Raids');
  await api.duplicateProfile('p1');
  await api.deleteProfile('p1');
  await api.setProfileTitle('Titre');
  await api.setProfileCategory(categorie);
  await api.setProfileTags(['FPS']);
  await api.sendProfile();
  await api.searchCategories('arc');
  await api.getBoxArt('https://static-cdn.jtvnw.net/ttv-boxart/1-52x72.jpg');
}

test.describe('tauriApi : noms de commandes et clés d\'arguments', () => {
  test('chaque commande appelée existe dans commands.rs, avec exactement les clés camelCase de ses paramètres', async () => {
    const contract = rustContract();
    expect(contract.size).toBe(61);
    const { tauri, log } = fakeTauri();
    await callEverything(tauriApi(tauri));
    expect(log.map((l) => l.cmd).sort()).toEqual([...contract.keys()].sort());
    for (const { cmd, args } of log) {
      expect(Object.keys(args ?? {}).sort(), cmd).toEqual([...(contract.get(cmd) ?? [])].sort());
    }
  });

  test('onCloseRequested écoute l\'événement émis par src-tauri/src/lib.rs', async () => {
    const lib = readFileSync(resolve(here, '../../src-tauri/src/lib.rs'), 'utf8');
    expect(lib).toContain(`CLOSE_REQUESTED_EVENT: &str = "${CLOSE_REQUESTED_EVENT}"`);
    const listeners: { name: string; cb: (e: unknown) => void }[] = [];
    const { tauri } = fakeTauri();
    tauri.event = {
      listen: (name, cb) => {
        listeners.push({ name, cb });
        return Promise.resolve(() => undefined);
      },
    };
    let n = 0;
    tauriApi(tauri).onCloseRequested(() => (n += 1));
    await Promise.resolve();
    expect(listeners.map((l) => l.name)).toEqual([CLOSE_REQUESTED_EVENT]);
    listeners[0]!.cb({ payload: null });
    expect(n).toBe(1);
  });

  test('onSceneRequest écoute l\'événement émis par src-tauri/src/lib.rs', async () => {
    const lib = readFileSync(resolve(here, '../../src-tauri/src/lib.rs'), 'utf8');
    expect(lib).toContain(`SCENE_REQUEST_EVENT: &str = "${SCENE_REQUEST_EVENT}"`);
    const listeners: { name: string; cb: (e: unknown) => void }[] = [];
    const { tauri } = fakeTauri();
    tauri.event = {
      listen: (name, cb) => {
        listeners.push({ name, cb });
        return Promise.resolve(() => undefined);
      },
    };
    let n = 0;
    tauriApi(tauri).onSceneRequest(() => (n += 1));
    await Promise.resolve();
    expect(listeners.map((l) => l.name)).toEqual([SCENE_REQUEST_EVENT]);
    listeners[0]!.cb({ payload: null });
    expect(n).toBe(1);
    // Sans API d'événements : rien ne se lève, le rattrapage au démarrage reste possible.
    expect(() => tauriApi(fakeTauri().tauri).onSceneRequest(() => undefined)).not.toThrow();
  });

  test('startSceneDrag appelle le plugin de glisser natif avec le fichier du raccourci et l\'icône ; sans plugin, une erreur lisible', async () => {
    const seen: unknown[] = [];
    const { tauri } = fakeTauri();
    tauri.drag = { startDrag: async (o) => { seen.push(o); } };
    await tauriApi(tauri).startSceneDrag('C:\\r\\Jeu.url', 'data:image/png;base64,AAAA');
    expect(seen).toEqual([{ item: ['C:\\r\\Jeu.url'], icon: 'data:image/png;base64,AAAA', mode: 'copy' }]);
    await expect(tauriApi(fakeTauri().tauri).startSceneDrag('x', 'y')).rejects.toMatchObject({ code: 'glisser' });
    tauri.drag = { startDrag: async () => { throw 'refusé'; } };
    await expect(tauriApi(tauri).startSceneDrag('x', 'y')).rejects.toBeInstanceOf(Error);
  });

  test('pickBackgroundFile : chemin choisi, annulation, filtre des extensions, dialogue absent', async () => {
    const seen: unknown[] = [];
    let answer: string | string[] | null = 'C:\\Fonds\\arcade.zip';
    const { tauri } = fakeTauri();
    tauri.dialog = { open: async (o) => { seen.push(o); return answer; } };
    const api = tauriApi(tauri);
    expect(await api.pickBackgroundFile()).toBe('C:\\Fonds\\arcade.zip');
    answer = null;
    expect(await api.pickBackgroundFile()).toBeNull();
    const opts = seen[0] as { multiple: boolean; directory: boolean; filters: { extensions: string[] }[] };
    expect(opts.multiple).toBe(false);
    expect(opts.directory).toBe(false);
    expect(opts.filters[0]!.extensions).toEqual(['zip', 'mp4', 'webm', 'mov', 'mkv', 'png', 'jpg', 'jpeg', 'gif']);
    await expect(tauriApi(fakeTauri().tauri).pickBackgroundFile()).rejects.toThrow();
  });

  test('pickMusicFiles : plusieurs fichiers, dossier Musique à défaut du dernier dossier, annulation', async () => {
    const seen: { multiple: boolean; defaultPath?: string; filters: { extensions: string[] }[] }[] = [];
    let answer: string[] | null = ['D:\\Sons\\a.mp3', 'D:\\Sons\\b.wav'];
    const { tauri } = fakeTauri();
    tauri.dialog = { open: async (o) => { seen.push(o); return answer; } };
    tauri.path = { audioDir: async () => 'C:\\Musique' };
    const api = tauriApi(tauri);
    expect(await api.pickMusicFiles(null)).toEqual(answer);
    answer = null;
    expect(await api.pickMusicFiles('D:\\Sons')).toEqual([]);
    expect(seen.map((o) => o.defaultPath)).toEqual(['C:\\Musique', 'D:\\Sons']);
    expect(seen[0]!.multiple).toBe(true);
    expect(seen[0]!.filters[0]!.extensions).toEqual(['wav', 'mp3', 'ogg', 'flac', 'm4a']);
  });

  test('sans API d\'événements, onCloseRequested ne lève rien', async () => {
    const { tauri } = fakeTauri();
    expect(() => tauriApi(tauri).onCloseRequested(() => undefined)).not.toThrow();
  });

  test('la capacité autorise l\'écoute des événements, le glisser natif et rien d\'autre que le lien Twitch', async () => {
    const cap = JSON.parse(readFileSync(resolve(here, '../../src-tauri/capabilities/main.json'), 'utf8')) as {
      permissions: (string | { identifier: string })[];
    };
    const ids = cap.permissions.map((p) => (typeof p === 'string' ? p : p.identifier)).sort();
    expect(ids).toEqual(['core:event:allow-listen', 'core:event:allow-unlisten', 'core:path:allow-resolve-directory', 'dialog:allow-open', 'drag:default', 'opener:allow-open-url']);
  });

  test('les valeurs passent telles quelles (scène, canal, volume, configuration)', async () => {
    const { tauri, log } = fakeTauri();
    const api = tauriApi(tauri);
    const scene: Scene = { name: 'Fin', items: [{ kind: { type: 'Text', text: 'Merci' }, transform: { x: 0, y: 0, w: 1, h: 1 } }] };
    await api.saveScene(scene);
    await api.setVolume('Mic', 0.25);
    await api.setConfig('abc123', 'MonCanal');
    expect(log).toEqual([
      { cmd: 'save_scene', args: { scene } },
      { cmd: 'set_volume', args: { channel: 'Mic', v: 0.25 } },
      { cmd: 'set_config', args: { clientId: 'abc123', channelLogin: 'MonCanal' } },
    ]);
  });

  test('un rejet { code, message } devient une ApiError avec le message français et le code', async () => {
    const { tauri } = fakeTauri(() => {
      throw { code: 'webcam_absente', message: 'Aucune webcam n\'est disponible.' };
    });
    const err = await tauriApi(tauri).applyScene('Webcam').catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect((err as ApiError).message).toBe('Aucune webcam n\'est disponible.');
    expect((err as ApiError).code).toBe('webcam_absente');
    expect(errorMessage(err)).toBe('Aucune webcam n\'est disponible.');
    expect(errorCode(err)).toBe('webcam_absente');
  });

  test('un rejet en texte, en objet inattendu ou une exception synchrone donne un message lisible', async () => {
    const texte = await tauriApi(fakeTauri(() => { throw 'commande refusée'; }).tauri).getStatus().catch((e: unknown) => e);
    expect((texte as Error).message).toBe('commande refusée');
    const objet = await tauriApi(fakeTauri(() => { throw { foo: 1 }; }).tauri).getStatus().catch((e: unknown) => e);
    expect((objet as Error).message).toBe('Une erreur est survenue');
    expect((objet as Error).message).not.toContain('object');
    const sync = await tauriApi({ core: { invoke: () => { throw new Error('invoke absent'); } } }).getStatus().catch((e: unknown) => e);
    expect((sync as Error).message).toBe('invoke absent');
  });

  test('errorMessage et errorCode : valeurs de tout type', () => {
    expect(errorMessage(new Error('x'))).toBe('x');
    expect(errorMessage(new Error(''))).toBe('Une erreur est survenue');
    expect(errorMessage(null)).toBe('Une erreur est survenue');
    expect(errorMessage(undefined)).toBe('Une erreur est survenue');
    expect(errorMessage(42)).toBe('Une erreur est survenue');
    expect(errorMessage({ message: 7 })).toBe('Une erreur est survenue');
    expect(errorMessage({ message: '' })).toBe('Une erreur est survenue');
    expect(errorCode({ code: 'a' })).toBe('a');
    expect(errorCode({ code: 3 })).toBe('');
    expect(errorCode('texte')).toBe('');
    const e = new Error('natif');
    expect(toError(e)).toBe(e);
    expect(toError({ code: 'c', message: 'm' })).toMatchObject({ message: 'm', code: 'c' });
  });
});

test.describe('contrat : la fenêtre et le backend parlent des mêmes données', () => {
  test('les scènes par défaut du mock sont celles de la fixture JSON de crates/app (celles de default_scenes)', async () => {
    const fixture = JSON.parse(readFileSync(resolve(here, '../../crates/app/tests/fixtures/scenes.json'), 'utf8')) as Scene[];
    const scenes = await createMockApi().listScenes();
    expect(scenes).toEqual(fixture);
  });

  test('le mock rend les formes de get_config, chat_pairing et get_status du backend', async () => {
    const api = createMockApi({ configured: false, warning: 'Attention.' });
    expect(await api.getConfig()).toEqual({ clientId: '', channelLogin: '', configured: false });
    expect((await api.getStatus()).warning).toBe('Attention.');
    const p = await api.chatPairing();
    expect(Object.keys(p).sort()).toEqual(['qrSvg', 'url']);
    await api.setConfig(' abc ', ' MonCanal ');
    expect(await api.getConfig()).toEqual({ clientId: 'abc', channelLogin: 'moncanal', configured: true });
    expect((await createMockApi().getStatus()).warning).toBeUndefined();
    await expect(createMockApi().setConfig('', 'x')).rejects.toMatchObject({ code: 'configuration_invalide' });
  });
});

test.describe('séparateur Plan / Résultat : position bornée et mémorisée', () => {
  test('constantes : 0,36 par défaut, entre 0,24 et 0,7', () => {
    expect([SPLIT_DEFAUT, SPLIT_MIN, SPLIT_MAX]).toEqual([0.36, 0.24, 0.7]);
    expect(SPLIT_CLE).toBe('streamlight.split');
  });
  test('bornerSplit : une valeur invalide ou non numérique redonne 0,36', () => {
    for (const v of ['abc', NaN, null, undefined, Infinity, -Infinity, {}, [], true, '']) expect(bornerSplit(v)).toBe(0.36);
  });
  test('bornerSplit : ramené entre 0,24 et 0,7, valeur valide inchangée', () => {
    expect(bornerSplit(0.1)).toBe(0.24);
    expect(bornerSplit(0.9)).toBe(0.7);
    expect(bornerSplit(-3)).toBe(0.24);
    expect(bornerSplit(0.5)).toBe(0.5);
    expect(bornerSplit(0.24)).toBe(0.24);
    expect(bornerSplit(0.7)).toBe(0.7);
  });
  test('lireSplit : stockage absent, vide, illisible ou qui lève redonne 0,36', () => {
    expect(lireSplit(null)).toBe(0.36);
    expect(lireSplit({ getItem: () => null })).toBe(0.36);
    expect(lireSplit({ getItem: () => '' })).toBe(0.36);
    expect(lireSplit({ getItem: () => 'NaN' })).toBe(0.36);
    expect(lireSplit({ getItem: () => 'texte' })).toBe(0.36);
    expect(lireSplit({ getItem: () => { throw new Error('indisponible'); } })).toBe(0.36);
  });
  test('lireSplit : valeur enregistrée relue et bornée', () => {
    expect(lireSplit({ getItem: (k) => (k === 'streamlight.split' ? '0.5' : null) })).toBe(0.5);
    expect(lireSplit({ getItem: () => '0.95' })).toBe(0.7);
    expect(lireSplit({ getItem: () => '0.01' })).toBe(0.24);
  });
  test('ecrireSplit : écrit la valeur bornée, avale toute exception', () => {
    const vu: [string, string][] = [];
    ecrireSplit({ setItem: (k, v) => void vu.push([k, v]) }, 0.45);
    ecrireSplit({ setItem: (k, v) => void vu.push([k, v]) }, 5);
    expect(vu).toEqual([['streamlight.split', '0.45'], ['streamlight.split', '0.7']]);
    expect(() => ecrireSplit(null, 0.4)).not.toThrow();
    expect(() => ecrireSplit({ setItem: () => { throw new Error('quota'); } }, 0.4)).not.toThrow();
  });
});

test.describe('état du flux : hors antenne, stable, pertes, débit nul', () => {
  const m = (t: number, debitKbps: number, perdues = 0): Mesure => ({ t: t * 1000, debitKbps, perdues });
  const serie = (n: number, debit: number, perdues = 0): Mesure[] => Array.from({ length: n }, (_, i) => m(i, debit, perdues));

  test('hors direct : toujours « hors-antenne », quelles que soient les mesures', () => {
    expect(etatFlux(false, [])).toBe('hors-antenne');
    expect(etatFlux(false, serie(10, 0))).toBe('hors-antenne');
    expect(etatFlux(false, serie(10, 6000, 4))).toBe('hors-antenne');
  });
  test('en direct sans mesure, ou avec une seule : stable (rien ne permet de conclure)', () => {
    expect(etatFlux(true, [])).toBe('stable');
    expect(etatFlux(true, [m(0, 0)])).toBe('stable');
    expect(etatFlux(true, [m(0, 6000)])).toBe('stable');
  });
  test('débit à 0 sur toutes les mesures des 5 dernières secondes : débit nul', () => {
    expect(etatFlux(true, serie(6, 0))).toBe('debit-nul');
    expect(etatFlux(true, [...serie(10, 6000), ...Array.from({ length: 6 }, (_, i) => m(10 + i, 0))])).toBe('debit-nul');
  });
  test('un seul débit non nul dans les 5 dernières secondes suffit à ne pas annoncer un débit nul', () => {
    expect(etatFlux(true, [...serie(5, 0), m(5, 120)])).toBe('stable');
    expect(etatFlux(true, [m(0, 0), m(1, 0), m(2, 0), m(3, 0), m(4, 800), m(5, 0)])).toBe('stable');
  });
  test('au démarrage, deux mesures à 0 en moins de 4 secondes ne déclenchent pas le débit nul', () => {
    expect(etatFlux(true, [m(0, 0), m(1, 0)])).toBe('stable');
    expect(etatFlux(true, [m(0, 0), m(1, 0), m(2, 0), m(3, 0)])).toBe('stable');
    expect(etatFlux(true, [m(0, 0), m(1, 0), m(2, 0), m(3, 0), m(4, 0)])).toBe('debit-nul');
  });
  test('images perdues en hausse sur les 10 dernières secondes : pertes', () => {
    const base = Array.from({ length: 12 }, (_, i) => m(i, 6000, i < 6 ? 3 : 5));
    expect(etatFlux(true, base)).toBe('pertes');
    expect(etatFlux(true, serie(12, 6000, 3))).toBe('stable');
  });
  test('une hausse plus ancienne que 10 secondes n\'est plus signalée', () => {
    const l = [m(0, 6000, 0), m(1, 6000, 9), ...Array.from({ length: 14 }, (_, i) => m(2 + i, 6000, 9))];
    expect(etatFlux(true, l)).toBe('stable');
  });
  test('un compteur qui repart de zéro (redémarrage du moteur) n\'est pas une perte', () => {
    expect(etatFlux(true, [m(0, 6000, 50), m(1, 6000, 0), m(2, 6000, 0)])).toBe('stable');
  });
  test('le débit nul l\'emporte sur les pertes', () => {
    const l = Array.from({ length: 8 }, (_, i) => m(i, 0, i));
    expect(etatFlux(true, l)).toBe('debit-nul');
  });
  test('valeurs non finies : jamais d\'exception, état défini', () => {
    const l: Mesure[] = [m(0, NaN, NaN), m(1, Infinity, -1), m(2, 6000, 0)];
    expect(['stable', 'pertes', 'debit-nul']).toContain(etatFlux(true, l));
    expect(() => etatFlux(true, [{ t: NaN, debitKbps: NaN, perdues: NaN }, { t: NaN, debitKbps: 0, perdues: 0 }])).not.toThrow();
  });
});

test.describe('courbe du débit : points d\'une polyligne SVG', () => {
  const m = (t: number, debitKbps: number): Mesure => ({ t, debitKbps, perdues: 0 });
  const pts = (c: string) => c.split(' ').map((p) => p.split(',').map(Number) as [number, number]);

  test('moins de deux mesures : chaîne vide', () => {
    expect(courbe([], 120, 28)).toBe('');
    expect(courbe([m(0, 6000)], 120, 28)).toBe('');
  });
  test('deux mesures : deux points, de 0 à la largeur', () => {
    const p = pts(courbe([m(0, 1000), m(1, 5000)], 120, 28));
    expect(p).toHaveLength(2);
    expect(p[0]![0]).toBe(0);
    expect(p[1]![0]).toBe(120);
    expect(p[1]![1]).toBeLessThan(p[0]![1]);
  });
  test('débit constant : ligne horizontale à mi-hauteur', () => {
    const p = pts(courbe(Array.from({ length: 10 }, (_, i) => m(i, 6000)), 120, 28));
    expect(p).toHaveLength(10);
    for (const [, y] of p) expect(y).toBe(14);
  });
  test('80 mesures : seules les 60 dernières sont tracées', () => {
    const l = Array.from({ length: 80 }, (_, i) => m(i, i < 20 ? 1 : 1000 + i));
    const p = pts(courbe(l, 118, 28));
    expect(p).toHaveLength(60);
    expect(p[0]![0]).toBe(0);
    expect(p[59]![0]).toBe(118);
  });
  test('tous les points restent dans le cadre, valeurs non finies ramenées à 0', () => {
    const p = pts(courbe([m(0, NaN), m(1, 4000), m(2, -50), m(3, Infinity), m(4, 2000)], 120, 28));
    expect(p).toHaveLength(5);
    for (const [x, y] of p) {
      expect(Number.isFinite(x) && Number.isFinite(y)).toBe(true);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(120);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(28);
    }
  });
});

test.describe('vignette de scène : affiche du Fond et schéma des éléments', () => {
  const plein = { x: 0, y: 0, w: 1, h: 1 };
  const scene = (items: Scene['items']): Scene => ({ name: 'S', items });

  test('scène avec Fond : affiche du thème et de la boucle, blocs des autres éléments dans l\'ordre d\'empilement', () => {
    const v = vignetteDe(
      scene([
        { kind: { type: 'Background', theme: 'nocturne', clip: 'starting' }, transform: plein },
        { kind: { type: 'Text', text: 'Titre' }, transform: { x: 0.1, y: 0.2, w: 0.5, h: 0.1 } },
        { kind: { type: 'Countdown', durationSecs: 300 }, transform: { x: 0.3, y: 0.4, w: 0.4, h: 0.2 } },
      ]),
    );
    expect(v.affiche).toEqual({ theme: 'nocturne', clip: 'starting' });
    expect(v.blocs).toEqual([
      { type: 'text', x: 0.1, y: 0.2, w: 0.5, h: 0.1, texte: 'Titre' },
      { type: 'countdown', x: 0.3, y: 0.4, w: 0.4, h: 0.2, texte: '05:00' },
    ]);
  });
  test('scène sans Fond : aucune affiche, tous les éléments en blocs (écran, webcam)', () => {
    const v = vignetteDe(
      scene([
        { kind: { type: 'Screen' }, transform: plein },
        { kind: { type: 'Webcam' }, transform: { x: 0.72, y: 0.7, w: 0.26, h: 0.26 }, mirror: true },
      ]),
    );
    expect(v.affiche).toBeNull();
    expect(v.blocs.map((b) => b.type)).toEqual(['screen', 'webcam']);
    expect(v.blocs[1]).toEqual({ type: 'webcam', x: 0.72, y: 0.7, w: 0.26, h: 0.26 });
  });
  test('texte et compte à rebours portent leur texte (durée formatée) ; écran et webcam n\'en ont pas', () => {
    const v = vignetteDe(
      scene([
        { kind: { type: 'Text', text: 'Le direct commence bientôt' }, transform: { x: 0.1, y: 0.1, w: 0.8, h: 0.16 } },
        { kind: { type: 'Countdown', durationSecs: 300 }, transform: { x: 0.3, y: 0.4, w: 0.4, h: 0.16 } },
        { kind: { type: 'Countdown', durationSecs: 65 }, transform: { x: 0.3, y: 0.6, w: 0.4, h: 0.16 } },
        { kind: { type: 'Screen' }, transform: plein },
        { kind: { type: 'Webcam' }, transform: plein },
      ]),
    );
    expect(v.blocs.map((b) => b.texte)).toEqual(['Le direct commence bientôt', '05:00', '01:05', undefined, undefined]);
  });
  test('scène vide : ni affiche ni bloc', () => {
    expect(vignetteDe(scene([]))).toEqual({ affiche: null, blocs: [], musique: false });
  });
  test('une Musique n\'ajoute aucun bloc : elle allume seulement le repère de musique de la vignette', () => {
    const avec = vignetteDe(scene([{ kind: { type: 'Screen' }, transform: plein }, { kind: { type: 'Music', file: 'Attente.mp3' }, transform: plein }]));
    expect(avec.blocs.map((b) => b.type)).toEqual(['screen']);
    expect(avec.musique).toBe(true);
    expect(vignetteDe(scene([{ kind: { type: 'Screen' }, transform: plein }])).musique).toBe(false);
  });
  test('valeurs hors de 0 à 1 ou non finies : ramenées dans le cadre, jamais de NaN', () => {
    const v = vignetteDe(scene([{ kind: { type: 'Screen' }, transform: { x: NaN, y: -2, w: 3, h: Infinity } }]));
    for (const b of v.blocs) {
      for (const k of ['x', 'y', 'w', 'h'] as const) {
        expect(Number.isFinite(b[k])).toBe(true);
        expect(b[k]).toBeGreaterThanOrEqual(0);
        expect(b[k]).toBeLessThanOrEqual(1);
      }
      expect(b.x + b.w).toBeLessThanOrEqual(1 + 1e-9);
      expect(b.y + b.h).toBeLessThanOrEqual(1 + 1e-9);
    }
  });
  test('la scène d\'origine n\'est pas modifiée', () => {
    const sc = scene([{ kind: { type: 'Background', theme: 'nocturne', clip: 'pause' }, transform: plein }, { kind: { type: 'Screen' }, transform: plein }]);
    const avant = JSON.stringify(sc);
    vignetteDe(sc);
    expect(JSON.stringify(sc)).toBe(avant);
  });
});

test.describe('touches 1 à 9 : choix d\'une scène', () => {
  test('1 à 9 donnent l\'indice 0 à 8 tant qu\'il y a assez de scènes', () => {
    for (let i = 1; i <= 9; i += 1) expect(sceneDeTouche(String(i), 12)).toBe(i - 1);
  });
  test('au-delà du nombre de scènes : null', () => {
    expect(sceneDeTouche('6', 6)).toBe(5);
    expect(sceneDeTouche('7', 6)).toBeNull();
    expect(sceneDeTouche('9', 6)).toBeNull();
    expect(sceneDeTouche('1', 0)).toBeNull();
  });
  test('toute autre touche : null (0, lettres, touches nommées, texte de plusieurs caractères, nombres décimaux)', () => {
    for (const k of ['0', 'a', 'F1', 'Enter', '', '10', '1.5', ' 1', '١', 'Digit1']) expect(sceneDeTouche(k, 12)).toBeNull();
  });
});

test.describe('vumètre : balistique (montée immédiate, descente lente, crête tenue) et valeur en dB', () => {
  const depuis = (niveau: number, crete: number, creteT: number, t: number): EtatVu => ({ niveau, crete, creteT, t });

  test('état initial : tout à zéro', () => {
    expect(etatVuInitial()).toEqual({ niveau: 0, crete: 0, creteT: 0, t: 0 });
  });
  test('montée immédiate : le niveau suit la mesure sans attendre, la crête aussi', () => {
    const e = avancerVu(etatVuInitial(), 0.8, 1000);
    expect(e.niveau).toBe(0.8);
    expect(e.crete).toBe(0.8);
    expect(e.creteT).toBe(1000);
    expect(avancerVu(e, 0.9, 1010).niveau).toBe(0.9);
  });
  test('descente : 0,67 par seconde, donc environ 0,067 après 100 ms', () => {
    const e = avancerVu(avancerVu(etatVuInitial(), 1, 1000), 0, 1100);
    expect(e.niveau).toBeCloseTo(1 - 0.067, 3);
  });
  test('descente jusqu\'à zéro sans passer sous zéro', () => {
    const e = avancerVu(avancerVu(etatVuInitial(), 1, 1000), 0, 5000);
    expect(e.niveau).toBe(0);
  });
  test('une mesure plus haute que le niveau retombé remonte aussitôt', () => {
    const e = avancerVu(avancerVu(avancerVu(etatVuInitial(), 1, 0), 0, 500), 0.9, 510);
    expect(e.niveau).toBe(0.9);
  });
  test('crête tenue 900 ms : encore là à 800 ms, relâchée à 1000 ms', () => {
    const haut = avancerVu(etatVuInitial(), 1, 1000);
    expect(avancerVu(haut, 0, 1800).crete).toBe(1);
    const apres = avancerVu(haut, 0, 2000);
    expect(apres.crete).toBeLessThan(1);
    // Descente de 0,25 par seconde, comptée à partir de la fin du maintien (900 ms) : 100 ms plus tard.
    expect(apres.crete).toBeCloseTo(1 - 0.025, 3);
  });
  test('la crête redescend jusqu\'au niveau courant, jamais en dessous', () => {
    let e = avancerVu(etatVuInitial(), 1, 0);
    e = avancerVu(e, 0.4, 100);
    for (let t = 200; t <= 6000; t += 100) e = avancerVu(e, 0.4, t);
    expect(e.crete).toBeCloseTo(0.4, 6);
    expect(e.crete).toBeGreaterThanOrEqual(e.niveau);
  });
  test('une nouvelle crête plus haute relance le maintien', () => {
    let e = avancerVu(etatVuInitial(), 0.5, 0);
    e = avancerVu(e, 0.7, 500);
    expect(e.creteT).toBe(500);
    expect(avancerVu(e, 0, 1300).crete).toBe(0.7);
  });
  test('mesure non finie, trop haute ou négative : ramenée dans 0 à 1', () => {
    expect(avancerVu(etatVuInitial(), NaN, 10).niveau).toBe(0);
    expect(avancerVu(etatVuInitial(), Infinity, 10).niveau).toBe(0);
    expect(avancerVu(etatVuInitial(), 3, 10).niveau).toBe(1);
    expect(avancerVu(etatVuInitial(), -1, 10).niveau).toBe(0);
  });
  test('horloge qui recule ou temps nul : aucun changement de niveau vers le bas', () => {
    const e = depuis(0.5, 0.5, 100, 1000);
    expect(avancerVu(e, 0, 900).niveau).toBe(0.5);
    expect(avancerVu(e, 0, 1000).niveau).toBe(0.5);
  });
  test('dbDe : « silence » à zéro, sinon -60 + 60 v arrondi', () => {
    expect(dbDe(0)).toBe('silence');
    expect(dbDe(-1)).toBe('silence');
    expect(dbDe(NaN)).toBe('silence');
    expect(dbDe(1)).toBe('0 dB');
    expect(dbDe(0.5)).toBe('-30 dB');
    expect(dbDe(0.8)).toBe('-12 dB');
    expect(dbDe(0.001)).toBe('-60 dB');
    expect(dbDe(7)).toBe('0 dB');
  });
});

test.describe('profils : règles pures de l\'interface', () => {
  test('nettoyerTag garde lettres et chiffres (accents compris) ; tagAjoutable ignore vide, doublon (casse) et coupe à 25', async () => {
    expect(nettoyerTag('Fran#çais !')).toBe('Français');
    expect(nettoyerTag('a b,c')).toBe('abc');
    expect(tagAjoutable('  ', [])).toBeNull();
    expect(tagAjoutable('fps', ['FPS'])).toBeNull();
    expect(tagAjoutable('Coop', ['FPS'])).toBe('Coop');
    expect(tagAjoutable('a'.repeat(40), [])).toBe('a'.repeat(25));
  });
  test('initiales : deux premiers mots utiles, petits mots écartés', async () => {
    expect(initiales('World of Tanks')).toBe('WT');
    expect(initiales('ARC Raiders')).toBe('AR');
    expect(initiales('Warframe')).toBe('WA');
    expect(initiales('???')).toBe('?');
  });
});

test('alerte de sub : la réponse du coeur est lue avec des valeurs sûres, la reconnexion requise est fausse par défaut', () => {
  expect(normalizeSubAlert(null)).toEqual({ enabled: true, available: true, reconnectRequired: false });
  expect(normalizeSubAlert({})).toEqual({ enabled: true, available: true, reconnectRequired: false });
  expect(normalizeSubAlert({ enabled: false, available: false, reconnectRequired: true })).toEqual({ enabled: false, available: false, reconnectRequired: true });
  // Seule une vraie valeur « vrai » demande la reconnexion.
  expect(normalizeSubAlert({ reconnectRequired: 'oui' as unknown as boolean }).reconnectRequired).toBe(false);
});
