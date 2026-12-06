// Contrat entre la fenêtre principale et le backend (Tauri, tâche 12).
//
// La fenêtre ne parle au backend que par l'interface `Api`. Deux implémentations :
//  - `mockApi` : en mémoire, utilisée par les tests et par l'aperçu `npm run dev:main` ;
//  - `tauriApi` : appelle `window.__TAURI__.core.invoke(<commande>, <arguments>)`
//    (`app.withGlobalTauri` vaut true dans src-tauri/tauri.conf.json). Elle est testée contre un faux
//    `invoke` (noms de commandes, clés d'arguments, erreurs) ; son essai contre un vrai Tauri reste
//    à faire sous Windows (porte humaine).
//
// Les types de scène reflètent crates/core/src/scene.rs (coordonnées normalisées 0..1) ;
// la conversion serde est dans crates/app/src/dto.rs
// (ItemKind::Countdown(Countdown { target: SystemTime }) <-> { type: 'Countdown', targetUnixSecs }).
//
// Erreurs : le backend rejette avec l'objet `{ code, message }` (CommandError, crates/app/src/error.rs),
// que `tauriApi` transforme en `ApiError` (le message français et le code sont conservés).

/** Erreur d'une commande : `message` est affichable tel quel, `code` est stable (`webcam_absente`, `non_connecte`...). */
export class ApiError extends Error {
  readonly code: string;
  constructor(message: string, code = '') {
    super(message);
    this.name = 'ApiError';
    this.code = code;
  }
}

const GENERIC_ERROR = 'Une erreur est survenue';

/** Message affichable d'une erreur quelconque (Error, texte, objet `{ message }` du backend). */
export function errorMessage(e: unknown): string {
  if (e instanceof Error) return e.message || GENERIC_ERROR;
  if (typeof e === 'string') return e || GENERIC_ERROR;
  if (e !== null && typeof e === 'object') {
    const m = (e as { message?: unknown }).message;
    if (typeof m === 'string' && m) return m;
  }
  return GENERIC_ERROR;
}

/** Code d'une erreur du backend, ou chaîne vide. */
export function errorCode(e: unknown): string {
  if (e instanceof ApiError) return e.code;
  if (e !== null && typeof e === 'object') {
    const c = (e as { code?: unknown }).code;
    if (typeof c === 'string') return c;
  }
  return '';
}

/** Convertit tout rejet en `ApiError` (les `Error` existantes passent telles quelles). */
export function toError(e: unknown): Error {
  if (e instanceof Error) return e;
  return new ApiError(errorMessage(e), errorCode(e));
}

export type Channel = 'Mic' | 'Desktop';

