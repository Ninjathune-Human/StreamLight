// Réducteur pur de l'état des scènes : aucune écriture dans l'état reçu, aucun accès au DOM.
import type { Scene, SceneItem, Transform } from './api';
import { clampTransform } from './geometry';

export interface State {
  scenes: Scene[];
  /** Nom de la scène à l'antenne ('' tant que rien n'est chargé). */
  current: string;
  /** Indice de l'élément sélectionné dans la scène courante. */
  selected: number | null;
}

export type Action =
  | { type: 'load'; scenes: Scene[] }
  | { type: 'selectScene'; name: string }
  | { type: 'selectItem'; index: number | null }
  | { type: 'setTransform'; index: number; transform: Transform }
  | { type: 'addText'; text?: string }
  | { type: 'addCountdown'; durationSecs: number }
  | { type: 'addMusic'; file: string }
  | { type: 'setMusic'; index: number; file: string }
  | { type: 'setTransition'; transition: string | null }
  | { type: 'setText'; index: number; text: string }
  | { type: 'setMirror'; index: number; mirror: boolean }
  | { type: 'setCountdown'; index: number; durationSecs: number }
  | { type: 'setTheme'; index: number; theme: string }
  | { type: 'deleteItem'; index: number };

export const MAX_TEXT = 200;
export const DEFAULT_TEXT = 'Texte';
const TEXT_FRAME: Transform = { x: 0.1, y: 0.4, w: 0.8, h: 0.2 };
const COUNTDOWN_FRAME: Transform = { x: 0.25, y: 0.4, w: 0.5, h: 0.2 };

export const initialState = (): State => ({ scenes: [], current: '', selected: null });

export function currentScene(s: State): Scene | undefined {
  return s.scenes.find((x) => x.name === s.current);
}

/** Remplace la scène courante par `items` (nouvelle copie, les autres scènes sont partagées). */
function withItems(s: State, items: SceneItem[], selected: number | null): State {
  return {
    ...s,
    selected,
    scenes: s.scenes.map((x) => (x.name === s.current ? { ...x, items } : x)),
  };
}

export function reduce(s: State, a: Action): State {
  const scene = currentScene(s);
  const items = scene?.items ?? [];
  const valid = (i: number) => Number.isInteger(i) && i >= 0 && i < items.length;

  switch (a.type) {
    case 'load': {
      const current = a.scenes.some((x) => x.name === s.current) ? s.current : (a.scenes[0]?.name ?? '');
      return { scenes: a.scenes, current, selected: null };
    }
    case 'selectScene':
      return s.scenes.some((x) => x.name === a.name) ? { ...s, current: a.name, selected: null } : s;
    case 'selectItem':
      if (a.index === null) return s.selected === null ? s : { ...s, selected: null };
      return valid(a.index) ? { ...s, selected: a.index } : s;
    case 'setTransform': {
      // Le fond reste plein cadre et la musique n'a pas de boîte : ni l'un ni l'autre ne se déplace.
      if (!valid(a.index) || items[a.index]!.kind.type === 'Background' || items[a.index]!.kind.type === 'Music') return s;
      const next = items.map((it, i) => (i === a.index ? { ...it, transform: clampTransform(a.transform) } : it));
      return withItems(s, next, s.selected);
    }
    case 'addText': {
      if (!scene) return s;
      const item: SceneItem = {
        kind: { type: 'Text', text: (a.text ?? DEFAULT_TEXT).slice(0, MAX_TEXT) },
        transform: clampTransform(TEXT_FRAME),
      };
      return withItems(s, [...items, item], items.length);
    }
    case 'addCountdown': {
      if (!scene) return s;
      const item: SceneItem = {
        kind: { type: 'Countdown', durationSecs: a.durationSecs },
        transform: clampTransform(COUNTDOWN_FRAME),
      };
      return withItems(s, [...items, item], items.length);
    }
    case 'addMusic': {
      // Une seule musique par scène ; son transform est ignoré par le moteur.
      if (!scene || items.some((it) => it.kind.type === 'Music')) return s;
      const item: SceneItem = { kind: { type: 'Music', file: a.file }, transform: { x: 0, y: 0, w: 1, h: 1 } };
      return withItems(s, [...items, item], items.length);
    }
    case 'setMusic': {
      if (!valid(a.index) || items[a.index]!.kind.type !== 'Music') return s;
      const next = items.map((it, i) => (i === a.index ? { ...it, kind: { type: 'Music' as const, file: a.file } } : it));
      return withItems(s, next, s.selected);
    }
    case 'setTransition': {
      if (!scene) return s;
      const { transition: _ancienne, ...reste } = scene;
      const next: Scene = a.transition === null ? reste : { ...reste, transition: a.transition };
      return { ...s, scenes: s.scenes.map((x) => (x.name === s.current ? next : x)) };
    }
    case 'setText': {
      if (!valid(a.index) || items[a.index]!.kind.type !== 'Text') return s;
      const next = items.map((it, i) =>
        i === a.index ? { ...it, kind: { type: 'Text' as const, text: a.text.slice(0, MAX_TEXT) } } : it,
      );
      return withItems(s, next, s.selected);
    }
    case 'setMirror': {
      if (!valid(a.index) || items[a.index]!.kind.type !== 'Webcam') return s;
      const next = items.map((it, i) => {
        if (i !== a.index) return it;
        const { mirror: _ancien, ...reste } = it;
        return a.mirror ? { ...reste, mirror: true } : reste;
      });
      return withItems(s, next, s.selected);
    }
    case 'setCountdown': {
      if (!valid(a.index) || items[a.index]!.kind.type !== 'Countdown') return s;
      const next = items.map((it, i) =>
        i === a.index ? { ...it, kind: { type: 'Countdown' as const, durationSecs: a.durationSecs } } : it,
      );
      return withItems(s, next, s.selected);
    }
    case 'setTheme': {
      const it = items[a.index];
      if (!valid(a.index) || it?.kind.type !== 'Background') return s;
      const next = items.map((x, i) => (i === a.index ? { ...x, kind: { ...it.kind, theme: a.theme } } : x));
      return withItems(s, next, s.selected);
    }
    case 'deleteItem': {
      if (!valid(a.index)) return s;
      const next = items.filter((_, i) => i !== a.index);
      let selected = s.selected;
      if (selected !== null) {
        if (selected === a.index) selected = null;
        else if (selected > a.index) selected -= 1;
      }
      return withItems(s, next, selected);
    }
  }
}
