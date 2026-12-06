use studio_engine::diag::{redact, register_secret, utc_stamp, LogFile};
use studio_engine::select::{is_virtual_camera, pick_monitor, pick_webcam, Device};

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

use studio_engine::preview::{encode_bgra_jpeg, PreviewBudget};

#[test]
fn le_budget_coupe_apres_trois_appels_lents_de_suite() {
    let mut b = PreviewBudget::new();
    assert!(!b.record(10.0));
    assert!(!b.record(50.0));
    assert!(!b.record(50.0));
    assert!(b.record(50.0), "troisieme appel lent d'affilee");
}

#[test]
fn un_appel_lent_isole_ne_coupe_pas_et_la_moyenne_haute_coupe() {
    let mut b = PreviewBudget::new();
    for _ in 0..7 {
        assert!(!b.record(5.0));
    }
    assert!(!b.record(60.0), "un seul appel lent");
    assert!(!b.record(5.0));
    let mut b = PreviewBudget::new();
    let mut tripped = false;
    for _ in 0..8 {
        tripped = b.record(30.0);
    }
    assert!(tripped, "moyenne de 30 ms sur huit appels");
    b.reset();
    assert!(!b.record(30.0));
}

#[test]
fn encodage_jpeg_valide_et_refus_des_tailles_incoherentes() {
    let px: Vec<u8> = (0..64 * 36).flat_map(|i| [(i % 256) as u8, 90, 200, 255]).collect();
    let jpeg = encode_bgra_jpeg(&px, 64, 36, 60).expect("jpeg");
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "debut JPEG");
    assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9], "fin JPEG");
    assert!(encode_bgra_jpeg(&px, 0, 36, 60).is_none());
    assert!(encode_bgra_jpeg(&px, 65, 36, 60).is_none(), "tampon trop court");
    assert!(encode_bgra_jpeg(&px, 70_000, 1, 60).is_none(), "trop large pour JPEG");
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
fn miroir_retourne_chaque_ligne_pixel_par_pixel_sans_toucher_aux_canaux() {
    use studio_engine::preview::mirror_bgra_horizontal;
    // 3 x 2 pixels BGRA : chaque pixel porte son numéro dans les 4 octets.
    let mut img: Vec<u8> = (0u8..6).flat_map(|p| [p, p, p, 255]).collect();
    mirror_bgra_horizontal(&mut img, 3, 2);
    let px: Vec<u8> = img.chunks_exact(4).map(|p| p[0]).collect();
    assert_eq!(px, vec![2, 1, 0, 5, 4, 3]);
    assert!(img.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
    // Deux retournements redonnent l'image ; un tampon trop court est laissé tel quel.
    mirror_bgra_horizontal(&mut img, 3, 2);
    assert_eq!(img.chunks_exact(4).map(|p| p[0]).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4, 5]);
    let mut short = vec![1u8, 2, 3, 4, 5, 6, 7, 8];
    mirror_bgra_horizontal(&mut short, 4, 4);
    assert_eq!(short, vec![1, 2, 3, 4, 5, 6, 7, 8]);
}
