// Rendu d'un message : uniquement des nœuds DOM et textContent, jamais de HTML injecté.

export interface ChatBadge {
  set_id: string;
  id: string;
}

export type ChatFragment =
  | { kind: 'text'; text: string }
  | { kind: 'emote'; id: string; name: string }
  | { kind: 'mention'; login: string; text: string };

export interface ChatMessage {
  id: string;
  userId: string;
  login: string;
  displayName: string;
  text: string;
  badges: ChatBadge[];
  fragments: ChatFragment[];
}

const str = (v: unknown): string => (typeof v === 'string' ? v : '');

/** Valide et normalise une trame du serveur (forme de studio_core::ChatMessage). */
export function parseMessage(raw: unknown): ChatMessage | null {
  if (typeof raw !== 'object' || raw === null) return null;
  const o = raw as Record<string, unknown>;
  if (typeof o.login !== 'string') return null;
  const badges: ChatBadge[] = [];
  if (Array.isArray(o.badges)) {
    for (const b of o.badges) {
      if (typeof b === 'object' && b !== null) {
        badges.push({ set_id: str((b as Record<string, unknown>).set_id), id: str((b as Record<string, unknown>).id) });
      }
    }
  }
  const fragments: ChatFragment[] = [];
  if (Array.isArray(o.fragments)) {
    for (const f of o.fragments) {
      if (typeof f !== 'object' || f === null) continue;
      const fo = f as Record<string, unknown>;
      if (typeof fo.Text === 'string') fragments.push({ kind: 'text', text: fo.Text });
      else if (typeof fo.Emote === 'object' && fo.Emote !== null) {
        const e = fo.Emote as Record<string, unknown>;
        fragments.push({ kind: 'emote', id: str(e.id), name: str(e.name) });
      } else if (typeof fo.Mention === 'object' && fo.Mention !== null) {
        const m = fo.Mention as Record<string, unknown>;
        fragments.push({ kind: 'mention', login: str(m.login), text: str(m.text) });
      }
    }
  }
  const text = str(o.text);
  if (fragments.length === 0 && text) fragments.push({ kind: 'text', text });
  return {
    id: str(o.id),
    userId: str(o.user_id),
    login: o.login,
    displayName: str(o.display_name) || o.login,
    text,
    badges,
    fragments,
  };
}

// Modèle d'URL documenté dans crates/twitch/src/catalog.rs (static/dark/2.0).
const EMOTE_BASE = 'https://static-cdn.jtvnw.net/emoticons/v2';
const EMOTE_ID = /^[A-Za-z0-9_]+$/;

export function emoteUrl(id: string): string | null {
  return EMOTE_ID.test(id) ? `${EMOTE_BASE}/${id}/static/dark/2.0` : null;
}

function hue(login: string): number {
  let h = 0;
  for (const c of login.toLowerCase()) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  return e;
}

function badgeText(setId: string, key: string): HTMLSpanElement {
  const t = el('span', 'badge-texte');
  t.textContent = (setId.charAt(0) || '?').toUpperCase();
  t.title = setId;
  t.dataset.badge = key;
  return t;
}

function badgeImage(setId: string, key: string, url: string): HTMLImageElement {
  const i = el('img', 'badge');
  i.src = url;
  i.alt = setId;
  i.title = setId;
  i.decoding = 'async';
  i.draggable = false;
  i.referrerPolicy = 'no-referrer';
  i.addEventListener('error', () => i.replaceWith(badgeText(setId, key)), { once: true });
  return i;
}

export function renderMessage(
  m: ChatMessage,
  catalog: ReadonlyMap<string, string>,
  onImageLoad: () => void,
): HTMLElement {
  const root = el('article', 'm');
  root.tabIndex = 0;
  root.dataset.id = m.id;
  root.dataset.login = m.login.toLowerCase();
  root.dataset.userId = m.userId;
  root.dataset.name = m.displayName;

  if (m.badges.length) {
    const wrap = el('span', 'badges');
    for (const b of m.badges) {
      const key = `${b.set_id}/${b.id}`;
      const url = catalog.get(key);
      wrap.append(url ? badgeImage(b.set_id, key, url) : badgeText(b.set_id, key));
    }
    root.append(wrap);
  }
  const nom = el('span', 'nom');
  nom.textContent = m.displayName;
  // La teinte vient du pseudo ; saturation et luminosite sont des jetons de la feuille (clair et sombre) : aucune couleur litterale dans le CSS (cahier A3).
  nom.style.setProperty('--nom', `hsl(${hue(m.login)} var(--nom-s) var(--nom-l))`);
  root.append(nom);

  for (const f of m.fragments) {
    if (f.kind === 'text') {
      root.append(document.createTextNode(f.text));
    } else if (f.kind === 'mention') {
      const s = el('span', 'mention');
      s.textContent = f.text;
      root.append(s);
    } else {
      const url = emoteUrl(f.id);
      if (!url) {
        root.append(document.createTextNode(f.name));
        continue;
      }
      const i = el('img', 'emote');
      i.alt = f.name;
      i.title = f.name;
      i.decoding = 'async';
      i.draggable = false;
      i.referrerPolicy = 'no-referrer';
      i.addEventListener('load', onImageLoad);
      i.addEventListener('error', () => {
        i.replaceWith(document.createTextNode(f.name));
        onImageLoad();
      }, { once: true });
      i.src = url;
      root.append(i);
    }
  }
  return root;
}

/** Remplace les badges en texte par leur image quand le catalogue arrive après les messages. */
export function upgradeBadges(root: ParentNode, catalog: ReadonlyMap<string, string>): void {
  for (const t of root.querySelectorAll<HTMLElement>('.badge-texte[data-badge]')) {
    const key = t.dataset.badge ?? '';
    const url = catalog.get(key);
    if (url) t.replaceWith(badgeImage(key.split('/')[0] ?? '', key, url));
  }
}
