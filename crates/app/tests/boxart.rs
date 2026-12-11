use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use studio_app::boxart::{allowed_url, BoxArtCache};
use studio_app::chat_images::ImageFetcher;

struct Fake {
    calls: AtomicUsize,
    body: Option<Vec<u8>>,
}

#[async_trait]
impl ImageFetcher for Fake {
    async fn fetch(&self, _url: &str) -> Option<Vec<u8>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.body.clone()
    }
}

const URL: &str = "https://static-cdn.jtvnw.net/ttv-boxart/18122-52x72.jpg";

#[test]
fn seules_les_jaquettes_du_cdn_de_twitch_sont_acceptees() {
    assert!(allowed_url(URL));
    assert!(!allowed_url("http://static-cdn.jtvnw.net/ttv-boxart/1.jpg"));
    assert!(!allowed_url("https://static-cdn.jtvnw.net/emoticons/v2/1/static/dark/2.0"));
    assert!(!allowed_url("https://static-cdn.jtvnw.net.exemple.org/ttv-boxart/1.jpg"));
    assert!(!allowed_url("https://static-cdn.jtvnw.net/ttv-boxart/"));
    assert!(!allowed_url("https://static-cdn.jtvnw.net/ttv-boxart/a b.jpg"));
    assert!(!allowed_url(&format!("https://static-cdn.jtvnw.net/ttv-boxart/{}", "a".repeat(400))));
}

#[tokio::test]
async fn une_jaquette_est_rendue_en_adresse_data_et_gardee_en_memoire() {
    let f = Arc::new(Fake { calls: AtomicUsize::new(0), body: Some(vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]) });
    let cache = BoxArtCache::new(f.clone());
    let d = cache.get(URL).await.unwrap();
    assert!(d.starts_with("data:image/jpeg;base64,"), "{d}");
    assert_eq!(cache.get(URL).await.unwrap(), d);
    assert_eq!(f.calls.load(Ordering::SeqCst), 1, "une seule requête");
}

#[tokio::test]
async fn un_contenu_qui_n_est_pas_une_image_ou_un_echec_ne_donne_rien_et_n_est_pas_redemande_aussitot() {
    let html = Arc::new(Fake { calls: AtomicUsize::new(0), body: Some(b"<html>".to_vec()) });
    let cache = BoxArtCache::new(html.clone());
    assert_eq!(cache.get(URL).await, None);
    assert_eq!(cache.get(URL).await, None);
    assert_eq!(html.calls.load(Ordering::SeqCst), 1);
    let none = Arc::new(Fake { calls: AtomicUsize::new(0), body: None });
    assert_eq!(BoxArtCache::new(none.clone()).get("https://exemple.org/x.png").await, None);
    assert_eq!(none.calls.load(Ordering::SeqCst), 0, "adresse refusée : aucun téléchargement");
}
