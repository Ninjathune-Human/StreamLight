// Connexion WebSocket au serveur de tchat : reconnexion avec attente croissante,
// réponses aux actions appariées dans l'ordre d'envoi (le serveur répond une fois par trame).

/** `refusee` : le jeton de la page n'est plus accepté (l'application PC a été relancée) ; plus aucune tentative. */
export type ConnState = 'connexion' | 'connecte' | 'reconnexion' | 'refusee';

export interface Reply {
  ok: boolean;
  error?: string;
}

interface Pending {
  resolve: (r: Reply) => void;
  done: boolean;
}

export interface NetHandlers {
  onState(state: ConnState): void;
  onMessage(raw: unknown): void;
  onOpen(): void;
}

const BACKOFF_FIRST_MS = 500;
const BACKOFF_MAX_MS = 8000;
/** Échecs d'ouverture consécutifs avant de tester le jeton par HTTP. */
const PROBE_AFTER_FAILURES = 3;
const REPLY_TIMEOUT_MS = 10_000;
/** Durée d'ouverture continue avant de considérer la connexion stable et de repartir de la petite attente. */
const STABLE_AFTER_MS = 5000;

/** Attente avant la tentative `attempt` (0, 1, 2...) : 500 ms, doublée à chaque échec, plafonnée à 8 s. */
export function backoffDelay(attempt: number): number {
  return Math.min(BACKOFF_FIRST_MS * 2 ** attempt, BACKOFF_MAX_MS);
}

export class Connection {
  private ws: WebSocket | null = null;
  private pending: Pending[] = [];
  private attempt = 0;
  /** Sockets fermées sans jamais s'être ouvertes, de suite. */
  private failures = 0;
  private timer: number | undefined;
  private stableTimer: number | undefined;

  constructor(
    private readonly token: string,
    private readonly h: NetHandlers,
  ) {}

  start(): void {
    this.open();
  }

  get isOpen(): boolean {
    return this.ws?.readyState === WebSocket.OPEN;
  }

  send(frame: Record<string, unknown>): Promise<Reply> {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) {
      return Promise.resolve({ ok: false, error: 'Pas de connexion au serveur' });
    }
    return new Promise<Reply>((resolve) => {
      const entry: Pending = { resolve, done: false };
      this.pending.push(entry);
      const t = window.setTimeout(() => {
        if (!entry.done) {
          entry.done = true;
          resolve({ ok: false, error: 'Le serveur ne répond pas' });
        }
      }, REPLY_TIMEOUT_MS);
      const finish = entry.resolve;
      entry.resolve = (r) => {
        window.clearTimeout(t);
        finish(r);
      };
      ws.send(JSON.stringify(frame));
    });
  }

  private scheduleOpen(): void {
    const delay = backoffDelay(this.attempt);
    this.attempt += 1;
    this.timer = window.setTimeout(() => this.open(), delay);
  }

  private open(): void {
    const proto = location.protocol === 'https:' ? 'wss://' : 'ws://';
    const ws = new WebSocket(`${proto}${location.host}/ws?t=${encodeURIComponent(this.token)}`);
    this.ws = ws;
    let opened = false;
    ws.onopen = () => {
      opened = true;
      this.failures = 0;
      // Une connexion qui retombe aussitôt ne remet pas l'attente à zéro.
      window.clearTimeout(this.stableTimer);
      this.stableTimer = window.setTimeout(() => {
        this.attempt = 0;
      }, STABLE_AFTER_MS);
      this.h.onState('connecte');
      this.h.onOpen();
    };
    ws.onmessage = (e) => {
      if (typeof e.data !== 'string') return;
      let v: unknown;
      try {
        v = JSON.parse(e.data);
      } catch {
        return;
      }
      if (typeof v !== 'object' || v === null) return;
      const o = v as Record<string, unknown>;
      if (typeof o.ok === 'boolean') {
        const p = this.pending.shift();
        if (p && !p.done) {
          p.done = true;
          p.resolve({ ok: o.ok, error: typeof o.error === 'string' ? o.error : undefined });
        }
        return;
      }
      this.h.onMessage(v);
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      window.clearTimeout(this.stableTimer);
      for (const p of this.pending.splice(0)) {
        if (!p.done) {
          p.done = true;
          p.resolve({ ok: false, error: 'Connexion perdue' });
        }
      }
      this.h.onState('reconnexion');
      this.failures = opened ? 0 : this.failures + 1;
      if (this.failures >= PROBE_AFTER_FAILURES) {
        // Plusieurs ouvertures de suite sans succès : le jeton est peut-être périmé (nouveau jeton à chaque
        // lancement de l'application PC). Un 401 ou 403 sur une requête HTTP le confirme.
        this.failures = 0;
        void probeToken(this.token).then((refused) => {
          if (refused) this.h.onState('refusee');
          else this.scheduleOpen();
        });
        return;
      }
      this.scheduleOpen();
    };
  }
}

/** Vrai si le serveur répond 401 ou 403 au jeton ; faux pour toute autre réponse ou une panne réseau. */
async function probeToken(token: string): Promise<boolean> {
  try {
    const r = await fetch(`/badges?t=${encodeURIComponent(token)}`, { cache: 'no-store' });
    return r.status === 401 || r.status === 403;
  } catch {
    return false;
  }
}

const BADGE_HOST = 'https://static-cdn.jtvnw.net/';

/** Catalogue des badges : `"<set_id>/<id>"` vers URL ; les URL hors CDN Twitch sont ignorées. */
export async function fetchBadgeCatalog(token: string): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  try {
    const r = await fetch(`/badges?t=${encodeURIComponent(token)}`, { cache: 'no-store' });
    if (!r.ok) return out;
    const v: unknown = await r.json();
    if (typeof v !== 'object' || v === null) return out;
    for (const [k, u] of Object.entries(v as Record<string, unknown>)) {
      if (typeof u === 'string' && u.startsWith(BADGE_HOST)) out.set(k, u);
    }
  } catch {
    // Catalogue indisponible : les badges restent en texte.
  }
  return out;
}