export interface Transform {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type ItemKind =
  | { type: 'Screen' }
  | { type: 'Webcam' }
  | { type: 'Text'; text: string }
  /** `targetUnixSecs` 0 = non définie (UNIX_EPOCH côté Rust) : affichée 00:00. */
  | { type: 'Countdown'; targetUnixSecs: number };

export interface SceneItem {
  kind: ItemKind;
  transform: Transform;
  /** Webcam en miroir (retournée horizontalement) ; absent ou faux : image normale. */
  mirror?: boolean;
}

export interface Scene {
  name: string;
  items: SceneItem[];
}

export interface EngineStats {
  bitrateKbps: number;
  droppedFrames: number;
  /** `null` : mesure indisponible, affichée « indisponible » (jamais 0). */
  fps: number | null;
  cpuPct: number | null;
  gpuPct: number | null;
}

export interface StatsSnapshot {
  /** `null` quand Twitch ne le donne pas : affiché « inconnu ». */
  viewers: number | null;
  uptimeSecs: number;
  engine: EngineStats;
}

export interface Status {
  streaming: boolean;
  webcamPresent: boolean;
  loggedIn: boolean;
  /** Scène actuellement à l'antenne, `null` si aucune : l'interface l'affiche au démarrage sans appeler apply_scene. */
  currentScene: string | null;
  /** Avertissement français à montrer (fichier de scènes rétabli, moteur simulé) ; absent s'il n'y en a pas. */
  warning?: string;
}

/** Jumelage du tchat de l'iPad : adresse à ouvrir dans Safari et code QR (SVG produit par le backend, jamais cru). */
export interface ChatPairing {
  url: string;
  qrSvg: string;
}

/** Configuration du premier lancement. `configured` vaut false tant que l'identifiant client ou la chaîne manque. */
export interface Config {
  clientId: string;
  channelLogin: string;
  configured: boolean;
  warning?: string;
}

/** Réponse de `get_preview` : une image JPEG en base64 pour l'élément `item`, ou rien pour l'instant, ou la raison de la coupure (`off`). */
export interface Preview {
  item?: number;
  jpeg?: string;
  off?: string;
  /** Cet élément ne peut pas être prévisualisé (raison en français) ; le flux Twitch n'est pas concerné. */
  unavailable?: string;
}

/** Réponse de `list_microphones` : micros vus par libobs et micro choisi (`null` : défaut de Windows). */
export interface Microphones {
  devices: string[];
  selected: string | null;
}

/** Réponse de `get_levels` : niveaux en direct (0 à 1) et état muet ; `available` faux si le moteur ne mesure rien. */
export interface Levels {
  available: boolean;
  mic: number;
  desktop: number;
  micMuted: boolean;
  desktopMuted: boolean;
}

/** Réponse de `list_webcams` : caméras vues par libobs et caméra choisie (`null` : automatique). */
export interface Webcams {
  devices: string[];
  selected: string | null;
}

/** Flux d'autorisation par code d'appareil de Twitch (aucun secret dans l'interface). */
export interface DeviceCode {
  userCode: string;
  verificationUri: string;
}

/** `pending` : continuer d'interroger ; `done` : connecté ; `expired` et `denied` : recommencer. */
export interface LoginPoll {
  state: 'pending' | 'done' | 'expired' | 'denied';
}

export interface Api {
  /** Commande `list_scenes` -> Scene[] */
  listScenes(): Promise<Scene[]>;
  /** Commande `apply_scene { name }` : met la scène à l'antenne. */
  applyScene(name: string): Promise<void>;
  /** Commande `save_scene { scene }` : enregistre la scène modifiée (et la ré-applique si elle est active). */
  saveScene(scene: Scene): Promise<void>;
  /** Commande `get_volume { channel }` -> 0..1 */
  getVolume(channel: Channel): Promise<number>;
  /** Commande `set_volume { channel, v }` avec v dans 0..1 */
  setVolume(channel: Channel, v: number): Promise<void>;
  /** Commande `start_stream` */
  startStream(): Promise<void>;
  /** Commande `stop_stream` */
  stopStream(): Promise<void>;
  /** Commande `get_stats` -> StatsSnapshot */
  getStats(): Promise<StatsSnapshot>;
  /** Commande `get_status` -> Status */
  getStatus(): Promise<Status>;
  /** Commande `login_start` -> DeviceCode */
  loginStart(): Promise<DeviceCode>;
  /** Commande `login_poll` -> LoginPoll */
  loginPoll(): Promise<LoginPoll>;
  /** Commande `chat_pairing` -> ChatPairing (démarre le tchat s'il ne l'est pas ; erreurs `non_connecte`, `tchat_port`...) */
  chatPairing(): Promise<ChatPairing>;
  /** Commande `get_config` -> Config */
  getConfig(): Promise<Config>;
  /** Commande `set_config { clientId, channelLogin }` : enregistre la configuration (une seule fois). */
  setConfig(clientId: string, channelLogin: string): Promise<void>;
  /** Commande `update_config { clientId, channelLogin }` : modifie la configuration enregistrée (refusée pendant un direct). Vrai si la connexion Twitch a été coupée (identifiant changé). */
  updateConfig(clientId: string, channelLogin: string): Promise<boolean>;
  /** Commande `get_preview { item, reset }` : image réduite d'un écran ou d'une webcam de la scène à l'antenne (`reset` rallume un aperçu coupé). */
  getPreview(item: number, reset: boolean): Promise<Preview>;
  /** Commande `list_webcams` -> Webcams */
  listWebcams(): Promise<Webcams>;
  /** Commande `set_webcam { name }` : choisit la caméra pour toutes les scènes (`null` : automatique, caméra physique d'abord). */
  setWebcam(name: string | null): Promise<void>;
  /** Commande `list_microphones` -> Microphones */
  listMicrophones(): Promise<Microphones>;
  /** Commande `set_microphone { name }` : choisit le micro pour toutes les scènes (`null` : défaut de Windows). */
  setMicrophone(name: string | null): Promise<void>;
  /** Commande `set_muted { channel, muted }` */
  setMuted(channel: Channel, muted: boolean): Promise<void>;
  /** Commande `get_levels` -> Levels */
  getLevels(): Promise<Levels>;
  /** Commande `open_preview_window` : ouvre (ou ramène au premier plan) la fenêtre d'aperçu natif, dessinée par le GPU. */
  openPreviewWindow(): Promise<void>;
  /** Commande `close_preview_window` : referme cette fenêtre (jamais l'application ni le direct). */
  closePreviewWindow(): Promise<void>;
  /** Quitte l'application après avoir arrêté le direct (fermeture confirmée pendant la diffusion). */
  quitAfterStop(): Promise<void>;
  /** `handler` est appelé quand la fenêtre demande à se fermer pendant le direct (la fermeture est suspendue). */
  onCloseRequested(handler: () => void): void;
}

/** Nom de l'événement émis par l'enveloppe (src-tauri/src/lib.rs, `CLOSE_REQUESTED_EVENT`). */
export const CLOSE_REQUESTED_EVENT = 'fermeture-demandee';

// ---------------------------------------------------------------------------------------------
// Tauri

export interface TauriGlobal {
  core: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> };
  event?: { listen(name: string, handler: (e: unknown) => void): Promise<unknown> };
}

