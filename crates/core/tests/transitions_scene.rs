//! Les trois transitions de scène du thème Faisceau livrées dans `transitions/` : Rubans, Vent de sable, Éclat de soleil.
//! Même modèle de manifeste que la transition Faisceau (render shader, effet faisceau), 1600 ms, coupe à 800 ms.

use std::path::PathBuf;
use studio_core::transition::{load_catalog, load_transition};

fn racine() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../transitions")
}

#[test]
fn les_trois_transitions_sont_des_transitions_shader_de_1600_ms_coupees_a_800_ms() {
    for (id, nom) in [("rubans", "Rubans"), ("sable", "Vent de sable"), ("lumiere", "Éclat de soleil")] {
        let t = load_transition(&racine().join(id)).unwrap_or_else(|e| panic!("{id} : {e}"));
        assert_eq!(t.id, id);
        assert_eq!(t.name, nom);
        assert_eq!(t.shader(), Some("faisceau"), "{id}");
        assert_eq!((t.duration_ms, t.cut_ms), (1600, 800), "{id}");
        assert!(t.poster.as_ref().is_some_and(|p| p.is_file()), "{id} : affiche absente");
    }
}

#[test]
fn le_catalogue_les_contient_avec_faisceau_et_les_videos() {
    let mut log = Vec::new();
    let c = load_catalog(&[racine()], &mut log);
    let ids: Vec<&str> = c.iter().map(|t| t.id.as_str()).collect();
    for id in ["faisceau", "rubans", "sable", "lumiere", "tuiles", "briques"] {
        assert!(ids.contains(&id), "{id} manque : {ids:?} {log:?}");
    }
}
