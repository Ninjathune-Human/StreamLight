//! Moteur libobs (Windows uniquement), via `libobs-wrapper` 10.0.2 et `libobs-simple` 9.0.1.
//!
//! STATUT : écrit d'après le code source des crates (signatures lues dans les archives
//! publiées), mais NON COMPILÉ dans le bac à sable Linux. La compilation et l'exécution restent
//! à vérifier sur Windows (CI, tâche 12, porte humaine). Voir orchestrator/DECISIONS.md.
//! Les binaires OBS (libobs.dll, plugins, données) doivent être présents à côté de
//! l'exécutable au lancement ; ce module ne les télécharge pas.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use libobs_simple::output::streaming::ObsContextStreamingExt;
use libobs_wrapper::context::ObsContext;
use libobs_wrapper::data::audio::{AudioMixMask, LinearVolume};
use libobs_wrapper::data::properties::types::ObsListItemValue;
use libobs_wrapper::data::properties::{ObsProperty, ObsPropertyObject};
use libobs_wrapper::data::object::ObsObjectTrait;
use libobs_wrapper::data::output::{
    ObsOutputRef, ObsOutputStatisticsExt, ObsOutputTrait, OutputBitrateSampler,
};
use libobs_wrapper::data::video::ObsVideoInfoBuilder;
use libobs_wrapper::display::{MiscDisplayTrait, ObsDisplayCreationData, ObsDisplayRef, ShowHideTrait, WindowPositionTrait};
use libobs_wrapper::enums::{ObsAlignment, ObsBoundsType, ObsLogLevel};
use libobs_wrapper::logger::ObsLogger;
use libobs_wrapper::graphics::Vec2;
use libobs_wrapper::runtime::ObsRuntime;
use libobs_wrapper::scenes::{ObsSceneItemRef, ObsSceneRef, ObsTransformInfoBuilder, SceneItemTrait};
use libobs_wrapper::signals::SignalReceiver;
use libobs_wrapper::sources::{AudioMonitoringType, ObsFaderScale, ObsFilterRef, ObsMediaSourceExt, ObsPeakMeterType, ObsSourceAudioExt, ObsSourceRef, ObsSourceTrait, ObsVolumeMeter, VolumeMeterFrame};
use libobs_wrapper::utils::{ObsError, ObsPath, SourceInfo};
use studio_core::countdown::Countdown;
use studio_core::scene::{ItemKind, Scene, SceneItem};

use crate::audio::{level_from_db, pick_audio_device, selectable_names, MeterDiag, MeterEvent};
use crate::camera::{CameraStep, SharedCamera};
use crate::diag;
use crate::preview::{item_scale, SizeLog};
use crate::select::{pick_avatar_window, pick_monitor_preferred, pick_webcam_preferred, screens, Device, Screen};
use studio_core::format::VideoOutput;
use crate::{clamp_volume, to_canvas_rect, AudioChannel, Encoding, EngineError, EngineStats, StreamConfig, StreamEngine};

/// Intervalle des images clés du direct, en secondes (recommandation de Twitch).
const KEYFRAME_INTERVAL_SEC: i64 = 2;
/// Période des lignes de journal sur les images en retard pendant le direct.
const FRAMES_LOG_PERIOD: std::time::Duration = std::time::Duration::from_secs(60);
/// Canal de sortie libobs qui porte la scène active.
const SCENE_CHANNEL: u32 = 0;

// La CI de la tâche 12 doit vérifier la création des sources à l'exécution (ids dshow_input,
// image_source, wasapi_* ; clés file et device_id), pas seulement `cargo check`.
// TODO(gate-windows) : identifiants de sources OBS et clés de réglages non confirmés par les
// crates (seul "monitor_capture" apparaît dans libobs-simple). Valeurs issues du fonctionnement
// habituel d'OBS Studio sous Windows ; à vérifier à l'exécution.
const SRC_SCREEN: &str = "monitor_capture";
const SRC_WEBCAM: &str = "dshow_input";
const SRC_MEDIA: &str = "ffmpeg_source";
const SRC_COLOR: &str = "color_source";
const SRC_IMAGE: &str = "image_source";
const SRC_MIC: &str = "wasapi_input_capture";
const SRC_DESKTOP: &str = "wasapi_output_capture";
/// Capture de fenêtre (win-capture) et incrustation (obs-filters, version 2) du calque Avatar.
const SRC_WINDOW: &str = "window_capture";
const FILTER_CHROMA_KEY: &str = "chroma_key_filter_v2";
/// Méthode « Windows Graphics Capture » de window_capture (0 auto, 1 BitBlt, 2 WGC) : seule à voir une fenêtre de
/// navigateur accélérée.
const WINDOW_METHOD_WGC: i64 = 2;

/// Valeur de la méthode « Windows Graphics Capture » de monitor_capture (0 auto, 1 DXGI, 2 WGC).
/// libobs-simple 9.0.1 la fixe d'abord avant d'ajouter la source, à cause d'un écran noir connu.
const CAPTURE_METHOD_WGC: i64 = 2;

type SourceItem = ObsSceneItemRef<ObsSourceRef>;

/// Envoie la sortie de libobs (modules chargés, erreurs de sources) dans le journal du moteur.
#[derive(Debug)]
struct JournalLogger;

impl ObsLogger for JournalLogger {
    fn log(&mut self, level: ObsLogLevel, msg: String) {
        diag::log(&format!("libobs {level}"), &msg);
    }
}

/// Liste les valeurs de texte d'une propriété de type liste (périphériques, moniteurs).
fn list_devices(source: &ObsSourceRef, key: &str) -> Result<Vec<Device>, ObsError> {
    let props = source.get_properties()?;
    let mut out = Vec::new();
    if let Some(ObsProperty::List(list)) = props.get(key) {
        for it in list.items() {
            if let ObsListItemValue::String(id) = it.value() {
                out.push(Device { name: it.name().clone(), id: id.clone(), disabled: *it.disabled() });
            }
        }
    }
    Ok(out)
}

fn describe(devices: &[Device]) -> String {
    if devices.is_empty() {
        return "aucun".to_string();
    }
    devices.iter().map(|d| format!("\"{}\"", d.name)).collect::<Vec<_>>().join(", ")
}

fn channel_index(ch: AudioChannel) -> usize {
    match ch {
        AudioChannel::Mic => 0,
        AudioChannel::Desktop => 1,
        AudioChannel::Music => 2,
        AudioChannel::Voice => 3,
    }
}

fn backend(e: ObsError) -> EngineError {
    EngineError::Backend(e.to_string())
}

/// Une scène libobs construite pour une définition `Scene`.
struct Slot {
    scene: ObsSceneRef,
    /// Définition actuellement représentée ; `None` si la construction a échoué.
    def: Option<Scene>,
    mic: Option<SourceItem>,
    desktop: Option<SourceItem>,
    /// Sortie Windows choisie pour le Vocal (seconde capture de sortie) ; `None` sans choix ou sortie absente.
    voice: Option<SourceItem>,
    /// Musique de la scène (une source `ffmpeg_source` audio propre à la scène, active seulement à l'antenne).
    music: Option<SourceItem>,
    /// Élément du tchat à l'antenne (source image partagée, au-dessus de tout).
    chat: Option<SourceItem>,
    /// Image du pseudo de l'alerte de sub (source image partagée, au-dessus du tchat, sous la vidéo de l'alerte).
    alert_name: Option<SourceItem>,
    /// Vidéo de l'alerte de sub (source partagée, au-dessus du pseudo, sous le volet de transition).
    alert: Option<SourceItem>,
    /// Éléments Écran et Webcam de la scène (rang parmi les éléments visibles, élément, miroir) : ce que le Glissement
    /// déplace.
    slide_items: Vec<(usize, SourceItem, bool)>,
    /// Captures d'écran de la scène, moniteur sur lequel elles sont réglées et avertissement éventuel.
    screens: Vec<ObsSourceRef>,
    /// Conversion HDR vers SDR posée sur chaque capture, dès que sa luminosité n'est plus au neutre.
    hdr_filters: Vec<ObsFilterRef>,
    screen_id: String,
    screen_issue: Option<String>,
    /// Vrai quand le Glissement a déplacé des éléments : ils retrouvent leur place enregistrée à la prochaine mise à
    /// l'antenne.
    slid: bool,
    /// Élément du volet de transition (source partagée, tout en haut).
    transition: Option<SourceItem>,
    /// Élément du volet de transition dessiné par shader (source native partagée, tout en haut, transparente hors transition).
    transition_shader: Option<SourceItem>,
    /// Fonds dessinés par shader de la scène (une source native chacun) : l'enchaînement du thème leur est redonné à chaque
    /// changement du réglage.
    shader_bgs: Vec<(i64, String, ObsSourceRef)>,
    /// Piscine des emotes animées (GIF) : un élément par source partagée, masqué tant qu'il n'est pas utilisé.
    chat_emotes: Vec<SourceItem>,
    /// Textes de la scène (Texte et Compte à rebours), dessinés par le moteur de texte de StreamLight et posés en image.
    /// Les comptes à rebours sont redessinés par `update_countdowns` : seul le texte change, jamais le style ni la largeur.
    texts: Vec<TextLayer>,
    /// Couleur de texte du thème du fond de la scène (texte sans couleur propre).
    theme_color: Option<String>,
    /// Sources qui ne produiront rien (périphérique absent), en français, pour l'interface.
    issues: Vec<String>,
    /// Capture du calque Avatar qui attend encore la fenêtre de la page avatar : `tick_countdowns` la recherche
    /// chaque seconde tant que la scène est à l'antenne.
    avatar_pending: Option<ObsSourceRef>,
}

/// Un texte de la scène : l'élément image qui le montre et de quoi le redessiner.
struct TextLayer {
    item: SourceItem,
    /// Début du nom des deux fichiers PNG alternés de ce calque.
    stem: String,
    countdown: Option<Countdown>,
    style: studio_core::text_style::TextStyle,
    color: [u8; 3],
    frame: crate::text::TextFrame,
    /// Texte actuellement dessiné (un compte à rebours n'est redessiné que s'il change).
    shown: RefCell<String>,
}

pub struct ObsEngine {
    context: ObsContext,
    slots: HashMap<String, Slot>,
    /// Positions de départ du Glissement, appliquées à la prochaine scène mise à l'antenne avant qu'elle n'apparaisse.
    slide_start: Vec<studio_core::slide::Frame>,
    /// Une ligne de journal par glissement en cas d'échec d'un placement (le tick est de 20 ms).
    slide_warned: bool,
    /// Clé du slot actuellement envoyé en sortie.
    current: Option<String>,
    output: Option<ObsOutputRef>,
    sampler: RefCell<OutputBitrateSampler>,
    stream_counter: u32,
    /// Compteurs d'images au démarrage du direct, et instant de la dernière ligne de journal qui en donne l'écart.
    frames_start: Option<crate::obs_stats::FrameCounters>,
    frames_logged_at: std::cell::Cell<Instant>,
    mic: f32,
    desktop: f32,
    voice: f32,
    music: f32,
    /// Dossier des musiques de l'utilisateur.
    music_dir: Option<std::path::PathBuf>,
    /// Dossier des images des textes, et prochain fichier (`false` : `-a`, `true` : `-b`) de chaque calque.
    text_dir: Option<std::path::PathBuf>,
    text_next: RefCell<HashMap<String, bool>>,
    last_error: Option<String>,
    /// Faux quand la dernière scène à webcam n'a trouvé aucune caméra.
    webcam_found: Cell<bool>,
    /// Caméra choisie par l'utilisateur (nom) et dernière liste vue.
    webcam_pref: Option<String>,
    webcam_names: RefCell<Vec<String>>,
    /// Écran choisi par l'utilisateur (`None` : écran principal) et source qui sert à lister les écrans.
    screen_pref: Option<Screen>,
    screen_probe: RefCell<Option<ObsSourceRef>>,
    /// Affichage natif du programme (fenêtre d'aperçu), s'il y en a un.
    native_display: Option<ObsDisplayRef>,
    /// Dernier rectangle placé (x, y, largeur, hauteur) et visibilité de l'affichage natif.
    native_rect: Option<(i32, i32, u32, u32)>,
    native_visible: bool,
    /// Journal des redimensionnements de la fenêtre native, limité (une ligne par 500 ms au plus).
    native_size_log: SizeLog,
    /// UNE source webcam pour toutes les scènes (une caméra DirectShow ne s'ouvre qu'une fois) : chaque
    /// scène qui en a besoin y ajoute cette même source, la caméra reste ouverte d'une scène à l'autre.
    webcam_src: RefCell<Option<ObsSourceRef>>,
    camera: RefCell<SharedCamera>,
    /// Avertissements de la configuration de la caméra, recopiés dans chaque scène qui la réutilise.
    webcam_issues: RefCell<Vec<String>>,
    /// Micro et son du bureau : une source partagée par toutes les scènes (comme la webcam), donc un
    /// seul périphérique, un seul état muet et un seul indicateur de niveau.
    mic_src: RefCell<Option<ObsSourceRef>>,
    desktop_src: RefCell<Option<ObsSourceRef>>,
    /// Avertissements de chaque source audio (micro, bureau), recopiés dans les scènes qui la réutilisent.
    audio_issues: RefCell<[Vec<String>; 4]>,
    mic_pref: Option<String>,
    /// Sortie choisie pour le Vocal (`None` : aucune source), source partagée par toutes les scènes, et noms proposés.
    voice_pref: Option<String>,
    voice_src: RefCell<Option<ObsSourceRef>>,
    output_names: RefCell<Vec<String>>,
    /// Thèmes d'écrans d'attente connus (boucles vidéo des éléments `Background`).
    themes: Vec<studio_core::theme::Theme>,
    /// Départ des comptes à rebours (voir `StreamEngine::set_countdown_start`).
    countdown_start: Option<SystemTime>,
    mic_names: RefCell<Vec<String>>,
    /// Tchat à l'antenne : état et animation (logique pure), source image partagée par toutes les scènes, image
    /// courante. Aucune lecture de fichier à moitié écrit : l'application alterne deux fichiers.
    chat_layer: crate::chat_layer::ChatLayer,
    chat_src: RefCell<Option<ObsSourceRef>>,
    /// Volet des transitions : UNE source vidéo (alpha) pour toutes les scènes, ajoutée en dernier donc au-dessus de
    /// tout, tchat compris ; relancée par `play_transition`, elle s'efface seule à la fin de la vidéo.
    transition_src: RefCell<Option<ObsSourceRef>>,
    /// Volet des transitions dessinées par shader : UNE source native (`shader_source`, mode 3) pour toutes les scènes,
    /// et l'effet qu'elle utilise actuellement.
    shader_transition_src: RefCell<Option<ObsSourceRef>>,
    shader_transition_effect: RefCell<String>,
    /// Mode du volet shader en cours (3 Faisceau, 4 Rubans, 5 Vent de sable, 6 Éclat de soleil) : voir `studio_core::shader::transition_mode`.
    shader_transition_mode: Cell<i64>,
    /// Enchaînement entre compositions du thème Faisceau, donné aux fonds shader par leurs réglages.
    theme_chain: Cell<studio_core::shader::Chain>,
    /// Dossiers des shaders livrés (ressources de l'installateur, dossier `shaders/`), par ordre de préférence.
    shader_dirs: Vec<std::path::PathBuf>,
    /// Alerte de sub : UNE source vidéo (alpha, avec son) et UNE source image (le pseudo) pour toutes les scènes,
    /// placées dans le cadre de l'alerte (contenu et centré) ; géométrie du manifeste, fichier du pseudo en cours.
    alert_src: RefCell<Option<ObsSourceRef>>,
    alert_name_src: RefCell<Option<ObsSourceRef>>,
    alert_layout: Option<(studio_core::alert::Grid, studio_core::alert::GridRect)>,
    /// Réglages d'image de la webcam de la caméra choisie, et le filtre « color_filter » posé sur la source webcam
    /// partagée à la première valeur non neutre (pas de retrait public dans libobs-wrapper : il reste posé, aux valeurs
    /// neutres, ce qui laisse l'image inchangée).
    webcam_image: studio_core::webcam_image::WebcamImage,
    webcam_filter: RefCell<Option<ObsFilterRef>>,
    /// Taille du canevas de sortie : celle du format choisi (16/9 au départ), changée par `set_output_format`.
    canvas: (u32, u32),
    /// Définition envoyée, images par seconde et luminosité HDR.
    video: VideoOutput,
    /// Encodage du prochain direct.
    encoding: Encoding,
    chat_file: Option<std::path::PathBuf>,
    /// Piscine de sources GIF partagées (`MAX_EMOTE_SLOTS`), fichier posé sur chacune, et emotes demandées.
    chat_emote_srcs: RefCell<Vec<ObsSourceRef>>,
    chat_emote_files: Vec<Option<std::path::PathBuf>>,
    chat_emotes: Vec<crate::chat_layer::ChatEmoteSlot>,
    /// Coupure des canaux : micro, bureau, musique.
    muted: [bool; 4],
    /// Volmètres : micro, bureau, et celui de la musique de la scène à l'antenne (recréé à chaque changement de scène).
    meters: RefCell<[Option<(ObsVolumeMeter, SignalReceiver<VolumeMeterFrame>)>; 4]>,
    last_levels: [f32; 4],
    meter_diag: RefCell<[MeterDiag; 4]>,
    started: Instant,
}

