//! Calque du tchat à l'antenne côté application : mémoire des derniers messages, retraits, cadence de rendu et
//! fichiers alternés.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_app::chat_images::ImageCache;
use studio_app::chat_images::ImageFetcher;
use studio_app::chat_overlay::{ChatOverlay, MAX_RENDERS_PER_SECOND};
use studio_core::chat::{ChatMessage, ChatRemoval, Fragment};

struct NoFetch;
#[async_trait::async_trait]
impl ImageFetcher for NoFetch {
    async fn fetch(&self, _url: &str) -> Option<Vec<u8>> {
        None
    }
}

fn msg(id: &str, user: &str, text: &str) -> ChatMessage {
    ChatMessage {
        id: id.into(),
        user_id: user.into(),
        login: user.into(),
        display_name: user.into(),
        text: text.into(),
        badges: vec![],
        fragments: vec![Fragment::Text(text.into())],
        color: None,
    }
}

fn overlay(tag: &str) -> (ChatOverlay, PathBuf) {
    let dir = std::env::temp_dir().join(format!("streamlight-overlay-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Arc::new(ImageCache::new(Arc::new(NoFetch), Arc::new(|_: &str| None)));
    (ChatOverlay::new(cache, dir.clone(), (1920, 1080)), dir)
}

async fn render(o: &ChatOverlay, now: Instant) -> Option<(PathBuf, u32, u32)> {
    let mut out = None;
    o.render_if_due(now, |p, w, h| out = Some((p, w, h))).await;
    out
}

#[tokio::test]
async fn rien_n_est_rendu_tant_que_le_tchat_est_masque() {
    let (o, _d) = overlay("masque");
    o.push(msg("1", "a", "bonjour"));
    assert!(render(&o, Instant::now()).await.is_none());
}

#[tokio::test]
async fn un_rendu_a_la_taille_de_la_boite_puis_plus_rien_sans_changement() {
    let (o, dir) = overlay("taille");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    o.push(msg("1", "a", "bonjour"));
    let t0 = Instant::now();
    let (path, w, h) = render(&o, t0).await.expect("rendu");
    assert_eq!((w, h), (499, 475));
    assert!(path.starts_with(&dir) && path.exists());
    assert!(render(&o, t0 + Duration::from_secs(5)).await.is_none(), "rien de neuf, rien à rendre");
}

#[tokio::test]
async fn au_plus_quatre_rendus_par_seconde_et_deux_fichiers_alternes() {
    assert_eq!(MAX_RENDERS_PER_SECOND, 4);
    let (o, _d) = overlay("cadence");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    let t0 = Instant::now();
    o.push(msg("1", "a", "un"));
    let (p1, _, _) = render(&o, t0).await.unwrap();
    o.push(msg("2", "a", "deux"));
    assert!(render(&o, t0 + Duration::from_millis(100)).await.is_none(), "trop tôt");
    let (p2, _, _) = render(&o, t0 + Duration::from_millis(260)).await.expect("assez tard");
    o.push(msg("3", "a", "trois"));
    let (p3, _, _) = render(&o, t0 + Duration::from_millis(600)).await.unwrap();
    assert_ne!(p1, p2);
    assert_eq!(p1, p3);
}

#[tokio::test]
async fn un_retrait_declenche_un_nouveau_rendu_et_la_memoire_est_bornee() {
    let (o, _d) = overlay("retrait");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    for i in 0..40 {
        o.push(msg(&i.to_string(), "a", "x"));
    }
    assert!(o.len() <= studio_app::chat_overlay::MAX_MESSAGES);
    let t0 = Instant::now();
    render(&o, t0).await.unwrap();
    o.push(msg("zz", "b", "salut"));
    o.remove(&ChatRemoval::User { user_id: "b".into() });
    assert!(!o.contains("zz"));
    assert!(render(&o, t0 + Duration::from_secs(1)).await.is_some());
    o.remove(&ChatRemoval::All);
    assert_eq!(o.len(), 0);
}

#[tokio::test]
async fn un_changement_de_taille_de_boite_redessine_et_l_affichage_relance_un_rendu() {
    let (o, _d) = overlay("resize");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    o.push(msg("1", "a", "bonjour"));
    let t0 = Instant::now();
    render(&o, t0).await.unwrap();
    o.set_layer(true, studio_core::scene::Transform { x: 0.1, y: 0.1, w: 0.5, h: 0.5 });
    let (_, w, h) = render(&o, t0 + Duration::from_secs(1)).await.unwrap();
    assert_eq!((w, h), (960, 540));
    // Un simple déplacement (même taille) ne redessine pas.
    o.set_layer(true, studio_core::scene::Transform { x: 0.2, y: 0.2, w: 0.5, h: 0.5 });
    assert!(render(&o, t0 + Duration::from_secs(2)).await.is_none());
}
