//! Moteur de diffusion : applique les scènes, règle l'audio et pilote le flux RTMP.
//!
//! `StreamEngine` est l'interface commune. `FakeEngine` sert aux tests et au développement
//! sans libobs ; `ObsEngine` (Windows uniquement) s'appuie sur libobs.

pub mod audio;
pub mod camera;
pub mod chat_layer;
pub mod diag;
mod fake;
pub mod preview;
#[cfg(windows)]
mod obs;
#[cfg(windows)]
mod obs_stats;
#[cfg(windows)]
mod preview_gpu;
pub mod select;
pub mod shader_state;
#[cfg(windows)]
mod shader_source;
mod stats;
pub mod text;

use std::fmt;

use studio_core::scene::{Scene, Transform};

pub use fake::{AlertRecord, ChatRecord, FakeEngine, SlideEvent};
#[cfg(windows)]
pub use obs::ObsEngine;
pub use stats::{snapshot, StatsSnapshot};

/// Débit vidéo minimal accepté, en kbit/s.
pub const MIN_BITRATE_KBPS: u32 = 500;
/// Débit vidéo maximal accepté, en kbit/s.
pub const MAX_BITRATE_KBPS: u32 = 20_000;

/// Texte d'une scène tel qu'appliqué à la vidéo : police et taille (pixels d'un canevas de 1080 px de haut), couleur
/// et mise en page de l'image dessinée (largeur du cadre, lignes, hauteur).
#[derive(Debug, Clone, PartialEq)]
pub struct AppliedText {
    pub text: String,
    pub face: String,
    pub size: u32,
    pub countdown: bool,
    /// Style définitif (taille calculée si l'ancien calque n'en avait pas).
    pub style: studio_core::text_style::TextStyle,
    pub color: [u8; 3],
    /// Largeur du cadre en pixels du canevas, et hauteur du canevas.
    pub width: u32,
    pub canvas_height: u32,
    pub lines: usize,
    pub line_height: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioChannel {
    Mic,
    Desktop,
    /// Musique de la scène à l'antenne (une source par scène qui en a une).
    Music,
    /// Sortie audio de Windows choisie par l'utilisateur (la voix des coéquipiers) : seconde source de capture de sortie.
    Voice,
}

/// Réglage de l'encodeur vidéo (Paramètres > Diffusion). `Quality` garde les réglages d'OBS ; `P4` et `P3` allègent
/// NVENC : ce préréglage, une seule passe, sans anticipation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Quality,
    P4,
    P3,
}

impl Encoding {
    /// Identifiant échangé avec l'interface et enregistré dans `sortie.json`.
    pub fn id(self) -> &'static str {
        match self {
            Encoding::Quality => "qualite",
            Encoding::P4 => "p4",
            Encoding::P3 => "p3",
        }
    }

    pub fn from_id(id: &str) -> Option<Encoding> {
        [Encoding::Quality, Encoding::P4, Encoding::P3].into_iter().find(|e| e.id() == id)
    }
}

/// Paramètres de diffusion. `Debug` est écrit à la main : la clé de diffusion ne doit jamais
/// apparaître dans les journaux.
#[derive(Clone, PartialEq, Eq)]
pub struct StreamConfig {
    pub rtmp_url: String,
    pub stream_key: String,
    pub bitrate_kbps: u32,
}

impl fmt::Debug for StreamConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamConfig")
            .field("rtmp_url", &self.rtmp_url)
            .field("stream_key", &"<masquée>")
            .field("bitrate_kbps", &self.bitrate_kbps)
            .finish()
    }
}

