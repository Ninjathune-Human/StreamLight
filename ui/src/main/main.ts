import { DEFAULT_CHAT_LAYER, TEXT_SCALE_MAX, TEXT_SCALE_MIN, TEXT_SCALE_STEP, clampTextScale, errorCode, errorMessage, selectApi, toError, type Api, type Channel, type ChatLayer, type SubAlert, type Config, type WebcamImage, type Webcams, type ResultFrame, type Scene, type SceneItem, type StatsSnapshot, type Status, type TextRender, type TextStyle, type ThemeChain, type ThemeInfo, type UpdateInfo, type VideoOutput, TEXT_SIZE_MAX, TEXT_SIZE_MIN } from './api';
import { formatCountdown, formatDuration, minutesFromSeconds, secondsFromMinutes, DEFAULT_MINUTES } from './clock';
import { ArmedConfirm } from './confirm';
import { HANDLES, SNAP_PX, moveRect, resizeRect, snapMove, snapResize, type Handle, type Rect } from './geometry';
import { courbe, etatFlux, type EtatFlux, type Mesure } from './flux';
import { safeSvgDataUrl } from './qr';
import { initProfils } from './profils';
import { CODES_MODIFICATEURS, libelleCombinaison, lire, nomTouche } from './raccourci';
import { sceneDeTouche, vignetteDe } from './vignette';
import { avancerVu, dbDe, etatVuInitial, type EtatVu } from './vumetre';
import { SPLITH_DEFAUT, bornerSplit, bornerSplitH, ecrireSplit, ecrireSplitH, lireSplit, lireSplitH } from './split';
import { currentScene, initialState, reduce, MAX_SCENE_NAME, MAX_TEXT, type Action, type State } from './scenes';

const STATUS_POLL_MS = 2000;
const STATS_POLL_MS = 1000;
const LOGIN_POLL_MS = 2000;
const VOLUME_THROTTLE_MS = 50;
const ALERT_MS = 6000;
/** Une commande qui ne répond pas dans ce délai libère l'interface et signale l'erreur. */
const REQUEST_TIMEOUT_MS = 15000;
/** Sous cette taille (px), les poignées sortent de l'élément pour laisser saisir son corps. */
const SMALL_ITEM_PX = 100;
/** Au-delà de ce déplacement (px), un appui devient un glissement. */
const DRAG_SLOP_PX = 3;
/** Pas des flèches du clavier, en fraction du cadre (Maj : pas large). */
const NUDGE = 0.01;
const NUDGE_LARGE = 0.05;

const $ = <T extends HTMLElement>(id: string): T => {
  const e = document.getElementById(id);
  if (!e) throw new Error(`élément manquant : ${id}`);
  return e as T;
};

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

const kindKey = (it: SceneItem): 'screen' | 'webcam' | 'avatar' | 'text' | 'countdown' | 'background' | 'music' => it.kind.type.toLowerCase() as 'screen';
/** Élément dessiné par le moteur de texte : un texte ou un compte à rebours. */
const isTextual = (it: SceneItem | undefined): it is SceneItem & { kind: { type: 'Text' | 'Countdown' } } => it?.kind.type === 'Text' || it?.kind.type === 'Countdown';
/** Un texte n'a que deux poignées : la largeur du cadre. Sa hauteur suit le texte. */
const TEXT_HANDLES: readonly Handle[] = ['w', 'e'];
const pct = (v: number): string => `${(v * 100).toFixed(4)}%`;

function withTimeout<T>(p: Promise<T>, ms = REQUEST_TIMEOUT_MS): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    const t = window.setTimeout(() => reject(new Error('La commande a mis trop de temps à répondre')), ms);
    p.then(
      (v) => {
        window.clearTimeout(t);
        resolve(v);
      },
      (e: unknown) => {
        window.clearTimeout(t);
        reject(toError(e));
      },
    );
  });
}

