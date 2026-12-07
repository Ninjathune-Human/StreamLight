//! Emotes animées du tchat : GIF téléchargés une fois dans le dossier de cache, disque borné, repli sur échec.

use std::sync::Arc;
use std::time::Duration;

use studio_app::chat_gifs::{GifCache, MAX_GIF_FILES};
use studio_app::chat_images::HttpFetcher;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn gif() -> Vec<u8> {
    // En-tête GIF89a minimal : la validation ne regarde que la signature.
    let mut v = b"GIF89a".to_vec();
    v.extend_from_slice(&[1, 0, 1, 0, 0, 0, 0, 0x3B]);
    v
}

fn cache(server: &MockServer, tag: &str) -> (GifCache, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("streamlight-gifs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let base = server.uri();
    let fetcher = HttpFetcher::new(Duration::from_secs(2)).unwrap();
    let url: Arc<dyn Fn(&str) -> Option<String> + Send + Sync> =
        Arc::new(move |id: &str| id.chars().all(|c| c.is_ascii_alphanumeric()).then(|| format!("{base}/gif/{id}")));
    (GifCache::new(Arc::new(fetcher), url, dir.clone()), dir)
}

#[tokio::test]
async fn un_gif_est_telecharge_une_seule_fois_et_servi_depuis_le_disque() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/gif/301")).respond_with(ResponseTemplate::new(200).set_body_bytes(gif())).expect(1).mount(&server).await;
    let (c, dir) = cache(&server, "une-fois");
    let got = c.prepare(&["301".to_string()]).await;
    let p = got.get("301").expect("chemin du GIF");
    assert!(p.starts_with(&dir) && p.exists());
    assert_eq!(std::fs::read(p).unwrap(), gif());
    let again = c.prepare(&["301".to_string()]).await;
    assert_eq!(again.get("301"), Some(p), "deuxième demande : aucune requête (expect(1))");
    // Une autre instance sur le même dossier retrouve le fichier sans requête.
    let (c2, _) = {
        let fetcher = HttpFetcher::new(Duration::from_secs(2)).unwrap();
        (GifCache::new(Arc::new(fetcher), Arc::new(|_: &str| Some("http://127.0.0.1:1/x".to_string())), dir.clone()), ())
    };
    assert!(c2.prepare(&["301".to_string()]).await.contains_key("301"));
}

#[tokio::test]
async fn un_contenu_qui_n_est_pas_un_gif_ou_un_echec_donne_le_repli_et_n_est_pas_redemande() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).and(path("/gif/404")).respond_with(ResponseTemplate::new(404)).expect(1).mount(&server).await;
    Mock::given(method("GET")).and(path("/gif/html")).respond_with(ResponseTemplate::new(200).set_body_bytes(b"<html>".to_vec())).expect(1).mount(&server).await;
    let (c, dir) = cache(&server, "echec");
    let got = c.prepare(&["404".to_string(), "html".to_string()]).await;
    assert!(got.is_empty());
    let again = c.prepare(&["404".to_string(), "html".to_string()]).await;
    assert!(again.is_empty(), "échecs retenus : aucune nouvelle requête (expect(1))");
    assert!(!dir.join("404.gif").exists() && !dir.join("html.gif").exists());
}

#[tokio::test]
async fn un_identifiant_hostile_n_est_jamais_demande_ni_ecrit() {
    let server = MockServer::start().await;
    let (c, dir) = cache(&server, "hostile");
    let got = c.prepare(&["../evil".to_string(), "a/b".to_string(), String::new()]).await;
    assert!(got.is_empty());
    assert!(server.received_requests().await.unwrap().is_empty());
    assert!(!dir.parent().unwrap().join("evil.gif").exists());
}

#[tokio::test]
async fn le_dossier_est_borne_les_plus_anciens_sont_supprimes() {
    let server = MockServer::start().await;
    Mock::given(method("GET")).respond_with(ResponseTemplate::new(200).set_body_bytes(gif())).mount(&server).await;
    let (c, dir) = cache(&server, "borne");
    for lot in 0..((MAX_GIF_FILES + 20) / 8 + 1) {
        let ids: Vec<String> = (0..8).map(|i| format!("g{}", lot * 8 + i)).collect();
        c.prepare(&ids).await;
        // Les dates de modification doivent différer d'un lot à l'autre.
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let n = std::fs::read_dir(&dir).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "gif")).count();
    assert!(n <= MAX_GIF_FILES, "{n} fichiers");
    assert!(n >= MAX_GIF_FILES - 8, "{n} fichiers : pas de nettoyage excessif");
}
