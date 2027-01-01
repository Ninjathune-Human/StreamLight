//! Textes de la vidéo : image dessinée par le moteur de texte de StreamLight (cosmic-text et tiny-skia), posée telle
//! quelle à l'antenne. Remplace les tests de l'ancienne source de texte de Windows.

use studio_core::countdown::Countdown;
use studio_core::scene::{ItemKind, Scene, SceneItem, Transform};
use studio_core::text_style::{TextBody, TextStyle, DEFAULT_FONT};
use studio_engine::text::{effective_style, text_frame, write_text_png, MAX_FONT_PX, MIN_FONT_PX, TEXT_FACE};
use studio_engine::{FakeEngine, StreamEngine};

fn renderer() -> studio_chat_render::TextRenderer {
    studio_chat_render::TextRenderer::with_embedded_fonts_only()
}

fn scene_with(items: Vec<SceneItem>) -> Scene {
    Scene { id: "t".into(), name: "T".into(), items, transition: None, shortcut: None, game_muted: false }
}

fn text_item(text: &str, style: TextStyle, t: Transform) -> SceneItem {
    SceneItem { kind: ItemKind::Text(TextBody { text: text.into(), style }), transform: t, mirror: false, visible: true }
}

#[test]
fn la_police_par_defaut_est_celle_de_la_spec() {
    assert_eq!(TEXT_FACE, DEFAULT_FONT);
    assert_eq!((MIN_FONT_PX, MAX_FONT_PX), (8, 400));
}

#[test]
fn le_cadre_est_en_pixels_du_canevas_et_la_largeur_fixe_les_lignes() {
    let t = Transform { x: 0.1, y: 0.25, w: 0.5, h: 0.2 };
    let f = text_frame(t, (1920, 1080));
    assert_eq!((f.x, f.y, f.width), (192, 270, 960));
    let f43 = text_frame(t, (1440, 1080));
    assert_eq!((f43.x, f43.y, f43.width), (144, 270, 720));
    // Un cadre hors de l'image est ramené dedans, jamais de largeur nulle.
    let hors = text_frame(Transform { x: 2.0, y: -1.0, w: 0.0, h: 0.1 }, (1920, 1080));
    assert!(hors.width >= 1 && hors.x >= 0 && hors.y >= 0);
}

#[test]
fn une_taille_donnee_est_gardee_et_une_taille_absente_est_calculee_pour_tenir_sur_une_ligne() {
    let mut r = renderer();
    let t = Transform { x: 0.1, y: 0.12, w: 0.8, h: 0.16 };
    let donnee = TextStyle { size: Some(55), ..TextStyle::default() };
    assert_eq!(effective_style(&mut r, "Titre", &donnee, t, (1920, 1080)).size, Some(55));
    let calculee = effective_style(&mut r, "Le direct commence bientôt", &TextStyle::default(), t, (1920, 1080));
    let size = calculee.size.expect("taille calculée");
    assert!(size <= 173 && size >= MIN_FONT_PX, "{size}");
    // Le reste du style est inchangé.
    assert_eq!(calculee.font, DEFAULT_FONT);
    assert!(calculee.bold);
}

