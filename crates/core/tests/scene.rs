use studio_core::scene::{default_scenes, ItemKind, Transform};

#[test]
fn default_scenes_are_the_six_expected() {
    let scenes = default_scenes();
    let names: Vec<&str> = scenes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Pause", "Fin"]);

    let jeu = &scenes[1];
    assert_eq!(jeu.items.len(), 1);
    assert_eq!(jeu.items[0].kind, ItemKind::Screen);
    assert_eq!(jeu.items[0].transform, Transform { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });

    let webcam = &scenes[3];
    assert_eq!(webcam.items.len(), 1);
    assert_eq!(webcam.items[0].kind, ItemKind::Webcam);

    let mixte = &scenes[2];
    assert_eq!(mixte.items.len(), 2);
    assert_eq!(mixte.items[1].kind, ItemKind::Webcam);
    assert_eq!(
        mixte.items[1].transform,
        Transform { x: 0.72, y: 0.70, w: 0.26, h: 0.26 }
    );

    let start = &scenes[0];
    assert!(start.items.iter().any(|i| matches!(i.kind, ItemKind::Countdown(_))));
    assert!(start
        .items
        .iter()
        .any(|i| i.kind == ItemKind::Text("Le direct commence bientôt".into())));
    assert!(scenes[5]
        .items
        .iter()
        .any(|i| i.kind == ItemKind::Text("Merci d'avoir regardé".into())));
}

#[test]
fn transform_is_clamped_inside_frame() {
    let t = Transform { x: 0.9, y: -0.2, w: 0.5, h: 1.5 }.clamped();
    assert!(t.x >= 0.0 && t.y >= 0.0);
    assert!(t.w <= 1.0 && t.h <= 1.0);
    assert!(t.x + t.w <= 1.0 && t.y + t.h <= 1.0);
    let ok = Transform { x: 0.1, y: 0.1, w: 0.5, h: 0.5 };
    assert_eq!(ok.clamped(), ok);
}

#[test]
fn les_comptes_a_rebours_par_defaut_durent_cinq_minutes() {
    use std::time::Duration;
    use studio_core::scene::{default_scenes, ItemKind};
    let durations: Vec<Duration> = default_scenes()
        .iter()
        .flat_map(|s| s.items.iter())
        .filter_map(|i| if let ItemKind::Countdown(c) = &i.kind { Some(c.duration) } else { None })
        .collect();
    assert_eq!(durations, vec![Duration::from_secs(300); 2], "Démarrage et Pause");
}

#[test]
fn la_migration_ajoute_pause_et_fonds_sans_rien_toucher_d_autre() {
    use studio_core::scene::{migrate_v1_to_v2, Scene, SceneItem};
    let plain = |name: &str, kind: ItemKind| Scene {
        transition: None,
        shortcut: None,
        game_muted: false,
        id: String::new(),
        name: name.into(),
        items: vec![SceneItem { kind, transform: Transform::FULL, mirror: false, visible: true }],
    };
    let mut scenes = vec![
        plain("Démarrage", ItemKind::Text("Mon titre".into())),
        plain("Jeu", ItemKind::Screen),
        plain("Fin", ItemKind::Text("Au revoir".into())),
    ];
    assert!(migrate_v1_to_v2(&mut scenes));
    let names: Vec<&str> = scenes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Pause", "Fin"]);
    // Le fond est ajouté en bas, le contenu de l'utilisateur est intact, Jeu n'est pas touché.
    assert!(matches!(scenes[0].items[0].kind, ItemKind::Background { .. }));
    assert_eq!(scenes[0].items[1].kind, ItemKind::Text("Mon titre".into()));
    assert_eq!(scenes[1].items.len(), 1);
    assert!(matches!(scenes[3].items[0].kind, ItemKind::Background { .. }));
    assert_eq!(scenes[3].items[1].kind, ItemKind::Text("Au revoir".into()));
    // Une seconde passe ne change plus rien.
    assert!(!migrate_v1_to_v2(&mut scenes));
}

#[test]
fn les_scenes_livrees_ont_un_identifiant_fixe_et_valide() {
    use studio_core::scene::is_valid_scene_id;
    let ids: Vec<String> = default_scenes().into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["demarrage", "jeu", "jeu-webcam", "webcam", "pause", "fin"]);
    assert!(ids.iter().all(|i| is_valid_scene_id(i)));
}

#[test]
fn un_identifiant_valide_est_court_et_sans_caractere_special() {
    use studio_core::scene::is_valid_scene_id;
    for bon in ["a", "jeu-2", "0f3a9c"] {
        assert!(is_valid_scene_id(bon), "{bon}");
    }
    for mauvais in ["", "Jeu", "a b", "a/b", "a_b", "é", &"x".repeat(41)] {
        assert!(!is_valid_scene_id(mauvais), "{mauvais}");
    }
}

#[test]
fn ensure_ids_complete_sans_toucher_aux_identifiants_existants() {
    use studio_core::scene::{ensure_ids, Scene};
    let s = |id: &str, name: &str| Scene { id: id.into(), name: name.into(), items: vec![], transition: None, shortcut: None, game_muted: false };
    let mut scenes = vec![s("", "Jeu"), s("mien", "Ma scène"), s("", "Autre"), s("mien", "Doublon"), s("Majuscule", "Fin")];
    let mut n = 0;
    let changed = ensure_ids(&mut scenes, || {
        n += 1;
        format!("neuf-{n}")
    });
    assert!(changed);
    let ids: Vec<&str> = scenes.iter().map(|s| s.id.as_str()).collect();
    // « Jeu » et « Fin » retrouvent leur identifiant fixe, « mien » reste au premier, les autres sont tirés.
    assert_eq!(ids, ["jeu", "mien", "neuf-1", "neuf-2", "fin"]);
    // Un second passage ne change plus rien : les identifiants sont stables.
    assert!(!ensure_ids(&mut scenes, || unreachable!()));
}

#[test]
fn ensure_ids_ne_reprend_pas_un_identifiant_fixe_deja_pris() {
    use studio_core::scene::{ensure_ids, Scene};
    let s = |id: &str, name: &str| Scene { id: id.into(), name: name.into(), items: vec![], transition: None, shortcut: None, game_muted: false };
    // Une scène de l'utilisateur a déjà pris « jeu » : la scène « Jeu » reçoit un identifiant tiré.
    let mut scenes = vec![s("jeu", "Autre nom"), s("", "Jeu")];
    ensure_ids(&mut scenes, || "tire".into());
    assert_eq!(scenes[0].id, "jeu");
    assert_eq!(scenes[1].id, "tire");
}
