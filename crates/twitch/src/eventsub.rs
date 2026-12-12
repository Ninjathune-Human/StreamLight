//! Réception du tchat Twitch par EventSub (WebSocket) : analyse des messages
//! et flux avec reconnexion automatique.

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{json, Value};
use studio_core::alert::{SubKind, SubNotice};
use studio_core::chat::{Badge, ChatMessage, ChatRemoval, Fragment};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use crate::client::{HttpTwitch, TwitchError};

/// Adresse de production du serveur EventSub WebSocket.
pub const EVENTSUB_WS_URL: &str = "wss://eventsub.wss.twitch.tv/ws";

const CHAT_TYPE: &str = "channel.chat.message";
const DELETE_TYPE: &str = "channel.chat.message_delete";
const CLEAR_USER_TYPE: &str = "channel.chat.clear_user_messages";
const CLEAR_TYPE: &str = "channel.chat.clear";
const SUBSCRIBE_TYPE: &str = "channel.subscribe";
const RESUB_TYPE: &str = "channel.subscription.message";
const GIFT_TYPE: &str = "channel.subscription.gift";

// ---------------------------------------------------------------------------
// Analyse
// ---------------------------------------------------------------------------

/// Erreur d'analyse d'un message EventSub.
#[derive(Debug, Clone, PartialEq)]
pub enum ParseError {
    InvalidJson(String),
    MissingField(String),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::InvalidJson(m) => write!(f, "JSON invalide : {m}"),
            ParseError::MissingField(n) => write!(f, "champ manquant : {n}"),
        }
    }
}

impl std::error::Error for ParseError {}

fn parse_json(json: &str) -> Result<Value, ParseError> {
    serde_json::from_str(json).map_err(|e| ParseError::InvalidJson(e.to_string()))
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Result<&'a str, ParseError> {
    let mut cur = v;
    for key in path {
        cur = cur
            .get(key)
            .ok_or_else(|| ParseError::MissingField(path.join(".")))?;
    }
    cur.as_str()
        .ok_or_else(|| ParseError::MissingField(path.join(".")))
}

fn string_at(v: &Value, path: &[&str]) -> Result<String, ParseError> {
    str_at(v, path).map(str::to_string)
}

fn fragment_from(f: &Value) -> Result<Fragment, ParseError> {
    let text = string_at(f, &["text"]).map_err(|_| ParseError::MissingField("fragment.text".into()))?;
    match str_at(f, &["type"]).unwrap_or("text") {
        // Emote ou mention sans détail (`null`) : dégradé en texte, le message reste lisible.
        "emote" => Ok(match string_at(f, &["emote", "id"]) {
            Ok(id) => {
                let animated = f
                    .get("emote")
                    .and_then(|e| e.get("format"))
                    .and_then(Value::as_array)
                    .is_some_and(|a| a.iter().any(|v| v.as_str() == Some("animated")));
                Fragment::Emote { id, name: text, animated }
            }
            Err(_) => Fragment::Text(text),
        }),
        "mention" => Ok(match string_at(f, &["mention", "user_login"]) {
            Ok(login) => Fragment::Mention { login, text },
            Err(_) => Fragment::Text(text),
        }),
        // texte, cheermote et types inconnus : conservés comme texte
        _ => Ok(Fragment::Text(text)),
    }
}

/// Analyse la charge utile (`payload`) d'une notification `channel.chat.message`.
pub fn parse_chat_event(json: &str) -> Result<ChatMessage, ParseError> {
    chat_from_value(&parse_json(json)?)
}