/**
 * Appelle `window.__TAURI__.core.invoke`, présent si `app.withGlobalTauri` vaut true.
 * Tauri convertit les clés camelCase des arguments en paramètres snake_case de Rust
 * (`{ clientId }` -> `client_id`) ; les noms de commandes sont ceux des fonctions Rust.
 */
export function tauriApi(tauri: TauriGlobal): Api {
  const call = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
    // Un appel qui échoue de façon synchrone (invoke absent) devient aussi un rejet normal.
    new Promise<T>((resolve) => resolve(tauri.core.invoke<T>(cmd, args))).catch((e: unknown) => {
      throw toError(e);
    });
  return {
    listScenes: () => call('list_scenes'),
    applyScene: (name) => call('apply_scene', { name }),
    saveScene: (scene) => call('save_scene', { scene }),
    getVolume: (channel) => call('get_volume', { channel }),
    setVolume: (channel, v) => call('set_volume', { channel, v }),
    startStream: () => call('start_stream'),
    stopStream: () => call('stop_stream'),
    getStats: () => call('get_stats'),
    getStatus: () => call('get_status'),
    loginStart: () => call('login_start'),
    loginPoll: () => call('login_poll'),
    chatPairing: () => call('chat_pairing'),
    getConfig: () => call('get_config'),
    setConfig: (clientId, channelLogin) => call('set_config', { clientId, channelLogin }),
    updateConfig: (clientId, channelLogin) => call('update_config', { clientId, channelLogin }),
    getPreview: (item, reset) => call('get_preview', { item, reset }),
    listWebcams: () => call('list_webcams'),
    setWebcam: (name) => call('set_webcam', { name }),
    listMicrophones: () => call('list_microphones'),
    setMicrophone: (name) => call('set_microphone', { name }),
    setMuted: (channel, muted) => call('set_muted', { channel, muted }),
    getLevels: () => call('get_levels'),
    openPreviewWindow: () => call('open_preview_window'),
    closePreviewWindow: () => call('close_preview_window'),
    quitAfterStop: () => call('quit_after_stop'),
    onCloseRequested: (handler) => {
      // Sans écoute possible (permission refusée, API absente), la fermeture reste suspendue côté Rust :
      // l'erreur est avalée ici car l'interface n'a rien d'autre à faire.
      void new Promise((resolve) => resolve(tauri.event?.listen(CLOSE_REQUESTED_EVENT, () => handler()))).catch(() => undefined);
    },
  };
}

// ---------------------------------------------------------------------------------------------
// Mock

export interface MockCall {
  cmd: string;
  args: unknown;
}

