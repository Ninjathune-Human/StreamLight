//! Authentification Twitch d'une application de bureau : flux par code d'appareil (Device Code
//! Grant Flow) avec un client de type Public, donc sans secret client, et stockage du jeton dans le
//! coffre du système (Gestionnaire d'identifiants de Windows).
//!
//! Aucun jeton, code d'appareil ou corps de réponse du serveur n'apparaît dans les messages
//! d'erreur ni dans les sorties `Debug`.

use std::fmt;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// Autorisations demandées à l'utilisateur.
pub const SCOPES: &[&str] = &[
    "user:read:chat",
    "user:write:chat",
    "moderator:manage:banned_users",
    "channel:manage:moderators",
    "channel:read:stream_key",
    "channel:manage:broadcast",
    "channel:read:subscriptions",
];

/// Adresse de production du serveur d'authentification Twitch.
pub const TWITCH_ID_URL: &str = "https://id.twitch.tv";

const DEVICE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";
const KEYRING_SERVICE: &str = "obs-leger";
const KEYRING_USER: &str = "twitch-token";

/// Erreur d'authentification. Les messages sont en français et ne contiennent aucun secret.
#[derive(Debug, Clone, PartialEq)]
pub enum AuthError {
    Network(String),
    BadResponse(String),
    /// Twitch refuse l'identifiant client au démarrage de la connexion (HTTP 400 ou 401).
    ClientRejected,
    Store(String),
    /// Le jeton de renouvellement est refusé (expiré, déjà utilisé) : reconnexion nécessaire.
    RefreshRejected,
    /// L'utilisateur a refusé l'autorisation.
    Denied,
    /// Le code d'appareil a expiré ou n'est plus valable : recommencer la connexion.
    Expired,
    /// Aucun jeton enregistré : lancer la connexion par code.
    NoStoredToken,
    /// Le renouvellement a réussi mais l'enregistrement a échoué. Le jeton de renouvellement est à
    /// usage unique : le nouveau jeton est porté ici (son `Debug` masque les secrets) pour que
    /// l'appelant réessaie `store_token` ; le message affiché ne contient aucun secret.
    StoreAfterRefresh(Token),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Network(m) => write!(f, "Erreur réseau pendant la connexion à Twitch : {m}"),
            AuthError::BadResponse(m) => write!(f, "Réponse inattendue de Twitch : {m}"),
            AuthError::ClientRejected => write!(f, "Identifiant client refusé par Twitch"),
            AuthError::Store(m) => write!(f, "Erreur du coffre de jetons : {m}"),
            AuthError::RefreshRejected => {
                write!(f, "Renouvellement du jeton refusé : reconnexion à Twitch nécessaire")
            }
            AuthError::Denied => write!(f, "Autorisation refusée par l'utilisateur"),
            AuthError::Expired => write!(f, "Le code de connexion a expiré : recommencer la connexion"),
            AuthError::NoStoredToken => write!(f, "Aucun jeton enregistré : connexion à Twitch nécessaire"),
            AuthError::StoreAfterRefresh(_) => write!(
                f,
                "Jeton renouvelé mais enregistrement impossible : réessayer l'enregistrement avant de perdre le jeton"
            ),
        }
    }
}

impl std::error::Error for AuthError {}

