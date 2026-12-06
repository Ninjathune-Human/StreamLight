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
        name: name.into(),
        items: vec![SceneItem { kind, transform: Transform::FULL, mirror: false }],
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
