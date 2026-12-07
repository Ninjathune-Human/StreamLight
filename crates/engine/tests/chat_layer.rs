//! Tchat à l'antenne : animation latérale (positions successives) et état du calque.

use std::time::{Duration, Instant};

use studio_core::scene::Transform;
use studio_engine::chat_layer::{eased, nearest_edge, offscreen_x, slide_x, ChatLayer, Edge, SLIDE_MS};

const RECT: Transform = Transform { x: 0.02, y: 0.52, w: 0.26, h: 0.44 };
const RECT_DROITE: Transform = Transform { x: 0.70, y: 0.52, w: 0.26, h: 0.44 };

#[test]
fn le_bord_le_plus_proche_est_celui_du_centre_du_panneau() {
    assert_eq!(nearest_edge(RECT), Edge::Left);
    assert_eq!(nearest_edge(RECT_DROITE), Edge::Right);
    assert_eq!(nearest_edge(Transform { x: 0.37, y: 0.0, w: 0.26, h: 0.4 }), Edge::Left, "centre exactement au milieu : gauche");
    assert_eq!(nearest_edge(Transform { x: 0.38, y: 0.0, w: 0.26, h: 0.4 }), Edge::Right);
}

#[test]
fn hors_cadre_le_panneau_est_entierement_invisible() {
    assert_eq!(offscreen_x(RECT, Edge::Left), -RECT.w);
    assert_eq!(offscreen_x(RECT_DROITE, Edge::Right), 1.0);
}

#[test]
fn la_courbe_decelere_de_zero_a_un() {
    assert_eq!(eased(0.0), 0.0);
    assert_eq!(eased(1.0), 1.0);
    assert_eq!(eased(-3.0), 0.0);
    assert_eq!(eased(7.0), 1.0);
    assert_eq!(eased(f32::NAN), 0.0);
    // Croissante, avec des pas de plus en plus petits.
    let pas: Vec<f32> = (0..10).map(|i| eased((i + 1) as f32 / 10.0) - eased(i as f32 / 10.0)).collect();
    assert!(pas.iter().all(|p| *p > 0.0));
    assert!(pas.windows(2).all(|w| w[1] < w[0]), "décélération attendue : {pas:?}");
}

#[test]
fn l_entree_part_du_bord_et_arrive_a_la_position_en_300_ms() {
    assert_eq!(SLIDE_MS, 300);
    for (rect, edge) in [(RECT, Edge::Left), (RECT_DROITE, Edge::Right)] {
        let depart = slide_x(rect, edge, true, 0);
        assert_eq!(depart, offscreen_x(rect, edge));
        assert_eq!(slide_x(rect, edge, true, 300), rect.x);
        assert_eq!(slide_x(rect, edge, true, 5000), rect.x);
        let positions: Vec<f32> = (0..=300).step_by(25).map(|ms| slide_x(rect, edge, true, ms)).collect();
        // Monotone vers la position finale, sans jamais la dépasser.
        let sens = if edge == Edge::Left { 1.0 } else { -1.0 };
        assert!(positions.windows(2).all(|w| (w[1] - w[0]) * sens >= 0.0), "{positions:?}");
        assert!(positions.iter().all(|p| (*p - rect.x) * sens <= 1e-6));
    }
}

#[test]
fn la_sortie_rejoint_le_bord_et_est_l_inverse_de_l_entree_en_position() {
    assert_eq!(slide_x(RECT, Edge::Left, false, 0), RECT.x);
    assert_eq!(slide_x(RECT, Edge::Left, false, 300), offscreen_x(RECT, Edge::Left));
    let milieu = slide_x(RECT, Edge::Left, false, 150);
    assert!(milieu < RECT.x && milieu > offscreen_x(RECT, Edge::Left));
}

#[test]
fn un_calque_masque_ne_produit_rien() {
    let t0 = Instant::now();
    let mut layer = ChatLayer::new();
    let f = layer.frame(t0);
    assert!(!f.visible && !f.moving);
    layer.set(false, RECT, t0);
    let f = layer.frame(t0 + Duration::from_secs(5));
    assert!(!f.visible && !f.moving);
}

