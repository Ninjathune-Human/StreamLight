//! Transition « Glissement » : logique pure (correspondance, bords, phases, courbes, reprise).

use std::time::{Duration, SystemTime};
use studio_core::scene::{default_scenes, ItemKind, Scene, SceneItem, Transform};
use studio_core::slide::*;

fn t0() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)
}
fn at(ms: u64) -> SystemTime {
    t0() + Duration::from_millis(ms)
}
fn scene(name: &str) -> Scene {
    default_scenes().into_iter().find(|s| s.name == name).unwrap()
}
fn tr(x: f32, y: f32, w: f32, h: f32) -> Transform {
    Transform { x, y, w, h }
}
fn item(kind: ItemKind, t: Transform, visible: bool, mirror: bool) -> SceneItem {
    SceneItem { kind, transform: t, mirror, visible }
}
fn custom(name: &str, items: Vec<SceneItem>) -> Scene {
    Scene { id: name.into(), name: name.into(), items, transition: None, shortcut: None, game_muted: false }
}
fn frames_of(steps: &[Step]) -> Vec<Frame> {
    steps.iter().filter_map(|s| if let Step::Frames(f) = s { Some(f.clone()) } else { None }).flatten().collect()
}
fn cut_of(steps: &[Step]) -> Option<(String, Vec<Frame>)> {
    steps.iter().find_map(|s| if let Step::Cut { scene, start } = s { Some((scene.clone(), start.clone())) } else { None })
}
const WEBCAM: Transform = Transform { x: 0.72, y: 0.70, w: 0.26, h: 0.26 };

#[test]
fn le_bord_le_plus_proche_est_celui_du_centre() {
    assert_eq!(nearest_edge(WEBCAM), Edge::Right);
    assert_eq!(nearest_edge(tr(0.0, 0.4, 0.2, 0.2)), Edge::Left);
    assert_eq!(nearest_edge(tr(0.4, 0.0, 0.2, 0.2)), Edge::Top);
    assert_eq!(nearest_edge(tr(0.4, 0.8, 0.2, 0.2)), Edge::Bottom);
    // Plein cadre : égalité, ordre fixe gauche d'abord.
    assert_eq!(nearest_edge(Transform::FULL), Edge::Left);
}

#[test]
fn hors_cadre_garde_la_taille_et_touche_le_bord() {
    assert_eq!(offscreen(WEBCAM, Edge::Right), tr(1.0, 0.70, 0.26, 0.26));
    assert_eq!(offscreen(WEBCAM, Edge::Left), tr(-0.26, 0.70, 0.26, 0.26));
    assert_eq!(offscreen(WEBCAM, Edge::Top), tr(0.72, -0.26, 0.26, 0.26));
    assert_eq!(offscreen(WEBCAM, Edge::Bottom), tr(0.72, 1.0, 0.26, 0.26));
}

#[test]
fn les_courbes_sont_cubiques_et_exactes_aux_bornes() {
    assert_eq!(ease_in(0.0), 0.0);
    assert_eq!(ease_in(1.0), 1.0);
    assert!((ease_in(0.5) - 0.125).abs() < 1e-6);
    assert_eq!(ease_out(0.0), 0.0);
    assert_eq!(ease_out(1.0), 1.0);
    assert!((ease_out(0.5) - 0.875).abs() < 1e-6);
    // Bornées : jamais hors de 0..1.
    assert_eq!(ease_in(-1.0), 0.0);
    assert_eq!(ease_out(2.0), 1.0);
}

#[test]
fn lerp_est_exact_aux_extremites() {
    let a = tr(0.1, 0.2, 0.3, 0.4);
    let b = tr(0.7, 0.35, 0.123_456, 0.9);
    assert_eq!(lerp(a, b, 0.0), a);
    assert_eq!(lerp(a, b, 1.0), b);
    let m = lerp(a, b, 0.5);
    assert!((m.x - 0.4).abs() < 1e-6 && (m.w - (0.3 + 0.123_456) / 2.0).abs() < 1e-6);
}

