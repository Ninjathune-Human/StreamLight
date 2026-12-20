// Vignette d'une scène : affiche du Fond et schéma des autres éléments, sans accès au DOM.
import type { Scene } from './api';
import { formatCountdown } from './clock';

export type TypeBloc = 'screen' | 'webcam' | 'avatar' | 'text' | 'countdown';

/** Un élément de la scène, en fractions du cadre (de 0 à 1). */
export interface BlocVignette {
  type: TypeBloc;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Texte réel (titre ou durée formatée) des blocs `text` et `countdown`. */
  texte?: string;
}

export interface Vignette {
  /** Affiche du thème du Fond (le Fond s'il existe, sinon rien). */
  affiche: { theme: string; clip: string } | null;
  /** Les autres éléments, dans l'ordre d'empilement. */
  blocs: BlocVignette[];
  /** Vrai si la scène contient une Musique (repère en note de musique ; aucun bloc). */
  musique: boolean;
}

const TYPES: Partial<Record<string, TypeBloc>> = { Screen: 'screen', Webcam: 'webcam', Avatar: 'avatar', Text: 'text', Countdown: 'countdown' };

const fraction = (v: number): number => (Number.isFinite(v) ? Math.min(Math.max(v, 0), 1) : 0);

export function vignetteDe(scene: Scene): Vignette {
  let affiche: Vignette['affiche'] = null;
  const blocs: BlocVignette[] = [];
  let musique = false;
  for (const it of scene.items) {
    // Un calque masqué n'est pas à l'antenne : ni bloc, ni affiche, ni musique dans la vignette.
    if (it.visible === false) continue;
    if (it.kind.type === 'Music') {
      musique = true;
      continue;
    }
    if (it.kind.type === 'Background') {
      if (affiche === null) affiche = { theme: it.kind.theme, clip: it.kind.clip };
      continue;
    }
    const type = TYPES[it.kind.type];
    if (type === undefined) continue;
    const w = fraction(it.transform.w);
    const h = fraction(it.transform.h);
    const bloc: BlocVignette = { type, x: Math.min(fraction(it.transform.x), 1 - w), y: Math.min(fraction(it.transform.y), 1 - h), w, h };
    if (it.kind.type === 'Text') bloc.texte = it.kind.text;
    else if (it.kind.type === 'Countdown') bloc.texte = formatCountdown(it.kind.durationSecs);
    blocs.push(bloc);
  }
  return { affiche, blocs, musique };
}

/** Touche « 1 » à « 9 » : indice de la scène (0 à 8) si elle existe, sinon `null`. */
export function sceneDeTouche(key: string, n: number): number | null {
  if (!/^[1-9]$/.test(key)) return null;
  const i = Number(key) - 1;
  return i < n ? i : null;
}
