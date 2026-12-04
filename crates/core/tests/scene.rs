use studio_core::scene::{default_scenes, ItemKind, Transform};

#[test]
fn default_scenes_are_the_five_expected() {
    let scenes = default_scenes();
    let names: Vec<&str> = scenes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Démarrage", "Jeu", "Jeu + Webcam", "Webcam", "Fin"]);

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
        .any(|i| i.kind == ItemKind::Text("La session commence bientôt".into())));
    assert!(scenes[4]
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