impl StreamConfig {
    /// Vérifie l'adresse, la clé et le débit. Les messages ne contiennent jamais la clé.
    pub fn validate(&self) -> Result<(), EngineError> {
        if !(self.rtmp_url.starts_with("rtmp://") || self.rtmp_url.starts_with("rtmps://")) {
            return Err(EngineError::InvalidConfig(
                "l'adresse du serveur doit commencer par rtmp:// ou rtmps://".into(),
            ));
        }
        if self.stream_key.trim().is_empty() {
            return Err(EngineError::InvalidConfig("la clé de diffusion est vide".into()));
        }
        if !(MIN_BITRATE_KBPS..=MAX_BITRATE_KBPS).contains(&self.bitrate_kbps) {
            return Err(EngineError::InvalidConfig(format!(
                "le débit doit être compris entre {MIN_BITRATE_KBPS} et {MAX_BITRATE_KBPS} kbit/s"
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EngineStats {
    pub bitrate_kbps: u32,
    pub dropped_frames: u32,
    /// `None` : mesure indisponible (jamais un faux zéro).
    pub fps: Option<f32>,
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// La scène contient une webcam mais aucune n'est disponible.
    WebcamMissing,
    AlreadyStreaming,
    InvalidConfig(String),
    /// Erreur renvoyée par le moteur sous-jacent (libobs).
    Backend(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::WebcamMissing => write!(f, "aucune webcam disponible"),
            EngineError::AlreadyStreaming => write!(f, "la diffusion est déjà en cours"),
            EngineError::InvalidConfig(m) => write!(f, "configuration de diffusion invalide : {m}"),
            EngineError::Backend(m) => write!(f, "erreur du moteur de diffusion : {m}"),
        }
    }
}

impl std::error::Error for EngineError {}

/// Pas de supertrait `Send` : l'appelant qui partage un moteur entre fils le range dans
/// `Box<dyn StreamEngine + Send>` (voir `studio-app`). `FakeEngine` est `Send` ; pour `ObsEngine`
/// (Windows) cette propriété n'est pas vérifiée, voir le `TODO(gate-windows)` de `obs.rs`.
pub trait StreamEngine {
    /// Applique la scène. En cas d'échec, la scène précédemment appliquée reste active.
    fn apply_scene(&mut self, s: &Scene) -> Result<(), EngineError>;
    /// Démarre la diffusion après validation de la configuration ; une seconde demande renvoie
    /// `AlreadyStreaming`.
    fn start_stream(&mut self, cfg: StreamConfig) -> Result<(), EngineError>;
    /// Arrête la diffusion ; sans effet si elle n'est pas en cours.
    fn stop_stream(&mut self);
    /// Règle le volume d'un canal, borné à 0.0..=1.0 (NaN devient 0.0).
    fn set_volume(&mut self, ch: AudioChannel, v: f32);
    /// Volume courant du canal, entre 0.0 et 1.0.
    fn volume(&self, ch: AudioChannel) -> f32;
    /// Mesures courantes ; des zéros hors diffusion.
    fn stats(&self) -> EngineStats;
    /// Vrai si une webcam est utilisable. Sert à l'état affiché ; `apply_scene` reste l'arbitre
    /// (`WebcamMissing`).
    fn webcam_present(&self) -> bool;
    /// Problèmes de la scène à l'antenne, en français : sources qui ne produiront rien (pas de
    /// caméra, pas de micro, écran introuvable). Vide par défaut.
    fn source_issues(&self) -> Vec<String> {
        Vec::new()
    }
    /// Noms des caméras vues par libobs (la dernière énumération), pour le choix de l'utilisateur.
    fn webcam_devices(&self) -> Vec<String> {
        Vec::new()
    }
    /// Choisit la caméra par son nom (`None` : choix automatique, caméra physique d'abord) et
    /// reconstruit la scène à l'antenne. Une caméra absente donne un avertissement et un repli.
    fn set_webcam_device(&mut self, _name: Option<String>) -> Result<(), EngineError> {
        Ok(())
    }
    /// Écrans allumés, lus à chaque appel (une TV peut s'allumer en cours de séance).
    fn screens(&self) -> Vec<select::Screen> {
        Vec::new()
    }
    /// Choisit l'écran capté par toutes les scènes (`None` : écran principal), à chaud, même pendant un direct. Un écran
    /// absent donne un avertissement et un repli sur l'écran principal.
    fn set_screen(&mut self, _screen: Option<select::Screen>) {}
    /// Format de l'image diffusée (4/3, 16/9, 21/9) : reconfigure la vidéo du moteur et reconstruit les scènes.
    /// Refusé pendant un direct. Le format de départ est 16/9.
    fn set_output_format(&mut self, _format: studio_core::format::OutputFormat) -> Result<(), EngineError> {
        Ok(())
    }
    /// Format actuel de l'image diffusée.
    fn output_format(&self) -> studio_core::format::OutputFormat {
        studio_core::format::OutputFormat::default()
    }
    /// Définition envoyée et images par seconde (refusées pendant un direct si elles changent), et luminosité d'un
    /// écran HDR (à chaud). Le débit est donné par `StreamConfig`.
    fn set_video_output(&mut self, _video: studio_core::format::VideoOutput) -> Result<(), EngineError> {
        Ok(())
    }
    /// Encodage du prochain direct : donné juste avant `start_stream`.
    fn set_encoding(&mut self, _encoding: Encoding) {}
    /// Réglages d'image de la webcam (luminosité, contraste, balance des blancs) de la caméra choisie : appliqués
    /// à la source partagée sans reconstruire de scène, pendant un direct comme hors direct. Neutre : image inchangée.
    fn set_webcam_image(&mut self, _image: studio_core::webcam_image::WebcamImage) {}
    /// Affiche la sortie du programme directement depuis le GPU dans une fenêtre enfant de `hwnd`,
    /// au rectangle (x, y, largeur, hauteur) en pixels physiques, relatif à la zone cliente de `hwnd`.
    /// Une seconde demande remplace la première. Aucun effet sur le direct.
    fn native_preview_attach(&mut self, _hwnd: isize, _x: i32, _y: i32, _width: u32, _height: u32) -> Result<(), EngineError> {
        Err(EngineError::Backend("l'aperçu natif n'est pas disponible avec ce moteur".to_string()))
    }
    /// Place l'affichage natif : rectangle en pixels physiques (zone cliente du parent) ; `visible`
    /// faux le masque (boîte de dialogue ouverte, cadre hors écran) sans le détruire.
    fn native_preview_place(&mut self, _x: i32, _y: i32, _width: u32, _height: u32, _visible: bool) -> Result<(), EngineError> {
        Ok(())
    }
    /// Retire l'affichage natif ; à appeler AVANT la destruction de la fenêtre. Sans effet s'il n'y en a pas.
    fn native_preview_detach(&mut self) {}
    /// Vrai quand un affichage natif est actif.
    fn native_preview_active(&self) -> bool {
        false
    }
    /// Catalogue des thèmes d'écrans d'attente (chemins des boucles) ; sert aux éléments `Background`.
    fn set_theme_catalog(&mut self, _themes: Vec<studio_core::theme::Theme>) {}
    /// Micros (périphériques d'entrée) vus par libobs, tous choisissables (NVIDIA Broadcast compris).
    fn microphone_devices(&self) -> Vec<String> {
        Vec::new()
    }
    /// Choisit le micro par son nom (`None` : défaut de Windows), à chaud sur la source. Un micro
    /// absent donne un avertissement et un repli sur le défaut.
    fn set_microphone_device(&mut self, _name: Option<String>) -> Result<(), EngineError> {
        Ok(())
    }
    /// Sorties audio de Windows vues par libobs (la dernière énumération), sans « Par défaut » : choisir la sortie
    /// par défaut doublerait le son du bureau.
    fn voice_output_devices(&self) -> Vec<String> {
        Vec::new()
    }
    /// Choisit la sortie captée pour le canal Vocal par son nom (`None` : aucune, donc aucune source). Une sortie
    /// absente donne un avertissement, sans repli sur la sortie par défaut.
    fn set_voice_device(&mut self, _name: Option<String>) -> Result<(), EngineError> {
        Ok(())
    }
    /// Niveau du vocal, de 0 à 1 ; `None` sans sortie choisie (ou sortie absente). À appeler après `levels`.
    fn voice_level(&mut self) -> Option<f32> {
        None
    }
    /// Coupe ou rétablit un canal audio (muet).
    fn set_muted(&mut self, _ch: AudioChannel, _muted: bool) {}
    fn muted(&self, _ch: AudioChannel) -> bool {
        false
    }
    /// Niveaux en direct (micro, bureau), de 0 à 1 ; `None` si le moteur n'en mesure pas.
    fn levels(&mut self) -> Option<(f32, f32)> {
        None
    }
    /// Niveau de la musique de la scène à l'antenne, de 0 à 1 ; `None` quand elle n'a pas de musique (ou que le
    /// moteur ne la mesure pas). À appeler après `levels`, qui relève les mesures.
    fn music_level(&mut self) -> Option<f32> {
        None
    }
    /// Joue le volet d'une transition (vidéo avec couche alpha, plein cadre, au-dessus de tout, tchat compris) : la
    /// lecture repart du début. Vrai si le volet est lancé ; faux (moteur sans volet, fichier refusé) : l'appelant
    /// coupe sans transition. Le volet s'efface seul à la fin de la vidéo.
    fn play_transition(&mut self, _video: &std::path::Path) -> bool {
        false
    }
    /// Joue le volet d'une transition rendue par shader (effet `effect`, `duration_ms` de durée) : même contrat que
    /// `play_transition`, sans fichier. Vrai si le volet est lancé ; faux : l'appelant coupe sans transition.
    fn play_shader_transition(&mut self, _effect: &str, _duration_ms: u32) -> bool {
        false
    }
    /// Comme `play_shader_transition`, avec le style de la transition (son identifiant : `faisceau`, `rubans`, `sable`
    /// ou `lumiere`) : un même effet dessine plusieurs transitions. Par défaut, le style est ignoré.
    fn play_shader_transition_style(&mut self, effect: &str, _style: &str, duration_ms: u32) -> bool {
        self.play_shader_transition(effect, duration_ms)
    }
    /// Enchaînement entre compositions du thème Faisceau (réglage du thème, valable pour ses trois scènes). Sans effet
    /// par défaut.
    fn set_theme_chain(&mut self, _chain: studio_core::shader::Chain) {}
    /// Glissement : place des éléments Écran et Webcam de la scène à l'antenne (rang dans ses éléments visibles) à des
    /// rectangles en fractions du cadre, qui peuvent sortir du cadre (jamais bornés). Le miroir de l'élément est
    /// conservé. Sans effet par défaut.
    fn slide_frames(&mut self, _frames: &[studio_core::slide::Frame]) {}
    /// Glissement : positions de DÉPART à appliquer à la prochaine scène mise à l'antenne, avant qu'elle n'apparaisse
    /// (aucune image à sa position enregistrée). Liste vide : annule. Sans effet par défaut.
    fn slide_prepare(&mut self, _frames: Vec<studio_core::slide::Frame>) {}
    /// Géométrie de l'alerte de sub, tirée de son manifeste : grille de gros pixels et rectangle du cartouche. L'alerte
    /// occupe un cadre de ce rapport, contenu et centré dans la sortie (jamais rogné). À donner avant la construction
    /// des scènes ; elle se recalcule à chaque reconstruction (changement de format).
    fn set_alert_layout(&mut self, _grid: studio_core::alert::Grid, _rect: studio_core::alert::GridRect) {}
    /// Joue la vidéo de l'alerte (WebM avec couche alpha et piste audio, dans son cadre, au-dessus du pseudo, tchat et
    /// pseudo compris) : la lecture repart du début. Vrai si elle est lancée ; faux (moteur sans alerte, fichier
    /// refusé) : l'appelant abandonne l'alerte. La vidéo s'efface seule à sa fin.
    fn play_alert(&mut self, _video: &std::path::Path) -> bool {
        false
    }
    /// Pose (`Some`) ou retire (`None`) l'image du pseudo, SOUS la vidéo de l'alerte, au rectangle du cartouche. Le
    /// fichier PNG fait exactement la taille du cartouche en pixels du canevas (jamais mis à l'échelle).
    fn set_alert_name(&mut self, _image: Option<std::path::PathBuf>) {}
    /// Dossier des musiques (`%APPDATA%\obs-leger\musiques`) : les éléments `Music` y désignent un fichier par son nom.
    fn set_music_dir(&mut self, _dir: std::path::PathBuf) {}
    /// Dossier où sont écrites les images des textes (deux fichiers PNG alternés par calque). À donner avant la
    /// construction des scènes ; à défaut, un dossier temporaire.
    fn set_text_dir(&mut self, _dir: std::path::PathBuf) {}
    /// Règle le calque du tchat à l'antenne : affiché ou non, et boîte commune à toutes les scènes (fractions du
    /// cadre). Un changement d'affichage lance le glissement latéral, que `tick_chat` fait avancer.
    fn set_chat_layer(&mut self, _shown: bool, _rect: Transform) {}
    /// Pointe la source image du tchat sur ce fichier PNG, qui fait exactement `width` x `height` pixels du canevas
    /// (jamais mis à l'échelle). Le moteur en garde l'image précédente tant que la nouvelle n'est pas chargée.
    fn set_chat_image(&mut self, _path: std::path::PathBuf, _width: u32, _height: u32) {}
    /// Compteurs de sortie du direct : (images de sortie encodées, images réseau perdues) depuis son début ; `None`
    /// hors direct ou si le moteur ne les mesure pas. Sert à repérer qu'un jeu fait prendre du retard au direct.
    fn output_frames(&self) -> Option<(u64, u64)> {
        None
    }
    /// Emotes animées à poser par-dessus le panneau (rectangles en pixels du panneau, GIF sur disque), au plus 16 ;
    /// liste vide : aucune. Elles suivent le panneau, glissement compris. À appeler avant `set_chat_image` quand de
    /// nouvelles emotes apparaissent et après quand elles disparaissent (jamais d'emote manquante entre deux).
    fn set_chat_emotes(&mut self, _emotes: Vec<chat_layer::ChatEmoteSlot>) {}
    /// Fait avancer le glissement du tchat à l'instant `now` ; rend vrai tant qu'il continue (rappeler alors dans
    /// les 20 ms environ).
    fn tick_chat(&mut self, _now: std::time::Instant) -> bool {
        false
    }
    /// Met à jour le texte des comptes à rebours de la scène à l'antenne (appelée chaque seconde).
    /// Sans effet par défaut : seul le moteur réel dessine un texte.
    fn tick_countdowns(&mut self, _now: std::time::SystemTime) {}
    /// Instant de départ des comptes à rebours de la scène à l'antenne (état d'exécution, jamais enregistré) :
    /// `None` les fige à leur durée entière (hors direct), `Some(t)` les fait décroître depuis `t`.
    fn set_countdown_start(&mut self, _start: Option<std::time::SystemTime>) {}
}

/// Échoue à la compilation sous Windows si `ObsEngine` n'est pas `Send` : `studio-app` le range dans
/// `Box<dyn StreamEngine + Send>`. L'erreur désigne donc exactement l'endroit où `Send` casse.
#[cfg(windows)]
const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<ObsEngine>();
};

/// Rectangle (x, y, largeur, hauteur) en pixels d'un `Transform` normalisé sur un canevas.
/// Le transform est d'abord borné à l'image, puis chaque valeur est arrondie au pixel entier.
pub fn to_canvas_rect(t: Transform, canvas_w: u32, canvas_h: u32) -> (f32, f32, f32, f32) {
    let t = t.clamped();
    let (w, h) = (canvas_w as f32, canvas_h as f32);
    ((t.x * w).round(), (t.y * h).round(), (t.w * w).round(), (t.h * h).round())
}

/// Borne un volume à 0.0..=1.0 ; NaN devient 0.0.
pub fn clamp_volume(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}
