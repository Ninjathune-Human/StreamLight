//! Taille du texte du tchat à l'antenne : bornes, pas et valeur par défaut (cahier 2026-12-15).

use studio_core::chat::{clamp_text_scale, TEXT_SCALE_DEFAULT, TEXT_SCALE_MAX, TEXT_SCALE_MIN, TEXT_SCALE_STEP};

#[test]
fn bornes_pas_et_defaut_du_cahier() {
    assert_eq!((TEXT_SCALE_MIN, TEXT_SCALE_MAX, TEXT_SCALE_STEP, TEXT_SCALE_DEFAULT), (75, 200, 5, 100));
}

#[test]
fn une_valeur_est_bornee_et_ramenee_au_pas_de_5() {
    assert_eq!(clamp_text_scale(100.0), Some(100));
    assert_eq!(clamp_text_scale(75.0), Some(75));
    assert_eq!(clamp_text_scale(200.0), Some(200));
    assert_eq!(clamp_text_scale(10.0), Some(75));
    assert_eq!(clamp_text_scale(-40.0), Some(75));
    assert_eq!(clamp_text_scale(900.0), Some(200));
    assert_eq!(clamp_text_scale(f64::INFINITY), Some(200));
    assert_eq!(clamp_text_scale(f64::NEG_INFINITY), Some(75));
    assert_eq!(clamp_text_scale(102.0), Some(100));
    assert_eq!(clamp_text_scale(103.0), Some(105));
    assert_eq!(clamp_text_scale(77.4), Some(75));
    assert_eq!(clamp_text_scale(197.6), Some(200));
}

#[test]
fn tous_les_pas_permis_sont_stables() {
    let mut v = TEXT_SCALE_MIN;
    while v <= TEXT_SCALE_MAX {
        assert_eq!(clamp_text_scale(f64::from(v)), Some(v));
        v += TEXT_SCALE_STEP;
    }
}

#[test]
fn une_valeur_qui_n_est_pas_un_nombre_est_refusee() {
    assert_eq!(clamp_text_scale(f64::NAN), None);
}
