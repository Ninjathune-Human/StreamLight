use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Badge {
    pub set_id: String,
    pub id: String,
    pub info: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Fragment {
    Text(String),
    /// `animated` : Twitch propose aussi une version GIF animée de cette emote (champ `format` de l'événement).
    Emote {
        id: String,
        name: String,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        animated: bool,
    },
    Mention { login: String, text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub user_id: String,
    pub login: String,
    pub display_name: String,
    pub text: String,
    pub badges: Vec<Badge>,
    pub fragments: Vec<Fragment>,
    /// Couleur du pseudo choisie sur Twitch, `#RRGGBB` ; `None` si absente ou illisible (jamais écrite dans le JSON alors).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// Taille du texte du tchat à l'antenne, en pour cent : plus petite valeur permise.
pub const TEXT_SCALE_MIN: u32 = 75;
/// Plus grande valeur permise.
pub const TEXT_SCALE_MAX: u32 = 200;
/// Pas du réglage.
pub const TEXT_SCALE_STEP: u32 = 5;
/// Valeur par défaut, et celle d'un `tchat.json` qui n'a pas le champ.
pub const TEXT_SCALE_DEFAULT: u32 = 100;

/// Borne une taille de texte (pour cent) de 75 à 200 et la ramène au pas de 5 le plus proche ; `None` si ce n'est
/// pas un nombre. Les infinis sont ramenés aux bornes.
pub fn clamp_text_scale(percent: f64) -> Option<u32> {
    if percent.is_nan() {
        return None;
    }
    let step = f64::from(TEXT_SCALE_STEP);
    let snapped = (percent / step).round() * step;
    Some(snapped.clamp(f64::from(TEXT_SCALE_MIN), f64::from(TEXT_SCALE_MAX)) as u32)
}

/// Normalise la couleur d'un événement Twitch : `#RRGGBB` (hexadécimal, 7 caractères) en majuscules, sinon `None`.
pub fn normalize_color(raw: &str) -> Option<String> {
    let t = raw.trim();
    let hex = t.strip_prefix('#')?;
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(format!("#{}", hex.to_ascii_uppercase()))
    } else {
        None
    }
}

/// Retrait de messages signalé par Twitch (modération).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatRemoval {
    /// Un message supprimé (`channel.chat.message_delete`).
    Message { message_id: String },
    /// Auteur banni ou exclu temporairement : tous ses messages (`channel.chat.clear_user_messages`).
    User { user_id: String },
    /// Tchat vidé (`channel.chat.clear`).
    All,
}
