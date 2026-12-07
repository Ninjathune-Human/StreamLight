use serde_json::json;
use studio_twitch::catalog::ImageCatalog;
use studio_twitch::eventsub::ParseError;
use studio_twitch::{HttpTwitch, TwitchError};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn badges_json(items: &[(&str, &str, &str)]) -> String {
    // (set_id, id, url 2x)
    let mut sets: Vec<(String, Vec<serde_json::Value>)> = vec![];
    for (set, id, url2) in items {
        let v = json!({
            "id": id,
            "image_url_1x": format!("{url2}?1x"),
            "image_url_2x": url2,
            "image_url_4x": format!("{url2}?4x"),
            "title": "t", "description": "d", "click_action": null, "click_url": null
        });
        match sets.iter_mut().find(|(s, _)| s == set) {
            Some((_, vs)) => vs.push(v),
            None => sets.push((set.to_string(), vec![v])),
        }
    }
    let data: Vec<_> = sets.into_iter().map(|(s, vs)| json!({"set_id": s, "versions": vs})).collect();
    json!({"data": data}).to_string()
}

#[test]
fn les_badges_globaux_et_ceux_du_canal_sont_trouves() {
    let global = badges_json(&[("moderator", "1", "https://cdn/mod2"), ("subscriber", "0", "https://cdn/sub-global")]);
    let channel = badges_json(&[("subscriber", "12", "https://cdn/sub12")]);
    let c = ImageCatalog::from_json(&global, &channel).unwrap();
    assert_eq!(c.badge_url("moderator", "1").as_deref(), Some("https://cdn/mod2"));
    assert_eq!(c.badge_url("subscriber", "12").as_deref(), Some("https://cdn/sub12"));
    assert_eq!(c.badge_url("subscriber", "0").as_deref(), Some("https://cdn/sub-global"));
}

#[test]
fn le_badge_du_canal_remplace_le_badge_global() {
    let global = badges_json(&[("subscriber", "0", "https://cdn/global")]);
    let channel = badges_json(&[("subscriber", "0", "https://cdn/canal")]);
    let c = ImageCatalog::from_json(&global, &channel).unwrap();
    assert_eq!(c.badge_url("subscriber", "0").as_deref(), Some("https://cdn/canal"));
}

#[test]
fn un_badge_inconnu_donne_none() {
    let c = ImageCatalog::from_json(&badges_json(&[("moderator", "1", "u")]), r#"{"data":[]}"#).unwrap();
    assert_eq!(c.badge_url("moderator", "2"), None);
    assert_eq!(c.badge_url("vip", "1"), None);
}

#[test]
fn json_invalide_ou_sans_data_donne_une_erreur() {
    assert!(matches!(
        ImageCatalog::from_json("pas du json", r#"{"data":[]}"#).unwrap_err(),
        ParseError::InvalidJson(_)
    ));
    assert!(matches!(
        ImageCatalog::from_json(r#"{"data":[]}"#, "{}").unwrap_err(),
        ParseError::MissingField(_)
    ));
}

#[test]
fn l_url_d_emote_suit_le_modele_documente() {
    let c = ImageCatalog::from_json(r#"{"data":[]}"#, r#"{"data":[]}"#).unwrap();
    assert_eq!(
        c.emote_url("25").as_deref(),
        Some("https://static-cdn.jtvnw.net/emoticons/v2/25/static/dark/2.0")
    );
    assert_eq!(
        c.emote_url("emotesv2_4c3b4ed516de493bbcd2df2f5d450f49").as_deref(),
        Some("https://static-cdn.jtvnw.net/emoticons/v2/emotesv2_4c3b4ed516de493bbcd2df2f5d450f49/static/dark/2.0")
    );
}

#[test]
fn un_identifiant_d_emote_vide_ou_suspect_donne_none() {
    let c = ImageCatalog::from_json(r#"{"data":[]}"#, r#"{"data":[]}"#).unwrap();
    assert_eq!(c.emote_url(""), None);
    assert_eq!(c.emote_url("../x"), None);
    assert_eq!(c.emote_url("a b"), None);
}

fn twitch(server: &MockServer) -> HttpTwitch {
    HttpTwitch::new(server.uri(), "cid".into(), "tok".into(), "B1".into(), "U1".into())
}

#[tokio::test]
async fn fetch_image_catalog_appelle_les_deux_points_d_acces() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/chat/badges/global"))
        .and(header("Authorization", "Bearer tok"))
        .and(header("Client-Id", "cid"))
        .respond_with(ResponseTemplate::new(200).set_body_string(badges_json(&[("moderator", "1", "https://cdn/mod")])))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/helix/chat/badges"))
        .and(query_param("broadcaster_id", "B1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(badges_json(&[("subscriber", "3", "https://cdn/sub3")])))
        .expect(1)
        .mount(&server)
        .await;
    let c = twitch(&server).fetch_image_catalog().await.unwrap();
    assert_eq!(c.badge_url("moderator", "1").as_deref(), Some("https://cdn/mod"));
    assert_eq!(c.badge_url("subscriber", "3").as_deref(), Some("https://cdn/sub3"));
}

#[tokio::test]
async fn fetch_image_catalog_traduit_les_erreurs() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    assert_eq!(twitch(&server).fetch_image_catalog().await.unwrap_err(), TwitchError::Unauthorized);

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/helix/chat/badges/global"))
        .respond_with(ResponseTemplate::new(200).set_body_string("pas du json"))
        .mount(&server)
        .await;
    assert!(matches!(twitch(&server).fetch_image_catalog().await.unwrap_err(), TwitchError::Other(_)));
}

#[test]
fn badge_map_donne_la_forme_attendue_par_le_serveur_de_tchat() {
    let global = badges_json(&[("moderator", "1", "https://cdn/mod2")]);
    let channel = badges_json(&[("subscriber", "12", "https://cdn/sub12")]);
    let m = ImageCatalog::from_json(&global, &channel).unwrap().badge_map();
    assert_eq!(m.len(), 2);
    assert_eq!(m.get("moderator/1").map(String::as_str), Some("https://cdn/mod2"));
    assert_eq!(m.get("subscriber/12").map(String::as_str), Some("https://cdn/sub12"));
    assert!(ImageCatalog::default().badge_map().is_empty());
}

#[test]
fn l_url_animee_suit_le_gabarit_de_twitch_et_refuse_les_identifiants_hostiles() {
    let c = ImageCatalog::default();
    assert_eq!(
        c.emote_animated_url("301").as_deref(),
        Some("https://static-cdn.jtvnw.net/emoticons/v2/301/animated/dark/2.0")
    );
    assert_eq!(c.emote_animated_url("../x"), None);
    assert_eq!(c.emote_animated_url(""), None);
}
