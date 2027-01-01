// Réducteur pur de l'état des scènes : aucune écriture dans l'état reçu, aucun accès au DOM.
import type { Scene, SceneItem, TextStyle, Transform } from './api';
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
  | { type: 'removeMusic'; file: string }
  | { type: 'setTransition'; transition: string | null }
  | { type: 'setShortcut'; shortcut: string | null }
  | { type: 'setGameMuted'; muted: boolean }
  | { type: 'setText'; index: number; text: string }
  | { type: 'setMirror'; index: number; mirror: boolean }
  | { type: 'setVisible'; index: number; visible: boolean }
  | { type: 'addScreen' }
  | { type: 'addWebcam' }
  | { type: 'addAvatar' }
  | { type: 'addBackground' }
  | { type: 'moveItem'; index: number; to: number }
  | { type: 'renameScene'; name: string }
  | { type: 'setCountdown'; index: number; durationSecs: number }
  /** Réglages du texte (menu « Texte ») : chaque clé donnée remplace la valeur, `null` la retire (retour au défaut). */
  | { type: 'setStyle'; index: number; patch: { [K in keyof TextStyle]?: TextStyle[K] | null } }
  | { type: 'setTheme'; index: number; theme: string }
  | { type: 'deleteItem'; index: number };

export const MAX_TEXT = 200;
export const DEFAULT_TEXT = 'Texte';
const TEXT_FRAME: Transform = { x: 0.1, y: 0.4, w: 0.8, h: 0.2 };
export const MAX_SCENE_NAME = 100;
const WEBCAM_FRAME: Transform = { x: 0.72, y: 0.7, w: 0.26, h: 0.26 };
/** Avatar : en bas à droite, assez grand pour un buste (la page avatar est en 16/9, l'incrustation retire le vert). */
const AVATAR_FRAME: Transform = { x: 0.6, y: 0.4, w: 0.4, h: 0.6 };
const COUNTDOWN_FRAME: Transform = { x: 0.25, y: 0.4, w: 0.5, h: 0.2 };
/** Fond ajouté à une scène qui n'en a pas : le thème livré par défaut, boucle d'attente (plein cadre, au plus bas). */
const DEFAULT_BACKGROUND = { theme: 'nocturne', clip: 'pause' };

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
    case 'addScreen': {
      // Un seul Écran par scène : il couvre le cadre.
      if (!scene || items.some((it) => it.kind.type === 'Screen')) return s;
      return withItems(s, [...items, { kind: { type: 'Screen' }, transform: { x: 0, y: 0, w: 1, h: 1 } }], items.length);
    }
    case 'addWebcam': {
      // Une seule Webcam par scène : en médaillon, comme dans « Jeu + Webcam ».
      if (!scene || items.some((it) => it.kind.type === 'Webcam')) return s;
      return withItems(s, [...items, { kind: { type: 'Webcam' }, transform: clampTransform(WEBCAM_FRAME) }], items.length);
    }
    case 'addAvatar': {
      // Un seul Avatar par scène.
      if (!scene || items.some((it) => it.kind.type === 'Avatar')) return s;
      return withItems(s, [...items, { kind: { type: 'Avatar' }, transform: clampTransform(AVATAR_FRAME) }], items.length);
    }
    case 'addBackground': {
      // Un seul Fond par scène, toujours tout en bas de l'empilement.
      if (!scene || items.some((it) => it.kind.type === 'Background')) return s;
      const fond: SceneItem = { kind: { type: 'Background', ...DEFAULT_BACKGROUND }, transform: { x: 0, y: 0, w: 1, h: 1 } };
      return withItems(s, [fond, ...items], 0);
    }
    case 'moveItem': {
      // Change l'empilement : la ligne `index` prend la place de `to`. Le Fond reste au plus bas (rien ne passe dessous) et la musique
      // n'est pas une ligne d'empilement.
      const plancher = items[0]?.kind.type === 'Background' ? 1 : 0;
      if (!valid(a.index) || !valid(a.to) || a.index === a.to || a.to < plancher) return s;
      const type = items[a.index]!.kind.type;
      if (type === 'Background' || type === 'Music') return s;
      const next = [...items];
      const [ligne] = next.splice(a.index, 1);
      next.splice(a.to, 0, ligne!);
      let selected = s.selected;
      if (selected !== null) {
        if (selected === a.index) selected = a.to;
        else if (a.index < selected && a.to >= selected) selected -= 1;
        else if (a.index > selected && a.to <= selected) selected += 1;
      }
      return withItems(s, next, selected);
    }
    case 'renameScene': {
      const name = a.name.trim();
      if (!scene || name === '' || name.length > MAX_SCENE_NAME || name === scene.name || s.scenes.some((x) => x.name === name)) return s;
      return { ...s, current: name, scenes: s.scenes.map((x) => (x.name === s.current ? { ...x, name } : x)) };
    }
    case 'setVisible': {
      if (!valid(a.index)) return s;
      const next = items.map((it, i) => {
        if (i !== a.index) return it;
        const { visible: _ancien, ...reste } = it;
        return a.visible ? reste : { ...reste, visible: false };
      });
      return withItems(s, next, s.selected);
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
    case 'removeMusic': {
      // Le fichier a quitté la liste : aucune scène ne le garde.
      const garde = (it: SceneItem) => it.kind.type !== 'Music' || it.kind.file !== a.file;
      const retire = items.findIndex((it) => !garde(it));
      let selected = s.selected;
      if (selected !== null && retire >= 0 && selected >= retire) selected = selected === retire ? null : selected - 1;
      return { ...s, selected, scenes: s.scenes.map((x) => (x.items.every(garde) ? x : { ...x, items: x.items.filter(garde) })) };
    }
    case 'setTransition': {
      if (!scene) return s;
      const { transition: _ancienne, ...reste } = scene;
      const next: Scene = a.transition === null ? reste : { ...reste, transition: a.transition };
      return { ...s, scenes: s.scenes.map((x) => (x.name === s.current ? next : x)) };
    }
    case 'setShortcut': {
      if (!scene) return s;
      const { shortcut: _ancien, ...reste } = scene;
      const next: Scene = a.shortcut === null ? reste : { ...reste, shortcut: a.shortcut };
      return { ...s, scenes: s.scenes.map((x) => (x.name === s.current ? next : x)) };
    }
    case 'setGameMuted': {
      if (!scene) return s;
      const { gameMuted: _ancien, ...reste } = scene;
      const next: Scene = a.muted ? { ...reste, gameMuted: true } : reste;
      return { ...s, scenes: s.scenes.map((x) => (x.name === s.current ? next : x)) };
    }
    case 'setText': {
      if (!valid(a.index) || items[a.index]!.kind.type !== 'Text') return s;
      const next = items.map((it, i) =>
        i === a.index ? { ...it, kind: { ...it.kind, type: 'Text' as const, text: a.text.slice(0, MAX_TEXT) } } : it,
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
        i === a.index ? { ...it, kind: { ...it.kind, type: 'Countdown' as const, durationSecs: a.durationSecs } } : it,
      );
      return withItems(s, next, s.selected);
    }
    case 'setStyle': {
      const it = items[a.index];
      if (!valid(a.index) || (it?.kind.type !== 'Text' && it?.kind.type !== 'Countdown')) return s;
      const style: Record<string, unknown> = { ...(it.kind.style ?? {}) };
      for (const [k, v] of Object.entries(a.patch)) {
        if (v === null || v === undefined) delete style[k];
        else style[k] = v;
      }
      const { style: _ancien, ...kind } = it.kind;
      const nextKind = Object.keys(style).length === 0 ? kind : { ...kind, style: style as TextStyle };
      const next = items.map((x, i) => (i === a.index ? { ...x, kind: nextKind as SceneItem['kind'] } : x));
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
