//! `AppCore` : une méthode par commande de l'interface (voir `ui/src/main/api.ts`).
//!
//! Règles de concurrence : aucun verrou `std` n'est tenu pendant un `await`. Ordre des verrous, toujours de gauche
//! à droite, jamais l'inverse : `switch_lock` (changement, création, copie et suppression de
//! profil, asynchrone) → `sequencer` → `book` →
//! `profile_files` → les autres (réglages du profil, moteur…), et `engine` → `phase`, `countdown_run`.
//! Une retouche d'un réglage du profil (mémoire, moteur, fichier) se fait sous `profile_files` ; le changement de
//! profil remplace tout sous `book` puis `profile_files` : une retouche s'écrit donc toujours dans le dossier du
//! profil auquel elle appartient.
//! Pas d'interblocage avec le fil principal : `save_scene_inner` garde `profile_files` pendant `replace_all` (les
//! raccourcis globaux), qui attend le fil principal ; c'est sans risque parce que les commandes sont `async` (elles
//! ne tournent jamais sur ce fil) et que le rappel d'un raccourci, lui, ne prend que `pending_scene`.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use studio_chat_server::{generate_token, pairing_url, pump, qr_svg, serve_listener, AppState};
use studio_core::bots::BotFilter;
use studio_core::config::Config;
use studio_core::scene::{ItemKind, Scene};
use studio_engine::select::Screen;
use serde::Deserialize;
use studio_core::format::VideoOutput;
use studio_engine::{snapshot, Encoding, EngineError, StreamConfig, StreamEngine};
use studio_twitch::auth::{
    http_client, poll_device_flow, refresh_and_store, start_device_flow, AuthError, DeviceCode,
    PollResult, Token, TokenStore, TWITCH_ID_URL,
};
use studio_twitch::{TwitchApi, TwitchError};
use tokio::task::JoinHandle;

mod profile_book_file;
mod profile_files;
mod profiles;
use profile_book_file::{open_book, BookFile};
use profile_files::{load_profile, LoadedProfile, ProfileFiles};
use crate::chat::{ChatBackend, ChatRuntime};
use crate::dto::{
    validate_scene_list, ChannelDto, ChatPairingDto, DeviceCodeDto, LoginPollDto, LoginState,
    CategoryDto, ChatLayerDto, ChatLayerFullDto, LevelsDto, MicrophonesDto, ProfileDto, ProfileStatusDto, ProfilesDto, VoiceOutputsDto, PauseMuteDto, PreviewWindowDto, SceneDto, ScreensDto, StatsDto, StatusDto, SubAlertDto, ThemeChainDto, ThemeDto, WebcamsDto, MAX_SCENES,
};
use crate::error::CommandError;
use crate::net::lan_address;
use crate::persist::SceneFile;

/// Adresse de diffusion : variante sécurisée `url_template_secure` de l'entrée « Default » de
/// https://ingest.twitch.tv/ingests, sans la clé (elle est transmise à part).
pub const DEFAULT_INGEST_URL: &str = "rtmps://ingest.global-contribute.live-video.net/app";
/// Port par défaut du serveur de tchat de l'iPad.
pub const DEFAULT_CHAT_PORT: u16 = 7878;
/// Intervalle d'interrogation des spectateurs (choix documenté : 30 s, voir DECISIONS.md).
pub const DEFAULT_VIEWER_POLL: Duration = Duration::from_secs(30);

/// Comptes connus pour être des bots, masqués à la demande de l'iPad.
const COMMUNITY_BOTS: &[&str] =
    &["nightbot", "streamelements", "streamlabs", "moobot", "fossabot", "wizebot", "sery_bot"];

/// Horloge injectable.
pub type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// Réglages de l'application (valeurs par défaut de la production).
#[derive(Debug, Clone)]
pub struct AppSettings {
    pub ingest_url: String,
    /// Adresse d'écoute du tchat ; `None` : adresse du poste sur le réseau local.
    pub chat_host: Option<IpAddr>,
    /// Port d'écoute ; 0 laisse le système choisir (tests).
    pub chat_port: u16,
    pub viewer_poll_interval: Duration,
    /// Délai entre deux nouveaux essais d'un envoi de profil resté sans réponse (Twitch injoignable).
    pub profile_retry_interval: Duration,
    /// Un jeton qui expire dans moins que cette durée est renouvelé avant usage.
    pub token_margin: Duration,
    /// Dossiers des thèmes livrés (ressources de l'installateur), par ordre de préférence.
    pub builtin_theme_dirs: Vec<PathBuf>,
    /// Dossiers des transitions livrées (ressources de l'installateur), par ordre de préférence.
    pub builtin_transition_dirs: Vec<PathBuf>,
    /// Dossiers des alertes livrées (ressources de l'installateur) ; l'alerte de sub est le sous-dossier `sub`.
    pub builtin_alert_dirs: Vec<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            ingest_url: DEFAULT_INGEST_URL.to_string(),
            chat_host: None,
            chat_port: DEFAULT_CHAT_PORT,
            viewer_poll_interval: DEFAULT_VIEWER_POLL,
            profile_retry_interval: Duration::from_secs(30),
            token_margin: Duration::from_secs(300),
            builtin_theme_dirs: default_builtin_theme_dirs(),
            builtin_transition_dirs: default_builtin_dirs("transitions"),
            builtin_alert_dirs: default_builtin_dirs("alertes"),
        }
    }
}

/// Comptes à rebours : instant de départ commun aux comptes de la scène à l'antenne (`None` : figés à leur
/// durée entière) et empreinte de cette scène (nom, durées) pour savoir quand repartir.
#[derive(Default)]
struct CountdownRun {
    start: Option<SystemTime>,
    key: Option<(String, Vec<u64>)>,
}

/// Musiques des scènes dont le fichier manque dans le dossier : (scène, fichier).
fn missing_music(scenes: &[Scene], dir: &std::path::Path) -> Vec<(String, String)> {
    scenes
        .iter()
        .flat_map(|s| s.items.iter().filter_map(move |i| if let ItemKind::Music { file } = &i.kind { Some((s.name.clone(), file.clone())) } else { None }))
        .filter(|(_, file)| !dir.join(file).is_file())
        .collect()
}

fn countdown_key(scene: &Scene) -> (String, Vec<u64>) {
    let durations = scene
        .items
        .iter()
        .filter_map(|i| if let ItemKind::Countdown(c) = &i.kind { Some(c.duration.as_secs()) } else { None })
        .collect();
    (scene.name.clone(), durations)
}

/// Thèmes livrés : dossier `themes/` à côté de l'exécutable installé, puis `themes/` du dossier courant (développement).
fn default_builtin_theme_dirs() -> Vec<PathBuf> {
    default_builtin_dirs("themes")
}

/// Dossier de ressources livré à côté de l'exécutable installé, puis du dossier courant (développement).
fn default_builtin_dirs(name: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))) {
        dirs.push(dir);
    }
    dirs.push(PathBuf::from(name));
    dirs
}

/// Dépendances injectées (aucune variable globale).
pub struct AppDeps {
    pub engine: Box<dyn StreamEngine + Send>,
    pub twitch: Arc<dyn TwitchApi>,
    pub chat: Arc<dyn ChatBackend>,
    pub store: Arc<dyn TokenStore>,
    pub config: Config,
    pub scenes_path: PathBuf,
    /// Serveur d'authentification (production : `TWITCH_ID_URL`).
    pub auth_url: String,
    pub clock: Clock,
    pub settings: AppSettings,
    /// Téléchargeur des jaquettes de catégories (production : HTTP, délai de 5 s) ; les tests en donnent un faux.
    pub image_fetcher: Option<Arc<dyn crate::chat_images::ImageFetcher>>,
    /// Enregistreur des raccourcis clavier globaux des scènes (production : le plugin de l'enveloppe Tauri) ; sans lui, aucun.
    pub global_shortcuts: Option<Arc<dyn crate::global_shortcuts::GlobalShortcuts>>,
}

impl AppDeps {
    /// Dépendances avec l'horloge système, les réglages et le serveur d'authentification de production.
    pub fn new(
        engine: Box<dyn StreamEngine + Send>,
        twitch: Arc<dyn TwitchApi>,
        chat: Arc<dyn ChatBackend>,
        store: Arc<dyn TokenStore>,
        config: Config,
        scenes_path: PathBuf,
    ) -> Self {
        Self {
            engine,
            twitch,
            chat,
            store,
            config,
            scenes_path,
            auth_url: TWITCH_ID_URL.to_string(),
            clock: Arc::new(SystemTime::now),
            settings: AppSettings::default(),
            image_fetcher: None,
            global_shortcuts: None,
        }
    }
}

/// Met le dossier des raccourcis à jour ; un échec est écrit au journal, il n'empêche jamais d'enregistrer une scène.
/// Identifiant réservé des commandes `scene_shortcut` et `set_scene_icon` pour la touche du tchat.
pub const CHAT_SHORTCUT_ID: &str = "tchat";

fn sync_shortcuts(shortcuts: &crate::shortcuts::Shortcuts, scenes: &[Scene]) {
    if let Err(e) = shortcuts.sync(scenes) {
        studio_engine::diag::warn(&format!("raccourcis : dossier non mis à jour ({e})"));
    }
}

/// Remplace les raccourcis globaux enregistrés par ceux des scènes (aucun pendant une saisie : `suspended`). Rend les
/// scènes dont la combinaison est refusée par le système : une ligne au journal, rien n'est bloqué.
fn register_global(
    registrar: &Option<Arc<dyn crate::global_shortcuts::GlobalShortcuts>>,
    scenes: &[Scene],
    suspended: bool,
) -> Vec<String> {
    let Some(registrar) = registrar else { return Vec::new() };
    let entries = if suspended { Vec::new() } else { studio_core::shortcut::registrations(scenes) };
    let refused = registrar.replace_all(&entries);
    for id in &refused {
        studio_engine::diag::warn(&format!("raccourcis : combinaison de la scène « {id} » refusée par le système (déjà prise ?)"));
    }
    refused
}

/// État des raccourcis globaux : suspendus pendant la saisie d'un raccourci, et scènes refusées par le système.
struct GlobalState {
    suspended: bool,
    refused: Vec<String>,
}

/// Refuse (avant de convertir la scène) un raccourci que l'interface n'aurait pas dû envoyer.
fn check_shortcut(shortcut: Option<&str>) -> Result<(), CommandError> {
    match shortcut.map(studio_core::shortcut::normalize) {
        Some(Err(refusal)) => Err(CommandError::new("raccourci_invalide", refusal.message())),
        _ => Ok(()),
    }
}

struct SceneBook {
    scenes: Vec<Scene>,
    current: Option<String>,
    warning: Option<String>,
}

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    /// Tentative de démarrage numéro `id` ; `cancelled` vaut vrai si `stop_stream` a été appelé
    /// pendant l'attente : la tentative s'arrête alors sans toucher au moteur.
    Starting { id: u64, cancelled: bool },
    Live(SystemTime),
}

impl PartialEq for Phase {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Phase::Idle, Phase::Idle) => true,
            (Phase::Starting { id: a, .. }, Phase::Starting { id: b, .. }) => a == b,
            (Phase::Live(a), Phase::Live(b)) => a == b,
            _ => false,
        }
    }
}

struct PendingLogin {
    device: DeviceCode,
    deadline: SystemTime,
    next_poll_at: SystemTime,
    interval: Duration,
    polling: bool,
}

enum Settled {
    Granted(Token),
    Reply(Result<LoginPollDto, CommandError>),
}

enum SessionError {
    NotLoggedIn,
    Failed(CommandError),
}

pub struct AppCore {
    engine: Mutex<Box<dyn StreamEngine + Send>>,
    book: Mutex<SceneBook>,
    /// Avertissements du démarrage (profils.json mis de côté, repli à la racine) : affichés toute la séance, à la
    /// différence de celui des scènes (`SceneBook::warning`), effacé au premier enregistrement ou changement de profil.
    startup_warning: Option<String>,
    /// Dossier de données : les fichiers communs à tous les profils.
    data_dir: PathBuf,
    /// Fichiers du profil actif (`profils/<id>/` ; la racine si les dossiers n'ont pas pu être préparés).
    profile_files: Mutex<ProfileFiles>,
    /// Les changements de profil se suivent un à un.
    switch_lock: tokio::sync::Mutex<()>,
    /// Dossier des raccourcis de scènes (glisser vers le Stream Deck), à côté des scènes.
    shortcuts: crate::shortcuts::Shortcuts,
    /// Raccourcis clavier globaux des scènes : enregistreur du système (absent : aucun) et son état.
    global_shortcuts: Option<Arc<dyn crate::global_shortcuts::GlobalShortcuts>>,
    global_state: Mutex<GlobalState>,
    /// Réglages audio (micro choisi), communs à tous les profils.
    audio_path: PathBuf,
    /// Réglages d'image de la webcam par caméra (du profil actif).
    webcam_images: Mutex<std::collections::BTreeMap<String, studio_core::webcam_image::WebcamImage>>,
    /// Réglages de la sortie vidéo (`sortie.json`, absent quand tout est au défaut) : format, encodage et écran capté courants.
    format_path: PathBuf,
    output_format: Mutex<studio_core::format::OutputFormat>,
    encoding: Mutex<Encoding>,
    video: Mutex<VideoOutput>,
    screen_pref: Mutex<Option<Screen>>,
    /// Dossier des musiques de l'utilisateur (`musiques`, à côté des scènes).
    music_dir: PathBuf,
    mic_pref: Mutex<Option<String>>,
    voice_pref: Mutex<Option<String>>,
    /// Profils de stream Twitch (`profils.json`), état du dernier envoi, file des envois et jaquettes.
    profiles: Mutex<studio_core::profiles::ProfileBook>,
    profiles_path: PathBuf,
    /// Vrai si `profils.json`, illisible, n'a pas pu être mis de côté : il n'est pas réécrit pendant la séance.
    profiles_protected: bool,
    profile_status: Mutex<profiles::ProfileState>,
    push_lock: tokio::sync::Mutex<()>,
    profile_wake: Arc<tokio::sync::Notify>,
    box_art: crate::boxart::BoxArtCache,
    /// Fichier et dernière géométrie connue de la fenêtre d'aperçu natif.
    window_path: PathBuf,
    window_geometry: Mutex<Option<PreviewWindowDto>>,
    /// Thèmes d'écrans d'attente trouvés au lancement.
    themes: Mutex<Vec<studio_core::theme::Theme>>,
    /// Dossier des thèmes de l'utilisateur (`themes`, à côté des scènes) : là où l'import écrit.
    user_themes_dir: PathBuf,
    /// Dossiers des thèmes livrés (rechargement du catalogue après un import).
    builtin_theme_dirs: Vec<PathBuf>,
    /// Transitions livrées, lues au démarrage ; la séquence du volet en cours (un seul à la fois).
    transitions: Vec<studio_core::transition::TransitionDef>,
    sequencer: Mutex<studio_core::transition::Sequencer>,
    /// Glissement en cours (positions des éléments Écran et Webcam, voir `studio_core::slide`).
    slide: Mutex<studio_core::slide::Slide>,
    /// Alerte de sub : manifeste lu au démarrage (absent : pas d'alerte), séquence avec file d'attente, interrupteur
    /// enregistré (`alertes.json` du profil actif), dossier et alternance des deux images du pseudo, image prête pour la pose.
    alert: Option<studio_core::alert::AlertDef>,
    alert_seq: Mutex<studio_core::alert::Sequencer>,
    alert_dir: PathBuf,
    alert_next_b: std::sync::atomic::AtomicBool,
    alert_name: Mutex<Option<PathBuf>>,
    /// Option « Couper le micro en Pause » et fichier qui la garde.
    pause_mute: std::sync::atomic::AtomicBool,
    pause_path: PathBuf,
    /// Enchaînement du thème Faisceau (`enchainement.json` du profil actif).
    theme_chain: Mutex<studio_core::shader::Chain>,
    /// Vrai quand c'est la Pause qui a coupé le micro (donc c'est elle qui le rétablit en la quittant).
    muted_by_pause: std::sync::atomic::AtomicBool,
    /// Vrai tant que le son du jeu est coupé par la scène à l'antenne (et non par l'utilisateur).
    game_muted_by_scene: std::sync::atomic::AtomicBool,
    /// État d'exécution des comptes à rebours (jamais enregistré).
    countdown_run: Mutex<CountdownRun>,
    /// Aperçu natif sorti dans sa propre fenêtre (état lu par l'interface dans `get_status`).
    preview_detached: std::sync::atomic::AtomicBool,
    webcam_pref: Mutex<Option<String>>,
    twitch: Arc<dyn TwitchApi>,
    chat_backend: Arc<dyn ChatBackend>,
    store: Arc<dyn TokenStore>,
    config: Mutex<Config>,
    auth_url: String,
    http: Option<reqwest::Client>,
    clock: Clock,
    settings: AppSettings,
    phase: Mutex<Phase>,
    attempts: AtomicU64,
    viewers: Mutex<Option<u32>>,
    user_id: Mutex<Option<String>>,
    login: Mutex<Option<PendingLogin>>,
    chat_state: AppState,
    chat_runtime: tokio::sync::Mutex<Option<ChatRuntime>>,
    pairing: Mutex<Option<ChatPairingDto>>,
    /// Tchat à l'antenne : état enregistré (`tchat.json`), calque d'images et réveil de la minuterie de rendu.
    chat_layer: Mutex<ChatLayerDto>,
    /// Taille du texte du tchat (pour cent), enregistrée dans `tchat.json` avec la boîte.
    chat_text_scale: Mutex<u32>,
    overlay: Arc<crate::chat_overlay::ChatOverlay>,
    overlay_wake: Arc<tokio::sync::Notify>,
    /// Détection du jeu par la charge du direct (voir `chat_load`).
    load: Mutex<(crate::chat_load::LoadSampler, crate::chat_load::GameDetector)>,
}

