//! Enchaînement entre compositions du thème Faisceau (Rubans, Vent de sable, Éclat de soleil) : identifiants,
//! valeur donnée au shader, enregistrement dans un fichier voisin des scènes, et mode du volet des transitions.

use std::fs;
use std::path::PathBuf;
use studio_core::shader::{load_chain, save_chain, transition_mode, Chain};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sl-chain-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn les_trois_enchainements_ont_un_identifiant_et_une_valeur_de_shader() {
    assert_eq!(Chain::default(), Chain::Rubans, "Rubans est le choix par défaut");
    let vus: Vec<(&str, i64)> = Chain::ALL.iter().map(|c| (c.id(), c.shader_value())).collect();
    assert_eq!(vus, [("rubans", 0), ("sable", 1), ("lumiere", 2)]);
    for c in Chain::ALL {
        assert_eq!(Chain::parse(c.id()), Some(c));
    }
    assert_eq!(Chain::parse("inconnu"), None);
    assert_eq!(Chain::parse(""), None);
    assert_eq!(Chain::parse("Rubans"), None, "les identifiants sont en minuscules");
}

#[test]
fn le_choix_est_enregistre_puis_relu() {
    let dir = tmp("rw");
    let path = dir.join("enchainement.json");
    assert_eq!(load_chain(&path), Chain::Rubans, "fichier absent : Rubans");
    for c in Chain::ALL {
        save_chain(&path, c).unwrap();
        assert_eq!(load_chain(&path), c);
    }
    let texte = fs::read_to_string(&path).unwrap();
    assert!(texte.contains("\"lumiere\""), "{texte}");
}

#[test]
fn un_fichier_illisible_ou_inconnu_redonne_rubans_sans_paniquer() {
    let dir = tmp("bad");
    let path = dir.join("enchainement.json");
    for contenu in ["", "pas du json", "{}", r#"{"chain":"magie"}"#, r#"{"chain":3}"#, "[1,2]", "null"] {
        fs::write(&path, contenu).unwrap();
        assert_eq!(load_chain(&path), Chain::Rubans, "{contenu:?}");
    }
}

#[test]
fn ecrire_dans_un_dossier_absent_le_cree() {
    let dir = tmp("mkdir");
    let path = dir.join("sous/dossier/enchainement.json");
    save_chain(&path, Chain::Sable).unwrap();
    assert_eq!(load_chain(&path), Chain::Sable);
}

#[test]
fn chaque_transition_de_scene_a_son_mode_de_shader() {
    assert_eq!(transition_mode("faisceau"), 3);
    assert_eq!(transition_mode("rubans"), 4);
    assert_eq!(transition_mode("sable"), 5);
    assert_eq!(transition_mode("lumiere"), 6);
    assert_eq!(transition_mode("inconnue"), 3, "repli : le volet Faisceau d'origine");
}
