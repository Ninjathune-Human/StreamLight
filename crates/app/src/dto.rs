//! Formes JSON échangées avec la fenêtre principale (voir `ui/src/main/api.ts`), et leur
//! conversion vers les types de `studio-core` (qui n'ont pas de serde).
//!
//! Les noms de champs suivent exactement le TypeScript : `type`, `text`, `durationSecs`, `x`,
//! `y`, `w`, `h`, `bitrateKbps`, etc. Aucune valeur de l'interface n'est crue : tout est borné ou
//! refusé avec un message français.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serialize};
use studio_core::countdown::{Countdown, DEFAULT_DURATION};
use studio_core::scene::{ItemKind, Scene, SceneItem, Transform};
use studio_engine::{AudioChannel, EngineStats, StatsSnapshot};

/// Longueur maximale d'un texte, en caractères.
pub const MAX_TEXT_CHARS: usize = 500;
/// Nombre maximal d'éléments par scène.
pub const MAX_ITEMS: usize = 50;
/// Longueur maximale du nom d'une scène, en caractères.
pub const MAX_NAME_CHARS: usize = 100;
/// Nombre maximal de scènes.
pub const MAX_SCENES: usize = 100;
/// Durée maximale d'un compte à rebours, en secondes (24 h).
pub const MAX_DURATION_SECS: u64 = studio_core::countdown::MAX_DURATION_SECS;

/// Scène ou liste de scènes refusée ; le message est affichable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError(pub String);

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValidationError {}

