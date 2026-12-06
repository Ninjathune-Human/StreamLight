// État du flux et courbe du débit : logique pure (aucun accès au DOM), alimentée par les mesures du moteur.

export type EtatFlux = 'hors-antenne' | 'stable' | 'pertes' | 'debit-nul';

/** Une mesure : `t` en millisecondes, débit en kb/s, `perdues` = compteur cumulé d'images perdues. */
export interface Mesure {
  t: number;
  debitKbps: number;
  perdues: number;
}

/** Fenêtre du débit nul (ms) et durée minimale qu'elle doit couvrir pour qu'on l'annonce. */
const FENETRE_NUL_MS = 5000;
const COUVERTURE_NUL_MS = 4000;
const FENETRE_PERTES_MS = 10000;
/** Nombre maximal de points de la courbe. */
const POINTS_MAX = 60;

const fini = (v: number): number => (Number.isFinite(v) ? v : 0);

/**
 * Hors direct : `hors-antenne`. En direct : `debit-nul` si le débit est à 0 sur toutes les mesures des 5 dernières
 * secondes (au moins deux mesures couvrant 4 secondes, pour ne pas alarmer pendant la montée du débit au démarrage) ;
 * `pertes` si le compteur d'images perdues augmente sur les 10 dernières secondes ; sinon `stable`.
 */
export function etatFlux(enDirect: boolean, mesures: readonly Mesure[]): EtatFlux {
  if (!enDirect) return 'hors-antenne';
  const valides = mesures.filter((m) => Number.isFinite(m.t));
  const dernier = valides.at(-1);
  if (dernier === undefined) return 'stable';
  const recentes = valides.filter((m) => m.t >= dernier.t - FENETRE_NUL_MS);
  if (recentes.length >= 2 && recentes[recentes.length - 1]!.t - recentes[0]!.t >= COUVERTURE_NUL_MS && recentes.every((m) => !(fini(m.debitKbps) > 0))) {
    return 'debit-nul';
  }
  const dix = valides.filter((m) => m.t >= dernier.t - FENETRE_PERTES_MS);
  const premier = dix[0]!;
  // Un compteur qui diminue (moteur redémarré) n'est pas une perte.
  if (dix.length >= 2 && fini(dernier.perdues) > fini(premier.perdues)) return 'pertes';
  return 'stable';
}

/** Points « x,y » d'une polyligne SVG : 60 mesures au plus, chaîne vide sous deux mesures, ligne médiane si le débit est constant. */
export function courbe(mesures: readonly Mesure[], largeur: number, hauteur: number): string {
  const l = mesures.slice(-POINTS_MAX);
  if (l.length < 2) return '';
  const v = l.map((m) => Math.max(0, fini(m.debitKbps)));
  const min = Math.min(...v);
  const max = Math.max(...v);
  const marge = Math.min(2, hauteur / 4);
  return v
    .map((d, i) => {
      const x = (i * largeur) / (l.length - 1);
      const y = max === min ? hauteur / 2 : hauteur - marge - ((d - min) / (max - min)) * (hauteur - 2 * marge);
      return `${+x.toFixed(1)},${+y.toFixed(1)}`;
    })
    .join(' ');
}
