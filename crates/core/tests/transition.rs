//! Transitions entre scènes : manifeste, catalogue, séquence demande - coupe - fin.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use studio_core::transition::{load_catalog, load_transition, Poll, Request, Sequencer, TransitionDef};

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-trans-{tag}-{}-{:?}", std::process::id(), std::thread::current().id()).replace(['(', ')', ' '], ""));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write(dir: &Path, id: &str, json: &str, with_video: bool) -> PathBuf {
    let d = dir.join(id);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("transition.json"), json).unwrap();
    if with_video {
        std::fs::write(d.join("transition.webm"), b"x").unwrap();
        std::fs::write(d.join("poster.png"), b"x").unwrap();
    }
    d
}

fn manifest(id: &str, cut: u32) -> String {
    format!(r#"{{"schema":1,"id":"{id}","name":{{"fr":"Nom","en":"Name"}},"fps":60,"duration_ms":1200,"cut_ms":{cut},"video":"transition.webm","poster":"poster.png"}}"#)
}

#[test]
fn un_manifeste_valide_est_lu() {
    let dir = temp_dir("ok");
    let d = write(&dir, "tuiles", &manifest("tuiles", 570), true);
    let t = load_transition(&d).unwrap();
    assert_eq!((t.id.as_str(), t.name.as_str(), t.duration_ms, t.cut_ms), ("tuiles", "Nom", 1200, 570));
    assert_eq!(t.video, d.join("transition.webm"));
}

/// Kits Éclipse, Mirage et Arcade Remix : chaque transition livrée se charge (1600 ms, coupe à 800 ms).
#[test]
fn les_transitions_livrees_eclipse_mirage_et_arcade_remix_du_depot_sont_valides() {
    for id in ["eclipse", "mirage", "arcade-remix"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../transitions").join(id);
        let t = load_transition(&dir).unwrap_or_else(|e| panic!("transition {id} : {e}"));
        assert_eq!((t.id.as_str(), t.duration_ms, t.cut_ms), (id, 1600, 800));
        assert_eq!(t.video, dir.join("transition.webm"));
    }
}

#[test]
fn un_manifeste_invalide_est_refuse() {
    let dir = temp_dir("bad");
    let cas: Vec<(&str, String, bool)> = vec![
        ("schema", manifest("schema", 570).replace("\"schema\":1", "\"schema\":2"), true),
        ("autre", manifest("pas-le-meme", 570), true),
        ("coupe", manifest("coupe", 1200), true),
        ("zero", manifest("zero", 0), true),
        ("video", manifest("video", 570).replace("transition.webm", "../x.webm"), true),
        ("absent", manifest("absent", 570), false),
        ("json", "pas du json".to_string(), true),
        ("Majuscule", manifest("Majuscule", 570), true),
    ];
    for (id, json, video) in cas {
        let d = write(&dir, id, &json, video);
        assert!(load_transition(&d).is_err(), "{id} devrait être refusé");
    }
}

#[test]
fn le_catalogue_ignore_les_invalides_et_trie() {
    let dir = temp_dir("cat");
    write(&dir, "tuiles", &manifest("tuiles", 570), true);
    write(&dir, "briques", &manifest("briques", 570), true);
    write(&dir, "casse", "{", true);
    let mut log = Vec::new();
    let c = load_catalog(&[dir.clone(), dir.join("absent")], &mut log);
    assert_eq!(c.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["briques", "tuiles"]);
    assert_eq!(log.len(), 1, "{log:?}");
}

fn def(cut: u32, dur: u32) -> TransitionDef {
    TransitionDef { id: "t".into(), name: "T".into(), duration_ms: dur, cut_ms: cut, video: PathBuf::from("v.webm"), poster: None }
}
const T0: SystemTime = SystemTime::UNIX_EPOCH;
fn at(ms: u64) -> SystemTime {
    T0 + Duration::from_millis(ms)
}

#[test]
fn la_sequence_demande_coupe_puis_finit() {
    let mut s = Sequencer::default();
    assert!(!s.is_active());
    assert_eq!(s.request("Jeu".into(), &def(570, 1200), at(0)), Request::Start);
    assert!(s.is_active());
    assert_eq!(s.poll(at(100)), Poll::Wait);
    assert_eq!(s.poll(at(569)), Poll::Wait);
    assert_eq!(s.poll(at(570)), Poll::Cut("Jeu".into()));
    // Une seule coupe, puis le volet continue jusqu'à la fin.
    assert_eq!(s.poll(at(600)), Poll::Wait);
    assert!(s.is_active());
    assert_eq!(s.poll(at(1200)), Poll::Finished);
    assert!(!s.is_active());
    assert_eq!(s.poll(at(1300)), Poll::Idle);
}

#[test]
fn des_demandes_rapprochees_gardent_la_derniere_scene_et_un_seul_volet() {
    let mut s = Sequencer::default();
    assert_eq!(s.request("A".into(), &def(570, 1200), at(0)), Request::Start);
    assert_eq!(s.request("B".into(), &def(570, 1200), at(100)), Request::Retarget);
    assert_eq!(s.request("C".into(), &def(570, 1200), at(200)), Request::Retarget);
    assert_eq!(s.poll(at(570)), Poll::Cut("C".into()));
    // Demande après la coupe : le volet est déjà passé, la nouvelle scène change aussitôt, sans second volet.
    assert_eq!(s.request("D".into(), &def(570, 1200), at(700)), Request::CutNow);
    assert_eq!(s.poll(at(1200)), Poll::Finished);
    // Après la fin, une nouvelle demande relance un volet.
    assert_eq!(s.request("E".into(), &def(570, 1200), at(2000)), Request::Start);
}
