// Formats et conversions de temps, purs. Même règle d'arrondi que Countdown::display (crates/core/src/countdown.rs).

const pad = (n: number): string => String(n).padStart(2, '0');

/** MM:SS, ou HH:MM:SS à partir d'une heure : la durée entière d'un compte à rebours, figée (hors direct). */
export function formatCountdown(durationSecs: number): string {
  const secs = Number.isFinite(durationSecs) ? Math.max(0, Math.ceil(durationSecs)) : 0;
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

/** Durée en secondes pour des minutes saisies. */
export function secondsFromMinutes(minutes: number): number {
  return Math.round(minutes * 60);
}

/** Minutes de la durée, arrondies au-dessus (1 au moins, 1440 au plus) ; 5 si la durée est invalide ou nulle. */
export function minutesFromSeconds(durationSecs: number): number {
  if (!Number.isFinite(durationSecs) || durationSecs <= 0) return DEFAULT_MINUTES;
  return Math.min(MAX_MINUTES, Math.ceil(durationSecs / 60));
}
