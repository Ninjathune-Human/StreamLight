//! Entrées du shader du thème Faisceau : fonctions pures du temps.

use std::time::{Duration, SystemTime};
use studio_core::shader::{countdown_inputs, transition_progress, ShaderInputs, FINAL_SECONDS, SWEEP_MS};

fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000)
}
fn at(start: SystemTime, secs: f64) -> SystemTime {
    start + Duration::from_secs_f64(secs)
}
const D: Duration = Duration::from_secs(60);

#[test]
fn sans_depart_rien_ne_change() {
    assert_eq!(countdown_inputs(D, None, t0()), ShaderInputs::NEUTRAL);
    assert_eq!(ShaderInputs::NEUTRAL.sweep, -1.0);
}

#[test]
fn avant_les_dix_dernieres_secondes_rien_ne_change() {
    let s = t0();
    assert_eq!(countdown_inputs(D, Some(s), at(s, 0.0)), ShaderInputs::NEUTRAL);
    assert_eq!(countdown_inputs(D, Some(s), at(s, 49.9)), ShaderInputs::NEUTRAL);
    // Horloge avant le départ : comme le compte à rebours, on reste à la durée entière.
    assert_eq!(countdown_inputs(D, Some(at(s, 5.0)), s), ShaderInputs::NEUTRAL);
}

#[test]
fn a_dix_secondes_la_vitesse_vaut_un_et_a_zero_trois() {
    let s = t0();
    let a = countdown_inputs(D, Some(s), at(s, 50.0));
    assert!(a.phase_offset.abs() < 1e-6 && a.tighten.abs() < 1e-6, "{a:?}");
    // Vitesse = dérivée de (temps + décalage de phase) : mesurée par différence finie.
    let speed = |secs: f64| {
        let h = 0.001;
        let p0 = secs + f64::from(countdown_inputs(D, Some(s), at(s, secs)).phase_offset);
        let p1 = secs + h + f64::from(countdown_inputs(D, Some(s), at(s, secs + h)).phase_offset);
        (p1 - p0) / h
    };
    assert!((speed(50.01) - 1.0).abs() < 0.01, "{}", speed(50.01));
    assert!((speed(55.0) - 2.0).abs() < 0.01, "{}", speed(55.0));
    assert!((speed(59.99) - 3.0).abs() < 0.01, "{}", speed(59.99));
    let z = countdown_inputs(D, Some(s), at(s, 60.0));
    assert!((z.tighten - 1.0).abs() < 1e-6, "resserrement maximal à zéro : {z:?}");
}

#[test]
fn le_resserrement_est_progressif_et_continu() {
    let s = t0();
    let mut prev = 0.0f32;
    for i in 0..=100 {
        let secs = 50.0 + f64::from(i) * 0.1;
        let v = countdown_inputs(D, Some(s), at(s, secs));
        assert!(v.tighten >= prev - 1e-6 && v.tighten <= 1.0 + 1e-6, "{secs} : {v:?}");
        assert!(v.tighten - prev < 0.02, "saut à {secs}");
        prev = v.tighten;
    }
}

#[test]
fn le_balayage_part_a_zero_une_seule_fois() {
    let s = t0();
    assert_eq!(countdown_inputs(D, Some(s), at(s, 59.99)).sweep, -1.0);
    let z = countdown_inputs(D, Some(s), at(s, 60.0));
    assert!(z.sweep.abs() < 1e-6, "{z:?}");
    let mid = countdown_inputs(D, Some(s), at(s, 60.0 + f64::from(SWEEP_MS) / 2000.0));
    assert!((mid.sweep - 0.5).abs() < 1e-3, "{mid:?}");
    // Après la durée du balayage : plus de balayage, ni dix secondes plus tard, ni une heure plus tard.
    for extra in [f64::from(SWEEP_MS) / 1000.0 + 0.001, 5.0, 3600.0] {
        let v = countdown_inputs(D, Some(s), at(s, 60.0 + extra));
        assert_eq!(v.sweep, -1.0, "{extra}");
        assert!(v.tighten.abs() < 1e-6, "le resserrement est relâché : {v:?}");
    }
    // Le décalage de phase ne revient pas en arrière après zéro (le ruban ne saute pas).
    let after = countdown_inputs(D, Some(s), at(s, 120.0));
    let z = countdown_inputs(D, Some(s), at(s, 60.0));
    assert_eq!(after.phase_offset, z.phase_offset);
    assert!((z.phase_offset - 10.0).abs() < 1e-4, "{z:?}");
}

#[test]
fn le_resserrement_se_relache_pendant_le_balayage() {
    let s = t0();
    let a = countdown_inputs(D, Some(s), at(s, 60.2)).tighten;
    let b = countdown_inputs(D, Some(s), at(s, 60.8)).tighten;
    assert!(a < 1.0 && b < a && b > 0.0, "{a} {b}");
}

#[test]
fn une_duree_courte_ne_depasse_pas_dix_secondes() {
    let s = t0();
    // Compte de 4 s : les dix dernières secondes commencent au départ.
    let v = countdown_inputs(Duration::from_secs(4), Some(s), at(s, 0.0));
    assert!((v.tighten - 0.6).abs() < 1e-6, "{v:?}");
    assert_eq!(FINAL_SECONDS, 10.0);
    let v2 = countdown_inputs(Duration::from_secs(4), Some(s), at(s, 2.0));
    assert!(v2.tighten > 0.0 && v2.tighten < 1.0, "{v2:?}");
}

#[test]
fn progression_de_transition() {
    assert_eq!(transition_progress(Duration::ZERO, 1200), Some(0.0));
    let half = transition_progress(Duration::from_millis(600), 1200).unwrap();
    assert!((half - 0.5).abs() < 1e-6);
    let cut = transition_progress(Duration::from_millis(570), 1200).unwrap();
    assert!((cut - 0.475).abs() < 1e-6);
    assert_eq!(transition_progress(Duration::from_millis(1200), 1200), None);
    assert_eq!(transition_progress(Duration::from_secs(9), 1200), None);
    assert_eq!(transition_progress(Duration::ZERO, 0), None);
}