fn chat_from_value(payload: &Value) -> Result<ChatMessage, ParseError> {
    let ev = payload
        .get("event")
        .ok_or_else(|| ParseError::MissingField("event".into()))?;
    let id = string_at(ev, &["message_id"]).map_err(|_| ParseError::MissingField("event.message_id".into()))?;
    let user_id = string_at(ev, &["chatter_user_id"])
        .map_err(|_| ParseError::MissingField("event.chatter_user_id".into()))?;
    let login = string_at(ev, &["chatter_user_login"])
        .map_err(|_| ParseError::MissingField("event.chatter_user_login".into()))?;
    let display_name = string_at(ev, &["chatter_user_name"])
        .map_err(|_| ParseError::MissingField("event.chatter_user_name".into()))?;
    let text = string_at(ev, &["message", "text"])
        .map_err(|_| ParseError::MissingField("event.message.text".into()))?;

    let mut badges = Vec::new();
    if let Some(list) = ev.get("badges").and_then(Value::as_array) {
        for b in list {
            badges.push(Badge {
                set_id: string_at(b, &["set_id"])
                    .map_err(|_| ParseError::MissingField("event.badges.set_id".into()))?,
                id: string_at(b, &["id"])
                    .map_err(|_| ParseError::MissingField("event.badges.id".into()))?,
                info: str_at(b, &["info"]).unwrap_or("").to_string(),
            });
        }
    }

    let mut fragments = Vec::new();
    if let Some(list) = ev
        .get("message")
        .and_then(|m| m.get("fragments"))
        .and_then(Value::as_array)
    {
        for f in list {
            fragments.push(fragment_from(f)?);
        }
    }

    let color = ev.get("color").and_then(Value::as_str).and_then(studio_core::chat::normalize_color);

    Ok(ChatMessage { id, user_id, login, display_name, text, badges, fragments, color })
}

