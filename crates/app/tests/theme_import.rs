//! Import de fonds : pack de thème .zip, vidéo ou image libre, dans des dossiers temporaires.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use studio_app::theme_import::{import_background, import_background_with, ImportLimits};
use studio_core::theme::load_theme;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-import-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn manifest(id: &str, video_ext: &str) -> String {
    let clip = |c: &str| format!(r#""{c}":{{"video":"{c}.{video_ext}","poster":"{c}.jpg","duration_s":30,"crf":21}}"#);
    format!(
        r#"{{"schema":1,"id":"{id}","name":{{"fr":"Pack {id}","en":"x"}},"author":"a","fps":60,"crf":16,"scenes":{{{},{},{}}}}}"#,
        clip("starting"),
        clip("pause"),
        clip("ending")
    )
}

/// Écrit une archive : entrées (nom, octets).
fn zip_of(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let file = fs::File::create(path).unwrap();
    let mut w = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in entries {
        if name.ends_with('/') {
            w.add_directory(*name, opts).unwrap();
        } else {
            w.start_file(*name, opts).unwrap();
            w.write_all(bytes).unwrap();
        }
    }
    w.finish().unwrap();
}

fn pack_entries(prefix: &str, id: &str) -> Vec<(String, Vec<u8>)> {
    let mut v = vec![(format!("{prefix}theme.json"), manifest(id, "mp4").into_bytes())];
    for c in ["starting", "pause", "ending"] {
        v.push((format!("{prefix}{c}.mp4"), b"video".to_vec()));
        v.push((format!("{prefix}{c}.jpg"), b"poster".to_vec()));
    }
    v
}

fn write_pack(path: &Path, entries: Vec<(String, Vec<u8>)>) {
    let borrowed: Vec<(&str, Vec<u8>)> = entries.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    zip_of(path, &borrowed);
}

fn leftovers(themes: &Path) -> Vec<String> {
    match fs::read_dir(themes) {
        Ok(rd) => rd.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect(),
        Err(_) => Vec::new(),
    }
}

#[test]
fn un_pack_valide_a_la_racine_est_installe_et_chargeable() {
    let root = tmp("racine");
    let zip = root.join("p.zip");
    write_pack(&zip, pack_entries("", "mon-pack"));
    let themes = root.join("themes");
    let t = import_background(&zip, &themes).unwrap();
    assert_eq!(t.id, "mon-pack");
    assert!(!t.personal);
    assert_eq!(load_theme(&themes.join("mon-pack")).unwrap().clips.len(), 3);
    assert_eq!(leftovers(&themes), vec!["mon-pack".to_string()], "aucun dossier temporaire laissé");
}

#[test]
fn un_pack_dans_un_dossier_unique_est_installe_et_les_champs_inconnus_sont_ignores() {
    let root = tmp("dossier");
    let zip = root.join("p.zip");
    let mut e = pack_entries("arcade/", "arcade");
    e.insert(0, ("arcade/".to_string(), Vec::new()));
    write_pack(&zip, e);
    let themes = root.join("themes");
    let t = import_background(&zip, &themes).unwrap();
    assert_eq!(t.id, "arcade");
    assert!(themes.join("arcade").join("starting.mp4").is_file());
}

#[test]
fn le_pack_d_essai_reel_s_importe_s_il_est_present() {
    let zip = Path::new("/tmp/pack/arcade.zip");
    if !zip.exists() {
        return;
    }
    let themes = tmp("reel").join("themes");
    let t = import_background(zip, &themes).unwrap();
    assert_eq!(t.id, "arcade");
    assert_eq!(t.clips.len(), 3);
}

fn refused(zip: &Path, themes: &Path) -> String {
    let err = import_background(zip, themes).unwrap_err();
    assert!(leftovers(themes).is_empty(), "aucun dossier partiel : {:?}", leftovers(themes));
    err.to_string()
}

#[test]
fn un_zip_sans_theme_json_est_refuse_avec_son_message() {
    let root = tmp("sans-manifeste");
    let zip = root.join("p.zip");
    write_pack(&zip, vec![("readme.txt".into(), b"salut".to_vec())]);
    assert_eq!(refused(&zip, &root.join("themes")), "Ce .zip n'est pas un pack de thème : theme.json est absent.");
}

#[test]
fn boucle_manquante_fichier_cite_absent_et_fichier_non_zip_sont_refuses() {
    let root = tmp("refus");
    let themes = root.join("themes");
    // Boucle absente du manifeste.
    let mut e = pack_entries("", "p1");
    e[0].1 = br#"{"schema":1,"id":"p1","name":{"fr":"P"},"scenes":{"starting":{"video":"starting.mp4","poster":"starting.jpg"}}}"#.to_vec();
    let z1 = root.join("a.zip");
    write_pack(&z1, e);
    assert!(refused(&z1, &themes).starts_with("Pack refusé : "), "boucle");
    // Fichier cité absent de l'archive.
    let mut e = pack_entries("", "p2");
    e.retain(|(n, _)| n != "pause.mp4");
    let z2 = root.join("b.zip");
    write_pack(&z2, e);
    assert!(refused(&z2, &themes).starts_with("Pack refusé : "), "fichier absent");
    // Un faux .zip.
    let z3 = root.join("c.zip");
    fs::write(&z3, b"pas une archive").unwrap();
    assert!(refused(&z3, &themes).starts_with("Import impossible : "), "faux zip");
}

#[test]
fn un_fichier_trop_gros_une_fois_decompresse_est_refuse_meme_si_l_archive_est_petite() {
    let root = tmp("gros");
    let mut e = pack_entries("", "gros");
    e.iter_mut().find(|(n, _)| n == "pause.mp4").unwrap().1 = vec![0u8; 3 * 1024 * 1024];
    let zip = root.join("p.zip");
    write_pack(&zip, e);
    assert!(fs::metadata(&zip).unwrap().len() < 100 * 1024, "l'archive reste petite");
    let limits = ImportLimits { pack_file_bytes: 1024 * 1024, ..ImportLimits::default() };
    let themes = root.join("themes");
    let err = import_background_with(&zip, &themes, &limits).unwrap_err().to_string();
    assert!(err.starts_with("Fichier trop lourd (3 Mo)"), "{err}");
    assert!(leftovers(&themes).is_empty());
}

#[test]
fn des_noms_hostiles_dans_le_manifeste_ou_l_archive_ne_sortent_jamais_du_dossier() {
    let root = tmp("hostile");
    let themes = root.join("themes");
    for bad in ["../evil.mp4", "a/b.mp4", "a\\b.mp4"] {
        let mut e = pack_entries("", "evil");
        e[0].1 = manifest("evil", "mp4").replace("pause.mp4", bad).into_bytes();
        e.push((bad.to_string(), b"x".to_vec()));
        let zip = root.join("p.zip");
        write_pack(&zip, e);
        assert!(refused(&zip, &themes).starts_with("Pack refusé : "), "{bad}");
        assert!(!root.join("evil.mp4").exists());
    }
    // Entrée d'archive qui tente de s'échapper : jamais écrite, car les noms viennent du manifeste.
    let mut e = pack_entries("", "ok");
    e.push(("../escape.txt".into(), b"x".to_vec()));
    let zip = root.join("q.zip");
    write_pack(&zip, e);
    import_background(&zip, &themes).unwrap();
    assert!(!root.join("escape.txt").exists() && !themes.join("escape.txt").exists());
}

#[test]
fn reimporter_un_pack_remplace_le_theme_de_l_utilisateur() {
    let root = tmp("remplace");
    let themes = root.join("themes");
    let zip = root.join("p.zip");
    write_pack(&zip, pack_entries("", "mon-pack"));
    import_background(&zip, &themes).unwrap();
    fs::write(themes.join("mon-pack").join("vieux.txt"), b"x").unwrap();
    let mut e = pack_entries("", "mon-pack");
    e.iter_mut().find(|(n, _)| n == "pause.mp4").unwrap().1 = b"nouveau".to_vec();
    write_pack(&zip, e);
    import_background(&zip, &themes).unwrap();
    assert_eq!(fs::read(themes.join("mon-pack").join("pause.mp4")).unwrap(), b"nouveau");
    assert!(!themes.join("mon-pack").join("vieux.txt").exists(), "le dossier est remplacé, pas fusionné");
    assert_eq!(leftovers(&themes), vec!["mon-pack".to_string()]);
}

#[test]
fn une_video_libre_donne_un_theme_personnel_chargeable_et_se_remplace_a_la_reimportation() {
    let root = tmp("video");
    let themes = root.join("themes");
    let f = root.join("Mon Clip Été 2024.MP4");
    fs::write(&f, vec![1u8; 9 * 1024 * 1024]).unwrap();
    let t = import_background(&f, &themes).unwrap();
    assert_eq!(t.id, "perso-mon-clip-ete-2024");
    assert_eq!(t.name, "Mon Clip Été 2024");
    assert!(t.personal);
    let loaded = load_theme(&themes.join(&t.id)).unwrap();
    for c in ["starting", "pause", "ending"] {
        assert!(loaded.clips[c].video.ends_with("fond.mp4"), "extension en minuscules");
        assert!(!loaded.clips[c].is_image());
        assert!(loaded.clips[c].poster.is_none(), "pas d'affiche pour une vidéo");
    }
    // Réimportation du même nom : remplace.
    fs::write(&f, vec![2u8; 100]).unwrap();
    import_background(&f, &themes).unwrap();
    assert_eq!(fs::read(themes.join(&t.id).join("fond.mp4")).unwrap().len(), 100);
    assert_eq!(leftovers(&themes), vec![t.id.clone()]);
}

#[test]
fn l_identifiant_est_reduit_borne_et_jamais_vide() {
    let root = tmp("ids");
    let themes = root.join("themes");
    let cases = [("  --Été__%%  .mp4", "perso-ete"), ("%%%.mp4", "perso-fond"), ("ÉÈÀÇ.webm", "perso-eeac")];
    for (name, want) in cases {
        let f = root.join(name);
        fs::write(&f, b"v").unwrap();
        assert_eq!(import_background(&f, &themes).unwrap().id, want, "{name}");
    }
    let long = root.join(format!("{}.mov", "a".repeat(200)));
    fs::write(&long, b"v").unwrap();
    let t = import_background(&long, &themes).unwrap();
    assert!(t.id.len() <= 64 && t.id.starts_with("perso-a"), "{}", t.id);
    assert!(t.name.chars().count() <= 60);
}

#[test]
fn une_image_libre_a_son_affiche_jusqu_a_deux_mega_octets_et_pas_au_dela() {
    let root = tmp("image");
    let themes = root.join("themes");
    let small = root.join("Photo.png");
    fs::write(&small, vec![3u8; 1000]).unwrap();
    let t = import_background(&small, &themes).unwrap();
    let c = &t.clips["pause"];
    assert!(c.is_image() && c.video.ends_with("fond.png"));
    assert!(c.poster.as_ref().is_some_and(|p| p.is_file()), "l'image sert d'affiche");
    let big = root.join("Grande.jpg");
    fs::write(&big, vec![4u8; 1000]).unwrap();
    let limits = ImportLimits { poster_bytes: 500, ..ImportLimits::default() };
    let t2 = import_background_with(&big, &themes, &limits).unwrap();
    assert!(t2.clips["pause"].poster.is_none(), "au-delà de la borne : pas d'affiche");
    assert!(t2.clips["pause"].is_image());
    // Un GIF est une image sans affiche (l'interface n'affiche que png et jpeg).
    let gif = root.join("Anim.gif");
    fs::write(&gif, vec![5u8; 100]).unwrap();
    assert!(import_background(&gif, &themes).unwrap().clips["pause"].poster.is_none());
}

#[test]
fn un_fichier_libre_au_dela_de_la_borne_est_refuse_sans_rien_laisser() {
    let root = tmp("lourd");
    let themes = root.join("themes");
    let f = root.join("gros.mp4");
    fs::write(&f, vec![0u8; 3 * 1024 * 1024]).unwrap();
    let limits = ImportLimits { personal_bytes: 2 * 1024 * 1024, ..ImportLimits::default() };
    let err = import_background_with(&f, &themes, &limits).unwrap_err().to_string();
    assert_eq!(err, "Fichier trop lourd (3 Mo). Le maximum est de 2 Mo.");
    assert!(leftovers(&themes).is_empty());
}

#[test]
fn une_extension_inconnue_ou_un_fichier_absent_est_refuse() {
    let root = tmp("ext");
    let themes = root.join("themes");
    let f = root.join("notes.txt");
    fs::write(&f, b"x").unwrap();
    assert_eq!(
        import_background(&f, &themes).unwrap_err().to_string(),
        "Ce type de fichier n'est pas pris en charge. Choisissez un pack .zip, une vidéo ou une image."
    );
    let none = root.join("sans-extension");
    fs::write(&none, b"x").unwrap();
    assert!(import_background(&none, &themes).is_err());
    let err = import_background(&root.join("absent.mp4"), &themes).unwrap_err().to_string();
    assert!(err.starts_with("Import impossible : "), "{err}");
    assert!(leftovers(&themes).is_empty());
}
