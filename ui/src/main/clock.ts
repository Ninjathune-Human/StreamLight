// Formats et conversions de temps, purs. Même règle que Countdown::display (crates/core/src/countdown.rs).

const pad = (n: number): string => String(n).padStart(2, '0');

/** MM:SS, ou HH:MM:SS à partir d'une heure. Fractions arrondies au-dessus ; cible passée ou invalide : 00:00. */
export function formatCountdown(targetUnixSecs: number, nowMs: number): string {
  const remainingMs = Number.isFinite(targetUnixSecs) ? Math.max(0, targetUnixSecs * 1000 - nowMs) : 0;
  const secs = Math.ceil(remainingMs / 1000);
  const h = Math.floor(secs / 3600);
  const m = Math.floor(secs / 60) % 60;
  const s = secs % 60;
  return h > 0 ? `${pad(h)}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** HH:MM:SS (durée écoulée, secondes entières vers le bas). */
export function formatDuration(totalSecs: number): string {
  const secs = Number.isFinite(totalSecs) ? Math.max(0, Math.floor(totalSecs)) : 0;
  return `${pad(Math.floor(secs / 3600))}:${pad(Math.floor(secs / 60) % 60)}:${pad(secs % 60)}`;
}

export const DEFAULT_MINUTES = 5;
export const MAX_MINUTES = 24 * 60;

/** Minutes entières de 1 à 1440 ; tout le reste (vide, décimal, négatif, texte) est refusé. */
export function parseMinutes(text: string): number | null {
  const t = text.trim();
  if (!/^\d{1,4}$/.test(t)) return null;
  const n = Number(t);
  return n >= 1 && n <= MAX_MINUTES ? n : null;
}

/** Cible en secondes Unix, `minutes` à partir de maintenant. */
export function targetFromMinutes(minutes: number, nowMs: number): number {
  return Math.floor(nowMs / 1000) + Math.round(minutes * 60);
}

/** Minutes restantes arrondies au-dessus, 5 si la cible est passée ou non définie. */
export function minutesFromTarget(targetUnixSecs: number, nowMs: number): number {
  const remaining = Number.isFinite(targetUnixSecs) ? targetUnixSecs - nowMs / 1000 : 0;
  return remaining > 0 ? Math.min(MAX_MINUTES, Math.ceil(remaining / 60)) : DEFAULT_MINUTES;
}
