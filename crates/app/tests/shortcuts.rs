//! Raccourcis de scènes (glisser une scène vers le Stream Deck) : adresses, fichiers `.url`, icônes `.ico`
//! et synchronisation du dossier. Tout se passe dans un dossier temporaire, sans Tauri ni Windows.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_app::shortcuts::{
    ico_from_png, parse_scene_url, pictogram_ico, sanitize_file_name, scene_url, scene_url_in_args, url_file_content, Shortcuts,
};
use studio_core::scene::Scene;

static N: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let d = std::env::temp_dir().join(format!("streamlight-raccourcis-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn scene(id: &str, name: &str) -> Scene {
    Scene { id: id.into(), name: name.into(), items: vec![], transition: None, shortcut: None, game_muted: false }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn icons(dir: &Path) -> Vec<String> {
    names(&dir.join(".icones"))
}

/// Un PNG réduit à sa signature et à son en-tête IHDR : tout ce que lit `ico_from_png`.
fn png_header(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&w.to_be_bytes());
    v.extend_from_slice(&h.to_be_bytes());
    v.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    v
}

// ---------------------------------------------------------------------------------------------
// Adresses

#[test]
fn l_adresse_d_une_scene_est_streamlight_scene_id() {
    assert_eq!(scene_url("jeu-webcam"), "streamlight://scene/jeu-webcam");
}

#[test]
fn seule_une_adresse_scene_avec_identifiant_valide_est_reconnue() {
    for (url, id) in [
        ("streamlight://scene/jeu", Some("jeu")),
        ("STREAMLIGHT://scene/jeu", Some("jeu")),
        ("streamlight://scene/jeu/", Some("jeu")),
        ("  streamlight://scene/a1-b2  ", Some("a1-b2")),
        ("streamlight://scene/", None),
        ("streamlight://scene", None),
        ("streamlight://scene/Jeu", None),
        ("streamlight://scene/a/b", None),
        ("streamlight://scene/a?x=1", None),
        ("streamlight://scene/a#b", None),
        ("streamlight://scene/a%20b", None),
        ("streamlight://autre/jeu", None),
        ("streamlight:scene/jeu", None),
        ("https://scene/jeu", None),
        ("obs-leger.exe", None),
        ("", None),
    ] {
        assert_eq!(parse_scene_url(url).as_deref(), id, "{url}");
    }
}

#[test]
fn l_adresse_est_cherchee_dans_les_arguments_de_la_ligne_de_commande() {
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(scene_url_in_args(&args(&["C:\\x\\obs-leger.exe", "streamlight://scene/pause"])).as_deref(), Some("pause"));
    // Le relancement de l'installateur (`/R`) n'a aucun argument : ce n'est pas une demande de scène.
    assert_eq!(scene_url_in_args(&args(&["C:\\Program Files\\StreamLight\\obs-leger.exe"])), None);
    assert_eq!(scene_url_in_args(&args(&["obs-leger.exe", "/R", "--action", "scene:jeu"])), None);
    assert_eq!(scene_url_in_args(&args(&["obs-leger.exe", "streamlight://scene/A_B", "streamlight://scene/ok"])).as_deref(), Some("ok"));
}

// ---------------------------------------------------------------------------------------------
// Noms de fichiers

#[test]
fn les_noms_de_fichiers_sont_assainis() {
    for (name, want) in [
        ("Jeu", "Jeu"),
        ("Jeu + Webcam", "Jeu + Webcam"),
        ("Démarrage", "Démarrage"),
        ("a/b\\c:d*e?f\"g<h>i|j", "a_b_c_d_e_f_g_h_i_j"),
        ("  espaces  ", "espaces"),
        ("point.", "point"),
        ("fin. . ", "fin"),
        ("tab\tnom", "tab_nom"),
        ("CON", "CON_"),
        ("nul", "nul_"),
        ("Com1", "Com1_"),
        ("LPT9", "LPT9_"),
        ("con.txt", "con.txt_"),
        ("COM10", "COM10"),
        ("", "Scène"),
        ("...", "Scène"),
        ("???", "___"),
    ] {
        assert_eq!(sanitize_file_name(name), want, "{name:?}");
    }
    let long = sanitize_file_name(&"é".repeat(300));
    assert_eq!(long.chars().count(), 100);
}

// ---------------------------------------------------------------------------------------------
// Contenu du fichier .url et de l'icône

#[test]
fn le_fichier_url_a_l_adresse_et_l_icone() {
    let text = url_file_content("jeu", Path::new("C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\.icones\\jeu.ico"));
    assert_eq!(
        text,
        "[InternetShortcut]\r\nURL=streamlight://scene/jeu\r\nIconIndex=0\r\nIconFile=C:\\Users\\moi\\AppData\\Roaming\\obs-leger\\raccourcis\\.icones\\jeu.ico\r\n"
    );
}

#[test]
fn le_conteneur_ico_enveloppe_le_png_tel_quel() {
    let png = png_header(256, 256);
    let ico = ico_from_png(&png).expect("PNG 256");
    assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0], "ICONDIR : réservé, type 1, une image");
    assert_eq!((ico[6], ico[7]), (0, 0), "256 s'écrit 0");
    assert_eq!(&ico[10..12], &[1, 0], "plans");
    assert_eq!(&ico[12..14], &[32, 0], "32 bits");
    assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize, png.len());
    assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 22, "l'image suit l'en-tête de 22 octets");
    assert_eq!(&ico[22..], &png[..]);
    // Une taille plus petite s'écrit telle quelle.
    let small = ico_from_png(&png_header(64, 64)).unwrap();
    assert_eq!((small[6], small[7]), (64, 64));
}

