//! La transition « Glissement » est intégrée au code : pas de dossier, reconnue par son champ `video` réservé.

use studio_core::transition::{builtin_slide, with_builtin, TransitionDef, SLIDE_ID};

#[test]
fn la_transition_integree_a_un_nom_et_pas_de_fichier() {
    let t = builtin_slide();
    assert_eq!((t.id.as_str(), t.name.as_str()), (SLIDE_ID, "Glissement"));
    assert_eq!(SLIDE_ID, "glissement");
    assert!(t.is_slide());
    assert_eq!(t.shader(), None);
    assert!(t.poster.is_none());
    assert!(t.cut_ms > 0 && t.cut_ms < t.duration_ms);
}

#[test]
fn une_transition_video_n_est_pas_un_glissement() {
    let t = TransitionDef { id: "tuiles".into(), name: "Tuiles".into(), duration_ms: 1000, cut_ms: 500, video: "x/transition.webm".into(), poster: None };
    assert!(!t.is_slide());
}

#[test]
fn le_catalogue_gagne_le_glissement_une_seule_fois() {
    let v = with_builtin(Vec::new());
    assert_eq!(v.len(), 1);
    let v = with_builtin(v);
    assert_eq!(v.iter().filter(|t| t.id == SLIDE_ID).count(), 1);
}