export interface MockOptions {
  webcamPresent?: boolean;
  loggedIn?: boolean;
  /** `null` : viewers inconnus. */
  viewers?: number | null;
  /** Nombre d'interrogations `login_poll` avant `done`. */
  pollsBeforeDone?: number;
  /** Scène à l'antenne au démarrage (`null` : aucune). */
  currentScene?: string | null;
  /** Délai simulé des commandes de direct (ms). */
  latencyMs?: number;
  /** Premier get_status en échec (test du chargement malgré un état indisponible). */
  failFirstStatus?: boolean;
  /** Avertissement renvoyé par get_status. */
  warning?: string;
  /** Configuration déjà faite (false : formulaire du premier lancement). */
  configured?: boolean;
  /** `chat_pairing` en échec avec ce message. */
  pairingError?: string;
  /** Avertissement renvoyé par get_config (fichier de configuration illisible). */
  configWarning?: string;
  /** Mesures du moteur absentes (fps, CPU, GPU). */
  mesuresIndisponibles?: boolean;
}

export interface MockApi extends Api {
  calls: MockCall[];
  /** Pour les tests : change l'état simulé du matériel. */
  setWebcamPresent(v: boolean): void;
  /** Pour les tests : le backend coupe l'aperçu avec cette raison (`null` : il fonctionne). */
  setPreviewOff(reason: string | null): void;
  /** Pour les tests : l'aperçu de la webcam est impossible avec cette raison (`null` : possible). */
  setPreviewUnavailable(reason: string | null): void;
  /** Pour les tests : l'ouverture de la fenêtre d'aperçu échoue avec ce message (`null` : elle réussit). */
  setPreviewWindowError(message: string | null): void;
  /** Pour les tests : le moteur mesure (ou non) les niveaux ; `mic` et `desktop` valent 0 à 1. */
  setLevels(levels: { available: boolean; mic: number; desktop: number }): void;
  /** Simule la demande de fermeture de la fenêtre pendant le direct. */
  requestClose(): void;
}

/** Drapeau de construction (esbuild define) : vrai pour `dev:main` et les tests, faux pour la production. */
declare const __MOCK__: boolean;

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

function defaultScenes(nowSecs: number): Scene[] {
  const full = { x: 0, y: 0, w: 1, h: 1 };
  return [
    {
      name: 'Démarrage',
      items: [
        { kind: { type: 'Countdown', targetUnixSecs: nowSecs + 300 }, transform: { x: 0.25, y: 0.4, w: 0.5, h: 0.2 } },
        { kind: { type: 'Text', text: 'La session commence bientôt' }, transform: { x: 0.1, y: 0.2, w: 0.8, h: 0.15 } },
      ],
    },
    { name: 'Jeu', items: [{ kind: { type: 'Screen' }, transform: full }] },
    {
      name: 'Jeu + Webcam',
      items: [
        { kind: { type: 'Screen' }, transform: full },
        { kind: { type: 'Webcam' }, transform: { x: 0.72, y: 0.7, w: 0.26, h: 0.26 } },
      ],
    },
    { name: 'Webcam', items: [{ kind: { type: 'Webcam' }, transform: full }] },
    {
      name: 'Fin',
      items: [{ kind: { type: 'Text', text: "Merci d'avoir regardé" }, transform: { x: 0.1, y: 0.4, w: 0.8, h: 0.2 } }],
    },
  ];
}

