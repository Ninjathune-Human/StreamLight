//! Raccourci clavier global d'une scène (spec 2026-12-19) : validation, conversion au format du plugin,
//! unicité entre scènes et champ facultatif de `Scene`. Logique pure, sans Tauri ni Windows.

use studio_core::scene::{default_scenes, Scene};
use studio_core::shortcut::{conflict, normalize, registrations, to_plugin_format, Refusal};

fn scene(id: &str, name: &str, shortcut: Option<&str>) -> Scene {
    Scene { id: id.into(), name: name.into(), items: vec![], transition: None, shortcut: shortcut.map(str::to_string), game_muted: false }
}

#[test]
fn une_combinaison_avec_un_modificateur_et_une_touche_est_acceptee() {
    for (entree, attendu) in [
        ("Ctrl+Alt+Digit1", "Ctrl+Alt+Digit1"),
        ("Alt+KeyA", "Alt+KeyA"),
        ("Shift+F5", "Shift+F5"),
        ("Ctrl+Alt+Shift+Numpad7", "Ctrl+Alt+Shift+Numpad7"),
        ("Ctrl+ArrowUp", "Ctrl+ArrowUp"),
    ] {
        assert_eq!(normalize(entree), Ok(attendu.to_string()), "{entree}");
    }
}

#[test]
fn la_forme_enregistree_est_canonique_casse_et_ordre_des_modificateurs_sont_ramenes() {
    assert_eq!(normalize("ctrl+alt+digit1"), Ok("Ctrl+Alt+Digit1".into()));
    assert_eq!(normalize("Shift+Ctrl+KeyA"), Ok("Ctrl+Shift+KeyA".into()));
    assert_eq!(normalize("Shift+Alt+Ctrl+f7"), Ok("Ctrl+Alt+Shift+F7".into()));
    assert_eq!(normalize(" Ctrl + Alt + Digit1 "), Ok("Ctrl+Alt+Digit1".into()));
}

#[test]
fn une_touche_seule_est_acceptee() {
    for seule in ["KeyA", "Digit1", "Numpad1", "F5", "Space", "F13", "F24"] {
        assert_eq!(normalize(seule), Ok(seule.to_string()), "{seule}");
    }
    assert_eq!(normalize("F25"), Err(Refusal::UnknownKey));
    assert_eq!(normalize("Ctrl+F13"), Ok("Ctrl+F13".into()), "F13 accepte aussi un modificateur");
}

#[test]
fn la_touche_windows_et_les_combinaisons_reservees_restent_refusees_avec_ou_sans_modificateur() {
    assert_eq!(normalize("Meta"), Err(Refusal::WindowsKey));
    assert_eq!(normalize("Win+KeyA"), Err(Refusal::WindowsKey));
    assert_eq!(normalize("Alt+Tab"), Err(Refusal::Reserved));
    assert_eq!(normalize("Ctrl+Escape"), Err(Refusal::Reserved));
}

#[test]
fn la_touche_windows_est_toujours_refusee() {
    for w in ["Meta+KeyA", "Super+KeyA", "Win+KeyA", "Ctrl+Meta+Digit1", "Cmd+KeyA", "Ctrl+Alt+MetaLeft"] {
        assert_eq!(normalize(w), Err(Refusal::WindowsKey), "{w}");
    }
}

#[test]
fn les_combinaisons_reservees_par_windows_sont_refusees() {
    for r in ["Alt+Tab", "Alt+F4", "Alt+Escape", "Ctrl+Escape", "Alt+Space", "Ctrl+Shift+Escape", "shift+ctrl+escape"] {
        assert_eq!(normalize(r), Err(Refusal::Reserved), "{r}");
    }
    // Seule la combinaison exacte est réservée.
    for ok in ["Ctrl+Alt+Tab", "Alt+Shift+F4", "Ctrl+Alt+Escape", "Ctrl+Space", "Ctrl+Tab"] {
        assert!(normalize(ok).is_ok(), "{ok}");
    }
}

#[test]
fn une_forme_incorrecte_est_refusee() {
    for mauvaise in ["", "+", "Ctrl", "Ctrl+Alt", "Ctrl+Ctrl+KeyA", "Ctrl+KeyA+KeyB", "KeyA+Ctrl", "Ctrl++KeyA", "Ctrl+Alt+"] {
        assert_eq!(normalize(mauvaise), Err(Refusal::Malformed), "{mauvaise:?}");
    }
    for inconnue in ["Ctrl+IntlBackslash", "Ctrl+ContextMenu", "Ctrl+A", "Ctrl+é"] {
        assert_eq!(normalize(inconnue), Err(Refusal::UnknownKey), "{inconnue}");
    }
}

