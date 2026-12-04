use serde_json::json;
use studio_twitch::{HttpTwitch, TwitchApi, TwitchError};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(base: String) -> HttpTwitch {
    HttpTwitch::new(base, "cid".into(), "tok".into(), "B1".into(), "U1".into())
}

#[tokio::test]
async fn ban_envoie_methode_chemin_parametres_et_corps() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/moderation/bans"))
        .and(query_param("broadcaster_id", "B1"))
        .and(query_param("moderator_id", "U1"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({"data":{"user_id":"42","reason":"spam"}})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[]})))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).ban_user("42", "spam").await, Ok(()));
}

#[tokio::test]
async fn add_moderator_utilise_le_point_de_terminaison_verifie() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/moderation/moderators"))
        .and(query_param("broadcaster_id", "B1"))
        .and(query_param("user_id", "42"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).add_moderator("42").await, Ok(()));
}

#[tokio::test]
async fn send_message_envoie_le_corps_exact() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/chat/messages"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({"broadcaster_id":"B1","sender_id":"U1","message":"salut"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"data":[{"message_id":"m","is_sent":true,"drop_reason":null}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).send_message("salut").await, Ok(()));
}

#[tokio::test]
async fn caracteres_speciaux_sont_envoyes_en_json_correct() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/moderation/bans"))
        .and(body_json(json!({"data":{"user_id":"42","reason":"il a dit \"é à ç\" \\ fin"}})))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/helix/chat/messages"))
        .and(body_json(json!({"broadcaster_id":"B1","sender_id":"U1","message":"« Été » \"ok\"\nligne"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"data":[{"message_id":"m","is_sent":true,"drop_reason":null}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let c = client(server.uri());
    assert_eq!(c.ban_user("42", "il a dit \"é à ç\" \\ fin").await, Ok(()));
    assert_eq!(c.send_message("« Été » \"ok\"\nligne").await, Ok(()));
}

#[tokio::test]
async fn http_401_donne_unauthorized_pour_les_trois_appels() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let c = client(server.uri());
    assert_eq!(c.ban_user("42", "x").await, Err(TwitchError::Unauthorized));
    assert_eq!(c.add_moderator("42").await, Err(TwitchError::Unauthorized));
    assert_eq!(c.send_message("x").await, Err(TwitchError::Unauthorized));
}

#[tokio::test]
async fn http_429_donne_rate_limited_avec_retry_after() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "7"))
        .mount(&server)
        .await;
    let c = client(server.uri());
    let want = Err(TwitchError::RateLimited { retry_after_secs: 7 });
    assert_eq!(c.ban_user("42", "x").await, want);
    assert_eq!(c.add_moderator("42").await, want);
    assert_eq!(c.send_message("x").await, want);
}

#[tokio::test]
async fn http_429_ratelimit_reset_est_un_horodatage_unix() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("Ratelimit-Reset", (now + 30).to_string()))
        .mount(&server)
        .await;
    match client(server.uri()).send_message("x").await {
        Err(TwitchError::RateLimited { retry_after_secs }) => {
            assert!((20..=31).contains(&retry_after_secs), "obtenu {retry_after_secs}")
        }
        autre => panic!("attendu RateLimited, obtenu {autre:?}"),
    }
}

#[tokio::test]
async fn http_429_sans_en_tete_utilisable_donne_une_seconde() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(429).insert_header("Ratelimit-Reset", "n'importe quoi"))
        .mount(&server)
        .await;
    assert_eq!(
        client(server.uri()).ban_user("42", "x").await,
        Err(TwitchError::RateLimited { retry_after_secs: 1 })
    );
}

#[tokio::test]
async fn http_500_donne_other() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boum"))
        .mount(&server)
        .await;
    let c = client(server.uri());
    assert!(matches!(c.ban_user("42", "x").await, Err(TwitchError::Other(_))));
    assert!(matches!(c.add_moderator("42").await, Err(TwitchError::Other(_))));
    assert!(matches!(c.send_message("x").await, Err(TwitchError::Other(_))));
}

#[tokio::test]
async fn message_ignore_par_twitch_donne_other_avec_la_raison() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/helix/chat/messages"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{
            "message_id":"","is_sent":false,
            "drop_reason":{"code":"msg_duplicate","message":"duplicate"}}]})))
        .mount(&server)
        .await;
    match client(server.uri()).send_message("x").await {
        Err(TwitchError::Other(m)) => assert!(m.contains("msg_duplicate"), "{m}"),
        autre => panic!("attendu Other, obtenu {autre:?}"),
    }
}

#[tokio::test]
async fn serveur_injoignable_donne_other_sans_panique() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let c = client(format!("http://127.0.0.1:{port}"));
    assert!(matches!(c.ban_user("42", "x").await, Err(TwitchError::Other(_))));
    assert!(matches!(c.add_moderator("42").await, Err(TwitchError::Other(_))));
    assert!(matches!(c.send_message("x").await, Err(TwitchError::Other(_))));
}

#[tokio::test]
async fn reponse_trop_lente_donne_other_dans_un_delai_borne() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(2)))
        .mount(&server)
        .await;
    let c = HttpTwitch::with_timeouts(
        server.uri(),
        "cid".into(),
        "tok".into(),
        "B1".into(),
        "U1".into(),
        std::time::Duration::from_millis(200),
        std::time::Duration::from_millis(200),
    );
    let t = std::time::Instant::now();
    assert!(matches!(c.ban_user("42", "x").await, Err(TwitchError::Other(_))));
    assert!(matches!(c.add_moderator("42").await, Err(TwitchError::Other(_))));
    assert!(t.elapsed() < std::time::Duration::from_millis(1500), "{:?}", t.elapsed());
}