#[test]
fn l_image_ecrite_a_la_taille_du_cadre_et_les_deux_fichiers_alternent() {
    let dir = std::env::temp_dir().join(format!("obs-leger-textes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut r = renderer();
    let style = TextStyle { size: Some(60), font: "Archivo".into(), ..TextStyle::default() };
    let out = r.render(&studio_chat_render::TextRequest { text: "Bonsoir à toutes et à tous", style: &style, width: 400, canvas_height: 1080, color: [255, 255, 255] });
    let a = write_text_png(&dir, "scene-1", false, &out.image).unwrap();
    let b = write_text_png(&dir, "scene-1", true, &out.image).unwrap();
    assert_ne!(a, b);
    assert!(a.ends_with("scene-1-a.png") && b.ends_with("scene-1-b.png"));
    let img = studio_chat_render::decode_png(&std::fs::read(&a).unwrap()).unwrap();
    assert_eq!((img.width, img.height), (400, out.layout.height));
    assert_eq!(img.rgba, out.image.rgba);
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    // Un nom de calque douteux ne sort jamais du dossier.
    let p = write_text_png(&dir, "../évasion/x", false, &out.image).unwrap();
    assert_eq!(p.parent().unwrap(), dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn le_moteur_factice_pose_le_style_et_redessine_selon_la_largeur() {
    let mut e = FakeEngine::new();
    let handle = e.text_fonts_handle();
    let style = TextStyle { size: Some(64), font: "Archivo".into(), bold: false, italic: true, underline: true, color: Some("#ff8800".into()), ..TextStyle::default() };
    let long = "Bienvenue à tous, installez-vous : le direct commence dans quelques minutes";
    let large = text_item(long, style.clone(), Transform { x: 0.0, y: 0.1, w: 1.0, h: 0.2 });
    let etroit = text_item(long, style.clone(), Transform { x: 0.0, y: 0.5, w: 0.3, h: 0.2 });
    e.apply_scene(&scene_with(vec![large, etroit])).unwrap();
    let v = handle.lock().unwrap().clone();
    assert_eq!(v.len(), 2);
    assert_eq!((v[0].size, v[1].size), (64, 64), "la largeur ne change jamais la taille");
    assert_eq!(v[0].face, "Archivo");
    assert!(v[0].style.italic && v[0].style.underline);
    assert_eq!(v[0].color, [0xff, 0x88, 0x00]);
    assert!(v[1].lines > v[0].lines, "{} lignes contre {}", v[1].lines, v[0].lines);
    assert_eq!(v[1].width, (0.3f32 * 1920.0).round() as u32);
    assert_eq!(v[1].height, v[1].lines as u32 * v[1].line_height);
}

#[test]
fn le_compte_a_rebours_a_les_memes_reglages_et_ne_change_ni_taille_ni_police() {
    let mut e = FakeEngine::new();
    let handle = e.text_fonts_handle();
    let mut c = Countdown::new(std::time::Duration::from_secs(300));
    c.style = TextStyle { size: Some(120), font: "Archivo".into(), color: Some("#00ccff".into()), ..TextStyle::default() };
    let it = SceneItem { kind: ItemKind::Countdown(c), transform: Transform { x: 0.3, y: 0.4, w: 0.4, h: 0.2 }, mirror: false, visible: true };
    e.apply_scene(&scene_with(vec![it])).unwrap();
    let avant = handle.lock().unwrap()[0].clone();
    assert!(avant.countdown);
    assert_eq!((avant.size, avant.face.as_str(), avant.color), (120, "Archivo", [0x00, 0xcc, 0xff]));
    e.set_countdown_start(Some(std::time::SystemTime::UNIX_EPOCH));
    e.tick_countdowns(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10));
    let apres = handle.lock().unwrap()[0].clone();
    assert_eq!(apres.text, "04:50");
    assert_eq!((apres.size, apres.face, apres.color, apres.width), (avant.size, avant.face, avant.color, avant.width));
}

#[test]
fn la_couleur_du_theme_du_fond_sert_aux_textes_sans_couleur() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
    let theme = studio_core::theme::load_theme(&root.join("arcade")).unwrap();
    let mut e = FakeEngine::new();
    e.set_theme_catalog(vec![theme]);
    let handle = e.text_fonts_handle();
    let fond = SceneItem { kind: ItemKind::Background { theme: "arcade".into(), clip: "pause".into() }, transform: Transform::FULL, mirror: false, visible: true };
    let propre = TextStyle { size: Some(50), color: Some("#123456".into()), ..TextStyle::default() };
    let items = vec![
        fond,
        text_item("Sans couleur", TextStyle { size: Some(50), ..TextStyle::default() }, Transform { x: 0.1, y: 0.1, w: 0.8, h: 0.1 }),
        text_item("Avec couleur", propre, Transform { x: 0.1, y: 0.3, w: 0.8, h: 0.1 }),
    ];
    e.apply_scene(&scene_with(items)).unwrap();
    let v = handle.lock().unwrap().clone();
    assert_eq!(v[0].color, [255, 255, 255], "couleur de texte du thème arcade");
    assert_eq!(v[1].color, [0x12, 0x34, 0x56]);
}

#[test]
fn sans_theme_la_couleur_par_defaut_est_f2efe9() {
    let mut e = FakeEngine::new();
    let handle = e.text_fonts_handle();
    e.apply_scene(&scene_with(vec![text_item("Nu", TextStyle { size: Some(50), ..TextStyle::default() }, Transform { x: 0.1, y: 0.1, w: 0.8, h: 0.1 })])).unwrap();
    assert_eq!(handle.lock().unwrap()[0].color, [0xf2, 0xef, 0xe9]);
}