export function createMockApi(opts: MockOptions = {}): MockApi {
  const o = { webcamPresent: true, loggedIn: true, viewers: 42 as number | null, pollsBeforeDone: 2, currentScene: 'Démarrage' as string | null, latencyMs: 0, failFirstStatus: false, configured: true, ...opts };
  let config: Config = { clientId: o.configured ? 'abc123' : '', channelLogin: o.configured ? 'moncanal' : '', configured: o.configured, ...(o.configWarning ? { warning: o.configWarning } : {}) };
  let statusFailures = o.failFirstStatus ? 1 : 0;
  let current = o.currentScene;
  const wait = () => (o.latencyMs > 0 ? new Promise<void>((r) => setTimeout(r, o.latencyMs)) : Promise.resolve());
  let scenes = defaultScenes(Math.floor(Date.now() / 1000));
  const volumes: Record<Channel, number> = { Mic: 0.8, Desktop: 0.6 };
  let streaming = false;
  let startedAt = 0;
  let polls = 0;
  let loggedIn = o.loggedIn;
  let webcam = o.webcamPresent;
  let previewOff: string | null = null;
  let previewUnavailable: string | null = null;
  let previewWindowError: string | null = null;
  let micChoice: string | null = null;
  const muted: Record<Channel, boolean> = { Mic: false, Desktop: false };
  let mockLevels = { available: true, mic: 0.5, desktop: 0.25 };
  let webcamChoice: string | null = null;
  const calls: MockCall[] = [];
  let closeHandler: (() => void) | null = null;
  const log = (cmd: string, args?: unknown) => calls.push({ cmd, args: args === undefined ? null : clone(args) });

  return {
    calls,
    setPreviewOff: (reason) => {
      previewOff = reason;
    },
    setPreviewUnavailable: (reason) => {
      previewUnavailable = reason;
    },
    setPreviewWindowError: (message) => {
      previewWindowError = message;
    },
    setLevels: (l) => {
      mockLevels = l;
    },
    async listMicrophones() {
      log('list_microphones');
      return { devices: ['Microphone (Realtek Audio)', 'Microphone (NVIDIA Broadcast)'], selected: micChoice };
    },
    async setMicrophone(name) {
      log('set_microphone', { name });
      micChoice = name;
    },
    async setMuted(channel, m) {
      log('set_muted', { channel, muted: m });
      muted[channel] = m;
    },
    async getLevels() {
      return { available: mockLevels.available, mic: muted.Mic ? 0 : mockLevels.mic, desktop: muted.Desktop ? 0 : mockLevels.desktop, micMuted: muted.Mic, desktopMuted: muted.Desktop };
    },
    async openPreviewWindow() {
      log('open_preview_window');
      if (previewWindowError) throw new ApiError(previewWindowError, 'apercu_natif');
    },
    async closePreviewWindow() {
      log('close_preview_window');
    },
    async listWebcams() {
      log('list_webcams');
      return { devices: ['Elgato Facecam', 'Facecam corrigée (Caméra virtuelle Windows)'], selected: webcamChoice };
    },
    async setWebcam(name) {
      log('set_webcam', { name });
      webcamChoice = name;
    },
    async getPreview(item, reset) {
      log('get_preview', { item, reset });
      if (previewOff) return { off: previewOff };
      if (previewUnavailable && scenes.find((s) => s.name === current)?.items[item]?.kind.type === 'Webcam') return { item, unavailable: previewUnavailable };
      // Plus petit JPEG valide (1 pixel) : suffit à montrer le chemin complet côté interface.
      return { item, jpeg: '/9j/4AAQSkZJRgABAQEASABIAAD/2wBDAP//////////////////////////////////////////////////////////////////////////////////////wgALCAABAAEBAREA/8QAFBABAAAAAAAAAAAAAAAAAAAAAP/aAAgBAQABPxA=' };
    },
    setWebcamPresent: (v) => {
      webcam = v;
    },
    requestClose: () => closeHandler?.(),
    onCloseRequested(handler) {
      closeHandler = handler;
    },
    async quitAfterStop() {
      log('quit_after_stop');
      streaming = false;
    },
    async listScenes() {
      log('list_scenes');
      return clone(scenes);
    },
    async applyScene(name) {
      log('apply_scene', { name });
      current = name;
    },
    async saveScene(scene) {
      log('save_scene', { scene });
      scenes = scenes.map((s) => (s.name === scene.name ? clone(scene) : s));
    },
    async getVolume(channel) {
      log('get_volume', { channel });
      return volumes[channel];
    },
    async setVolume(channel, v) {
      log('set_volume', { channel, v });
      volumes[channel] = v;
    },
    async startStream() {
      log('start_stream');
      await wait();
      streaming = true;
      startedAt = Date.now();
    },
    async stopStream() {
      log('stop_stream');
      await wait();
      streaming = false;
    },
    async getStats() {
      log('get_stats');
      return {
        viewers: o.viewers,
        uptimeSecs: streaming ? Math.floor((Date.now() - startedAt) / 1000) : 0,
        engine: streaming && o.mesuresIndisponibles
          ? { bitrateKbps: 6000, droppedFrames: 3, fps: null, cpuPct: null, gpuPct: null }
          : streaming
          ? { bitrateKbps: 6000, droppedFrames: 3, fps: 60, cpuPct: 18, gpuPct: 32 }
          : { bitrateKbps: 0, droppedFrames: 0, fps: 0, cpuPct: 4, gpuPct: 2 },
      };
    },
    async getStatus() {
      log('get_status');
      if (statusFailures > 0) {
        statusFailures -= 1;
        throw new Error('État indisponible');
      }
      return { streaming, webcamPresent: webcam, loggedIn, currentScene: current, ...(o.warning ? { warning: o.warning } : {}) };
    },
    async loginStart() {
      log('login_start');
      polls = 0;
      return { userCode: 'ABCD-EFGH', verificationUri: 'https://www.twitch.tv/activate' };
    },
    async loginPoll() {
      log('login_poll');
      polls += 1;
      if (polls >= o.pollsBeforeDone) {
        loggedIn = true;
        return { state: 'done' };
      }
      return { state: 'pending' };
    },
    async chatPairing() {
      log('chat_pairing');
      await wait();
      if (o.pairingError) throw new ApiError(o.pairingError, 'non_connecte');
      return {
        url: 'http://192.168.1.20:7878/?t=0123456789abcdef0123456789abcdef',
        qrSvg: '<?xml version="1.0" encoding="UTF-8" standalone="yes"?><svg xmlns="http://www.w3.org/2000/svg" version="1.1" width="60" height="60" viewBox="0 0 60 60" shape-rendering="crispEdges"><path d="M0 0h60v60H0z" fill="#fff"/><path fill="#000" d="M6 6h18v18H6zM36 6h18v18H36zM6 36h18v18H6zM30 30h6v6h-6zM42 36h12v6H42zM36 48h6v6h-6z"/></svg>',
      };
    },
    async getConfig() {
      log('get_config');
      return clone(config);
    },
    async setConfig(clientId, channelLogin) {
      log('set_config', { clientId, channelLogin });
      if (!clientId.trim()) throw new ApiError("L'identifiant client Twitch est obligatoire.", 'configuration_invalide');
      if (!channelLogin.trim()) throw new ApiError('Le nom de la chaîne Twitch est obligatoire.', 'configuration_invalide');
      config = { clientId: clientId.trim(), channelLogin: channelLogin.trim().toLowerCase(), configured: true };
    },
    async updateConfig(clientId, channelLogin) {
      log('update_config', { clientId, channelLogin });
      if (streaming) throw new ApiError("Arrêtez le direct avant de modifier l'identifiant ou la chaîne.", 'en_direct');
      if (!clientId.trim()) throw new ApiError("L'identifiant client Twitch est obligatoire.", 'configuration_invalide');
      if (!channelLogin.trim()) throw new ApiError('Le nom de la chaîne Twitch est obligatoire.', 'configuration_invalide');
      const changed = config.clientId !== clientId.trim();
      config = { clientId: clientId.trim(), channelLogin: channelLogin.trim().toLowerCase(), configured: true };
      if (changed) loggedIn = false;
      return changed;
    },
  };
}

