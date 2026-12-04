import { Connection, fetchBadgeCatalog, type ConnState } from './net';
import { parseMessage, renderMessage, upgradeBadges } from './message';

const MAX_MESSAGES = 500;
const MAX_CHARS = 500;
const LONG_PRESS_MS = 500;
const MOVE_SLOP_PX = 10;
const BOTTOM_SLOP_PX = 48;
const STORE_KEY = 'tchat.masquer-bots';

const $ = <T extends HTMLElement>(id: string): T => {
  const e = document.getElementById(id);
  if (!e) throw new Error(`élément manquant : ${id}`);
  return e as T;
};

const token = new URLSearchParams(location.search).get('t') ?? '';

function main(): void {
  if (!token) {
    $('app').hidden = true;
    $('erreur-jeton').hidden = false;
    return;
  }

  const fil = $('fil');
  const etat = $('etat');
  const etatTexte = $('etat-texte');
  let catalog: ReadonlyMap<string, string> = new Map();
  let following = true;
  let unread = 0;

  // ---------------------------------------------------------------- connexion

  const loadStoredBots = (): boolean => {
    try {
      return localStorage.getItem(STORE_KEY) === '1';
    } catch {
      return false;
    }
  };
  let hideBots = loadStoredBots();

  const labels: Record<ConnState, string> = {
    connexion: 'Connexion…',
    connecte: 'Connecté',
    reconnexion: 'Reconnexion…',
  };

  const conn = new Connection(token, {
    onState(s) {
      etat.dataset.state = s;
      etatTexte.textContent = labels[s];
      updateSendState();
    },
    onMessage(raw) {
      const m = parseMessage(raw);
      if (m) addMessage(renderMessage(m, catalog, stickIfFollowing));
    },
    onOpen() {
      void conn.send({ action: 'hide_bots', hide: hideBots });
      void fetchBadgeCatalog(token).then((c) => {
        catalog = c;
        upgradeBadges(fil, c);
      });
    },
  });

  // ---------------------------------------------------------------- fil

  const distanceFromBottom = () => fil.scrollHeight - fil.scrollTop - fil.clientHeight;
  const scrollToBottom = () => {
    fil.scrollTop = fil.scrollHeight;
  };
  function stickIfFollowing(): void {
    if (following) scrollToBottom();
  }

  const nouveaux = $('nouveaux');
  const nouveauxTexte = $('nouveaux-texte');
  function showUnread(): void {
    nouveaux.hidden = unread === 0;
    nouveauxTexte.textContent = unread === 1 ? '1 nouveau message' : `${unread} nouveaux messages`;
  }
  function clearUnread(): void {
    unread = 0;
    showUnread();
  }

  fil.addEventListener('scroll', () => {
    following = distanceFromBottom() <= BOTTOM_SLOP_PX;
    if (following) clearUnread();
  }, { passive: true });
  nouveaux.addEventListener('click', () => {
    following = true;
    scrollToBottom();
    clearUnread();
  });

  function addMessage(node: HTMLElement): void {
    // La géométrie fait foi : l'évènement de défilement peut ne pas encore avoir été traité.
    following = distanceFromBottom() <= BOTTOM_SLOP_PX;
    fil.append(node);
    // Plafond : on retire les plus anciens ; hors suivi, on compense la hauteur retirée.
    let removed = 0;
    while (fil.childElementCount > MAX_MESSAGES) {
      const first = fil.firstElementChild as HTMLElement;
      removed += first.offsetHeight;
      first.remove();
    }
    if (following) {
      scrollToBottom();
    } else {
      if (removed) fil.scrollTop = Math.max(0, fil.scrollTop - removed);
      unread += 1;
      showUnread();
    }
  }

  // ---------------------------------------------------------------- options

  const optionsBouton = $('options-bouton');
  const optionsPanneau = $('options-panneau');
  optionsBouton.addEventListener('click', () => {
    const open = optionsBouton.getAttribute('aria-expanded') !== 'true';
    optionsBouton.setAttribute('aria-expanded', String(open));
    optionsPanneau.hidden = !open;
  });

  const bots = $('bots-interrupteur');
  const paintBots = () => bots.setAttribute('aria-checked', String(hideBots));
  paintBots();
  bots.addEventListener('click', () => {
    hideBots = !hideBots;
    paintBots();
    try {
      localStorage.setItem(STORE_KEY, hideBots ? '1' : '0');
    } catch {
      // Stockage indisponible : l'état reste valable pour cette session.
    }
    void conn.send({ action: 'hide_bots', hide: hideBots });
  });

  // ---------------------------------------------------------------- composeur

  const form = $('composeur');
  const saisie = $<HTMLInputElement>('saisie');
  const envoyer = $('envoyer');
  const compteur = $('compteur');
  const retour = $('retour');
  const count = () => [...saisie.value].length;

  function updateSendState(): void {
    const n = count();
    compteur.textContent = `${n}/${MAX_CHARS}`;
    compteur.dataset.exces = String(n > MAX_CHARS);
    const blocked = saisie.value.trim() === '' || n > MAX_CHARS;
    envoyer.setAttribute('aria-disabled', String(blocked));
  }
  saisie.addEventListener('input', () => {
    retour.textContent = '';
    updateSendState();
  });
  updateSendState();

  form.addEventListener('submit', (e) => {
    e.preventDefault();
    if (envoyer.getAttribute('aria-disabled') === 'true') return;
    const text = saisie.value;
    retour.textContent = '';
    envoyer.setAttribute('aria-busy', 'true');
    void conn.send({ action: 'send', text }).then((r) => {
      envoyer.removeAttribute('aria-busy');
      if (r.ok) {
        // Ne vide que si le champ n'a pas changé pendant l'envoi.
        if (saisie.value === text) saisie.value = '';
        updateSendState();
      } else {
        retour.textContent = r.error ?? 'Échec de l\'envoi';
      }
    });
  });

  // ---------------------------------------------------------------- feuille d'actions

  const fond = $('feuille-fond');
  const feuille = $('feuille');
  const titre = $('feuille-titre');
  const sousTitre = $('feuille-sous-titre');
  const resultat = $('feuille-resultat');
  const bannir = $('act-bannir');
  const moderateur = $('act-moderateur');
  const masquer = $('act-masquer');
  const fermer = $('act-fermer');
  const actions = [bannir, moderateur, masquer, fermer];

  let cible: HTMLElement | null = null;
  let retourFocus: HTMLElement | null = null;
  let ouvertA = 0;
  let confirmation = false;

  function setResultat(text: string, etatRes: '' | 'ok' | 'erreur' = ''): void {
    resultat.textContent = text;
    if (etatRes) resultat.dataset.etat = etatRes;
    else delete resultat.dataset.etat;
  }
  function setConfirmation(on: boolean): void {
    confirmation = on;
    const label = bannir.querySelector('span');
    if (label) label.textContent = on ? 'Confirmer le bannissement' : 'Bannir';
    if (on) setResultat('Le bannissement est difficilement réversible. Touchez de nouveau pour confirmer.');
  }

  function openSheet(row: HTMLElement): void {
    if (cible === row && !fond.hidden) return;
    closeSheet(false);
    cible = row;
    row.dataset.actif = 'true';
    retourFocus = document.activeElement instanceof HTMLElement ? document.activeElement : row;
    titre.textContent = row.dataset.name ?? '';
    sousTitre.textContent = row.dataset.login ?? '';
    setConfirmation(false);
    setResultat('');
    ouvertA = Date.now();
    fond.hidden = false;
    masquer.focus({ preventScroll: true });
  }
  function closeSheet(restoreFocus = true): void {
    if (fond.hidden) return;
    fond.hidden = true;
    if (cible) delete cible.dataset.actif;
    cible = null;
    setConfirmation(false);
    if (restoreFocus) retourFocus?.focus({ preventScroll: true });
  }

  async function run(button: HTMLElement, frame: Record<string, unknown>, ok: string): Promise<boolean> {
    button.setAttribute('aria-busy', 'true');
    const r = await conn.send(frame);
    button.removeAttribute('aria-busy');
    if (r.ok) setResultat(ok, 'ok');
    else setResultat(r.error ?? 'Échec de l\'action', 'erreur');
    return r.ok;
  }

  bannir.addEventListener('click', () => {
    if (!cible) return;
    if (!confirmation) {
      setConfirmation(true);
      return;
    }
    const userId = cible.dataset.userId ?? '';
    setConfirmation(false);
    void run(bannir, { action: 'ban', user_id: userId, reason: '' }, 'Utilisateur banni');
  });
  moderateur.addEventListener('click', () => {
    if (!cible) return;
    setConfirmation(false);
    void run(moderateur, { action: 'mod', user_id: cible.dataset.userId ?? '' }, 'Modérateur ajouté');
  });
  masquer.addEventListener('click', () => {
    if (!cible) return;
    setConfirmation(false);
    const login = cible.dataset.login ?? '';
    const name = cible.dataset.name ?? login;
    void run(masquer, { action: 'hide_user', login }, `Messages de ${name} masqués`).then((ok) => {
      if (!ok) return;
      for (const m of fil.querySelectorAll<HTMLElement>('.m')) {
        if (m.dataset.login === login && m !== cible) m.remove();
      }
      cible?.remove();
      stickIfFollowing();
    });
  });
  fermer.addEventListener('click', () => closeSheet());
  fond.addEventListener('click', (e) => {
    // Le doigt encore posé après l'appui long ne doit pas refermer la feuille.
    if (e.target === fond && Date.now() - ouvertA > 400) closeSheet();
  });
  document.addEventListener('keydown', (e) => {
    if (fond.hidden) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      closeSheet();
    } else if (e.key === 'Tab') {
      const items = actions.filter((b) => !b.hasAttribute('hidden'));
      const first = items[0]!;
      const last = items[items.length - 1]!;
      if (!feuille.contains(document.activeElement)) {
        e.preventDefault();
        first.focus();
      } else if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  });

  // ---------------------------------------------------------------- appui long (Pointer Events)

  let press: { x: number; y: number; id: number; timer: number } | null = null;
  const cancelPress = () => {
    if (press) {
      window.clearTimeout(press.timer);
      press = null;
    }
  };
  fil.addEventListener('pointerdown', (e) => {
    if (e.pointerType === 'mouse' && e.button !== 0) return;
    const row = (e.target as Element).closest<HTMLElement>('.m');
    if (!row) return;
    cancelPress();
    press = {
      x: e.clientX,
      y: e.clientY,
      id: e.pointerId,
      timer: window.setTimeout(() => {
        press = null;
        openSheet(row);
      }, LONG_PRESS_MS),
    };
  });
  fil.addEventListener('pointermove', (e) => {
    if (press && e.pointerId === press.id && Math.hypot(e.clientX - press.x, e.clientY - press.y) > MOVE_SLOP_PX) cancelPress();
  });
  for (const t of ['pointerup', 'pointercancel', 'pointerleave'] as const) fil.addEventListener(t, cancelPress);
  // Le menu contextuel natif (appui long iOS, clic droit) est remplacé par la feuille.
  fil.addEventListener('contextmenu', (e) => {
    const row = (e.target as Element).closest<HTMLElement>('.m');
    if (!row) return;
    e.preventDefault();
    cancelPress();
    openSheet(row);
  });
  fil.addEventListener('keydown', (e) => {
    const row = (e.target as Element).closest<HTMLElement>('.m');
    if (row && e.target === row && (e.key === 'Enter' || e.key === ' ' || e.key === 'ContextMenu')) {
      e.preventDefault();
      openSheet(row);
    }
  });

  conn.start();
}

main();
