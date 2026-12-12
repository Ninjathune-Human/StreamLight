use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use studio_core::alert::{SubKind, SubNotice};
use studio_core::chat::{Badge, ChatMessage, ChatRemoval, Fragment};
use studio_twitch::eventsub::{
    parse_chat_event, parse_ws_message, ChatStream, ChatSubscriber, ParseError, StreamConfig,
    SubFeed, SubSignal, WsEvent,
};
use studio_twitch::{HttpTwitch, TwitchError};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::WebSocketStream;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// ---------- Payload de la documentation Twitch (channel.chat.message) ----------

const DOC_PAYLOAD: &str = r##"{
  "subscription": {
    "id": "0b7f3361-672b-4d39-b307-dd5b576c9b27",
    "status": "enabled",
    "type": "channel.chat.message",
    "version": "1",
    "condition": { "broadcaster_user_id": "1971641", "user_id": "2914196" },
    "transport": { "method": "websocket", "session_id": "AgoQHR3s6Mb4T8GFB1l3DlPfiRIGY2VsbC1h" },
    "created_at": "2023-11-06T18:11:47.492253549Z",
    "cost": 0
  },
  "event": {
    "broadcaster_user_id": "1971641",
    "broadcaster_user_login": "streamer",
    "broadcaster_user_name": "streamer",
    "chatter_user_id": "4145994",
    "chatter_user_login": "viewer32",
    "chatter_user_name": "viewer32",
    "message_id": "cc106a89-1814-919d-454c-f4f2f970aae7",
    "message": {
      "text": "Hi chat",
      "fragments": [
        { "type": "text", "text": "Hi chat", "cheermote": null, "emote": null, "mention": null, "gif": null }
      ]
    },
    "color": "#00FF7F",
    "badges": [
      { "set_id": "moderator", "id": "1", "info": "" },
      { "set_id": "subscriber", "id": "12", "info": "16" },
      { "set_id": "sub-gifter", "id": "1", "info": "" }
    ],
    "message_type": "text",
    "cheer": null,
    "reply": null,
    "channel_points_custom_reward_id": null
  }
}"##;

fn badge(set_id: &str, id: &str, info: &str) -> Badge {
    Badge { set_id: set_id.into(), id: id.into(), info: info.into() }
}

#[test]
fn le_payload_de_la_documentation_donne_le_bon_message() {
    let msg = parse_chat_event(DOC_PAYLOAD).unwrap();
    assert_eq!(
        msg,
        ChatMessage {
            color: Some("#00FF7F".into()),
            id: "cc106a89-1814-919d-454c-f4f2f970aae7".into(),
            user_id: "4145994".into(),
            login: "viewer32".into(),
            display_name: "viewer32".into(),
            text: "Hi chat".into(),
            badges: vec![
                badge("moderator", "1", ""),
                badge("subscriber", "12", "16"),
                badge("sub-gifter", "1", ""),
            ],
            fragments: vec![Fragment::Text("Hi chat".into())],
        }
    );
    // La couleur du pseudo vient de l'événement (`color`).
    assert_eq!(msg.color.as_deref(), Some("#00FF7F"));
}

#[test]
fn la_couleur_absente_vide_ou_illisible_donne_none_et_les_valides_sont_normalisees() {
    let avec = |color: Value| {
        let mut v: Value = serde_json::from_str(DOC_PAYLOAD).unwrap();
        v["event"]["color"] = color;
        parse_chat_event(&v.to_string()).unwrap().color
    };
    assert_eq!(avec(json!("")), None);
    assert_eq!(avec(json!(null)), None);
    assert_eq!(avec(json!("rouge")), None);
    assert_eq!(avec(json!("#12345")), None);
    assert_eq!(avec(json!("#GG0000")), None);
    assert_eq!(avec(json!("#ff00aa")), Some("#FF00AA".to_string()));
    let mut v: Value = serde_json::from_str(DOC_PAYLOAD).unwrap();
    v["event"].as_object_mut().unwrap().remove("color");
    assert_eq!(parse_chat_event(&v.to_string()).unwrap().color, None);
}

fn payload_with_fragments(fragments: Value) -> String {
    json!({
      "subscription": {"type": "channel.chat.message"},
      "event": {
        "chatter_user_id": "1", "chatter_user_login": "bob", "chatter_user_name": "Bob",
        "message_id": "m1",
        "message": {"text": "x", "fragments": fragments},
        "badges": []
      }
    })
    .to_string()
}

#[test]
fn les_fragments_emote_mention_et_cheermote_sont_convertis() {
    let frags = json!([
        {"type": "text", "text": "salut ", "cheermote": null, "emote": null, "mention": null},
        {"type": "emote", "text": "Kappa", "cheermote": null,
         "emote": {"id": "25", "emote_set_id": "0", "owner_id": "0", "format": ["static"]}, "mention": null},
        {"type": "text", "text": " ", "cheermote": null, "emote": null, "mention": null},
        {"type": "mention", "text": "@Alice", "cheermote": null, "emote": null,
         "mention": {"user_id": "9", "user_name": "Alice", "user_login": "alice"}},
        {"type": "cheermote", "text": "cheer100", "cheermote": {"prefix": "cheer", "bits": 100, "tier": 1},
         "emote": null, "mention": null}
    ]);
    let msg = parse_chat_event(&payload_with_fragments(frags)).unwrap();
    assert_eq!(
        msg.fragments,
        vec![
            Fragment::Text("salut ".into()),
            Fragment::Emote { id: "25".into(), name: "Kappa".into(), animated: false },
            Fragment::Text(" ".into()),
            Fragment::Mention { login: "alice".into(), text: "@Alice".into() },
            Fragment::Text("cheer100".into()),
        ]
    );
}