#[test]
fn le_conteneur_ico_refuse_ce_qui_n_est_pas_un_png_utilisable() {
    assert!(ico_from_png(b"GIF89a").is_none());
    assert!(ico_from_png(&[]).is_none());
    assert!(ico_from_png(&png_header(257, 257)).is_none(), "plus grand que 256");
    assert!(ico_from_png(&png_header(0, 16)).is_none());
    let mut broken = png_header(256, 256);
    broken[12] = b'X';
    assert!(ico_from_png(&broken).is_none(), "IHDR absent");
}

#[test]
fn le_pictogramme_est_un_ico_de_256_pixels() {
    let ico = pictogram_ico();
    assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
    assert_eq!((ico[6], ico[7]), (0, 0), "256 x 256");
    let size = u32::from_le_bytes(ico[14..18].try_into().unwrap()) as usize;
    assert_eq!(ico.len(), 22 + size);
    // En-tête DIB : 40 octets, largeur 256, hauteur double (image + masque), 32 bits.
    let dib = &ico[22..];
    assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
    assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()), 256);
    assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()), 512);
    assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 32);
    assert_eq!(size, 40 + 256 * 256 * 4 + 256 * 32);
    // Le centre est dessiné (opaque), le coin est le fond opaque aussi : aucun octet alpha nul au centre.
    let px = |x: usize, y: usize| &dib[40 + ((255 - y) * 256 + x) * 4..][..4];
    assert_eq!(px(128, 128)[3], 255);
    assert_ne!(px(128, 128), px(2, 2), "le pictogramme se distingue du fond");
}

// ---------------------------------------------------------------------------------------------
// Synchronisation du dossier

#[test]
fn la_synchronisation_cree_un_raccourci_et_une_icone_par_scene() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    let list = vec![scene("jeu", "Jeu"), scene("pause", "Pause")];
    let paths = sc.sync(&list).unwrap();
    assert_eq!(names(&dir), ["Jeu.url", "Pause.url"]);
    assert_eq!(icons(&dir), ["jeu.ico", "pause.ico"]);
    assert_eq!(paths["jeu"], dir.join("Jeu.url"));
    let text = fs::read_to_string(dir.join("Jeu.url")).unwrap();
    assert!(text.starts_with("[InternetShortcut]\r\nURL=streamlight://scene/jeu\r\n"), "{text}");
    // L'icône citée existe : un pictogramme tant qu'aucune vignette n'a été fournie.
    let icon_line = text.lines().find(|l| l.starts_with("IconFile=")).unwrap();
    assert!(Path::new(&icon_line["IconFile=".len()..]).is_file());
    assert_eq!(fs::read(dir.join(".icones/jeu.ico")).unwrap(), pictogram_ico());
}

#[test]
fn une_seconde_synchronisation_ne_change_rien() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    let list = vec![scene("jeu", "Jeu")];
    let first = sc.sync(&list).unwrap();
    let before = fs::read(dir.join("Jeu.url")).unwrap();
    let second = sc.sync(&list).unwrap();
    assert_eq!(first, second);
    assert_eq!(fs::read(dir.join("Jeu.url")).unwrap(), before);
    assert_eq!(names(&dir), ["Jeu.url"]);
}

#[test]
fn renommer_une_scene_ecrit_le_nouveau_raccourci_et_garde_l_ancien() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    sc.sync(&[scene("a1", "Jeu")]).unwrap();
    let paths = sc.sync(&[scene("a1", "Jeu intense")]).unwrap();
    assert_eq!(names(&dir), ["Jeu intense.url", "Jeu.url"]);
    assert_eq!(paths["a1"], dir.join("Jeu intense.url"));
    // Les deux pointent la même scène : l'ancien raccourci du Stream Deck continue de marcher.
    for f in ["Jeu.url", "Jeu intense.url"] {
        assert!(fs::read_to_string(dir.join(f)).unwrap().contains("URL=streamlight://scene/a1\r\n"), "{f}");
    }
    assert_eq!(icons(&dir), ["a1.ico"], "une seule icône par scène");
}

