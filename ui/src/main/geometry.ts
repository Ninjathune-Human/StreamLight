// Géométrie pure de l'aperçu : coordonnées normalisées 0..1, sans accès au DOM.
// `clampTransform` reproduit Transform::clamped de crates/core/src/scene.rs.

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type Handle = 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w' | 'nw';
export const HANDLES: readonly Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];

/** Taille minimale d'un élément, en fraction du cadre. */
export const MIN_SIZE = 0.04;
/** Distance d'aimantation, en pixels d'écran. */
export const SNAP_PX = 8;
/** Lignes d'aimantation : bords et milieu du cadre. */
const TARGETS = [0, 0.5, 1] as const;

const finite = (v: number): number => (Number.isFinite(v) ? v : 0);
const clamp = (v: number, lo: number, hi: number): number => Math.min(Math.max(v, lo), hi);

/** Tailles dans 0..1, puis position pour que x+w <= 1 et y+h <= 1 (valeurs non finies ramenées à 0). */
export function clampTransform(t: Rect): Rect {
  const w = clamp(finite(t.w), 0, 1);
  const h = clamp(finite(t.h), 0, 1);
  return { x: clamp(finite(t.x), 0, 1 - w), y: clamp(finite(t.y), 0, 1 - h), w, h };
}

/** Déplace le rectangle de départ d'un delta normalisé, en le gardant dans le cadre. */
export function moveRect(start: Rect, dx: number, dy: number): Rect {
  return clampTransform({ ...start, x: start.x + finite(dx), y: start.y + finite(dy) });
}

/** Déplace les bords désignés par la poignée ; le bord opposé reste fixe, le cadre et MIN_SIZE sont respectés. */
export function resizeRect(start: Rect, handle: Handle, dx: number, dy: number, min = MIN_SIZE): Rect {
  const s = clampTransform(start);
  let l = s.x;
  let r = s.x + s.w;
  let t = s.y;
  let b = s.y + s.h;
  const ddx = finite(dx);
  const ddy = finite(dy);
  if (handle.includes('w')) l = clamp(l + ddx, 0, Math.max(0, r - min));
  if (handle.includes('e')) r = clamp(r + ddx, Math.min(1, l + min), 1);
  if (handle.includes('n')) t = clamp(t + ddy, 0, Math.max(0, b - min));
  if (handle.includes('s')) b = clamp(b + ddy, Math.min(1, t + min), 1);
  return clampTransform({ x: l, y: t, w: r - l, h: b - t });
}

export interface Snap {
  rect: Rect;
  /** Positions normalisées des lignes verticales (guides en x) actives. */
  guidesX: number[];
  /** Positions normalisées des lignes horizontales actives. */
  guidesY: number[];
}

/** Meilleure ligne d'aimantation pour un ensemble de positions candidates ; `null` si aucune dans le seuil. */
function bestSnap(values: number[], tol: number): { shift: number; target: number } | null {
  let best: { shift: number; target: number } | null = null;
  for (const v of values) {
    for (const target of TARGETS) {
      const d = target - v;
      if (Math.abs(d) <= tol && (!best || Math.abs(d) < Math.abs(best.shift))) best = { shift: d, target };
    }
  }
  return best;
}

/** Aimante un élément déplacé : bord gauche, milieu ou bord droit sur 0, 0,5, 1 ; idem en vertical. */
export function snapMove(rect: Rect, tolX: number, tolY: number): Snap {
  const sx = bestSnap([rect.x, rect.x + rect.w / 2, rect.x + rect.w], tolX);
  const sy = bestSnap([rect.y, rect.y + rect.h / 2, rect.y + rect.h], tolY);
  return {
    rect: clampTransform({ ...rect, x: rect.x + (sx?.shift ?? 0), y: rect.y + (sy?.shift ?? 0) }),
    guidesX: sx ? [sx.target] : [],
    guidesY: sy ? [sy.target] : [],
  };
}

/** Aimante seulement les bords mobiles de la poignée ; ne descend jamais sous MIN_SIZE. */
export function snapResize(rect: Rect, handle: Handle, tolX: number, tolY: number, min = MIN_SIZE): Snap {
  let l = rect.x;
  let r = rect.x + rect.w;
  let t = rect.y;
  let b = rect.y + rect.h;
  const guidesX: number[] = [];
  const guidesY: number[] = [];
  const edge = (v: number, tol: number, guides: number[]): number => {
    const s = bestSnap([v], tol);
    if (!s) return v;
    guides.push(s.target);
    return s.target;
  };
  if (handle.includes('w')) l = Math.min(edge(l, tolX, guidesX), r - min);
  if (handle.includes('e')) r = Math.max(edge(r, tolX, guidesX), l + min);
  if (handle.includes('n')) t = Math.min(edge(t, tolY, guidesY), b - min);
  if (handle.includes('s')) b = Math.max(edge(b, tolY, guidesY), t + min);
  return { rect: clampTransform({ x: l, y: t, w: r - l, h: b - t }), guidesX, guidesY };
}
