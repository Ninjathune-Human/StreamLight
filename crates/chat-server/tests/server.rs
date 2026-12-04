use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use studio_chat_server::{
    generate_token, pairing_url, publish, qr_svg, serve_listener, AppState,
};
use studio_core::bots::BotFilter;
use studio_core::chat::ChatMessage;
use studio_twitch::{TwitchApi, TwitchError};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

#[derive(Default)]
struct Fake {
    calls: Mutex<Vec<String>>,
    fail_with: Mutex<Option<TwitchError>>,
}

impl Fake {
    fn result(&self, call: String) -> Result<(), TwitchError> {
        self.calls.lock().unwrap().push(call);
        match self.fail_with.lock().unwrap().as_ref() {
            None => Ok(()),
            Some(TwitchError::Unauthorized) => Err(TwitchError::Unauthorized),
            Some(TwitchError::RateLimited { retry_after_secs }) => Err(TwitchError::RateLimited {
                retry_after_secs: *retry_after_secs,
            }),
            Some(TwitchError::Other(s)) => Err(TwitchError::Other(s.clone())),
        }
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait]
impl TwitchApi for Fake {
    async fn ban_user(&self, user_id: &str, reason: &str) -> Result<(), TwitchError> {
        self.result(format!("ban:{user_id}:{reason}"))
    }
    async fn add_moderator(&self, user_id: &str) -> Result<(), TwitchError> {
        self.result(format!("mod:{user_id}"))
    }
    async fn send_message(&self, text: &str) -> Result<(), TwitchError> {
        self.result(format!("send:{text}"))
    }
}

fn filter() -> Arc<Mutex<BotFilter>> {
    Arc::new(Mutex::new(BotFilter::new(vec!["nightbot".into()], vec![])))
}

fn msg(login: &str, text: &str) -> ChatMessage {
    ChatMessage {
        id: format!("id-{login}-{text}"),
        user_id: "1".into(),
        login: login.into(),
        display_name: login.into(),
        text: text.into(),
        badges: vec![],
        fragments: vec![],
    }
}

struct Env {
    addr: SocketAddr,
    api: Arc<Fake>,
    state: AppState,
    filter: Arc<Mutex<BotFilter>>,
}

async fn start() -> Env {
    let api = Arc::new(Fake::default());
    let filter = filter();
    let state = AppState::new(api.clone(), filter.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(serve_listener(listener, state.clone(), TOKEN.to_string()));
    Env { addr, api, state, filter }
}

async fn http_status(addr: SocketAddr, path: &str) -> u16 {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).await.unwrap();
    buf.split_whitespace().nth(1).unwrap().parse().unwrap()
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

async fn ws_connect(addr: SocketAddr) -> Ws {
    let (ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/ws?t={TOKEN}"))
        .await
        .unwrap();
    ws
}

async fn next_json(ws: &mut Ws) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("timeout")
            .expect("closed")
            .expect("error");
        if let Message::Text(t) = m {
            return serde_json::from_str(t.as_str()).unwrap();
        }
    }
}

async fn act(ws: &mut Ws, frame: &str) -> Value {
    ws.send(Message::text(frame)).await.unwrap();
    next_json(ws).await
}

// ---------- jeton ----------

#[tokio::test]
async fn page_sans_jeton_401() {
    let e = start().await;
    assert_eq!(http_status(e.addr, "/").await, 401);
}

#[tokio::test]
async fn page_mauvais_jeton_401() {
    let e = start().await;
    assert_eq!(http_status(e.addr, "/?t=nope").await, 401);
    assert_eq!(http_status(e.addr, &format!("/?t={TOKEN}x")).await, 401);
    assert_eq!(http_status(e.addr, "/?t=").await, 401);
}

#[tokio::test]
async fn page_bon_jeton_200() {
    let e = start().await;
    assert_eq!(http_status(e.addr, &format!("/?t={TOKEN}")).await, 200);
}

#[tokio::test]
async fn ws_sans_ou_mauvais_jeton_401_avant_upgrade() {
    let e = start().await;
    assert_eq!(http_status(e.addr, "/ws").await, 401);
    assert_eq!(http_status(e.addr, "/ws?t=nope").await, 401);
    let err = tokio_tungstenite::connect_async(format!("ws://{}/ws?t=nope", e.addr))
        .await
        .unwrap_err();
    match err {
        tokio_tungstenite::tungstenite::Error::Http(r) => assert_eq!(r.status().as_u16(), 401),
        other => panic!("attendu 401, obtenu {other:?}"),
    }
}

#[tokio::test]
async fn ws_bon_jeton_accepte() {
    let e = start().await;
    let (_ws, resp) = tokio_tungstenite::connect_async(format!("ws://{}/ws?t={TOKEN}", e.addr))
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 101);
}

