//! État partagé du shader : lu à chaque image par le rendu, écrit par le moteur, sans verrou.

use std::time::{Duration, Instant, SystemTime};
use studio_engine::shader_state::{ShaderState, LOOP_SECONDS};

fn wall(secs: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
}

#[test]
fn sans_compte_a_rebours_le_temps_seul_avance() {
    let s = ShaderState::new();
    let b = s.base();
    let f = s.frame(b + Duration::from_secs(5), wall(1000));
    assert!((f.phase - 5.0).abs() < 1e-4, "{f:?}");
    assert_eq!((f.tighten, f.sweep, f.progress), (0.0, -1.0, -1.0));
}

#[test]
fn la_phase_boucle_sur_deux_cent_quarante_secondes_sans_saut() {
    let s = ShaderState::new();
    let b = s.base();
    let a = s.frame(b + Duration::from_secs_f64(LOOP_SECONDS - 0.001), wall(0)).phase;
    let c = s.frame(b + Duration::from_secs_f64(LOOP_SECONDS + 0.001), wall(0)).phase;
    assert!(a > LOOP_SECONDS as f32 - 0.01 && c < 0.01, "{a} {c}");
    // 20, 24 et 16 s divisent la période : le raccord est invisible pour les trois écrans.
    for p in [20.0, 24.0, 16.0] {
        assert_eq!(LOOP_SECONDS % p, 0.0);
    }
}

#[test]
fn le_compte_a_rebours_agit_dans_les_dix_dernieres_secondes() {
    let s = ShaderState::new();
    let b = s.base();
    s.set_countdown(Some(Duration::from_secs(60)), Some(wall(1000)));
    let loin = s.frame(b + Duration::from_secs(1), wall(1010));
    assert_eq!((loin.tighten, loin.sweep), (0.0, -1.0));
    let pres = s.frame(b + Duration::from_secs(1), wall(1055));
    assert!((pres.tighten - 0.5).abs() < 1e-5, "{pres:?}");
    // Le cycle de dessin garde sa vitesse : le compte à rebours n'avance plus la phase (seuls `tighten` et `sweep` agissent).
    assert!((pres.phase - 1.0).abs() < 1e-4, "la phase n'est pas avancée : {pres:?}");
    let zero = s.frame(b + Duration::from_secs(1), wall(1060));
    assert!(zero.sweep.abs() < 1e-5, "{zero:?}");
}

#[test]
fn sans_depart_ou_sans_compte_rien_ne_change() {
    let s = ShaderState::new();
    let b = s.base();
    s.set_countdown(Some(Duration::from_secs(60)), None);
    let f = s.frame(b + Duration::from_secs(1), wall(1059));
    assert_eq!((f.tighten, f.sweep), (0.0, -1.0));
    s.set_countdown(Some(Duration::from_secs(60)), Some(wall(1000)));
    s.set_countdown(None, None);
    let f = s.frame(b + Duration::from_secs(1), wall(1059));
    assert_eq!((f.tighten, f.sweep), (0.0, -1.0));
}

#[test]
fn la_transition_avance_puis_s_efface() {
    let s = ShaderState::new();
    let b = s.base();
    assert_eq!(s.frame(b + Duration::from_secs(1), wall(0)).progress, -1.0);
    s.start_transition(b + Duration::from_secs(2), 1200);
    assert!(s.frame(b + Duration::from_secs(2), wall(0)).progress.abs() < 1e-6);
    let cut = s.frame(b + Duration::from_millis(2570), wall(0)).progress;
    assert!((cut - 0.475).abs() < 1e-4, "{cut}");
    assert_eq!(s.frame(b + Duration::from_millis(3200), wall(0)).progress, -1.0);
    assert_eq!(s.frame(b + Duration::from_secs(60), wall(0)).progress, -1.0);
}

#[test]
fn un_instant_anterieur_au_depart_ne_panique_pas() {
    let s = ShaderState::new();
    let b = s.base();
    s.start_transition(b + Duration::from_secs(10), 1200);
    assert_eq!(s.frame(b + Duration::from_secs(1), wall(0)).progress, 0.0);
    let _ = Instant::now();
}

// ---------------------------------------------------------------------------------------------
// Assemblage du texte de l'effet : le corps remplace le marqueur, sans aucune inclusion par fichier.

use std::path::PathBuf;
use studio_engine::shader_state::{assemble_effect, effect_text, load_effect_text, register_effect_text, CORPS_MARKER};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-shader-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn le_corps_remplace_le_marqueur_une_seule_fois() {
    let out = assemble_effect(&format!("avant\n{CORPS_MARKER}\napres\n"), "float f() { return 1.0; }").unwrap();
    assert_eq!(out, "avant\nfloat f() { return 1.0; }\napres\n");
    assert!(assemble_effect("sans marqueur", "x").is_err());
    assert!(assemble_effect(&format!("{CORPS_MARKER} {CORPS_MARKER}"), "x").is_err(), "deux marqueurs refusés");
    assert!(assemble_effect(CORPS_MARKER, "  \n").is_err(), "corps vide refusé");
}

#[test]
fn l_effet_se_charge_depuis_le_premier_dossier_qui_le_contient() {
    let a = tmp("a");
    let b = tmp("b");
    let dir = b.join("faisceau");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("faisceau.effect"), format!("E1\n{CORPS_MARKER}\nE2")).unwrap();
    std::fs::write(dir.join("corps.hlsli"), "CORPS").unwrap();
    let t = load_effect_text(&[a.clone(), b.clone()], "faisceau").unwrap();
    assert_eq!(t, "E1\nCORPS\nE2");
    assert!(load_effect_text(&[a], "faisceau").is_err(), "effet introuvable");
    assert!(load_effect_text(&[b.clone()], "../x").is_err(), "identifiant qui s'évade");
    std::fs::remove_file(dir.join("corps.hlsli")).unwrap();
    assert!(load_effect_text(&[b], "faisceau").is_err(), "corps manquant");
}

#[test]
fn les_textes_d_effet_sont_enregistres_pour_le_rendu() {
    assert!(effect_text("jamais-enregistre").is_none());
    register_effect_text("essai-registre", Ok("texte".to_string()));
    assert_eq!(effect_text("essai-registre"), Some(Ok("texte".to_string())));
    register_effect_text("essai-echec", Err("introuvable".to_string()));
    assert_eq!(effect_text("essai-echec"), Some(Err("introuvable".to_string())));
}

#[test]
fn l_effet_livre_s_assemble_depuis_le_depot() {
    let shaders = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shaders");
    let t = load_effect_text(&[shaders], "faisceau").unwrap();
    assert!(!t.contains(CORPS_MARKER), "le marqueur est remplacé");
    for besoin in ["technique Draw", "float4 fz_ecran(", "float4 fz_volet(", "uniform float progress;", "uniform float res_x;"] {
        assert!(t.contains(besoin), "{besoin}");
    }
}
