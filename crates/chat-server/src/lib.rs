//! Serveur de tchat pour l'iPad : page, flux WebSocket des messages et actions de modération.
//!
//! Tout accès exige le jeton de jumelage (`?t=...`), vérifié avant toute mise à niveau WebSocket.

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Value};
use studio_core::bots::BotFilter;
use studio_core::chat::{ChatMessage, ChatRemoval};
use studio_twitch::{SubFeed, SubSignal, TwitchApi, TwitchError};
use subtle::ConstantTimeEq;
use tokio::sync::broadcast::{self, error::RecvError};

/// Taille maximale d'une trame d'action, en octets.
pub const MAX_ACTION_BYTES: usize = 4096;
/// Longueur maximale d'un message envoyé (limite Twitch), en caractères.
pub const MAX_SEND_CHARS: usize = 500;
/// Nombre maximal de comptes masqués par la fonction `hide_user`.
const MAX_HIDDEN: usize = 10_000;
/// Capacité du canal de diffusion ; un client trop lent perd les plus anciens messages.
const BROADCAST_CAPACITY: usize = 256;
/// Taille maximale acceptée par la couche WebSocket avant même de lire la trame
/// (au-delà de MAX_ACTION_BYTES, la trame reçoit une réponse d'erreur au lieu d'une coupure).
const WS_HARD_LIMIT: usize = 64 * 1024;

const PAGE: &str = include_str!("page.html");
/// Politique de sécurité de la page, produite avec elle par `npm run build:chat` (empreintes
/// des blocs `<script>` et `<style>` en ligne incluses).
const PAGE_CSP: &str = include_str!("page.csp");

