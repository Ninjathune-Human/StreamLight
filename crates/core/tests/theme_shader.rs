//! Thème dont les écrans sont dessinés par un shader : manifeste `render: shader`, sans vidéo.

use std::fs;
use std::path::{Path, PathBuf};
use studio_core::theme::{load_catalog, load_theme};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-themeshader-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(root: &Path, id: &str, manifest: &str, posters: bool) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(&dir).unwrap();
    if posters {
        for c in ["starting", "pause", "ending"] {
            fs::write(dir.join(format!("{c}.jpg")), b"p").unwrap();
        }
    }
    fs::write(dir.join("theme.json"), manifest).unwrap();
    dir
}

fn manifest(id: &str, extra: &str) -> String {
    format!(
        r#"{{"schema":1,"id":"{id}","name":{{"fr":"Faisceau"}}{extra},"scenes":{{
        "starting":{{"poster":"starting.jpg"}},
        "pause":{{"poster":"pause.jpg"}},
        "ending":{{"poster":"ending.jpg"}}}}}}"#
    )
}

#[test]
fn un_theme_shader_valide_est_charge_sans_video() {
    let root = tmp("ok");
    let dir = write(&root, "faisceau", &manifest("faisceau", r#","render":"shader","effect":"faisceau""#), true);
    let t = load_theme(&dir).unwrap();
    assert_eq!(t.shader.as_deref(), Some("faisceau"));
    assert_eq!(t.clips.len(), 3);
    assert!(t.clips["pause"].poster.as_ref().unwrap().ends_with("pause.jpg"));
    assert!(t.clips["pause"].video.as_os_str().is_empty(), "pas de fichier de fond");
    assert!(!t.clips["pause"].is_image(), "un fond shader n'est pas une image");
}

#[test]
fn un_theme_video_garde_shader_vide() {
    let root = tmp("video");
    let dir = root.join("classique");
    fs::create_dir_all(&dir).unwrap();
    for c in ["starting", "pause", "ending"] {
        fs::write(dir.join(format!("{c}.mp4")), b"v").unwrap();
        fs::write(dir.join(format!("{c}.jpg")), b"p").unwrap();
    }
    fs::write(
        dir.join("theme.json"),
        r#"{"schema":1,"id":"classique","name":{"fr":"C"},"render":"video","scenes":{
        "starting":{"video":"starting.mp4","poster":"starting.jpg"},
        "pause":{"video":"pause.mp4","poster":"pause.jpg"},
        "ending":{"video":"ending.mp4","poster":"ending.jpg"}}}"#,
    )
    .unwrap();
    assert_eq!(load_theme(&dir).unwrap().shader, None);
}

#[test]
fn un_manifeste_shader_invalide_est_refuse() {
    let root = tmp("bad");
    let cas: Vec<(&str, String, bool)> = vec![
        ("sans-effet", manifest("sans-effet", r#","render":"shader""#), true),
        ("effet-evade", manifest("effet-evade", r#","render":"shader","effect":"../x""#), true),
        ("effet-majuscule", manifest("effet-majuscule", r#","render":"shader","effect":"Faisceau""#), true),
        ("rendu-inconnu", manifest("rendu-inconnu", r#","render":"magie","effect":"faisceau""#), true),
        ("sans-affiche", manifest("sans-affiche", r#","render":"shader","effect":"faisceau""#), false),
        ("personnel", manifest("personnel", r#","render":"shader","effect":"faisceau","personal":true"#), true),
    ];
    for (id, json, posters) in cas {
        let dir = write(&root, id, &json, posters);
        assert!(load_theme(&dir).is_err(), "{id} devrait être refusé");
    }
}

#[test]
fn un_theme_shader_ne_peut_pas_porter_de_video() {
    let root = tmp("avecvideo");
    let json = manifest("avecvideo", r#","render":"shader","effect":"faisceau""#).replace(r#""pause":{"poster":"pause.jpg"}"#, r#""pause":{"video":"pause.mp4","poster":"pause.jpg"}"#);
    let dir = write(&root, "avecvideo", &json, true);
    fs::write(dir.join("pause.mp4"), b"v").unwrap();
    assert!(load_theme(&dir).is_err());
}

#[test]
fn un_theme_video_sans_video_reste_refuse() {
    let root = tmp("videomanquante");
    let dir = write(&root, "videomanquante", &manifest("videomanquante", ""), true);
    assert!(load_theme(&dir).is_err(), "sans render, la vidéo est exigée comme avant");
}

#[test]
fn le_catalogue_melange_themes_video_et_shader() {
    let root = tmp("cat");
    write(&root, "faisceau", &manifest("faisceau", r#","render":"shader","effect":"faisceau""#), true);
    let mut log = Vec::new();
    let c = load_catalog(&[root.clone()], None, &mut log);
    assert_eq!(c.len(), 1, "{log:?}");
    assert_eq!(c[0].id, "faisceau");
}
