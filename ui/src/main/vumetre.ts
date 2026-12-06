// Balistique d'un vumètre : montée immédiate, descente lente, repère de crête tenu puis relâché. Logique pure.
// Les niveaux du moteur (0 à 1) sont linéaires en dB sur 60 dB : 0 vaut -60 dB, 1 vaut 0 dB.

/** `t` : instant de la dernière mise à jour, `creteT` : instant où la crête a été posée (millisecondes). */
export interface EtatVu {
  niveau: number;
  crete: number;
  creteT: number;
  t: number;
}

/** Descente du niveau : 0,67 par seconde (40 dB par seconde sur 60 dB). */
export const DESCENTE_NIVEAU = 0.67;
/** Maintien de la crête (ms), puis descente de 0,25 par seconde. */
export const MAINTIEN_CRETE_MS = 900;
export const DESCENTE_CRETE = 0.25;

export const etatVuInitial = (): EtatVu => ({ niveau: 0, crete: 0, creteT: 0, t: 0 });

const borne = (v: number): number => (Number.isFinite(v) ? Math.min(Math.max(v, 0), 1) : 0);

export function avancerVu(e: EtatVu, mesure: number, now: number): EtatVu {
  const m = borne(mesure);
  const dt = Number.isFinite(now) && now > e.t ? now - e.t : 0;
  const niveau = Math.max(m, e.niveau - (DESCENTE_NIVEAU * dt) / 1000);
  if (niveau >= e.crete) return { niveau, crete: niveau, creteT: now, t: Math.max(now, e.t) };
  // Crête tenue, puis descendue à partir de la fin du maintien, sans jamais passer sous le niveau.
  const debut = Math.max(e.t, e.creteT + MAINTIEN_CRETE_MS);
  const relache = Number.isFinite(now) ? Math.max(0, now - debut) : 0;
  const crete = Math.max(niveau, e.crete - (DESCENTE_CRETE * relache) / 1000);
  return { niveau, crete, creteT: e.creteT, t: Math.max(now, e.t) };
}

/** « silence » à zéro, sinon le niveau en dB arrondi suivi de « dB ». */
export function dbDe(v: number): string {
  const n = borne(v);
  return n === 0 ? 'silence' : `${Math.round(-60 + n * 60)} dB`;
}