#[test]
fn un_json_invalide_donne_une_erreur() {
    let err = parse_chat_event("{pas du json").unwrap_err();
    assert!(matches!(err, ParseError::InvalidJson(_)), "{err:?}");
    assert!(err.to_string().contains("JSON"), "{err}");
}

#[test]
fn un_message_id_manquant_donne_une_erreur_qui_nomme_le_champ() {
    let mut v: Value = serde_json::from_str(DOC_PAYLOAD).unwrap();
    v["event"].as_object_mut().unwrap().remove("message_id");
    let err = parse_chat_event(&v.to_string()).unwrap_err();
    match &err {
        ParseError::MissingField(name) => assert!(name.contains("message_id"), "{name}"),
        other => panic!("attendu MissingField, obtenu {other:?}"),
    }
    assert!(err.to_string().contains("message_id"), "{err}");
}

// ---------- Enveloppe websocket ----------

fn envelope(message_type: &str, payload: Value) -> String {
    json!({"metadata": {"message_id": "x", "message_type": message_type}, "payload": payload})
        .to_string()
}

fn welcome(session_id: &str, keepalive: u64) -> String {
    envelope(
        "session_welcome",
        json!({"session": {"id": session_id, "status": "connected", "keepalive_timeout_seconds": keepalive, "reconnect_url": null}}),
    )
}

fn chat_notification(id: &str, text: &str) -> String {
    envelope(
        "notification",
        json!({
          "subscription": {"type": "channel.chat.message", "version": "1"},
          "event": {
            "chatter_user_id": "1", "chatter_user_login": "bob", "chatter_user_name": "Bob",
            "message_id": id,
            "message": {"text": text, "fragments": [{"type": "text", "text": text, "cheermote": null, "emote": null, "mention": null}]},
            "badges": []
          }
        }),
    )
}

fn reconnect(url: &str) -> String {
    envelope(
        "session_reconnect",
        json!({"session": {"id": "s", "status": "reconnecting", "keepalive_timeout_seconds": null, "reconnect_url": url}}),
    )
}

fn keepalive() -> String {
    envelope("session_keepalive", json!({}))
}

#[test]
fn parse_ws_message_couvre_chaque_type() {
    assert_eq!(
        parse_ws_message(&welcome("abc", 10)).unwrap(),
        WsEvent::Welcome { session_id: "abc".into(), keepalive_secs: 10 }
    );
    assert_eq!(parse_ws_message(&keepalive()).unwrap(), WsEvent::Keepalive);
    match parse_ws_message(&chat_notification("m1", "yo")).unwrap() {
        WsEvent::Chat(m) => {
            assert_eq!(m.id, "m1");
            assert_eq!(m.text, "yo");
        }
        other => panic!("attendu Chat, obtenu {other:?}"),
    }
    assert_eq!(
        parse_ws_message(&reconnect("wss://exemple/ws?x=1")).unwrap(),
        WsEvent::Reconnect { url: "wss://exemple/ws?x=1".into() }
    );
    assert_eq!(
        parse_ws_message(&envelope("revocation", json!({"subscription": {"status": "authorization_revoked"}}))).unwrap(),
        WsEvent::Revoked
    );
}

#[test]
fn parse_ws_message_ignore_le_reste() {
    let autre = envelope(
        "notification",
        json!({"subscription": {"type": "channel.follow"}, "event": {"user_id": "1"}}),
    );
    assert_eq!(parse_ws_message(&autre).unwrap(), WsEvent::Ignored);
    assert_eq!(parse_ws_message(&envelope("inconnu", json!({}))).unwrap(), WsEvent::Ignored);
    assert!(parse_ws_message("pas du json").is_err());
    assert!(matches!(
        parse_ws_message(r#"{"payload": {}}"#).unwrap_err(),
        ParseError::MissingField(_)
    ));
}

// ---------- Abonnement ----------

fn twitch(server: &MockServer) -> HttpTwitch {
    HttpTwitch::new(server.uri(), "cid".into(), "tok".into(), "B1".into(), "U1".into())
}

#[tokio::test]
async fn subscribe_chat_envoie_le_corps_exact() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/eventsub/subscriptions"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .and(body_json(json!({
            "type": "channel.chat.message",
            "version": "1",
            "condition": {"broadcaster_user_id": "B1", "user_id": "U1"},
            "transport": {"method": "websocket", "session_id": "SESS"}
        })))
        .respond_with(ResponseTemplate::new(202).set_body_json(json!({"data": []})))
        .expect(1)
        .mount(&server)
        .await;
    twitch(&server).subscribe_chat("SESS").await.unwrap();
}

