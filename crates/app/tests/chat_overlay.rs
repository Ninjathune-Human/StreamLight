//! Calque du tchat à l'antenne côté application : mémoire des derniers messages, retraits, cadence de rendu et
//! fichiers alternés.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_app::chat_images::ImageCache;
use studio_app::chat_images::ImageFetcher;
use studio_app::chat_gifs::GifCache;
use studio_app::chat_overlay::{apply_to_engine, ChatMode, ChatOverlay, RenderedPanel, MAX_RENDERS_PER_SECOND};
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

async fn render_full(o: &ChatOverlay, now: Instant) -> Option<RenderedPanel> {
    let mut out = None;
    o.render_if_due(now, |p| out = Some(p)).await;
    out
}

async fn render(o: &ChatOverlay, now: Instant) -> Option<(PathBuf, u32, u32)> {
    render_full(o, now).await.map(|p| (p.path, p.width, p.height))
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

// ---------------------------------------------------------------------------
// Mode hybride

use studio_chat_render::{encode_png, Image};

/// Sert un PNG magenta pour les emotes fixes, un GIF pour les animées, rien d'autre.
struct MapFetcher;
#[async_trait::async_trait]
impl ImageFetcher for MapFetcher {
    async fn fetch(&self, url: &str) -> Option<Vec<u8>> {
        if url.contains("/gif/") {
            let mut v = b"GIF89a".to_vec();
            v.extend_from_slice(&[1, 0, 1, 0, 0, 0, 0, 0x3B]);
            Some(v)
        } else if url.contains("/png/") {
            let rgba = [255u8, 0, 255, 255].iter().copied().cycle().take(56 * 56 * 4).collect();
            Some(encode_png(&Image { width: 56, height: 56, rgba }).unwrap())
        } else {
            None
        }
    }
}

fn hybrid_overlay(tag: &str, with_gifs: bool) -> (ChatOverlay, PathBuf) {
    let dir = std::env::temp_dir().join(format!("streamlight-hybride-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = Arc::new(ImageCache::new(Arc::new(MapFetcher), Arc::new(|id: &str| Some(format!("http://x/png/{id}")))));
    let mut o = ChatOverlay::new(cache, dir.clone(), (1920, 1080));
    if with_gifs {
        let gifs = GifCache::new(Arc::new(MapFetcher), Arc::new(|id: &str| Some(format!("http://x/gif/{id}"))), dir.join("gif"));
        o = o.with_gifs(Arc::new(gifs));
    }
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    (o, dir)
}

fn emote_message(id: &str, emote: &str, animated: bool) -> ChatMessage {
    let mut m = msg(id, "a", "hop");
    m.fragments = vec![Fragment::Text("hop ".into()), Fragment::Emote { id: emote.into(), name: format!("E{emote}"), animated }];
    m
}

fn magenta(path: &std::path::Path) -> usize {
    let img = studio_chat_render::decode_png(&std::fs::read(path).unwrap()).unwrap();
    img.rgba.chunks_exact(4).filter(|p| p[3] > 200 && p[0] > 240 && p[1] < 15 && p[2] > 240).count()
}

#[tokio::test]
async fn en_mode_anime_l_emote_n_est_pas_peinte_et_son_gif_est_rendu_avec_son_rectangle() {
    let (o, _d) = hybrid_overlay("anime", true);
    assert_eq!(o.mode(), ChatMode::Animated, "animé par défaut");
    o.push(emote_message("1", "301", true));
    let p = render_full(&o, Instant::now()).await.unwrap();
    assert_eq!(magenta(&p.path), 0, "emote animée : rien de peint dans le panneau");
    assert_eq!(p.emotes.len(), 1);
    let e = &p.emotes[0];
    assert!(e.path.extension().is_some_and(|x| x == "gif") && e.path.exists());
    assert!(e.x >= 0.0 && e.y >= 0.0 && e.x + e.width <= p.width as f32 && e.y + e.height <= p.height as f32);
}

#[tokio::test]
async fn en_mode_econome_tout_est_peint_et_aucun_gif_n_est_demande() {
    let (o, d) = hybrid_overlay("econome", true);
    o.set_mode(ChatMode::Economy);
    o.push(emote_message("1", "301", true));
    let p = render_full(&o, Instant::now()).await.unwrap();
    assert!(magenta(&p.path) > 500, "emote peinte en mode économe");
    assert!(p.emotes.is_empty());
    assert!(!d.join("gif").exists(), "aucun téléchargement de GIF en mode économe");
}

#[tokio::test]
async fn gif_indisponible_ou_emote_fixe_reste_peinte() {
    let (o, _d) = hybrid_overlay("repli", false);
    o.push(emote_message("1", "301", true));
    let p = render_full(&o, Instant::now()).await.unwrap();
    assert!(magenta(&p.path) > 500, "sans cache de GIF : emote fixe");
    assert!(p.emotes.is_empty());
    let (o2, _d2) = hybrid_overlay("fixe", true);
    o2.push(emote_message("1", "302", false));
    let p2 = render_full(&o2, Instant::now()).await.unwrap();
    assert!(magenta(&p2.path) > 500 && p2.emotes.is_empty(), "emote sans version animée : fixe");
}

#[tokio::test]
async fn changer_de_mode_relance_un_rendu_et_l_ordre_d_application_ne_laisse_jamais_d_emote_manquante() {
    use studio_engine::{FakeEngine, StreamEngine};
    let (o, _d) = hybrid_overlay("bascule", true);
    o.push(emote_message("1", "301", true));
    let t0 = Instant::now();
    let animated = render_full(&o, t0).await.unwrap();
    assert!(render_full(&o, t0 + Duration::from_secs(2)).await.is_none());
    o.set_mode(ChatMode::Economy);
    assert!(o.pending());
    let economy = render_full(&o, t0 + Duration::from_secs(2)).await.expect("nouveau rendu après la bascule");
    assert!(economy.emotes.is_empty() && magenta(&economy.path) > 500);
    assert_ne!(animated.path, economy.path);
    // Ordre : vers l'animé, les GIF d'abord puis le panneau troué ; vers l'économe, le panneau peint puis les GIF retirés.
    let mut e = FakeEngine::new();
    let rec = e.chat_handle();
    apply_to_engine(&mut e, animated);
    apply_to_engine(&mut e, economy);
    {
        let r = rec.lock().unwrap();
        assert_eq!(r.order, vec!["emotes", "image", "image", "emotes"]);
        assert_eq!(r.emote_calls.last().map(Vec::len), Some(0));
        assert_eq!(r.emote_calls.first().map(Vec::len), Some(1));
    }
    let _ = e.tick_chat(Instant::now());
}

#[tokio::test]
async fn le_panneau_suit_la_largeur_de_chaque_format_et_garde_la_hauteur() {
    let (o, _d) = overlay("formats");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.25, h: 0.44 });
    o.push(msg("1", "a", "bonjour"));
    let mut t = Instant::now();
    let (_, w, h) = render(&o, t).await.expect("rendu 16/9");
    assert_eq!((w, h), (480, 475));
    for (canvas, attendu) in [((1440, 1080), (360, 475)), ((2560, 1080), (640, 475)), ((1920, 1080), (480, 475))] {
        o.set_canvas(canvas);
        t += Duration::from_secs(5);
        let (_, w, h) = render(&o, t).await.expect("redessiné au changement de format");
        assert_eq!((w, h), attendu, "{canvas:?}");
    }
}

#[tokio::test]
async fn changer_la_taille_du_texte_redessine_le_panneau_et_la_meme_valeur_ne_fait_rien() {
    let (o, _d) = overlay("taille-texte");
    o.set_layer(true, studio_core::scene::Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 });
    o.push(msg("1", "a", "bonjour tout le monde"));
    assert_eq!(o.text_scale(), 100);
    let t0 = Instant::now();
    let (p100, w, h) = render(&o, t0).await.expect("rendu");
    let a = std::fs::read(&p100).unwrap();
    assert!(render(&o, t0 + Duration::from_secs(5)).await.is_none());
    o.set_text_scale(100);
    assert!(!o.pending(), "même valeur : rien à redessiner");
    o.set_text_scale(150);
    assert!(o.pending(), "nouvelle valeur : un rendu attend");
    let (p150, w2, h2) = render(&o, t0 + Duration::from_secs(10)).await.expect("rendu à 150 %");
    assert_eq!((w, h), (w2, h2), "la boîte garde sa taille");
    assert_ne!(a, std::fs::read(&p150).unwrap(), "le texte est plus grand");
    o.set_text_scale(900);
    assert_eq!(o.text_scale(), 200, "borné");
}