/// Jeton utilisateur. `Debug` masque les deux secrets ; la structure n'est pas sérialisable
/// directement (le coffre utilise une forme interne).
#[derive(Clone, PartialEq)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: SystemTime,
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Token")
            .field("access_token", &"<masqué>")
            .field("refresh_token", &"<masqué>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

#[derive(Serialize, Deserialize)]
struct StoredToken {
    access_token: String,
    refresh_token: String,
    expires_at_unix: u64,
}

fn encode(t: &Token) -> String {
    let stored = StoredToken {
        access_token: t.access_token.clone(),
        refresh_token: t.refresh_token.clone(),
        expires_at_unix: t.expires_at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
    };
    // La sérialisation de trois champs simples ne peut pas échouer ; sans quoi on stocke vide
    // et la lecture signalera un coffre illisible.
    serde_json::to_string(&stored).unwrap_or_default()
}

fn decode(s: &str) -> Result<Token, AuthError> {
    // Le contenu n'est jamais cité dans l'erreur.
    let stored: StoredToken = serde_json::from_str(s)
        .map_err(|_| AuthError::Store("jeton illisible dans le coffre".to_string()))?;
    let expires_at = UNIX_EPOCH
        .checked_add(Duration::from_secs(stored.expires_at_unix))
        .ok_or_else(|| AuthError::Store("jeton illisible dans le coffre".to_string()))?;
    Ok(Token { access_token: stored.access_token, refresh_token: stored.refresh_token, expires_at })
}

/// Relit un jeton depuis sa forme enregistrée (exposé pour les tests de coffres personnalisés).
#[doc(hidden)]
pub fn decode_stored(s: &str) -> Result<Token, AuthError> {
    decode(s)
}

/// Coffre de jetons.
pub trait TokenStore: Send + Sync {
    fn store_token(&self, t: &Token) -> Result<(), AuthError>;
    fn load_token(&self) -> Result<Option<Token>, AuthError>;
    /// Efface le jeton ; ne fait rien s'il n'y en a pas.
    fn clear_token(&self) -> Result<(), AuthError>;
}

/// Coffre en mémoire, pour les tests.
#[derive(Default)]
pub struct MemoryStore {
    slot: Mutex<Option<String>>,
}

impl MemoryStore {
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Option<String>>, AuthError> {
        self.slot.lock().map_err(|_| AuthError::Store("coffre mémoire verrouillé".to_string()))
    }
}

impl TokenStore for MemoryStore {
    fn store_token(&self, t: &Token) -> Result<(), AuthError> {
        *self.lock()? = Some(encode(t));
        Ok(())
    }
    fn load_token(&self) -> Result<Option<Token>, AuthError> {
        self.lock()?.as_deref().map(decode).transpose()
    }
    fn clear_token(&self) -> Result<(), AuthError> {
        *self.lock()? = None;
        Ok(())
    }
}

/// Coffre du système via la crate `keyring` (Gestionnaire d'identifiants sous Windows).
/// Le jeton y est enregistré en JSON, service `obs-leger`, utilisateur `twitch-token`.
///
/// Hors Windows, `keyring` n'a aucun coffre persistant dans cette configuration (il se rabattrait
/// sur un coffre factice qui oublie tout au prochain lancement) : toutes les opérations renvoient
/// donc `AuthError::Store("coffre système indisponible sur cette plateforme")`.
pub struct KeyringStore {
    service: String,
    user: String,
}

impl Default for KeyringStore {
    fn default() -> Self {
        Self { service: KEYRING_SERVICE.to_string(), user: KEYRING_USER.to_string() }
    }
}

impl KeyringStore {
    fn entry(&self) -> Result<keyring::Entry, AuthError> {
        if !cfg!(windows) {
            return Err(AuthError::Store("coffre système indisponible sur cette plateforme".to_string()));
        }
        keyring::Entry::new(&self.service, &self.user).map_err(|e| AuthError::Store(e.to_string()))
    }
}

impl TokenStore for KeyringStore {
    fn store_token(&self, t: &Token) -> Result<(), AuthError> {
        self.entry()?.set_password(&encode(t)).map_err(|e| AuthError::Store(e.to_string()))
    }
    fn load_token(&self) -> Result<Option<Token>, AuthError> {
        match self.entry()?.get_password() {
            Ok(s) => decode(&s).map(Some),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(AuthError::Store(e.to_string())),
        }
    }
    fn clear_token(&self) -> Result<(), AuthError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AuthError::Store(e.to_string())),
        }
    }
}

/// Enregistre le jeton dans le coffre du système.
pub fn store_token(t: &Token) -> Result<(), AuthError> {
    KeyringStore::default().store_token(t)
}

/// Lit le jeton du coffre du système (`None` si aucun).
pub fn load_token() -> Result<Option<Token>, AuthError> {
    KeyringStore::default().load_token()
}

/// Efface le jeton du coffre du système.
pub fn clear_token() -> Result<(), AuthError> {
    KeyringStore::default().clear_token()
}

/// Réponse au démarrage du flux : à afficher à l'utilisateur (`user_code`, `verification_uri`).
#[derive(Clone, PartialEq, Eq)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub device_code: String,
    pub interval_secs: u64,
    pub expires_in_secs: u64,
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCode")
            .field("user_code", &self.user_code)
            .field("verification_uri", &self.verification_uri)
            .field("device_code", &"<masqué>")
            .field("interval_secs", &self.interval_secs)
            .field("expires_in_secs", &self.expires_in_secs)
            .finish()
    }
}