#[test]
fn les_pieces_ignorent_les_masques_et_le_reste_et_renumerotent() {
    let s = custom(
        "S",
        vec![
            item(ItemKind::Text("t".into()), Transform::FULL, true, false),
            item(ItemKind::Screen, Transform::FULL, false, false),
            item(ItemKind::Webcam, WEBCAM, true, true),
            item(ItemKind::Screen, tr(0.0, 0.0, 0.5, 0.5), true, false),
        ],
    );
    let p = pieces(&s);
    // Index dans la liste des éléments VISIBLES (celle que reçoit le moteur) : texte 0, webcam 1, écran 2.
    assert_eq!(p.len(), 2);
    assert_eq!((p[0].index, p[0].kind, p[0].mirror), (1, PieceKind::Webcam, true));
    assert_eq!((p[1].index, p[1].kind), (2, PieceKind::Screen));
}

#[test]
fn la_correspondance_se_fait_par_type_et_par_rang() {
    let a = custom("A", vec![item(ItemKind::Screen, Transform::FULL, true, false), item(ItemKind::Screen, tr(0.0, 0.0, 0.3, 0.3), true, false), item(ItemKind::Webcam, WEBCAM, true, false)]);
    let b = custom("B", vec![item(ItemKind::Webcam, tr(0.0, 0.0, 0.2, 0.2), true, false), item(ItemKind::Screen, tr(0.1, 0.1, 0.8, 0.8), true, false)]);
    let m = matching(&pieces(&a), &pieces(&b));
    // Premier écran de A avec le premier (seul) écran de B, webcam avec webcam ; le second écran de A reste seul.
    assert_eq!(m, vec![(0, 1), (2, 0)]);
}

#[test]
fn jeu_vers_jeu_webcam_la_webcam_entre_sans_sortie() {
    let (a, b) = (scene("Jeu"), scene("Jeu + Webcam"));
    let mut s = Slide::default();
    let steps = s.begin(&a, &b, at(0));
    // Rien ne sort : la phase de sortie est sautée, coupe immédiate.
    let (name, start) = cut_of(&steps).expect("coupe immédiate");
    assert_eq!(name, "Jeu + Webcam");
    assert_eq!(start.len(), 2);
    assert_eq!(start[0], Frame { index: 0, rect: Transform::FULL }, "l'écran part de sa position dans A");
    assert_eq!(start[1], Frame { index: 1, rect: offscreen(WEBCAM, Edge::Right) }, "la webcam part hors cadre");
    assert!(s.is_active());
    // Entrée de 350 ms, décélération : à 175 ms, 87,5 % du chemin.
    let f = frames_of(&s.poll(at(175)));
    let cam = f.iter().find(|f| f.index == 1).unwrap().rect;
    let from = offscreen(WEBCAM, Edge::Right);
    assert!((cam.x - (from.x + (WEBCAM.x - from.x) * 0.875)).abs() < 1e-5, "{cam:?}");
    // Fin exacte sur les positions enregistrées, puis plus rien.
    let f = frames_of(&s.poll(at(350)));
    assert!(f.contains(&Frame { index: 1, rect: WEBCAM }));
    assert!(f.contains(&Frame { index: 0, rect: Transform::FULL }));
    assert!(!s.is_active());
    assert!(s.poll(at(400)).is_empty());
}

