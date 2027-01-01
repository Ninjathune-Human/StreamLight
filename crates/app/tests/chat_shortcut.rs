//! Touche Stream Deck du tchat (cahier 2026-12-15, ajout de 06:39) : adresse `streamlight://tchat`, fichier
//! `Tchat.url` et icône de bulle. Dossier temporaire, sans Tauri ni Windows.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_app::shortcuts::{chat_pictogram_ico, chat_url, chat_url_file_content, chat_url_in_args, parse_chat_url, parse_scene_url, scene_url_in_args, Shortcuts};
use studio_core::scene::Scene;

static N: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("streamlight-tchat-url-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn scene(id: &str, name: &str) -> Scene {
    Scene { id: id.into(), name: name.into(), items: vec![], transition: None, shortcut: None, game_muted: false }
}

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn l_adresse_du_tchat_est_streamlight_tchat() {
    assert_eq!(chat_url(), "streamlight://tchat");
}

#[test]
fn seule_l_adresse_tchat_est_reconnue_casse_du_schema_et_barre_finale_toleres() {
    for ok in ["streamlight://tchat", "STREAMLIGHT://tchat", "StreamLight://tchat/", "  streamlight://tchat  "] {
        assert!(parse_chat_url(ok), "{ok}");
    }
    for bad in [
        "", "tchat", "streamlight:tchat", "streamlight://", "streamlight://Tchat", "streamlight://tchats", "streamlight://tchat/x",
        "streamlight://tchat//", "streamlight://tchat?a=1", "streamlight://tchat#x", "streamlight://scene/tchat", "http://tchat",
        "streamlight://autre", "streamlight://scene/jeu",
    ] {
        assert!(!parse_chat_url(bad), "{bad}");
    }
}

#[test]
fn les_deux_sortes_d_adresses_ne_se_confondent_pas() {
    assert_eq!(parse_scene_url("streamlight://tchat"), None);
    assert!(!parse_chat_url("streamlight://scene/pause"));
    let a = args(&["x.exe", "streamlight://scene/pause"]);
    assert!(!chat_url_in_args(&a));
    assert_eq!(scene_url_in_args(&a).as_deref(), Some("pause"));
    let b = args(&["x.exe", "streamlight://tchat"]);
    assert!(chat_url_in_args(&b));
    assert_eq!(scene_url_in_args(&b), None);
    assert!(!chat_url_in_args(&args(&["C:\\Program Files\\StreamLight\\obs-leger.exe"])));
}

#[test]
fn le_fichier_url_du_tchat_a_l_adresse_et_l_icone() {
    let icon = PathBuf::from("C:\\x\\.icones\\tchat.ico");
    let t = chat_url_file_content(&icon);
    assert!(t.starts_with("[InternetShortcut]\r\n"));
    assert!(t.contains("URL=streamlight://tchat\r\n"));
    assert!(t.contains("IconIndex=0\r\n"));
    assert!(t.contains(&format!("IconFile={}\r\n", icon.display())));
}

#[test]
fn le_pictogramme_de_bulle_est_un_ico_de_256_pixels_distinct_de_celui_des_scenes() {
    let ico = chat_pictogram_ico();
    assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
    assert_eq!((ico[6], ico[7]), (0, 0), "256 x 256");
    let size = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
    assert_eq!(ico.len(), 22 + size);
    assert_eq!(size, 40 + 256 * 256 * 4 + 256 * 32);
    assert_ne!(ico, studio_app::shortcuts::pictogram_ico());
    let dib = &ico[22..];
    let px = |x: usize, y: usize| &dib[40 + ((255 - y) * 256 + x) * 4..][..4];
    assert_eq!(px(128, 110)[3], 255);
    assert_ne!(px(128, 110), px(2, 2), "la bulle se distingue du fond");
}

#[test]
fn le_raccourci_du_tchat_est_ecrit_avec_son_icone_et_ne_change_pas_au_second_appel() {
    let dir = temp_dir();
    let s = Shortcuts::new(dir.clone());
    let path = s.chat_shortcut().unwrap();
    assert_eq!(path, dir.join("Tchat.url"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("URL=streamlight://tchat\r\n"));
    let icon = dir.join(".icones").join("tchat.ico");
    assert!(icon.is_file(), "icône de bulle par défaut");
    assert_eq!(fs::read(&icon).unwrap(), chat_pictogram_ico());
    assert!(text.contains(&format!("IconFile={}", icon.display())));
    assert_eq!(s.chat_shortcut().unwrap(), path);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn l_icone_fournie_remplace_la_bulle_et_un_png_illisible_est_refuse() {
    let dir = temp_dir();
    let s = Shortcuts::new(dir.clone());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&256u32.to_be_bytes());
    png.extend_from_slice(&256u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    s.set_chat_icon_png(&png).unwrap();
    s.chat_shortcut().unwrap();
    assert_eq!(&fs::read(dir.join(".icones").join("tchat.ico")).unwrap()[22..], png.as_slice(), "la bulle fournie, enveloppée telle quelle");
    assert!(s.set_chat_icon_png(b"pas un png").is_err());
}

#[test]
fn la_synchronisation_des_scenes_garde_le_raccourci_du_tchat_et_son_icone() {
    let dir = temp_dir();
    let s = Shortcuts::new(dir.clone());
    s.chat_shortcut().unwrap();
    s.sync(&[scene("jeu", "Jeu")]).unwrap();
    s.sync(&[]).unwrap();
    assert!(dir.join("Tchat.url").is_file());
    assert!(dir.join(".icones").join("tchat.ico").is_file());
}

#[test]
fn une_scene_nommee_tchat_ne_prend_pas_le_fichier_du_tchat() {
    let dir = temp_dir();
    let s = Shortcuts::new(dir.clone());
    s.chat_shortcut().unwrap();
    let paths = s.sync(&[scene("t1", "Tchat")]).unwrap();
    assert_eq!(paths["t1"], dir.join("Tchat (2).url"));
    assert!(fs::read_to_string(dir.join("Tchat.url")).unwrap().contains("URL=streamlight://tchat"));
    // Dans l'autre ordre : la scène a déjà Tchat.url (à elle), le raccourci du tchat prend un autre nom sans l'écraser.
    let dir = temp_dir();
    let s = Shortcuts::new(dir.clone());
    let paths = s.sync(&[scene("t1", "Tchat")]).unwrap();
    assert_eq!(paths["t1"], dir.join("Tchat.url"));
    let chat = s.chat_shortcut().unwrap();
    assert_ne!(chat, dir.join("Tchat.url"));
    assert!(fs::read_to_string(chat).unwrap().contains("URL=streamlight://tchat"));
    assert!(fs::read_to_string(dir.join("Tchat.url")).unwrap().contains("URL=streamlight://scene/t1"));
}
