//! Style des textes : valeurs par défaut, bornes, couleurs, et lecture de la couleur du thème.

use std::time::Duration;

use studio_core::countdown::Countdown;
use studio_core::scene::{default_scenes, ItemKind};
use studio_core::text_style::{normalize_hex, parse_hex, resolve_color, TextAlign, TextStyle, DEFAULT_FONT, MAX_SIZE, MIN_SIZE};

#[test]
fn le_style_par_defaut_est_celui_de_la_spec() {
    let s = TextStyle::default();
    assert_eq!(s.size, None, "taille non calculée : migration à la première lecture");
    assert_eq!(s.font, DEFAULT_FONT);
    assert_eq!(s.font, "Segoe UI");
    assert!(s.bold && !s.italic && !s.underline);
    assert_eq!(s.color, None);
    assert_eq!(s.align, TextAlign::Center);
    assert!(s.is_default());
}

#[test]
fn les_textes_et_comptes_a_rebours_neufs_ont_le_style_par_defaut() {
    for scene in default_scenes() {
        for it in &scene.items {
            match &it.kind {
                ItemKind::Text(t) => assert!(t.style.is_default(), "{}", t.text),
                ItemKind::Countdown(c) => assert!(c.style.is_default()),
                _ => {}
            }
        }
    }
    assert!(Countdown::new(Duration::from_secs(5)).style.is_default());
}

#[test]
fn la_taille_et_la_police_sont_bornees() {
    let s = TextStyle { size: Some(1), font: "  ".into(), ..TextStyle::default() }.normalized();
    assert_eq!(s.size, Some(MIN_SIZE));
    assert_eq!(s.font, DEFAULT_FONT, "police vide : police par défaut");
    let s = TextStyle { size: Some(9999), font: "A\u{1}B".into(), ..TextStyle::default() }.normalized();
    assert_eq!(s.size, Some(MAX_SIZE));
    assert_eq!(s.font, "AB");
    let long = TextStyle { font: "x".repeat(300), ..TextStyle::default() }.normalized();
    assert_eq!(long.font.chars().count(), 100);
    assert_eq!(TextStyle::default().size_or_default(), 72);
}

#[test]
fn les_couleurs_sont_normalisees_en_minuscules() {
    assert_eq!(normalize_hex("#FFAA00").as_deref(), Some("#ffaa00"));
    assert_eq!(normalize_hex("fa0").as_deref(), Some("#ffaa00"));
    assert_eq!(normalize_hex("#12345"), None);
    assert_eq!(normalize_hex("#zzzzzz"), None);
    assert_eq!(parse_hex("#f2efe9"), Some([0xf2, 0xef, 0xe9]));
    let s = TextStyle { color: Some("not a color".into()), ..TextStyle::default() }.normalized();
    assert_eq!(s.color, None);
}

#[test]
fn la_couleur_vient_du_style_puis_du_theme_puis_du_defaut() {
    let none = TextStyle::default();
    let own = TextStyle { color: Some("#102030".into()), ..TextStyle::default() };
    assert_eq!(resolve_color(&own, Some("#ffffff")), [0x10, 0x20, 0x30]);
    assert_eq!(resolve_color(&none, Some("#efeee9")), [0xef, 0xee, 0xe9]);
    assert_eq!(resolve_color(&none, None), [0xf2, 0xef, 0xe9]);
    assert_eq!(resolve_color(&none, Some("n'importe quoi")), [0xf2, 0xef, 0xe9]);
}

#[test]
fn l_alignement_se_lit_et_s_ecrit() {
    for a in [TextAlign::Left, TextAlign::Center, TextAlign::Right] {
        assert_eq!(TextAlign::parse(a.as_str()), Some(a));
    }
    assert_eq!(TextAlign::parse("justify"), None);
}

#[test]
fn les_themes_livres_donnent_leur_couleur_de_texte() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes");
    let nocturne = studio_core::theme::load_theme(&root.join("nocturne")).expect("thème nocturne");
    assert_eq!(nocturne.text_color.as_deref(), Some("#efeee9"));
    let arcade = studio_core::theme::load_theme(&root.join("arcade")).expect("thème arcade");
    assert_eq!(arcade.text_color.as_deref(), Some("#ffffff"));
}