#[test]
fn l_affichage_glisse_puis_se_pose_et_le_masquage_ressort_puis_disparait() {
    let t0 = Instant::now();
    let mut layer = ChatLayer::new();
    layer.set(true, RECT, t0);
    let f0 = layer.frame(t0);
    assert!(f0.visible && f0.moving);
    assert_eq!(f0.rect.x, -RECT.w);
    assert_eq!((f0.rect.y, f0.rect.w, f0.rect.h), (RECT.y, RECT.w, RECT.h));
    let mut dernier = f0.rect.x;
    for ms in (20..=300).step_by(20) {
        let f = layer.frame(t0 + Duration::from_millis(ms));
        assert!(f.rect.x >= dernier - 1e-6, "recul à {ms} ms");
        dernier = f.rect.x;
        assert!(f.visible);
    }
    let pose = layer.frame(t0 + Duration::from_millis(301));
    assert!(pose.visible && !pose.moving);
    assert_eq!(pose.rect, RECT);
    // Masquage : ressort puis invisible.
    let t1 = t0 + Duration::from_secs(10);
    layer.set(false, RECT, t1);
    let mid = layer.frame(t1 + Duration::from_millis(100));
    assert!(mid.visible && mid.moving && mid.rect.x < RECT.x);
    let fin = layer.frame(t1 + Duration::from_millis(301));
    assert!(!fin.visible && !fin.moving);
}

#[test]
fn changer_de_geometrie_pendant_l_affichage_ne_fait_pas_glisser() {
    let t0 = Instant::now();
    let mut layer = ChatLayer::new();
    layer.set(true, RECT, t0);
    let _ = layer.frame(t0 + Duration::from_millis(400));
    let nouveau = Transform { x: 0.10, y: 0.30, w: 0.30, h: 0.50 };
    layer.set(true, nouveau, t0 + Duration::from_millis(500));
    let f = layer.frame(t0 + Duration::from_millis(500));
    assert_eq!(f.rect, nouveau);
    assert!(!f.moving);
}

#[test]
fn inverser_en_cours_de_route_repart_de_la_position_courante_sans_saut() {
    let t0 = Instant::now();
    let mut layer = ChatLayer::new();
    layer.set(true, RECT, t0);
    let avant = layer.frame(t0 + Duration::from_millis(100)).rect.x;
    layer.set(false, RECT, t0 + Duration::from_millis(100));
    let apres = layer.frame(t0 + Duration::from_millis(100)).rect.x;
    assert!((avant - apres).abs() < 1e-5, "saut de {avant} à {apres}");
    let plus_tard = layer.frame(t0 + Duration::from_millis(250)).rect.x;
    assert!(plus_tard < apres);
    assert!(!layer.frame(t0 + Duration::from_millis(500)).visible);
}

#[test]
fn des_valeurs_absurdes_ne_font_pas_de_panique() {
    let t0 = Instant::now();
    let mut layer = ChatLayer::new();
    for r in [Transform { x: f32::NAN, y: 0.0, w: f32::INFINITY, h: -1.0 }, Transform { x: 9.0, y: 9.0, w: 9.0, h: 9.0 }] {
        layer.set(true, r, t0);
        let f = layer.frame(t0 + Duration::from_millis(10));
        assert!(f.rect.x.is_finite() && f.rect.w.is_finite());
    }
    // Une horloge qui recule ne casse rien.
    layer.set(false, RECT, t0 + Duration::from_secs(1));
    let _ = layer.frame(t0);
}

#[test]
fn le_moteur_factice_enregistre_les_positions_successives_et_les_images() {
    use studio_engine::{FakeEngine, StreamEngine};
    let mut e = FakeEngine::new();
    let record = e.chat_handle();
    e.set_chat_layer(true, RECT);
    let t0 = Instant::now();
    // Aucun glissement avant l'affichage : une image à la fois, jusqu'à la pose.
    let mut moving = true;
    let mut n = 0;
    while moving && n < 100 {
        moving = e.tick_chat(t0 + Duration::from_millis(n * 20 + 5000));
        n += 1;
    }
    let r = record.lock().unwrap();
    assert_eq!(r.layer_calls, vec![(true, RECT)]);
    assert!(!r.frames.is_empty());
    assert!(r.frames.last().is_some_and(|f| f.visible && !f.moving && f.rect == RECT));
    drop(r);
    e.set_chat_image("cache/tchat-a.png".into(), 499, 475);
    assert_eq!(record.lock().unwrap().images, vec![(std::path::PathBuf::from("cache/tchat-a.png"), 499, 475)]);
}
