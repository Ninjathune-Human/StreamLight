//! Catalogue d'images : badges (API Helix) et emotes (CDN statique Twitch).

use std::collections::HashMap;

use serde::Deserialize;

use crate::client::{HttpTwitch, TwitchError};
use crate::eventsub::ParseError;

/// Modèle d'URL des emotes documenté par Twitch :
/// `https://static-cdn.jtvnw.net/emoticons/v2/{id}/{format}/{theme_mode}/{scale}`.
/// On choisit l'image statique, pour fond sombre, en taille moyenne (2.0).
const EMOTE_BASE: &str = "https://static-cdn.jtvnw.net/emoticons/v2";

#[derive(Debug, Clone, Default)]
pub struct ImageCatalog {
    badges: HashMap<(String, String), String>,
}

#[derive(Deserialize)]
struct BadgeResponse {
    data: Option<Vec<BadgeSet>>,
}

#[derive(Deserialize)]
struct BadgeSet {
    set_id: String,
    #[serde(default)]
    versions: Vec<BadgeVersion>,
}

#[derive(Deserialize)]
struct BadgeVersion {
    id: String,
    image_url_2x: Option<String>,
}

fn parse_badges(json: &str) -> Result<Vec<BadgeSet>, ParseError> {
    let r: BadgeResponse =
        serde_json::from_str(json).map_err(|e| ParseError::InvalidJson(e.to_string()))?;
    r.data.ok_or_else(|| ParseError::MissingField("data".to_string()))
}

impl ImageCatalog {
    /// Construit le catalogue depuis les réponses de Get Global Chat Badges et
    /// Get Channel Chat Badges. Un badge du canal remplace le badge global de
    /// même `set_id` et même `id`.
    pub fn from_json(global_badges: &str, channel_badges: &str) -> Result<Self, ParseError> {
        let mut badges = HashMap::new();
        for json in [global_badges, channel_badges] {
            for set in parse_badges(json)? {
                for v in set.versions {
                    if let Some(url) = v.image_url_2x {
                        badges.insert((set.set_id.clone(), v.id), url);
                    }
                }
            }
        }
        Ok(Self { badges })
    }

    /// URL (taille 2x) d'un badge, ou `None` s'il est inconnu.
    pub fn badge_url(&self, set_id: &str, id: &str) -> Option<String> {
        self.badges.get(&(set_id.to_string(), id.to_string())).cloned()
    }

    /// Tous les badges, clés `"<set_id>/<id>"` (forme attendue par le serveur de tchat).
    pub fn badge_map(&self) -> HashMap<String, String> {
        self.badges.iter().map(|((set, id), url)| (format!("{set}/{id}"), url.clone())).collect()
    }

    /// URL d'une emote ; `None` si l'identifiant est vide ou contient un
    /// caractère hors `[A-Za-z0-9_]` (les identifiants Twitch n'en ont pas).
    pub fn emote_url(&self, emote_id: &str) -> Option<String> {
        let valid = !emote_id.is_empty()
            && emote_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        valid.then(|| format!("{EMOTE_BASE}/{emote_id}/static/dark/2.0"))
    }

    /// URL de la version GIF animée d'une emote (à demander seulement si Twitch dit qu'elle existe) ; mêmes règles
    /// d'identifiant que `emote_url`.
    pub fn emote_animated_url(&self, emote_id: &str) -> Option<String> {
        self.emote_url(emote_id).map(|_| format!("{EMOTE_BASE}/{emote_id}/animated/dark/2.0"))
    }
}

impl HttpTwitch {
    /// Télécharge les badges globaux et ceux du canal et construit le catalogue.
    pub async fn fetch_image_catalog(&self) -> Result<ImageCatalog, TwitchError> {
        let global = self.send(self.get("/helix/chat/badges/global")?).await?;
        let channel = self
            .send(
                self.get("/helix/chat/badges")?
                    .query(&[("broadcaster_id", self.broadcaster_id().as_str())]),
            )
            .await?;
        ImageCatalog::from_json(&global, &channel)
            .map_err(|e| TwitchError::Other(format!("réponse illisible : {e}")))
    }
}
