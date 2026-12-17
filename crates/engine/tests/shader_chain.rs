//! Enchaînement du thème Faisceau et style des transitions de scène, côté moteur : le faux moteur garde ce que
//! l'application lui donne ; les réglages de la source native portent l'enchaînement.

use studio_core::shader::Chain;
use studio_engine::shader_state::LOOP_SECONDS;
use studio_engine::{FakeEngine, StreamEngine};

#[test]
fn le_moteur_garde_l_enchainement_choisi_et_rubans_par_defaut() {
    let mut e = FakeEngine::new();
    assert_eq!(e.theme_chain(), Chain::Rubans);
    e.set_theme_chain(Chain::Lumiere);
    assert_eq!(e.theme_chain(), Chain::Lumiere);
    e.set_theme_chain(Chain::Sable);
    assert_eq!(e.theme_chain(), Chain::Sable);
}

#[test]
fn la_transition_shader_recoit_son_style() {
    let mut e = FakeEngine::new();
    let styles = e.shader_styles_handle();
    assert!(e.play_shader_transition_style("faisceau", "rubans", 1600));
    assert!(e.play_shader_transition_style("faisceau", "sable", 1600));
    assert_eq!(styles.lock().unwrap().as_slice(), ["rubans", "sable"]);
    // Le journal des volets garde la valeur réservée `shader:<effet>`, comme pour la transition Faisceau.
    let plays = e.transition_plays_handle();
    assert_eq!(plays.lock().unwrap().len(), 2);
}

#[test]
fn la_boucle_de_la_phase_reste_un_multiple_de_trente_secondes() {
    assert_eq!(LOOP_SECONDS % 30.0, 0.0, "chaque scène du thème boucle sur 30 s");
}