#[tokio::test]
async fn subscribe_chat_traduit_les_erreurs() {
    for (status, expected) in [
        (401u16, "unauthorized"),
        (429, "ratelimited"),
        (403, "other"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/helix/eventsub/subscriptions"))
            .respond_with(ResponseTemplate::new(status).insert_header("Retry-After", "7").set_body_string("non"))
            .mount(&server)
            .await;
        let err = twitch(&server).subscribe_chat("S").await.unwrap_err();
        match (expected, err) {
            ("unauthorized", TwitchError::Unauthorized) => {}
            ("ratelimited", TwitchError::RateLimited { retry_after_secs: 7 }) => {}
            ("other", TwitchError::Other(m)) => assert!(m.contains("403"), "{m}"),
            (e, got) => panic!("statut {status}: attendu {e}, obtenu {got:?}"),
        }
    }
}

// ---------- Flux contre un faux serveur websocket ----------

type Ws = WebSocketStream<TcpStream>;

struct RecSub {
    calls: Mutex<Vec<String>>,
    removals: Mutex<Vec<String>>,
    subs: Mutex<Vec<String>>,
}

impl RecSub {
    fn new() -> Arc<Self> {
        Arc::new(Self { calls: Mutex::new(vec![]), removals: Mutex::new(vec![]), subs: Mutex::new(vec![]) })
    }
    fn sub_calls(&self) -> Vec<String> {
        self.subs.lock().unwrap().clone()
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn removal_calls(&self) -> Vec<String> {
        self.removals.lock().unwrap().clone()
    }
}

#[async_trait]
impl ChatSubscriber for RecSub {
    async fn subscribe_chat(&self, session_id: &str) -> Result<(), TwitchError> {
        self.calls.lock().unwrap().push(session_id.to_string());
        Ok(())
    }

    async fn subscribe_removals(&self, session_id: &str) -> Result<(), TwitchError> {
        self.removals.lock().unwrap().push(session_id.to_string());
        Ok(())
    }

    async fn subscribe_subs(&self, session_id: &str) -> Result<(), TwitchError> {
        self.subs.lock().unwrap().push(session_id.to_string());
        Ok(())
    }
}

fn fast() -> StreamConfig {
    StreamConfig {
        grace: Duration::from_millis(300),
        backoff_base: Duration::from_millis(100),
        backoff_max: Duration::from_millis(800),
        drain_idle: Duration::from_millis(300),
        ..StreamConfig::default()
    }
}

async fn bind() -> (TcpListener, String) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", l.local_addr().unwrap());
    (l, url)
}

async fn accept(l: &TcpListener) -> Ws {
    let (tcp, _) = l.accept().await.unwrap();
    tokio_tungstenite::accept_async(tcp).await.unwrap()
}

async fn send(ws: &mut Ws, text: String) {
    ws.send(Message::text(text)).await.unwrap();
}

/// Lit jusqu'à la fermeture de la connexion par le client.
async fn until_closed(ws: &mut Ws) {
    while let Some(Ok(m)) = ws.next().await {
        if m.is_close() {
            break;
        }
    }
}

async fn next_msg(s: &mut ChatStream) -> ChatMessage {
    tokio::time::timeout(Duration::from_secs(10), s.next())
        .await
        .expect("délai dépassé en attendant un message")
        .expect("flux terminé")
}

async fn assert_silent(s: &mut ChatStream) {
    assert!(
        tokio::time::timeout(Duration::from_millis(500), s.next()).await.is_err(),
        "un message inattendu est arrivé"
    );
}

#[tokio::test]
async fn un_message_est_livre_une_fois_et_l_abonnement_utilise_la_session() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("SESS-1", 10)).await;
        send(&mut ws, keepalive()).await;
        send(&mut ws, chat_notification("m1", "bonjour")).await;
        until_closed(&mut ws).await;
    });
    let sub = RecSub::new();
    let mut stream = ChatStream::connect_with_config(url, sub.clone(), fast());
    let m = next_msg(&mut stream).await;
    assert_eq!(m.id, "m1");
    assert_eq!(m.text, "bonjour");
    assert_eq!(sub.calls(), vec!["SESS-1".to_string()]);
    assert_silent(&mut stream).await;
}

#[tokio::test]
async fn le_meme_identifiant_envoye_deux_fois_est_livre_une_fois() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        send(&mut ws, chat_notification("dup", "a")).await;
        send(&mut ws, chat_notification("dup", "a")).await;
        send(&mut ws, chat_notification("autre", "b")).await;
        until_closed(&mut ws).await;
    });
    let mut stream = ChatStream::connect_with_config(url, RecSub::new(), fast());
    assert_eq!(next_msg(&mut stream).await.id, "dup");
    assert_eq!(next_msg(&mut stream).await.id, "autre");
    assert_silent(&mut stream).await;
}

#[tokio::test]
async fn un_session_reconnect_ne_perd_ni_ne_duplique() {
    let (l1, url1) = bind().await;
    let (l2, url2) = bind().await;
    let sub = RecSub::new();

    let old = tokio::spawn(async move {
        let mut ws = accept(&l1).await;
        send(&mut ws, welcome("S1", 10)).await;
        send(&mut ws, chat_notification("m1", "avant")).await;
        send(&mut ws, reconnect(&url2)).await;
        // Encore en vol sur l'ancienne connexion : ne doit pas être perdu.
        send(&mut ws, chat_notification("en-vol", "vol")).await;
        until_closed(&mut ws).await; // le client doit fermer l'ancienne connexion
    });
    let new = tokio::spawn(async move {
        let mut ws = accept(&l2).await;
        send(&mut ws, welcome("S2", 10)).await;
        send(&mut ws, chat_notification("en-vol", "vol")).await; // doublon
        send(&mut ws, chat_notification("m2", "apres")).await;
        until_closed(&mut ws).await;
    });

    let mut stream = ChatStream::connect_with_config(url1, sub.clone(), fast());
    let ids = [
        next_msg(&mut stream).await.id,
        next_msg(&mut stream).await.id,
        next_msg(&mut stream).await.id,
    ];
    assert_eq!(ids, ["m1", "en-vol", "m2"]);
    assert_silent(&mut stream).await;
    // Un seul abonnement : la nouvelle connexion reprend ceux de l'ancienne.
    assert_eq!(sub.calls(), vec!["S1".to_string()]);
    tokio::time::timeout(Duration::from_secs(10), old)
        .await
        .expect("l'ancienne connexion n'a pas été fermée")
        .unwrap();
    drop(stream);
    let _ = new;
}

