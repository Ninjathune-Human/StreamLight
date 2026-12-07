//! Détection du jeu par la charge du direct : fonction pure signaux -> mode, avec hystérésis.

use std::time::{Duration, Instant};

use studio_app::chat_load::{GameDetector, LoadSampler, Signals, CALM_BEFORE_ANIMATED, TARGET_FPS};
use studio_app::chat_overlay::ChatMode;

fn calm() -> Signals {
    Signals { streaming: true, output_fps: Some(60.0), dropped_delta: 0 }
}

fn strained_fps() -> Signals {
    Signals { streaming: true, output_fps: Some(40.0), dropped_delta: 0 }
}

#[test]
fn le_mode_est_anime_au_depart_et_hors_direct() {
    let mut d = GameDetector::new();
    let t = Instant::now();
    assert_eq!(d.mode(), ChatMode::Animated);
    assert_eq!(d.update(&Signals { streaming: false, output_fps: None, dropped_delta: 0 }, t), ChatMode::Animated);
    assert_eq!(d.update(&calm(), t + Duration::from_secs(2)), ChatMode::Animated);
}

#[test]
fn une_cadence_trop_basse_ou_des_images_perdues_passent_aussitot_en_econome() {
    let t = Instant::now();
    let mut d = GameDetector::new();
    assert_eq!(d.update(&strained_fps(), t), ChatMode::Economy, "immédiat, sans délai");
    let mut d = GameDetector::new();
    assert_eq!(d.update(&Signals { streaming: true, output_fps: Some(60.0), dropped_delta: 3 }, t), ChatMode::Economy);
    // Juste au-dessus du seuil (90 % de la cadence cible) : toujours calme.
    let mut d = GameDetector::new();
    let ok = Signals { streaming: true, output_fps: Some(TARGET_FPS * 0.91), dropped_delta: 0 };
    assert_eq!(d.update(&ok, t), ChatMode::Animated);
    let mut d = GameDetector::new();
    let bad = Signals { streaming: true, output_fps: Some(TARGET_FPS * 0.89), dropped_delta: 0 };
    assert_eq!(d.update(&bad, t), ChatMode::Economy);
    // Cadence inconnue : pas de conclusion hâtive.
    let mut d = GameDetector::new();
    assert_eq!(d.update(&Signals { streaming: true, output_fps: None, dropped_delta: 0 }, t), ChatMode::Animated);
}

#[test]
fn le_retour_a_l_anime_attend_dix_secondes_de_calme_sans_rechute() {
    assert_eq!(CALM_BEFORE_ANIMATED, Duration::from_secs(10));
    let t = Instant::now();
    let mut d = GameDetector::new();
    d.update(&strained_fps(), t);
    assert_eq!(d.update(&calm(), t + Duration::from_secs(2)), ChatMode::Economy);
    assert_eq!(d.update(&calm(), t + Duration::from_secs(8)), ChatMode::Economy);
    assert_eq!(d.update(&calm(), t + Duration::from_millis(11_900)), ChatMode::Economy, "10 s pas encore écoulées depuis le début du calme");
    assert_eq!(d.update(&calm(), t + Duration::from_secs(12)), ChatMode::Animated);
    // Une rechute pendant l'attente remet le compteur à zéro.
    let mut d = GameDetector::new();
    d.update(&strained_fps(), t);
    d.update(&calm(), t + Duration::from_secs(2));
    d.update(&strained_fps(), t + Duration::from_secs(8));
    assert_eq!(d.update(&calm(), t + Duration::from_secs(10)), ChatMode::Economy);
    assert_eq!(d.update(&calm(), t + Duration::from_secs(19)), ChatMode::Economy);
    assert_eq!(d.update(&calm(), t + Duration::from_secs(20)), ChatMode::Animated);
}

#[test]
fn arreter_le_direct_en_econome_compte_comme_du_calme() {
    let t = Instant::now();
    let mut d = GameDetector::new();
    d.update(&strained_fps(), t);
    let off = Signals { streaming: false, output_fps: None, dropped_delta: 0 };
    assert_eq!(d.update(&off, t + Duration::from_secs(2)), ChatMode::Economy);
    assert_eq!(d.update(&off, t + Duration::from_secs(12)), ChatMode::Animated);
}

#[test]
fn l_echantillonneur_calcule_la_cadence_et_les_images_perdues_entre_deux_mesures() {
    let t = Instant::now();
    let mut s = LoadSampler::new();
    // Hors direct : pas de signal.
    assert_eq!(s.sample(t, None), Signals { streaming: false, output_fps: None, dropped_delta: 0 });
    // Première mesure en direct : rien à comparer encore.
    let first = s.sample(t + Duration::from_secs(1), Some((1000, 0)));
    assert_eq!(first, Signals { streaming: true, output_fps: None, dropped_delta: 0 });
    let second = s.sample(t + Duration::from_secs(3), Some((1000 + 120, 5)));
    assert!(second.streaming);
    assert!((second.output_fps.unwrap() - 60.0).abs() < 1e-9);
    assert_eq!(second.dropped_delta, 5);
    // Un compteur qui recule (nouveau direct) repart de zéro sans conclure.
    let reset = s.sample(t + Duration::from_secs(5), Some((10, 0)));
    assert_eq!(reset.output_fps, None);
    // Un intervalle trop court (moins d'une demi-seconde) ne donne pas de cadence.
    let short = s.sample(t + Duration::from_millis(5_100), Some((20, 0)));
    assert_eq!(short.output_fps, None);
    // Arrêt du direct : on oublie la mesure précédente.
    s.sample(t + Duration::from_secs(7), None);
    assert_eq!(s.sample(t + Duration::from_secs(9), Some((5000, 0))).output_fps, None);
}
