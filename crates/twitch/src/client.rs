use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use reqwest::header::HeaderMap;
use serde::Deserialize;
use serde_json::json;

/// Erreur d'un appel à l'API Twitch. Toujours une valeur, jamais une panique.
#[derive(Debug, Clone, PartialEq)]
pub enum TwitchError {
    Unauthorized,
    RateLimited { retry_after_secs: u64 },
    Other(String),
}

impl fmt::Display for TwitchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TwitchError::Unauthorized => {
                write!(f, "Jeton Twitch refusé ou expiré : reconnexion nécessaire")
            }
            TwitchError::RateLimited { retry_after_secs } => {
                write!(f, "Limite de débit Twitch atteinte : réessayer dans {retry_after_secs} s")
            }
            TwitchError::Other(m) => write!(f, "Erreur Twitch : {m}"),
        }
    }
}

impl std::error::Error for TwitchError {}

/// Actions de modération et d'envoi sur le tchat Twitch.
#[async_trait]
pub trait TwitchApi: Send + Sync {
    async fn ban_user(&self, user_id: &str, reason: &str) -> Result<(), TwitchError>;
    async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError>;
    async fn send_message(&self, text: &str) -> Result<(), TwitchError>;
}

/// Client HTTP de l'API Helix.
///
/// Autorisations (scopes) requises sur le jeton utilisateur :
/// `moderator:manage:banned_users`, `channel:manage:moderators`,
/// `user:read:chat`, `user:write:chat`.
///
/// `user_id` est le propriétaire du jeton : `moderator_id` pour les bannissements,
/// `sender_id` pour les messages.
pub struct HttpTwitch {
    http: Result<reqwest::Client, String>,
    base_url: String,
    client_id: String,
    token: String,
    pub(crate) broadcaster_id: String,
    pub(crate) user_id: String,
}

impl HttpTwitch {
    pub fn new(
        base_url: String,
        client_id: String,
        token: String,
        broadcaster_id: String,
        user_id: String,
    ) -> Self {
        Self::with_timeouts(
            base_url,
            client_id,
            token,
            broadcaster_id,
            user_id,
            Duration::from_secs(10),
            Duration::from_secs(5),
        )
    }

    /// Comme `new`, avec des délais d'attente réglables (total et connexion).
    /// Un dépassement de délai donne `TwitchError::Other`.
    pub fn with_timeouts(
        base_url: String,
        client_id: String,
        token: String,
        broadcaster_id: String,
        user_id: String,
        timeout: Duration,
        connect_timeout: Duration,
    ) -> Self {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .connect_timeout(connect_timeout)
            .build()
            .map_err(|e| e.to_string());
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            client_id,
            token,
            broadcaster_id,
            user_id,
        }
    }

    pub(crate) fn get(&self, path: &str) -> Result<reqwest::RequestBuilder, TwitchError> {
        let http = self
            .http
            .as_ref()
            .map_err(|e| TwitchError::Other(format!("client HTTP indisponible: {e}")))?;
        Ok(http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .header("Client-Id", &self.client_id))
    }

    pub(crate) fn post(&self, path: &str) -> Result<reqwest::RequestBuilder, TwitchError> {
        let http = self
            .http
            .as_ref()
            .map_err(|e| TwitchError::Other(format!("client HTTP indisponible: {e}")))?;
        Ok(http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(&self.token)
            .header("Client-Id", &self.client_id))
    }

    pub(crate) async fn send(&self, req: reqwest::RequestBuilder) -> Result<String, TwitchError> {
        let resp = req
            .send()
            .await
            .map_err(|e| TwitchError::Other(format!("réseau : {e}")))?;
        let status = resp.status();
        if status.as_u16() == 401 {
            return Err(TwitchError::Unauthorized);
        }
        if status.as_u16() == 429 {
            return Err(TwitchError::RateLimited {
                retry_after_secs: retry_after(resp.headers()),
            });
        }
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(TwitchError::Other(format!("HTTP {} : {}", status.as_u16(), body)));
        }
        Ok(body)
    }
}

/// `Retry-After` (secondes) si présent (la forme date HTTP est ignorée et donne 1) ; sinon `Ratelimit-Reset`, horodatage Unix
/// (doc Twitch, guide de l'API) converti en secondes d'attente ; sinon 1.
fn retry_after(h: &HeaderMap) -> u64 {
    let get = |name: &str| {
        h.get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok())
    };
    if let Some(s) = get("retry-after") {
        return s.max(1);
    }
    if let Some(reset) = get("ratelimit-reset") {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        return reset.saturating_sub(now).max(1);
    }
    1
}

#[derive(Deserialize)]
struct SendResponse {
    #[serde(default)]
    data: Vec<SendItem>,
}

#[derive(Deserialize)]
struct SendItem {
    #[serde(default)]
    is_sent: bool,
    drop_reason: Option<DropReason>,
}

#[derive(Deserialize)]
struct DropReason {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[async_trait]
impl TwitchApi for HttpTwitch {
    async fn ban_user(&self, user_id: &str, reason: &str) -> Result<(), TwitchError> {
        let req = self
            .post("/helix/moderation/bans")?
            .query(&[
                ("broadcaster_id", self.broadcaster_id.as_str()),
                ("moderator_id", self.user_id.as_str()),
            ])
            .json(&json!({"data": {"user_id": user_id, "reason": reason}}));
        self.send(req).await.map(|_| ())
    }

    async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError> {
        let req = self.post("/helix/moderation/moderators")?.query(&[
            ("broadcaster_id", self.broadcaster_id.as_str()),
            ("user_id", user_id),
        ]);
        self.send(req).await.map(|_| ())
    }

    async fn send_message(&self, text: &str) -> Result<(), TwitchError> {
        let req = self.post("/helix/chat/messages")?.json(&json!({
            "broadcaster_id": self.broadcaster_id,
            "sender_id": self.user_id,
            "message": text,
        }));
        let body = self.send(req).await?;
        let parsed: SendResponse = serde_json::from_str(&body)
            .map_err(|e| TwitchError::Other(format!("réponse illisible : {e}")))?;
        match parsed.data.first() {
            Some(item) if item.is_sent => Ok(()),
            Some(item) => {
                let why = match &item.drop_reason {
                    Some(d) => format!("{} {}", d.code, d.message).trim().to_string(),
                    None => "raison inconnue".to_string(),
                };
                Err(TwitchError::Other(format!("message non envoyé : {why}")))
            }
            None => Err(TwitchError::Other("réponse sans résultat d'envoi".to_string())),
        }
    }
}