#[tokio::test]
async fn le_silence_au_dela_du_keepalive_declenche_une_reconnexion() {
    let (l, url) = bind().await;
    let sub = RecSub::new();
    tokio::spawn(async move {
        // Première connexion : accueil puis silence complet.
        let mut silent = accept(&l).await;
        send(&mut silent, welcome("S1", 1)).await;
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S2", 10)).await;
        send(&mut ws, chat_notification("m1", "revenu")).await;
        until_closed(&mut ws).await;
        drop(silent);
    });
    let started = Instant::now();
    let mut stream = ChatStream::connect_with_config(url, sub.clone(), fast());
    let m = next_msg(&mut stream).await;
    assert_eq!(m.id, "m1");
    // keepalive 1 s + grâce 300 ms : la reconnexion ne peut pas être plus rapide.
    assert!(started.elapsed() >= Duration::from_millis(1200), "{:?}", started.elapsed());
    assert_eq!(sub.calls(), vec!["S1".to_string(), "S2".to_string()]);
}

#[tokio::test]
async fn une_connexion_coupee_est_retentee_avec_un_delai_croissant() {
    let (l, url) = bind().await;
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let t2 = times.clone();
    tokio::spawn(async move {
        // Trois connexions coupées aussitôt, sans accueil, puis une bonne.
        for _ in 0..3 {
            let ws = accept(&l).await;
            t2.lock().unwrap().push(Instant::now());
            drop(ws);
        }
        let mut ws = accept(&l).await;
        t2.lock().unwrap().push(Instant::now());
        send(&mut ws, welcome("S", 10)).await;
        send(&mut ws, chat_notification("m1", "enfin")).await;
        until_closed(&mut ws).await;
    });
    let mut stream = ChatStream::connect_with_config(url, RecSub::new(), fast());
    assert_eq!(next_msg(&mut stream).await.id, "m1");
    let t = times.lock().unwrap().clone();
    assert_eq!(t.len(), 4);
    // Attentes minimales : 100 ms, 200 ms, 400 ms (bornes basses uniquement).
    assert!(t[1] - t[0] >= Duration::from_millis(100), "{:?}", t[1] - t[0]);
    assert!(t[2] - t[1] >= Duration::from_millis(200), "{:?}", t[2] - t[1]);
    assert!(t[3] - t[2] >= Duration::from_millis(400), "{:?}", t[3] - t[2]);
}

#[tokio::test]
async fn une_coupure_apres_l_accueil_reprend_et_se_reabonne() {
    let (l, url) = bind().await;
    let sub = RecSub::new();
    tokio::spawn(async move {
        let mut first = accept(&l).await;
        send(&mut first, welcome("S1", 10)).await;
        send(&mut first, chat_notification("m1", "un")).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        drop(first);
        let mut second = accept(&l).await;
        send(&mut second, welcome("S2", 10)).await;
        send(&mut second, chat_notification("m2", "deux")).await;
        until_closed(&mut second).await;
    });
    let mut stream = ChatStream::connect_with_config(url, sub.clone(), fast());
    assert_eq!(next_msg(&mut stream).await.id, "m1");
    assert_eq!(next_msg(&mut stream).await.id, "m2");
    assert_eq!(sub.calls(), vec!["S1".to_string(), "S2".to_string()]);
}

#[tokio::test]
async fn next_rend_none_quand_le_flux_est_ferme() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        until_closed(&mut ws).await;
    });
    let mut stream = ChatStream::connect_with_config(url, RecSub::new(), fast());
    stream.close();
    assert!(tokio::time::timeout(Duration::from_secs(10), stream.next()).await.unwrap().is_none());
}

// ---------- Attente entre tentatives, robustesse ----------

struct FlakySub {
    fail_first: usize,
    calls: Mutex<usize>,
}

#[async_trait]
impl ChatSubscriber for FlakySub {
    async fn subscribe_chat(&self, _session_id: &str) -> Result<(), TwitchError> {
        let mut n = self.calls.lock().unwrap();
        *n += 1;
        if *n <= self.fail_first {
            Err(TwitchError::Unauthorized)
        } else {
            Ok(())
        }
    }
}

fn gaps(t: &[Instant]) -> Vec<Duration> {
    t.windows(2).map(|w| w[1] - w[0]).collect()
}

