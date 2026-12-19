// Raccourci clavier global d'une scène : lecture d'une frappe, validation et affichage. Reflet de
// crates/core/src/shortcut.rs (même liste de touches, mêmes refus : le backend revérifie toujours).
//
// La combinaison est gardée par touches PHYSIQUES (noms de `KeyboardEvent.code`, indépendants de la disposition) :
// `Ctrl+Alt+Digit1`, modificateurs dans l'ordre Ctrl, Alt, Shift. Elle s'affiche avec la disposition du clavier.

/** Touches nommées prises en charge (les chiffres, lettres, pavé numérique chiffré et F1 à F24 sont reconnus à part). */
export const TOUCHES_NOMMEES: readonly string[] = [
  'Backquote', 'Backslash', 'BracketLeft', 'BracketRight', 'Comma', 'Equal', 'Minus', 'Period', 'Quote', 'Semicolon', 'Slash',
  'Backspace', 'CapsLock', 'Enter', 'Space', 'Tab', 'Delete', 'End', 'Home', 'Insert', 'PageDown', 'PageUp', 'PrintScreen',
  'ScrollLock', 'Pause', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'NumLock', 'NumpadAdd', 'NumpadDecimal',
  'NumpadDivide', 'NumpadEnter', 'NumpadMultiply', 'NumpadSubtract', 'NumpadEqual', 'Escape',
];

/** Codes des touches modificatrices : ils ne terminent jamais une combinaison. */
export const CODES_MODIFICATEURS: ReadonlySet<string> = new Set([
  'ControlLeft', 'ControlRight', 'AltLeft', 'AltRight', 'ShiftLeft', 'ShiftRight', 'MetaLeft', 'MetaRight', 'OSLeft', 'OSRight',
]);

export const REFUS_MODIFICATEUR = 'Ajoute Ctrl, Alt ou Maj';
export const REFUS_RESERVEE = 'Combinaison réservée par Windows';
export const REFUS_TOUCHE = 'Touche non prise en charge';
export const REFUS_FORME = 'Combinaison incorrecte';

/** Combinaisons que Windows se réserve : Ctrl, Alt, Maj, touche (comparaison exacte). */
const RESERVEES: ReadonlyArray<readonly [boolean, boolean, boolean, string]> = [
  [false, true, false, 'Tab'], [false, true, false, 'F4'], [false, true, false, 'Escape'],
  [true, false, false, 'Escape'], [false, true, false, 'Space'], [true, false, true, 'Escape'],
];

function numeroF(code: string): number | null {
  const m = /^F([1-9]|1\d|2[0-4])$/.exec(code);
  return m ? Number(m[1]) : null;
}

function prise(code: string): boolean {
  return TOUCHES_NOMMEES.includes(code) || /^Digit\d$/.test(code) || /^Numpad\d$/.test(code) || /^Key[A-Z]$/.test(code) || numeroF(code) !== null;
}

export type Lecture = { valeur: string } | { refus: string };

/** Une frappe (modificateurs tenus et code de la touche) : la combinaison enregistrée, ou la phrase du refus. */
export function lire(ctrl: boolean, alt: boolean, shift: boolean, meta: boolean, code: string): Lecture {
  if (meta) return { refus: REFUS_RESERVEE };
  if (!prise(code)) return { refus: REFUS_TOUCHE };
  const modificateur = ctrl || alt || shift;
  if (!modificateur && !((numeroF(code) ?? 0) >= 13)) return { refus: REFUS_MODIFICATEUR };
  if (RESERVEES.some(([c, a, s, k]) => c === ctrl && a === alt && s === shift && k === code)) return { refus: REFUS_RESERVEE };
  return { valeur: [ctrl && 'Ctrl', alt && 'Alt', shift && 'Shift', code].filter(Boolean).join('+') };
}

/** Forme enregistrée d'une combinaison déjà écrite (casse et ordre libres) ; `null` si elle n'est pas valide. */
export function normaliser(texte: string): string | null {
  const jetons = texte.split('+').map((j) => j.trim());
  if (jetons.length === 0 || jetons.some((j) => j === '')) return null;
  let ctrl = false;
  let alt = false;
  let shift = false;
  let code: string | null = null;
  for (const [i, j] of jetons.entries()) {
    const bas = j.toLowerCase();
    if (bas === 'ctrl' || bas === 'control') ctrl = true;
    else if (bas === 'alt') alt = true;
    else if (bas === 'shift') shift = true;
    else if (i === jetons.length - 1) {
      code = TOUCHES_NOMMEES.find((t) => t.toLowerCase() === bas)
        ?? (/^digit\d$/.test(bas) ? `Digit${bas.slice(5)}` : /^numpad\d$/.test(bas) ? `Numpad${bas.slice(6)}` : /^key[a-z]$/.test(bas) ? `Key${bas.slice(3).toUpperCase()}` : /^f\d+$/.test(bas) ? bas.toUpperCase() : j);
    } else return null;
  }
  if (code === null) return null;
  const l = lire(ctrl, alt, shift, false, code);
  return 'valeur' in l ? l.valeur : null;
}

const NOMS_FIXES: Record<string, string> = {
  Escape: 'Échap', Enter: 'Entrée', Space: 'Espace', Tab: 'Tab', Backspace: 'Retour arrière', Delete: 'Suppr', Insert: 'Inser',
  Home: 'Début', End: 'Fin', PageUp: 'Page préc.', PageDown: 'Page suiv.', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
  CapsLock: 'Verr. maj', NumLock: 'Verr. num', ScrollLock: 'Arrêt défil', PrintScreen: 'Impr. écran', Pause: 'Pause',
  NumpadAdd: 'Pavé +', NumpadSubtract: 'Pavé -', NumpadMultiply: 'Pavé *', NumpadDivide: 'Pavé /', NumpadDecimal: 'Pavé .',
  NumpadEnter: 'Pavé Entrée', NumpadEqual: 'Pavé =',
};

/** Nom d'une touche physique. `carte` : nom de la touche dans la disposition du clavier (`navigator.keyboard.getLayoutMap()`),
 * `vues` : ce que la frappe a donné dans cette session (`KeyboardEvent.key`), repli quand la carte manque. Les chiffres
 * gardent leur chiffre (sur AZERTY la touche 1 donne « & » sans Maj, mais c'est « 1 » qui est inscrit dessus). */
export function nomTouche(code: string, carte?: ReadonlyMap<string, string> | null, vues?: ReadonlyMap<string, string> | null): string {
  const chiffre = /^(?:Digit|Numpad)(\d)$/.exec(code);
  if (chiffre) return code.startsWith('Numpad') ? `Pavé ${chiffre[1]}` : chiffre[1]!;
  if (numeroF(code) !== null) return code;
  const fixe = NOMS_FIXES[code];
  if (fixe) return fixe;
  const lettre = /^Key([A-Z])$/.exec(code);
  const donne = carte?.get(code) ?? vues?.get(code);
  if (donne && donne.length === 1) return donne.toLocaleUpperCase('fr-FR');
  return lettre ? lettre[1]! : code;
}

const NOMS_MODIFICATEURS: Record<string, string> = { Ctrl: 'Ctrl', Alt: 'Alt', Shift: 'Maj' };

/** « Ctrl + Alt + 1 » : modificateurs dans l'ordre Ctrl, Alt, Maj, puis la touche, nommée par `nom`. */
export function libelleCombinaison(valeur: string, nom: (code: string) => string): string {
  return valeur.split('+').map((j) => NOMS_MODIFICATEURS[j] ?? nom(j)).join(' + ');
}
