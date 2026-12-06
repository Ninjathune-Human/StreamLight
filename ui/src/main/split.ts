// Position du séparateur entre le Plan et le Résultat : part du Plan, entre 0,24 et 0,7, mémorisée.
// Logique pure (aucun accès au DOM) : le stockage est passé en paramètre et ses erreurs sont avalées.

export const SPLIT_DEFAUT = 0.36;
export const SPLIT_MIN = 0.24;
export const SPLIT_MAX = 0.7;
export const SPLIT_CLE = 'streamlight.split';

/** Nombre fini ramené entre SPLIT_MIN et SPLIT_MAX ; toute autre valeur redonne SPLIT_DEFAUT. */
export function bornerSplit(v: unknown): number {
  if (typeof v !== 'number' || !Number.isFinite(v)) return SPLIT_DEFAUT;
  return Math.min(Math.max(v, SPLIT_MIN), SPLIT_MAX);
}

export function lireSplit(s: Pick<Storage, 'getItem'> | null): number {
  if (s === null) return SPLIT_DEFAUT;
  try {
    const brut = s.getItem(SPLIT_CLE);
    if (brut === null || brut.trim() === '') return SPLIT_DEFAUT;
    return bornerSplit(Number(brut));
  } catch {
    return SPLIT_DEFAUT;
  }
}

export function ecrireSplit(s: Pick<Storage, 'setItem'> | null, v: number): void {
  if (s === null) return;
  try {
    s.setItem(SPLIT_CLE, String(bornerSplit(v)));
  } catch {
    // Stockage indisponible ou plein : la position n'est simplement pas mémorisée.
  }
}