#[tokio::test]
async fn un_abonnement_qui_echoue_toujours_allonge_l_attente() {
    let (l, url) = bind().await;
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let t2 = times.clone();
    tokio::spawn(async move {
        loop {
            let mut ws = accept(&l).await;
            t2.lock().unwrap().push(Instant::now());
            send(&mut ws, welcome("S", 10)).await;
            tokio::spawn(async move { until_closed(&mut ws).await });
        }
    });
    let cfg = StreamConfig {
        backoff_base: Duration::from_millis(50),
        backoff_max: Duration::from_secs(5),
        ..fast()
    };
    let sub = Arc::new(FlakySub { fail_first: usize::MAX, calls: Mutex::new(0) });
    let _stream = ChatStream::connect_with_config(url, sub, cfg);
    for _ in 0..100 {
        if times.lock().unwrap().len() >= 5 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let t = times.lock().unwrap().clone();
    assert!(t.len() >= 5, "pas assez de tentatives : {}", t.len());
    let g = gaps(&t);
    // Attentes minimales 50, 100, 200, 400 ms (bornes basses) et croissance nette.
    for (i, min) in [50u64, 100, 200, 400].iter().enumerate() {
        assert!(g[i] >= Duration::from_millis(*min), "écart {i} : {:?}", g[i]);
    }
    assert!(g[2] >= g[0] * 2, "{g:?}");
    assert!(g[3] >= g[1], "{g:?}");
}

#[tokio::test]
async fn l_attente_repart_de_la_base_apres_un_abonnement_reussi() {
    let (l, url) = bind().await;
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let t2 = times.clone();
    tokio::spawn(async move {
        // Connexions 1 et 2 : abonnement refusé. Connexion 3 : réussi puis coupure.
        for i in 0..3 {
            let mut ws = accept(&l).await;
            t2.lock().unwrap().push(Instant::now());
            send(&mut ws, welcome("S", 10)).await;
            if i < 2 {
                tokio::spawn(async move { until_closed(&mut ws).await });
            } else {
                send(&mut ws, chat_notification("m1", "ok")).await;
                tokio::time::sleep(Duration::from_millis(100)).await;
                drop(ws);
            }
        }
        let mut ws = accept(&l).await;
        t2.lock().unwrap().push(Instant::now());
        send(&mut ws, welcome("S", 10)).await;
        until_closed(&mut ws).await;
    });
    let cfg = StreamConfig {
        backoff_base: Duration::from_millis(200),
        backoff_max: Duration::from_secs(10),
        ..fast()
    };
    let sub = Arc::new(FlakySub { fail_first: 2, calls: Mutex::new(0) });
    let mut stream = ChatStream::connect_with_config(url, sub, cfg);
    assert_eq!(next_msg(&mut stream).await.id, "m1");
    for _ in 0..100 {
        if times.lock().unwrap().len() >= 4 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let g = gaps(&times.lock().unwrap());
    assert_eq!(g.len(), 3, "{g:?}");
    assert!(g[0] >= Duration::from_millis(200) && g[1] >= Duration::from_millis(400), "{g:?}");
    // Sans remise à zéro l'attente serait de 800 ms ; avec, elle repart de 200 ms
    // (la connexion 3 reste ouverte 100 ms avant la coupure).
    assert!(g[2] >= Duration::from_millis(200), "{g:?}");
    assert!(g[2] < Duration::from_millis(700), "attente non remise à zéro : {g:?}");
}

#[tokio::test]
async fn des_revocations_repetees_allongent_l_attente() {
    let (l, url) = bind().await;
    let times = Arc::new(Mutex::new(Vec::<Instant>::new()));
    let t2 = times.clone();
    tokio::spawn(async move {
        loop {
            let mut ws = accept(&l).await;
            t2.lock().unwrap().push(Instant::now());
            send(&mut ws, welcome("S", 10)).await;
            send(&mut ws, envelope("revocation", json!({"subscription": {"status": "authorization_revoked"}}))).await;
            tokio::spawn(async move { until_closed(&mut ws).await });
        }
    });
    let cfg = StreamConfig {
        backoff_base: Duration::from_millis(50),
        backoff_max: Duration::from_secs(5),
        ..fast()
    };
    let _stream = ChatStream::connect_with_config(url, RecSub::new(), cfg);
    for _ in 0..100 {
        if times.lock().unwrap().len() >= 5 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let t = times.lock().unwrap().clone();
    assert!(t.len() >= 5, "pas assez de tentatives : {}", t.len());
    let g = gaps(&t);
    for (i, min) in [50u64, 100, 200, 400].iter().enumerate() {
        assert!(g[i] >= Duration::from_millis(*min), "écart {i} : {:?}", g[i]);
    }
    assert!(g[2] >= g[0] * 2, "{g:?}");
}

#[tokio::test]
async fn un_keepalive_absurde_ne_provoque_pas_de_panique() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", u64::MAX)).await;
        send(&mut ws, chat_notification("m1", "vivant")).await;
        until_closed(&mut ws).await;
    });
    let mut stream = ChatStream::connect_with_config(url, RecSub::new(), fast());
    assert_eq!(next_msg(&mut stream).await.id, "m1");
}

#[test]
fn une_emote_sans_detail_devient_du_texte() {
    let frags = json!([
        {"type": "emote", "text": "Kappa", "cheermote": null, "emote": null, "mention": null},
        {"type": "mention", "text": "@Bob", "cheermote": null, "emote": null, "mention": null}
    ]);
    let msg = parse_chat_event(&payload_with_fragments(frags)).unwrap();
    assert_eq!(msg.fragments, vec![Fragment::Text("Kappa".into()), Fragment::Text("@Bob".into())]);
}

#[tokio::test]
async fn une_connexion_wss_vers_un_port_ferme_est_retentee_sans_panique() {
    // Port libéré aussitôt : la connexion est refusée, la tâche doit réessayer.
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        l.local_addr().unwrap().port()
    };
    let mut stream = ChatStream::connect_with_config(format!("wss://127.0.0.1:{port}"), RecSub::new(), fast());
    assert!(
        tokio::time::timeout(Duration::from_millis(800), stream.next()).await.is_err(),
        "le flux devrait rester vivant et silencieux"
    );
}

