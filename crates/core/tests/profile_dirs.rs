//! Dossiers de profils : création, migration depuis la racine, copie et suppression.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use studio_core::profile_dirs::{
    copy_profile_dir, create_profile_dir, ensure_profile_dirs, profile_dir, remove_profile_dir, PROFILE_FILES,
};
use studio_core::profiles::{Profile, ProfileBook};

/// Dossier temporaire unique, supprimé à la fin du test (même en échec).
struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("obs-leger-profile-dirs-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn book(ids: &[&str], active: Option<&str>) -> ProfileBook {
    ProfileBook {
        active: active.map(str::to_string),
        profiles: ids
            .iter()
            .map(|id| Profile {
                id: id.to_string(),
                name: format!("Profil {id}"),
                title: String::new(),
                category: None,
                tags: Vec::new(),
            })
            .collect(),
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn les_noms_et_le_chemin_sont_ceux_prevus() {
    assert_eq!(
        PROFILE_FILES,
        ["scenes.json", "webcam.json", "image-webcam.json", "tchat.json", "alertes.json", "enchainement.json"]
    );
    assert_eq!(profile_dir(Path::new("donnees"), "p1"), Path::new("donnees").join("profils").join("p1"));
}

#[test]
fn chaque_profil_sans_dossier_recoit_les_fichiers_de_la_racine() {
    let t = Temp::new();
    write(&t.0.join("scenes.json"), "A");
    write(&t.0.join("tchat.json"), "T");
    write(&t.0.join("audio.json"), "S");
    let mut b = book(&["p1", "p2"], Some("p2"));

    assert!(!ensure_profile_dirs(&t.0, &mut b).unwrap());

    assert_eq!(read(&profile_dir(&t.0, "p1").join("scenes.json")), "A");
    assert_eq!(read(&profile_dir(&t.0, "p2").join("scenes.json")), "A");
    assert_eq!(read(&profile_dir(&t.0, "p1").join("tchat.json")), "T");
    assert!(!profile_dir(&t.0, "p1").join("webcam.json").exists());
    assert!(!profile_dir(&t.0, "p1").join("audio.json").exists());
    assert_eq!(std::fs::read(t.0.join("scenes.json")).unwrap(), b"A");
    assert_eq!(std::fs::read(t.0.join("tchat.json")).unwrap(), b"T");
    assert_eq!(b, book(&["p1", "p2"], Some("p2")));
}

#[test]
fn sans_profil_mon_profil_est_cree_et_actif() {
    let t = Temp::new();
    let mut b = ProfileBook::default();

    assert!(ensure_profile_dirs(&t.0, &mut b).unwrap());

    assert_eq!(b.profiles.len(), 1);
    let p = &b.profiles[0];
    assert_eq!(p.name, "Mon profil");
    assert_eq!(p.title, "");
    assert_eq!(p.category, None);
    assert!(p.tags.is_empty());
    assert_eq!(b.active.as_deref(), Some(p.id.as_str()));
    assert!(profile_dir(&t.0, &p.id).is_dir());
}

#[test]
fn sans_actif_le_premier_devient_actif() {
    for active in [None, Some("p9")] {
        let t = Temp::new();
        let mut b = book(&["p1", "p2"], active);
        assert!(ensure_profile_dirs(&t.0, &mut b).unwrap());
        assert_eq!(b.active.as_deref(), Some("p1"));
    }
}

#[test]
fn un_dossier_existant_n_est_pas_ecrase() {
    let t = Temp::new();
    write(&t.0.join("scenes.json"), "A");
    write(&profile_dir(&t.0, "p1").join("scenes.json"), "B");

    ensure_profile_dirs(&t.0, &mut book(&["p1"], Some("p1"))).unwrap();

    assert_eq!(read(&profile_dir(&t.0, "p1").join("scenes.json")), "B");
}

#[test]
fn une_copie_interrompue_est_refaite() {
    let t = Temp::new();
    write(&t.0.join("scenes.json"), "A");
    write(&t.0.join("tchat.json"), "T");
    let tmp = t.0.join("profils").join("p1.tmp");
    write(&tmp.join("scenes.json"), "partiel");
    write(&tmp.join("webcam.json"), "reste");

    ensure_profile_dirs(&t.0, &mut book(&["p1"], Some("p1"))).unwrap();

    assert_eq!(read(&profile_dir(&t.0, "p1").join("scenes.json")), "A");
    assert_eq!(read(&profile_dir(&t.0, "p1").join("tchat.json")), "T");
    assert!(!profile_dir(&t.0, "p1").join("webcam.json").exists());
    assert!(!tmp.exists());
}

#[test]
fn copy_profile_dir_copie_tout() {
    let t = Temp::new();
    for name in PROFILE_FILES {
        write(&profile_dir(&t.0, "p1").join(name), name);
    }
    write(&profile_dir(&t.0, "p1").join("autre.txt"), "x");
    // Reste d'un ancien profil sous l'identifiant de destination : remplacé, sans mélange.
    write(&profile_dir(&t.0, "p2").join("autre.txt"), "ancien");

    copy_profile_dir(&t.0, "p1", "p2").unwrap();

    for name in PROFILE_FILES {
        assert_eq!(read(&profile_dir(&t.0, "p2").join(name)), name);
    }
    assert!(!profile_dir(&t.0, "p2").join("autre.txt").exists());
    assert!(!t.0.join("profils").join("p2.tmp").exists());
}

#[test]
fn copy_profile_dir_d_une_source_absente_echoue() {
    let t = Temp::new();
    assert!(copy_profile_dir(&t.0, "p1", "p2").is_err());
    assert!(!profile_dir(&t.0, "p2").exists());
}

#[test]
fn create_profile_dir_donne_un_dossier_vide() {
    let t = Temp::new();
    write(&t.0.join("scenes.json"), "A");
    // Reste d'un ancien profil de même identifiant.
    write(&profile_dir(&t.0, "p1").join("tchat.json"), "ancien");

    create_profile_dir(&t.0, "p1").unwrap();

    assert_eq!(std::fs::read_dir(profile_dir(&t.0, "p1")).unwrap().count(), 0);
}

#[test]
fn remove_profile_dir_supprime_le_dossier() {
    let t = Temp::new();
    write(&profile_dir(&t.0, "p1").join("scenes.json"), "A");

    remove_profile_dir(&t.0, "p1").unwrap();

    assert!(!profile_dir(&t.0, "p1").exists());
}

#[test]
fn remove_profile_dir_absent_est_ok() {
    let t = Temp::new();
    assert!(remove_profile_dir(&t.0, "p1").is_ok());
}