/// Un thème pour l'interface : une affiche `data:` par boucle, quand elle existe et que l'interface sait l'afficher.
fn theme_dto(t: &studio_core::theme::Theme) -> ThemeDto {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD;
    ThemeDto {
        id: t.id.clone(),
        name: t.name.clone(),
        posters: t
            .clips
            .iter()
            .filter_map(|(k, c)| {
                let poster = c.poster.as_ref()?;
                let ext = poster.extension()?.to_string_lossy().to_ascii_lowercase();
                let mime = match ext.as_str() {
                    "png" => "image/png",
                    "jpg" | "jpeg" => "image/jpeg",
                    _ => return None,
                };
                if std::fs::metadata(poster).ok()?.len() > 2 * 1024 * 1024 {
                    return None;
                }
                let bytes = std::fs::read(poster).ok()?;
                Some((k.clone(), format!("data:{mime};base64,{}", b64.encode(bytes))))
            })
            .collect(),
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Remplace la clé de diffusion par `***` dans un message (défense en profondeur) et le tronque.
fn scrub(msg: &str, secret: Option<&str>) -> String {
    let mut out = msg.to_string();
    if let Some(s) = secret {
        if !s.is_empty() {
            out = out.replace(s, "***");
        }
    }
    out.chars().take(300).collect()
}

/// Choix de caméra enregistré (`{"name": "..."}`) ; tout fichier absent ou illisible vaut « automatique ».
fn read_webcam_choice(path: &std::path::Path) -> Option<String> {
    read_saved_name(path, "name")
}

/// Format de la sortie vidéo enregistré (`sortie.json`) ; absent ou illisible : 16/9, sans erreur.
fn read_output_format(path: &std::path::Path) -> studio_core::format::OutputFormat {
    read_saved_name(path, "format").and_then(|id| studio_core::format::OutputFormat::from_id(&id)).unwrap_or_default()
}

/// Réglages de la sortie vidéo enregistrés (`sortie.json`) ; absents, illisibles ou hors bornes : ceux d'origine.
fn read_video_output(path: &std::path::Path) -> VideoOutput {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| VideoOutput::deserialize(v.get("video")?).ok())
        .filter(|v| v.is_valid())
        .unwrap_or_default()
}

/// Encodage enregistré (`sortie.json`) ; absent, illisible ou inconnu : Qualité.
fn read_encoding(path: &std::path::Path) -> Encoding {
    read_saved_name(path, "encodage").and_then(|id| Encoding::from_id(&id)).unwrap_or_default()
}

/// Écran capté enregistré (`sortie.json`) ; absent ou illisible : écran principal.
fn read_screen(path: &std::path::Path) -> Option<Screen> {
    Some(Screen { id: read_saved_name(path, "ecran")?, name: read_saved_name(path, "ecranNom")? })
}

/// Clé d'une caméra dans `image-webcam.json` : son nom, ou la chaîne vide pour le choix automatique.
fn camera_key(name: &Option<String>) -> String {
    name.clone().unwrap_or_default()
}

/// Réglages d'image enregistrés par caméra ; fichier absent ou illisible, entrée invalide : neutre, sans erreur.
fn read_webcam_images(path: &std::path::Path) -> std::collections::BTreeMap<String, studio_core::webcam_image::WebcamImage> {
    let mut out = std::collections::BTreeMap::new();
    let Some(v) = std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return out };
    let Some(cams) = v.get("cameras").and_then(serde_json::Value::as_object) else { return out };
    for (key, e) in cams {
        let get = |k: &str| e.get(k).and_then(serde_json::Value::as_i64);
        let (Some(b), Some(c), Some(w)) = (get("brightness"), get("contrast"), get("warmth")) else { continue };
        // Les fichiers d'avant la teinte n'ont pas cette clé : neutre.
        let t = get("tint").unwrap_or(0);
        let clamp = |x: i64| x.clamp(-100, 100) as i32;
        let img = studio_core::webcam_image::WebcamImage { brightness: clamp(b), contrast: clamp(c), warmth: clamp(w), tint: clamp(t) };
        if !img.is_neutral() {
            out.insert(key.clone(), img);
        }
    }
    out
}

/// Nom enregistré sous `key` dans un petit fichier JSON ; absent, illisible ou démesuré : `None`.
fn read_saved_name(path: &std::path::Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    v.get(key)?.as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= 200).map(str::to_string)
}

/// Contenu de `audio.json` : un objet JSON (vide si le fichier est absent, illisible ou n'est pas un objet).
fn read_audio_map(path: &std::path::Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| if let serde_json::Value::Object(m) = v { Some(m) } else { None })
        .unwrap_or_default()
}

/// Modifie une clé de `audio.json` sans toucher aux autres ; le fichier est supprimé quand il devient vide.
fn update_audio_json(path: &std::path::Path, change: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>)) -> std::io::Result<()> {
    let mut map = read_audio_map(path);
    change(&mut map);
    if map.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    std::fs::write(path, serde_json::Value::Object(map).to_string())
}

/// Volume (0 à 1) et coupure de la musique enregistrés ; défauts : 100 %, non coupée. Une valeur hors bornes
/// ou d'un autre type est ignorée.
fn read_music_prefs(path: &std::path::Path) -> (f32, bool) {
    let map = read_audio_map(path);
    let volume = map
        .get("musicVolume")
        .and_then(serde_json::Value::as_f64)
        .filter(|v| (0.0..=1.0).contains(v))
        .map_or(1.0, |v| v as f32);
    let muted = map.get("musicMuted").and_then(serde_json::Value::as_bool).unwrap_or(false);
    (volume, muted)
}

/// Volume (0 à 1) et coupure du vocal enregistrés ; défauts : 100 %, non coupé. Valeur hors bornes ou mal typée ignorée.
fn read_voice_prefs(path: &std::path::Path) -> (f32, bool) {
    let map = read_audio_map(path);
    let volume = map
        .get("voiceVolume")
        .and_then(serde_json::Value::as_f64)
        .filter(|v| (0.0..=1.0).contains(v))
        .map_or(1.0, |v| v as f32);
    let muted = map.get("voiceMuted").and_then(serde_json::Value::as_bool).unwrap_or(false);
    (volume, muted)
}

fn engine_error(e: &EngineError, secret: Option<&str>) -> CommandError {
    match e {
        EngineError::WebcamMissing => CommandError::webcam_absente(),
        EngineError::AlreadyStreaming => CommandError::new("deja_en_cours", "La diffusion est déjà en cours."),
        EngineError::InvalidConfig(m) => CommandError::new(
            "moteur",
            format!("Configuration de diffusion invalide : {}", scrub(m, secret)),
        ),
        EngineError::Backend(m) => CommandError::new(
            "moteur",
            format!("Le moteur de diffusion a signalé une erreur : {}", scrub(m, secret)),
        ),
    }
}

fn twitch_error(e: &TwitchError) -> CommandError {
    match e {
        TwitchError::Unauthorized => CommandError::new(
            "non_connecte",
            "Twitch a refusé le jeton : reconnectez-vous.",
        ),
        TwitchError::RateLimited { retry_after_secs } => CommandError::new(
            "limite_twitch",
            format!("Twitch limite les requêtes : réessayez dans {retry_after_secs} s."),
        ),
        // Le corps de la réponse n'est jamais montré.
        TwitchError::Other(_) => {
            CommandError::new("twitch", "Twitch a renvoyé une erreur : réessayez dans un instant.")
        }
    }
}

fn auth_error(e: &AuthError) -> CommandError {
    match e {
        AuthError::Network(_) => CommandError::reseau(),
        AuthError::Store(_) | AuthError::StoreAfterRefresh(_) => CommandError::new(
            "coffre",
            "Impossible d'enregistrer la connexion dans le coffre du système.",
        ),
        AuthError::RefreshRejected | AuthError::NoStoredToken => CommandError::non_connecte(),
        AuthError::Denied => CommandError::new("connexion_refusee", "Autorisation refusée sur Twitch."),
        AuthError::Expired => {
            CommandError::new("connexion_expiree", "Le code de connexion a expiré : recommencez.")
        }
        AuthError::ClientRejected => CommandError::new(
            "client_refuse",
            "Identifiant client refusé par Twitch : vérifiez-le et que l'application est de type Public.",
        ),
        AuthError::BadResponse(_) => {
            CommandError::new("twitch", "Twitch a répondu de façon inattendue : réessayez dans un instant.")
        }
    }
}

/// Remet la phase à `Idle` si le démarrage est abandonné (erreur ou annulation de la commande),
/// mais seulement si la phase est encore cette tentative : jamais une diffusion en cours d'une autre.
struct StartGuard<'a> {
    phase: &'a Mutex<Phase>,
    id: u64,
    committed: bool,
}

impl Drop for StartGuard<'_> {
    fn drop(&mut self) {
        if !self.committed {
            let mut p = lock(self.phase);
            if matches!(*p, Phase::Starting { id, .. } if id == self.id) {
                *p = Phase::Idle;
            }
        }
    }
}

/// Remet `polling` à faux si l'interrogation est abandonnée avant d'avoir répondu.
struct PollGuard<'a> {
    login: &'a Mutex<Option<PendingLogin>>,
    armed: bool,
}

impl Drop for PollGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            if let Some(p) = lock(self.login).as_mut() {
                p.polling = false;
            }
        }
    }
}

/// Délai du compte à rebours de la scène Démarrage par défaut.