fn opt_string(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn count_at(v: &Value, key: &str) -> Result<u32, ParseError> {
    let n = v
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| ParseError::MissingField(format!("payload.event.{key}")))?;
    Ok(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Sub annoncé par un des trois événements ; `None` pour un sub reçu en cadeau (`is_gift`) : le donateur est
/// remercié une seule fois, par `channel.subscription.gift`. Les noms sont ceux de la documentation : `user_name`
/// (affichage) et `user_login` ; ils sont nuls pour un donateur anonyme.
fn sub_from_value(kind: &str, payload: &Value) -> Result<Option<SubNotice>, ParseError> {
    let event = payload.get("event").ok_or_else(|| ParseError::MissingField("payload.event".into()))?;
    let (kind, anonymous) = match kind {
        SUBSCRIBE_TYPE => {
            let is_gift = event
                .get("is_gift")
                .and_then(Value::as_bool)
                .ok_or_else(|| ParseError::MissingField("payload.event.is_gift".into()))?;
            if is_gift {
                return Ok(None);
            }
            (SubKind::New, false)
        }
        RESUB_TYPE => (SubKind::Resub { months: count_at(event, "cumulative_months")? }, false),
        _ => {
            let anonymous = event.get("is_anonymous").and_then(Value::as_bool).unwrap_or(false);
            (SubKind::Gift { total: count_at(event, "total")?, anonymous }, anonymous)
        }
    };
    if !anonymous && event.get("user_login").and_then(Value::as_str).is_none() {
        return Err(ParseError::MissingField("payload.event.user_login".into()));
    }
    Ok(Some(SubNotice { display_name: opt_string(event, "user_name"), login: opt_string(event, "user_login"), kind }))
}

/// Message de l'enveloppe WebSocket EventSub.
#[derive(Debug, Clone, PartialEq)]
pub enum WsEvent {
    Welcome { session_id: String, keepalive_secs: u64 },
    Keepalive,
    Chat(ChatMessage),
    /// Message supprimé, auteur banni ou tchat vidé.
    Removal(ChatRemoval),
    /// Sub, réabonnement ou don de subs. `id` est l'identifiant de la notification (déduplication).
    Sub { id: String, notice: SubNotice },
    Reconnect { url: String },
    Revoked,
    Ignored,
}

/// Analyse une enveloppe `{ "metadata": {...}, "payload": {...} }`.
pub fn parse_ws_message(json: &str) -> Result<WsEvent, ParseError> {
    let v = parse_json(json)?;
    let kind = string_at(&v, &["metadata", "message_type"])?;
    let payload = v.get("payload").unwrap_or(&Value::Null);
    match kind.as_str() {
        "session_welcome" => Ok(WsEvent::Welcome {
            session_id: string_at(payload, &["session", "id"])
                .map_err(|_| ParseError::MissingField("payload.session.id".into()))?,
            keepalive_secs: payload
                .get("session")
                .and_then(|s| s.get("keepalive_timeout_seconds"))
                .and_then(Value::as_u64)
                .unwrap_or(10),
        }),
        "session_keepalive" => Ok(WsEvent::Keepalive),
        "session_reconnect" => Ok(WsEvent::Reconnect {
            url: string_at(payload, &["session", "reconnect_url"])
                .map_err(|_| ParseError::MissingField("payload.session.reconnect_url".into()))?,
        }),
        "revocation" => Ok(WsEvent::Revoked),
        "notification" => {
            match str_at(payload, &["subscription", "type"]) {
                Ok(CHAT_TYPE) => Ok(WsEvent::Chat(chat_from_value(payload)?)),
                Ok(DELETE_TYPE) => Ok(WsEvent::Removal(ChatRemoval::Message {
                    message_id: string_at(payload, &["event", "message_id"])?,
                })),
                Ok(CLEAR_USER_TYPE) => Ok(WsEvent::Removal(ChatRemoval::User {
                    user_id: string_at(payload, &["event", "target_user_id"])?,
                })),
                Ok(CLEAR_TYPE) => Ok(WsEvent::Removal(ChatRemoval::All)),
                Ok(kind @ (SUBSCRIBE_TYPE | RESUB_TYPE | GIFT_TYPE)) => {
                    let id = string_at(&v, &["metadata", "message_id"])?;
                    Ok(sub_from_value(kind, payload)?.map_or(WsEvent::Ignored, |notice| WsEvent::Sub { id, notice }))
                }
                _ => Ok(WsEvent::Ignored),
            }
        }
        _ => Ok(WsEvent::Ignored),
    }
}

// ---------------------------------------------------------------------------
// Abonnement
// ---------------------------------------------------------------------------

impl HttpTwitch {
    async fn subscribe_type(&self, kind: &str, session_id: &str) -> Result<(), TwitchError> {
        let condition = json!({
            "broadcaster_user_id": self.broadcaster_id(),
            "user_id": self.user_id(),
        });
        self.subscribe_with(kind, condition, session_id).await
    }

    /// Abonnement dont la condition ne porte que le diffuseur (événements de la chaîne : subs).
    async fn subscribe_channel_type(&self, kind: &str, session_id: &str) -> Result<(), TwitchError> {
        let condition = json!({"broadcaster_user_id": self.broadcaster_id()});
        self.subscribe_with(kind, condition, session_id).await
    }

    async fn subscribe_with(&self, kind: &str, condition: Value, session_id: &str) -> Result<(), TwitchError> {
        let req = self.post("/helix/eventsub/subscriptions")?.json(&json!({
            "type": kind,
            "version": "1",
            "condition": condition,
            "transport": {"method": "websocket", "session_id": session_id},
        }));
        self.send(req).await.map(|_| ())
    }
}

/// Crée l'abonnement `channel.chat.message` pour une session WebSocket.
#[async_trait]
pub trait ChatSubscriber: Send + Sync {
    async fn subscribe_chat(&self, session_id: &str) -> Result<(), TwitchError>;

    /// Abonnements aux suppressions (message supprimé, auteur banni, tchat vidé). Un refus n'arrête pas le tchat :
    /// les messages continuent d'arriver, seules les suppressions ne sont pas répercutées. Sans effet par défaut.
    async fn subscribe_removals(&self, _session_id: &str) -> Result<(), TwitchError> {
        Ok(())
    }

    /// Abonnements aux subs (sub, réabonnement, don). Un refus n'arrête pas le tchat : le flux signale seulement
    /// que l'alerte de sub ne reçoit rien (`SubFeed`). Sans effet par défaut.
    async fn subscribe_subs(&self, _session_id: &str) -> Result<(), TwitchError> {
        Ok(())
    }
}

#[async_trait]
impl ChatSubscriber for HttpTwitch {
    /// Scopes requis : `user:read:chat` (jeton utilisateur du compte `user_id`).
    async fn subscribe_chat(&self, session_id: &str) -> Result<(), TwitchError> {
        self.subscribe_type(CHAT_TYPE, session_id).await
    }

    /// Mêmes conditions et même scope `user:read:chat` que le message (documentation EventSub, version 1).
    async fn subscribe_removals(&self, session_id: &str) -> Result<(), TwitchError> {
        let mut first_error = None;
        for kind in [DELETE_TYPE, CLEAR_USER_TYPE, CLEAR_TYPE] {
            if let Err(e) = self.subscribe_type(kind, session_id).await {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Scope `channel:read:subscriptions` (documentation EventSub, version 1) ; condition : le diffuseur seul.
    async fn subscribe_subs(&self, session_id: &str) -> Result<(), TwitchError> {
        let mut first_error = None;
        for kind in [SUBSCRIBE_TYPE, RESUB_TYPE, GIFT_TYPE] {
            match self.subscribe_channel_type(kind, session_id).await {
                // Déjà abonné (nouvel essai après un échec partiel) : rien à faire.
                Err(TwitchError::Other(m)) if m.starts_with("HTTP 409") => {}
                Err(e) => {
                    first_error.get_or_insert(e);
                }
                Ok(()) => {}
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}

// ---------------------------------------------------------------------------
// Flux
// ---------------------------------------------------------------------------

/// Réglages du flux ; les valeurs par défaut sont celles de la production.
#[derive(Debug, Clone)]
pub struct StreamConfig {
    /// Marge ajoutée au délai de keepalive avant de déclarer la connexion morte.
    pub grace: Duration,
    /// Première attente avant une nouvelle tentative (doublée à chaque échec).
    pub backoff_base: Duration,
    /// Plafond de l'attente entre deux tentatives.
    pub backoff_max: Duration,
    /// Après un reconnect : durée de silence qui termine la lecture de l'ancienne connexion.
    pub drain_idle: Duration,
    /// Capacité du canal vers le consommateur.
    pub channel_capacity: usize,
    /// Nombre d'identifiants récents retenus pour la déduplication.
    pub dedup_window: usize,
    /// Délai maximal pour établir une connexion WebSocket.
    pub connect_timeout: Duration,
    /// Attente avant de retenter l'abonnement aux subs quand il a échoué (jeton ou droit rétabli entre-temps).
    pub sub_retry: Duration,
}

impl Default for StreamConfig {
    fn default() -> Self {
        Self {
            grace: Duration::from_secs(5),
            backoff_base: Duration::from_secs(1),
            backoff_max: Duration::from_secs(30),
            drain_idle: Duration::from_millis(500),
            channel_capacity: 256,
            dedup_window: 512,
            connect_timeout: Duration::from_secs(10),
            sub_retry: Duration::from_secs(30),
        }
    }
}

/// État de la réception des subs, rendu à chaque abonnement de session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubFeed {
    /// Abonnements créés : les subs arrivent.
    Active,
    /// Twitch refuse faute de droit (jeton expiré ou scope `channel:read:subscriptions` absent) : reconnexion requise.
    ReconnectRequired,
    /// Autre panne : les subs n'arrivent pas, le tchat continue.
    Failed,
}

/// Ce que le flux des subs livre : une annonce ou l'état de la réception.
#[derive(Debug, Clone, PartialEq)]
pub enum SubSignal {
    Notice(SubNotice),
    Feed(SubFeed),
}

/// Ce que le flux livre : un message, un retrait ou un sub.
#[derive(Debug, Clone, PartialEq)]
pub enum ChatEvent {
    Message(ChatMessage),
    Removal(ChatRemoval),
    Sub(SubSignal),
}

/// Un refus d'autorisation : jeton refusé (401) ou droit manquant (403).
fn is_denied(e: &TwitchError) -> bool {
    match e {
        TwitchError::Unauthorized => true,
        TwitchError::Other(m) => m.starts_with("HTTP 403") || m.starts_with("HTTP 401"),
        TwitchError::RateLimited { .. } => false,
    }
}

/// Flux de messages du tchat. Se reconnecte seul ; `next` ne rend `None`
/// que si le flux a été fermé.
pub struct ChatStream {
    rx: mpsc::Receiver<ChatMessage>,
    removals: mpsc::Receiver<ChatRemoval>,
    subs: mpsc::Receiver<SubSignal>,
    task: JoinHandle<()>,
}

impl ChatStream {
    /// Démarre le flux vers `ws_url` (en production : [`EVENTSUB_WS_URL`]).
    ///
    /// Doit être appelé depuis un runtime Tokio (la tâche de fond est lancée avec `tokio::spawn`).
    pub fn connect(ws_url: String, subscriber: Arc<dyn ChatSubscriber>) -> ChatStream {
        Self::connect_with_config(ws_url, subscriber, StreamConfig::default())
    }

    /// Comme `connect`, avec des réglages explicites. Même exigence de runtime Tokio.
    pub fn connect_with_config(
        ws_url: String,
        subscriber: Arc<dyn ChatSubscriber>,
        config: StreamConfig,
    ) -> ChatStream {
        let (tx, rx) = mpsc::channel(config.channel_capacity.max(1));
        // Les retraits sont rares ; si personne ne les lit, les plus récents sont perdus plutôt que d'attendre.
        let (rm_tx, removals) = mpsc::channel(256);
        let (sub_tx, subs) = mpsc::channel(64);
        let task = tokio::spawn(run(ws_url, subscriber, config, tx, rm_tx, sub_tx));
        ChatStream { rx, removals, subs, task }
    }

    /// Prochain message, ou `None` si le flux est fermé.
    pub async fn next(&mut self) -> Option<ChatMessage> {
        self.rx.recv().await
    }

    /// Prochain retrait (message supprimé, auteur banni, tchat vidé), ou `None` si le flux est fermé.
    pub async fn next_removal(&mut self) -> Option<ChatRemoval> {
        self.removals.recv().await
    }

    /// Prochain sub ou état de la réception des subs, ou `None` si le flux est fermé.
    pub async fn next_sub(&mut self) -> Option<SubSignal> {
        self.subs.recv().await
    }

    /// Prochain message, retrait ou sub, dans l'ordre d'arrivée approximatif ; `None` si le flux est fermé.
    pub async fn next_event(&mut self) -> Option<ChatEvent> {
        tokio::select! {
            m = self.rx.recv() => m.map(ChatEvent::Message),
            r = self.removals.recv() => r.map(ChatEvent::Removal),
            s = self.subs.recv() => s.map(ChatEvent::Sub),
        }
    }

    /// Arrête la réception ; `next` rendra `None` une fois les messages en attente lus.
    pub fn close(&mut self) {
        self.task.abort();
    }
}

impl Drop for ChatStream {
    fn drop(&mut self) {
        self.task.abort();
    }
}

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Dedup {
    order: VecDeque<String>,
    seen: HashSet<String>,
    cap: usize,
}

impl Dedup {
    fn new(cap: usize) -> Self {
        Self { order: VecDeque::new(), seen: HashSet::new(), cap: cap.max(1) }
    }

    /// Vrai si l'identifiant est nouveau.
    fn insert(&mut self, id: &str) -> bool {
        if self.seen.contains(id) {
            return false;
        }
        if self.order.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.seen.remove(&old);
            }
        }
        self.order.push_back(id.to_string());
        self.seen.insert(id.to_string());
        true
    }
}

struct Conn {
    ws: Ws,
    keepalive: Duration,
    deadline: Instant,
    /// Vrai quand l'abonnement existe déjà (connexion issue d'un reconnect).
    subscribed: bool,
}

enum Recv {
    Event(WsEvent),
    Dead,
}

impl Conn {
    fn new(ws: Ws, subscribed: bool, cfg: &StreamConfig) -> Self {
        let keepalive = Duration::from_secs(10);
        Self { ws, keepalive, deadline: Instant::now() + keepalive + cfg.grace, subscribed }
    }

    /// Lit jusqu'au prochain message utile ; `Dead` si la connexion est fermée,
    /// en erreur ou silencieuse au-delà de keepalive + grâce.
    async fn recv(&mut self, cfg: &StreamConfig) -> Recv {
        loop {
            match tokio::time::timeout_at(self.deadline, self.ws.next()).await {
                Err(_) | Ok(None) | Ok(Some(Err(_))) => return Recv::Dead,
                Ok(Some(Ok(Message::Close(_)))) => return Recv::Dead,
                Ok(Some(Ok(Message::Text(t)))) => {
                    let event = match parse_ws_message(t.as_str()) {
                        Ok(e) => e,
                        Err(_) => WsEvent::Ignored,
                    };
                    if let WsEvent::Welcome { keepalive_secs, .. } = &event {
                        // Borné pour que `Instant + Duration` ne déborde jamais.
                        self.keepalive = Duration::from_secs((*keepalive_secs).clamp(1, 300));
                    }
                    self.deadline = Instant::now() + self.keepalive + cfg.grace;
                    if event != WsEvent::Ignored {
                        return Recv::Event(event);
                    }
                }
                Ok(Some(Ok(_))) => {} // ping, pong, binaire : sans effet sur le délai
            }
        }
    }

    async fn close(mut self) {
        let _ = tokio::time::timeout(Duration::from_secs(2), self.ws.close(None)).await;
    }
}

async fn open(url: &str, cfg: &StreamConfig) -> Option<Ws> {
    match tokio::time::timeout(cfg.connect_timeout, tokio_tungstenite::connect_async(url)).await {
        Ok(Ok((ws, _))) => Some(ws),
        _ => None,
    }
}

enum End {
    /// Le consommateur a disparu : la tâche s'arrête.
    ReceiverGone,
    /// Connexion perdue : nouvelle tentative. `healthy` est vrai si l'abonnement
    /// avait réussi et que la session n'a pas été révoquée : l'attente repart alors
    /// de sa valeur de base. Sinon l'attente double (échec d'abonnement, révocation).
    Lost { healthy: bool },
}

async fn run(
    ws_url: String,
    subscriber: Arc<dyn ChatSubscriber>,
    cfg: StreamConfig,
    tx: mpsc::Sender<ChatMessage>,
    rm_tx: mpsc::Sender<ChatRemoval>,
    sub_tx: mpsc::Sender<SubSignal>,
) {
    let mut dedup = Dedup::new(cfg.dedup_window);
    let mut backoff = cfg.backoff_base;
    loop {
        if tx.is_closed() {
            return;
        }
        if let Some(ws) = open(&ws_url, &cfg).await {
            let conn = Conn::new(ws, false, &cfg);
            match session(conn, &subscriber, &cfg, &tx, &rm_tx, &sub_tx, &mut dedup).await {
                End::ReceiverGone => return,
                End::Lost { healthy } => {
                    if healthy {
                        backoff = cfg.backoff_base;
                    }
                }
            }
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(cfg.backoff_max);
    }
}

/// Transmet un message au consommateur ; faux si celui-ci a disparu.
async fn forward(msg: ChatMessage, dedup: &mut Dedup, tx: &mpsc::Sender<ChatMessage>) -> bool {
    if dedup.insert(&msg.id) {
        return tx.send(msg).await.is_ok();
    }
    true
}

/// Transmet un sub une seule fois (identifiant de notification) ; si personne ne lit, le plus récent est perdu
/// plutôt que de bloquer le tchat.
fn forward_sub(id: String, notice: SubNotice, dedup: &mut Dedup, sub_tx: &mpsc::Sender<SubSignal>) {
    if dedup.insert(&id) {
        let _ = sub_tx.try_send(SubSignal::Notice(notice));
    }
}

/// Abonne la session aux subs et signale le résultat ; rend l'instant du prochain essai si l'abonnement a échoué.
async fn subscribe_subs(
    subscriber: &Arc<dyn ChatSubscriber>,
    session_id: &str,
    sub_tx: &mpsc::Sender<SubSignal>,
    cfg: &StreamConfig,
) -> Option<Instant> {
    let (feed, retry) = match subscriber.subscribe_subs(session_id).await {
        Ok(()) => (SubFeed::Active, false),
        Err(e) if is_denied(&e) => (SubFeed::ReconnectRequired, true),
        Err(_) => (SubFeed::Failed, true),
    };
    let _ = sub_tx.try_send(SubSignal::Feed(feed));
    retry.then(|| Instant::now() + cfg.sub_retry)
}

async fn session(
    first: Conn,
    subscriber: &Arc<dyn ChatSubscriber>,
    cfg: &StreamConfig,
    tx: &mpsc::Sender<ChatMessage>,
    rm_tx: &mpsc::Sender<ChatRemoval>,
    sub_tx: &mpsc::Sender<SubSignal>,
    dedup: &mut Dedup,
) -> End {
    let mut healthy = false;
    let mut cur = first;
    let mut pending: Option<Conn> = None;
    // Session courante et prochain nouvel essai des subs (tant que leur abonnement n'a pas réussi).
    let mut session_id = String::new();
    let mut sub_retry_at: Option<Instant> = None;
    loop {
        let sub_retry = async {
            match sub_retry_at {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let pending_recv = async {
            match pending.as_mut() {
                Some(p) => p.recv(cfg).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = sub_retry => {
                sub_retry_at = subscribe_subs(subscriber, &session_id, sub_tx, cfg).await;
            }
            r = cur.recv(cfg) => match r {
                Recv::Dead => match pending.take() {
                    // L'ancienne connexion est morte pendant un reconnect : on passe à la nouvelle.
                    Some(p) => cur = p,
                    None => return End::Lost { healthy },
                },
                Recv::Event(WsEvent::Welcome { session_id: sid, .. }) => {
                    session_id = sid;
                    if !cur.subscribed {
                        if subscriber.subscribe_chat(&session_id).await.is_err() {
                            return End::Lost { healthy: false };
                        }
                        cur.subscribed = true;
                        // Un refus des suppressions ne gêne pas les messages.
                        let _ = subscriber.subscribe_removals(&session_id).await;
                        // Idem pour les subs : un refus est signalé à l'alerte, jamais au tchat.
                        sub_retry_at = subscribe_subs(subscriber, &session_id, sub_tx, cfg).await;
                    }
                    healthy = true;
                }
                Recv::Event(WsEvent::Removal(r)) => {
                    let _ = rm_tx.try_send(r);
                }
                Recv::Event(WsEvent::Sub { id, notice }) => forward_sub(id, notice, dedup, sub_tx),
                Recv::Event(WsEvent::Chat(msg)) => {
                    if !forward(msg, dedup, tx).await {
                        return End::ReceiverGone;
                    }
                }
                Recv::Event(WsEvent::Reconnect { url }) => {
                    if pending.is_none() {
                        if let Some(ws) = open(&url, cfg).await {
                            pending = Some(Conn::new(ws, true, cfg));
                        }
                    }
                }
                Recv::Event(WsEvent::Revoked) => return End::Lost { healthy: false },
                Recv::Event(_) => {}
            },
            r = pending_recv => match r {
                Recv::Dead => pending = None,
                Recv::Event(WsEvent::Welcome { session_id: sid, .. }) => {
                    healthy = true;
                    if let Some(new) = pending.take() {
                        session_id = sid;
                        // Nouvelle connexion accueillie : on vide l'ancienne puis on la ferme.
                        let mut old = std::mem::replace(&mut cur, new);
                        if !drain(&mut old, cfg, dedup, tx, sub_tx).await {
                            return End::ReceiverGone;
                        }
                        old.close().await;
                    }
                }
                Recv::Event(WsEvent::Chat(msg)) => {
                    if !forward(msg, dedup, tx).await {
                        return End::ReceiverGone;
                    }
                }
                Recv::Event(WsEvent::Removal(r)) => {
                    let _ = rm_tx.try_send(r);
                }
                Recv::Event(WsEvent::Sub { id, notice }) => forward_sub(id, notice, dedup, sub_tx),
                Recv::Event(_) => {}
            },
        }
    }
}

/// Lit ce qui reste sur l'ancienne connexion jusqu'à sa fermeture ou à un silence.
async fn drain(
    old: &mut Conn,
    cfg: &StreamConfig,
    dedup: &mut Dedup,
    tx: &mpsc::Sender<ChatMessage>,
    sub_tx: &mpsc::Sender<SubSignal>,
) -> bool {
    loop {
        match tokio::time::timeout(cfg.drain_idle, old.ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => {
                match parse_ws_message(t.as_str()) {
                    Ok(WsEvent::Chat(msg)) => {
                        if !forward(msg, dedup, tx).await {
                            return false;
                        }
                    }
                    Ok(WsEvent::Sub { id, notice }) => forward_sub(id, notice, dedup, sub_tx),
                    _ => {}
                }
            }
            Ok(Some(Ok(Message::Close(_)))) | Ok(None) | Ok(Some(Err(_))) | Err(_) => return true,
            Ok(Some(Ok(_))) => {}
        }
    }
}
