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

// ---------------------------------------------------------------------------
// Tâche 12a : clé de diffusion, spectateurs, utilisateur du jeton, changement de session.
// ---------------------------------------------------------------------------

const KEY: &str = "live_123456_SECRETKEYSECRETKEY";

#[tokio::test]
async fn cle_de_diffusion_utilise_le_point_de_terminaison_verifie() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams/key"))
        .and(query_param("broadcaster_id", "B1"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"stream_key": KEY}]})))
        .expect(1)
        .mount(&server)
        .await;
    let key = client(server.uri()).get_stream_key().await.unwrap();
    assert_eq!(key.expose(), KEY);
}

#[tokio::test]
async fn la_cle_de_diffusion_n_apparait_dans_aucun_debug_ni_affichage() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams/key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"stream_key": KEY}]})))
        .mount(&server)
        .await;
    let key = client(server.uri()).get_stream_key().await.unwrap();
    assert!(!format!("{key:?}").contains("SECRETKEY"));
    assert!(!format!("{key:#?}").contains("SECRETKEY"));
    let ok: Result<_, TwitchError> = Ok(key);
    assert!(!format!("{ok:?}").contains("SECRETKEY"));
}

#[tokio::test]
async fn cle_de_diffusion_reponses_anormales_sans_fuite() {
    // Corps illisible dont une valeur ressemble à une clé : l'erreur ne la recopie pas.
    for body in [
        json!({"data":[]}),
        json!({"data":[{"stream_key": ""}]}),
        json!({"data": KEY}),
        json!({"data":[{"stream_key": 12345}], "x": KEY}),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/helix/streams/key"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        match client(server.uri()).get_stream_key().await {
            Err(e) => {
                assert!(!format!("{e:?}").contains("SECRETKEY"));
                assert!(!e.to_string().contains("SECRETKEY"));
            }
            Ok(k) => panic!("attendu une erreur, obtenu {k:?}"),
        }
    }
}

#[tokio::test]
async fn cle_de_diffusion_401_et_403() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams/key"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).get_stream_key().await.unwrap_err(), TwitchError::Unauthorized);
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams/key"))
        .respond_with(ResponseTemplate::new(403).set_body_string("etapes supplementaires"))
        .mount(&server)
        .await;
    assert!(matches!(client(server.uri()).get_stream_key().await, Err(TwitchError::Other(_))));
}

#[tokio::test]
async fn spectateurs_lit_viewer_count() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams"))
        .and(query_param("user_id", "B1"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"data":[{"id":"1","user_id":"B1","viewer_count": 87}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).get_viewer_count().await, Ok(Some(87)));
}

#[tokio::test]
async fn spectateurs_chaine_hors_ligne_donne_none() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[]})))
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).get_viewer_count().await, Ok(None));
}

#[tokio::test]
async fn spectateurs_erreurs_et_valeurs_hostiles() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    assert!(client(server.uri()).get_viewer_count().await.is_err());
    // Valeur hors plage ou de mauvais type : jamais de panique.
    for body in [
        json!({"data":[{"viewer_count": -5}]}),
        json!({"data":[{"viewer_count": 99999999999u64}]}),
        json!({"data":[{"viewer_count": "x"}]}),
        json!({"data":[{}]}),
        json!("n'importe quoi"),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/helix/streams"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
        assert!(client(server.uri()).get_viewer_count().await.is_err());
    }
}

#[tokio::test]
async fn utilisateur_du_jeton_sans_parametre() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/users"))
        .and(header("Authorization", "Bearer tok"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"data":[{"id":"777","login":"MonCanal","display_name":"MonCanal"}]}),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let u = client(server.uri()).get_user().await.unwrap();
    assert_eq!(u.id, "777");
    assert_eq!(u.login, "moncanal");
}

#[tokio::test]
async fn set_session_change_jeton_et_identifiants_pour_les_appels_suivants() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/streams"))
        .and(query_param("user_id", "U2"))
        .and(header("Authorization", "Bearer nouveau"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"viewer_count": 3}]})))
        .expect(1)
        .mount(&server)
        .await;
    let c = client(server.uri());
    c.set_session("nouveau", "U2");
    assert_eq!(c.get_viewer_count().await, Ok(Some(3)));
}