impl AppCore {
    pub fn new(mut deps: AppDeps) -> Self {
        // Dossier de données : les fichiers communs ; ceux du profil actif sont dans `profils/<id>/`.
        let data_dir = deps.scenes_path.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
        let profiles_path = data_dir.join("profils.json");
        let (mut profile_book, book_file) = open_book(&profiles_path, |from, to| std::fs::rename(from, to));
        let loaded_book = profile_book.clone();
        let save_book = |book: &studio_core::profiles::ProfileBook| {
            if book_file == BookFile::Protected {
                studio_engine::diag::warn("profils : profils.json illisible, rien n'est enregistré");
            } else if let Err(e) = book.save(&profiles_path) {
                studio_engine::diag::warn(&format!("profils : enregistrement impossible ({e})"));
            }
        };
        // Des profils écartés à la lecture : le fichier est de côté, le livre des profils lisibles est réécrit.
        let rewrite = book_file == BookFile::PartlySetAside;
        let mut folders_warning = None;
        let files = match studio_core::profile_dirs::ensure_profile_dirs(&data_dir, &mut profile_book) {
            Ok(changed) => {
                if changed || rewrite {
                    save_book(&profile_book);
                }
                // Au retour, il y a toujours un profil actif.
                let id = profile_book.active.clone().unwrap_or_default();
                ProfileFiles::new(studio_core::profile_dirs::profile_dir(&data_dir, &id))
            }
            Err(e) => {
                studio_engine::diag::warn(&format!("profils : dossiers non préparés ({e})"));
                // Le livre a pu changer avant l'échec : il est alors enregistré quand même.
                if profile_book != loaded_book || rewrite {
                    save_book(&profile_book);
                }
                folders_warning = Some("Les profils n'ont pas pu être préparés : réglages lus et enregistrés à la racine pour cette séance.");
                ProfileFiles::new(data_dir.clone())
            }
        };
        let audio_path = deps.scenes_path.with_file_name("audio.json");
        let format_path = deps.scenes_path.with_file_name("sortie.json");
        let output_format = read_output_format(&format_path);
        let encoding = read_encoding(&format_path);
        let video = read_video_output(&format_path);
        let screen_pref = read_screen(&format_path);
        let mic_pref = read_saved_name(&audio_path, "microphone");
        let voice_pref = read_saved_name(&audio_path, "voiceOutput");
        let window_path = deps.scenes_path.with_file_name("preview_window.json");
        let window_geometry = std::fs::read_to_string(&window_path)
            .ok()
            .and_then(|t| serde_json::from_str::<PreviewWindowDto>(&t).ok())
            .filter(PreviewWindowDto::is_sane);
        let pause_path = deps.scenes_path.with_file_name("pause.json");
        let pause_mute = std::fs::read_to_string(&pause_path)
            .ok()
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .and_then(|v| v.get("muteInPause").and_then(serde_json::Value::as_bool))
            .unwrap_or(false);
        let mut transition_log = Vec::new();
        let transitions = studio_core::transition::with_builtin(studio_core::transition::load_catalog(&deps.settings.builtin_transition_dirs, &mut transition_log));
        for line in &transition_log {
            studio_engine::diag::warn(line);
        }
        studio_engine::diag::info(&format!("transitions : {} trouvée(s) ({})", transitions.len(), transitions.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ")));
        // Alerte de sub : la première trouvée dans les dossiers livrés ; invalide ou absente, il n'y a pas d'alerte.
        let alert = deps.settings.builtin_alert_dirs.iter().find_map(|root| match studio_core::alert::load_alert(&root.join("sub")) {
            Ok(a) => Some(a),
            Err(why) => {
                studio_engine::diag::warn(&format!("alerte de sub ignorée ({}) : {why}", root.join("sub").display()));
                None
            }
        });
        studio_engine::diag::info(&format!("alerte de sub : {}", if alert.is_some() { "trouvée" } else { "absente" }));
        let alert_dir = deps.scenes_path.with_file_name("cache").join("alerte");
        // Thèmes : livrés puis ceux de l'utilisateur (ils prévalent) ; un thème invalide est ignoré avec une ligne de journal.
        let user_themes = deps.scenes_path.with_file_name("themes");
        let mut theme_log = Vec::new();
        let themes = studio_core::theme::load_catalog(&deps.settings.builtin_theme_dirs, Some(&user_themes), &mut theme_log);
        for line in &theme_log {
            studio_engine::diag::warn(line);
        }
        studio_engine::diag::info(&format!(
            "thèmes : {} trouvé(s) ({})",
            themes.len(),
            themes.iter().map(|t| t.id.as_str()).collect::<Vec<_>>().join(", ")
        ));
        let overlay_cache: Arc<dyn crate::chat_images::ImageFetcher> = match crate::chat_images::HttpFetcher::new(Duration::from_secs(5)) {
            Ok(f) => Arc::new(f),
            Err(_) => Arc::new(crate::chat_images::NoFetcher),
        };
        let overlay_cache = Arc::new(crate::chat_images::ImageCache::new(
            overlay_cache,
            {
                let catalog = studio_twitch::ImageCatalog::default();
                Arc::new(move |id: &str| catalog.emote_url(id))
            },
        ));
        let overlay_dir = deps.scenes_path.with_file_name("cache").join("tchat");
        let gif_fetcher: Arc<dyn crate::chat_images::ImageFetcher> = match crate::chat_images::HttpFetcher::new(Duration::from_secs(5)) {
            Ok(f) => Arc::new(f),
            Err(_) => Arc::new(crate::chat_images::NoFetcher),
        };
        let gifs = {
            let catalog = studio_twitch::ImageCatalog::default();
            crate::chat_gifs::GifCache::new(gif_fetcher, Arc::new(move |id: &str| catalog.emote_animated_url(id)), overlay_dir.join("gif"))
        };
        let music_dir = deps.scenes_path.with_file_name("musiques");
        let LoadedProfile { scenes, warning, webcam_pref, webcam_images, chat_layer, chat_text_scale, alert_enabled, theme_chain } =
            load_profile(&files, output_format.size(), &music_dir);
        let book_warning = match book_file {
            BookFile::SetAside => Some("Le fichier des profils était illisible : il a été mis de côté et un profil « Mon profil » a été créé."),
            BookFile::PartlySetAside => Some("Le fichier des profils contenait des profils illisibles : il a été mis de côté."),
            BookFile::Usable | BookFile::Protected => None,
        };
        let startup_notes: Vec<&str> = book_warning.into_iter().chain(folders_warning).collect();
        let startup_warning = (!startup_notes.is_empty()).then(|| startup_notes.join(" "));
        let overlay = Arc::new(crate::chat_overlay::ChatOverlay::new(overlay_cache, overlay_dir, output_format.size()).with_gifs(Arc::new(gifs)));
        overlay.set_layer(chat_layer.shown, chat_layer.rect());
        overlay.set_text_scale(chat_text_scale);
        let mut engine = deps.engine;
        // Le format enregistré est donné au moteur avant la première scène (16/9 : rien à faire).
        if output_format != studio_core::format::OutputFormat::default() {
            if let Err(e) = engine.set_output_format(output_format) {
                studio_engine::diag::warn(&format!("format de sortie {} refusé par le moteur : {e}", output_format.id()));
            }
        }
        if video != VideoOutput::default() {
            if let Err(e) = engine.set_video_output(video) {
                studio_engine::diag::warn(&format!("sortie vidéo refusée par le moteur : {e}"));
            }
        }
        engine.set_chat_layer(chat_layer.shown, chat_layer.rect());
        if let Some(a) = &alert {
            // Avant la première scène : les éléments de l'alerte se placent à la construction.
            engine.set_alert_layout(a.grid, a.rect);
        }
        engine.set_theme_catalog(themes.clone());
        // Avant la première scène : les fonds shader du thème Faisceau naissent avec l'enchaînement choisi.
        engine.set_theme_chain(theme_chain);
        engine.set_music_dir(music_dir.clone());
        // Images des textes de l'antenne : deux fichiers PNG alternés par calque, à côté de ceux du tchat.
        engine.set_text_dir(deps.scenes_path.with_file_name("cache").join("textes"));
        let art_fetcher: Arc<dyn crate::chat_images::ImageFetcher> = deps.image_fetcher.take().unwrap_or_else(|| {
            match crate::chat_images::HttpFetcher::new(Duration::from_secs(5)) {
                Ok(f) => Arc::new(f),
                Err(_) => Arc::new(crate::chat_images::NoFetcher),
            }
        });
        let (music_volume, music_muted) = read_music_prefs(&audio_path);
        engine.set_volume(studio_engine::AudioChannel::Music, music_volume);
        engine.set_muted(studio_engine::AudioChannel::Music, music_muted);
        let (voice_volume, voice_muted) = read_voice_prefs(&audio_path);
        engine.set_volume(studio_engine::AudioChannel::Voice, voice_volume);
        engine.set_muted(studio_engine::AudioChannel::Voice, voice_muted);
        let shortcuts = crate::shortcuts::Shortcuts::new(deps.scenes_path.with_file_name("raccourcis"));
        sync_shortcuts(&shortcuts, &scenes);
        let global_shortcuts = deps.global_shortcuts.take();
        let refused = register_global(&global_shortcuts, &scenes, false);
        // Le compte à rebours par défaut vise « maintenant + 5 minutes » à chaque lancement (la cible enregistrée
        // d'une session passée est périmée).
        let filter = Arc::new(Mutex::new(BotFilter::new(
            COMMUNITY_BOTS.iter().map(|s| s.to_string()).collect(),
            vec![],
        )));
        let chat_state = AppState::new(deps.twitch.clone(), filter);
        Self {
            engine: Mutex::new(engine),
            book: Mutex::new(SceneBook { scenes, current: None, warning }),
            startup_warning,
            data_dir,
            profile_files: Mutex::new(files),
            switch_lock: tokio::sync::Mutex::new(()),
            shortcuts,
            global_shortcuts,
            global_state: Mutex::new(GlobalState { suspended: false, refused }),
            audio_path,
            webcam_images: Mutex::new(webcam_images),
            format_path,
            output_format: Mutex::new(output_format),
            encoding: Mutex::new(encoding),
            video: Mutex::new(video),
            screen_pref: Mutex::new(screen_pref),
            music_dir,
            mic_pref: Mutex::new(mic_pref),
            voice_pref: Mutex::new(voice_pref),
            profiles: Mutex::new(profile_book),
            profiles_path,
            profiles_protected: book_file == BookFile::Protected,
            profile_status: Mutex::new(profiles::ProfileState::Idle),
            push_lock: tokio::sync::Mutex::new(()),
            profile_wake: Arc::new(tokio::sync::Notify::new()),
            box_art: crate::boxart::BoxArtCache::new(art_fetcher),
            window_path,
            window_geometry: Mutex::new(window_geometry),
            themes: Mutex::new(themes),
            user_themes_dir: user_themes,
            builtin_theme_dirs: deps.settings.builtin_theme_dirs.clone(),
            transitions,
            sequencer: Mutex::new(studio_core::transition::Sequencer::default()),
            slide: Mutex::new(studio_core::slide::Slide::default()),
            alert,
            alert_seq: Mutex::new({
                let mut seq = studio_core::alert::Sequencer::default();
                seq.set_enabled(alert_enabled);
                seq
            }),
            alert_dir,
            alert_next_b: std::sync::atomic::AtomicBool::new(false),
            alert_name: Mutex::new(None),
            pause_mute: std::sync::atomic::AtomicBool::new(pause_mute),
            pause_path,
            theme_chain: Mutex::new(theme_chain),
            muted_by_pause: std::sync::atomic::AtomicBool::new(false),
            game_muted_by_scene: std::sync::atomic::AtomicBool::new(false),
            countdown_run: Mutex::new(CountdownRun::default()),
            preview_detached: std::sync::atomic::AtomicBool::new(false),
            webcam_pref: Mutex::new(webcam_pref),
            twitch: deps.twitch,
            chat_backend: deps.chat,
            store: deps.store,
            config: Mutex::new(deps.config),
            auth_url: deps.auth_url,
            http: http_client().ok(),
            clock: deps.clock,
            settings: deps.settings,
            phase: Mutex::new(Phase::Idle),
            attempts: AtomicU64::new(0),
            viewers: Mutex::new(None),
            user_id: Mutex::new(None),
            login: Mutex::new(None),
            chat_state,
            chat_runtime: tokio::sync::Mutex::new(None),
            pairing: Mutex::new(None),
            chat_layer: Mutex::new(chat_layer),
            chat_text_scale: Mutex::new(chat_text_scale),
            overlay,
            overlay_wake: Arc::new(tokio::sync::Notify::new()),
            load: Mutex::new((crate::chat_load::LoadSampler::new(), crate::chat_load::GameDetector::new())),
        }
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    fn now(&self) -> SystemTime {
        (self.clock)()
    }

    // -----------------------------------------------------------------------------------------
    // Scènes

    /// Commande `list_scenes`.
    pub fn list_scenes(&self) -> Vec<SceneDto> {
        lock(&self.book).scenes.iter().map(SceneDto::from).collect()
    }

    /// Commande `list_scenes` : les scènes avec le style de leurs textes (tableau `styles`, facultatif).
    pub fn list_scenes_styled(&self) -> Vec<crate::dto_style::StyledSceneDto> {
        lock(&self.book).scenes.iter().map(crate::dto_style::StyledSceneDto::from).collect()
    }

    /// Commande `render_text` : l'image d'un calque Texte ou Compte à rebours pour la vue Plan, dessinée comme à
    /// l'antenne (voir `text_preview`).
    pub fn render_text(&self, req: crate::text_preview::TextPreviewRequest) -> Result<crate::text_preview::TextPreviewDto, CommandError> {
        let canvas = lock(&self.output_format).size();
        let themes = lock(&self.themes).clone();
        crate::text_preview::render_preview(&req, canvas, &themes)
    }

    /// Commande `list_fonts` : polices proposées (celles du système et Archivo).
    pub fn list_fonts(&self) -> Vec<String> {
        crate::text_preview::font_list()
    }

    /// Nom de la scène qui porte cet identifiant (l'adresse d'un raccourci), s'il existe.
    pub fn scene_name_for_id(&self, id: &str) -> Option<String> {
        lock(&self.book).scenes.iter().find(|s| s.id == id).map(|s| s.name.clone())
    }

    /// Commande `scene_shortcut { id }` : met le dossier à jour et rend le chemin du raccourci de la scène
    /// (le fichier que l'interface fait glisser).
    pub fn scene_shortcut(&self, id: &str) -> Result<PathBuf, CommandError> {
        // Identifiant réservé : la touche du tchat (`Tchat.url`), commune à toutes les scènes.
        if id == CHAT_SHORTCUT_ID {
            return self
                .shortcuts
                .chat_shortcut()
                .map_err(|e| CommandError::new("raccourcis", format!("Le dossier des raccourcis n'est pas accessible : {e}")));
        }
        let scenes = lock(&self.book).scenes.clone();
        if !scenes.iter().any(|s| s.id == id) {
            return Err(CommandError::new("scene_inconnue", "Cette scène n'existe pas."));
        }
        let paths = self
            .shortcuts
            .sync(&scenes)
            .map_err(|e| CommandError::new("raccourcis", format!("Le dossier des raccourcis n'est pas accessible : {e}")))?;
        paths.get(id).cloned().ok_or_else(|| CommandError::new("scene_inconnue", "Cette scène n'existe pas."))
    }

    /// Commande `set_scene_icon { id, png }` : l'icône du raccourci d'une scène (sa vignette en PNG, base64).
    pub fn set_scene_icon(&self, id: &str, png_base64: &str) -> Result<(), CommandError> {
        use base64::Engine as _;
        if id != CHAT_SHORTCUT_ID && self.scene_name_for_id(id).is_none() {
            return Err(CommandError::new("scene_inconnue", "Cette scène n'existe pas."));
        }
        let png = base64::engine::general_purpose::STANDARD
            .decode(png_base64.trim())
            .map_err(|_| CommandError::new("icone", "L'image de la vignette est illisible."))?;
        let saved = if id == CHAT_SHORTCUT_ID { self.shortcuts.set_chat_icon_png(&png) } else { self.shortcuts.set_icon_png(id, &png) };
        saved.map_err(|e| CommandError::new("icone", e))
    }

    /// Commande `get_scene_shortcut_refusals` : les scènes dont le raccourci est refusé par le système (déjà pris par une
    /// autre application). La combinaison reste enregistrée avec la scène.
    pub fn shortcut_refusals(&self) -> Vec<String> {
        lock(&self.global_state).refused.clone()
    }

    /// Commande `set_scene_shortcuts_suspended` : suspend les raccourcis globaux (saisie d'un raccourci dans l'interface,
    /// pour qu'une combinaison déjà prise ne change pas de scène) ou les rétablit. Sans effet si l'état ne change pas.
    pub fn set_shortcuts_suspended(&self, suspended: bool) {
        let scenes = lock(&self.book).scenes.clone();
        let mut state = lock(&self.global_state);
        if state.suspended == suspended {
            return;
        }
        state.suspended = suspended;
        state.refused = register_global(&self.global_shortcuts, &scenes, suspended);
    }

    /// Met les raccourcis globaux à jour après un changement de la liste des scènes.
    fn sync_global_shortcuts(&self, scenes: &[Scene]) {
        let mut state = lock(&self.global_state);
        state.refused = register_global(&self.global_shortcuts, scenes, state.suspended);
    }

    /// Commande `open_shortcuts_folder` : le dossier des raccourcis, créé et à jour (l'enveloppe l'ouvre).
    pub fn shortcuts_folder(&self) -> Result<PathBuf, CommandError> {
        let scenes = lock(&self.book).scenes.clone();
        self.shortcuts
            .sync(&scenes)
            .map_err(|e| CommandError::new("raccourcis", format!("Le dossier des raccourcis n'est pas accessible : {e}")))?;
        Ok(self.shortcuts.dir().to_path_buf())
    }

    /// Commande `apply_scene { name }`. En cas d'échec la scène à l'antenne ne change pas. Si la scène d'arrivée
    /// a une transition connue et qu'une scène est déjà à l'antenne, le volet démarre et la scène change à la
    /// coupe (`tick_transitions`) ; sinon la scène change aussitôt.
    pub fn apply_scene(&self, name: &str) -> Result<(), CommandError> {
        let scene = lock(&self.book).scenes.iter().find(|s| s.name == name).cloned().ok_or_else(|| CommandError::new("scene_inconnue", "Cette scène n'existe pas."))?;
        let current = lock(&self.book).current.clone();
        let def = scene.transition.as_ref().and_then(|id| self.transitions.iter().find(|t| &t.id == id)).cloned();
        let mut seq = lock(&self.sequencer);
        // Glissement : les éléments Écran et Webcam bougent, aucun volet. Un volet vidéo ou shader en cours garde la main.
        if let (Some(def), Some(current)) = (&def, &current) {
            if def.is_slide() && !seq.is_active() {
                let active = lock(&self.slide).is_active();
                if current != name || active {
                    drop(seq);
                    let on_air = lock(&self.book).scenes.iter().find(|s| &s.name == current).cloned();
                    if let Some(on_air) = on_air {
                        let steps = lock(&self.slide).begin(&on_air, &scene, self.now());
                        return self.run_slide_steps(steps);
                    }
                    return self.apply_scene_now(name);
                }
            }
        }
        // Une autre transition (ou une coupe franche) pendant un glissement : les éléments retrouvent leur place.
        self.cancel_slide();
        match (def, current) {
            (Some(def), Some(current)) if current != name || seq.is_active() => {
                match seq.request(name.to_string(), &def, self.now()) {
                    studio_core::transition::Request::Start => {
                        let played = match def.shader() {
                            // Un même effet dessine plusieurs transitions : le style est l'identifiant de la transition.
                            Some(effect) => lock(&self.engine).play_shader_transition_style(effect, &def.id, def.duration_ms),
                            None => lock(&self.engine).play_transition(&def.video),
                        };
                        if played {
                            return Ok(());
                        }
                        // Volet refusé par le moteur : coupe franche, une ligne de journal.
                        studio_engine::diag::warn(&format!("transition « {} » : le moteur ne la joue pas, coupe franche", def.id));
                        *seq = studio_core::transition::Sequencer::default();
                    }
                    studio_core::transition::Request::Retarget => return Ok(()),
                    studio_core::transition::Request::CutNow => {}
                }
            }
            _ => {}
        }
        drop(seq);
        self.apply_scene_now(name)
    }

    /// Fait avancer le volet : à l'instant de la coupe la scène demandée en dernier est mise à l'antenne
    /// (musique et comptes à rebours partent alors), puis le volet se termine seul. Appelée toutes les 20 ms.
    pub fn tick_transitions(&self) {
        let steps = lock(&self.slide).poll(self.now());
        if !steps.is_empty() {
            if let Err(e) = self.run_slide_steps(steps) {
                studio_engine::diag::warn(&format!("glissement : la scène n'a pas pu être mise à l'antenne à la coupe : {}", e.message));
            }
        }
        let poll = lock(&self.sequencer).poll(self.now());
        if let studio_core::transition::Poll::Cut(name) = poll {
            if let Err(e) = self.apply_scene_now(&name) {
                studio_engine::diag::warn(&format!("transition : la scène « {name} » n'a pas pu être mise à l'antenne à la coupe : {}", e.message));
            }
        }
    }

    /// Applique les étapes d'un glissement : positions au moteur, ou coupe (positions de départ puis scène à
    /// l'antenne). Aucun verrou du glissement n'est tenu pendant les appels au moteur. Un échec de la coupe abandonne
    /// le glissement (la scène à l'antenne ne change pas).
    fn run_slide_steps(&self, steps: Vec<studio_core::slide::Step>) -> Result<(), CommandError> {
        for step in steps {
            match step {
                studio_core::slide::Step::Frames(frames) => lock(&self.engine).slide_frames(&frames),
                studio_core::slide::Step::Cut { scene, start } => {
                    lock(&self.engine).slide_prepare(start);
                    let done = self.apply_scene_now(&scene);
                    lock(&self.engine).slide_prepare(Vec::new());
                    if let Err(e) = done {
                        self.cancel_slide();
                        return Err(e);
                    }
                }
            }
        }
        Ok(())
    }

    /// Abandonne un glissement en cours : la scène à l'antenne retrouve les positions enregistrées de ses éléments.
    fn cancel_slide(&self) {
        let current = lock(&self.book).current.clone();
        let on_air = current.and_then(|c| lock(&self.book).scenes.iter().find(|s| s.name == c).cloned());
        let frames = match on_air {
            Some(scene) => lock(&self.slide).cancel(&scene),
            None => {
                *lock(&self.slide) = studio_core::slide::Slide::default();
                Vec::new()
            }
        };
        if !frames.is_empty() {
            lock(&self.engine).slide_frames(&frames);
        }
    }

    /// Minuterie du volet (production : toutes les 20 ms). S'arrête quand le coeur est abandonné.
    pub fn spawn_transition_tick(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(app) = weak.upgrade() else { break };
                app.tick_transitions();
            }
        })
    }

