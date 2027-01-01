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
// (ItemKind::Countdown(Countdown { duration }) <-> { type: 'Countdown', durationSecs } : la durée est enregistrée,
// jamais une échéance ; l'instant de départ est un état d'exécution du moteur).
// ItemKind::Background { theme, clip } <-> { type: 'Background', theme, clip } (élément « Fond »).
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

import { mockRenderText, MOCK_FONTS } from './mock-texte';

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

export type Channel = 'Mic' | 'Desktop' | 'Music' | 'Voice';

export interface Transform {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Réglages d'un texte ou d'un compte à rebours (menu « Texte »). Tout est facultatif : une valeur absente garde son défaut
 * (gras, centré, couleur du thème, Segoe UI). `size` est en pixels d'un canevas de 1080 px de haut, de 8 à 400 ; absente, le
 * moteur choisit la taille qui reproduit l'ancien affichage. Le style voyage à côté des éléments (tableau `styles` de la
 * scène, crates/app/src/dto_style.rs) : `tauriApi` le remet dans l'élément à la lecture et le sépare à l'écriture.
 */
export interface TextStyle {
  size?: number;
  font?: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  /** `#rrggbb` ; absente : couleur de texte du thème du fond. */
  color?: string;
  align?: 'left' | 'center' | 'right';
}

/** Taille minimale et maximale du texte (pixels du canevas, mêmes bornes que crates/core/src/text_style.rs). */
export const TEXT_SIZE_MIN = 8;
export const TEXT_SIZE_MAX = 400;

/** Ce que `render_text` reçoit : le texte à dessiner (pour un compte à rebours, la durée écrite) et la largeur du cadre. */
export interface TextRenderRequest {
  text: string;
  style: TextStyle;
  /** Largeur du cadre, en fraction de l'image diffusée. */
  w: number;
  /** Hauteur enregistrée du cadre : ne sert qu'aux anciens éléments sans taille. */
  h: number;
  /** Thème du fond de la scène (couleur de texte par défaut). */
  theme?: string;
}

/** Le texte tel que le moteur le dessine à l'antenne : l'image du Plan est celle-ci. */
export interface TextRender {
  /** Image PNG en base64, à la taille du cadre en pixels de l'image diffusée. */
  png: string;
  width: number;
  height: number;
  lines: number;
  lineHeight: number;
  /** Taille définitive en pixels du canevas (celle du style, ou la taille calculée d'un ancien élément). */
  size: number;
  /** Couleur dessinée, `#rrggbb`. */
  color: string;
}

export type ItemKind =
  | { type: 'Screen' }
  | { type: 'Webcam' }
  | { type: 'Text'; text: string; style?: TextStyle }
  /** Durée en secondes (0 à 86400). Hors direct le compte à rebours affiche la durée entière, figée. */
  | { type: 'Countdown'; durationSecs: number; style?: TextStyle }
  /** Fond plein cadre d'un thème (boucle `clip` : starting, pause ou ending), au plus bas, non déplaçable. */
  | { type: 'Background'; theme: string; clip: string }
  /** Musique de la scène : nom d'un fichier du dossier des musiques ; une seule par scène, sans boîte (transform ignoré). */
  | { type: 'Music'; file: string }
  /** Avatar : fenêtre de la page avatar (mode Incrustation) capturée, fond vert retiré ; un seul par scène. */
  | { type: 'Avatar' };

export interface SceneItem {
  kind: ItemKind;
  transform: Transform;
  /** Webcam en miroir (retournée horizontalement) ; absent ou faux : image normale. */
  mirror?: boolean;
  /** Calque affiché à l'antenne ; absent ou vrai : affiché, faux : masqué (reste dans la scène). */
  visible?: boolean;
}

