use studio_engine::diag::{redact, register_secret, utc_stamp, LogFile};
use studio_engine::select::{is_virtual_camera, pick_monitor, pick_monitor_preferred, pick_webcam, screens, Device};

fn dev(name: &str, id: &str) -> Device {
    Device { name: name.into(), id: id.into(), disabled: false }
}

#[test]
fn la_cle_enregistree_et_les_jetons_live_sont_masques() {
    register_secret("secretdiffusion42");
    let s = redact("rtmp://x/app/secretdiffusion42 puis live_123456_AbCdEf&x=1 fin");
    assert!(!s.contains("secretdiffusion42"), "{s}");
    assert!(!s.contains("AbCdEf"), "{s}");
    assert!(s.contains("live_***&x=1 fin"), "{s}");
    assert_eq!(redact("rien a masquer"), "rien a masquer");
}

#[test]
fn les_valeurs_trop_courtes_ne_sont_pas_des_secrets() {
    register_secret("ab");
    assert_eq!(redact("abab"), "abab");
}

#[test]
fn le_journal_tourne_sans_depasser_la_taille() {
    let dir = std::env::temp_dir().join(format!("obs-leger-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.log");
    let mut f = LogFile::open(&path, 100).unwrap();
    for i in 0..30 {
        f.write_line(&format!("ligne numero {i}")).unwrap();
    }
    let current = std::fs::metadata(&path).unwrap().len();
    assert!(current <= 100, "{current}");
    assert!(dir.join("t.log.1").exists());
    assert!(std::fs::read_to_string(&path).unwrap().contains("ligne numero 29"));
}

#[test]
fn horodatage_utc() {
    assert_eq!(utc_stamp(std::time::UNIX_EPOCH), "1970-01-01 00:00:00Z");
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_704_164_645);
    assert_eq!(utc_stamp(t), "2024-01-02 03:04:05Z");
}

#[test]
fn la_webcam_physique_passe_avant_la_camera_virtuelle() {
    let list = [dev("Facecam corrigée", "v:1"), dev("OBS Virtual Camera", "o:2"), dev("Logitech C920", "l:3"), dev("Elgato Facecam", "e:4")];
    assert_eq!(pick_webcam(&list), Some(3));
    let sans_elgato = [dev("Facecam corrigée", "v:1"), dev("Logitech C920", "l:3")];
    assert_eq!(pick_webcam(&sans_elgato), Some(1));
}

#[test]
fn camera_virtuelle_en_dernier_recours_et_rien_si_vide() {
    assert_eq!(pick_webcam(&[dev("OBS Virtual Camera", "o:2")]), Some(0));
    assert_eq!(pick_webcam(&[]), None);
    let mut off = dev("Logitech C920", "l:3");
    off.disabled = true;
    assert_eq!(pick_webcam(&[off, dev("Autre", "")]), None);
    assert!(is_virtual_camera("Facecam corrigée"));
    assert!(!is_virtual_camera("Elgato Facecam"));
}

#[test]
fn le_moniteur_principal_est_choisi() {
    let list = [dev("Ecran 2 : 1920x1080", "m2"), dev("Ecran 1 : 2560x1440 (Primary Monitor)", "m1")];
    assert_eq!(pick_monitor(&list), Some(1));
    assert_eq!(pick_monitor(&[dev("A", "a"), dev("B", "b")]), Some(0));
    assert_eq!(pick_monitor(&[]), None);
}

#[test]
fn l_ecran_choisi_prime_et_l_ecran_principal_le_remplace_s_il_est_absent() {
    let list = [dev("AW3423DW: 3440x1440 @ 0,0 (Primary Monitor)", "pc"), dev("LG TV: 3840x2160 @ 3440,0", "tv")];
    assert_eq!(pick_monitor_preferred(&list, Some("tv")), (Some(1), false));
    assert_eq!(pick_monitor_preferred(&list, None), (Some(0), false));
    assert_eq!(pick_monitor_preferred(&list[..1], Some("tv")), (Some(0), true));
    assert_eq!(pick_monitor_preferred(&[], Some("tv")), (None, true));
}

#[test]
fn les_ecrans_portent_le_nom_du_modele_et_les_doublons_un_numero() {
    let mut invite = dev("Select a display", "DUMMY");
    invite.disabled = true;
    let list = [
        invite,
        dev("LG TV: 3840x2160 @ 0,0 (Primary Monitor)", "a"),
        dev("DELL: 1920x1080 @ 1,0", "b"),
        dev("DELL: 1920x1080 @ 2,0", "c"),
        dev("[OBS: Unknown]: 800x600 @ 3,0", "d"),
        dev(": 800x600 @ -1920,0", "e"),
    ];
    let noms: Vec<(String, String)> = screens(&list).into_iter().map(|s| (s.id, s.name)).collect();
    let attendu = [("a", "LG TV"), ("b", "DELL 1"), ("c", "DELL 2"), ("d", "Écran 1"), ("e", "Écran 2")];
    assert_eq!(noms, attendu.map(|(i, n)| (i.to_string(), n.to_string())));
}

#[test]
fn le_journal_des_tailles_ne_suit_pas_chaque_pixel_et_garde_la_derniere() {
    use std::time::{Duration, Instant};
    use studio_engine::preview::SizeLog;
    let t0 = Instant::now();
    let mut log = SizeLog::default();
    assert_eq!(log.note(t0, 800, 600), Some((800, 600)), "la première taille est écrite");
    let mut written = 0;
    for i in 1..=600u32 {
        if log.note(t0 + Duration::from_millis(i as u64), 800 + i, 600).is_some() {
            written += 1;
        }
    }
    assert_eq!(written, 1, "600 tailles en 600 ms : une seule ligne de plus");
    assert_eq!(log.flush(), Some((1400, 600)), "la dernière taille n'est pas perdue");
    assert_eq!(log.flush(), None);
    assert!(log.note(t0 + Duration::from_secs(5), 1000, 700).is_some(), "après un repos on réécrit");
}

#[test]
fn miroir_echelle_negative_seulement_quand_il_est_actif() {
    use studio_engine::preview::item_scale;
    assert_eq!(item_scale(false), (1.0, 1.0));
    assert_eq!(item_scale(true), (-1.0, 1.0));
}

#[test]
fn fenetre_avatar_trouvee_par_son_titre() {
    use studio_engine::select::pick_avatar_window;
    let list = vec![
        dev("[explorer.exe]: Bureau", "Bureau:Progman:explorer.exe"),
        dev("[brave.exe]: StreamLight Avatar - Brave", "StreamLight Avatar - Brave:Chrome_WidgetWin_1:brave.exe"),
    ];
    assert_eq!(pick_avatar_window(&list), Some(1));
    // Casse indifférente, autre navigateur.
    assert_eq!(pick_avatar_window(&[dev("[msedge.exe]: streamlight avatar et 2 autres pages - Edge", "x")]), Some(0));
    // Page absente ou fenêtre sans valeur : rien.
    assert_eq!(pick_avatar_window(&list[..1]), None);
    assert_eq!(pick_avatar_window(&[dev("StreamLight Avatar", "")]), None);
    assert_eq!(pick_avatar_window(&[]), None);
}