/// État partagé du serveur.
#[derive(Clone)]
pub struct AppState {
    api: Arc<dyn TwitchApi>,
    tx: broadcast::Sender<ChatMessage>,
    removals: broadcast::Sender<ChatRemoval>,
    subs: broadcast::Sender<SubSignal>,
    sub_feed: Arc<Mutex<Option<SubFeed>>>,
    filter: Arc<Mutex<BotFilter>>,
    hidden: Arc<Mutex<HashSet<String>>>,
    badges: Arc<RwLock<HashMap<String, String>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    /// `filter` est partagé avec l'appli, qui bascule le masquage des bots.
    pub fn new(api: Arc<dyn TwitchApi>, filter: Arc<Mutex<BotFilter>>) -> Self {
        let (tx, _) = broadcast::channel(BROADCAST_CAPACITY);
        let (removals, _) = broadcast::channel(BROADCAST_CAPACITY);
        let (subs, _) = broadcast::channel(BROADCAST_CAPACITY);
        Self {
            api,
            tx,
            removals,
            subs,
            sub_feed: Arc::new(Mutex::new(None)),
            filter,
            hidden: Arc::new(Mutex::new(HashSet::new())),
            badges: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Remplace le catalogue des badges servi à la page : clé `"<set_id>/<id>"`, valeur URL de l'image.
    pub fn set_badge_catalog(&self, catalog: HashMap<String, String>) {
        *self.badges.write().unwrap_or_else(|e| e.into_inner()) = catalog;
    }

    /// Abonnement aux messages visibles (filtre de bots et comptes masqués déjà appliqués) : sert au tchat à l'antenne.
    pub fn subscribe_messages(&self) -> broadcast::Receiver<ChatMessage> {
        self.tx.subscribe()
    }

    /// Abonnement aux retraits de messages signalés par Twitch (suppression, bannissement, tchat vidé).
    pub fn subscribe_removals(&self) -> broadcast::Receiver<ChatRemoval> {
        self.removals.subscribe()
    }

    /// Abonnement aux subs (annonces et état de leur réception) : sert à l'alerte de sub.
    pub fn subscribe_subs(&self) -> broadcast::Receiver<SubSignal> {
        self.subs.subscribe()
    }

    /// Dernier état connu de la réception des subs ; `None` tant que le flux n'a pas tenté de s'abonner.
    pub fn sub_feed(&self) -> Option<SubFeed> {
        *lock(&self.sub_feed)
    }

    /// Nombre de clients WebSocket actuellement abonnés à la diffusion.
    pub fn subscriber_count(&self) -> usize {
        self.tx.receiver_count()
    }
}

/// Diffuse le message s'il est visible (filtre de bots et comptes masqués).
/// Rend `true` si le message a été retenu pour diffusion.
pub fn publish(state: &AppState, msg: ChatMessage) -> bool {
    if !lock(&state.filter).visible(&msg) {
        return false;
    }
    if lock(&state.hidden).contains(&msg.login.trim().to_lowercase()) {
        return false;
    }
    // Aucun abonné : l'envoi échoue, ce qui n'est pas une erreur.
    let _ = state.tx.send(msg);
    true
}

/// Diffuse un retrait (aucun abonné : ce n'est pas une erreur).
pub fn publish_removal(state: &AppState, removal: ChatRemoval) {
    let _ = state.removals.send(removal);
}

/// Diffuse un sub ou l'état de leur réception (celui-ci est aussi mémorisé).
pub fn publish_sub(state: &AppState, signal: SubSignal) {
    if let SubSignal::Feed(feed) = &signal {
        *lock(&state.sub_feed) = Some(*feed);
    }
    let _ = state.subs.send(signal);
}

/// Lit le flux du tchat jusqu'à sa fermeture et publie chaque message visible, ainsi que les retraits.
pub async fn pump(mut stream: studio_twitch::ChatStream, state: AppState) {
    while let Some(event) = stream.next_event().await {
        match event {
            studio_twitch::ChatEvent::Message(msg) => {
                publish(&state, msg);
            }
            studio_twitch::ChatEvent::Removal(r) => publish_removal(&state, r),
            studio_twitch::ChatEvent::Sub(signal) => publish_sub(&state, signal),
        }
    }
}

/// Adresse à ouvrir sur l'iPad (ou à encoder dans le code QR).
pub fn pairing_url(host: &str, port: u16, token: &str) -> String {
    format!("http://{host}:{port}/?t={token}")
}

/// Code QR de l'adresse, au format SVG.
pub fn qr_svg(url: &str) -> String {
    match qrcode::QrCode::new(url.as_bytes()) {
        Ok(code) => code
            .render::<qrcode::render::svg::Color>()
            .min_dimensions(240, 240)
            .build(),
        // Adresse trop longue pour un code QR : document vide mais valide.
        Err(_) => String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"></svg>"),
    }
}

/// Jeton aléatoire de 128 bits (32 caractères hexadécimaux) tiré du générateur du système.
pub fn generate_token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("générateur aléatoire du système indisponible");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn token_matches(given: &str, expected: &str) -> bool {
    given.as_bytes().ct_eq(expected.as_bytes()).into()
}

async fn require_token(
    State(token): State<Arc<String>>,
    req: Request,
    next: Next,
) -> Response {
    let given = Query::<HashMap<String, String>>::try_from_uri(req.uri())
        .ok()
        .and_then(|q| q.0.get("t").cloned());
    match given {
        Some(g) if token_matches(&g, &token) => next.run(req).await,
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

async fn page() -> Response {
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CONTENT_SECURITY_POLICY, PAGE_CSP.trim()),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        Html(PAGE),
    )
        .into_response()
}

async fn badges_route(State(state): State<AppState>) -> Response {
    let body = {
        let catalog = state.badges.read().unwrap_or_else(|e| e.into_inner());
        serde_json::to_string(&*catalog).unwrap_or_else(|_| "{}".to_string())
    };
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

async fn ws_route(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    // Abonnement avant la mise à niveau : aucun message n'est perdu entre les deux.
    let rx = state.tx.subscribe();
    ws.max_message_size(WS_HARD_LIMIT)
        .max_frame_size(WS_HARD_LIMIT)
        .on_upgrade(move |socket| client_loop(socket, state, rx))
}

/// Construit le routeur ; toutes les routes exigent le jeton.
pub fn router(state: AppState, token: String) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/ws", get(ws_route))
        .route("/badges", get(badges_route))
        .with_state(state)
        .layer(middleware::from_fn_with_state(Arc::new(token), require_token))
}

/// Sert le routeur sur un port déjà ouvert (le port 0 est utile aux tests).
pub async fn serve_listener(
    listener: tokio::net::TcpListener,
    state: AppState,
    token: String,
) -> std::io::Result<()> {
    axum::serve(listener, router(state, token)).await
}

/// Ouvre `addr` et sert le routeur. L'appelant choisit l'interface d'écoute.
pub async fn serve(addr: SocketAddr, state: AppState, token: String) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    serve_listener(listener, state, token).await
}