impl Drop for ObsEngine {
    fn drop(&mut self) {
        // L'affichage natif doit disparaître avant le contexte (et avant sa fenêtre).
        StreamEngine::native_preview_detach(self);
        self.camera.borrow_mut().release();
        *self.webcam_src.borrow_mut() = None;
        *self.transition_src.borrow_mut() = None;
        *self.shader_transition_src.borrow_mut() = None;
        *self.alert_src.borrow_mut() = None;
        *self.alert_name_src.borrow_mut() = None;
        *self.webcam_filter.borrow_mut() = None;
    }
}

impl ObsEngine {
    /// Réglages vidéo de libobs : composition à la taille du canevas, réduite à la définition envoyée.
    fn video_info(canvas: (u32, u32), video: VideoOutput) -> libobs_wrapper::data::video::ObsVideoInfo {
        let (width, height) = video.size(canvas);
        ObsVideoInfoBuilder::new()
            .base_width(canvas.0)
            .base_height(canvas.1)
            .output_width(width)
            .output_height(height)
            .fps_num(video.fps)
            .fps_den(1)
            .build()
    }

    /// Règle l'encodeur vidéo de la sortie avant son démarrage, en une seule mise à jour : intervalle des images clés
    /// et, en Performance P4 ou P3 avec NVENC, les réglages allégés (clés de `plugins/obs-nvenc/nvenc-properties.c`
    /// d'OBS 32.1.0 ; x264 et les autres encodeurs ne les reçoivent pas, leur « preset » n'a pas les mêmes valeurs).
    fn set_encoder_settings(&self, output: &ObsOutputRef) -> Result<(), EngineError> {
        let encoder = output
            .attached_video_encoder()
            .map_err(backend)?
            .ok_or_else(|| EngineError::Backend("aucun encodeur vidéo".into()))?;
        let mut settings = self.context.data().map_err(backend)?;
        let mut update = settings.bulk_update().set_int("keyint_sec", KEYFRAME_INTERVAL_SEC);
        if self.encoding != Encoding::Quality && encoder.id().to_string().contains("nvenc") {
            update = update.set_string("preset", self.encoding.id()).set_string("multipass", "disabled").set_bool("lookahead", false);
        }
        update.apply().map_err(backend)?;
        encoder.update_settings(settings).map_err(backend)
    }

