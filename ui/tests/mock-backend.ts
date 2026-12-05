// Faux serveur de tchat pour les tests Playwright : sert la page construite, /badges et le
// WebSocket avec le même protocole que crates/chat-server. Aucun processus Rust nécessaire.
import { readFileSync } from 'node:fs';
import { createServer, type IncomingMessage, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { WebSocketServer, type WebSocket } from 'ws';

export const TOKEN = '0123456789abcdef0123456789abcdef';

const here = dirname(fileURLToPath(import.meta.url));
const srcDir = resolve(here, '../../crates/chat-server/src');

export type Frame = Record<string, unknown>;

export interface ChatMsg {
  id: string;
  user_id: string;
  login: string;
  display_name: string;
  text: string;
  badges: { set_id: string; id: string; info: string }[];
  fragments: (
    | { Text: string }
    | { Emote: { id: string; name: string } }
    | { Mention: { login: string; text: string } }
  )[];
}

export function msg(login: string, text: string, extra: Partial<ChatMsg> = {}): ChatMsg {
  return {
    id: `id-${login}-${Math.random().toString(36).slice(2)}`,
    user_id: `uid-${login}`,
    login,
    display_name: login.charAt(0).toUpperCase() + login.slice(1),
    text,
    badges: [],
    fragments: [{ Text: text }],
    ...extra,
  };
}

export class MockBackend {
  readonly received: Frame[] = [];
  badges: Record<string, string> = {};
  connections = 0;
  /** Horodatage (ms) de chaque connexion acceptée. */
  connectTimes: number[] = [];
  /** Délai avant chaque réponse à une action (simule un serveur lent). */
  replyDelayMs = 0;
  /** Ferme chaque connexion dès qu'elle est acceptée. */
  closeOnAccept = false;
  /** Refuse les mises à niveau WebSocket (401), pour garder la page déconnectée. */
  refuseUpgrades = false;
  /** Jeton accepté ; le changer simule une relance de l'application PC (nouveau jeton à chaque lancement). */
  validToken = TOKEN;
  wsAttempts = 0;
  badgeRequests = 0;
  pageRequests: string[] = [];
  /** Réponse à une action ; par défaut `{ok:true}`. */
  responder: (frame: Frame) => Frame = () => ({ ok: true });
  private http: Server;
  private wss: WebSocketServer;
  private sockets = new Set<WebSocket>();
  origin = '';

  constructor() {
    this.http = createServer((req, res) => this.route(req, res));
    this.wss = new WebSocketServer({ noServer: true });
    this.http.on('upgrade', (req, socket, head) => {
      const url = new URL(req.url ?? '/', 'http://x');
      if (this.refuseUpgrades || url.pathname !== '/ws' || url.searchParams.get('t') !== this.validToken) {
        if (url.pathname === '/ws') this.wsAttempts += 1;
        socket.write('HTTP/1.1 401 Unauthorized\r\nConnection: close\r\n\r\n');
        socket.destroy();
        return;
      }
      this.wss.handleUpgrade(req, socket, head, (ws) => this.accept(ws));
    });
  }

  private route(req: IncomingMessage, res: import('node:http').ServerResponse) {
    const url = new URL(req.url ?? '/', 'http://x');
    const ok = url.searchParams.get('t') === this.validToken;
    if (url.pathname === '/' && !ok && url.searchParams.get('notoken') !== '1') {
      res.writeHead(401).end();
      return;
    }
    if (url.pathname === '/') {
      this.pageRequests.push(req.url ?? '');
      const csp = readFileSync(resolve(srcDir, 'page.csp'), 'utf8').trim();
      res.writeHead(200, {
        'content-type': 'text/html; charset=utf-8',
        'content-security-policy': csp,
        'cache-control': 'no-store',
      });
      res.end(readFileSync(resolve(srcDir, 'page.html')));
      return;
    }
    if (url.pathname === '/badges') {
      if (!ok) {
        res.writeHead(401).end();
        return;
      }
      this.badgeRequests += 1;
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify(this.badges));
      return;
    }
    res.writeHead(404).end();
  }

  private accept(ws: WebSocket) {
    this.connections += 1;
    this.connectTimes.push(Date.now());
    if (this.closeOnAccept) {
      ws.close(1012);
      return;
    }
    this.sockets.add(ws);
    ws.on('close', () => this.sockets.delete(ws));
    ws.on('message', (data) => {
      const frame = JSON.parse(data.toString()) as Frame;
      this.received.push(frame);
      const reply = JSON.stringify(this.responder(frame));
      if (this.replyDelayMs > 0) setTimeout(() => ws.readyState === ws.OPEN && ws.send(reply), this.replyDelayMs);
      else ws.send(reply);
    });
  }

  async start(): Promise<void> {
    await new Promise<void>((r) => this.http.listen(0, '127.0.0.1', r));
    this.origin = `http://127.0.0.1:${(this.http.address() as AddressInfo).port}`;
  }

  url(extra = ''): string {
    return `${this.origin}/?t=${TOKEN}${extra}`;
  }

  push(m: ChatMsg): void {
    const text = JSON.stringify(m);
    for (const s of this.sockets) s.send(text);
  }

  /** Envoie un texte brut tel quel (trame mal formée). */
  pushRaw(text: string): void {
    for (const s of this.sockets) s.send(text);
  }

  closeAll(): void {
    for (const s of this.sockets) s.close(1012);
  }

  get socketCount(): number {
    return this.sockets.size;
  }

  actions(name: string): Frame[] {
    return this.received.filter((f) => f.action === name);
  }

  async stop(): Promise<void> {
    for (const s of this.sockets) s.terminate();
    this.wss.close();
    await new Promise<void>((r) => this.http.close(() => r()));
  }
}
