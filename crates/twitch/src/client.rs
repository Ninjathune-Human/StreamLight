use std::fmt;
use std::sync::RwLock;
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

/// Clé de diffusion. Ni `Debug` ni aucun affichage ne la montrent : seule `expose` la rend, pour
/// la remettre au moteur de diffusion.
#[derive(Clone, PartialEq, Eq)]
pub struct StreamKey(String);

impl StreamKey {
    pub fn new(key: String) -> Self {
        Self(key)
    }

    /// Valeur de la clé. À n'utiliser que pour la donner au moteur de diffusion.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for StreamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StreamKey(<masquée>)")
    }
}

/// Utilisateur propriétaire du jeton (Get Users sans paramètre).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwitchUser {
    pub id: String,
    /// Nom de connexion, en minuscules.
    pub login: String,
}

/// Catégorie Twitch (`GET /helix/search/categories`) ; `box_art_url` vide si Twitch n'en donne pas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwitchCategory {
    pub id: String,
    pub name: String,
    pub box_art_url: String,
}

/// Réglages actuels de la chaîne (`GET /helix/channels`) ; `game_id` et `game_name` vides sans catégorie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwitchChannel {
    pub title: String,
    pub game_id: String,
    pub game_name: String,
    pub tags: Vec<String>,
}

/// Actions de modération, d'envoi sur le tchat et lectures utiles à la diffusion.
#[async_trait]
pub trait TwitchApi: Send + Sync {
    async fn ban_user(&self, user_id: &str, reason: &str) -> Result<(), TwitchError>;
    async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError>;
    async fn send_message(&self, text: &str) -> Result<(), TwitchError>;
    /// Clé de diffusion de la chaîne (`GET /helix/streams/key`, portée `channel:read:stream_key`).
    async fn get_stream_key(&self) -> Result<StreamKey, TwitchError>;
    /// Spectateurs de la chaîne ; `None` si elle n'est pas en ligne (`GET /helix/streams`).
    async fn get_viewer_count(&self) -> Result<Option<u32>, TwitchError>;
    /// Utilisateur du jeton (`GET /helix/users` sans paramètre).
    async fn get_user(&self) -> Result<TwitchUser, TwitchError>;
    /// Règle titre, catégorie et tags de la chaîne (`PATCH /helix/channels`, portée `channel:manage:broadcast`).
    /// `game_id` vide : catégorie effacée. Un refus de Twitch (400) est `Other("HTTP 400 : …")`.
    async fn update_channel(&self, _title: &str, _game_id: &str, _tags: &[String]) -> Result<(), TwitchError> {
        Err(TwitchError::Other("réglage de la chaîne non pris en charge".to_string()))
    }
    /// Titre, catégorie et tags actuels de la chaîne (`GET /helix/channels`).
    async fn get_channel(&self) -> Result<TwitchChannel, TwitchError> {
        Err(TwitchError::Other("lecture de la chaîne non prise en charge".to_string()))
    }
    /// Catégories qui correspondent à la recherche, 8 au plus (`GET /helix/search/categories`).
    async fn search_categories(&self, _query: &str) -> Result<Vec<TwitchCategory>, TwitchError> {
        Ok(Vec::new())
    }
    /// Remplace le jeton d'accès et l'identifiant de l'utilisateur (aussi celui de la chaîne : la
    /// clé de diffusion exige que les deux coïncident) pour les appels suivants.
    fn set_session(&self, access_token: &str, user_id: &str);
    /// Remplace l'identifiant client envoyé aux appels suivants (changement de configuration). Sans effet par défaut.
    fn set_client_id(&self, _client_id: &str) {}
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
    client_id: RwLock<String>,
    session: RwLock<Session>,
}