// ---------------------------------------------------------------------------
// Connexion WebSocket
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Action {
    Send {
        text: String,
    },
    Ban {
        user_id: String,
        #[serde(default)]
        reason: String,
    },
    Mod {
        user_id: String,
    },
    HideUser {
        login: String,
    },
    /// Bascule le masquage des bots (le filtre du serveur reste l'unique source de vérité).
    HideBots {
        hide: bool,
    },
}

fn reply_ok() -> String {
    json!({"ok": true}).to_string()
}

fn reply_err(msg: &str) -> String {
    json!({"ok": false, "error": msg}).to_string()
}

fn twitch_error_text(e: &TwitchError) -> String {
    match e {
        TwitchError::Unauthorized => "Autorisation Twitch refusée".to_string(),
        TwitchError::RateLimited { retry_after_secs } => {
            format!("Trop de requêtes, réessayez dans {retry_after_secs} s")
        }
        // Le corps de la réponse n'est jamais montré (même règle que `twitch_error` du coeur).
        TwitchError::Other(_) => "Twitch a renvoyé une erreur : réessayez dans un instant.".to_string(),
    }
}

fn result_reply(r: Result<(), TwitchError>) -> String {
    match r {
        Ok(()) => reply_ok(),
        Err(e) => reply_err(&twitch_error_text(&e)),
    }
}

async fn handle_frame(state: &AppState, text: &str) -> String {
    if text.len() > MAX_ACTION_BYTES {
        return reply_err("Trame trop volumineuse");
    }
    let action: Action = match serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| serde_json::from_value(v).ok())
    {
        Some(a) => a,
        None => return reply_err("Action inconnue ou mal formée"),
    };
    match action {
        Action::Send { text } => {
            if text.trim().is_empty() {
                return reply_err("Le message est vide");
            }
            if text.chars().count() > MAX_SEND_CHARS {
                return reply_err("Le message dépasse 500 caractères");
            }
            result_reply(state.api.send_message(&text).await)
        }
        Action::Ban { user_id, reason } => {
            if user_id.trim().is_empty() {
                return reply_err("Identifiant d'utilisateur manquant");
            }
            result_reply(state.api.ban_user(&user_id, &reason).await)
        }
        Action::Mod { user_id } => {
            if user_id.trim().is_empty() {
                return reply_err("Identifiant d'utilisateur manquant");
            }
            result_reply(state.api.add_moderator(&user_id).await)
        }
        Action::HideUser { login } => {
            let login = login.trim().to_lowercase();
            if login.is_empty() {
                return reply_err("Identifiant de connexion manquant");
            }
            let mut hidden = lock(&state.hidden);
            if hidden.len() >= MAX_HIDDEN && !hidden.contains(&login) {
                return reply_err("Trop de comptes masqués");
            }
            hidden.insert(login);
            reply_ok()
        }
        Action::HideBots { hide } => {
            lock(&state.filter).set_hide(hide);
            reply_ok()
        }
    }
}

async fn client_loop(
    mut socket: WebSocket,
    state: AppState,
    mut rx: broadcast::Receiver<ChatMessage>,
) {
    loop {
        tokio::select! {
            incoming = rx.recv() => match incoming {
                Ok(msg) => {
                    let Ok(json) = serde_json::to_string(&msg) else { continue };
                    if socket.send(Message::Text(json.into())).await.is_err() {
                        return;
                    }
                }
                // Client trop lent : les messages perdus sont ignorés.
                Err(RecvError::Lagged(_)) => continue,
                Err(RecvError::Closed) => return,
            },
            frame = socket.recv() => {
                let reply = match frame {
                    Some(Ok(Message::Text(t))) => handle_frame(&state, t.as_str()).await,
                    Some(Ok(Message::Binary(_))) => reply_err("Trame binaire non prise en charge"),
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return,
                };
                if socket.send(Message::Text(reply.into())).await.is_err() {
                    return;
                }
            }
        }
    }
}