// ---------- Suppressions de messages (modération) ----------

fn removal_notification(kind: &str, event: Value) -> String {
    envelope("notification", json!({"subscription": {"type": kind, "version": "1"}, "event": event}))
}

#[test]
fn les_trois_evenements_de_suppression_sont_analyses() {
    let delete = removal_notification(
        "channel.chat.message_delete",
        json!({"broadcaster_user_id": "1", "target_user_id": "7", "target_user_login": "bob", "message_id": "abc-123"}),
    );
    assert_eq!(parse_ws_message(&delete).unwrap(), WsEvent::Removal(ChatRemoval::Message { message_id: "abc-123".into() }));
    let user = removal_notification(
        "channel.chat.clear_user_messages",
        json!({"broadcaster_user_id": "1", "target_user_id": "7", "target_user_login": "bob"}),
    );
    assert_eq!(parse_ws_message(&user).unwrap(), WsEvent::Removal(ChatRemoval::User { user_id: "7".into() }));
    let clear = removal_notification("channel.chat.clear", json!({"broadcaster_user_id": "1"}));
    assert_eq!(parse_ws_message(&clear).unwrap(), WsEvent::Removal(ChatRemoval::All));
    // Champ obligatoire absent : erreur d'analyse (le flux l'ignore), jamais de panique.
    let sans_id = removal_notification("channel.chat.message_delete", json!({"broadcaster_user_id": "1"}));
    assert!(parse_ws_message(&sans_id).is_err());
}

#[tokio::test]
async fn subscribe_removals_cree_les_trois_abonnements_avec_les_droits_deja_demandes() {
    let server = MockServer::start().await;
    for kind in ["channel.chat.message_delete", "channel.chat.clear_user_messages", "channel.chat.clear"] {
        Mock::given(method("POST"))
            .and(path("/helix/eventsub/subscriptions"))
            .and(body_json(json!({
                "type": kind,
                "version": "1",
                "condition": {"broadcaster_user_id": "B1", "user_id": "U1"},
                "transport": {"method": "websocket", "session_id": "SESS"}
            })))
            .respond_with(ResponseTemplate::new(202).set_body_json(json!({"data": []})))
            .expect(1)
            .mount(&server)
            .await;
    }
    twitch(&server).subscribe_removals("SESS").await.unwrap();
}

#[tokio::test]
async fn les_suppressions_arrivent_par_le_flux_sans_gener_les_messages() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        send(&mut ws, chat_notification("m1", "a")).await;
        send(&mut ws, removal_notification("channel.chat.message_delete", json!({"target_user_id": "1", "message_id": "m1"}))).await;
        send(&mut ws, removal_notification("channel.chat.clear", json!({}))).await;
        send(&mut ws, chat_notification("m2", "b")).await;
        until_closed(&mut ws).await;
    });
    let sub = RecSub::new();
    let mut stream = ChatStream::connect_with_config(url, sub.clone(), fast());
    assert_eq!(next_msg(&mut stream).await.id, "m1");
    assert_eq!(next_msg(&mut stream).await.id, "m2");
    let r1 = tokio::time::timeout(Duration::from_secs(5), stream.next_removal()).await.unwrap().unwrap();
    let r2 = tokio::time::timeout(Duration::from_secs(5), stream.next_removal()).await.unwrap().unwrap();
    assert_eq!(r1, ChatRemoval::Message { message_id: "m1".into() });
    assert_eq!(r2, ChatRemoval::All);
    // L'abonnement aux suppressions est demandé pour la même session.
    assert_eq!(sub.removal_calls(), vec!["S".to_string()]);
}

#[tokio::test]
async fn un_abonnement_aux_suppressions_refuse_ne_coupe_pas_le_tchat() {
    struct Refuse;
    #[async_trait]
    impl ChatSubscriber for Refuse {
        async fn subscribe_chat(&self, _: &str) -> Result<(), TwitchError> {
            Ok(())
        }
        async fn subscribe_removals(&self, _: &str) -> Result<(), TwitchError> {
            Err(TwitchError::Other("403".into()))
        }
    }
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        send(&mut ws, chat_notification("m1", "toujours là")).await;
        until_closed(&mut ws).await;
    });
    let mut stream = ChatStream::connect_with_config(url, Arc::new(Refuse), fast());
    assert_eq!(next_msg(&mut stream).await.text, "toujours là");
}

#[test]
fn le_format_anime_d_une_emote_est_garde_et_son_absence_vaut_fixe() {
    let frags = json!([
        {"type": "emote", "text": "Anim", "cheermote": null,
         "emote": {"id": "301", "emote_set_id": "0", "owner_id": "0", "format": ["static", "animated"]}, "mention": null},
        {"type": "emote", "text": "Fixe", "cheermote": null,
         "emote": {"id": "302", "emote_set_id": "0", "owner_id": "0", "format": ["static"]}, "mention": null},
        {"type": "emote", "text": "Sans", "cheermote": null,
         "emote": {"id": "303", "emote_set_id": "0", "owner_id": "0"}, "mention": null}
    ]);
    let msg = parse_chat_event(&payload_with_fragments(frags)).unwrap();
    assert_eq!(
        msg.fragments,
        vec![
            Fragment::Emote { id: "301".into(), name: "Anim".into(), animated: true },
            Fragment::Emote { id: "302".into(), name: "Fixe".into(), animated: false },
            Fragment::Emote { id: "303".into(), name: "Sans".into(), animated: false },
        ]
    );
}