#[test]
fn la_conversion_au_format_du_plugin_met_les_modificateurs_en_minuscules_devant_la_touche() {
    assert_eq!(to_plugin_format("Ctrl+Alt+Digit1"), Ok("ctrl+alt+Digit1".into()));
    assert_eq!(to_plugin_format("Ctrl+Alt+Shift+KeyQ"), Ok("ctrl+alt+shift+KeyQ".into()));
    assert_eq!(to_plugin_format("Shift+F5"), Ok("shift+F5".into()));
    assert_eq!(to_plugin_format("F13"), Ok("F13".into()));
    assert_eq!(to_plugin_format("shift+ctrl+digit1"), Ok("ctrl+shift+Digit1".into()), "la forme enregistrée n'est pas exigée");
    assert_eq!(to_plugin_format("Alt+Tab"), Err(Refusal::Reserved));
    assert_eq!(to_plugin_format("KeyA"), Ok("KeyA".into()), "une touche seule n'a aucun modificateur");
}

#[test]
fn une_combinaison_deja_prise_par_une_autre_scene_est_signalee_avec_cette_scene() {
    let scenes = vec![scene("jeu", "Jeu", Some("Ctrl+Alt+Digit2")), scene("pause", "Pause", None), scene("fin", "Fin", Some("F14"))];
    assert_eq!(conflict(&scenes, "pause", "Ctrl+Alt+Digit2").map(|s| s.name.as_str()), Some("Jeu"));
    assert_eq!(conflict(&scenes, "pause", "ctrl+alt+digit2").map(|s| s.name.as_str()), Some("Jeu"), "comparée sous sa forme canonique");
    assert_eq!(conflict(&scenes, "jeu", "Ctrl+Alt+Digit2"), None, "une scène ne se fait pas concurrence à elle-même");
    assert_eq!(conflict(&scenes, "pause", "Ctrl+Alt+Digit3"), None);
    assert_eq!(conflict(&scenes, "pause", "F14").map(|s| s.id.as_str()), Some("fin"));
    assert_eq!(conflict(&scenes, "pause", "n'importe quoi"), None, "une forme invalide n'est en conflit avec rien");
}

#[test]
fn une_touche_seule_deja_prise_par_une_autre_scene_est_un_doublon() {
    let scenes = vec![scene("jeu", "Jeu", Some("KeyA")), scene("pause", "Pause", None)];
    assert_eq!(conflict(&scenes, "pause", "KeyA").map(|s| s.id.as_str()), Some("jeu"));
    assert_eq!(conflict(&scenes, "pause", "keya").map(|s| s.id.as_str()), Some("jeu"));
    assert_eq!(conflict(&scenes, "pause", "Ctrl+KeyA"), None, "avec un modificateur, ce n'est plus la même combinaison");
    let deux = vec![scene("a", "A", Some("KeyA")), scene("b", "B", Some("keya"))];
    assert_eq!(registrations(&deux).len(), 1, "la seconde scène ne reçoit pas le doublon");
}

#[test]
fn les_raccourcis_a_enregistrer_suivent_l_ordre_des_scenes_sans_doublon_ni_invalide() {
    let scenes = vec![
        scene("a", "A", Some("Ctrl+Alt+Digit1")),
        scene("b", "B", None),
        scene("c", "C", Some("ctrl+alt+digit1")),
        scene("d", "D", Some("Alt+Tab")),
        scene("e", "E", Some("Ctrl+IntlBackslash")),
        scene("f", "F", Some("F13")),
        scene("g", "G", Some("Shift+Ctrl+KeyW")),
    ];
    let r: Vec<(String, String)> = registrations(&scenes).into_iter().map(|r| (r.scene_id, r.plugin)).collect();
    assert_eq!(
        r,
        vec![
            ("a".to_string(), "ctrl+alt+Digit1".to_string()),
            ("f".to_string(), "F13".to_string()),
            ("g".to_string(), "ctrl+shift+KeyW".to_string()),
        ],
        "le premier doublon garde la combinaison, les formes invalides sont écartées"
    );
}

#[test]
fn les_scenes_livrees_n_ont_aucun_raccourci() {
    assert!(default_scenes().iter().all(|s| s.shortcut.is_none()));
    assert!(registrations(&default_scenes()).is_empty());
}
