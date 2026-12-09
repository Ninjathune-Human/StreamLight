use studio_engine::audio::{level_from_db, pick_audio_device, selectable_names};
use studio_engine::select::Device;

fn d(name: &str, id: &str) -> Device {
    Device { name: name.to_string(), id: id.to_string(), disabled: false }
}

fn micros() -> Vec<Device> {
    vec![
        d("Par défaut", "default"),
        d("Microphone (Realtek Audio)", "{0.0.1}.{aaa}"),
        d("Microphone (NVIDIA Broadcast)", "{0.0.1}.{bbb}"),
    ]
}

#[test]
fn sans_choix_le_micro_reste_celui_par_defaut() {
    assert_eq!(pick_audio_device(&micros(), None), (None, false));
    assert_eq!(pick_audio_device(&micros(), Some("  ")), (None, false));
}

#[test]
fn nvidia_broadcast_et_les_peripheriques_virtuels_sont_choisissables() {
    assert_eq!(pick_audio_device(&micros(), Some("Microphone (NVIDIA Broadcast)")), (Some(2), false));
    let names = selectable_names(&micros());
    assert_eq!(names, vec!["Microphone (Realtek Audio)".to_string(), "Microphone (NVIDIA Broadcast)".to_string()]);
}

#[test]
fn un_micro_disparu_donne_un_repli_sur_le_defaut_et_un_signalement() {
    assert_eq!(pick_audio_device(&micros(), Some("Micro débranché")), (None, true));
    let mut m = micros();
    m[2].disabled = true;
    assert_eq!(pick_audio_device(&m, Some("Microphone (NVIDIA Broadcast)")), (None, true));
}

#[test]
fn les_niveaux_en_db_vont_de_0_a_1_sur_60_db() {
    assert_eq!(level_from_db(f32::NEG_INFINITY), 0.0);
    assert_eq!(level_from_db(f32::NAN), 0.0);
    assert_eq!(level_from_db(-60.0), 0.0);
    assert_eq!(level_from_db(0.0), 1.0);
    assert_eq!(level_from_db(6.0), 1.0);
    assert!((level_from_db(-30.0) - 0.5).abs() < 1e-6);
}

#[test]
fn le_diagnostic_du_vumetre_ecrit_une_seule_fois_les_premiers_niveaux() {
    use studio_engine::audio::{MeterDiag, MeterEvent};
    let mut m = MeterDiag::default();
    assert_eq!(m.observe(0, 1, -20.0), None, "source non ouverte : rien");
    m.opened(100);
    assert_eq!(m.observe(200, 2, f32::NEG_INFINITY), None, "silence pur : mesures reçues, pas de niveaux");
    assert_eq!(m.observe(300, 1, -24.5), Some(MeterEvent::FirstLevels { raw_peak: -24.5 }));
    assert_eq!(m.observe(400, 1, -10.0), None, "une seule ligne par source");
    assert_eq!(m.observe(5000, 0, f32::NEG_INFINITY), None, "des mesures sont déjà venues : pas d'alerte");
}

#[test]
fn le_diagnostic_du_vumetre_alerte_apres_3_s_sans_mesure_puis_se_tait() {
    use studio_engine::audio::{MeterDiag, MeterEvent};
    let mut m = MeterDiag::default();
    m.opened(1000);
    assert_eq!(m.observe(3999, 0, f32::NEG_INFINITY), None);
    assert_eq!(m.observe(4000, 0, f32::NEG_INFINITY), Some(MeterEvent::NoFrames));
    assert_eq!(m.observe(9000, 0, f32::NEG_INFINITY), None, "une seule alerte");
    // Rouverte (autre micro) : le suivi repart de zéro.
    m.opened(10_000);
    assert_eq!(m.observe(10_500, 1, -30.0), Some(MeterEvent::FirstLevels { raw_peak: -30.0 }));
}

#[test]
fn les_sorties_proposees_pour_le_vocal_excluent_la_sortie_par_defaut() {
    let sorties = vec![
        d("Par défaut", "default"),
        d("Haut-parleurs (JBL QUANTUM600 GAME)", "{0.0.0}.{game}"),
        d("Haut-parleurs (JBL QUANTUM600 CHAT)", "{0.0.0}.{chat}"),
    ];
    assert_eq!(
        selectable_names(&sorties),
        vec!["Haut-parleurs (JBL QUANTUM600 GAME)".to_string(), "Haut-parleurs (JBL QUANTUM600 CHAT)".to_string()]
    );
    assert_eq!(pick_audio_device(&sorties, Some("Haut-parleurs (JBL QUANTUM600 CHAT)")), (Some(2), false));
    // Casque éteint : la sortie choisie est signalée absente, jamais remplacée par la sortie par défaut.
    assert_eq!(pick_audio_device(&sorties[..2], Some("Haut-parleurs (JBL QUANTUM600 CHAT)")), (None, true));
}