#[test]
fn supprimer_une_scene_retire_tous_ses_raccourcis_et_son_icone() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    sc.sync(&[scene("a1", "Jeu"), scene("b2", "Pause")]).unwrap();
    sc.sync(&[scene("a1", "Jeu 2"), scene("b2", "Pause")]).unwrap();
    assert_eq!(names(&dir), ["Jeu 2.url", "Jeu.url", "Pause.url"]);
    let paths = sc.sync(&[scene("b2", "Pause")]).unwrap();
    assert_eq!(names(&dir), ["Pause.url"]);
    assert_eq!(icons(&dir), ["b2.ico"]);
    assert_eq!(paths.len(), 1);
}

#[test]
fn les_noms_sont_assainis_et_les_homonymes_departages() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    let list = vec![scene("a", "Jeu: Acte 1/2"), scene("b", "CON"), scene("c", "Jeu_ Acte 1_2"), scene("d", "jeu_ acte 1_2")];
    let paths = sc.sync(&list).unwrap();
    assert_eq!(names(&dir), ["CON_.url", "Jeu_ Acte 1_2 (2).url", "Jeu_ Acte 1_2.url", "jeu_ acte 1_2 (3).url"]);
    assert_eq!(paths["a"], dir.join("Jeu_ Acte 1_2.url"));
    assert_eq!(paths["c"], dir.join("Jeu_ Acte 1_2 (2).url"));
    assert_eq!(paths["d"], dir.join("jeu_ acte 1_2 (3).url"), "Windows ne distingue pas les majuscules");
    // Relancer ne déplace aucun homonyme : chacun retrouve son fichier.
    assert_eq!(sc.sync(&list).unwrap(), paths);
    assert_eq!(names(&dir).len(), 4);
}

#[test]
fn les_fichiers_de_l_utilisateur_ne_sont_jamais_touches() {
    let dir = temp_dir().join("raccourcis");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("Mon site.url"), "[InternetShortcut]\r\nURL=https://example.org/\r\n").unwrap();
    fs::write(dir.join("notes.txt"), "à moi").unwrap();
    fs::write(dir.join("Jeu.url"), "[InternetShortcut]\r\nURL=https://example.org/jeu\r\n").unwrap();
    let sc = Shortcuts::new(dir.clone());
    let paths = sc.sync(&[scene("jeu", "Jeu")]).unwrap();
    assert_eq!(fs::read_to_string(dir.join("Mon site.url")).unwrap(), "[InternetShortcut]\r\nURL=https://example.org/\r\n");
    assert_eq!(fs::read_to_string(dir.join("notes.txt")).unwrap(), "à moi");
    assert_eq!(fs::read_to_string(dir.join("Jeu.url")).unwrap(), "[InternetShortcut]\r\nURL=https://example.org/jeu\r\n", "un fichier à soi qui porte le même nom est respecté");
    assert_eq!(paths["jeu"], dir.join("Jeu (2).url"));
    // Retirer toutes les scènes ne supprime que les raccourcis de scènes.
    sc.sync(&[]).unwrap();
    assert_eq!(names(&dir), ["Jeu.url", "Mon site.url", "notes.txt"]);
}

#[test]
fn la_vignette_fournie_remplace_le_pictogramme() {
    let dir = temp_dir().join("raccourcis");
    let sc = Shortcuts::new(dir.clone());
    sc.sync(&[scene("jeu", "Jeu")]).unwrap();
    let png = png_header(256, 256);
    sc.set_icon_png("jeu", &png).unwrap();
    assert_eq!(fs::read(dir.join(".icones/jeu.ico")).unwrap(), ico_from_png(&png).unwrap());
    // Une synchronisation ne remet pas le pictogramme à la place d'une icône existante.
    sc.sync(&[scene("jeu", "Jeu")]).unwrap();
    assert_eq!(fs::read(dir.join(".icones/jeu.ico")).unwrap(), ico_from_png(&png).unwrap());
    // Un fichier qui n'est pas un PNG est refusé et l'icône reste.
    assert!(sc.set_icon_png("jeu", b"pas un png").is_err());
    assert!(sc.set_icon_png("../evasion", &png).is_err(), "un identifiant invalide ne sort pas du dossier");
    assert_eq!(fs::read(dir.join(".icones/jeu.ico")).unwrap(), ico_from_png(&png).unwrap());
    assert!(!dir.join("evasion.ico").exists() && !dir.parent().unwrap().join("evasion.ico").exists());
}

#[test]
fn un_dossier_impossible_a_creer_est_une_erreur_pas_une_panique() {
    let base = temp_dir();
    let blocker = base.join("fichier");
    fs::write(&blocker, "x").unwrap();
    let sc = Shortcuts::new(blocker.join("raccourcis"));
    assert!(sc.sync(&[scene("jeu", "Jeu")]).is_err());
}