    /// Commande `get_sub_alert` : interrupteur de l'alerte de sub, et si elle est installée.
    pub fn get_sub_alert(&self) -> SubAlertDto {
        SubAlertDto {
            enabled: lock(&self.alert_seq).is_enabled(),
            available: self.alert.is_some(),
            reconnect_required: self.chat_state.sub_feed() == Some(studio_twitch::SubFeed::ReconnectRequired),
        }
    }

    /// Commande `set_sub_alert { enabled }` : coupée, les déclenchements sont ignorés et la file est vidée, l'alerte
    /// en cours se termine ; le choix est enregistré (`alertes.json`).
    pub fn set_sub_alert(&self, enabled: bool) -> Result<(), CommandError> {
        // Tenu jusqu'à l'écriture : un changement de profil ne s'intercale pas (voir l'ordre des verrous).
        let files = lock(&self.profile_files);
        lock(&self.alert_seq).set_enabled(enabled);
        std::fs::write(files.alerts(), serde_json::json!({ "sub": enabled }).to_string())
            .map_err(|_| CommandError::new("enregistrement", "Le réglage n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `test_sub_alert` : joue l'alerte avec le pseudo fictif et la mention « NOUVEAU SUB » (file comprise).
    pub fn test_sub_alert(&self) -> Result<(), CommandError> {
        if self.alert.is_none() {
            return Err(CommandError::new("alerte_absente", "L'alerte de sub n'est pas installée avec l'application."));
        }
        if self.trigger_sub_alert(studio_core::alert::TEST_NICK, studio_core::alert::TEST_MENTION) {
            Ok(())
        } else if !lock(&self.alert_seq).is_enabled() {
            Err(CommandError::new("alerte_coupee", "L'alerte de sub est coupée : activez-la pour l'essayer."))
        } else {
            Err(CommandError::new("alerte_file_pleine", "Trop d'alertes en attente : réessayez dans un instant."))
        }
    }

    /// Met une alerte de sub en file d'attente (le pseudo et la mention sont mis en forme pour le dessin) ; faux si
    /// elle est ignorée : pas d'alerte installée, interrupteur coupé, file pleine.
    pub fn trigger_sub_alert(&self, nick: &str, mention: &str) -> bool {
        if self.alert.is_none() {
            return false;
        }
        lock(&self.alert_seq).trigger(studio_core::alert::Request {
            nick: studio_core::alert::display_nick(nick, ""),
            mention: studio_core::alert::display_mention(mention),
        })
    }

    /// Fait avancer l'alerte : démarre la suivante de la file, pose le pseudo à l'instant du manifeste, le retire à
    /// l'instant du retrait. Appelée toutes les 20 ms.
    pub fn tick_alerts(&self) {
        let Some(def) = &self.alert else { return };
        let steps = lock(&self.alert_seq).poll(self.now(), &studio_core::alert::Timing::of(def));
        for step in steps {
            match step {
                studio_core::alert::Step::Start(req) => {
                    if let Err(why) = self.start_alert(def, &req) {
                        studio_engine::diag::warn(&format!("alerte de sub abandonnée : {why}"));
                        lock(&self.alert_seq).abort();
                    }
                }
                studio_core::alert::Step::ShowName => {
                    let image = lock(&self.alert_name).clone();
                    lock(&self.engine).set_alert_name(image);
                }
                studio_core::alert::Step::HideName => {
                    *lock(&self.alert_name) = None;
                    lock(&self.engine).set_alert_name(None);
                }
                studio_core::alert::Step::End => studio_engine::diag::info("alerte de sub : terminée"),
            }
        }
    }

    /// Dessine l'image du pseudo à la taille réelle du cartouche (un gros pixel vaut 8 pixels en 16/9 et en 21/9, 6 en
    /// 4/3), l'écrit dans l'un de deux fichiers alternés, puis lance la vidéo.
    fn start_alert(&self, def: &studio_core::alert::AlertDef, req: &studio_core::alert::Request) -> Result<(), String> {
        let canvas = lock(&self.output_format).size();
        let frame = studio_core::alert::Frame::for_canvas(canvas, def.grid);
        let card = studio_core::alert::render_card(&req.nick, &req.mention, def.rect, def.grid, frame.cell);
        let bytes = studio_chat_render::encode_png(&studio_chat_render::Image { width: card.width, height: card.height, rgba: card.rgba })?;
        std::fs::create_dir_all(&self.alert_dir).map_err(|e| format!("dossier du pseudo : {e}"))?;
        let b = self.alert_next_b.fetch_xor(true, Ordering::SeqCst);
        let path = self.alert_dir.join(if b { "pseudo-b.png" } else { "pseudo-a.png" });
        std::fs::write(&path, bytes).map_err(|e| format!("image du pseudo : {e}"))?;
        *lock(&self.alert_name) = Some(path);
        if !lock(&self.engine).play_alert(&def.video) {
            *lock(&self.alert_name) = None;
            return Err("le moteur ne joue pas la vidéo".to_string());
        }
        studio_engine::diag::info(&format!("alerte de sub : départ ({} caractères, {})", req.nick.chars().count(), req.mention));
        Ok(())
    }

    /// Nombre d'alertes de sub en attente (file comprise).
    pub fn pending_sub_alerts(&self) -> usize {
        lock(&self.alert_seq).pending()
    }

    /// État partagé du tchat : l'alerte de sub y lit les subs reçus de Twitch.
    pub fn chat_state(&self) -> AppState {
        self.chat_state.clone()
    }

    /// Écouteur des subs de Twitch : chaque annonce (sub, réabonnement, don) met une alerte en file, comme le bouton
    /// Tester. S'arrête quand le coeur est abandonné.
    pub fn spawn_sub_alerts(self: &Arc<Self>) -> JoinHandle<()> {
        use tokio::sync::broadcast::error::RecvError;
        let weak: Weak<AppCore> = Arc::downgrade(self);
        let mut subs = self.chat_state.subscribe_subs();
        tokio::spawn(async move {
            loop {
                match subs.recv().await {
                    Ok(studio_twitch::SubSignal::Notice(notice)) => {
                        let Some(app) = weak.upgrade() else { break };
                        let req = notice.request();
                        app.trigger_sub_alert(&req.nick, &req.mention);
                    }
                    Ok(studio_twitch::SubSignal::Feed(_)) | Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => break,
                }
            }
        })
    }

    /// Minuterie de l'alerte (production : toutes les 20 ms). S'arrête quand le coeur est abandonné.
    pub fn spawn_alert_tick(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(app) = weak.upgrade() else { break };
                app.tick_alerts();
            }
        })
    }