#[test]
fn jeu_webcam_vers_jeu_la_webcam_sort_puis_coupe() {
    let (a, b) = (scene("Jeu + Webcam"), scene("Jeu"));
    let mut s = Slide::default();
    assert!(s.begin(&a, &b, at(0)).is_empty(), "pas de coupe tout de suite : la webcam doit sortir");
    assert!(s.is_active());
    // Sortie de 250 ms, accélération : à 125 ms, 12,5 % du chemin vers le bord droit.
    let f = frames_of(&s.poll(at(125)));
    assert_eq!(f.len(), 1);
    let to = offscreen(WEBCAM, Edge::Right);
    assert_eq!(f[0].index, 1);
    assert!((f[0].rect.x - (WEBCAM.x + (to.x - WEBCAM.x) * 0.125)).abs() < 1e-5);
    assert!(cut_of(&s.poll(at(249))).is_none());
    // À 250 ms : coupe vers Jeu, l'écran garde sa place (A et B l'ont plein cadre).
    let steps = s.poll(at(250));
    let (name, start) = cut_of(&steps).expect("coupe");
    assert_eq!(name, "Jeu");
    assert_eq!(start, vec![Frame { index: 0, rect: Transform::FULL }]);
    // L'entrée de B ne bouge plus rien d'autre : fin exacte.
    let f = frames_of(&s.poll(at(250 + 350)));
    assert_eq!(f, vec![Frame { index: 0, rect: Transform::FULL }]);
    assert!(!s.is_active());
}

#[test]
fn les_elements_communs_se_deforment_de_a_vers_b() {
    let a = custom("A", vec![item(ItemKind::Webcam, tr(0.0, 0.0, 0.2, 0.2), true, false)]);
    let b = custom("B", vec![item(ItemKind::Webcam, tr(0.5, 0.5, 0.4, 0.4), true, false)]);
    let mut s = Slide::default();
    let (_, start) = cut_of(&s.begin(&a, &b, at(0))).unwrap();
    assert_eq!(start, vec![Frame { index: 0, rect: tr(0.0, 0.0, 0.2, 0.2) }]);
    let f = frames_of(&s.poll(at(175)));
    let r = f[0].rect;
    assert!((r.x - 0.4375).abs() < 1e-5 && (r.w - (0.2 + 0.2 * 0.875)).abs() < 1e-5, "{r:?}");
    assert_eq!(frames_of(&s.poll(at(350)))[0].rect, tr(0.5, 0.5, 0.4, 0.4));
}

#[test]
fn les_autres_elements_ne_sont_pas_animes() {
    let a = scene("Pause");
    let b = scene("Jeu");
    let mut s = Slide::default();
    // Pause n'a ni écran ni webcam : rien ne sort ; Jeu : l'écran entre depuis son bord.
    let (_, start) = cut_of(&s.begin(&a, &b, at(0))).unwrap();
    assert_eq!(start.len(), 1);
    assert_eq!(start[0].rect, offscreen(Transform::FULL, Edge::Left));
    // Sans aucune pièce de part et d'autre : coupe sans animation.
    let mut s = Slide::default();
    let steps = s.begin(&scene("Pause"), &scene("Fin"), at(0));
    assert_eq!(cut_of(&steps).unwrap().1, vec![]);
    assert!(!s.is_active());
}

#[test]
fn un_element_masque_compte_comme_absent() {
    let a = custom("A", vec![item(ItemKind::Screen, Transform::FULL, true, false), item(ItemKind::Webcam, WEBCAM, false, false)]);
    let b = scene("Jeu + Webcam");
    let mut s = Slide::default();
    let (_, start) = cut_of(&s.begin(&a, &b, at(0))).unwrap();
    // La webcam masquée de A n'existe pas : elle entre depuis le bord, elle ne se déforme pas.
    assert_eq!(start[1].rect, offscreen(WEBCAM, Edge::Right));
}

#[test]
fn le_miroir_est_porte_par_la_piece() {
    let b = custom("B", vec![item(ItemKind::Webcam, WEBCAM, true, true)]);
    assert!(pieces(&b)[0].mirror);
}