#[tokio::test]
async fn page_contient_viewport_et_francais() {
    let e = start().await;
    let mut s = TcpStream::connect(e.addr).await.unwrap();
    let req = format!("GET /?t={TOKEN} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut buf = String::new();
    s.read_to_string(&mut buf).await.unwrap();
    assert!(buf.contains("name=\"viewport\""));
    assert!(buf.contains("lang=\"fr\""));
}

// ---------- diffusion ----------

#[tokio::test]
async fn message_diffuse_au_client() {
    let e = start().await;
    let mut ws = e.rx_ready().await;
    assert!(publish(&e.state, msg("alice", "salut")));
    let v = next_json(&mut ws).await;
    assert_eq!(v["login"], "alice");
    assert_eq!(v["text"], "salut");
}

impl Env {
    /// Connecte un client et attend qu'il soit abonné à la diffusion.
    async fn rx_ready(&self) -> Ws {
        let ws = ws_connect(self.addr).await;
        for _ in 0..100 {
            if self.state.subscriber_count() > 0 {
                return ws;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("client non abonné");
    }
}

#[tokio::test]
async fn bot_non_diffuse_quand_masquage_actif() {
    let e = start().await;
    let mut ws = e.rx_ready().await;
    e.filter.lock().unwrap().set_hide(true);
    assert!(!publish(&e.state, msg("NightBot", "!discord")));
    assert!(publish(&e.state, msg("alice", "suite")));
    let v = next_json(&mut ws).await;
    assert_eq!(v["login"], "alice", "le message du bot ne doit pas passer");
}

#[tokio::test]
async fn bot_diffuse_quand_masquage_inactif() {
    let e = start().await;
    assert!(publish(&e.state, msg("nightbot", "x")));
}

#[tokio::test]
async fn hide_user_masque_les_futurs_messages_sans_casse() {
    let e = start().await;
    let mut ws = e.rx_ready().await;
    let r = act(&mut ws, r#"{"action":"hide_user","login":"  Troll42 "}"#).await;
    assert_eq!(r, json!({"ok": true}));
    assert!(!publish(&e.state, msg("TROLL42", "spam")));
    assert!(publish(&e.state, msg("alice", "ok")));
    let v = next_json(&mut ws).await;
    assert_eq!(v["login"], "alice");
}

#[tokio::test]
async fn client_en_retard_ne_bloque_pas_les_autres() {
    let e = start().await;
    // client lent : connecté mais ne lit jamais
    let _slow = e.rx_ready().await;
    let mut fast = ws_connect(e.addr).await;
    for _ in 0..100 {
        if e.state.subscriber_count() >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    for i in 0..3000 {
        publish(&e.state, msg("alice", &format!("m{i}")));
        if i % 100 == 0 {
            tokio::task::yield_now().await;
        }
    }
    publish(&e.state, msg("alice", "dernier"));
    let mut last = String::new();
    while last != "dernier" {
        last = next_json(&mut fast).await["text"].as_str().unwrap().to_string();
    }
    // le serveur répond toujours
    assert_eq!(http_status(e.addr, &format!("/?t={TOKEN}")).await, 200);
}

// ---------- actions ----------

#[tokio::test]
async fn ban_appelle_ban_user_une_fois() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    let r = act(&mut ws, r#"{"action":"ban","user_id":"42","reason":"spam"}"#).await;
    assert_eq!(r, json!({"ok": true}));
    assert_eq!(e.api.calls(), vec!["ban:42:spam".to_string()]);
}

#[tokio::test]
async fn ban_sans_raison_utilise_chaine_vide() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    act(&mut ws, r#"{"action":"ban","user_id":"42"}"#).await;
    assert_eq!(e.api.calls(), vec!["ban:42:".to_string()]);
}

#[tokio::test]
async fn mod_appelle_add_moderator() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    let r = act(&mut ws, r#"{"action":"mod","user_id":"7"}"#).await;
    assert_eq!(r, json!({"ok": true}));
    assert_eq!(e.api.calls(), vec!["mod:7".to_string()]);
}

#[tokio::test]
async fn send_appelle_send_message() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    let r = act(&mut ws, r#"{"action":"send","text":"bonjour"}"#).await;
    assert_eq!(r, json!({"ok": true}));
    assert_eq!(e.api.calls(), vec!["send:bonjour".to_string()]);
}

#[tokio::test]
async fn send_vide_ou_trop_long_refuse() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    for text in ["", "   "] {
        let r = act(&mut ws, &json!({"action":"send","text":text}).to_string()).await;
        assert_eq!(r["ok"], false);
    }
    let long = "a".repeat(501);
    let r = act(&mut ws, &json!({"action":"send","text":long}).to_string()).await;
    assert_eq!(r["ok"], false);
    assert!(e.api.calls().is_empty());
    let ok500 = "é".repeat(500);
    let r = act(&mut ws, &json!({"action":"send","text":ok500}).to_string()).await;
    assert_eq!(r, json!({"ok": true}));
    assert_eq!(e.api.calls().len(), 1);
}

#[tokio::test]
async fn erreurs_twitch_en_francais() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    let cases = [
        (TwitchError::Unauthorized, "Autorisation Twitch refusée"),
        (
            TwitchError::RateLimited { retry_after_secs: 12 },
            "Trop de requêtes, réessayez dans 12 s",
        ),
        (TwitchError::Other("boum".into()), "Erreur Twitch : boum"),
    ];
    for (err, expected) in cases {
        *e.api.fail_with.lock().unwrap() = Some(err);
        let r = act(&mut ws, r#"{"action":"mod","user_id":"1"}"#).await;
        assert_eq!(r["ok"], false);
        assert_eq!(r["error"], expected);
    }
}

#[tokio::test]
async fn trames_invalides_repondent_sans_couper() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    for bad in [
        "pas du json",
        r#"{"action":"inconnue"}"#,
        r#"{"action":"ban"}"#,
        r#"{"x":1}"#,
        "[]",
    ] {
        let r = act(&mut ws, bad).await;
        assert_eq!(r["ok"], false, "trame {bad}");
        assert!(r["error"].is_string());
    }
    // la connexion reste utilisable
    let r = act(&mut ws, r#"{"action":"mod","user_id":"1"}"#).await;
    assert_eq!(r, json!({"ok": true}));
    assert!(e.api.calls().len() == 1);
}

#[tokio::test]
async fn trame_trop_grosse_rejetee() {
    let e = start().await;
    let mut ws = ws_connect(e.addr).await;
    let big = json!({"action":"send","text":"a".repeat(5000)}).to_string();
    assert!(big.len() > 4096);
    let r = act(&mut ws, &big).await;
    assert_eq!(r["ok"], false);
    assert!(e.api.calls().is_empty());
    let r = act(&mut ws, r#"{"action":"mod","user_id":"1"}"#).await;
    assert_eq!(r, json!({"ok": true}));
}

// ---------- utilitaires ----------

#[test]
fn generateur_de_jeton() {
    let a = generate_token();
    let b = generate_token();
    assert_eq!(a.len(), 32);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_ne!(a, b);
}

#[test]
fn url_de_jumelage() {
    assert_eq!(
        pairing_url("192.168.1.20", 8787, "abc"),
        "http://192.168.1.20:8787/?t=abc"
    );
}

#[test]
fn qr_est_un_document_svg() {
    let svg = qr_svg("http://192.168.1.20:8787/?t=abc");
    assert!(svg.contains("<svg"));
    assert!(svg.trim_end().ends_with("</svg>"));
}