    fn apply_scene_now(&self, name: &str) -> Result<(), CommandError> {
        let scene = lock(&self.book)
            .scenes
            .iter()
            .find(|s| s.name == name)
            .cloned()
            .ok_or_else(|| CommandError::new("scene_inconnue", "Cette scène n'existe pas."))?;
        let mut engine = lock(&self.engine);
        self.put_on_air(&mut **engine, &scene)?;
        // « Couper le micro en Pause » : la Pause coupe le micro et le rétablit en la quittant, sans toucher
        // à un micro que l'utilisateur avait coupé lui-même.
        if scene.name == "Pause" {
            if self.pause_mute.load(std::sync::atomic::Ordering::SeqCst) && !engine.muted(studio_engine::AudioChannel::Mic) {
                engine.set_muted(studio_engine::AudioChannel::Mic, true);
                self.muted_by_pause.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        } else if self.muted_by_pause.swap(false, std::sync::atomic::Ordering::SeqCst) {
            engine.set_muted(studio_engine::AudioChannel::Mic, false);
        }
        self.sync_game_mute(&mut **engine, scene.game_muted);
        drop(engine);
        lock(&self.book).current = Some(scene.name);
        Ok(())
    }

    /// Coupe le son du jeu si la scène à l'antenne le demande, sinon le rétablit, sans toucher à une coupure
    /// faite par l'utilisateur dans le mixeur.
    fn sync_game_mute(&self, engine: &mut dyn StreamEngine, mute: bool) {
        let channel = studio_engine::AudioChannel::Desktop;
        if !mute {
            if self.game_muted_by_scene.swap(false, Ordering::SeqCst) {
                engine.set_muted(channel, false);
            }
        } else if !engine.muted(channel) {
            engine.set_muted(channel, true);
            self.game_muted_by_scene.store(true, Ordering::SeqCst);
        }
    }

    /// Met `scene` à l'antenne et règle le départ des comptes à rebours : figés hors direct ; pendant un direct
    /// ils repartent à pleine durée à chaque arrivée de la scène à l'antenne et quand une durée est modifiée
    /// (une même scène ré-appliquée sans changement de durée ne repart pas).
    /// Appelée avec le verrou du moteur pris ; en cas d'échec l'état précédent est conservé.
    fn put_on_air(&self, engine: &mut dyn StreamEngine, scene: &Scene) -> Result<(), CommandError> {
        // Les calques masqués restent dans la scène mais ne sont pas mis à l'antenne.
        let shown;
        let scene = if scene.items.iter().all(|i| i.visible) {
            scene
        } else {
            shown = Scene { items: scene.items.iter().filter(|i| i.visible).cloned().collect(), ..scene.clone() };
            &shown
        };
        let now = self.now();
        let live = matches!(*lock(&self.phase), Phase::Live(_));
        let key = countdown_key(scene);
        let (old_start, old_key) = {
            let run = lock(&self.countdown_run);
            (run.start, run.key.clone())
        };
        let start = if !live {
            None
        } else if old_key.as_ref() == Some(&key) && old_start.is_some() {
            old_start
        } else {
            Some(now)
        };
        engine.set_countdown_start(start);
        if let Err(e) = engine.apply_scene(scene) {
            engine.set_countdown_start(old_start);
            return Err(engine_error(&e, None));
        }
        engine.tick_countdowns(now);
        let mut run = lock(&self.countdown_run);
        run.start = start;
        run.key = Some(key);
        Ok(())
    }

    /// Commande `list_themes` : thèmes trouvés, avec leurs affiches (images `data:`).
    /// Une affiche absente, trop lourde ou d'un format que l'interface n'affiche pas (gif) est simplement omise.
    pub fn list_themes(&self) -> Vec<ThemeDto> {
        lock(&self.themes).iter().map(theme_dto).collect()
    }

    /// Commande `import_background { path }` : importe un pack `.zip`, une vidéo ou une image, recharge le catalogue
    /// (moteur compris) et renvoie le thème importé. Travail bloquant : l'appelant l'exécute hors du fil asynchrone.
    pub fn import_background(&self, path: &std::path::Path) -> Result<ThemeDto, CommandError> {
        let theme = crate::theme_import::import_background(path, &self.user_themes_dir).map_err(|e| CommandError::new("import", e.to_string()))?;
        let mut log = Vec::new();
        let catalog = studio_core::theme::load_catalog(&self.builtin_theme_dirs, Some(&self.user_themes_dir), &mut log);
        for line in &log {
            studio_engine::diag::warn(line);
        }
        lock(&self.engine).set_theme_catalog(catalog.clone());
        *lock(&self.themes) = catalog;
        Ok(theme_dto(&theme))
    }

    /// Commande `get_theme_chain` : enchaînement entre compositions du thème Faisceau (Rubans par défaut).
    pub fn get_theme_chain(&self) -> ThemeChainDto {
        ThemeChainDto { chain: lock(&self.theme_chain).id().to_string() }
    }

    /// Commande `set_theme_chain { chain }` : `rubans`, `sable` ou `lumiere`. Transmis au moteur (les fonds du thème le
    /// reçoivent par leurs réglages) puis enregistré dans `enchainement.json`. Un identifiant inconnu est refusé.
    pub fn set_theme_chain(&self, chain: &str) -> Result<(), CommandError> {
        let Some(c) = studio_core::shader::Chain::parse(chain) else {
            return Err(CommandError::new("configuration_invalide", "Enchaînement inconnu : choisissez Rubans, Vent de sable ou Éclat de soleil."));
        };
        // Tenu jusqu'à l'écriture : un changement de profil ne s'intercale pas.
        let files = lock(&self.profile_files);
        *lock(&self.theme_chain) = c;
        lock(&self.engine).set_theme_chain(c);
        studio_core::shader::save_chain(&files.chain(), c)
            .map_err(|_| CommandError::new("enregistrement", "L'enchaînement n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `get_pause_mute`.
    pub fn get_pause_mute(&self) -> PauseMuteDto {
        PauseMuteDto { enabled: self.pause_mute.load(std::sync::atomic::Ordering::SeqCst) }
    }

    /// Commande `set_pause_mute { enabled }` : enregistre l'option ; la désactiver rétablit un micro coupé par la Pause.
    pub fn set_pause_mute(&self, enabled: bool) -> Result<(), CommandError> {
        self.pause_mute.store(enabled, std::sync::atomic::Ordering::SeqCst);
        if !enabled && self.muted_by_pause.swap(false, std::sync::atomic::Ordering::SeqCst) {
            lock(&self.engine).set_muted(studio_engine::AudioChannel::Mic, false);
        }
        let saved = if enabled {
            std::fs::write(&self.pause_path, serde_json::json!({ "muteInPause": true }).to_string())
        } else {
            match std::fs::remove_file(&self.pause_path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        };
        saved.map_err(|_| CommandError::new("enregistrement", "Le réglage n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `get_chat_layer`.
    pub fn get_chat_layer(&self) -> ChatLayerDto {
        *lock(&self.chat_layer)
    }

    /// Commande `set_chat_layer { shown, x, y, w, h }` : borne la boîte, l'enregistre (`tchat.json`) puis la
    /// transmet au moteur, qui lance le glissement si l'affichage change. La taille du texte reste la même.
    pub fn set_chat_layer(&self, layer: ChatLayerDto) -> Result<(), CommandError> {
        self.set_chat_layer_full(ChatLayerFullDto { layer, text_scale: None })
    }

    /// Taille du texte du tchat, en pour cent.
    pub fn get_chat_text_scale(&self) -> u32 {
        *lock(&self.chat_text_scale)
    }

    /// Commande `get_chat_layer` : la boîte et la taille du texte.
    pub fn get_chat_layer_full(&self) -> ChatLayerFullDto {
        ChatLayerFullDto { layer: self.get_chat_layer(), text_scale: Some(f64::from(self.get_chat_text_scale())) }
    }

    /// Commande `set_chat_layer { layer }` : la boîte (bornée) et, si elle est donnée, la taille du texte (bornée de
    /// 75 à 200 par pas de 5 ; un nombre invalide est refusé). Tout est enregistré ensemble dans `tchat.json`.
    pub fn set_chat_layer_full(&self, full: ChatLayerFullDto) -> Result<(), CommandError> {
        let layer = full.layer.sanitized().map_err(|e| CommandError::new("tchat_invalide", e.to_string()))?;
        let requested = match full.text_scale {
            None => None,
            Some(v) => Some(
                studio_core::chat::clamp_text_scale(v)
                    .ok_or_else(|| CommandError::new("tchat_invalide", "La taille du texte du tchat n'est pas un nombre valide."))?,
            ),
        };
        // Tenu jusqu'à l'écriture : un changement de profil ne s'intercale pas, la taille gardée est celle de ce profil.
        let files = lock(&self.profile_files);
        let scale = requested.unwrap_or_else(|| self.get_chat_text_scale());
        *lock(&self.chat_layer) = layer;
        *lock(&self.chat_text_scale) = scale;
        self.overlay.set_layer(layer.shown, layer.rect());
        self.overlay.set_text_scale(scale);
        lock(&self.engine).set_chat_layer(layer.shown, layer.rect());
        self.overlay_wake.notify_one();
        let json = serde_json::json!({ "shown": layer.shown, "x": layer.x, "y": layer.y, "w": layer.w, "h": layer.h, "textScale": scale }).to_string();
        std::fs::write(files.chat_layer(), json)
            .map_err(|_| CommandError::new("enregistrement", "Le réglage n'a pas pu être enregistré sur le disque."))
    }

    /// Mode du tchat : emotes animées (défaut) ou économe (emotes fixes peintes). Le changement relance un rendu.
    pub fn set_chat_mode(&self, mode: crate::chat_overlay::ChatMode) {
        self.overlay.set_mode(mode);
        self.overlay_wake.notify_one();
    }

    /// Une mesure de la charge du direct : met le tchat en mode économe dès que le direct prend du retard, et le
    /// remet en mode animé après 10 s de calme.
    pub fn poll_chat_load(&self, now: std::time::Instant) {
        let reading = lock(&self.engine).output_frames();
        let mode = {
            let mut load = lock(&self.load);
            let signals = load.0.sample(now, reading);
            load.1.update(&signals, now)
        };
        if mode != self.overlay.mode() {
            self.set_chat_mode(mode);
        }
    }

    /// Minuterie de la mesure de charge (production : toutes les 2 s). S'arrête quand le coeur est abandonné.
    pub fn spawn_chat_load_poll(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(app) = weak.upgrade() else { break };
                app.poll_chat_load(std::time::Instant::now());
            }
        })
    }

    /// Mode courant du tchat.
    pub fn chat_mode(&self) -> crate::chat_overlay::ChatMode {
        self.overlay.mode()
    }

    /// Minuterie du tchat à l'antenne : reçoit les messages et les retraits, redessine le panneau (4 fois par
    /// seconde au plus) et fait avancer le glissement (toutes les 16 ms tant qu'il dure). Au repos, elle dort
    /// jusqu'au prochain message ou changement. S'arrête quand le coeur est abandonné.
    pub fn spawn_chat_overlay(self: &Arc<Self>) -> JoinHandle<()> {
        use tokio::sync::broadcast::error::RecvError;
        let weak: Weak<AppCore> = Arc::downgrade(self);
        let mut messages = self.chat_state.subscribe_messages();
        let mut removals = self.chat_state.subscribe_removals();
        let wake = self.overlay_wake.clone();
        tokio::spawn(async move {
            let mut moving = false;
            loop {
                let Some(app) = weak.upgrade() else { break };
                let wait = if moving {
                    Duration::from_millis(16)
                } else if app.overlay.pending() {
                    Duration::from_millis(250)
                } else {
                    Duration::from_secs(3600)
                };
                drop(app);
                tokio::select! {
                    m = messages.recv() => match m {
                        Ok(m) => { if let Some(app) = weak.upgrade() { app.overlay.push(m); } }
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    },
                    r = removals.recv() => match r {
                        Ok(r) => { if let Some(app) = weak.upgrade() { app.overlay.remove(&r); } }
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    },
                    () = wake.notified() => {}
                    () = tokio::time::sleep(wait) => {}
                }
                let Some(app) = weak.upgrade() else { break };
                let now = std::time::Instant::now();
                let engine = &app.engine;
                app.overlay
                    .render_if_due(now, |panel| crate::chat_overlay::apply_to_engine(&mut **lock(engine), panel))
                    .await;
                moving = lock(&app.engine).tick_chat(now);
            }
        })
    }

    /// Met la première scène (Démarrage) à l'antenne si aucune n'y est : sans cela l'interface affiche une
    /// scène que le moteur n'a jamais reçue. Sans effet si une scène est déjà appliquée ; une erreur
    /// (webcam absente) laisse simplement l'état inchangé.
    pub fn apply_initial_scene(&self) {
        // Le choix de caméra de l'utilisateur est transmis avant la première scène.
        let pref = lock(&self.webcam_pref).clone();
        let image = self.webcam_image_of(&pref);
        let _ = lock(&self.engine).set_webcam_image(image);
        let _ = lock(&self.engine).set_webcam_device(pref);
        let screen = lock(&self.screen_pref).clone();
        lock(&self.engine).set_screen(screen);
        let mic = lock(&self.mic_pref).clone();
        let _ = lock(&self.engine).set_microphone_device(mic);
        let voice = lock(&self.voice_pref).clone();
        let _ = lock(&self.engine).set_voice_device(voice);
        let first = {
            let book = lock(&self.book);
            if book.current.is_some() {
                return;
            }
            book.scenes.first().map(|s| s.name.clone())
        };
        if let Some(name) = first {
            let _ = self.apply_scene(&name);
        }
    }

    /// Installe un profil lu en entier (`load_profile`), sans redémarrer : fichiers, scènes, caméra et son image,
    /// tchat, alerte et enchaînement, en mémoire et au moteur. Tout est remplacé sous `book` puis `profile_files` :
    /// aucune retouche ne s'intercale, rien ne se mélange entre deux profils. Puis les raccourcis globaux, le dossier
    /// `raccourcis/` et la scène d'identifiant `keep_scene_id` si le profil l'a, sinon sa première. Si elle ne peut
    /// pas être affichée (webcam absente), l'antenne reste vide, comme au lancement : rien du profil précédent n'y
    /// reste. Refusé pendant un direct.
    fn install_profile(&self, files: ProfileFiles, loaded: LoadedProfile, keep_scene_id: Option<String>) -> Result<(), CommandError> {
        let LoadedProfile { scenes, warning, webcam_pref, webcam_images, chat_layer, chat_text_scale, alert_enabled, theme_chain } = loaded;
        let shown = keep_scene_id
            .and_then(|id| scenes.iter().find(|s| s.id == id))
            .or_else(|| scenes.first())
            .map(|s| s.name.clone());
        let image = webcam_images.get(&camera_key(&webcam_pref)).copied().unwrap_or_default();
        {
            let mut book = lock(&self.book);
            let mut current_files = lock(&self.profile_files);
            if self.is_streaming() {
                return Err(profiles::switch_refused());
            }
            *current_files = files;
            *book = SceneBook { scenes, current: None, warning };
            *lock(&self.webcam_pref) = webcam_pref.clone();
            *lock(&self.webcam_images) = webcam_images;
            *lock(&self.chat_layer) = chat_layer;
            *lock(&self.chat_text_scale) = chat_text_scale;
            *lock(&self.theme_chain) = theme_chain;
            lock(&self.alert_seq).set_enabled(alert_enabled);
            self.overlay.set_layer(chat_layer.shown, chat_layer.rect());
            self.overlay.set_text_scale(chat_text_scale);
            let mut engine = lock(&self.engine);
            engine.set_theme_chain(theme_chain);
            engine.set_chat_layer(chat_layer.shown, chat_layer.rect());
            // Comme au lancement : l'image puis la caméra, avant la scène.
            engine.set_webcam_image(image);
            if let Err(e) = engine.set_webcam_device(webcam_pref) {
                studio_engine::diag::warn(&format!("profil : caméra du profil non réglée ({e})"));
            }
        }
        self.overlay_wake.notify_one();
        let list = lock(&self.book).scenes.clone();
        sync_shortcuts(&self.shortcuts, &list);
        self.sync_global_shortcuts(&list);
        // Un volet en cours visait une scène du profil précédent : abandonné, la scène du profil arrive sans volet.
        *lock(&self.sequencer) = studio_core::transition::Sequencer::default();
        match shown.map(|name| self.apply_scene(&name)) {
            Some(Ok(())) => {}
            failed => {
                if let Some(Err(e)) = failed {
                    studio_engine::diag::warn(&format!("profil : la scène du profil n'a pas pu être affichée ({})", e.message));
                }
                self.clear_on_air();
            }
        }
        Ok(())
    }

    /// Antenne vide : une scène sans calque, hors du carnet (aucune scène affichée), comme au lancement quand la
    /// première scène ne peut pas être affichée. Un micro coupé par la Pause et un son du jeu coupé par la scène sont rétablis.
    fn clear_on_air(&self) {
        let empty = Scene { id: String::new(), name: "Antenne vide".into(), items: Vec::new(), transition: None, shortcut: None, game_muted: false };
        let mut engine = lock(&self.engine);
        if let Err(e) = self.put_on_air(&mut **engine, &empty) {
            studio_engine::diag::warn(&format!("profil : l'antenne n'a pas pu être vidée ({})", e.message));
        }
        if self.muted_by_pause.swap(false, Ordering::SeqCst) {
            engine.set_muted(studio_engine::AudioChannel::Mic, false);
        }
        self.sync_game_mute(&mut **engine, false);
    }

    /// Met à jour le texte des comptes à rebours de la scène à l'antenne (le moteur factice ne fait rien).
    pub fn tick_countdowns(&self) {
        let now = self.now();
        lock(&self.engine).tick_countdowns(now);
    }

    /// Minuterie des comptes à rebours (production : chaque seconde). S'arrête quand le coeur est abandonné.
    pub fn spawn_countdown_tick(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(app) = weak.upgrade() else { break };
                app.tick_countdowns();
            }
        })
    }

    /// Commande `save_scene { scene }` : valide, enregistre sur le disque, puis ré-applique la
    /// scène si elle est à l'antenne (une webcam absente est alors signalée, la scène reste
    /// enregistrée).
    pub fn save_scene(&self, dto: SceneDto) -> Result<(), CommandError> {
        check_shortcut(dto.shortcut.as_deref())?;
        let scene = dto
            .into_scene()
            .map_err(|e| CommandError::new("scene_invalide", e.to_string()))?;
        self.save_scene_inner(scene, true)
    }

    /// Comme `save_scene`, avec le style des textes (commande `save_scene` de la fenêtre).
    pub fn save_scene_styled(&self, dto: crate::dto_style::StyledSceneDto) -> Result<(), CommandError> {
        check_shortcut(dto.scene.shortcut.as_deref())?;
        let scene = dto
            .into_scene()
            .map_err(|e| CommandError::new("scene_invalide", e.to_string()))?;
        self.save_scene_inner(scene, false)
    }

    /// `keep_styles` : la forme ancienne n'envoie pas de style, celui des calques de même rang déjà enregistrés est gardé.
    fn save_scene_inner(&self, mut scene: Scene, keep_styles: bool) -> Result<(), CommandError> {
        let mut book = lock(&self.book);
        // Tenu jusqu'à la fin : ni l'enregistrement, ni les raccourcis, ni la mise à l'antenne ne passent dans un
        // profil choisi entre-temps.
        let files = lock(&self.profile_files);
        let (active, game_mute_changed, list) = {
            let mut list = book.scenes.clone();
            // La scène se retrouve par son identifiant (un renommage garde le même), à défaut par son nom.
            let slot = list
                .iter()
                .position(|s| !scene.id.is_empty() && s.id == scene.id)
                .or_else(|| list.iter().position(|s| s.name == scene.name));
            // Une combinaison déjà prise par une autre scène est refusée, avec le nom de cette scène.
            if let Some(combo) = &scene.shortcut {
                let own = slot.map(|i| list[i].id.as_str()).unwrap_or_default();
                if let Some(other) = studio_core::shortcut::conflict(&list, own, combo) {
                    return Err(CommandError::new("raccourci_pris", format!("Cette combinaison sert déjà à « {} ».", other.name)));
                }
            }
            let mut renamed_from = None;
            let game_mute_changed = slot.is_some_and(|i| list[i].game_muted != scene.game_muted);
            match slot {
                Some(i) => {
                    scene.id = list[i].id.clone();
                    if keep_styles {
                        crate::dto_style::keep_existing_styles(&mut scene, &list[i]);
                    }
                    if list[i].name != scene.name {
                        renamed_from = Some(list[i].name.clone());
                    }
                    list[i] = scene.clone();
                }
                None => {
                    if list.len() >= MAX_SCENES {
                        return Err(CommandError::new(
                            "scene_invalide",
                            format!("Il ne peut pas y avoir plus de {MAX_SCENES} scènes."),
                        ));
                    }
                    list.push(scene.clone());
                    // Une scène nouvelle reçoit son identifiant (le sien s'il est libre).
                    studio_core::scene::ensure_ids(&mut list, crate::persist::new_scene_id);
                    scene.id = list.last().map(|s| s.id.clone()).unwrap_or_default();
                }
            }
            validate_scene_list(&list).map_err(|e| CommandError::new("scene_invalide", e.to_string()))?;
            SceneFile::new(files.scenes()).save(&list)?;
            book.scenes = list.clone();
            book.warning = None;
            if let (Some(old), Some(current)) = (renamed_from, book.current.as_mut()) {
                if *current == old {
                    *current = scene.name.clone();
                }
            }
            (book.current.as_deref() == Some(scene.name.as_str()), game_mute_changed, list)
        };
        drop(book);
        sync_shortcuts(&self.shortcuts, &list);
        self.sync_global_shortcuts(&list);
        if active {
            let mut engine = lock(&self.engine);
            // Seulement si l'option a changé : une autre retouche ne recoupe pas un son remis à la main dans le mixeur.
            if game_mute_changed {
                self.sync_game_mute(&mut **engine, scene.game_muted);
            }
            self.put_on_air(&mut **engine, &scene)?;
        }
        Ok(())
    }

    /// Commande `delete_scene { name }` : supprime une scène (et son raccourci). Refusée s'il n'en reste qu'une. Si
    /// elle est à l'antenne, la scène voisine (la suivante, à défaut la précédente) est affichée d'abord ; en cas
    /// d'échec rien n'est supprimé.
    pub fn delete_scene(&self, name: &str) -> Result<(), CommandError> {
        let (index, count, current, neighbour, scenes_path) = {
            let book = lock(&self.book);
            let index = book.scenes.iter().position(|s| s.name == name).ok_or_else(|| CommandError::new("scene_inconnue", "Cette scène n'existe pas."))?;
            let n = book.scenes.len();
            let neighbour = book.scenes.get(index + 1).or_else(|| index.checked_sub(1).and_then(|i| book.scenes.get(i))).map(|s| s.name.clone());
            (index, n, book.current.clone(), neighbour, lock(&self.profile_files).scenes())
        };
        if count <= 1 {
            return Err(CommandError::new("derniere_scene", "La dernière scène ne peut pas être supprimée."));
        }
        if current.as_deref() == Some(name) {
            if let Some(n) = neighbour {
                self.apply_scene_now(&n)?;
            }
        }
        let mut book = lock(&self.book);
        // Tenu jusqu'à la fin, comme pour `save_scene`.
        let files = lock(&self.profile_files);
        let list = {
            let mut list = book.scenes.clone();
            // Un profil choisi entre-temps peut avoir une scène de même nom au même rang : elle n'est pas visée.
            if files.scenes() != scenes_path || list.get(index).map(|s| s.name.as_str()) != Some(name) {
                return Err(CommandError::new("scene_inconnue", "Cette scène n'existe pas."));
            }
            list.remove(index);
            SceneFile::new(files.scenes()).save(&list)?;
            book.scenes = list.clone();
            list
        };
        drop(book);
        sync_shortcuts(&self.shortcuts, &list);
        self.sync_global_shortcuts(&list);
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Audio

    /// Commande `get_volume { channel }`.
    pub fn get_volume(&self, channel: ChannelDto) -> f32 {
        lock(&self.engine).volume(channel.into())
    }

    /// Commande `list_microphones` : micros vus par libobs (dernière énumération) et choix enregistré.
    pub fn list_microphones(&self) -> MicrophonesDto {
        let devices = lock(&self.engine).microphone_devices();
        MicrophonesDto { devices, selected: lock(&self.mic_pref).clone() }
    }

    /// Commande `set_microphone { name }` : choisit le micro (`None` : défaut de Windows), à chaud, et
    /// enregistre le choix dans `audio.json`. Le choix vaut pour toutes les scènes.
    pub fn set_microphone(&self, name: Option<String>) -> Result<(), CommandError> {
        let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if let Some(n) = &name {
            if n.chars().count() > 200 || n.chars().any(char::is_control) {
                return Err(CommandError::new("configuration_invalide", "Nom de micro invalide."));
            }
        }
        lock(&self.engine).set_microphone_device(name.clone()).map_err(|e| engine_error(&e, None))?;
        let saved = update_audio_json(&self.audio_path, |m| match &name {
            Some(n) => {
                m.insert("microphone".into(), serde_json::Value::String(n.clone()));
            }
            None => {
                m.remove("microphone");
            }
        });
        *lock(&self.mic_pref) = name;
        saved.map_err(|_| CommandError::new("enregistrement", "Le choix du micro n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `list_voice_outputs` : sorties audio vues par libobs (sans « Par défaut ») et choix enregistré.
    pub fn list_voice_outputs(&self) -> VoiceOutputsDto {
        let devices = lock(&self.engine).voice_output_devices();
        VoiceOutputsDto { devices, selected: lock(&self.voice_pref).clone() }
    }

    /// Commande `set_voice_output { name }` : choisit la sortie captée pour le Vocal (`None` : aucune, donc aucune
    /// source), à chaud, et enregistre le choix dans `audio.json`. Le choix vaut pour toutes les scènes.
    pub fn set_voice_output(&self, name: Option<String>) -> Result<(), CommandError> {
        let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if let Some(n) = &name {
            if n.chars().count() > 200 || n.chars().any(char::is_control) {
                return Err(CommandError::new("configuration_invalide", "Nom de sortie invalide."));
            }
        }
        lock(&self.engine).set_voice_device(name.clone()).map_err(|e| engine_error(&e, None))?;
        let saved = update_audio_json(&self.audio_path, |m| match &name {
            Some(n) => {
                m.insert("voiceOutput".into(), serde_json::Value::String(n.clone()));
            }
            None => {
                m.remove("voiceOutput");
            }
        });
        *lock(&self.voice_pref) = name;
        saved.map_err(|_| CommandError::new("enregistrement", "Le choix de la sortie Vocal n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `set_muted { channel, muted }`.
    pub fn set_muted(&self, channel: ChannelDto, muted: bool) {
        let mut engine = lock(&self.engine);
        engine.set_muted(channel.into(), muted);
        if channel == ChannelDto::Desktop {
            // Le choix fait dans le mixeur l'emporte : quitter la scène n'y touchera pas.
            self.game_muted_by_scene.store(false, Ordering::SeqCst);
        }
        drop(engine);
        if channel == ChannelDto::Music {
            let _ = update_audio_json(&self.audio_path, |m| {
                m.insert("musicMuted".into(), serde_json::Value::Bool(muted));
            });
        }
        if channel == ChannelDto::Voice {
            let _ = update_audio_json(&self.audio_path, |m| {
                m.insert("voiceMuted".into(), serde_json::Value::Bool(muted));
            });
        }
    }

    /// Commande `get_levels` : niveaux en direct et état muet (sans appel réseau).
    pub fn get_levels(&self) -> LevelsDto {
        let mut engine = lock(&self.engine);
        let levels = engine.levels();
        let music = engine.music_level();
        let voice = engine.voice_level();
        let voice_chosen = lock(&self.voice_pref).is_some();
        LevelsDto {
            available: levels.is_some(),
            mic: levels.map_or(0.0, |l| l.0),
            desktop: levels.map_or(0.0, |l| l.1),
            mic_muted: engine.muted(studio_engine::AudioChannel::Mic),
            desktop_muted: engine.muted(studio_engine::AudioChannel::Desktop),
            music: music.unwrap_or(0.0),
            music_muted: engine.muted(studio_engine::AudioChannel::Music),
            music_available: music.is_some(),
            voice: voice.unwrap_or(0.0),
            voice_muted: engine.muted(studio_engine::AudioChannel::Voice),
            voice_chosen,
            voice_available: voice.is_some(),
        }
    }

    /// Commande `set_volume { channel, v }` (borné à 0..1 par le moteur).
    pub fn set_volume(&self, channel: ChannelDto, v: f32) {
        let mut engine = lock(&self.engine);
        engine.set_volume(channel.into(), v);
        if channel == ChannelDto::Music {
            // Enregistré tel que le moteur l'a borné ; une valeur trop fréquente (glissement du curseur) reste légère.
            let v = engine.volume(studio_engine::AudioChannel::Music);
            drop(engine);
            let _ = update_audio_json(&self.audio_path, |m| {
                m.insert("musicVolume".into(), serde_json::json!(f64::from((v * 1000.0).round() / 1000.0)));
            });
        } else if channel == ChannelDto::Voice {
            let v = engine.volume(studio_engine::AudioChannel::Voice);
            drop(engine);
            let _ = update_audio_json(&self.audio_path, |m| {
                m.insert("voiceVolume".into(), serde_json::json!(f64::from((v * 1000.0).round() / 1000.0)));
            });
        }
    }

    /// Commande `list_music` : fichiers du dossier des musiques (wav, mp3, ogg, flac, m4a), triés ; les autres sont
    /// ignorés avec une ligne de journal. Un dossier absent donne une liste vide.
    pub fn list_music(&self) -> Vec<String> {
        let mut log = Vec::new();
        let names = studio_core::music::scan_music(&self.music_dir, &mut log);
        for line in &log {
            studio_engine::diag::warn(line);
        }
        names
    }

    /// Commande `add_music { paths }` : copie les fichiers choisis dans le dossier des musiques. Un fichier refusé
    /// n'empêche pas les autres ; l'erreur nomme les refusés. Travail bloquant.
    pub fn add_music(&self, paths: &[PathBuf]) -> Result<(), CommandError> {
        let refused: Vec<String> = paths
            .iter()
            .filter_map(|p| {
                let why = studio_core::music::add_music(&self.music_dir, p).err()?;
                Some(format!("« {} » : {why}", p.file_name().unwrap_or_default().to_string_lossy()))
            })
            .collect();
        if refused.is_empty() {
            return Ok(());
        }
        Err(CommandError::new("musique", format!("Musique non ajoutée. {}.", refused.join(", "))))
    }

    /// Commande `remove_music { file, scene }` : retire un fichier de la liste et de la scène `scene` (identifiant) si
    /// elle l'utilise. Refusée tant qu'une autre scène, d'un profil ou d'un autre, s'en sert. `discard` se débarrasse
    /// du fichier (Corbeille de Windows) ; s'il échoue, la scène retrouve sa musique. Travail bloquant.
    pub fn remove_music(&self, file: &str, scene: &str, discard: impl FnOnce(&std::path::Path) -> bool) -> Result<(), CommandError> {
        if !studio_core::music::is_valid_music_name(file) {
            return Err(CommandError::new("musique", "Le nom du fichier de musique est invalide."));
        }
        let uses = |s: &Scene| s.items.iter().any(|i| matches!(&i.kind, ItemKind::Music { file: f } if f == file));
        let used_by = |who: String| CommandError::new("musique_utilisee", format!("« {file} » sert à {who}. Choisissez-y d'abord une autre musique."));
        let scenes = lock(&self.book).scenes.clone();
        if let Some(s) = scenes.iter().find(|s| s.id != scene && uses(s)) {
            return Err(used_by(format!("la scène « {} »", s.name)));
        }
        let profiles = lock(&self.profiles).clone();
        for p in profiles.profiles.iter().filter(|p| profiles.active.as_deref() != Some(p.id.as_str())) {
            let path = ProfileFiles::new(studio_core::profile_dirs::profile_dir(&self.data_dir, &p.id)).scenes();
            if let Some(s) = crate::persist::peek_scenes(&path).iter().find(|s| uses(s)) {
                return Err(used_by(format!("la scène « {} » du profil « {} »", s.name, p.name)));
            }
        }
        // La scène d'abord : à l'antenne, le moteur tient le fichier ouvert.
        let before = scenes.into_iter().find(uses);
        if let Some(s) = &before {
            let mut without = s.clone();
            without.items.retain(|i| !matches!(i.kind, ItemKind::Music { .. }));
            self.save_scene_inner(without, false)?;
        }
        let path = self.music_dir.join(file);
        if !path.is_file() || discard(&path) {
            return Ok(());
        }
        if let Some(s) = before {
            self.save_scene_inner(s, false)?;
        }
        Err(CommandError::new("musique", format!("« {file} » n'a pas pu être supprimée.")))
    }

    // -----------------------------------------------------------------------------------------
    // Session Twitch

    /// Vérifie le jeton, le renouvelle s'il est proche de son échéance, résout l'utilisateur et
    /// remet le tout au client Twitch.
    async fn ensure_session(&self) -> Result<(), SessionError> {
        let mut token: Token = match self.store.load_token() {
            Ok(Some(t)) => t,
            // Pas de jeton, ou coffre illisible : l'utilisateur doit se reconnecter.
            Ok(None) | Err(_) => return Err(SessionError::NotLoggedIn),
        };
        let soon = self.now().checked_add(self.settings.token_margin).unwrap_or_else(|| self.now());
        if token.expires_at <= soon {
            let http = self.http.as_ref().ok_or(SessionError::Failed(CommandError::reseau()))?;
            token = match refresh_and_store(&*self.store, http, &self.auth_url, &self.client_id()).await {
                Ok(t) => t,
                Err(AuthError::RefreshRejected | AuthError::NoStoredToken) => {
                    return Err(SessionError::NotLoggedIn)
                }
                Err(AuthError::StoreAfterRefresh(t)) => {
                    // Le jeton de renouvellement est à usage unique : on retente l'enregistrement.
                    let _ = self.store.store_token(&t);
                    t
                }
                Err(e) => return Err(SessionError::Failed(auth_error(&e))),
            };
        }
        let cached = lock(&self.user_id).clone();
        match cached {
            Some(id) => self.twitch.set_session(&token.access_token, &id),
            None => {
                self.twitch.set_session(&token.access_token, "");
                match self.twitch.get_user().await {
                    Ok(u) => {
                        *lock(&self.user_id) = Some(u.id.clone());
                        self.twitch.set_session(&token.access_token, &u.id);
                    }
                    Err(TwitchError::Unauthorized) => return Err(SessionError::NotLoggedIn),
                    Err(e) => return Err(SessionError::Failed(twitch_error(&e))),
                }
            }
        }
        Ok(())
    }

    fn session_to_command(e: SessionError) -> CommandError {
        match e {
            SessionError::NotLoggedIn => CommandError::non_connecte(),
            SessionError::Failed(c) => c,
        }
    }

    // -----------------------------------------------------------------------------------------
    // Diffusion

    /// Vrai si la tentative `id` n'est plus la tentative en cours non annulée.
    fn start_cancelled(&self, id: u64) -> bool {
        !matches!(*lock(&self.phase), Phase::Starting { id: i, cancelled: false } if i == id)
    }

    fn cancelled_error() -> CommandError {
        CommandError::new("demarrage_annule", "Le démarrage de la diffusion a été annulé.")
    }

    /// Commande `start_stream`. Un arrêt demandé pendant le démarrage l'annule : le moteur n'est
    /// alors jamais lancé.
    pub async fn start_stream(&self) -> Result<(), CommandError> {
        if self.channel_login().trim().is_empty() {
            return Err(CommandError::new(
                "chaine_absente",
                "Aucune chaîne Twitch n'est configurée : renseignez-la dans la configuration.",
            ));
        }
        let id = self.attempts.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut phase = lock(&self.phase);
            match *phase {
                Phase::Idle => *phase = Phase::Starting { id, cancelled: false },
                Phase::Starting { .. } => {
                    return Err(CommandError::new("demarrage_en_cours", "Le démarrage est déjà en cours."))
                }
                Phase::Live(_) => {
                    return Err(CommandError::new("deja_en_cours", "La diffusion est déjà en cours."))
                }
            }
        }
        let mut guard = StartGuard { phase: &self.phase, id, committed: false };
        self.ensure_session().await.map_err(Self::session_to_command)?;
        if self.start_cancelled(id) {
            return Err(Self::cancelled_error());
        }
        // Le profil de stream actif est renvoyé à Twitch par la tâche d'envoi : le direct ne l'attend pas.
        if lock(&self.profiles).active_profile().is_some_and(|p| !p.title.trim().is_empty()) {
            self.profile_wake.notify_one();
        }
        let key = self.authed(|t| t.get_stream_key()).await?;
        let cfg = StreamConfig {
            rtmp_url: self.settings.ingest_url.clone(),
            stream_key: key.expose().to_string(),
            bitrate_kbps: self.video_output().bitrate_kbps,
        };
        let secret = cfg.stream_key.clone();
        // Ordre des verrous : moteur puis phase. Le contrôle et le lancement se font sous le
        // verrou du moteur, donc `stop_stream` ne peut pas s'intercaler entre les deux.
        let mut engine = lock(&self.engine);
        if self.start_cancelled(id) {
            return Err(Self::cancelled_error());
        }
        engine.set_encoding(*lock(&self.encoding));
        engine.start_stream(cfg).map_err(|e| engine_error(&e, Some(&secret)))?;
        let now = self.now();
        *lock(&self.phase) = Phase::Live(now);
        // Le direct démarre : les comptes à rebours de la scène à l'antenne partent à pleine durée.
        lock(&self.countdown_run).start = Some(now);
        engine.set_countdown_start(Some(now));
        engine.tick_countdowns(now);
        guard.committed = true;
        Ok(())
    }

    /// Vrai pendant un démarrage ou une diffusion : l'enveloppe s'en sert pour demander une confirmation
    /// avant de fermer la fenêtre.
    pub fn is_streaming(&self) -> bool {
        !matches!(*lock(&self.phase), Phase::Idle)
    }

    /// Commande `stop_stream`. Pendant un démarrage, marque la tentative comme annulée.
    pub fn stop_stream(&self) {
        let mut engine = lock(&self.engine);
        engine.stop_stream();
        // Fin du direct : retour à la durée entière, figée.
        lock(&self.countdown_run).start = None;
        engine.set_countdown_start(None);
        engine.tick_countdowns(self.now());
        {
            let mut phase = lock(&self.phase);
            *phase = match *phase {
                Phase::Starting { id, .. } => Phase::Starting { id, cancelled: true },
                _ => Phase::Idle,
            };
        }
        *lock(&self.viewers) = None;
    }

    /// Appel Twitch authentifié : sur `Unauthorized`, un renouvellement du jeton puis un seul nouvel
    /// essai ; si Twitch refuse encore (jeton révoqué, ou émis avant l'ajout d'une portée, ce que
    /// Twitch signale par 401), le jeton enregistré et la session sont effacés : `get_status`
    /// donne alors `loggedIn: false` et l'interface propose la reconnexion.
    async fn authed<'a, T, Fut>(
        &'a self,
        call: impl Fn(&'a dyn TwitchApi) -> Fut,
    ) -> Result<T, CommandError>
    where
        Fut: std::future::Future<Output = Result<T, TwitchError>>,
    {
        let api: &'a dyn TwitchApi = &*self.twitch;
        match call(api).await {
            Err(TwitchError::Unauthorized) => {}
            other => return other.map_err(|e| twitch_error(&e)),
        }
        let refreshed = match self.http.as_ref() {
            Some(http) => {
                refresh_and_store(&*self.store, http, &self.auth_url, &self.client_id()).await
            }
            None => Err(AuthError::Network(String::new())),
        };
        let token = match refreshed {
            Ok(t) => t,
            Err(AuthError::StoreAfterRefresh(t)) => {
                let _ = self.store.store_token(&t);
                t
            }
            Err(AuthError::RefreshRejected | AuthError::NoStoredToken) => {
                self.invalidate_session();
                return Err(CommandError::non_connecte());
            }
            Err(e) => return Err(auth_error(&e)),
        };
        let uid = lock(&self.user_id).clone().unwrap_or_default();
        self.twitch.set_session(&token.access_token, &uid);
        match call(api).await {
            Err(TwitchError::Unauthorized) => {
                self.invalidate_session();
                Err(CommandError::non_connecte())
            }
            other => other.map_err(|e| twitch_error(&e)),
        }
    }

    fn client_id(&self) -> String {
        lock(&self.config).client_id.clone()
    }

    fn channel_login(&self) -> String {
        lock(&self.config).channel_login.clone()
    }

    /// Commande `update_config` : remplace l'identifiant client et la chaîne. Refusée pendant un
    /// démarrage ou un direct. Si l'identifiant change, la connexion est coupée proprement (jeton
    /// effacé, session du client Twitch vidée, tchat de l'iPad arrêté, code de connexion en cours
    /// oublié) : le jeton d'une autre application Twitch ne vaut rien pour la nouvelle.
    /// Renvoie vrai si la connexion a été coupée.
    pub async fn update_config(&self, new: Config) -> Result<bool, CommandError> {
        if self.is_streaming() {
            return Err(CommandError::new(
                "en_direct",
                "Arrêtez le direct avant de modifier l'identifiant ou la chaîne.",
            ));
        }
        let changed = lock(&self.config).client_id != new.client_id;
        if changed {
            self.invalidate_session();
            *lock(&self.login) = None;
            *lock(&self.pairing) = None;
            // Abandonner le runtime arrête le serveur et le flux (voir `Drop`).
            drop(self.chat_runtime.lock().await.take());
            self.twitch.set_client_id(&new.client_id);
        }
        *lock(&self.config) = new;
        Ok(changed)
    }

    /// Oublie la connexion : jeton enregistré, identifiant en cache et session du client Twitch.
    fn invalidate_session(&self) {
        let _ = self.store.clear_token();
        *lock(&self.user_id) = None;
        self.twitch.set_session("", "");
    }

    /// Affiche le programme dans une fenêtre enfant de `hwnd`, au rectangle donné (pixels physiques,
    /// zone cliente de `hwnd`) : cadre « Résultat » de la fenêtre principale ou fenêtre détachée. Journalisé.
    pub fn native_preview_attach(&self, hwnd: isize, x: i32, y: i32, width: u32, height: u32) -> Result<(), CommandError> {
        studio_engine::diag::info(&format!("aperçu natif : demande d'attache, {width}x{height} px en ({x}, {y})"));
        lock(&self.engine).native_preview_attach(hwnd, x, y, width, height).map_err(|e| {
            studio_engine::diag::error(&format!("aperçu natif : attache refusée : {e}"));
            engine_error(&e, None)
        })
    }

    /// Déplace, redimensionne ou masque l'affichage natif (rectangle en pixels physiques).
    pub fn native_preview_place(&self, x: i32, y: i32, width: u32, height: u32, visible: bool) {
        let _ = lock(&self.engine).native_preview_place(x, y, width, height, visible);
    }

    /// Vrai quand l'aperçu natif est dans sa fenêtre détachée (et non dans le cadre « Résultat »).
    pub fn preview_detached(&self) -> bool {
        self.preview_detached.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn set_preview_detached(&self, detached: bool) {
        self.preview_detached.store(detached, std::sync::atomic::Ordering::SeqCst);
    }

    /// Retire l'affichage natif ; à appeler avant la destruction de la fenêtre.
    pub fn native_preview_detach(&self) {
        lock(&self.engine).native_preview_detach();
    }

    pub fn native_preview_active(&self) -> bool {
        lock(&self.engine).native_preview_active()
    }

    /// Dernière position et taille de la fenêtre d'aperçu (lues sur disque au lancement).
    pub fn preview_window_geometry(&self) -> Option<PreviewWindowDto> {
        *lock(&self.window_geometry)
    }

    /// Retient la géométrie (mémoire seulement : appelée à chaque déplacement) ; `persist` l'écrit sur disque.
    pub fn remember_preview_window(&self, g: PreviewWindowDto, persist: bool) {
        if !g.is_sane() {
            return;
        }
        *lock(&self.window_geometry) = Some(g);
        if persist {
            let _ = std::fs::write(&self.window_path, serde_json::to_string(&g).unwrap_or_default());
        }
    }

    /// Commande `list_webcams` : caméras vues par libobs (dernière énumération) et choix enregistré.
    pub fn list_webcams(&self) -> WebcamsDto {
        let devices = lock(&self.engine).webcam_devices();
        let selected = lock(&self.webcam_pref).clone();
        let image = self.webcam_image_of(&selected).into();
        WebcamsDto { devices, selected, image }
    }

    /// Réglages d'image enregistrés pour la caméra donnée (neutres si aucun).
    fn webcam_image_of(&self, camera: &Option<String>) -> studio_core::webcam_image::WebcamImage {
        lock(&self.webcam_images).get(&camera_key(camera)).copied().unwrap_or_default()
    }

    /// Commande `set_webcam_image { brightness, contrast, warmth, tint }` : règle l'image de la caméra choisie (valeurs de
    /// -100 à 100, ramenées dans les bornes), tout de suite, en direct comme hors direct, sans reconstruire de scène.
    /// Enregistré par caméra ; tout à zéro efface l'entrée (et le fichier s'il ne reste rien).
    pub fn set_webcam_image(&self, brightness: i32, contrast: i32, warmth: i32, tint: i32) -> Result<(), CommandError> {
        let image = studio_core::webcam_image::WebcamImage { brightness, contrast, warmth, tint }.clamped();
        // Tenu jusqu'à l'écriture : un changement de profil ne s'intercale pas.
        let files = lock(&self.profile_files);
        lock(&self.engine).set_webcam_image(image);
        let key = camera_key(&lock(&self.webcam_pref));
        let map = {
            let mut map = lock(&self.webcam_images);
            if image.is_neutral() {
                map.remove(&key);
            } else {
                map.insert(key, image);
            }
            map.clone()
        };
        let image_path = files.image();
        let saved = if map.is_empty() {
            match std::fs::remove_file(&image_path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            let cams: serde_json::Map<String, serde_json::Value> = map
                .iter()
                .map(|(k, i)| (k.clone(), serde_json::json!({ "brightness": i.brightness, "contrast": i.contrast, "warmth": i.warmth, "tint": i.tint })))
                .collect();
            std::fs::write(&image_path, serde_json::json!({ "cameras": cams }).to_string())
        };
        saved.map_err(|_| CommandError::new("enregistrement", "Les réglages d'image n'ont pas pu être enregistrés sur le disque."))
    }

    /// Commande `set_webcam { name }` : choisit la caméra (`None` : automatique, caméra physique d'abord),
    /// reconstruit la scène à l'antenne et enregistre le choix. Le choix vaut pour toutes les scènes.
    pub fn set_webcam(&self, name: Option<String>) -> Result<(), CommandError> {
        let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
        if let Some(n) = &name {
            if n.chars().count() > 200 || n.chars().any(char::is_control) {
                return Err(CommandError::new("configuration_invalide", "Nom de caméra invalide."));
            }
        }
        // Tenu jusqu'à l'écriture : un changement de profil ne s'intercale pas.
        let files = lock(&self.profile_files);
        lock(&self.engine).set_webcam_device(name.clone()).map_err(|e| engine_error(&e, None))?;
        let webcam_path = files.webcam();
        let saved = match &name {
            Some(n) => std::fs::write(&webcam_path, serde_json::json!({ "name": n }).to_string()),
            None => match std::fs::remove_file(&webcam_path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        };
        *lock(&self.webcam_pref) = name.clone();
        // Chaque caméra a ses réglages : ceux de la nouvelle sont donnés au moteur.
        let image = self.webcam_image_of(&name);
        lock(&self.engine).set_webcam_image(image);
        saved.map_err(|_| CommandError::new("enregistrement", "Le choix de la caméra n'a pas pu être enregistré sur le disque."))
    }

    /// Commande `set_output_format { format }` : « 4:3 », « 16:9 » ou « 21:9 ». Refusée pendant un direct. Le moteur
    /// reconfigure sa vidéo et reconstruit la scène à l'antenne, le panneau du tchat est redessiné à la nouvelle
    /// taille, le choix est enregistré (16/9, le défaut, efface le fichier).
    pub fn set_output_format(&self, id: &str) -> Result<(), CommandError> {
        let Some(format) = studio_core::format::OutputFormat::from_id(id) else {
            return Err(CommandError::new("configuration_invalide", "Format de sortie inconnu : choisissez 4:3, 16:9 ou 21:9."));
        };
        if self.is_streaming() {
            return Err(CommandError::new("en_direct", "Arrêtez le direct avant de changer le format de l'image."));
        }
        if format == *lock(&self.output_format) {
            return Ok(());
        }
        lock(&self.engine).set_output_format(format).map_err(|e| engine_error(&e, None))?;
        *lock(&self.output_format) = format;
        self.overlay.set_canvas(format.size());
        self.overlay_wake.notify_one();
        self.save_output().map_err(|_| CommandError::new("enregistrement", "Le format de l'image n'a pas pu être enregistré sur le disque."))
    }

    /// Encodage du prochain direct.
    pub fn encoding(&self) -> Encoding {
        *lock(&self.encoding)
    }

    /// Commande `set_encoding { encoding }` : « qualite », « p4 » ou « p3 ». Refusée pendant un direct, appliquée au
    /// prochain démarrage.
    pub fn set_encoding(&self, id: &str) -> Result<(), CommandError> {
        let Some(encoding) = Encoding::from_id(id) else {
            return Err(CommandError::new("configuration_invalide", "Encodage inconnu : choisissez Qualité, Performance P4 ou Performance P3."));
        };
        if self.is_streaming() {
            return Err(CommandError::new("en_direct", "Arrêtez le direct avant de changer l'encodage."));
        }
        *lock(&self.encoding) = encoding;
        self.save_output().map_err(|_| CommandError::new("enregistrement", "L'encodage n'a pas pu être enregistré sur le disque."))
    }

    /// Réglages de la sortie vidéo.
    pub fn video_output(&self) -> VideoOutput {
        *lock(&self.video)
    }

    /// Commande `set_video_output { video }`. Pendant un direct, seule la luminosité HDR peut changer.
    pub fn set_video_output(&self, video: VideoOutput) -> Result<(), CommandError> {
        if !video.is_valid() {
            return Err(CommandError::new("configuration_invalide", "Réglage vidéo inconnu."));
        }
        if self.is_streaming() && (VideoOutput { hdr_brightness: video.hdr_brightness, ..self.video_output() }) != video {
            return Err(CommandError::new("en_direct", "Arrêtez le direct avant de changer la sortie vidéo."));
        }
        lock(&self.engine).set_video_output(video).map_err(|e| engine_error(&e, None))?;
        *lock(&self.video) = video;
        self.save_output().map_err(|_| CommandError::new("enregistrement", "Les réglages vidéo n'ont pas pu être enregistrés sur le disque."))
    }

    /// Commande `list_screens` : écrans allumés en ce moment et choix enregistré.
    pub fn list_screens(&self) -> ScreensDto {
        let devices = lock(&self.engine).screens().into_iter().map(Into::into).collect();
        ScreensDto { devices, selected: lock(&self.screen_pref).clone().map(Into::into) }
    }

    /// Commande `set_screen { id }` : choisit l'écran capté par toutes les scènes (`None` : écran principal), tout de
    /// suite, en direct comme hors direct. Le choix vaut pour tous les profils.
    pub fn set_screen(&self, id: Option<String>) -> Result<(), CommandError> {
        let screen = match id {
            None => None,
            Some(id) => {
                let found = lock(&self.engine).screens().into_iter().find(|s| s.id == id);
                Some(found.ok_or_else(|| CommandError::new("configuration_invalide", "Cet écran est éteint ou débranché."))?)
            }
        };
        lock(&self.engine).set_screen(screen.clone());
        *lock(&self.screen_pref) = screen;
        self.save_output().map_err(|_| CommandError::new("enregistrement", "Le choix de l'écran n'a pas pu être enregistré sur le disque."))
    }

    /// Écrit `sortie.json` : seuls les réglages hors défaut ; le fichier est effacé quand tous sont au défaut.
    fn save_output(&self) -> std::io::Result<()> {
        let format = *lock(&self.output_format);
        let encoding = self.encoding();
        let mut saved = serde_json::Map::new();
        if format != studio_core::format::OutputFormat::default() {
            saved.insert("format".into(), format.id().into());
        }
        if encoding != Encoding::default() {
            saved.insert("encodage".into(), encoding.id().into());
        }
        if self.video_output() != VideoOutput::default() {
            saved.insert("video".into(), serde_json::to_value(self.video_output())?);
        }
        if let Some(screen) = lock(&self.screen_pref).clone() {
            saved.insert("ecran".into(), screen.id.into());
            saved.insert("ecranNom".into(), screen.name.into());
        }
        if !saved.is_empty() {
            return std::fs::write(&self.format_path, serde_json::Value::Object(saved).to_string());
        }
        match std::fs::remove_file(&self.format_path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }

    /// Commande `get_stats` : lit le cache des spectateurs, sans aucun appel réseau.
    pub fn get_stats(&self) -> StatsDto {
        let engine = lock(&self.engine).stats();
        let started = match *lock(&self.phase) {
            Phase::Live(t) => Some(t),
            _ => None,
        };
        let viewers = if started.is_some() { *lock(&self.viewers) } else { None };
        snapshot(engine, viewers, started, self.now()).into()
    }

    /// Interroge Twitch et met le nombre de spectateurs en cache ; `None` hors diffusion, hors
    /// connexion ou en cas d'échec (jamais de chiffre périmé).
    pub async fn refresh_viewers(&self) {
        let before = *lock(&self.phase);
        let value = if matches!(before, Phase::Live(_)) && self.ensure_session().await.is_ok() {
            self.authed(|t| t.get_viewer_count()).await.ok().flatten()
        } else {
            None
        };
        // Écrit seulement si c'est encore la même diffusion : un arrêt pendant l'appel ne doit pas
        // laisser un chiffre périmé.
        let phase = lock(&self.phase);
        if *phase == before {
            *lock(&self.viewers) = value;
        }
    }

    /// Lance l'interrogation périodique des spectateurs (production : toutes les 30 s). La tâche
    /// s'arrête d'elle-même quand le coeur est abandonné. À appeler depuis un runtime Tokio.
    pub fn spawn_viewer_poll(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let weak: Weak<AppCore> = Arc::downgrade(self);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(every).await;
                let Some(app) = weak.upgrade() else { break };
                app.refresh_viewers().await;
            }
        })
    }

    /// Commande `get_status`. `loggedIn` vaut faux sans jeton ou si le renouvellement est refusé ;
    /// une panne réseau passagère ne déconnecte pas.
    pub async fn get_status(&self) -> StatusDto {
        let logged_in = match self.ensure_session().await {
            Ok(()) => true,
            Err(SessionError::NotLoggedIn) => false,
            Err(SessionError::Failed(_)) => true,
        };
        let (webcam_present, issues) = {
            let engine = lock(&self.engine);
            (engine.webcam_present(), engine.source_issues())
        };
        let streaming = matches!(*lock(&self.phase), Phase::Live(_));
        let book = lock(&self.book);
        StatusDto {
            streaming,
            webcam_present,
            logged_in,
            current_scene: book.current.clone(),
            preview_detached: self.preview_detached(),
            output_format: lock(&self.output_format).id().to_string(),
            warning: {
                // Fichiers de scènes, démarrage (profils), puis sources qui ne produiront rien (caméra, micro, écran).
                let parts: Vec<String> = book.warning.iter().chain(&self.startup_warning).cloned().chain(issues).collect();
                if parts.is_empty() { None } else { Some(parts.join(" ")) }
            },
        }
    }

    // -----------------------------------------------------------------------------------------
    // Connexion par code d'appareil

    /// Commande `login_start`.
    pub async fn login_start(&self) -> Result<DeviceCodeDto, CommandError> {
        if self.client_id().trim().is_empty() {
            return Err(CommandError::new(
                "configuration",
                "L'identifiant client Twitch est manquant dans la configuration.",
            ));
        }
        let http = self.http.as_ref().ok_or_else(CommandError::reseau)?;
        let device = start_device_flow(http, &self.auth_url, &self.client_id())
            .await
            .map_err(|e| auth_error(&e))?;
        let now = self.now();
        let interval = Duration::from_secs(device.interval_secs.max(1));
        let dto = DeviceCodeDto {
            user_code: device.user_code.clone(),
            verification_uri: device.verification_uri.clone(),
        };
        *lock(&self.login) = Some(PendingLogin {
            deadline: now.checked_add(Duration::from_secs(device.expires_in_secs)).unwrap_or(now),
            next_poll_at: now.checked_add(interval).unwrap_or(now),
            interval,
            polling: false,
            device,
        });
        Ok(dto)
    }

    /// Commande `login_poll`. L'intervalle de Twitch est respecté : une interrogation trop
    /// précoce répond `pending` sans appel réseau. Sans connexion en cours : `expired`.
    pub async fn login_poll(&self) -> Result<LoginPollDto, CommandError> {
        let poll = |state| Ok(LoginPollDto { state });
        let device = {
            let mut guard = lock(&self.login);
            let now = self.now();
            let Some(p) = guard.as_mut() else { return poll(LoginState::Expired) };
            if now >= p.deadline {
                *guard = None;
                return poll(LoginState::Expired);
            }
            if now < p.next_poll_at || p.polling {
                return poll(LoginState::Pending);
            }
            // Le client HTTP est vérifié avant de marquer l'interrogation en cours.
            if self.http.is_none() {
                return Err(CommandError::reseau());
            }
            p.polling = true;
            p.device.clone()
        };
        let mut poll_guard = PollGuard { login: &self.login, armed: true };
        let http = self.http.as_ref().ok_or_else(CommandError::reseau)?;
        let result = poll_device_flow(http, &self.auth_url, &self.client_id(), &device).await;
        poll_guard.armed = false;
        match self.settle_poll(result) {
            Settled::Granted(token) => {
                self.complete_login(token).await?;
                Ok(LoginPollDto { state: LoginState::Done })
            }
            Settled::Reply(r) => r,
        }
    }

    /// Met à jour la connexion en cours après un sondage (sans `await`, le verrou n'est pas tenu
    /// pendant l'attente réseau).
    fn settle_poll(&self, result: Result<PollResult, AuthError>) -> Settled {
        let reply = |state| Settled::Reply(Ok(LoginPollDto { state }));
        let now = self.now();
        let mut guard = lock(&self.login);
        match result {
            Ok(PollResult::Granted(token)) => {
                *guard = None;
                Settled::Granted(token)
            }
            Ok(r @ (PollResult::Pending | PollResult::SlowDown)) => {
                if let Some(p) = guard.as_mut() {
                    if matches!(r, PollResult::SlowDown) {
                        p.interval += Duration::from_secs(5);
                    }
                    p.polling = false;
                    p.next_poll_at = now.checked_add(p.interval).unwrap_or(now);
                }
                reply(LoginState::Pending)
            }
            Ok(PollResult::Denied) => {
                *guard = None;
                reply(LoginState::Denied)
            }
            Ok(PollResult::Expired) => {
                *guard = None;
                reply(LoginState::Expired)
            }
            Err(e) => {
                if let Some(p) = guard.as_mut() {
                    p.polling = false;
                    p.next_poll_at = now.checked_add(p.interval).unwrap_or(now);
                }
                Settled::Reply(Err(auth_error(&e)))
            }
        }
    }

    /// Vérifie le compte AVANT d'enregistrer le jeton ; en cas de refus, la session précédente du
    /// client Twitch est rétablie et l'ancien jeton reste en place.
    async fn complete_login(&self, token: Token) -> Result<(), CommandError> {
        let previous = self.store.load_token().ok().flatten();
        let previous_uid = lock(&self.user_id).clone().unwrap_or_default();
        let restore = || match &previous {
            Some(t) => self.twitch.set_session(&t.access_token, &previous_uid),
            None => self.twitch.set_session("", ""),
        };
        self.twitch.set_session(&token.access_token, "");
        let user = match self.twitch.get_user().await {
            Ok(u) => u,
            Err(e) => {
                restore();
                return Err(twitch_error(&e));
            }
        };
        let wanted = self.channel_login().trim().to_lowercase();
        if !wanted.is_empty() && wanted != user.login {
            // Ne jamais diffuser sur une autre chaîne que celle de la configuration.
            restore();
            return Err(CommandError::new(
                "compte_different",
                format!(
                    "Le compte connecté ({}) n'est pas la chaîne configurée ({wanted}) : reconnectez-vous avec le bon compte.",
                    user.login
                ),
            ));
        }
        if let Err(e) = self.store.store_token(&token) {
            restore();
            return Err(auth_error(&e));
        }
        *lock(&self.user_id) = Some(user.id.clone());
        self.twitch.set_session(&token.access_token, &user.id);
        // Un profil resté sans envoi (reconnexion demandée, ou Twitch injoignable) repart avec le nouveau jeton.
        if self.profile_send_pending() {
            self.profile_wake.notify_one();
        }
        Ok(())
    }

    // -----------------------------------------------------------------------------------------
    // Tchat

    /// Démarre le tchat de l'iPad (idempotent) : serveur sur l'adresse du réseau local, jeton de
    /// jumelage neuf à chaque lancement, catalogue de badges (son échec n'est pas fatal) et flux
    /// des messages. Renvoie l'adresse à ouvrir et son code QR.
    pub async fn start_chat(&self) -> Result<ChatPairingDto, CommandError> {
        let mut runtime = self.chat_runtime.lock().await;
        if runtime.is_some() {
            return self.chat_pairing();
        }
        self.ensure_session().await.map_err(Self::session_to_command)?;
        let host = self.settings.chat_host.or_else(lan_address).ok_or_else(|| {
            CommandError::new(
                "tchat_reseau",
                "Aucune adresse sur le réseau local : connectez le poste au même réseau que l'iPad.",
            )
        })?;
        let addr = SocketAddr::new(host, self.settings.chat_port);
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|_| {
            CommandError::new(
                "tchat_port",
                format!("Le port {} est déjà utilisé : fermez l'autre programme.", self.settings.chat_port),
            )
        })?;
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(self.settings.chat_port);
        let token = generate_token();
        // Catalogue de badges : un échec laisse un catalogue vide, le tchat marche sans images.
        let catalog = self.chat_backend.badge_catalog().await.unwrap_or_default();
        self.overlay.set_badge_urls(catalog.clone());
        self.chat_state.set_badge_catalog(catalog);
        let url = pairing_url(&host.to_string(), port, &token);
        let pairing = ChatPairingDto { qr_svg: qr_svg(&url), url };
        let state = self.chat_state.clone();
        let serve = tokio::spawn({
            let state = state.clone();
            async move {
                let _ = serve_listener(listener, state, token).await;
            }
        });
        let pump = tokio::spawn(pump(self.chat_backend.open_stream(), state));
        *runtime = Some(ChatRuntime { serve, pump });
        *lock(&self.pairing) = Some(pairing.clone());
        Ok(pairing)
    }

    /// Commande `chat_pairing` : adresse et code QR, une fois le tchat démarré.
    pub fn chat_pairing(&self) -> Result<ChatPairingDto, CommandError> {
        lock(&self.pairing)
            .clone()
            .ok_or_else(|| CommandError::new("tchat_inactif", "Le tchat de l'iPad n'est pas démarré."))
    }
}
