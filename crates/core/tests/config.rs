use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use studio_core::config::{Config, ConfigError};

static N: AtomicUsize = AtomicUsize::new(0);

fn temp_dir() -> PathBuf {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!("obs-leger-config-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample() -> Config {
    Config {
        client_id: "abc123clientid".to_string(),
        channel_login: "ninjathune".to_string(),
    }
}

#[test]
fn aller_retour() {
    let d = temp_dir();
    let p = d.join("config.json");
    sample().save_to(&p).unwrap();
    assert_eq!(Config::load_from(&p).unwrap(), Some(sample()));
}

#[test]
fn fichier_absent_donne_none() {
    let d = temp_dir();
    assert_eq!(Config::load_from(&d.join("absent.json")).unwrap(), None);
}

#[test]
fn sauvegarde_cree_les_dossiers_parents() {
    let d = temp_dir();
    let p = d.join("a").join("b").join("config.json");
    sample().save_to(&p).unwrap();
    assert!(p.is_file());
}

#[test]
fn sauvegarde_atomique_sans_fichier_temporaire() {
    let d = temp_dir();
    let p = d.join("config.json");
    sample().save_to(&p).unwrap();
    let mut autre = sample();
    autre.channel_login = "autre".to_string();
    autre.save_to(&p).unwrap();
    let noms: Vec<String> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(noms, vec!["config.json".to_string()], "aucun fichier temporaire ne doit rester");
    assert_eq!(Config::load_from(&p).unwrap(), Some(autre));
}

#[test]
fn fichier_corrompu_donne_erreur_nommant_le_chemin() {
    let d = temp_dir();
    let p = d.join("config.json");
    std::fs::write(&p, "{ pas du json").unwrap();
    let err = Config::load_from(&p).unwrap_err();
    assert!(matches!(err, ConfigError::Corrupt { .. }), "{err:?}");
    assert!(err.to_string().contains(&p.display().to_string()), "{err}");
}

#[test]
fn erreur_de_valeur_ne_recopie_pas_le_contenu() {
    let d = temp_dir();
    let p = d.join("config.json");
    std::fs::write(&p, r#"{"client_id": "SECRETVALUE", "channel_login": 12}"#).unwrap();
    let err = Config::load_from(&p).unwrap_err();
    assert!(!format!("{err} {err:?}").contains("SECRETVALUE"));
}

#[test]
fn identifiant_de_chaine_normalise_au_chargement() {
    let d = temp_dir();
    let p = d.join("config.json");
    std::fs::write(&p, r#"{"client_id":"abc","channel_login":"  NinjaThune \n"}"#).unwrap();
    let c = Config::load_from(&p).unwrap().unwrap();
    assert_eq!(c.channel_login, "ninjathune");
}

#[test]
fn client_id_vide_refuse_a_la_sauvegarde() {
    let d = temp_dir();
    let p = d.join("config.json");
    for vide in ["", "   "] {
        let c = Config { client_id: vide.to_string(), channel_login: "x".to_string() };
        let err = c.save_to(&p).unwrap_err();
        assert!(matches!(err, ConfigError::EmptyClientId), "{err:?}");
    }
    assert!(!p.exists(), "rien ne doit être écrit");
}

#[test]
fn chemin_par_defaut_se_termine_par_obs_leger_config_json() {
    if let Some(p) = Config::default_path() {
        assert!(p.ends_with(PathBuf::from("obs-leger").join("config.json")), "{p:?}");
    }
}

#[test]
fn le_fichier_ne_contient_que_les_deux_champs() {
    let d = temp_dir();
    let p = d.join("config.json");
    sample().save_to(&p).unwrap();
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let mut cles: Vec<&String> = v.as_object().unwrap().keys().collect();
    cles.sort();
    assert_eq!(cles, ["channel_login", "client_id"]);
}

#[test]
fn sauvegardes_concurrentes_laissent_un_fichier_valide_sans_temporaire() {
    let d = temp_dir();
    let p = d.join("config.json");
    let handles: Vec<_> = (0..4)
        .map(|i| {
            let p = p.clone();
            std::thread::spawn(move || {
                for j in 0..25 {
                    let c = Config { client_id: format!("id{i}"), channel_login: format!("c{j}") };
                    c.save_to(&p).unwrap();
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert!(Config::load_from(&p).unwrap().is_some());
    let noms: Vec<String> = std::fs::read_dir(&d)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(noms, vec!["config.json".to_string()]);
}
