//! Transition rendue par shader : manifeste `render: shader`, sans vidéo, mêmes temps que les autres.

use std::fs;
use std::path::{Path, PathBuf};
use studio_core::transition::{load_catalog, load_transition};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-transshader-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn write(root: &Path, id: &str, json: &str, poster: bool) -> PathBuf {
    let d = root.join(id);
    fs::create_dir_all(&d).unwrap();
    if poster {
        fs::write(d.join("poster.png"), b"x").unwrap();
    }
    fs::write(d.join("transition.json"), json).unwrap();
    d
}

fn manifest(id: &str, extra: &str, cut: u32) -> String {
    format!(r#"{{"schema":1,"id":"{id}","name":{{"fr":"Faisceau","en":"Beam"}},"duration_ms":1200,"cut_ms":{cut}{extra},"poster":"poster.png"}}"#)
}

#[test]
fn une_transition_shader_valide_est_lue() {
    let root = tmp("ok");
    let d = write(&root, "faisceau", &manifest("faisceau", r#","render":"shader","effect":"faisceau""#, 570), true);
    let t = load_transition(&d).unwrap();
    assert_eq!((t.duration_ms, t.cut_ms), (1200, 570));
    assert_eq!(t.shader(), Some("faisceau"));
    assert_eq!(t.poster, Some(d.join("poster.png")));
}

#[test]
fn une_transition_shader_invalide_est_refusee() {
    let root = tmp("bad");
    let cas: Vec<(&str, String)> = vec![
        ("sans-effet", manifest("sans-effet", r#","render":"shader""#, 570)),
        ("effet-evade", manifest("effet-evade", r#","render":"shader","effect":"../x""#, 570)),
        ("rendu-inconnu", manifest("rendu-inconnu", r#","render":"magie","effect":"faisceau""#, 570)),
        ("coupe-hors-bornes", manifest("coupe-hors-bornes", r#","render":"shader","effect":"faisceau""#, 1200)),
        ("avec-video", manifest("avec-video", r#","render":"shader","effect":"faisceau","video":"transition.webm""#, 570)),
    ];
    for (id, json) in cas {
        let d = write(&root, id, &json, true);
        assert!(load_transition(&d).is_err(), "{id} devrait être refusée");
    }
}

#[test]
fn sans_render_la_video_reste_exigee() {
    let root = tmp("video");
    let d = write(&root, "ancienne", &manifest("ancienne", "", 570), true);
    assert!(load_transition(&d).is_err());
}

#[test]
fn le_catalogue_garde_la_transition_shader() {
    let root = tmp("cat");
    write(&root, "faisceau", &manifest("faisceau", r#","render":"shader","effect":"faisceau""#, 570), true);
    let mut log = Vec::new();
    let c = load_catalog(&[root], &mut log);
    assert_eq!(c.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["faisceau"], "{log:?}");
}