struct Session {
    token: String,
    broadcaster_id: String,
    user_id: String,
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
            client_id: RwLock::new(client_id),
            session: RwLock::new(Session { token, broadcaster_id, user_id }),
        }
    }

    fn client_id(&self) -> String {
        self.client_id.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn token(&self) -> String {
        self.session.read().unwrap_or_else(|e| e.into_inner()).token.clone()
    }

    /// Identifiant de la chaîne (copie).
    pub(crate) fn broadcaster_id(&self) -> String {
        self.session.read().unwrap_or_else(|e| e.into_inner()).broadcaster_id.clone()
    }

    /// Identifiant du propriétaire du jeton (copie).
    pub(crate) fn user_id(&self) -> String {
        self.session.read().unwrap_or_else(|e| e.into_inner()).user_id.clone()
    }

    pub(crate) fn get(&self, path: &str) -> Result<reqwest::RequestBuilder, TwitchError> {
        let http = self
            .http
            .as_ref()
            .map_err(|e| TwitchError::Other(format!("client HTTP indisponible: {e}")))?;
        Ok(http
            .get(format!("{}{}", self.base_url, path))
            .bearer_auth(self.token())
            .header("Client-Id", self.client_id()))
    }

    pub(crate) fn post(&self, path: &str) -> Result<reqwest::RequestBuilder, TwitchError> {
        let http = self
            .http
            .as_ref()
            .map_err(|e| TwitchError::Other(format!("client HTTP indisponible: {e}")))?;
        Ok(http
            .post(format!("{}{}", self.base_url, path))
            .bearer_auth(self.token())
            .header("Client-Id", self.client_id()))
    }

    pub(crate) fn patch(&self, path: &str) -> Result<reqwest::RequestBuilder, TwitchError> {
        let http = self
            .http
            .as_ref()
            .map_err(|e| TwitchError::Other(format!("client HTTP indisponible: {e}")))?;
        Ok(http
            .patch(format!("{}{}", self.base_url, path))
            .bearer_auth(self.token())
            .header("Client-Id", self.client_id()))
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
                ("broadcaster_id", self.broadcaster_id().as_str()),
                ("moderator_id", self.user_id().as_str()),
            ])
            .json(&json!({"data": {"user_id": user_id, "reason": reason}}));
        self.send(req).await.map(|_| ())
    }

    async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError> {
        let req = self.post("/helix/moderation/moderators")?.query(&[
            ("broadcaster_id", self.broadcaster_id().as_str()),
            ("user_id", user_id),
        ]);
        self.send(req).await.map(|_| ())
    }

    async fn send_message(&self, text: &str) -> Result<(), TwitchError> {
        let req = self.post("/helix/chat/messages")?.json(&json!({
            "broadcaster_id": self.broadcaster_id(),
            "sender_id": self.user_id(),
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

    async fn get_stream_key(&self) -> Result<StreamKey, TwitchError> {
        let broadcaster = self.broadcaster_id();
        let req = self.get("/helix/streams/key")?.query(&[("broadcaster_id", broadcaster.as_str())]);
        let body = self.send(req).await?;
        // Aucune erreur de lecture n'est recopiée : elle pourrait citer un fragment de la clé.
        let parsed: KeyResponse = serde_json::from_str(&body)
            .map_err(|_| TwitchError::Other("réponse de clé de diffusion illisible".to_string()))?;
        match parsed.data.into_iter().next() {
            Some(item) if !item.stream_key.trim().is_empty() => Ok(StreamKey::new(item.stream_key)),
            _ => Err(TwitchError::Other("réponse sans clé de diffusion".to_string())),
        }
    }

    async fn get_viewer_count(&self) -> Result<Option<u32>, TwitchError> {
        let broadcaster = self.broadcaster_id();
        let req = self.get("/helix/streams")?.query(&[("user_id", broadcaster.as_str())]);
        let body = self.send(req).await?;
        let parsed: StreamsResponse = serde_json::from_str(&body)
            .map_err(|_| TwitchError::Other("réponse des spectateurs illisible".to_string()))?;
        Ok(parsed.data.first().map(|s| s.viewer_count))
    }

    async fn get_user(&self) -> Result<TwitchUser, TwitchError> {
        let body = self.send(self.get("/helix/users")?).await?;
        let parsed: UsersResponse = serde_json::from_str(&body)
            .map_err(|_| TwitchError::Other("réponse de l'utilisateur illisible".to_string()))?;
        match parsed.data.into_iter().next() {
            Some(u) if !u.id.is_empty() => {
                Ok(TwitchUser { id: u.id, login: u.login.trim().to_lowercase() })
            }
            _ => Err(TwitchError::Other("réponse sans utilisateur".to_string())),
        }
    }

    async fn update_channel(&self, title: &str, game_id: &str, tags: &[String]) -> Result<(), TwitchError> {
        let game = if game_id.trim().is_empty() { "0" } else { game_id };
        let req = self
            .patch("/helix/channels")?
            .query(&[("broadcaster_id", self.broadcaster_id().as_str())])
            .json(&json!({"title": title, "game_id": game, "tags": tags}));
        self.send(req).await.map(|_| ())
    }

    async fn get_channel(&self) -> Result<TwitchChannel, TwitchError> {
        let req = self.get("/helix/channels")?.query(&[("broadcaster_id", self.broadcaster_id().as_str())]);
        let body = self.send(req).await?;
        let parsed: ChannelsResponse = serde_json::from_str(&body)
            .map_err(|_| TwitchError::Other("réponse de la chaîne illisible".to_string()))?;
        let c = parsed.data.into_iter().next().ok_or_else(|| TwitchError::Other("réponse sans chaîne".to_string()))?;
        Ok(TwitchChannel { title: c.title, game_id: c.game_id, game_name: c.game_name, tags: c.tags })
    }

    async fn search_categories(&self, query: &str) -> Result<Vec<TwitchCategory>, TwitchError> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        let req = self.get("/helix/search/categories")?.query(&[("query", q), ("first", "8")]);
        let body = self.send(req).await?;
        let parsed: CategoriesResponse = serde_json::from_str(&body)
            .map_err(|_| TwitchError::Other("réponse des catégories illisible".to_string()))?;
        Ok(parsed
            .data
            .into_iter()
            .filter(|c| !c.id.is_empty() && !c.name.is_empty())
            .map(|c| TwitchCategory {
                id: c.id,
                name: c.name,
                box_art_url: c.box_art_url.replace("{width}x{height}", "52x72"),
            })
            .collect())
    }

    fn set_client_id(&self, client_id: &str) {
        *self.client_id.write().unwrap_or_else(|e| e.into_inner()) = client_id.to_string();
    }

    fn set_session(&self, access_token: &str, user_id: &str) {
        let mut s = self.session.write().unwrap_or_else(|e| e.into_inner());
        s.token = access_token.to_string();
        s.user_id = user_id.to_string();
        s.broadcaster_id = user_id.to_string();
    }
}

#[derive(Deserialize)]
struct KeyResponse {
    data: Vec<KeyItem>,
}

#[derive(Deserialize)]
struct KeyItem {
    stream_key: String,
}

#[derive(Deserialize)]
struct StreamsResponse {
    data: Vec<StreamItem>,
}

#[derive(Deserialize)]
struct StreamItem {
    viewer_count: u32,
}

#[derive(Deserialize)]
struct UsersResponse {
    data: Vec<UserItem>,
}

#[derive(Deserialize)]
struct UserItem {
    id: String,
    login: String,
}


#[derive(Deserialize)]
struct ChannelsResponse {
    data: Vec<ChannelItem>,
}

#[derive(Deserialize)]
struct ChannelItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    game_id: String,
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct CategoriesResponse {
    data: Vec<CategoryItem>,
}

#[derive(Deserialize)]
struct CategoryItem {
    id: String,
    name: String,
    #[serde(default)]
    box_art_url: String,
}
