//! Images du tchat à l'antenne : téléchargement des emotes et des badges, cache borné, repli sur échec.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use studio_app::chat_images::{HttpFetcher, ImageCache, MAX_CACHED_IMAGES};
use studio_chat_render::{encode_png, Image};
use studio_core::chat::{Badge, ChatMessage, Fragment};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn png(w: u32, h: u32, c: [u8; 4]) -> Vec<u8> {
    let rgba = c.iter().copied().cycle().take((w * h * 4) as usize).collect();
    encode_png(&Image { width: w, height: h, rgba }).unwrap()
}

fn message(frags: Vec<Fragment>, badges: Vec<Badge>) -> ChatMessage {
    ChatMessage {
        id: "m".into(),
        user_id: "1".into(),
        login: "alice".into(),
        display_name: "Alice".into(),
        text: String::new(),
        badges,
        fragments: frags,
        color: None,
    }
}

fn emote(id: &str) -> Fragment {
    Fragment::Emote { id: id.into(), name: format!("E{id}"), animated: false }
}

fn cache_for(server: &MockServer) -> ImageCache {
    let base = server.uri();
    let fetcher = HttpFetcher::new(Duration::from_secs(2)).unwrap();
    ImageCache::new(Arc::new(fetcher), Arc::new(move |id: &str| Some(format!("{base}/emote/{id}"))))
}

#[tokio::test]
async fn une_emote_et_un_badge_sont_telecharges_decodes_et_gardes() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/emote/25")).respond_with(ResponseTemplate::new(200).set_body_bytes(png(56, 56, [255, 0, 0, 255]))).expect(1).mount(&server).await;
    Mock::given(method("GET")).and(path("/badge/mod")).respond_with(ResponseTemplate::new(200).set_body_bytes(png(36, 36, [0, 255, 0, 255]))).expect(1).mount(&server).await;
    let cache = cache_for(&server);
    cache.set_badge_urls(HashMap::from([("moderator/1".to_string(), format!("{}/badge/mod", server.uri()))]));
    let m = message(vec![emote("25")], vec![Badge { set_id: "moderator".into(), id: "1".into(), info: "".into() }]);
    let store = cache.prepare(std::slice::from_ref(&m)).await;
    assert_eq!(store.emote("25").unwrap().width, 56);
    assert_eq!(store.badge("moderator/1").unwrap().height, 36);
    // Deuxième préparation : tout vient du cache (les mocks n'acceptent qu'une requête, `expect(1)` vérifié à la chute).
    let again = cache.prepare(&[m]).await;
    assert!(again.emote("25").is_some() && again.badge("moderator/1").is_some());
}

#[tokio::test]
async fn un_echec_donne_le_repli_sans_erreur_et_n_est_pas_redemande_tout_de_suite() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/emote/404")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&server).await;
    Mock::given(method("GET")).and(path("/emote/500")).respond_with(ResponseTemplate::new(500)).expect(1).mount(&server).await;
    Mock::given(method("GET")).and(path("/emote/junk")).respond_with(ResponseTemplate::new(200).set_body_bytes(b"pas une image".to_vec())).expect(1).mount(&server).await;
    let cache = cache_for(&server);
    let m = message(vec![emote("404"), emote("500"), emote("junk")], vec![Badge { set_id: "vip".into(), id: "1".into(), info: "".into() }]);
    for _ in 0..2 {
        let store = cache.prepare(std::slice::from_ref(&m)).await;
        assert!(store.emote("404").is_none() && store.emote("500").is_none() && store.emote("junk").is_none());
        // Badge sans URL connue : omis.
        assert!(store.badge("vip/1").is_none());
    }
}

#[tokio::test]
async fn une_reponse_trop_lente_ou_trop_grosse_est_un_echec() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/emote/lent")).respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(5)).set_body_bytes(png(8, 8, [1, 2, 3, 255]))).mount(&server).await;
    Mock::given(method("GET")).and(path("/emote/gros")).respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0u8; 2 * 1024 * 1024])).mount(&server).await;
    let base = server.uri();
    let fetcher = HttpFetcher::new(Duration::from_millis(300)).unwrap();
    let cache = ImageCache::new(Arc::new(fetcher), Arc::new(move |id: &str| Some(format!("{base}/emote/{id}"))));
    let store = cache.prepare(&[message(vec![emote("lent"), emote("gros")], vec![])]).await;
    assert!(store.emote("lent").is_none());
    assert!(store.emote("gros").is_none());
}

#[tokio::test]
async fn le_cache_est_borne_a_256_images() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_bytes(png(4, 4, [9, 9, 9, 255]))).mount(&server).await;
    let cache = cache_for(&server);
    assert_eq!(MAX_CACHED_IMAGES, 256);
    for lot in 0..4 {
        let frags: Vec<Fragment> = (0..100).map(|i| emote(&format!("e{lot}_{i}"))).collect();
        // 24 images au plus par préparation : plusieurs passes pour tout recevoir.
        let m = message(frags, vec![]);
        for _ in 0..5 {
            cache.prepare(std::slice::from_ref(&m)).await;
        }
        assert!(cache.len() <= MAX_CACHED_IMAGES, "{} images", cache.len());
    }
    assert_eq!(cache.len(), MAX_CACHED_IMAGES);
}

#[tokio::test]
async fn un_identifiant_d_emote_invalide_n_est_jamais_demande() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_bytes(png(4, 4, [9, 9, 9, 255]))).expect(0).mount(&server).await;
    let fetcher = HttpFetcher::new(Duration::from_secs(1)).unwrap();
    let cache = ImageCache::new(Arc::new(fetcher), Arc::new(|_: &str| None));
    let store = cache.prepare(&[message(vec![emote("../x")], vec![])]).await;
    assert!(store.emote("../x").is_none());
}