#[test]
fn nouvelle_demande_pendant_la_sortie_repart_de_la_position_affichee() {
    let a = scene("Jeu + Webcam");
    let b = scene("Jeu");
    let c = scene("Jeu + Webcam");
    let mut s = Slide::default();
    s.begin(&a, &b, at(0));
    let shown = frames_of(&s.poll(at(150)))[0].rect;
    // Retour vers A (ou une scène identique) à 150 ms : tout correspond, coupe immédiate sans saut.
    let steps = s.begin(&a, &c, at(150));
    let (name, start) = cut_of(&steps).expect("coupe immédiate");
    assert_eq!(name, "Jeu + Webcam");
    let cam = start.iter().find(|f| f.index == 1).unwrap().rect;
    assert!((cam.x - shown.x).abs() < 1e-6 && (cam.y - shown.y).abs() < 1e-6, "pas de saut : {cam:?} vs {shown:?}");
    // L'entrée finit exactement sur les positions enregistrées.
    let f = frames_of(&s.poll(at(150 + 350)));
    assert!(f.contains(&Frame { index: 1, rect: WEBCAM }));
    assert!(!s.is_active());
}

#[test]
fn nouvelle_demande_pendant_l_entree_repart_de_la_position_affichee() {
    let (a, b) = (scene("Jeu"), scene("Jeu + Webcam"));
    let mut s = Slide::default();
    s.begin(&a, &b, at(0));
    let shown = frames_of(&s.poll(at(100)))
        .iter()
        .find(|f| f.index == 1)
        .unwrap()
        .rect;
    // B est à l'antenne, la webcam est en chemin ; on demande Jeu : la webcam doit sortir DEPUIS sa position affichée.
    let steps = s.begin(&b, &a, at(100));
    assert!(steps.is_empty(), "la webcam sort : pas de coupe immédiate");
    let f = frames_of(&s.poll(at(100 + 1)));
    let cam = f.iter().find(|f| f.index == 1).unwrap().rect;
    // 1 ms après le départ de la sortie (accélération) : quasiment à la position affichée.
    assert!((cam.x - shown.x).abs() < 0.01 && (cam.y - shown.y).abs() < 0.01, "{cam:?} vs {shown:?}");
    // Le bord est choisi d'après le centre affiché.
    let (name, _) = cut_of(&s.poll(at(100 + 250))).unwrap();
    assert_eq!(name, "Jeu");
}

#[test]
fn deux_demandes_avant_la_coupe_gardent_la_derniere_cible() {
    let a = scene("Jeu + Webcam");
    let mut s = Slide::default();
    s.begin(&a, &scene("Jeu"), at(0));
    s.poll(at(50));
    s.begin(&a, &scene("Webcam"), at(50));
    let (name, _) = cut_of(&s.poll(at(50 + 250))).unwrap();
    assert_eq!(name, "Webcam");
    // La sortie du Jeu de A n'est pas rejouée deux fois : une seule coupe.
    assert!(cut_of(&s.poll(at(1000))).is_none());
}

#[test]
fn l_annulation_rend_les_positions_enregistrees_de_la_scene_a_l_antenne() {
    let a = scene("Jeu + Webcam");
    let mut s = Slide::default();
    s.begin(&a, &scene("Jeu"), at(0));
    s.poll(at(100));
    let f = s.cancel(&a);
    assert!(f.contains(&Frame { index: 1, rect: WEBCAM }));
    assert!(f.contains(&Frame { index: 0, rect: Transform::FULL }));
    assert!(!s.is_active());
    assert!(s.cancel(&a).is_empty(), "rien à rétablir quand rien ne bouge");
}

#[test]
fn des_appels_tres_espaces_coupent_puis_finissent() {
    let (a, b) = (scene("Jeu + Webcam"), scene("Jeu"));
    let mut s = Slide::default();
    s.begin(&a, &b, at(0));
    let steps = s.poll(at(5_000));
    assert_eq!(cut_of(&steps).unwrap().0, "Jeu");
    s.poll(at(10_000));
    assert!(!s.is_active());
}