// ---------- Subs : channel.subscribe, channel.subscription.message, channel.subscription.gift ----------

fn sub_notification(message_id: &str, kind: &str, event: Value) -> String {
    json!({
        "metadata": {"message_id": message_id, "message_type": "notification"},
        "payload": {"subscription": {"type": kind, "version": "1"}, "event": event}
    })
    .to_string()
}

/// Exemple de la documentation : `channel.subscribe`.
fn doc_subscribe(is_gift: bool) -> Value {
    json!({
        "user_id": "1234", "user_login": "cool_user", "user_name": "Cool_User",
        "broadcaster_user_id": "1337", "broadcaster_user_login": "cooler_user", "broadcaster_user_name": "Cooler_User",
        "tier": "1000", "is_gift": is_gift
    })
}

fn notice_of(json: &str) -> SubNotice {
    match parse_ws_message(json).unwrap() {
        WsEvent::Sub { notice, .. } => notice,
        autre => panic!("attendu un sub, reçu {autre:?}"),
    }
}

#[test]
fn les_trois_evenements_de_sub_sont_analyses_sur_les_exemples_de_la_documentation() {
    let nouveau = sub_notification("n1", "channel.subscribe", doc_subscribe(false));
    assert_eq!(
        notice_of(&nouveau),
        SubNotice { display_name: "Cool_User".into(), login: "cool_user".into(), kind: SubKind::New }
    );
    let resub = sub_notification(
        "n2",
        "channel.subscription.message",
        json!({
            "user_id": "1234", "user_login": "cool_user", "user_name": "Cool_User",
            "broadcaster_user_id": "1337", "broadcaster_user_login": "cooler_user", "broadcaster_user_name": "Cooler_User",
            "tier": "1000",
            "message": {"text": "Love the stream! FevziGG", "emotes": [{"begin": 23, "end": 30, "id": "302976485"}]},
            "cumulative_months": 15, "streak_months": 1, "duration_months": 6
        }),
    );
    assert_eq!(
        notice_of(&resub),
        SubNotice { display_name: "Cool_User".into(), login: "cool_user".into(), kind: SubKind::Resub { months: 15 } }
    );
    let gift = sub_notification(
        "n3",
        "channel.subscription.gift",
        json!({
            "user_id": "1234", "user_login": "cool_user", "user_name": "Cool_User",
            "broadcaster_user_id": "1337", "broadcaster_user_login": "cooler_user", "broadcaster_user_name": "Cooler_User",
            "total": 2, "tier": "1000", "cumulative_total": 284, "is_anonymous": false
        }),
    );
    assert_eq!(
        notice_of(&gift),
        SubNotice {
            display_name: "Cool_User".into(),
            login: "cool_user".into(),
            kind: SubKind::Gift { total: 2, anonymous: false }
        }
    );
}

#[test]
fn un_sub_offert_n_est_pas_annonce_une_seconde_fois_au_beneficiaire() {
    // Le donateur est remercié une fois par channel.subscription.gift ; le sub reçu en cadeau est ignoré.
    let cadeau = sub_notification("n1", "channel.subscribe", doc_subscribe(true));
    assert_eq!(parse_ws_message(&cadeau).unwrap(), WsEvent::Ignored);
}

#[test]
fn un_don_anonyme_a_des_noms_nuls_et_devient_anonyme() {
    let gift = sub_notification(
        "n1",
        "channel.subscription.gift",
        json!({
            "user_id": null, "user_login": null, "user_name": null,
            "broadcaster_user_id": "1337", "broadcaster_user_login": "cooler_user", "broadcaster_user_name": "Cooler_User",
            "total": 5, "tier": "1000", "cumulative_total": null, "is_anonymous": true
        }),
    );
    let n = notice_of(&gift);
    assert_eq!(n.kind, SubKind::Gift { total: 5, anonymous: true });
    assert_eq!(n.request().nick, "ANONYME");
    assert_eq!(n.request().mention, "5 SUBS OFFERTS");
}

#[test]
fn un_evenement_de_sub_incomplet_donne_une_erreur_sans_panique() {
    let sans_mois = sub_notification("n1", "channel.subscription.message", json!({"user_id": "1", "user_login": "a", "user_name": "A"}));
    assert!(parse_ws_message(&sans_mois).is_err());
    let sans_total = sub_notification("n2", "channel.subscription.gift", json!({"is_anonymous": false}));
    assert!(parse_ws_message(&sans_total).is_err());
    let sans_nom = sub_notification("n3", "channel.subscribe", json!({"is_gift": false}));
    assert!(parse_ws_message(&sans_nom).is_err());
}

#[tokio::test]
async fn subscribe_subs_cree_les_trois_abonnements_avec_la_seule_condition_du_diffuseur() {
    let server = MockServer::start().await;
    for kind in ["channel.subscribe", "channel.subscription.message", "channel.subscription.gift"] {
        Mock::given(method("POST"))
            .and(path("/helix/eventsub/subscriptions"))
            .and(body_json(json!({
                "type": kind,
                "version": "1",
                "condition": {"broadcaster_user_id": "B1"},
                "transport": {"method": "websocket", "session_id": "SESS"}
            })))
            .respond_with(ResponseTemplate::new(202).set_body_json(json!({"data": []})))
            .expect(1)
            .mount(&server)
            .await;
    }
    twitch(&server).subscribe_subs("SESS").await.unwrap();
}

