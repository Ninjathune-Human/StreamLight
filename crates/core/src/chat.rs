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
