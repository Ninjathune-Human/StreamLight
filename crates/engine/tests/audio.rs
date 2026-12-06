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