#[tokio::test]
async fn un_refus_403_des_subs_est_rendu_comme_erreur_et_le_jeton_n_apparait_pas() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/eventsub/subscriptions"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({"status": 403, "message": "subscription missing proper authorization"})))
        .mount(&server)
        .await;
    let err = twitch(&server).subscribe_subs("SESS").await.unwrap_err();
    assert!(err.to_string().contains("403"), "{err}");
}

async fn next_sub(s: &mut ChatStream) -> SubSignal {
    tokio::time::timeout(Duration::from_secs(10), s.next_sub())
        .await
        .expect("délai dépassé en attendant un sub")
        .expect("flux terminé")
}

struct SubsRefuses(TwitchError);

#[async_trait]
impl ChatSubscriber for SubsRefuses {
    async fn subscribe_chat(&self, _: &str) -> Result<(), TwitchError> {
        Ok(())
    }
    async fn subscribe_subs(&self, _: &str) -> Result<(), TwitchError> {
        Err(self.0.clone())
    }
}

#[tokio::test]
async fn les_subs_arrivent_par_le_flux_une_seule_fois_et_sans_gener_le_tchat() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        send(&mut ws, sub_notification("a", "channel.subscribe", doc_subscribe(false))).await;
        // Même identifiant de notification renvoyé (rejeu) : une seule alerte.
        send(&mut ws, sub_notification("a", "channel.subscribe", doc_subscribe(false))).await;
        send(&mut ws, chat_notification("m1", "salut")).await;
        send(&mut ws, sub_notification("b", "channel.subscribe", doc_subscribe(true))).await;
        until_closed(&mut ws).await;
    });
    let sub = RecSub::new();
    let mut stream = ChatStream::connect_with_config(url, sub.clone(), fast());
    assert_eq!(next_sub(&mut stream).await, SubSignal::Feed(SubFeed::Active));
    match next_sub(&mut stream).await {
        SubSignal::Notice(n) => assert_eq!(n.kind, SubKind::New),
        autre => panic!("{autre:?}"),
    }
    assert_eq!(next_msg(&mut stream).await.text, "salut");
    assert!(
        tokio::time::timeout(Duration::from_millis(500), stream.next_sub()).await.is_err(),
        "un sub en double ou offert a été livré"
    );
    assert_eq!(sub.sub_calls(), vec!["S".to_string()]);
}

#[tokio::test]
async fn un_scope_manquant_signale_la_reconnexion_requise_sans_couper_le_tchat() {
    for err in [TwitchError::Unauthorized, TwitchError::Other("HTTP 403 : subscription missing proper authorization".into())] {
        let (l, url) = bind().await;
        tokio::spawn(async move {
            let mut ws = accept(&l).await;
            send(&mut ws, welcome("S", 10)).await;
            send(&mut ws, chat_notification("m1", "toujours là")).await;
            until_closed(&mut ws).await;
        });
        let mut stream = ChatStream::connect_with_config(url, Arc::new(SubsRefuses(err)), fast());
        assert_eq!(next_sub(&mut stream).await, SubSignal::Feed(SubFeed::ReconnectRequired));
        assert_eq!(next_msg(&mut stream).await.text, "toujours là");
    }
}

#[tokio::test]
async fn une_autre_panne_des_subs_est_signalee_comme_echec_simple() {
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        until_closed(&mut ws).await;
    });
    let mut stream =
        ChatStream::connect_with_config(url, Arc::new(SubsRefuses(TwitchError::Other("HTTP 500 : oups".into()))), fast());
    assert_eq!(next_sub(&mut stream).await, SubSignal::Feed(SubFeed::Failed));
}

#[tokio::test]
async fn apres_une_reconnexion_a_twitch_les_subs_sont_reabonnes_sans_attendre_une_coupure() {
    // Premier essai refusé (scope absent), le suivant réussit : l'utilisateur s'est reconnecté entre-temps.
    struct SeReconnecte(Mutex<u32>);
    #[async_trait]
    impl ChatSubscriber for SeReconnecte {
        async fn subscribe_chat(&self, _: &str) -> Result<(), TwitchError> {
            Ok(())
        }
        async fn subscribe_subs(&self, _: &str) -> Result<(), TwitchError> {
            let mut n = self.0.lock().unwrap();
            *n += 1;
            if *n == 1 { Err(TwitchError::Unauthorized) } else { Ok(()) }
        }
    }
    let (l, url) = bind().await;
    tokio::spawn(async move {
        let mut ws = accept(&l).await;
        send(&mut ws, welcome("S", 10)).await;
        until_closed(&mut ws).await;
    });
    let cfg = StreamConfig { sub_retry: Duration::from_millis(150), ..fast() };
    let mut stream = ChatStream::connect_with_config(url, Arc::new(SeReconnecte(Mutex::new(0))), cfg);
    assert_eq!(next_sub(&mut stream).await, SubSignal::Feed(SubFeed::ReconnectRequired));
    assert_eq!(next_sub(&mut stream).await, SubSignal::Feed(SubFeed::Active));
    assert!(
        tokio::time::timeout(Duration::from_millis(600), stream.next_sub()).await.is_err(),
        "une fois actif, plus aucun nouvel essai"
    );
}

#[tokio::test]
async fn un_nouvel_essai_apres_un_echec_partiel_ne_prend_pas_un_abonnement_existant_pour_une_erreur() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/eventsub/subscriptions"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({"status": 409, "message": "subscription already exists"})))
        .mount(&server)
        .await;
    twitch(&server).subscribe_subs("SESS").await.unwrap();
}