#[tokio::test]
async fn update_channel_envoie_patch_avec_titre_categorie_et_tags_seulement() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/helix/channels"))
        .and(query_param("broadcaster_id", "B1"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(json!({"title":"Raids du soir","game_id":"1234","tags":["FPS","Français"]})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let tags = vec!["FPS".to_string(), "Français".to_string()];
    assert_eq!(client(server.uri()).update_channel("Raids du soir", "1234", &tags).await, Ok(()));
}

#[tokio::test]
async fn update_channel_sans_categorie_envoie_game_id_zero() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/helix/channels"))
        .and(body_json(json!({"title":"t","game_id":"0","tags":[]})))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    assert_eq!(client(server.uri()).update_channel("t", "", &[]).await, Ok(()));
}

#[tokio::test]
async fn update_channel_400_donne_le_message_de_twitch_et_401_donne_unauthorized() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(body_json(json!({"title":"a","game_id":"0","tags":["Gros"]})))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error":"Bad Request","status":400,"message":"The tag \"Gros\" is not allowed"})))
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(body_json(json!({"title":"b","game_id":"0","tags":[]})))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error":"Unauthorized","status":401,"message":"Missing scope: channel:manage:broadcast"})))
        .mount(&server)
        .await;
    let c = client(server.uri());
    match c.update_channel("a", "", &["Gros".to_string()]).await {
        Err(TwitchError::Other(m)) => {
            assert!(m.starts_with("HTTP 400"), "{m}");
            assert!(m.contains("not allowed"), "{m}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(c.update_channel("b", "", &[]).await, Err(TwitchError::Unauthorized));
}

#[tokio::test]
async fn search_categories_envoie_la_requete_et_lit_identifiant_nom_et_jaquette() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/search/categories"))
        .and(query_param("query", "world of"))
        .and(query_param("first", "8"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[
            {"id":"18122","name":"World of Warcraft","box_art_url":"https://static-cdn.jtvnw.net/ttv-boxart/18122-52x72.jpg"},
            {"id":"2","name":"Sans jaquette"}
        ]})))
        .expect(1)
        .mount(&server)
        .await;
    let found = client(server.uri()).search_categories("world of").await.unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "18122");
    assert_eq!(found[0].name, "World of Warcraft");
    assert_eq!(found[0].box_art_url, "https://static-cdn.jtvnw.net/ttv-boxart/18122-52x72.jpg");
    assert_eq!(found[1].box_art_url, "");
}

#[tokio::test]
async fn search_categories_vide_ne_fait_aucun_appel() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(500)).expect(0).mount(&server).await;
    assert_eq!(client(server.uri()).search_categories("   ").await, Ok(vec![]));
}

#[tokio::test]
async fn les_modeles_d_adresse_de_jaquette_sont_remplis() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/search/categories"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[
            {"id":"1","name":"A","box_art_url":"https://static-cdn.jtvnw.net/ttv-boxart/1-{width}x{height}.jpg"}
        ]})))
        .mount(&server)
        .await;
    let found = client(server.uri()).search_categories("a").await.unwrap();
    assert_eq!(found[0].box_art_url, "https://static-cdn.jtvnw.net/ttv-boxart/1-52x72.jpg");
}

#[tokio::test]
async fn get_channel_lit_titre_categorie_et_tags_de_la_chaine() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/channels"))
        .and(query_param("broadcaster_id", "B1"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[
            {"broadcaster_id":"B1","title":"Raids du soir","game_id":"1234","game_name":"ARC Raiders","tags":["Français","FPS"],"broadcaster_login":"moncanal"}
        ]})))
        .expect(1)
        .mount(&server)
        .await;
    let ch = client(server.uri()).get_channel().await.unwrap();
    assert_eq!(ch.title, "Raids du soir");
    assert_eq!(ch.game_id, "1234");
    assert_eq!(ch.game_name, "ARC Raiders");
    assert_eq!(ch.tags, vec!["Français".to_string(), "FPS".to_string()]);
}

#[tokio::test]
async fn get_channel_sans_categorie_ni_tags_et_reponses_vides_ou_refusees() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/channels"))
        .and(query_param("broadcaster_id", "B1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"title":"t","game_id":"","game_name":""}]})))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    let c = client(server.uri());
    let ch = c.get_channel().await.unwrap();
    assert_eq!((ch.title.as_str(), ch.game_id.as_str(), ch.tags.len()), ("t", "", 0));
    Mock::given(method("GET"))
        .and(path("/helix/channels"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[]})))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    assert!(matches!(c.get_channel().await, Err(TwitchError::Other(_))));
    Mock::given(method("GET"))
        .and(path("/helix/channels"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    assert_eq!(c.get_channel().await, Err(TwitchError::Unauthorized));
}