/**
 * Choisit l'implémentation : Tauri si `window.__TAURI__` existe. Le mock n'existe que dans les
 * constructions de développement et de test (`__MOCK__`) ; en production, sans Tauri, on rend `null`
 * et l'interface affiche une erreur bloquante au lieu d'une fausse interface qui semble fonctionner.
 */
export function selectApi(): Api | null {
  const tauri = (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
  if (tauri?.core?.invoke) return tauriApi(tauri);
  if (__MOCK__) {
    const q = new URLSearchParams(location.search);
    const viewers = q.get('viewers');
    const scene = q.get('scene');
    const latency = q.get('latence');
    const mock = createMockApi({
      webcamPresent: q.get('webcam') !== '0',
      loggedIn: q.get('login') !== '0',
      viewers: viewers === 'null' ? null : viewers ? Number(viewers) : 42,
      currentScene: scene === 'aucune' ? null : (scene ?? 'Démarrage'),
      failFirstStatus: q.get('statutEchec') === '1',
      warning: q.get('avertissement') === '1' ? 'Version de développement : le moteur est simulé, rien n\'est diffusé.' : undefined,
      configured: q.get('config') !== '0',
      configWarning: q.get('configavert') === '1' ? 'Le fichier de configuration était illisible : saisissez de nouveau les informations.' : undefined,
      mesuresIndisponibles: q.get('mesures') === 'nd',
      pairingError: q.get('ipad') === 'erreur' ? 'Connexion à Twitch nécessaire : connectez-vous d\'abord.' : undefined,
      latencyMs: latency ? Number(latency) : 0,
    });
    // Observation par les tests et l'aperçu : journal des appels et réglages du faux matériel.
    (window as unknown as { __mock: MockApi }).__mock = mock;
    return mock;
  }
  return null;
}