    /// Démarre libobs (une seule instance par processus).
    pub fn new() -> Result<Self, EngineError> {
        let canvas = studio_core::format::OutputFormat::default().size();
        let video = Self::video_info(canvas, VideoOutput::default());
        // Journal : un fichier tournant dans %APPDATA%\obs-leger\logs, sans secret (voir `diag`).
        let log_dir = diag::default_dir();
        let log_path = log_dir.as_deref().and_then(|d| diag::init(d).ok());
        let mut builder = ObsContext::builder().set_video_info(video);
        if log_path.is_some() {
            builder = builder.set_logger(Box::new(JournalLogger));
        }
        // Dossier de réglages des modules : un dossier de l'application plutôt que le dossier courant.
        if let Some(dir) = log_dir.as_deref().and_then(|d| d.parent()).map(|p| p.join("obs-config")) {
            if std::fs::create_dir_all(&dir).is_ok() {
                builder = builder.set_module_config_path(ObsPath::new(&dir.to_string_lossy()));
            }
        }
        diag::info("démarrage de libobs");
        let context = match builder.start() {
            Ok(c) => c,
            Err(e) => {
                diag::error(&format!("libobs n'a pas démarré : {e}"));
                return Err(backend(e));
            }
        };
        diag::info(&format!(
            "libobs démarré (version {}), journal : {}",
            context.get_version().unwrap_or_default(),
            log_path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "indisponible".to_string())
        ));
        // Source native des thèmes et transitions dessinés par shader (voir `shader_source`).
        crate::shader_source::register();
        Ok(Self {
            context,
            slots: HashMap::new(),
            slide_start: Vec::new(),
            slide_warned: false,
            current: None,
            output: None,
            sampler: RefCell::new(OutputBitrateSampler::new()),
            stream_counter: 0,
            frames_start: None,
            frames_logged_at: std::cell::Cell::new(Instant::now()),
            mic: 1.0,
            desktop: 1.0,
            voice: 1.0,
            music: 1.0,
            music_dir: None,
            text_dir: None,
            text_next: RefCell::new(HashMap::new()),
            last_error: None,
            webcam_found: Cell::new(true),
            webcam_pref: None,
            webcam_names: RefCell::new(Vec::new()),
            screen_pref: None,
            screen_probe: RefCell::new(None),
            native_display: None,
            native_rect: None,
            native_visible: false,
            native_size_log: SizeLog::default(),
            webcam_src: RefCell::new(None),
            camera: RefCell::new(SharedCamera::default()),
            webcam_issues: RefCell::new(Vec::new()),
            mic_src: RefCell::new(None),
            desktop_src: RefCell::new(None),
            audio_issues: RefCell::new([Vec::new(), Vec::new(), Vec::new(), Vec::new()]),
            mic_pref: None,
            voice_pref: None,
            voice_src: RefCell::new(None),
            output_names: RefCell::new(Vec::new()),
            themes: Vec::new(),
            countdown_start: None,
            mic_names: RefCell::new(Vec::new()),
            chat_layer: crate::chat_layer::ChatLayer::new(),
            chat_src: RefCell::new(None),
            transition_src: RefCell::new(None),
            shader_transition_src: RefCell::new(None),
            shader_transition_effect: RefCell::new(String::new()),
            shader_transition_mode: Cell::new(3),
            theme_chain: Cell::new(studio_core::shader::Chain::default()),
            shader_dirs: {
                let mut dirs = Vec::new();
                if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("shaders"))) {
                    dirs.push(dir);
                }
                dirs.push(std::path::PathBuf::from("shaders"));
                dirs
            },
            alert_src: RefCell::new(None),
            alert_name_src: RefCell::new(None),
            alert_layout: None,
            webcam_image: studio_core::webcam_image::WebcamImage::default(),
            webcam_filter: RefCell::new(None),
            canvas,
            video: VideoOutput::default(),
            encoding: Encoding::default(),
            chat_file: None,
            chat_emote_srcs: RefCell::new(Vec::new()),
            chat_emote_files: vec![None; crate::chat_layer::MAX_EMOTE_SLOTS],
            chat_emotes: Vec::new(),
            muted: [false; 4],
            meters: RefCell::new([None, None, None, None]),
            last_levels: [0.0; 4],
            meter_diag: RefCell::new([MeterDiag::default(), MeterDiag::default(), MeterDiag::default(), MeterDiag::default()]),
            started: Instant::now(),
        })
    }

    /// Dernière erreur non remontée par l'interface du trait (volume, arrêt).
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Met à jour le texte des comptes à rebours de la scène active.
    pub fn update_countdowns(&mut self, now: SystemTime) -> Result<(), EngineError> {
        let Some(key) = self.current.clone() else { return Ok(()) };
        let Some(slot) = self.slots.get(&key) else { return Ok(()) };
        for layer in &slot.texts {
            let Some(countdown) = &layer.countdown else { continue };
            let shown = countdown.display(self.countdown_start, now);
            if *layer.shown.borrow() == shown {
                continue;
            }
            let path = self.draw_text(&layer.stem, &shown, &layer.style, layer.color, layer.frame.width)?;
            self.set_text_file(layer.item.inner_source(), &path)?;
            *layer.shown.borrow_mut() = shown;
        }
        Ok(())
    }

    /// Dessine un texte avec le moteur de texte de StreamLight (le même que la vue Plan), l'écrit dans le fichier alterné
    /// du calque (jamais de fichier lu à moitié écrit) et rend son chemin.
    fn draw_text(&self, stem: &str, text: &str, style: &studio_core::text_style::TextStyle, color: [u8; 3], width: u32) -> Result<std::path::PathBuf, EngineError> {
        let dir = self.text_dir.clone().unwrap_or_else(|| std::env::temp_dir().join("obs-leger-textes"));
        let out = {
            let mut r = studio_chat_render::shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner());
            crate::text::render_text(&mut r, &crate::text::TextDraw { text, style, color, width, canvas_height: self.canvas.1 })
        };
        let second = {
            let mut next = self.text_next.borrow_mut();
            let flag = next.entry(stem.to_string()).or_insert(false);
            let current = *flag;
            *flag = !current;
            current
        };
        crate::text::write_text_png(&dir, stem, second, &out.image).map_err(EngineError::Backend)
    }

    /// Pointe la source image d'un texte sur ce fichier PNG (changer la valeur recharge l'image sur-le-champ).
    fn set_text_file(&self, src: &ObsSourceRef, path: &std::path::Path) -> Result<(), EngineError> {
        let mut data = self.context.data().map_err(backend)?;
        data.bulk_update().set_string("file", path.to_string_lossy().into_owned()).apply().map_err(backend)?;
        src.update_settings(data).map_err(backend)
    }

    /// Calque Texte ou Compte à rebours : image dessinée à la taille exacte du cadre (largeur du cadre, hauteur du
    /// texte), posée à son coin haut gauche à l'échelle 1, sans cadrage par libobs : jamais agrandie ni réduite.
    /// `image_source` : mêmes clés que le tchat (`file`, `unload` faux, `linear_alpha` faux).
    #[allow(clippy::too_many_arguments)]
    fn add_text(&self, slot: &mut Slot, name: String, stem: String, it: &SceneItem, text: String, style: &studio_core::text_style::TextStyle, countdown: Option<Countdown>) -> Result<(), EngineError> {
        let (style, frame) = {
            let mut r = studio_chat_render::shared_text_renderer().lock().unwrap_or_else(|e| e.into_inner());
            (crate::text::effective_style(&mut r, &text, style, it.transform, self.canvas), crate::text::text_frame(it.transform, self.canvas))
        };
        let color = studio_core::text_style::resolve_color(&style, slot.theme_color.as_deref());
        let path = self.draw_text(&stem, &text, &style, color, frame.width)?;
        let mut settings = self.context.data().map_err(backend)?;
        settings
            .bulk_update()
            .set_string("file", path.to_string_lossy().into_owned())
            .set_bool("unload", false)
            .set_bool("linear_alpha", false)
            .apply()
            .map_err(backend)?;
        let item = self.add_source(&mut slot.scene, SRC_IMAGE, name, Some(settings)).map_err(backend)?;
        let info = ObsTransformInfoBuilder::new()
            .set_pos(Vec2::new(frame.x as f32, frame.y as f32))
            .set_scale(Vec2::new(1.0, 1.0))
            .set_bounds_type(ObsBoundsType::None)
            .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
            .build(self.canvas.0, self.canvas.1);
        item.set_transform_info(&info).map_err(backend)?;
        slot.texts.push(TextLayer { item, stem, countdown, style, color, frame, shown: RefCell::new(text) });
        Ok(())
    }

    fn device_settings(&self) -> Result<libobs_wrapper::data::ObsData, EngineError> {
        let mut data = self.context.data().map_err(backend)?;
        data.bulk_update().set_string("device_id", "default").apply().map_err(backend)?;
        Ok(data)
    }

    /// Choisit la clé du slot à (re)construire pour `s` sans toucher à la scène en sortie.
    fn pick_key(&self, s: &Scene) -> String {
        let alt = format!("{}#2", s.name);
        for key in [&s.name, &alt] {
            if let Some(slot) = self.slots.get(key) {
                if slot.def.as_ref().is_some_and(|d| d.same_content(s)) {
                    return key.clone();
                }
            }
        }
        if self.current.as_deref() == Some(s.name.as_str()) {
            alt
        } else {
            s.name.clone()
        }
    }

    fn add_source(
        &self,
        scene: &mut ObsSceneRef,
        id: &str,
        name: String,
        settings: Option<libobs_wrapper::data::ObsData>,
    ) -> Result<SourceItem, ObsError> {
        scene.add_new_source(SourceInfo::new(id, name, settings, None))
    }

    fn place(&self, item: &SourceItem, t: &studio_core::scene::Transform, mirror: bool) -> Result<(), EngineError> {
        self.place_bounded(item, t, mirror, ObsBoundsType::ScaleInner)
    }

    /// Comme `place`, avec le mode de cadrage voulu (`Stretch` : l'image remplit la boîte, sans conserver ses proportions).
    fn place_bounded(&self, item: &SourceItem, t: &studio_core::scene::Transform, mirror: bool, bounds: ObsBoundsType) -> Result<(), EngineError> {
        let rect = to_canvas_rect(*t, self.canvas.0, self.canvas.1);
        self.place_rect(item, rect, mirror, bounds)
    }

    /// Place un élément à un rectangle en pixels du canevas, sans le borner (le Glissement sort du cadre).
    fn place_rect(&self, item: &SourceItem, rect: (f32, f32, f32, f32), mirror: bool, bounds: ObsBoundsType) -> Result<(), EngineError> {
        let (x, y, w, h) = rect;
        let info = ObsTransformInfoBuilder::new()
            .set_pos(Vec2::new(x, y))
            .set_scale({
                let (sx, sy) = item_scale(mirror);
                Vec2::new(sx, sy)
            })
            .set_bounds(Vec2::new(w, h))
            .set_bounds_type(bounds)
            // « Couvrir » (ScaleOuter) : ce qui dépasse de la boîte est rogné, l'image reste centrée.
            .set_crop_to_bounds(bounds == ObsBoundsType::ScaleOuter)
            .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
            .build(self.canvas.0, self.canvas.1);
        item.set_transform_info(&info).map_err(backend)
    }

    /// Place les éléments Écran et Webcam du slot `key` aux rectangles donnés (fractions du cadre, non bornées).
    fn slide_place(&mut self, key: &str, frames: &[studio_core::slide::Frame]) {
        let (w, h) = (self.canvas.0 as f32, self.canvas.1 as f32);
        let mut failed = None;
        if let Some(slot) = self.slots.get(key) {
            for f in frames {
                let Some((_, item, mirror)) = slot.slide_items.iter().find(|(i, _, _)| *i == f.index) else { continue };
                let r = f.rect;
                let rect = ((r.x * w).round(), (r.y * h).round(), (r.w * w).round(), (r.h * h).round());
                if let Err(e) = self.place_rect(item, rect, *mirror, ObsBoundsType::ScaleInner) {
                    failed = Some(e);
                }
            }
        }
        if let Some(slot) = self.slots.get_mut(key) {
            slot.slid = true;
        }
        if let Some(e) = failed {
            if !self.slide_warned {
                self.slide_warned = true;
                diag::warn(&format!("glissement : placement d'un élément impossible : {e}"));
            }
        }
    }

    /// Avant la mise à l'antenne du slot `key` : applique les positions de départ du Glissement, ou rend leur place
    /// enregistrée aux éléments qu'un glissement précédent avait déplacés.
    fn apply_slide_start(&mut self, key: &str) {
        let start = std::mem::take(&mut self.slide_start);
        if !start.is_empty() {
            self.slide_place(key, &start);
            return;
        }
        let Some(slot) = self.slots.get(key) else { return };
        if !slot.slid {
            return;
        }
        let Some(def) = slot.def.as_ref() else { return };
        // La scène donnée au moteur ne contient que des éléments visibles : le rang est celui de `def.items`.
        let rest: Vec<studio_core::slide::Frame> = slot
            .slide_items
            .iter()
            .filter_map(|(i, _, _)| def.items.get(*i).map(|it| studio_core::slide::Frame { index: *i, rect: it.transform.clamped() }))
            .collect();
        self.slide_place(key, &rest);
        if let Some(slot) = self.slots.get_mut(key) {
            slot.slid = false;
        }
    }

    fn populate(&self, slot: &mut Slot, key: &str, s: &Scene) -> Result<(), EngineError> {
        slot.scene.clear().map_err(backend)?;
        slot.mic = None;
        slot.desktop = None;
        slot.voice = None;
        slot.music = None;
        slot.chat = None;
        slot.transition = None;
        slot.transition_shader = None;
        slot.shader_bgs.clear();
        slot.alert_name = None;
        slot.alert = None;
        slot.chat_emotes.clear();
        slot.texts.clear();
        slot.theme_color = studio_core::theme::background_text_color(&s.items, &self.themes).map(str::to_string);
        slot.issues.clear();
        slot.avatar_pending = None;
        slot.slide_items.clear();
        slot.screens.clear();
        slot.hdr_filters.clear();
        slot.screen_id.clear();
        slot.screen_issue = None;
        slot.slid = false;
        diag::info(&format!("scène « {} » : construction ({} éléments)", s.name, s.items.len()));
        for (i, it) in s.items.iter().enumerate() {
            self.add_item(slot, key, i, it)?;
        }
        self.configure_screens(slot);
        self.apply_hdr(slot);
        slot.mic = Some(self.audio_item(slot, key, false)?);
        slot.desktop = Some(self.audio_item(slot, key, true)?);
        // Le Vocal vient après le bureau : sa liste de sorties vient de la source du bureau. Un échec ne bloque pas la scène.
        match self.voice_item(slot, key) {
            Ok(item) => slot.voice = item,
            Err(e) => diag::warn(&format!("scène « {key} » : Vocal indisponible : {e}")),
        }
        // Le tchat est ajouté en dernier : au-dessus de tout. Un échec ne fait pas échouer la scène.
        if let Err(e) = self.add_chat(slot, key) {
            diag::warn(&format!("scène « {key} » : tchat à l'antenne indisponible : {e}"));
        }
        // Puis ses emotes animées, au-dessus du panneau : même repli, jamais bloquant.
        if let Err(e) = self.add_chat_emotes(slot, key) {
            diag::warn(&format!("scène « {key} » : emotes animées du tchat indisponibles : {e}"));
        }
        // Puis l'alerte de sub : le pseudo, et au-dessus la vidéo (qui cache sa pose et son retrait). Jamais bloquant.
        if let Err(e) = self.add_alert_name(slot, key) {
            diag::warn(&format!("scène « {key} » : pseudo de l'alerte indisponible : {e}"));
        }
        if let Err(e) = self.add_alert(slot, key) {
            diag::warn(&format!("scène « {key} » : vidéo de l'alerte indisponible : {e}"));
        }
        // Enfin le volet des transitions, au-dessus de tout (le tchat et l'alerte restent dessous). Jamais bloquant.
        if let Err(e) = self.add_transition(slot, key) {
            diag::warn(&format!("scène « {key} » : volet de transition indisponible : {e}"));
        }
        if let Err(e) = self.add_shader_transition(slot, key) {
            diag::warn(&format!("scène « {key} » : volet de transition par shader indisponible : {e}"));
        }
        Ok(())
    }

    /// Réglages d'une source native de shader : mode (0 démarrage, 1 pause, 2 fin, 3 volet), taille du canevas, effet.
    fn shader_settings(&self, mode: i64, effect: &str) -> Result<libobs_wrapper::data::ObsData, EngineError> {
        let mut settings = self.context.data().map_err(backend)?;
        settings
            .bulk_update()
            .set_int(crate::shader_source::KEY_MODE, mode)
            .set_int(crate::shader_source::KEY_WIDTH, i64::from(self.canvas.0))
            .set_int(crate::shader_source::KEY_HEIGHT, i64::from(self.canvas.1))
            .set_string(crate::shader_source::KEY_EFFECT, effect.to_string())
            .set_int(crate::shader_source::KEY_CHAIN, self.theme_chain.get().shader_value())
            .apply()
            .map_err(backend)?;
        Ok(settings)
    }

    /// Lit et enregistre le texte d'un effet (corps partagé inséré dans `faisceau.effect`) pour le rendu des sources.
    fn ensure_shader_effect(&self, effect: &str) -> Result<(), String> {
        let text = crate::shader_state::load_effect_text(&self.shader_dirs, effect);
        let outcome = text.as_ref().map(|_| ()).map_err(Clone::clone);
        crate::shader_state::register_effect_text(effect, text);
        outcome
    }

    /// Volet des transitions par shader : source native partagée, ajoutée au-dessus de tout, plein cadre. Elle ne
    /// dessine rien hors transition (mode 3 sans avancement). Taille remise à jour à chaque construction (format).
    fn add_shader_transition(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        let effect = self.shader_transition_effect.borrow().clone();
        let effect = if effect.is_empty() { "faisceau".to_string() } else { effect };
        let shared = self.shader_transition_src.borrow().clone();
        let item = match shared {
            Some(src) => {
                let item = slot.scene.add(src.clone()).map_err(backend)?;
                src.update_settings(self.shader_settings(self.shader_transition_mode.get(), &effect)?).map_err(backend)?;
                item
            }
            None => {
                let settings = self.shader_settings(self.shader_transition_mode.get(), &effect)?;
                let item = self.add_source(&mut slot.scene, crate::shader_source::SOURCE_ID, "transition-shader".to_string(), Some(settings)).map_err(backend)?;
                *self.shader_transition_src.borrow_mut() = Some(item.inner_source().clone());
                *self.shader_transition_effect.borrow_mut() = effect;
                diag::info(&format!("scène « {key} » : source du volet de transition par shader créée"));
                item
            }
        };
        self.place_bounded(&item, &studio_core::scene::Transform::FULL, false, ObsBoundsType::Stretch)?;
        slot.transition_shader = Some(item);
        Ok(())
    }

    /// Donne au shader le premier compte à rebours de la scène à l'antenne (visible : l'application ne transmet pas les
    /// calques masqués), ou rien. Le rendu calcule lui-même le temps restant à chaque image.
    fn sync_shader_countdown(&self) {
        let first = self.current.as_ref().and_then(|k| self.slots.get(k)).and_then(|s| s.texts.iter().find_map(|t| t.countdown.as_ref()));
        match first {
            Some(countdown) => crate::shader_state::global().set_countdown(Some(countdown.duration), self.countdown_start),
            None => crate::shader_state::global().set_countdown(None, None),
        }
    }

    /// Volet des transitions : `ffmpeg_source` partagée (clés lues dans libobs 32.1.0, `obs-ffmpeg-source.c`, comme pour
    /// le Fond) : pas de boucle, `hw_decode` faux (le décodage matériel ne rend pas la couche alpha du VP9),
    /// `restart_on_activate` et `close_when_inactive` faux (la source reste ouverte d'une scène à l'autre : la lecture
    /// ne repart pas à la coupe), `clear_on_media_end` vrai (image vide, donc transparente, une fois la vidéo finie).
    /// Posée plein cadre, étirée. Le fichier n'est donné qu'à `play_transition` : sans lui la source ne montre rien.
    fn add_transition(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        let shared = self.transition_src.borrow().clone();
        let item = match shared {
            Some(src) => slot.scene.add(src).map_err(backend)?,
            None => {
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_bool("is_local_file", true)
                    .set_string("local_file", "")
                    .set_bool("looping", false)
                    .set_bool("hw_decode", false)
                    .set_bool("restart_on_activate", false)
                    .set_bool("close_when_inactive", false)
                    .set_bool("clear_on_media_end", true)
                    .apply()
                    .map_err(backend)?;
                let item = self.add_source(&mut slot.scene, SRC_MEDIA, "transition".to_string(), Some(settings)).map_err(backend)?;
                *self.transition_src.borrow_mut() = Some(item.inner_source().clone());
                diag::info(&format!("scène « {key} » : source du volet de transition créée"));
                item
            }
        };
        self.place_bounded(&item, &studio_core::scene::Transform::FULL, false, ObsBoundsType::ScaleOuter)?;
        slot.transition = Some(item);
        Ok(())
    }

    /// Cadre de l'alerte dans le canevas actuel : contenu et centré, jamais rogné (voir `studio_core::alert::Frame`).
    fn alert_frame(&self) -> Option<(studio_core::alert::Frame, studio_core::alert::GridRect)> {
        self.alert_layout.map(|(grid, rect)| (studio_core::alert::Frame::for_canvas(self.canvas, grid), rect))
    }

    /// Image du pseudo de l'alerte : `image_source` partagée (comme le tchat), vide au départ (rien n'est dessiné sans
    /// fichier), posée à taille réelle au rectangle du cartouche, sans mise à l'échelle par libobs.
    fn add_alert_name(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        let Some((frame, rect)) = self.alert_frame() else { return Ok(()) };
        let shared = self.alert_name_src.borrow().clone();
        let item = match shared {
            Some(src) => slot.scene.add(src).map_err(backend)?,
            None => {
                let mut settings = self.context.data().map_err(backend)?;
                settings.bulk_update().set_string("file", "").set_bool("unload", false).set_bool("linear_alpha", false).apply().map_err(backend)?;
                let item = self.add_source(&mut slot.scene, SRC_IMAGE, "alerte-pseudo".to_string(), Some(settings)).map_err(backend)?;
                *self.alert_name_src.borrow_mut() = Some(item.inner_source().clone());
                diag::info(&format!("scène « {key} » : source du pseudo de l'alerte créée"));
                item
            }
        };
        let (x, y, _, _) = frame.rect_px(rect);
        let info = ObsTransformInfoBuilder::new()
            .set_pos(Vec2::new(x as f32, y as f32))
            .set_scale(Vec2::new(1.0, 1.0))
            .set_bounds_type(ObsBoundsType::None)
            .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
            .build(self.canvas.0, self.canvas.1);
        item.set_transform_info(&info).map_err(backend)?;
        slot.alert_name = Some(item);
        Ok(())
    }

    /// Vidéo de l'alerte : `ffmpeg_source` partagée, mêmes réglages que le volet des transitions (pas de boucle, pas de
    /// décodage matériel qui perdrait la couche alpha, la lecture ne repart pas d'une scène à l'autre, image vide donc
    /// transparente à la fin), mais AVEC le son : toutes les pistes de mixage, comme le micro et la musique, et
    /// l'écoute par le streamer (monitoring, `set_monitoring_type`, API sûre du wrapper) vers le périphérique d'écoute
    /// de libobs. Posée dans son cadre (ScaleInner : contenue, centrée, jamais rognée). Le fichier n'est donné qu'à
    /// `play_alert`.
    fn add_alert(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        let Some((frame, _)) = self.alert_frame() else { return Ok(()) };
        let shared = self.alert_src.borrow().clone();
        let item = match shared {
            Some(src) => slot.scene.add(src).map_err(backend)?,
            None => {
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_bool("is_local_file", true)
                    .set_string("local_file", "")
                    .set_bool("looping", false)
                    .set_bool("hw_decode", false)
                    .set_bool("restart_on_activate", false)
                    .set_bool("close_when_inactive", false)
                    .set_bool("clear_on_media_end", true)
                    .apply()
                    .map_err(backend)?;
                let item = self.add_source(&mut slot.scene, SRC_MEDIA, "alerte".to_string(), Some(settings)).map_err(backend)?;
                match item.inner_source().set_audio_mixes(AudioMixMask::all()) {
                    Ok(()) => {}
                    Err(e) => diag::error(&format!("alerte : pistes de mixage non réglées : {e}")),
                }
                match item.inner_source().set_monitoring_type(AudioMonitoringType::MonitorOnly) {
                    Ok(()) => diag::info("alerte : écoute seule activée (le son part à l'antenne par la capture du bureau, une seule fois)"),
                    Err(e) => diag::warn(&format!("alerte : écoute par le streamer impossible : {e}")),
                }
                *self.alert_src.borrow_mut() = Some(item.inner_source().clone());
                diag::info(&format!("scène « {key} » : source vidéo de l'alerte créée"));
                item
            }
        };
        let t = studio_core::scene::Transform {
            x: frame.x as f32 / self.canvas.0 as f32,
            y: frame.y as f32 / self.canvas.1 as f32,
            w: frame.w as f32 / self.canvas.0 as f32,
            h: frame.h as f32 / self.canvas.1 as f32,
        };
        self.place_bounded(&item, &t, false, ObsBoundsType::ScaleInner)?;
        slot.alert = Some(item);
        Ok(())
    }

    /// Piscine d'emotes animées : `MAX_EMOTE_SLOTS` sources image partagées par toutes les scènes (créées par la
    /// première), chacune ajoutée masquée à la scène, au-dessus du panneau. `image_source` fait avancer les GIF
    /// lui-même (`image_source_tick`) : aucun redessin de notre côté. Le libobs-wrapper 10.0.2 n'offre pas de scène
    /// imbriquée sûre : ce sont des éléments frères du panneau, déplacés par le même calcul (`place_emotes`).
    fn add_chat_emotes(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        for i in 0..crate::chat_layer::MAX_EMOTE_SLOTS {
            let shared = self.chat_emote_srcs.borrow().get(i).cloned();
            let item = match shared {
                Some(src) => slot.scene.add(src).map_err(backend)?,
                None => {
                    let mut settings = self.context.data().map_err(backend)?;
                    settings
                        .bulk_update()
                        .set_string("file", self.chat_emote_files[i].as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
                        .set_bool("unload", false)
                        .set_bool("linear_alpha", false)
                        .apply()
                        .map_err(backend)?;
                    let item = self.add_source(&mut slot.scene, SRC_IMAGE, format!("tchat-emote-{i}"), Some(settings)).map_err(backend)?;
                    self.chat_emote_srcs.borrow_mut().push(item.inner_source().clone());
                    if i == 0 {
                        diag::info(&format!("scène « {key} » : sources des emotes animées créées"));
                    }
                    item
                }
            };
            if let Err(e) = item.set_visible(false) {
                diag::warn(&format!("tchat : emote {i} : masquage impossible : {e}"));
            }
            slot.chat_emotes.push(item);
        }
        Ok(())
    }

    /// Pose les emotes animées de la scène donnée d'après les positions calculées (pixels du canevas, mises à
    /// l'échelle de leur rectangle) ; les éléments en trop sont masqués.
    fn place_chat_emotes(&self, slot_items: &[SourceItem], placed: &[crate::chat_layer::PlacedEmote]) {
        for (i, item) in slot_items.iter().enumerate() {
            match placed.get(i) {
                Some(p) => {
                    let info = ObsTransformInfoBuilder::new()
                        .set_pos(Vec2::new(p.x.round(), p.y.round()))
                        .set_scale(Vec2::new(1.0, 1.0))
                        .set_bounds(Vec2::new(p.width, p.height))
                        .set_bounds_type(ObsBoundsType::ScaleInner)
                        .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
                        .build(self.canvas.0, self.canvas.1);
                    if let Err(e) = item.set_transform_info(&info) {
                        diag::warn(&format!("tchat : placement de l'emote {i} impossible : {e}"));
                    }
                    if let Err(e) = item.set_visible(true) {
                        diag::warn(&format!("tchat : affichage de l'emote {i} impossible : {e}"));
                    }
                }
                None => {
                    if let Err(e) = item.set_visible(false) {
                        diag::warn(&format!("tchat : masquage de l'emote {i} impossible : {e}"));
                    }
                }
            }
        }
    }

    /// Source image du tchat : UNE source pour toutes les scènes (comme la webcam), la même image partout.
    /// Clés lues dans libobs 32.1.0 (`plugins/image-source/image-source.c`) : `file` (chemin ; changer la valeur
    /// recharge l'image sur-le-champ), `unload` (faux : l'image reste en mémoire) et `linear_alpha` (faux, alpha
    /// prémultiplié standard). L'élément est posé à taille réelle (échelle 1, sans bornes) : le panneau est
    /// rendu à sa taille finale par l'application, jamais agrandi.
    fn add_chat(&self, slot: &mut Slot, key: &str) -> Result<(), EngineError> {
        let shared = self.chat_src.borrow().clone();
        let item = match shared {
            Some(src) => slot.scene.add(src).map_err(backend)?,
            None => {
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_string("file", self.chat_file.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default())
                    .set_bool("unload", false)
                    .set_bool("linear_alpha", false)
                    .apply()
                    .map_err(backend)?;
                let item = self.add_source(&mut slot.scene, SRC_IMAGE, "tchat".to_string(), Some(settings)).map_err(backend)?;
                *self.chat_src.borrow_mut() = Some(item.inner_source().clone());
                diag::info(&format!("scène « {key} » : source du tchat créée"));
                item
            }
        };
        slot.chat = Some(item);
        Ok(())
    }

    /// Pose l'élément du tchat de la scène donnée d'après l'image d'animation (position en pixels du canevas, à
    /// taille réelle, visible ou non).
    fn place_chat(&self, item: &SourceItem, frame: &crate::chat_layer::ChatFrame) {
        let info = ObsTransformInfoBuilder::new()
            .set_pos(Vec2::new((frame.rect.x * self.canvas.0 as f32).round(), (frame.rect.y * self.canvas.1 as f32).round()))
            .set_scale(Vec2::new(1.0, 1.0))
            .set_bounds_type(ObsBoundsType::None)
            .set_alignment(ObsAlignment::LEFT | ObsAlignment::TOP)
            .build(self.canvas.0, self.canvas.1);
        if let Err(e) = item.set_transform_info(&info) {
            diag::warn(&format!("tchat : placement impossible : {e}"));
        }
        if let Err(e) = item.set_visible(frame.visible) {
            diag::warn(&format!("tchat : affichage impossible : {e}"));
        }
    }

    /// Applique l'état courant du tchat à la scène à l'antenne.
    fn apply_chat_frame(&mut self, now: Instant) -> bool {
        let frame = self.chat_layer.frame(now);
        if let Some(slot) = self.current.as_ref().and_then(|k| self.slots.get(k)) {
            if let Some(item) = slot.chat.as_ref() {
                self.place_chat(item, &frame);
            }
            // Les emotes suivent le panneau du même décalage, glissement compris.
            let placed = crate::chat_layer::place_emotes(&frame, &self.chat_emotes, self.canvas);
            self.place_chat_emotes(&slot.chat_emotes, &placed);
        }
        frame.moving
    }

    /// Micro (`desktop` faux) ou son du bureau : la première scène crée la source, les suivantes y
    /// ajoutent la même, sans rouvrir le périphérique.
    fn audio_item(&self, slot: &mut Slot, key: &str, desktop: bool) -> Result<SourceItem, EngineError> {
        let (cell, id, label, name, none_message, index) = if desktop {
            (&self.desktop_src, SRC_DESKTOP, "son du bureau", format!("{key}::bureau"), "Aucune sortie audio n'a été trouvée pour le son du bureau.", 1)
        } else {
            (&self.mic_src, SRC_MIC, "micro", format!("{key}::micro"), "Aucun micro n'a été trouvé : branchez-en un ou vérifiez Windows.", 0)
        };
        let shared = cell.borrow().clone();
        if let Some(src) = shared {
            diag::info(&format!("scène « {key} » : {label} partagé réutilisé"));
            let item = slot.scene.add(src).map_err(|e| self.failed(label, e))?;
            slot.issues.extend(self.audio_issues.borrow()[index].iter().cloned());
            return Ok(item);
        }
        let settings = self.device_settings()?;
        let item = self.add_source(&mut slot.scene, id, name, Some(settings)).map_err(|e| self.failed(label, e))?;
        let mut issues = Vec::new();
        self.route_audio(&item, label, none_message, &mut issues);
        if !desktop {
            self.configure_microphone(item.inner_source(), false, &mut issues);
        }
        slot.issues.extend(issues.iter().cloned());
        self.audio_issues.borrow_mut()[index] = issues;
        let src = item.inner_source().clone();
        if self.muted[index] {
            let _ = src.set_muted(true);
        }
        match src.create_volume_meter(ObsFaderScale::Iec, ObsPeakMeterType::SamplePeak) {
            Ok(meter) => {
                let rx = meter.on_update();
                diag::info(&format!("{label} : indicateur de niveau branché, {} canaux", meter.channel_count()));
                // Les mesures sont rangées par `levels`, appelée depuis le même fil que le reste du moteur.
                self.meters.borrow_mut()[index] = Some((meter, rx));
                self.meter_diag.borrow_mut()[index].opened(self.started.elapsed().as_millis() as u64);
            }
            Err(e) => diag::warn(&format!("{label} : indicateur de niveau indisponible : {e}")),
        }
        *cell.borrow_mut() = Some(src);
        Ok(item)
    }

    /// Sortie audio choisie pour le Vocal : une seconde capture de sortie, partagée par toutes les scènes (un seul
    /// périphérique, un seul état muet, un seul indicateur). Sans choix, aucune source. Une sortie absente (casque
    /// éteint) donne un avertissement sans bloquer la scène et sans repli sur la sortie par défaut, qui doublerait le jeu.
    fn voice_item(&self, slot: &mut Slot, key: &str) -> Result<Option<SourceItem>, EngineError> {
        let Some(wanted) = self.voice_pref.clone() else { return Ok(None) };
        let shared = self.voice_src.borrow().clone();
        if let Some(src) = shared {
            diag::info(&format!("scène « {key} » : vocal partagé réutilisé"));
            let item = slot.scene.add(src).map_err(|e| self.failed("vocal", e))?;
            slot.issues.extend(self.audio_issues.borrow()[3].iter().cloned());
            return Ok(Some(item));
        }
        // Les sorties sont lues sur la source du bureau (même type de source, même liste de périphériques).
        let devices = match self.desktop_src.borrow().as_ref() {
            Some(src) => list_devices(src, "device_id").unwrap_or_else(|e| {
                diag::warn(&format!("vocal : liste des sorties illisible : {e}"));
                Vec::new()
            }),
            None => Vec::new(),
        };
        diag::info(&format!("vocal : sorties vues par libobs : {}", describe(&devices)));
        *self.output_names.borrow_mut() = selectable_names(&devices);
        let (picked, _missing) = pick_audio_device(&devices, Some(wanted.as_str()));
        let Some(index) = picked else {
            diag::warn(&format!("vocal : la sortie choisie \"{wanted}\" est absente, aucune source Vocal"));
            slot.issues.push(format!("La sortie Vocal choisie ({wanted}) est absente : le Vocal reprendra quand elle reviendra."));
            self.audio_issues.borrow_mut()[3] = Vec::new();
            return Ok(None);
        };
        let id = devices[index].id.clone();
        diag::info(&format!("vocal : sortie réglée sur \"{id}\""));
        let mut settings = self.context.data().map_err(backend)?;
        settings.bulk_update().set_string("device_id", id.as_str()).apply().map_err(backend)?;
        let item = self.add_source(&mut slot.scene, SRC_DESKTOP, format!("{key}::vocal"), Some(settings)).map_err(|e| self.failed("vocal", e))?;
        let mut issues = Vec::new();
        self.route_audio(&item, "vocal", "Aucune sortie audio n'a été trouvée pour le Vocal.", &mut issues);
        slot.issues.extend(issues.iter().cloned());
        self.audio_issues.borrow_mut()[3] = issues;
        let src = item.inner_source().clone();
        if self.muted[3] {
            let _ = src.set_muted(true);
        }
        match src.create_volume_meter(ObsFaderScale::Iec, ObsPeakMeterType::SamplePeak) {
            Ok(meter) => {
                let rx = meter.on_update();
                diag::info(&format!("vocal : indicateur de niveau branché, {} canaux", meter.channel_count()));
                self.meters.borrow_mut()[3] = Some((meter, rx));
                self.meter_diag.borrow_mut()[3].opened(self.started.elapsed().as_millis() as u64);
            }
            Err(e) => diag::warn(&format!("vocal : indicateur de niveau indisponible : {e}")),
        }
        *self.voice_src.borrow_mut() = Some(src);
        Ok(Some(item))
    }

    /// Règle le périphérique du micro d'après le choix de l'utilisateur ; sans choix, le défaut de Windows.
    /// `force` réécrit le réglage même sans choix (retour à « Automatique »).
    fn configure_microphone(&self, src: &ObsSourceRef, force: bool, issues: &mut Vec<String>) {
        let devices = list_devices(src, "device_id").unwrap_or_else(|e| {
            diag::warn(&format!("micro : liste des périphériques illisible : {e}"));
            Vec::new()
        });
        diag::info(&format!("micro : périphériques vus par libobs : {}", describe(&devices)));
        *self.mic_names.borrow_mut() = selectable_names(&devices);
        let (picked, missing) = pick_audio_device(&devices, self.mic_pref.as_deref());
        if missing {
            let wanted = self.mic_pref.clone().unwrap_or_default();
            diag::warn(&format!("micro : le micro choisi \"{wanted}\" est absent, repli sur le micro par défaut"));
            issues.push(format!("Le micro choisi ({wanted}) est absent : repli sur le micro par défaut."));
        }
        if picked.is_none() && !missing && !force {
            return;
        }
        let id = picked.map(|i| devices[i].id.clone()).unwrap_or_else(|| "default".to_string());
        diag::info(&format!("micro : périphérique réglé sur \"{id}\""));
        let result = self.context.data().and_then(|mut data| {
            data.bulk_update().set_string("device_id", id.as_str()).apply()?;
            src.update_settings(data)
        });
        if let Err(e) = result {
            diag::error(&format!("micro : réglage du périphérique refusé : {e}"));
            issues.push("Le micro choisi n'a pas pu être réglé.".to_string());
        }
    }

    /// Journalise l'échec de création d'une source et le transmet.
    fn failed(&self, what: &str, e: ObsError) -> EngineError {
        diag::error(&format!("source {what} : création impossible : {e}"));
        backend(e)
    }

    /// Envoie la source audio vers toutes les pistes de mixage (la sortie lit la piste 1), liste les
    /// périphériques que libobs voit et signale s'il n'y en a aucun.
    fn route_audio(&self, item: &SourceItem, what: &str, none_message: &str, issues: &mut Vec<String>) {
        let src = item.inner_source();
        match src.set_audio_mixes(AudioMixMask::all()) {
            Ok(()) => {
                let mixes = src.audio_mixes().map(|m| m.bits()).unwrap_or(0);
                diag::info(&format!("source {what} créée, pistes de mixage : {mixes:#x}"));
            }
            Err(e) => {
                diag::error(&format!("source {what} : pistes de mixage non réglées : {e}"));
                issues.push(format!("Le {what} n'est pas relié à la sortie audio."));
            }
        }
        match list_devices(src, "device_id") {
            Ok(devices) => {
                diag::info(&format!("source {what} : périphériques vus par libobs : {}", describe(&devices)));
                if !devices.iter().any(|d| !d.disabled && !d.id.is_empty() && d.id != "default") {
                    issues.push(none_message.to_string());
                }
            }
            Err(e) => diag::warn(&format!("source {what} : liste des périphériques illisible : {e}")),
        }
    }

    fn add_item(
        &self,
        slot: &mut Slot,
        key: &str,
        index: usize,
        it: &SceneItem,
    ) -> Result<(), EngineError> {
        let name = format!("{key}::{index}");
        match &it.kind {
            ItemKind::Screen => {
                let mut settings = self.context.data().map_err(backend)?;
                settings.bulk_update().set_int("method", CAPTURE_METHOD_WGC).apply().map_err(backend)?;
                let item = self
                    .add_source(&mut slot.scene, SRC_SCREEN, name, Some(settings))
                    .map_err(|e| self.failed("capture d'écran", e))?;
                self.place(&item, &it.transform, false)?;
                slot.screens.push(item.inner_source().clone());
                slot.slide_items.push((index, item, false));
                Ok(())
            }
            ItemKind::Webcam => {
                // La création de "dshow_input" réussit sans caméra et sans réglage : la caméra est
                // donc choisie ici d'après la liste « video_device_id » de la source.
                let step = self.camera.borrow_mut().request();
                let shared = self.webcam_src.borrow().clone();
                let item = match (step, shared) {
                    (CameraStep::Reuse, Some(src)) => {
                        diag::info(&format!("scène « {key} » : webcam partagée réutilisée, la caméra n'est pas rouverte"));
                        let item = slot.scene.add(src).map_err(|e| self.failed("webcam", e))?;
                        slot.issues.extend(self.webcam_issues.borrow().iter().cloned());
                        item
                    }
                    _ => {
                        diag::info(&format!("scène « {key} » : ouverture de la caméra (création de la source webcam partagée)"));
                        let item = match self.add_source(&mut slot.scene, SRC_WEBCAM, name, None) {
                            Ok(i) => i,
                            Err(e) => {
                                self.camera.borrow_mut().failed();
                                return Err(self.failed("webcam", e));
                            }
                        };
                        let mut issues = Vec::new();
                        let configured = self.configure_webcam(item.inner_source(), &mut issues);
                        slot.issues.extend(issues.iter().cloned());
                        if let Err(e) = configured {
                            self.camera.borrow_mut().failed();
                            diag::error(&format!("scène « {key} » : la caméra ne s'ouvre pas : {e}"));
                            return Err(e);
                        }
                        *self.webcam_issues.borrow_mut() = issues;
                        *self.webcam_src.borrow_mut() = Some(item.inner_source().clone());
                        // Source neuve : l'ancien filtre (s'il y en avait un) était sur l'ancienne source.
                        *self.webcam_filter.borrow_mut() = None;
                        self.apply_webcam_image();
                        diag::info(&format!("scène « {key} » : caméra ouverte"));
                        item
                    }
                };
                self.place(&item, &it.transform, it.mirror)?;
                slot.slide_items.push((index, item, it.mirror));
                Ok(())
            }
            ItemKind::Text(body) => {
                let stem = crate::text::stem_for(key, index);
                self.add_text(slot, name, stem, it, body.text.clone(), &body.style, None)
            }
            ItemKind::Background { theme, clip } => self.add_background(slot, key, name, it, theme, clip),
            ItemKind::Music { file } => self.add_music(slot, key, name, file),
            ItemKind::Avatar => self.add_avatar(slot, key, name, it),
            ItemKind::Countdown(c) => {
                let stem = crate::text::stem_for(key, index);
                let text = c.display(self.countdown_start, SystemTime::now());
                self.add_text(slot, name, stem, it, text, &c.style, Some(c.clone()))
            }
        }
    }

    /// Calque « Avatar » : capture de la fenêtre de la page avatar (mode Incrustation, fond vert pur) par
    /// Windows Graphics Capture, sans curseur, zone client seule, puis incrustation verte (`chroma_key_filter_v2`,
    /// couleur « green » par défaut) qui laisse le bureau visible autour de l'avatar. Fenêtre absente : la capture est
    /// créée vide, un avertissement le dit et la fenêtre est recherchée à nouveau chaque seconde.
    fn add_avatar(&self, slot: &mut Slot, key: &str, name: String, it: &SceneItem) -> Result<(), EngineError> {
        let mut settings = self.context.data().map_err(backend)?;
        settings
            .bulk_update()
            .set_int("method", WINDOW_METHOD_WGC)
            .set_bool("cursor", false)
            .set_bool("client_area", true)
            .apply()
            .map_err(backend)?;
        let item = self.add_source(&mut slot.scene, SRC_WINDOW, name, Some(settings)).map_err(|e| self.failed("avatar", e))?;
        let src = item.inner_source().clone();
        let filter = libobs_wrapper::data::ObsData::from_json(r#"{"key_color_type":"green"}"#, src.runtime().clone())
            .and_then(|d| ObsFilterRef::new(FILTER_CHROMA_KEY, "incrustation avatar", Some(d.into()), None, src.runtime().clone()))
            .and_then(|f| src.apply_filter(&f));
        if let Err(e) = filter {
            diag::error(&format!("scène « {key} » : incrustation de l'avatar refusée : {e}"));
            slot.issues.push("L'incrustation de l'avatar n'a pas pu être posée : le fond vert restera visible.".to_string());
        }
        self.place(&item, &it.transform, false)?;
        if !self.select_avatar_window(&src) {
            slot.issues.push("Page avatar introuvable : ouvrez-la et cliquez sur « Incrustation ».".to_string());
            slot.avatar_pending = Some(src);
        }
        Ok(())
    }

    /// Règle la capture sur la fenêtre de la page avatar si elle est ouverte ; vrai si elle l'est.
    fn select_avatar_window(&self, src: &ObsSourceRef) -> bool {
        let windows = list_devices(src, "window").unwrap_or_else(|e| {
            diag::warn(&format!("avatar : liste des fenêtres illisible : {e}"));
            Vec::new()
        });
        let Some(i) = pick_avatar_window(&windows) else { return false };
        diag::info(&format!("avatar : fenêtre choisie \"{}\"", windows[i].name));
        let result = self.context.data().and_then(|mut data| {
            data.bulk_update().set_string("window", windows[i].id.as_str()).apply()?;
            src.update_settings(data)
        });
        if let Err(e) = result {
            diag::error(&format!("avatar : réglage de la fenêtre refusé : {e}"));
            return false;
        }
        true
    }

    /// Recherche la fenêtre de la page avatar pour la scène à l'antenne, tant qu'elle n'a pas été trouvée.
    fn retry_avatar(&mut self) {
        let Some(key) = self.current.clone() else { return };
        let Some(src) = self.slots.get(&key).and_then(|s| s.avatar_pending.clone()) else { return };
        if self.select_avatar_window(&src) {
            if let Some(slot) = self.slots.get_mut(&key) {
                slot.avatar_pending = None;
                slot.issues.retain(|i| !i.starts_with("Page avatar introuvable"));
            }
        }
    }

    /// Élément « Musique » : lecture en boucle d'un fichier du dossier des musiques (`ffmpeg_source`, audio seul).
    /// Mêmes clés que le Fond, lues dans libobs 32.1.0 (`obs-ffmpeg-source.c`) : `is_local_file`, `local_file`,
    /// `looping`, `restart_on_activate` (repart du début à chaque arrivée de la scène à l'antenne) et
    /// `close_when_inactive` (décodeur libéré hors antenne). La source n'a ni boîte ni placement : seule la scène à
    /// l'antenne la fait entendre. Aucune écoute locale : le type de monitoring n'est pas touché. Un fichier
    /// absent n'est pas une erreur : avertissement dans le bandeau et ligne de journal, la scène se construit sans.
    fn add_music(&self, slot: &mut Slot, key: &str, name: String, file: &str) -> Result<(), EngineError> {
        let path = self.music_dir.as_ref().map(|d| d.join(file)).filter(|p| p.is_file());
        let Some(path) = path else {
            diag::warn(&format!("scène « {key} » : musique « {file} » introuvable, aucune musique"));
            slot.issues.push(format!("La musique « {file} » est introuvable : ajoutez-la de nouveau dans le menu Musique."));
            return Ok(());
        };
        let mut settings = self.context.data().map_err(backend)?;
        settings
            .bulk_update()
            .set_bool("is_local_file", true)
            .set_string("local_file", path.to_string_lossy().into_owned())
            .set_bool("looping", true)
            .set_bool("restart_on_activate", true)
            .set_bool("close_when_inactive", true)
            .apply()
            .map_err(backend)?;
        let item = self.add_source(&mut slot.scene, SRC_MEDIA, name, Some(settings)).map_err(|e| self.failed("musique", e))?;
        // Comme le micro et le bureau : vers toutes les pistes de mixage, la sortie lit la piste 1.
        if let Err(e) = item.inner_source().set_audio_mixes(AudioMixMask::all()) {
            diag::error(&format!("musique : pistes de mixage non réglées : {e}"));
            slot.issues.push("La musique n'est pas reliée à la sortie audio.".to_string());
        }
        if self.muted[2] {
            let _ = item.inner_source().set_muted(true);
        }
        diag::info(&format!("scène « {key} » : musique « {file} » ({})", path.display()));
        slot.music = Some(item);
        Ok(())
    }

    /// Branche le volmètre sur la musique de la scène à l'antenne (le précédent est retiré) ; sans musique, il n'y en a plus.
    fn attach_music_meter(&mut self, key: &str) {
        self.meters.borrow_mut()[2] = None;
        self.last_levels[2] = 0.0;
        let Some(item) = self.slots.get(key).and_then(|s| s.music.as_ref()) else { return };
        match item.inner_source().create_volume_meter(ObsFaderScale::Iec, ObsPeakMeterType::SamplePeak) {
            Ok(meter) => {
                let rx = meter.on_update();
                self.meters.borrow_mut()[2] = Some((meter, rx));
                self.meter_diag.borrow_mut()[2].opened(self.started.elapsed().as_millis() as u64);
            }
            Err(e) => diag::warn(&format!("musique : indicateur de niveau indisponible : {e}")),
        }
    }

    /// Élément « Fond » : boucle vidéo du thème (`ffmpeg_source`), ou couleur unie si le thème ou le fichier manque.
    /// Réglages lus dans libobs 32.1.0 (`obs-ffmpeg-source.c`) : `is_local_file`, `local_file`, `looping`,
    /// `hw_decode`, `restart_on_activate` (la scène qui redevient active repart à l'image 0), `close_when_inactive`
    /// (le décodeur est libéré hors antenne) et `clear_on_media_end` (faux : pas d'image vide au raccord).
    fn add_background(
        &self,
        slot: &mut Slot,
        key: &str,
        name: String,
        it: &SceneItem,
        theme: &str,
        clip: &str,
    ) -> Result<(), EngineError> {
        // Thème dessiné par shader : source native, plein cadre, sans fichier.
        if let Some(effect) = self.themes.iter().find(|t| t.id == theme).and_then(|t| t.shader.clone()) {
            if let Err(why) = self.ensure_shader_effect(&effect) {
                diag::warn(&format!("scène « {key} » : shader « {effect} » indisponible ({why}), repli sur une couleur unie"));
                slot.issues.push(format!("Le shader du fond « {theme} » est introuvable : une couleur unie le remplace."));
            }
            let mode = match clip {
                "pause" => 1,
                "ending" => 2,
                _ => 0,
            };
            let settings = self.shader_settings(mode, &effect)?;
            diag::info(&format!("scène « {key} » : fond shader « {theme} / {clip} » (effet {effect})"));
            let item = self.add_source(&mut slot.scene, crate::shader_source::SOURCE_ID, name, Some(settings)).map_err(backend)?;
            slot.shader_bgs.push((mode, effect.clone(), item.inner_source().clone()));
            return self.place_bounded(&item, &it.transform, false, ObsBoundsType::Stretch);
        }
        let found = self.themes.iter().find(|t| t.id == theme).and_then(|t| t.clips.get(clip));
        let is_image = found.is_some_and(|c| c.is_image());
        let video = found.map(|c| c.video.clone()).filter(|p| p.is_file());
        let item = match video {
            Some(path) if is_image => {
                // Fond personnel en image : `image_source` (réglages comme ceux du tchat), qui couvre tout le cadre.
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_string("file", path.to_string_lossy().into_owned())
                    .set_bool("unload", false)
                    .set_bool("linear_alpha", false)
                    .apply()
                    .map_err(backend)?;
                diag::info(&format!("scène « {key} » : fond image « {theme} / {clip} » ({})", path.display()));
                self.add_source(&mut slot.scene, SRC_IMAGE, name, Some(settings)).map_err(backend)?
            }
            Some(path) => {
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_bool("is_local_file", true)
                    .set_string("local_file", path.to_string_lossy().into_owned())
                    .set_bool("looping", true)
                    .set_bool("hw_decode", true)
                    .set_bool("restart_on_activate", true)
                    .set_bool("close_when_inactive", true)
                    .set_bool("clear_on_media_end", false)
                    .apply()
                    .map_err(backend)?;
                diag::info(&format!("scène « {key} » : fond « {theme} / {clip} » ({})", path.display()));
                self.add_source(&mut slot.scene, SRC_MEDIA, name, Some(settings)).map_err(backend)?
            }
            None => {
                diag::warn(&format!("scène « {key} » : fond « {theme} / {clip} » introuvable, repli sur une couleur unie"));
                slot.issues.push(format!("Le fond « {theme} » est introuvable : une couleur unie le remplace."));
                let mut settings = self.context.data().map_err(backend)?;
                settings
                    .bulk_update()
                    .set_int("color", 0xFF2A_1810)
                    .set_int("width", i64::from(self.canvas.0))
                    .set_int("height", i64::from(self.canvas.1))
                    .apply()
                    .map_err(backend)?;
                self.add_source(&mut slot.scene, SRC_COLOR, name, Some(settings)).map_err(backend)?
            }
        };
        self.place_bounded(&item, &it.transform, false, ObsBoundsType::ScaleOuter)
    }

    /// Applique les réglages d'image à la source webcam partagée : filtre de couleur version 2 (`color_filter_v2`, celui qui lit `color_multiply`) créé et posé à la première
    /// valeur non neutre (tant que tout est neutre, rien n'est posé), mis à jour ensuite. Jamais bloquant.
    fn apply_webcam_image(&self) {
        let Some(src) = self.webcam_src.borrow().clone() else { return };
        let existing = self.webcam_filter.borrow().clone();
        let json = self.webcam_image.filter_json();
        let result = match existing {
            Some(f) => libobs_wrapper::data::ObsData::from_json(&json, src.runtime().clone()).and_then(|d| f.update_settings(d)),
            None if self.webcam_image.is_neutral() => return,
            None => libobs_wrapper::data::ObsData::from_json(&json, src.runtime().clone())
                .and_then(|d| ObsFilterRef::new(studio_core::webcam_image::COLOR_FILTER_ID, "image webcam", Some(d.into()), None, src.runtime().clone()))
                .and_then(|f| src.apply_filter(&f).map(|()| f))
                .map(|f| {
                    *self.webcam_filter.borrow_mut() = Some(f);
                }),
        };
        if let Err(e) = result {
            diag::warn(&format!("webcam : réglage de l'image refusé par libobs : {e}"));
        }
    }

    /// Choisit la caméra : la première caméra physique (Elgato Facecam d'abord), une caméra
    /// virtuelle seulement en dernier recours. Sans caméra, la scène est refusée (`WebcamMissing`).
    fn configure_webcam(&self, src: &ObsSourceRef, issues: &mut Vec<String>) -> Result<(), EngineError> {
        let devices = list_devices(src, "video_device_id").unwrap_or_else(|e| {
            diag::warn(&format!("webcam : liste des caméras illisible : {e}"));
            Vec::new()
        });
        diag::info(&format!("webcam : caméras vues par libobs : {}", describe(&devices)));
        *self.webcam_names.borrow_mut() = devices.iter().filter(|d| !d.disabled && !d.id.is_empty()).map(|d| d.name.clone()).collect();
        let (picked, pref_missing) = pick_webcam_preferred(&devices, self.webcam_pref.as_deref());
        if pref_missing {
            let wanted = self.webcam_pref.clone().unwrap_or_default();
            diag::warn(&format!("webcam : la caméra choisie \"{wanted}\" est absente, repli sur la première disponible"));
            issues.push(format!("La caméra choisie ({wanted}) est absente : repli sur la première disponible."));
        }
        let Some(i) = picked else {
            self.webcam_found.set(false);
            diag::error("webcam : aucune caméra utilisable");
            issues.push("Aucune webcam n'a été trouvée : branchez la caméra.".to_string());
            return Err(EngineError::WebcamMissing);
        };
        self.webcam_found.set(true);
        let chosen = &devices[i];
        diag::info(&format!("webcam : caméra choisie \"{}\"", chosen.name));
        let mut data = self.context.data().map_err(backend)?;
        data.bulk_update().set_string("video_device_id", chosen.id.as_str()).apply().map_err(backend)?;
        if let Err(e) = src.update_settings(data) {
            diag::error(&format!("webcam : réglage de la caméra refusé : {e}"));
            issues.push("La webcam n'a pas pu être réglée : elle risque de ne rien afficher.".to_string());
        }
        Ok(())
    }

    /// Moniteurs branchés, lus à chaque appel sur une source jamais montrée (donc sans capture) : relire les propriétés
    /// de la source à l'antenne la réinitialiserait.
    fn monitors(&self, runtime: &ObsRuntime) -> Vec<Device> {
        let mut probe = self.screen_probe.borrow_mut();
        let listed = match &*probe {
            Some(src) => list_devices(src, "monitor_id"),
            None => ObsSourceRef::new_from_info(SourceInfo::new(SRC_SCREEN, "liste des écrans", None, None), runtime.clone())
                .and_then(|src| list_devices(probe.insert(src), "monitor_id")),
        };
        listed.unwrap_or_else(|e| {
            diag::warn(&format!("écran : liste des moniteurs illisible : {e}"));
            Vec::new()
        })
    }

    /// Règle les captures d'écran du slot sur l'écran choisi, sinon sur l'écran principal. Sans effet sur une capture
    /// déjà réglée sur le bon écran. Sans écran listé, la source reste créée et le problème est signalé.
    fn configure_screens(&self, slot: &mut Slot) {
        if slot.screens.is_empty() {
            return;
        }
        let monitors = self.monitors(slot.scene.runtime());
        let (picked, missing) = pick_monitor_preferred(&monitors, self.screen_pref.as_ref().map(|s| s.id.as_str()));
        let Some(i) = picked else {
            diag::error("écran : aucun moniteur listé par la capture");
            slot.screen_issue = Some("La capture d'écran ne voit aucun écran : elle risque de rester noire.".to_string());
            return;
        };
        slot.screen_issue = self
            .screen_pref
            .as_ref()
            .filter(|_| missing)
            .map(|s| format!("L'écran choisi ({}) est éteint ou débranché : l'écran principal est diffusé à sa place.", s.name));
        if slot.screen_id == monitors[i].id {
            return;
        }
        diag::info(&format!("écran : moniteurs vus par libobs : {} ; choisi \"{}\"", describe(&monitors), monitors[i].name));
        for src in &slot.screens {
            let result = self.context.data().and_then(|mut data| {
                data.bulk_update()
                    .set_string("monitor_id", monitors[i].id.as_str())
                    .set_int("method", CAPTURE_METHOD_WGC)
                    .apply()?;
                src.update_settings(data)
            });
            if let Err(e) = result {
                diag::error(&format!("écran : réglage du moniteur refusé : {e}"));
                slot.screen_issue = Some("La capture d'écran n'a pas pu être réglée : elle risque de rester noire.".to_string());
                return;
            }
        }
        slot.screen_id = monitors[i].id.clone();
    }

    /// Luminosité d'un écran HDR : filtre « hdr_tonemap_filter » d'OBS (Reinhard, son défaut), posé à la première valeur
    /// non neutre puis mis à jour. Il laisse passer un écran SDR tel quel. Jamais bloquant.
    fn apply_hdr(&self, slot: &mut Slot) {
        let json = format!(r#"{{"sdr_white_level_nits":{}}}"#, self.video.sdr_white_nits());
        let data = |src: &ObsSourceRef| libobs_wrapper::data::ObsData::from_json(&json, src.runtime().clone());
        let neutral = self.video.hdr_brightness == 0;
        for (i, src) in slot.screens.iter().enumerate() {
            let result = match slot.hdr_filters.get(i) {
                Some(f) => data(src).and_then(|d| f.update_settings(d)),
                None if neutral => return,
                None => data(src)
                    .and_then(|d| ObsFilterRef::new("hdr_tonemap_filter", "luminosité HDR", Some(d.into()), None, src.runtime().clone()))
                    .and_then(|f| src.apply_filter(&f).map(|()| f))
                    .map(|f| slot.hdr_filters.push(f)),
            };
            if let Err(e) = result {
                diag::warn(&format!("écran : luminosité HDR refusée par libobs : {e}"));
                return;
            }
        }
    }

    /// Reconfigure la vidéo de libobs (`ObsContext::reset_video`, à chaud : même module graphique, aucune sortie
    /// active), puis invalide toutes les scènes et reconstruit celle à l'antenne dans la nouvelle taille.
    fn reset_video(&mut self, canvas: (u32, u32), video: VideoOutput) -> Result<(), EngineError> {
        if self.output.is_some() {
            return Err(EngineError::AlreadyStreaming);
        }
        let (width, height) = video.size(canvas);
        diag::info(&format!("sortie vidéo : composition {}x{}, envoi {width}x{height}, {} images/s", canvas.0, canvas.1, video.fps));
        self.context.reset_video(Self::video_info(canvas, video)).map_err(|e| {
            diag::error(&format!("sortie vidéo : réglages refusés par libobs : {e}"));
            backend(e)
        })?;
        self.canvas = canvas;
        self.video = video;
        // Les tailles en pixels de chaque scène (boîtes, texte, tchat) dépendent du canevas : tout est reconstruit.
        let current_def = self.current.as_ref().and_then(|k| self.slots.get(k)).and_then(|s| s.def.clone());
        for slot in self.slots.values_mut() {
            slot.def = None;
        }
        match current_def {
            Some(def) => self.apply_scene(&def),
            None => Ok(()),
        }
    }

    /// `configure_screens` sur une scène déjà construite : l'écran choisi a pu changer, s'allumer ou s'éteindre.
    fn refresh_screens(&mut self, key: &str) {
        if let Some(mut slot) = self.slots.remove(key) {
            self.configure_screens(&mut slot);
            self.slots.insert(key.to_string(), slot);
        }
    }

    fn apply_volume_to(&mut self, key: &str) {
        let Some(slot) = self.slots.get(key) else { return };
        let mut errors = Vec::new();
        for (item, v) in [(&slot.mic, self.mic), (&slot.desktop, self.desktop), (&slot.voice, self.voice), (&slot.music, self.music)] {
            let Some(item) = item else { continue };
            let result = LinearVolume::new(v).and_then(|lv| item.inner_source().set_volume(lv));
            if let Err(e) = result {
                errors.push(e.to_string());
            }
        }
        if let Some(e) = errors.into_iter().next() {
            self.last_error = Some(e);
        }
    }
}

impl StreamEngine for ObsEngine {
    fn webcam_present(&self) -> bool {
        // Vrai tant qu'aucune scène à webcam n'a échoué faute de caméra ; `apply_scene` reste l'arbitre.
        // `ObsEngine: Send` est exigé à la compilation par l'assertion de `lib.rs`.
        self.webcam_found.get()
    }

    fn native_preview_attach(&mut self, hwnd: isize, x: i32, y: i32, width: u32, height: u32) -> Result<(), EngineError> {
        self.native_preview_detach();
        diag::info(&format!("aperçu natif : création de l'affichage dans la fenêtre {hwnd:#x}, {width}x{height} px en ({x}, {y})"));
        if hwnd == 0 || width == 0 || height == 0 {
            diag::warn("aperçu natif : fenêtre ou taille invalide, rien créé");
            return Err(EngineError::Backend("fenêtre d'aperçu invalide".to_string()));
        }
        // Par défaut le wrapper crée une fenêtre enfant de `hwnd` : le rectangle est donc relatif à la zone cliente.
        let data = ObsDisplayCreationData::new(crate::preview_gpu::window_handle(hwnd), x, y, width, height);
        let display = self.context.display(data).map_err(|e| {
            diag::error(&format!("aperçu natif : affichage refusé : {e}"));
            EngineError::Backend(format!("affichage natif refusé : {e}"))
        })?;
        diag::info("aperçu natif : affichage créé, cible : programme (rendu GPU direct)");
        self.native_display = Some(display);
        self.native_rect = Some((x, y, width, height));
        self.native_visible = true;
        // La position est refixée : le placement par `set_pos` met aussi la fenêtre au sommet des sœurs
        // (au-dessus de la page web), ce que la création seule ne garantit pas.
        if let Some(d) = &self.native_display {
            if let Err(e) = d.set_pos(x, y) {
                diag::warn(&format!("aperçu natif : position initiale refusée : {e}"));
            }
        }
        Ok(())
    }

    fn native_preview_place(&mut self, x: i32, y: i32, width: u32, height: u32, visible: bool) -> Result<(), EngineError> {
        let Some(display) = &mut self.native_display else { return Ok(()) };
        // Taille nulle (fenêtre réduite, cadre replié) : on masque, libobs refuse une taille nulle.
        let visible = visible && width > 0 && height > 0;
        if !visible {
            if self.native_visible {
                let _ = display.set_enabled(false);
                if let Err(e) = display.hide() {
                    diag::warn(&format!("aperçu natif : masquage refusé : {e}"));
                }
                self.native_visible = false;
                diag::info("aperçu natif : masqué");
            }
            return Ok(());
        }
        let rect = (x, y, width, height);
        if self.native_visible && self.native_rect == Some(rect) {
            return Ok(());
        }
        if let Some((w, h)) = self.native_size_log.note(std::time::Instant::now(), width, height) {
            diag::info(&format!("aperçu natif : taille {w}x{h} px"));
        }
        if self.native_rect.map(|r| (r.0, r.1)) != Some((x, y)) || !self.native_visible {
            display.set_pos(x, y).map_err(|e| {
                diag::warn(&format!("aperçu natif : déplacement refusé : {e}"));
                EngineError::Backend(format!("déplacement refusé : {e}"))
            })?;
        }
        display.set_size(width, height).map_err(|e| {
            diag::warn(&format!("aperçu natif : redimensionnement refusé : {e}"));
            EngineError::Backend(format!("redimensionnement refusé : {e}"))
        })?;
        if !self.native_visible {
            let _ = display.set_enabled(true);
            if let Err(e) = display.show() {
                diag::warn(&format!("aperçu natif : affichage refusé : {e}"));
            }
            self.native_visible = true;
            diag::info("aperçu natif : de nouveau visible");
        }
        self.native_rect = Some(rect);
        Ok(())
    }

    fn native_preview_detach(&mut self) {
        let Some(display) = self.native_display.take() else { return };
        self.native_rect = None;
        self.native_visible = false;
        if let Some((w, h)) = self.native_size_log.flush() {
            diag::info(&format!("aperçu natif : taille finale {w}x{h} px"));
        }
        diag::info("aperçu natif : retrait de l'affichage avant la destruction de la fenêtre");
        match self.context.remove_display(&display) {
            Ok(()) => diag::info("aperçu natif : affichage retiré"),
            Err(e) => diag::warn(&format!("aperçu natif : retrait de l'affichage : {e}")),
        }
        drop(display);
    }

    fn native_preview_active(&self) -> bool {
        self.native_display.is_some()
    }

    fn webcam_devices(&self) -> Vec<String> {
        self.webcam_names.borrow().clone()
    }

    fn microphone_devices(&self) -> Vec<String> {
        self.mic_names.borrow().clone()
    }

    fn set_microphone_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        diag::info(&format!("micro : choix de l'utilisateur : {}", name.as_deref().unwrap_or("automatique")));
        self.mic_pref = name;
        // À chaud : la source est partagée, on change son périphérique en place (aucune reconstruction de source).
        let shared = self.mic_src.borrow().clone();
        if let Some(src) = shared {
            let mut issues = Vec::new();
            self.configure_microphone(&src, true, &mut issues);
            self.audio_issues.borrow_mut()[0] = issues;
            // Les scènes recopient les nouveaux avertissements ; celle à l'antenne est refaite tout de suite.
            let current_def = self.current.as_ref().and_then(|k| self.slots.get(k)).and_then(|s| s.def.clone());
            for slot in self.slots.values_mut() {
                slot.def = None;
            }
            if let Some(def) = current_def {
                return self.apply_scene(&def);
            }
        }
        Ok(())
    }

    fn voice_output_devices(&self) -> Vec<String> {
        // Relecture à la demande : un casque branché depuis le lancement apparaît à l'ouverture des paramètres.
        if let Some(src) = self.desktop_src.borrow().as_ref() {
            if let Ok(devices) = list_devices(src, "device_id") {
                *self.output_names.borrow_mut() = selectable_names(&devices);
            }
        }
        self.output_names.borrow().clone()
    }

    fn set_voice_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        diag::info(&format!("vocal : choix de l'utilisateur : {}", name.as_deref().unwrap_or("aucun")));
        self.voice_pref = name;
        // Source partagée remplacée : on l'oublie, ainsi que son indicateur ; les scènes se reconstruisent.
        *self.voice_src.borrow_mut() = None;
        self.meters.borrow_mut()[3] = None;
        self.last_levels[3] = 0.0;
        self.audio_issues.borrow_mut()[3] = Vec::new();
        let current_def = self.current.as_ref().and_then(|k| self.slots.get(k)).and_then(|s| s.def.clone());
        for slot in self.slots.values_mut() {
            slot.def = None;
        }
        if let Some(def) = current_def {
            return self.apply_scene(&def);
        }
        Ok(())
    }

    fn voice_level(&mut self) -> Option<f32> {
        self.meters.borrow()[3].as_ref().map(|_| self.last_levels[3])
    }

    fn set_muted(&mut self, ch: AudioChannel, muted: bool) {
        let index = channel_index(ch);
        self.muted[index] = muted;
        if index == 2 {
            // Une source de musique par scène : toutes suivent la coupure du canal.
            for item in self.slots.values().filter_map(|s| s.music.as_ref()) {
                if let Err(e) = item.inner_source().set_muted(muted) {
                    diag::warn(&format!("muet : réglage de la musique refusé : {e}"));
                }
            }
            return;
        }
        let cell = match index {
            1 => &self.desktop_src,
            3 => &self.voice_src,
            _ => &self.mic_src,
        };
        if let Some(src) = cell.borrow().as_ref() {
            if let Err(e) = src.set_muted(muted) {
                diag::warn(&format!("muet : réglage refusé : {e}"));
            }
        }
    }

    fn muted(&self, ch: AudioChannel) -> bool {
        self.muted[channel_index(ch)]
    }

    fn levels(&mut self) -> Option<(f32, f32)> {
        let meters = self.meters.borrow();
        if meters[..2].iter().all(Option::is_none) {
            return None;
        }
        for (i, m) in meters.iter().enumerate() {
            let Some((meter, rx)) = m else { continue };
            // Plusieurs mesures peuvent s'être accumulées entre deux relevés : on garde la plus forte,
            // sinon une crête courte tomberait entre deux lectures.
            let mut frames = 0usize;
            let mut raw = f32::NEG_INFINITY;
            while let Ok(f) = rx.try_recv() {
                frames += 1;
                let n = meter.channel_count().max(1).min(f.peak.len());
                raw = f.peak[..n].iter().cloned().fold(raw, f32::max);
            }
            if frames > 0 {
                self.last_levels[i] = level_from_db(raw);
            }
            let label = match i {
                0 => "micro",
                1 => "son du bureau",
                3 => "vocal",
                _ => "musique",
            };
            let now = self.started.elapsed().as_millis() as u64;
            match self.meter_diag.borrow_mut()[i].observe(now, frames, raw) {
                Some(MeterEvent::FirstLevels { raw_peak }) => {
                    diag::info(&format!("niveaux {label} reçus (première crête brute : {raw_peak:.1}, attendue en dB)"))
                }
                Some(MeterEvent::NoFrames) => {
                    diag::warn(&format!("ATTENTION : {label} : aucune mesure de niveau reçue 3 s après l'ouverture de la source"))
                }
                None => {}
            }
        }
        Some((self.last_levels[0], self.last_levels[1]))
    }

    fn music_level(&mut self) -> Option<f32> {
        self.meters.borrow()[2].as_ref().map(|_| self.last_levels[2])
    }

    fn set_music_dir(&mut self, dir: std::path::PathBuf) {
        self.music_dir = Some(dir);
    }

    fn set_text_dir(&mut self, dir: std::path::PathBuf) {
        self.text_dir = Some(dir);
    }

    fn play_transition(&mut self, video: &std::path::Path) -> bool {
        let Some(src) = self.transition_src.borrow().clone() else {
            diag::warn("transition : aucune scène construite, le volet n'existe pas encore");
            return false;
        };
        let started = self
            .context
            .data()
            .and_then(|mut data| {
                data.bulk_update().set_string("local_file", video.to_string_lossy().into_owned()).apply()?;
                src.update_settings(data)
            })
            .and_then(|()| src.media_restart());
        match started {
            Ok(()) => {
                diag::info(&format!("transition : volet lancé ({})", video.display()));
                true
            }
            Err(e) => {
                diag::warn(&format!("transition : volet refusé par libobs : {e}"));
                false
            }
        }
    }

    fn play_shader_transition(&mut self, effect: &str, duration_ms: u32) -> bool {
        self.play_shader_transition_style(effect, "faisceau", duration_ms)
    }

    fn play_shader_transition_style(&mut self, effect: &str, style: &str, duration_ms: u32) -> bool {
        if let Err(why) = self.ensure_shader_effect(effect) {
            diag::warn(&format!("transition : shader « {effect} » indisponible : {why}"));
            return false;
        }
        let Some(src) = self.shader_transition_src.borrow().clone() else {
            diag::warn("transition : aucune scène construite, le volet par shader n'existe pas encore");
            return false;
        };
        let mode = studio_core::shader::transition_mode(style);
        if *self.shader_transition_effect.borrow() != effect || self.shader_transition_mode.get() != mode {
            let changed = self.shader_settings(mode, effect).and_then(|d| src.update_settings(d).map_err(backend));
            if let Err(e) = changed {
                diag::warn(&format!("transition : effet « {effect} » (style {style}) refusé par libobs : {e}"));
                return false;
            }
            *self.shader_transition_effect.borrow_mut() = effect.to_string();
            self.shader_transition_mode.set(mode);
        }
        crate::shader_state::global().start_transition(Instant::now(), duration_ms);
        diag::info(&format!("transition : volet par shader lancé (effet {effect}, style {style}, {duration_ms} ms)"));
        true
    }

    fn set_theme_chain(&mut self, chain: studio_core::shader::Chain) {
        self.theme_chain.set(chain);
        // Les fonds shader déjà construits reçoivent le choix tout de suite (le prochain passage l'utilise).
        let mut updated = 0;
        for slot in self.slots.values() {
            for (mode, effect, src) in &slot.shader_bgs {
                match self.shader_settings(*mode, effect).and_then(|d| src.update_settings(d).map_err(backend)) {
                    Ok(()) => updated += 1,
                    Err(e) => diag::warn(&format!("enchaînement {} : réglage du fond refusé par libobs : {e}", chain.id())),
                }
            }
        }
        diag::info(&format!("thème Faisceau : enchaînement « {} » ({updated} fond(s) mis à jour)", chain.id()));
    }

    fn set_alert_layout(&mut self, grid: studio_core::alert::Grid, rect: studio_core::alert::GridRect) {
        self.alert_layout = Some((grid, rect));
    }

    fn play_alert(&mut self, video: &std::path::Path) -> bool {
        let Some(src) = self.alert_src.borrow().clone() else {
            diag::warn("alerte : aucune scène construite avec l'alerte, la vidéo n'existe pas encore");
            return false;
        };
        let started = self
            .context
            .data()
            .and_then(|mut data| {
                data.bulk_update().set_string("local_file", video.to_string_lossy().into_owned()).apply()?;
                src.update_settings(data)
            })
            .and_then(|()| src.media_restart());
        match started {
            Ok(()) => {
                diag::info(&format!("alerte : vidéo lancée ({})", video.display()));
                true
            }
            Err(e) => {
                diag::warn(&format!("alerte : vidéo refusée par libobs : {e}"));
                false
            }
        }
    }

    fn set_alert_name(&mut self, image: Option<std::path::PathBuf>) {
        let Some(src) = self.alert_name_src.borrow().clone() else { return };
        let file = image.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let shown = image.is_some();
        match self.context.data() {
            Ok(mut data) => {
                if let Err(e) = data.bulk_update().set_string("file", file).apply() {
                    diag::warn(&format!("alerte : réglage de l'image du pseudo : {e}"));
                    return;
                }
                match src.update_settings(data) {
                    Ok(()) => diag::info(if shown { "alerte : pseudo posé" } else { "alerte : pseudo retiré" }),
                    Err(e) => diag::warn(&format!("alerte : chargement de l'image du pseudo : {e}")),
                }
            }
            Err(e) => diag::warn(&format!("alerte : réglages indisponibles : {e}")),
        }
    }

    fn set_output_format(&mut self, format: studio_core::format::OutputFormat) -> Result<(), EngineError> {
        if format.size() == self.canvas {
            return Ok(());
        }
        self.reset_video(format.size(), self.video)
    }

    fn set_video_output(&mut self, video: VideoOutput) -> Result<(), EngineError> {
        if (video.height, video.fps) != (self.video.height, self.video.fps) {
            return self.reset_video(self.canvas, video);
        }
        self.video = video;
        let mut slots = std::mem::take(&mut self.slots);
        for slot in slots.values_mut() {
            self.apply_hdr(slot);
        }
        self.slots = slots;
        Ok(())
    }

    fn output_format(&self) -> studio_core::format::OutputFormat {
        studio_core::format::OutputFormat::ALL.into_iter().find(|f| f.size() == self.canvas).unwrap_or_default()
    }

    fn screens(&self) -> Vec<Screen> {
        self.slots.values().next().map(|slot| screens(&self.monitors(slot.scene.runtime()))).unwrap_or_default()
    }

    fn set_screen(&mut self, screen: Option<Screen>) {
        diag::info(&format!("écran : choix de l'utilisateur : {}", screen.as_ref().map_or("automatique", |s| s.name.as_str())));
        self.screen_pref = screen;
        // Les captures changent d'écran en place, sans coupure ; les autres scènes suivent à leur passage à l'antenne.
        if let Some(key) = self.current.clone() {
            self.refresh_screens(&key);
        }
    }

    fn set_webcam_image(&mut self, image: studio_core::webcam_image::WebcamImage) {
        self.webcam_image = image.clamped();
        self.apply_webcam_image();
    }

    fn set_webcam_device(&mut self, name: Option<String>) -> Result<(), EngineError> {
        diag::info(&format!("webcam : choix de l'utilisateur : {}", name.as_deref().unwrap_or("automatique")));
        self.webcam_pref = name;
        // La source webcam est partagée : on change sa caméra en place (une seule ouverture, aucune scène à
        // libérer), puis on invalide les scènes pour qu'elles recopient les nouveaux avertissements ; celle à
        // l'antenne est reconstruite tout de suite sous une clé voisine (le direct n'est pas interrompu).
        let shared = self.webcam_src.borrow().clone();
        let mut reconfigured = Ok(());
        if let Some(src) = shared {
            let mut issues = Vec::new();
            reconfigured = self.configure_webcam(&src, &mut issues);
            *self.webcam_issues.borrow_mut() = issues;
        }
        let current_def = self.current.as_ref().and_then(|k| self.slots.get(k)).and_then(|s| s.def.clone());
        for slot in self.slots.values_mut() {
            slot.def = None;
        }
        let result = match current_def {
            Some(def) => self.apply_scene(&def),
            None => Ok(()),
        };
        reconfigured.and(result)
    }

    fn source_issues(&self) -> Vec<String> {
        self.current
            .as_ref()
            .and_then(|k| self.slots.get(k))
            .map(|s| s.issues.iter().chain(&s.screen_issue).cloned().collect())
            .unwrap_or_default()
    }

    fn set_theme_catalog(&mut self, themes: Vec<studio_core::theme::Theme>) {
        self.themes = themes;
    }

    fn set_chat_layer(&mut self, shown: bool, rect: studio_core::scene::Transform) {
        let now = Instant::now();
        self.chat_layer.set(shown, rect, now);
        self.apply_chat_frame(now);
    }

    fn set_chat_image(&mut self, path: std::path::PathBuf, width: u32, height: u32) {
        diag::info(&format!("tchat : image {width} x {height} ({})", path.display()));
        self.chat_file = Some(path.clone());
        let src = self.chat_src.borrow().clone();
        let Some(src) = src else { return };
        match self.context.data() {
            Ok(mut data) => {
                if let Err(e) = data.bulk_update().set_string("file", path.to_string_lossy().into_owned()).apply() {
                    diag::warn(&format!("tchat : réglage de l'image : {e}"));
                    return;
                }
                if let Err(e) = src.update_settings(data) {
                    diag::warn(&format!("tchat : chargement de l'image : {e}"));
                }
            }
            Err(e) => diag::warn(&format!("tchat : réglages indisponibles : {e}")),
        }
    }

    fn output_frames(&self) -> Option<(u64, u64)> {
        let snap = self.output.as_ref()?.status_snapshot().ok()?;
        let dropped = snap.dropped_network_frames.value().copied().unwrap_or(0);
        Some((snap.total_output_frames, dropped))
    }

    fn set_chat_emotes(&mut self, emotes: Vec<crate::chat_layer::ChatEmoteSlot>) {
        let emotes: Vec<_> = emotes.into_iter().take(crate::chat_layer::MAX_EMOTE_SLOTS).collect();
        // Un fichier n'est rechargé que s'il change sur l'élément de la piscine.
        for (i, e) in emotes.iter().enumerate() {
            if self.chat_emote_files[i].as_ref() == Some(&e.path) {
                continue;
            }
            let src = self.chat_emote_srcs.borrow().get(i).cloned();
            let Some(src) = src else { continue };
            match self.context.data() {
                Ok(mut data) => {
                    if data.bulk_update().set_string("file", e.path.to_string_lossy().into_owned()).apply().is_ok() && src.update_settings(data).is_ok() {
                        self.chat_emote_files[i] = Some(e.path.clone());
                    } else {
                        diag::warn(&format!("tchat : emote {i} : chargement du GIF impossible ({})", e.path.display()));
                    }
                }
                Err(e) => diag::warn(&format!("tchat : réglages de l'emote {i} indisponibles : {e}")),
            }
        }
        self.chat_emotes = emotes;
        self.apply_chat_frame(Instant::now());
    }

    fn tick_chat(&mut self, now: std::time::Instant) -> bool {
        self.apply_chat_frame(now)
    }

    fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError> {
        let key = self.pick_key(s);
        if !self.slots.get(&key).and_then(|sl| sl.def.as_ref()).is_some_and(|d| d.same_content(s)) {
            let mut slot = match self.slots.remove(&key) {
                Some(slot) => slot,
                None => Slot {
                    scene: self.context.scene(key.as_str(), None).map_err(backend)?,
                    def: None,
                    mic: None,
                    desktop: None,
                    voice: None,
                    music: None,
                    chat: None,
                    slide_items: Vec::new(),
                    screens: Vec::new(),
                    hdr_filters: Vec::new(),
                    screen_id: String::new(),
                    screen_issue: None,
                    slid: false,
                    transition: None,
                    transition_shader: None,
                    shader_bgs: Vec::new(),
                    alert_name: None,
                    alert: None,
                    chat_emotes: Vec::new(),
                    texts: Vec::new(),
                    theme_color: None,
                    issues: Vec::new(),
                    avatar_pending: None,
                },
            };
            slot.def = None;
            let built = self.populate(&mut slot, &key, s);
            if built.is_ok() {
                slot.def = Some(s.clone());
            }
            self.slots.insert(key.clone(), slot);
            built?;
        } else {
            self.refresh_screens(&key);
        }
        // Glissement : positions de départ réglées AVANT que la scène n'apparaisse ; sans départ, des éléments laissés
        // hors place par un glissement précédent retrouvent leur place enregistrée.
        self.apply_slide_start(&key);
        let slot = self.slots.get(&key).ok_or_else(|| EngineError::Backend("scène introuvable".into()))?;
        slot.scene.set_to_channel(SCENE_CHANNEL).map_err(backend)?;
        self.current = Some(key.clone());
        self.apply_volume_to(&key);
        self.attach_music_meter(&key);
        self.apply_chat_frame(Instant::now());
        self.sync_shader_countdown();
        Ok(())
    }

    fn slide_frames(&mut self, frames: &[studio_core::slide::Frame]) {
        let Some(key) = self.current.clone() else { return };
        self.slide_place(&key, frames);
    }

    fn slide_prepare(&mut self, frames: Vec<studio_core::slide::Frame>) {
        self.slide_start = frames;
        self.slide_warned = false;
    }

    fn set_encoding(&mut self, encoding: Encoding) {
        self.encoding = encoding;
    }

    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError> {
        if self.output.is_some() {
            return Err(EngineError::AlreadyStreaming);
        }
        cfg.validate()?;
        if let Some(key) = self.current.clone() {
            self.refresh_screens(&key);
        }
        // La clé ne doit jamais atteindre le journal, même si libobs la cite dans un message.
        diag::register_secret(&cfg.stream_key);
        diag::info(&format!("démarrage du flux (débit {} kbit/s)", cfg.bitrate_kbps));
        diag::info(match self.encoding {
            Encoding::Quality => "encodage : Qualité",
            Encoding::P4 => "encodage : Performance P4",
            Encoding::P3 => "encodage : Performance P3",
        });
        self.stream_counter += 1;
        let name = format!("studio_stream_{}", self.stream_counter);
        // Encodeur H.264 matériel (NVENC) en priorité, x264 en repli : choisi par libobs-simple
        // selon les capacités détectées (prefer_hardware_video, par défaut vrai).
        let output = self
            .context
            .simple_rtmp_stream(name.as_str(), cfg.rtmp_url.clone(), cfg.stream_key.clone())
            .video_bitrate(cfg.bitrate_kbps)
            .build()
            .map_err(|e| {
                diag::error(&format!("sortie de diffusion : création impossible : {e}"));
                backend(e)
            })?;
        // Une image clé toutes les 2 s, comme Twitch le demande : le service `rtmp_custom` de libobs-simple n'applique
        // pas les recommandations du service, et NVENC (comme x264) met sinon une image clé toutes les 250 images.
        // `obs_encoder_update` fusionne : seules les clés données changent. Un échec garde les réglages par défaut (journalisé).
        if let Err(e) = self.set_encoder_settings(&output) {
            diag::error(&format!("sortie de diffusion : réglages de l'encodeur non appliqués : {e}"));
        }
        output.start().map_err(|e| {
            diag::error(&format!("sortie de diffusion : démarrage impossible : {e}"));
            backend(e)
        })?;
        diag::info("flux démarré");
        self.frames_start = Some(crate::obs_stats::frame_counters());
        self.frames_logged_at.set(Instant::now());
        self.sampler.borrow_mut().reset();
        self.output = Some(output);
        Ok(())
    }

    fn stop_stream(&mut self) {
        if let Some(output) = self.output.take() {
            diag::info("arrêt du flux");
            if let Some(start) = self.frames_start.take() {
                diag::info(&format!("bilan du direct : {}", crate::obs_stats::frame_counters().since(start).summary()));
            }
            if let Err(e) = output.stop() {
                self.last_error = Some(e.to_string());
            }
        }
    }

    fn set_volume(&mut self, ch: AudioChannel, v: f32) {
        let v = clamp_volume(v);
        match ch {
            AudioChannel::Mic => self.mic = v,
            AudioChannel::Desktop => self.desktop = v,
            AudioChannel::Music => self.music = v,
            AudioChannel::Voice => self.voice = v,
        }
        let keys: Vec<String> = self.slots.keys().cloned().collect();
        for key in keys {
            self.apply_volume_to(&key);
        }
    }

    fn volume(&self, ch: AudioChannel) -> f32 {
        match ch {
            AudioChannel::Mic => self.mic,
            AudioChannel::Desktop => self.desktop,
            AudioChannel::Music => self.music,
            AudioChannel::Voice => self.voice,
        }
    }

    fn set_countdown_start(&mut self, start: Option<SystemTime>) {
        self.countdown_start = start;
        self.sync_shader_countdown();
    }

    fn tick_countdowns(&mut self, now: SystemTime) {
        // Un échec ponctuel (source en cours de reconstruction) se reproduira ou se réparera à la seconde suivante.
        let _ = self.update_countdowns(now);
        self.sync_shader_countdown();
        self.retry_avatar();
    }

    fn stats(&self) -> EngineStats {
        let Some(output) = &self.output else { return EngineStats::default() };
        let dropped_frames = output
            .status_snapshot()
            .ok()
            .and_then(|snap| snap.dropped_network_frames.value().copied())
            .map(|n| u32::try_from(n).unwrap_or(u32::MAX))
            .unwrap_or(0);
        let bitrate_kbps = self
            .sampler
            .borrow_mut()
            .sample(output)
            .ok()
            .and_then(|sample| sample.bits_per_second)
            .map(|bps| (bps / 1000.0) as u32)
            .unwrap_or(0);
        // Une ligne par minute : de quoi comparer deux réglages sur un vrai direct.
        if let Some(start) = self.frames_start {
            if self.frames_logged_at.get().elapsed() >= FRAMES_LOG_PERIOD {
                self.frames_logged_at.set(Instant::now());
                diag::info(&format!("direct : {}", crate::obs_stats::frame_counters().since(start).summary()));
            }
        }
        // TODO(gate-windows) : fps réel, CPU et GPU non branchés (aucune API sûre confirmée).
        EngineStats { bitrate_kbps, dropped_frames, fps: None, cpu_pct: None, gpu_pct: None }
    }
}
