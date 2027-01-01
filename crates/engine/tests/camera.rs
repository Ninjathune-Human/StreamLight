use studio_core::scene::{ItemKind, Scene, SceneItem, Transform};
use studio_engine::camera::{CameraBusy, CameraDevice, CameraStep, SharedCamera};
use studio_engine::{FakeEngine, StreamEngine};

fn scene(name: &str, webcam: bool) -> Scene {
    let items = if webcam {
        vec![SceneItem { kind: ItemKind::Webcam, transform: Transform { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, mirror: false, visible: true }]
    } else {
        Vec::new()
    };
    Scene { id: String::new(), name: name.to_string(), items, transition: None, shortcut: None, game_muted: false }
}

#[test]
fn une_camera_directshow_refuse_une_seconde_ouverture() {
    let mut cam = CameraDevice::default();
    cam.open("Jeu + Webcam").unwrap();
    assert_eq!(cam.open("Webcam"), Err(CameraBusy { held_by: "Jeu + Webcam".to_string() }));
    cam.close();
    cam.open("Webcam").unwrap();
    assert_eq!(cam.opens(), 2);
}

#[test]
fn une_source_par_scene_echouerait_mais_la_source_partagee_ne_rouvre_jamais_la_camera() {
    // Ancien comportement : chaque scène ouvre sa propre source, la seconde est refusée.
    let mut cam = CameraDevice::default();
    cam.open("Jeu + Webcam").unwrap();
    assert!(cam.open("Webcam").is_err(), "deux sources sur la même caméra : image noire");

    // Comportement actuel : la première demande ouvre, les suivantes réutilisent.
    let mut shared = SharedCamera::default();
    assert_eq!(shared.request(), CameraStep::Open);
    assert_eq!(shared.request(), CameraStep::Reuse);
    shared.failed();
    assert_eq!(shared.request(), CameraStep::Open, "une ouverture échouée est retentée");
}

#[test]
fn passer_de_scene_en_scene_garde_une_seule_ouverture_de_la_camera() {
    let mut e = FakeEngine::new();
    for name in ["Jeu + Webcam", "Webcam", "Jeu + Webcam", "Webcam"] {
        e.apply_scene(&scene(name, true)).unwrap();
    }
    e.apply_scene(&scene("Fin", false)).unwrap();
    e.apply_scene(&scene("Webcam", true)).unwrap();
    assert_eq!(e.camera_opens(), 1, "la caméra n'est ouverte qu'une fois pour toutes les scènes");
    e.set_webcam_device(Some("Facecam corrigée (Caméra virtuelle Windows)".to_string())).unwrap();
    assert_eq!(e.camera_opens(), 1, "changer de caméra ne rouvre rien côté simulation");
}