/// Résultat d'un seul sondage.
#[derive(Debug)]
pub enum PollResult {
    Granted(Token),
    Pending,
    SlowDown,
    Denied,
    Expired,
}

/// Réglages de l'attente : intervalle de départ, augmentation sur `slow_down`, durée totale.
#[derive(Debug, Clone)]
pub struct PollOptions {
    pub interval: Duration,
    pub slow_down_step: Duration,
    pub deadline: Duration,
}

impl PollOptions {
    /// Valeurs données par Twitch (intervalle et durée de validité) ; +5 s sur `slow_down`
    /// (valeur de la RFC 8628, non précisée par la documentation Twitch).
    pub fn from_device(d: &DeviceCode) -> Self {
        Self {
            interval: Duration::from_secs(d.interval_secs.max(1)),
            slow_down_step: Duration::from_secs(5),
            deadline: Duration::from_secs(d.expires_in_secs),
        }
    }
}

/// Client HTTP avec délais d'attente, pour les appels d'authentification.
pub fn http_client() -> Result<reqwest::Client, AuthError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| AuthError::Network(e.without_url().to_string()))
}

#[derive(Deserialize)]
struct DeviceResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default)]
    interval: u64,
    expires_in: u64,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: u64,
}

#[derive(Deserialize, Default)]
struct ErrorBody {
    message: Option<String>,
    error: Option<String>,
}

fn net_err(e: reqwest::Error) -> AuthError {
    AuthError::Network(e.without_url().to_string())
}

fn url(base_url: &str, path: &str) -> String {
    format!("{}{}", base_url.trim_end_matches('/'), path)
}

fn token_from(resp: TokenResponse) -> Result<Token, AuthError> {
    let expires_at = SystemTime::now()
        .checked_add(Duration::from_secs(resp.expires_in))
        .ok_or_else(|| AuthError::BadResponse("durée de validité du jeton hors limites".to_string()))?;
    Ok(Token { access_token: resp.access_token, refresh_token: resp.refresh_token, expires_at })
}

/// Démarre le flux : `POST {base_url}/oauth2/device` avec `client_id` et `scopes`
/// (liste séparée par des espaces, encodée par le formulaire `x-www-form-urlencoded`).
pub async fn start_device_flow(
    http: &reqwest::Client,
    base_url: &str,
    client_id: &str,
) -> Result<DeviceCode, AuthError> {
    let scopes = SCOPES.join(" ");
    let resp = http
        .post(url(base_url, "/oauth2/device"))
        .form(&[("client_id", client_id), ("scopes", scopes.as_str())])
        .send()
        .await
        .map_err(net_err)?;
    let status = resp.status();
    if status.as_u16() == 400 || status.as_u16() == 401 {
        // Le corps n'est jamais lu ni cité.
        return Err(AuthError::ClientRejected);
    }
    if !status.is_success() {
        return Err(AuthError::BadResponse(format!("HTTP {} au démarrage de la connexion", status.as_u16())));
    }
    let body: DeviceResponse = resp
        .json()
        .await
        .map_err(|_| AuthError::BadResponse("réponse de démarrage illisible".to_string()))?;
    Ok(DeviceCode {
        user_code: body.user_code,
        verification_uri: body.verification_uri,
        device_code: body.device_code,
        interval_secs: body.interval,
        expires_in_secs: body.expires_in,
    })
}

/// Un sondage : `POST {base_url}/oauth2/token` avec le code d'appareil.
pub async fn poll_device_flow(
    http: &reqwest::Client,
    base_url: &str,
    client_id: &str,
    device: &DeviceCode,
) -> Result<PollResult, AuthError> {
    let scopes = SCOPES.join(" ");
    let resp = http
        .post(url(base_url, "/oauth2/token"))
        .form(&[
            ("client_id", client_id),
            ("scopes", scopes.as_str()),
            ("device_code", device.device_code.as_str()),
            ("grant_type", DEVICE_GRANT_TYPE),
        ])
        .send()
        .await
        .map_err(net_err)?;
    let status = resp.status();
    let text = resp.text().await.map_err(net_err)?;
    if status.is_success() {
        let t: TokenResponse = serde_json::from_str(&text)
            .map_err(|_| AuthError::BadResponse("réponse de jeton illisible".to_string()))?;
        return Ok(PollResult::Granted(token_from(t)?));
    }
    if status.as_u16() == 400 {
        let body: ErrorBody = serde_json::from_str(&text).unwrap_or_default();
        // Twitch répond `{"status":400,"message":"authorization_pending"}` ; le champ standard
        // `error` (RFC 8628) est accepté aussi. Les valeurs `slow_down`, `access_denied` et
        // `expired_token` viennent de la RFC : la documentation Twitch ne les liste pas.
        let code = body.message.or(body.error).unwrap_or_default();
        match code.as_str() {
            "authorization_pending" => return Ok(PollResult::Pending),
            "slow_down" => return Ok(PollResult::SlowDown),
            "access_denied" => return Ok(PollResult::Denied),
            "expired_token" | "invalid device code" => return Ok(PollResult::Expired),
            _ => {}
        }
    }
    Err(AuthError::BadResponse(format!("HTTP {} pendant l'attente de l'autorisation", status.as_u16())))
}