fn invalid<T>(msg: impl Into<String>) -> Result<T, ValidationError> {
    Err(ValidationError(msg.into()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransformDto {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// `durationSecs` : durée du compte à rebours en secondes. Les nombres décimaux sont tronqués ; les valeurs
/// négatives, non finies ou au-delà de 24 h sont refusées à la lecture.
fn de_duration_secs<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let v = f64::deserialize(d)?;
    if !v.is_finite() || v < 0.0 || v > MAX_DURATION_SECS as f64 {
        return Err(serde::de::Error::custom("durée du compte à rebours hors limites"));
    }
    Ok(v.floor() as u64)
}

/// Durée absente (fichier ancien, qui n'enregistrait qu'une échéance absolue) : 5 minutes.
fn default_duration_secs() -> u64 {
    DEFAULT_DURATION.as_secs()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ItemKindDto {
    Screen,
    Webcam,
    Text {
        text: String,
    },
    Countdown {
        #[serde(rename = "durationSecs", default = "default_duration_secs", deserialize_with = "de_duration_secs")]
        duration_secs: u64,
    },
    Background {
        theme: String,
        clip: String,
    },
    /// Musique de la scène : nom d'un fichier du dossier des musiques (sans boîte dans le Plan).
    Music {
        file: String,
    },
    /// Avatar : fenêtre de la page avatar capturée, fond vert retiré.
    Avatar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneItemDto {
    pub kind: ItemKindDto,
    pub transform: TransformDto,
    /// Miroir de la webcam ; absent des anciens fichiers (donc désactivé) et omis tant qu'il est désactivé.
    #[serde(default, skip_serializing_if = "is_false")]
    pub mirror: bool,
    /// Calque affiché à l'antenne ; absent des anciens fichiers (donc affiché) et omis tant qu'il est affiché.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub visible: bool,
}

fn yes() -> bool {
    true
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_false(v: &bool) -> bool {
    !*v
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneDto {
    /// Identifiant stable ; vide quand l'interface enregistre une scène connue seulement par son nom.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub items: Vec<SceneItemDto>,
    /// Transition jouée à l'arrivée sur la scène ; absente : coupe franche (les anciens fichiers se lisent tels quels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    /// Raccourci clavier global de la scène (`Ctrl+Alt+Digit1`) ; absent : aucun (les anciens fichiers se lisent tels quels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    /// Son du jeu coupé tant que la scène est à l'antenne ; absent des anciens fichiers et omis tant qu'il est désactivé.
    #[serde(rename = "gameMuted", default, skip_serializing_if = "is_false")]
    pub game_muted: bool,
}

/// Arrondi à six décimales : évite d'afficher `0.7200000286102295` après le passage par `f32`.
fn round6(v: f32) -> f64 {
    (f64::from(v) * 1e6).round() / 1e6
}

impl From<&Transform> for TransformDto {
    fn from(t: &Transform) -> Self {
        Self { x: round6(t.x), y: round6(t.y), w: round6(t.w), h: round6(t.h) }
    }
}

impl From<&Scene> for SceneDto {
    fn from(s: &Scene) -> Self {
        SceneDto {
            id: s.id.clone(),
            name: s.name.clone(),
            transition: s.transition.clone(),
            shortcut: s.shortcut.clone(),
            game_muted: s.game_muted,
            items: s
                .items
                .iter()
                .map(|i| SceneItemDto {
                    kind: match &i.kind {
                        ItemKind::Screen => ItemKindDto::Screen,
                        ItemKind::Webcam => ItemKindDto::Webcam,
                        ItemKind::Text(t) => ItemKindDto::Text { text: t.text.clone() },
                        ItemKind::Background { theme, clip } => ItemKindDto::Background { theme: theme.clone(), clip: clip.clone() },
                        ItemKind::Music { file } => ItemKindDto::Music { file: file.clone() },
                        ItemKind::Avatar => ItemKindDto::Avatar,
                        ItemKind::Countdown(c) => ItemKindDto::Countdown { duration_secs: c.duration.as_secs().min(MAX_DURATION_SECS) },
                    },
                    transform: TransformDto::from(&i.transform),
                    mirror: i.mirror,
                    visible: i.visible,
                })
                .collect(),
        }
    }
}

fn to_f32(name: &str, v: f64) -> Result<f32, ValidationError> {
    if !v.is_finite() {
        return invalid(format!("La valeur « {name} » d'un élément n'est pas un nombre valide."));
    }
    // Un très grand nombre devient infini en `f32` : `Transform::clamped` le ramène dans l'image.
    Ok(v as f32)
}

impl SceneDto {
    /// Valide et convertit. Les transforms sont bornés à l'image par `Transform::clamped`.
    pub fn into_scene(self) -> Result<Scene, ValidationError> {
        // Le nom est enregistré sans espaces en bordure : « Jeu » et « Jeu  » sont la même scène.
        let name = self.name.trim().to_string();
        if name.is_empty() {
            return invalid("Le nom de la scène ne peut pas être vide.");
        }
        if name.chars().count() > MAX_NAME_CHARS {
            return invalid(format!("Le nom de la scène dépasse {MAX_NAME_CHARS} caractères."));
        }
        if self.items.len() > MAX_ITEMS {
            return invalid(format!("Une scène ne peut pas contenir plus de {MAX_ITEMS} éléments."));
        }
        let mut items = Vec::with_capacity(self.items.len());
        let mut has_music = false;
        let mut has_avatar = false;
        for it in self.items {
            let kind = match it.kind {
                ItemKindDto::Screen => ItemKind::Screen,
                ItemKindDto::Webcam => ItemKind::Webcam,
                ItemKindDto::Text { text } => {
                    if text.chars().count() > MAX_TEXT_CHARS {
                        return invalid(format!("Un texte ne peut pas dépasser {MAX_TEXT_CHARS} caractères."));
                    }
                    ItemKind::Text(text.into())
                }
                ItemKindDto::Background { theme, clip } => {
                    if !studio_core::theme::is_valid_id(&theme) {
                        return invalid("L'identifiant du thème d'un fond est invalide.");
                    }
                    if !studio_core::scene::CLIPS.contains(&clip.as_str()) {
                        return invalid("La boucle d'un fond est inconnue.");
                    }
                    ItemKind::Background { theme, clip }
                }
                ItemKindDto::Music { file } => {
                    if !studio_core::music::is_valid_music_name(&file) {
                        return invalid("Le nom du fichier de musique est invalide (wav, mp3, ogg, flac ou m4a, sans dossier).");
                    }
                    if has_music {
                        return invalid("Une scène ne peut contenir qu'une seule musique.");
                    }
                    has_music = true;
                    ItemKind::Music { file }
                }
                ItemKindDto::Avatar => {
                    if has_avatar {
                        return invalid("Une scène ne peut contenir qu'un seul avatar.");
                    }
                    has_avatar = true;
                    ItemKind::Avatar
                }
                ItemKindDto::Countdown { duration_secs } => {
                    if duration_secs > MAX_DURATION_SECS {
                        return invalid("La durée du compte à rebours est hors limites (24 h au plus).");
                    }
                    ItemKind::Countdown(Countdown::new(Duration::from_secs(duration_secs)))
                }
            };
            let t = it.transform;
            let transform = Transform {
                x: to_f32("x", t.x)?,
                y: to_f32("y", t.y)?,
                w: to_f32("w", t.w)?,
                h: to_f32("h", t.h)?,
            }
            .clamped();
            // Une musique n'a pas de boîte : son transform est ramené à l'image entière, sans effet.
            let transform = if matches!(kind, ItemKind::Music { .. }) { Transform::FULL } else { transform };
            // Le miroir n'a de sens que pour une webcam : ailleurs il est ignoré.
            let mirror = it.mirror && kind == ItemKind::Webcam;
            items.push(SceneItem { kind, transform, mirror, visible: it.visible });
        }
        // L'identifiant n'est jamais fabriqué ici : un identifiant mal formé est écarté, il est (re)attribué plus loin.
        let id = if studio_core::scene::is_valid_scene_id(&self.id) { self.id } else { String::new() };
        // Un identifiant de transition mal formé est écarté (coupe franche) ; un identifiant bien formé mais inconnu est
        // gardé tel quel et vaut Aucune au moment de jouer.
        let transition = self.transition.filter(|t| !t.is_empty() && t.len() <= 40 && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
        // Un raccourci invalide (fichier modifié à la main) est écarté ; l'enregistrement d'une scène par l'interface le refuse avant.
        let shortcut = self.shortcut.and_then(|c| studio_core::shortcut::normalize(&c).ok());
        Ok(Scene { id, name, items, transition, shortcut, game_muted: self.game_muted })
    }
}

/// Vérifie une liste de scènes (lecture du fichier) : taille et noms uniques non vides.
pub fn validate_scene_list(scenes: &[Scene]) -> Result<(), ValidationError> {
    if scenes.len() > MAX_SCENES {
        return invalid(format!("Il ne peut pas y avoir plus de {MAX_SCENES} scènes."));
    }
    for (i, s) in scenes.iter().enumerate() {
        if s.name.trim().is_empty() {
            return invalid("Le nom de la scène ne peut pas être vide.");
        }
        if scenes[..i].iter().any(|o| o.name.trim() == s.name.trim()) {
            return invalid(format!("Deux scènes portent le même nom : « {} ».", s.name));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Autres formes du contrat

/// Canal audio : `'Mic' | 'Desktop' | 'Music' | 'Voice'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelDto {
    Mic,
    Desktop,
    Music,
    Voice,
}

impl From<ChannelDto> for AudioChannel {
    fn from(c: ChannelDto) -> Self {
        match c {
            ChannelDto::Mic => AudioChannel::Mic,
            ChannelDto::Desktop => AudioChannel::Desktop,
            ChannelDto::Music => AudioChannel::Music,
            ChannelDto::Voice => AudioChannel::Voice,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatsDto {
    pub bitrate_kbps: u32,
    pub dropped_frames: u32,
    /// `null` : mesure indisponible.
    pub fps: Option<f32>,
    pub cpu_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
}

impl From<EngineStats> for EngineStatsDto {
    fn from(e: EngineStats) -> Self {
        Self {
            bitrate_kbps: e.bitrate_kbps,
            dropped_frames: e.dropped_frames,
            fps: e.fps,
            cpu_pct: e.cpu_pct,
            gpu_pct: e.gpu_pct,
        }
    }
}

/// `get_stats` : `viewers` vaut `null` quand le nombre est inconnu.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsDto {
    pub viewers: Option<u32>,
    pub uptime_secs: u64,
    pub engine: EngineStatsDto,
}

impl From<StatsSnapshot> for StatsDto {
    fn from(s: StatsSnapshot) -> Self {
        Self { viewers: s.viewers, uptime_secs: s.uptime_secs, engine: s.engine.into() }
    }
}

/// `get_status`. `warning` (hors contrat TypeScript d'origine, ignoré par l'interface actuelle)
/// porte un avertissement affichable, par exemple un fichier de scènes illisible remplacé.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDto {
    pub streaming: bool,
    pub webcam_present: bool,
    pub logged_in: bool,
    pub current_scene: Option<String>,
    /// Aperçu natif dans sa fenêtre détachée (faux : dans le cadre « Résultat »).
    pub preview_detached: bool,
    /// Format de l'image diffusée : « 4:3 », « 16:9 » ou « 21:9 ».
    pub output_format: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// Cliché d'état donné à l'interface (`get_status`) : le statut et les réglages de sortie ajoutés depuis.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EtatDto {
    #[serde(flatten)]
    pub status: StatusDto,
    /// Encodage du prochain direct : « qualite », « p4 » ou « p3 ».
    pub encoding: String,
    pub video: studio_core::format::VideoOutput,
}

/// Position et taille de la fenêtre d'aperçu natif, en pixels physiques (mémorisées d'un lancement à l'autre).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct PreviewWindowDto {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl PreviewWindowDto {
    /// Taille raisonnable (ni minuscule ni démesurée) : une valeur lue sur disque n'est jamais crue sur parole.
    pub fn is_sane(&self) -> bool {
        (160..=16_000).contains(&self.width) && (90..=16_000).contains(&self.height) && self.x.abs() < 100_000 && self.y.abs() < 100_000
    }
}

/// `list_microphones` : micros vus par libobs et micro choisi (`None` : défaut de Windows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MicrophonesDto {
    pub devices: Vec<String>,
    pub selected: Option<String>,
}

/// `list_screens` : écrans allumés et écran choisi pour la capture (`None` : écran principal), même s'il est absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreensDto {
    pub devices: Vec<ScreenDto>,
    pub selected: Option<ScreenDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScreenDto {
    pub id: String,
    pub name: String,
}

impl From<studio_engine::select::Screen> for ScreenDto {
    fn from(s: studio_engine::select::Screen) -> Self {
        Self { id: s.id, name: s.name }
    }
}

/// `list_voice_outputs` : sorties audio vues par libobs (sans « Par défaut ») et sortie choisie pour le Vocal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceOutputsDto {
    pub devices: Vec<String>,
    pub selected: Option<String>,
}

/// Catégorie Twitch d'un profil, telle que l'interface la lit et l'écrit (`boxArtUrl` : adresse de la jaquette).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub box_art_url: String,
}

/// Un profil de stream : nom, titre, catégorie et tags.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileDto {
    pub id: String,
    pub name: String,
    pub title: String,
    pub category: Option<CategoryDto>,
    pub tags: Vec<String>,
}

/// État du dernier envoi à Twitch : `idle`, `sending`, `sent` (`at` : secondes Unix) ou `failed` (`kind` :
/// `title`, `refused`, `offline`, `relogin`, `other` ; `message` : la cause, en français, sans secret).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileStatusDto {
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Réponse des commandes de profils : profil actif, liste et état du dernier envoi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesDto {
    pub active: Option<String>,
    pub profiles: Vec<ProfileDto>,
    pub status: ProfileStatusDto,
}

/// `get_levels` : niveaux en direct (0 à 1) et état muet. `available` est faux quand le moteur ne mesure rien.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelsDto {
    pub available: bool,
    pub mic: f32,
    pub desktop: f32,
    pub mic_muted: bool,
    pub desktop_muted: bool,
    /// Niveau de la musique de la scène à l'antenne ; 0 sans musique.
    pub music: f32,
    pub music_muted: bool,
    /// Faux quand la scène à l'antenne n'a pas de musique ou que le moteur ne la mesure pas : « pas de signal ».
    pub music_available: bool,
    /// Niveau du vocal (sortie Windows choisie) ; 0 sans sortie choisie.
    pub voice: f32,
    pub voice_muted: bool,
    /// Vrai quand une sortie est choisie : la tranche Vocal est affichée.
    pub voice_chosen: bool,
    /// Faux quand la sortie choisie est absente (casque éteint) ou que le moteur ne la mesure pas.
    pub voice_available: bool,
}

/// `list_webcams` : caméras vues par libobs et caméra choisie par l'utilisateur (`None` : automatique).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebcamsDto {
    pub devices: Vec<String>,
    pub selected: Option<String>,
    /// Réglages d'image de la caméra choisie.
    pub image: WebcamImageDto,
}

/// Luminosité, contraste, balance des blancs (froid -100 à chaud 100) et teinte (vert -100 à magenta 100), 0 = neutre.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebcamImageDto {
    pub brightness: i32,
    pub contrast: i32,
    pub warmth: i32,
    /// Teinte : vert (négatif) à magenta (positif).
    pub tint: i32,
}

impl From<studio_core::webcam_image::WebcamImage> for WebcamImageDto {
    fn from(i: studio_core::webcam_image::WebcamImage) -> Self {
        Self { brightness: i.brightness, contrast: i.contrast, warmth: i.warmth, tint: i.tint }
    }
}

/// `login_start` : aucun secret, seulement ce qui s'affiche à l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeDto {
    pub user_code: String,
    pub verification_uri: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LoginState {
    Pending,
    Done,
    Expired,
    Denied,
}

/// `login_poll`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LoginPollDto {
    pub state: LoginState,
}

/// `chat_pairing` : adresse à ouvrir sur l'iPad et son code QR (SVG).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatPairingDto {
    pub url: String,
    pub qr_svg: String,
}

/// Convertit un instant en secondes Unix (0 avant 1970), utile aux tests et à la persistance.
pub fn unix_secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Un thème proposé dans le menu « Thème » : identifiant, nom et affiches (images `data:`, une par boucle).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeDto {
    pub id: String,
    pub name: String,
    pub posters: std::collections::BTreeMap<String, String>,
}

/// Tchat à l'antenne (`get_chat_layer` / `set_chat_layer`) : affiché ou non, et boîte commune à toutes les scènes
/// (fractions du cadre).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct ChatLayerDto {
    pub shown: bool,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl ChatLayerDto {
    /// Masqué, boîte par défaut : x 2 %, y 52 %, largeur 26 %, hauteur 44 %.
    pub const DEFAULT: ChatLayerDto = ChatLayerDto { shown: false, x: 0.02, y: 0.52, w: 0.26, h: 0.44 };
    /// Taille minimale d'un côté de la boîte (fraction du cadre).
    pub const MIN_SIDE: f64 = 0.05;

    /// Valide et borne : une valeur non finie est refusée, la boîte est ramenée dans le cadre.
    pub fn sanitized(self) -> Result<ChatLayerDto, ValidationError> {
        if ![self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite()) {
            return invalid("La boîte du tchat contient une valeur qui n'est pas un nombre valide.".to_string());
        }
        let w = self.w.clamp(Self::MIN_SIDE, 1.0);
        let h = self.h.clamp(Self::MIN_SIDE, 1.0);
        Ok(ChatLayerDto { shown: self.shown, x: self.x.clamp(0.0, 1.0 - w), y: self.y.clamp(0.0, 1.0 - h), w, h })
    }

    pub fn rect(&self) -> studio_core::scene::Transform {
        studio_core::scene::Transform { x: self.x as f32, y: self.y as f32, w: self.w as f32, h: self.h as f32 }
    }
}

/// Ce que portent `get_chat_layer` et `set_chat_layer` : la boîte (aplatie, comme avant) et la taille du texte du tchat
/// en pour cent. À l'envoi, `textScale` absent veut dire « inchangée » ; à la réponse il est toujours là.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, serde::Deserialize)]
pub struct ChatLayerFullDto {
    #[serde(flatten)]
    pub layer: ChatLayerDto,
    #[serde(rename = "textScale", default, skip_serializing_if = "Option::is_none")]
    pub text_scale: Option<f64>,
}

/// `get_sub_alert` : l'alerte de sub, son interrupteur (actif par défaut) et si elle est installée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubAlertDto {
    pub enabled: bool,
    pub available: bool,
    /// Twitch refuse les subs faute de droit : l'utilisateur doit se reconnecter (la ligne l'indique).
    pub reconnect_required: bool,
}

/// `get_pause_mute` : « Couper le micro en Pause ».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PauseMuteDto {
    pub enabled: bool,
}

/// `get_theme_chain` : enchaînement entre compositions du thème Faisceau (`rubans`, `sable` ou `lumiere`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeChainDto {
    pub chain: String,
}
