// Témoin de compilation d'un effet : logique pure (fichiers dans un dossier temporaire), sans libobs.
//  - premier démarrage : pas de témoin, on compile et le témoin existe pendant la compilation ;
//  - compilation terminée : le témoin est effacé ;
//  - compilation interrompue (témoin retrouvé) : pas de compilation cette session, témoin effacé ;
//  - démarrage d'après : on réessaie.

use std::path::PathBuf;
use studio_engine::shader_state::{witness_close, witness_file, witness_open, CompileGate};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-temoin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn sans_temoin_on_compile_et_le_temoin_vit_pendant_la_compilation() {
    let dir = tmp("go");
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Go);
    assert!(witness_file(&dir, "faisceau").is_file(), "le témoin est écrit avant la compilation (dossier créé au besoin)");
    witness_close(&dir, "faisceau");
    assert!(!witness_file(&dir, "faisceau").exists(), "le témoin est effacé après la compilation");
}

#[test]
fn un_temoin_retrouve_interdit_la_compilation_de_cette_session_puis_s_efface() {
    let dir = tmp("interrompu");
    // Session 1 : la compilation ne se termine jamais (plantage) : le témoin reste.
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Go);
    // Session 2 : témoin retrouvé, pas de compilation, témoin effacé.
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Interrupted);
    assert!(!witness_file(&dir, "faisceau").exists(), "le témoin est effacé pour réessayer ensuite");
    // Session 3 : on réessaie.
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Go);
    witness_close(&dir, "faisceau");
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Go, "après une compilation réussie, rien n'est bloqué");
    witness_close(&dir, "faisceau");
}

#[test]
fn chaque_effet_a_son_temoin() {
    let dir = tmp("deux");
    assert_eq!(witness_open(&dir, "faisceau"), CompileGate::Go);
    assert_eq!(witness_open(&dir, "autre"), CompileGate::Go, "le témoin de faisceau ne bloque pas un autre effet");
    assert_ne!(witness_file(&dir, "faisceau"), witness_file(&dir, "autre"));
    witness_close(&dir, "faisceau");
    witness_close(&dir, "autre");
}

#[test]
fn fermer_un_temoin_absent_est_sans_effet_et_un_dossier_impossible_ne_bloque_pas() {
    let dir = tmp("absent");
    witness_close(&dir, "faisceau");
    // Un « dossier » qui est en fait un fichier : l'écriture du témoin échoue, la compilation est tentée quand même.
    let fichier = tmp("fichier");
    std::fs::write(&fichier, b"x").unwrap();
    assert_eq!(witness_open(&fichier, "faisceau"), CompileGate::Go);
    let _ = std::fs::remove_file(&fichier);
}