export interface Scene {
  /** Identifiant stable donné par le backend (adresse `streamlight://scene/<id>` du raccourci) ; absent d'une scène neuve. */
  id?: string;
  name: string;
  items: SceneItem[];
  /** Transition jouée à l'arrivée sur la scène (`tuiles`, `briques`, `faisceau`, `glissement`, `rubans`, `sable`, `lumiere`, `eclipse`, `mirage`, `arcade-remix`) ; absente : coupe franche. */
  transition?: string;
  /** Raccourci clavier global qui choisit la scène (`Ctrl+Alt+Digit1` : touches physiques, voir `raccourci.ts`) ; absent : aucun. */
  shortcut?: string;
  /** Son du jeu (tranche « Jeu ») coupé tant que la scène est à l'antenne ; absent : il passe. */
  gameMuted?: boolean;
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

/** Sortie vidéo : définition envoyée (hauteur), images par seconde, débit et luminosité d'un écran HDR (-100 à 100). */
export interface VideoOutput {
  height: number;
  fps: number;
  bitrateKbps: number;
  hdrBrightness: number;
}

export interface Status {
  streaming: boolean;
  webcamPresent: boolean;
  loggedIn: boolean;
  /** Scène actuellement à l'antenne, `null` si aucune : l'interface l'affiche au démarrage sans appeler apply_scene. */
  currentScene: string | null;
  /** Aperçu natif sorti dans sa propre fenêtre (faux : il est dans le cadre « Résultat »). */
  previewDetached: boolean;
  /** Format de l'image diffusée : « 4:3 », « 16:9 » (défaut) ou « 21:9 ». */
  outputFormat: string;
  /** Encodage du prochain direct : « qualite » (défaut), « p4 » ou « p3 ». */
  encoding: string;
  video?: VideoOutput;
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

/** Rectangle du cadre « Résultat » en pixels physiques, relatif à la zone cliente de la fenêtre principale. */
export interface ResultFrame {
  x: number;
  y: number;
  width: number;
  height: number;
  /** Faux : masquer l'affichage natif (menu ou boîte de dialogue par-dessus le cadre). */
  visible: boolean;
}

/** Enchaînement entre deux compositions du thème Faisceau. */
export type ThemeChain = 'rubans' | 'sable' | 'lumiere';

/** Un thème d'écrans d'attente : affiches (images `data:` JPEG) par boucle (starting, pause, ending). */
export interface ThemeInfo {
  id: string;
  name: string;
  posters: Record<string, string>;
}

/** Réponse de `get_update`, `check_update` : état de la mise à jour de l'application. */
export interface UpdateInfo {
  /** Version de cette construction (`0.1.21`). */
  current: string;
  /** Étiquette de la version proposée (`v0.1.22`), `null` si l'application est à jour. */
  available: string | null;
  phase: 'idle' | 'downloading' | 'installing' | 'failed';
  /** Avancement du téléchargement, en pour cent. */
  percent: number | null;
  /** Vrai pendant un direct : rien ne se télécharge ni ne s'installe. */
  blocked: boolean;
  /** Raison du dernier échec (phase `failed`). */
  error: string | null;
  /** « Mise à jour vers v0.1.N installée. », donné une seule fois au premier démarrage de la nouvelle version. */
  installed: string | null;
  /** Résultat d'une recherche à la main (`check_update`). */
  check: 'available' | 'current' | 'failed' | null;
}

/** Réponse de `list_microphones` : micros vus par libobs et micro choisi (`null` : défaut de Windows). */
export interface Microphones {
  devices: string[];
  selected: string | null;
}

/** Réponse de `list_voice_outputs` : sorties audio de Windows (sans « Par défaut ») et sortie choisie pour le Vocal (`null` : aucune). */
export interface VoiceOutputs {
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
  /** Niveau de la musique de la scène à l'antenne (0 sans musique). */
  music: number;
  musicMuted: boolean;
  /** Faux sans musique à l'antenne ou sans mesure : « pas de signal ». */
  musicAvailable: boolean;
  /** Niveau du vocal (sortie Windows choisie), 0 sans choix. */
  voice: number;
  voiceMuted: boolean;
  /** Vrai quand une sortie est choisie : la tranche Vocal est affichée. */
  voiceChosen: boolean;
  /** Faux quand la sortie choisie est absente (casque éteint) ou non mesurée : « pas de signal ». */
  voiceAvailable: boolean;
}

/** Réponse de `list_screens` : écrans allumés et écran diffusé choisi (`null` : écran principal). */
export interface Screens {
  devices: Screen[];
  selected: Screen | null;
}

export interface Screen {
  id: string;
  name: string;
}

/** Réponse de `list_webcams` : caméras vues par libobs et caméra choisie (`null` : automatique). */
export interface Webcams {
  devices: string[];
  selected: string | null;
  /** Réglages d'image de la caméra choisie, chacun de -100 à 100 (0 : neutre). */
  image: WebcamImage;
}

/** Luminosité, contraste, balance des blancs (froid -100, chaud 100) et teinte (vert -100, magenta 100) de la webcam. */
export interface WebcamImage {
  brightness: number;
  contrast: number;
  warmth: number;
  tint: number;
}

/** Catégorie Twitch d'un profil ; `boxArtUrl` est l'adresse de la jaquette (vide : aucune). */
export interface Category {
  id: string;
  name: string;
  boxArtUrl: string;
}

/** Profil de stream : titre (140 au plus), catégorie et tags (10 au plus, 25 caractères chacun). */
export interface Profile {
  id: string;
  name: string;
  title: string;
  category: Category | null;
  tags: string[];
}

/** État du dernier envoi à Twitch ; `kind` : `title`, `refused`, `offline`, `relogin` ou `other`. */
export interface ProfileStatus {
  state: 'idle' | 'sending' | 'sent' | 'failed';
  /** Secondes Unix de l'envoi réussi. */
  at?: number;
  kind?: 'title' | 'refused' | 'offline' | 'relogin' | 'other';
  message?: string;
}

/** Réponse des commandes de profils. */
export interface Profiles {
  active: string | null;
  profiles: Profile[];
  status: ProfileStatus;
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
  /** Commande `render_text { request }` : dessine un texte comme à l'antenne (même moteur), pour la vue Plan. */
  renderText(request: TextRenderRequest): Promise<TextRender>;
  /** Commande `list_fonts` -> noms des polices proposées (celles du système et Archivo). */
  listFonts(): Promise<string[]>;
  /** Commande `apply_scene { name }` : met la scène à l'antenne. */
  applyScene(name: string): Promise<void>;
  /** Commande `save_scene { scene }` : enregistre la scène modifiée (et la ré-applique si elle est active). */
  saveScene(scene: Scene): Promise<void>;
  /** Commande `delete_scene { name }` : supprime la scène (refusée s'il n'en reste qu'une) ; si elle est à l'antenne, la voisine passe d'abord. */
  deleteScene(name: string): Promise<void>;
  /** Commande `get_volume { channel }` -> 0..1 */
  getVolume(channel: Channel): Promise<number>;
  /** Commande `set_volume { channel, v }` avec v dans 0..1 */
  setVolume(channel: Channel, v: number): Promise<void>;
  /** Commande `start_stream` */
  startStream(): Promise<void>;
  /** Commande `stop_stream` */
  stopStream(): Promise<void>;
  /** Commande `list_profiles` -> Profiles */
  listProfiles(): Promise<Profiles>;
  /**
   * Commande `create_profile` : « Nouveau profil » de départ (scènes livrées, réglages par défaut, champs Twitch préremplis depuis la chaîne).
   * Hors direct il devient actif (changement complet de profil) ; en direct il est créé sans le devenir et rien n'est envoyé.
   */
  createProfile(): Promise<Profiles>;
  /**
   * Commande `select_profile { id }` : change de profil (scènes, webcam et image, tchat, alerte, enchaînement), puis envoie ses champs à Twitch.
   * Refusée pendant un direct (erreur `profil_en_direct`).
   */
  selectProfile(id: string): Promise<Profiles>;
  /** Commande `rename_profile { id, name }` (erreurs `nom_invalide`, `nom_pris`). */
  renameProfile(id: string, name: string): Promise<Profiles>;
  /** Commande `duplicate_profile { id }` : « <nom> copie », copie complète (champs Twitch et réglages), non active. */
  duplicateProfile(id: string): Promise<Profiles>;
  /** Commande `delete_profile { id }` : supprime le profil et ses réglages ; refusée pour le profil actif (erreur `profil_actif`). */
  deleteProfile(id: string): Promise<Profiles>;
  /** Commande `set_profile_title { title }` : enregistre dans le profil actif puis envoie (erreur `titre_invalide`). */
  setProfileTitle(title: string): Promise<Profiles>;
  /** Commande `set_profile_category { category }` : enregistre dans le profil actif puis envoie. */
  setProfileCategory(category: Category): Promise<Profiles>;
  /** Commande `set_profile_tags { tags }` : enregistre dans le profil actif puis envoie (erreur `tags_invalides`). */
  setProfileTags(tags: string[]): Promise<Profiles>;
  /** Commande `send_profile` : renvoie le profil actif à Twitch (après une reconnexion). */
  sendProfile(): Promise<Profiles>;
  /** Commande `search_categories { query }` : huit catégories au plus (erreur `reconnexion_requise`). */
  searchCategories(query: string): Promise<Category[]>;
  /** Commande `get_box_art { url }` : la jaquette en adresse `data:`, ou `null` (adresse refusée, réseau). */
  getBoxArt(url: string): Promise<string | null>;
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
  /** Commande `set_result_frame { x, y, width, height, visible }` : place l'affichage natif dans le cadre « Résultat » (sans effet s'il est détaché). */
  setResultFrame(frame: ResultFrame): Promise<void>;
  /** Commande `list_screens` -> Screens */
  listScreens(): Promise<Screens>;
  /** Commande `set_screen { id }` : choisit l'écran diffusé (`null` : écran principal). */
  setScreen(id: string | null): Promise<void>;
  /** Commande `list_webcams` -> Webcams */
  listWebcams(): Promise<Webcams>;
  /** Commande `set_webcam_image { brightness, contrast, warmth, tint }` : règle l'image de la caméra choisie, tout de suite. */
  setWebcamImage(brightness: number, contrast: number, warmth: number, tint: number): Promise<void>;
  /** Commande `set_output_format { format }` : « 4:3 », « 16:9 » ou « 21:9 » ; refusée pendant un direct. */
  setOutputFormat(format: string): Promise<void>;
  /** Commande `set_encoding { encoding }` : « qualite », « p4 » ou « p3 » ; refusée pendant un direct. */
  setEncoding(encoding: string): Promise<void>;
  /** Commande `set_video_output { video }` : pendant un direct, seule la luminosité HDR peut changer. */
  setVideoOutput(video: VideoOutput): Promise<void>;
  /** Commande `set_webcam { name }` : choisit la caméra pour toutes les scènes (`null` : automatique, caméra physique d'abord). */
  setWebcam(name: string | null): Promise<void>;
  /** Commande `list_voice_outputs` -> VoiceOutputs */
  listVoiceOutputs(): Promise<VoiceOutputs>;
  /** Commande `set_voice_output { name }` : choisit la sortie captée pour le Vocal (`null` : aucune, la tranche disparaît). */
  setVoiceOutput(name: string | null): Promise<void>;
  /** Commande `list_microphones` -> Microphones */
  listMicrophones(): Promise<Microphones>;
  /** Commande `set_microphone { name }` : choisit le micro pour toutes les scènes (`null` : défaut de Windows). */
  setMicrophone(name: string | null): Promise<void>;
  /** Commande `list_themes` -> ThemeInfo[] : thèmes livrés et thèmes de l'utilisateur (l'utilisateur prévaut). */
  listThemes(): Promise<ThemeInfo[]>;
  /** Ouvre le dialogue natif de choix d'un fond (pack .zip, vidéo ou image) ; `null` si l'utilisateur annule. */
  pickBackgroundFile(): Promise<string | null>;
  /** Commande `import_background { path }` -> ThemeInfo : importe le pack, la vidéo ou l'image et rend le thème obtenu. */
  importBackground(path: string): Promise<ThemeInfo>;
  /** Commande `get_update` -> UpdateInfo : état connu, sans réseau. */
  getUpdate(): Promise<UpdateInfo>;
  /** Commande `check_update` -> UpdateInfo : recherche à la main (le champ `check` donne le résultat). */
  checkUpdate(): Promise<UpdateInfo>;
  /** Commande `install_update` : télécharge, contrôle et lance l'installateur ; l'application quitte ensuite (refusée pendant un direct). */
  installUpdate(): Promise<void>;
  /** Commande `list_music` -> noms de fichiers du dossier des musiques (wav, mp3, ogg, flac, m4a). */
  listMusic(): Promise<string[]>;
  /** Dialogue natif de choix de musiques, ouvert dans `dossier` (défaut : Musique de Windows) ; liste vide si l'utilisateur annule. */
  pickMusicFiles(dossier: string | null): Promise<string[]>;
  /** Commande `add_music { paths }` : copie ces fichiers dans la liste ; l'erreur nomme les refusés, les autres sont ajoutés. */
  addMusic(paths: string[]): Promise<void>;
  /** Commande `remove_music { file, scene }` : retire le fichier de la liste et de cette scène ; refusée si une autre scène s'en sert. */
  removeMusic(file: string, scene: string): Promise<void>;
  /** Commande `get_chat_layer` -> ChatLayer : tchat à l'antenne, affiché ou non, et sa boîte commune (masqué par défaut). */
  getChatLayer(): Promise<ChatLayer>;
  /** Commande `set_chat_layer { layer }` : enregistre l'état, la boîte (fractions du cadre) et la taille du texte (pour cent, absente : inchangée), communes à toutes les scènes. */
  setChatLayer(layer: ChatLayerInput): Promise<void>;
  /** Commande `get_sub_alert` -> SubAlert : l'alerte de sub (interrupteur, active par défaut ; installée ou non). */
  getSubAlert(): Promise<SubAlert>;
  /** Commande `set_sub_alert { enabled }` : coupée, les déclenchements sont ignorés et l'alerte en cours se termine. */
  setSubAlert(enabled: boolean): Promise<void>;
  /** Commande `test_sub_alert` : joue l'alerte avec le pseudo PSEUDO_TEST et la mention NOUVEAU SUB (refusée si elle est coupée). */
  testSubAlert(): Promise<void>;
  /** Commande `get_pause_mute` -> { enabled } : « Couper le micro en Pause » (désactivé par défaut). */
  getPauseMute(): Promise<boolean>;
  /** Commande `set_pause_mute { enabled }` */
  setPauseMute(enabled: boolean): Promise<void>;
  /** Commande `get_theme_chain` -> { chain } : enchaînement des compositions du thème Faisceau (`rubans` par défaut, `sable`, `lumiere`). */
  getThemeChain(): Promise<ThemeChain>;
  /** Commande `set_theme_chain { chain }` : enregistre le choix et le transmet au fond dessiné par shader. */
  setThemeChain(chain: ThemeChain): Promise<void>;
  /** Commande `set_muted { channel, muted }` */
  setMuted(channel: Channel, muted: boolean): Promise<void>;
  /** Commande `get_levels` -> Levels */
  getLevels(): Promise<Levels>;
  /** Commande `open_preview_window` : ouvre (ou ramène au premier plan) la fenêtre d'aperçu natif, dessinée par le GPU. */
  openPreviewWindow(): Promise<void>;
  /** Commande `close_preview_window` : referme cette fenêtre (jamais l'application ni le direct). */
  closePreviewWindow(): Promise<void>;
  /** Commande `scene_shortcut { id }` : chemin du fichier raccourci (.url) de la scène, créé ou mis à jour au besoin. */
  sceneShortcut(id: string): Promise<string>;
  /** Commande `set_scene_icon { id, png }` : l'icône du raccourci d'une scène, sa vignette en PNG (base64, sans préfixe). */
  setSceneIcon(id: string, png: string): Promise<void>;
  /** Commande `open_shortcuts_folder` : ouvre le dossier des raccourcis dans l'explorateur (créé au besoin). */
  openShortcutsFolder(): Promise<void>;
  /** Commande `take_scene_request` : nom de la scène demandée par une adresse reçue (touche du Stream Deck), une seule fois ; `null` s'il n'y en a pas. */
  takeSceneRequest(): Promise<string | null>;
  /** Commande `get_scene_shortcut_refusals` : identifiants des scènes dont le raccourci est refusé par le système (déjà pris par une autre application). */
  getSceneShortcutRefusals(): Promise<string[]>;
  /** Commande `set_scene_shortcuts_suspended { suspended }` : suspend les raccourcis globaux pendant la saisie d'un raccourci, ou les rétablit. */
  setSceneShortcutsSuspended(suspended: boolean): Promise<void>;
  /** Lance le glisser-déposer natif du fichier (plugin `tauri-plugin-drag`), avec l'icône (`data:image/png`) comme image. */
  startSceneDrag(file: string, icon: string): Promise<void>;
  /** `handler` est appelé quand une adresse de scène arrive : l'interface demande alors la scène par `takeSceneRequest`. */
  onSceneRequest(handler: () => void): void;
  /** `handler` est appelé quand l'adresse du tchat arrive (touche du Stream Deck, second lancement) : l'interface fait ce que fait l'interrupteur de la ligne Tchat. Rien n'attend au lancement. */
  onChatRequest(handler: () => void): void;
  /** Quitte l'application après avoir arrêté le direct (fermeture confirmée pendant la diffusion). */
  quitAfterStop(): Promise<void>;
  /** `handler` est appelé quand la fenêtre demande à se fermer pendant le direct (la fermeture est suspendue). */
  onCloseRequested(handler: () => void): void;
}

/** Nom de l'événement émis par l'enveloppe (src-tauri/src/lib.rs, `CLOSE_REQUESTED_EVENT`). */
export const CLOSE_REQUESTED_EVENT = 'fermeture-demandee';
/** Nom de l'événement émis quand une adresse de scène arrive (src-tauri/src/lib.rs, `SCENE_REQUEST_EVENT`). */
export const SCENE_REQUEST_EVENT = 'scene-demandee';
/** Nom de l'événement émis quand l'adresse du tchat arrive (src-tauri/src/lib.rs, `TCHAT_REQUEST_EVENT`). */
export const TCHAT_REQUEST_EVENT = 'tchat-demande';

// ---------------------------------------------------------------------------------------------
// Tauri

export interface TauriGlobal {
  core: { invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> };
  event?: { listen(name: string, handler: (e: unknown) => void): Promise<unknown> };
  /** Dossiers connus du système. */
  path?: { audioDir(): Promise<string> };
  /** Plugin `tauri-plugin-dialog` : `open` rend le chemin choisi, ou `null` si le dialogue est annulé. */
  /** Plugin `tauri-plugin-drag` (API globale) : lance un glisser-déposer natif de fichiers. */
  drag?: { startDrag(item: { item: string[]; icon: string; mode?: 'copy' | 'move' }, onEvent?: (result: unknown) => void): Promise<void> };
  dialog?: { open(options: { multiple: boolean; directory: boolean; defaultPath?: string; filters: { name: string; extensions: string[] }[] }): Promise<string | string[] | null> };
}

/** Extensions des musiques (mêmes que le côté Rust : crates/core/src/music.rs). */
export const MUSIC_EXTENSIONS = ['wav', 'mp3', 'ogg', 'flac', 'm4a'];

/** Extensions acceptées par « Importer… » (mêmes que le côté Rust : crates/app/src/theme_import.rs). */
export const BACKGROUND_EXTENSIONS = ['zip', 'mp4', 'webm', 'mov', 'mkv', 'png', 'jpg', 'jpeg', 'gif'];

/** Scène telle que le backend l'échange : le style des textes est dans le tableau `styles`, parallèle à `items`. */
type WireScene = Scene & { styles?: (TextStyle | null)[] };

/** Remet le style de chaque texte dans son élément (un tableau absent ou invalide est ignoré). */
function fromWire(list: WireScene[] | null): Scene[] {
  if (!Array.isArray(list)) return list as unknown as Scene[];
  return list.map((w) => {
    const { styles, ...scene } = w;
    if (!Array.isArray(styles)) return scene;
    return {
      ...scene,
      items: scene.items.map((it, i) => {
        const st = styles[i];
        if (!st || typeof st !== 'object' || (it.kind.type !== 'Text' && it.kind.type !== 'Countdown')) return it;
        return { ...it, kind: { ...it.kind, style: st } };
      }),
    };
  });
}

/** Sépare le style des éléments ; sans aucun style, la scène part telle quelle (forme d'avant les styles). */
function toWire(scene: Scene): WireScene {
  if (!scene.items.some((it) => (it.kind.type === 'Text' || it.kind.type === 'Countdown') && it.kind.style !== undefined)) return scene;
  const styles: (TextStyle | null)[] = [];
  const items = scene.items.map((it) => {
    if (it.kind.type !== 'Text' && it.kind.type !== 'Countdown') {
      styles.push(null);
      return it;
    }
    const { style, ...kind } = it.kind;
    styles.push(style ?? null);
    return { ...it, kind } as SceneItem;
  });
  return { ...scene, items, styles };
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
    listScenes: async () => fromWire(await call<WireScene[] | null>('list_scenes')),
    renderText: (request) => call('render_text', { request }),
    listFonts: () => call('list_fonts'),
    applyScene: (name) => call('apply_scene', { name }),
    saveScene: (scene) => call('save_scene', { scene: toWire(scene) }),
    deleteScene: (name) => call('delete_scene', { name }),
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
    setResultFrame: (f) => call('set_result_frame', { x: f.x, y: f.y, width: f.width, height: f.height, visible: f.visible }),
    listScreens: () => call('list_screens'),
    setScreen: (id) => call('set_screen', { id }),
    listWebcams: () => call('list_webcams'),
    setOutputFormat: (format) => call('set_output_format', { format }),
    setEncoding: (encoding) => call('set_encoding', { encoding }),
    setVideoOutput: (video) => call('set_video_output', { video }),
    setWebcamImage: (brightness, contrast, warmth, tint) => call('set_webcam_image', { brightness, contrast, warmth, tint }),
    setWebcam: (name) => call('set_webcam', { name }),
    listProfiles: () => call('list_profiles'),
    createProfile: () => call('create_profile'),
    selectProfile: (id) => call('select_profile', { id }),
    renameProfile: (id, name) => call('rename_profile', { id, name }),
    duplicateProfile: (id) => call('duplicate_profile', { id }),
    deleteProfile: (id) => call('delete_profile', { id }),
    setProfileTitle: (title) => call('set_profile_title', { title }),
    setProfileCategory: (category) => call('set_profile_category', { category }),
    setProfileTags: (tags) => call('set_profile_tags', { tags }),
    sendProfile: () => call('send_profile'),
    searchCategories: (query) => call('search_categories', { query }),
    getBoxArt: (url) => call('get_box_art', { url }),
    listVoiceOutputs: () => call('list_voice_outputs'),
    setVoiceOutput: (name) => call('set_voice_output', { name }),
    listMicrophones: () => call('list_microphones'),
    setMicrophone: (name) => call('set_microphone', { name }),
    listThemes: () => call('list_themes'),
    pickBackgroundFile: async () => {
      const dialog = tauri.dialog;
      if (!dialog) throw new ApiError("Le choix d'un fichier n'est pas disponible ici.", 'dialogue');
      try {
        const picked = await dialog.open({ multiple: false, directory: false, filters: [{ name: 'Fonds (pack, vidéo, image)', extensions: BACKGROUND_EXTENSIONS }] });
        return typeof picked === 'string' ? picked : null;
      } catch (e) {
        throw toError(e);
      }
    },
    importBackground: (path) => call('import_background', { path }),
    getUpdate: () => call('get_update'),
    checkUpdate: () => call('check_update'),
    installUpdate: () => call('install_update'),
    listMusic: () => call('list_music'),
    pickMusicFiles: async (dossier) => {
      const dialog = tauri.dialog;
      if (!dialog) throw new ApiError("Le choix d'un fichier n'est pas disponible ici.", 'dialogue');
      try {
        const defaultPath = dossier ?? (await tauri.path?.audioDir());
        const picked = await dialog.open({ multiple: true, directory: false, defaultPath, filters: [{ name: 'Musiques', extensions: MUSIC_EXTENSIONS }] });
        return picked === null ? [] : [picked].flat();
      } catch (e) {
        throw toError(e);
      }
    },
    addMusic: (paths) => call('add_music', { paths }),
    removeMusic: (file, scene) => call('remove_music', { file, scene }),
    getChatLayer: async () => normalizeChatLayer(await call<Partial<ChatLayer> | null>('get_chat_layer')),
    setChatLayer: (layer) => call('set_chat_layer', { layer }),
    getSubAlert: async () => normalizeSubAlert(await call<Partial<SubAlert> | null>('get_sub_alert')),
    setSubAlert: (enabled) => call('set_sub_alert', { enabled }),
    testSubAlert: () => call('test_sub_alert'),
    getPauseMute: async () => (await call<{ enabled?: boolean } | null>('get_pause_mute'))?.enabled === true,
    setPauseMute: (enabled) => call('set_pause_mute', { enabled }),
    getThemeChain: async () => {
      const c = (await call<{ chain?: string } | null>('get_theme_chain'))?.chain;
      return c === 'sable' || c === 'lumiere' ? c : 'rubans';
    },
    setThemeChain: (chain) => call('set_theme_chain', { chain }),
    setMuted: (channel, muted) => call('set_muted', { channel, muted }),
    getLevels: () => call('get_levels'),
    openPreviewWindow: () => call('open_preview_window'),
    closePreviewWindow: () => call('close_preview_window'),
    sceneShortcut: (id) => call('scene_shortcut', { id }),
    setSceneIcon: (id, png) => call('set_scene_icon', { id, png }),
    openShortcutsFolder: () => call('open_shortcuts_folder'),
    takeSceneRequest: async () => (await call<string | null>('take_scene_request')) ?? null,
    getSceneShortcutRefusals: async () => (await call<string[] | null>('get_scene_shortcut_refusals')) ?? [],
    setSceneShortcutsSuspended: (suspended) => call('set_scene_shortcuts_suspended', { suspended }),
    startSceneDrag: async (file, icon) => {
      const drag = tauri.drag;
      if (!drag) throw new ApiError("Le glisser vers le Stream Deck n'est pas disponible ici : ouvrez le dossier des raccourcis.", 'glisser');
      try {
        await drag.startDrag({ item: [file], icon, mode: 'copy' });
      } catch (e) {
        throw toError(e);
      }
    },
    onSceneRequest: (handler) => {
      // Sans écoute possible, une demande reste récupérable par `takeSceneRequest` au prochain lancement.
      void new Promise((resolve) => resolve(tauri.event?.listen(SCENE_REQUEST_EVENT, () => handler()))).catch(() => undefined);
    },
    onChatRequest: (handler) => {
      void new Promise((resolve) => resolve(tauri.event?.listen(TCHAT_REQUEST_EVENT, () => handler()))).catch(() => undefined);
    },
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

/** Tchat à l'antenne : affiché ou non, boîte commune à toutes les scènes (fractions du cadre). */
export interface ChatLayer {
  shown: boolean;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Taille du texte, en pour cent : de 75 à 200 par pas de 5, 100 par défaut. */
  textScale: number;
}

/** Ce que `set_chat_layer` reçoit : sans `textScale`, la taille du texte reste celle qui est enregistrée. */
export type ChatLayerInput = Omit<ChatLayer, 'textScale'> & { textScale?: number };

/** Réglage de la taille du texte du tchat (mêmes valeurs que crates/core/src/chat.rs). */
export const TEXT_SCALE_MIN = 75;
export const TEXT_SCALE_MAX = 200;
export const TEXT_SCALE_STEP = 5;
export const TEXT_SCALE_DEFAULT = 100;

/** Borne au pas : un nombre invalide redonne 100, le reste est ramené de 75 à 200 au pas de 5 le plus proche. */
export function clampTextScale(v: unknown): number {
  if (typeof v !== 'number' || Number.isNaN(v)) return TEXT_SCALE_DEFAULT;
  const pas = Math.round(v / TEXT_SCALE_STEP) * TEXT_SCALE_STEP;
  return Math.min(TEXT_SCALE_MAX, Math.max(TEXT_SCALE_MIN, pas));
}

/** Boîte par défaut : bas à gauche. */
export const DEFAULT_CHAT_LAYER: ChatLayer = { shown: false, x: 0.02, y: 0.52, w: 0.26, h: 0.44, textScale: TEXT_SCALE_DEFAULT };

/** Réponse de `get_chat_layer` : tout champ absent ou invalide retrouve sa valeur par défaut. */
export function normalizeChatLayer(raw: Partial<ChatLayer> | null | undefined): ChatLayer {
  const num = (v: unknown, d: number): number => (typeof v === 'number' && Number.isFinite(v) ? v : d);
  return {
    shown: raw?.shown === true,
    x: num(raw?.x, DEFAULT_CHAT_LAYER.x),
    y: num(raw?.y, DEFAULT_CHAT_LAYER.y),
    w: num(raw?.w, DEFAULT_CHAT_LAYER.w),
    h: num(raw?.h, DEFAULT_CHAT_LAYER.h),
    textScale: clampTextScale(raw?.textScale),
  };
}

/** Alerte de sub : interrupteur (actif par défaut) et présence de l'alerte livrée. */
export interface SubAlert {
  enabled: boolean;
  available: boolean;
  /** Twitch refuse les subs faute de droit : il faut se reconnecter (le test de l'alerte reste possible). */
  reconnectRequired: boolean;
}

export const DEFAULT_SUB_ALERT: SubAlert = { enabled: true, available: true, reconnectRequired: false };

/** Réponse de `get_sub_alert` : un champ absent ou invalide retrouve sa valeur par défaut. */
export function normalizeSubAlert(raw: Partial<SubAlert> | null | undefined): SubAlert {
  return { enabled: raw?.enabled !== false, available: raw?.available !== false, reconnectRequired: raw?.reconnectRequired === true };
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
  /** Nombre de scènes simulées (au-delà des six par défaut, la dernière porte un nom de 60 caractères). */
  sceneCount?: number;
  /** Identifiant de scène demandé avant l'ouverture de la fenêtre (application fermée au moment de la touche). */
  sceneRequest?: string;
  /** Taille du texte du tchat enregistrée au démarrage, en pour cent (absente : 100). */
  chatTextScale?: number;
  /** Fichiers du dossier des musiques (défaut : trois exemples ; liste vide : dossier vide). */
  musicFiles?: string[];
  /** La scène Jeu porte une Musique masquée (`visible: false`), comme une scène enregistrée avant le retrait de la bascule. */
  hiddenMusic?: boolean;
  /** La scène Démarrage porte un Fond masqué (`visible: false`), comme une scène enregistrée avant le retrait de sa bascule. */
  hiddenBackground?: boolean;
  /** Noms volontairement longs (musique, thème importé, catégorie « Tom… ») pour vérifier que rien ne déborde. */
  longNames?: boolean;
  /** Sortie Vocal déjà choisie au démarrage (la tranche Vocal est affichée). */
  voiceOutput?: string;
  /** Tchat à l'antenne déjà affiché au démarrage. */
  chatShown?: boolean;
  /** Alerte de sub au départ : `coupee` (interrupteur coupé) ou `absente` (non installée) ; défaut : active. */
  subAlert?: 'coupee' | 'absente' | 'reconnexion';
  /** Import de fond simulé : `ok` (défaut), `refus` (message de refus) ou `annule` (dialogue annulé). */
  importMode?: 'ok' | 'refus' | 'annule';
  /** Ajoute le thème Faisceau à la liste des thèmes (pour le réglage « Enchaînement »). */
  faisceau?: boolean;
  /** Enchaînement des compositions déjà enregistré au départ (défaut : rubans). */
  chain?: ThemeChain;
  /**
   * Profils simulés au départ (le premier est actif) ; par défaut un seul, « Mon profil ».
   * `trois` (« WoW » a une scène « Raid » en plus et une luminosité de 20), `long` (nom de 60 caractères, titre de 140, dix tags de 25)
   * ou `actif-vide` (le profil actif n'a pas de titre).
   */
  profiles?: 'trois' | 'long' | 'actif-vide';
  /** La chaîne a déjà un titre, une catégorie et des tags : un nouveau profil les reprend (rien n'est renvoyé). */
  channelPrefill?: boolean;
  /** Réponse de Twitch aux envois : `ok` (défaut), `hors` (injoignable), `refus` (tag refusé) ou `reconnexion` (jusqu'à la reconnexion). */
  profileSend?: 'ok' | 'hors' | 'refus' | 'reconnexion';
  /** Scènes (identifiants, séparés par des virgules dans l'adresse) dont le raccourci est refusé par le système : « Pris par une autre application ». */
  shortcutRefused?: string[];
  /** Mise à jour simulée : `aucune` (défaut, recherche à la main : à jour), `disponible`, `jour` (même chose que `aucune`), `hors` (recherche impossible), `nouvelle` (rien au départ, la recherche à la main en trouve une), `echec` (installation refusée), `installee` (vient d'être installée). */
  updateMode?: 'aucune' | 'disponible' | 'jour' | 'hors' | 'nouvelle' | 'echec' | 'installee';
}

export interface MockApi extends Api {
  calls: MockCall[];
  /** Pour les tests : change l'état simulé du matériel. */
  setWebcamPresent(v: boolean): void;
  /** Pour les tests : la fenêtre détachée est fermée par l'utilisateur (l'aperçu revient dans le cadre). */
  closeDetachedByUser(): void;
  /** Pour les tests : l'ouverture de la fenêtre d'aperçu échoue avec ce message (`null` : elle réussit). */
  setPreviewWindowError(message: string | null): void;
  /** Pour les tests : le moteur mesure (ou non) les niveaux ; `mic` et `desktop` valent 0 à 1. */
  setLevels(levels: { available: boolean; mic: number; desktop: number; music?: number; voice?: number; voiceAvailable?: boolean }): void;
  /** Simule la demande de fermeture de la fenêtre pendant le direct. */
  requestClose(): void;
  /** Simule l'arrivée d'une adresse `streamlight://scene/<id>` (touche du Stream Deck), comme le backend la reçoit. */
  receiveSceneUrl(url: string): void;
  /** Pour les tests : les scènes telles que le faux backend les garde. */
  scenes(): Scene[];
}

/** Drapeau de construction (esbuild define) : vrai pour `dev:main` et les tests, faux pour la production. */
declare const __MOCK__: boolean;

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

/** Image d'un pixel (violet) : les affiches factices s'étirent sur tout le cadre. */
const MOCK_POSTER = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==';
const MOCK_THEMES: ThemeInfo[] = [
  { id: 'nocturne', name: 'Nocturne', posters: { starting: MOCK_POSTER, pause: MOCK_POSTER, ending: MOCK_POSTER } },
  { id: 'aurore', name: 'Aurore', posters: { starting: MOCK_POSTER, pause: MOCK_POSTER, ending: MOCK_POSTER } },
];

/** Mêmes scènes que `default_scenes()` (crates/core/src/scene.rs). */
function defaultScenes(): Scene[] {
  const full = { x: 0, y: 0, w: 1, h: 1 };
  const fond = (clip: string): SceneItem => ({ kind: { type: 'Background', theme: 'nocturne', clip }, transform: full });
  const texte = (text: string, x: number, y: number, w: number, h: number): SceneItem => ({ kind: { type: 'Text', text }, transform: { x, y, w, h } });
  const chrono = (x: number, y: number, w: number, h: number): SceneItem => ({ kind: { type: 'Countdown', durationSecs: 300 }, transform: { x, y, w, h } });
  return [
    {
      id: 'demarrage',
      name: 'Démarrage',
      items: [
        fond('starting'),
        texte('Le direct commence bientôt', 0.1, 0.12, 0.8, 0.16),
        chrono(0.3, 0.42, 0.4, 0.16),
        texte('Bienvenue', 0.15, 0.64, 0.7, 0.1),
      ],
    },
    { id: 'jeu', name: 'Jeu', items: [{ kind: { type: 'Screen' }, transform: full }] },
    {
      id: 'jeu-webcam',
      name: 'Jeu + Webcam',
      items: [
        { kind: { type: 'Screen' }, transform: full },
        { kind: { type: 'Webcam' }, transform: { x: 0.72, y: 0.7, w: 0.26, h: 0.26 } },
      ],
    },
    { id: 'webcam', name: 'Webcam', items: [{ kind: { type: 'Webcam' }, transform: full }] },
    {
      id: 'pause',
      name: 'Pause',
      items: [
        fond('pause'),
        texte('Pause', 0.1, 0.12, 0.8, 0.16),
        texte('Je reviens dans quelques minutes', 0.15, 0.3, 0.7, 0.08),
        texte('Retour dans', 0.35, 0.4, 0.3, 0.06),
        chrono(0.3, 0.47, 0.4, 0.16),
      ],
    },
    {
      id: 'fin',
      name: 'Fin',
      items: [
        fond('ending'),
        texte("Merci d'avoir regardé", 0.1, 0.12, 0.8, 0.16),
        texte('À bientôt pour le prochain direct', 0.15, 0.64, 0.7, 0.1),
      ],
    },
  ];
}

const MOCK_CATEGORIES: Category[] = [
  { id: '1', name: 'ARC Raiders', boxArtUrl: '' },
  { id: '2', name: 'Just Chatting', boxArtUrl: '' },
  { id: '3', name: 'World of Warcraft', boxArtUrl: '' },
  { id: '4', name: 'World of Tanks', boxArtUrl: '' },
  { id: '5', name: 'World of Warships', boxArtUrl: '' },
  { id: '6', name: 'World War Z', boxArtUrl: '' },
  { id: '7', name: 'Warframe', boxArtUrl: '' },
  { id: '8', name: 'Wow Classic Era', boxArtUrl: '' },
  { id: '9', name: 'World of Warcraft Classic', boxArtUrl: '' },
  { id: '10', name: 'Worms W.M.D', boxArtUrl: '' },
  { id: '11', name: 'Wobbly Life', boxArtUrl: '' },
  { id: '12', name: 'Wolfenstein II', boxArtUrl: '' },
  { id: '13', name: 'Wo Long: Fallen Dynasty', boxArtUrl: '' },
];

export function createMockApi(opts: MockOptions = {}): MockApi {
  const o = { webcamPresent: true, loggedIn: true, viewers: 42 as number | null, pollsBeforeDone: 2, currentScene: 'Démarrage' as string | null, latencyMs: 0, failFirstStatus: false, configured: true, ...opts };
  let config: Config = { clientId: o.configured ? 'abc123' : '', channelLogin: o.configured ? 'moncanal' : '', configured: o.configured, ...(o.configWarning ? { warning: o.configWarning } : {}) };
  let statusFailures = o.failFirstStatus ? 1 : 0;
  let current = o.currentScene;
  const wait = () => (o.latencyMs > 0 ? new Promise<void>((r) => setTimeout(r, o.latencyMs)) : Promise.resolve());
  let scenes = defaultScenes();
  for (let i = scenes.length + 1; i <= (o.sceneCount ?? 0); i += 1) {
    const name = i === o.sceneCount ? 'Scène au nom très long '.repeat(3).slice(0, 60) : `Scène ${i}`;
    scenes.push({ id: `scene-${i}`, name, items: [{ kind: { type: 'Screen' }, transform: { x: 0, y: 0, w: 1, h: 1 } }] });
  }
  // Profils de stream simulés : le livre, le profil actif et l'état du dernier envoi (jaquettes : aucune, le jeu de lettres tient lieu d'image).
  let profileId = 0;
  const profileBook: Profile[] = [];
  const mk = (name: string, title: string, category: Category | null, tags: string[]): Profile => {
    profileId += 1;
    return { id: `p${profileId}`, name, title, category, tags };
  };
  if (o.profiles === 'trois' || o.profiles === 'actif-vide') {
    profileBook.push(
      mk('ARC Raiders', o.profiles === 'actif-vide' ? '' : 'ARC Raiders : raids du soir en trio, jour 12', MOCK_CATEGORIES[0]!, ['Français', 'FPS', 'Extraction', 'Coop']),
      mk('WoW', 'Donjons de la saison', MOCK_CATEGORIES[2]!, ['Français', 'MMO']),
      mk('Just Chatting', 'On discute', MOCK_CATEGORIES[1]!, ['Français']),
    );
  } else if (o.profiles === 'long') {
    profileBook.push(
      mk('Un profil au nom vraiment très long pour vérifier la coupure en fin'.slice(0, 60), 'T'.repeat(140), { id: '9', name: 'Une catégorie dont le nom est vraiment très long pour la coupure', boxArtUrl: '' }, Array.from({ length: 10 }, (_, i) => `${'Tag'.padEnd(24, 'x')}${i}`)),
      mk('WoW', 'Donjons', MOCK_CATEGORIES[2]!, []),
    );
  } else {
    profileBook.push(mk('Mon profil', '', null, []));
  }
  // Il y a toujours un profil actif.
  let profileActive = profileBook[0]!.id;
  let profileState: ProfileStatus = { state: 'idle' };
  let reconnected = false;
  const activeProfile = (): Profile => profileBook.find((p) => p.id === profileActive)!;
  const profilesNow = (): Profiles => clone({ active: profileActive, profiles: profileBook, status: profileState });
  const pushProfile = (): Profiles => {
    const p = activeProfile();
    if (p.title.trim() === '') profileState = { state: 'failed', kind: 'title', message: 'Titre requis' };
    else if (o.profileSend === 'hors') profileState = { state: 'failed', kind: 'offline', message: 'Twitch injoignable.' };
    else if (o.profileSend === 'refus') profileState = { state: 'failed', kind: 'refused', message: 'tag refusé par Twitch (le tag contient un mot interdit).' };
    else if (o.profileSend === 'reconnexion' && !reconnected) profileState = { state: 'failed', kind: 'relogin', message: "Reconnexion requise : l'autorisation de régler la chaîne manque." };
    else profileState = { state: 'sent', at: Math.floor(Date.now() / 1000) };
    return profilesNow();
  };
  const volumes: Record<Channel, number> = { Mic: 0.8, Desktop: 0.6, Music: 1, Voice: 0.7 };
  let streaming = false;
  let startedAt = 0;
  let polls = 0;
  let loggedIn = o.loggedIn;
  let webcam = o.webcamPresent;
  let previewWindowError: string | null = null;
  let previewDetached = false;
  let outputFormat = '16:9';
  let encoding = 'qualite';
  let video: VideoOutput = { height: 1080, fps: 60, bitrateKbps: 6000, hdrBrightness: 0 };
  let micChoice: string | null = null;
  let voiceChoice: string | null = o.voiceOutput ?? null;
  let pauseMute = false;
  let themeChain: ThemeChain = o.chain ?? 'rubans';
  const mockThemes: ThemeInfo[] = clone(MOCK_THEMES);
  if (o.longNames) mockThemes.push({ id: 'long', name: 'Un fond importé au nom vraiment très long pour la pastille', posters: { starting: MOCK_POSTER, pause: MOCK_POSTER, ending: MOCK_POSTER } });
  if (o.faisceau) mockThemes.push({ id: 'faisceau', name: 'Faisceau', posters: { starting: MOCK_POSTER, pause: MOCK_POSTER, ending: MOCK_POSTER } });
  const mode = o.updateMode ?? 'aucune';
  let upd: UpdateInfo = {
    current: mode === 'installee' ? '0.1.22' : '0.1.21',
    available: mode === 'disponible' || mode === 'echec' ? 'v0.1.22' : null,
    phase: 'idle',
    percent: null,
    blocked: false,
    error: null,
    installed: mode === 'installee' ? 'Mise à jour vers v0.1.22 installée.' : null,
    check: null,
  };
  let chatLayer: ChatLayer = { ...DEFAULT_CHAT_LAYER, shown: o.chatShown === true, textScale: clampTextScale(o.chatTextScale) };
  const subAlert: SubAlert = { enabled: o.subAlert !== 'coupee', available: o.subAlert !== 'absente', reconnectRequired: o.subAlert === 'reconnexion' };
  const muted: Record<Channel, boolean> = { Mic: false, Desktop: false, Music: false, Voice: false };
  let mockLevels: { available: boolean; mic: number; desktop: number; music: number; voice: number; voiceAvailable: boolean } = { available: true, mic: 0.5, desktop: 0.25, music: 0.4, voice: 0.3, voiceAvailable: true };
  const musicFiles = o.musicFiles ?? (o.longNames ? ['Full[120] A Emulation 1.wav', 'Attente douce.mp3', 'Ambiance.ogg'] : ['Attente douce.mp3', 'Ambiance.ogg', 'Générique de fin.wav']);
  let webcamChoice: string | null = null;
  const mockScreens: Screen[] = [{ id: 'ecran-pc', name: 'AW3423DW' }, { id: 'ecran-tv', name: 'LG TV' }];
  let screenChoice: Screen | null = null;
  const webcamImages = new Map<string, WebcamImage>();
  const calls: MockCall[] = [];
  let closeHandler: (() => void) | null = null;
  const log = (cmd: string, args?: unknown) => calls.push({ cmd, args: args === undefined ? null : clone(args) });
  let sceneHandler: (() => void) | null = null;
  let chatHandler: (() => void) | null = null;
  // Demande de scène en attente (id) : posée au lancement ou à l'arrivée d'une adresse, consommée par `takeSceneRequest`.
  if (o.hiddenMusic) scenes.find((s) => s.id === 'jeu')?.items.push({ kind: { type: 'Music', file: 'Ambiance.ogg' }, transform: { x: 0, y: 0, w: 1, h: 1 }, visible: false });
  if (o.hiddenBackground) for (const it of scenes.find((s) => s.id === 'demarrage')?.items ?? []) if (it.kind.type === 'Background') it.visible = false;
  let pendingScene: string | null = o.sceneRequest ?? null;

  // Réglages par profil. Ceux du profil actif sont les variables ci-dessus ; les autres attendent ici (comme les dossiers du backend).
  interface Dossier {
    scenes: Scene[];
    webcamChoice: string | null;
    webcamImages: [string, WebcamImage][];
    chatLayer: ChatLayer;
    subAlertEnabled: boolean;
    themeChain: ThemeChain;
  }
  const dossierNeuf = (): Dossier => ({ scenes: defaultScenes(), webcamChoice: null, webcamImages: [], chatLayer: { ...DEFAULT_CHAT_LAYER }, subAlertEnabled: true, themeChain: 'rubans' });
  const lireDossierActif = (): Dossier => clone({ scenes, webcamChoice, webcamImages: [...webcamImages], chatLayer, subAlertEnabled: subAlert.enabled, themeChain });
  const dossiers = new Map<string, Dossier>(profileBook.slice(1).map((p) => [p.id, dossierNeuf()]));
  if (o.profiles === 'trois') {
    const wow = dossiers.get(profileBook[1]!.id)!;
    wow.scenes.push({ id: 'raid', name: 'Raid', items: [{ kind: { type: 'Screen' }, transform: { x: 0, y: 0, w: 1, h: 1 } }] });
    wow.webcamImages.push(['', { brightness: 20, contrast: 0, warmth: 0, tint: 0 }]);
  }
  /** Change de profil actif : range les réglages du précédent, pose ceux du nouveau, garde la scène de même identifiant ou prend la première. */
  const activer = (id: string): void => {
    if (id === profileActive) return;
    const affichee = scenes.find((s) => s.name === current)?.id;
    const d = dossiers.get(id)!;
    dossiers.set(profileActive, lireDossierActif());
    dossiers.delete(id);
    profileActive = id;
    scenes = d.scenes;
    webcamChoice = d.webcamChoice;
    webcamImages.clear();
    for (const [nom, image] of d.webcamImages) webcamImages.set(nom, image);
    chatLayer = d.chatLayer;
    subAlert.enabled = d.subAlertEnabled;
    themeChain = d.themeChain;
    if (current !== null) current = (scenes.find((s) => s.id === affichee) ?? scenes[0])!.name;
  };

  return {
    calls,
    setPreviewWindowError: (message) => {
      previewWindowError = message;
    },
    setLevels: (l) => {
      mockLevels = { music: 0.4, voice: 0.3, voiceAvailable: true, ...l };
    },
    async listProfiles() {
      log('list_profiles');
      return profilesNow();
    },
    async createProfile() {
      log('create_profile');
      await wait();
      let name = 'Nouveau profil';
      for (let n = 2; profileBook.some((p) => p.name === name); n += 1) name = `Nouveau profil ${n}`;
      profileId += 1;
      profileBook.push({ id: `p${profileId}`, name, title: o.channelPrefill ? 'En direct sur la chaîne' : '', category: o.channelPrefill ? { ...MOCK_CATEGORIES[0]! } : null, tags: o.channelPrefill ? ['Français', 'FPS'] : [] });
      const id = `p${profileId}`;
      dossiers.set(id, dossierNeuf());
      // En direct : créé sans devenir actif, rien n'est envoyé.
      if (streaming) return profilesNow();
      activer(id);
      if (o.channelPrefill) {
        profileState = { state: 'idle' };
        return profilesNow();
      }
      return pushProfile();
    },
    async selectProfile(id) {
      log('select_profile', { id });
      await wait();
      if (!profileBook.some((p) => p.id === id)) throw new ApiError('Profil inconnu.', 'profil_inconnu');
      // Comme le cœur : en direct, même le profil déjà actif est refusé.
      if (streaming) throw new ApiError('Changement de profil hors direct.', 'profil_en_direct');
      activer(id);
      return pushProfile();
    },
    async renameProfile(id, name) {
      log('rename_profile', { id, name });
      const p = profileBook.find((x) => x.id === id);
      if (!p) throw new ApiError('Profil inconnu.', 'profil_inconnu');
      const nom = name.trim();
      if (nom === '' || [...nom].length > 60) throw new ApiError('Le nom du profil doit faire de 1 à 60 caractères.', 'nom_invalide');
      if (profileBook.some((x) => x.id !== id && x.name.toLowerCase() === nom.toLowerCase())) throw new ApiError(`Un profil s'appelle déjà « ${nom} ».`, 'nom_pris');
      p.name = nom;
      return profilesNow();
    },
    async duplicateProfile(id) {
      log('duplicate_profile', { id });
      const p = profileBook.find((x) => x.id === id);
      if (!p) throw new ApiError('Profil inconnu.', 'profil_inconnu');
      let name = `${p.name} copie`;
      for (let n = 2; profileBook.some((x) => x.name === name); n += 1) name = `${p.name} copie ${n}`;
      profileId += 1;
      // Comme le cœur : la copie s'ajoute en fin de liste.
      profileBook.push({ ...clone(p), id: `p${profileId}`, name });
      dossiers.set(`p${profileId}`, clone(id === profileActive ? lireDossierActif() : dossiers.get(id)!));
      return profilesNow();
    },
    async deleteProfile(id) {
      log('delete_profile', { id });
      const i = profileBook.findIndex((x) => x.id === id);
      if (i < 0) throw new ApiError('Profil inconnu.', 'profil_inconnu');
      if (id === profileActive) throw new ApiError('Choisis un autre profil avant de supprimer celui-ci.', 'profil_actif');
      profileBook.splice(i, 1);
      dossiers.delete(id);
      return profilesNow();
    },
    async setProfileTitle(title) {
      log('set_profile_title', { title });
      const p = activeProfile();
      const t = title.replace(/[\r\n]+/g, ' ').trim();
      if ([...t].length > 140) throw new ApiError('Le titre dépasse 140 caractères.', 'titre_invalide');
      p.title = t;
      await wait();
      return pushProfile();
    },
    async setProfileCategory(category) {
      log('set_profile_category', { category });
      const p = activeProfile();
      p.category = clone(category);
      await wait();
      return pushProfile();
    },
    async setProfileTags(tags) {
      log('set_profile_tags', { tags });
      const p = activeProfile();
      if (tags.length > 10 || tags.some((t) => [...t].length > 25 || !/^[\p{L}\p{N}]+$/u.test(t))) throw new ApiError('Tags invalides.', 'tags_invalides');
      p.tags = [...tags];
      await wait();
      return pushProfile();
    },
    async sendProfile() {
      log('send_profile');
      await wait();
      return pushProfile();
    },
    async searchCategories(query) {
      log('search_categories', { query });
      await wait();
      if (o.profileSend === 'reconnexion' && !reconnected) throw new ApiError('Reconnexion à Twitch requise pour chercher une catégorie.', 'reconnexion_requise');
      const q = query.trim().toLowerCase();
      if (q === '') return [];
      const pool = o.longNames ? [...MOCK_CATEGORIES, { id: '99', name: "Tom Clancy's Rainbow Six Siege X", boxArtUrl: '' }] : MOCK_CATEGORIES;
      return pool.filter((c) => c.name.toLowerCase().includes(q)).slice(0, 8).map((c) => ({ ...c }));
    },
    async getBoxArt(url) {
      log('get_box_art', { url });
      return null;
    },
    async listVoiceOutputs() {
      log('list_voice_outputs');
      return { devices: ['Haut-parleurs (Realtek Audio)', 'Haut-parleurs (2- JBL Quantum 600 Game)', 'Casque pour téléphone (2- JBL Quantum 600 Chat)'], selected: voiceChoice };
    },
    async setVoiceOutput(name) {
      log('set_voice_output', { name });
      voiceChoice = name;
    },
    async listMicrophones() {
      log('list_microphones');
      return { devices: o.longNames ? ['Microphone (2- Elgato Wave:3 Stream Mix, périphérique virtuel au nom très long)', 'Microphone (NVIDIA Broadcast)'] : ['Microphone (Realtek Audio)', 'Microphone (NVIDIA Broadcast)'], selected: micChoice };
    },
    async setMicrophone(name) {
      log('set_microphone', { name });
      micChoice = name;
    },
    async listThemes() {
      log('list_themes');
      return clone(mockThemes);
    },
    async pickBackgroundFile() {
      log('pick_background_file');
      return o.importMode === 'annule' ? null : 'C:\\Fonds\\arcade.zip';
    },
    async importBackground(path) {
      log('import_background', { path });
      await wait();
      if (o.importMode === 'refus') throw new ApiError('Pack refusé : le fichier « boucle.mp4 » est absent.', 'import');
      const theme: ThemeInfo = { id: 'arcade', name: 'Arcade', posters: { starting: MOCK_POSTER, pause: MOCK_POSTER, ending: MOCK_POSTER } };
      if (!mockThemes.some((t) => t.id === theme.id)) mockThemes.push(theme);
      return clone(theme);
    },
    async getUpdate() {
      log('get_update');
      const snapshot: UpdateInfo = { ...upd, blocked: streaming };
      upd.installed = null;
      return clone(snapshot);
    },
    async checkUpdate() {
      log('check_update');
      await wait();
      const check = mode === 'hors' ? 'failed' : mode === 'nouvelle' ? 'available' : upd.available ? 'available' : 'current';
      if (mode === 'nouvelle') upd.available = 'v0.1.22';
      return clone({ ...upd, blocked: streaming, installed: null, check } as UpdateInfo);
    },
    async installUpdate() {
      log('install_update');
      if (streaming) throw new ApiError('Mise à jour impossible pendant un direct : elle sera proposée après.', 'en_direct');
      upd.phase = 'downloading';
      upd.percent = 40;
      upd.error = null;
      await wait();
      setTimeout(() => {
        if (mode === 'echec') {
          upd.phase = 'failed';
          upd.percent = null;
          upd.error = 'Mise à jour refusée : l\'empreinte du fichier téléchargé ne correspond pas à celle publiée. Rien n\'a été installé.';
        } else {
          upd.phase = 'installing';
          upd.percent = null;
        }
      }, 400);
    },
    async sceneShortcut(id) {
      log('scene_shortcut', { id });
      // Identifiant réservé : la touche du tchat.
      if (id === 'tchat') return 'C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\Tchat.url';
      const s = scenes.find((x) => x.id === id);
      if (!s) throw new ApiError('Cette scène n\'existe pas.', 'scene_inconnue');
      return `C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\${s.name}.url`;
    },
    async setSceneIcon(id, png) {
      log('set_scene_icon', { id, png });
    },
    async openShortcutsFolder() {
      log('open_shortcuts_folder');
    },
    async takeSceneRequest() {
      log('take_scene_request');
      const id = pendingScene;
      pendingScene = null;
      return scenes.find((s) => s.id === id)?.name ?? null;
    },
    async getSceneShortcutRefusals() {
      log('get_scene_shortcut_refusals');
      return scenes.filter((s) => s.shortcut !== undefined && (o.shortcutRefused ?? []).includes(s.id ?? '')).map((s) => s.id ?? '');
    },
    async setSceneShortcutsSuspended(suspended) {
      log('set_scene_shortcuts_suspended', { suspended });
    },
    async startSceneDrag(file, icon) {
      log('start_drag', { item: [file], icon });
    },
    onSceneRequest(handler) {
      sceneHandler = handler;
    },
    onChatRequest(handler) {
      chatHandler = handler;
    },
    scenes() {
      return clone(scenes);
    },
    receiveSceneUrl(url) {
      // Adresse du tchat (même règle que crates/app/src/shortcuts.rs) : rien n'est retenu, l'interface bascule aussitôt.
      if (/^streamlight:\/\/tchat\/?$/.test(url.trim().replace(/^[^:]*/, (m) => m.toLowerCase()))) {
        chatHandler?.();
        return;
      }
      // Même règle que le backend (crates/app/src/shortcuts.rs) : seule `scene/<identifiant>` est acceptée.
      const m = /^streamlight:\/\/scene\/([a-z0-9-]{1,40})\/?$/i.exec(url.trim());
      if (m && m[1] === m[1]!.toLowerCase()) pendingScene = m[1]!;
      else return;
      sceneHandler?.();
    },
    async listMusic() {
      log('list_music');
      return [...musicFiles];
    },
    async pickMusicFiles(dossier) {
      log('pick_music_files', { dossier });
      return o.importMode === 'annule' ? [] : ['D:\\Sons\\Choubidou wha.mp3', 'D:\\Sons\\Lofi.ogg'];
    },
    async addMusic(paths) {
      log('add_music', { paths });
      for (const p of paths) {
        const nom = p.split('\\').at(-1)!;
        if (!musicFiles.includes(nom)) musicFiles.push(nom);
      }
      if (o.importMode === 'refus') throw new ApiError('Musique non ajoutée. « gros.wav » : fichier trop lourd (200 Mo au plus).', 'musique');
    },
    async removeMusic(file, scene) {
      log('remove_music', { file, scene });
      const sert = (s: Scene): boolean => s.items.some((i) => i.kind.type === 'Music' && i.kind.file === file);
      const autre = scenes.find((s) => s.id !== scene && sert(s));
      if (autre) throw new ApiError(`« ${file} » sert à la scène « ${autre.name} ». Choisissez-y d'abord une autre musique.`, 'musique_utilisee');
      for (const s of scenes) if (sert(s)) s.items = s.items.filter((i) => i.kind.type !== 'Music');
      const i = musicFiles.indexOf(file);
      if (i >= 0) musicFiles.splice(i, 1);
    },
    async getChatLayer() {
      log('get_chat_layer');
      return { ...chatLayer };
    },
    async setChatLayer(layer) {
      log('set_chat_layer', { layer });
      chatLayer = { ...layer, textScale: layer.textScale === undefined ? chatLayer.textScale : clampTextScale(layer.textScale) };
    },
    async getSubAlert() {
      log('get_sub_alert');
      return { ...subAlert };
    },
    async setSubAlert(enabled) {
      log('set_sub_alert', { enabled });
      subAlert.enabled = enabled;
    },
    async testSubAlert() {
      log('test_sub_alert');
      if (!subAlert.available) throw new ApiError("L'alerte de sub n'est pas installée avec l'application.", 'alerte_absente');
      if (!subAlert.enabled) throw new ApiError("L'alerte de sub est coupée : activez-la pour l'essayer.", 'alerte_coupee');
    },
    async getPauseMute() {
      log('get_pause_mute');
      return pauseMute;
    },
    async setPauseMute(enabled) {
      log('set_pause_mute', { enabled });
      pauseMute = enabled;
    },
    async getThemeChain() {
      log('get_theme_chain');
      return themeChain;
    },
    async setThemeChain(chain) {
      log('set_theme_chain', { chain });
      themeChain = chain;
    },
    async setMuted(channel, m) {
      log('set_muted', { channel, muted: m });
      muted[channel] = m;
    },
    async getLevels() {
      const onAirScene = scenes.find((sc) => sc.name === current);
      const musicOn = !!onAirScene?.items.some((it) => it.kind.type === 'Music');
      const jeuMuet = muted.Desktop || onAirScene?.gameMuted === true;
      return {
        available: mockLevels.available,
        mic: muted.Mic ? 0 : mockLevels.mic,
        desktop: jeuMuet ? 0 : mockLevels.desktop,
        micMuted: muted.Mic,
        desktopMuted: jeuMuet,
        music: musicOn && !muted.Music ? mockLevels.music : 0,
        musicMuted: muted.Music,
        musicAvailable: mockLevels.available && musicOn,
        voice: muted.Voice || voiceChoice === null ? 0 : mockLevels.voice,
        voiceMuted: muted.Voice,
        voiceChosen: voiceChoice !== null,
        voiceAvailable: mockLevels.available && voiceChoice !== null && mockLevels.voiceAvailable,
      };
    },
    async openPreviewWindow() {
      log('open_preview_window');
      if (previewWindowError) throw new ApiError(previewWindowError, 'apercu_natif');
      previewDetached = true;
    },
    async closePreviewWindow() {
      log('close_preview_window');
      previewDetached = false;
    },
    async listScreens() {
      log('list_screens');
      return { devices: clone(mockScreens), selected: screenChoice };
    },
    async setScreen(id) {
      log('set_screen', { id });
      screenChoice = mockScreens.find((s) => s.id === id) ?? null;
    },
    async listWebcams() {
      log('list_webcams');
      return { devices: ['Elgato Facecam', 'Facecam corrigée (Caméra virtuelle Windows)'], selected: webcamChoice, image: { ...(webcamImages.get(webcamChoice ?? '') ?? { brightness: 0, contrast: 0, warmth: 0, tint: 0 }) } };
    },
    async setWebcamImage(brightness, contrast, warmth, tint) {
      log('set_webcam_image', { brightness, contrast, warmth, tint });
      webcamImages.set(webcamChoice ?? '', { brightness, contrast, warmth, tint });
    },
    async setOutputFormat(format) {
      log('set_output_format', { format });
      if (streaming) throw new ApiError("Arrêtez le direct avant de changer le format de l'image.", 'en_direct');
      outputFormat = format;
    },
    async setEncoding(choix) {
      log('set_encoding', { encoding: choix });
      if (streaming) throw new ApiError("Arrêtez le direct avant de changer l'encodage.", 'en_direct');
      encoding = choix;
    },
    async setVideoOutput(v) {
      log('set_video_output', { video: v });
      if (streaming && (v.height !== video.height || v.fps !== video.fps || v.bitrateKbps !== video.bitrateKbps)) throw new ApiError('Arrêtez le direct avant de changer la sortie vidéo.', 'en_direct');
      video = v;
    },
    async setWebcam(name) {
      log('set_webcam', { name });
      webcamChoice = name;
    },
    async setResultFrame(frame) {
      log('set_result_frame', frame);
    },
    setWebcamPresent: (v) => {
      webcam = v;
    },
    closeDetachedByUser: () => {
      previewDetached = false;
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
    async renderText(request) {
      log('render_text', { request });
      const canvasWidth = outputFormat === '4:3' ? 1440 : outputFormat === '21:9' ? 2560 : 1920;
      return mockRenderText(request, canvasWidth);
    },
    async listFonts() {
      log('list_fonts');
      return [...MOCK_FONTS];
    },
    async applyScene(name) {
      log('apply_scene', { name });
      current = name;
    },
    async saveScene(scene) {
      log('save_scene', { scene });
      // Comme le backend : une combinaison déjà prise par une autre scène est refusée, avec le nom de cette scène.
      const autre = scene.shortcut === undefined ? undefined : scenes.find((s) => s.shortcut === scene.shortcut && (scene.id ? s.id !== scene.id : s.name !== scene.name));
      if (autre) throw Object.assign(new Error(`Cette combinaison sert déjà à « ${autre.name} ».`), { code: 'raccourci_pris' });
      // Comme le backend : la scène se retrouve par son identifiant (un renommage la garde), à défaut par son nom ; une scène neuve reçoit le sien.
      const i = scenes.findIndex((s) => (scene.id ? s.id === scene.id : s.name === scene.name));
      if (i >= 0) {
        const ancien = scenes[i]!.name;
        scenes = scenes.map((s, k) => (k === i ? { ...clone(scene), id: s.id } : s));
        if (current === ancien) current = scene.name;
      } else {
        if (scenes.length >= 100) throw new Error('Il ne peut pas y avoir plus de 100 scènes.');
        scenes = [...scenes, { ...clone(scene), id: `scene-${scenes.length + 1}-${Math.floor(Math.random() * 1e6)}` }];
      }
    },
    async deleteScene(name) {
      log('delete_scene', { name });
      const i = scenes.findIndex((s) => s.name === name);
      if (i < 0) throw Object.assign(new Error('Cette scène n\'existe pas.'), { code: 'scene_inconnue' });
      if (scenes.length <= 1) throw Object.assign(new Error('La dernière scène ne peut pas être supprimée.'), { code: 'derniere_scene' });
      if (current === name) current = (scenes[i + 1] ?? scenes[i - 1])!.name;
      scenes = scenes.filter((_, k) => k !== i);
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
      return { streaming, webcamPresent: webcam, loggedIn, currentScene: current, previewDetached, outputFormat, encoding, video, ...(o.warning ? { warning: o.warning } : {}) };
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
        reconnected = true;
        // Les subs se réabonnent d'eux-mêmes après la reconnexion.
        subAlert.reconnectRequired = false;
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
      sceneCount: q.get('scenes') ? Number(q.get('scenes')) : undefined,
      sceneRequest: q.get('demande') ?? undefined,
      musicFiles: q.get('musiques') === 'aucune' ? [] : undefined,
      hiddenMusic: q.get('musiqueMasquee') === '1',
      hiddenBackground: q.get('fondMasque') === '1',
      longNames: q.get('long') === '1',
      faisceau: q.get('faisceau') === '1',
      chain: ((m) => (m === 'sable' || m === 'lumiere' ? m : undefined) as MockOptions['chain'])(q.get('enchainement')),
      voiceOutput: q.get('vocal') === 'oui' ? 'Casque pour téléphone (2- JBL Quantum 600 Chat)' : undefined,
      chatShown: q.get('tchat') === '1',
      chatTextScale: q.has('taille') ? Number(q.get('taille')) : undefined,
      subAlert: ((m) => (m === 'coupee' || m === 'absente' || m === 'reconnexion' ? m : undefined) as MockOptions['subAlert'])(q.get('alerte')),
      profiles: ((m) => (['trois', 'long', 'actif-vide'].includes(m ?? '') ? m : undefined) as MockOptions['profiles'])(q.get('profils')),
      channelPrefill: q.get('chaine') === 'oui',
      profileSend: ((m) => (['hors', 'refus', 'reconnexion'].includes(m ?? '') ? m : 'ok') as MockOptions['profileSend'])(q.get('envoi')),
      shortcutRefused: q.get('refusSysteme')?.split(',').filter(Boolean),
      updateMode: ((m) => (['aucune', 'disponible', 'jour', 'hors', 'nouvelle', 'echec', 'installee'].includes(m ?? '') ? m : undefined) as MockOptions['updateMode'])(q.get('maj')),
      importMode: q.get('import') === 'refus' ? 'refus' : q.get('import') === 'annule' ? 'annule' : 'ok',
      pairingError: q.get('ipad') === 'erreur' ? 'Connexion à Twitch nécessaire : connectez-vous d\'abord.' : undefined,
      latencyMs: latency ? Number(latency) : 0,
    });
    // Observation par les tests et l'aperçu : journal des appels et réglages du faux matériel.
    (window as unknown as { __mock: MockApi }).__mock = mock;
    return mock;
  }
  return null;
}