/// Attend l'autorisation de l'utilisateur : sonde à intervalle régulier, l'allonge sur `slow_down`
/// et s'arrête à l'échéance (`AuthError::Expired`). Ne boucle jamais indéfiniment : toute réponse
/// inattendue ou erreur réseau met fin à l'attente.
pub async fn wait_for_token(
    http: &reqwest::Client,
    base_url: &str,
    client_id: &str,
    device: &DeviceCode,
    opts: &PollOptions,
) -> Result<Token, AuthError> {
    let start = Instant::now();
    // Au moins 1 ms : un intervalle nul sonderait en boucle serrée.
    let mut interval = opts.interval.max(Duration::from_millis(1));
    loop {
        let remaining = opts.deadline.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(AuthError::Expired);
        }
        tokio::time::sleep(interval.min(remaining)).await;
        match poll_device_flow(http, base_url, client_id, device).await? {
            PollResult::Granted(t) => return Ok(t),
            PollResult::Pending => {}
            PollResult::SlowDown => interval += opts.slow_down_step,
            PollResult::Denied => return Err(AuthError::Denied),
            PollResult::Expired => return Err(AuthError::Expired),
        }
    }
}

/// Échange un jeton de renouvellement contre un nouveau jeton. Un client Public n'envoie pas de
/// secret. Le jeton de renouvellement est à usage unique : enregistrer immédiatement le nouveau.
pub async fn refresh(
    http: &reqwest::Client,
    base_url: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<Token, AuthError> {
    let resp = http
        .post(url(base_url, "/oauth2/token"))
        .form(&[
            ("client_id", client_id),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ])
        .send()
        .await
        .map_err(net_err)?;
    let status = resp.status();
    if status.is_success() {
        let t: TokenResponse = resp
            .json()
            .await
            .map_err(|_| AuthError::BadResponse("réponse de renouvellement illisible".to_string()))?;
        return token_from(t);
    }
    match status.as_u16() {
        400 | 401 => Err(AuthError::RefreshRejected),
        s => Err(AuthError::BadResponse(format!("HTTP {s} au renouvellement du jeton"))),
    }
}

fn refresh_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Renouvelle le jeton enregistré et enregistre le résultat, de façon sérialisée dans le processus
/// (verrou global `tokio::sync::Mutex` : deux renouvellements simultanés s'invalideraient, le jeton
/// de renouvellement étant à usage unique ; le second attend puis relit le jeton déjà renouvelé).
///
/// - Aucun jeton enregistré : `AuthError::NoStoredToken`.
/// - Renouvellement refusé : `AuthError::RefreshRejected`, l'ancien jeton reste en place (rien n'est
///   effacé en silence) ; l'interface relance la connexion par code, dont le résultat le remplacera.
/// - Enregistrement impossible après un renouvellement réussi : `AuthError::StoreAfterRefresh`
///   qui porte le nouveau jeton pour un nouvel essai d'enregistrement.
///
/// Ne protège pas contre un arrêt du processus entre l'échange et l'écriture dans le coffre.
pub async fn refresh_and_store(
    store: &dyn TokenStore,
    http: &reqwest::Client,
    base_url: &str,
    client_id: &str,
) -> Result<Token, AuthError> {
    let _guard = refresh_lock().lock().await;
    let current = store.load_token()?.ok_or(AuthError::NoStoredToken)?;
    let new = refresh(http, base_url, client_id, &current.refresh_token).await?;
    match store.store_token(&new) {
        Ok(()) => Ok(new),
        Err(_) => Err(AuthError::StoreAfterRefresh(new)),
    }
}