function main(): void {
  const found = selectApi();
  if (!found) {
    // Version de production ouverte hors de la fenêtre native : aucune fausse interface.
    $('app').hidden = true;
    $('bloque').hidden = false;
    return;
  }
  const api: Api = found;
  let state: State = initialState();
  let status: Status = { streaming: false, webcamPresent: true, loggedIn: true, currentScene: null, previewDetached: false, outputFormat: '16:9', encoding: 'qualite' };
  let statusKnown = false;
  // Tchat à l'antenne : état commun à toutes les scènes (boîte dans le Plan, rang dans les calques).
  let chat: ChatLayer = { ...DEFAULT_CHAT_LAYER };
  /** Alerte de sub : interrupteur (actif par défaut) et présence de l'alerte livrée. */
  let subAlert: SubAlert = { enabled: true, available: true, reconnectRequired: false };
  let chatSelected = false;
  /** Ligne fixe choisie (Alerte de sub) : surlignée comme Tchat, sans élément sur le Plan. */
  let ligneChoisie: string | null = null;
  const ENCHAINEMENTS: { id: ThemeChain; name: string }[] = [
    { id: 'rubans', name: 'Rubans' },
    { id: 'sable', name: 'Vent de sable' },
    { id: 'lumiere', name: 'Éclat de soleil' },
  ];
  const TRANSITIONS: { id: string | null; name: string }[] = [
    { id: null, name: 'Aucune' },
    { id: 'tuiles', name: 'Tuiles' },
    { id: 'briques', name: 'Briques' },
    { id: 'faisceau', name: 'Faisceau' },
    { id: 'glissement', name: 'Glissement' },
    { id: 'rubans', name: 'Rubans' },
    { id: 'sable', name: 'Vent de sable' },
    { id: 'lumiere', name: 'Éclat de soleil' },
    { id: 'eclipse', name: 'Éclipse' },
    { id: 'mirage', name: 'Mirage' },
    { id: 'arcade-remix', name: 'Arcade Remix' },
  ];
  const transitionNom = (id: string | undefined): string => TRANSITIONS.find((t) => t.id === (id ?? null))?.name ?? 'Aucune';

  const app = $('app');
  const scenesNav = $('scenes');
  const cadre = $('cadre');
  const direct = $('direct');
  const directTexte = $('direct-texte');
  const onAir = $('on-air');

  // ---------------------------------------------------------------- annonces d'erreur

  const alerte = $('alerte');
  let alerteTimer: number | undefined;
  function showError(e: unknown): void {
    alerte.textContent = errorMessage(e);
    alerte.hidden = false;
    window.clearTimeout(alerteTimer);
    alerteTimer = window.setTimeout(() => (alerte.hidden = true), ALERT_MS);
  }

  // ---------------------------------------------------------------- enregistrement des scènes

  // Les enregistrements partent dans l'ordre, un à la fois.
  let saving: Promise<void> = Promise.resolve();
  function persist(): void {
    const scene = currentScene(state);
    if (!scene) return;
    const copy: Scene = JSON.parse(JSON.stringify(scene)) as Scene;
    repaintVignette(copy);
    saving = saving.then(() => api.saveScene(copy)).catch(showError);
  }

  // Texte modifié mais pas encore enregistré : écrit avant tout changement de sélection ou de scène.
  let textDirty = false;
  function flushText(): void {
    if (!textDirty) return;
    textDirty = false;
    persist();
  }

  // Compteur des commandes d'état (démarrer, arrêter, appliquer) : une réponse de get_status
  // demandée avant l'une d'elles est périmée et ignorée.
  let actionSeq = 0;
  async function command<T>(fn: () => Promise<T>): Promise<T> {
    actionSeq += 1;
    try {
      return await withTimeout(fn());
    } finally {
      actionSeq += 1;
    }
  }

  function dispatch(a: Action): void {
    state = reduce(state, a);
  }

  // ---------------------------------------------------------------- mode

  function renderMode(): void {
    const mode = status.streaming ? 'streaming' : state.selected !== null || chatSelected ? 'editing' : 'idle';
    app.dataset.mode = mode;
    // « ON AIR » suit l'état réel du direct (status.streaming), jamais le clic sur le bouton.
    onAir.dataset.actif = String(status.streaming);
    onAir.setAttribute('aria-label', status.streaming ? 'En direct' : 'Hors antenne');
    syncAntenne();
    syncFlux();
  }

  // ---------------------------------------------------------------- barre de scènes

  const needsWebcam = (s: Scene): boolean => s.items.some((i) => i.kind.type === 'Webcam');

  const NS_SVG = 'http://www.w3.org/2000/svg';
  type Forme = [string, Record<string, string>];
  // Pictogrammes au trait, dessinés à la main sur une grille de 20 : un moniteur sur son pied, une tête et des épaules.
  const MONITEUR: Forme[] = [
    ['rect', { x: '2.5', y: '3.75', width: '15', height: '9.58', rx: '1.67' }],
    ['path', { d: 'M7.5 16.67h5M10 13.33v3.33' }],
  ];
  const PERSONNE: Forme[] = [
    ['circle', { cx: '10', cy: '7.08', r: '3' }],
    ['path', { d: 'M3.75 17.08c0 -3.5 2.75 -5.67 6.25 -5.67s6.25 2.17 6.25 5.67' }],
  ];
  // Avatar : un visage rond aux deux yeux, sur sa tige.
  const AVATAR: Forme[] = [
    ['circle', { cx: '10', cy: '8.33', r: '5.83' }],
    ['path', { d: 'M7.92 7.5v1.25M12.08 7.5v1.25M10 14.17v3.33' }],
  ];
  const CROIX: Forme[] = [['path', { d: 'M5.83 5.83l8.34 8.34M14.17 5.83l-8.34 8.34' }]];
  const NOTE: Forme[] = [
    ['path', { d: 'M7.5 15V4.17l9.17 -1.67v10.83' }],
    ['circle', { cx: '5.42', cy: '15', r: '2.08' }],
    ['circle', { cx: '14.58', cy: '13.33', r: '2.08' }],
  ];
  const TEXTE: Forme[] = [['path', { d: 'M4.17 5.42V4.17h11.67v1.25M10 4.17v11.67M7.5 15.83h5' }]];
  const FOND: Forme[] = [
    ['rect', { x: '2.5', y: '3.75', width: '15', height: '12.5', rx: '1.67' }],
    ['circle', { cx: '7.08', cy: '7.92', r: '1.33' }],
    ['path', { d: 'M2.92 14.17l4.17 -3.75 3.33 2.92 2.5 -2.08 4.17 3.33' }],
  ];
  const TRANSITION: Forme[] = [
    ['rect', { x: '3.33', y: '3.33', width: '5.83', height: '5.83', rx: '1' }],
    ['rect', { x: '10.83', y: '3.33', width: '5.83', height: '5.83', rx: '1' }],
    ['rect', { x: '3.33', y: '10.83', width: '5.83', height: '5.83', rx: '1' }],
    ['rect', { x: '10.83', y: '10.83', width: '5.83', height: '5.83', rx: '1' }],
  ];
  function pictogramme(formes: Forme[]): SVGSVGElement {
    const svg = document.createElementNS(NS_SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 20 20');
    svg.setAttribute('aria-hidden', 'true');
    for (const [nom, attrs] of formes) {
      const f = document.createElementNS(NS_SVG, nom);
      for (const [k, v] of Object.entries(attrs)) f.setAttribute(k, v);
      svg.append(f);
    }
    return svg;
  }

  /** Dessine la vignette d'une scène : affiche du Fond (image `data:` seulement) et schéma des autres éléments. */
  function paintVignette(vig: HTMLElement, scene: Scene): void {
    const v = vignetteDe(scene);
    vig.replaceChildren();
    const poster = v.affiche ? posterOf(v.affiche.theme, v.affiche.clip) : null;
    // Sans affiche : dessin « plan » sur trame de points.
    vig.classList.toggle('vignette-trame', poster === null);
    if (poster !== null) {
      const img = el('img', 'vignette-affiche');
      img.alt = '';
      img.draggable = false;
      img.src = poster;
      vig.append(img);
    }
    for (const bl of v.blocs) {
      const e = el('span', 'bloc');
      e.dataset.type = bl.type;
      e.style.setProperty('left', pct(bl.x));
      e.style.setProperty('top', pct(bl.y));
      e.style.setProperty('width', pct(bl.w));
      e.style.setProperty('height', pct(bl.h));
      // Un bloc qui touche les quatre bords n'a ni contour ni rayon propres (le moniteur le rogne) ; un autre garde
      // son contour, au rayon de 3 px de la maquette.
      const marge = Math.min(bl.x, bl.y, 1 - bl.x - bl.w, 1 - bl.y - bl.h);
      if (marge <= 0.005) e.dataset.plein = 'true';
      if (bl.texte !== undefined) e.append(el('span', 'bloc-texte', bl.texte));
      else if (bl.type === 'screen') e.append(pictogramme(MONITEUR));
      else if (bl.type === 'webcam') e.append(pictogramme(PERSONNE));
      else if (bl.type === 'avatar') e.append(pictogramme(AVATAR));
      vig.append(e);
    }
    // La musique n'a pas de boîte : une petite note au trait dans le coin bas gauche.
    if (v.musique) {
      const m = el('span', 'vignette-musique');
      m.append(pictogramme(NOTE));
      vig.append(m);
    }
  }

  /** Après une modification du Plan, la vignette de la scène concernée est redessinée. */
  function repaintVignette(scene: Scene): void {
    for (const b of scenesNav.querySelectorAll<HTMLButtonElement>('.scene-btn')) {
      if (b.dataset.scene === scene.name) {
        paintVignette(b.querySelector<HTMLElement>('.vignette')!, scene);
        paintPictos(b, scene);
      }
    }
  }

  const CHRONO: Forme[] = [
    ['circle', { cx: '10', cy: '11.67', r: '6.25' }],
    ['path', { d: 'M10 8.33v3.5l2.17 1.33M7.92 2.5h4.17' }],
  ];
  const TCHAT: Forme[] = [['path', { d: 'M2.92 4.17h14.17v9.58H8.75L5 17.08v-3.33H2.92z' }]];
  /** Deux flèches en cercle : se reconnecter (même trait que les autres pictogrammes). */
  const RECONNECTER: Forme[] = [['path', { d: 'M16.25 10a6.25 6.25 0 1 1 -1.83 -4.42' }], ['path', { d: 'M16.25 3.75v3.75H12.5' }]];
  /** Une cloche : l'alerte de sub. */
  const ALERTE: Forme[] = [['path', { d: 'M5 13.75V9.17a5 5 0 0 1 10 0v4.58l1.25 1.67h-12.5z' }], ['path', { d: 'M8.33 17.08a1.67 1.67 0 0 0 3.33 0' }]];
  /** Pictogrammes du socle : ce que contient la scène (musique, compte à rebours) et le tchat tant qu'il est affiché. */
  function paintPictos(b: HTMLElement, scene: Scene): void {
    const box = b.querySelector<HTMLElement>('.scene-pictos');
    if (!box) return;
    const liste: Array<[string, Forme[]]> = [];
    if (scene.items.some((i) => i.visible !== false && i.kind.type === 'Music')) liste.push(['musique', NOTE]);
    if (scene.items.some((i) => i.visible !== false && i.kind.type === 'Countdown')) liste.push(['chrono', CHRONO]);
    if (chat.shown) liste.push(['tchat', TCHAT]);
    box.replaceChildren(...liste.map(([nom, formes]) => {
      const svg = pictogramme(formes);
      svg.dataset.picto = nom;
      return svg;
    }));
  }
  /** Rafraîchit les pictogrammes de toutes les scènes (le tchat est commun). */
  function syncPictos(): void {
    for (const b of scenesNav.querySelectorAll<HTMLButtonElement>('.scene-btn')) {
      const scene = state.scenes.find((sc) => sc.name === b.dataset.scene);
      if (scene) paintPictos(b, scene);
    }
  }

  function buildSceneBar(): void {
    scenesNav.replaceChildren();
    scenesNav.style.setProperty('--n', String(state.scenes.length));
    for (const [i, s] of state.scenes.entries()) {
      const b = el('button', 'scene-btn');
      b.type = 'button';
      b.dataset.scene = s.name;
      const vig = el('span', 'vignette');
      vig.setAttribute('aria-hidden', 'true');
      paintVignette(vig, s);
      const pied = el('span', 'scene-pied');
      if (i < 9) {
        b.setAttribute('aria-keyshortcuts', String(i + 1));
        const num = el('span', 'scene-numero', String(i + 1));
        num.setAttribute('aria-hidden', 'true');
        pied.append(num);
      }
      pied.append(el('span', 'scene-nom', s.name));
      const pictos = el('span', 'scene-pictos');
      pictos.setAttribute('aria-hidden', 'true');
      pied.append(pictos);
      b.append(vig, pied);
      paintPictos(b, s);
      b.addEventListener('click', () => chooseScene(s.name));
      b.addEventListener('pointerdown', (ev) => {
        // Souris et stylet seulement : au doigt, la bande défile.
        commencerAppui(ev, () => scenesNav, () => {
          const scene = state.scenes.find((x) => x.name === s.name);
          if (scene) void dragSceneOut(scene);
        });
      });
      scenesNav.append(b);
    }
    syncSceneBar();
  }

  // ---------------------------------------------------------------- glisser une scène vers le Stream Deck

  /** Distance, hors de la bande des scènes, à partir de laquelle un appui devient un glisser (un geste hésitant n'en est pas un). */
  const DRAG_OUT_PX = 8;
  /** Côté de l'icône du raccourci (celui du plus grand format d'icône Windows). */
  const ICON_PX = 256;
  /** Tailles de l'image diffusée par format (la hauteur reste 1080) ; ratio = largeur / hauteur. */
  const FORMAT_SIZES: Record<string, { w: number; h: number; ratio: number }> = {
    '4:3': { w: 1440, h: 1080, ratio: 1440 / 1080 },
    '16:9': { w: 1920, h: 1080, ratio: 1920 / 1080 },
    '21:9': { w: 2560, h: 1080, ratio: 2560 / 1080 },
  };
  const ICON_BLOC: Record<string, string> = {
    screen: 'rgba(59, 130, 246, 0.75)',
    webcam: 'rgba(34, 197, 94, 0.75)',
    avatar: 'rgba(168, 85, 247, 0.75)',
    text: 'rgba(229, 231, 235, 0.85)',
    countdown: 'rgba(245, 158, 11, 0.85)',
  };
  /** Appui en cours sur une vignette (souris ou stylet) : le glisser natif part quand le pointeur quitte la bande. */
  let press: { zone: () => HTMLElement; lancer: () => void; started: boolean } | null = null;

  /** Début d'un appui à la souris ou au stylet (jamais au doigt : la liste défile) : `lancer` part quand le pointeur quitte `zone` de plus de `DRAG_OUT_PX`. */
  function commencerAppui(ev: PointerEvent, zone: () => HTMLElement, lancer: () => void): void {
    if (ev.button !== 0 || ev.pointerType === 'touch') return;
    press = { zone, lancer, started: false };
  }

  /** Icône du raccourci : la vignette de la scène (affiche, puis schéma des éléments) en PNG carré, sans le préfixe `data:`. */
  async function sceneIconPng(scene: Scene): Promise<string> {
    const canvas = document.createElement('canvas');
    canvas.width = ICON_PX;
    canvas.height = ICON_PX;
    const g = canvas.getContext('2d');
    if (!g) throw new Error("L'icône de la scène n'a pas pu être dessinée.");
    g.fillStyle = '#14161c';
    g.fillRect(0, 0, ICON_PX, ICON_PX);
    // L'image 16/9 de la scène, centrée dans le carré.
    const fh = Math.round(ICON_PX / (FORMAT_SIZES[status.outputFormat] ?? FORMAT_SIZES['16:9']!).ratio);
    const fy = Math.round((ICON_PX - fh) / 2);
    const v = vignetteDe(scene);
    const poster = v.affiche ? posterOf(v.affiche.theme, v.affiche.clip) : null;
    if (poster !== null) {
      try {
        const img = new Image();
        img.src = poster;
        await img.decode();
        g.drawImage(img, 0, fy, ICON_PX, fh);
      } catch {
        // Affiche illisible : le schéma des éléments suffit.
      }
    }
    for (const bl of v.blocs) {
      g.fillStyle = ICON_BLOC[bl.type] ?? 'rgba(255, 255, 255, 0.6)';
      g.fillRect(Math.round(bl.x * ICON_PX), fy + Math.round(bl.y * fh), Math.max(2, Math.round(bl.w * ICON_PX)), Math.max(2, Math.round(bl.h * fh)));
    }
    const url = canvas.toDataURL('image/png');
    return url.slice(url.indexOf(',') + 1);
  }

  /** Icône de la touche du tchat : la bulle de la ligne Tchat (même tracé) en violet sur le fond sombre des icônes, en PNG carré sans le préfixe `data:`. */
  function chatIconPng(): string {
    const canvas = document.createElement('canvas');
    canvas.width = ICON_PX;
    canvas.height = ICON_PX;
    const g = canvas.getContext('2d');
    if (!g) throw new Error("L'icône du tchat n'a pas pu être dessinée.");
    g.fillStyle = '#14161c';
    g.fillRect(0, 0, ICON_PX, ICON_PX);
    g.scale(ICON_PX / 20, ICON_PX / 20);
    g.fillStyle = '#a98bff';
    for (const [, attrs] of TCHAT) g.fill(new Path2D(attrs['d']));
    const url = canvas.toDataURL('image/png');
    return url.slice(url.indexOf(',') + 1);
  }

  /** Prépare le raccourci (icône puis fichier) et lance le glisser natif de ce fichier : le même chemin pour une scène et pour le tchat (`id` « tchat »). */
  async function dragShortcutOut(id: string, icone: () => Promise<string> | string): Promise<void> {
    try {
      const png = await icone();
      await api.setSceneIcon(id, png);
      const file = await api.sceneShortcut(id);
      await api.startSceneDrag(file, `data:image/png;base64,${png}`);
    } catch (e) {
      showError(e);
    }
  }

  /** Prépare le raccourci de la scène (icône puis fichier) et lance le glisser natif de ce fichier. */
  async function dragSceneOut(scene: Scene): Promise<void> {
    const id = scene.id;
    if (!id) return;
    await dragShortcutOut(id, () => sceneIconPng(scene));
  }

  document.addEventListener('pointermove', (ev) => {
    if (!press || press.started) return;
    if ((ev.buttons & 1) === 0) {
      press = null;
      return;
    }
    const r = press.zone().getBoundingClientRect();
    const dehors = ev.clientX < r.left - DRAG_OUT_PX || ev.clientX > r.right + DRAG_OUT_PX || ev.clientY < r.top - DRAG_OUT_PX || ev.clientY > r.bottom + DRAG_OUT_PX;
    if (!dehors) return;
    press.started = true;
    press.lancer();
  });
  for (const fin of ['pointerup', 'pointercancel'] as const) document.addEventListener(fin, () => { press = null; });

  /** Vrai pendant un changement de profil : ni retouche ni choix de scène, ils viseraient les réglages de l'autre profil. */
  let changementProfil = false;

  /** Une adresse de scène est arrivée (touche du Stream Deck) : la scène demandée est montrée comme par un clic sur sa vignette. */
  async function takeSceneRequest(): Promise<void> {
    try {
      const name = await api.takeSceneRequest();
      if (name !== null && state.scenes.some((s) => s.name === name)) chooseScene(name);
    } catch {
      // Rien à montrer : une demande qui échoue n'interrompt ni le direct ni la régie.
    }
  }
  api.onSceneRequest(() => void takeSceneRequest());
  // L'adresse du tchat (touche du Stream Deck) arrive : exactement l'interrupteur de la ligne Tchat, un seul chemin de code.
  api.onChatRequest(() => basculerTchat());
  $('raccourcis-dossier').addEventListener('click', () => {
    api.openShortcutsFolder().catch((e: unknown) => showError(e));
  });

  /** La scène choisie est « à l'antenne » (contour et point rouges) tant que le direct est en cours. */
  function syncAntenne(): void {
    for (const b of scenesNav.querySelectorAll<HTMLButtonElement>('.scene-btn')) {
      b.dataset.antenne = String(status.streaming && b.dataset.scene === state.current);
    }
  }

  function syncSceneBar(): void {
    for (const b of scenesNav.querySelectorAll<HTMLButtonElement>('.scene-btn')) {
      const name = b.dataset.scene ?? '';
      const scene = state.scenes.find((s) => s.name === name);
      const current = name === state.current;
      b.setAttribute('aria-pressed', String(current));
      b.tabIndex = current ? 0 : -1;
      const warn = !!scene && needsWebcam(scene) && statusKnown && !status.webcamPresent;
      const mark = b.querySelector('.avert');
      if (warn && !mark) {
        const m = el('span', 'avert');
        m.setAttribute('aria-hidden', 'true');
        b.append(m);
      } else if (!warn && mark) {
        mark.remove();
      }
      if (warn) b.setAttribute('aria-label', `${name}, webcam absente`);
      else b.removeAttribute('aria-label');
    }
    syncAntenne();
  }

  scenesNav.addEventListener('keydown', (e) => {
    const buttons = [...scenesNav.querySelectorAll<HTMLButtonElement>('.scene-btn')];
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (i < 0) return;
    let to = -1;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') to = (i + 1) % buttons.length;
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') to = (i - 1 + buttons.length) % buttons.length;
    else if (e.key === 'Home') to = 0;
    else if (e.key === 'End') to = buttons.length - 1;
    if (to < 0) return;
    e.preventDefault();
    buttons[to]!.focus();
  });

  // Touches 1 à 9 : choix de la scène correspondante, sauf dans un champ de saisie, avec un modificateur, pendant la saisie
  // d'un raccourci, pendant une boîte de dialogue ou tant que l'écran de première configuration est affiché.
  document.addEventListener('keydown', (ev) => {
    if (ev.ctrlKey || ev.metaKey || ev.altKey || ev.shiftKey || ev.repeat || ev.isComposing || saisieRaccourci !== null) return;
    const i = sceneDeTouche(ev.key, state.scenes.length);
    if (i === null) return;
    const a = document.activeElement;
    const inField = a instanceof HTMLInputElement || a instanceof HTMLTextAreaElement || a instanceof HTMLSelectElement || (a as HTMLElement | null)?.isContentEditable;
    if (inField) return;
    if ($('regie').hidden || !$('fermeture').hidden) return;
    ev.preventDefault();
    chooseScene(state.scenes[i]!.name);
  });

  // Numéro du dernier choix de scène : un rattrapage après échec ne doit jamais écraser un choix plus récent.
  let sceneChoice = 0;
  /** Après un refus d'apply_scene, la scène à l'antenne n'a pas changé : l'interface la reprend. */
  async function resyncScene(choice: number): Promise<void> {
    try {
      const st = await api.getStatus();
      if (choice !== sceneChoice || !st.currentScene || st.currentScene === state.current) return;
      if (!state.scenes.some((s) => s.name === st.currentScene)) return;
      abortDrag();
      flushText();
      dispatch({ type: 'selectScene', name: st.currentScene });
      syncSceneBar();
      renderItems();
      renderTools(true);
      renderMode();
    } catch {
      // L'état reviendra au prochain sondage ; l'erreur d'origine est déjà annoncée.
    }
  }

  function chooseScene(name: string): void {
    if (changementProfil) return;
    // Cliquer la scène déjà affichée l'applique quand le moteur n'a encore reçu aucune scène.
    const backendHasScene = status.currentScene !== null;
    if (name === state.current && backendHasScene) return;
    abortDrag();
    flushText();
    scenePicked = true;
    sceneChoice += 1;
    const choice = sceneChoice;
    dispatch({ type: 'selectScene', name });
    syncSceneBar();
    renderItems();
    renderTools(true);
    renderMode();
    void command(() => api.applyScene(name)).then(() => {
      if (choice === sceneChoice) status = { ...status, currentScene: name };
    }).catch((e: unknown) => {
      showError(e);
      void resyncScene(choice);
    });
  }

  // ---------------------------------------------------------------- aperçu

  /** Thèmes connus (livrés et de l'utilisateur) ; chargés au démarrage. */
  let themes: ThemeInfo[] = [];
  /** Affiche d'une boucle d'un thème : seulement une image `data:` JPEG ou PNG (jamais une adresse). */
  function posterOf(theme: string, clip: string): string | null {
    const p = themes.find((t) => t.id === theme)?.posters[clip];
    return p && /^data:image\/(jpeg|png);base64,[A-Za-z0-9+/=]+$/.test(p) ? p : null;
  }

  const itemEls = (): HTMLElement[] => [...cadre.querySelectorAll<HTMLElement>(':scope > .item')];
  // L'indice est celui de l'élément dans la scène : la Musique n'a pas de boîte dans le Plan, les rangs ne se suivent pas toujours.
  const itemAt = (i: number): HTMLElement | undefined => cadre.querySelector<HTMLElement>(`:scope > .item[data-index="${i}"]`) ?? undefined;

  function setGeometry(e: HTMLElement, t: Rect): void {
    e.style.setProperty('left', pct(t.x));
    e.style.setProperty('top', pct(t.y));
    e.style.setProperty('width', pct(t.w));
    // Un texte a la hauteur de son image (le texte dessiné par le moteur) tant qu'elle est connue.
    const h = e.dataset.hauteur !== undefined ? Number(e.dataset.hauteur) : t.h;
    e.style.setProperty('height', pct(h));
    const small = t.w * cadre.clientWidth < SMALL_ITEM_PX || h * cadre.clientHeight < SMALL_ITEM_PX;
    e.dataset.petit = String(small);
  }

  function itemLabel(it: SceneItem): string {
    switch (it.kind.type) {
      case 'Screen': return 'Écran';
      case 'Webcam': return 'Webcam';
      case 'Avatar': return 'Avatar';
      case 'Text': return `Texte : ${it.kind.text.slice(0, 40)}`;
      case 'Countdown': return 'Compte à rebours';
      case 'Background': return 'Fond';
      case 'Music': return 'Musique';
    }
  }

  // ---------------------------------------------------------------- textes dessinés par le moteur

  /** Texte écrit d'un élément : le texte lui-même, ou la durée d'un compte à rebours (figée hors direct). */
  function texteDe(it: SceneItem): string {
    return it.kind.type === 'Text' ? it.kind.text : it.kind.type === 'Countdown' ? formatCountdown(it.kind.durationSecs) : '';
  }

  /** Images déjà dessinées, par demande : redessiner le même texte (retour à un réglage, aller-retour d'une poignée) ne coûte rien. */
  const rendus = new Map<string, TextRender>();
  const RENDUS_MAX = 120;
  interface TravailTexte {
    /** Un dessin est en cours : le suivant attend (le dernier demandé seul est dessiné). */
    occupe: boolean;
    encore: boolean;
    /** Largeur demandée (fraction du cadre) ; absente : celle de l'élément. */
    w?: number;
  }
  const travaux = new WeakMap<HTMLElement, TravailTexte>();

  /** Thème du fond de la scène : sa couleur de texte sert aux textes sans couleur propre. */
  function themeDuFond(): string | undefined {
    const fond = currentScene(state)?.items.find((i) => i.kind.type === 'Background');
    return fond?.kind.type === 'Background' ? fond.kind.theme : undefined;
  }

  /**
   * Dessine l'élément par la commande `render_text` : la même image que le moteur pose à l'antenne. Une demande à la fois par
   * élément, la plus récente seule compte (le glissement d'une poignée suit à la cadence du moteur, sans file d'attente).
   * `w` : largeur du cadre en cours de glissement (fraction du cadre) ; absente, la largeur enregistrée.
   */
  function drawText(e: HTMLElement, w?: number): void {
    const job = travaux.get(e) ?? { occupe: false, encore: false };
    travaux.set(e, job);
    job.w = w;
    if (job.occupe) {
      job.encore = true;
      return;
    }
    const run = (): void => {
      const it = currentScene(state)?.items[Number(e.dataset.index)];
      // L'élément peut ne pas être encore dans la page (il y entre juste après sa création) : l'image n'est posée qu'à l'arrivée.
      if (!isTextual(it)) return;
      const request = { text: texteDe(it), style: it.kind.style ?? {}, w: job.w ?? it.transform.w, h: it.transform.h, theme: themeDuFond() };
      const cle = JSON.stringify(request);
      job.occupe = true;
      job.encore = false;
      const cached = rendus.get(cle);
      (cached ? Promise.resolve(cached) : api.renderText(request)).then((res) => {
        if (!cached) {
          rendus.set(cle, res);
          if (rendus.size > RENDUS_MAX) rendus.delete(rendus.keys().next().value!);
        }
        if (e.isConnected) applyRender(e, res);
      }).catch(showError).finally(() => {
        job.occupe = false;
        if (job.encore) run();
      });
    };
    run();
  }

  /** Pose l'image du moteur dans l'élément ; sa hauteur est celle du texte (le cadre suit le texte, sans dépasser le bas de l'image). */
  function applyRender(e: HTMLElement, res: TextRender): void {
    // L'image est un PNG en base64 : rien d'autre ne peut entrer dans l'adresse.
    if (!/^[A-Za-z0-9+/=]+$/.test(res.png)) return;
    const image = e.querySelector<HTMLElement>('.texte-image');
    const index = Number(e.dataset.index);
    const it = currentScene(state)?.items[index];
    if (!image || !isTextual(it)) return;
    image.style.setProperty('background-image', `url("data:image/png;base64,${res.png}")`);
    e.dataset.lignes = String(res.lines);
    e.dataset.taille = String(res.size);
    e.dataset.couleur = res.color;
    e.dataset.hauteur = String(Math.min(res.height / (FORMAT_SIZES[status.outputFormat] ?? FORMAT_SIZES['16:9']!).h, Math.max(0.01, 1 - it.transform.y)));
    setGeometry(e, drag?.el === e ? drag.raw : it.transform);
    if (index === state.selected) syncReglagesTexte(it);
    majResume(index);
  }

  /** Redessine tous les textes de la Plan (format de l'image, thème du fond). */
  function redrawTexts(): void {
    for (const e of itemEls()) if (e.dataset.kind === 'text' || e.dataset.kind === 'countdown') drawText(e);
  }

  /**
   * Un ancien élément sans taille garde celle qu'on lui voit avant qu'on le redimensionne : changer la largeur du cadre ne doit
   * jamais changer la taille des lettres.
   */
  function pinSize(index: number, e: HTMLElement): void {
    const it = currentScene(state)?.items[index];
    const size = Number(e.dataset.taille);
    if (!isTextual(it) || it.kind.style?.size !== undefined || !Number.isFinite(size)) return;
    dispatch({ type: 'setStyle', index, patch: { size } });
  }

  /** Remplit le contenu d'un élément avec des nœuds de texte seulement (jamais de HTML). */
  function paintContent(e: HTMLElement, it: SceneItem): void {
    const inner = e.querySelector('.item-contenu')!;
    e.setAttribute('aria-label', itemLabel(it));
    switch (it.kind.type) {
      case 'Screen': {
        inner.replaceChildren(el('span', 'etiquette', 'Écran'));
        break;
      }
      case 'Webcam': {
        const absent = statusKnown && !status.webcamPresent;
        e.dataset.absente = String(absent);
        inner.replaceChildren(el('span', 'etiquette', absent ? 'Webcam absente' : 'Webcam'));
        break;
      }
      case 'Avatar': {
        inner.replaceChildren(el('span', 'etiquette', 'Avatar'));
        break;
      }
      case 'Text':
      case 'Countdown': {
        // L'image vient du moteur (commande render_text), la même qu'à l'antenne ; le texte reste en clair pour la lecture d'écran.
        // Hors direct la durée entière reste figée ; le défilement se voit dans « Résultat » (image réelle du moteur).
        const classe = it.kind.type === 'Text' ? 'texte' : 'chrono';
        let t = inner.querySelector<HTMLElement>(`.${classe}`);
        if (!t) {
          t = el('span', `${classe} visuellement-cache`);
          const image = el('div', 'texte-image');
          image.setAttribute('aria-hidden', 'true');
          inner.replaceChildren(image, t);
        }
        t.textContent = texteDe(it);
        drawText(e);
        break;
      }
      case 'Background': {
        // Affiche du thème en fond discret : pour placer les textes sans la vidéo.
        const poster = posterOf(it.kind.theme, it.kind.clip);
        let img = inner.querySelector<HTMLImageElement>('.fond-affiche');
        if (!poster) {
          inner.replaceChildren(el('span', 'etiquette', `Fond : ${it.kind.theme}`));
          break;
        }
        if (!img) {
          img = el('img', 'fond-affiche');
          img.alt = '';
          inner.replaceChildren(img);
        }
        if (img.getAttribute('src') !== poster) img.src = poster;
        break;
      }
      case 'Music':
        // Pas de boîte dans le Plan : renderItems ne crée jamais d'élément pour une Musique.
        break;
    }
  }

  // Calques : la fiche de la scène. Tchat, Musique et Transition d'abord (toujours là, au même rang), puis un rang par calque,
  // le plus haut de l'empilement en premier. Choisir un rang le déplie sur place et sélectionne l'élément du Plan, et inversement.
  const calquesListe = $('calques');
  const reserve = $('reserve');
  const coucheMenus = $('couche-menus');

  function iconeDe(it: SceneItem): Forme[] {
    switch (it.kind.type) {
      case 'Screen': return MONITEUR;
      case 'Webcam': return PERSONNE;
      case 'Avatar': return AVATAR;
      case 'Text': return TEXTE;
      case 'Countdown': return CHRONO;
      case 'Background': return FOND;
      case 'Music': return NOTE;
    }
  }

  /** Six points : la poignée d'un rang. */
  const GRIP = (): SVGSVGElement => {
    const svg = document.createElementNS(NS_SVG, 'svg');
    svg.setAttribute('viewBox', '0 0 14 14');
    svg.setAttribute('aria-hidden', 'true');
    for (const cx of [4.500, 9.500]) for (const cy of [3, 7, 11]) {
      const c = document.createElementNS(NS_SVG, 'circle');
      c.setAttribute('cx', String(cx));
      c.setAttribute('cy', String(cy));
      c.setAttribute('r', '1.200');
      svg.append(c);
    }
    return svg;
  };

  const CHEVRON = (): SVGSVGElement => {
    const svg = document.createElementNS(NS_SVG, 'svg');
    svg.setAttribute('class', 'encoche');
    svg.setAttribute('viewBox', '0 0 20 20');
    svg.setAttribute('aria-hidden', 'true');
    const path = document.createElementNS(NS_SVG, 'path');
    path.setAttribute('d', 'M5 8l5 5 5-5');
    svg.append(path);
    return svg;
  };

  interface LigneSpec {
    /** Classe(s) du rang et clé stable pour retrouver le focus après un nouveau dessin. */
    classe: string;
    cle: string;
    icone: Forme[];
    nom: string;
    libelle: string;
    /** Le rang se déplie (le calque a des réglages) ; sinon il ne fait que se surligner. */
    depliable: boolean;
    onChoisir?: () => void;
    /** Appui sur le nom du rang (souris, stylet ou doigt) : le rang peut se tirer hors du volet (touche du Stream Deck). */
    onAppui?: (ev: PointerEvent) => void;
    index?: number;
    /** Résumé en lecture seule des réglages du calque (jamais une commande). */
    detail?: string;
    /** Résumé précédé d'un point d'alerte (reconnexion requise). */
    detailAlerte?: boolean;
    interrupteur: HTMLElement;
    masque?: boolean;
    /** État affiché du rang (`data-etat`), par exemple « reconnexion-requise ». */
    etat?: string;
    /** Le rang se réordonne : une poignée le saisit. */
    poignee?: boolean;
  }

  /** Rang d'un calque, sur la grille commune : poignée (calques seulement), icône, nom, résumé, bascule, chevron. */
  function ligne(spec: LigneSpec): HTMLLIElement {
    const li = el('li', `calque ${spec.classe}`);
    li.dataset.cle = spec.cle;
    if (spec.index !== undefined) li.dataset.index = String(spec.index);
    li.dataset.depliable = String(spec.depliable);
    li.dataset.ouvert = 'false';
    if (spec.masque) li.dataset.masque = 'true';
    if (spec.etat) li.dataset.etat = spec.etat;
    const rang = el('div', 'calque-ligne');
    const icone = el('span', 'calque-icone');
    icone.append(pictogramme(spec.icone));
    const nom = el('button', 'calque-bouton');
    nom.type = 'button';
    nom.setAttribute('aria-label', spec.libelle);
    if (spec.depliable) nom.setAttribute('aria-expanded', 'false');
    nom.append(el('span', 'calque-nom', spec.nom));
    nom.addEventListener('click', () => spec.onChoisir?.());
    if (spec.onAppui) nom.addEventListener('pointerdown', (ev) => spec.onAppui!(ev));
    // Colonne 1 : la poignée d'un calque qui se réordonne ; Tchat et l'Alerte, communs à toutes les scènes, la laissent vide.
    if (spec.poignee) {
      const tete = el('span', 'calque-poignee');
      tete.setAttribute('role', 'button');
      tete.tabIndex = 0;
      tete.setAttribute('aria-label', `Déplacer « ${spec.nom} » (flèches haut et bas)`);
      tete.append(GRIP());
      tete.addEventListener('pointerdown', (ev) => debutReordre(ev, li));
      // Au clavier, les flèches haut et bas déplacent le calque : le même geste que le glisser.
      tete.addEventListener('keydown', (ev) => {
        if ((ev.key !== 'ArrowUp' && ev.key !== 'ArrowDown') || ev.altKey || ev.ctrlKey || ev.metaKey || reordre) return;
        ev.preventDefault();
        deplacerAuClavier(Number(li.dataset.index), ev.key === 'ArrowUp');
      });
      rang.append(tete);
    }
    rang.append(icone, nom);
    if (spec.detail !== undefined) {
      const d = el('span', 'calque-detail');
      if (spec.detailAlerte) d.append(el('span', 'calque-point'));
      d.append(el('span', 'calque-resume-texte', spec.detail));
      d.title = spec.detail;
      rang.append(d);
    }
    rang.append(spec.interrupteur);
    if (spec.depliable) {
      // Le chevron ferme la ligne : il réagit au même appui que le nom.
      const chevron = el('span', 'calque-chevron');
      chevron.setAttribute('aria-hidden', 'true');
      chevron.append(CHEVRON());
      chevron.addEventListener('click', () => spec.onChoisir?.());
      rang.append(chevron);
    }
    li.append(rang);
    if (spec.depliable) {
      const panneau = el('div', 'calque-panneau');
      panneau.hidden = true;
      li.append(panneau);
    }
    return li;
  }

  /** Une ligne de réglage d'un panneau : libellé à gauche, réglage à droite. */
  function reglageLigne(libelle: string, controle: HTMLElement, id?: string): HTMLElement {
    const r = el('div', 'reglage');
    const lib = el('span', 'reglage-lib', libelle);
    if (id) lib.id = id;
    r.append(lib, controle);
    return r;
  }

  /** Texte du rang d'un calque. */
  function nomDe(it: SceneItem): string {
    return it.kind.type === 'Text' ? (it.kind.text.trim() === '' ? 'Texte vide' : it.kind.text) : itemLabel(it);
  }

  /** Durées proposées par la pastille d'un compte à rebours (la durée courante y figure toujours). */
  const DUREES_MINUTES = [1, 2, 3, 5, 10, 15, 20, 30];
  const dureeMenus: Menu[] = [];

  function reglageDuree(i: number, it: SceneItem & { kind: { type: 'Countdown'; durationSecs: number } }): HTMLElement {
    const minutes = minutesFromSeconds(it.kind.durationSecs);
    const ancre = el('div', 'ancre');
    const b = el('button', 'btn btn-menu btn-compact pastille-duree');
    b.type = 'button';
    b.dataset.variant = 'secondaire';
    b.setAttribute('aria-label', `Durée du compte à rebours : ${minutes} min`);
    b.setAttribute('aria-expanded', 'false');
    b.append(el('span', 'btn-menu-nom', `${minutes} min`), CHEVRON());
    ancre.append(b);
    const panneau = el('div', 'popover duree-menu');
    panneau.setAttribute('role', 'listbox');
    panneau.setAttribute('aria-label', 'Choix de la durée');
    panneau.hidden = true;
    coucheMenus.append(panneau);
    const m: Menu = { button: b, panel: panneau, flottant: true };
    m.onOpen = () => {
      const durees = DUREES_MINUTES.includes(minutes) ? DUREES_MINUTES : [...DUREES_MINUTES, minutes].sort((x, y) => x - y);
      panneau.replaceChildren(...durees.map((d) => {
        const o = el('button', 'btn');
        o.type = 'button';
        o.dataset.variant = 'discret';
        o.dataset.minutes = String(d);
        o.setAttribute('role', 'option');
        o.setAttribute('aria-selected', String(d === minutes));
        o.append(el('span', '', `${d} min`));
        o.addEventListener('click', () => {
          closeMenu(m);
          dispatch({ type: 'setCountdown', index: i, durationSecs: secondsFromMinutes(d) });
          const e = itemAt(i);
          const now = currentScene(state)?.items[i];
          if (e && now) paintContent(e, now);
          renderCalques();
          calquesListe.querySelector<HTMLElement>(`li[data-index="${i}"] .pastille-duree`)?.focus();
          persist();
        });
        return o;
      }));
      placer(m);
    };
    b.addEventListener('click', () => toggle(m));
    menus.push(m);
    dureeMenus.push(m);
    return reglageLigne('Durée', ancre);
  }

  /** Panneau de l'Alerte de sub : « Tester l'alerte » (inactif quand l'alerte est coupée) et, si besoin, « Reconnecter Twitch ». */
  function reglagesAlerte(): HTMLElement {
    const actions = el('div', 'actions-alerte');
    const b = el('button', 'btn btn-compact');
    b.type = 'button';
    b.dataset.variant = 'secondaire';
    b.id = 'alerte-tester';
    if (!subAlert.enabled || !subAlert.available) b.setAttribute('aria-disabled', 'true');
    b.append(el('span', '', "Tester l'alerte"));
    b.addEventListener('click', () => {
      if (!subAlert.enabled || !subAlert.available) return;
      void api.testSubAlert().catch(showError);
    });
    actions.append(b);
    // Reconnexion requise : une action de plus, au contour de danger.
    if (subAlert.available && subAlert.reconnectRequired) {
      const r = el('button', 'btn btn-compact btn-reconnecter');
      r.type = 'button';
      r.dataset.variant = 'secondaire';
      r.id = 'alerte-reconnecter';
      r.append(pictogramme(RECONNECTER), el('span', '', 'Reconnecter Twitch'));
      r.addEventListener('click', () => demanderReconnexion(() => void rafraichirAlerte()));
      actions.append(r);
    }
    return actions;
  }

  /** Relit l'état de l'alerte ; la ligne n'est redessinée que si l'état de la reconnexion a changé. */
  async function rafraichirAlerte(): Promise<void> {
    const next = await api.getSubAlert().catch(() => null);
    if (!next || next.reconnectRequired === subAlert.reconnectRequired) return;
    subAlert = { ...subAlert, reconnectRequired: next.reconnectRequired };
    renderCalques();
  }

  /** Interrupteur de la ligne Alerte de sub : enregistré aussitôt ; en cas d'échec, l'état précédent est rétabli. */
  function basculerAlerte(): void {
    const previous = subAlert;
    subAlert = { ...subAlert, enabled: !subAlert.enabled };
    renderCalques();
    void api.setSubAlert(subAlert.enabled).catch((e: unknown) => {
      subAlert = previous;
      renderCalques();
      showError(e);
    });
  }

  /** Cherche le calque de ce type dans la scène courante. */
  const indexDe = (type: SceneItem['kind']['type']): number => (currentScene(state)?.items ?? []).findIndex((it) => it.kind.type === type);

  /** Résumé du calque Texte : police et taille (la taille vue dans le Plan tant qu'aucune n'est enregistrée). */
  function resumeTexte(it: SceneItem, e: HTMLElement | undefined): string {
    if (it.kind.type !== 'Text' && it.kind.type !== 'Countdown') return '';
    const st = it.kind.style ?? {};
    const taille = st.size ?? (e && Number.isFinite(Number(e.dataset.taille)) ? Number(e.dataset.taille) : undefined);
    const police = st.font ?? DEFAULT_FONT;
    return taille === undefined ? police : `${police} · ${taille} px`;
  }

  /** Enchaînement du thème Faisceau, tel que le moteur le garde (lu au démarrage et à chaque choix). */
  let chaineCourante: ThemeChain = 'rubans';
  function rafraichirChaine(): Promise<void> {
    return api.getThemeChain().then((c) => {
      if (c === chaineCourante) return;
      chaineCourante = c;
      renderCalques();
    }).catch(() => undefined);
  }

  /** Résumé en lecture seule d'un calque (jamais une commande). */
  function resumeDe(it: SceneItem, e?: HTMLElement): string {
    switch (it.kind.type) {
      case 'Text': return resumeTexte(it, e);
      case 'Countdown': return `${minutesFromSeconds(it.kind.durationSecs)} min`;
      case 'Webcam': return it.mirror === true ? 'Miroir' : '';
      default: return '';
    }
  }

  /** Remet à jour le résumé d'une ligne sans redessiner la liste (le texte dessiné par le moteur vient d'arriver). */
  function majResume(index: number): void {
    const it = currentScene(state)?.items[index];
    const li = calquesListe.querySelector<HTMLElement>(`:scope > li[data-index="${index}"]`);
    const d = li?.querySelector<HTMLElement>(':scope > .calque-ligne > .calque-detail');
    if (!it || !d) return;
    const texte = resumeDe(it, itemAt(index));
    d.querySelector('.calque-resume-texte')!.textContent = texte;
    d.title = texte;
    ajusterResumes();
  }

  /**
   * Le nom passe avant le résumé : un résumé qui ne tient pas en entier dans la place que le nom lui laisse n'est pas affiché
   * (il reste lisible dans le panneau déplié). Mesuré au dessin, à la saisie du nom et au redimensionnement de la liste.
   */
  function ajusterResumes(): void {
    const details = [...calquesListe.querySelectorAll<HTMLElement>(':scope > li > .calque-ligne > .calque-detail')];
    for (const d of details) {
      delete d.dataset.coupe;
      delete d.dataset.reduit;
    }
    const coupes = details.filter((d) => d.scrollWidth > d.clientWidth + 0.5);
    // Un état (point coloré et texte) ne disparaît jamais : il se réduit à son point, le texte reste en infobulle et dans le nom du rang.
    for (const d of coupes) {
      if (d.querySelector('.calque-point')) d.dataset.reduit = 'true';
      else d.dataset.coupe = 'true';
    }
  }

  /** Le Fond affiché par le menu de la section Scène : « Aucun » quand la scène n'en a pas ou qu'il est masqué (scène ancienne), sinon le thème, suivi de l'enchaînement pour Faisceau. */
  function fondDe(items: SceneItem[]): { nom: string; theme: string | null } {
    const fond = items.find((it) => it.kind.type === 'Background' && it.visible !== false);
    if (!fond || fond.kind.type !== 'Background') return { nom: 'Aucun', theme: null };
    const theme = fond.kind.theme;
    const nom = themes.find((t) => t.id === theme)?.name ?? theme;
    return { nom: theme === 'faisceau' ? `${nom} · ${ENCHAINEMENTS.find((c) => c.id === chaineCourante)?.name ?? ''}` : nom, theme };
  }

  /** Section « Scène » : le fond, le fichier de la musique (« Aucune » quand elle manque ou qu'elle est masquée), le son du jeu et la transition d'entrée. */
  function syncScene(): void {
    const items = currentScene(state)?.items ?? [];
    const fondNom = fondDe(items).nom;
    $('theme-nom').textContent = fondNom;
    $('theme-bouton').title = fondNom;
    const m = items.find((it) => it.kind.type === 'Music' && it.visible !== false);
    const fichier = m && m.kind.type === 'Music' ? m.kind.file : 'Aucune';
    $('musique-nom').textContent = fichier;
    $('musique-bouton').title = fichier;
    $('son-jeu').setAttribute('aria-checked', String(!currentScene(state)?.gameMuted));
    const trans = transitionNom(currentScene(state)?.transition);
    $('transition-nom').textContent = trans;
    $('transition-bouton').title = trans;
    syncRaccourci();
  }

  /** Titre d'une section de la liste (« Toutes les scènes », « Calques ») : un vrai titre, de même niveau que « Scène » (un élément de la liste, sans rôle de rang). */
  function titreSection(texte: string, id: string): HTMLLIElement {
    const li = el('li', 'section-entete');
    li.setAttribute('role', 'presentation');
    const h = el('h3', 'rubrique', texte);
    h.id = id;
    li.append(h);
    return li;
  }

  /** Blocs qui terminent la liste qui défile, après les rangs : Ajouter un calque, Scène, Raccourci. Ils ne sont ni des rangs ni des places du glisser-déposer. */
  const BLOCS_FIN = ['ajouter', 'scene-reglages', 'raccourci-section'];

  function renderCalques(): void {
    // La position de défilement se lit avant que les réglages quittent leur ligne (la liste raccourcirait et la ramènerait en arrière).
    const defilement = calquesListe.scrollTop;
    // Le focus survit au nouveau dessin : on retient la ligne (sa clé) et la partie touchée.
    const actif = document.activeElement;
    let focus: { cle: string; part: string; el: HTMLElement } | null = null;
    if (actif instanceof HTMLElement && calquesListe.contains(actif) && !outilsActif.contains(actif) && !BLOCS_FIN.some((id) => $(id).contains(actif))) {
      const part = actif.classList.contains('calque-interrupteur') ? '.calque-interrupteur' : actif.classList.contains('pastille-duree') ? '.pastille-duree' : '.calque-bouton';
      focus = { cle: actif.closest<HTMLElement>('li')?.dataset.cle ?? '', part, el: actif };
    }
    // Les réglages retournent à la réserve avant que la liste soit vidée, et les menus de durée sont renouvelés.
    for (const m of dureeMenus.splice(0)) {
      closeMenu(m);
      m.panel.remove();
      menus.splice(menus.indexOf(m), 1);
    }
    if (outilsActif.parentElement !== reserve) reserve.append(outilsActif);
    const items = currentScene(state)?.items ?? [];
    renderFiche();
    syncScene();
    // Les trois blocs de fin (Ajouter, Scène, Raccourci) restent en place, focus compris : seuls les titres et les rangs sont renouvelés.
    for (const c of [...calquesListe.children]) if (!BLOCS_FIN.includes(c.id)) c.remove();
    const apres = $('ajouter');
    const poser = (n: Node): void => { calquesListe.insertBefore(n, apres); };
    // Titre de la première section : un élément de la liste comme « Calques », il défile avec ses rangs.
    poser(titreSection('Toutes les scènes', 'communs-titre'));
    // Tchat : toujours là, commun à toutes les scènes ; son interrupteur l'affiche ou le masque à l'antenne.
    poser(ligne({
      classe: 'calque-tchat',
      cle: 'tchat',
      icone: TCHAT,
      nom: 'Tchat',
      libelle: 'Tchat',
      depliable: true,
      onChoisir: () => {
        if (!chat.shown) return;
        if (chatSelected) select(null);
        else selectChat();
      },
      onAppui: (ev) => commencerAppui(ev, () => calquesListe.parentElement ?? calquesListe, () => void dragShortcutOut('tchat', chatIconPng)),
      interrupteur: commutateur({ on: chat.shown, libelle: 'Afficher le tchat', onBascule: basculerTchat }),
      masque: !chat.shown,
    }));
    // Alerte de sub : toujours là, sous Tchat, commune à toutes les scènes ; son panneau la teste, l'interrupteur l'active.
    const alerteReconnexion = subAlert.available && subAlert.reconnectRequired;
    const alerte = ligne({
      classe: 'calque-alerte',
      cle: 'alerte',
      icone: ALERTE,
      nom: 'Alerte de sub',
      etat: alerteReconnexion ? 'reconnexion-requise' : undefined,
      libelle: !subAlert.available
        ? 'Alerte de sub : non installée'
        : alerteReconnexion
          ? 'Alerte de sub : reconnexion requise'
          : 'Alerte de sub',
      depliable: true,
      onChoisir: () => choisirFixe('alerte'),
      // Un résumé seulement quand il y a quelque chose à dire.
      detail: !subAlert.available ? 'Non installée' : alerteReconnexion ? 'Reconnexion requise' : undefined,
      detailAlerte: !subAlert.available || alerteReconnexion,
      interrupteur: commutateur({ on: subAlert.enabled, libelle: "Activer l'alerte de sub", inactif: !subAlert.available, onBascule: basculerAlerte }),
      masque: !subAlert.enabled,
    });
    alerte.querySelector('.calque-panneau')!.append(reglagesAlerte());
    poser(alerte);
    poser(titreSection('Calques', 'calques-titre'));
    for (let i = items.length - 1; i >= 0; i -= 1) {
      const it = items[i]!;
      // Le Fond et la Musique n'ont pas de position dans la pile : ils sont dans la section Scène.
      if (it.kind.type === 'Music' || it.kind.type === 'Background') continue;
      const rang = ligne({
        classe: `calque-item calque-${kindKey(it)}`,
        cle: `i${i}`,
        icone: iconeDe(it),
        nom: nomDe(it),
        libelle: itemLabel(it),
        depliable: true,
        onChoisir: () => choisirLigne(i),
        index: i,
        detail: resumeDe(it, itemAt(i)),
        interrupteur: interrupteur(i, it),
        masque: it.visible === false,
        poignee: true,
      });
      const panneau = rang.querySelector<HTMLElement>(':scope > .calque-panneau')!;
      if (it.kind.type === 'Countdown') panneau.append(reglageDuree(i, it as SceneItem & { kind: { type: 'Countdown'; durationSecs: number } }));
      poser(rang);
    }
    syncAjouter();
    syncCalques();
    ajusterResumes();
    // La liste garde sa position de défilement : redessiner n'est pas défiler.
    calquesListe.scrollTop = defilement;
    if (focus) {
      const li = [...calquesListe.children].find((c) => (c as HTMLElement).dataset.cle === focus!.cle);
      const cible = li?.querySelector<HTMLElement>(focus.part);
      if (cible && document.activeElement !== cible) cible.focus({ preventScroll: true });
    }
  }

  /** Choisir un rang le déplie ; choisir le rang déplié le replie. */
  function choisirLigne(i: number): void {
    if (state.selected === i) select(null);
    else select(i);
  }

  interface CommutateurSpec {
    on: boolean;
    libelle: string;
    inactif?: boolean;
    onBascule: () => void;
  }
  /** Interrupteur de la fiche : même dessin et même place pour tous les rangs. */
  function commutateur(spec: CommutateurSpec): HTMLButtonElement {
    const b = el('button', 'calque-interrupteur');
    b.type = 'button';
    b.setAttribute('role', 'switch');
    b.setAttribute('aria-checked', String(spec.on));
    b.setAttribute('aria-label', spec.libelle);
    if (spec.inactif) b.setAttribute('aria-disabled', 'true');
    b.append(el('span', 'interrupteur-piste'));
    b.addEventListener('click', () => {
      if (spec.inactif) return;
      spec.onBascule();
    });
    return b;
  }

  /** Interrupteur afficher / masquer d'un calque : enregistré avec la scène, sans changer la sélection. */
  function interrupteur(i: number, it: SceneItem): HTMLButtonElement {
    const on = it.visible !== false;
    return commutateur({
      on,
      libelle: `Afficher « ${it.kind.type === 'Text' ? it.kind.text : itemLabel(it)} »`,
      onBascule: () => {
        abortDrag();
        flushText();
        dispatch({ type: 'setVisible', index: i, visible: !on });
        renderItems();
        persist();
      },
    });
  }

  // ---------------------------------------------------------------- fiche de scène : en-tête (renommer, dupliquer, supprimer)

  const ficheNom = $('fiche-nom');
  const ficheChamp = $<HTMLInputElement>('fiche-champ');
  const ficheRenommer = $('fiche-renommer');
  const ficheTouche = document.querySelector<HTMLElement>('#fiche-entete .fiche-touche')!;
  let renommage = false;

  function renderFiche(): void {
    const i = state.scenes.findIndex((s) => s.name === state.current);
    ficheTouche.textContent = i >= 0 && i < 9 ? String(i + 1) : '';
    if (!renommage) ficheNom.textContent = state.current;
  }

  function startRename(): void {
    if (renommage || state.current === '') return;
    closeMenu(sceneMenu);
    renommage = true;
    ficheNom.hidden = true;
    ficheRenommer.hidden = true;
    ficheChamp.hidden = false;
    ficheChamp.value = state.current;
    ficheChamp.focus();
    ficheChamp.select();
  }
  function endRename(commit: boolean): void {
    if (!renommage) return;
    renommage = false;
    const ancien = state.current;
    const nom = ficheChamp.value.trim();
    ficheChamp.hidden = true;
    ficheNom.hidden = false;
    ficheRenommer.hidden = false;
    if (commit && nom !== ancien) {
      if (nom === '' || nom.length > MAX_SCENE_NAME) showError(new Error(nom === '' ? 'Le nom de la scène ne peut pas être vide.' : `Le nom de la scène dépasse ${MAX_SCENE_NAME} caractères.`));
      else if (state.scenes.some((s) => s.name === nom)) showError(new Error(`Une scène s'appelle déjà « ${nom} ».`));
      else {
        flushText();
        dispatch({ type: 'renameScene', name: nom });
        if (status.currentScene === ancien) status = { ...status, currentScene: nom };
        buildSceneBar();
        renderCalques();
        persist();
      }
    }
    renderFiche();
    ficheRenommer.focus();
  }
  ficheRenommer.addEventListener('click', startRename);
  ficheChamp.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') {
      ev.preventDefault();
      endRename(true);
    } else if (ev.key === 'Escape') {
      ev.preventDefault();
      ev.stopPropagation();
      endRename(false);
    }
  });
  ficheChamp.addEventListener('blur', () => endRename(true));

  /** Nom libre pour une copie : « X (copie) », puis « X (copie 2) »… */
  function nomDeCopie(base: string): string {
    const pris = new Set(state.scenes.map((s) => s.name));
    for (let n = 1; ; n += 1) {
      const nom = `${base} (${n === 1 ? 'copie' : `copie ${n}`})`.slice(0, MAX_SCENE_NAME);
      if (!pris.has(nom)) return nom;
    }
  }
  /** Recharge les scènes du backend (identifiants compris) et redessine la bande et le Plan. */
  async function reloadScenes(): Promise<void> {
    const list = await api.listScenes();
    state = reduce(state, { type: 'load', scenes: list });
    buildSceneBar();
    renderItems();
    renderTools(true);
    renderMode();
  }
  async function dupliquerScene(): Promise<void> {
    closeMenu(sceneMenu);
    flushText();
    const scene = currentScene(state);
    if (!scene) return;
    const copie = JSON.parse(JSON.stringify(scene)) as Scene;
    delete copie.id;
    // Un raccourci est unique : la copie n'a pas celui de la scène d'origine.
    delete copie.shortcut;
    copie.name = nomDeCopie(scene.name);
    try {
      await saving;
      await api.saveScene(copie);
      await reloadScenes();
      chooseScene(copie.name);
    } catch (e) {
      showError(e);
    }
  }
  async function supprimerScene(): Promise<void> {
    closeMenu(sceneMenu);
    flushText();
    const i = state.scenes.findIndex((s) => s.name === state.current);
    if (i < 0 || state.scenes.length <= 1) return;
    const nom = state.current;
    const voisine = (state.scenes[i + 1] ?? state.scenes[i - 1])!.name;
    abortDrag();
    try {
      await saving;
      await command(() => api.deleteScene(nom));
      state = reduce(state, { type: 'selectScene', name: voisine });
      status = { ...status, currentScene: voisine };
      await reloadScenes();
    } catch (e) {
      showError(e);
    }
  }
  const supprimerArme = new ArmedConfirm(() => paintSceneMenu());
  const sceneMenu: Menu = { button: $('fiche-menu-bouton'), panel: $('fiche-menu'), onOpen: () => paintSceneMenu(), onClose: () => supprimerArme.disarm() };
  function paintSceneMenu(): void {
    const seule = state.scenes.length <= 1;
    const sup = $<HTMLButtonElement>('fiche-supprimer');
    sup.disabled = seule;
    sup.querySelector('span')!.textContent = supprimerArme.armed ? 'Confirmer la suppression' : 'Supprimer la scène';
    sup.dataset.etat = supprimerArme.armed ? 'arme' : 'repos';
    $('fiche-note').hidden = !seule;
  }
  sceneMenu.button.addEventListener('click', () => toggle(sceneMenu));
  $('fiche-dupliquer').addEventListener('click', () => void dupliquerScene());
  $('fiche-supprimer').addEventListener('click', () => {
    if (!supprimerArme.armed) supprimerArme.arm();
    else if (supprimerArme.ready) {
      supprimerArme.disarm();
      void supprimerScene();
    }
  });

  /** Lignes toujours là, qui se choisissent comme Tchat (sans élément du Plan). */
  const LIGNES_FIXES = ['alerte'];
  function choisirFixe(cle: string): void {
    if (ligneChoisie === cle) {
      select(null);
      return;
    }
    select(null);
    ligneChoisie = cle;
    syncCalques();
  }

  /** Rang sélectionné et déplié : suit la sélection du Plan sans recréer la liste (le focus clavier reste en place). */
  function syncCalques(): void {
    let ouvert: HTMLElement | null = null;
    for (const li of calquesListe.querySelectorAll<HTMLElement>(':scope > li.calque')) {
      const fixe = LIGNES_FIXES.includes(li.dataset.cle ?? '');
      const sel = li.classList.contains('calque-tchat') ? chatSelected : fixe ? li.dataset.cle === ligneChoisie : li.dataset.index !== undefined && Number(li.dataset.index) === state.selected;
      if (sel) li.setAttribute('aria-current', 'true');
      else li.removeAttribute('aria-current');
      const bouton = li.querySelector<HTMLElement>('button.calque-bouton');
      bouton?.setAttribute('aria-pressed', String(sel));
      const ouvre = sel && li.dataset.depliable === 'true';
      li.dataset.ouvert = String(ouvre);
      // La ligne Tchat ne se déplie que si le tchat est affiché : sinon elle n'annonce pas de dépliage.
      if (bouton && li.dataset.depliable === 'true') {
        if (li.classList.contains('calque-tchat') && !chat.shown) bouton.removeAttribute('aria-expanded');
        else bouton.setAttribute('aria-expanded', String(ouvre));
      }
      const panneau = li.querySelector<HTMLElement>(':scope > .calque-panneau');
      if (panneau) panneau.hidden = !ouvre;
      // Taille du texte : le réglage de la ligne Tchat, construit à l'ouverture (et gardé tant qu'elle reste ouverte) et retiré à la fermeture.
      if (panneau && li.classList.contains('calque-tchat')) {
        if (!ouvre) panneau.replaceChildren();
        else if (panneau.childElementCount === 0) panneau.append(curseurTaille());
      }
      if (ouvre) ouvert = li;
    }
    // Les réglages du calque vivent dans sa ligne dépliée, et nulle part ailleurs.
    // Les lignes Tchat et Alerte de sub portent leurs propres réglages : ni champ, ni Miroir, ni Supprimer.
    const outils = ouvert !== null && ouvert.dataset.index !== undefined;
    const hote = (outils ? ouvert?.querySelector<HTMLElement>(':scope > .calque-panneau') : null) ?? reserve;
    if (outilsActif.parentElement !== hote) hote.append(outilsActif);
    outilsActif.hidden = !outils;
    if (ouvert) faireVoir(ouvert);
  }

  /** Fait défiler la liste (elle seule, sans animation) pour que le rang déplié soit entièrement visible, hors des fondus de bord (scrollIntoView « nearest »). */
  function faireVoir(li: HTMLElement): void {
    const l = calquesListe.getBoundingClientRect();
    const r = li.getBoundingClientRect();
    const marge = 16;
    if (r.bottom > l.bottom - marge) calquesListe.scrollTop += Math.min(r.bottom - (l.bottom - marge), r.top - l.top);
    else if (r.top < l.top + marge) calquesListe.scrollTop -= l.top + marge - r.top;
    majFondu();
  }

  /** Fondus de bord de la liste : seulement du côté où du contenu est caché. */
  function majFondu(): void {
    const haut = calquesListe.scrollTop > 1;
    const bas = calquesListe.scrollTop + calquesListe.clientHeight < calquesListe.scrollHeight - 1;
    calquesListe.dataset.fonduHaut = String(haut);
    calquesListe.dataset.fonduBas = String(bas);
  }
  calquesListe.addEventListener('scroll', majFondu, { passive: true });
  new ResizeObserver(majFondu).observe(calquesListe);
  new ResizeObserver(ajusterResumes).observe(calquesListe);
  void document.fonts.ready.then(ajusterResumes);
  new MutationObserver(majFondu).observe(calquesListe, { childList: true, subtree: true, attributes: true, attributeFilter: ['hidden', 'data-ouvert'] });

  /** Menu d'ajout : Écran, Webcam et Avatar une fois chacun par scène ; une option dont le calque existe déjà est désactivée. */
  function syncAjouter(): void {
    const items = currentScene(state)?.items ?? [];
    for (const [id, type] of [['ajouter-ecran', 'Screen'], ['ajouter-webcam', 'Webcam'], ['ajouter-avatar', 'Avatar']] as const) {
      const o = $(id);
      const present = items.some((it) => it.kind.type === type);
      o.setAttribute('aria-disabled', String(present));
      o.querySelector('.ajouter-deja')?.remove();
      if (present) o.append(el('span', 'ajouter-deja', 'déjà dans la scène'));
    }
  }

  function renderItems(): void {
    abortDrag();
    for (const e of itemEls()) e.remove();
    const scene = currentScene(state);
    (scene?.items ?? []).forEach((it, i) => {
      if (it.kind.type === 'Music') return;
      const e = el('div', 'item');
      e.dataset.kind = kindKey(it);
      e.dataset.index = String(i);
      e.tabIndex = 0;
      e.setAttribute('role', 'button');
      if (it.visible === false) e.dataset.masque = 'true';
      e.append(el('div', 'item-contenu'));
      setGeometry(e, it.transform);
      paintContent(e, it);
      cadre.append(e);
    });
    renderChatBox();
    renderCalques();
    syncSelection();
    syncMusicTranche();
  }

  /** Poignées et état de sélection, sans recréer les éléments (le geste en cours doit survivre). */
  function syncSelection(): void {
    syncCalques();
    itemEls().forEach((e) => {
      const sel = Number(e.dataset.index) === state.selected;
      e.dataset.selected = String(sel);
      e.setAttribute('aria-pressed', String(sel));
      const has = e.querySelector('.poignee') !== null;
      const fixe = e.dataset.kind === 'background';
      if (sel && !has && !fixe) {
        for (const h of e.dataset.kind === 'text' || e.dataset.kind === 'countdown' ? TEXT_HANDLES : HANDLES) {
          const p = el('div', 'poignee');
          p.dataset.handle = h;
          e.append(p);
        }
      } else if (!sel && has) {
        for (const p of e.querySelectorAll('.poignee')) p.remove();
      }
    });
  }

  function select(index: number | null): void {
    flushText();
    chatSelected = false;
    ligneChoisie = null;
    dispatch({ type: 'selectItem', index });
    syncChatSelection();
    syncSelection();
    renderTools(true);
    renderMode();
  }

  // Glisser et redimensionner (Pointer Events : souris, doigt et stylet)

  interface Drag {
    el: HTMLElement;
    scene: string;
    id: number;
    target: HTMLElement;
    index: number;
    op: 'move' | Handle;
    sx: number;
    sy: number;
    start: Rect;
    fw: number;
    fh: number;
    moved: boolean;
    raw: Rect;
  }
  let drag: Drag | null = null;

  function showGuides(xs: number[], ys: number[]): void {
    for (const g of cadre.querySelectorAll('.guide')) g.remove();
    for (const x of xs) {
      const g = el('div', 'guide');
      g.dataset.axe = 'x';
      g.style.setProperty('left', pct(x));
      cadre.append(g);
    }
    for (const y of ys) {
      const g = el('div', 'guide');
      g.dataset.axe = 'y';
      g.style.setProperty('top', pct(y));
      cadre.append(g);
    }
  }

  function endDrag(): void {
    if (!drag) return;
    const d = drag;
    drag = null;
    delete d.el.dataset.leve;
    if (d.target.isConnected && d.target.hasPointerCapture(d.id)) d.target.releasePointerCapture(d.id);
    showGuides([], []);
  }

  /** Abandonne le geste en cours : l'élément retrouve sa géométrie enregistrée, rien n'est écrit. */
  function abortDrag(): void {
    const d = drag;
    if (!d) return;
    const original = d.scene === state.current ? currentScene(state)?.items[d.index]?.transform : undefined;
    if (d.el.isConnected && original) {
      d.el.classList.remove('depose');
      setGeometry(d.el, original);
    }
    endDrag();
  }

  cadre.addEventListener('pointerdown', (ev) => {
    if (ev.pointerType === 'mouse' && ev.button !== 0) return;
    if (drag) return;
    const target = ev.target as Element;
    if (target.closest('.tchat-boite')) return;
    const itemEl = target.closest<HTMLElement>('.item');
    if (!itemEl) {
      if (state.selected !== null || chatSelected || ligneChoisie !== null) select(null);
      return;
    }
    const index = Number(itemEl.dataset.index);
    const handle = target.closest<HTMLElement>('.poignee')?.dataset.handle as Handle | undefined;
    if (state.selected !== index) select(index);
    const scene = currentScene(state);
    // Le fond est plein cadre et fixe : on le sélectionne (menu Thème), on ne le déplace pas.
    if (scene?.items[index]?.kind.type === 'Background') return;
    const start = scene?.items[index]?.transform;
    if (!start) return;
    if (isTextual(scene?.items[index]) && handle) pinSize(index, itemEl);
    // La hauteur d'un texte est celle de son image : le geste part de la boîte que l'on voit.
    if (itemEl.dataset.hauteur !== undefined) start.h = Number(itemEl.dataset.hauteur);
    const f = cadre.getBoundingClientRect();
    const holder = (handle ? (target.closest('.poignee') as HTMLElement) : itemEl);
    holder.setPointerCapture(ev.pointerId);
    drag = {
      el: itemEl, scene: state.current, id: ev.pointerId, target: holder, index, op: handle ?? 'move',
      sx: ev.clientX, sy: ev.clientY, start: { ...start }, fw: f.width, fh: f.height, moved: false, raw: { ...start },
    };
  });

  // Toucher le tapis autour du cadre désélectionne (le cadre peut être entièrement recouvert).
  const sceneZone = $('scene-zone');
  sceneZone.addEventListener('pointerdown', (ev) => {
    if (ev.target === sceneZone && (state.selected !== null || chatSelected || ligneChoisie !== null)) {
      abortDrag();
      select(null);
    }
  });

  cadre.addEventListener('pointermove', (ev) => {
    const d = drag;
    if (!d || ev.pointerId !== d.id) return;
    if (!d.el.isConnected || d.scene !== state.current) {
      endDrag();
      return;
    }
    const dx = ev.clientX - d.sx;
    const dy = ev.clientY - d.sy;
    if (!d.moved && Math.hypot(dx, dy) < DRAG_SLOP_PX) return;
    const e = d.el;
    d.moved = true;
    e.dataset.leve = 'true';
    e.classList.remove('depose');
    // L'élément suit le pointeur au pixel, sans aimantation ; les guides annoncent le calage du dépôt.
    const ndx = dx / d.fw;
    const ndy = dy / d.fh;
    d.raw = d.op === 'move' ? moveRect(d.start, ndx, ndy) : resizeRect(d.start, d.op, ndx, ndy);
    setGeometry(e, d.raw);
    if (d.op !== 'move' && e.dataset.hauteur !== undefined) drawText(e, d.raw.w);
    const tolX = SNAP_PX / d.fw;
    const tolY = SNAP_PX / d.fh;
    const snap = d.op === 'move' ? snapMove(d.raw, tolX, tolY) : snapResize(d.raw, d.op, tolX, tolY);
    showGuides(snap.guidesX, snap.guidesY);
  });

  cadre.addEventListener('pointerup', (ev) => {
    const d = drag;
    if (!d || ev.pointerId !== d.id) return;
    const e = d.el;
    if (!e.isConnected || d.scene !== state.current) {
      endDrag();
      return;
    }
    if (d.moved) {
      const tolX = SNAP_PX / d.fw;
      const tolY = SNAP_PX / d.fh;
      const snap = d.op === 'move' ? snapMove(d.raw, tolX, tolY) : snapResize(d.raw, d.op, tolX, tolY);
      dispatch({ type: 'setTransform', index: d.index, transform: snap.rect });
      const final = currentScene(state)!.items[d.index]!.transform;
      const changes = Math.abs(final.x - d.raw.x) + Math.abs(final.y - d.raw.y) + Math.abs(final.w - d.raw.w) + Math.abs(final.h - d.raw.h) > 1e-6;
      e.classList.toggle('depose', changes);
      setGeometry(e, final);
      if (e.dataset.hauteur !== undefined) drawText(e);
      persist();
    }
    endDrag();
  });

  const abort = (ev: PointerEvent): void => {
    if (!drag || ev.pointerId !== drag.id) return;
    abortDrag();
  };
  cadre.addEventListener('pointercancel', abort);
  cadre.addEventListener('lostpointercapture', abort);

  cadre.addEventListener('keydown', (ev) => {
    const e = (ev.target as Element).closest<HTMLElement>('.item');
    if (!e || ev.target !== e) return;
    const index = Number(e.dataset.index);
    if (ev.key === 'Enter' || ev.key === ' ') {
      ev.preventDefault();
      if (state.selected !== index) select(index);
      return;
    }
    const arrows: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    const dir = arrows[ev.key];
    if (!dir || state.selected !== index || currentScene(state)?.items[index]?.kind.type === 'Background') return;
    ev.preventDefault();
    const step = ev.shiftKey ? NUDGE_LARGE : NUDGE;
    const t = currentScene(state)!.items[index]!.transform;
    dispatch({ type: 'setTransform', index, transform: moveRect(t, dir[0] * step, dir[1] * step) });
    setGeometry(e, currentScene(state)!.items[index]!.transform);
    persist();
  });

  // ---------------------------------------------------------------- tchat à l'antenne

  const chatRect = (): Rect => ({ x: chat.x, y: chat.y, w: chat.w, h: chat.h });
  const chatEl = (): HTMLElement | null => cadre.querySelector<HTMLElement>(':scope > .tchat-boite');

  /** L'état du tchat se lit sur l'interrupteur de sa ligne (redessinée avec la liste) et sur les pictogrammes du socle. */
  function paintChatButton(): void {
    syncPictos();
  }

  /** Boîte schématique du tchat : présente dans le Plan de chaque scène tant que le tchat est affiché, toujours au-dessus. */
  function renderChatBox(): void {
    chatEl()?.remove();
    if (!chat.shown) return;
    const e = el('div', 'tchat-boite');
    e.dataset.kind = 'tchat';
    e.tabIndex = 0;
    e.setAttribute('role', 'button');
    e.setAttribute('aria-label', 'Tchat : boîte commune à toutes les scènes');
    const contenu = el('div', 'item-contenu');
    contenu.append(el('span', 'etiquette', 'Tchat'));
    e.append(contenu);
    setGeometry(e, chatRect());
    cadre.append(e);
    syncChatSelection();
  }

  /** Poignées et état de sélection de la boîte du tchat. */
  function syncChatSelection(): void {
    const e = chatEl();
    if (!e) return;
    e.dataset.selected = String(chatSelected);
    e.setAttribute('aria-pressed', String(chatSelected));
    const has = e.querySelector('.poignee') !== null;
    if (chatSelected && !has) {
      for (const h of HANDLES) {
        const p = el('div', 'poignee');
        p.dataset.handle = h;
        e.append(p);
      }
    } else if (!chatSelected && has) {
      for (const p of e.querySelectorAll('.poignee')) p.remove();
    }
    syncCalques();
  }

  function selectChat(): void {
    select(null);
    chatSelected = true;
    syncChatSelection();
    renderTools(true);
    renderMode();
  }

  /** Enregistre l'état commun ; en cas d'échec, l'état précédent est rétabli et l'erreur annoncée. */
  async function saveChat(next: ChatLayer, previous: ChatLayer): Promise<void> {
    try {
      await api.setChatLayer(next);
    } catch (e) {
      chat = previous;
      paintChatButton();
      renderItems();
      renderTools(true);
      renderMode();
      showError(e);
    }
  }

  // Taille du texte du tchat : un curseur dans la ligne Tchat dépliée, au dessin des réglages de la section Webcam.
  let tailleEnvoi: ReturnType<typeof setTimeout> | null = null;
  function envoyerTaille(): Promise<void> {
    tailleEnvoi = null;
    return api.setChatLayer(chat).catch((e: unknown) => showError(e));
  }
  /** Envois limités en cadence (un par 80 ms au plus), le dernier valant toujours : le Résultat suit le geste. */
  function planifierTaille(): void {
    if (tailleEnvoi === null) tailleEnvoi = setTimeout(envoyerTaille, 80);
  }
  function curseurTaille(): HTMLElement {
    const panneau = el('div', 'image-panneau');
    const ligne = el('div', 'image-ligne');
    const label = el('label', '', 'Taille');
    label.htmlFor = 'tchat-taille';
    const sortie = el('output', '', `${chat.textScale} %`);
    sortie.dataset.valeur = 'Taille du texte';
    const c = document.createElement('input');
    c.type = 'range';
    c.id = 'tchat-taille';
    c.className = 'image-curseur';
    c.min = String(TEXT_SCALE_MIN);
    c.max = String(TEXT_SCALE_MAX);
    c.step = String(TEXT_SCALE_STEP);
    c.value = String(chat.textScale);
    c.setAttribute('aria-label', 'Taille du texte');
    c.addEventListener('input', () => {
      const v = clampTextScale(Number(c.value));
      chat = { ...chat, textScale: v };
      sortie.textContent = `${v} %`;
      planifierTaille();
    });
    ligne.append(label, c, sortie);
    panneau.append(ligne);
    return panneau;
  }

  /** Interrupteur de la ligne Tchat : affiche ou masque le tchat à l'antenne (état commun à toutes les scènes). */
  function basculerTchat(): void {
    if (changementProfil) return;
    const previous = chat;
    chat = { ...chat, shown: !chat.shown };
    if (!chat.shown) chatSelected = false;
    paintChatButton();
    renderChatBox();
    renderCalques();
    renderTools(true);
    renderMode();
    void saveChat(chat, previous);
  }

  interface ChatDrag {
    id: number;
    target: HTMLElement;
    op: 'move' | Handle;
    sx: number;
    sy: number;
    start: Rect;
    fw: number;
    fh: number;
    moved: boolean;
    raw: Rect;
  }
  let chatDrag: ChatDrag | null = null;

  function endChatDrag(): void {
    const d = chatDrag;
    if (!d) return;
    chatDrag = null;
    const e = chatEl();
    if (e) delete e.dataset.leve;
    if (d.target.isConnected && d.target.hasPointerCapture(d.id)) d.target.releasePointerCapture(d.id);
    showGuides([], []);
  }

  cadre.addEventListener('pointerdown', (ev) => {
    if (ev.pointerType === 'mouse' && ev.button !== 0) return;
    const target = ev.target as Element;
    const e = target.closest<HTMLElement>('.tchat-boite');
    if (!e || chatDrag || drag) return;
    const handle = target.closest<HTMLElement>('.poignee')?.dataset.handle as Handle | undefined;
    if (!chatSelected) selectChat();
    const f = cadre.getBoundingClientRect();
    const holder = handle ? (target.closest('.poignee') as HTMLElement) : e;
    holder.setPointerCapture(ev.pointerId);
    chatDrag = {
      id: ev.pointerId, target: holder, op: handle ?? 'move', sx: ev.clientX, sy: ev.clientY,
      start: chatRect(), fw: f.width, fh: f.height, moved: false, raw: chatRect(),
    };
  });

  cadre.addEventListener('pointermove', (ev) => {
    const d = chatDrag;
    const e = chatEl();
    if (!d || !e || ev.pointerId !== d.id) return;
    const dx = ev.clientX - d.sx;
    const dy = ev.clientY - d.sy;
    if (!d.moved && Math.hypot(dx, dy) < DRAG_SLOP_PX) return;
    d.moved = true;
    e.dataset.leve = 'true';
    d.raw = d.op === 'move' ? moveRect(d.start, dx / d.fw, dy / d.fh) : resizeRect(d.start, d.op, dx / d.fw, dy / d.fh);
    setGeometry(e, d.raw);
    const tolX = SNAP_PX / d.fw;
    const tolY = SNAP_PX / d.fh;
    const snap = d.op === 'move' ? snapMove(d.raw, tolX, tolY) : snapResize(d.raw, d.op, tolX, tolY);
    showGuides(snap.guidesX, snap.guidesY);
  });

  cadre.addEventListener('pointerup', (ev) => {
    const d = chatDrag;
    const e = chatEl();
    if (!d || ev.pointerId !== d.id) return;
    if (e && d.moved) {
      const tolX = SNAP_PX / d.fw;
      const tolY = SNAP_PX / d.fh;
      const snap = d.op === 'move' ? snapMove(d.raw, tolX, tolY) : snapResize(d.raw, d.op, tolX, tolY);
      const previous = chat;
      chat = { ...chat, ...snap.rect };
      setGeometry(e, chatRect());
      // Une seule écriture, à la fin du geste.
      void saveChat(chat, previous);
    }
    endChatDrag();
  });

  const abortChat = (ev: PointerEvent): void => {
    const d = chatDrag;
    if (!d || ev.pointerId !== d.id) return;
    const e = chatEl();
    if (e) setGeometry(e, chatRect());
    endChatDrag();
  };
  cadre.addEventListener('pointercancel', abortChat);
  cadre.addEventListener('lostpointercapture', abortChat);

  cadre.addEventListener('keydown', (ev) => {
    const e = (ev.target as Element).closest<HTMLElement>('.tchat-boite');
    if (!e || ev.target !== e) return;
    if (ev.key === 'Enter' || ev.key === ' ') {
      ev.preventDefault();
      if (!chatSelected) selectChat();
      return;
    }
    const arrows: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    const dir = arrows[ev.key];
    if (!dir || !chatSelected) return;
    ev.preventDefault();
    const step = ev.shiftKey ? NUDGE_LARGE : NUDGE;
    const previous = chat;
    chat = { ...chat, ...moveRect(chatRect(), dir[0] * step, dir[1] * step) };
    setGeometry(e, chatRect());
    void saveChat(chat, previous);
  });

  // ---------------------------------------------------------------- barre d'outils de l'élément

  const outilsActif = $('outils-actif');
  const outilLabel = $('outil-label');
  const outilChamp = $<HTMLInputElement>('outil-champ');
  const outilSupprimer = $('outil-supprimer');
  const outilMiroir = $('outil-miroir');
  const reglagesTexte = $('reglages-texte');

  function selectedItem(): SceneItem | undefined {
    return state.selected === null ? undefined : currentScene(state)?.items[state.selected];
  }

  /** `refill` : recopie la valeur du champ (changement de sélection) ; sinon on ne touche pas à la saisie en cours. */
  function renderTools(refill: boolean): void {
    const it = selectedItem();
    if (!it) return;
    const k = it.kind;
    const editable = k.type === 'Text';
    $('reglage-champ').hidden = !editable;
    // Miroir : propre à l'élément Webcam de la scène (la source est partagée entre les scènes).
    $('reglage-miroir').hidden = k.type !== 'Webcam';
    outilMiroir.setAttribute('aria-checked', String(it.mirror === true));
    outilLabel.textContent = 'Texte';
    if (k.type === 'Text') {
      outilChamp.inputMode = 'text';
      if (refill) outilChamp.value = k.text;
    }
    reglagesTexte.hidden = !isTextual(it);
    if (isTextual(it)) syncReglagesTexte(it);
    // Les réglages viennent d'apparaître : la ligne dépliée est ramenée entièrement dans la vue.
    const ouvert = calquesListe.querySelector<HTMLElement>(':scope > li[data-ouvert="true"]');
    if (ouvert) faireVoir(ouvert);
  }

  /** Flèches gauche et droite dans un groupe de boutons à choix unique. */
  function flechesGroupe(groupe: HTMLElement): void {
    groupe.addEventListener('keydown', (ev) => {
      const boutons = [...groupe.querySelectorAll<HTMLElement>('.segment')];
      const i = boutons.indexOf(document.activeElement as HTMLElement);
      if (i < 0 || (ev.key !== 'ArrowLeft' && ev.key !== 'ArrowRight')) return;
      ev.preventDefault();
      const to = boutons[(i + (ev.key === 'ArrowRight' ? 1 : boutons.length - 1)) % boutons.length]!;
      to.focus();
      to.click();
    });
  }

  // Section Vidéo : réglages de la sortie, verrouillés pendant un direct sauf la luminosité HDR.
  const videoPanneau = $('video-panneau');
  const CHOIX_VIDEO: Array<{ cle: 'format' | 'height' | 'fps' | 'encodage'; nom: string; choix: Array<{ id: string; texte: string; nom?: string; aide?: string }> }> = [
    { cle: 'format', nom: 'Format', choix: Object.keys(FORMAT_SIZES).map((id) => ({ id, texte: id })) },
    { cle: 'height', nom: 'Définition', choix: ['720', '900', '1080'].map((id) => ({ id, texte: `${id}p` })) },
    { cle: 'fps', nom: 'Images par seconde', choix: ['30', '60'].map((id) => ({ id, texte: id })) },
    { cle: 'encodage', nom: 'Encodage', choix: [
      { id: 'qualite', texte: 'Qualité', aide: 'Image la plus fine, encodeur plus chargé.' },
      { id: 'p4', texte: 'P4', nom: 'Performance P4', aide: 'Encodeur moins chargé et moins de latence, image très légèrement moins fine.' },
      { id: 'p3', texte: 'P3', nom: 'Performance P3', aide: 'Encodeur le moins chargé, image un peu moins fine.' },
    ] },
  ];
  const CURSEURS_VIDEO = [
    { cle: 'bitrateKbps', nom: 'Débit, kb/s', min: 2000, max: 8000, pas: 500, neutre: 6000, aide: 'Twitch conseille 6 000 kb/s au plus.' },
    { cle: 'hdrBrightness', nom: 'Luminosité HDR', min: -100, max: 100, pas: 1, neutre: 0, aide: "Pour un écran en HDR dans Windows : éclaircit ou assombrit l'image diffusée. Sans effet sur un écran SDR." },
  ] as const;
  let video: VideoOutput = { height: 1080, fps: 60, bitrateKbps: 6000, hdrBrightness: 0 };
  let videoMinuteur: ReturnType<typeof setTimeout> | null = null;
  let videoEnvois = 0;
  async function envoyerVideo(): Promise<void> {
    videoMinuteur = null;
    videoEnvois += 1;
    try {
      await api.setVideoOutput(video);
      status = { ...status, video };
    } catch (e) {
      showError(e);
      video = status.video ?? video;
    }
    videoEnvois -= 1;
    renderVideo();
  }
  /** Envois limités en cadence (un par 50 ms au plus), le dernier valant toujours. */
  function reglerVideo(part: Partial<VideoOutput>): void {
    video = { ...video, ...part };
    videoMinuteur ??= setTimeout(() => void envoyerVideo(), 50);
    renderVideo();
  }
  function choisirVideo(cle: (typeof CHOIX_VIDEO)[number]['cle'], id: string): void {
    if (cle === 'format') {
      api.setOutputFormat(id).then(() => {
        status = { ...status, outputFormat: id };
        renderFormat();
      }, showError);
    } else if (cle === 'encodage') {
      api.setEncoding(id).then(() => {
        status = { ...status, encoding: id };
        renderVideo();
      }, showError);
    } else reglerVideo({ [cle]: Number(id) });
  }
  const lignesChoix = CHOIX_VIDEO.map(({ cle, nom, choix }) => {
    const ligne = el('div', 'image-ligne');
    const lib = el('span', 'video-lib', nom);
    lib.id = `video-${cle}-lib`;
    const groupe = el('div', 'groupe');
    groupe.id = `video-${cle}`;
    groupe.setAttribute('role', 'radiogroup');
    groupe.setAttribute('aria-labelledby', lib.id);
    for (const c of choix) {
      const b = el('button', 'segment', c.texte);
      b.type = 'button';
      b.dataset.choix = c.id;
      b.setAttribute('role', 'radio');
      if (c.nom) b.setAttribute('aria-label', c.nom);
      if (c.aide) b.title = c.nom ? `${c.nom} : ${c.aide}` : c.aide;
      b.addEventListener('click', () => {
        if (!status.streaming && b.getAttribute('aria-checked') !== 'true') choisirVideo(cle, c.id);
      });
      groupe.append(b);
    }
    flechesGroupe(groupe);
    ligne.append(lib, groupe);
    return ligne;
  });
  const lignesCurseur = CURSEURS_VIDEO.map(({ cle, nom, min, max, pas, neutre, aide }) => {
    const ligne = el('div', 'image-ligne');
    ligne.title = aide;
    const c = document.createElement('input');
    c.type = 'range';
    c.id = `video-${cle}`;
    c.className = 'image-curseur';
    c.min = String(min);
    c.max = String(max);
    c.step = String(pas);
    const lib = el('label', '', nom);
    lib.htmlFor = c.id;
    const sortie = el('output', '');
    sortie.htmlFor.add(c.id);
    c.addEventListener('input', () => reglerVideo({ [cle]: Number(c.value) }));
    c.addEventListener('dblclick', () => { if (!c.disabled) reglerVideo({ [cle]: neutre }); });
    ligne.append(lib, c, sortie);
    return ligne;
  });
  videoPanneau.append(...lignesChoix.slice(0, 3), lignesCurseur[0]!, lignesChoix[3]!, lignesCurseur[1]!);
  const nombreVideo = new Intl.NumberFormat('fr-FR');
  function renderVideo(): void {
    if (status.video && videoMinuteur === null && videoEnvois === 0) video = status.video;
    const choisi = { format: status.outputFormat, height: String(video.height), fps: String(video.fps), encodage: status.encoding };
    for (const { cle } of CHOIX_VIDEO) {
      for (const b of $(`video-${cle}`).querySelectorAll<HTMLElement>('.segment')) {
        b.setAttribute('aria-checked', String(b.dataset.choix === choisi[cle]));
        b.setAttribute('aria-disabled', String(status.streaming));
      }
    }
    for (const { cle } of CURSEURS_VIDEO) {
      const c = $<HTMLInputElement>(`video-${cle}`);
      c.value = String(video[cle]);
      c.nextElementSibling!.textContent = nombreVideo.format(video[cle]);
      c.disabled = status.streaming && cle === 'bitrateKbps';
    }
    $('video-verrou').hidden = !status.streaming;
  }
  /** Pose le rapport du cadre (Plan, vignettes, Résultat) et la section Vidéo ; appelée à chaque état reçu. */
  function renderFormat(): void {
    const f = FORMAT_SIZES[status.outputFormat] ?? FORMAT_SIZES['16:9']!;
    const root = document.documentElement.style;
    root.setProperty('--ratio', `${f.w} / ${f.h}`);
    root.setProperty('--ratio-n', String(f.ratio));
    renderVideo();
    // Le format change la largeur du cadre en pixels de l'image : les retours à la ligne sont à refaire.
    if (formatDessine !== status.outputFormat) {
      formatDessine = status.outputFormat;
      redrawTexts();
    }
  }
  let formatDessine = '';

  /** Nom du choix dans sa pastille : l'ellipse coupe un nom long, le nom complet se lit dans title. */
  function poserNom(bouton: HTMLElement, nom: HTMLElement, texte: string): void {
    nom.textContent = texte;
    bouton.title = texte;
  }
  // Écran diffusé : la liste est relue à chaque ouverture (une TV s'allume en cours de séance).
  const ecranBouton = $('ecran-bouton');
  const ecranMenu = $('ecran-menu');
  const ecran: Menu = { button: ecranBouton, panel: ecranMenu, onOpen: () => void fillEcrans() };
  const poserEcran = (nom: string | undefined): void => poserNom(ecranBouton, $('ecran-nom'), nom ?? 'automatique');
  async function fillEcrans(): Promise<void> {
    try {
      const w = await api.listScreens();
      poserEcran(w.selected?.name);
      const choix = [{ id: null, name: 'Automatique (écran principal)' }, ...w.devices];
      ecranMenu.replaceChildren(...choix.map(({ id, name }) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'btn';
        b.dataset.variant = 'discret';
        b.setAttribute('role', 'option');
        b.setAttribute('aria-selected', String(id === (w.selected?.id ?? null)));
        b.append(el('span', '', name));
        b.addEventListener('click', () => {
          closeMenu(ecran, true);
          api.setScreen(id).then(() => {
            poserEcran(id === null ? undefined : name);
            return refreshStatus();
          }).catch((e: unknown) => showError(e));
        });
        return b;
      }));
    } catch (e) {
      showError(e);
    }
  }
  ecranBouton.addEventListener('click', () => toggle(ecran));

  // Choix de la caméra (global, enregistré par le backend) : uniquement dans le panneau de la webcam.
  const cameraBouton = $('camera-bouton');
  const cameraMenu = $('camera-menu');
  const cameraNom = $('camera-nom');
  const cameraEtat = { selected: null as string | null };
  const camera: Menu = { button: cameraBouton, panel: cameraMenu, onOpen: () => void fillCameras() };
  async function fillCameras(): Promise<void> {
    try {
      const w = await api.listWebcams();
      cameraEtat.selected = w.selected;
      poserNom(cameraBouton, cameraNom, w.selected ?? 'automatique');
      const choices: Array<[string | null, string]> = [[null, 'Automatique (caméra physique)'], ...w.devices.map((d): [string, string] => [d, d])];
      cameraMenu.replaceChildren(...choices.map(([value, label]) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'btn';
        b.dataset.variant = 'discret';
        b.setAttribute('role', 'option');
        b.setAttribute('aria-selected', String(value === w.selected));
        if (value !== null) b.dataset.camera = value;
        b.append(el('span', '', label));
        b.addEventListener('click', () => {
          closeMenu(camera, true);
          api.setWebcam(value).then(() => {
            cameraEtat.selected = value;
            poserNom(cameraBouton, cameraNom, value ?? 'automatique');
            void fillImage();
            return refreshStatus();
          }).catch((e: unknown) => showError(e));
        });
        return b;
      }));
    } catch (e) {
      showError(e);
    }
  }
  cameraBouton.addEventListener('click', () => toggle(camera));

  outilChamp.addEventListener('input', () => {
    const it = selectedItem();
    if (state.selected === null || it?.kind.type !== 'Text') return;
    if (outilChamp.value.length > MAX_TEXT) outilChamp.value = outilChamp.value.slice(0, MAX_TEXT);
    dispatch({ type: 'setText', index: state.selected, text: outilChamp.value });
    textDirty = true;
    const e = itemAt(state.selected);
    const now = selectedItem();
    if (e && now) paintContent(e, now);
    // Le rang suit la saisie sans être redessiné : le champ, qui est dans la ligne, garde le focus.
    const li = calquesListe.querySelector<HTMLElement>(`:scope > li[data-index="${state.selected}"]`);
    if (li && now) {
      li.querySelector('.calque-nom')!.textContent = nomDe(now);
      ajusterResumes();
      li.querySelector('.calque-interrupteur')?.setAttribute('aria-label', `Afficher « ${now.kind.type === 'Text' ? now.kind.text : itemLabel(now)} »`);
    }
  });

  outilChamp.addEventListener('change', () => {
    const it = selectedItem();
    const index = state.selected;
    if (index === null || !it) return;
    if (it.kind.type === 'Text') {
      textDirty = false;
      persist();
    }
  });
  outilChamp.addEventListener('blur', flushText);
  outilChamp.addEventListener('keydown', (ev) => {
    if (ev.key === 'Enter') outilChamp.blur();
  });

  // ---------------------------------------------------------------- réordonner les calques

  /** Rangs qu'on peut réordonner, de haut en bas (le Fond, les lignes fixes et la musique n'en font pas partie). */
  function rangsMobiles(): HTMLElement[] {
    return [...calquesListe.querySelectorAll<HTMLElement>(':scope > li.calque-item')].filter((li) => li.querySelector('.calque-poignee') !== null);
  }

  /** Change l'empilement du calque `index` pour `to` (indices de la scène), puis redessine, enregistre et garde la sélection. */
  function deplacer(index: number, to: number): void {
    if (index === to) return;
    flushText();
    dispatch({ type: 'moveItem', index, to });
    renderItems();
    renderTools(false);
    persist();
  }

  /** Voisin de la ligne sélectionnée dans la pile : `haut` = plus haut dans l'empilement. */
  function voisinPile(index: number, haut: boolean): number | null {
    const items = currentScene(state)?.items ?? [];
    const it = items[index];
    if (!it || it.kind.type === 'Background' || it.kind.type === 'Music') return null;
    for (let j = index + (haut ? 1 : -1); j >= 0 && j < items.length; j += haut ? 1 : -1) {
      const t = items[j]!.kind.type;
      if (t === 'Music') continue;
      return t === 'Background' ? null : j;
    }
    return null;
  }

  /** Déplace d'une place le calque `index` (flèches de sa poignée) ; le focus reste sur sa poignée, à sa nouvelle place. */
  function deplacerAuClavier(index: number, haut: boolean): void {
    const to = voisinPile(index, haut);
    if (to === null) return;
    deplacer(index, to);
    calquesListe.querySelector<HTMLElement>(`:scope > li[data-index="${to}"] .calque-poignee`)?.focus({ preventScroll: true });
  }

  interface Reordre {
    li: HTMLElement;
    poignee: HTMLElement;
    id: number;
    sy: number;
    rangs: HTMLElement[];
    p: number;
    tops: number[];
    cible: number;
    dy: number;
    hauteur: number;
    liste: number;
  }
  let reordre: Reordre | null = null;

  function placerReordre(r: Reordre, dy: number): void {
    const min = r.tops[0]! - r.tops[r.p]!;
    const max = r.tops[r.tops.length - 1]! - r.tops[r.p]!;
    // Au-delà d'une borne la ligne tenue résiste au lieu de buter (C4) : d * h * .55 / (h + .55 * |d|), h la hauteur de la liste.
    const resiste = (d: number) => (d * r.liste * 0.55) / (r.liste + 0.55 * d);
    r.dy = dy < min ? min - resiste(min - dy) : dy > max ? max + resiste(dy - max) : dy;
    // La place visée est celle dont le haut est le plus proche du haut de la ligne soulevée.
    const top = r.tops[r.p]! + r.dy;
    let q = 0;
    for (let k = 1; k < r.tops.length; k += 1) if (Math.abs(r.tops[k]! - top) < Math.abs(r.tops[q]! - top)) q = k;
    r.cible = q;
    r.li.style.transform = `translateY(${r.dy}px)`;
    r.rangs.forEach((li, k) => {
      if (k === r.p) return;
      let vers = k;
      if (r.p < r.cible && k > r.p && k <= r.cible) vers = k - 1;
      else if (r.cible < r.p && k >= r.cible && k < r.p) vers = k + 1;
      li.style.transform = vers === k ? '' : `translateY(${r.tops[vers]! - r.tops[k]!}px)`;
    });
  }

  function finReordre(r: Reordre): void {
    window.removeEventListener('keydown', toucheReordre, true);
    r.poignee.removeEventListener('pointermove', mouvementReordre);
    r.poignee.removeEventListener('pointerup', leverReordre);
    r.poignee.removeEventListener('pointercancel', annulerReordre);
    r.poignee.removeEventListener('lostpointercapture', annulerReordre);
    if (r.poignee.hasPointerCapture(r.id)) r.poignee.releasePointerCapture(r.id);
    delete calquesListe.dataset.glisse;
    reordre = null;
  }

  function remettreRangs(r: Reordre): void {
    // Retour immédiat à la place de départ : pas de glissement de retour (il serait en cours si le geste est annulé).
    for (const li of r.rangs) {
      li.style.transition = 'none';
      li.style.transform = '';
      delete li.dataset.leve;
      delete li.dataset.depose;
    }
    void calquesListe.offsetHeight;
    for (const li of r.rangs) li.style.transition = '';
  }

  function debutReordre(ev: PointerEvent, li: HTMLElement): void {
    if (reordre || (ev.pointerType === 'mouse' && ev.button !== 0)) return;
    const rangs = rangsMobiles();
    const p = rangs.indexOf(li);
    if (p < 0) return;
    ev.preventDefault();
    abortDrag();
    const poignee = ev.currentTarget as HTMLElement;
    // La ligne soulevée se replie le temps du geste : toutes les places ont alors la même hauteur.
    li.dataset.leve = 'true';
    calquesListe.dataset.glisse = 'true';
    const tops = rangs.map((r) => r.getBoundingClientRect().top);
    reordre = { li, poignee, id: ev.pointerId, sy: ev.clientY, rangs, p, tops, cible: p, dy: 0, hauteur: li.getBoundingClientRect().height, liste: calquesListe.getBoundingClientRect().height };
    poignee.setPointerCapture(ev.pointerId);
    poignee.addEventListener('pointermove', mouvementReordre);
    poignee.addEventListener('pointerup', leverReordre);
    poignee.addEventListener('pointercancel', annulerReordre);
    poignee.addEventListener('lostpointercapture', annulerReordre);
    window.addEventListener('keydown', toucheReordre, true);
  }

  function mouvementReordre(ev: PointerEvent): void {
    if (!reordre || ev.pointerId !== reordre.id) return;
    placerReordre(reordre, ev.clientY - reordre.sy);
  }

  function annulerReordre(): void {
    const r = reordre;
    if (!r) return;
    finReordre(r);
    remettreRangs(r);
  }

  function toucheReordre(ev: KeyboardEvent): void {
    if (ev.key !== 'Escape' || !reordre) return;
    ev.preventDefault();
    ev.stopPropagation();
    annulerReordre();
  }

  function leverReordre(ev: PointerEvent): void {
    const r = reordre;
    if (!r || ev.pointerId !== r.id) return;
    placerReordre(r, ev.clientY - r.sy);
    finReordre(r);
    const de = Number(r.rangs[r.p]!.dataset.index);
    const vers = Number(r.rangs[r.cible]!.dataset.index);
    const fin = () => {
      remettreRangs(r);
      deplacer(de, vers);
    };
    if (r.cible === r.p && r.dy === 0) return fin();
    // La ligne se cale sur sa place (la préférence de mouvement réduit coupe les transitions : elle y est tout de suite).
    r.li.dataset.depose = 'true';
    delete r.li.dataset.leve;
    r.li.style.transform = `translateY(${r.tops[r.cible]! - r.tops[r.p]!}px)`;
    const reduit = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (reduit) fin();
    else window.setTimeout(fin, 160);
  }

  function deleteSelected(): void {
    if (state.selected === null) return;
    abortDrag();
    textDirty = false;
    dispatch({ type: 'deleteItem', index: state.selected });
    renderItems();
    renderTools(true);
    renderMode();
    persist();
  }
  outilSupprimer.addEventListener('click', deleteSelected);
  outilMiroir.addEventListener('click', () => {
    const it = selectedItem();
    if (state.selected === null || it?.kind.type !== 'Webcam') return;
    dispatch({ type: 'setMirror', index: state.selected, mirror: it.mirror !== true });
    renderTools(false);
    majResume(state.selected);
    persist();
  });
  document.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Delete' && ev.key !== 'Backspace') return;
    if (state.selected === null) return;
    const a = document.activeElement;
    const inField = a instanceof HTMLInputElement || a instanceof HTMLTextAreaElement || a instanceof HTMLSelectElement || (a as HTMLElement | null)?.isContentEditable;
    if (inField) return;
    if (a && a !== document.body && !cadre.contains(a) && !calquesListe.contains(a)) return;
    ev.preventDefault();
    deleteSelected();
  });

  // ---------------------------------------------------------------- menus déployables

  interface Menu {
    button: HTMLElement;
    panel: HTMLElement;
    onOpen?: () => void;
    onClose?: () => void;
    /** Menu d'un bouton de la fiche : posé par le script sous ou sur son bouton, hors de la liste qui défile. */
    flottant?: boolean;
  }
  const menus: Menu[] = [];
  // Modalité de saisie (C2) : un menu ouvert au clavier s'affiche sans animation ; main.css lit ce repère sur la racine (menus d'ici et du panneau des profils).
  document.addEventListener('keydown', () => { document.documentElement.dataset.saisie = 'clavier'; }, true);
  document.addEventListener('pointerdown', () => { document.documentElement.dataset.saisie = 'pointeur'; }, true);
  function isOpen(m: Menu): boolean {
    return m.button.getAttribute('aria-expanded') === 'true';
  }
  function closeMenu(m: Menu, refocus = false): void {
    if (!isOpen(m)) return;
    m.button.setAttribute('aria-expanded', 'false');
    m.panel.hidden = true;
    m.onClose?.();
    // Un menu rangé dans ce panneau se ferme avec lui.
    for (const o of menus) if (o !== m && m.panel.contains(o.button)) closeMenu(o);
    if (refocus) m.button.focus();
  }
  function openMenu(m: Menu): void {
    // Les menus qui contiennent le bouton de celui-ci (panneau Paramètres) restent ouverts.
    for (const o of menus) if (o !== m && o.panel.classList.contains('popover') && !o.panel.contains(m.button)) closeMenu(o);
    m.button.setAttribute('aria-expanded', 'true');
    m.panel.hidden = false;
    if (m.flottant) m.panel.dataset.flottant = 'true';
    m.onOpen?.();
    if (m.flottant) placer(m);
  }
  /** Pose le menu d'un bouton sous lui (sur lui s'il manque de place), au moins aussi large que lui, aligné sur son bord gauche et gardé dans la fenêtre ; l'encoche vise le bouton. */
  function placer(m: Menu): void {
    if (!m.flottant || m.panel.hidden) return;
    const p = m.panel;
    const zone = $('vue-plan').getBoundingClientRect();
    const b = m.button.getBoundingClientRect();
    // Le menu reste dans le volet Plan (jamais sur la bande des scènes, le séparateur ou le Résultat) et dans la fenêtre.
    const gauche = Math.max(zone.left, 0) + 8;
    const droite = Math.min(zone.right, document.documentElement.clientWidth) - 8;
    const haut = Math.max(zone.top, 0) + 8;
    const bas = Math.min(zone.bottom, window.innerHeight) - 8;
    p.style.left = '0px';
    p.style.top = '0px';
    p.style.maxInlineSize = `${droite - gauche}px`;
    p.style.maxBlockSize = '';
    p.style.overflowY = '';
    p.style.minInlineSize = `${Math.min(b.width, droite - gauche)}px`;
    const pw = p.offsetWidth;
    let ph = p.offsetHeight;
    const placeBas = bas - (b.bottom + 8);
    const placeHaut = b.top - 8 - haut;
    // Dessous si la place y est, sinon dessus ; faute de place des deux côtés, du côté le plus large, avec défilement.
    const dessous = ph <= placeBas || (ph > placeHaut && placeBas >= placeHaut);
    const place = dessous ? placeBas : placeHaut;
    if (ph > place) {
      p.style.maxBlockSize = `${Math.max(place, 80)}px`;
      p.style.overflowY = 'auto';
      ph = p.offsetHeight;
    }
    const y = dessous ? b.bottom + 8 : b.top - 8 - ph;
    const x = Math.max(gauche, Math.min(b.left, droite - pw));
    p.style.left = `${x - zone.left}px`;
    p.style.top = `${y - zone.top}px`;
    p.dataset.sens = dessous ? 'bas' : 'haut';
    p.style.setProperty('--fleche', `${Math.max(12, Math.min(pw - 24, b.left + b.width / 2 - x - 6))}px`);
  }
  /** Le contenu d'un menu ouvert vient de changer (liste chargée) : on le replace. */
  function replacer(m: Menu): void {
    if (isOpen(m)) placer(m);
  }
  function fermerFlottants(): void {
    for (const m of menus) if (m.flottant) closeMenu(m);
  }
  // Redimensionner ou faire défiler la fenêtre déplace les boutons par rapport à elle : les menus ouverts suivent (dessous ou dessus selon la place).
  const suivreMenus = () => {
    for (const m of menus) if (m.flottant && isOpen(m)) placer(m);
  };
  window.addEventListener('resize', suivreMenus);
  window.addEventListener('scroll', suivreMenus, { passive: true });
  // Défiler la liste (ou la redimensionner) déplace les boutons : les menus ouverts les suivent, et se ferment quand leur bouton sort de la liste.
  calquesListe.addEventListener('scroll', () => {
    const l = calquesListe.getBoundingClientRect();
    for (const m of menus) {
      if (!m.flottant || !isOpen(m) || !calquesListe.contains(m.button)) continue;
      const r = m.button.getBoundingClientRect();
      if (r.bottom < l.top || r.top > l.bottom) closeMenu(m);
      else placer(m);
    }
  });
  function toggle(m: Menu): void {
    if (isOpen(m)) closeMenu(m);
    else openMenu(m);
  }
  document.addEventListener('keydown', (ev) => {
    if (ev.key !== 'Escape') return;
    // Le menu le plus intérieur se ferme en premier (le choix de la caméra avant le panneau Paramètres).
    const ouverts = menus.filter((m) => m.panel.classList.contains('popover') && isOpen(m));
    const open = ouverts.find((m) => !ouverts.some((o) => o !== m && m.panel.contains(o.button)));
    if (open) {
      ev.preventDefault();
      closeMenu(open, true);
    } else if (state.selected !== null || chatSelected || ligneChoisie !== null) {
      // Échap désélectionne partout : utile quand un élément plein cadre recouvre l'aperçu.
      ev.preventDefault();
      abortDrag();
      select(null);
    }
  });
  document.addEventListener('pointerdown', (ev) => {
    const t = ev.target as Node;
    for (const m of menus) {
      if (m.panel.classList.contains('popover') && isOpen(m) && !m.panel.contains(t) && !m.button.contains(t)) closeMenu(m);
    }
  }, true);

  // ---------------------------------------------------------------- réglages du texte (menu « Texte »)

  const texteTaille = $<HTMLInputElement>('texte-taille');
  const policeBouton = $('texte-police-bouton');
  const policeNom = $('texte-police-nom');
  const policeMenu = $('texte-police-menu');
  const policeFiltre = $<HTMLInputElement>('texte-police-filtre');
  const policeListe = $('texte-police-liste');
  const texteGras = $('texte-gras');
  const texteItalique = $('texte-italique');
  const texteSouligne = $('texte-souligne');
  const texteCouleur = $<HTMLInputElement>('texte-couleur');
  const texteHex = $<HTMLInputElement>('texte-couleur-hex');
  const texteAlignement = $('texte-alignement');
  const DEFAULT_FONT = 'Segoe UI';
  const DEFAULT_TEXT_COLOR = '#f2efe9';
  /** Champs en cours de saisie : un dessin qui arrive ne les réécrit pas. */
  const saisie = new Set<HTMLElement>();

  /** `#rrggbb` en minuscules d'une saisie (`#rgb` accepté, `#` facultatif), sinon `null`. */
  function lireCouleur(v: string): string | null {
    const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(v.trim());
    if (!m) return null;
    const h = m[1]!.toLowerCase();
    return `#${h.length === 3 ? [...h].map((c) => c + c).join('') : h}`;
  }

  /** Les champs montrent ce qui est enregistré ; sans valeur enregistrée, ce que le moteur dessine (taille et couleur par défaut). */
  function syncReglagesTexte(it: SceneItem): void {
    if (!isTextual(it)) return;
    const st: TextStyle = it.kind.style ?? {};
    const e = state.selected === null ? undefined : itemAt(state.selected);
    const taille = st.size ?? (e && Number.isFinite(Number(e.dataset.taille)) ? Number(e.dataset.taille) : undefined);
    if (!saisie.has(texteTaille)) texteTaille.value = taille === undefined ? '' : String(taille);
    const police = st.font ?? DEFAULT_FONT;
    poserNom(policeBouton, policeNom, police);
    policeNom.style.setProperty('font-family', `"${police.replace(/["\\]/g, '')}", sans-serif`);
    texteGras.setAttribute('aria-pressed', String(st.bold !== false));
    texteItalique.setAttribute('aria-pressed', String(st.italic === true));
    texteSouligne.setAttribute('aria-pressed', String(st.underline === true));
    const couleur = st.color ?? e?.dataset.couleur ?? DEFAULT_TEXT_COLOR;
    if (!saisie.has(texteHex)) texteHex.value = /^#[0-9a-f]{3,8}$/i.test(couleur) ? couleur.toUpperCase() : couleur;
    texteCouleur.value = lireCouleur(couleur) ?? DEFAULT_TEXT_COLOR;
    for (const b of texteAlignement.querySelectorAll<HTMLElement>('[data-align]')) b.setAttribute('aria-checked', String(b.dataset.align === (st.align ?? 'center')));
  }

  /** Applique un réglage à l'élément choisi : redessin par le moteur, puis enregistrement (`enregistrer` faux : en cours de saisie). */
  function appliquer(patch: { [K in keyof TextStyle]?: TextStyle[K] | null }, enregistrer = true): void {
    const index = state.selected;
    const it = selectedItem();
    if (index === null || !isTextual(it)) return;
    const e = itemAt(index);
    // Un ancien élément sans taille la reçoit au premier réglage : ce que l'on voit ne change pas.
    const taille = Number(e?.dataset.taille);
    const complet = it.kind.style?.size === undefined && patch.size === undefined && Number.isFinite(taille) ? { size: taille, ...patch } : patch;
    dispatch({ type: 'setStyle', index, patch: complet });
    if (e) drawText(e);
    const now = selectedItem();
    if (now) syncReglagesTexte(now);
    majResume(index);
    if (enregistrer) persist();
    else textDirty = true;
  }

  const tailleDe = (v: string): number | null => (v.trim() === '' || !Number.isFinite(Number(v)) ? null : Math.round(Number(v)));
  texteTaille.addEventListener('input', () => {
    saisie.add(texteTaille);
    const v = tailleDe(texteTaille.value);
    if (v !== null && v >= TEXT_SIZE_MIN && v <= TEXT_SIZE_MAX) appliquer({ size: v }, false);
  });
  texteTaille.addEventListener('change', () => {
    saisie.delete(texteTaille);
    const v = tailleDe(texteTaille.value);
    // Une saisie qui n'est pas un nombre rend la dernière valeur ; un nombre trop grand ou trop petit est ramené aux bornes.
    if (v !== null) appliquer({ size: Math.min(TEXT_SIZE_MAX, Math.max(TEXT_SIZE_MIN, v)) });
    const it = selectedItem();
    if (it) syncReglagesTexte(it);
  });

  for (const [bouton, cle] of [[texteGras, 'bold'], [texteItalique, 'italic'], [texteSouligne, 'underline']] as const) {
    bouton.addEventListener('click', () => appliquer({ [cle]: bouton.getAttribute('aria-pressed') !== 'true' }));
  }
  for (const b of texteAlignement.querySelectorAll<HTMLElement>('[data-align]')) {
    b.addEventListener('click', () => appliquer({ align: b.dataset.align as TextStyle['align'] }));
  }
  flechesGroupe(texteAlignement);

  texteCouleur.addEventListener('input', () => appliquer({ color: texteCouleur.value.toLowerCase() }, false));
  texteCouleur.addEventListener('change', () => {
    flushText();
  });
  texteHex.addEventListener('input', () => saisie.add(texteHex));
  texteHex.addEventListener('change', () => {
    saisie.delete(texteHex);
    const v = texteHex.value.trim();
    const couleur = lireCouleur(v);
    // Vide : la couleur du thème ; ni l'un ni l'autre : la valeur enregistrée est rétablie.
    if (v === '') appliquer({ color: null });
    else if (couleur !== null) appliquer({ color: couleur });
    const it = selectedItem();
    if (it) syncReglagesTexte(it);
  });

  // Police : un menu qui se déplie, filtrable, où chaque nom est écrit dans sa police.
  let polices: string[] | null = null;
  const police: Menu = { button: policeBouton, panel: policeMenu, flottant: true, onOpen: () => void ouvrirPolices() };
  menus.push(police);
  policeBouton.addEventListener('click', () => toggle(police));
  async function ouvrirPolices(): Promise<void> {
    try {
      polices ??= await api.listFonts();
    } catch (e) {
      closeMenu(police);
      showError(e);
      return;
    }
    policeFiltre.value = '';
    remplirPolices();
    replacer(police);
    policeFiltre.focus({ preventScroll: true });
  }
  function remplirPolices(): void {
    const q = policeFiltre.value.trim().toLowerCase();
    const it = selectedItem();
    const courante = (isTextual(it) ? it.kind.style?.font : undefined) ?? DEFAULT_FONT;
    policeListe.replaceChildren(...(polices ?? []).filter((n) => n.toLowerCase().includes(q)).map((nom) => {
      const b = el('button', 'btn');
      b.type = 'button';
      b.dataset.variant = 'discret';
      b.dataset.font = nom;
      b.setAttribute('role', 'option');
      b.setAttribute('aria-selected', String(nom === courante));
      const lib = el('span', '', nom);
      lib.style.setProperty('font-family', `"${nom.replace(/["\\]/g, '')}", sans-serif`);
      b.append(lib);
      b.addEventListener('click', () => {
        closeMenu(police, true);
        appliquer({ font: nom });
      });
      return b;
    }));
  }
  policeFiltre.addEventListener('input', () => {
    remplirPolices();
    replacer(police);
  });
  policeMenu.addEventListener('keydown', (ev) => {
    const rangs = [policeFiltre, ...policeListe.querySelectorAll<HTMLElement>('[role="option"]')];
    const i = rangs.indexOf(document.activeElement as HTMLElement);
    if (ev.key === 'ArrowDown' || ev.key === 'ArrowUp') {
      ev.preventDefault();
      rangs[Math.min(rangs.length - 1, Math.max(0, i + (ev.key === 'ArrowDown' ? 1 : -1)))]?.focus();
    } else if (ev.key === 'Enter' && document.activeElement === policeFiltre) {
      ev.preventDefault();
      rangs[1]?.click();
    }
  });

  // Fond de la scène : un menu de la section Scène. « Aucun » retire le Fond ; un thème l'ajoute (tout en bas de la pile) quand la scène n'en a pas,
  // ou le rend visible s'il était masqué (scène enregistrée avant le retrait de sa bascule), puis l'applique.
  const themeMenu: Menu = { button: $('theme-bouton'), panel: $('theme-menu'), onOpen: () => void fillThemes(), flottant: true };
  menus.push(themeMenu);
  themeMenu.button.addEventListener('click', () => toggle(themeMenu));

  /** Choisit le thème du Fond ; sans Fond (ou avec un Fond masqué), il est ajouté (ou rendu visible) d'abord. */
  function choisirTheme(theme: string): void {
    abortDrag();
    flushText();
    let index = indexDe('Background');
    let structure = false;
    if (index < 0) {
      // Ajout par le menu : la ligne dépliée reste dépliée (le Fond se glisse en tête, les indices suivants montent d'un cran).
      const avant = state.selected;
      dispatch({ type: 'addBackground' });
      dispatch({ type: 'selectItem', index: avant === null ? null : avant + 1 });
      index = 0;
      structure = true;
    }
    dispatch({ type: 'setTheme', index, theme });
    if (currentScene(state)?.items[index]?.visible === false) {
      dispatch({ type: 'setVisible', index, visible: true });
      structure = true;
    }
    if (structure) renderItems();
    else {
      const e = itemAt(index);
      const now = currentScene(state)?.items[index];
      if (e && now) paintContent(e, now);
    }
    redrawTexts();
    renderCalques();
    renderTools(false);
    renderMode();
    persist();
  }

  /** Retire le Fond de la scène. */
  function retirerFond(): void {
    const index = indexDe('Background');
    if (index < 0) return;
    abortDrag();
    flushText();
    dispatch({ type: 'deleteItem', index });
    renderItems();
    renderTools(true);
    renderMode();
    persist();
  }

  async function fillThemes(): Promise<void> {
    try {
      themes = await api.listThemes();
      renderCalques();
    } catch (e) {
      showError(e);
    }
    const fond = indexDe('Background');
    const it = fond >= 0 ? currentScene(state)?.items[fond] : undefined;
    const present = it?.kind.type === 'Background' && it.visible !== false;
    const theme = present && it.kind.type === 'Background' ? it.kind.theme : null;
    const clip = it?.kind.type === 'Background' ? it.kind.clip : 'pause';
    const aucun = document.createElement('button');
    aucun.type = 'button';
    aucun.className = 'btn';
    aucun.dataset.variant = 'discret';
    aucun.dataset.aucun = 'true';
    aucun.setAttribute('role', 'option');
    aucun.setAttribute('aria-selected', String(!present));
    aucun.append(el('span', '', 'Aucun'));
    aucun.addEventListener('click', () => {
      closeMenu(themeMenu, true);
      retirerFond();
    });
    themeMenu.panel.replaceChildren(aucun, ...themes.map((t) => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'btn theme-ligne';
      b.dataset.variant = 'discret';
      b.dataset.theme = t.id;
      b.setAttribute('role', 'option');
      b.setAttribute('aria-selected', String(t.id === theme));
      const poster = posterOf(t.id, clip);
      if (poster) {
        const img = el('img', 'theme-affiche');
        img.alt = '';
        img.src = poster;
        b.append(img);
      }
      b.append(el('span', '', t.name));
      b.addEventListener('click', () => {
        closeMenu(themeMenu, true);
        choisirTheme(t.id);
      });
      return b;
    }), ...(theme === 'faisceau' ? [await enchainementGroupe()] : []), el('hr', 'filet'), importerLigne());
    replacer(themeMenu);
  }

  // Thème Faisceau : « Enchaînement » entre deux compositions (Rubans par défaut). Toujours entre les thèmes et le filet.
  async function enchainementGroupe(): Promise<HTMLElement> {
    let actuel: ThemeChain = chaineCourante;
    try {
      actuel = await api.getThemeChain();
      chaineCourante = actuel;
    } catch (e) {
      showError(e);
    }
    const g = el('div', 'theme-enchainement');
    g.id = 'theme-enchainement';
    g.setAttribute('role', 'group');
    g.setAttribute('aria-label', 'Enchaînement');
    g.append(el('span', 'theme-enchainement-titre', 'Enchaînement'));
    for (const c of ENCHAINEMENTS) {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'btn theme-enchainement-choix';
      b.dataset.variant = 'discret';
      b.dataset.chain = c.id;
      b.setAttribute('role', 'menuitemradio');
      b.setAttribute('aria-checked', String(c.id === actuel));
      b.append(el('span', '', c.name));
      b.addEventListener('click', () => {
        closeMenu(themeMenu, true);
        void api.setThemeChain(c.id).then(() => {
          chaineCourante = c.id;
          renderCalques();
        }).catch(showError);
      });
      g.append(b);
    }
    return g;
  }

  // « Importer… » : dialogue natif, import (pack, vidéo ou image), puis le thème obtenu est appliqué au Fond (ajouté si la scène n'en a pas).
  function importerLigne(): HTMLButtonElement {
    const b = document.createElement('button');
    b.type = 'button';
    b.id = 'theme-importer';
    b.className = 'btn theme-importer';
    b.dataset.variant = 'discret';
    b.append(el('span', '', 'Importer…'));
    b.addEventListener('click', () => {
      if (b.getAttribute('aria-busy') === 'true') return;
      // `aria-busy` masque le contenu sans le retirer : la largeur de la ligne ne change pas.
      b.setAttribute('aria-busy', 'true');
      void (async () => {
        try {
          const path = await api.pickBackgroundFile();
          if (path === null) return;
          const imported = await api.importBackground(path);
          themes = await api.listThemes();
          closeMenu(themeMenu, true);
          choisirTheme(imported.id);
        } catch (e) {
          showError(e);
        } finally {
          b.removeAttribute('aria-busy');
        }
      })();
    });
    return b;
  }

  // Son du jeu : coupé tant que la scène est à l'antenne, pour ne pas se superposer à sa musique.
  $('son-jeu').addEventListener('click', () => {
    dispatch({ type: 'setGameMuted', muted: !currentScene(state)?.gameMuted });
    syncScene();
    persist();
  });

  // Transition de la scène : choix fixes de la liste TRANSITIONS (toute transition livrée doit y figurer), enregistrés avec la scène.
  const transitionMenu: Menu = { button: $('transition-bouton'), panel: $('transition-menu'), onOpen: () => fillTransitionMenu(), flottant: true };
  menus.push(transitionMenu);
  transitionMenu.button.addEventListener('click', () => toggle(transitionMenu));
  function fillTransitionMenu(): void {
    const actuelle = currentScene(state)?.transition ?? null;
    transitionMenu.panel.replaceChildren(
      ...TRANSITIONS.map((t) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'btn';
        b.dataset.variant = 'discret';
        b.setAttribute('role', 'option');
        b.setAttribute('aria-selected', String(t.id === actuelle));
        b.dataset.transition = t.id ?? '';
        b.append(el('span', '', t.name));
        b.addEventListener('click', () => {
          closeMenu(transitionMenu, true);
          dispatch({ type: 'setTransition', transition: t.id });
          renderCalques();
          persist();
        });
        return b;
      }),
    );
    replacer(transitionMenu);
  }

  // ---------------------------------------------------------------- raccourci clavier de la scène

  // Raccourci global de la scène (section « Raccourci ») : une combinaison de touches physiques, enregistrée avec la scène.
  // Le champ s'ouvre par un clic, un toucher ou Entrée ; la combinaison est validée au premier relâchement d'une touche
  // qui n'est pas un modificateur. Pendant la saisie, comme dans tout champ où l'on écrit, les raccourcis globaux sont suspendus.
  const raccourciBouton = $<HTMLInputElement>('raccourci-bouton');
  const raccourciEffacer = $<HTMLButtonElement>('raccourci-effacer');
  const raccourciEtat = $('raccourci-etat');
  interface Saisie {
    scene: string;
    mods: { ctrl: boolean; alt: boolean; shift: boolean };
    /** La touche principale appuyée (avec les modificateurs tenus à ce moment), validée à son relâchement. */
    touche: { ctrl: boolean; alt: boolean; shift: boolean; code: string } | null;
  }
  let saisieRaccourci: Saisie | null = null;
  /** Dernier refus affiché, pour la scène où il a eu lieu : il reste jusqu'à la saisie suivante ou un changement de scène. */
  let refusRaccourci: { scene: string; texte: string } | null = null;
  /** Scènes dont le raccourci est refusé par le système (« Pris par une autre application »). */
  let raccourcisPris = new Set<string>();
  /** Disposition du clavier de l'utilisateur (nom de chaque touche physique), quand le navigateur la donne. */
  let dispositionClavier: ReadonlyMap<string, string> | null = null;
  /** Repli : ce que chaque touche a donné (`KeyboardEvent.key`) depuis l'ouverture de la fenêtre. */
  const touchesVues = new Map<string, string>();
  const nomDeTouche = (code: string): string => nomTouche(code, dispositionClavier, touchesVues);

  interface ClavierNavigateur {
    getLayoutMap?: () => Promise<ReadonlyMap<string, string>>;
    addEventListener?: (type: string, handler: () => void) => void;
  }
  function lireDisposition(): void {
    const clavier = (navigator as unknown as { keyboard?: ClavierNavigateur }).keyboard;
    if (!clavier?.getLayoutMap) return;
    clavier.getLayoutMap().then((carte) => {
      dispositionClavier = carte;
      syncRaccourci();
    }).catch(() => undefined);
  }
  lireDisposition();
  (navigator as unknown as { keyboard?: ClavierNavigateur }).keyboard?.addEventListener?.('layoutchange', lireDisposition);

  /** Les suspensions partent dans l'ordre : le rétablissement ne passe jamais devant la suspension. */
  let suspension: Promise<void> = Promise.resolve();
  /** Dernier état demandé au backend : la commande n'est rappelée que lorsqu'il change. */
  let raccourcisSuspendus = false;
  /** Faux avant la fin du premier lancement : aucun raccourci n'est encore enregistré, le backend n'a rien à suspendre. */
  let raccourcisPrets = false;

  /** Vrai si le focus est dans un champ où l'on écrit : texte, recherche, nombre, zone de texte, contenteditable, ou le champ
   * de saisie du raccourci pendant la saisie. Cases, radios, curseurs, couleurs et boutons n'en sont pas. */
  function champDEcritureActif(): boolean {
    const e = document.activeElement;
    if (!(e instanceof HTMLElement)) return false;
    if (e === raccourciBouton) return saisieRaccourci !== null;
    if (e instanceof HTMLTextAreaElement) return !e.readOnly && !e.disabled;
    if (e instanceof HTMLInputElement) {
      const hors = ['checkbox', 'radio', 'range', 'button', 'submit', 'reset', 'color', 'file', 'image', 'hidden'];
      return !hors.includes(e.type) && !e.readOnly && !e.disabled;
    }
    return e.isContentEditable;
  }

  /** Seule règle de suspension des raccourcis globaux : la fenêtre a le focus ET le focus est dans un champ où l'on écrit.
   * Quand la fenêtre perd le focus (passage au jeu, curseur resté dans un champ), ils sont rétablis. */
  function majSuspensionRaccourcis(): void {
    const voulu = raccourcisPrets && document.hasFocus() && champDEcritureActif();
    if (voulu === raccourcisSuspendus) return;
    raccourcisSuspendus = voulu;
    suspension = suspension.then(() => api.setSceneShortcutsSuspended(voulu)).catch(showError);
  }
  // `activeElement` n'est à jour qu'après l'événement de sortie du champ : l'évaluation attend la fin de la tâche.
  const majSuspensionPlusTard = (): void => void setTimeout(majSuspensionRaccourcis, 0);
  document.addEventListener('focusin', majSuspensionRaccourcis);
  document.addEventListener('focusout', majSuspensionPlusTard);
  document.addEventListener('keydown', majSuspensionPlusTard, true);
  document.addEventListener('pointerdown', majSuspensionPlusTard, true);
  window.addEventListener('focus', majSuspensionRaccourcis);
  window.addEventListener('blur', majSuspensionRaccourcis);

  async function rafraichirRaccourcisPris(): Promise<void> {
    try {
      raccourcisPris = new Set(await api.getSceneShortcutRefusals());
    } catch {
      raccourcisPris = new Set();
    }
    syncRaccourci();
  }

  function syncRaccourci(): void {
    const scene = currentScene(state);
    const valeur = scene?.shortcut ?? null;
    if (refusRaccourci && refusRaccourci.scene !== scene?.name) refusRaccourci = null;
    if (saisieRaccourci && saisieRaccourci.scene !== scene?.name) annulerSaisieRaccourci();
    const saisie = saisieRaccourci;
    let texte: string;
    let vide = false;
    if (saisie) {
      const t = saisie.touche;
      const m = t ?? saisie.mods;
      const parts = [m.ctrl && 'Ctrl', m.alt && 'Alt', m.shift && 'Shift', t?.code].filter((x): x is string => typeof x === 'string');
      vide = parts.length === 0;
      texte = vide ? 'Appuie sur une combinaison…' : libelleCombinaison(parts.join('+'), nomDeTouche);
    } else if (valeur) {
      texte = libelleCombinaison(valeur, nomDeTouche);
    } else {
      texte = 'Aucun';
      vide = true;
    }
    raccourciBouton.value = texte;
    raccourciBouton.dataset.vide = String(vide);
    if (saisie) raccourciBouton.dataset.saisie = 'true';
    else delete raccourciBouton.dataset.saisie;
    raccourciEffacer.hidden = saisie !== null || valeur === null;
    // L'état sous le champ ne se masque jamais : un refus de la saisie, sinon « Pris par une autre application ».
    const message = refusRaccourci?.texte ?? (valeur !== null && scene?.id !== undefined && raccourcisPris.has(scene.id) ? 'Pris par une autre application' : null);
    raccourciEtat.hidden = message === null || saisie !== null;
    if (message !== null) {
      const ligne = el('span', '');
      ligne.append(el('i', 'calque-point'), document.createTextNode(message));
      raccourciEtat.replaceChildren(ligne);
    }
  }

  function demarrerSaisieRaccourci(): void {
    const scene = currentScene(state);
    if (saisieRaccourci || !scene) return;
    if (dispositionClavier === null) lireDisposition();
    refusRaccourci = null;
    saisieRaccourci = { scene: scene.name, mods: { ctrl: false, alt: false, shift: false }, touche: null };
    majSuspensionRaccourcis();
    syncRaccourci();
  }

  function terminerSaisieRaccourci(): void {
    if (!saisieRaccourci) return;
    saisieRaccourci = null;
    majSuspensionRaccourcis();
    syncRaccourci();
  }
  function annulerSaisieRaccourci(): void {
    terminerSaisieRaccourci();
  }

  /** Enregistre le raccourci de la scène courante (`null` : l'efface) avec la scène. Un refus du backend revient sous le champ. */
  function poserRaccourci(valeur: string | null): void {
    const scene = currentScene(state);
    if (!scene) return;
    const nom = scene.name;
    const avant = scene.shortcut ?? null;
    if (avant === valeur) return;
    dispatch({ type: 'setShortcut', shortcut: valeur });
    syncRaccourci();
    const copie = JSON.parse(JSON.stringify(currentScene(state))) as Scene;
    saving = saving
      .then(() => api.saveScene(copie))
      .then(() => rafraichirRaccourcisPris())
      .catch((e: unknown) => {
        if (state.current === nom) dispatch({ type: 'setShortcut', shortcut: avant });
        refusRaccourci = { scene: nom, texte: errorMessage(e) };
        syncRaccourci();
      });
  }

  function validerSaisieRaccourci(t: NonNullable<Saisie['touche']>): void {
    const l = lire(t.ctrl, t.alt, t.shift, false, t.code);
    const nom = saisieRaccourci?.scene ?? state.current;
    terminerSaisieRaccourci();
    if ('refus' in l) {
      refusRaccourci = { scene: nom, texte: l.refus };
      syncRaccourci();
      return;
    }
    const autre = state.scenes.find((s) => s.name !== nom && s.shortcut === l.valeur);
    if (autre) {
      refusRaccourci = { scene: nom, texte: `${libelleCombinaison(l.valeur, nomDeTouche)} sert déjà à « ${autre.name} »` };
      syncRaccourci();
      return;
    }
    poserRaccourci(l.valeur);
  }

  raccourciBouton.addEventListener('click', () => demarrerSaisieRaccourci());
  raccourciBouton.addEventListener('blur', () => annulerSaisieRaccourci());
  raccourciBouton.addEventListener('keydown', (ev) => {
    const saisie = saisieRaccourci;
    if (!saisie) {
      // Entrée ouvre la saisie (un champ n'a pas de clic au clavier).
      if (ev.key === 'Enter' && !ev.repeat && !ev.ctrlKey && !ev.altKey && !ev.shiftKey && !ev.metaKey) {
        ev.preventDefault();
        demarrerSaisieRaccourci();
      }
      return;
    }
    // Pendant la saisie, aucune frappe ne fait autre chose que composer la combinaison.
    ev.preventDefault();
    ev.stopPropagation();
    if (ev.repeat || ev.isComposing) return;
    saisie.mods = { ctrl: ev.ctrlKey, alt: ev.altKey, shift: ev.shiftKey };
    if (CODES_MODIFICATEURS.has(ev.code)) {
      syncRaccourci();
      return;
    }
    const seule = !ev.ctrlKey && !ev.altKey && !ev.shiftKey && !ev.metaKey;
    if (seule && ev.code === 'Escape') {
      annulerSaisieRaccourci();
      return;
    }
    if (seule && (ev.code === 'Backspace' || ev.code === 'Delete')) {
      terminerSaisieRaccourci();
      poserRaccourci(null);
      return;
    }
    if (ev.metaKey) {
      // La touche Windows : refus tout de suite, la combinaison ne peut pas être lue ici.
      const nom = saisie.scene;
      terminerSaisieRaccourci();
      refusRaccourci = { scene: nom, texte: 'Combinaison réservée par Windows' };
      syncRaccourci();
      return;
    }
    if (ev.key.length === 1 && !ev.ctrlKey && !ev.altKey) touchesVues.set(ev.code, ev.key);
    saisie.touche = { ctrl: ev.ctrlKey, alt: ev.altKey, shift: ev.shiftKey, code: ev.code };
    syncRaccourci();
  });
  raccourciBouton.addEventListener('keyup', (ev) => {
    const saisie = saisieRaccourci;
    if (!saisie) return;
    ev.preventDefault();
    ev.stopPropagation();
    saisie.mods = { ctrl: ev.ctrlKey, alt: ev.altKey, shift: ev.shiftKey };
    if (saisie.touche && ev.code === saisie.touche.code) validerSaisieRaccourci(saisie.touche);
    else syncRaccourci();
  });
  raccourciEffacer.addEventListener('click', () => {
    poserRaccourci(null);
    raccourciBouton.focus();
  });

  // Image de la webcam : quatre curseurs (-100 à 100) envoyés au fil du geste, par la caméra choisie.
  const IMAGE_REGLAGES: Array<{ cle: keyof WebcamImage; nom: string }> = [
    { cle: 'brightness', nom: 'Luminosité' },
    { cle: 'contrast', nom: 'Contraste' },
    { cle: 'warmth', nom: 'Balance des blancs' },
    { cle: 'tint', nom: 'Teinte' },
  ];
  // Image : les réglages de la webcam sont dans la section Webcam du volet de droite (réglage unique, toujours visible).
  const imagePanneau = $('image-panneau');
  const imageValeurs: WebcamImage = { brightness: 0, contrast: 0, warmth: 0, tint: 0 };
  const imageCurseurs = new Map<keyof WebcamImage, HTMLInputElement>();
  let imageEnvoi: ReturnType<typeof setTimeout> | null = null;
  let imageEnvoye = 0;
  function envoyerImage(): Promise<void> {
    imageEnvoi = null;
    imageEnvoye = Date.now();
    return api.setWebcamImage(imageValeurs.brightness, imageValeurs.contrast, imageValeurs.warmth, imageValeurs.tint).catch((e: unknown) => showError(e));
  }
  /** Envois limités en cadence (un par 50 ms au plus), le dernier valant toujours. */
  function planifierImage(): void {
    if (imageEnvoi !== null) return;
    const attente = Math.max(0, 50 - (Date.now() - imageEnvoye));
    imageEnvoi = setTimeout(envoyerImage, attente);
  }
  function poserImage(cle: keyof WebcamImage, v: number): void {
    imageValeurs[cle] = v;
    const c = imageCurseurs.get(cle);
    if (c) {
      c.value = String(v);
      const sortie = imagePanneau.querySelector<HTMLElement>(`[data-cle="${cle}"]`);
      if (sortie) sortie.textContent = String(v);
    }
  }
  imagePanneau.append(...IMAGE_REGLAGES.map(({ cle, nom }) => {
    const ligne = el('div', 'image-ligne');
    const id = `image-${cle}`;
    const label = el('label', '', nom);
    label.htmlFor = id;
    const sortie = el('output', '', '0');
    sortie.dataset.valeur = nom;
    sortie.dataset.cle = cle;
    const c = document.createElement('input');
    c.type = 'range';
    c.id = id;
    c.className = 'image-curseur';
    c.min = '-100';
    c.max = '100';
    c.step = '1';
    c.value = '0';
    c.setAttribute('aria-label', nom);
    c.addEventListener('input', () => {
      poserImage(cle, Number(c.value));
      planifierImage();
    });
    // Double clic ou double toucher : retour au neutre de ce curseur.
    c.addEventListener('dblclick', () => {
      poserImage(cle, 0);
      planifierImage();
    });
    imageCurseurs.set(cle, c);
    ligne.append(label, c, sortie);
    return ligne;
  }), (() => {
    const b = el('button', 'btn', '');
    b.id = 'image-reinit';
    b.type = 'button';
    b.dataset.variant = 'discret';
    b.append(el('span', '', 'Réinitialiser'));
    b.addEventListener('click', () => {
      for (const { cle } of IMAGE_REGLAGES) poserImage(cle, 0);
      planifierImage();
    });
    return b;
  })());
  /** À l'ouverture : les réglages de la caméra choisie, tels que le backend les a enregistrés. */
  async function fillImage(): Promise<void> {
    try {
      const w = await api.listWebcams();
      for (const { cle } of IMAGE_REGLAGES) poserImage(cle, w.image[cle]);
    } catch (e) {
      showError(e);
    }
  }

  // Fichier de la musique de la scène : une ligne par fichier de la liste, un clic (« Aucune » retire la musique de la scène).
  const DOSSIER_MUSIQUES = 'streamlight.dossierMusiques';
  const musiqueMenu: Menu = { button: $('musique-bouton'), panel: $('musique-menu'), onOpen: () => void fillMusicMenu(), flottant: true };
  menus.push(musiqueMenu);
  musiqueMenu.button.addEventListener('click', () => toggle(musiqueMenu));
  async function fillMusicMenu(): Promise<void> {
    let files: string[];
    try {
      files = await api.listMusic();
    } catch (e) {
      showError(e);
      return;
    }
    // Une musique masquée (scène enregistrée avant le retrait de la bascule) se lit « Aucune » : en choisir une la rend visible.
    const it = currentScene(state)?.items[indexDe('Music')];
    const existante = it?.kind.type === 'Music' && it.visible !== false ? it.kind.file : null;
    // Le fichier choisi reste proposé même s'il a disparu du dossier : l'utilisateur voit ce qui est enregistré.
    const noms = existante !== null && !files.includes(existante) ? [existante, ...files] : files;
    const ligne = (nom: string | null): HTMLButtonElement => {
      const b = document.createElement('button');
      b.type = 'button';
      b.className = 'btn';
      b.dataset.variant = 'discret';
      b.setAttribute('role', 'option');
      b.setAttribute('aria-selected', String(nom === existante));
      b.append(el('span', '', nom ?? 'Aucune'));
      if (nom !== null) b.dataset.fichier = nom;
      else b.dataset.aucune = 'true';
      b.addEventListener('click', () => {
        closeMenu(musiqueMenu, true);
        const index = indexDe('Music');
        if (nom === null) {
          if (index < 0) return;
          abortDrag();
          dispatch({ type: 'deleteItem', index });
          renderItems();
        } else if (index >= 0) {
          dispatch({ type: 'setMusic', index, file: nom });
          if (currentScene(state)?.items[index]?.visible === false) dispatch({ type: 'setVisible', index, visible: true });
          renderCalques();
        } else {
          // Ajout par le menu : aucune ligne ne se déplie, la sélection reste où elle était.
          const avant = state.selected;
          dispatch({ type: 'addMusic', file: nom });
          dispatch({ type: 'selectItem', index: avant });
          renderItems();
        }
        renderTools(true);
        renderMode();
        persist();
      });
      return b;
    };
    const rang = (nom: string): HTMLElement => {
      const r = el('div', 'musique-rang');
      const retirer = document.createElement('button');
      retirer.type = 'button';
      retirer.className = 'btn fiche-icone';
      retirer.dataset.variant = 'discret';
      retirer.dataset.retirer = nom;
      retirer.setAttribute('aria-label', `Supprimer « ${nom} » de la liste`);
      retirer.title = 'Supprimer de la liste';
      retirer.append(pictogramme(CROIX));
      retirer.addEventListener('click', () => void retirerMusique(nom));
      r.append(ligne(nom), retirer);
      return r;
    };
    const ajouter = document.createElement('button');
    ajouter.type = 'button';
    ajouter.className = 'btn';
    ajouter.dataset.variant = 'discret';
    ajouter.id = 'musique-ajouter';
    ajouter.append(el('span', '', 'Ajouter des musiques…'));
    ajouter.addEventListener('click', () => void ajouterMusiques(ajouter));
    musiqueMenu.panel.replaceChildren(ligne(null), ...noms.map(rang), el('hr', 'filet'), ajouter);
    replacer(musiqueMenu);
  }
  /** Sélecteur de Windows, dans le dernier dossier utilisé ; les fichiers choisis s'ajoutent à la liste, qui reste ouverte. */
  async function ajouterMusiques(bouton: HTMLButtonElement): Promise<void> {
    if (bouton.getAttribute('aria-busy') === 'true') return;
    bouton.setAttribute('aria-busy', 'true');
    try {
      const chemins = await api.pickMusicFiles(stockage()?.getItem(DOSSIER_MUSIQUES) ?? null);
      if (chemins.length === 0) return;
      stockage()?.setItem(DOSSIER_MUSIQUES, chemins[0]!.replace(/[\\/][^\\/]*$/, ''));
      await api.addMusic(chemins);
    } catch (e) {
      showError(e);
    } finally {
      bouton.removeAttribute('aria-busy');
      await fillMusicMenu();
    }
  }
  async function retirerMusique(nom: string): Promise<void> {
    try {
      // Les enregistrements en attente d'abord : le contrôle « sert à une autre scène » lit les scènes enregistrées.
      await saving;
      await api.removeMusic(nom, currentScene(state)?.id ?? '');
      abortDrag();
      dispatch({ type: 'removeMusic', file: nom });
      renderItems();
      renderTools(true);
      renderMode();
      const scene = currentScene(state);
      if (scene) repaintVignette(scene);
    } catch (e) {
      showError(e);
    }
    await fillMusicMenu();
    // Le rang retiré emportait le focus.
    $('musique-ajouter').focus();
  }

  // Ajouter : un seul bouton sous la liste des calques ; son menu propose les quatre calques. Le calque ajouté est sélectionné, donc déplié.
  const ajouterMenu: Menu = { button: $('ajouter-bouton'), panel: $('ajouter-menu'), flottant: true };
  menus.push(ajouterMenu);
  ajouterMenu.button.addEventListener('click', () => toggle(ajouterMenu));
  ajouterMenu.panel.addEventListener('keydown', (ev) => {
    if (ev.key !== 'ArrowDown' && ev.key !== 'ArrowUp') return;
    const options = [...ajouterMenu.panel.querySelectorAll<HTMLElement>('[role="menuitem"]')];
    const i = options.indexOf(document.activeElement as HTMLElement);
    ev.preventDefault();
    options[(i + (ev.key === 'ArrowDown' ? 1 : options.length - 1)) % options.length]!.focus();
  });

  const afterAdd = (): void => {
    abortDrag();
    renderItems();
    renderTools(true);
    renderMode();
    persist();
  };
  /** Une option du menu : fait ce que faisait la pastille, puis ferme le menu ; une option dont le calque existe déjà ne fait rien. */
  const ajouter = (id: string, action: () => void): void => {
    $(id).addEventListener('click', () => {
      if ($(id).getAttribute('aria-disabled') === 'true') return;
      closeMenu(ajouterMenu, true);
      action();
      afterAdd();
    });
  };
  ajouter('ajouter-ecran', () => dispatch({ type: 'addScreen' }));
  ajouter('ajouter-webcam', () => dispatch({ type: 'addWebcam' }));
  ajouter('ajouter-avatar', () => dispatch({ type: 'addAvatar' }));
  ajouter('ajouter-texte', () => dispatch({ type: 'addText' }));
  ajouter('ajouter-chrono', () => dispatch({ type: 'addCountdown', durationSecs: secondsFromMinutes(DEFAULT_MINUTES) }));
  menus.push(sceneMenu);


  // ---------------------------------------------------------------- durée et état du flux

  // Visibles sans clic : la durée dans la barre du haut, l'état du flux sous la vidéo. Le moteur n'est sondé
  // (une fois par seconde) que pendant le direct ; hors direct, tout revient au repos.
  const fmt = new Intl.NumberFormat('fr-FR');
  const dureeBloc = $('duree');
  const dureeValeur = $('duree-valeur');
  const fluxEtatZone = $('flux-etat-zone');
  const fluxEtat = $('flux-etat');
  const fluxPoints = document.querySelector<SVGPolylineElement>('#flux-courbe polyline')!;
  const fluxStat = (k: string): HTMLElement => document.querySelector<HTMLElement>(`#flux [data-stat="${k}"]`)!;
  const fluxOpt = (k: string): HTMLElement => document.querySelector<HTMLElement>(`#flux [data-opt="${k}"]`)!;
  const LIBELLES_FLUX: Record<EtatFlux, string> = { 'hors-antenne': 'Hors antenne', stable: 'Flux stable', pertes: 'Images perdues', 'debit-nul': 'Débit nul' };
  const COURBE = { largeur: 120, hauteur: 28 };
  let mesures: Mesure[] = [];
  let statsTimer: number | undefined;
  let statsBusy = false;
  let statsFailing = false;
  let statsGen = 0;

  function paintFlux(s: StatsSnapshot | null): void {
    const live = status.streaming;
    dureeBloc.dataset.actif = String(live);
    dureeValeur.textContent = formatDuration(live && s !== null ? s.uptimeSecs : 0);
    // Tant que le moteur n'a rien mesuré, l'état n'est pas affirmé.
    const attente = live && mesures.length === 0;
    const etat = etatFlux(live, mesures);
    fluxEtatZone.dataset.etat = attente ? 'attente' : etat;
    fluxEtat.textContent = attente ? 'Mesure en cours' : LIBELLES_FLUX[etat];
    const set = (k: string, v: string): void => {
      fluxStat(k).textContent = v;
    };
    if (!live || s === null) {
      for (const k of ['bitrate', 'dropped', 'viewers']) set(k, '-');
      for (const k of ['fps', 'cpu', 'gpu']) fluxOpt(k).hidden = true;
      fluxPoints.setAttribute('points', '');
      return;
    }
    set('viewers', s.viewers === null ? 'inconnu' : fmt.format(s.viewers));
    set('bitrate', fmt.format(Math.round(s.engine.bitrateKbps)));
    set('dropped', fmt.format(s.engine.droppedFrames));
    // Une mesure absente n'est jamais affichée comme 0 : son groupe disparaît.
    const optionnelles: [string, number | null, (v: number) => string][] = [
      ['fps', s.engine.fps, (v) => fmt.format(Math.round(v))],
      ['cpu', s.engine.cpuPct, (v) => `${Math.round(v)} %`],
      ['gpu', s.engine.gpuPct, (v) => `${Math.round(v)} %`],
    ];
    for (const [k, v, f] of optionnelles) {
      fluxOpt(k).hidden = v === null;
      if (v !== null) set(k, f(v));
    }
    fluxPoints.setAttribute('points', courbe(mesures, COURBE.largeur, COURBE.hauteur));
  }

  async function refreshStats(): Promise<void> {
    if (statsBusy) return;
    statsBusy = true;
    const gen = statsGen;
    try {
      const s = await api.getStats();
      statsFailing = false;
      // Une réponse arrivée après l'arrêt du direct est périmée.
      if (gen !== statsGen || !status.streaming) return;
      mesures.push({ t: Date.now(), debitKbps: s.engine.bitrateKbps, perdues: s.engine.droppedFrames });
      if (mesures.length > 120) mesures = mesures.slice(-120);
      paintFlux(s);
    } catch (e) {
      if (!statsFailing) showError(e);
      statsFailing = true;
    } finally {
      statsBusy = false;
    }
  }

  /** Démarre ou arrête le sondage selon l'état réel du direct. */
  function syncFlux(): void {
    if (status.streaming) {
      if (statsTimer !== undefined) return;
      statsTimer = window.setInterval(() => void refreshStats(), STATS_POLL_MS);
      void refreshStats();
      paintFlux(null);
      return;
    }
    if (statsTimer !== undefined) {
      window.clearInterval(statsTimer);
      statsTimer = undefined;
    }
    statsGen += 1;
    mesures = [];
    paintFlux(null);
  }

  // ---------------------------------------------------------------- iPad (jumelage du tchat)

  const ipadEtat = $('ipad-etat');
  const ipadDetail = $('ipad-detail');
  const ipadQr = $<HTMLImageElement>('ipad-qr');
  const ipadUrl = $('ipad-url');
  const ipadCopier = $('ipad-copier');
  let ipadGen = 0;
  let pairingUrl = '';

  function setIpadEtat(text: string): void {
    ipadEtat.textContent = text;
    ipadEtat.hidden = text === '';
  }

  function showPairing(url: string, qrSvg: string): void {
    let ok = false;
    try {
      ok = ['http:', 'https:'].includes(new URL(url).protocol);
    } catch {
      // Adresse illisible : refusée plus bas.
    }
    if (!ok) {
      setIpadEtat('Le tchat a renvoyé une adresse inattendue.');
      return;
    }
    pairingUrl = url;
    ipadUrl.textContent = url;
    ipadUrl.title = url;
    const src = safeSvgDataUrl(qrSvg);
    if (src) ipadQr.src = src;
    else ipadQr.removeAttribute('src');
    ipadQr.hidden = src === null;
    ipadDetail.hidden = false;
    setIpadEtat(src === null ? 'Le code QR n\'a pas pu être affiché : saisissez l\'adresse ci-dessous.' : '');
  }

  async function loadPairing(): Promise<void> {
    ipadGen += 1;
    const gen = ipadGen;
    ipadDetail.hidden = true;
    pairingUrl = '';
    setIpadEtat('Préparation du tchat…');
    try {
      const p = await withTimeout(api.chatPairing());
      if (gen === ipadGen) showPairing(p.url, p.qrSvg);
    } catch (e) {
      if (gen === ipadGen) setIpadEtat(`${errorMessage(e)} Fermez puis rouvrez ce panneau pour réessayer.`);
    }
  }

  // Menu Paramètres, unique : caméra, micro, micro coupé en Pause et jumelage de l'iPad, dans la barre du haut.
  // Le jumelage n'est demandé qu'à l'ouverture.
  const reglagesMenu: Menu = {
    button: $('reglages-bouton'),
    panel: $('reglages-panneau'),
    onOpen: () => void loadPairing(),
    onClose: () => {
      ipadGen += 1;
    },
  };
  menus.push(reglagesMenu);
  reglagesMenu.button.addEventListener('click', () => toggle(reglagesMenu));

  // Mise à jour : point sur Paramètres, ligne en tête du menu (sa place ne change pas, seul son libellé change),
  // recherche à la main. Le backend cherche tout seul (1 minute après le démarrage, puis toutes les 24 h).
  const majLigne = $('maj-ligne');
  const majLibelle = $('maj-libelle');
  const majPoint = $('maj-point');
  const majTitre = $('maj-titre');
  const majChercher = $('maj-chercher');
  const majResultat = $('maj-resultat');
  let upd: UpdateInfo | null = null;
  let updError = '';
  function renderUpdate(): void {
    const tag = upd?.available ?? null;
    // Le libellé de la ligne donne la version quand l'interface la connaît déjà.
    majTitre.textContent = upd?.current ? `Version ${upd.current}` : 'Mise à jour';
    majPoint.hidden = tag === null;
    if (tag === null) reglagesMenu.button.removeAttribute('aria-label');
    else reglagesMenu.button.setAttribute('aria-label', 'Paramètres, mise à jour disponible');
    majLigne.hidden = tag === null;
    if (tag === null || !upd) return;
    let label = `Mettre à jour vers ${tag}`;
    let inactive = false;
    if (upd.phase === 'downloading') {
      label = upd.percent === null ? 'Téléchargement…' : `Téléchargement… ${upd.percent} %`;
      inactive = true;
    } else if (upd.phase === 'installing') {
      label = 'Installation…';
      inactive = true;
    } else if (upd.blocked) {
      label = `Mise à jour vers ${tag} après le direct`;
      inactive = true;
    }
    majLibelle.textContent = label;
    if (inactive) majLigne.setAttribute('aria-disabled', 'true');
    else majLigne.removeAttribute('aria-disabled');
  }
  function applyUpdate(u: UpdateInfo): void {
    if (u.installed) {
      notice = u.installed;
      renderWarning();
    }
    upd = u;
    if (u.phase === 'failed' && u.error) {
      if (u.error !== updError) showError(u.error);
      updError = u.error;
    } else {
      updError = '';
    }
    renderUpdate();
  }
  async function refreshUpdate(): Promise<void> {
    try {
      applyUpdate(await api.getUpdate());
    } catch {
      // Silence : l'état reviendra au prochain sondage.
    }
  }
  majLigne.addEventListener('click', () => {
    if (majLigne.getAttribute('aria-disabled') === 'true') return;
    api.installUpdate().then(() => refreshUpdate()).catch((e: unknown) => {
      showError(e);
      void refreshUpdate();
    });
  });
  majChercher.addEventListener('click', () => {
    if (majChercher.getAttribute('aria-busy') === 'true') return;
    majChercher.setAttribute('aria-busy', 'true');
    void (async () => {
      let text: string;
      try {
        const u = await api.checkUpdate();
        applyUpdate(u);
        text = u.check === 'available' && u.available ? `Mise à jour disponible : ${u.available}.`
          : u.check === 'current' ? `StreamLight est à jour (v${u.current}).`
          : 'Recherche impossible : vérifiez la connexion à Internet.';
      } catch {
        text = 'Recherche impossible : vérifiez la connexion à Internet.';
      } finally {
        majChercher.removeAttribute('aria-busy');
      }
      majResultat.textContent = text;
      majResultat.hidden = false;
    })();
  });
  let updateTick = 0;
  function startUpdatePolling(): void {
    void refreshUpdate();
    window.setInterval(() => {
      updateTick += 1;
      // Une seconde pendant un téléchargement (avancement), cinq secondes sinon.
      if (upd?.phase === 'downloading' || updateTick % 5 === 0) void refreshUpdate();
    }, 1000);
  }

  ipadCopier.addEventListener('click', () => {
    if (!pairingUrl) return;
    const url = pairingUrl;
    const fallback = (): void => {
      // Pas d'accès au presse-papiers : l'adresse est sélectionnée pour un Ctrl+C.
      const r = document.createRange();
      r.selectNodeContents(ipadUrl);
      const sel = window.getSelection();
      sel?.removeAllRanges();
      sel?.addRange(r);
      setIpadEtat('Adresse sélectionnée : copiez-la avec Ctrl+C.');
    };
    if (!navigator.clipboard?.writeText) {
      fallback();
      return;
    }
    navigator.clipboard.writeText(url).then(() => setIpadEtat('Adresse copiée.'), fallback);
  });

  // ---------------------------------------------------------------- connexion Twitch

  const twitchEtat = $('twitch-etat');
  const connexionBouton = $('connexion-bouton');
  const connexionPanneau = $('connexion-panneau');
  const connexionCode = $('connexion-code');
  const connexionLien = $<HTMLAnchorElement>('connexion-lien');
  const connexionEtat = $('connexion-etat');
  let loginGen = 0;
  let loginTimer: number | undefined;

  const stopLogin = (): void => {
    loginGen += 1;
    window.clearTimeout(loginTimer);
  };

  function showVerification(uri: string): void {
    let shown = uri;
    let safe = false;
    try {
      const u = new URL(uri);
      safe = u.protocol === 'https:';
      shown = `${u.host.replace(/^www\./, '')}${u.pathname === '/' ? '' : u.pathname}`;
    } catch {
      // Adresse illisible : affichée telle quelle, sans lien.
    }
    connexionLien.textContent = shown;
    if (safe) connexionLien.href = uri;
    else connexionLien.removeAttribute('href');
  }

  async function startLogin(): Promise<void> {
    stopLogin();
    const gen = loginGen;
    connexionCode.textContent = '';
    connexionLien.textContent = '';
    connexionEtat.textContent = 'Demande du code…';
    try {
      const dc = await api.loginStart();
      if (gen !== loginGen) return;
      connexionCode.textContent = dc.userCode;
      showVerification(dc.verificationUri);
      connexionEtat.textContent = 'En attente de validation…';
      const poll = async (): Promise<void> => {
        try {
          const r = await api.loginPoll();
          if (gen !== loginGen) return;
          if (r.state === 'done') {
            status = { ...status, loggedIn: true };
            const apres = reconnexionFinie;
            reconnexionFinie = null;
            reconnexionDemandee = false;
            closeMenu(login);
            renderStatus();
            apres?.();
            return;
          }
          if (r.state === 'pending') {
            loginTimer = window.setTimeout(() => void poll(), LOGIN_POLL_MS);
            return;
          }
          connexionEtat.textContent = r.state === 'expired'
            ? 'Le code a expiré. Fermez puis rouvrez ce panneau pour en obtenir un nouveau.'
            : 'La connexion a été refusée.';
        } catch (e) {
          if (gen === loginGen) {
            connexionEtat.textContent = 'La vérification a échoué.';
            showError(e);
          }
        }
      };
      loginTimer = window.setTimeout(() => void poll(), LOGIN_POLL_MS);
    } catch (e) {
      if (gen !== loginGen) return;
      connexionEtat.textContent = 'Impossible d\'obtenir un code.';
      showError(e);
    }
  }

  // Reconnexion demandée depuis le panneau des profils (droit manquant) : la pastille cède la place au bouton de connexion le temps du code.
  let reconnexionDemandee = false;
  let reconnexionFinie: (() => void) | null = null;
  /** Rouvre la connexion Twitch (droit manquant) : la pastille cède la place au bouton de connexion le temps du code. */
  function demanderReconnexion(ok: () => void): void {
    closeMenu(twitchMenu);
    reconnexionDemandee = true;
    reconnexionFinie = ok;
    renderStatus();
    openMenu(login);
  }
  const login: Menu = {
    button: connexionBouton,
    panel: connexionPanneau,
    onOpen: () => void startLogin(),
    onClose: () => {
      stopLogin();
      if (reconnexionDemandee) {
        reconnexionDemandee = false;
        reconnexionFinie = null;
        renderStatus();
      }
    },
  };
  menus.push(login);
  connexionBouton.addEventListener('click', () => toggle(login));

  // Menu du compte (connecté) : la seule entrée est la modification de l'identifiant.
  menus.push(ecran, camera);
  const twitchMenu: Menu = { button: twitchEtat, panel: $('twitch-menu'), onOpen: () => profils.surOuverture(), onClose: () => profils.surFermeture() };
  menus.push(twitchMenu);
  const profils = initProfils({
    api,
    showError,
    ouvert: () => isOpen(twitchMenu),
    reconnecter: (ok) => demanderReconnexion(ok),
    // Le démarrage compte déjà : le profil à l'antenne ne change plus dès l'appui sur « Démarrer le direct ».
    enDirect: () => status.streaming || directBusy,
    avantChangement,
    finChangement,
  });

  // ---------------------------------------------------------------- changement de profil

  /** Zones qui retouchent les réglages du profil : figées le temps du changement (`inert`, sans changer leur aspect). */
  const zonesProfil = [$('regie'), document.querySelector<HTMLElement>('.ancre-reglages')!];
  let relecture: Promise<void> = Promise.resolve();

  /** Ce qui est en attente s'écrit dans le profil quitté, avant que le backend change de dossier. */
  async function avantChangement(): Promise<void> {
    changementProfil = true;
    for (const z of zonesProfil) z.inert = true;
    annulerReordre();
    abortDrag();
    endChatDrag();
    select(null);
    const envois: Promise<void>[] = [];
    if (tailleEnvoi !== null) {
      clearTimeout(tailleEnvoi);
      envois.push(envoyerTaille());
    }
    if (imageEnvoi !== null) {
      clearTimeout(imageEnvoi);
      envois.push(envoyerImage());
    }
    await withTimeout(Promise.all([saving, ...envois])).catch(showError);
  }

  async function finChangement(): Promise<void> {
    await relecture;
    changementProfil = false;
    for (const z of zonesProfil) z.inert = false;
  }

  /**
   * Relit les réglages du profil devenu actif. Une lecture en échec laisse la valeur par défaut (ou aucune scène),
   * jamais celle du profil précédent : une retouche l'écrirait dans le nouveau.
   */
  async function relireProfil(): Promise<void> {
    actionSeq += 1;
    sceneChoice += 1;
    const lire = <T>(p: Promise<T>, defaut: T): Promise<T> => withTimeout(p).catch((e: unknown) => {
      showError(e);
      return defaut;
    });
    chaineCourante = 'rubans';
    const [scenes, chatLu, alerteLue, cameras, etat] = await Promise.all([
      lire<Scene[]>(api.listScenes(), []),
      lire(api.getChatLayer(), { ...DEFAULT_CHAT_LAYER }),
      lire(api.getSubAlert(), { enabled: true, available: true, reconnectRequired: false }),
      lire<Webcams | null>(api.listWebcams(), null),
      lire<Status | null>(api.getStatus(), null),
      withTimeout(rafraichirChaine()).catch(showError),
    ]);
    actionSeq += 1;
    abortDrag();
    textDirty = false;
    chat = chatLu;
    chatSelected = false;
    ligneChoisie = null;
    subAlert = alerteLue;
    if (etat) status = etat;
    dispatch({ type: 'load', scenes });
    if (etat?.currentScene) dispatch({ type: 'selectScene', name: etat.currentScene });
    poserNom(cameraBouton, cameraNom, cameras?.selected ?? 'automatique');
    for (const { cle } of IMAGE_REGLAGES) poserImage(cle, cameras?.image[cle] ?? 0);
    paintChatButton();
    buildSceneBar();
    renderItems();
    renderTools(true);
    renderStatus();
    await rafraichirRaccourcisPris();
  }
  document.addEventListener('profil-applique', () => {
    relecture = relecture.then(relireProfil).catch(showError);
  });
  // Les profils se lisent quand la pastille Twitch apparaît (connecté) : au premier lancement rien n'est demandé.
  let profilsLus = false;
  twitchEtat.addEventListener('click', () => toggle(twitchMenu));

  // ---------------------------------------------------------------- état du backend

  // Avertissement du backend : bandeau fermé par un bouton ; il ne revient que si son texte change.
  const avis = $('avis');
  const avisTexte = $('avis-texte');
  let dismissedWarning = '';
  // Information ponctuelle (mise à jour installée) : passe avant l'avertissement, disparaît à la fermeture.
  let notice = '';
  function renderWarning(): void {
    if (notice !== '') {
      avis.hidden = false;
      avisTexte.textContent = notice;
      majFonduAvis();
      return;
    }
    const w = status.warning ?? '';
    const show = statusKnown && w !== '' && w !== dismissedWarning;
    avis.hidden = !show;
    if (show) avisTexte.textContent = w;
    majFonduAvis();
  }
  // Fondu en bas du message tant qu'il reste du texte à faire défiler ; jamais sur la seule ligne visible.
  function majFonduAvis(): void {
    const reste = avisTexte.scrollHeight - avisTexte.clientHeight - avisTexte.scrollTop;
    const ligne = parseFloat(getComputedStyle(avisTexte).lineHeight);
    avisTexte.toggleAttribute('data-deborde', reste > 1 && avisTexte.clientHeight >= 2 * ligne);
  }
  avisTexte.addEventListener('scroll', majFonduAvis, { passive: true });
  new ResizeObserver(majFonduAvis).observe(avisTexte);
  $('avis-fermer').addEventListener('click', () => {
    if (notice !== '') notice = '';
    else dismissedWarning = status.warning ?? '';
    renderWarning();
  });

  function renderStatus(): void {
    renderWarning();
    twitchEtat.hidden = !(statusKnown && status.loggedIn) || reconnexionDemandee;
    connexionBouton.hidden = !(statusKnown && (!status.loggedIn || reconnexionDemandee));
    if (!twitchEtat.hidden && !profilsLus) {
      profilsLus = true;
      void profils.charger();
    }
    if (status.loggedIn && !reconnexionDemandee) closeMenu(login);
    else if (!status.loggedIn) closeMenu(twitchMenu);
    syncSceneBar();
    for (const e of itemEls()) {
      const it = currentScene(state)?.items[Number(e.dataset.index)];
      if (it?.kind.type === 'Webcam') paintContent(e, it);
    }
    renderDirect();
    renderFormat();
    renderMode();
  }

  let statusBusy = false;
  let statusFailing = false;
  // Vrai une fois la scène à l'antenne connue ; sinon le premier état reçu la fournit (si l'utilisateur n'a pas choisi).
  let sceneResolved = false;
  let scenePicked = false;
  async function refreshStatus(): Promise<void> {
    if (statusBusy || directBusy) return;
    statusBusy = true;
    const seq = actionSeq;
    try {
      const next = await api.getStatus();
      statusFailing = false;
      // Réponse périmée : une commande est partie ou revenue depuis la demande.
      if (seq !== actionSeq || directBusy) return;
      status = next;
      statusKnown = true;
      if (!sceneResolved) {
        sceneResolved = true;
        if (!scenePicked && next.currentScene && next.currentScene !== state.current) {
          dispatch({ type: 'selectScene', name: next.currentScene });
          syncSceneBar();
          renderItems();
          renderTools(true);
        }
      }
      if (!status.streaming) armedStop.disarm();
      renderStatus();
      rattacherSiBesoin();
      void rafraichirAlerte();
    } catch (e) {
      // L'erreur n'est annoncée qu'au passage en panne, pas à chaque sondage.
      if (!statusFailing) showError(e);
      statusFailing = true;
    } finally {
      statusBusy = false;
    }
  }

  // ---------------------------------------------------------------- direct

  let directBusy = false;
  const armedStop = new ArmedConfirm(() => renderDirect());

  function renderDirect(): void {
    const label = status.streaming ? (armedStop.armed ? "Confirmer l'arrêt" : 'Arrêter le direct') : 'Démarrer le direct';
    directTexte.textContent = label;
    direct.dataset.etat = status.streaming ? (armedStop.armed ? 'arme' : 'direct') : 'repos';
    if (armedStop.armed && !armedStop.ready) direct.setAttribute('aria-disabled', 'true');
    else direct.removeAttribute('aria-disabled');
    if (directBusy) direct.setAttribute('aria-busy', 'true');
    else direct.removeAttribute('aria-busy');
    profils.majDirect();
  }

  direct.addEventListener('click', async () => {
    if (directBusy || direct.getAttribute('aria-disabled') === 'true') return;
    if (!status.streaming) {
      directBusy = true;
      renderDirect();
      try {
        await command(() => api.startStream());
        status = { ...status, streaming: true };
      } catch (e) {
        showError(e);
      }
      directBusy = false;
    } else if (!armedStop.armed) {
      armedStop.arm();
      return;
    } else {
      armedStop.disarm();
      directBusy = true;
      renderDirect();
      try {
        await command(() => api.stopStream());
        status = { ...status, streaming: false };
      } catch (e) {
        showError(e);
      }
      directBusy = false;
    }
    renderDirect();
    renderMode();
  });

  // ---------------------------------------------------------------- fermeture pendant le direct

  const fermeture = $('fermeture');
  const fermetureConfirmer = $('fermeture-confirmer');
  const fermetureRester = $('fermeture-rester');
  let fermetureBusy = false;
  const armedQuit = new ArmedConfirm(() => {
    // Armée : la confirmation attend le délai de lecture ; désarmée (Rester ou expiration) : le dialogue se ferme.
    fermeture.hidden = !armedQuit.armed;
    if (armedQuit.armed && !armedQuit.ready) fermetureConfirmer.setAttribute('aria-disabled', 'true');
    else fermetureConfirmer.removeAttribute('aria-disabled');
  });
  api.onCloseRequested(() => {
    if (fermetureBusy) return;
    armedQuit.arm();
    fermetureRester.focus();
  });
  fermetureRester.addEventListener('click', () => {
    if (!fermetureBusy) armedQuit.disarm();
  });
  fermetureConfirmer.addEventListener('click', async () => {
    if (fermetureBusy || !armedQuit.ready) return;
    fermetureBusy = true;
    fermetureConfirmer.setAttribute('aria-busy', 'true');
    try {
      await command(() => api.stopStream());
      status = { ...status, streaming: false };
      renderDirect();
      await command(() => api.quitAfterStop());
    } catch (e) {
      showError(e);
      armedQuit.disarm();
    } finally {
      fermetureBusy = false;
      fermetureConfirmer.removeAttribute('aria-busy');
    }
  });

  // ---------------------------------------------------------------- mixeur

  /** Branche un curseur ; rend la fonction qui lit son volume (appelée une fois la configuration faite). */
  function setupSlider(id: string, valId: string, channel: Channel): () => void {
    const input = $<HTMLInputElement>(id);
    const out = $(valId);
    let last = -1;
    let pending: number | null = null;
    let timer: number | undefined;
    const paint = (): void => {
      out.textContent = input.value;
      input.setAttribute('aria-valuetext', `${input.value} %`);
    };
    const send = (v: number): void => {
      last = v;
      void api.setVolume(channel, v / 100).catch(showError);
    };
    input.addEventListener('input', () => {
      paint();
      const v = Number(input.value);
      // Au plus un envoi toutes les 50 ms, avec toujours la dernière valeur à la fin du geste.
      if (timer === undefined) {
        send(v);
        timer = window.setTimeout(() => {
          timer = undefined;
          if (pending !== null && pending !== last) send(pending);
          pending = null;
        }, VOLUME_THROTTLE_MS);
      } else {
        pending = v;
      }
    });
    paint();
    return () => {
      void api.getVolume(channel).then((v) => {
        input.value = String(Math.round(Math.min(1, Math.max(0, v)) * 100));
        paint();
      }).catch(showError);
    };
  }
  // Muet, niveaux en direct et choix du micro. L'état muet et les niveaux viennent du moteur (une seule source de vérité).
  const CANAUX = ['Mic', 'Desktop', 'Voice', 'Music'] as const;
  const muteButtons: Record<Channel, HTMLElement> = { Mic: $('muet-mic'), Desktop: $('muet-bureau'), Voice: $('muet-vocal'), Music: $('muet-musique') };
  const meterEls: Record<Channel, HTMLElement> = { Mic: $('niveau-mic'), Desktop: $('niveau-bureau'), Voice: $('niveau-vocal'), Music: $('niveau-musique') };
  const muteState: Record<Channel, boolean> = { Mic: false, Desktop: false, Voice: false, Music: false };
  const NOMS_TRANCHE: Record<Channel, string> = { Mic: 'Micro', Desktop: 'Jeu', Voice: 'Vocal', Music: 'Musique' };
  function paintMute(channel: Channel): void {
    const b = muteButtons[channel];
    b.setAttribute('aria-pressed', String(muteState[channel]));
    b.setAttribute('aria-label', `${NOMS_TRANCHE[channel]} : ${muteState[channel] ? 'coupé' : 'activé'}`);
    (b.querySelector('span') as HTMLElement).textContent = muteState[channel] ? 'Off' : 'On';
  }
  for (const channel of CANAUX) {
    muteButtons[channel].addEventListener('click', () => {
      muteState[channel] = !muteState[channel];
      paintMute(channel);
      api.setMuted(channel, muteState[channel]).catch((e: unknown) => {
        muteState[channel] = !muteState[channel];
        paintMute(channel);
        showError(e);
      });
    });
    paintMute(channel);
  }
  // Vumètres : deux barres par tranche, segmentées par le dessin, sur -60 à 0 dB (les niveaux 0..1 du moteur sont
  // linéaires en dB). Les deux barres reçoivent la même valeur en attendant les niveaux par canal. La balistique
  // (montée immédiate, descente lente, crête tenue) est calculée par vumetre.ts ; l'animation ne tourne que
  // tant qu'une barre ou une crête bouge.
  interface Vu {
    root: HTMLElement;
    allumes: HTMLElement[];
    pics: HTMLElement[];
    db: HTMLElement;
    etat: EtatVu;
    mesure: number;
    disponible: boolean;
  }
  function buildVu(root: HTMLElement, db: HTMLElement): Vu {
    return {
      root,
      allumes: [...root.querySelectorAll<HTMLElement>('.vu-allume')],
      pics: [...root.querySelectorAll<HTMLElement>('.vu-pic')],
      db,
      etat: etatVuInitial(),
      mesure: 0,
      disponible: false,
    };
  }
  const vus: Record<Channel, Vu> = { Mic: buildVu(meterEls.Mic, $('niveau-mic-db')), Desktop: buildVu(meterEls.Desktop, $('niveau-bureau-db')), Voice: buildVu(meterEls.Voice, $('niveau-vocal-db')), Music: buildVu(meterEls.Music, $('niveau-musique-db')) };
  function paintVu(vu: Vu): void {
    const { niveau, crete } = vu.etat;
    const coupe = `inset(${((1 - niveau) * 100).toFixed(2)}% 0 0 0)`;
    for (const e of vu.allumes) if (e.style.clipPath !== coupe) e.style.clipPath = coupe;
    for (const e of vu.pics) {
      e.hidden = crete < 0.005;
      e.style.setProperty('bottom', `${(crete * 100).toFixed(2)}%`);
    }
    vu.root.style.setProperty('--lueur', `${Math.round(niveau * 60)}%`);
    vu.root.dataset.absent = String(!vu.disponible);
    const db = Math.round(Math.min(1, Math.max(0, niveau)) * 60 - 60);
    vu.root.setAttribute('aria-valuenow', String(vu.disponible ? db : -60));
    vu.root.setAttribute('aria-valuetext', vu.disponible ? `${db} dB` : 'pas de signal');
    vu.db.textContent = vu.disponible ? dbDe(crete) : 'pas de signal';
  }
  let vuFrame = 0;
  function vuTick(now: number): void {
    vuFrame = 0;
    let encore = false;
    for (const channel of CANAUX) {
      const vu = vus[channel];
      const cible = vu.disponible ? vu.mesure : 0;
      const apres = avancerVu(vu.etat, cible, now);
      const change = apres.niveau !== vu.etat.niveau || apres.crete !== vu.etat.crete;
      vu.etat = apres;
      if (change) paintVu(vu);
      if (apres.niveau !== Math.min(1, Math.max(0, cible)) || apres.crete > apres.niveau) encore = true;
    }
    if (encore) vuFrame = window.requestAnimationFrame(vuTick);
  }
  function planVu(): void {
    if (vuFrame === 0) vuFrame = window.requestAnimationFrame(vuTick);
  }
  for (const channel of CANAUX) paintVu(vus[channel]);
  async function levelsTick(): Promise<number> {
    if (document.visibilityState === 'hidden') return 500;
    try {
      const l = await api.getLevels();
      const values: Record<Channel, number> = { Mic: l.mic, Desktop: l.desktop, Voice: l.voice, Music: l.music };
      // La musique n'a de signal que si la scène à l'antenne en contient une.
      const dispo: Record<Channel, boolean> = { Mic: l.available, Desktop: l.available, Voice: l.available && l.voiceAvailable, Music: l.available && l.musicAvailable };
      muteState.Mic = l.micMuted;
      muteState.Desktop = l.desktopMuted;
      muteState.Music = l.musicMuted;
      muteState.Voice = l.voiceMuted;
      voiceChosen = l.voiceChosen;
      syncMusicTranche();
      for (const channel of CANAUX) {
        paintMute(channel);
        const vu = vus[channel];
        const etaitDisponible = vu.disponible;
        vu.mesure = values[channel];
        vu.disponible = dispo[channel];
        // Sans mesure du moteur, la barre est éteinte tout de suite (aucune descente simulée).
        if (!dispo[channel] && etaitDisponible) {
          vu.etat = { ...etatVuInitial(), t: vu.etat.t };
          paintVu(vu);
        } else if (dispo[channel] !== etaitDisponible) {
          paintVu(vu);
        }
      }
      planVu();
      return 80;
    } catch {
      return 1000;
    }
  }
  function startLevels(): void {
    const loop = (): void => {
      void levelsTick().then((d) => window.setTimeout(loop, d), () => window.setTimeout(loop, 1000));
    };
    window.setTimeout(loop, 300);
  }

  const pauseMuet = $('pause-muet');
  const showPauseMute = (on: boolean): void => pauseMuet.setAttribute('aria-checked', String(on));
  pauseMuet.addEventListener('click', () => {
    const on = pauseMuet.getAttribute('aria-checked') !== 'true';
    api.setPauseMute(on).then(() => showPauseMute(on)).catch((e: unknown) => showError(e));
  });

  const microBouton = $('micro-bouton');
  const microMenu = $('micro-menu');
  const microNom = $('micro-nom');
  const micro: Menu = { button: microBouton, panel: microMenu, onOpen: () => void fillMicrophones() };
  menus.push(micro);
  microBouton.addEventListener('click', () => toggle(micro));
  const microLabel = (name: string | null): string => name ?? 'automatique';
  async function fillMicrophones(): Promise<void> {
    try {
      const w = await api.listMicrophones();
      poserNom(microBouton, microNom, microLabel(w.selected));
      const choices: Array<[string | null, string]> = [[null, 'Automatique (micro par défaut)'], ...w.devices.map((d): [string, string] => [d, d])];
      microMenu.replaceChildren(...choices.map(([value, label]) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'btn';
        b.dataset.variant = 'discret';
        b.setAttribute('role', 'option');
        b.setAttribute('aria-selected', String(value === w.selected));
        b.append(el('span', '', label));
        b.addEventListener('click', () => {
          closeMenu(micro, true);
          api.setMicrophone(value).then(() => {
            poserNom(microBouton, microNom, microLabel(value));
            return refreshStatus();
          }).catch((e: unknown) => showError(e));
        });
        return b;
      }));
    } catch (e) {
      showError(e);
    }
  }
  // Sortie Windows du vocal : la liste ne propose jamais la sortie par défaut ; « Aucun » retire la tranche.
  const vocalBouton = $('vocal-bouton');
  const vocalMenu = $('vocal-menu');
  const vocalNom = $('vocal-nom');
  const vocal: Menu = { button: vocalBouton, panel: vocalMenu, onOpen: () => void fillVoiceOutputs() };
  menus.push(vocal);
  vocalBouton.addEventListener('click', () => toggle(vocal));
  async function fillVoiceOutputs(): Promise<void> {
    try {
      const w = await api.listVoiceOutputs();
      poserNom(vocalBouton, vocalNom, w.selected ?? 'Aucun');
      const choices: Array<[string | null, string]> = [[null, 'Aucun'], ...w.devices.map((d): [string, string] => [d, d])];
      const note = el('p', 'menu-note', 'Sortie Windows où jouent les voix de vos coéquipiers. Ne choisissez pas la sortie par défaut de Windows, le jeu serait doublé.');
      vocalMenu.replaceChildren(...choices.map(([value, label]) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'btn';
        b.dataset.variant = 'discret';
        b.setAttribute('role', 'option');
        b.setAttribute('aria-selected', String(value === w.selected));
        b.append(el('span', '', label));
        b.addEventListener('click', () => {
          closeMenu(vocal, true);
          api.setVoiceOutput(value).then(() => {
            poserNom(vocalBouton, vocalNom, value ?? 'Aucun');
            voiceChosen = value !== null;
            syncMusicTranche();
            return refreshStatus();
          }).catch((e: unknown) => showError(e));
        });
        return b;
      }), note);
    } catch (e) {
      showError(e);
    }
  }
  const loadVolumes = [setupSlider('vol-mic', 'vol-mic-val', 'Mic'), setupSlider('vol-bureau', 'vol-bureau-val', 'Desktop'), setupSlider('vol-vocal', 'vol-vocal-val', 'Voice'), setupSlider('vol-musique', 'vol-musique-val', 'Music')];
  /** La tranche Musique n'existe que si une scène au moins contient une Musique (les deux autres ne bougent pas : colonne réservée). */
  function syncMusicTranche(): void {
    const musique = state.scenes.some((sc) => sc.items.some((it) => it.kind.type === 'Music'));
    $('tranche-musique').hidden = !musique;
    // La tranche Vocal n'apparaît qu'avec une sortie choisie (Paramètres) ; la console passe à quatre colonnes quand les quatre sont là.
    $('tranche-vocal').hidden = !voiceChosen;
    document.querySelector<HTMLElement>('.tranches')?.setAttribute('data-colonnes', String(musique && voiceChosen ? 4 : 3));
  }
  /** Une sortie est choisie pour le Vocal (vient de `get_levels`). */
  let voiceChosen = false;

  // ---------------------------------------------------------------- premier lancement

  const corps = $('regie');
  const configSection = $('config');
  const configForm = $<HTMLFormElement>('config-form');
  const configId = $<HTMLInputElement>('config-id');
  const configChaine = $<HTMLInputElement>('config-chaine');
  const configErreur = $('config-erreur');
  const configValider = $('config-valider');

  /** Formulaire du premier lancement : rend la main quand la configuration est enregistrée. */
  function askConfig(initial: Config): Promise<void> {
    return new Promise<void>((resolve) => {
      configId.value = initial.clientId;
      configChaine.value = initial.channelLogin;
      configErreur.textContent = initial.warning ?? '';
      configErreur.hidden = !initial.warning;
      configSection.hidden = false;
      corps.hidden = true;
      direct.hidden = true;
      configId.focus();
      let busy = false;
      configForm.addEventListener('submit', (ev) => {
        ev.preventDefault();
        if (busy) return;
        busy = true;
        configValider.setAttribute('aria-busy', 'true');
        configErreur.hidden = true;
        const done = (): void => {
          configSection.hidden = true;
          corps.hidden = false;
          direct.hidden = false;
          resolve();
        };
        withTimeout(api.setConfig(configId.value.trim(), configChaine.value.trim())).then(
          done,
          async (e: unknown) => {
            // Une réponse perdue (délai dépassé) ne dit pas si l'enregistrement a eu lieu : on relit la
            // configuration avant de redemander quoi que ce soit.
            const now = errorCode(e) === '' ? await withTimeout(api.getConfig()).catch(() => null) : null;
            if (now?.configured) {
              done();
              return;
            }
            configErreur.textContent = errorMessage(e);
            configErreur.hidden = false;
          },
        ).finally(() => {
          busy = false;
          configValider.removeAttribute('aria-busy');
        });
      });
    });
  }

  // ---------------------------------------------------------------- modification de l'identifiant

  const configTitre = $('config-titre');
  const configLegende = $('config-legende');
  const configAnnuler = $('config-annuler');
  const configValiderTexte = configValider.querySelector('span') as HTMLElement;
  const premiereTitre = configTitre.textContent ?? '';
  const premiereLegende = configLegende.textContent ?? '';
  const premiereValider = configValiderTexte.textContent ?? '';
  let editing = false;

  function closeEdit(): void {
    editing = false;
    configSection.hidden = true;
    corps.hidden = false;
    direct.hidden = false;
    configAnnuler.hidden = true;
    configTitre.textContent = premiereTitre;
    configLegende.textContent = premiereLegende;
    configValiderTexte.textContent = premiereValider;
    configErreur.hidden = true;
  }

  async function openEdit(): Promise<void> {
    closeMenu(login);
    closeMenu(twitchMenu);
    let current: Config;
    try {
      current = await withTimeout(api.getConfig());
    } catch (e) {
      showError(e);
      return;
    }
    editing = true;
    configId.value = current.clientId;
    configChaine.value = current.channelLogin;
    configTitre.textContent = 'Modifier l\'identifiant';
    configLegende.textContent = 'Changez l\'identifiant client ou le nom de la chaîne. Si l\'identifiant change, la connexion à Twitch est coupée et il faudra se reconnecter. Impossible pendant un direct.';
    configValiderTexte.textContent = 'Enregistrer';
    configAnnuler.hidden = false;
    configErreur.hidden = true;
    configSection.hidden = false;
    corps.hidden = true;
    direct.hidden = true;
    configId.focus();
  }

  $('modifier-id').addEventListener('click', () => void openEdit());
  $('modifier-id-connexion').addEventListener('click', () => void openEdit());
  configAnnuler.addEventListener('click', closeEdit);
  configForm.addEventListener('submit', (ev) => {
    if (!editing) return;
    ev.preventDefault();
    if (configValider.getAttribute('aria-busy') === 'true') return;
    configValider.setAttribute('aria-busy', 'true');
    configErreur.hidden = true;
    withTimeout(api.updateConfig(configId.value.trim(), configChaine.value.trim())).then(
      () => {
        closeEdit();
        void refreshStatus();
      },
      (e: unknown) => {
        configErreur.textContent = errorMessage(e);
        configErreur.hidden = false;
      },
    ).finally(() => configValider.removeAttribute('aria-busy'));
  });

  // ---------------------------------------------------------------- cadre « Résultat » (affichage libobs natif)

  // L'image réelle du programme est dessinée par libobs dans une fenêtre enfant de la fenêtre principale :
  // la page ne fait que réserver la place et signaler le rectangle du cadre (pixels physiques, relatifs à la
  // page), à chaque changement de taille, de défilement, d'échelle ou de visibilité. Rien de la page ne peut
  // se dessiner par-dessus une fenêtre native : si un menu ou une boîte de dialogue recouvre le cadre,
  // l'affichage est masqué le temps qu'il reste ouvert.
  const resultatCadre = $('resultat-cadre');
  const resultatEtat = $('resultat-etat');
  let resultatErreur: string | null = null;
  let frameKey = '';
  let frameBusy = false;
  let frameRetryAt = 0;

  function paintResultat(): void {
    resultatEtat.textContent = resultatErreur ?? '';
  }

  // Le Résultat est toujours dans la fenêtre principale : si le backend annonce une fenêtre séparée, elle est refermée.
  let rattachement = false;
  function rattacherSiBesoin(): void {
    if (!status.previewDetached || rattachement) return;
    rattachement = true;
    api.closePreviewWindow().then(
      () => {
        frameKey = '';
        void sendFrame();
      },
      (e: unknown) => {
        resultatErreur = errorMessage(e);
        paintResultat();
      },
    ).finally(() => { rattachement = false; });
  }

  const OVERLAYS = '.popover:not([hidden]), [role="dialog"]:not([hidden]), [role="alertdialog"]:not([hidden]), dialog[open], #alerte:not([hidden])';
  function overlayCovers(r: DOMRect): boolean {
    return [...document.querySelectorAll<HTMLElement>(OVERLAYS)].some((e) => {
      const b = e.getBoundingClientRect();
      return b.width > 0 && b.height > 0 && b.left < r.right && b.right > r.left && b.top < r.bottom && b.bottom > r.top;
    });
  }

  function currentFrame(): ResultFrame {
    const r = resultatCadre.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const x = Math.round(r.left * dpr);
    const y = Math.round(r.top * dpr);
    const inView = r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < window.innerHeight && r.right > 0 && r.left < window.innerWidth;
    return {
      x,
      y,
      width: Math.max(0, Math.round(r.right * dpr) - x),
      height: Math.max(0, Math.round(r.bottom * dpr) - y),
      visible: document.visibilityState !== 'hidden' && inView && !overlayCovers(r),
    };
  }

  async function sendFrame(): Promise<void> {
    if (frameBusy) return;
    const f = currentFrame();
    const key = `${f.x},${f.y},${f.width},${f.height},${f.visible}`;
    if (key === frameKey || (resultatErreur !== null && Date.now() < frameRetryAt)) return;
    frameBusy = true;
    try {
      await api.setResultFrame(f);
      frameKey = key;
      if (resultatErreur !== null) {
        resultatErreur = null;
        paintResultat();
      }
    } catch (e) {
      // Hors de l'application Windows (navigateur, iPad) ou affichage refusé : message calme, nouvel essai plus tard.
      resultatErreur = errorMessage(e);
      frameRetryAt = Date.now() + 3000;
      paintResultat();
    } finally {
      frameBusy = false;
    }
  }

  // ---------------------------------------------------------------- séparateur Plan / Résultat

  // La part du Plan (0,24 à 0,7) s'écrit sur #vues en deux variables `fr` ; la vidéo native suit par le
  // mécanisme existant (ResizeObserver du cadre, puis set_result_frame en pixels physiques).
  const vues = $('vues');
  const separateur = $('separateur');
  const stockage = (): Storage | null => {
    try {
      return window.localStorage;
    } catch {
      return null;
    }
  };
  let part = lireSplit(stockage());
  const PAS_CLAVIER = 0.02;

  function appliquerPart(v: number): void {
    part = bornerSplit(v);
    vues.style.setProperty('--plan', `${part}fr`);
    vues.style.setProperty('--resultat', `${1 - part}fr`);
  }

  function startSeparateur(): void {
    appliquerPart(part);
    let geste: { id: number; x0: number; part0: number; total: number } | null = null;
    const largeurs = (): number => $('vue-plan').getBoundingClientRect().width + $('vue-resultat').getBoundingClientRect().width;
    separateur.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0 || geste !== null) return;
      const total = largeurs();
      if (total <= 0) return;
      ev.preventDefault();
      geste = { id: ev.pointerId, x0: ev.clientX, part0: part, total };
      separateur.setPointerCapture(ev.pointerId);
      separateur.dataset.actif = 'true';
    });
    separateur.addEventListener('pointermove', (ev) => {
      if (geste === null || ev.pointerId !== geste.id) return;
      appliquerPart(geste.part0 + (ev.clientX - geste.x0) / geste.total);
    });
    const fin = (ev: PointerEvent): void => {
      if (geste === null || ev.pointerId !== geste.id) return;
      geste = null;
      delete separateur.dataset.actif;
      ecrireSplit(stockage(), part);
    };
    separateur.addEventListener('pointerup', fin);
    separateur.addEventListener('pointercancel', fin);
    separateur.addEventListener('lostpointercapture', fin);
    separateur.addEventListener('keydown', (ev) => {
      const sens = ev.key === 'ArrowRight' ? 1 : ev.key === 'ArrowLeft' ? -1 : 0;
      if (sens === 0) return;
      ev.preventDefault();
      appliquerPart(part + sens * PAS_CLAVIER);
      ecrireSplit(stockage(), part);
    });
    separateur.addEventListener('dblclick', () => {
      appliquerPart(0.5);
      ecrireSplit(stockage(), part);
    });
  }

  // Séparateur Plan / réglages de la scène : la part de hauteur du Plan (0,3 à 0,75) s'écrit sur #vue-plan (--plan-part).
  // Mêmes gestes que le séparateur vertical : souris, doigt et stylet par les événements de pointeur, flèches, double clic.
  const separateurH = $('separateur-h');
  const vuePlan = $('vue-plan');
  let partH = lireSplitH(stockage());

  function appliquerPartH(v: number): void {
    partH = Math.round(bornerSplitH(v) * 10000) / 10000;
    vuePlan.style.setProperty('--plan-part', String(partH));
  }

  /** Place partagée entre le Plan et les réglages : hauteur utile de la vue Plan, moins son en-tête et le séparateur. */
  function placePartagee(): number {
    const bas = parseFloat(getComputedStyle(vuePlan).paddingBottom) || 0;
    return vuePlan.clientHeight - bas - (vuePlan.querySelector<HTMLElement>('.vue-entete')?.offsetHeight ?? 0) - separateurH.offsetHeight;
  }
  /** Part vue à l'écran : la zone du Plan épouse son cadre, elle peut être plus courte que la part enregistrée. */
  function partVue(): number {
    const total = placePartagee();
    return total > 0 ? Math.min(partH, $('scene-zone').getBoundingClientRect().height / total) : partH;
  }

  function startSeparateurH(): void {
    appliquerPartH(partH);
    let geste: { id: number; y0: number; part0: number; total: number } | null = null;
    separateurH.addEventListener('pointerdown', (ev) => {
      if (ev.button !== 0 || geste !== null) return;
      const total = placePartagee();
      if (!(total > 0)) return;
      ev.preventDefault();
      geste = { id: ev.pointerId, y0: ev.clientY, part0: partVue(), total };
      separateurH.setPointerCapture(ev.pointerId);
      separateurH.dataset.actif = 'true';
    });
    separateurH.addEventListener('pointermove', (ev) => {
      if (geste === null || ev.pointerId !== geste.id) return;
      appliquerPartH(geste.part0 + (ev.clientY - geste.y0) / geste.total);
    });
    const fin = (ev: PointerEvent): void => {
      if (geste === null || ev.pointerId !== geste.id) return;
      geste = null;
      delete separateurH.dataset.actif;
      ecrireSplitH(stockage(), partH);
    };
    separateurH.addEventListener('pointerup', fin);
    separateurH.addEventListener('pointercancel', fin);
    separateurH.addEventListener('lostpointercapture', fin);
    separateurH.addEventListener('keydown', (ev) => {
      const sens = ev.key === 'ArrowDown' ? 1 : ev.key === 'ArrowUp' ? -1 : 0;
      if (sens === 0) return;
      ev.preventDefault();
      appliquerPartH(partVue() + sens * PAS_CLAVIER);
      ecrireSplitH(stockage(), partH);
    });
    separateurH.addEventListener('dblclick', () => {
      appliquerPartH(SPLITH_DEFAUT);
      ecrireSplitH(stockage(), partH);
    });
  }

  function startResultFrame(): void {
    let scheduled = false;
    const schedule = (): void => {
      if (scheduled) return;
      scheduled = true;
      requestAnimationFrame(() => {
        scheduled = false;
        void sendFrame();
      });
    };
    new ResizeObserver(schedule).observe(resultatCadre);
    new ResizeObserver(schedule).observe(document.body);
    window.addEventListener('resize', schedule);
    window.addEventListener('scroll', schedule, true);
    document.addEventListener('visibilitychange', schedule);
    new MutationObserver(schedule).observe(document.body, { subtree: true, attributes: true, attributeFilter: ['hidden', 'open', 'style', 'class'] });
    // Filet : un changement d'échelle d'écran ou un menu ouvert sans événement reste rattrapé.
    window.setInterval(schedule, 250);
    paintResultat();
    schedule();
  }

  // ---------------------------------------------------------------- démarrage

  renderDirect();
  async function begin(): Promise<void> {
    for (const load of loadVolumes) load();
    try {
      // Un état indisponible ne doit jamais empêcher le chargement des scènes : le sondage rattrapera.
      let statusError: unknown = null;
      themes = await api.listThemes().catch(() => []);
      chat = await api.getChatLayer().catch(() => chat);
      subAlert = await api.getSubAlert().catch(() => subAlert);
      paintChatButton();
      const [scenes, initial] = await Promise.all([
        api.listScenes(),
        api.getStatus().catch((e: unknown) => {
          statusError = e;
          return null;
        }),
      ]);
      dispatch({ type: 'load', scenes });
      if (initial === null) {
        if (!statusFailing) showError(statusError);
        statusFailing = true;
      } else {
        sceneResolved = true;
        // La scène à l'antenne vient du backend : démarrer ne met jamais la première scène en ligne.
        if (initial.currentScene) dispatch({ type: 'selectScene', name: initial.currentScene });
      }
      buildSceneBar();
      renderItems();
      renderTools(true);
    } catch (e) {
      showError(e);
    }
    await refreshStatus();
    // Application fermée au moment d'une touche du Stream Deck : elle s'ouvre, puis montre la scène demandée.
    await takeSceneRequest();
    window.setInterval(() => void refreshStatus(), STATUS_POLL_MS);
    startUpdatePolling();
    startSeparateur();
    startSeparateurH();
    startResultFrame();
    startLevels();
    api.listScreens().then((w) => poserEcran(w.selected?.name)).catch(() => undefined);
    api.listWebcams().then((w) => {
      poserNom(cameraBouton, cameraNom, w.selected ?? 'automatique');
      for (const { cle } of IMAGE_REGLAGES) poserImage(cle, w.image[cle]);
    }).catch(() => undefined);
    api.listMicrophones().then((w) => {
      poserNom(microBouton, microNom, microLabel(w.selected));
    }).catch(() => undefined);
    api.listVoiceOutputs().then((w) => {
      poserNom(vocalBouton, vocalNom, w.selected ?? 'Aucun');
    }).catch(() => undefined);
    api.getPauseMute().then(showPauseMute).catch(() => undefined);
    rafraichirChaine();
    void rafraichirRaccourcisPris();
    raccourcisPrets = true;
    majSuspensionRaccourcis();
  }

  void (async () => {
    // Un `get_config` en échec ne bloque pas : on tente le démarrage normal et les erreurs s'afficheront.
    const cfg = await api.getConfig().catch((e: unknown) => {
      showError(e);
      return null;
    });
    if (cfg && !cfg.configured) await askConfig(cfg);
    await begin();
  })();
}

main();
