use std::fs;
use std::path::{Path, PathBuf};
use studio_core::theme::{is_valid_id, load_catalog, load_theme};

fn write_theme(root: &Path, id: &str, name: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    for c in ["starting", "pause", "ending"] {
        fs::write(dir.join(format!("{c}.mp4")), b"v").unwrap();
        fs::write(dir.join(format!("{c}.jpg")), b"p").unwrap();
    }
    let manifest = format!(
        r#"{{"schema":1,"id":"{id}","name":{{"fr":"{name}"}},"scenes":{{
        "starting":{{"video":"starting.mp4","poster":"starting.jpg"}},
        "pause":{{"video":"pause.mp4","poster":"pause.jpg"}},
        "ending":{{"video":"ending.mp4","poster":"ending.jpg"}}}}}}"#
    );
    fs::write(dir.join("theme.json"), manifest).unwrap();
    dir
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-theme-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn un_theme_valide_est_charge() {
    let root = tmp("ok");
    let dir = write_theme(&root, "mon-theme", "Mon thème");
    let t = load_theme(&dir).unwrap();
    assert_eq!((t.id.as_str(), t.name.as_str()), ("mon-theme", "Mon thème"));
    assert_eq!(t.clips.len(), 3);
    assert!(t.clips["pause"].video.ends_with("pause.mp4"));
}

#[test]
fn identifiant_different_du_dossier_ou_fichier_absent_ou_chemin_evade_est_refuse() {
    let root = tmp("bad");
    let dir = write_theme(&root, "a", "A");
    fs::rename(&dir, root.join("b")).unwrap();
    assert!(load_theme(&root.join("b")).is_err(), "id différent du dossier");

    let dir = write_theme(&root, "c", "C");
    fs::remove_file(dir.join("pause.mp4")).unwrap();
    assert!(load_theme(&dir).is_err(), "vidéo absente");

    let dir = write_theme(&root, "d", "D");
    let m = fs::read_to_string(dir.join("theme.json")).unwrap().replace("pause.mp4", "../x.mp4");
    fs::write(dir.join("theme.json"), m).unwrap();
    assert!(load_theme(&dir).is_err(), "chemin hors du dossier");

    let dir = write_theme(&root, "e", "E");
    fs::write(dir.join("theme.json"), "pas du json").unwrap();
    assert!(load_theme(&dir).is_err(), "manifeste illisible");
}

#[test]
fn le_theme_de_l_utilisateur_prevaut_et_un_theme_invalide_est_ignore_avec_journal() {
    let builtin = tmp("builtin");
    let user = tmp("user");
    write_theme(&builtin, "nocturne", "Nocturne livré");
    write_theme(&builtin, "autre", "Autre");
    write_theme(&user, "nocturne", "Nocturne perso");
    fs::create_dir_all(user.join("casse")).unwrap();
    fs::write(user.join("casse").join("theme.json"), "{").unwrap();
    let mut log = Vec::new();
    let themes = load_catalog(&[builtin], Some(&user), &mut log);
    let names: Vec<(&str, &str)> = themes.iter().map(|t| (t.id.as_str(), t.name.as_str())).collect();
    assert_eq!(names, [("autre", "Autre"), ("nocturne", "Nocturne perso")]);
    assert!(log.iter().any(|l| l.contains("casse")), "{log:?}");
    assert!(log.iter().any(|l| l.contains("remplace")), "{log:?}");
}

#[test]
fn dossiers_absents_donnent_un_catalogue_vide_sans_erreur() {
    let mut log = Vec::new();
    let t = load_catalog(&[PathBuf::from("/inexistant/zzz")], Some(Path::new("/inexistant/yyy")), &mut log);
    assert!(t.is_empty());
}

#[test]
fn identifiants_valides() {
    assert!(is_valid_id("nocturne") && is_valid_id("a-1"));
    assert!(!is_valid_id("") && !is_valid_id("A") && !is_valid_id("a/b") && !is_valid_id(".."));
}

#[test]
fn le_theme_livre_nocturne_du_depot_est_valide() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/nocturne");
    let t = load_theme(&dir).expect("thème nocturne");
    assert_eq!(t.id, "nocturne");
    assert_eq!(t.clips.len(), 3);
}

#[test]
fn le_theme_livre_arcade_du_depot_est_valide() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/arcade");
    let t = load_theme(&dir).expect("thème arcade");
    assert_eq!(t.id, "arcade");
    assert_eq!(t.clips.len(), 3);
}
