//! Musiques des scènes : noms de fichier, extensions, parcours du dossier de l'utilisateur.

use std::fs;
use std::path::PathBuf;

use studio_core::music::{add_music, has_music_extension, is_valid_music_name, scan_music, MAX_MUSIC_BYTES};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("studio-music-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn les_extensions_acceptees_sont_wav_mp3_ogg_flac_m4a_sans_tenir_compte_de_la_casse() {
    for n in ["a.wav", "b.MP3", "c.Ogg", "d.flac", "e.m4a", "f g.WAV"] {
        assert!(has_music_extension(n), "{n}");
    }
    for n in ["a.txt", "b", "c.wav.exe", ".wav", "d.mp4", "e.wave"] {
        assert!(!has_music_extension(n), "{n}");
    }
}

#[test]
fn un_nom_de_musique_est_un_nom_simple_avec_une_extension_acceptee() {
    assert!(is_valid_music_name("boucle chiptune.wav"));
    assert!(is_valid_music_name("é.flac"));
    for n in ["", "../x.wav", "a/b.wav", "a\\b.wav", "C:x.wav", "..", ".", "x.exe", &format!("{}.wav", "a".repeat(120))] {
        assert!(!is_valid_music_name(n), "{n}");
    }
}

#[test]
fn le_parcours_liste_les_fichiers_valides_tries_et_journalise_les_autres() {
    let d = temp("scan");
    for n in ["b.wav", "A.mp3", "c.ogg", "notes.txt", "sans-extension"] {
        fs::write(d.join(n), b"x").unwrap();
    }
    fs::create_dir(d.join("sous-dossier.wav")).unwrap();
    // Trop gros : fichier creux de 200 Mio + 1 octet.
    let gros = fs::File::create(d.join("gros.flac")).unwrap();
    gros.set_len(MAX_MUSIC_BYTES + 1).unwrap();
    let mut log = Vec::new();
    let names = scan_music(&d, &mut log);
    assert_eq!(names, ["A.mp3", "b.wav", "c.ogg"]);
    assert!(log.iter().any(|l| l.contains("gros.flac") && l.contains("trop")), "{log:?}");
    assert!(log.iter().any(|l| l.contains("notes.txt")), "{log:?}");
    assert!(!log.iter().any(|l| l.contains("A.mp3")), "{log:?}");
}

#[test]
fn un_dossier_absent_donne_une_liste_vide_sans_erreur() {
    let mut log = Vec::new();
    assert!(scan_music(&std::env::temp_dir().join("studio-music-absent-xyz"), &mut log).is_empty());
    assert!(log.is_empty());
}

#[test]
fn add_music_copie_sans_doublon_ni_ecrasement_et_raccourcit_un_nom_trop_long() {
    let d = temp("ajout");
    let (liste, a, b) = (d.join("musiques"), d.join("a"), d.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(a.join("lofi.mp3"), b"un").unwrap();
    std::fs::write(b.join("lofi.mp3"), b"deux").unwrap();
    let long = format!("{}.mp3", "é".repeat(80));
    std::fs::write(a.join(&long), b"x").unwrap();
    assert_eq!(add_music(&liste, &a.join("lofi.mp3")).unwrap(), "lofi.mp3");
    assert_eq!(add_music(&liste, &a.join("lofi.mp3")).unwrap(), "lofi.mp3", "même fichier : pas de doublon");
    assert_eq!(add_music(&liste, &b.join("lofi.mp3")).unwrap(), "lofi (2).mp3", "autre contenu : rien n'est écrasé");
    assert_eq!(add_music(&liste, &liste.join("lofi.mp3")).unwrap(), "lofi.mp3", "déjà dans le dossier");
    let court = add_music(&liste, &a.join(&long)).unwrap();
    assert!(is_valid_music_name(&court), "{court}");
    let mut log = Vec::new();
    assert_eq!(scan_music(&liste, &mut log).len(), 3);
    assert!(log.is_empty(), "aucun fichier de travail ne reste : {log:?}");
    assert_eq!(std::fs::read(liste.join("lofi.mp3")).unwrap(), b"un");
    // Refus : autre type, fichier absent, trop lourd.
    std::fs::write(a.join("note.txt"), b"x").unwrap();
    std::fs::File::create(a.join("gros.wav")).unwrap().set_len(MAX_MUSIC_BYTES + 1).unwrap();
    for n in ["note.txt", "absent.mp3", "gros.wav"] {
        assert!(add_music(&liste, &a.join(n)).is_err(), "{n}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
