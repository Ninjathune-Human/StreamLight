//! Texte de la vidéo : taille de police calculée pour que la source rendue ne soit jamais agrandie.

use studio_core::scene::Transform;
use studio_engine::text::{font_size_for_box, font_size_for_transform, rendered_height, text_settings_json, MAX_FONT_PX, MIN_FONT_PX, TEXT_FACE};

#[test]
fn la_source_rendue_est_au_moins_aussi_haute_que_la_boite() {
    // Compte à rebours par défaut : environ 237 px de haut à 1080p.
    let size = font_size_for_box(237.0);
    assert!(rendered_height(size) >= 237.0, "taille {size}");
    for h in [10.0_f32, 40.0, 100.0, 237.0, 500.0, 1000.0] {
        let s = font_size_for_box(h);
        assert!(rendered_height(s) >= h, "boîte {h} : taille {s}");
    }
}

#[test]
fn la_taille_est_bornee() {
    assert_eq!(font_size_for_box(1.0), MIN_FONT_PX);
    assert_eq!(font_size_for_box(0.0), MIN_FONT_PX);
    assert_eq!(font_size_for_box(-50.0), MIN_FONT_PX);
    assert_eq!(font_size_for_box(5000.0), MAX_FONT_PX);
    assert_eq!(font_size_for_box(f32::INFINITY), MIN_FONT_PX);
}

#[test]
fn les_valeurs_non_finies_donnent_la_taille_minimale() {
    assert_eq!(font_size_for_box(f32::NAN), MIN_FONT_PX);
    assert_eq!(font_size_for_box(f32::NEG_INFINITY), MIN_FONT_PX);
}

#[test]
fn la_taille_suit_la_hauteur_du_transform_sur_le_canevas() {
    let petit = Transform { x: 0.0, y: 0.0, w: 0.5, h: 0.1 };
    let grand = Transform { x: 0.0, y: 0.0, w: 0.5, h: 0.22 };
    assert!(font_size_for_transform(grand, 1080) > font_size_for_transform(petit, 1080));
    assert!(rendered_height(font_size_for_transform(grand, 1080)) >= 0.22 * 1080.0 - 1.0);
}

#[test]
fn les_reglages_portent_le_texte_la_police_et_la_taille() {
    let json = text_settings_json("04:57", 240);
    let v: serde_like::Value = serde_like::parse(&json);
    assert_eq!(v.text, "04:57");
    assert_eq!(v.face, TEXT_FACE);
    assert_eq!(v.size, 240);
    assert!(json.contains("\"antialiasing\":true"));
}

#[test]
fn le_texte_est_echappe_dans_le_json() {
    let json = text_settings_json("a\"b\\c\nd\u{1}<é>", 40);
    assert!(json.contains(r#"a\"b\\c\nd\u0001<é>"#), "{json}");
    assert!(!json.contains('\n'));
}

/// Lecture minimale des trois valeurs attendues (le crate moteur n'a pas serde_json).
mod serde_like {
    pub struct Value {
        pub text: String,
        pub face: String,
        pub size: i64,
    }
    fn field(json: &str, key: &str) -> String {
        let k = format!("\"{key}\":");
        let i = json.find(&k).expect("clé absente") + k.len();
        let rest = &json[i..];
        if let Some(r) = rest.strip_prefix('"') {
            r[..r.find('"').unwrap()].to_string()
        } else {
            rest.chars().take_while(|c| c.is_ascii_digit()).collect()
        }
    }
    pub fn parse(json: &str) -> Value {
        Value { text: field(json, "text"), face: field(json, "face"), size: field(json, "size").parse().unwrap() }
    }
}
